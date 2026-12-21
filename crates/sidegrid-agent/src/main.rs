//! `sidegrid-hook`: a coding agent starts it. It never fails one: whatever happens, it ends with 0, and it says nothing but a person's
//! answer.

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let _ = std::panic::catch_unwind(|| sidegrid_agent::run::run(&args));
    std::process::exit(0);
}
