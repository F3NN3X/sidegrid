//! A picture as the library keeps it: no larger than it has to be, turned the right way round, and without what a camera wrote about it.
//! One that is right already keeps its own data, so it loses nothing. All others are written anew.
use super::parts::{self, MOST_COLOURS, Parts};
use super::{LARGEST, too_large};
use crate::store::Refused;
use crate::store::picture::extension;
use image::codecs::jpeg::{JpegDecoder, JpegEncoder};
use image::codecs::png::PngDecoder;
use image::codecs::webp::{WebPDecoder, WebPEncoder};
use image::imageops::FilterType;
use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageEncoder, Limits};
use sidegrid_formats::pixels;
use std::io::Cursor;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, PoisonError};

/// The largest a picture that is read may be: a photo of 50 megapixels fits. Its header says how large it is, before anything is read.
const WIDEST: u32 = 16_000;
const MOST_PIXELS: u64 = 52_000_000;
/// Its pixels as they are read, in bytes: with 16 bits a colour there can be fewer of them.
const MOST_READ: u64 = 256 * 1024 * 1024;
/// What else a PNG can need while it is read, in bytes: above all its colour profile, packed and unpacked.
const MOST_BESIDE: u64 = 4 * 1024 * 1024;
/// No display draws one that is larger on a side.
pub const LARGEST_SIDE: u32 = 8_192;
/// One without loss is kept up to this size, in bytes. A photo that would be larger becomes a JPEG.
const MOST_LOSSLESS: usize = 1024 * 1024;
/// The same for a PNG that is right already.
const MOST_KEPT: usize = 4 * 1024 * 1024;
const QUALITY: u8 = 88;
/// The longer side of the small one the studio shows, in px.
const SMALL: u32 = 400;
/// The same for one from somewhere else.
const FROM_ELSEWHERE: u32 = 1_280;

/// How large a picture is to be.
#[derive(Clone, Copy)]
pub enum Size {
    /// As small as it still fills this width and height. It is never made larger.
    Fills(u32, u32),
    /// Neither side longer than this.
    Within(u32),
}

fn unusable(why: &str) -> Refused {
    Refused::Unusable(why.into())
}

const BROKEN: &str = "Can't read this picture. Choose a complete, undamaged copy.";

/// Why one of this size isn't read.
fn fits(width: u32, height: u32) -> Result<(), Refused> {
    let pixels = u64::from(width) * u64::from(height);
    if width == 0 || height == 0 {
        return Err(unusable(BROKEN));
    }
    if width.max(height) > WIDEST || pixels > MOST_PIXELS {
        return Err(Refused::Unusable(format!(
            "This picture is {width} × {height} px. It can have {} megapixels, and {WIDEST} px on a side.",
            MOST_PIXELS / 1_000_000
        )));
    }
    Ok(())
}

/// The picture as it is kept: how its file ends, and its bytes. `ending` is what it is now.
pub fn made(
    bytes: &[u8],
    ending: &'static str,
    size: Size,
) -> Result<(&'static str, Vec<u8>), Refused> {
    written_as(bytes, ending, size, false)
}

/// A picture as Windows reads it for sure, in the size it has: a WebP is written anew, and all others stay as they are.
pub fn for_windows(
    bytes: Vec<u8>,
    ending: &'static str,
) -> Result<(&'static str, Vec<u8>), Refused> {
    if ending != "webp" {
        return Ok((ending, bytes));
    }
    let broken = || unusable(BROKEN);
    let done = catch_unwind(|| {
        let parts = parts::of(&bytes, ending).ok_or_else(broken)?;
        let image = read(&parts, ending, Size::Within(LARGEST_SIDE))?.image;
        let mut made = Vec::new();
        // Of one that is clear in places the rest is Windows' own color, so nothing of it is lost here.
        let ending = match is_clear(&image) {
            true => image
                .write_to(&mut Cursor::new(&mut made), image::ImageFormat::Png)
                .map(|()| "png"),
            false => JpegEncoder::new_with_quality(&mut made, 95)
                .encode_image(&image.to_rgb8())
                .map(|()| "jpg"),
        };
        Ok((ending.map_err(|_| broken())?, made))
    });
    done.unwrap_or_else(|_| Err(broken()))
}

