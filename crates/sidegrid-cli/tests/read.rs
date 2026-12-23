//! `sidegrid check --read` runs no script, where `sidegrid check` runs them all.
use sidegrid_formats::{Setup, packed};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

#[test]
fn a_script_never_runs_with_read() {
    let checker = Path::new(env!("CARGO_MANIFEST_DIR")).join("../sidegrid-checker/tests");
    let trap = checker.join("packages/acme.trap");
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("read");
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).expect("a folder");
    let file = scratch.join("package.sidegrid");
    fs::write(&file, packed(&trap, &Setup::reading()).expect("packed")).expect("the file");
    let check = |what: &Path, more: &[&str]| -> Output {
        Command::new(env!("CARGO_BIN_EXE_sidegrid-cli"))
            .arg("check")
            .arg(what)
            .args(more)
            .current_dir(&scratch)
            .output()
            .expect("it runs")
    };
    let read = check(&file, &["--read", "--json"]);
    let left = fs::read_dir(&scratch).expect("the folder").count();
    let whole = check(&file, &[]);
    fs::remove_dir_all(&scratch).expect("removed");

    let wanted = fs::read_to_string(checker.join("reports/acme.trap.json")).expect("the report");
    assert_eq!(String::from_utf8_lossy(&read.stdout), wanted);
    assert_eq!((read.status.code(), left), (Some(0), 1));
    // The trap works: whoever runs the scripts hears of both.
    let said = String::from_utf8_lossy(&whole.stdout);
    for script in ["plugin", "effect"] {
        let ran = format!("the {script} of the trap was run");
        assert!(said.contains(&ran), "{said}");
    }
}
