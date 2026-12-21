//! In the place of the Stream Deck app, for tests and for trying things: it speaks the same way, on a port of its own.
use super::seal::{self, Seal};
use super::wire::{self, client_message::Payload as Us, server_message::Payload as Them};
use crate::connection::Secret;
use futures_util::{SinkExt, StreamExt};
use prost::Message as _;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinSet;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{WebSocketStream, accept_async};

/// A deck in the app.
#[derive(Clone, Default)]
pub struct Virtual {
    pub id: String,
    pub name: String,
    pub grid: (u32, u32),
    /// The page that is shown, from 0. Each has the titles of its first keys, and a picture in the page's colour on each.
    pub page: u32,
    pub pages: Vec<Vec<String>>,
}

#[derive(Default)]
struct Now {
    decks: Vec<Virtual>,
    made: u32,
    /// What the user says when asked. None: nothing yet.
    answer: Option<bool>,
    trusted: Vec<Vec<u8>>,
    /// All that was heard, in order: `Sidegrid 1: down 3`.
    heard: Vec<String>,
}

/// The app. Its links hear when something is another one.
#[derive(Default)]
pub struct App {
    now: Mutex<Now>,
    turn: watch::Sender<u64>,
    /// Goes up when every link is to break.
    cuts: watch::Sender<u64>,
}

type Socket = WebSocketStream<TcpStream>;

impl App {
    /// With one deck that isn't ours, and one of the Sidegrid before this one.
    pub fn new() -> Arc<Self> {
        let app = Arc::new(Self::default());
        app.now().decks = ["Phone", "IPStudio"]
            .map(|name| Virtual {
                id: name.into(),
                name: name.into(),
                ..Virtual::default()
            })
            .into();
        app
    }

    fn now(&self) -> MutexGuard<'_, Now> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn change(&self, change: impl FnOnce(&mut Now)) {
        change(&mut self.now());
        self.turn.send_modify(|n| *n += 1);
    }

    /// The user answers the question that is open, and those to come.
    pub fn answer(&self, yes: Option<bool>) {
        self.change(|now| now.answer = yes);
    }

    /// The user takes the trust back. The app closes its links then.
    pub fn distrust(&self) {
        self.change(|now| now.trusted.clear());
        self.cut();
    }

    pub fn cut(&self) {
        self.cuts.send_modify(|n| *n += 1);
    }

    /// Puts keys on a deck.
    pub fn put(&self, name: &str, pages: &[&[&str]]) {
        let titles = |page: &&[&str]| page.iter().map(ToString::to_string).collect();
        let pages: Vec<_> = pages.iter().map(titles).collect();
        self.change(|now| {
            let mut decks = now.decks.iter_mut();
            if let Some(deck) = decks.find(|d| d.name == name) {
                deck.pages = pages;
            }
        });
    }

    pub fn decks(&self) -> Vec<Virtual> {
        self.now().decks.clone()
    }

    pub fn names(&self) -> Vec<String> {
        self.decks().into_iter().map(|d| d.name).collect()
    }

    pub fn heard(&self) -> Vec<String> {
        self.now().heard.clone()
    }

    fn note(&self, line: String) {
        self.now().heard.push(line);
    }

    /// Answers on this port of this PC, 0 for one that is free, until what comes back is dropped.
    pub async fn listen(self: &Arc<Self>, port: u16) -> std::io::Result<(SocketAddr, JoinSet<()>)> {
        let listener = TcpListener::bind(("127.0.0.1", port)).await?;
        let at = listener.local_addr()?;
        let (app, mut all) = (Arc::clone(self), JoinSet::new());
        all.spawn(async move {
            let mut links = JoinSet::new();
            while let Ok((stream, _)) = listener.accept().await {
                let app = Arc::clone(&app);
                links.spawn(async move { app.link(stream).await });
            }
        });
        Ok((at, all))
    }

    async fn link(&self, stream: TcpStream) -> Option<()> {
        let mut cuts = self.cuts.subscribe();
        let mut socket = accept_async(stream).await.ok()?;
        let hello = match socket.next().await?.ok()? {
            Message::Binary(hello) => wire::ClientMessage::decode(&hello[..]).ok()?,
            _ => return None,
        };
        let Some(Us::Hello(hello)) = hello.payload else {
            return None;
        };
        let key = seal::key(&Secret::new("0123456789abcdef".repeat(4)))?;
        let is_known = self.now().trusted.contains(&hello.public_key);
        let ours = wire::ServerMessage {
            payload: Some(Them::Hello(wire::HelloFromServer {
                public_key: key.public_key().to_bytes().to_vec(),
                client_needs_authentication: !is_known,
            })),
        };
        let ours = Message::binary(ours.encode_to_vec());
        socket.send(ours).await.ok()?;
        let mut link = Link {
            seal: Seal::new(&hello.public_key, &key)?,
            app: self,
            socket,
            deck: None,
            told: None,
        };
        tokio::select! {
            done = link.go(hello.public_key) => done,
            _ = cuts.changed() => None,
        }
    }
}

