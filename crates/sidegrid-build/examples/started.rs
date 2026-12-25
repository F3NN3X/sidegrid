//! In the place of a program that a key starts: it writes down what it was given after the first, in the file that the first names, a line
//! for each. No window comes of it. It is in this crate because this one needs nothing: beside the server, the server was compiled for it again.
#![windows_subsystem = "windows"]

fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let Some((file, rest)) = given.split_first() else {
        return;
    };
    let new = format!("{file}.new");
    // Whoever waits for the file finds all of it.
    let _ = std::fs::write(&new, rest.join("\n"));
    let _ = std::fs::rename(new, file);
}
