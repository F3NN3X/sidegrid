//! Codex' limits, asked for from Codex itself, once the user has switched that on. OpenAI documents the way for other programs
//! (developers.openai.com/codex/app-server): `codex app-server` is started, asked `account/rateLimits/read` over its own input and output,
//! and told to end. Codex signs in with what it keeps itself. That never comes here: not its file, and nothing of it in an answer.
use super::asking::Not;
use super::helper::Helper;
use serde::Deserialize;
use serde_json::{Value, json};
use sidegrid_agent::numbers::Limit;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::time::timeout;

/// Without this Codex also looks for news of its plugins when it starts, which nobody asked for. An older one that doesn't know it says
/// nothing of it.
const ARGS: [&str; 3] = ["-c", "features.plugins=false", "app-server"];
/// How long all of it may take: Codex may have to renew its sign-in first.
const LONGEST: Duration = Duration::from_secs(30);

const NO_PROGRAM: &str = "The Codex that you let Sidegrid start isn't there any more. Stop asking for its limits, and start it again.";
const NO_LOGIN: &str = "Codex isn't signed in with a ChatGPT account, so it has no limits to tell. Sign in there first.";
const TOO_OLD: &str = "This Codex can't tell its limits. Update Codex.";
const OTHER_FORM: &str =
    "Codex' answer about the limits has another form than Sidegrid knows, so none of it is shown.";
const NO_ANSWER: &str =
    "Codex didn't answer when it was asked for the limits. It is tried again later.";

/// Where Codex' own installers put it, below the user's folder: the one for Windows, and npm's in its two shapes.
fn usual(home: &Path) -> Vec<PathBuf> {
    let own = home.join(r"AppData\Local\Programs\OpenAI\Codex\bin\codex.exe");
    [own]
        .into_iter()
        .chain(by_npm(&home.join(r"AppData\Roaming\npm")))
        .collect()
}

/// The program itself, below the folder that has npm's `codex.cmd`: that one would need a shell and Node to start it.
fn by_npm(folder: &Path) -> Vec<PathBuf> {
    let (chip, target) = if cfg!(target_arch = "aarch64") {
        ("codex-win32-arm64", "aarch64-pc-windows-msvc")
    } else {
        ("codex-win32-x64", "x86_64-pc-windows-msvc")
    };
    let all = folder.join(r"node_modules\@openai");
    let beside = [all.join("codex").join(r"node_modules\@openai"), all];
    let inside = |at: PathBuf| {
        at.join(chip)
            .join("vendor")
            .join(target)
            .join(r"bin\codex.exe")
    };
    beside.map(inside).into()
}

/// The Codex that would be started: the first in these folders, which are those in which Windows looks for a program, and else where its
/// installers put it below the user's folder. None: there is none. The caller says where to look, so a test or a try never finds the one
/// that somebody works with.
pub fn program(path: &[PathBuf], home: &Path) -> Option<PathBuf> {
    // One that is named from where Sidegrid runs is another one each time.
    let on_path = path.iter().filter(|folder| folder.is_absolute());
    let on_path = on_path.flat_map(|folder| {
        let by_npm = if folder.join("codex.cmd").is_file() {
            by_npm(folder)
        } else {
            Vec::new()
        };
        [folder.join("codex.exe")].into_iter().chain(by_npm)
    });
    on_path.chain(usual(home)).find(|file| file.is_file())
}

/// Of all that it answers, this is read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    rate_limits: Snapshot,
}

