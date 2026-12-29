//! What is asked of Windows: the way out of this PC, and echoes on it. Neither needs the rights of an administrator.
use std::future::Future;
use std::net::{Ipv4Addr, SocketAddr};
use std::pin::Pin;
use std::time::Duration;

/// How long an answer is waited for.
pub const WAIT: Duration = Duration::from_secs(1);

/// The way that Windows takes to the internet now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Way {
    /// The adapter, as Windows numbers them.
    pub adapter: u64,
    /// None: it leads out without one.
    pub router: Option<Ipv4Addr>,
    /// It leads into a VPN: what comes next there is no router of this home, and the first who answers no provider.
    pub is_vpn: bool,
}

/// Who answered an echo.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Answer {
    pub from: Ipv4Addr,
    /// It came as far as it was sent, and wasn't sent back by somebody on the way.
    pub is_there: bool,
    pub ms: f64,
}

pub type Asked<T> = Pin<Box<dyn Future<Output = Option<T>> + Send>>;

pub trait Ways: Send + Sync + 'static {
    /// None: there is no network that leads there. Nothing is sent for it.
    fn way(&self, to: Ipv4Addr) -> Option<Way>;
    /// Whether there is one by IPv6, where there is none otherwise.
    fn has_ipv6(&self) -> bool;
    /// `hops`: after so many it is sent back by whoever has it then.
    fn echo(&self, to: Ipv4Addr, hops: u8) -> Asked<Answer>;
    /// How many ms it takes to connect. Nothing is sent on it.
    fn connect(&self, to: SocketAddr) -> Asked<f64>;
}

pub struct Windows;

impl Ways for Windows {
    #[cfg(windows)]
    fn way(&self, to: Ipv4Addr) -> Option<Way> {
        let (adapter, router) = crate::win::echo::way(to)?;
        let is_vpn = crate::win::echo::is_vpn(adapter);
        Some(Way {
            adapter,
            router,
            is_vpn,
        })
    }

    #[cfg(windows)]
    fn has_ipv6(&self) -> bool {
        crate::win::echo::has_ipv6()
    }

    #[cfg(not(windows))]
    fn has_ipv6(&self) -> bool {
        false
    }

    #[cfg(not(windows))]
    fn way(&self, _to: Ipv4Addr) -> Option<Way> {
        None
    }

    #[cfg(windows)]
    fn echo(&self, to: Ipv4Addr, hops: u8) -> Asked<Answer> {
        Box::pin(async move {
            let asked = tokio::task::spawn_blocking(move || crate::win::echo::echo(to, hops, WAIT));
            let (from, is_there, ms) = asked.await.ok()??;
            Some(Answer { from, is_there, ms })
        })
    }

    #[cfg(not(windows))]
    fn echo(&self, _to: Ipv4Addr, _hops: u8) -> Asked<Answer> {
        Box::pin(async { None })
    }

    fn connect(&self, to: SocketAddr) -> Asked<f64> {
        Box::pin(async move {
            let started = tokio::time::Instant::now();
            let done = tokio::time::timeout(WAIT, tokio::net::TcpStream::connect(to)).await;
            done.ok()?.ok()?;
            Some(started.elapsed().as_secs_f64() * 1000.0)
        })
    }
}
