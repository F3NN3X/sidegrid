//! What came with a later version: an older Sidegrid refuses it, and can say why only when the package says what it needs.
use super::{Scratch, change, helper};
use serde_json::{Value, json};
use sidegrid_formats::{Kind, Setup, VERSION, check_package, create};

#[test]
fn a_package_with_something_of_a_later_version_says_which_it_needs() {
    type Change = fn(&mut Value);
    let cases: [(&str, Kind, &str, Change); 6] = [
        ("\"smooth\"", Kind::Theme, "themes/new/theme.json", |doc| {
            doc["elements"]["trend"]["smooth"] = true.into();
        }),
        ("\"glow\"", Kind::Theme, "themes/new/theme.json", |doc| {
            doc["elements"]["trend"]["glow"] = "soft".into();
        }),
        ("\"rings\"", Kind::Theme, "themes/new/theme.json", |doc| {
            doc["elements"]["rings"]["thick"] = 1.5.into();
        }),
        (
            "\"smooth\"",
            Kind::Screen,
            "screens/new/screen.json",
            |doc| {
                doc["pages"][0]["cards"][0]["look"] = json!({ "smooth": true });
            },
        ),
        (
            "\"ringThick\"",
            Kind::Screen,
            "screens/new/screen.json",
            |doc| {
                doc["pages"][0]["cards"][0]["look"] = json!({ "ringThick": 1.5 });
            },
        ),
        (
            "\"waits\"",
            Kind::Widget,
            "widgets/new/widget.json",
            |doc| {
                doc["view"] = json!({ "image": "media.cover", "waits": true });
            },
        ),
    ];
    for (what, kind, file, put) in cases {
        let scratch = Scratch::new("since");
        let folder = create(kind, "acme.new", &scratch.0).expect("a package");
        change(&folder.join(file), put);
        let said = || {
            let report = check_package(&folder, &Setup::new(helper()));
            let found = report.findings.iter().find(|f| f.at == "needs.sidegrid");
            (found.map(|f| f.problem.clone()), report.errors())
        };
        let (problem, _) = said();
        assert!(
            problem.is_some_and(|problem| problem.contains(what)),
            "{what}"
        );
        let version = VERSION.split('-').next();
        change(&folder.join("sidegrid.json"), |doc| {
            doc["needs"] = json!({ "sidegrid": version })
        });
        assert_eq!(said(), (None, 0), "{what}");
    }
}
