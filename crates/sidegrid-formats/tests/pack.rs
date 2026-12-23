//! `sidegrid pack`, `sidegrid new` and reading a `.sidegrid` file back: the same bytes everywhere, and no archive trusted.
use sidegrid_formats::{Helper, Kind, Refused, Setup, check_file, check_package, create, pack};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

fn setup() -> Setup {
    let program = env!("CARGO_BIN_EXE_sidegrid-formats-helper");
    Setup::new(Helper::new("sidegrid check in pack", program, [""; 0]).passing())
}

/// A folder of its own for one test, which is removed with it.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "sidegrid-pack-test-{}-{}",
            std::process::id(),
            MADE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("scratch folder");
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The same package twice gives the same bytes, and what is read back is what was in the folder: without `dev/`, hidden files and
/// what the format has no place for.
#[test]
fn packing_is_the_same_everywhere_and_reads_back_as_it_was() {
    let scratch = Scratch::new();
    let folder = create(Kind::Plugin, "acme.demo", &scratch.0).expect("a new plugin");
    fs::write(folder.join("dev/notes.txt"), "not packed").expect("a note");
    fs::write(folder.join(".hidden"), "not packed").expect("a hidden file");
    fs::write(folder.join("stray.txt"), "not packed").expect("a stray file");
    fs::create_dir_all(folder.join("widgets/one/files")).expect("a widget");
    fs::copy(
        create(Kind::Widget, "acme.other", &scratch.0)
            .expect("a new widget")
            .join("widgets/other/widget.json"),
        folder.join("widgets/one/widget.json"),
    )
    .expect("a widget file");
    fs::write(folder.join("widgets/one/files/a.png"), [7u8; 5000]).expect("a picture");

    let (one, two) = (
        scratch.0.join("one.sidegrid"),
        scratch.0.join("two.sidegrid"),
    );
    pack(&folder, Some(&one), &setup()).expect("packed");
    pack(&folder, Some(&two), &setup()).expect("packed again");
    assert_eq!(fs::read(&one).expect("one"), fs::read(&two).expect("two"));

    let mut archive = ZipArchive::new(fs::File::open(&one).expect("the file")).expect("a zip");
    let mut found = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).expect("an entry");
        let name = String::from_utf8_lossy(entry.name_raw()).to_string();
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("its bytes");
        assert_eq!(
            entry.last_modified().map(|t| t.year()),
            Some(1980),
            "{name}"
        );
        let wanted = fs::read(folder.join(name.strip_prefix("acme.demo/").expect("in the folder")))
            .expect("the file it came from");
        assert_eq!(bytes, wanted, "{name}");
        found.push(name);
    }
    let mut sorted = found.clone();
    sorted.sort();
    assert_eq!(found, sorted, "the entries are in the order of their names");
    assert!(
        found
            .iter()
            .all(|n| !n.contains("dev/") && !n.contains(".hidden") && !n.contains("stray")),
        "{found:?}"
    );
    assert_eq!(found.len(), 6, "{found:?}");

    let report = check_file(&one, &[], &setup());
    assert_eq!(report.errors(), 0, "{}", report.to_text());
    assert_eq!(
        fs::read_dir(&scratch.0).expect("scratch").count(),
        4,
        "the unpacking left nothing behind"
    );
}

/// A package with errors in it is not packed, and what a new package starts from passes the strictest check.
#[test]
fn a_package_with_errors_is_refused_and_a_new_one_is_clean() {
    let scratch = Scratch::new();
    for (kind, id) in [
        (Kind::Plugin, "acme.a-plugin"),
        (Kind::Widget, "acme.a-widget"),
        (Kind::Theme, "acme.a-theme"),
        (Kind::Screen, "acme.a-screen"),
    ] {
        let folder = create(kind, id, &scratch.0).expect("a new package");
        let report = check_package(&folder, &setup());
        assert!(
            report
                .findings
                .iter()
                .all(|f| f.level == sidegrid_formats::Level::Note),
            "{id}\n{}",
            report.to_text()
        );
        assert!(
            create(kind, id, &scratch.0).is_err(),
            "an existing folder is never touched"
        );
    }
    assert!(create(Kind::Widget, "Acme.Bad", &scratch.0).is_err());
    let folder = scratch.0.join("acme.a-widget");
    fs::write(folder.join("widgets/a-widget/widget.json"), "{").expect("broken");
    let out = scratch.0.join("never.sidegrid");
    assert!(matches!(
        pack(&folder, Some(&out), &setup()),
        Err(Refused::Mistakes(_))
    ));
    assert!(!out.exists());
}

