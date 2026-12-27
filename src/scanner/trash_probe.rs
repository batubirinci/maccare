use std::{
    ffi::CString,
    io,
    os::{fd::AsRawFd, unix::ffi::OsStrExt},
    path::{Component, Path, PathBuf},
};

use cap_std::fs::{Dir, MetadataExt};

use super::selected::SelectedRoot;

pub const TRASH_ACCESS_GUIDANCE: &str = "MacCare Çöp Sepeti'ne erişemiyor. Sistem Ayarları → Gizlilik ve Güvenlik → Tam Disk Erişimi'nden MacCare'i açın ve yeniden deneyin.";

pub const TRASH_WRITE_DENIED: &str = "Çöp Sepeti'ne yazılamıyor (~/.Trash izinleri). Finder'da Çöp Sepeti'nin sahibinin siz olduğunu kontrol edin.";

pub const TRASH_MISSING: &str = "Çöp Sepeti klasörü (~/.Trash) bulunamadı. Finder'ı açıp Çöp Sepeti'ne bir öğe taşıyın ya da Mac'i yeniden başlatıp deneyin.";

pub const TRASH_NOT_VERIFIED: &str =
    "Çöp Sepeti doğrulanmış bir klasör değil ya da başka bir diskte";

pub const EXTERNAL_ANALYSIS_ONLY: &str = "selected folder is on another device; analysis only";

/// Doğrulanmış Çöp Sepeti hedefi: ev klasöründeki `~/.Trash` ya da harici birimin
/// kendi `/Volumes/<ad>/.Trashes/<uid>` klasörü. Hedef aygıt her zaman kaynakla aynıdır.
#[allow(dead_code)]
pub struct VerifiedTrash {
    /// Göreli `rename_exclusive` taban dizini (`home` veya doğrulanmış birim kökü).
    pub base: Dir,
    /// `base` altında Çöp klasörünün göreli yolu (`.Trash` veya `.Trashes/<uid>`).
    pub rel_dir: PathBuf,
    /// Doğrulanmış `(dev, ino)` kimliği (`.Trash` veya `.Trashes/<uid>`).
    pub identity: (u64, u64),
    /// Harici birimse `.Trashes` üst klasörünün `(dev, ino)` kimliği.
    pub parent_identity: Option<(u64, u64)>,
}

/// Yalnız `/Volumes/<tek-ad>` biçimindeki harici birim bağlama noktalarını kabul eder.
#[allow(dead_code)]
pub fn is_safe_external_mount_point(path: &Path) -> bool {
    let mut parts = path.components();
    matches!(parts.next(), Some(Component::RootDir))
        && matches!(parts.next(), Some(Component::Normal(v)) if v == "Volumes")
        && matches!(
            parts.next(),
            Some(Component::Normal(name))
                if !name.is_empty()
                    && name != "."
                    && name != ".."
                    && !name.as_bytes().contains(&0)
        )
        && parts.next().is_none()
}

/// `~/.Trash` için doğrulanmış `VerifiedTrash` üretir; aygıt `expected_device` ile aynı olmalıdır.
#[allow(dead_code)]
pub fn verify_home_trash(home: &Dir, expected_device: u64) -> io::Result<VerifiedTrash> {
    let meta = check_trash(home)?;
    if meta.dev() != expected_device {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            TRASH_NOT_VERIFIED,
        ));
    }
    Ok(VerifiedTrash {
        base: home.try_clone()?,
        rel_dir: PathBuf::from(".Trash"),
        identity: (meta.dev(), meta.ino()),
        parent_identity: None,
    })
}

