use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::error::AppError;
use crate::service::traffic_stats::TrafficCounter;
use crate::ssh::client::SshClient;

/// Buffer size for data forwarding.
const BUFFER_SIZE: usize = 8192;

/// Information about a proxy connection to forward through SSH.
#[derive(Debug, Clone)]
pub struct TunnelConfig {
    pub target_host: String,
    pub target_port: u16,
}

/// Handle bidirectional data forwarding between a local TCP stream and an SSH channel.
///
/// Uses `tokio::select!` to concurrently read from both directions:
/// - Upload: local_stream → SSH channel → remote
/// - Download: remote → SSH channel → local_stream
pub async fn forward_connection(
    ssh_client: &SshClient,
    mut local_stream: TcpStream,
    tunnel_config: &TunnelConfig,
    traffic_counter: &TrafficCounter,
) -> Result<(), AppError> {
    let target_host = tunnel_config.target_host.clone();
    let target_port = tunnel_config.target_port;

    // Open SSH channel to target
    let mut channel = ssh_client
        .open_channel(&target_host, target_port)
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

    // Bidirectional forwarding using select!
    let mut upload_done = false;
    let mut download_done = false;
    let mut upload_buf = vec![0u8; BUFFER_SIZE];

    loop {
        tokio::select! {
            // Upload: local_stream → SSH channel
            read_result = async {
                if upload_done {
                    // Park this branch permanently if upload is finished
                    std::future::pending::<()>().await;
                    unreachable!()
                }
                local_stream.read(&mut upload_buf).await
            }, if !upload_done => {
                match read_result {
                    Ok(0) => {
                        // Local stream EOF — signal remote we're done sending
                        tracing::trace!("Local stream EOF, sending channel EOF");
                        let _ = channel.eof().await;
                        upload_done = true;
                    }
                    Ok(n) => {
                        traffic_counter.record_upload(n as u64);
                        if let Err(e) = channel.data(&upload_buf[..n]).await {
                            tracing::debug!("SSH channel write error: {}", e);
                            upload_done = true;
                        }
                    }
                    Err(e) => {
                        tracing::debug!("Local stream read error: {}", e);
                        upload_done = true;
                    }
                }
            }

            // Download: SSH channel → local_stream
            msg = async {
                if download_done {
                    std::future::pending::<Option<russh::ChannelMsg>>().await
                } else {
                    channel.wait().await
                }
            }, if !download_done => {
                match msg {
                    Some(russh::ChannelMsg::Data { data }) => {
                        traffic_counter.record_download(data.len() as u64);
                        if let Err(e) = local_stream.write_all(&data).await {
                            tracing::debug!("Local stream write error: {}", e);
                            download_done = true;
                        }
                    }
                    Some(russh::ChannelMsg::Eof) => {
                        tracing::trace!("SSH channel EOF received");
                        download_done = true;
                    }
                    Some(_) => {
                        // Ignore other channel messages (ExtendedData, etc.)
                    }
                    None => {
                        // Channel closed
                        tracing::trace!("SSH channel closed");
                        download_done = true;
                    }
                }
            }
        }

        // Both directions done → exit loop
        if upload_done && download_done {
            break;
        }
    }

    // Flush and close the local stream
    let _ = local_stream.shutdown().await;

    traffic_counter.connection_closed();

    Ok(())
}