#[derive(Deserialize)]
struct Snapshot {
    primary: Option<Window>,
    secondary: Option<Window>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Window {
    used_percent: f64,
    window_duration_mins: Option<f64>,
    /// In seconds.
    resets_at: Option<f64>,
}

/// None when any of it has another form: then it isn't sure what the rest means either.
fn limits(said: Value) -> Option<Vec<Limit>> {
    let Answer { rate_limits: all } = serde_json::from_value(said).ok()?;
    let one = |window: Window| {
        let resets = window.resets_at.filter(|at| *at > 0.0);
        (window.used_percent >= 0.0).then(|| Limit {
            name: super::codex::named(window.window_duration_mins).into(),
            used: window.used_percent,
            resets: resets.map(|at| (at * 1000.0) as u64),
        })
    };
    [all.primary, all.secondary]
        .into_iter()
        .flatten()
        .map(one)
        .collect()
}

/// Why Codex says no. Its own words stay out of what is shown: nobody knows what is in them.
fn refused(error: &Value) -> Not {
    let (code, say) = (
        error["code"].as_i64().unwrap_or(0),
        error["message"].as_str().unwrap_or_default(),
    );
    if say.contains("authentication required") {
        Not::SignedOut(NO_LOGIN)
    } else if code == -32601 || say.contains("unknown variant") {
        Not::Never(TOO_OLD)
    } else {
        Not::Now(format!(
            "Codex can't tell the limits now ({code}). It is tried again later."
        ))
    }
}

/// Sends this and waits for what answers it. What Codex says besides is for others.
async fn call(
    helper: &mut Helper,
    id: u64,
    method: &str,
    params: Option<Value>,
) -> Result<Value, Not> {
    let mut asked = json!({ "id": id, "method": method });
    if let Some(params) = params {
        asked["params"] = params;
    }
    helper.say(&asked);
    while let Some(line) = helper.hear().await {
        let Ok(mut said) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        // One with a method is a question of its own.
        if said["id"] != id || !said["method"].is_null() {
            continue;
        }
        if said["error"].is_object() {
            return Err(refused(&said["error"]));
        }
        return Ok(said["result"].take());
    }
    Err(Not::Now(NO_ANSWER.into()))
}

async fn talk(helper: &mut Helper) -> Result<Vec<Limit>, Not> {
    let us = json!({ "clientInfo": { "name": "sidegrid", "title": "Sidegrid", "version": env!("CARGO_PKG_VERSION") } });
    call(helper, 1, "initialize", Some(us)).await?;
    helper.say(&json!({ "method": "initialized" }));
    let said = call(helper, 2, "account/rateLimits/read", None).await?;
    limits(said).ok_or(Not::Never(OTHER_FORM))
}

/// Asks once. Codex is told to end when it has answered, when it takes too long, and when this is dropped.
pub async fn ask(program: PathBuf) -> Result<Vec<Limit>, Not> {
    let start = move || {
        if !program.is_file() {
            return Err(Not::Unasked(NO_PROGRAM));
        }
        Helper::start(&program, &ARGS).map_err(|e| {
            Not::Now(format!(
                "Codex can't be started ({}). It is tried again later.",
                e.kind()
            ))
        })
    };
    let started = tokio::task::spawn_blocking(start).await;
    let mut helper = started.unwrap_or_else(|_| Err(Not::Now(NO_ANSWER.into())))?;
    let said = timeout(LONGEST, talk(&mut helper)).await;
    said.unwrap_or_else(|_| Err(Not::Now(NO_ANSWER.into())))
}

#[test]
fn an_answer_of_another_form_is_none() {
    let of = |primary: Value| {
        let all =
            limits(json!({ "rateLimits": { "primary": primary, "secondary": null }, "more": 1 }))?;
        Some(
            all.into_iter()
                .map(|l| (l.name, l.used, l.resets))
                .collect::<Vec<_>>(),
        )
    };
    let right = json!({ "usedPercent": 25, "windowDurationMins": 300, "resetsAt": 1_730_947_200 });
    assert_eq!(
        of(right),
        Some(vec![("5 hours".into(), 25.0, Some(1_730_947_200_000))])
    );
    assert_eq!(of(Value::Null), Some(Vec::new()), "no limits");
    assert!(of(json!({ "usedPercent": "25" })).is_none());
    assert!(of(json!({ "usedPercent": -1 })).is_none());
    assert!(limits(json!({ "limits": [] })).is_none());
}

#[test]
fn codex_is_found_only_where_it_is_looked_for() {
    let root = std::env::temp_dir().join(format!("sidegrid-find-codex-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let put = |file: PathBuf| {
        std::fs::create_dir_all(file.parent().expect("a folder")).expect("made");
        std::fs::write(&file, "").expect("written");
        file
    };
    let [first, npm, home] = ["first", "npm", "home"].map(|name| root.join(name));
    let path = [first.clone(), npm.clone()];
    assert_eq!(program(&path, &home), None);
    let installed = put(usual(&home)[0].clone());
    assert_eq!(program(&path, &home), Some(installed.clone()));
    // What npm has there counts only beside its command, in both of its shapes.
    let [below, beside]: [PathBuf; 2] = by_npm(&npm).try_into().expect("two");
    let beside = put(beside);
    assert_eq!(program(&path, &home), Some(installed));
    put(npm.join("codex.cmd"));
    assert_eq!(program(&path, &home), Some(beside));
    let below = put(below);
    assert_eq!(program(&path, &home), Some(below));
    let own = put(first.join("codex.exe"));
    assert_eq!(program(&path, &home), Some(own));
    assert_eq!(
        program(&["first".into()], &root),
        None,
        "not from where it runs"
    );
    let _ = std::fs::remove_dir_all(&root);
}
