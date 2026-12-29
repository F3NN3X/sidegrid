//! Valve's text files: names and texts in quotes, and braces round what is inside a name.

/// So deep and so many: more is no file of Steam's.
const DEEPEST: usize = 24;
const MOST: usize = 400_000;

#[derive(Debug, PartialEq)]
pub enum Vdf {
    Text(String),
    Map(Vec<(String, Vdf)>),
}

enum Token {
    Text(String),
    Open,
    Close,
}

/// The next token, and what is left. None at the end, and where a quote is never closed.
fn next(mut text: &str) -> Option<(Token, &str)> {
    loop {
        text = text.trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if !text.starts_with("//") {
            break;
        }
        text = text.split_once('\n')?.1;
    }
    let mut all = text.char_indices();
    match all.next()?.1 {
        '{' => return Some((Token::Open, &text[1..])),
        '}' => return Some((Token::Close, &text[1..])),
        '"' => {}
        _ => {
            let ends = |c: char| c.is_whitespace() || matches!(c, '{' | '}' | '"');
            let end = text.find(ends).unwrap_or(text.len());
            return Some((Token::Text(text[..end].into()), &text[end..]));
        }
    }
    let mut said = String::new();
    while let Some((at, c)) = all.next() {
        match c {
            '"' => return Some((Token::Text(said), &text[at + 1..])),
            '\\' => match all.next()?.1 {
                'n' => said.push('\n'),
                't' => said.push('\t'),
                other => said.push(other),
            },
            c => said.push(c),
        }
    }
    None
}

impl Vdf {
    /// What is inside the first name of the file. None when it isn't whole.
    pub fn read(text: &str) -> Option<Self> {
        let (Token::Text(_), rest) = next(text)? else {
            return None;
        };
        let (Token::Open, mut rest) = next(rest)? else {
            return None;
        };
        let mut open: Vec<(String, Vec<(String, Vdf)>)> = vec![(String::new(), Vec::new())];
        let mut count = 0;
        loop {
            count += 1;
            let (token, after) = next(rest).filter(|_| count < MOST)?;
            rest = after;
            let name = match token {
                Token::Text(name) => name.to_lowercase(),
                Token::Open => return None,
                Token::Close => {
                    let (name, all) = open.pop()?;
                    match open.last_mut() {
                        Some((_, outer)) => outer.push((name, Self::Map(all))),
                        None => return Some(Self::Map(all)),
                    }
                    continue;
                }
            };
            let (token, after) = next(rest)?;
            rest = after;
            match token {
                Token::Text(text) => open.last_mut()?.1.push((name, Self::Text(text))),
                Token::Open if open.len() < DEEPEST => open.push((name, Vec::new())),
                _ => return None,
            }
        }
    }

    pub fn all(&self) -> &[(String, Self)] {
        match self {
            Self::Map(all) => all,
            Self::Text(_) => &[],
        }
    }

    /// What is at the end of these names, whatever their letters' case.
    pub fn at(&self, names: &[&str]) -> Option<&Self> {
        names.iter().try_fold(self, |at, name| {
            let found = at.all().iter().find(|(own, _)| own == name);
            found.map(|(_, inside)| inside)
        })
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        match self.at(&[name])? {
            Self::Text(text) => Some(text),
            Self::Map(_) => None,
        }
    }

    pub fn number(&self, name: &str) -> Option<u64> {
        self.text(name)?.parse().ok()
    }
}
