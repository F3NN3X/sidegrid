//! A connection that a service keeps open for whoever has an account there: a websocket, or events that a server sends one after the
//! other. It begins as every other request, by the same client, and is taken over from there. So nothing about it is its own: where it may
//! lead, which certificate is taken, and that no redirect is followed.
use super::service::{Ask, Stream, UPGRADE};
use super::{Fail, Held, Net, TIMEOUT};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use futures_util::{SinkExt, StreamExt};
use reqwest::Upgraded;
use std::collections::VecDeque;
use std::time::Duration;
use tokio::time::timeout;
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::error::CapacityError;
use tokio_tungstenite::tungstenite::handshake::derive_accept_key;
use tokio_tungstenite::tungstenite::protocol::{Role, WebSocketConfig};
use tokio_tungstenite::tungstenite::{Error, Message};

/// The longest it may take to hand something over.
const SENDING: Duration = Duration::from_secs(10);
const NONE: &str = "it has no live connection there";
const EVENTS: &str = "text/event-stream";

/// What came.
pub enum Heard {
    Text(String),
    /// Not text. Nobody is told what is in it.
    Binary,
    /// Only that the other side is there.
    Life,
}

/// Why there will come no more.
#[derive(Debug, PartialEq, Eq)]
pub enum Lost {
    Gone,
    /// It said more at once than anybody reads.
    Large,
}

/// No `Debug`: what goes through it can have a key in it.
pub struct Live(WebSocketStream<Upgraded>);

impl Net {
    /// Opens a websocket. `ask.largest` is the most that one message may have. The time limits of a request are only for the opening.
    pub async fn live(&self, ask: &Ask<'_>) -> Result<Live, Fail> {
        self.rule(&ask.url, ask.reach)?;
        let failed = |why: String| (Fail::Error(why), Held::default());
        let opened = async {
            let mut key = [0; 16];
            getrandom::fill(&mut key).map_err(|_| failed("the request failed".into()))?;
            let key = BASE64_STANDARD.encode(key);
            let own = [
                ("Connection", "Upgrade"),
                (UPGRADE, "websocket"),
                ("Sec-WebSocket-Version", "13"),
                ("Sec-WebSocket-Key", key.as_str()),
            ];
            let headers: Vec<_> = ask.headers.iter().copied().chain(own).collect();
            let ask = Ask {
                url: ask.url.clone(),
                headers: &headers,
                ..*ask
            };
            let response = self.send(&ask, ask.longest).await?;
            let said = |name: &str| response.headers().get(name)?.to_str().ok();
            match response.status().as_u16() {
                101 => {}
                status @ 400.. => return Err(failed(format!("HTTP {status}"))),
                _ => return Err(failed(NONE.into())),
            }
            let is_one = said("upgrade").is_some_and(|to| to.eq_ignore_ascii_case("websocket"))
                && said("sec-websocket-accept") == Some(&derive_accept_key(key.as_bytes()));
            if !is_one {
                return Err(failed(NONE.into()));
            }
            let taken = response.upgrade().await;
            let taken = taken.map_err(|_| failed("it could not be reached".into()))?;
            let limits = WebSocketConfig::default()
                .max_message_size(Some(ask.largest))
                .max_frame_size(Some(ask.largest));
            Ok(Live(
                WebSocketStream::from_raw_socket(taken, Role::Client, Some(limits)).await,
            ))
        };
        self.in_turn(ask.turn(), ask.pace, TIMEOUT, opened).await
    }

    /// Opens a stream of events. `ask.largest` is the most that one event may have.
    pub async fn events(&self, ask: &Ask<'_>) -> Result<Events, Fail> {
        let stream = self.stream(ask).await?;
        let kind = stream.media_type.split(';').next().unwrap_or_default();
        if !kind.trim().eq_ignore_ascii_case(EVENTS) {
            return Err(Fail::Error(NONE.into()));
        }
        Ok(Events {
            stream,
            reader: Reader::new(ask.largest),
        })
    }
}

impl Live {
    async fn send(&mut self, message: Message) -> Result<(), Lost> {
        let sent = timeout(SENDING, self.0.send(message)).await;
        sent.map_err(|_| Lost::Gone)?.map_err(|_| Lost::Gone)
    }

    pub async fn say(&mut self, text: String) -> Result<(), Lost> {
        self.send(Message::text(text)).await
    }

