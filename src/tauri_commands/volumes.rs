//! Read-only Disk Map metadata. No cleanup command consumes these estimates.
use crate::scanner::selected::SelectedRoot;
use serde::{Deserialize, Serialize};

#[cfg(target_os = "macos")]
#[path = "../scanner/apfs_space.rs"]
mod accounting;
#[cfg(target_os = "macos")]
#[path = "../scanner/bounded_child.rs"]
mod bounded_child;

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VolumeIdentity {
    device: String,
    inode: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeChoice {
    name: String,
    path: String,
    identity: VolumeIdentity,
    trash_supported: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceReport {
    total: u64,
    used: u64,
    scanned: u64,
    unaccounted: u64,
    /// Swap files on the startup disk. They sit on their own volume in the same container, so a scan
    /// never meets them and they are part of `unaccounted`. None on any other disk.
    swap: Option<u64>,
    purgeable_estimate: Option<u64>,
    apfs: bool,
    /// None = not available; Some([]) = a successful empty listing.
    snapshots: Option<Vec<String>>,
}

pub(crate) fn verify_choice(root: &SelectedRoot, expected: &VolumeIdentity) -> bool {
    #[cfg(target_os = "macos")]
    {
        native::identity(root) == *expected && native::is_mounted_volume(root)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (root, expected);
        false
    }
}

#[tauri::command(async)]
pub fn list_disk_volumes() -> Result<Vec<VolumeChoice>, String> {
    #[cfg(target_os = "macos")]
    {
        native::list().map_err(|_| "Bağlı birimler okunamadı.".to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        Err("Birim listesi yalnız macOS üzerinde kullanılabilir.".into())
    }
}

#[tauri::command(async)]
pub fn get_disk_volume_space(scan_id: u64) -> Result<SpaceReport, String> {
    // Never receive a free-form filesystem path, claimed size, or command from the browser.
    let (root, scanned) =
        super::disk_map::space_source(scan_id).map_err(|e| super::describe_error(&e))?;
    #[cfg(target_os = "macos")]
    {
        native::report(&root, scanned)
            .map_err(|_| "Birim bilgisi okunamadı; disk değişmiş veya çıkarılmış olabilir.".into())
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (root, scanned);
        Err("Birim ölçümleri yalnız macOS üzerinde kullanılabilir.".into())
    }
}

#[cfg(target_os = "macos")]
mod native {
    use super::*;
    use crate::scanner::{open_verified_home, trash_probe};
    use cap_std::fs::MetadataExt;
    use core_foundation_sys::{
        base::{CFGetTypeID, CFRelease, CFTypeRef},
        error::CFErrorRef,
        number::{CFNumberGetTypeID, CFNumberGetValue, kCFNumberSInt64Type},
        string::CFStringRef,
        url::{CFURLCreateFromFileSystemRepresentation, CFURLRef},
    };
    use std::{
        ffi::OsString,
        io,
        mem::MaybeUninit,
        os::{
            fd::AsRawFd,
            unix::ffi::{OsStrExt, OsStringExt},
        },
        path::{Path, PathBuf},
        process::{Command, Stdio},
        time::Duration,
    };

    #[link(name = "Foundation", kind = "framework")]
    unsafe extern "C" {
        static NSURLVolumeAvailableCapacityForImportantUsageKey: CFStringRef;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFURLCopyResourcePropertyForKey(
            url: CFURLRef,
            key: CFStringRef,
            value: *mut CFTypeRef,
            error: *mut CFErrorRef,
        ) -> u8;
    }
    fn important_capacity(path: &Path) -> Option<u64> {
        let bytes = path.as_os_str().as_bytes();
        let len = isize::try_from(bytes.len()).ok()?;
        // SAFETY: borrowed path bytes are valid for this call; both Create/Copy
        // results have +1 ownership. Check runtime type before reading the number.
        unsafe {
            let url =
                CFURLCreateFromFileSystemRepresentation(std::ptr::null(), bytes.as_ptr(), len, 1);
            if url.is_null() {
                return None;
            }
            let mut value = std::ptr::null();
            let ok = CFURLCopyResourcePropertyForKey(
                url,
                NSURLVolumeAvailableCapacityForImportantUsageKey,
                &mut value,
                std::ptr::null_mut(),
            );
            CFRelease(url.cast());
            if value.is_null() {
                return None;
            }
            let mut n = 0_i64;
            let good = ok != 0
                && CFGetTypeID(value) == CFNumberGetTypeID()
                && CFNumberGetValue(
                    value.cast(),
                    kCFNumberSInt64Type,
                    (&mut n as *mut i64).cast(),
                );
            CFRelease(value);
            good.then(|| u64::try_from(n).ok()).flatten()
        }
    }
    fn cbytes(input: &[std::ffi::c_char]) -> Vec<u8> {
        input
            .iter()
            .take_while(|&&v| v != 0)
            .map(|&v| v as u8)
            .collect()
    }
    fn fs(root: &SelectedRoot) -> io::Result<(PathBuf, bool, bool)> {
        let mut out = MaybeUninit::<libc::statfs>::uninit();
        // SAFETY: fd belongs to a retained Dir and out points at writable statfs.
        let stat = unsafe {
            if libc::fstatfs(root.dir.as_raw_fd(), out.as_mut_ptr()) != 0 {
                return Err(io::Error::last_os_error());
            }
            out.assume_init()
        };
        Ok((
            PathBuf::from(OsString::from_vec(cbytes(&stat.f_mntonname))),
            cbytes(&stat.f_fstypename) == b"apfs",
            stat.f_flags & libc::MNT_LOCAL as u32 != 0,
        ))
    }
    pub(super) fn is_mounted_volume(root: &SelectedRoot) -> bool {
        trash_probe::is_safe_external_mount_point(&root.path)
            && fs(root).is_ok_and(|(mount, _, local)| local && mount == root.path)
    }
    pub(super) fn identity(root: &SelectedRoot) -> VolumeIdentity {
        VolumeIdentity {
            device: root.device.to_string(),
            inode: root.inode.to_string(),
        }
    }
    /// Use the kernel's cached mount table before opening paths; listing volumes
    /// must not wander into ordinary directories or metadata on offline network shares.
    fn local_external_mounts() -> io::Result<Vec<PathBuf>> {
        const MAX: usize = 4096;
        for _ in 0..3 {
            // SAFETY: Darwin returns the count for a null buffer and length zero.
            let n = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
            if n < 0 {
                return Err(io::Error::last_os_error());
            }
            let cap = (n as usize).saturating_add(8);
            if cap > MAX {
                return Err(io::Error::other("Çok fazla birim"));
            }
            let mut entries = Vec::<MaybeUninit<libc::statfs>>::with_capacity(cap);
            entries.resize_with(cap, MaybeUninit::uninit);
            let len = i32::try_from(cap * std::mem::size_of::<libc::statfs>())
                .map_err(io::Error::other)?;
            // SAFETY: writable allocation contains cap suitably aligned statfs slots;
            // only the first returned count are initialized and subsequently inspected.
            let filled =
                unsafe { libc::getfsstat(entries.as_mut_ptr().cast(), len, libc::MNT_NOWAIT) };
            if filled < 0 {
                return Err(io::Error::last_os_error());
            }
            if filled as usize >= cap {
                continue;
            }
            let mut result = Vec::new();
            for slot in &entries[..filled as usize] {
                // SAFETY: getfsstat initialized this returned slot.
                let st = unsafe { slot.assume_init_ref() };
                if st.f_flags & libc::MNT_LOCAL as u32 == 0 {
                    continue;
                }
                let path = PathBuf::from(OsString::from_vec(cbytes(&st.f_mntonname)));
                if trash_probe::is_safe_external_mount_point(&path) {
                    result.push(path);
                }
            }
            result.sort();
            result.dedup();
            return Ok(result);
        }
        Err(io::Error::other("Birim listesi değişiyor"))
    }
    pub(super) fn list() -> io::Result<Vec<VolumeChoice>> {
        let home = super::super::get_verified_home()
            .ok()
            .and_then(|p| open_verified_home(&p).ok());
        let mut rows = Vec::new();
        for path in local_external_mounts()? {
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name.chars().any(char::is_control) {
                continue;
            }
            let Ok(root) = SelectedRoot::open(&path) else {
                continue;
            };
            if !is_mounted_volume(&root) {
                continue;
            }
            rows.push(VolumeChoice {
                name: name.to_owned(),
                path: root.path.display().to_string(),
                identity: identity(&root),
                trash_supported: home
                    .as_ref()
                    .is_some_and(|h| trash_probe::resolve_trash_for_root(h, &root).is_ok()),
            });
        }
        Ok(rows)
    }
    fn verified_mount(root: &SelectedRoot, path: &Path) -> bool {
        (accounting::on_startup_disk(path) || trash_probe::is_safe_external_mount_point(path))
            && open_verified_home(path)
                .and_then(|d| d.metadata("."))
                .is_ok_and(|m| m.dev() == root.device)
    }
    fn snapshots(mount: &Path) -> Option<Vec<String>> {
        let child = Command::new("/usr/bin/tmutil")
            .arg("listlocalsnapshots")
            .arg(mount)
            .env_clear()
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let text = bounded_child::capture(child, 128 * 1024, Duration::from_secs(3))?;
        accounting::snapshot_dates(&text)
    }
    pub(super) fn report(root: &SelectedRoot, scanned: u64) -> io::Result<SpaceReport> {
        root.revalidate_identity()?;
        let (mount, apfs, local) = fs(root)?;
        if !local {
            return Err(io::Error::other("Ağ birimi alan ölçümü kapsam dışında"));
        }
        let mut out = MaybeUninit::<libc::statvfs>::uninit();
        // SAFETY: retained selected fd; read the structure only after successful syscall.
        let v = unsafe {
            if libc::fstatvfs(root.dir.as_raw_fd(), out.as_mut_ptr()) != 0 {
                return Err(io::Error::last_os_error());
            }
            out.assume_init()
        };
        let extra = apfs && verified_mount(root, &mount);
        let important = extra.then(|| important_capacity(&mount)).flatten();
        let dates = extra.then(|| snapshots(&mount)).flatten();
        // Do not report supplementary path-based observations from a replaced mount.
        if extra && !verified_mount(root, &mount) {
            return Err(io::Error::other("Birim değişti"));
        }
        let c = accounting::Capacity::from_blocks(
            u64::from(v.f_blocks),
            u64::from(v.f_bfree),
            u64::from(v.f_bavail),
            v.f_frsize,
            important,
            scanned,
        )
        .ok_or_else(|| io::Error::other("Birim alanı ölçülemedi"))?;
        Ok(SpaceReport {
            apfs,
            total: c.total,
            used: c.used,
            scanned: c.scanned,
            unaccounted: c.unaccounted,
            swap: accounting::on_startup_disk(&mount).then(super::super::quick::swap_disk_bytes),
            purgeable_estimate: c.purgeable_estimate,
            snapshots: dates,
        })
    }
}
