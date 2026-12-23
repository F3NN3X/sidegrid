//! What the checker says of two packages, on Windows and on Linux: the same, to the letter.
use sidegrid_formats::{Setup, packed};
use std::fs;
use std::path::Path;
use std::process::Command;

/// The scripts of one of them are a trap: they throw when they are run, and write a file where they can.
#[test]
fn the_same_file_gives_the_same_report_everywhere_and_no_script_is_run() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    for (id, folder) in [
        ("acme.trap", "packages"),
        (
            "f3nn3x.cyberspec",
            "../../sidegrid-formats/tests/fixtures/packages",
        ),
    ] {
        let bytes = packed(&tests.join(folder).join(id), &Setup::reading());
        let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("checker {id}"));
        let _ = fs::remove_dir_all(&scratch);
        fs::create_dir_all(&scratch).expect("a folder");
        let file = scratch.join("package.sidegrid");
        fs::write(&file, bytes.expect("packed")).expect("the file");
        let run = Command::new(env!("CARGO_BIN_EXE_sidegrid-checker"))
            .arg(&file)
            .current_dir(&scratch)
            .output()
            .expect("it runs");
        let left = fs::read_dir(&scratch).expect("the folder").count();
        fs::remove_dir_all(&scratch).expect("removed");
        let said = String::from_utf8(run.stdout).expect("text");
        let report = tests.join(format!("reports/{id}.json"));
        let wanted = fs::read_to_string(&report).unwrap_or_default();
        assert_eq!(
            said,
            wanted,
            "if this is right, it goes into {}",
            report.display()
        );
        assert_eq!((run.status.code(), left), (Some(0), 1), "{id}");
    }
}

/// Where it cannot unpack, that is not the package's fault.
#[test]
fn a_failure_of_the_machine_is_no_refused_package() {
    let tests = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let bytes = packed(&tests.join("packages/acme.trap"), &Setup::reading()).expect("packed");
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("checker good.sidegrid");
    fs::write(&file, bytes).expect("the file");
    let mut run = Command::new(env!("CARGO_BIN_EXE_sidegrid-checker"));
    for name in ["TMP", "TEMP", "TMPDIR"] {
        run.env(name, file.with_file_name("there is none"));
    }
    let run = run.arg(&file).output().expect("it runs");
    fs::remove_file(&file).expect("removed");
    let said = String::from_utf8_lossy(&run.stdout);
    assert_eq!(run.status.code(), Some(2), "{said}");
    assert!(
        said.contains("couldNotLook") && !said.contains("findings"),
        "{said}"
    );
}