    /// Asks the other side for a sign of life.
    pub async fn ping(&mut self) -> Result<(), Lost> {
        self.send(Message::Ping(Vec::new().into())).await
    }

    /// The next thing that comes. Whoever stops waiting for it loses nothing.
    pub async fn hear(&mut self) -> Result<Heard, Lost> {
        match self.0.next().await {
            Some(Ok(Message::Text(text))) => Ok(Heard::Text(text.as_str().to_string())),
            Some(Ok(Message::Binary(_))) => Ok(Heard::Binary),
            Some(Err(Error::Capacity(CapacityError::MessageTooLong { .. }))) => Err(Lost::Large),
            Some(Ok(Message::Close(_)) | Err(_)) | None => Err(Lost::Gone),
            Some(Ok(_)) => {
                // The answer to a ping waits to be handed over.
                let sent = timeout(SENDING, self.0.flush()).await;
                sent.map_err(|_| Lost::Gone)?.map_err(|_| Lost::Gone)?;
                Ok(Heard::Life)
            }
        }
    }

    pub async fn close(mut self) {
        let _ = timeout(Duration::from_secs(1), self.0.close(None)).await;
    }
}

/// One event of a server.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Event {
    /// `message` when it says none.
    pub event: String,
    /// The last one that was said, by this one or before.
    pub id: String,
    pub data: String,
}

/// Reads events out of the bits they come in.
struct Reader {
    largest: usize,
    /// The begin of a line that isn't whole yet.
    line: Vec<u8>,
    /// The last bit ended with a carriage return, so a line feed after it is no line of its own.
    after_return: bool,
    is_first: bool,
    now: Event,
    has_data: bool,
    ready: VecDeque<Event>,
}

impl Reader {
    fn new(largest: usize) -> Self {
        Self {
            largest,
            line: Vec::new(),
            after_return: false,
            is_first: true,
            now: Event::default(),
            has_data: false,
            ready: VecDeque::new(),
        }
    }

    fn read(&mut self, bits: &[u8]) -> Result<(), Lost> {
        for bit in bits {
            let was_return = std::mem::replace(&mut self.after_return, *bit == b'\r');
            match bit {
                b'\n' if was_return => {}
                b'\n' | b'\r' => {
                    let line = std::mem::take(&mut self.line);
                    self.whole(&String::from_utf8_lossy(&line));
                }
                bit => self.line.push(*bit),
            }
            if self.line.len() + self.now.data.len() > self.largest {
                return Err(Lost::Large);
            }
        }
        Ok(())
    }

    fn whole(&mut self, line: &str) {
        let is_first = std::mem::take(&mut self.is_first);
        let line = line
            .strip_prefix('\u{feff}')
            .filter(|_| is_first)
            .unwrap_or(line);
        if line.is_empty() {
            let id = self.now.id.clone();
            let mut event = std::mem::replace(
                &mut self.now,
                Event {
                    id,
                    ..Event::default()
                },
            );
            if std::mem::take(&mut self.has_data) {
                if event.event.is_empty() {
                    event.event = "message".into();
                }
                self.ready.push_back(event);
            }
            return;
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" => self.now.event = value.into(),
            "id" if !value.contains('\0') => self.now.id = value.into(),
            "data" => {
                if std::mem::replace(&mut self.has_data, true) {
                    self.now.data.push('\n');
                }
                self.now.data.push_str(value);
            }
            _ => {}
        }
    }
}

/// The events of a server, one after the other.
pub struct Events {
    stream: Stream,
    reader: Reader,
}

impl Events {
    /// The next one. Whoever stops waiting for it loses nothing.
    pub async fn next(&mut self) -> Result<Event, Lost> {
        loop {
            if let Some(event) = self.reader.ready.pop_front() {
                return Ok(event);
            }
            let bits = self.stream.next().await.ok_or(Lost::Gone)?;
            self.reader.read(&bits)?;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{reply, serve};
    use super::*;
    use crate::net::Reach;
    use std::sync::{Arc, Mutex};
    use tokio::net::TcpListener;
    use url::Url;

    fn ask<'a>(url: &str, headers: &'a [(&'a str, &'a str)]) -> Ask<'a> {
        Ask {
            reach: Reach::Typed,
            headers,
            ..Ask::of(Url::parse(url).expect("an address"))
        }
    }

