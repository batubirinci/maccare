//! Read-only discovery of browser data (Safari, Chrome, Firefox) under the
//! user's home. The scan only inventories files; removal always goes through
//! the reviewed, separately confirmed Trash-move pipeline via synthetic
//! `FileCandidate` values that reuse the verified move machinery.
#![allow(dead_code)]

use std::os::fd::AsFd;
use std::sync::atomic::{AtomicBool, Ordering};
#[path = "browser_busy.rs"]
mod browser_busy;
use std::{
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use cap_std::fs::{Dir, MetadataExt};

use super::{FileCandidate, FileIdentity, open_verified_home, roots::RootKind};
use crate::model::CleanCategory;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BrowserKind {
    Safari,
    Chrome,
    Firefox,
    Arc,
    Brave,
    Edge,
    Vivaldi,
}

impl BrowserKind {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Safari => "Safari",
            Self::Chrome => "Google Chrome",
            Self::Firefox => "Mozilla Firefox",
            Self::Arc => "Arc",
            Self::Brave => "Brave",
            Self::Edge => "Microsoft Edge",
            Self::Vivaldi => "Vivaldi",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BrowserCategory {
    Cache,
    History,
    Cookies,
    Autofill,
}

impl BrowserCategory {
    pub const ALL: [Self; 4] = [Self::Cache, Self::History, Self::Cookies, Self::Autofill];
    pub const fn title(self) -> &'static str {
        match self {
            Self::Cache => "Önbellek",
            Self::History => "Geçmiş",
            Self::Cookies => "Çerezler",
            Self::Autofill => "Otomatik Doldurma",
        }
    }
    const fn clean_category(self) -> CleanCategory {
        match self {
            Self::Cache => CleanCategory::Caches,
            Self::History => CleanCategory::BrowserHistory,
            Self::Cookies => CleanCategory::BrowserCookies,
            Self::Autofill => CleanCategory::BrowserCookies,
        }
    }
}

#[derive(Clone, Debug)]
pub struct BrowserEntry {
    pub browser: BrowserKind,
    pub profile: String,
    pub category: BrowserCategory,
    /// Which fixed scan root this entry lives under.
    pub root: RootKind,
    pub root_device: u64,
    pub root_inode: u64,
    /// Path relative to the scan root.
    pub relative_path: PathBuf,
    pub size: u64,
    pub modified: SystemTime,
    pub device: u64,
    pub inode: u64,
    /// True when a conflicting advisory lock was observed, or file identity/access could not
    /// be checked. False is not proof that the browser process is closed.
    pub locked_hint: bool,
}

impl BrowserEntry {
    /// Build a synthetic candidate that carries this entry through the same
    /// verified revalidation and no-clobber Trash move used by Quick Clean.
    pub fn to_candidate(&self) -> FileCandidate {
        FileCandidate {
            relative_path: self.relative_path.clone(),
            root: self.root,
            root_device: self.root_device,
            root_inode: self.root_inode,
            identity: FileIdentity {
                size: self.size,
                modified: self.modified,
                device: self.device,
                inode: self.inode,
            },
            category: self.category.clean_category(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct BrowserScanResult {
    pub entries: Vec<BrowserEntry>,
    pub issues: Vec<String>,
    pub inspected: usize,
    /// İptal bayrağı görüldü: girdiler eksiktir, sonuç saklanmamalı.
    pub cancelled: bool,
}

/// Taramanın iptal bayrağı ve ilerleme bildirimi (gerçek sayaç: her 64 incelenen girdide ve sonda).
struct Ctl<'a> {
    cancelled: &'a AtomicBool,
    progress: &'a mut dyn FnMut(usize),
    stopped: bool,
}

impl Ctl<'_> {
    /// Bir girdi incelendi: sayaç bildirilir; iptal görüldüyse `true` döner (çağıran durur).
    fn tick(&mut self, inspected: usize) -> bool {
        if inspected.is_multiple_of(64) {
            (self.progress)(inspected);
        }
        if self.cancelled.load(Ordering::Relaxed) {
            self.stopped = true;
        }
        self.stopped
    }
}

/// Inventory browser data files. Purely read-only: nothing is opened for
/// writing, moved, or deleted.
pub fn scan(home: &Path, now: SystemTime) -> BrowserScanResult {
    scan_cancellable(home, now, &AtomicBool::new(false), |_| {})
}

/// `scan` with a cancel flag and a real progress counter (entries inspected). A cancelled scan
/// returns what it had with `cancelled` set; the caller must drop it.
pub fn scan_cancellable(
    home: &Path,
    _now: SystemTime,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
) -> BrowserScanResult {
    let mut result = BrowserScanResult::default();
    let opened = match open_verified_home(home) {
        Ok(dir) => dir,
        Err(error) => {
            result
                .issues
                .push(format!("Kullanıcı klasörü açılamadı: {error}"));
            return result;
        }
    };
    let mut ctl = Ctl {
        cancelled,
        progress: &mut progress,
        stopped: cancelled.load(Ordering::Relaxed),
    };
    if !ctl.stopped {
        scan_safari(&opened, &mut result, &mut ctl);
        for (kind, profiles_root, cache_root) in [
            (
                BrowserKind::Chrome,
                RootKind::ChromeProfiles,
                RootKind::ChromeCacheProfiles,
            ),
            (
                BrowserKind::Arc,
                RootKind::ArcProfiles,
                RootKind::ArcCacheProfiles,
            ),
            (
                BrowserKind::Brave,
                RootKind::BraveProfiles,
                RootKind::BraveCacheProfiles,
            ),
            (
                BrowserKind::Edge,
                RootKind::EdgeProfiles,
                RootKind::EdgeCacheProfiles,
            ),
            (
                BrowserKind::Vivaldi,
                RootKind::VivaldiProfiles,
                RootKind::VivaldiCacheProfiles,
            ),
        ] {
            if ctl.stopped {
                break;
            }
            scan_chromium(
                &opened,
                kind,
                profiles_root,
                cache_root,
                &mut result,
                &mut ctl,
            );
        }
        scan_firefox(&opened, &mut result, &mut ctl);
    }
    (ctl.progress)(result.inspected);
    result.cancelled = ctl.stopped || cancelled.load(Ordering::Relaxed);
    result
}

/// Re-check an entry right before the confirmed move: same file, unchanged.
pub fn revalidate(home: &Path, entry: &BrowserEntry) -> io::Result<()> {
    let root = open_verified_home(home)?;
    let (parent, name) = super::open_candidate_parent(&root, &entry.to_candidate())?;
    if browser_busy::unavailable(parent.as_fd(), &name, entry.device, entry.inode)? {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "Tarayıcı dosyası kullanımda; tarayıcıyı kapatıp yeniden tarayın.",
        ));
    }
    Ok(())
}

/// Cookie protection matching: exact or dot-suffix match, case-insensitive.
pub fn domain_is_protected(domain: &str, protected: &[String]) -> bool {
    let domain = domain.to_ascii_lowercase();
    protected.iter().any(|entry| {
        let entry = entry.trim().to_ascii_lowercase();
        !entry.is_empty() && (domain == entry || domain.ends_with(&format!(".{entry}")))
    })
}

struct RootCtx {
    kind: RootKind,
    device: u64,
    inode: u64,
}

/// `Ok(None)`: the root is absent (browser not installed) or not a plain same-device folder.
/// `Err`: it exists but cannot be read (macOS permission, I/O): the caller reports it so an
/// unreadable browser is not mistaken for "nothing to clean".
fn open_root_ctx(home: &Dir, kind: RootKind) -> io::Result<Option<RootCtx>> {
    let home_device = home.metadata(".")?.dev();
    let mut current = home.try_clone()?;
    for component in kind.components() {
        let before = match current.symlink_metadata(component) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        if before.file_type().is_symlink() || !before.is_dir() || before.dev() != home_device {
            return Ok(None);
        }
        let opened = current.open_dir(component)?;
        let after = opened.metadata(".")?;
        if before.dev() != after.dev() || before.ino() != after.ino() || after.dev() != home_device
        {
            return Ok(None);
        }
        current = opened;
    }
    let meta = current.metadata(".")?;
    Ok(Some(RootCtx {
        kind,
        device: meta.dev(),
        inode: meta.ino(),
    }))
}

/// `open_root_ctx` that records an unreadable root as a scan issue.
fn root_ctx(home: &Dir, kind: RootKind, result: &mut BrowserScanResult) -> Option<RootCtx> {
    match open_root_ctx(home, kind) {
        Ok(ctx) => ctx,
        Err(error) => {
            result
                .issues
                .push(format!("{} okunamadı: {error}", kind.label()));
            None
        }
    }
}

/// A profile folder that is listed but cannot be opened is reported by name; its files would
/// otherwise just be missing from the totals.
fn profile_opens(home: &Dir, ctx: &RootCtx, profile: &str, result: &mut BrowserScanResult) -> bool {
    match open_root_dir(home, ctx)
        .and_then(|root| verified_child(&root, profile.as_ref(), ctx.device))
    {
        Ok(_) => true,
        Err(error) => {
            result
                .issues
                .push(format!("{}/{profile} okunamadı: {error}", ctx.kind.label()));
            false
        }
    }
}

fn scan_safari(home: &Dir, result: &mut BrowserScanResult, ctl: &mut Ctl) {
    if let Some(ctx) = root_ctx(home, RootKind::SafariData, result) {
        for (leaf, category) in [
            ("History.db", BrowserCategory::History),
            ("Cookies.binarycookies", BrowserCategory::Cookies),
            ("Form Values", BrowserCategory::Autofill),
        ] {
            add_leaf(
                home,
                &ctx,
                BrowserKind::Safari,
                "Safari",
                category,
                Path::new(leaf),
                result,
                ctl,
            );
        }
    }
    if let Some(ctx) = root_ctx(home, RootKind::SafariCache, result) {
        walk_cache(
            home,
            &ctx,
            BrowserKind::Safari,
            "Safari",
            Path::new(""),
            result,
            ctl,
        );
    }
}

/// Chromium-family browsers on macOS (Chrome, Arc, Brave, Edge, Vivaldi): profiles live under
/// `<profiles_root>/<profile>`; the HTTP cache lives in `<cache_root>/<profile>/Cache`; since
/// Chromium 96 the cookie database is `<profile>/Network/Cookies` (legacy `<profile>/Cookies` kept).
fn scan_chromium(
    home: &Dir,
    kind: BrowserKind,
    profiles_root: RootKind,
    cache_root: RootKind,
    result: &mut BrowserScanResult,
    ctl: &mut Ctl,
) {
    if let Some(ctx) = root_ctx(home, cache_root, result) {
        for profile in profile_dirs(home, &ctx, is_chrome_profile) {
            if !profile_opens(home, &ctx, &profile, result) {
                continue;
            }
            for cache_dir in ["Cache", "Code Cache"] {
                walk_cache(
                    home,
                    &ctx,
                    kind,
                    &profile,
                    &Path::new(&profile).join(cache_dir),
                    result,
                    ctl,
                );
            }
        }
    }
    let Some(ctx) = root_ctx(home, profiles_root, result) else {
        return;
    };
    for profile in profile_dirs(home, &ctx, is_chrome_profile) {
        if !profile_opens(home, &ctx, &profile, result) {
            continue;
        }
        for (leaf, category) in [
            ("History", BrowserCategory::History),
            ("Cookies", BrowserCategory::Cookies),
            ("Network/Cookies", BrowserCategory::Cookies),
            ("Login Data", BrowserCategory::Autofill),
            ("Web Data", BrowserCategory::Autofill),
        ] {
            add_leaf(
                home,
                &ctx,
                kind,
                &profile,
                category,
                &Path::new(&profile).join(leaf),
                result,
                ctl,
            );
        }
        for cache_dir in ["Cache/Cache_Data", "Code Cache"] {
            walk_cache(
                home,
                &ctx,
                kind,
                &profile,
                &Path::new(&profile).join(cache_dir),
                result,
                ctl,
            );
        }
    }
}

fn scan_firefox(home: &Dir, result: &mut BrowserScanResult, ctl: &mut Ctl) {
    if let Some(ctx) = root_ctx(home, RootKind::FirefoxProfiles, result) {
        for profile in profile_dirs(home, &ctx, |_| true) {
            if !profile_opens(home, &ctx, &profile, result) {
                continue;
            }
            for (leaf, category) in [
                ("places.sqlite", BrowserCategory::History),
                ("cookies.sqlite", BrowserCategory::Cookies),
                ("logins.json", BrowserCategory::Autofill),
                ("key4.db", BrowserCategory::Autofill),
            ] {
                add_leaf(
                    home,
                    &ctx,
                    BrowserKind::Firefox,
                    &profile,
                    category,
                    &Path::new(&profile).join(leaf),
                    result,
                    ctl,
                );
            }
        }
    }
    if let Some(ctx) = root_ctx(home, RootKind::FirefoxCacheProfiles, result) {
        for profile in profile_dirs(home, &ctx, |_| true) {
            if !profile_opens(home, &ctx, &profile, result) {
                continue;
            }
            walk_cache(
                home,
                &ctx,
                BrowserKind::Firefox,
                &profile,
                &Path::new(&profile).join("cache2"),
                result,
                ctl,
            );
        }
    }
}

fn is_chrome_profile(name: &str) -> bool {
    name == "Default" || name.starts_with("Profile ")
}

/// List profile directories directly inside a root, rejecting hidden and
/// symlinked entries and anything on a different device.
fn profile_dirs(home: &Dir, ctx: &RootCtx, accept: impl Fn(&str) -> bool) -> Vec<String> {
    let mut names = Vec::new();
    let Ok(root_dir) = open_root_dir(home, ctx) else {
        return names;
    };
    let Ok(entries) = root_dir.read_dir(".") else {
        return names;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        if !accept(name) || name.starts_with('.') {
            continue;
        }
        if let Ok(metadata) = root_dir.symlink_metadata(name)
            && metadata.is_dir()
            && !metadata.file_type().is_symlink()
            && metadata.dev() == ctx.device
        {
            names.push(name.to_string());
        }
    }
    names.sort();
    names
}

fn open_root_dir(home: &Dir, ctx: &RootCtx) -> io::Result<Dir> {
    let root = super::open_root(home, ctx.kind)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "Tarayıcı kökü yok"))?;
    let metadata = root.metadata(".")?;
    if metadata.dev() != ctx.device || metadata.ino() != ctx.inode {
        return Err(io::Error::other("Tarayıcı kökü değişti"));
    }
    Ok(root)
}

