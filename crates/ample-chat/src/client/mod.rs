use std::{sync::Arc, time::Duration};
use tokio::sync::mpsc;

pub mod error;
pub mod session;
pub mod srp;
pub mod ws;

pub use error::ClientError;
pub use session::{ClientSession, DecryptedContent};
pub use srp::authenticate;
pub use ws::{spawn_ws_client, ClientEvent, DisplayMessage};

/// Constructs the base HTTP and WebSocket URLs for the client.
pub fn build_urls(host: &str, port: u16, use_tls: bool) -> (String, String) {
    let clean_host = host
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://")
        .trim_start_matches("ws://")
        .trim_start_matches("wss://")
        .trim_end_matches('/');

    let scheme_http = if use_tls { "https" } else { "http" };
    let scheme_ws = if use_tls { "wss" } else { "ws" };

    let base_url = format!("{scheme_http}://{clean_host}:{port}");
    let ws_url = format!("{scheme_ws}://{clean_host}:{port}");

    (base_url, ws_url)
}

/// Active connection state containing the authenticated session, channels, and WS background task handle.
pub struct ConnectionHandle {
    pub session: Arc<ClientSession>,
    pub outgoing_tx: mpsc::Sender<String>,
    pub event_rx: mpsc::Receiver<ClientEvent>,
    pub ws_handle: tokio::task::JoinHandle<()>,
}

/// Connects to an ample-chat server: authenticates via SRP-6a and spawns the WebSocket client loop.
pub async fn connect(
    host: &str,
    port: u16,
    username: &str,
    password: &str,
    use_tls: bool,
) -> Result<ConnectionHandle, ClientError> {
    let (base_url, ws_url) = build_urls(host, port, use_tls);

    let http_client = reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(ClientError::Http)?;

    let session = authenticate(&http_client, &base_url, username, password).await?;
    let session = Arc::new(session);

    let (outgoing_tx, outgoing_rx) = mpsc::channel::<String>(128);
    let (event_tx, event_rx) = mpsc::channel::<ClientEvent>(128);

    let ws_handle = spawn_ws_client(ws_url, Arc::clone(&session), outgoing_rx, event_tx);

    Ok(ConnectionHandle {
        session,
        outgoing_tx,
        event_rx,
        ws_handle,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_urls_plain() {
        let (base, ws) = build_urls("127.0.0.1", 8000, false);
        assert_eq!(base, "http://127.0.0.1:8000");
        assert_eq!(ws, "ws://127.0.0.1:8000");
    }

    #[test]
    fn test_build_urls_tls() {
        let (base, ws) = build_urls("example.com", 8443, true);
        assert_eq!(base, "https://example.com:8443");
        assert_eq!(ws, "wss://example.com:8443");
    }

    #[test]
    fn test_build_urls_with_schemes_and_slashes() {
        let (base, ws) = build_urls("http://192.168.1.100/", 9000, false);
        assert_eq!(base, "http://192.168.1.100:9000");
        assert_eq!(ws, "ws://192.168.1.100:9000");

        let (base_tls, ws_tls) = build_urls("https://secure.chat.io/", 443, true);
        assert_eq!(base_tls, "https://secure.chat.io:443");
        assert_eq!(ws_tls, "wss://secure.chat.io:443");
    }
}
