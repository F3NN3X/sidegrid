//! Against a network that is made up: no echo leaves this PC.
use super::ways::Asked;
use super::*;
use crate::{Recorder, start};
use std::sync::Mutex;

const ROUTER: Ipv4Addr = Ipv4Addr::new(192, 0, 2, 1);

struct MadeUp {
    way: Mutex<Option<Way>>,
    /// Who answers: the router, a second one at home, the provider, and all behind it by echo and by connecting.
    says: Mutex<[bool; 5]>,
    has_ipv6: Mutex<bool>,
    asked: Mutex<usize>,
}

impl Ways for MadeUp {
    fn way(&self, _to: Ipv4Addr) -> Option<Way> {
        *self.way.lock().expect("held")
    }

    fn has_ipv6(&self) -> bool {
        *self.has_ipv6.lock().expect("held")
    }

    fn echo(&self, to: Ipv4Addr, hops: u8) -> Asked<Answer> {
        *self.asked.lock().expect("held") += 1;
        let says = *self.says.lock().expect("held");
        let (from, is_there, says) = match (to == ROUTER, hops) {
            (true, _) => (ROUTER, true, says[0]),
            (_, 1) => (Ipv4Addr::new(100, 64, 0, 1), false, says[2]),
            (_, 2) => (Ipv4Addr::new(10, 0, 0, 1), false, says[1]),
            (_, 3) => (Ipv4Addr::new(100, 64, 0, 1), false, says[2]),
            _ => (to, true, says[3]),
        };
        let ms = 7.0;
        Box::pin(async move { says.then_some(Answer { from, is_there, ms }) })
    }

    fn connect(&self, _to: SocketAddr) -> Asked<f64> {
        let says = self.says.lock().expect("held")[4];
        Box::pin(async move { says.then_some(9.0) })
    }
}

#[test]
fn before_it_looked_it_doesnt_say_that_there_is_no_network() {
    let all = Known::default().readings();
    let of = |id: &str| {
        all.iter()
            .find(|one| one.name == id)
            .map(|one| one.value.clone())
    };
    assert_eq!(of("internet.state"), Some(json!("waiting")));
    assert_eq!(of("internet.parts").expect("a list")[0]["state"], "waiting");
}

#[tokio::test(start_paused = true)]
async fn it_says_where_the_trouble_is_and_asks_nobody_unless_somebody_looks() {
    let way = Way {
        adapter: 1,
        router: Some(ROUTER),
        is_vpn: false,
    };
    let made_up = Arc::new(MadeUp {
        way: Mutex::new(Some(way)),
        says: Mutex::new([true; 5]),
        has_ipv6: Mutex::default(),
        asked: Mutex::default(),
    });
    let host = Arc::new(Recorder::new());
    host.want_only(&["cpu.load"]);
    let running = start(Arc::new(Internet(made_up.clone())), host.clone());
    let wait = async |seconds| tokio::time::sleep(Duration::from_secs(seconds)).await;
    let state = || host.values()["internet.state"].clone();
    let of = |at: usize| host.values()["internet.parts"][at]["state"].clone();
    let says = |all: [bool; 5]| *made_up.says.lock().expect("held") = all;
    wait(30).await;
    assert_eq!(*made_up.asked.lock().expect("held"), 0);
    assert!(host.values().is_empty());

    host.want_only(&["internet.*"]);
    wait(60).await;
    assert_eq!(state(), "ok");
    assert_eq!(
        (of(0), of(1), of(2), of(3)),
        (json!("ok"), json!("ok"), json!("ok"), json!("ok"))
    );
    assert_eq!(host.values()["internet.lost"], json!(0));
    says([true, true, false, false, false]);
    wait(12).await;
    assert_eq!((state(), of(1)), (json!("provider-gone"), json!("ok")));
    says([false; 5]);
    wait(12).await;
    assert_eq!(state(), "router-gone");

    // Another network, where nobody answers echoes: connecting still says that the internet is there.
    says([false, false, false, false, true]);
    *made_up.way.lock().expect("held") = Some(Way { adapter: 2, ..way });
    wait(60).await;
    assert_eq!(
        (state(), of(1), of(2)),
        (json!("ok"), json!("silent"), json!("silent"))
    );
    assert_eq!(host.values()["internet.lost"], Value::Null);

    // All of it was away for a minute, and is back: how much is lost is known again.
    says([true; 5]);
    *made_up.way.lock().expect("held") = Some(way);
    wait(60).await;
    says([false; 5]);
    wait(2 * 9).await;
    assert_eq!(state(), "router-gone");
    says([true; 5]);
    wait(100).await;
    assert_eq!(
        (state(), host.values()["internet.lost"].clone()),
        (json!("ok"), json!(0))
    );

    // Dialed by this PC: no router, and the provider comes first.
    *made_up.way.lock().expect("held") = Some(Way {
        adapter: 4,
        router: None,
        ..way
    });
    wait(20).await;
    assert_eq!(
        (state(), of(1), of(2), of(3)),
        (json!("ok"), json!("silent"), json!("ok"), json!("ok"))
    );

    // On a VPN neither its next stop nor its first answer is called a router or a provider.
    *made_up.way.lock().expect("held") = Some(Way {
        adapter: 3,
        is_vpn: true,
        ..way
    });
    wait(20).await;
    assert_eq!(
        (state(), of(1), of(2), of(3)),
        (json!("vpn-ok"), json!("vpn"), json!("vpn"), json!("ok"))
    );
    says([false; 5]);
    wait(20).await;
    assert_eq!(state(), "vpn-gone");

    *made_up.has_ipv6.lock().expect("held") = true;
    *made_up.way.lock().expect("held") = None;
    wait(4).await;
    assert_eq!((state(), of(0)), (json!("ipv6"), json!("ok")));
    *made_up.has_ipv6.lock().expect("held") = false;

    *made_up.way.lock().expect("held") = None;
    wait(4).await;
    assert_eq!((state(), of(0)), (json!("link"), json!("off")));
    running.stop().await;
    let all = format!("{:?} {:?} {:?}", host.values(), host.log(), host.states());
    assert!(
        !all.contains("192.0.2") && !all.contains("1.1.1.1"),
        "{all}"
    );
}
