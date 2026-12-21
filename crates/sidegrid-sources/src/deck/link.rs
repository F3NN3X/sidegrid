//! One link to the Stream Deck app: a plain websocket on this PC, with one message in each frame. The two hellos are open, and all that
//! comes after them is sealed.
use super::seal::Seal;
use super::wire::{
    self, ClientInformation, HelloFromClient, ServerMessage, client_message::Payload as Us,
    server_message::Payload as Them,
};
use crypto_box::SecretKey;
use futures_util::{SinkExt, StreamExt};
use prost::Message as _;
use std::io::ErrorKind;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::{Instant, timeout, timeout_at};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::{WebSocketStream, client_async_with_config};

/// What the app's question calls us.
const NAME: &str = "Sidegrid";
const PROTOCOL: u32 = 2;
const OPENING: Duration = Duration::from_secs(5);
const SENDING: Duration = Duration::from_secs(5);
const CLOSING: Duration = Duration::from_millis(200);
/// The app says something every eight seconds or so. One that is silent for this long is gone.
const SILENCE: Duration = Duration::from_secs(30);
const LARGEST: usize = 4 * 1024 * 1024;

/// Why there is no link any more.
#[derive(Debug, PartialEq)]
pub enum Gone {
    /// Nothing listens there: the app isn't running.
    Absent,
    /// It was there, and closed or broke.
    Lost,
}

type Socket = WebSocketStream<TcpStream>;

pub struct Link {
    socket: Socket,
    seal: Seal,
    heard: Instant,
    /// The app has to be asked to trust us first.
    pub is_unknown: bool,
}

fn hello(key: &SecretKey) -> Us {
    Us::Hello(HelloFromClient {
        public_key: key.public_key().to_bytes().to_vec(),
        client_information: Some(ClientInformation {
            name: NAME.into(),
            user_agent: format!("{NAME}/{}", env!("CARGO_PKG_VERSION")),
            protocol_version: PROTOCOL,
            device_model: "PC".into(),
            os_name: std::env::consts::OS.into(),
            os_version: String::new(),
        }),
    })
}

/// The next frame, or None after a ping: the socket has the answer to that ready.
async fn frame(socket: &mut Socket) -> Result<Option<Vec<u8>>, Gone> {
    match socket.next().await {
        Some(Ok(Message::Binary(frame))) => Ok(Some(frame.to_vec())),
        Some(Ok(Message::Close(_)) | Err(_)) | None => Err(Gone::Lost),
        Some(Ok(_)) => {
            let _ = timeout(SENDING, socket.flush()).await;
            Ok(None)
        }
    }
}

async fn connect(port: u16) -> Result<Socket, Gone> {
    let tcp = TcpStream::connect(("127.0.0.1", port)).await;
    let tcp = tcp.map_err(|e| match e.kind() {
        ErrorKind::ConnectionRefused => Gone::Absent,
        _ => Gone::Lost,
    })?;
    let limits = WebSocketConfig::default()
        .max_message_size(Some(LARGEST))
        .max_frame_size(Some(LARGEST));
    let url = format!("ws://127.0.0.1:{port}/");
    let opened = client_async_with_config(url.as_str(), tcp, Some(limits)).await;
    opened.map(|(socket, _)| socket).map_err(|_| Gone::Lost)
}

impl Link {
    pub async fn open(port: u16, key: &SecretKey) -> Result<Self, Gone> {
        let opened = timeout(OPENING, Self::greet(port, key)).await;
        opened.unwrap_or(Err(Gone::Lost))
    }

    async fn greet(port: u16, key: &SecretKey) -> Result<Self, Gone> {
        let mut socket = connect(port).await?;
        let ours = wire::from_us(hello(key)).encode_to_vec();
        let sent = socket.send(Message::binary(ours)).await;
        sent.map_err(|_| Gone::Lost)?;
        let theirs = loop {
            if let Some(theirs) = frame(&mut socket).await? {
                break ServerMessage::decode(&theirs[..]).map_err(|_| Gone::Lost)?;
            }
        };
        let Some(Them::Hello(theirs)) = theirs.payload else {
            return Err(Gone::Lost);
        };
        Ok(Self {
            seal: Seal::new(&theirs.public_key, key).ok_or(Gone::Lost)?,
            socket,
            heard: Instant::now(),
            is_unknown: theirs.client_needs_authentication,
        })
    }

    pub async fn say(&mut self, payload: Us) -> Result<(), Gone> {
        let plain = wire::from_us(payload).encode_to_vec();
        let frame = self.seal.close(&plain).ok_or(Gone::Lost)?;
        let sent = timeout(SENDING, self.socket.send(Message::binary(frame))).await;
        sent.map_err(|_| Gone::Lost)?.map_err(|_| Gone::Lost)
    }

    /// The next message, or None for one that is not known here. Who waits for it can stop, and ask again later.
    pub async fn hear(&mut self) -> Result<Option<Them>, Gone> {
        let heard = timeout_at(self.heard + SILENCE, frame(&mut self.socket)).await;
        let frame = heard.map_err(|_| Gone::Lost)??;
        self.heard = Instant::now();
        let Some(frame) = frame else { return Ok(None) };
        let plain = self.seal.open(&frame).ok_or(Gone::Lost)?;
        let message = ServerMessage::decode(&plain[..]).map_err(|_| Gone::Lost)?;
        Ok(message.payload)
    }

    pub async fn close(mut self) {
        let _ = timeout(CLOSING, self.socket.close(None)).await;
    }
}
