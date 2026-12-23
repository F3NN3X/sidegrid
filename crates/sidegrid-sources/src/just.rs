//! What has just happened, as a value: it is there for some seconds and then empty again, so a condition can wait for it, also when the
//! same happens twice.
use std::collections::VecDeque;
use std::time::Duration;
use tokio::time::Instant;

/// How long each is there.
pub const LONG: Duration = Duration::from_secs(10);
/// So many can wait. The oldest go.
const MOST: usize = 3;

/// So long it is empty between two, or nobody could tell that there was a second. The logic looks at values every 100 ms at most.
const BETWEEN: Duration = Duration::from_millis(200);

pub struct Just<T> {
    now: Option<(T, Instant)>,
    rest: VecDeque<T>,
    /// Nothing begins before this.
    free: Option<Instant>,
}

impl<T> Default for Just<T> {
    fn default() -> Self {
        Self {
            now: None,
            rest: VecDeque::new(),
            free: None,
        }
    }
}

impl<T> Just<T> {
    pub fn now(&self) -> Option<&T> {
        self.now.as_ref().map(|(it, _)| it)
    }

    /// It comes when the one before it had its time.
    pub fn add(&mut self, it: T) {
        self.rest.push_back(it);
        while self.rest.len() > MOST {
            self.rest.pop_front();
        }
    }

    /// It takes the place of all before it.
    pub fn put(&mut self, it: T) {
        self.rest.clear();
        self.empty(|_| true);
        self.rest.push_back(it);
        self.begin();
    }

    /// Those are no news any more.
    pub fn forget(&mut self, is_old: impl Fn(&T) -> bool) {
        self.rest.retain(|it| !is_old(it));
        self.empty(is_old);
    }

    /// When there is something to look at again. None: nothing is there, and nothing waits.
    pub fn next(&self) -> Option<Instant> {
        match &self.now {
            Some((_, until)) => Some(*until),
            None if self.rest.is_empty() => None,
            None => Some(self.free.unwrap_or_else(Instant::now)),
        }
    }

    /// Goes on when it is time to. Whether it is another one now.
    pub fn look(&mut self) -> bool {
        match &self.now {
            Some((_, until)) if Instant::now() < *until => false,
            Some(_) => self.empty(|_| true),
            None => self.begin(),
        }
    }

    fn empty(&mut self, is_old: impl Fn(&T) -> bool) -> bool {
        let is_gone = self.now.take_if(|(it, _)| is_old(it)).is_some();
        if is_gone {
            self.free = Some(Instant::now() + BETWEEN);
        }
        is_gone
    }

    fn begin(&mut self) -> bool {
        if self.free.is_some_and(|free| Instant::now() < free) {
            return false;
        }
        self.now = self.rest.pop_front().map(|it| (it, Instant::now() + LONG));
        self.now.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn between_two_it_is_empty_for_a_while() {
        let mut just = Just::default();
        just.put("a");
        assert_eq!(just.now(), Some(&"a"));
        // Two at once, and only the last one counts.
        just.put("b");
        just.put("c");
        assert!(!just.look());
        assert_eq!(just.now(), None);
        tokio::time::advance(BETWEEN).await;
        assert!(just.look());
        assert_eq!(just.now(), Some(&"c"));
        just.add("d");
        just.forget(|it| *it == "c");
        assert_eq!((just.look(), just.now()), (false, None));
        tokio::time::advance(BETWEEN).await;
        assert_eq!((just.look(), just.now()), (true, Some(&"d")));
        tokio::time::advance(LONG).await;
        assert_eq!((just.look(), just.now()), (true, None));
    }
}
