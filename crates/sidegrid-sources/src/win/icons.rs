//! The icon of a program, as Windows shows it, from its file.
use super::names::{remote, wide};
use std::ffi::c_void;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, HBITMAP,
    ReleaseDC,
};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_ICONONLY,
};
use windows::core::PCWSTR;

/// The size there is of nearly every icon, in px.
pub const SIDE: u32 = 256;

/// The pixels of a bitmap of that size, from its top: red, green, blue and how much is seen.
///
/// # Safety
/// `bitmap` must be one that is there until this comes back.
unsafe fn pixels(bitmap: HBITMAP) -> Option<Vec<u8>> {
    let mut about = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: SIDE as i32,
            // Below nothing: the first line is the one at the top.
            biHeight: -(SIDE as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (SIDE * SIDE * 4) as usize];
    // SAFETY: the buffer has room for all the lines of the size and depth that `about` says, and what is got is let go of.
    let lines = unsafe {
        let screen = GetDC(None);
        let to = Some(pixels.as_mut_ptr().cast::<c_void>());
        let lines = GetDIBits(screen, bitmap, 0, SIDE, to, &mut about, DIB_RGB_COLORS);
        ReleaseDC(None, screen);
        lines
    };
    if lines != SIDE as i32 {
        return None;
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let seen = u32::from(pixel[3]);
        pixel.swap(0, 2);
        // Windows has each colour made as much weaker as less of it is seen.
        for colour in &mut pixel[..3] {
            let whole = (u32::from(*colour) * 255 + seen / 2).checked_div(seen);
            *colour = u8::try_from(whole.unwrap_or(0)).unwrap_or(u8::MAX);
        }
    }
    pixels.iter().any(|part| *part != 0).then_some(pixels)
}

/// The icon of the program in this file, `SIDE` px wide and high. It can take a while, so it is asked for on a thread that may wait. A file
/// on another PC isn't opened, and has none.
pub fn of(path: &str) -> Option<Vec<u8>> {
    if remote(path) {
        return None;
    }
    let path = wide(path);
    // SAFETY: COM is let go of as often as it was got, after everything that needs it. `path` ends in a NUL and outlives the call, and
    // the bitmap is ours to delete.
    unsafe {
        let has_com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let read = || {
            let item: IShellItemImageFactory =
                SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None).ok()?;
            let side = SIDE as i32;
            let bitmap = item.GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY);
            let bitmap = bitmap.ok()?;
            let found = pixels(bitmap);
            let _ = DeleteObject(bitmap.into());
            found
        };
        let found = read();
        if has_com {
            CoUninitialize();
        }
        found
    }
}

#[test]
fn a_program_of_windows_has_an_icon_and_what_isnt_there_has_none() {
    let system = std::env::var("SystemRoot").unwrap_or_default();
    let found = of(&format!("{system}\\explorer.exe")).expect("an icon");
    assert_eq!(found.len(), (SIDE * SIDE * 4) as usize);
    assert!(of("C:\\none\\such\\file.exe").is_none());
}

#[test]
fn a_program_on_another_pc_is_never_opened() {
    // Only the path is looked at: of a name that nobody has, Windows would ask the network first.
    for path in [
        "\\\\pc.invalid\\tools\\thing.exe",
        "\\\\?\\UNC\\pc.invalid\\tools\\thing.exe",
    ] {
        assert!(remote(path));
        assert!(of(path).is_none());
    }
}
