//! Ping against a listener of our own, and against made-up ways out for what can't be had here.
use super::*;
use crate::{Recorder, start};
use serde_json::json;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// A network whose names and hosts are switched on and off.
#[derive(Default)]
struct MadeUp {
    is_off: AtomicBool,
    is_cut: AtomicBool,
    tried: AtomicUsize,
}

type Asked<'a, T> = Pin<Box<dyn Future<Output = io::Result<T>> + Send + 'a>>;

impl Ways for MadeUp {
    fn look_up<'a>(&'a self, host: &'a str) -> Asked<'a, Vec<IpAddr>> {
        let is_known = host == "nas.example" && !self.is_cut.load(Ordering::SeqCst);
        let is_slow = host == "slow.example";
        Box::pin(async move {
            if is_slow {
                std::future::pending::<()>().await;
            }
            if is_known {
                return Ok(vec![[192, 0, 2, 7].into()]);
            }
            Err(io::Error::from_raw_os_error(11001))
        })
    }

    fn connect(&self, _to: SocketAddr) -> Asked<'_, ()> {
        self.tried.fetch_add(1, Ordering::SeqCst);
        Box::pin(async {
            tokio::time::sleep(Duration::from_millis(12)).await;
            if self.is_off.load(Ordering::SeqCst) {
                std::future::pending::<()>().await;
            }
            Ok(())
        })
    }

    fn leads_to(&self, _to: IpAddr) -> bool {
        !self.is_cut.load(Ordering::SeqCst)
    }
}

fn host(id: &str, name: &str) -> Connection {
    Connection::new(id, id).with_field("host", name)
}

#[tokio::test]
async fn a_listener_answers_and_a_closed_port_does_not() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("an address").port();
    let there = host("a", "127.0.0.1").with_field("port", port);
    assert_eq!(attempt(&there).await, Ok(()));
    // This name has two addresses, and nothing listens on the other one.
    let named = host("a", "localhost").with_field("port", port);
    assert_eq!(attempt(&named).await, Ok(()));
    drop(listener);
    assert_eq!(attempt(&there).await, Err(say(Said::Nothing).into()));
    let typed = host("a", "http://127.0.0.1/path");
    assert_eq!(attempt(&typed).await, Err(NO_HOST.into()));
}

#[tokio::test(start_paused = true)]
async fn no_name_no_answer_and_no_network_are_told_apart_and_sleep_is_no_outage() {
    let recorder = Arc::new(Recorder::new());
    recorder.set_connections(
        "ping",
        vec![
            host("nas", "nas.example"),
            host("other", "nobody.example"),
            host("slow", "slow.example"),
        ],
    );
    let ways = Arc::new(MadeUp::default());
    let running = start(Arc::new(Ping(Arc::clone(&ways))), recorder.clone());
    let wait = |seconds| tokio::time::sleep(Duration::from_secs(seconds));
    let value = |name: &str| recorder.values()[name].clone();
    wait(8).await;
    assert_eq!(
        (value("ping.state"), value("ping.nas.ms")),
        (json!("ok"), json!(12))
    );
    assert_eq!(value("ping.other.state"), json!("not-found"));
    assert_eq!(value("ping.slow.state"), json!("not-found"));

    ways.is_off.store(true, Ordering::SeqCst);
    wait(10).await;
    assert_eq!(
        (value("ping.state"), value("ping.ms")),
        (json!("no-answer"), json!(null))
    );
    let lost = value("ping.lost").as_f64().expect("a number");
    assert!(lost > 0.0);

    // Without a network nobody can say anything of the host: it isn't lost, and the name isn't gone.
    ways.is_cut.store(true, Ordering::SeqCst);
    wait(30).await;
    assert_eq!(value("ping.state"), json!("no-network"));
    assert_eq!(value("ping.other.state"), json!("no-network"));
    assert_eq!(value("ping.lost").as_f64(), Some(lost));

    // The PC sleeps an hour, and the network needs some seconds to come back.
    ways.is_cut.store(false, Ordering::SeqCst);
    tokio::time::advance(Duration::from_secs(3600)).await;
    wait(12).await;
    assert_eq!(
        (value("ping.state"), value("ping.lost")),
        (json!("waiting"), json!(null))
    );
    ways.is_off.store(false, Ordering::SeqCst);
    wait(6).await;
    assert_eq!(
        (value("ping.state"), value("ping.lost")),
        (json!("ok"), json!(0))
    );

    // Nobody looks: nothing is tried.
    recorder.set_wanted(false);
    wait(2).await;
    let tried = ways.tried.load(Ordering::SeqCst);
    wait(60).await;
    assert_eq!(ways.tried.load(Ordering::SeqCst), tried);
    running.stop().await;
    assert_eq!(recorder.log(), Vec::<String>::new());
}
