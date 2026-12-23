//! The signed examples that Themely's own tests read too: what is right is believed, and each way to be wrong is refused as what it is.
use serde_json::Value;
use sidegrid_formats::signed::{About, Catalog, Keys, Statement, What, Wrong, stand_in};
use std::collections::BTreeMap;

const EXAMPLES: &str = include_str!("../../../tools/themely/examples.json");

fn word(wrong: &Wrong) -> &'static str {
    match wrong {
        Wrong::Root => "root",
        Wrong::Signature(_) => "signature",
        Wrong::UnknownKey { .. } => "unknown-key",
        Wrong::TakenBack { .. } => "taken-back",
        Wrong::Older { .. } => "older",
        Wrong::Newer(_) => "newer",
        Wrong::Damaged { .. } => "damaged",
        Wrong::Package { .. } => "package",
        Wrong::File => "file",
        Wrong::Folder => "folder",
    }
}

#[test]
fn only_what_themely_signed_for_this_is_believed() {
    let all: Value = serde_json::from_str(EXAMPLES).expect("JSON");
    let text = |own: &Value| own.as_str().expect("a text").to_string();
    stand_in(&text(&all["root"]));
    let first = &all["cases"]["keys"][0];
    let (body, minisig) = (text(&first["body"]), text(&first["minisig"]));
    let keys = Keys::read(body.as_bytes(), &minisig, 0).expect("the list");
    let seen = |what: &str| all["seen"][what].as_u64().expect("a number");
    let (id, version) = (
        text(&all["package"]["id"]),
        text(&all["package"]["version"]),
    );
    let first = &all["cases"]["catalog"][0];
    let (body, minisig) = (text(&first["body"]), text(&first["minisig"]));
    let catalog = Catalog::read(body.as_bytes(), &minisig, &keys, 0).expect("the catalog");
    let listed = catalog.package(&id).expect("the package");
    let file = listed.version(&version).expect("the version");
    assert_eq!(file.check(text(&all["package"]["file"]).as_bytes()), Ok(()));
    assert_eq!(file.check(b"another file"), Err(Wrong::File));
    let about = About {
        id: &id,
        version: &version,
        file: &file.sha256,
    };

    // What is said, by the word for it: nobody can take one for another.
    let mut sentences: BTreeMap<String, &str> = BTreeMap::new();
    for what in ["keys", "catalog", "statement"] {
        for own in all["cases"][what].as_array().expect("cases") {
            let name = format!("{what}: {}", text(&own["name"]));
            let body = text(&own["body"]);
            let bytes = body.as_bytes();
            let minisig = own["minisig"].as_str().unwrap_or_default();
            let read = match what {
                "keys" => Keys::read(bytes, minisig, seen(what)).map(drop),
                "catalog" => Catalog::read(bytes, minisig, &keys, seen(what)).map(drop),
                _ => Statement::read(bytes, &keys, &about).map(|own| {
                    assert_eq!(own.check(&text(&all["package"]["folder"])), Ok(()));
                    assert_eq!(own.check(about.file), Err(Wrong::Folder));
                }),
            };
            let wrong = read.err();
            assert_eq!(
                wrong.as_ref().map(word),
                own["wrong"].as_str(),
                "{name}: {wrong:?}"
            );
            if let Some(wrong) = wrong {
                let before = sentences.insert(wrong.to_string(), word(&wrong));
                assert!(
                    before.is_none_or(|before| before == word(&wrong)),
                    "{wrong}"
                );
            }
        }
    }
    let what = What::Keys;
    let older = Wrong::Older {
        what,
        sequence: 6,
        seen: 7,
    };
    assert!(sentences.contains_key(&older.to_string()));
}