    /// The client gives a request some seconds. That is for the opening, and what is open stays so.
    #[tokio::test]
    async fn what_is_open_outlives_the_time_of_a_request_and_carries_the_key() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/live", listener.local_addr().unwrap());
        let seen = Arc::new(Mutex::new(String::new()));
        let kept = Arc::clone(&seen);
        tokio::spawn(async move {
            let (tcp, _) = listener.accept().await.unwrap();
            #[allow(clippy::result_large_err)]
            let look = |asked: &tokio_tungstenite::tungstenite::handshake::server::Request,
                        answer| {
                let key = asked.headers().get("x-key").unwrap();
                *kept.lock().unwrap() = key.to_str().unwrap().to_string();
                Ok(answer)
            };
            let mut socket = tokio_tungstenite::accept_hdr_async(tcp, look)
                .await
                .unwrap();
            let heard = socket.next().await.unwrap().unwrap();
            tokio::time::sleep(Duration::from_millis(900)).await;
            socket.send(heard).await.unwrap();
            socket.send(Message::text("x".repeat(5000))).await.unwrap();
        });
        let headers = [("X-Key", "a-key")];
        let ask = Ask {
            longest: Some(Duration::from_millis(300)),
            largest: 4000,
            ..ask(&url, &headers)
        };
        let mut live = Net::relaxed().live(&ask).await.expect("open");
        live.say("still there".into()).await.unwrap();
        let Ok(Heard::Text(text)) = live.hear().await else {
            panic!("it is lost");
        };
        assert_eq!(
            (text.as_str(), seen.lock().unwrap().as_str()),
            ("still there", "a-key")
        );
        assert_eq!(live.hear().await.err(), Some(Lost::Large));
    }

    #[tokio::test]
    async fn it_goes_nowhere_else_and_is_what_it_says() {
        let net = Net::relaxed();
        let (other, seen) = serve(vec![reply("200 OK", "", "caught")]).await;
        let to = format!("Location: {other}\r\n");
        let fake = "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Accept: nonsense\r\n\r\n";
        for (answer, says) in [
            (reply("302 Found", &to, ""), super::super::plain::ELSEWHERE),
            (reply("200 OK", "", "a page"), NONE),
            (reply("401 No", "", ""), "HTTP 401"),
            (fake.to_string(), NONE),
        ] {
            let (url, _) = serve(vec![answer]).await;
            let headers = [("X-Key", "a-key")];
            let done = net.live(&ask(url.as_str(), &headers)).await;
            assert_eq!(done.err(), Some(Fail::Error(says.into())));
        }
        assert!(seen.lock().unwrap().is_empty(), "nothing went there");
        // By the rules for everybody: a service of the program's own only by https, and nobody to this PC.
        let strict = Net::build(false).unwrap();
        for (url, reach) in [
            ("http://127.0.0.1:1/", Reach::Typed),
            ("https://127.0.0.1:1/", Reach::Public),
            ("https://192.168.1.10/", Reach::Public),
            ("http://93.184.216.34/", Reach::Typed),
            ("http://93.184.216.34/", Reach::Public),
        ] {
            let ask = Ask {
                reach,
                ..ask(url, &[])
            };
            for done in [
                strict.live(&ask).await.err(),
                strict.events(&ask).await.err(),
            ] {
                assert!(matches!(done, Some(Fail::Refused(_))), "{url}");
            }
        }
    }

    #[test]
    fn events_are_read_however_they_are_cut() {
        let text = "\u{feff}: hello\r\nevent: add\r\nid: 7\r\ndata: a\r\ndata:b\r\n\r\nevent: nothing\n\ndata: {\"é\":1}\n\ndata: cut off";
        let event = |event: &str, data: &str| Event {
            event: event.into(),
            id: "7".into(),
            data: data.into(),
        };
        for size in [1, 2, 3, 7, 1000] {
            let mut reader = Reader::new(1000);
            for bits in text.as_bytes().chunks(size) {
                reader.read(bits).unwrap();
            }
            let all: Vec<_> = reader.ready.into();
            assert_eq!(all, [event("add", "a\nb"), event("message", "{\"é\":1}")]);
        }
        let endless = "data: x\n".repeat(200);
        assert_eq!(Reader::new(300).read(endless.as_bytes()), Err(Lost::Large));
    }
}
