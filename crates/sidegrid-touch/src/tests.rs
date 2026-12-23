//! Recordings of a real touchscreen (`captures` of touch-kit, v1.2.1), played at their own pace, and what must never come of one that fails: a
//! finger that goes up.
use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::Instant;

const PORT: &str = "one";

#[test]
fn a_debug_build_opens_a_real_one_only_when_it_is_told_to() {
    assert!(!is_real(true, None));
    assert!(!is_real(true, Some(OsStr::new("C:/recordings"))));
    assert!(is_real(true, Some(OsStr::new("usb"))));
    assert!(is_real(false, Some(OsStr::new("C:/recordings"))));
    // This is one, unless it is tested as it is shipped, or whoever runs this asked for them: then none is looked for.
    if cfg!(debug_assertions) && std::env::var_os(INSTEAD).is_none() {
        assert_eq!(chosen().all(), Ok(Vec::new()));
        assert!(matches!(chosen().open(PORT), Err(NotOpen::Wrong(_))));
    }
}

#[test]
fn a_part_with_a_changed_driver_is_told_from_one_that_came_with_it() {
    let part = |id: &str, driver: &str| (id.to_string(), driver.to_string());
    let touch = r"USB\VID_222A&PID_0001&MI_00\6&1";
    let other = r"USB\VID_222A&PID_0001&mi_0a\6&2";
    let is = |parts: &[(String, String)]| parts::has_changed(parts, &[0, 10]);
    assert!(is(&[part(other, "HidUsb"), part(touch, "WINUSB")]));
    assert!(is(&[part(other, "WinUSB")]));
    assert!(!is(&[part(touch, "HidUsb"), part(other, "")]));
    assert!(!parts::has_changed(&[part(other, "WinUSB")], &[0]));
    assert!(!is(&[
        part(r"USB\VID_222A&PID_0001\5&1", "WinUSB"),
        part("&MI_", "WinUSB")
    ]));
}

struct Played {
    folder: PathBuf,
    reader: Reader,
    told: Receiver<Told>,
}

fn recording(name: &str) -> String {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/recordings/");
    std::fs::read_to_string(format!("{folder}{name}.jsonl")).expect("a recording")
}