/// An entry of an archive: its name, its bytes and its unix mode. A name that ends in / is a folder.
type Entry<'a> = (&'a str, Vec<u8>, u32);

/// An archive made to hurt, written as `patch` has it changed afterwards.
fn hostile(scratch: &Path, entries: &[Entry<'_>], patch: &dyn Fn(Vec<u8>) -> Vec<u8>) -> PathBuf {
    static MADE: AtomicUsize = AtomicUsize::new(0);
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes, mode) in entries {
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .system(zip::System::Unix)
            .external_attributes(mode << 16);
        if name.ends_with('/') {
            writer
                .add_directory(name.to_string(), options)
                .expect("a folder");
        } else {
            writer
                .start_file(name.to_string(), options)
                .expect("an entry");
            writer.write_all(bytes).expect("its bytes");
        }
    }
    let path = scratch.join(format!(
        "hostile-{}.sidegrid",
        MADE.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(
        &path,
        patch(writer.finish().expect("finished").into_inner()),
    )
    .expect("the file");
    path
}

fn replaced(from: &'static str, to: &'static str, times: usize) -> impl Fn(Vec<u8>) -> Vec<u8> {
    move |mut bytes| {
        let (from, to) = (from.as_bytes(), to.as_bytes());
        let mut done = 0;
        let mut at = 0;
        while done < times && at + from.len() <= bytes.len() {
            if bytes[at..at + from.len()] == *from {
                bytes[at..at + to.len()].copy_from_slice(to);
                done += 1;
                at += from.len();
            } else {
                at += 1;
            }
        }
        bytes
    }
}

/// Seven bytes of nothing between the first entry and the next: where one reader would not look, and another would.
fn with_a_gap(bytes: Vec<u8>) -> Vec<u8> {
    with_more(bytes, false)
}

/// The same, and the first entry says that they are its own: behind the end of its data, where nobody looks.
fn with_a_tail(bytes: Vec<u8>) -> Vec<u8> {
    with_more(bytes, true)
}

fn with_more(mut bytes: Vec<u8>, inside: bool) -> Vec<u8> {
    let word = |b: &[u8], at: usize| usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
    let long = |b: &[u8], at: usize| u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let end = bytes.len() - 22;
    let (directory, entries) = (long(&bytes, end + 16) as usize, word(&bytes, end + 10));
    let first_end = 30 + word(&bytes, 26) + word(&bytes, 28) + long(&bytes, 18) as usize;
    let mut at = directory;
    if inside {
        for size in [18, directory + 20] {
            let longer = long(&bytes, size) + 7;
            bytes[size..size + 4].copy_from_slice(&longer.to_le_bytes());
        }
    }
    for _ in 0..entries {
        let offset = long(&bytes, at + 42);
        if offset as usize >= first_end {
            bytes[at + 42..at + 46].copy_from_slice(&(offset + 7).to_le_bytes());
        }
        at += 46 + word(&bytes, at + 28) + word(&bytes, at + 30) + word(&bytes, at + 32);
    }
    let moved = (directory as u32 + 7).to_le_bytes();
    let end = end + 7;
    bytes.splice(first_end..first_end, [0u8; 7]);
    bytes[end + 16..end + 20].copy_from_slice(&moved);
    bytes
}

#[test]
fn an_archive_made_to_hurt_is_refused_and_unpacks_nothing_that_stays() {
    let scratch = Scratch::new();
    let manifest =
        br#"{"format":1,"title":"A","version":"1.0.0","author":"a","license":"MIT"}"#.to_vec();
    let file = |name: &'static str| (name, b"x".to_vec(), 0o644u32);
    let many: Vec<(String, Vec<u8>, u32)> = (0..2001)
        .map(|i| (format!("acme.p/f{i}.txt"), vec![], 0o644))
        .collect();
    let many: Vec<Entry<'_>> = many
        .iter()
        .map(|(n, b, m)| (n.as_str(), b.clone(), *m))
        .collect();
    let folders: Vec<(String, Vec<u8>, u32)> = (0..501)
        .map(|i| (format!("acme.p/screens/s{i}/"), vec![], 0o755))
        .collect();
    let folders: Vec<Entry<'_>> = folders
        .iter()
        .map(|(n, b, m)| (n.as_str(), b.clone(), *m))
        .collect();
    let long = format!("acme.p/widgets/a/files/{}.png", "x".repeat(190));
    let deep = "acme.p/widgets/a/files/1/2/3/4/5/6/7/x.png";
    let none = |bytes: Vec<u8>| bytes;
    type Row<'a> = (Vec<Entry<'a>>, &'a str, Box<dyn Fn(Vec<u8>) -> Vec<u8>>);
    let cases: Vec<Row<'_>> = vec![
        (
            vec![file("acme.p/../evil.txt")],
            "leaves the folder",
            Box::new(none),
        ),
        (vec![file("/evil.txt")], "root of a drive", Box::new(none)),
        (vec![file("C:/evil.txt")], "colon", Box::new(none)),
        (
            vec![file("acme.p/sidegrid.json:stream")],
            "colon",
            Box::new(none),
        ),
        (vec![file("acme.p\\evil.txt")], "backslash", Box::new(none)),
        (
            vec![file("acme.p/widgets/con.txt")],
            "device",
            Box::new(none),
        ),
        (
            vec![file("acme.p/widgets/COM\u{b9}/widget.json")],
            "device",
            Box::new(none),
        ),
        (
            vec![file("acme.p/widgets/conin$/widget.json")],
            "device",
            Box::new(none),
        ),
        (
            vec![file("acme.p/widgets/a/files/con .png")],
            "space before the dot",
            Box::new(none),
        ),
        (
            vec![file("acme.p/trailing.")],
            "dot or a space",
            Box::new(none),
        ),
        (
            vec![
                file("acme.p/widgets/A/widget.json"),
                file("acme.p/widgets/a/widget.json"),
            ],
            "one name to Windows",
            Box::new(none),
        ),
        (
            vec![
                file("acme.p/widgets/a/widget.json"),
                file("acme.p/Widgets/b/widget.json"),
            ],
            "one name to Windows",
            Box::new(none),
        ),
        (
            vec![("acme.p/link", b"/etc/passwd".to_vec(), 0o120_777)],
            "is a link",
            Box::new(none),
        ),
        (
            vec![("acme.p/README.md", b"x".to_vec(), 0o020_644)],
            "not a regular file",
            Box::new(none),
        ),
        (
            vec![file("acme.p/a.txt"), file("other/b.txt")],
            "has one folder",
            Box::new(none),
        ),
        (
            vec![file("loose.txt")],
            "not in the package's folder",
            Box::new(none),
        ),
        // Only what is a known part of a package, spelled exactly, comes in.
        (
            vec![file("acme.p/PLUGIN/plugin.json")],
            "not a part of a package",
            Box::new(none),
        ),
        (
            vec![file("acme.p/Widgets/a/widget.json")],
            "not a part of a package",
            Box::new(none),
        ),
        (
            vec![file("acme.p/dev/answer.json")],
            "not a part of a package",
            Box::new(none),
        ),
        (
            vec![file("acme.p/widgets/a/files/a.bak")],
            "not a part of a package",
            Box::new(none),
        ),
        (
            vec![file("acme.p/.hidden")],
            "not a part of a package",
            Box::new(none),
        ),
        (
            vec![
                file("acme.p/widgets/a/files/aa.png"),
                file("acme.p/widgets/a/files/ab.png"),
            ],
            "same name",
            Box::new(replaced("ab.png", "aa.png", 4)),
        ),
        (vec![file(deep)], "deeper than", Box::new(none)),
        (
            vec![file(".lock/sidegrid.json")],
            "begins with a dot",
            Box::new(none),
        ),
        (folders, "folders, and 500", Box::new(none)),
        (
            vec![(
                "acme.p/widgets/a/files/zeros.png",
                vec![0u8; 20 * 1024 * 1024],
                0o644,
            )],
            "unpacks to more than",
            Box::new(none),
        ),
        (many, "2000 is the most", Box::new(none)),
        (
            vec![("acme.p/README.md", b"x".to_vec(), 0o644)],
            "does not fit",
            Box::new(replaced("README.md", "README.mx", 1)),
        ),
        (
            vec![file("acme.p/README.md"), file("acme.p/LICENSE")],
            "one after the other",
            Box::new(with_a_gap),
        ),
        (
            vec![file("acme.p/README.md"), file("acme.p/LICENSE")],
            "behind its data",
            Box::new(with_a_tail),
        ),
        // The count in the end record is the count of entries, or the file is not read.
        (
            vec![file("acme.p/README.md")],
            "",
            Box::new(|mut b: Vec<u8>| {
                let at = b.len() - 22;
                b[at + 8] += 1;
                b[at + 10] += 1;
                b
            }),
        ),
        (
            vec![file("acme.p/README.md")],
            "after its end record",
            Box::new(|mut b: Vec<u8>| {
                b.extend_from_slice(b"junk");
                b
            }),
        ),
        (
            vec![file("acme.p/README.md")],
            "",
            Box::new(|mut b: Vec<u8>| {
                let mut front = b"junk".to_vec();
                front.append(&mut b);
                front
            }),
        ),
        (
            vec![(long.as_str(), b"x".to_vec(), 0o644)],
            "longer than",
            Box::new(none),
        ),
    ];
    let into = scratch.0.join("into");
    fs::create_dir(&into).expect("a folder");
    for (n, (entries, text, patch)) in cases.into_iter().enumerate() {
        let mut entries = entries;
        entries.push(("acme.p/sidegrid.json", manifest.clone(), 0o644));
        let path = hostile(&scratch.0, &entries, patch.as_ref());
        let report = check_file(&path, &[], &setup());
        let said = report
            .findings
            .iter()
            .any(|f| f.problem.contains(text) || f.fix.contains(text));
        assert!(
            said && report.errors() > 0,
            "case {n}: wanted {text:?}, got:\n{}",
            report.to_text()
        );
        // The same way into a folder that no other test uses, where what is left behind can be seen.
        let bytes = fs::read(&path).expect("the archive");
        drop(
            sidegrid_formats::unpack_in(&bytes, &into).map(|package| package.check(&[], &setup())),
        );
        let left = fs::read_dir(&into).expect("its folder").count();
        assert_eq!(left, 0, "case {n}: an unpacking folder was left behind");
    }
}

/// A folder that spells a part of a package with other letters is an error, and its listing is what decides.
#[test]
fn a_folder_is_held_to_the_names_it_lists_and_a_file_that_is_not_taken_is_named() {
    let scratch = Scratch::new();
    let folder = scratch.0.join("acme.demo");
    fs::create_dir_all(folder.join("PLUGIN")).expect("a folder");
    fs::write(folder.join("PLUGIN/plugin.json"), "{}").expect("a file");
    fs::write(
        folder.join("sidegrid.json"),
        r#"{"format":1,"title":"A","version":"1.0.0","author":"a","license":"MIT"}"#,
    )
    .expect("a manifest");
    let report = check_package(&folder, &setup());
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.level == sidegrid_formats::Level::Error
                && f.problem.contains("other letters")),
        "{}",
        report.to_text()
    );

    let made = create(Kind::Widget, "acme.other", &scratch.0).expect("a new widget");
    fs::create_dir_all(made.join("widgets/other/files")).expect("a folder");
    fs::write(made.join("widgets/other/files/a.bak"), "x").expect("a file");
    fs::write(made.join("widgets/other/files/a.png"), "x").expect("a file");
    let report = check_package(&made, &setup());
    assert!(
        report.findings.iter().any(|f| f.at.is_empty()
            && f.file.ends_with("a.bak")
            && f.problem.contains("left out")),
        "{}",
        report.to_text()
    );
    let packed = pack(&made, Some(&scratch.0.join("o.sidegrid")), &setup()).expect("packed");
    assert_eq!(
        packed.left_out,
        vec!["widgets/other/files/a.bak".to_string()]
    );

    // Only a .sidegrid file is written over, and only by a finished one.
    assert!(pack(&made, Some(&made.join("sidegrid.json")), &setup()).is_err());
    let long = made.join(format!("widgets/other/files/{}.png", "x".repeat(190)));
    fs::write(&long, "x").expect("a long name");
    let out = scratch.0.join("never.sidegrid");
    assert!(matches!(
        pack(&made, Some(&out), &setup()),
        Err(Refused::Cannot(_))
    ));
    assert!(!out.exists());
}

