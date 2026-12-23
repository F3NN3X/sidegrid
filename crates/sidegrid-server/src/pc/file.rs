//! Moving a file or a folder without ever replacing one, and putting a file in the place of another that is kept.
use std::fs::File;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::GENERIC_WRITE;
use windows_sys::Win32::Storage::FileSystem::{
    BY_HANDLE_FILE_INFORMATION, DELETE, FILE_RENAME_INFO, FILE_RENAME_INFO_0, FileRenameInfo,
    GetDiskFreeSpaceExW, GetFileInformationByHandle, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    ReplaceFileW, SYNCHRONIZE, SetFileInformationByHandle,
};

/// The path as Windows takes it at any length, with a zero at the end.
fn long(path: &Path) -> Vec<u16> {
    let slash = u16::from(b'/');
    let plain: Vec<u16> = path.as_os_str().encode_wide().collect();
    let on_a_drive = plain.get(1) == Some(&u16::from(b':'));
    let front = if on_a_drive { r"\\?\" } else { "" };
    let back = |c: u16| if c == slash { u16::from(b'\\') } else { c };
    front
        .encode_utf16()
        .chain(plain.into_iter().map(back))
        .chain([0])
        .collect()
}

/// Moves it, on the same disk, in one step. It fails with `AlreadyExists` when something is at the new place.
pub fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (long(from), long(to));
    // SAFETY: both names end with a zero and outlive the call.
    let moved = unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) };
    if moved == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// How many bytes more this user can put on the disk that the folder is on.
pub fn free(folder: &Path) -> io::Result<u64> {
    let folder = long(folder);
    let mut free = 0;
    // SAFETY: the name ends with a zero, and both outlive the call. What isn't asked for is null.
    let is_told =
        unsafe { GetDiskFreeSpaceExW(folder.as_ptr(), &mut free, null_mut(), null_mut()) };
    if is_told == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(free)
}

/// How many names a file has on its disk. Whoever puts another in its place only does so for one of them.
pub fn names_of(file: &File) -> io::Result<u32> {
    // SAFETY: the handle is open, all zeros is a value of this type, and it outlives the call.
    unsafe {
        let mut about: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
        if GetFileInformationByHandle(file.as_raw_handle(), &mut about) == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(about.nNumberOfLinks)
    }
}

/// Opened to be moved. As long as this is open nobody else can hold it in a way that keeps it where it is.
fn to_move(path: &Path, also: u32) -> io::Result<File> {
    let mut open = File::options();
    open.access_mode(DELETE | SYNCHRONIZE | also).open(path)
}

/// Moves a file that is open. It fails with `AlreadyExists` when something is at the new place.
fn move_open(file: &File, to: &Path) -> io::Result<()> {
    let to = long(to);
    let front = std::mem::offset_of!(FILE_RENAME_INFO, FileName);
    let length = front + to.len() * 2;
    let mut buffer = vec![0u64; length.div_ceil(8) + 1];
    // SAFETY: the buffer is aligned, and long enough for the head and the whole name behind it. The handle is open.
    let moved = unsafe {
        let info = buffer.as_mut_ptr().cast::<FILE_RENAME_INFO>();
        (&raw mut (*info).Anonymous).write(FILE_RENAME_INFO_0 {
            ReplaceIfExists: false,
        });
        (&raw mut (*info).RootDirectory).write(null_mut());
        (&raw mut (*info).FileNameLength).write(((to.len() - 1) * 2) as u32);
        let name = buffer.as_mut_ptr().cast::<u8>().add(front).cast::<u16>();
        name.copy_from_nonoverlapping(to.as_ptr(), to.len());
        let handle = file.as_raw_handle();
        SetFileInformationByHandle(
            handle,
            FileRenameInfo,
            buffer.as_ptr().cast(),
            length as u32,
        )
    };
    if moved == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Puts `new` in the place of `file`, which goes to `old` as it is at that moment. When something holds one of them, all stay as they
/// were. A file that another program puts there in between stays too, and then `new` does not move: `ReplaceFileW` writes over it.
/// Only a stop in the middle leaves `file` at `old` and nothing in its place.
pub fn replace(file: &Path, new: &Path, old: &Path) -> io::Result<()> {
    let (before, after) = (to_move(file, 0)?, to_move(new, GENERIC_WRITE)?);
    move_open(&before, old)?;
    move_open(&after, file).inspect_err(|e| {
        if e.kind() != io::ErrorKind::AlreadyExists {
            let _ = move_open(&before, file);
        }
    })?;
    // On the disk, before anyone is told that it is saved. It is in its place, whatever comes of this.
    let _ = after.sync_all();
    Ok(())
}

/// Puts `new` in the place of another program's file, which goes to `old`. Who may read it, and all else but what is in it, stays as it
/// was, which [`replace`] doesn't do. Without a place for the old one Windows can fail in a way that leaves none of it.
pub fn put_over(file: &Path, new: &Path, old: &Path) -> io::Result<()> {
    let [to, from, kept] = [file, new, old].map(long);
    // SAFETY: all names end with a zero and outlive the call. The rest is not used.
    let done =
        unsafe { ReplaceFileW(to.as_ptr(), from.as_ptr(), kept.as_ptr(), 0, null(), null()) };
    if done == 0 {
        let why = io::Error::last_os_error();
        // It got as far as moving the old one away. That fails when it is still in its place.
        let _ = move_new(old, file);
        return Err(why);
    }
    Ok(())
}

#[test]
fn nothing_is_moved_over() {
    let folder = std::env::temp_dir().join(format!("sidegrid-move-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("made");
    let (a, b) = (folder.join("a"), folder.join("b"));
    std::fs::write(&a, "a").expect("written");
    std::fs::write(&b, "b").expect("written");
    let over = move_new(&a, &b).expect_err("refused").kind();
    let kept = std::fs::read(&b).expect("there");
    let new = move_new(&a, &folder.join("c"));
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!((over, kept), (io::ErrorKind::AlreadyExists, b"b".to_vec()));
    new.expect("moved");
}
