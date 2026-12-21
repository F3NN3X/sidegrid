//! A connection that stays open to a service: a websocket, by the same rules as everything else. Only `wss`, only to an address that
//! was looked up and checked, and none to this PC or its network.
use super::{Fail, Net, Reach};
use futures_util::{SinkExt, StreamExt};
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use rustls_platform_verifier::ConfigVerifierExt;
use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::time::timeout;
use tokio_rustls::TlsConnector;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::{WebSocketStream, client_async_with_config};
use url::Url;

/// From the name to the open socket.
const OPENING: Duration = Duration::from_secs(15);
/// The longest it may take to hand something over.
const SENDING: Duration = Duration::from_secs(10);
const LARGEST: usize = 1 << 20;

trait Wire: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Wire for T {}

/// No `Debug`: what goes through it can have a key in it.
pub struct Socket(WebSocketStream<Box<dyn Wire>>);

/// The other side is gone.
pub struct Closed;

impl Net {
    pub async fn socket(&self, url: &Url) -> Result<Socket, Fail> {
        if url.scheme() != "wss" {
            return Err(Fail::Refused("a service is reached only by https"));
        }
        let opened = timeout(OPENING, self.open(url)).await;
        opened.unwrap_or_else(|_| Err(Fail::Error("it did not answer in time".into())))
    }

    async fn open(&self, url: &Url) -> Result<Socket, Fail> {
        let failed = || Fail::Error("it could not be reached".into());
        let mut url = self.target(url);
        let ips = self.allowed(&url, Reach::Public).await?;
        let port = url.port_or_known_default().unwrap_or(443);
        let all: Vec<_> = ips.iter().map(|ip| SocketAddr::new(*ip, port)).collect();
        let tcp = TcpStream::connect(&all[..]).await.map_err(|_| failed())?;
        let wire: Box<dyn Wire> = if url.scheme() == "wss" {
            let name = url.host_str().unwrap_or_default().to_string();
            let name = ServerName::try_from(name).map_err(|_| failed())?;
            let tls = TlsConnector::from(config().ok_or_else(failed)?);
            Box::new(tls.connect(name, tcp).await.map_err(|_| failed())?)
        } else {
            // Only a stand-in is asked this way.
            let _ = url.set_scheme("ws");
            Box::new(tcp)
        };
        let limits = WebSocketConfig::default()
            .max_message_size(Some(LARGEST))
            .max_frame_size(Some(LARGEST));
        let opened = client_async_with_config(url.as_str(), wire, Some(limits)).await;
        opened.map(|(all, _)| Socket(all)).map_err(|_| failed())
    }
}

/// What a certificate is held against: Windows' own list, as for every other request.
fn config() -> Option<Arc<ClientConfig>> {
    static CONFIG: OnceLock<Option<Arc<ClientConfig>>> = OnceLock::new();
    let made = CONFIG.get_or_init(|| ClientConfig::with_platform_verifier().ok().map(Arc::new));
    made.clone()
}

impl Socket {
    pub async fn say(&mut self, text: String) -> Result<(), Closed> {
        let sent = timeout(SENDING, self.0.send(Message::text(text))).await;
        sent.map_err(|_| Closed)?.map_err(|_| Closed)
    }

    /// The next text. A ping of the socket itself is none, and is answered by it.
    pub async fn hear(&mut self) -> Result<Option<String>, Closed> {
        match self.0.next().await {
            Some(Ok(Message::Text(text))) => Ok(Some(text.as_str().to_string())),
            Some(Ok(Message::Close(_)) | Err(_)) | None => Err(Closed),
            Some(Ok(_)) => {
                let _ = timeout(SENDING, self.0.flush()).await;
                Ok(None)
            }
        }
    }

    pub async fn close(mut self) {
        let _ = timeout(Duration::from_secs(1), self.0.close(None)).await;
    }
}
