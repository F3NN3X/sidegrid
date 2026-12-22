//! Whether a script says something that is only the user's. All text in it is looked at as any other text, also what is said about the code.
//! The code itself has only names, and those can be the user's too.
use super::own::Parts;
use super::pieces::apart;
use super::text::{is_between, is_four_numbers};
use super::{Left, Own};
use std::collections::BTreeSet;

/// The names of what SVG and the like are made of are addresses nobody goes to.
const NOWHERE: &str = "http://www.w3.org/";

pub fn is_private(code: &str, own: &Own, parts: &Parts) -> bool {
    let all = apart(&code.replace(NOWHERE, "").replace("\r\n", "\n"));
    // With a connection in the name of a value, or a place.
    let is_plain = |text: &str| own.plain(text).as_deref() == Some(text);
    let find = |text: &str| match is_plain(text) {
        true => own.find(text, false, parts),
        false => Some(Left::Value),
    };
    let mut numbers = all.code.split(|c: char| !c.is_ascii_digit() && c != '.');
    if numbers.any(is_four_numbers) || own.is_in_code(&all.code, parts) {
        return true;
    }
    // Where one is put together, only its beginning may be there.
    let is_own =
        |text: &String| text.contains("://") || own.is_id(text, parts) || find(text).is_some();
    if all.quoted.iter().any(is_own) {
        return true;
    }
    // What is said of "state.cores.length" is said of the code, when that is in it.
    let is_in = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.');
    let used: BTreeSet<&str> = all.code.split(|c| !is_in(c)).collect();
    let is_used = |word: &str| {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric());
        let is_number = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
        let mut parts = word.split(['/', '-', '+']);
        word.contains('.') && parts.all(|part| used.contains(part) || is_number(part))
    };
    all.said.iter().any(|text| {
        let words = text.split_inclusive(is_between);
        let found = find(&words.filter(|word| !is_used(word)).collect::<String>());
        // It explains a name with an example: "programs.web-browser.memory".
        found.is_some_and(|what| what != Left::Thing)
    })
}

#[test]
fn a_script_with_something_of_the_users_is_found_and_no_other() {
    let parts = Parts::of(&[]);
    let own = Own {
        connections: vec![
            ("weather".into(), "attic".into()),
            ("obs".into(), "studio".into()),
        ],
        ids: vec!["attic".into(), "cpu".into()],
        words: ["TOWER-PC", "Oslo"].map(String::from).to_vec(),
        names: ["Load", "Anna"].map(String::from).to_vec(),
    };
    let is = |code: &str| is_private(code, &own, &parts);
    for code in [
        "// don't\nconst host = \"192.168.1.20\";",
        "// see https://a.example",
        "const host = 'nas.local';",
        "/* it's\n at nas.lan */",
        "const nas = 1; const at = \"nas.is\";",
        "// ask nas.is",
        "const at = 'tower:8080,x';",
        "w.get('weather.attic.temp')",
        "const place = `attic`;",
        "w.get('batteries.my-phone.level')",
        "const who = 'ANNA';",
        "const pc = \"tower-pc\";",
        "const key = 'Ab3dEf6hIj9kLm2nOp5q';",
        "const at = \"C:\\\\Users\\\\x\";",
        "const at = '\\\\\\\\tower\\\\media';",
        "send('me@tower.anything')",
        "const [a, b] = ['x', 'fritz.box'];",
        "/**\n * NAS: 192.168.1.20\n */\nexport const a = 1;",
        "/*\n * key: Ab3dEf6hIj9kLm2nOp5q\n */",
        "/* key: ab3def6hij9klm2nop5q */ const key = 1;",
        "ask(\"host=192.168.1.20&x=1\");",
        "ask('\\n192.168.1.20', '\\x6eas.lan');",
        "const at = 192.168.1.20;",
        "/* nas */ const x = 1; // nas.is\nconst y = nas => nas;",
        "const say = '<a title=\"it`s\">at nas.lan</a>';",
        "const a = b.replace(/[\"'`]/g, ''); const host = 'nas.lan';",
        "const is = /^nas\\.lan$/;",
        "const is = /https?:\\/\\/nas\\.lan/;",
        "const say = `at ${place ? 'nas.lan' : `x`}`;",
        "const say = `at ${place({ a: 1 })} of nas.anna.family`;",
        "const a = {} / b; const c = 'x'; // it's / nas.lan",
        "const a = 'it is; // nas.lan",
        "// in Oslo it's dark\nconst a = 1;",
        "// it is Anna's",
        "const anna = 1;",
        "const at = `https://${place}.anna.family`;",
    ] {
        assert!(is(code), "{code}");
    }
    for code in [
        "// what the PC does\nexport default ({ read }) => ({ number: read('cpu.load') });",
        "const load = w.get(\"cpu.load\"); const half = load/2;",
        "const a = x ? b : c; draw(\"text\", 1 / 2); // half",
        "(rows) => rows.map((item, box) => item.id + item.to + box.w/2, { width:1920, at: rows.at(-1) });",
        "name.replace(/\\\\d+\\/x/g, '\\\\n'); const m = { file: name };",
        "(a, card) => Math.min(10, a.b.c-1.5*card.at.x);",
        "icons.home + item.cloud / this.net.box.is; console.info(document.body.style);",
        "for (const x of rows) if (x) /'\"/.test(x.id); // it's `one",
        "const a = (b + c) / 2 / d[0] / f(); // box.w/2 of state.cores.length\nstate.cores.length + box.w;",
        "const is = /^https?:\\/\\//i; const time = /\\d+:\\d+/;",
        "/** The file: a list of `rows`, 1.5 px each, as in 1.2.3. */\nconst said = '<b class=\"x\">it\\'s</b>';",
        "read('cpu.load') || w.get(`cpus.${w.set.device}.temp`) || '{cpu.temp} at {now:clock}';",
        "const cpu = 'CPU', of = 'cpu', studio = 'OBS Studio'; draw(`M0 0h${w}v24H0z`);",
    ] {
        assert!(!is(code), "{code}");
    }
    // Those that come with the tests, whoever wrote them.
    let packages = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/packages");
    let mut seen = 0;
    let mut folders = vec![packages];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).expect("read").flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|end| end == "js")
                && !path.ends_with("plugin.js")
            {
                seen += 1;
                assert!(
                    !is(&std::fs::read_to_string(&path).expect("text")),
                    "{path:?}"
                );
            }
        }
    }
    assert!(seen > 4);
}
