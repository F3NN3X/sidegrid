//! Takes a script apart into its code and all that is only text in it: what is said about it, what stands in quotes, and the patterns.
//! Where nobody can say which it is without running it, the rest counts as text.

/// What a script is made of.
#[derive(Debug, Default)]
pub struct Pieces {
    /// The code alone, with a gap where a text was.
    pub code: String,
    /// What stands in quotes, as the script gets it.
    pub quoted: Vec<String>,
    /// Everything else that is text: comments, patterns, and what can't be told from text.
    pub said: Vec<String>,
}

/// What a `/` is after this.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Slash {
    Divides,
    Pattern,
    Unsure,
}

#[derive(Debug, Clone, Copy)]
enum Open {
    /// `(`, and what a `/` is after its end.
    Round(Slash),
    Square,
    Curly,
    /// `${` in a text.
    Hole,
}

/// It isn't a script that runs, or it was read wrong.
struct Broken;

struct Reader<'a> {
    all: &'a str,
    at: usize,
    found: Pieces,
    slash: Slash,
    open: Vec<Open>,
    /// The word right before this, when it isn't the name of a field.
    word: &'a str,
    is_after_dot: bool,
}

/// After these something new begins.
const BEFORE_A_VALUE: [&str; 13] = [
    "return",
    "typeof",
    "case",
    "in",
    "instanceof",
    "delete",
    "void",
    "throw",
    "new",
    "else",
    "do",
    "default",
    "extends",
];
/// These can be names too.
const PERHAPS: [&str; 3] = ["await", "yield", "of"];

pub fn apart(code: &str) -> Pieces {
    let mut reader = Reader {
        all: code,
        at: 0,
        found: Pieces::default(),
        slash: Slash::Pattern,
        open: Vec::new(),
        word: "",
        is_after_dot: false,
    };
    match reader.read() {
        Ok(()) => reader.found,
        Err(Broken) => Pieces {
            said: vec![code.to_string(), meant(code, false)],
            ..Pieces::default()
        },
    }
}

/// The text without its `\`, as it is meant. `is_pattern`: a `\` before a letter is a kind of letters there.
fn meant(text: &str, is_pattern: bool) -> String {
    let mut made = String::with_capacity(text.len());
    let mut rest = text.chars();
    while let Some(c) = rest.next() {
        if c != '\\' {
            made.push(c);
            continue;
        }
        let Some(c) = rest.next() else { break };
        let after = rest.as_str();
        // \x41, \u0041 and \u{41}.
        let code = match c {
            'x' => after.get(..2).map(|code| (code, 2)),
            'u' if after.starts_with('{') => after.find('}').map(|end| (&after[1..end], end + 1)),
            'u' => after.get(..4).map(|code| (code, 4)),
            _ => None,
        };
        let letter = code.and_then(|(code, length)| {
            let letter = char::from_u32(u32::from_str_radix(code, 16).ok()?)?;
            Some((letter, length))
        });
        match (letter, c) {
            (Some((letter, length)), _) => {
                made.push(letter);
                rest = after[length..].chars();
            }
            // It goes on in the next line.
            (_, '\n') => {}
            (_, '\r') => rest = after.strip_prefix('\n').unwrap_or(after).chars(),
            (_, 'n' | 'r' | 't' | 'b' | 'f' | 'v' | '0') => made.push(' '),
            (_, c) if is_pattern && c.is_ascii_alphanumeric() => made.push(' '),
            (_, c) => made.push(c),
        }
    }
    made
}

/// Where the first of these is that has no `\` before it.
fn end_of(text: &str, is_end: impl Fn(&str) -> bool) -> Option<usize> {
    let mut is_escaped = false;
    text.char_indices().find_map(|(at, c)| {
        let found = !is_escaped && is_end(&text[at..]);
        is_escaped = c == '\\' && !is_escaped;
        found.then_some(at)
    })
}