/// A notice of work of others at the top is part of a package and goes in; a file that a package needs is never left out because
/// it is hidden.
#[test]
fn a_notice_goes_in_and_a_needed_hidden_file_is_never_left_out() {
    let scratch = Scratch::new();
    let folder = create(Kind::Theme, "acme.looks", &scratch.0).expect("a new theme");
    fs::write(folder.join("LICENSE-fonts.txt"), "A font, by someone.").expect("a notice");
    fs::write(folder.join("LICENSE-bad name.txt"), "x").expect("not a notice");
    let out = scratch.0.join("a.sidegrid");
    let packed = pack(&folder, Some(&out), &setup()).expect("packed");
    assert_eq!(packed.left_out, vec!["LICENSE-bad name.txt".to_string()]);
    let mut archive = ZipArchive::new(fs::File::open(&out).expect("the file")).expect("a zip");
    assert!(archive.by_name("acme.looks/LICENSE-fonts.txt").is_ok());

    if cfg!(windows) {
        let widget = folder.join("themes/looks/theme.json");
        let hidden = std::process::Command::new("attrib")
            .arg("+h")
            .arg(&widget)
            .status()
            .expect("attrib");
        assert!(hidden.success());
        let again = scratch.0.join("b.sidegrid");
        let refused = pack(&folder, Some(&again), &setup());
        let _ = std::process::Command::new("attrib")
            .arg("-h")
            .arg(&widget)
            .status();
        match refused {
            Err(Refused::Cannot(why)) => assert!(why.contains("themes/looks/theme.json"), "{why}"),
            other => panic!("a needed hidden file was packed or left out: {other:?}"),
        }
        assert!(!again.exists());
    }
}

