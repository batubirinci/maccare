use std::{io, path::Path};

use cap_std::fs::{Dir, MetadataExt};

pub const TRASH_ACCESS_GUIDANCE: &str = "MacCare Çöp Sepeti'ne erişemiyor. Sistem Ayarları → Gizlilik ve Güvenlik → Tam Disk Erişimi'nden MacCare'i açın ve yeniden deneyin.";

/// Open `~/.Trash` as a verified real directory. A permission denial (macOS
/// TCC without Full Disk Access) becomes one actionable Turkish message.
pub fn open_trash(home: &Dir) -> io::Result<(Dir, cap_std::fs::Metadata)> {
    let before = home.symlink_metadata(".Trash")?;
    if before.file_type().is_symlink() || !before.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Trash is not a verified same-volume directory",
        ));
    }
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