/// Where a pattern ends that begins here. None: it is none.
fn end_of_pattern(text: &str) -> Option<usize> {
    let mut is_in_set = false;
    let mut is_escaped = false;
    for (at, c) in text.char_indices() {
        match c {
            '\n' | '\r' => return None,
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '[' => is_in_set = true,
            ']' => is_in_set = false,
            '/' if !is_in_set => return Some(at),
            _ => {}
        }
    }
    None
}

fn is_in_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '$' | '\\')
}

impl<'a> Reader<'a> {
    fn rest(&self) -> &'a str {
        &self.all[self.at..]
    }

    /// Goes on after a piece of code.
    fn code(&mut self, length: usize) {
        self.found.code.push_str(&self.rest()[..length]);
        self.at += length;
    }

    /// Goes on after a text, which is a value or nothing at all.
    fn skip(&mut self, length: usize) {
        self.found.code.push(' ');
        self.at += length;
    }

    fn after(&mut self, slash: Slash) {
        (self.slash, self.word, self.is_after_dot) = (slash, "", false);
    }

    fn read(&mut self) -> Result<(), Broken> {
        while let Some(c) = self.rest().chars().next() {
            let rest = self.rest();
            if c.is_whitespace() {
                self.code(c.len_utf8());
            } else if rest.starts_with("//") || (self.at == 0 && rest.starts_with("#!")) {
                let end = rest.find(['\n', '\r']).unwrap_or(rest.len());
                self.found.said.push(rest[2..end].to_string());
                self.skip(end);
            } else if let Some(inside) = rest.strip_prefix("/*") {
                let end = inside.find("*/").ok_or(Broken)?;
                self.found.said.push(inside[..end].to_string());
                self.skip(end + 4);
            } else if rest.starts_with("<!--") || (rest.starts_with("-->") && self.is_new_line()) {
                // It begins a comment in a page, and not in a module.
                self.rest_is_text();
            } else if matches!(c, '"' | '\'') {
                let inside = &rest[1..];
                let end = end_of(inside, |rest| rest.starts_with([c, '\n', '\r']));
                let end = end.filter(|end| inside[*end..].starts_with(c));
                let end = end.ok_or(Broken)?;
                self.found.quoted.push(meant(&inside[..end], false));
                self.skip(end + 2);
                self.after(Slash::Divides);
            } else if c == '`' {
                self.template()?;
            } else if c == '/' {
                self.slash();
            } else if is_in_word(c) {
                self.word();
            } else {
                self.mark(c)?;
            }
        }
        match self.open.is_empty() {
            true => Ok(()),
            false => Err(Broken),
        }
    }

    fn is_new_line(&self) -> bool {
        let line = self.found.code.rsplit('\n').next();
        line.is_none_or(|line| line.trim().is_empty())
    }

    fn rest_is_text(&mut self) {
        let rest = self.rest();
        self.found
            .said
            .extend([rest.to_string(), meant(rest, false)]);
        self.at = self.all.len();
        self.open.clear();
    }

    /// A text in ` or what is left of it after a hole.
    fn template(&mut self) -> Result<(), Broken> {
        let inside = &self.rest()[1..];
        let end = end_of(inside, |rest| {
            rest.starts_with('`') || rest.starts_with("${")
        });
        let end = end.ok_or(Broken)?;
        self.found.quoted.push(meant(&inside[..end], false));
        if inside[end..].starts_with('`') {
            self.skip(end + 2);
            self.after(Slash::Divides);
        } else {
            self.skip(end + 3);
            self.open.push(Open::Hole);
            self.after(Slash::Pattern);
        }
        Ok(())
    }

    fn slash(&mut self) {
        let inside = &self.rest()[1..];
        match (self.slash, end_of_pattern(inside)) {
            (Slash::Pattern, Some(end)) => {
                self.found.said.push(meant(&inside[..end], true));
                self.skip(end + 2);
                self.after(Slash::Divides);
            }
            (Slash::Unsure, Some(_)) => self.rest_is_text(),
            _ => {
                self.code(1);
                self.after(Slash::Pattern);
            }
        }
    }

    /// A name, a word of the language or a number.
    fn word(&mut self) {
        let rest = self.rest();
        let is_number = rest.starts_with(|c: char| c.is_ascii_digit());
        let is_in = |c: char| is_in_word(c) || (is_number && c == '.');
        let word = &rest[..rest.find(|c| !is_in(c)).unwrap_or(rest.len())];
        let is_field = self.is_after_dot || is_number;
        self.code(word.len());
        let slash = match word {
            _ if is_field => Slash::Divides,
            word if BEFORE_A_VALUE.contains(&word) => Slash::Pattern,
            word if PERHAPS.contains(&word) => Slash::Unsure,
            _ => Slash::Divides,
        };
        self.after(slash);
        self.word = if is_field { "" } else { word };
    }

    fn mark(&mut self, c: char) -> Result<(), Broken> {
        let rest = self.rest();
        let slash = match c {
            '(' => {
                let after = match self.word {
                    "if" | "while" | "for" | "with" => Slash::Pattern,
                    word if PERHAPS.contains(&word) => Slash::Unsure,
                    _ => Slash::Divides,
                };
                self.open.push(Open::Round(after));
                Slash::Pattern
            }
            '[' => {
                self.open.push(Open::Square);
                Slash::Pattern
            }
            '{' => {
                self.open.push(Open::Curly);
                Slash::Pattern
            }
            ')' | ']' | '}' => match (c, self.open.pop()) {
                (')', Some(Open::Round(after))) => after,
                (']', Some(Open::Square)) => Slash::Divides,
                // The end of an object or of a block.
                ('}', Some(Open::Curly)) => Slash::Unsure,
                ('}', Some(Open::Hole)) => return self.template(),
                _ => return Err(Broken),
            },
            '+' | '-' if rest[1..].starts_with(c) => {
                self.code(2);
                self.after(self.slash);
                return Ok(());
            }
            '.' => {
                let is_spread = rest.starts_with("...");
                self.code(if is_spread { 3 } else { 1 });
                self.after(Slash::Pattern);
                self.is_after_dot = !is_spread;
                return Ok(());
            }
            '#' => {
                self.code(1);
                return Ok(());
            }
            _ => Slash::Pattern,
        };
        self.code(c.len_utf8());
        self.after(slash);
        Ok(())
    }
}

