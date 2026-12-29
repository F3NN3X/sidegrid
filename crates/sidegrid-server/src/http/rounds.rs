//! The ports the server answers at: the one where it is, and for a while those where it was. There it only says where it is now (`gate`), so
//! nobody is left behind who comes late. Then such a port can be another program's, and what is still sent there is good for nothing.
use super::network::Next;
use super::{Shared, gate, limits, table};
use crate::listen::{Listeners, Way};
use crate::log;
use crate::secure::is_tried_here;
use crate::stop::Stop;
use axum::Router;
use axum::extract::Extension;
use axum::http::HeaderMap;
use axum::middleware::from_fn_with_state;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep_until};

/// How long a port is kept after the server went to another one. A page that lost its connection tries again within 4 s.
const FOLLOW: Duration = Duration::from_secs(10);

/// One port, with its own listeners. It ends with the server, or when it is given up.
struct Round {
    port: u16,
    /// When it is given up. None: the server is there.
    until: Option<Instant>,
    stop: Stop,
    done: JoinHandle<()>,
}

/// The next one that is asked for. The server never goes without whoever tells it.
async fn heard(next: &mut Option<UnboundedReceiver<Next>>) -> Next {
    if let Some(next) = next
        && let Some(next) = next.recv().await
    {
        return next;
    }
    std::future::pending().await
}

async fn over(rounds: &[Round]) {
    match rounds.iter().filter_map(|round| round.until).min() {
        Some(until) => sleep_until(until).await,
        None => std::future::pending().await,
    }
}

/// Gives up the ports whose time is over.
async fn give_up(rounds: &mut Vec<Round>, shared: &Arc<Shared>) {
    // Nobody goes back there while it is given up.
    let _turn = shared.here.turn().await;
    let (now, here) = (Instant::now(), shared.here.port());
    let is_over = |r: &mut Round| r.port != here && r.until.is_some_and(|until| until <= now);
    for round in rounds.extract_if(.., is_over) {
        shared.here.forget(round.port);
        // Before anybody else can have it.
        shared.leave(round.port).await;
        round.stop.begin();
        log::say(&format!("port {} is given up", round.port));
    }
}

/// Answers until the server is to stop, and then ends what is still open. Why, when it stops because it has no port any more.
pub async fn serve(
    listeners: Listeners,
    shared: Arc<Shared>,
    last: Duration,
) -> Result<(), String> {
    let stop = shared.stop.clone();
    let routes = table::router(&shared).with_state(Arc::clone(&shared));
    // Around the router, not in it: a host that is not ours is refused before anything looks for a route.
    let all = Router::new()
        .fallback_service(routes)
        .layer(from_fn_with_state(Arc::clone(&shared), gate));
    let begin = |way: Way, listeners: Listeners| {
        let (stop, port, token) = (Stop::default(), way.spot.port, Arc::clone(&way.token));
        let has_token =
            Arc::new(move |from, headers: &HeaderMap| table::is_app(from, headers, &token));
        // On this PC alone nobody needs it, and nothing here reads what isn't http.
        let is_offered = way.spot.others || is_tried_here();
        let secure = Arc::clone(&shared.secure);
        let tls = Arc::new(move || secure.config().filter(|_| is_offered));
        let all = all.clone().layer(Extension(way));
        let serving = limits::serve(listeners, all, has_token, tls, stop.clone(), last);
        Round {
            port,
            until: None,
            stop,
            done: tokio::spawn(serving),
        }
    };
    let mut rounds = vec![begin(shared.here.door().way.clone(), listeners)];
    let mut next = shared.here.next();
    let served = loop {
        tokio::select! {
            () = stop.wait() => break Ok(()),
            () = over(&rounds) => give_up(&mut rounds, &shared).await,
            next = heard(&mut next) => match next {
                Next::To(way, listeners) => rounds.push(begin(way, listeners)),
                Next::Back => {}
                Next::Again { to, from } => {
                    let own = |round: &mut Round| round.port == to.spot.port;
                    let left: Vec<_> = rounds.extract_if(.., own).collect();
                    let again = async {
                        for round in left {
                            round.stop.begin();
                            let _ = round.done.await;
                        }
                        shared.again(to, from).await
                    };
                    let again = tokio::select! {
                        () = stop.wait() => break Ok(()),
                        again = again => again,
                    };
                    match again {
                        Ok((way, listeners)) => rounds.push(begin(way, listeners)),
                        Err(why) => {
                            log::say("the port can't be taken again, so the server stops");
                            stop.begin();
                            break Err(why);
                        }
                    }
                }
            },
        }
        let here = shared.here.port();
        for round in &mut rounds {
            let until = round.until.unwrap_or_else(|| Instant::now() + FOLLOW);
            round.until = (round.port != here).then_some(until);
        }
    };
    // Who is still there sends its key also when the server is gone.
    let here = shared.here.port();
    for round in rounds.iter().filter(|round| round.port != here) {
        shared.void(round.port).await;
    }
    rounds.iter().for_each(|round| round.stop.begin());
    for round in rounds {
        let _ = round.done.await;
    }
    served
}
