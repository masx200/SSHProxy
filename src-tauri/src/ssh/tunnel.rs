use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::error::AppError;
use crate::service::traffic_stats::TrafficCounter;
use crate::ssh::client::SshClient;

/// Buffer size for data forwarding (64KB for better throughput).
const BUFFER_SIZE: usize = 65536;

/// Information about a proxy connection to forward through SSH.
#[derive(Debug, Clone)]
pub struct TunnelConfig {
    pub target_host: String,
    pub target_port: u16,
}

/// Handle bidirectional data forwarding between a local TCP stream and an SSH channel.
///
/// Strategy: Convert the russh `Channel` into a `ChannelStream` (AsyncRead + AsyncWrite),
/// then use `tokio::io::split()` to get independent read/write halves.
/// Run upload and download as two concurrent tasks using `tokio::io::copy()`.
///
/// This is the idiomatic, zero-data-loss approach because:
/// - The read and write halves are completely independent (no `select!` cancellation)
/// - `tokio::io::copy()` is highly optimized
/// - Each direction runs in its own task with its own buffer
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

    // Split both streams into independent read/write halves
    let (mut local_read, mut local_write) = tokio::io::split(local_stream);
    let (mut channel_read, mut channel_write) = tokio::io::split(channel_stream);

    // Spawn two concurrent forwarding tasks
    let upload_traffic = traffic_counter.clone();
    let download_traffic = traffic_counter.clone();

    // Upload: local_read → channel_write (browser → SSH → remote)
    let upload_handle = tokio::spawn(async move {
        let mut buf = vec![0u8; BUFFER_SIZE];
        loop {
            match local_read.read(&mut buf).await {
                Ok(0) => {
                    // Local stream EOF — shutdown the write side of the channel
                    let _ = channel_write.shutdown().await;
                    break;
                }
                Ok(n) => {
                    upload_traffic.record_upload(n as u64);
                    if let Err(e) = channel_write.write_all(&buf[..n]).await {
                        tracing::debug!("SSH channel write error: {}", e);
                        break;
                    }
                }
                Err(e) => {
                    tracing::debug!("Local stream read error: {}", e);
                    break;
                }
            }
        }
    });

    // Download: channel_read → local_write (remote → SSH → browser)
    let download_handle = tokio::spawn(async move {
        let mut buf = vec![0u8; BUFFER_SIZE];
        loop {
            match channel_read.read(&mut buf).await {
                Ok(0) => {
                    // Channel EOF — shutdown the write side of the local stream
                    let _ = local_write.shutdown().await;
                    break;
                }
                Ok(n) => {
                    download_traffic.record_download(n as u64);
                    if let Err(e) = local_write.write_all(&buf[..n]).await {
                        tracing::debug!("Local stream write error: {}", e);
                        break;
                    }
                }
                Err(e) => {
                    tracing::debug!("SSH channel read error: {}", e);
                    break;
                }
            }
        }
    });

    // Wait for both tasks to finish
    let _ = upload_handle.await;
    let _ = download_handle.await;

    traffic_counter.connection_closed();

    Ok(())
}