#[test]
fn text_is_told_from_code() {
    let read = |code: &str| {
        let all = apart(code);
        let code: Vec<&str> = all.code.split_whitespace().collect();
        (code.join(" "), [all.quoted, all.said].concat().join("|"))
    };
    for (code, left, texts) in [
        (
            "a /* don't\n b */ / c // d's\ne",
            "a / c e",
            " don't\n b | d's",
        ),
        (
            r#"x('<a href="//b">`c', d)"#,
            "x( , d)",
            r#"<a href="//b">`c"#,
        ),
        (
            r#"a.replace(/["'`/]\/x/g, "b") / 2"#,
            "a.replace( g, ) / 2",
            "b|[\"'`/]/x",
        ),
        (
            "`a ${b({ c: `d ${e} f` }) / 2} g`",
            "b({ c: e }) / 2",
            "a |d | f| g",
        ),
        ("if (a) /b'/.test(c) / d", "if (a) .test(c) / d", "b'"),
        (
            "(a) / b / c; d[0] / 2 / e; f++ / 2 / g",
            "(a) / b / c; d[0] / 2 / e; f++ / 2 / g",
            "",
        ),
        (
            "return /a'b/; x.return / c / d",
            "return ; x.return / c / d",
            "a'b",
        ),
        (
            r#""a\"b\n\x41\u{42}\
c""#,
            "",
            "a\"b ABc",
        ),
        // Nobody can say it here, or it is none.
        ("a = {} / b / 'c'", "a = {}", "/ b / 'c'|/ b / 'c'"),
        ("a) + b", "", "a) + b|a) + b"),
        ("a = 'b\n + c", "", "a = 'b\n + c|a = 'b\n + c"),
    ] {
        assert_eq!(read(code), (left.to_string(), texts.to_string()), "{code}");
    }
}
