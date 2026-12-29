//! How fast a backup is packed: one that nobody asked for makes way for everything else, until somebody waits for it to be over.
use crate::pc::background::Background;
use std::cell::RefCell;
use std::io::{self, Read};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The default one is as fast as it goes.
#[derive(Default)]
pub struct Pace<'a> {
    /// How many wait, for one that makes way.
    waiting: Option<&'a AtomicUsize>,
    behind: RefCell<Option<Background>>,
}

impl<'a> Pace<'a> {
    pub fn making_way(waiting: &'a AtomicUsize) -> Self {
        Self {
            waiting: Some(waiting),
            ..Self::default()
        }
    }

    /// From here on nothing is held that others need, but the turn to make a backup.
    pub fn slow(&self) {
        if self.waiting.is_some() {
            *self.behind.borrow_mut() = Some(Background::begin());
            self.look();
        }
    }

    fn look(&self) {
        let waits = |all: &AtomicUsize| all.load(Ordering::SeqCst) > 0;
        if self.waiting.is_some_and(waits) {
            self.over();
        }
    }

    pub fn over(&self) {
        self.behind.borrow_mut().take();
    }

    /// The same bytes. It is looked whether somebody waits before each piece.
    pub fn of<R: Read>(&self, from: R) -> impl Read {
        Paced { from, pace: self }
    }
}

struct Paced<'a, 'b, R> {
    from: R,
    pace: &'b Pace<'a>,
}

impl<R: Read> Read for Paced<'_, '_, R> {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.pace.look();
        self.from.read(into)
    }
}

#[test]
fn it_makes_way_until_somebody_waits() {
    let waiting = AtomicUsize::new(0);
    let pace = Pace::making_way(&waiting);
    let is_behind = || pace.behind.borrow().is_some();
    pace.slow();
    let mut from = pace.of(&b"abc"[..]);
    let mut one = [0];
    from.read_exact(&mut one).expect("read");
    assert!(is_behind());
    waiting.store(1, Ordering::SeqCst);
    from.read_exact(&mut one).expect("read");
    assert!(one == *b"b" && !is_behind());
    pace.slow();
    assert!(!is_behind(), "nor does it begin");
}
