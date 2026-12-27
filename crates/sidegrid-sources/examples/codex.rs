//! A program in the place of Codex, for the server's tests: they put it where Codex would be. It writes what it was started with and what it
//! was asked into `asked.txt` beside itself, and answers what `answer.json` there says. With a file `stays` beside it, it never ends by
//! itself, and neither does another one that it starts.
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, Write};
use std::process::{Command, Stdio};
use std::time::Duration;

fn main() -> std::io::Result<()> {
    let own = std::env::current_exe()?;
    let beside = |name: &str| own.with_file_name(name);
    let args: Vec<String> = std::env::args().skip(1).collect();
    let stays = || loop {
        std::thread::sleep(Duration::from_secs(60));
    };
    if args == ["stays"] {
        stays();
    }
    let mut asked = OpenOptions::new()
        .create(true)
        .append(true)
        .open(beside("asked.txt"))?;
    writeln!(asked, "{}", args.join(" "))?;
    let is_staying = beside("stays").exists();
    if is_staying {
        let mut other = Command::new(&own);
        other
            .arg("stays")
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        other.spawn()?;
    }
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        writeln!(asked, "{line}")?;
        let said: Value = serde_json::from_str(&line)?;
        match said["method"].as_str() {
            Some("initialize") => {
                println!("{}", serde_json::json!({ "id": said["id"], "result": {} }))
            }
            Some("account/rateLimits/read") => {
                let mut answer: Value = serde_json::from_slice(&fs::read(beside("answer.json"))?)?;
                answer["id"] = said["id"].clone();
                // Codex says other things in between.
                let other = serde_json::json!({ "method": "account/updated", "params": {} });
                println!("{other}");
                println!("{answer}");
            }
            _ => {}
        }
    }
    if is_staying {
        stays();
    }
    writeln!(asked, "the end")
}
