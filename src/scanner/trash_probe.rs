use std::{io, path::Path};

use cap_std::{
    ambient_authority,
    fs::{Dir, MetadataExt},
};

/// Sum the size of regular files under `~/.Trash` without following symlinks
/// or crossing devices. Read-only: this probe never deletes or moves anything.
pub fn trash_bytes(home: &Path) -> io::Result<u64> {
    let mut directory = Dir::open_ambient_dir("/", ambient_authority())?;
    for component in home.components() {
        match component {
            std::path::Component::RootDir | std::path::Component::CurDir => continue,
            std::path::Component::Normal(name) => directory = directory.open_dir(name)?,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "invalid home path",
                ));
            }
        }
    }
    let trash = directory
        .open_dir(".Trash")
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => io::Error::new(io::ErrorKind::NotFound, ".Trash yok"),
            other_kind => io::Error::new(other_kind, ".Trash açılamadı"),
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
