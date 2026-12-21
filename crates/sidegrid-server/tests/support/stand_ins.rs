//! In the place of everything a connection can lead to, on this PC.
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::protocol::CloseFrame;

pub const LINK_KEY: &str = "private-cal-key-5519";
pub const OTHER_KEY: &str = "private-cal-key-8140";
pub const PASSWORD: &str = "obs-key-7731";
/// What OBS works out from the password, `salt` and `challenge`.
pub const ANSWER: &str = "qb3FS6YM4qO5nPlXjA9q3NJv27MTOVEmc4J3xx5mZJM=";
pub const BERGEN: f64 = 60.39;

fn forecast(temp: f64) -> Value {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("now");
    let hour = now.as_secs() / 3600 * 3600;
    let day = hour / 86_400 * 86_400;
    json!({
        "utc_offset_seconds": 0,
        "current": { "time": hour, "temperature_2m": temp, "weather_code": 0, "is_day": 1 },
        "hourly": { "time": [hour, hour + 3600], "temperature_2m": [temp, 20], "weather_code": [0, 1], "is_day": [1, 1] },
        "daily": { "time": [day], "temperature_2m_min": [10], "temperature_2m_max": [23], "weather_code": [0] },
    })
}

fn calendar(title: &str) -> String {
    format!(
        "BEGIN:VCALENDAR\nBEGIN:VEVENT\nUID:one\nSUMMARY:{title}\nDTSTART:20260101T090000Z\nDTEND:20260101T093000Z\nRRULE:FREQ=DAILY\nEND:VEVENT\nEND:VCALENDAR"
    )
}

/// In the place of every service.
pub struct Services {
    pub at: SocketAddr,
    /// What it was asked for.
    pub asked: Mutex<Vec<String>>,
    /// The calendars aren't there.
    pub is_away: AtomicBool,
    /// While this is held, the weather in Bergen isn't answered.
    pub gate: Mutex<()>,
}

pub fn services() -> Arc<Services> {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let services = Arc::new(Services {
        at: listener.local_addr().expect("its address"),
        asked: Mutex::default(),
        is_away: AtomicBool::default(),
        gate: Mutex::default(),
    });
    let own = Arc::clone(&services);
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let (stream, own) = (stream.expect("a connection"), Arc::clone(&own));
            std::thread::spawn(move || own.answer(stream));
        }
    });
    services
}

impl Services {
    fn answer(&self, mut stream: TcpStream) {
        let mut buffer = [0u8; 4096];
        let read = stream.read(&mut buffer).unwrap_or(0);
        let head = String::from_utf8_lossy(&buffer[..read]).to_string();
        let path = head.split(' ').nth(1).unwrap_or_default().to_string();
        self.asked.lock().expect("kept").push(path.clone());
        let place = json!({ "name": "Oslo", "country": "Norway", "admin1": null, "latitude": 59.9, "longitude": 10.7, "timezone": "Europe/Oslo" });
        let is_there = !self.is_away.load(Ordering::SeqCst);
        let body = match path.split('?').next().unwrap_or_default() {
            "/v1/search" => Some(json!({ "results": [place] }).to_string()),
            "/v1/forecast" if path.contains(&format!("latitude={BERGEN}")) => {
                drop(self.gate.lock());
                Some(forecast(8.5).to_string())
            }
            "/v1/forecast" => Some(forecast(21.5).to_string()),
            p if is_there && p == format!("/{LINK_KEY}/basic.ics") => Some(calendar("Standup")),
            p if is_there && p == format!("/{OTHER_KEY}/basic.ics") => Some(calendar("Review")),
            _ => None,
        };
        let status = body.as_ref().map_or("404 Not Found", |_| "200 OK");
        let body = body.unwrap_or_default();
        let length = body.len();
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
        );
        let _ = stream.write_all(answer.as_bytes());
    }
}

/// In the place of OBS: lets in who has the password, and keeps what each one answered.
pub fn obs() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = listener.local_addr().expect("its address");
    listener.set_nonblocking(true).expect("set");
    let answers = Arc::new(Mutex::new(Vec::new()));
    let all = Arc::clone(&answers);
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime");
        runtime.block_on(async move {
            let listener = tokio::net::TcpListener::from_std(listener).expect("a listener");
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(one_obs(stream, Arc::clone(&all)));
            }
        });
    });
    (format!("http://{at}"), answers)
}

async fn one_obs(stream: tokio::net::TcpStream, answers: Arc<Mutex<Vec<String>>>) {
    let Ok(mut socket) = tokio_tungstenite::accept_async(stream).await else {
        return;
    };
    let hello =
        json!({ "op": 0, "d": { "authentication": { "salt": "salt", "challenge": "challenge" } } });
    let _ = socket.send(Message::text(hello.to_string())).await;
    let Some(Ok(Message::Text(identify))) = socket.next().await else {
        return;
    };
    let identify: Value = serde_json::from_str(&identify).expect("JSON");
    let answer = identify["d"]["authentication"].as_str().unwrap_or_default();
    answers.lock().expect("kept").push(answer.to_string());
    if answer != ANSWER {
        let wrong = CloseFrame {
            code: 4009.into(),
            reason: "".into(),
        };
        let _ = socket.close(Some(wrong)).await;
        return;
    }
    let identified = json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } });
    let _ = socket.send(Message::text(identified.to_string())).await;
    while let Some(Ok(_)) = socket.next().await {}
}