/// `is_new`: nothing is taken over as it is, also when it has the right size.
fn written_as(
    bytes: &[u8],
    ending: &'static str,
    size: Size,
    is_new: bool,
) -> Result<(&'static str, Vec<u8>), Refused> {
    /// One at a time, so many of them together never need more memory than one.
    static ONE: Mutex<()> = Mutex::new(());
    let (width, height) = pixels(bytes, ending).ok_or_else(|| unusable(BROKEN))?;
    fits(width, height)?;
    let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
    // Whatever a broken file does to who reads it, it ends here.
    let done = catch_unwind(AssertUnwindSafe(|| {
        let parts = parts::of(bytes, ending).ok_or_else(|| unusable(BROKEN))?;
        let read = read(&parts, ending, size)?;
        match (read.is_right, ending) {
            (true, "jpg" | "webp") if !is_new => Ok((ending, parts.bytes)),
            (is_right, _) => {
                let most = if is_right { MOST_KEPT } else { MOST_LOSSLESS };
                written(&read.image, read.colours, ending, most).map_err(|_| unusable(BROKEN))
            }
        }
    }));
    let (ending, made) = done.unwrap_or_else(|_| Err(unusable(BROKEN)))?;
    if made.len() as u64 > LARGEST {
        return Err(Refused::Unusable(format!(
            "This picture can't be kept without loss. {} Save it smaller, or as JPEG.",
            too_large()
        )));
    }
    Ok((ending, made))
}

struct Read {
    image: DynamicImage,
    colours: Option<Vec<u8>>,
    /// It has the size it is to have, and wasn't turned.
    is_right: bool,
}

fn read(parts: &Parts, ending: &str, size: Size) -> Result<Read, Refused> {
    let broken = |_| unusable(BROKEN);
    if parts.is_moving {
        return Err(unusable(
            "Animated pictures aren't supported. Save as MP4 or WebM.",
        ));
    }
    let input = Cursor::new(&parts.bytes);
    let mut decoder: Box<dyn ImageDecoder + '_> = match ending {
        "png" => {
            // A profile that is larger unpacked is left out by who reads it.
            let mut limits = Limits::default();
            limits.max_alloc = Some(MOST_BESIDE);
            Box::new(PngDecoder::with_limits(input, limits).map_err(broken)?)
        }
        "webp" => Box::new(WebPDecoder::new(input).map_err(broken)?),
        _ => Box::new(JpegDecoder::new(input).map_err(broken)?),
    };
    // What the decoder understood counts, not what its header looked like to us.
    let (width, height) = decoder.dimensions();
    fits(width, height)?;
    if decoder.total_bytes() > MOST_READ {
        return Err(unusable("Export the image with 8 bits per colour channel."));
    }
    // Those of a grey picture or of one for print don't fit what is written.
    let colours =
        decoder.icc_profile().ok().flatten().filter(|profile| {
            profile.len() <= MOST_COLOURS && profile.get(16..20) == Some(b"RGB ")
        });
    let turn = parts.turn;
    let image = DynamicImage::from_decoder(decoder).map_err(broken)?;
    let is_lying = matches!(
        turn,
        Orientation::Rotate90
            | Orientation::Rotate270
            | Orientation::Rotate90FlipH
            | Orientation::Rotate270FlipH
    );
    let smaller = smaller((width, height), is_lying, size);
    let mut image = eight_bits(image);
    if let Some((width, height)) = smaller {
        image = shrunk(image, width, height);
    }
    image.apply_orientation(turn);
    Ok(Read {
        image,
        colours,
        is_right: smaller.is_none() && turn == Orientation::NoTransforms,
    })
}

fn eight_bits(image: DynamicImage) -> DynamicImage {
    match image {
        DynamicImage::ImageRgb8(_) | DynamicImage::ImageRgba8(_) => image,
        image if image.color().has_alpha() => image.to_rgba8().into(),
        image => image.to_rgb8().into(),
    }
}

/// The size it gets, when that is another one. `is_lying`: it is turned after that, so its sides change places.
fn smaller((width, height): (u32, u32), is_lying: bool, size: Size) -> Option<(u32, u32)> {
    let (w, h) = (f64::from(width), f64::from(height));
    let longest = |most: u32| f64::from(most) / w.max(h);
    let by = match size {
        Size::Within(most) => longest(most),
        Size::Fills(over, up) => {
            let (over, up) = if is_lying { (up, over) } else { (over, up) };
            let fills = (f64::from(over) / w).max(f64::from(up) / h);
            fills.min(longest(LARGEST_SIDE))
        }
    };
    let side = |px: f64| (px * by).round().max(1.0) as u32;
    (by < 1.0).then(|| (side(w), side(h)))
}

