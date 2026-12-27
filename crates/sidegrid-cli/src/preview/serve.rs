//! The little server of the preview. It listens on this PC only, answers only who asks for it by its own address, and reads no file for an
//! address: there is a page, what it is told, and the drawings by number.
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

/// So many are answered at once. A page has one waiting, and one for each drawing.
const AT_ONCE: usize = 64;
/// What stands before the body of a request, and the body, are never longer.
const HEAD: u64 = 16 * 1024;
const BODY: usize = 4 * 1024 * 1024;
/// How long somebody may take to say what they want, and to take the answer.
const PATIENCE: Duration = Duration::from_secs(10);

pub struct Asked {
    pub is_post: bool,
    pub path: String,
    pub query: String,
    pub body: Vec<u8>,
}

pub struct Answer {
    pub kind: &'static str,
    /// What the page may do.
    pub rules: &'static str,
    pub body: Vec<u8>,
}

/// Answers from now on, on threads of its own. Where it is.
pub fn begin(
    port: u16,
    answer: impl Fn(Asked) -> Option<Answer> + Send + Sync + 'static,
) -> io::Result<SocketAddr> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
    let at = listener.local_addr()?;
    let (answer, busy) = (Arc::new(answer), Arc::new(AtomicUsize::new(0)));
    thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            if busy.fetch_add(1, Ordering::SeqCst) >= AT_ONCE {
                busy.fetch_sub(1, Ordering::SeqCst);
                continue;
            }
            let (answer, busy) = (Arc::clone(&answer), Arc::clone(&busy));
            thread::spawn(move || {
                let _ = serve(&stream, at, &*answer);
                busy.fetch_sub(1, Ordering::SeqCst);
            });
        }
    });
    Ok(at)
}

fn serve(
    stream: &TcpStream,
    at: SocketAddr,
    answer: &dyn Fn(Asked) -> Option<Answer>,
) -> io::Result<()> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let (status, said) = match read(stream, at)? {
        Ok(asked) => match answer(asked) {
            Some(said) => ("200 OK", said),
            None => ("404 Not Found", nothing()),
        },
        Err(status) => (status, nothing()),
    };
    let mut out = stream;
    write!(
        out,
        "HTTP/1.1 {status}\r\nContent-Type: {}\r\nContent-Length: {}\r\nContent-Security-Policy: {}\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        said.kind,
        said.body.len(),
        said.rules
    )?;
    out.write_all(&said.body)
}

fn nothing() -> Answer {
    Answer {
        kind: "text/plain",
        rules: "default-src 'none'",
        body: Vec::new(),
    }
}

/// What is asked, or the status that says why it isn't answered.
fn read(stream: &TcpStream, at: SocketAddr) -> io::Result<Result<Asked, &'static str>> {
    const BAD: Result<Asked, &str> = Err("400 Bad Request");
    let mut reader = BufReader::new(stream);
    let mut head = (&mut reader).take(HEAD);
    let mut lines = Vec::new();
    loop {
        let mut line = String::new();
        if head.read_line(&mut line)? == 0 {
            return Ok(BAD);
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        lines.push(line.to_string());
    }
    let mut first = lines.first().map_or("", String::as_str).split(' ');
    let (method, address) = (first.next().unwrap_or(""), first.next().unwrap_or(""));
    let header = |name: &str| {
        let mut all = lines.iter().skip(1).filter_map(|line| line.split_once(':'));
        let found = all.find(|(own, _)| own.eq_ignore_ascii_case(name));
        found.map(|(_, value)| value.trim())
    };
    // A page of the internet can give its own name this address. It then asks for that name, and isn't answered.
    let port = at.port();
    let is_ours = |host: &str| {
        // A browser leaves the usual port away.
        let (name, own) = host.split_once(':').unwrap_or((host, "80"));
        matches!(name, "127.0.0.1" | "localhost") && own == port.to_string()
    };
    if !header("host").is_some_and(is_ours) {
        return Ok(Err("403 Forbidden"));
    }
    let is_post = method == "POST";
    if !is_post && method != "GET" {
        return Ok(Err("405 Method Not Allowed"));
    }
    let origin = header("origin").and_then(|origin| origin.strip_prefix("http://"));
    if is_post && !origin.is_some_and(is_ours) {
        return Ok(Err("403 Forbidden"));
    }
    let length = header("content-length").map_or(Some(0), |n| n.parse::<usize>().ok());
    let Some(length) = length.filter(|n| *n <= BODY) else {
        return Ok(BAD);
    };
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let (path, query) = address.split_once('?').unwrap_or((address, ""));
    Ok(Ok(Asked {
        is_post,
        path: path.to_string(),
        query: query.to_string(),
        body,
    }))
}
