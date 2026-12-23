//! Changing one place in a JSON file of another program, so that every other byte stays as it is. What is put in is a whole member or
//! element after the last one, and taking it out again leaves what was there before.
use serde_json::Value;
use std::collections::BTreeMap;
use std::ops::Range;

/// Where something is in the text, with what is in it.
pub struct Node {
    pub span: Range<usize>,
    pub kind: Kind,
}

pub enum Kind {
    Object(Vec<Member>),
    List(Vec<Node>),
    Other,
}

pub struct Member {
    pub name: String,
    /// Where its name begins.
    start: usize,
    pub value: Node,
}

/// None when it is no JSON, or no object. A comment or a comma too many is none: whoever reads that file may be stricter than we are.
pub fn read(text: &str) -> Option<Node> {
    // It is right, and not deeper than this can go down. So the reader below only looks for where things are.
    let is_object = serde_json::from_str::<Value>(text).ok()?.is_object();
    let mut at = 0;
    is_object.then(|| Reader(text.as_bytes()).node(&mut at))
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn next(&self, at: &mut usize) -> u8 {
        while self.0[*at].is_ascii_whitespace() {
            *at += 1;
        }
        self.0[*at]
    }

    fn string(&self, at: &mut usize) -> Range<usize> {
        let start = *at;
        *at += 1;
        while self.0[*at] != b'"' {
            *at += if self.0[*at] == b'\\' { 2 } else { 1 };
        }
        *at += 1;
        start..*at
    }

    /// Everything up to the closing bracket.
    fn all<T>(&self, at: &mut usize, close: u8, one: impl Fn(&mut usize) -> T) -> Vec<T> {
        let mut all = Vec::new();
        *at += 1;
        loop {
            match self.next(at) {
                end if end == close => break,
                b',' => *at += 1,
                _ => all.push(one(at)),
            }
        }
        *at += 1;
        all
    }

    fn member(&self, at: &mut usize) -> Member {
        let name = self.string(at);
        let start = name.start;
        let name = serde_json::from_slice(&self.0[name]).unwrap_or_default();
        self.next(at);
        *at += 1;
        let value = self.node(at);
        Member { name, start, value }
    }

    fn node(&self, at: &mut usize) -> Node {
        let first = self.next(at);
        let start = *at;
        let kind = match first {
            b'{' => Kind::Object(self.all(at, b'}', |at| self.member(at))),
            b'[' => Kind::List(self.all(at, b']', |at| self.node(at))),
            b'"' => {
                self.string(at);
                Kind::Other
            }
            _ => {
                let is_end = |b: &u8| b.is_ascii_whitespace() || b",]}".contains(b);
                let rest = &self.0[start..];
                *at += rest.iter().position(is_end).unwrap_or(rest.len());
                Kind::Other
            }
        };
        let span = start..*at;
        Node { span, kind }
    }
}

/// The same name is there twice, so it isn't sure which one counts.
#[derive(Debug, PartialEq, Eq)]
pub struct Twice;

impl Node {
    pub fn member(&self, name: &str) -> Result<Option<&Node>, Twice> {
        let Kind::Object(all) = &self.kind else {
            return Ok(None);
        };
        let mut found = all.iter().filter(|m| m.name == name);
        match (found.next(), found.next()) {
            (_, Some(_)) => Err(Twice),
            (one, None) => Ok(one.map(|m| &m.value)),
        }
    }

    pub fn members(&self) -> &[Member] {
        match &self.kind {
            Kind::Object(all) => all,
            _ => &[],
        }
    }

    pub fn list(&self) -> Option<&[Node]> {
        match &self.kind {
            Kind::List(all) => Some(all),
            _ => None,
        }
    }

    pub fn value(&self, text: &str) -> Value {
        serde_json::from_str(&text[self.span.clone()]).unwrap_or_default()
    }

    /// Where each thing in it is, with its name.
    fn parts(&self) -> Vec<Range<usize>> {
        match &self.kind {
            Kind::Object(all) => all.iter().map(|m| m.start..m.value.span.end).collect(),
            Kind::List(all) => all.iter().map(|n| n.span.clone()).collect(),
            Kind::Other => Vec::new(),
        }
    }

