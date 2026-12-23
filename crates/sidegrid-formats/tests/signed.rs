//! The signed examples that Themely's own tests read too: what is right is believed, and each way to be wrong is refused as what it is.
use serde_json::Value;
use sidegrid_formats::signed::{
    About, Catalog, Keys, Market, State, Statement, What, Wrong, off, stand_in,
};
use std::collections::BTreeMap;
use std::sync::LazyLock;

const EXAMPLES: &str = include_str!("../../../tools/themely/examples.json");
/// The examples, whose root is the root from then on.
static ALL: LazyLock<Value> = LazyLock::new(|| {
    let all: Value = serde_json::from_str(EXAMPLES).expect("JSON");
    stand_in(&text(&all["root"]));
    all
});

fn text(own: &Value) -> String {
    own.as_str().expect("a text").to_string()
}

fn keys(own: &Value) -> Keys {
    Keys::read(text(&own["body"]).as_bytes(), &text(&own["minisig"]), 0).expect("a list")
}

fn catalog(own: &Value, keys: &Keys, seen: &BTreeMap<String, u64>) -> Result<Catalog, Wrong> {
    let minisig = own["minisig"].as_str().unwrap_or_default();
    Catalog::read(text(&own["body"]).as_bytes(), minisig, keys, seen)
}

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
    let all = &*ALL;
    let keys = keys(&all["cases"]["keys"][0]);
    let seen = all["seen"]["keys"].as_u64().expect("a number");
    let by_key: BTreeMap<String, u64> =
        serde_json::from_value(all["seen"]["catalog"].clone()).expect("numbers");
    let (id, version) = (
        text(&all["package"]["id"]),
        text(&all["package"]["version"]),
    );
    let first = catalog(&all["cases"]["catalog"][0], &keys, &by_key).expect("the catalog");
    let listed = first.package(&id).expect("the package");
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
                "keys" => Keys::read(bytes, minisig, seen).map(drop),
                "catalog" => catalog(own, &keys, &by_key).map(|read| {
                    let wanted = own.get("versions").and_then(Value::as_array);
                    let versions = read.packages[0].versions.iter();
                    let versions: Vec<_> = versions.map(|own| own.version.as_str()).collect();
                    assert!(
                        wanted.is_none_or(|wanted| *wanted == versions),
                        "{name}: {versions:?}"
                    );
                }),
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

#[test]
fn a_stolen_key_does_no_harm_once_it_is_taken_back() {
    let (all, mut market) = (&*ALL, Market::default());
    let before = keys(&all["stolen"]["keys"]);
    let highest = catalog(&all["stolen"]["catalog"], &before, &market.catalog).expect("believed");
    assert_eq!(highest.sequence, (1 << 53) - 1);
    market.saw(&highest);
    let real = &all["cases"]["catalog"][0];
    let older = catalog(real, &before, &market.catalog);
    assert!(matches!(older, Err(Wrong::Older { .. })));

    // It is kept as it was written, and the next list takes the key back.
    let written = serde_json::to_vec(&market).expect("JSON");
    let mut market = Market::parse(&written).expect("the same");
    let now = keys(&all["cases"]["keys"][0]);
    let real = catalog(real, &now, &market.catalog).expect("the real one is believed");
    market.saw(&real);
    let again = catalog(&all["stolen"]["catalog"], &now, &market.catalog);
    assert!(matches!(again, Err(Wrong::TakenBack { .. })));
    let id = text(&all["package"]["id"]);
    let about = |version| About {
        id: &id,
        version,
        file: "",
    };
    let pulled = off(&about("2.0.0"), b"", &now, Some(&real)).expect("off");
    assert_eq!(pulled.state, State::Pulled);

    // What it signed is off without a catalog too.
    let mut cases = all["cases"]["statement"].as_array().expect("cases").iter();
    let own = cases
        .find(|own| own["wrong"] == "taken-back")
        .expect("one of it");
    let version = text(&all["package"]["version"]);
    let own = off(&about(&version), text(&own["body"]).as_bytes(), &now, None).expect("off");
    assert_eq!(own.state, State::Unvouched);
    assert!(own.why.contains("took back"), "{}", own.why);
}
