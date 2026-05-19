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

    // Upload direction: local → SSH channel → remote
    let mut upload_buf = vec![0u8; BUFFER_SIZE];
    loop {
        match local_stream.read(&mut upload_buf).await {
            Ok(0) => {
                let _ = channel.eof().await;
                break;
            }
            Ok(n) => {
                traffic_counter.record_upload(n as u64);
                if let Err(e) = channel.data(&upload_buf[..n]).await {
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

    // Download direction: remote → SSH channel → local stream
    while let Some(msg) = channel.wait().await {
        match msg {
            russh::ChannelMsg::Data { data } => {
                traffic_counter.record_download(data.len() as u64);
                if let Err(e) = local_stream.write_all(&data).await {
                    tracing::debug!("Local stream write error: {}", e);
                    break;
                }
            }
            russh::ChannelMsg::Eof => {
                break;
            }
            _ => {
                // Ignore other channel messages
            }
        }
    }

    // Flush and close the local stream
    let _ = local_stream.shutdown().await;

    traffic_counter.connection_closed();

    Ok(())
}