impl Played {
    fn new(name: &str, text: &str, mapping: Mapping) -> Self {
        let name = format!("sidegrid-touch-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&folder).expect("made");
        std::fs::write(folder.join(format!("{PORT}.jsonl")), text).expect("written");
        let (tell, told) = channel();
        let screens = Arc::new(stand_in::Folder(Some(folder.clone())));
        let hear = move |now| {
            // Another test hears those.
            if !matches!(now, Told::At(_)) {
                let _ = tell.send(now);
            }
        };
        let reader = Reader::start(screens, PORT.into(), mapping, None, hear).expect("started");
        Self {
            folder,
            reader,
            told,
        }
    }

    fn pull_out(&self) {
        std::fs::remove_file(self.folder.join(format!("{PORT}.jsonl"))).expect("removed");
    }

    fn next(&self) -> Told {
        let told = self.told.recv_timeout(Duration::from_secs(8));
        told.expect("it says something")
    }

    fn until_down(&self) -> Finger {
        loop {
            if let Told::Fingers(fingers) = self.next()
                && let Some(down) = fingers.into_iter().find(|finger| finger.is == Is::Down)
            {
                return down;
            }
        }
    }

    /// Each that came or went, until so many went.
    fn ends(&self, went: usize) -> Vec<Finger> {
        let mut ends = Vec::new();
        while ends.iter().filter(|one: &&Finger| one.is == Is::Up).count() < went {
            if let Told::Fingers(fingers) = self.next() {
                ends.extend(fingers.into_iter().filter(|one| one.is != Is::Move));
            }
        }
        ends
    }
}

impl Drop for Played {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// Reports that a broken cable or a broken device would send, after each of the real ones.
fn broken(text: &str) -> String {
    let mut lines = text.lines();
    let mut all = format!("{}\n", lines.next().expect("a descriptor"));
    let long = "ff".repeat(63);
    for line in lines {
        all += &format!("{line}\n");
        let at = &line[..line.find(',').expect("a time")];
        for report in ["", "04", "0400", "ff00", &format!("04{long}")] {
            all += &format!("{at},\"report\":\"{report}\"}}\n");
        }
    }
    all
}

#[test]
fn what_is_broken_is_dropped_and_changes_nothing() {
    let tap = recording("tap");
    let half = Mapping {
        turn: 180,
        flip_x: false,
        flip_y: true,
        // The left half of the display lies over all of the glass.
        points: Some(
            [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].map(|touch| Point {
                touch,
                at: [touch[0] / 2.0, touch[1]],
            }),
        ),
    };
    let plain = Played::new("plain", &tap, Mapping::default());
    let noisy = Played::new("noisy", &broken(&tap), Mapping::default());
    let turned = Played::new("turned", &tap, half);
    assert_eq!(plain.next(), Told::State(State::Connected));
    let (plain, noisy) = (plain.ends(5), noisy.ends(5));
    assert_eq!(plain, noisy);
    // The corners in the order in which they were touched: left or right, top or bottom.
    let corners = |all: &[Finger]| -> Vec<_> {
        let downs = all.iter().filter(|one| one.is == Is::Down);
        downs.map(|one| (one.x > 0.5, one.y > 0.5)).collect()
    };
    let (left, right) = (false, true);
    let expected = [(left, false), (right, false), (right, true), (left, true)];
    assert_eq!(corners(&plain)[..4], expected);
    for (one, other) in plain.iter().zip(turned.ends(5)) {
        assert!(
            ((1.0 - one.x) / 2.0 - other.x).abs() < 0.001,
            "{one:?} {other:?}"
        );
        assert!((one.y - other.y).abs() < 0.001, "{one:?} {other:?}");
    }
}

#[test]
fn no_finger_goes_up_because_its_touchscreen_is_gone_or_silent() {
    let hold = recording("hold");
    let nothing_goes_up = |played: &Played, state: State| {
        loop {
            match played.next() {
                Told::Fingers(all) => assert!(all.iter().all(|one| one.is != Is::Up)),
                Told::State(now) => return assert_eq!(now, state),
                Told::At(_) => {}
            }
        }
    };
    let gone = Played::new("gone", &hold, Mapping::default());
    gone.until_down();
    gone.pull_out();
    nothing_goes_up(&gone, State::Missing);
    std::fs::write(gone.folder.join(format!("{PORT}.jsonl")), &hold).expect("written");
    assert_eq!(gone.next(), Told::State(State::Connected));
    gone.until_down();
    // It is set another way while a finger is on it.
    let turned = Mapping {
        turn: 90,
        ..Mapping::default()
    };
    gone.reader.map(turned);
    nothing_goes_up(&gone, State::Connected);

    // It ends in the middle of a hold.
    let half: Vec<_> = hold.lines().take(60).collect();
    let silent = Played::new("silent", &half.join("\n"), Mapping::default());
    silent.until_down();
    let began = Instant::now();
    nothing_goes_up(&silent, State::Connected);
    assert!(began.elapsed() > Duration::from_secs(2));
}

#[test]
fn the_time_goes_on_as_long_as_a_finger_lies_still() {
    let hold = recording("hold");
    let (tell, told) = channel();
    let played = Played::new("time", &hold, Mapping::default());
    let screens = Arc::new(stand_in::Folder(Some(played.folder.clone())));
    let hear = move |now| _ = tell.send(now);
    let reader = Reader::start(screens, PORT.into(), Mapping::default(), None, hear);
    let _reader = reader.expect("started");
    let (mut at, mut down, mut went) = (Duration::ZERO, None, 0);
    while went < 3 {
        match told
            .recv_timeout(Duration::from_secs(8))
            .expect("it says something")
        {
            Told::At(now) => {
                assert!(now >= at, "{now:?} after {at:?}");
                assert!(down.is_none() || now - at < Duration::from_millis(100));
                at = now;
            }
            Told::Fingers(all) => {
                for finger in all {
                    match finger.is {
                        Is::Down => down = Some(at),
                        Is::Move => {}
                        Is::Up => {
                            // As long as in the recording, however busy this PC is.
                            let lasted = at - down.take().expect("it was there");
                            assert!(lasted > Duration::from_millis(500), "{lasted:?}");
                            went += 1;
                        }
                    }
                }
            }
            Told::State(_) => {}
        }
    }
}

#[test]
fn a_finger_that_stays_on_the_glass_is_nothing_until_it_was_lifted() {
    let hold = recording("hold");
    // Three holds. The first one goes on after what happens in the middle of it.
    let after = |played: &Played| {
        while played.next() != Told::State(State::Connected) {}
        played.ends(2)
    };
    let plain = Played::new("holds", &hold, Mapping::default());
    let mapped = Played::new("mapped", &hold, Mapping::default());
    // Nothing comes for longer than a finger can be silent, and then the rest.
    let late = |line: &str| {
        let (head, at) = line.split_once("\"t_ms\":").expect("a time");
        let (at, rest) = at.split_once(',').expect("a report");
        let at: u64 = at.trim().parse().expect("a number");
        format!("{head}\"t_ms\":{},{rest}", at + 2500)
    };
    let lines = hold.lines().enumerate();
    let silent = lines.map(|(i, line)| if i < 40 { line.into() } else { late(line) });
    let silent: Vec<String> = silent.collect();
    let silent = Played::new("late", &silent.join("\n"), Mapping::default());

    mapped.until_down();
    let flipped = Mapping {
        flip_x: true,
        ..Mapping::default()
    };
    mapped.reader.map(flipped);
    silent.until_down();
    let all = plain.ends(3);
    assert_eq!(after(&silent), all[2..]);
    let mapped = after(&mapped);
    assert_eq!(mapped.len(), 4);
    for (one, other) in all[2..].iter().zip(mapped) {
        assert_eq!((one.is, one.y), (other.is, other.y));
        assert!((1.0 - one.x - other.x).abs() < 0.001, "{one:?} {other:?}");
    }
}

fn descriptor_of(name: &str) -> Vec<u8> {
    let read = touch_core::Recording::parse(&recording(name), name);
    read.expect("a recording").descriptor
}

/// One that only one reader can have open at a time, as a real one.
struct Single(Arc<AtomicBool>);
struct Had(Arc<AtomicBool>, Vec<u8>);

impl Touchscreens for Single {
    fn all(&self) -> Result<Vec<Found>, String> {
        Ok(Vec::new())
    }

