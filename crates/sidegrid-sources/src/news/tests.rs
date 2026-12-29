use super::*;
use crate::{Recorder, start};
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// A server that says one feed, and 304 to whoever has it. Gives its address and what it was asked.
async fn server() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("listens");
    let address = format!(
        "http://{}/feed?key=private",
        listener.local_addr().expect("one")
    );
    let asked = Arc::new(Mutex::new(Vec::new()));
    let own = Arc::clone(&asked);
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let mut buffer = vec![0; 4096];
            let read = stream.read(&mut buffer).await.unwrap_or(0);
            let said = String::from_utf8_lossy(&buffer[..read]).to_lowercase();
            let is_known = said.contains("if-none-match: \"one\"");
            own.lock().expect("held").push(said);
            let body = "<rss><channel><title>Harbour Post</title><item><title>Boats are back</title>\
                <link>https://example.com/boats</link></item></channel></rss>";
            let head = "etag: \"one\"\r\nconnection: close\r\n";
            let answer = if is_known {
                format!("HTTP/1.1 304 Not Modified\r\n{head}\r\n")
            } else {
                format!(
                    "HTTP/1.1 200 OK\r\n{head}content-length: {}\r\n\r\n{body}",
                    body.len()
                )
            };
            let _ = stream.write_all(answer.as_bytes()).await;
        }
    });
    (address, asked)
}

#[tokio::test]
async fn a_feed_is_asked_when_somebody_looks_or_saves_and_its_address_is_told_to_nobody() {
    let (address, asked) = server().await;
    let of = |saves| {
        let mut one = Connection::new("post", "News").with_address(&address);
        one.saves = saves;
        vec![one]
    };
    let host = Arc::new(Recorder::new());
    host.set_wanted(false);
    host.set_connections("news", of(0));
    let running = start(Arc::new(News(Some(Net::relaxed()))), host.clone());
    let count = || asked.lock().expect("held").len();
    let until = async |most: usize| {
        for _ in 0..100 {
            if count() >= most {
                break;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    };
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!((count(), &host.values()["news.list"]), (0, &Value::Null));

    host.set_wanted(true);
    until(1).await;
    let list = host.values()["news.list"].clone();
    assert_eq!(
        (&list[0]["title"], &list[0]["source"]),
        (&json!("Boats are back"), &json!("Harbour Post"))
    );
    assert_eq!(count(), 1);
    // Saved again it is asked again, and says that nothing is new.
    host.set_connections("news", of(1));
    until(2).await;
    assert!(asked.lock().expect("held")[1].contains("if-none-match: \"one\""));
    assert_eq!(host.values()["news.list"], list);
    running.stop().await;
    let all = format!(
        "{:?}{:?}{:?}{:?}",
        host.values(),
        host.log(),
        host.states(),
        host.connection_states()
    );
    assert!(
        !all.contains("private") && !all.contains("example.com") && !all.contains("127.0.0.1"),
        "{all}"
    );
}

#[test]
fn an_article_of_two_feeds_is_marked_the_second_time_and_an_old_answer_is_no_new_one() {
    let entry = |id: &str, link: u64, at: i64| Entry {
        id: id.into(),
        link: Some(link),
        title: id.into(),
        text: None,
        at: Some(at),
    };
    let paper = |id: &str, entries: Vec<Entry>| {
        let mut paper = Paper::new(Connection::new(id, id), false);
        paper.feed = Some(feed::Feed {
            name: None,
            entries,
        });
        paper
    };
    let mut papers = [
        paper("a", vec![entry("one", 1, 5), entry("two", 2, 9)]),
        paper("b", vec![entry("three", 1, 7)]),
    ];
    let all = rows(&papers);
    let of = |at: usize| (all[at]["title"].clone(), all[at]["again"].clone());
    assert_eq!(of(0), (json!("two"), json!(false)));
    assert_eq!(of(1), (json!("three"), json!(false)));
    assert_eq!(of(2), (json!("one"), json!(true)));
    // Each entry of a status page leads to the same page.
    let of_status = |id| paper(id, vec![entry("up", 5, 2), entry("down", 5, 1)]);
    let status = rows(&[of_status("c"), of_status("d")]);
    assert_eq!(
        (&status[0]["again"], &status[1]["again"]),
        (&json!(false), &json!(false))
    );
    papers[0].why = Some("gone".into());
    assert!(is_alive(&papers));
    papers[1].why = Some("gone".into());
    assert!(!is_alive(&papers));
}
