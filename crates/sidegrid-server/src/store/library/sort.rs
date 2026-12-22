//! What a file of the library is, by its first bytes: never by what it is called or said to be.
use crate::store::picture;
use sidegrid_formats::drawing::{self, Kind};
use sidegrid_formats::types::WireLibraryFileKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    /// Made of pixels: png, jpg or webp.
    Picture(&'static str),
    /// An SVG.
    Icon,
    /// mp4 or webm.
    Video(&'static str),
    Font,
}

/// The first bytes of an SVG are any text, so it is looked for in so many of them.
const HEAD: usize = 4096;

impl Sort {
    /// None: nothing that a display can show.
    pub fn of(bytes: &[u8]) -> Option<Self> {
        if let Some(ending) = picture::extension(bytes) {
            return Some(Self::Picture(ending));
        }
        if bytes.starts_with(b"wOF2") && bytes.get(4..8) != Some(b"ttcf") {
            return Some(Self::Font);
        }
        if let Some(brand) = brand(bytes) {
            let known = [
                "isom", "iso2", "iso3", "iso4", "iso5", "iso6", "mp41", "mp42", "avc1", "M4V ",
                "M4VH", "MSNV", "dash",
            ];
            return known
                .iter()
                .any(|own| own.as_bytes() == brand)
                .then_some(Self::Video("mp4"));
        }
        let head = &bytes[..bytes.len().min(HEAD)];
        if bytes.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]) {
            return has(&head[..head.len().min(64)], b"webm").then_some(Self::Video("webm"));
        }
        let text = head.strip_prefix(b"\xef\xbb\xbf").unwrap_or(head);
        let is_markup = text.trim_ascii_start().starts_with(b"<");
        (is_markup && has(text, b"<svg")).then_some(Self::Icon)
    }

    pub fn ending(self) -> &'static str {
        match self {
            Self::Picture(ending) | Self::Video(ending) => ending,
            Self::Icon => "svg",
            Self::Font => "woff2",
        }
    }

    pub fn kind(self) -> WireLibraryFileKind {
        match self {
            Self::Picture(_) => WireLibraryFileKind::Picture,
            Self::Icon => WireLibraryFileKind::Icon,
            Self::Video(_) => WireLibraryFileKind::Video,
            Self::Font => WireLibraryFileKind::Font,
        }
    }
}

fn has(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|own| own == part)
}

/// What a file in the way of MP4 says it is: a video, or a photo of a phone.
fn brand(bytes: &[u8]) -> Option<&[u8]> {
    (bytes.get(4..8) == Some(b"ftyp")).then(|| bytes.get(8..12))?
}

/// Why something that is none of these can't be used, in a sentence.
pub fn why_not(bytes: &[u8]) -> String {
    let is = |start: &[u8]| bytes.starts_with(start);
    let what = match brand(bytes) {
        Some(b"heic" | b"heix" | b"mif1" | b"msf1") => "a HEIC photo. Save it as JPEG",
        Some(b"avif" | b"avis") => "an AVIF picture. Save it as PNG, JPEG or WebP",
        Some(b"qt  ") => "a QuickTime video. Save it as MP4",
        _ if is(b"GIF8") => "a GIF. Save it as MP4 or WebM, or one picture of it as PNG",
        _ if is(b"wOF2") => "a collection of fonts. Save each as a WOFF2 of its own",
        _ if super::font::is_open(bytes) => {
            "a font as programs have it. Choose it under Add files, and it is made right for a display"
        }
        _ if is(b"wOFF") => "a font in an old format. Save it as WOFF2, TTF or OTF",
        _ if is(b"ttcf") => "a collection of fonts. Save each as a TTF of its own",
        _ => {
            return "This is nothing the library can have: a picture is PNG, JPEG, WebP or SVG, a video MP4 or WebM, and a font WOFF2, TTF or OTF.".into();
        }
    };
    format!("This is {what}.")
}

/// The SVG written again with only what a picture may hold, as those of packages are: nothing in it runs or fetches anything.
pub fn clean(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let no = |why: &str| format!("This SVG can't be used: {why}.");
    let text = std::str::from_utf8(bytes).map_err(|_| no("it is no text in UTF-8"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let clean = drawing::clean(text, Kind::Picture).map_err(|found| {
        let mut all: Vec<_> = found.into_iter().map(|f| f.problem).collect();
        all.dedup();
        all.truncate(3);
        no(&all.join("; "))
    })?;
    Ok(clean.into_bytes())
}

/// Whether a video or a font has all of its bytes, as far as it says itself how many those are.
pub fn is_whole(sort: Sort, bytes: &[u8]) -> bool {
    let number = |at: usize| {
        let four = bytes.get(at..at + 4)?;
        Some(u32::from_be_bytes(four.try_into().ok()?) as usize)
    };
    match sort {
        Sort::Font => number(8) == Some(bytes.len()),
        Sort::Video("mp4") => {
            // Its parts, one after the other. Without its list of what is where it can't be played.
            let (mut at, mut has_list) = (0, false);
            while let Some(size) = number(at) {
                has_list |= bytes.get(at + 4..at + 8) == Some(b"moov");
                at = match size {
                    // Up to the end.
                    0 => return has_list,
                    1 if number(at + 8) == Some(0) => at + number(at + 12).unwrap_or(0).max(16),
                    size if size >= 8 => at.saturating_add(size),
                    _ => return false,
                };
            }
            has_list && at == bytes.len()
        }
        _ => true,
    }
}
