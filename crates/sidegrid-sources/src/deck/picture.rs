//! A key's picture, as a file that a page can show.
use super::wire::{self, ImageFormat};

/// The largest side that is read.
const LARGEST: u32 = 512;

/// The app's pixels are blue, green, red, alpha. One that is empty stays so.
fn turn(pixels: &mut [u8]) {
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
}

pub(crate) fn png(pixels: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().ok()?;
    writer.write_image_data(pixels).ok()?;
    writer.finish().ok()?;
    Some(file)
}

/// None when the key has none, or it can't be read. What comes as a file already is looked at by whoever takes it.
pub fn file(image: &wire::Image) -> Option<Vec<u8>> {
    if image.image.is_empty() {
        return None;
    }
    if image.format != ImageFormat::Lz4 as i32 {
        return Some(image.image.clone());
    }
    let size = image.size.as_ref();
    let (width, height) = size.map_or((wire::PICTURE, wire::PICTURE), |s| (s.width, s.height));
    if !(1..=LARGEST).contains(&width) || !(1..=LARGEST).contains(&height) {
        return None;
    }
    let length = (width * height * 4) as usize;
    let mut pixels = lz4_flex::block::decompress(&image.image, length).ok()?;
    if pixels.len() != length {
        return None;
    }
    turn(&mut pixels);
    png(&pixels, width, height)
}

#[test]
fn a_blue_pixel_stays_blue_and_a_wrong_size_is_none() {
    let of = |width, height, pixels: &[u8]| wire::Image {
        format: ImageFormat::Lz4 as i32,
        r#type: 0,
        size: Some(wire::Size { width, height }),
        row_bytes: 0,
        image: lz4_flex::block::compress(pixels),
    };
    let made = file(&of(2, 1, &[255, 0, 0, 255, 0, 0, 0, 0])).expect("a picture");
    let mut reader = png::Decoder::new(std::io::Cursor::new(made))
        .read_info()
        .expect("a png");
    let mut pixels = [0; 8];
    reader.next_frame(&mut pixels).expect("its pixels");
    assert_eq!(pixels, [0, 0, 255, 255, 0, 0, 0, 0]);
    assert!(file(&of(2, 2, &[1; 8])).is_none());
    assert!(file(&of(4096, 4096, &[1; 8])).is_none());
}
