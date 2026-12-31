//! The way out against a stand-in server on this PC (the only thing a test may reach), and the rules about addresses.
use super::service::Ask;
use super::*;
use flate2::Compression;
use flate2::write::GzEncoder;
use std::io::Write;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

pub(super) fn ask<'a>(url: &str, headers: &'a [(&'a str, &'a str)]) -> Ask<'a> {
    Ask {
        reach: Reach::Typed,
        headers,
        ..Ask::of(Url::parse(url).expect("an address"))
    }
}

/// Answers each request with the next of `answers` (a whole response each); the requests it got come back as text.
pub(super) async fn serve<A>(answers: Vec<A>) -> (Url, Arc<Mutex<Vec<String>>>)
where
    A: AsRef<[u8]> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!(
        "http://127.0.0.1:{}/",
        listener.local_addr().unwrap().port()
    ))
    .unwrap();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = seen.clone();
    tokio::spawn(async move {
        for answer in answers {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut buffer = [0u8; 4096];
            let n = stream.read(&mut buffer).await.unwrap_or(0);
            kept.lock()
                .unwrap()
                .push(String::from_utf8_lossy(&buffer[..n]).to_lowercase());
            let _ = stream.write_all(answer.as_ref()).await;
        }
    });
    (url, seen)
}

