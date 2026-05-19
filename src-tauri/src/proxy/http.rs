use tokio::io::{AsyncWriteExt, AsyncBufReadExt, BufReader};
use tokio::net::TcpStream;

use crate::error::{AppError, AppResult};

/// Parsed HTTP CONNECT request.
pub struct HttpConnectRequest {
    pub target_host: String,
    pub target_port: u16,
}

/// Handle an HTTP CONNECT proxy connection.
///
/// Protocol flow:
/// 1. Client sends: `CONNECT target_host:target_port HTTP/1.1\r\nHost: target_host:target_port\r\n\r\n`
/// 2. Server responds: `HTTP/1.1 200 Connection Established\r\n\r\n`
/// 3. Bidirectional data forwarding begins (tunnel mode)
pub async fn handle_http_connect(stream: &mut TcpStream) -> AppResult<HttpConnectRequest> {
    let mut reader = BufReader::new(stream);
    let mut request_line = String::new();

    // Read the request line
    reader.read_line(&mut request_line).await.map_err(|e| {
        AppError::Proxy(format!("Failed to read HTTP request line: {}", e))
    })?;

    let request_line = request_line.trim();

    // Parse: METHOD URI HTTP/VERSION
    let parts: Vec<&str> = request_line.splitn(3, ' ').collect();
    if parts.len() < 3 {
        send_http_error(&mut reader, 400, "Bad Request").await?;
        return Err(AppError::Proxy(
            "Invalid HTTP request line".to_string(),
        ));
    }

    let method = parts[0];
    let uri = parts[1];

    if method != "CONNECT" {
        send_http_error(&mut reader, 405, "Method Not Allowed").await?;
        return Err(AppError::Proxy(format!(
            "HTTP proxy only supports CONNECT method, got: {}",
            method
        )));
    }

    // Parse target host:port from URI
    let (target_host, target_port) = parse_host_port(uri)?;

    // Read and discard remaining headers until empty line
    loop {
        let mut header_line = String::new();
        reader.read_line(&mut header_line).await.map_err(|e| {
            AppError::Proxy(format!("Failed to read HTTP headers: {}", e))
        })?;

        if header_line.trim().is_empty() {
            break;
        }
    }

    // Send 200 Connection Established
    let response = "HTTP/1.1 200 Connection Established\r\n\r\n";
    reader.get_mut().write_all(response.as_bytes()).await.map_err(|e| {
        AppError::Proxy(format!("Failed to write HTTP CONNECT response: {}", e))
    })?;

    Ok(HttpConnectRequest {
        target_host,
        target_port,
    })
}

/// Parse host:port from a URI string (e.g., "example.com:443").
fn parse_host_port(uri: &str) -> AppResult<(String, u16)> {
    // Handle IPv6 addresses: [::1]:port
    if uri.starts_with('[') {
        let close_bracket = uri.find(']').ok_or_else(|| {
            AppError::Proxy(format!("Invalid IPv6 address in URI: {}", uri))
        })?;
        let host = uri[1..close_bracket].to_string();
        let port_part = &uri[close_bracket + 1..];
        let port = if let Some(stripped) = port_part.strip_prefix(':') {
            stripped.parse::<u16>().map_err(|e| {
                AppError::Proxy(format!("Invalid port in URI: {}", e))
            })?
        } else {
            443 // Default HTTPS port
        };
        return Ok((host, port));
    }

    // Handle host:port
    let parts: Vec<&str> = uri.rsplitn(2, ':').collect();
    match parts.len() {
        2 => {
            let port = parts[0].parse::<u16>().map_err(|e| {
                AppError::Proxy(format!("Invalid port in URI '{}': {}", uri, e))
            })?;
            Ok((parts[1].to_string(), port))
        }
        1 => {
            // No port specified, default to 80
            Ok((parts[0].to_string(), 80))
        }
        _ => Err(AppError::Proxy(format!(
            "Invalid CONNECT URI: {}",
            uri
        ))),
    }
}

/// Send an HTTP error response.
async fn send_http_error(
    reader: &mut BufReader<&mut TcpStream>,
    status_code: u16,
    reason: &str,
) -> AppResult<()> {
    let response = format!(
        "HTTP/1.1 {} {}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        status_code, reason
    );
    reader.get_mut().write_all(response.as_bytes()).await.map_err(|e| {
        AppError::Proxy(format!("Failed to write HTTP error response: {}", e))
    })?;
    Ok(())
}