/// An SVG of a package is packed as it is written clean: the comments an editor left are not in the archive, and the same
/// folder still gives the same bytes. The package's own icon and an SVG in a widget's files are checked like any picture.
#[test]
fn svgs_are_packed_clean_and_checked_wherever_they_lie() {
    let scratch = Scratch::new();
    let folder = create(Kind::Plugin, "acme.pic", &scratch.0).expect("a new plugin");
    fs::create_dir_all(folder.join("widgets/one/files")).expect("a widget");
    fs::copy(
        create(Kind::Widget, "acme.other", &scratch.0)
            .expect("a new widget")
            .join("widgets/other/widget.json"),
        folder.join("widgets/one/widget.json"),
    )
    .expect("a widget file");
    let drawn = "<?xml version=\"1.0\"?>\n<!-- made in an editor -->\n<svg viewBox=\"0 0 10 10\" width=\"48mm\"><title>a\nb</title><path d=\"M0 0L5 5\" stroke=\"#112233\"/></svg>\n";
    fs::write(folder.join("widgets/one/files/a.svg"), drawn).expect("a picture");
    fs::write(folder.join("icon.svg"), drawn).expect("an icon");
    let (one, two) = (
        scratch.0.join("one.sidegrid"),
        scratch.0.join("two.sidegrid"),
    );
    pack(&folder, Some(&one), &setup()).expect("packed");
    pack(&folder, Some(&two), &setup()).expect("packed again");
    assert_eq!(fs::read(&one).expect("one"), fs::read(&two).expect("two"));
    let mut archive = ZipArchive::new(fs::File::open(&one).expect("the file")).expect("a zip");
    for name in ["acme.pic/icon.svg", "acme.pic/widgets/one/files/a.svg"] {
        let mut text = String::new();
        archive
            .by_name(name)
            .expect("the entry")
            .read_to_string(&mut text)
            .expect("its text");
        assert!(
            !text.contains("made in an editor") && !text.contains("48mm"),
            "{name}: {text}"
        );
        assert!(text.contains("<path"), "{name}: {text}");
    }

    fs::write(
        folder.join("icon.svg"),
        "<svg viewBox=\"0 0 10 10\"><script/></svg>",
    )
    .expect("a bad icon");
    let report = check_package(&folder, &setup());
    assert!(report.errors() > 0, "{}", report.to_text());
    fs::write(folder.join("icon.svg"), drawn).expect("the icon again");
    fs::write(
        folder.join("widgets/one/files/a.svg"),
        "<svg viewBox=\"0 0 10 10\"><script/></svg>",
    )
    .expect("a bad picture");
    let report = check_package(&folder, &setup());
    assert!(report.errors() > 0, "{}", report.to_text());
}
