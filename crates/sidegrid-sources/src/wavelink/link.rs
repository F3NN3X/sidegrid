//! The way to Wave Link: its local websocket. Wave Link writes its port to `ws-info.json` while it runs, and answers only the
//! origin of the Stream Deck plugin.
use super::{Connection, Connector};
use futures_util::{SinkExt, StreamExt};
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;

const CONNECT: Duration = Duration::from_secs(3);
/// The most a message may be.
const LARGEST: usize = 4 * 1024 * 1024;

fn config() -> WebSocketConfig {
    WebSocketConfig::default()
        .max_message_size(Some(LARGEST))
        .max_frame_size(Some(LARGEST))
}

pub struct Websocket {
    ws_info: Option<PathBuf>,
}

impl Websocket {
    /// Wave Link's own file, under this user's local app data.
    pub fn new() -> Self {
        Self {
            ws_info: std::env::var_os("LOCALAPPDATA").map(|dir| {
                PathBuf::from(dir)
                    .join("Packages")
                    .join("Elgato.WaveLink_g54w8ztgkx496")
                    .join("LocalState")
                    .join("ws-info.json")
            }),
        }
    }

    fn port(&self) -> Option<u16> {
        let text = std::fs::read_to_string(self.ws_info.as_deref()?).ok()?;
        let port = serde_json::from_str::<serde_json::Value>(&text)
            .ok()?
            .get("port")?
            .as_u64()?;
        u16::try_from(port).ok().filter(|p| *p != 0)
    }
}

impl Connector for Websocket {
    fn connect(
        &self,
    ) -> Pin<Box<dyn Future<Output = Result<Option<Connection>, String>> + Send + '_>> {
        Box::pin(async move {
            let Some(port) = self.port() else {
                return Ok(None);
            };
            let mut upgrade = format!("ws://127.0.0.1:{port}")
                .into_client_request()
                .map_err(|e| e.to_string())?;
            upgrade
                .headers_mut()
                .insert("Origin", HeaderValue::from_static("streamdeck://"));
            let (mut socket, _) = tokio::time::timeout(
                CONNECT,
                tokio_tungstenite::connect_async_with_config(upgrade, Some(config()), false),
            )
            .await
            .map_err(|_| "Wave Link does not answer".to_string())?
            .map_err(|e| e.to_string())?;
            let (incoming_to, incoming) = mpsc::channel(256);
            let (outgoing, mut outgoing_from) = mpsc::channel::<String>(64);
            let bridge = tokio::spawn(async move {
                loop {
                    tokio::select! {
                        frame = socket.next() => match frame {
                            Some(Ok(Message::Text(text))) => {
                                // A source that does not keep up loses frames, and does not hold the socket.
                                let _ = incoming_to.try_send(text.as_str().to_string());
                            }
                            Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                            Some(Ok(_)) => {}
                        },
                        send = outgoing_from.recv() => match send {
                            Some(text) => {
                                if socket.send(Message::text(text)).await.is_err() {
                                    return;
                                }
                            }
                            None => return,
                        },
                    }
                }
            });
            Ok(Some(Connection {
                incoming,
                outgoing,
                guard: Box::new(AbortOnDrop(bridge)),
            }))
        })
    }
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}