    /// What is between its brackets.
    fn inside(&self) -> Range<usize> {
        self.span.start + 1..self.span.end - 1
    }
}

/// What is at the end of a way from the top. Places in an object are counted too, so a name that is there twice is no question.
fn at<'a>(top: &'a Node, way: &[usize]) -> Option<&'a Node> {
    way.iter().try_fold(top, |node, i| match &node.kind {
        Kind::Object(all) => all.get(*i).map(|m| &m.value),
        Kind::List(all) => all.get(*i),
        Kind::Other => None,
    })
}

/// What stands at the end of a way, as it does in the file.
pub fn part<'a>(text: &'a str, top: &Node, way: &[usize]) -> Option<&'a str> {
    Some(&text[at(top, way)?.span.clone()])
}

/// The names on the way, as they are written down.
fn names(top: &Node, way: &[usize]) -> String {
    let mut names = String::new();
    for (deep, i) in way.iter().enumerate() {
        names.push('/');
        let named = at(top, &way[..deep]).and_then(|node| node.members().get(*i));
        names.push_str(&named.map_or_else(|| i.to_string(), |m| m.name.clone()));
    }
    names
}

fn swap(text: &str, place: Range<usize>, new: &str) -> String {
    [&text[..place.start], new, &text[place.end..]].concat()
}

/// The blanks that end here.
fn blanks_before(text: &str, end: usize) -> &str {
    let front = &text[..end];
    &front[front.trim_end_matches([' ', '\t', '\r', '\n']).len()..]
}

/// What was in the brackets that had nothing in them before something of ours went in. Such are not taken for ours when that goes.
pub type Empty = BTreeMap<String, String>;

/// Puts something after the last thing in what is at the end of this way, on a line of its own when the file is written like that.
pub fn put(text: &str, way: &[usize], what: &str, empty: &mut Empty) -> Option<String> {
    let top = read(text)?;
    let into = at(&top, way)?;
    if let Some(last) = into.parts().last() {
        let blanks = blanks_before(text, last.start);
        return Some(swap(text, last.end..last.end, &format!(",{blanks}{what}")));
    }
    let inside = into.inside();
    empty.insert(names(&top, way), text[inside.clone()].to_string());
    let new = match text.contains('\n') {
        false => what.to_string(),
        true => {
            let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
            let line = text[..into.span.start].rfind('\n').map_or(0, |i| i + 1);
            let line = &text[line..];
            let indent = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
            let one = step(text, &top);
            format!("{end}{indent}{one}{what}{end}{indent}")
        }
    };
    Some(swap(text, inside, &new))
}

/// How much further in each level of the file is.
fn step<'a>(text: &'a str, top: &Node) -> &'a str {
    let first = top.parts().first().map(|p| blanks_before(text, p.start));
    let first = first.and_then(|b| b.rsplit('\n').next());
    first.filter(|s| !s.is_empty()).unwrap_or("  ")
}

/// Takes out what is at the end of this way. When nothing is left around it, that goes too, unless it was there with nothing in it
/// before.
pub fn take(text: &str, way: &[usize], empty: &Empty) -> Option<String> {
    let top = read(text)?;
    let (last, above) = way.split_last()?;
    let around = at(&top, above)?;
    let parts = around.parts();
    let part = parts.get(*last)?;
    if parts.len() > 1 {
        let place = match last.checked_sub(1) {
            Some(before) => parts[before].end..part.end,
            None => part.start..parts[1].start,
        };
        return Some(swap(text, place, ""));
    }
    match empty.get(&names(&top, above)) {
        Some(before) => Some(swap(text, around.inside(), before)),
        None if above.is_empty() => Some(swap(text, around.inside(), "")),
        None => take(text, above, empty),
    }
}

/// Puts another value in the place of the one here.
pub fn change(text: &str, place: Range<usize>, new: &str) -> String {
    swap(text, place, new)
}
