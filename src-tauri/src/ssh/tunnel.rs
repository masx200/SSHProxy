use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use crate::error::AppError;
use crate::service::traffic_stats::TrafficCounter;
use crate::ssh::client::SshClient;

/// Information about a proxy connection to forward through SSH.
#[derive(Debug, Clone)]
pub struct TunnelConfig {
    pub target_host: String,
    pub target_port: u16,
}

/// Handle bidirectional data forwarding between a local TCP stream and an SSH channel.
///
/// Uses `tokio::io::copy` for highly optimized, vectored I/O data transfer.
/// Two concurrent tasks handle upload and download directions independently.
///
/// This replaces the manual read/write loop with tokio's optimized implementation
/// which handles buffering, vectored I/O, and EOF detection efficiently.
pub async fn forward_connection(
    ssh_client: &SshClient,
    local_stream: TcpStream,
    tunnel_config: &TunnelConfig,
    traffic_counter: &TrafficCounter,
) -> Result<(), AppError> {
    let target_host = &tunnel_config.target_host;
    let target_port = tunnel_config.target_port;

    // Open SSH channel to target
    let channel = ssh_client
        .open_channel(target_host, target_port)
        .await
        .map_err(|e| {
            tracing::error!(
                target = %target_host,
                port = target_port,
                error = %e,
                "Failed to open SSH channel"
            );
            e
        })?;

    traffic_counter.connection_opened();

    // Set TCP_NODELAY for low-latency proxy forwarding
    if let Err(e) = local_stream.set_nodelay(true) {
        tracing::debug!("Failed to set TCP_NODELAY: {}", e);
    }

    // Convert Channel → ChannelStream (AsyncRead + AsyncWrite)
    let channel_stream = channel.into_stream();

    // Split both streams into independent read/write halves.
    // Each half can be used independently in separate tokio tasks.
    let (mut local_read, mut local_write) = tokio::io::split(local_stream);
    let (mut channel_read, mut channel_write) = tokio::io::split(channel_stream);

    // Clone traffic counter for each task
    let upload_traffic = traffic_counter.clone();
    let download_traffic = traffic_counter.clone();

    // Upload task: local_read → channel_write (browser → SSH → remote)
    // Uses tokio::io::copy which is highly optimized with internal 64KB buffer
    let upload_handle = tokio::spawn(async move {
        match tokio::io::copy(&mut local_read, &mut channel_write).await {
            Ok(total_bytes) => {
                upload_traffic.record_upload(total_bytes);
                // Shutdown write side of channel to signal EOF to remote
                let _ = channel_write.shutdown().await;
                tracing::debug!(%total_bytes, "Upload copy completed");
                Ok(())
            }
            Err(e) => {
                tracing::debug!("Upload copy error: {}", e);
                // Don't treat connection reset as a hard error
                if !is_connection_error(&e) {
                    Err(AppError::Ssh(format!("Upload copy failed: {}", e)))
                } else {
                    Ok(())
                }
            }
        }
    });

    // Download task: channel_read → local_write (remote → SSH → browser)
    let download_handle = tokio::spawn(async move {
        match tokio::io::copy(&mut channel_read, &mut local_write).await {
            Ok(total_bytes) => {
                download_traffic.record_download(total_bytes);
                // Shutdown write side of local stream to signal EOF to browser
                let _ = local_write.shutdown().await;
                tracing::debug!(%total_bytes, "Download copy completed");
                Ok(())
            }
            Err(e) => {
                tracing::debug!("Download copy error: {}", e);
                if !is_connection_error(&e) {
                    Err(AppError::Ssh(format!("Download copy failed: {}", e)))
                } else {
                    Ok(())
                }
            }
        }
    });

    // Wait for both tasks to finish (either successfully or with error)
    let upload_result = upload_handle.await;
    let download_result = download_handle.await;

    // Log any task errors
    if let Ok(Err(e)) = upload_result {
        tracing::warn!("Upload task failed: {}", e);
    }
    if let Ok(Err(e)) = download_result {
        tracing::warn!("Download task failed: {}", e);
    }

    traffic_counter.connection_closed();

    Ok(())
}

/// Check if an I/O error is a "normal" connection termination.
/// These don't need to be reported as errors to the caller.
fn is_connection_error(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        std::io::ErrorKind::ConnectionReset
            | std::io::ErrorKind::BrokenPipe
            | std::io::ErrorKind::UnexpectedEof
    )
}