/// Bir birim kökü altındaki `.Trashes/<uid>` klasörünü listelemeden (`fstatat` + `faccessat`)
/// doğrular: gerçek klasör (symlink değil), aynı aygıt, sahibi `uid`, yazılabilir.
#[allow(dead_code)]
pub fn verify_volume_trash_at(
    volume_root: &Dir,
    uid: u32,
    expected_device: u64,
) -> io::Result<VerifiedTrash> {
    let root_meta = volume_root.metadata(".")?;
    if root_meta.dev() != expected_device {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            TRASH_NOT_VERIFIED,
        ));
    }
    let trashes_meta = volume_root
        .symlink_metadata(".Trashes")
        .map_err(|_| io::Error::new(io::ErrorKind::Unsupported, EXTERNAL_ANALYSIS_ONLY))?;
    if trashes_meta.file_type().is_symlink()
        || !trashes_meta.is_dir()
        || trashes_meta.dev() != expected_device
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            TRASH_NOT_VERIFIED,
        ));
    }
    let rel = format!(".Trashes/{uid}");
    let c_rel = CString::new(rel.as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"))?;
    let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: `volume_root` canlı dizin tanıtıcısı, `c_rel` NUL sonlandırmalı, `stat` yazılabilir.
    let rc = unsafe {
        libc::fstatat(
            volume_root.as_raw_fd(),
            c_rel.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if rc != 0 {
        let err = io::Error::last_os_error();
        return Err(match err.kind() {
            io::ErrorKind::NotFound => {
                io::Error::new(io::ErrorKind::Unsupported, EXTERNAL_ANALYSIS_ONLY)
            }
            _ => err,
        });
    }
    // SAFETY: `fstatat` başarılı oldu ve `stat` alanlarını doldurdu.
    let stat = unsafe { stat.assume_init() };
    let is_dir = (stat.st_mode & libc::S_IFMT) == libc::S_IFDIR;
    #[allow(clippy::unnecessary_cast)]
    let uid_dev = stat.st_dev as u64;
    #[allow(clippy::unnecessary_cast)]
    let uid_ino = stat.st_ino as u64;
    if !is_dir || uid_dev != expected_device || stat.st_uid != uid {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            TRASH_NOT_VERIFIED,
        ));
    }
    // SAFETY: `volume_root` canlı dizin tanıtıcısı ve `c_rel` NUL sonlandırmalıdır.
    let access = unsafe {
        libc::faccessat(
            volume_root.as_raw_fd(),
            c_rel.as_ptr(),
            libc::W_OK | libc::X_OK,
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if access != 0 {
        let err = io::Error::last_os_error();
        return Err(match err.kind() {
            io::ErrorKind::PermissionDenied => {
                io::Error::new(io::ErrorKind::PermissionDenied, TRASH_WRITE_DENIED)
            }
            _ => err,
        });
    }
    Ok(VerifiedTrash {
        base: volume_root.try_clone()?,
        rel_dir: PathBuf::from(rel),
        identity: (uid_dev, uid_ino),
        parent_identity: Some((trashes_meta.dev(), trashes_meta.ino())),
    })
}

#[cfg(target_os = "macos")]
fn resolve_external_volume_root(root: &SelectedRoot) -> io::Result<Dir> {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let mut statfs = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: `root.dir` canlı dizin tanıtıcısı ve `statfs` geçerli çıktı işaretçisidir.
    if unsafe { libc::fstatfs(root.dir.as_raw_fd(), statfs.as_mut_ptr()) } != 0 {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            EXTERNAL_ANALYSIS_ONLY,
        ));
    }
    // SAFETY: `fstatfs` başarılı oldu.
    let statfs = unsafe { statfs.assume_init() };
    let bytes: Vec<u8> = statfs
        .f_mntonname
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    let mount_path = PathBuf::from(OsString::from_vec(bytes));
    if !is_safe_external_mount_point(&mount_path) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            EXTERNAL_ANALYSIS_ONLY,
        ));
    }
    let vol_dir = super::open_verified_home(&mount_path)
        .map_err(|_| io::Error::new(io::ErrorKind::Unsupported, EXTERNAL_ANALYSIS_ONLY))?;
    if vol_dir.metadata(".")?.dev() != root.device {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            EXTERNAL_ANALYSIS_ONLY,
        ));
    }
    Ok(vol_dir)
}

#[cfg(not(target_os = "macos"))]
fn resolve_external_volume_root(_root: &SelectedRoot) -> io::Result<Dir> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        EXTERNAL_ANALYSIS_ONLY,
    ))
}

/// Seçili kök için doğrulanmış Çöp Sepeti hedefini çözer:
/// - Ev diskiyle aynı aygıttaysa `~/.Trash`
/// - Harici birimdeyse çekirdekçe doğrulanmış `/Volumes/<ad>/.Trashes/<uid>`
/// - Doğrulanamazsa kapalı kalır (`Unsupported`: yalnız analiz).
#[allow(dead_code)]
pub fn resolve_trash_for_root(home: &Dir, root: &SelectedRoot) -> io::Result<VerifiedTrash> {
    let home_device = home.metadata(".")?.dev();
    if root.device == home_device {
        return verify_home_trash(home, root.device);
    }
    let volume_root = resolve_external_volume_root(root)?;
    // SAFETY: `geteuid` her zaman geçerli etkin kullanıcı kimliğini döndürür.
    let uid = unsafe { libc::geteuid() };
    verify_volume_trash_at(&volume_root, uid, root.device)
        .map_err(|_| io::Error::new(io::ErrorKind::Unsupported, EXTERNAL_ANALYSIS_ONLY))
}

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
    let mut linked = std::collections::HashMap::new();
    let mut total = sum_dir(&trash, device, &mut linked)?;
    // Sabit bağlantılı veri, yalnız TÜM bağlantıları Çöp'teyse boşaltınca geri gelir ve bir kez sayılır.
    total += linked
        .values()
        .filter(|(links, seen, _)| seen >= links)
        .map(|(_, _, bytes)| *bytes)
        .sum::<u64>();
    Ok(total)
}

/// `(dev, ino)` → (links on disk, links seen in the Trash, bytes the data holds).
type LinkedFiles = std::collections::HashMap<(u64, u64), (u64, u64, u64)>;

fn sum_dir(directory: &Dir, device: u64, linked: &mut LinkedFiles) -> io::Result<u64> {
    let mut total = 0;
    for entry in directory.read_dir(".")? {
        let entry = entry?;
        let name = entry.file_name();
        let metadata = directory.symlink_metadata(&name)?;
        if metadata.file_type().is_symlink() || metadata.dev() != device {
            continue;
        }
        if metadata.is_dir() {
            total += sum_dir(&directory.open_dir(&name)?, device, linked)?;
        } else if metadata.is_file() {
            let held = super::held_bytes(&metadata);
            if metadata.nlink() > 1 {
                let seen = linked.entry((metadata.dev(), metadata.ino())).or_insert((
                    metadata.nlink(),
                    0,
                    held,
                ));
                seen.1 += 1;
            } else {
                total += held;
            }
        }
    }
    Ok(total)
}
