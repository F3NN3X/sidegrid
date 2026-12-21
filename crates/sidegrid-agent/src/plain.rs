//! Text that an agent sends, so that whoever reads it sees all that is in it. What can't be seen, or looks like a space and is none, is
//! written out as its code. A line break has a sign of its own, so no text can make a line that looks like somebody else's, or push
//! what comes after it out of sight. Marks that sit on a letter are written out when they strike it through or pile up: a pile draws over
//! the lines around it.
use icu_properties::props::{CanonicalCombiningClass, DefaultIgnorableCodePoint, GeneralCategory};
use icu_properties::{CodePointMapData, CodePointSetData};

/// Stands for a line break. One that is in a text itself is written out.
pub const BREAK: char = '\u{23ce}';
/// More spaces than this in a row are written out too: they would push away what comes after them.
const SPACES: usize = 16;
/// More marks than this on one letter are written out. No language needs more.
const MARKS: usize = 2;
/// By their category these are signs and letters, and yet there is nothing to see: the braille pattern without a dot, the notehead
/// without a note, two blanks among the hieroglyphs, the filler of the Khitan script, and what stands for an object that isn't there.
const BLANK: [char; 6] = [
    '\u{fffc}',
    '\u{2800}',
    '\u{1d159}',
    '\u{13441}',
    '\u{13442}',
    '\u{16fe4}',
];

/// Whether a character isn't seen as what it is.
fn is_hidden(c: char) -> bool {
    use GeneralCategory as Is;
    let is = CodePointMapData::<GeneralCategory>::new().get(c);
    let is_no_sign = matches!(
        is,
        Is::Control
            | Is::Format
            | Is::Surrogate
            | Is::PrivateUse
            | Is::Unassigned
            | Is::LineSeparator
            | Is::ParagraphSeparator
            | Is::SpaceSeparator
    );
    let ignored = CodePointSetData::new::<DefaultIgnorableCodePoint>();
    is_no_sign || ignored.contains(c) || BLANK.contains(&c) || c == BREAK
}

fn is_mark(c: char) -> bool {
    use GeneralCategory as Is;
    let is = CodePointMapData::<GeneralCategory>::new().get(c);
    matches!(is, Is::NonspacingMark | Is::SpacingMark | Is::EnclosingMark)
}

/// Whether a mark is drawn through or around what it sits on.
fn is_over(c: char) -> bool {
    let class = CodePointMapData::<CanonicalCombiningClass>::new().get(c);
    let is = CodePointMapData::<GeneralCategory>::new().get(c);
    class == CanonicalCombiningClass::Overlay || is == GeneralCategory::EnclosingMark
}

pub fn plain(text: &str) -> String {
    let (mut out, mut spaces) = (String::with_capacity(text.len()), 0);
    // At the start there is no letter that one could sit on.
    let mut marks = MARKS;
    for c in text.chars() {
        spaces = if c == ' ' { spaces + 1 } else { 0 };
        marks = if is_mark(c) { marks + 1 } else { 0 };
        match c {
            ' ' if spaces <= SPACES => out.push(c),
            '\n' => out.push(BREAK),
            c if is_hidden(c) || marks > MARKS || is_over(c) => out.extend(c.escape_unicode()),
            c => out.push(c),
        }
    }
    out
}

#[test]
fn nothing_in_a_text_is_unseen() {
    let hidden = "\u{3164}\u{2800}\u{115f}\u{ffa0}\u{180e}\u{fe0f}\u{e0100}\u{1d173}\u{a0}\u{2003}\u{202e}\u{200d}\u{34f}\u{e001}\u{23ce}\t\r\0";
    let codes = |text: &str| -> String {
        text.chars()
            .map(|c| c.escape_unicode().to_string())
            .collect()
    };
    assert_eq!(plain(hidden), codes(hidden));
    let seen = "rm -rf ~ 'æøå' \u{4f60}\u{597d} e\u{301} \u{1f600} C:\\x";
    assert_eq!(plain(seen), seen);
    let piled = format!("\u{301}e{}\u{338}\u{20dd}\u{fffc}", "\u{301}".repeat(5));
    let far = codes(&"\u{301}".repeat(3));
    let through = r"\u{338}\u{20dd}\u{fffc}";
    assert_eq!(
        plain(&piled),
        format!(r"\u{{301}}e{}{far}{through}", "\u{301}".repeat(2))
    );
    let pushed = format!("ls{}rm", "\n".repeat(300));
    assert_eq!(plain(&pushed), format!("ls{}rm", "\u{23ce}".repeat(300)));
    let far = plain(&format!("ls{}rm", " ".repeat(300)));
    assert_eq!(far.matches("\\u{20}").count(), 300 - SPACES);
}
