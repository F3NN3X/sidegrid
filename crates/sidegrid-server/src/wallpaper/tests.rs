//! With a desktop that is only here: nothing reaches that of this PC.
use super::*;
use std::sync::Mutex;

#[derive(Default)]
struct Room {
    now: Found,
    /// The writing that fails, counted from here on. The position is one too.
    fails: Option<usize>,
    /// How often that comes.
    times: usize,
    is_late: bool,
}

#[derive(Clone, Default)]
struct Made(Arc<Mutex<Room>>);

impl Desktop for Made {
    fn find(&self) -> Result<Found, String> {
        Ok(self.0.lock().expect("the desktop").now.clone())
    }

    fn put(&self, pictures: &[(String, PathBuf)], position: Option<i32>) -> Result<(), Fail> {
        let mut room = self.0.lock().expect("the desktop");
        if room.is_late {
            return Err(Fail::Late);
        }
        let fails = room.fails.filter(|_| room.times > 0);
        let mut count = 0;
        let mut may = |room: &mut Room| {
            count += 1;
            if fails == Some(count) {
                room.times -= 1;
                return Err(Fail::No);
            }
            Ok(())
        };
        for at in 0..room.now.pictures.len() {
            let on = room.now.pictures[at].0.clone();
            if let Some((_, file)) = pictures.iter().find(|(own, _)| *own == on) {
                may(&mut room)?;
                room.now.pictures[at].1.clone_from(file);
            }
        }
        if let Some(position) = position {
            may(&mut room)?;
            room.now.position = position;
        }
        Ok(())
    }
}

/// Monitors with the pictures that somebody has on them, and two in the library.
pub struct Desk {
    pub paper: Arc<Wallpaper>,
    pub first: String,
    pub second: String,
    made: Made,
    root: PathBuf,
}

impl Drop for Desk {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

/// How the pictures lie there at first.
const CENTER: i32 = 0;

impl Desk {
    pub fn new(name: &str, monitors: &[(&str, &str)]) -> Self {
        let name = format!("sidegrid-paper-{name}-{}", std::process::id());
        let root = std::env::temp_dir().join(name);
        let store = Arc::new(Store::open(&root, "2.0.0"));
        let add = |name: &str, light: u8| {
            let mut picture = Vec::new();
            let webp = image::codecs::webp::WebPEncoder::new_lossless(&mut picture);
            webp.encode(&[light; 4 * 2 * 3], 4, 2, image::ExtendedColorType::Rgb8)
                .expect("a picture");
            let added = store.add_to_library(name, &picture, (4, 2));
            format!("mine/{}", added.expect("added").0)
        };
        let (first, second) = (add("harbour.webp", 40), add("forest.webp", 90));
        let made = Made::default();
        let paper = Wallpaper::on(Arc::clone(&store), Box::new(made.clone()));
        let desk = Self {
            paper: Arc::new(paper),
            first,
            second,
            made,
            root,
        };
        for (on, picture) in monitors {
            std::fs::write(desk.file(picture), picture).expect("written");
            desk.plugs(((*on).into(), desk.file(picture)));
        }
        desk.change(|room| (room.now.position, room.now.kind) = (CENTER, Some(0)));
        desk
    }

    pub fn file(&self, picture: &str) -> PathBuf {
        self.root.join(format!("{picture}.jpg"))
    }

    fn change<T>(&self, change: impl FnOnce(&mut Room) -> T) -> T {
        change(&mut self.made.0.lock().expect("the desktop"))
    }

    pub fn shows(&self) -> Vec<PathBuf> {
        self.change(|room| {
            room.now
                .pictures
                .iter()
                .map(|(_, file)| file.clone())
                .collect()
        })
    }

    pub fn unplugs(&self, on: &str) -> (String, PathBuf) {
        self.change(|room| {
            let at = room.now.pictures.iter().position(|(own, _)| own == on);
            room.now.pictures.remove(at.expect("it is on"))
        })
    }

    pub fn plugs(&self, one: (String, PathBuf)) {
        self.change(|room| room.now.pictures.push(one));
    }

    fn look(&self) -> Record {
        self.paper.look(&self.first, &[]).expect("a picture")
    }

    fn runs(&self) -> Record {
        let record = self.look();
        assert_eq!(self.paper.put(&record), Ok(()));
        record
    }

    fn fails(&self, at: usize, times: usize) {
        self.change(|room| (room.fails, room.times) = (Some(at), times));
    }

