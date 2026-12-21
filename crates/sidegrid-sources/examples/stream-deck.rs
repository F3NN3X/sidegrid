//! A program in the place of the Stream Deck app, for the browser tests and for trying things. It says its port first, and then all that
//! it hears. It is told what the user does there: `yes`, `no`, `later`, `cut`, or `put` with the name of a deck, to have keys on it.
//!
//!     cargo run -p sidegrid-sources --features stand-in-program --example stream-deck
use sidegrid_sources::deck::stand_in::App;
use std::io::BufRead;
use std::sync::Arc;
use std::time::Duration;

fn told(app: &App, line: &str) {
    match line.trim() {
        "yes" => app.answer(Some(true)),
        "no" => app.answer(Some(false)),
        "later" => app.answer(None),
        "cut" => app.cut(),
        line => {
            if let Some(deck) = line.strip_prefix("put ") {
                app.put(deck, &[&["Mute", "Scene"], &["Lights"]]);
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let app = App::new();
    let (at, _listens) = app.listen(0).await?;
    println!("{}", at.port());
    let own = Arc::clone(&app);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            told(&own, &line);
        }
        // Whoever started it is gone.
        std::process::exit(0);
    });
    let mut said = 0;
    loop {
        for line in app.heard().iter().skip(said) {
            println!("{line}");
            said += 1;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}
