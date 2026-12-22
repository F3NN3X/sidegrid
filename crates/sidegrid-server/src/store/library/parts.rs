//! A picture's file with only what draws it, before anybody reads it: what a camera or a program wrote about it goes, and so does what
//! comes after its end. The picture's own data stays as it is, byte for byte.
use image::metadata::Orientation;

/// The most a colour profile can be, in bytes. A larger one is left out. The size of a JPEG comes after it, and is looked for in the
/// first MB of a file.
pub const MOST_COLOURS: usize = 1_000_000;

pub struct Parts {
    pub bytes: Vec<u8>,
    /// How it has to be turned: what said so is gone.
    pub turn: Orientation,
    /// It is more than one picture.
    pub is_moving: bool,
}

/// None: a part of it says that it goes on after the end of the file.
pub fn of(bytes: &[u8], ending: &str) -> Option<Parts> {
    match ending {
        "png" => png(bytes),
        "webp" => webp(bytes),
        _ => jpeg(bytes),
    }
}

fn turn(camera: &[u8]) -> Orientation {
    let own = camera.strip_prefix(b"Exif\0\0").unwrap_or(camera);
    Orientation::from_exif_chunk(own).unwrap_or(Orientation::NoTransforms)
}

/// Whoever reads a JPEG fills up what is missing with grey and says nothing, so it has to go on to its end here.
fn jpeg(bytes: &[u8]) -> Option<Parts> {
    let is_colours = |part: &[u8]| part.starts_with(&[0xff, 0xe2]);
    let mut parts = vec![bytes.get(..2)?];
    let mut turned = None;
    let mut at = 2;
    // Where the data of the picture itself began.
    let mut data = None;
    let mut has_begun = false;
    loop {
        at += bytes.get(at..)?.iter().position(|b| *b == 0xff)?;
        let kind = *bytes.get(at + 1)?;
        match kind {
            // Filled up, or a mark that has nothing after it.
            0xff => {
                at += 1;
                continue;
            }
            0x00 | 0x01 | 0xd0..=0xd8 => {
                at += 2;
                continue;
            }
            _ => {}
        }
        parts.extend(data.take().map(|from| &bytes[from..at]));
        if kind == 0xd9 {
            parts.push(&bytes[at..at + 2]);
            break;
        }
        let length = bytes.get(at + 2..at + 4)?;
        let length = usize::from(u16::from_be_bytes([length[0], length[1]]));
        let part = bytes.get(at..at + 2 + length)?;
        let inside = part.get(4..)?;
        let stays = match kind {
            0xe0 => inside.starts_with(b"JFIF\0"),
            0xe1 if inside.starts_with(b"Exif\0\0") => {
                turned.get_or_insert_with(|| turn(inside));
                false
            }
            0xe2 => inside.starts_with(b"ICC_PROFILE\0"),
            // How its colours are written.
            0xee => inside.starts_with(b"Adobe"),
            0xe1..=0xef | 0xfe => false,
            _ => true,
        };
        if stays {
            parts.push(part);
        }
        at += part.len();
        if kind == 0xda {
            data = Some(at);
            has_begun = true;
        }
    }
    let colours = parts.iter().filter(|part| is_colours(part));
    if colours.map(|part| part.len()).sum::<usize>() > MOST_COLOURS {
        parts.retain(|part| !is_colours(part));
    }
    has_begun.then(|| Parts {
        bytes: parts.concat(),
        turn: turned.unwrap_or(Orientation::NoTransforms),
        is_moving: false,
    })
}

fn png(bytes: &[u8]) -> Option<Parts> {
    let mut parts = vec![bytes.get(..8)?];
    let (mut turned, mut is_moving) = (None, false);
    let mut at = 8;
    while at < bytes.len() {
        let length = bytes.get(at..at + 4)?.try_into().ok()?;
        let length = u32::from_be_bytes(length) as usize;
        let part = bytes.get(at..at.checked_add(length)?.checked_add(12)?)?;
        let kind = &part[4..8];
        match kind {
            b"eXIf" => turned = Some(turn(&part[8..8 + length])),
            b"acTL" => is_moving = true,
            b"tRNS" => parts.push(part),
            b"iCCP" if length <= MOST_COLOURS => parts.push(part),
            // Without these it can't be drawn.
            _ if kind[0].is_ascii_uppercase() => parts.push(part),
            _ => {}
        }
        if kind == b"IEND" {
            break;
        }
        at += part.len();
    }
    Some(Parts {
        bytes: parts.concat(),
        turn: turned.unwrap_or(Orientation::NoTransforms),
        is_moving,
    })
}

/// Who reads a WebP makes room for as much as a part says it has, up to 4 GB, and only then looks whether it is there.
fn webp(bytes: &[u8]) -> Option<Parts> {
    /// What a picture in several parts says it has.
    const HAS_COLOURS: u8 = 0x20;
    const IS_CLEAR: u8 = 0x10;
    const MOVES: u8 = 0x02;
    let number = |at: usize| {
        let four = bytes.get(at..at + 4)?.try_into().ok()?;
        Some(u32::from_le_bytes(four) as usize)
    };
    let bytes = bytes.get(..number(4)?.checked_add(8)?)?;
    let first = bytes.get(12..16)?;
    let (mut turned, mut is_moving) = (None, false);
    let mut stay: [Option<&[u8]>; 5] = [None; 5];
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let kind = &bytes[at..at + 4];
        let end = number(at + 4)?.checked_add(at + 8)?;
        let part = bytes.get(at..end)?;
        // In this order they are written.
        let place = match kind {
            b"VP8X" => Some(0),
            b"ICCP" if part.len() <= MOST_COLOURS => Some(1),
            b"ALPH" => Some(2),
            b"VP8 " => Some(3),
            b"VP8L" => Some(4),
            b"EXIF" => {
                turned.get_or_insert_with(|| turn(&part[8..]));
                None
            }
            b"ANIM" | b"ANMF" => {
                is_moving = true;
                None
            }
            _ => None,
        };
        if let Some(place) = place {
            stay[place].get_or_insert(part);
        }
        // One of an odd length is filled up.
        at = end + end % 2;
        if first != b"VP8X" {
            break;
        }
    }
    let mut out = [&bytes[..4], &[0; 4], b"WEBP"].concat();
    for part in stay.into_iter().flatten() {
        out.extend(part);
        out.resize(out.len().next_multiple_of(2), 0);
    }
    if first == b"VP8X" {
        let has = out.get_mut(20)?;
        is_moving |= *has & MOVES != 0;
        *has &= IS_CLEAR;
        if stay[1].is_some() {
            *has |= HAS_COLOURS;
        }
    }
    let length = u32::try_from(out.len() - 8).ok()?;
    out[4..8].copy_from_slice(&length.to_le_bytes());
    Some(Parts {
        bytes: out,
        turn: turned.unwrap_or(Orientation::NoTransforms),
        is_moving,
    })
}
