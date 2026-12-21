//! The user's own command for the line below Claude Code's prompt, run the way Claude Code runs it: with Git Bash, or with PowerShell on a
//! PC that has none.
use std::env::{split_paths, var_os};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Git's own bash. Never the one of Windows, which starts another system.
pub fn bash() -> Option<PathBuf> {
    let is = |file: PathBuf| file.is_file().then_some(file);
    if let Some(set) = var_os("CLAUDE_CODE_GIT_BASH_PATH").and_then(|p| is(p.into())) {
        return Some(set);
    }
    let beside = |folder: PathBuf| {
        folder.join("git.exe").is_file().then_some(())?;
        // Git puts `cmd` in the path, or `mingw64\bin` when it is Git Bash that started this.
        let mut above = folder.ancestors().skip(1).take(2);
        above.find_map(|root| is(root.join(r"bin\bash.exe")))
    };
    let usual = || {
        let mut roots = ["ProgramFiles", "ProgramFiles(x86)"].iter();
        roots.find_map(|name| is(Path::new(&var_os(name)?).join(r"Git\bin\bash.exe")))
    };
    let path = var_os("PATH").unwrap_or_default();
    split_paths(&path).find_map(beside).or_else(usual)
}

fn command(line: &str) -> Command {
    // Claude Code started this with one of the two, and Git Bash says so.
    if let Some(bash) = var_os("MSYSTEM").and_then(|_| bash()) {
        let mut command = Command::new(bash);
        command.args(["-c", line]);
        return command;
    }
    let mut command = Command::new("powershell.exe");
    command.args(["-NoProfile", "-NonInteractive", "-Command", line]);
    command
}

/// Runs it with the same input. What it prints is what Claude Code shows.
pub fn run(line: &str, input: &[u8]) {
    let mut command = command(line);
    let Ok(mut child) = command.stdin(Stdio::piped()).spawn() else {
        return;
    };
    let stdin = child.stdin.take();
    std::thread::scope(|scope| {
        // Beside the wait: a command that never reads its input would hold it up.
        scope.spawn(move || stdin.map(|mut stdin| stdin.write_all(input)));
        let _ = child.wait();
    });
}
