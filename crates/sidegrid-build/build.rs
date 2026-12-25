//! Writes what app.json says as Rust.
use serde_json::Value;
use std::path::Path;
use std::{env, fs};

const TEXTS: [&str; 4] = ["name", "program", "folder", "scripts"];
const UPDATES: [&str; 3] = ["installer", "site", "lists"];

fn main() {
    println!("cargo:rerun-if-changed=app.json");
    let json = fs::read_to_string("app.json").expect("app.json");
    let all: Value = serde_json::from_str(&json).expect("app.json is JSON");
    let is_trial = env::var_os("CARGO_FEATURE_TRIAL").is_some();
    let is = if is_trial {
        Some("trial")
    } else {
        all["is"].as_str()
    };
    let is = is.filter(|is| ["preview", "real", "trial"].contains(is));
    let is = is.expect(r#""is" in app.json is preview or real"#);
    let texts = |is: &str, names: &[&str]| {
        let text = |name: &&str| {
            let text = all["builds"][is][name].as_str().expect(name);
            format!("{name}: {text:?}")
        };
        names.iter().map(text).collect::<Vec<_>>().join(", ")
    };
    let build = |is: &str| {
        let port = all["builds"][is]["port"].as_u64().expect("a port");
        format!("Build {{ {}, port: {port} }}", texts(is, &TEXTS))
    };
    let code = format!(
        "/// This one.\npub const THIS: Build = {};\n\
         /// Its updates.\npub const UPDATES: Updates = Updates {{ {} }};\n\
         /// The one that was before the real one.\npub const PREVIEW: Build = {};\n\
         /// Whether this is the real one: it has the name and the place of InfoPanel Studio 1.4.\npub const IS_REAL: bool = {};\n",
        build(is),
        texts(is, &UPDATES),
        build("preview"),
        is == "real",
    );
    let out = env::var_os("OUT_DIR").expect("a folder");
    fs::write(Path::new(&out).join("app.rs"), code).expect("written");
}
