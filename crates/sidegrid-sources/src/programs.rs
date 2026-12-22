//! The programs whose files are known already, since a source looked at them: what made a sound, and what is in the list of programs.
//! Nothing is searched for.

/// A program, and where its file is. The server tells only the studio on this PC.
pub struct Program {
    pub title: String,
    pub path: String,
}

/// By their names, each name once.
pub fn met() -> Vec<Program> {
    #[cfg(windows)]
    let met = crate::win::names::met();
    #[cfg(not(windows))]
    let met = Vec::<(String, String)>::new();
    let one = |(path, title): (String, String)| Program { title, path };
    let mut all: Vec<_> = met.into_iter().map(one).collect();
    all.sort_by_cached_key(|own| (own.title.to_lowercase(), own.path.clone()));
    all.dedup_by_key(|own| own.title.to_lowercase());
    all
}

/// Its icon as a PNG. It can take a while.
pub fn icon(program: &Program) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        use crate::win::icons;
        let pixels = icons::of(&program.path)?;
        crate::deck::picture::png(&pixels, icons::SIDE, icons::SIDE)
    }
    #[cfg(not(windows))]
    {
        let _ = program;
        None
    }
}