    fn open(&self, _: &str) -> Result<Box<dyn Reports>, NotOpen> {
        if self.0.swap(true, Ordering::SeqCst) {
            return Err(NotOpen::Wrong("Another one has it.".into()));
        }
        Ok(Box::new(Had(Arc::clone(&self.0), descriptor_of("tap"))))
    }
}

impl Reports for Had {
    fn descriptor(&self) -> &[u8] {
        &self.1
    }

    fn began(&self) -> Instant {
        Instant::now()
    }

    fn next(&mut self, wait: Duration) -> Result<Option<Report>, NotOpen> {
        std::thread::sleep(wait);
        Ok(None)
    }
}

impl Drop for Had {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[test]
fn a_reader_opens_nothing_before_the_one_in_its_place_has_let_go() {
    let screens: Arc<dyn Touchscreens> = Arc::new(Single(Arc::default()));
    let mut before: Option<Reader> = None;
    for _ in 0..3 {
        let (tell, told) = channel();
        let hear = move |now| _ = tell.send(now);
        let screens = Arc::clone(&screens);
        let mapping = Mapping::default();
        let reader = Reader::start(screens, PORT.into(), mapping, before.as_ref(), hear);
        before = Some(reader.expect("started"));
        let told = told.recv_timeout(Duration::from_secs(8));
        assert_eq!(told, Ok(Told::State(State::Connected)));
    }
}

#[test]
fn a_descriptor_that_asks_for_too_much_is_never_read() {
    for name in ["hold", "swipes", "tap", "two-finger"] {
        assert!(descriptor::is_small(&descriptor_of(name)), "{name}");
    }
    let bytes = |hex: &str| -> Vec<u8> {
        let hex: String = hex.split_whitespace().collect();
        let one = |i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex");
        (0..hex.len()).step_by(2).map(one).collect()
    };
    let is_small = |fields: &str| {
        let all = format!("050d 0904 a101 0942 1500 2501 7501 {fields} c0");
        descriptor::is_small(&bytes(&all))
    };
    let many = |part: &str, times: usize| part.repeat(times);
    assert!(is_small("960004 8102"));
    // What was pushed is there again after the pop.
    assert!(is_small("9501 a4 97ffffff7f b4 8102"));
    assert!(!is_small("97ffffff7f a4 9501 b4 8102"));
    for (what, fields) in [
        ("a count", "97ffffff7f 8102"),
        ("a sum in one report", "960003 8102 0942 960003 8102"),
        (
            "a sum of all",
            &(1..=5)
                .map(|id| format!("850{id} 0942 960004 8102"))
                .collect::<String>(),
        ),
        ("a size", "77ffffff7f 9501 8102"),
        ("a range", "9501 1900 2bffffffff 8102"),
        ("usages", &format!("9501 {} 8102", many("0942", 1100))),
        ("pushes", &many("a4", 40)),
        ("collections", &many("a100", 40)),
        ("a pop too many", "b4"),
        ("a long one", "fe0200 0000"),
        ("half of one", "97ffff"),
    ] {
        assert!(!is_small(fields), "{what}");
    }
}

#[test]
fn what_is_no_touchscreen_is_let_go() {
    // A mouse.
    let mouse = "05010902a1010901a100050919012903150025019503750181029501750581010501093009311581257f750895028106c0c0";
    let mouse = format!("{{\"descriptor\":\"{mouse}\"}}\n");
    // A touchscreen that has more in it than one can have. Without that it would be read.
    let tap = recording("tap");
    let more = "0600ff0901a1010901150026ff0075089600208102c0\"}";
    let large = tap.replacen("\"}", more, 1);
    let line = Point {
        touch: [0.5, 0.5],
        at: [0.5, 0.5],
    };
    let line = Mapping {
        points: Some([line; 4]),
        ..Mapping::default()
    };
    // Two of them are one place, though all four together are no line.
    let near = [[0.1, 0.1], [0.9, 0.1], [0.9, 0.9], [0.895, 0.895]];
    let near = Mapping {
        points: Some(near.map(|touch| Point { touch, at: touch })),
        ..Mapping::default()
    };
    // It says of no report how many fingers are in it, and there is room for 65.
    let finger = "0922a10209421500250175019501810295078103050109300931268000750895028102050dc0";
    let crowd = format!("050d0904a101{}c0", finger.repeat(65));
    assert!(descriptor::is_small(
        &(0..crowd.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&crowd[i..i + 2], 16).expect("hex"))
            .collect::<Vec<_>>()
    ));
    let crowd = format!("{{\"descriptor\":\"{crowd}\"}}\n");
    for (name, text, mapping) in [
        ("crowd", crowd, Mapping::default()),
        ("near", tap.clone(), near),
        ("mouse", mouse, Mapping::default()),
        (
            "nothing",
            "{\"descriptor\":\"\"}\n".into(),
            Mapping::default(),
        ),
        ("large", large, Mapping::default()),
        ("line", tap, line),
    ] {
        let played = Played::new(name, &text, mapping);
        assert!(
            matches!(played.next(), Told::State(State::Wrong(_))),
            "{name}"
        );
    }
}
