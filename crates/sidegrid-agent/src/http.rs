//! One question to the server on this PC, and its answer. It gives up when the time is over, and never says why.
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// Whoever listens on this PC takes a connection at once. When nobody does, Windows tries for two seconds.
const CONNECT: Duration = Duration::from_millis(200);
/// An answer is never larger.
const MOST: usize = 16 * 1024;
/// The header that shows who the program is.
pub const PROOF: &str = "x-sidegrid-hook";

pub fn ask(port: u16, path: &str, proof: &str, body: &[u8], within: Duration) -> Option<Vec<u8>> {
    let end = Instant::now() + within;
    let left = || end.checked_duration_since(Instant::now());
    let server = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&server, CONNECT.min(left()?)).ok()?;
    stream.set_write_timeout(left()).ok()?;
    let length = body.len();
    // HTTP/1.0, so the answer comes in one piece and ends with the connection.
    let head = format!(
        "POST {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
         {PROOF}: {proof}\r\nContent-Length: {length}\r\n\r\n"
    );
    stream.write_all(&[head.as_bytes(), body].concat()).ok()?;
    let mut answer = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        stream.set_read_timeout(Some(left()?)).ok()?;
        match stream.read(&mut buffer).ok()? {
            0 => return body_of(&answer),
            read if answer.len() + read > MOST => return None,
            read => answer.extend_from_slice(&buffer[..read]),
        }
    }
}

/// None when it didn't go well.
fn body_of(answer: &[u8]) -> Option<Vec<u8>> {
    let end = answer.windows(4).position(|w| w == b"\r\n\r\n")?;
    let mut words = answer[..end].split(|b| *b == b' ');
    (words.nth(1)? == b"200").then(|| answer[end + 4..].to_vec())
}
