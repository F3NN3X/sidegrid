//! A file as it is given to somebody else: what shows it, and nothing of what a camera, a phone or a program wrote about it, such as when and
//! where it was. What lies in the folder can have been put there by hand, so all of it is looked through again.
use super::made::{LARGEST_SIDE, Size, made};
use super::parts;
use super::sort::{self, Sort};
use crate::store::Refused;
use image::metadata::Orientation;

const DAMAGED: &str = "It is damaged, or not all of it is here.";
const OTHER_DATA: &str = "It has more in it than a picture and sound, and nobody can say what.";

/// How its name ends, and its bytes. Or why nobody gets it.
pub fn bare(bytes: &[u8]) -> Result<(&'static str, Vec<u8>), String> {
    let sort = Sort::of(bytes).ok_or_else(|| sort::why_not(bytes))?;
    let ending = sort.ending();
    match sort {
        Sort::Picture(ending) => {
            let parts = parts::of(bytes, ending).ok_or(DAMAGED)?;
            if parts.turn == Orientation::NoTransforms && !parts.is_moving {
                return Ok((ending, parts.bytes));
            }
            made(bytes, ending, Size::Within(LARGEST_SIDE)).map_err(|why| match why {
                Refused::Unusable(say) => say,
                _ => DAMAGED.into(),
            })
        }
        Sort::Icon => sort::clean(bytes).map(|clean| (ending, clean)),
        _ if !sort::is_whole(sort, bytes) => Err(DAMAGED.into()),
        Sort::Video("mp4") => {
            let mut all = bytes.to_vec();
            mp4(&mut all, false).ok_or(DAMAGED)??;
            Ok((ending, all))
        }
        Sort::Video(_) => {
            let mut all = bytes.to_vec();
            webm(&mut all).ok_or(DAMAGED)?;
            Ok((ending, all))
        }
        Sort::Font => Ok((ending, bytes.to_vec())),
    }
}

/// Goes through the boxes of an MP4. What says something about it becomes an empty one of the same size, so everything stays where the list
/// of the pictures says it is. None: it ends before it is over.
fn mp4(all: &mut [u8], is_inside: bool) -> Option<Result<(), String>> {
    let mut at = 0;
    while at < all.len() {
        let four = |from: usize| {
            Some(u32::from_be_bytes(
                all.get(from..from + 4)?.try_into().ok()?,
            ))
        };
        let kind: [u8; 4] = all.get(at + 4..at + 8)?.try_into().ok()?;
        let (head, size) = match four(at)? {
            0 => (8, all.len() - at),
            1 => {
                let size = u64::from(four(at + 8)?) << 32 | u64::from(four(at + 12)?);
                (16, usize::try_from(size).ok()?)
            }
            size => (8, size as usize),
        };
        let end = at
            .checked_add(size)
            .filter(|end| *end <= all.len() && size >= head)?;
        let inside = &mut all[at + head..end];
        match &kind {
            b"moov" | b"trak" | b"mdia" | b"moof" | b"traf" | b"edts" | b"mvex" => {
                if let Err(why) = mp4(inside, true)? {
                    return Some(Err(why));
                }
            }
            // When it was made and changed.
            b"mvhd" | b"tkhd" | b"mdhd" => {
                let times = if *inside.first()? == 1 { 16 } else { 8 };
                inside.get_mut(4..4 + times)?.fill(0);
            }
            b"hdlr" => {
                // Where a phone writes the way it went, picture by picture.
                if !matches!(inside.get(8..12)?, b"vide" | b"soun") {
                    return Some(Err(OTHER_DATA.into()));
                }
                // What the program that made it calls this.
                inside.get_mut(24..)?.fill(0);
            }
            b"ftyp" | b"styp" | b"mdat" | b"sidx" | b"mfra" if !is_inside => {}
            b"minf" | b"elst" | b"trex" | b"mehd" | b"mfhd" | b"tfhd" | b"tfdt" | b"trun"
            | b"tref" | b"sbgp" | b"sgpd" | b"saiz" | b"saio" | b"senc" | b"subs"
                if is_inside => {}
            _ => {
                inside.fill(0);
                all[at + 4..at + 8].copy_from_slice(b"free");
            }
        }
        at = end;
    }
    Some(Ok(()))
}

