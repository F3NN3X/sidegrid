//! A key goes only to the host it is for, whatever that host answers, whatever its name leads to, and whoever says to be it.
use super::service::{Ask, Sent};
use super::tests::{reply, serve};
use super::*;
use rustls::ServerConfig;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;

const KEY: &str = "key-that-goes-nowhere-else";
const OWN: (&[u8], &[u8]) = (
    include_bytes!("tests/own.der"),
    include_bytes!("tests/own-key.der"),
);
const OTHER: (&[u8], &[u8]) = (
    include_bytes!("tests/other.der"),
    include_bytes!("tests/other-key.der"),
);

fn ask<'a>(url: &str, headers: &'a [(&'a str, &'a str)]) -> Ask<'a> {
    Ask {
        reach: Reach::Typed,
        headers,
        ..Ask::of(Url::parse(url).expect("an address"))
    }
}

#[tokio::test]
async fn a_key_follows_no_redirect_and_a_command_is_sent_once() {
    let net = Net::relaxed();
    let (other, seen) = serve(vec![reply("200 OK", "", "caught")]).await;
    for status in [
        "301 Moved",
        "302 Found",
        "307 Temporary",
        "308 Permanent",
        "300 Many",
    ] {
        let to = format!("Location: {other}\r\n");
        let (url, own) = serve(vec![reply(status, &to, "")]).await;
        let headers = [("X-Key", KEY)];
        let sent = Some(Sent::Json("POST", None));
        let sent = if status.starts_with("307") {
            sent
        } else {
            None
        };
        let done = net
            .service(&Ask {
                sent,
                ..ask(url.as_str(), &headers)
            })
            .await;
        let why = done.err().expect("it isn't followed").plain();
        assert!(why.contains("Redirect blocked"), "{why}");
        assert!(own.lock().unwrap()[0].contains(KEY));
    }
    assert!(seen.lock().unwrap().is_empty(), "nothing went there");
}

/// A plugin can make up any number of paths, and each can be as long as an address may be.
#[tokio::test]
async fn who_asks_at_its_own_pace_leaves_no_address_behind() {
    let net = Net::relaxed();
    let (url, seen) = serve(vec![reply("500 Oops", "", ""), reply("500 Oops", "", "")]).await;
    for path in ["one", "two?q=lantern7713"] {
        let url = url.join(path).unwrap();
        let done = net.service(&ask(url.as_str(), &[])).await;
        assert!(matches!(done.err(), Some(Fail::Error(_))));
    }
    assert_eq!(seen.lock().unwrap().len(), 2);
    assert!(net.spots.lock().unwrap().is_empty());
    // What somebody looks for isn't noted either.
    assert!(!super::pace::holds("lantern7713"));
}

/// One that never comes holds nothing else of the same server, unless that has asked to wait.
#[tokio::test]
async fn what_is_asked_aside_holds_nobody() {
    let net = Net::relaxed();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let own = Arc::clone(&net);
    let (to, (came, comes)) = (url.clone(), tokio::sync::oneshot::channel());
    let never = tokio::spawn(async move {
        let aside = Ask {
            whose: Some("a"),
            aside: true,
            ..ask(&to, &[])
        };
        own.stream(&aside).await.is_ok()
    });
    tokio::spawn(async move {
        let first = listener.accept().await.unwrap();
        let _ = came.send(());
        let (mut stream, _) = listener.accept().await.unwrap();
        let _ = stream.read(&mut [0u8; 4096]).await;
        let _ = stream.write_all(reply("200 OK", "", "in").as_bytes()).await;
        drop(first);
    });
    comes.await.unwrap();
    let own = Ask {
        whose: Some("a"),
        ..ask(&url, &[])
    };
    let done = tokio::time::timeout(Duration::from_secs(5), net.service(&own)).await;
    assert_eq!(done.expect("it waits for nobody").unwrap().body, b"in");
    never.abort();
}

/// What was sent before a service asked to wait, and is answered after that, says nothing of the wait.
#[tokio::test]
async fn a_wait_that_a_service_asked_for_stays_whatever_is_answered_after_it() {
    for late in [
        reply("200 OK", "", "in"),
        reply("429 Many", "Retry-After: 30\r\n", ""),
    ] {
        let net = Net::relaxed();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let (own, to) = (Arc::clone(&net), url.clone());
        let command = tokio::spawn(async move {
            let aside = Ask {
                aside: true,
                ..ask(&to, &[])
            };
            own.service(&aside).await.is_ok()
        });
        let (mut first, _) = listener.accept().await.unwrap();
        let _ = first.read(&mut [0u8; 4096]).await;
        let poll = ask(&url, &[]);
        let (_, refused) = tokio::join!(
            async {
                let (mut second, _) = listener.accept().await.unwrap();
                let _ = second.read(&mut [0u8; 4096]).await;
                let wait = reply("429 Many", "Retry-After: 600\r\n", "");
                let _ = second.write_all(wait.as_bytes()).await;
            },
            net.service(&poll)
        );
        assert!(matches!(refused.err(), Some(Fail::Error(_))));
        let _ = first.write_all(late.as_bytes()).await;
        assert_eq!(command.await.unwrap(), late.contains("200"));
        let Some(Fail::Wait(left)) = net.service(&poll).await.err() else {
            panic!("it was asked again");
        };
        assert!(left.asked && left.time > Duration::from_secs(500));
    }
}

