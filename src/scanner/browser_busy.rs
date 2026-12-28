//! Point-in-time, read-only advisory-lock probe. Never opens a SQLite connection, reads
//! cookies/history, follows a leaf symlink, or obtains a write/record lock itself.
use std::{
    ffi::{CString, OsStr},
    fs::File,
    io,
    os::{
        fd::{AsFd, AsRawFd, BorrowedFd, FromRawFd},
        unix::{ffi::OsStrExt, fs::MetadataExt},
    },
    path::{Component, Path},
};

pub(super) fn unavailable(
    parent: BorrowedFd<'_>,
    name: &OsStr,
    device: u64,
    inode: u64,
) -> io::Result<bool> {
    let mut components = Path::new(name).components();
    if !matches!(components.next(), Some(Component::Normal(_))) || components.next().is_some() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Geçersiz dosya adı",
        ));
    }
    let name = CString::new(name.as_bytes())?;
    // SAFETY: parent is open and the one-component leaf name is NUL-terminated.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NONBLOCK | libc::O_NOFOLLOW,
        )
    };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: openat returned a new descriptor whose sole owner is this File.
    let file = unsafe { File::from_raw_fd(fd) };
    let meta = file.metadata()?;
    if !meta.is_file() || meta.dev() != device || meta.ino() != inode {
        return Err(io::Error::other("Tarayıcı dosyası taramadan sonra değişti"));
    }
    conflicting_lock(file.as_fd())
}

fn conflicting_lock(fd: BorrowedFd<'_>) -> io::Result<bool> {
    // SAFETY: flock is a C integer-field struct. Zero start/len with SEEK_SET covers every byte;
    // F_GETLK queries for incompatible locks owned by another process without taking a lock.
    let mut probe: libc::flock = unsafe { std::mem::zeroed() };
    probe.l_type = libc::F_WRLCK as _;
    probe.l_whence = libc::SEEK_SET as _;
    if unsafe { libc::fcntl(fd.as_raw_fd(), libc::F_GETLK, &mut probe) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(i64::from(probe.l_type) != i64::from(libc::F_UNLCK))
}