/// The same for a WebM. None: it isn't written as one.
fn webm(all: &mut [u8]) -> Option<()> {
    const HEAD: u32 = 0x1a45_dfa3;
    const SEGMENT: u32 = 0x1853_8067;
    const CLUSTER: u32 = 0x1f43_b675;
    const INFO: u32 = 0x1549_a966;
    const TRACKS: u32 = 0x1654_ae6b;
    const TRACK: u32 = 0xae;
    /// What is needed to draw it: where what is, when, and the pictures themselves.
    const STAYS: [u32; 19] = [
        HEAD,
        0x114d_9b74,
        0x1c53_bb6b,
        0xe7,
        0xa3,
        0xa0,
        0xab,
        0xa7, // Of the segment and of a cluster.
        0x2a_d7b1,
        0x4489,
        0x4d80,
        0x5741, // Of the info: how long a tick is, how long it is, and which program wrote it.
        0xd7,
        0x73c5,
        0x83,
        0x86,
        0x63a2,
        0xe0,
        0xe1, // Of a track.
    ];
    /// The rest of a track that changes how it is drawn.
    const OF_TRACK: [u32; 12] = [
        0xb9, 0x88, 0x55aa, 0x9c, 0x6de7, 0x6df8, 0x23_e383, 0x55ee, 0x56aa, 0x56bb, 0x22_b59c,
        0x6d80,
    ];
    let mut at = 0;
    while at < all.len() {
        let first = *all.get(at)?;
        let length = first.leading_zeros() as usize + 1;
        if length > 4 {
            return None;
        }
        let id = all
            .get(at..at + length)?
            .iter()
            .fold(0, |id, b| id << 8 | u32::from(*b));
        let of_size = at + length;
        let first = *all.get(of_size)?;
        let long = first.leading_zeros() as usize + 1;
        if long > 8 {
            return None;
        }
        let bytes = all.get(of_size..of_size + long)?;
        let start = u64::from(first) & ((1u64 << (8 - long)) - 1);
        let size = bytes[1..]
            .iter()
            .fold(start, |size, b| size << 8 | u64::from(*b));
        let from = of_size + long;
        // As one that was sent while it was made has it: until the next one of its kind.
        let is_open = size == (1u64 << (7 * long)) - 1;
        if matches!(id, SEGMENT | CLUSTER | INFO | TRACKS | TRACK) {
            at = from;
            continue;
        }
        if is_open {
            return None;
        }
        let end = from
            .checked_add(usize::try_from(size).ok()?)
            .filter(|end| *end <= all.len())?;
        if !STAYS.contains(&id) && !OF_TRACK.contains(&id) {
            void(&mut all[at..end]);
        } else if matches!(id, 0x4d80 | 0x5741) {
            all[from..end].fill(b' ');
        }
        at = end;
    }
    Some(())
}

/// One that says nothing, just as long.
fn void(one: &mut [u8]) {
    one.fill(0);
    one[0] = 0xec;
    if one.len() >= 9 {
        let size = (one.len() - 9) as u64;
        one[1..9].copy_from_slice(&size.to_be_bytes());
        one[1] = 0x01;
    } else {
        one[1] = 0x80 | (one.len() - 2) as u8;
    }
}

#[test]
fn what_a_camera_wrote_is_gone_from_a_video() {
    let one = |kind: &[u8], inside: &[u8]| {
        let size = (inside.len() + 8) as u32;
        [&size.to_be_bytes(), kind, inside].concat()
    };
    let hdlr = |kind: &[u8]| one(b"hdlr", &[&[0; 8], kind, &[0; 12], b"by Anna\0"].concat());
    let of = |kind: &[u8]| {
        let trak = one(b"trak", &one(b"mdia", &hdlr(kind)));
        let place = one(b"udta", b"+59.91+010.75/");
        let moov = one(b"moov", &[one(b"mvhd", &[7; 100]), trak, place].concat());
        [
            one(b"ftyp", b"isom\0\0\0\0"),
            moov,
            one(b"mdat", b"pictures"),
            one(b"uuid", b"Oslo"),
        ]
        .concat()
    };
    let video = of(b"vide");
    let (ending, made) = bare(&video).expect("a video");
    assert_eq!((ending, made.len()), ("mp4", video.len()));
    let has = |part: &[u8]| made.windows(part.len()).any(|own| own == part);
    assert!(has(b"pictures") && !has(b"+59.91") && !has(b"Oslo") && !has(b"Anna"));
    assert_eq!(bare(&of(b"meta")), Err(OTHER_DATA.into()));

    let part = |id: &[u8], inside: &[u8]| [id, &[0x80 | inside.len() as u8], inside].concat();
    let tags = part(&[0x12, 0x54, 0xc3, 0x67], b"LOCATION Oslo");
    let info = part(
        &[0x15, 0x49, 0xa9, 0x66],
        &[
            part(&[0x7b, 0xa9], b"Anna's day"),
            part(&[0x4d, 0x80], b"lib"),
        ]
        .concat(),
    );
    let cluster = part(&[0x1f, 0x43, 0xb6, 0x75], &part(&[0xa3], b"pictures"));
    let head = part(&[0x1a, 0x45, 0xdf, 0xa3], &part(&[0x42, 0x82], b"webm"));
    let open = [&[0x18, 0x53, 0x80, 0x67, 0x01][..], &[0xff; 7]].concat();
    let video = [head, open, info, cluster, tags].concat();
    let (ending, made) = bare(&video).expect("a video");
    assert_eq!((ending, made.len()), ("webm", video.len()));
    let has = |part: &[u8]| made.windows(part.len()).any(|own| own == part);
    assert!(has(b"webm") && has(b"pictures") && !has(b"Oslo") && !has(b"Anna"));
}
