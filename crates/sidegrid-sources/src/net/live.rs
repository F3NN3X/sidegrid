//! A connection that a service keeps open for whoever has an account there: a websocket, or events that a server sends one after the
//! other. It begins as every other request, by the same client, and is taken over from there. So nothing about it is its own: where it may
//! lead, which certificate is taken, and that no redirect is followed.
use super::service::{Ask, Stream, UPGRADE};
use super::{Fail, Held, Net, TIMEOUT};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use futures_util::{SinkExt, StreamExt};
use reqwest::Upgraded;
use std::time::{Duration, Instant};
use tokio::task::yield_now;
use tokio::time::{sleep, timeout};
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
            bits: Vec::new(),
            at: 0,
            effort: Effort::default(),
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

/// The most that the name of an event and its id may have.
const LONGEST_NAME: usize = 1024;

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
        }
    }

    /// Reads up to the end of the next event, and says how many of the bits that were.
    fn read(&mut self, bits: &[u8]) -> Result<(usize, Option<Event>), Lost> {
        for (at, bit) in bits.iter().enumerate() {
            let was_return = std::mem::replace(&mut self.after_return, *bit == b'\r');
            match bit {
                b'\n' if was_return => {}
                b'\n' | b'\r' => {
                    let line = std::mem::take(&mut self.line);
                    if let Some(event) = self.whole(&String::from_utf8_lossy(&line))? {
                        return Ok((at + 1, Some(event)));
                    }
                }
                bit => self.line.push(*bit),
            }
            if self.line.len() + self.now.data.len() > self.largest {
                return Err(Lost::Large);
            }
        }
        Ok((bits.len(), None))
    }

    fn whole(&mut self, line: &str) -> Result<Option<Event>, Lost> {
        let is_first = std::mem::take(&mut self.is_first);
        let line = line
            .strip_prefix('\u{feff}')
            .filter(|_| is_first)
            .unwrap_or(line);
        if line.is_empty() {
            let mut event = std::mem::take(&mut self.now.event);
            if !std::mem::take(&mut self.has_data) {
                return Ok(None);
            }
            if event.is_empty() {
                event = "message".into();
            }
            return Ok(Some(Event {
                event,
                id: self.now.id.clone(),
                data: std::mem::take(&mut self.now.data),
            }));
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "event" | "id" if value.len() > LONGEST_NAME => return Err(Lost::Large),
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
        Ok(None)
    }
}

/// How much of the processor one connection takes. Whoever reads it without a pause gets a fifth of the time, so a server that says too
/// much holds nobody else, also when nothing of it is handed on.
#[derive(Default)]
pub struct Effort(Duration);

/// So long somebody reads without a rest, and rests four times as long then.
const READING: Duration = Duration::from_millis(50);
/// What comes sooner than this was there already: getting it was work, and no wait.
const NO_WAIT: Duration = Duration::from_millis(1);

impl Effort {
    pub fn worked(&mut self, busy: Duration) {
        self.0 += busy;
    }

    /// Something came after this long.
    pub fn came(&mut self, after: Duration) {
        if after < NO_WAIT {
            self.worked(after);
        } else {
            self.0 = self.0.saturating_sub(after / 4);
        }
    }

    /// How long to rest now, when it has to.
    fn due(&mut self) -> Option<Duration> {
        (self.0 >= READING).then(|| std::mem::take(&mut self.0) * 4)
    }

    pub async fn rest(&mut self) {
        if let Some(rest) = self.due() {
            sleep(rest).await;
        }
    }
}

/// So much is read of what came before anybody else gets a turn.
const SLICE: usize = 64 * 1024;

/// The events of a server, one after the other.
pub struct Events {
    stream: Stream,
    reader: Reader,
    /// What came last, and how much of it was read.
    bits: Vec<u8>,
    at: usize,
    /// Of whoever reads them too.
    pub effort: Effort,
}

impl Events {
    /// The next one. Whoever stops waiting for it loses nothing. What comes after it isn't read before it is asked for.
    pub async fn next(&mut self) -> Result<Event, Lost> {
        loop {
            self.effort.rest().await;
            let began = Instant::now();
            if self.at == self.bits.len() {
                let bits = self.stream.next().await.ok_or(Lost::Gone)?;
                (self.bits, self.at) = (bits, 0);
                self.effort.came(began.elapsed());
                continue;
            }
            let end = self.bits.len().min(self.at + SLICE);
            let (read, event) = self.reader.read(&self.bits[self.at..end])?;
            self.at += read;
            self.effort.worked(began.elapsed());
            match event {
                Some(event) => return Ok(event),
                None => yield_now().await,
            }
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
            let mut all = Vec::new();
            for mut bits in text.as_bytes().chunks(size) {
                while !bits.is_empty() {
                    let (read, event) = reader.read(bits).unwrap();
                    bits = &bits[read..];
                    all.extend(event);
                }
            }
            assert_eq!(all, [event("add", "a\nb"), event("message", "{\"é\":1}")]);
        }
        let endless = "data: x\n".repeat(200);
        let read = Reader::new(300).read(endless.as_bytes());
        assert!(matches!(read, Err(Lost::Large)));
    }

    /// The id goes along with each event, so a long one is much to hold for a server that says very little.
    #[test]
    fn a_long_id_is_too_much_and_events_are_read_one_at_a_time() {
        let mut reader = Reader::new(4 << 20);
        let id = format!("id: {}\n", "7".repeat(200 << 10));
        assert!(matches!(reader.read(id.as_bytes()), Err(Lost::Large)));
        let mut reader = Reader::new(4 << 20);
        let (read, event) = reader.read(b"data\n\ndata\n\n").unwrap();
        assert_eq!((read, event.unwrap().event.as_str()), (6, "message"));
    }

    /// A server that says a lot and nothing at all: the one worker there is goes on with everything else.
    #[tokio::test]
    async fn endless_comments_hold_nobody() {
        use tokio::io::AsyncWriteExt;
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/live", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            runtime.block_on(async move {
                let (mut tcp, _) = listener.accept().await.unwrap();
                let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n";
                let _ = tcp.write_all(head.as_bytes()).await;
                let much = ":\n\n".repeat(100_000);
                while tcp.write_all(much.as_bytes()).await.is_ok() {}
            });
        });
        let mut events = Net::relaxed().events(&ask(&url, &[])).await.expect("open");
        let reading = async { while events.next().await.is_ok() {} };
        let (began, mut free) = (Instant::now(), 0);
        tokio::select! {
            () = reading => panic!("it is lost"),
            () = async {
                while began.elapsed() < Duration::from_secs(2) {
                    let now = Instant::now();
                    sleep(Duration::from_millis(1)).await;
                    free += usize::from(now.elapsed() < Duration::from_millis(40));
                }
            } => {}
        }
        // Of 2 s about 1.6 are nobody's; a timer of Windows takes up to 16 ms.
        assert!(free > 50, "{free}");
    }

    #[test]
    fn whoever_reads_without_a_rest_gets_a_fifth_of_the_time() {
        let ms = Duration::from_millis;
        let mut effort = Effort::default();
        let mut work = |wait: Duration, busy: Duration| {
            effort.came(wait);
            effort.worked(busy);
            effort.due()
        };
        let rests: Vec<_> = (0..10).filter_map(|_| work(ms(0), ms(10))).collect();
        assert_eq!(rests, [ms(200), ms(200)]);
        // Now and then a large one is nothing.
        assert!((0..100).all(|_| work(ms(1000), ms(40)).is_none()));
    }
}