fn is_clear(image: &DynamicImage) -> bool {
    image
        .as_rgba8()
        .is_some_and(|all| all.pixels().any(|p| p[3] != u8::MAX))
}

/// Changes each colour by how much is seen of it.
fn each_colour(image: &mut DynamicImage, change: impl Fn(u32, u32) -> u32) {
    for pixel in image
        .as_mut_rgba8()
        .into_iter()
        .flat_map(|all| all.pixels_mut())
    {
        let [colours @ .., seen] = &mut pixel.0;
        for colour in colours {
            let new = change(u32::from(*colour), u32::from(*seen));
            *colour = u8::try_from(new).unwrap_or(u8::MAX);
        }
    }
}

/// What nobody sees has a colour too, mostly black. So each pixel counts for as much as is seen of it, or the edges would get dark.
fn shrunk(mut image: DynamicImage, width: u32, height: u32) -> DynamicImage {
    if !is_clear(&image) {
        return resized(&image, width, height);
    }
    each_colour(&mut image, |colour, seen| (colour * seen + 127) / 255);
    let mut image = resized(&image, width, height);
    each_colour(&mut image, |colour, seen| {
        (colour * 255 + seen / 2).checked_div(seen).unwrap_or(0)
    });
    image
}

/// Far down it goes in two steps: the fine one is slow, and takes much memory, for a large picture.
fn resized(image: &DynamicImage, width: u32, height: u32) -> DynamicImage {
    let (over, up) = (width.saturating_mul(2), height.saturating_mul(2));
    if image.width() > over && image.height() > up {
        let near = image.thumbnail_exact(over, up);
        return near.resize_exact(width, height, FilterType::CatmullRom);
    }
    image.resize_exact(width, height, FilterType::Lanczos3)
}

fn written(
    image: &DynamicImage,
    colours: Option<Vec<u8>>,
    ending: &str,
    most_lossless: usize,
) -> image::ImageResult<(&'static str, Vec<u8>)> {
    let clear = image.as_rgba8().filter(|_| is_clear(image));
    let mut out = Vec::new();
    if ending != "jpg" {
        let mut to = WebPEncoder::new_lossless(&mut out);
        if let Some(colours) = &colours {
            let _ = to.set_icc_profile(colours.clone());
        }
        match clear {
            Some(clear) => write(
                to,
                clear,
                clear.dimensions(),
                image::ExtendedColorType::Rgba8,
            )?,
            None => {
                let plain = image.to_rgb8();
                write(
                    to,
                    &plain,
                    plain.dimensions(),
                    image::ExtendedColorType::Rgb8,
                )?;
            }
        }
        if clear.is_some() || out.len() <= most_lossless {
            return Ok(("webp", out));
        }
        out.clear();
    }
    let mut to = JpegEncoder::new_with_quality(&mut out, QUALITY);
    if let Some(colours) = colours {
        let _ = to.set_icc_profile(colours);
    }
    let plain = image.to_rgb8();
    write(
        to,
        &plain,
        plain.dimensions(),
        image::ExtendedColorType::Rgb8,
    )?;
    Ok(("jpg", out))
}

fn write(
    to: impl ImageEncoder,
    all: &[u8],
    (width, height): (u32, u32),
    colour: image::ExtendedColorType,
) -> image::ImageResult<()> {
    to.write_image(all, width, height, colour)
}

/// A picture from somewhere else, read and made anew, with no side longer than what the studio shows.
pub fn made_again(bytes: &[u8]) -> Result<(&'static str, Vec<u8>), Refused> {
    let ending = extension(bytes).ok_or_else(|| unusable(BROKEN))?;
    written_as(bytes, ending, Size::Within(FROM_ELSEWHERE), true)
}

/// The same small, for the studio's list.
pub fn small(bytes: &[u8], ending: &'static str) -> Result<(&'static str, Vec<u8>), Refused> {
    made(bytes, ending, Size::Within(SMALL))
}
