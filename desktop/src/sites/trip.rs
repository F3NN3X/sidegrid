//! A site can have its sign-in kept by a service at another address. When that runs out, its page goes there and back by itself, without a
//! word to the user. That trip is let through, and nothing else of the service: until the page is back the card is covered and takes no
//! finger and no mouse, so nobody can type a password into it. A page that stays there wants the user, who signs in in the window for that.
use super::guard::{Rules, site_of};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use tauri::Url;

/// The one origin that signs in to these sites.
type Service = (&'static str, &'static [&'static str]);
/// Those that are known. A service of the same site as the page needs none of this.
pub const SERVICES: &[Service] = &[("https://accounts.google.com", &["youtube.com"])];

/// How long it may take. It is silent, so it needs no more than a few pages.
const LASTS: Duration = Duration::from_secs(10);
/// So many in a row, each sooner than this after the one before: a page and a service that send each other for ever are stopped.
const MOST: u32 = 5;
const REST: Duration = Duration::from_secs(60);

/// A way of the page itself, as the engine tells it.
pub struct Way {
    pub to: String,
    /// The page that is open.
    pub open: String,
    /// The same for all that one address sends on to the next.
    pub id: u64,
    /// The address before sent it on.
    pub is_sent: bool,
    /// Somebody pressed something for it.
    pub is_pressed: bool,
}

/// It is there now, or on the way there or back.
#[derive(Clone, Copy)]
struct Away {
    since: Instant,
    /// The way that it is on, or took last.
    id: u64,
}

/// Covers the card and takes that away again. Whether that went well.
type Covers = Box<dyn Fn(bool) -> bool>;

#[derive(Default)]
pub struct Trip {
    away: Cell<Option<Away>>,
    /// The page that was open before. Empty: none was.
    back: RefCell<String>,
    /// The way that was allowed last, and to where.
    last: RefCell<(u64, String)>,
    /// The service wanted the user or never came to an end, so there is no other trip until they did something.
    has_stayed: Cell<bool>,
    many: Cell<(u32, Option<Instant>)>,
    covers: RefCell<Option<Covers>>,
}

fn origin(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    Some(url.origin().ascii_serialization())
}

/// Whether this is where the page at `from` has its sign-in renewed, when the user allows that page.
fn is_service(all: &[Service], rules: &Rules, from: &str, to: &str) -> bool {
    let site = Url::parse(from).ok().map(|url| site_of(&url));
    let (Some(site), Some(to_origin)) = (site, origin(to)) else {
        return false;
    };
    let is_one = |(own, sites): &Service| *own == to_origin && sites.contains(&site.as_str());
    all.iter().any(is_one) && rules.may_go(from) && rules.may_load_text(to)
}

impl Trip {
    /// What covers the card. Without it there is no trip.
    pub fn covers(&self, covers: Covers) {
        *self.covers.borrow_mut() = Some(covers);
    }

    /// Whether the card may not be seen or touched now.
    pub fn is_on(&self) -> bool {
        self.away.get().is_some()
    }

    /// The page may go this way anyway.
    pub fn goes(&self, way: &Way) {
        self.takes(way);
    }

    /// Whether it may go this way only because its sign-in is renewed there. Then the card is covered from here on.
    pub fn may(&self, all: &[Service], rules: Option<&Rules>, way: &Way) -> bool {
        let covers = self.covers.borrow();
        let (Some(rules), Some(covers), false) = (rules, &*covers, self.has_stayed.get()) else {
            return false;
        };
        let from = self.from(way);
        // The service has more than one page for it.
        let goes_on = self.is_on() && origin(&from).is_some() && origin(&from) == origin(&way.to);
        if !goes_on {
            // A link there is no renewal, but the button to sign in.
            let is_link = way.is_pressed && !way.is_sent;
            if is_link || !is_service(all, rules, &from, &way.to) {
                return false;
            }
        }
        if !self.is_on() {
            if !self.is_one_more() || !covers(true) {
                return false;
            }
            let is_back = rules.may_go(&way.open);
            *self.back.borrow_mut() = if is_back { &way.open } else { "" }.into();
            let since = Instant::now();
            self.away.set(Some(Away { since, id: way.id }));
        }
        self.takes(way);
        true
    }

    /// Whether this is where the user signs in to the page that wants to go there.
    pub fn is_to_sign_in(&self, all: &[Service], rules: Option<&Rules>, way: &Way) -> bool {
        rules.is_some_and(|rules| is_service(all, rules, &self.from(way), &way.to))
    }

    /// The page was told no. Whoever is there can still send it on, and that is nobody the user allowed.
    pub fn refused(&self, way: &Way) {
        *self.last.borrow_mut() = (way.id, String::new());
    }

    /// Who sends it there: the address before on the same way, or else the page that is open. Empty: one that was refused, or nobody knows.
    fn from(&self, way: &Way) -> String {
        let last = self.last.borrow();
        match way.is_sent {
            true if last.0 == way.id => last.1.clone(),
            true => String::new(),
            false => way.open.clone(),
        }
    }

    fn takes(&self, way: &Way) {
        *self.last.borrow_mut() = (way.id, way.to.clone());
        let id = way.id;
        self.away
            .set(self.away.get().map(|away| Away { id, ..away }));
    }

    fn is_one_more(&self) -> bool {
        let (many, last) = self.many.get();
        let is_in_a_row = last.is_some_and(|last| last.elapsed() < REST);
        let many = if is_in_a_row { many } else { 0 };
        if many >= MOST {
            // For good, or it would go on with so many a minute.
            self.has_stayed.set(true);
            return false;
        }
        self.many.set((many + 1, Some(Instant::now())));
        true
    }

    /// A page is there, or this way ended without one. `is_home`: the page that is open now is one of the card's own. Whether that was the
    /// end of a trip.
    pub fn ends(&self, id: u64, is_home: bool) -> bool {
        let is_over = is_home && self.is_on_way(id);
        if is_over {
            self.away.set(None);
            if let Some(covers) = &*self.covers.borrow() {
                covers(false);
            }
        }
        is_over
    }

    /// The service keeps the page: gives the one that was open before, once. From here on it isn't let there any more.
    pub fn stays(&self) -> Option<String> {
        let away = self.away.get()?;
        if self.has_stayed.get() || away.since.elapsed() < LASTS {
            return None;
        }
        self.has_stayed.set(true);
        Some(self.back.borrow().clone())
    }

    /// Whether it is this way that it took last.
    pub fn is_on_way(&self, id: u64) -> bool {
        self.away.get().is_some_and(|away| away.id == id)
    }

    /// Whether this is the page that was open before the trip.
    pub fn is_back(&self, address: &str) -> bool {
        *self.back.borrow() == address
    }

    pub fn has_stayed(&self) -> bool {
        self.has_stayed.get()
    }

    /// The user signed in or had it loaded again, so it may try again.
    pub fn anew(&self) {
        self.has_stayed.set(false);
        self.many.set((0, None));
        let since = Instant::now();
        self.away
            .set(self.away.get().map(|away| Away { since, ..away }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    const VIDEO: &str = "https://www.youtube.com/watch?v=1";
    const RENEWS: &str = "https://accounts.google.com/ServiceLogin?passive=true";

    fn rules(sites: &[&str]) -> Rules {
        Rules {
            pages: Vec::new(),
            port: 3922,
            sites: Some(sites.iter().map(|site| (*site).into()).collect()),
        }
    }

    fn way(id: u64, open: &str, to: &str) -> Way {
        Way {
            to: to.into(),
            open: open.into(),
            id,
            is_sent: false,
            is_pressed: false,
        }
    }

    fn sent(id: u64, open: &str, to: &str) -> Way {
        Way {
            is_sent: true,
            ..way(id, open, to)
        }
    }

    /// A trip, and whether its card is covered.
    fn trip() -> (Trip, Rc<Cell<bool>>) {
        let (trip, is_covered) = (Trip::default(), Rc::new(Cell::new(false)));
        let own = Rc::clone(&is_covered);
        trip.covers(Box::new(move |is| {
            own.set(is);
            true
        }));
        (trip, is_covered)
    }

    #[test]
    fn a_sign_in_is_renewed_behind_a_cover() {
        let rules = rules(&["https://www.youtube.com"]);
        let (trip, is_covered) = trip();
        let may = |way: &Way| trip.may(SERVICES, Some(&rules), way);
        assert!(may(&way(1, VIDEO, RENEWS)));
        assert!(is_covered.get() && trip.is_on());
        // One page of the service sends it to the next by itself.
        assert!(may(&way(2, RENEWS, "https://accounts.google.com/Check")));
        trip.goes(&sent(2, RENEWS, VIDEO));
        assert!(!trip.ends(1, true), "that is the page from before");
        assert!(!trip.ends(2, false) && is_covered.get());
        assert!(trip.ends(2, true) && !is_covered.get() && !trip.is_on());

        // The first page of the card is sent there, before any is open.
        trip.goes(&way(3, "about:blank", VIDEO));
        assert!(may(&sent(3, "about:blank", RENEWS)));
    }

    #[test]
    fn nothing_else_goes_to_a_service_and_a_service_nowhere_else() {
        let own = rules(&["https://www.youtube.com", "https://music.example.com"]);
        let may = |rules: &Rules, way: &Way| trip().0.may(SERVICES, Some(rules), way);
        assert!(may(&own, &way(1, VIDEO, RENEWS)));
        let pressed = Way {
            is_pressed: true,
            ..way(1, VIDEO, RENEWS)
        };
        assert!(!may(&own, &pressed), "the button to sign in");
        let is_to = |way: &Way| trip().0.is_to_sign_in(SERVICES, Some(&own), way);
        assert!(is_to(&pressed) && !is_to(&way(1, VIDEO, "https://evil.example/")));
        for (from, to) in [
            ("https://music.example.com/", RENEWS),
            ("https://youtube.com.evil.example/", RENEWS),
            ("http://www.youtube.com/", RENEWS),
            ("about:blank", RENEWS),
            (VIDEO, "https://evil.example/"),
            (VIDEO, "http://accounts.google.com/"),
            (VIDEO, "https://accounts.google.com:8443/"),
            (VIDEO, "https://accounts.google.com.evil.example/"),
            (VIDEO, "https://mail.google.com/"),
            (VIDEO, "https://me:secret@accounts.google.com/"),
            (RENEWS, "https://accounts.google.com/next"),
        ] {
            assert!(!may(&own, &way(1, from, to)), "{from} {to}");
        }
        let other = rules(&["https://music.example.com"]);
        assert!(!may(&other, &way(1, VIDEO, RENEWS)), "nobody allowed it");
        assert!(!trip().0.may(SERVICES, None, &way(1, VIDEO, RENEWS)));
        assert!(!Trip::default().may(SERVICES, Some(&own), &way(1, VIDEO, RENEWS)));

        // Another page can't borrow the way of one that was to come after it.
        let (trip, _) = trip();
        let music = "https://music.example.com/";
        trip.goes(&way(1, music, VIDEO));
        assert!(!trip.may(SERVICES, Some(&own), &way(2, music, RENEWS)));
        assert!(!trip.may(SERVICES, Some(&own), &sent(2, music, RENEWS)));

        // One that was refused sends it on all the same, before or after the page is told so.
        let evil = "https://evil.example/";
        let pressed = Way {
            is_pressed: true,
            ..way(5, VIDEO, evil)
        };
        trip.refused(&pressed);
        assert!(!trip.may(SERVICES, Some(&own), &sent(5, VIDEO, RENEWS)));
        assert!(!trip.may(SERVICES, Some(&own), &sent(6, VIDEO, RENEWS)));
        trip.goes(&way(7, VIDEO, "https://www.youtube.com/redirect"));
        trip.refused(&sent(7, VIDEO, evil));
        assert!(!trip.may(SERVICES, Some(&own), &sent(7, VIDEO, RENEWS)));

        // On its way it goes to no stranger either.
        assert!(trip.may(SERVICES, Some(&own), &way(3, VIDEO, RENEWS)));
        let away = way(4, RENEWS, "https://evil.example/");
        assert!(!trip.may(SERVICES, Some(&own), &away));
    }

    #[test]
    fn a_service_that_wants_the_user_gives_the_page_back_once() {
        let rules = rules(&["https://www.youtube.com"]);
        let (trip, is_covered) = trip();
        let may = |id| trip.may(SERVICES, Some(&rules), &way(id, VIDEO, RENEWS));
        assert!(may(1));
        assert_eq!(trip.stays(), None, "it has a moment");
        let since = Instant::now().checked_sub(LASTS).expect("a while ago");
        trip.away.set(Some(Away { since, id: 1 }));
        assert_eq!(trip.stays().as_deref(), Some(VIDEO));
        assert_eq!(trip.stays(), None);
        assert!(is_covered.get(), "until its own page is there");
        assert!(!may(2), "it would only stay again");
        trip.goes(&way(3, RENEWS, VIDEO));
        assert!(trip.ends(3, true) && !may(4));
        trip.anew();
        assert!(may(5));
    }

    #[test]
    fn a_page_that_is_sent_to_and_fro_is_stopped() {
        let rules = rules(&["https://www.youtube.com"]);
        let (trip, _) = trip();
        let goes = |id| {
            let may = trip.may(SERVICES, Some(&rules), &way(id, VIDEO, RENEWS));
            trip.ends(id, true);
            may
        };
        assert!((0..u64::from(MOST)).all(goes) && !goes(9));
        let before = Instant::now().checked_sub(REST).expect("a while ago");
        trip.many.set((MOST, Some(before)));
        assert!(!goes(10), "also after a rest");
        trip.anew();
        assert!(goes(11));
        trip.many.set((MOST, Some(before)));
        assert!(goes(12), "those were long ago, and it wasn't stopped");
    }
}
