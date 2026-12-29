//! In the place of a program that a key starts: it writes down what it was given after the first, in the file that the first names, a line
//! for each. As what opens the address of a game it is only given that, and writes it in `opened.txt` beside itself. No window comes of it. It is in this crate because this one needs nothing: beside the server, the server was compiled for it again.
#![windows_subsystem = "windows"]

fn main() {
    let mut given: Vec<String> = std::env::args().skip(1).collect();
    if given.len() == 1 && (given[0].contains("://") || given[0].starts_with("shell:")) {
        let own = std::env::current_exe().unwrap_or_default();
        let file = own.with_file_name("opened.txt");
        given.insert(0, file.to_string_lossy().into_owned());
    }
    let Some((file, rest)) = given.split_first() else {
        return;
    };
    let new = format!("{file}.new");
    // Whoever waits for the file finds all of it.
    let _ = std::fs::write(&new, rest.join("\n"));
    let _ = std::fs::rename(new, file);
}