struct Link<'a> {
    app: &'a App,
    socket: Socket,
    seal: Seal,
    /// The id of the deck that is open.
    deck: Option<String>,
    /// What was last told of it.
    told: Option<(u32, Vec<Vec<String>>)>,
}

impl Link<'_> {
    async fn say(&mut self, payload: Them) -> Option<()> {
        let message = wire::ServerMessage {
            payload: Some(payload),
        };
        let frame = self.seal.close(&message.encode_to_vec())?;
        self.socket.send(Message::binary(frame)).await.ok()
    }

    async fn hear(&mut self) -> Option<Us> {
        loop {
            if let Message::Binary(frame) = self.socket.next().await?.ok()? {
                let plain = self.seal.open(&frame)?;
                return wire::ClientMessage::decode(&plain[..]).ok()?.payload;
            }
        }
    }

    async fn go(&mut self, key: Vec<u8>) -> Option<()> {
        let mut turn = self.app.turn.subscribe();
        loop {
            tokio::select! {
                message = self.hear() => self.take(message?, &key).await?,
                _ = turn.changed() => self.tell().await?,
            }
        }
    }

    async fn take(&mut self, message: Us, key: &[u8]) -> Option<()> {
        match message {
            Us::Authenticate(_) => self.ask(key).await,
            Us::ClientCapabilities(_) => {
                let one = |d: Virtual| wire::VirtualDevice {
                    id: d.id,
                    name: d.name,
                };
                let devices = self.app.decks().into_iter().map(one).collect();
                self.say(Them::VirtualDeviceList(wire::VirtualDeviceList { devices }))
                    .await
            }
            Us::CreateVirtualDevice(make) => {
                let grid = make.keypad_config?.layout_crop?;
                let deck = self.make(make.name, (grid.width, grid.height));
                self.open(make.request_id, deck).await
            }
            Us::OpenVirtualDevice(open) => {
                let mut decks = self.app.decks().into_iter();
                match decks.find(|d| d.id == open.device_id) {
                    Some(deck) => self.open(open.request_id, deck).await,
                    None => self.no(open.request_id).await,
                }
            }
            Us::DeleteVirtualDevice(_) => self.delete().await,
            other => {
                let line = self.done(other)?;
                self.app.note(line);
                self.tell().await
            }
        }
    }

    async fn no(&mut self, request_id: u32) -> Option<()> {
        let reason = "Not found".into();
        self.say(Them::Error(wire::Error {
            request_id,
            code: 0,
            reason,
        }))
        .await
    }

    /// Asks the user, and waits for as long as that takes.
    async fn ask(&mut self, key: &[u8]) -> Option<()> {
        self.app.note("asks".into());
        let mut turn = self.app.turn.subscribe();
        let yes = loop {
            let answer = self.app.now().answer;
            if let Some(yes) = answer {
                break yes;
            }
            turn.changed().await.ok()?;
        };
        if !yes {
            return self.no(0).await;
        }
        self.app.now().trusted.push(key.to_vec());
        self.say(Them::Ok(wire::Ok { request_id: 0 })).await
    }

    fn make(&self, name: String, grid: (u32, u32)) -> Virtual {
        let mut now = self.app.now();
        now.made += 1;
        let deck = Virtual {
            id: format!("made-{}", now.made),
            name,
            grid,
            page: 0,
            pages: vec![Vec::new()],
        };
        now.decks.push(deck.clone());
        deck
    }

    async fn open(&mut self, request_id: u32, deck: Virtual) -> Option<()> {
        self.deck = Some(deck.id.clone());
        let device = Some(wire::VirtualDevice {
            id: deck.id,
            name: deck.name,
        });
        self.say(Them::VirtualDeviceOpened(wire::VirtualDeviceOpened {
            request_id,
            device,
        }))
        .await?;
        self.tell().await
    }

    /// As the app does it: whoever says more or closes too soon still has the deck.
    async fn delete(&mut self) -> Option<()> {
        let more = timeout(Duration::from_millis(50), self.socket.next()).await;
        if more.is_err() {
            let own = self.deck.take();
            let mut now = self.app.now();
            now.decks.retain(|d| Some(&d.id) != own.as_ref());
        }
        None
    }

    /// What is done to the deck that is open, and a line that says it.
    fn done(&self, message: Us) -> Option<String> {
        let mut now = self.app.now();
        let mut decks = now.decks.iter_mut();
        let deck = decks.find(|d| Some(&d.id) == self.deck.as_ref())?;
        let last = (deck.pages.len() as u32).saturating_sub(1);
        let line = match message {
            Us::KeyPress(press) => {
                let way = if press.pressed { "down" } else { "up" };
                format!("{way} {}", press.index)
            }
            Us::NextPage(_) => {
                deck.page = (deck.page + 1).min(last);
                "next".into()
            }
            Us::PreviousPage(_) => {
                deck.page = deck.page.saturating_sub(1);
                "previous".into()
            }
            Us::PageByIndex(to) => {
                deck.page = to.index.min(last);
                format!("page {}", to.index)
            }
            Us::UpdateKeypadConfig(config) => {
                let grid = config.layout_crop?;
                deck.grid = (grid.width, grid.height);
                format!("grid {}x{}", grid.width, grid.height)
            }
            _ => return None,
        };
        Some(format!("{}: {line}", deck.name))
    }

    /// Tells the page that is shown, when it is another one than was told. A picture comes before the page, as the app does it too.
    async fn tell(&mut self) -> Option<()> {
        let mut decks = self.app.decks().into_iter();
        let Some(deck) = decks.find(|d| Some(&d.id) == self.deck.as_ref()) else {
            return Some(());
        };
        let now = (deck.page, deck.pages.clone());
        if self.told.as_ref() == Some(&now) {
            return Some(());
        }
        self.told = Some(now);
        let titles = deck.pages.get(deck.page as usize).cloned();
        let titles = titles.unwrap_or_default();
        for index in 0..titles.len() as u32 {
            let image = Some(picture(&deck.name, deck.page, index));
            self.say(Them::Icon(wire::Icon { index, image })).await?;
        }
        let action = |(index, title): (usize, String)| wire::Action {
            index: index as u32,
            title,
            ..wire::Action::default()
        };
        self.say(Them::Context(wire::Context {
            profile_id: "one".into(),
            total_pages: deck.pages.len() as u32,
            current_page: deck.page,
            actions: titles.into_iter().enumerate().map(action).collect(),
        }))
        .await
    }
}

/// A colour of its own for each key of each page of a deck, as the app sends it.
fn picture(deck: &str, page: u32, key: u32) -> wire::Image {
    let colour = [
        (key * 40 % 256) as u8,
        (page * 90 % 256) as u8,
        deck.bytes().fold(0, u8::wrapping_add),
        255,
    ];
    let pixels = colour.repeat((wire::PICTURE * wire::PICTURE) as usize);
    wire::Image {
        format: wire::ImageFormat::Lz4 as i32,
        r#type: 0,
        size: Some(wire::Size {
            width: wire::PICTURE,
            height: wire::PICTURE,
        }),
        row_bytes: wire::PICTURE * 4,
        image: lz4_flex::block::compress(&pixels),
    }
}
