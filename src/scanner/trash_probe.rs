use std::{io, path::Path};

use cap_std::fs::{Dir, MetadataExt};

pub const TRASH_ACCESS_GUIDANCE: &str = "MacCare Çöp Sepeti'ne erişemiyor. Sistem Ayarları → Gizlilik ve Güvenlik → Tam Disk Erişimi'nden MacCare'i açın ve yeniden deneyin.";

pub const TRASH_WRITE_DENIED: &str = "Çöp Sepeti'ne yazılamıyor (~/.Trash izinleri). Finder'da Çöp Sepeti'nin sahibinin siz olduğunu kontrol edin.";

pub const TRASH_MISSING: &str = "Çöp Sepeti klasörü (~/.Trash) bulunamadı. Finder'ı açıp Çöp Sepeti'ne bir öğe taşıyın ya da Mac'i yeniden başlatıp deneyin.";

pub const TRASH_NOT_VERIFIED: &str =
    "Çöp Sepeti doğrulanmış bir klasör değil ya da başka bir diskte";

/// `.Trash` aygıtı ev klasörüyle aynı olmalı; değilse okuma ve silme reddedilir.
pub fn require_same_device(trash_device: u64, home_device: u64) -> io::Result<()> {
    if trash_device == home_device {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            TRASH_NOT_VERIFIED,
        ))
    }
}

/// Check `~/.Trash` for a move WITHOUT opening it: macOS TCC blocks reading
/// the Trash without Full Disk Access but allows renaming into it. `lstat`
/// plus `faccessat(W_OK|X_OK)` never read the directory's contents.
pub fn check_trash(home: &Dir) -> io::Result<cap_std::fs::Metadata> {
    let meta = home
        .symlink_metadata(".Trash")
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => io::Error::new(io::ErrorKind::NotFound, TRASH_MISSING),
            _ => error,
        })?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            TRASH_NOT_VERIFIED,
        ));
    }
    let name = c".Trash";
    // SAFETY: `home` is a live directory descriptor and `name` is NUL-terminated.
    let result = unsafe {
        libc::faccessat(
            std::os::fd::AsRawFd::as_raw_fd(home),
            name.as_ptr(),
            libc::W_OK | libc::X_OK,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if result != 0 {
        let error = io::Error::last_os_error();
        return Err(match error.kind() {
            io::ErrorKind::PermissionDenied => {
                io::Error::new(io::ErrorKind::PermissionDenied, TRASH_WRITE_DENIED)
            }
            _ => error,
        });
    }
    Ok(meta)
}

/// Open `~/.Trash` for READING (size probe only). A permission denial (macOS
/// TCC without Full Disk Access) becomes one actionable Turkish message.
pub fn open_trash(home: &Dir) -> io::Result<(Dir, cap_std::fs::Metadata)> {
    let before = home.symlink_metadata(".Trash")?;
    if before.file_type().is_symlink() || !before.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            TRASH_NOT_VERIFIED,
        ));
    }
    // `~/.Trash` üzerine başka bir birim bağlanmışsa içeriği Çöp sayılmaz.
    require_same_device(before.dev(), home.metadata(".")?.dev())?;
    let trash = home.open_dir(".Trash").map_err(|error| {
        if error.kind() == io::ErrorKind::PermissionDenied
            || error.raw_os_error() == Some(libc::EPERM)
        {
            io::Error::new(io::ErrorKind::PermissionDenied, TRASH_ACCESS_GUIDANCE)
        } else {
            error
        }
    })?;
    let opened = trash.metadata(".")?;
    if opened.dev() != before.dev() || opened.ino() != before.ino() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Trash changed while opening",
        ));
    }
    Ok((trash, before))
}

/// Sum the size of regular files under `~/.Trash` without following symlinks
/// or crossing devices. Read-only: this probe never deletes or moves anything.
pub fn trash_bytes(home: &Path) -> io::Result<u64> {
    let home_dir = super::open_verified_home(home)?;
    let (trash, _) = open_trash(&home_dir).map_err(|error| match error.kind() {
        io::ErrorKind::NotFound => io::Error::new(io::ErrorKind::NotFound, ".Trash yok"),
        _ => error,
    })?;
    let device = trash.metadata(".")?.dev();
    sum_dir(&trash, device)
}

fn sum_dir(directory: &Dir, device: u64) -> io::Result<u64> {
    let mut total = 0;
    for entry in directory.read_dir(".")? {
        let entry = entry?;
        let name = entry.file_name();
        let metadata = directory.symlink_metadata(&name)?;
        if metadata.file_type().is_symlink() || metadata.dev() != device {
            continue;
        }
        if metadata.is_dir() {
            total += sum_dir(&directory.open_dir(&name)?, device)?;
        } else if metadata.is_file() {
            total += metadata.len();
        }
    }
    Ok(total)
}
