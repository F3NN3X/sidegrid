//! Who has a connection. There are only so many: some are kept for the app and the studio, and in a full house whoever has done
//! nothing for the longest time makes room.
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;
use tokio::sync::Notify;

pub const PLACES: usize = 256;
/// As many of them as those without the token can have.
const OPEN: usize = PLACES - 32;
/// From one device that isn't this PC.
const FROM_ONE: usize = 32;

struct Seat {
    from: IpAddr,
    /// It brought the token.
    ours: bool,
    /// A request is being answered.
    working: bool,
    since: Instant,
    /// Set while the other side takes nothing of what is written.
    writing: Arc<AtomicBool>,
    leave: Arc<Notify>,
}

#[derive(Default)]
struct Seats {
    last: u64,
    all: HashMap<u64, Seat>,
}

impl Seat {
    /// It can't be asked to make room.
    fn is_busy(&self) -> bool {
        self.working || self.writing.load(Ordering::Relaxed)
    }
}

impl Seats {
    fn without_token(&self) -> usize {
        self.all.values().filter(|s| !s.ours).count()
    }

    fn busy_without_token(&self) -> usize {
        let busy = |s: &&Seat| !s.ours && s.is_busy();
        self.all.values().filter(busy).count()
    }

    /// Has the one leave that has been waiting longest for a request. Whether there was one.
    fn make_room(&mut self) -> bool {
        let idle = |s: &Seat| !s.ours && !s.is_busy();
        let idle = self.all.iter().filter(|(_, s)| idle(s));
        let oldest = idle.min_by_key(|(_, s)| s.since).map(|(n, _)| *n);
        let seat = oldest.and_then(|n| self.all.remove(&n));
        seat.map(|s| s.leave.notify_one()).is_some()
    }
}

#[derive(Default)]
pub struct House(Mutex<Seats>);

/// One connection's place, given back when it is dropped.
pub struct Place {
    house: Arc<House>,
    number: u64,
    /// Told when it has to make room.
    pub leave: Arc<Notify>,
}

impl House {
    fn seats(&self) -> MutexGuard<'_, Seats> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// None when there is no room.
    pub fn enter(self: &Arc<Self>, from: IpAddr, writing: Arc<AtomicBool>) -> Option<Place> {
        let mut seats = self.seats();
        let of_it = seats.all.values().filter(|s| s.from == from).count();
        if of_it >= FROM_ONE && !from.is_loopback() {
            return None;
        }
        // One of this PC can be about to show the token.
        let full =
            seats.all.len() >= PLACES || (!from.is_loopback() && seats.without_token() >= OPEN);
        if full && !seats.make_room() {
            return None;
        }
        seats.last += 1;
        let number = seats.last;
        let leave = Arc::new(Notify::new());
        let seat = Seat {
            from,
            ours: false,
            working: false,
            since: Instant::now(),
            writing,
            leave: Arc::clone(&leave),
        };
        seats.all.insert(number, seat);
        Some(Place {
            house: Arc::clone(self),
            number,
            leave,
        })
    }
}

impl Place {
    /// A request is there. Whether it is answered: without the token not when that takes a place that is kept. Those that do nothing
    /// don't count: they leave when somebody comes.
    pub fn begin(&self, ours: bool) -> bool {
        let mut seats = self.house.seats();
        if let Some(seat) = seats.all.get_mut(&self.number) {
            seat.working = true;
            seat.ours |= ours;
        }
        let is_answered = ours || seats.busy_without_token() <= OPEN;
        if !is_answered && let Some(seat) = seats.all.get_mut(&self.number) {
            seat.working = false;
        }
        is_answered
    }

    /// It is answered. What is still sent of it is read, and is no reason to stay.
    pub fn end(&self) {
        if let Some(seat) = self.house.seats().all.get_mut(&self.number) {
            seat.working = false;
            seat.since = Instant::now();
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.house.seats().all.remove(&self.number);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_house_has_room_for_the_token() {
        let house = Arc::new(House::default());
        let here = IpAddr::from([127, 0, 0, 1]);
        let device = |n: usize| IpAddr::from([192, 168, 1, (n / FROM_ONE) as u8]);
        let enter = |from| house.enter(from, Arc::default());
        let of_others: Vec<_> = (0..OPEN).map(|n| enter(device(n)).expect("room")).collect();
        assert!(enter(device(0)).is_none(), "one device has only so many");
        assert!(of_others.iter().all(|p| p.begin(false)), "all are working");
        assert!(enter(IpAddr::from([192, 168, 2, 1])).is_none());
        let ours: Vec<_> = (OPEN..PLACES)
            .map(|_| enter(here).expect("kept for this PC"))
            .collect();
        assert!(!ours[0].begin(false), "without the token it isn't answered");
        assert!(ours[1].begin(true));
        assert!(enter(here).is_some(), "one that does nothing leaves");
        of_others[7].end();
        let from = IpAddr::from([192, 168, 2, 1]);
        drop(ours);
        assert!(enter(from).is_some(), "one that is done makes room");
    }

    #[test]
    fn those_that_do_nothing_keep_nobody_out() {
        let house = Arc::new(House::default());
        let here = IpAddr::from([127, 0, 0, 1]);
        let enter = || house.enter(here, Arc::default()).expect("room");
        let _silent: Vec<_> = (0..PLACES).map(|_| enter()).collect();
        assert!(enter().begin(false), "a page of the studio has no token");
    }
}