    fn is_as_before(&self) -> bool {
        self.shows() == [self.file("a"), self.file("b")]
            && self.change(|room| room.now.position) == CENTER
    }
}

const TWO: [(&str, &str); 2] = [("one", "a"), ("two", "b")];

fn is_not_now(gone: &Gone, why: &str) -> bool {
    matches!(gone, Gone::NotNow(say) if say.contains(why))
}

#[test]
fn each_monitor_goes_back_by_itself_also_one_that_was_off() {
    let desk = Desk::new("off", &TWO);
    let record = desk.runs();
    // Windows can't read every WebP.
    let left = desk.shows()[0].clone();
    assert_eq!(left.extension().and_then(|end| end.to_str()), Some("jpg"));
    let two = desk.unplugs("two");
    // One that came since has its own, and another one got what the others show.
    let own = desk.file("c");
    desk.plugs(("own".into(), own.clone()));
    desk.plugs(("same".into(), left));
    assert!(is_not_now(&desk.paper.go_back(&record), "off"));
    assert_eq!(desk.shows(), [desk.file("a"), own.clone(), desk.file("a")]);
    desk.plugs(two);
    assert_eq!(desk.paper.go_back(&record), Gone::Back);
    let all = [desk.file("a"), own, desk.file("a"), desk.file("b")];
    assert_eq!(desk.shows(), all);
}

#[test]
fn what_was_done_by_half_is_done_the_next_time() {
    let desk = Desk::new("half", &TWO);
    // The second monitor, and then what comes after both.
    for at in [2, 3] {
        let record = desk.runs();
        desk.fails(at, 1);
        assert!(is_not_now(&desk.paper.go_back(&record), "didn't take"));
        assert!(!desk.is_as_before());
        assert_eq!(desk.paper.go_back(&record), Gone::Back);
        assert!(desk.is_as_before());

        // Nothing came of it, and all is as it was.
        let record = desk.look();
        desk.fails(at, 1);
        let went = desk.paper.put(&record).expect_err("it fails");
        assert!(went.is_back && desk.is_as_before());
    }
    let record = desk.look();
    // Sidegrid ends in the middle of it: one monitor has it, and nothing lies otherwise yet.
    desk.change(|room| room.now.pictures[0].1.clone_from(&record.monitors[0].left));
    assert_eq!(desk.paper.go_back(&record), Gone::Back);
    assert!(desk.is_as_before());

    desk.change(|room| room.is_late = true);
    let went = desk.paper.put(&record).expect_err("it hangs");
    assert!(!went.is_back, "it can still come");
}

#[test]
fn an_undoing_that_fails_too_says_so() {
    let desk = Desk::new("undo", &TWO);
    let record = desk.look();
    // The first picture is there, the second isn't, and then the first doesn't go.
    desk.change(|room| (room.fails, room.times) = (Some(2), 1));
    let made = desk.made.clone();
    let left = record.monitors[0].left.clone();
    let both = [("one".to_string(), left.clone()), ("two".to_string(), left)];
    assert_eq!(made.put(&both, Some(FILL)), Err(Fail::No));
    desk.fails(1, 1);
    let went = desk.paper.put(&record).expect_err("it fails");
    assert!(went.is_back, "the first goes back by itself");
    desk.fails(1, 2);
    desk.change(|room| room.now.pictures[0].1.clone_from(&record.monitors[0].left));
    let went = desk.paper.put(&record).expect_err("it fails");
    assert!(!went.is_back);
    assert_eq!(desk.paper.go_back(&record), Gone::Back);
    assert!(desk.is_as_before());
}

#[test]
fn a_file_that_is_another_picture_by_now_comes_from_the_copy() {
    let desk = Desk::new("copy", &TWO);
    let record = desk.runs();
    std::fs::write(desk.file("a"), "another one").expect("written");
    std::fs::remove_file(desk.file("b")).expect("gone");
    assert_eq!(desk.paper.go_back(&record), Gone::Back);
    let read = |file: &PathBuf| std::fs::read_to_string(file).expect("a file");
    assert_eq!(
        desk.shows().iter().map(read).collect::<Vec<_>>(),
        ["a", "b"]
    );
    // It is as before, and another desktop can still have what the scene gave it.
    assert_eq!(desk.paper.go_back(&record), Gone::Already);
    let slashes = |file: &PathBuf| file.to_string_lossy().contains('/');
    assert!(!desk.shows().iter().any(slashes));
}

#[test]
fn a_monitor_that_came_between_two_runs_gets_what_the_others_had() {
    for (first, then) in [("one", "two"), ("two", "one")] {
        let desk = Desk::new("between", &[(first, "a")]);
        let before = desk.runs();
        // Windows gives it what the other one shows, and lists it before that one or after it.
        let same = (then.to_string(), desk.shows()[0].clone());
        desk.change(|room| {
            let at = usize::from(then == "two");
            room.now.pictures.insert(at, same);
        });
        let again = desk.paper.look(&desk.second, &[]).expect("a picture");
        let again = again.after(&before);
        assert_eq!(desk.paper.put(&again), Ok(()));
        assert_eq!(desk.paper.go_back(&again), Gone::Back);
        assert_eq!(desk.shows(), [desk.file("a"), desk.file("a")]);
    }
}

#[test]
fn what_somebody_chose_since_is_theirs() {
    let desk = Desk::new("theirs", &TWO);
    let record = desk.runs();
    let choose = |at: usize| {
        let own = desk.file("c");
        desk.change(|room| room.now.pictures[at].1 = own);
    };
    choose(1);
    assert!(matches!(desk.paper.go_back(&record), Gone::Mostly(why) if why.contains("another")));
    assert_eq!(desk.shows(), [desk.file("a"), desk.file("c")]);
    let record = Record {
        position: 2,
        ..record
    };
    choose(0);
    desk.change(|room| room.now.position = FILL);
    // Another desktop of Windows shows others too.
    assert!(is_not_now(&desk.paper.go_back(&record), "another desktop"));
    assert_eq!(desk.change(|room| room.now.position), FILL);
    desk.change(|room| room.now.is_slideshow = true);
    assert!(is_not_now(&desk.paper.go_back(&record), "slideshow"));
    assert!(desk.paper.look("mine/stranger.jpg", &[]).is_err());
}