pub(super) fn reply(status: &str, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

fn packed(text: &[u8]) -> Vec<u8> {
    let mut all = GzEncoder::new(Vec::new(), Compression::default());
    all.write_all(text).unwrap();
    all.finish().unwrap()
}

/// A `reply` with a packed body.
fn packed_reply(headers: &str, body: &[u8]) -> Vec<u8> {
    let head = format!(
        "HTTP/1.1 200 OK\r\n{headers}Content-Encoding: gzip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    [head.as_bytes(), body].concat()
}

#[test]
fn the_rules_about_addresses() {
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    // Never, for anybody: this PC, nowhere, link-local, the metadata of a cloud, however it is written.
    for never in [
        "127.0.0.1",
        "0.0.0.0",
        "169.254.169.254",
        "169.254.1.1",
        "224.0.0.1",
        "255.255.255.255",
        "100.100.100.200",
        "168.63.129.16",
        "::1",
        "::",
        "fe80::1",
        "ff02::1",
        "fd00:ec2::254",
        "::ffff:127.0.0.1",
        "::ffff:a9fe:a9fe",
        "::7f00:1",
        "64:ff9b::7f00:1",
        "64:ff9b:1::7f00:1",
        "64:ff9b:1::a9fe:a9fe",
        "64:ff9b:1::c0a8:10a",
        "::ffff:0:127.0.0.1",
        "::ffff:0:169.254.169.254",
        "2002:7f00:1::1",
        "2002:a9fe:a9fe::1",
        "2002:c0a8:101::1",
        "fec0::1",
        "2001:0:4136:e378:8000:63bf:3fff:fdd2",
    ] {
        for reach in [Reach::Public, Reach::Typed] {
            assert!(!may_reach(ip(never), reach), "{never}");
        }
    }
    // A home network: for what somebody typed, not for a service.
    for own in [
        "10.1.2.3",
        "172.16.0.1",
        "172.31.255.255",
        "192.168.1.10",
        "100.64.0.1",
        "fd12::1",
        "::ffff:192.168.1.10",
        "::ffff:0:192.168.1.1",
    ] {
        assert!(may_reach(ip(own), Reach::Typed), "{own}");
        assert!(!may_reach(ip(own), Reach::Public), "{own}");
        assert!(is_own_network(ip(own)), "{own}");
    }
    // NAT64: the IPv4 address inside is the one that is judged.
    assert!(may_reach(ip("64:ff9b::5db8:d822"), Reach::Public));
    assert!(!may_reach(ip("64:ff9b::a9fe:a9fe"), Reach::Typed));
    assert!(may_reach(ip("64:ff9b::c0a8:10a"), Reach::Typed));
    assert!(!may_reach(ip("64:ff9b::c0a8:10a"), Reach::Public));
    for out in [
        "93.184.216.34",
        "172.32.0.1",
        "100.128.0.1",
        "2606:4700::1",
        "2002:5db8:d822::1",
    ] {
        assert!(!is_own_network(ip(out)), "{out}");
        for reach in [Reach::Public, Reach::Typed] {
            assert!(may_reach(ip(out), reach), "{out}");
        }
    }
}

#[tokio::test]
async fn a_service_is_never_asked_by_http_nor_an_address_that_may_not_be_reached() {
    let net = Net::build(false).unwrap();
    let get = |url: &str, reach| {
        let url = Url::parse(url).unwrap();
        let net = &net;
        async move { net.get(&url, reach, "*/*", None, 1000).await }
    };
    assert!(matches!(
        get("http://example.test/a", Reach::Public).await,
        Err(Fail::Refused(_))
    ));
    assert!(matches!(
        get("ftp://example.test/a", Reach::Typed).await,
        Err(Fail::Refused(_))
    ));
    for typed in [
        "http://127.0.0.1:1/",
        "http://[::1]:1/",
        "https://169.254.169.254/latest/meta-data/",
        "http://[::ffff:7f00:1]/",
    ] {
        assert!(
            matches!(get(typed, Reach::Typed).await, Err(Fail::Refused(_))),
            "{typed}"
        );
    }
}

#[tokio::test]
async fn a_kept_copy_is_confirmed_by_the_host_and_too_large_an_answer_is_refused() {
    let net = Net::relaxed();
    let (url, seen) = serve(vec![
        reply(
            "200 OK",
            "ETag: \"v1\"\r\nLast-Modified: Sun, 06 Nov 1994 08:49:37 GMT\r\n",
            "hello",
        ),
        reply("304 Not Modified", "", ""),
        reply("200 OK", "", "much more than ten bytes"),
    ])
    .await;
    let Ok(Answer::New(got)) = net.get(&url, Reach::Public, "text/plain", None, 100).await else {
        panic!("a new answer")
    };
    assert_eq!(got.body, b"hello");
    assert_eq!(got.validators.etag.as_deref(), Some("\"v1\""));
    let Ok(Answer::Same { .. }) = net
        .get(
            &url,
            Reach::Public,
            "text/plain",
            Some(&got.validators),
            100,
        )
        .await
    else {
        panic!("the same")
    };
    let sent = seen.lock().unwrap()[1].clone();
    assert!(
        sent.contains("if-none-match: \"v1\"")
            && sent.contains("if-modified-since: sun, 06 nov 1994"),
        "{sent}"
    );
    assert!(
        sent.contains("user-agent: sidegrid/") && sent.contains("github.com/f3nn3x/sidegrid"),
        "{sent}"
    );
    assert_eq!(
        net.get(&url, Reach::Public, "*/*", None, 10)
            .await
            .unwrap_err(),
        Fail::Error("the answer is too large".into())
    );
}

#[tokio::test]
async fn a_packed_answer_is_read_and_held_to_the_same_limit() {
    let net = Net::relaxed();
    let whole = packed(b"hello");
    let (url, seen) = serve(vec![
        packed_reply("ETag: \"v1-gzip\"\r\n", &whole),
        reply("304 Not Modified", "", "").into_bytes(),
        packed_reply("", &packed(&[0; 100_000])),
        packed_reply("", &whole[..whole.len() - 4]),
        packed_reply("", &[&whole[..], &whole, b"\n"].concat()),
        reply("200 OK", "Content-Encoding: utf-8\r\n", "hello").into_bytes(),
    ])
    .await;
    let get = async |path: &str, known: Option<&Validators>| {
        let url = url.join(path).unwrap();
        net.get(&url, Reach::Typed, "text/calendar", known, 1000)
            .await
    };
    let Ok(Answer::New(got)) = get("/a", None).await else {
        panic!("a new answer")
    };
    assert_eq!(got.body, b"hello");
    assert!(get("/a", Some(&got.validators)).await.is_ok());
    assert_eq!(
        get("/bomb", None).await.unwrap_err(),
        Fail::Error(TOO_LARGE.into())
    );
    assert_eq!(
        get("/cut", None).await.unwrap_err(),
        Fail::Error("the request failed".into())
    );
    for (path, text) in [("/two", "hellohello"), ("/plain", "hello")] {
        let Ok(Answer::New(got)) = get(path, None).await else {
            panic!("a new answer")
        };
        assert_eq!(got.body, text.as_bytes(), "{path}");
    }
    let seen = seen.lock().unwrap();
    assert!(seen[0].contains("accept-encoding: gzip"), "{}", seen[0]);
    assert!(
        seen[1].contains("if-none-match: \"v1-gzip\", \"v1\""),
        "{}",
        seen[1]
    );
}

#[tokio::test]
async fn a_service_reads_a_packed_answer_only_when_it_asked_for_one() {
    let net = Net::relaxed();
    let empty = reply("401 Unauthorized", "Content-Encoding: gzip\r\n", "");
    let (url, seen) = serve(vec![
        packed_reply("", &packed(b"hello")),
        empty.into_bytes(),
        reply("200 OK", "", "hello").into_bytes(),
    ])
    .await;
    let get = async |packed: bool| {
        let ask = Ask {
            packed,
            ..ask(url.as_str(), &[])
        };
        let said = net.service(&ask).await.expect("an answer");
        (said.status, said.body)
    };
    assert_eq!(get(true).await, (200, b"hello".to_vec()));
    assert_eq!(get(true).await, (401, Vec::new()));
    assert_eq!(get(false).await, (200, b"hello".to_vec()));
    let seen = seen.lock().unwrap();
    assert!(seen[0].contains("accept-encoding: gzip"), "{}", seen[0]);
    assert!(!seen[2].contains("accept-encoding"), "{}", seen[2]);
}

#[test]
fn the_rule_about_redirects() {
    let url = |s: &str| Url::parse(s).unwrap();
    let follows = |from: &str, to: &str| may_follow(&url(from), &url(to));
    // By https to the same host: on the same port, or from 80 to 443.
    assert!(follows("https://a.test/x", "https://A.test/y"));
    assert!(follows("http://a.test/x", "https://a.test/x"));
    assert!(follows("http://a.test:80/x", "https://a.test:443/x"));
    assert!(follows("https://a.test:8443/x", "https://a.test:8443/y"));
    // Not to another host, another port, or away from https.
    assert!(!follows("https://a.test/x", "https://b.test/x"));
    assert!(!follows("https://a.test/x", "https://sub.a.test/x"));
    assert!(!follows("https://a.test/x", "https://a.test:8443/x"));
    assert!(!follows("http://a.test:8080/x", "https://a.test/x"));
    assert!(!follows("http://a.test/x", "https://a.test:8443/x"));
    assert!(!follows("https://a.test/x", "http://a.test/x"));
    assert!(!follows("http://a.test/x", "http://a.test/y"));
}

#[tokio::test]
async fn each_failure_waits_longer_and_a_host_that_says_so_is_waited_for_longer_still() {
    let net = Net::relaxed();
    let (url, _) = serve(vec![
        reply("500 Oops", "", ""),
        reply("500 Oops", "", ""),
        reply("500 Oops", "", ""),
    ])
    .await;
    let key = address_key(&url);
    let wait_now = || {
        let spots = net.spots.lock().unwrap();
        spots[&key].not_before.unwrap() - Instant::now()
    };
    let end_wait = || net.spots.lock().unwrap().get_mut(&key).unwrap().not_before = None;
    assert!(net.get(&url, Reach::Typed, "*/*", None, 100).await.is_err());
    assert!(wait_now() > Duration::from_secs(25) && wait_now() <= Duration::from_secs(30));
    // While it lasts nothing is asked.
    assert!(matches!(
        net.get(&url, Reach::Typed, "*/*", None, 100).await,
        Err(Fail::Wait(_))
    ));
    end_wait();
    assert!(net.get(&url, Reach::Typed, "*/*", None, 100).await.is_err());
    assert!(wait_now() > Duration::from_secs(55) && wait_now() <= Duration::from_secs(60));
    end_wait();
    assert!(net.get(&url, Reach::Typed, "*/*", None, 100).await.is_err());
    assert!(wait_now() > Duration::from_secs(115) && wait_now() <= Duration::from_secs(120));
}

#[tokio::test]
async fn a_host_that_says_so_holds_every_address_for_as_long_as_it_asks_but_an_hour_at_most() {
    let net = Net::relaxed();
    let (url, _) = serve(vec![reply("503 Wait", "Retry-After: 7200\r\n", "")]).await;
    assert!(net.get(&url, Reach::Typed, "*/*", None, 100).await.is_err());
    let left = net.hosts.lock().unwrap()[&gate_key(&url)]
        .held
        .not_before
        .unwrap()
        - Instant::now();
    assert!(left > Duration::from_secs(3500) && left <= LONGEST_WAIT);
    // Another address on the same host waits too.
    let other = url.join("/other").unwrap();
    assert!(matches!(
        net.get(&other, Reach::Typed, "*/*", None, 100).await,
        Err(Fail::Wait(_))
    ));
}

#[tokio::test]
async fn one_dead_address_does_not_stop_another_on_the_same_host() {
    let net = Net::relaxed();
    let (url, seen) = serve(vec![
        reply("404 Gone", "", ""),
        reply("200 OK", "", "alive"),
    ])
    .await;
    let dead = url.join("/dead.ics").unwrap();
    let live = url.join("/live.ics").unwrap();
    assert!(
        net.get(&dead, Reach::Typed, "*/*", None, 100)
            .await
            .is_err()
    );
    assert!(matches!(
        net.get(&dead, Reach::Typed, "*/*", None, 100).await,
        Err(Fail::Wait(_))
    ));
    let Ok(Answer::New(got)) = net.get(&live, Reach::Typed, "*/*", None, 100).await else {
        panic!("the other address is asked")
    };
    assert_eq!(got.body, b"alive");
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn no_connection_holds_the_whole_host() {
    let net = Net::relaxed();
    // Nothing listens on a port that was just free.
    let port = {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        listener.local_addr().unwrap().port()
    };
    let a = Url::parse(&format!("http://127.0.0.1:{port}/a")).unwrap();
    let b = Url::parse(&format!("http://127.0.0.1:{port}/b")).unwrap();
    assert!(net.get(&a, Reach::Typed, "*/*", None, 100).await.is_err());
    assert!(matches!(
        net.get(&b, Reach::Typed, "*/*", None, 100).await,
        Err(Fail::Wait(_))
    ));
}

/// A service that is down is never asked more often for it, and the waits without internet make none of its own longer.
#[tokio::test]
async fn only_without_internet_on_this_pc_does_every_wait_end_within_a_minute() {
    let mut net = Net::build(true).unwrap();
    let gone = Url::parse("http://127.0.0.1:1/a").unwrap();
    let waits = async |net: &Net, url: &Url| {
        for origin in net.hosts.lock().unwrap().values_mut() {
            origin.held.not_before = None;
        }
        assert!(net.get(url, Reach::Typed, "*/*", None, 100).await.is_err());
        net.waiting(url).unwrap().as_secs_f32().ceil() as u64
    };
    net.is_offline = || true;
    for _ in 0..6 {
        assert!((30..=60).contains(&waits(&net, &gone).await));
    }
    net.is_offline = || false;
    for longer in [30, 60, 120, 240, 480, 900] {
        assert_eq!(waits(&net, &gone).await, longer);
    }
    // One that answers has internet between, whatever Windows says.
    net.is_offline = || true;
    let (url, _) = serve(vec![reply("503 Wait", "Retry-After: 600\r\n", "")]).await;
    assert!(waits(&net, &url).await > 590);
}

#[tokio::test]
async fn the_connection_goes_only_to_the_addresses_that_were_checked() {
    let net = Net::relaxed();
    let url = Url::parse("http://LocalHost:9/").unwrap();
    net.allow(&url, Reach::Typed).await.unwrap();
    {
        let pinned = net.pinned.0.lock().unwrap();
        let ips = &pinned["localhost"];
        assert!(!ips.is_empty() && ips.iter().all(|ip| ip.is_loopback()));
        // A name that was never looked up is not there to connect to; an address needs no name.
        assert!(!pinned.contains_key("example.test"));
    }
    net.allow(&Url::parse("http://127.0.0.1:9/").unwrap(), Reach::Typed)
        .await
        .unwrap();
    assert_eq!(net.pinned.0.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn what_an_error_says_holds_no_address() {
    let net = Net::relaxed();
    let url = Url::parse("http://127.0.0.1:1/private/secretkey").unwrap();
    let why = net
        .get(&url, Reach::Typed, "*/*", None, 100)
        .await
        .unwrap_err()
        .to_string();
    assert!(
        !why.contains("secretkey") && !why.contains("127.0.0.1"),
        "{why}"
    );
}

#[tokio::test]
async fn after_a_wake_only_a_wait_that_the_host_asked_for_stays() {
    let net = Net::relaxed();
    let gone = reply("500 Oops", "", "");
    let (url, seen) = serve(vec![gone, reply("429 Wait", "Retry-After: 600\r\n", "")]).await;
    let ask = async || {
        let got = net.get(&url, Reach::Typed, "*/*", None, 100).await;
        got.unwrap_err()
    };
    assert!(!matches!(ask().await, Fail::Wait(_)));
    assert!(matches!(ask().await, Fail::Wait(_)));
    net.woke();
    assert!(!matches!(ask().await, Fail::Wait(_)), "it is asked at once");
    net.woke();
    assert!(
        matches!(ask().await, Fail::Wait(_)),
        "not as long as it was asked to wait"
    );
    assert_eq!(seen.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn a_person_waits_only_for_what_the_host_asked_for() {
    let net = Net::relaxed();
    let (url, seen) = serve(vec![
        reply("404 Gone", "", ""),
        reply("404 Gone", "", ""),
        reply("503 Wait", "", ""),
    ])
    .await;
    let began = Instant::now();
    for _ in 0..2 {
        let done = net.get_now(&url, Reach::Typed, "*/*", None, 100).await;
        assert_eq!(done.unwrap_err(), Fail::Error("HTTP 404".into()));
    }
    assert!(began.elapsed() >= pace::APART, "not one after the other");
    // By itself it still waits, and doesn't say for how long.
    let kept = net.get(&url, Reach::Typed, "*/*", None, 100).await;
    let kept = kept.unwrap_err();
    assert!(matches!(kept, Fail::Wait(_)));
    assert!(!kept.plain().contains(|c: char| c.is_ascii_digit()));
    for _ in 0..2 {
        let done = net.get_now(&url, Reach::Typed, "*/*", None, 100).await;
        let say = done.unwrap_err().plain();
        assert_eq!(say, "The server asks to wait. Try again later.");
    }
    assert_eq!(seen.lock().unwrap().len(), 3);
}

#[tokio::test]
async fn by_http_a_typed_address_goes_only_to_the_own_network() {
    let net = Net::build(false).unwrap();
    let allow = async |url: &str| net.allow(&Url::parse(url).unwrap(), Reach::Typed).await;
    for public in [
        "http://203.0.113.7/a.ics",
        "http://[::ffff:cb00:7107]/a.ics",
    ] {
        assert_eq!(allow(public).await.unwrap_err().plain(), OPEN);
    }
    for fine in ["https://203.0.113.7/a.ics", "http://192.168.1.10/a.ics"] {
        assert_eq!(allow(fine).await.map(|_| ()), Ok(()));
    }
}

/// Directly, by a name, by a name that leads elsewhere when it is looked up again, and by a redirect.
#[tokio::test]
async fn nothing_that_anybody_wrote_leads_to_the_own_network() {
    let net = Net::build(false).unwrap();
    let lead = |name: &str, all: &[&[&str]]| {
        let ip = |ip: &&str| ip.parse::<IpAddr>().unwrap();
        let all = all.iter().map(|ips| ips.iter().map(ip).collect());
        net.names
            .lock()
            .unwrap()
            .insert(name.into(), all.collect::<Vec<_>>());
    };
    lead("nas.example", &[&["192.168.1.10"]]);
    lead("both.example", &[&["203.0.113.7", "fd12::1"]]);
    lead("inside.example", &[&["::ffff:10.0.0.1"]]);
    lead("again.example", &[&["203.0.113.7"], &["127.0.0.1"]]);
    let get = async |url: &str| {
        let url = Url::parse(url).unwrap();
        net.get(&url, Reach::Public, "image/*", None, 100).await
    };
    for own in [
        "https://192.168.1.10/a.png",
        "https://[fd12::1]/a.png",
        "https://[::ffff:c0a8:10a]/a.png",
        "https://127.0.0.1/a.png",
        "https://169.254.1.1/a.png",
        "https://nas.example/a.png",
        "https://both.example/a.png",
        "https://inside.example/a.png",
        "https://me:key@203.0.113.7/a.png",
    ] {
        assert!(matches!(get(own).await, Err(Fail::Refused(_))), "{own}");
    }
    // Each step of a redirect looks the name up like this, and goes where that one led.
    let again = Url::parse("https://again.example/a.png").unwrap();
    assert!(net.allow(&again, Reach::Public).await.is_ok());
    assert!(net.allow(&again, Reach::Public).await.is_err());
    let pinned = net.pinned.0.lock().unwrap()["again.example"].clone();
    assert_eq!(pinned, ["203.0.113.7".parse::<IpAddr>().unwrap()]);

    let (net, (url, seen)) = (
        Net::relaxed(),
        serve(vec![reply(
            "302 Found",
            "Location: https://192.168.1.10/a.png\r\n",
            "",
        )])
        .await,
    );
    let sent_on = net.get(&url, Reach::Public, "image/*", None, 100).await;
    assert!(matches!(sent_on, Err(Fail::Error(_))));
    assert_eq!(seen.lock().unwrap().len(), 1);
}
