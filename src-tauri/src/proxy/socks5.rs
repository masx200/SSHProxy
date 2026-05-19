use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::error::{AppError, AppResult};

/// SOCKS5 address type constants.
const ATYP_IPV4: u8 = 0x01;
const ATYP_DOMAIN: u8 = 0x03;
const ATYP_IPV6: u8 = 0x04;

/// SOCKS5 command constants.
const CMD_CONNECT: u8 = 0x01;

/// SOCKS5 reply field values.
const REPLY_SUCCESS: u8 = 0x00;
const REPLY_GENERAL_FAILURE: u8 = 0x01;
const REPLY_NETWORK_UNREACHABLE: u8 = 0x03;
const REPLY_HOST_UNREACHABLE: u8 = 0x04;
const REPLY_CONNECTION_REFUSED: u8 = 0x05;
const REPLY_COMMAND_NOT_SUPPORTED: u8 = 0x07;
const REPLY_ADDRESS_NOT_SUPPORTED: u8 = 0x08;

/// Parsed SOCKS5 connect request.
pub struct Socks5Request {
    pub target_host: String,
    pub target_port: u16,
}

/// Handle a SOCKS5 proxy connection.
///
/// Protocol flow:
/// 1. Client sends greeting (version + auth methods)
/// 2. Server responds with chosen auth method (No Auth = 0x00)
/// 3. Client sends CONNECT request
/// 4. Server responds with result
/// 5. Bidirectional data forwarding begins
pub async fn handle_socks5_connection(stream: &mut TcpStream) -> AppResult<Socks5Request> {
    // Step 1: Read SOCKS5 greeting
    let mut greeting_buf = [0u8; 2];
    stream.read_exact(&mut greeting_buf).await.map_err(|e| {
        AppError::Proxy(format!("Failed to read SOCKS5 greeting: {}", e))
    })?;

    let version = greeting_buf[0];
    let nmethods = greeting_buf[1];

    if version != 0x05 {
        return Err(AppError::Proxy(format!(
            "Invalid SOCKS version: {}",
            version
        )));
    }

    // Read offered authentication methods
    let mut methods = vec![0u8; nmethods as usize];
    stream.read_exact(&mut methods).await.map_err(|e| {
        AppError::Proxy(format!("Failed to read SOCKS5 auth methods: {}", e))
    })?;

    // We only support No Auth (0x00)
    if !methods.contains(&0x00) {
        // Respond with no acceptable method (0xFF)
        let response = [0x05, 0xFF];
        stream.write_all(&response).await.map_err(|e| {
            AppError::Proxy(format!("Failed to write SOCKS5 auth response: {}", e))
        })?;
        return Err(AppError::Proxy(
            "Client requires authentication, but we only support No Auth".to_string(),
        ));
    }

    // Respond with No Auth selected
    let response = [0x05, 0x00];
    stream.write_all(&response).await.map_err(|e| {
        AppError::Proxy(format!("Failed to write SOCKS5 auth response: {}", e))
    })?;

    // Step 2: Read CONNECT request
    let mut request_header = [0u8; 4];
    stream.read_exact(&mut request_header).await.map_err(|e| {
        AppError::Proxy(format!("Failed to read SOCKS5 request header: {}", e))
    })?;

    let req_version = request_header[0];
    let cmd = request_header[1];
    let atyp = request_header[3];

    if req_version != 0x05 {
        return Err(AppError::Proxy(format!(
            "Invalid SOCKS version in request: {}",
            req_version
        )));
    }

    if cmd != CMD_CONNECT {
        send_socks5_reply(stream, REPLY_COMMAND_NOT_SUPPORTED, "0.0.0.0", 0).await?;
        return Err(AppError::Proxy(format!(
            "Unsupported SOCKS5 command: {} (only CONNECT is supported)",
            cmd
        )));
    }

    // Step 3: Parse target address
    let target_host = match atyp {
        ATYP_IPV4 => {
            let mut addr = [0u8; 4];
            stream.read_exact(&mut addr).await.map_err(|e| {
                AppError::Proxy(format!("Failed to read IPv4 address: {}", e))
            })?;
            std::net::Ipv4Addr::from(addr).to_string()
        }
        ATYP_DOMAIN => {
            let mut domain_len = [0u8; 1];
            stream.read_exact(&mut domain_len).await.map_err(|e| {
                AppError::Proxy(format!("Failed to read domain length: {}", e))
            })?;
            let mut domain = vec![0u8; domain_len[0] as usize];
            stream.read_exact(&mut domain).await.map_err(|e| {
                AppError::Proxy(format!("Failed to read domain name: {}", e))
            })?;
            String::from_utf8(domain).map_err(|e| {
                AppError::Proxy(format!("Invalid domain name: {}", e))
            })?
        }
        ATYP_IPV6 => {
            let mut addr = [0u8; 16];
            stream.read_exact(&mut addr).await.map_err(|e| {
                AppError::Proxy(format!("Failed to read IPv6 address: {}", e))
            })?;
            std::net::Ipv6Addr::from(addr).to_string()
        }
        _ => {
            send_socks5_reply(stream, REPLY_ADDRESS_NOT_SUPPORTED, "0.0.0.0", 0).await?;
            return Err(AppError::Proxy(format!(
                "Unsupported address type: {}",
                atyp
            )));
        }
    };

    // Read target port (big-endian u16)
    let mut port_buf = [0u8; 2];
    stream.read_exact(&mut port_buf).await.map_err(|e| {
        AppError::Proxy(format!("Failed to read target port: {}", e))
    })?;
    let target_port = u16::from_be_bytes(port_buf);

    // Step 4: Send success reply
    send_socks5_reply(stream, REPLY_SUCCESS, "0.0.0.0", 0).await?;

    Ok(Socks5Request {
        target_host,
        target_port,
    })
}

/// Send a SOCKS5 reply to the client.
async fn send_socks5_reply(
    stream: &mut TcpStream,
    reply: u8,
    bind_addr: &str,
    bind_port: u16,
) -> AppResult<()> {
    let bind_addr: std::net::Ipv4Addr = bind_addr
        .parse()
        .unwrap_or(std::net::Ipv4Addr::UNSPECIFIED);
    let reply_packet = [
        0x05,       // SOCKS version
        reply,      // Reply code
        0x00,       // Reserved
        ATYP_IPV4,  // Address type (IPv4)
        bind_addr.octets()[0],
        bind_addr.octets()[1],
        bind_addr.octets()[2],
        bind_addr.octets()[3],
        (bind_port >> 8) as u8,
        (bind_port & 0xFF) as u8,
    ];

    stream.write_all(&reply_packet).await.map_err(|e| {
        AppError::Proxy(format!("Failed to write SOCKS5 reply: {}", e))
    })?;

    Ok(())
}

/// Send a SOCKS5 error reply and return the appropriate AppError.
pub async fn send_socks5_error(stream: &mut TcpStream, error: &AppError) {
    let reply_code = match error {
        AppError::ConnectionFailed(_) => REPLY_CONNECTION_REFUSED,
        AppError::Ssh(_) => REPLY_NETWORK_UNREACHABLE,
        _ => REPLY_GENERAL_FAILURE,
    };

    let _ = send_socks5_reply(stream, reply_code, "0.0.0.0", 0).await;
}
