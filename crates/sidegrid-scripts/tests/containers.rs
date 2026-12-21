//! Every package has an AppContainer of its own, and it can be removed. Alone in its file, because it removes all of them.
#![cfg(windows)]
use sidegrid_scripts::{Helper, Limits, Script, probe, remove_all_containers, remove_container};

const PROGRAM: &str = env!("CARGO_BIN_EXE_sidegrid-script-helper");

#[test]
fn containers_go_one_by_one_or_all_at_once() {
    let none: [&str; 0] = [];
    let start = |name: &str| {
        let helper = Helper::new(name, PROGRAM, none);
        let script = Script::load("export const a = 1;", Limits::default(), &helper);
        script.expect("it starts");
        probe::kept_for(name).expect("it is there")
    };
    let is_there = |(folder, keys): &(std::path::PathBuf, [String; 3])| {
        let keys: Vec<bool> = keys.iter().map(|key| probe::reads_key(key)).collect();
        assert!(
            keys.iter().all(|k| *k == folder.exists()),
            "{folder:?} {keys:?}"
        );
        keys[0]
    };
    let [one, two, three] = ["one", "two", "three"].map(start);
    assert_eq!([&one, &two, &three].map(is_there), [true; 3]);
    remove_container("one").expect("it can be removed");
    assert_eq!([&one, &two, &three].map(is_there), [false, true, true]);
    remove_container("one").expect("that there is none is no error");
    remove_all_containers().expect("the others can be removed");
    assert_eq!([&two, &three].map(is_there), [false, false]);
}