/// On the internet nobody is asked about a certificate, and a yes to one counts for nothing.
#[tokio::test]
async fn a_certificate_is_accepted_only_on_the_own_network() {
    let net = Net::build(false).unwrap();
    let all =
        |ips: &[&str]| net.is_own(&ips.iter().map(|ip| ip.parse().unwrap()).collect::<Vec<_>>());
    assert!(all(&["192.168.1.10", "fd12::1", "100.64.0.1", "fe80::1"]));
    assert!(!all(&["192.168.1.10", "93.184.216.34"]) && !all(&["2606:4700::1"]));
    // Of one that has both, only what is near is asked, so nobody elsewhere can show that certificate.
    let mut both = ["93.184.216.34", "192.168.1.10", "2606:4700::1"]
        .map(|ip| ip.parse().unwrap())
        .to_vec();
    net.nearest(&mut both);
    assert_eq!(both, ["192.168.1.10".parse::<IpAddr>().unwrap()]);
    let own = service::not_trusted("sha256:00".into(), true);
    assert_eq!(own, Fail::Certificate("sha256:00".into()));
    let other = service::not_trusted("sha256:00".into(), false).plain();
    assert!(other.contains("Invalid certificate"), "{other}");
}

/// The rules as they are for everybody, with names that lead where the test says.
#[tokio::test]
async fn a_name_that_turns_private_after_the_first_lookup_is_not_asked() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let net = Net::build(false).unwrap();
    let ip = |s: &str| s.parse::<IpAddr>().unwrap();
    let url = Url::parse(&format!("https://fixed.example:{port}/api")).unwrap();
    for private in ["127.0.0.1", "192.168.1.10", "::ffff:127.0.0.1"] {
        let answers = vec![vec![ip("93.184.216.34")], vec![ip(private)]];
        let known = HashMap::from([("fixed.example".to_string(), answers)]);
        *net.names.lock().unwrap() = known;
        assert!(net.allow(&url, Reach::Public).await.is_ok());
        let headers = [("X-Key", KEY)];
        let done = net
            .service(&Ask {
                headers: &headers,
                ..Ask::of(url.clone())
            })
            .await;
        assert!(matches!(done.err(), Some(Fail::Refused(_))), "{private}");
    }
    let came = tokio::time::timeout(Duration::from_millis(50), listener.accept()).await;
    assert!(came.is_err(), "nobody was asked");
}

fn crypto() -> Arc<rustls::crypto::CryptoProvider> {
    let provider = rustls::crypto::CryptoProvider::get_default();
    Arc::clone(provider.expect("the client chose one"))
}

/// A server with this certificate. What it is told once somebody trusts it comes back as text.
async fn secure(own: (&'static [u8], &'static [u8])) -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("https://{}/api", listener.local_addr().unwrap());
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(own.1));
    let config = ServerConfig::builder_with_provider(crypto())
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth();
    let config = config.with_single_cert(vec![CertificateDer::from(own.0)], key);
    let tls = TlsAcceptor::from(Arc::new(config.unwrap()));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let kept = Arc::clone(&seen);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let Ok(mut stream) = tls.accept(stream).await else {
                continue;
            };
            let mut buffer = [0u8; 4096];
            let n = stream.read(&mut buffer).await.unwrap_or(0);
            let text = String::from_utf8_lossy(&buffer[..n]).to_string();
            kept.lock().unwrap().push(text);
            let _ = stream.write_all(reply("200 OK", "", "in").as_bytes()).await;
            let _ = stream.shutdown().await;
        }
    });
    (at, seen)
}

#[tokio::test]
async fn a_certificate_of_its_own_is_taken_once_accepted_and_then_no_other() {
    let net = Net::relaxed();
    let (own, seen) = secure(OWN).await;
    let (other, never) = secure(OTHER).await;
    let headers = [("X-Key", KEY)];
    let to = |url: &str, certificate| {
        let url = url.to_string();
        let (net, headers) = (&net, &headers);
        async move {
            let ask = Ask {
                certificate,
                ..ask(&url, headers)
            };
            net.service(&ask).await.map(|said| said.body)
        }
    };
    let Err(Fail::Certificate(shown)) = to(&own, None).await else {
        panic!("it isn't known yet");
    };
    assert!(certificate::is_fingerprint(&shown), "{shown}");
    assert!(seen.lock().unwrap().is_empty(), "it was told nothing");
    let accepted = to(&own, Some(&shown)).await;
    assert_eq!(accepted.expect("accepted"), b"in");
    assert!(seen.lock().unwrap()[0].contains(KEY));

    // Another server in its place, with a certificate that says the same of itself.
    let Err(Fail::Certificate(another)) = to(&other, Some(&shown)).await else {
        panic!("it is another one");
    };
    assert!(another != shown && never.lock().unwrap().is_empty());
}