fn verified_child(parent: &Dir, name: &std::ffi::OsStr, device: u64) -> io::Result<Dir> {
    let before = parent.symlink_metadata(name)?;
    if before.file_type().is_symlink() || !before.is_dir() || before.dev() != device {
        return Err(io::Error::other("Tarayıcı klasörü geçersiz"));
    }
    let child = parent.open_dir(name)?;
    let after = child.metadata(".")?;
    if after.dev() != device || after.ino() != before.ino() {
        return Err(io::Error::other("Tarayıcı klasörü değişti"));
    }
    Ok(child)
}

// Tarama bağlamı (`ctl`) ve sonuç ayrı durur: ikisi de her çağrıda değişir.
#[allow(clippy::too_many_arguments)]
fn add_leaf(
    home: &Dir,
    ctx: &RootCtx,
    browser: BrowserKind,
    profile: &str,
    category: BrowserCategory,
    relative: &Path,
    result: &mut BrowserScanResult,
    ctl: &mut Ctl,
) {
    let Some((directory, name)) = open_parent(home, ctx, relative) else {
        return;
    };
    result.inspected += 1;
    if ctl.tick(result.inspected) {
        return;
    }
    let Ok(metadata) = directory.symlink_metadata(name.as_os_str()) else {
        return;
    };
    if metadata.file_type().is_symlink() || !metadata.is_file() || metadata.dev() != ctx.device {
        return;
    }
    let locked_hint = browser_busy::unavailable(
        directory.as_fd(),
        name.as_os_str(),
        metadata.dev(),
        metadata.ino(),
    )
    .unwrap_or(true);
    result.entries.push(BrowserEntry {
        browser,
        profile: profile.to_string(),
        category,
        root: ctx.kind,
        root_device: ctx.device,
        root_inode: ctx.inode,
        relative_path: relative.to_path_buf(),
        size: metadata.len(),
        modified: modified_of(&metadata),
        device: metadata.dev(),
        inode: metadata.ino(),
        locked_hint,
    });
}

fn walk_cache(
    home: &Dir,
    ctx: &RootCtx,
    browser: BrowserKind,
    profile: &str,
    relative_root: &Path,
    result: &mut BrowserScanResult,
    ctl: &mut Ctl,
) {
    if ctl.stopped {
        return;
    }
    let Some(start) = open_rel_from_root(home, ctx, relative_root) else {
        return;
    };
    let Ok(root_meta) = start.metadata(".") else {
        return;
    };
    let mut pending = vec![(start, relative_root.to_path_buf())];
    while let Some((directory, relative_dir)) = pending.pop() {
        let Ok(entries) = directory.read_dir(".") else {
            continue;
        };
        for entry in entries.flatten() {
            result.inspected += 1;
            if ctl.tick(result.inspected) {
                return;
            }
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let Ok(metadata) = directory.symlink_metadata(name) else {
                continue;
            };
            if metadata.file_type().is_symlink() || metadata.dev() != root_meta.dev() {
                continue;
            }
            let relative = relative_dir.join(name);
            if metadata.is_dir() {
                if let Ok(child) = verified_child(&directory, name.as_ref(), ctx.device) {
                    pending.push((child, relative));
                }
                continue;
            }
            if !metadata.is_file() {
                continue;
            }
            let locked_hint = browser_busy::unavailable(
                directory.as_fd(),
                name.as_ref(),
                metadata.dev(),
                metadata.ino(),
            )
            .unwrap_or(true);
            result.entries.push(BrowserEntry {
                browser,
                profile: profile.to_string(),
                category: BrowserCategory::Cache,
                root: ctx.kind,
                root_device: ctx.device,
                root_inode: ctx.inode,
                relative_path: relative,
                size: metadata.len(),
                modified: modified_of(&metadata),
                device: metadata.dev(),
                inode: metadata.ino(),
                locked_hint,
            });
        }
    }
}

fn open_parent(home: &Dir, ctx: &RootCtx, relative: &Path) -> Option<(Dir, PathBuf)> {
    let parent = open_rel_from_root(home, ctx, relative.parent()?)?;
    Some((parent, PathBuf::from(relative.file_name()?)))
}

fn open_rel_from_root(home: &Dir, ctx: &RootCtx, relative: &Path) -> Option<Dir> {
    let mut current = open_root_dir(home, ctx).ok()?;
    for component in relative.components() {
        let std::path::Component::Normal(name) = component else {
            return None;
        };
        current = verified_child(&current, name, ctx.device).ok()?;
    }
    Some(current)
}

fn modified_of(metadata: &cap_std::fs::Metadata) -> SystemTime {
    let modified: SystemTime = match metadata.modified() {
        Ok(value) => value.into_std(),
        Err(_) => return SystemTime::UNIX_EPOCH,
    };
    modified
}
