use std::{
    ffi::CString,
    io,
    os::{fd::AsRawFd, unix::ffi::OsStrExt},
    path::Path,
    sync::atomic::{AtomicBool, AtomicU64, Ordering},
    time::SystemTime,
};

use crate::{
    model::{DisposalMode, ReviewState},
    scanner::{
        self, FileCandidate, FileIdentity,
        apps::{self, AppBundle},
        selected::{SelectedFile, SelectedRoot},
        trash_probe::VerifiedTrash,
    },
};
use cap_std::fs::{Dir, MetadataExt};

pub trait TrashBackend {
    fn move_to_trash(&mut self, home: &Dir, candidate: &FileCandidate) -> io::Result<()>;
}

#[derive(Default)]
pub struct SystemTrash {
    next_name: AtomicU64,
    mode: DisposalMode,
    /// Harici birimde doğrulanmış birim-başına Çöp Sepeti (`/Volumes/<ad>/.Trashes/<uid>`)
    /// ya da testlerde geçici birim kökü hedefi. `None` iken `~/.Trash` kullanılır.
    trash_target: Option<VerifiedTrash>,
}

impl TrashBackend for SystemTrash {
    fn move_to_trash(&mut self, home: &Dir, candidate: &FileCandidate) -> io::Result<()> {
        self.move_to_trash_with_hook(home, candidate, || {})
    }
}

impl SystemTrash {
    /// Aynı doğrulanmış hat; `Delete`/`SecureDelete` taşımak yerine siler.
    pub fn with_mode(mode: DisposalMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    /// Önceden doğrulanmış birim-başına Çöp Sepeti hedefiyle yalnız `Trash` biçiminde kurar.
    #[allow(dead_code)]
    pub fn with_verified_trash(target: VerifiedTrash) -> Self {
        Self {
            mode: DisposalMode::Trash,
            trash_target: Some(target),
            ..Self::default()
        }
    }

    /// Seçili kök için güvenli taşıma/silme arka ucu oluşturur:
    /// - Ev diskiyle aynı aygıttaysa tüm biçimler çalışır (`Trash` -> `~/.Trash`).
    /// - Farklı aygıttaysa yalnız `Trash` biçimi VE doğrulanmış `/Volumes/<ad>/.Trashes/<uid>`
    ///   varsa kabul edilir; aksi halde analiz-only (`Unsupported`) olarak reddedilir.
    #[allow(dead_code)]
    pub fn for_root(home: &Dir, root: &SelectedRoot, mode: DisposalMode) -> io::Result<Self> {
        let home_device = home.metadata(".")?.dev();
        if root.device == home_device {
            if mode == DisposalMode::Trash {
                scanner::trash_probe::check_trash(home)?;
            }
            return Ok(Self::with_mode(mode));
        }
        if mode != DisposalMode::Trash {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                scanner::trash_probe::EXTERNAL_ANALYSIS_ONLY,
            ));
        }
        let target = scanner::trash_probe::resolve_trash_for_root(home, root)?;
        Ok(Self::with_verified_trash(target))
    }

    pub fn move_to_trash_with_hook(
        &mut self,
        home: &Dir,
        candidate: &FileCandidate,
        after_revalidation: impl FnOnce(),
    ) -> io::Result<()> {
        self.move_to_trash_with_hooks(home, candidate, after_revalidation, || {})
    }

    pub fn move_to_trash_with_hooks(
        &mut self,
        home: &Dir,
        candidate: &FileCandidate,
        after_revalidation: impl FnOnce(),
        mut before_rename: impl FnMut(),
    ) -> io::Result<()> {
        let (parent, name) = scanner::open_candidate_parent(home, candidate)?;
        self.move_verified(
            home,
            &parent,
            &name,
            candidate.identity.device,
            |directory, leaf| scanner::verify_candidate_leaf(directory, leaf, candidate),
            (after_revalidation, &mut before_rename),
        )
    }

    /// Move one reviewed leftover through the same verified Trash rename.
    pub fn move_leftover(
        &mut self,
        home: &Dir,
        item: &scanner::leftovers::Leftover,
    ) -> io::Result<()> {
        let parent = scanner::open_components(home, item.location)?
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "kalıntı konumu kayboldu"))?;
        self.move_verified(
            home,
            &parent,
            &item.name,
            item.device,
            |directory, leaf| {
                let meta = directory.symlink_metadata(leaf)?;
                if meta.file_type().is_symlink()
                    || meta.is_dir() != item.is_dir
                    || meta.dev() != item.device
                    || meta.ino() != item.inode
                    // Klasörün mtime'ı içindeki her değişiklikte kayar (uygulama kapanırken
                    // önbelleğine yazar): klasör kimliği yalnız dev/ino'dur.
                    || (!item.is_dir && meta.modified()?.into_std() != item.modified)
                {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "kalıntı taramadan sonra değişti",
                    ));
                }
                Ok(meta)
            },
            (|| {}, &mut || {}),
        )
    }

    /// Move a reviewed directory or package through the same verified Trash
    /// rename. Identity is dev/ino only: a directory's mtime changes whenever a
    /// child changes, so it cannot be part of the check.
    pub fn move_directory(
        &mut self,
        home: &Dir,
        root: &SelectedRoot,
        relative_path: &Path,
        device: u64,
        inode: u64,
    ) -> io::Result<()> {
        let probe = SelectedFile {
            relative_path: relative_path.to_path_buf(),
            identity: FileIdentity {
                size: 0,
                modified: SystemTime::UNIX_EPOCH,
                device,
                inode,
            },
        };
        let (parent, name) = root.open_parent(&probe)?;
        self.move_verified(
            home,
            &parent,
            &name,
            device,
            |directory, leaf| {
                let meta = directory.symlink_metadata(leaf)?;
                if meta.file_type().is_symlink()
                    || !meta.is_dir()
                    || meta.dev() != device
                    || meta.ino() != inode
                {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "klasör taramadan sonra değişti",
                    ));
                }
                Ok(meta)
            },
            (|| {}, &mut || {}),
        )
    }

    fn move_verified(
        &mut self,
        home: &Dir,
        parent: &Dir,
        name: &std::ffi::OsStr,
        source_device: u64,
        verify: impl Fn(&Dir, &std::ffi::OsStr) -> io::Result<cap_std::fs::Metadata>,
        hooks: (impl FnOnce(), &mut impl FnMut()),
    ) -> io::Result<()> {
        let (after_revalidation, before_rename) = hooks;
        if self.mode != DisposalMode::Trash {
            // Kalıcı biçim Çöp Sepeti'ne hiç dokunmaz; `erase` aynı kimlik
            // doğrulamasının döndürdüğü dev/ino'yu silmeden hemen önce yeniden
            // karşılaştırır. Kancalar (after_revalidation/before_rename) bu
            // biçimde `erase`'in iç doğrulamasından ÖNCE çalışır: test
            // kancasının yaptığı değişiklik o doğrulamada yakalanır.
            // Klasör/paket silme kimliği yalnız kökte sabitler; taramadan
            // sonra içine eklenen dosyalar da silinir (onay metnine eklenecek).
            after_revalidation();
            before_rename();
            return crate::eraser::erase(
                parent,
                name,
                source_device,
                self.mode == DisposalMode::SecureDelete,
                verify,
            )
            .map(|_| ());
        }
        // `~/.Trash` veya harici birimin `/Volumes/<ad>/.Trashes/<uid>` klasörü asla
        // açılıp listelenmez: göreli `rename_exclusive` öncesinde ve sonrasında
        // `fstatat(AT_SYMLINK_NOFOLLOW)` ile kimlik ve aygıt sabitliği doğrulanır.
        let owned_home_target;
        let trash = match &self.trash_target {
            Some(target) => target,
            None => {
                owned_home_target = scanner::trash_probe::verify_home_trash(home, source_device)?;
                &owned_home_target
            }
        };
        if trash.identity.0 != source_device {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                scanner::trash_probe::TRASH_NOT_VERIFIED,
            ));
        }
        let trash_identity = trash.identity;
        let parent_identity = trash.parent_identity;
        let trash_rel = trash.rel_dir.clone();
        let trash_base = trash.base.try_clone()?;
        after_revalidation();
        verify(parent, name)?;
        let leaf = Path::new(&name)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        let mut destination = None;
        let mut source_identity = (0, 0);
        for _ in 0..128 {
            let prefix = format!(
                "maccare-{}-{}-",
                std::process::id(),
                self.next_name.fetch_add(1, Ordering::Relaxed),
            );
            let unique_name = format!("{prefix}{}", fit_leaf(&leaf, NAME_MAX - prefix.len()));
            let unique = trash_rel.join(unique_name);
            verify(parent, name)?;
            let source = parent.symlink_metadata(name)?;
            source_identity = (source.dev(), source.ino());
            before_rename();
            match rename_exclusive(parent, name, &trash_base, unique.as_os_str()) {
                Ok(()) => {
                    destination = Some(unique);
                    break;
                }
                Err(error) if error.raw_os_error() == Some(libc::EEXIST) => continue,
                Err(error) => return Err(error),
            }
        }
        let destination = destination.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::AlreadyExists,
                "could not reserve a unique Trash name",
            )
        })?;
        let destination = destination.as_os_str();
        let parent_unchanged = parent_identity.is_none_or(|expected| {
            lstat_identity(&trash_base, std::ffi::OsStr::new(".Trashes"))
                .is_ok_and(|(identity, is_dir)| is_dir && identity == expected)
        });
        let trash_unchanged = parent_unchanged
            && lstat_identity(&trash_base, trash_rel.as_os_str())
                .is_ok_and(|(identity, is_dir)| is_dir && identity == trash_identity);
        let moved_identity = lstat_identity(&trash_base, destination).map(|(identity, _)| identity);
        if !trash_unchanged || moved_identity.as_ref().ok() != Some(&source_identity) {
            let reason = if trash_unchanged {
                "moved item identity mismatch"
            } else {
                "Trash changed during move"
            };
            return match rename_exclusive(&trash_base, destination, parent, name) {
                Ok(()) => Err(io::Error::other(format!("{reason}; restored to source"))),
                Err(restore_error) => Err(io::Error::other(format!(
                    "{reason}; restore failed; item remains at {}: {restore_error}",
                    destination.to_string_lossy()
                ))),
            };
        }
        Ok(())
    }

    /// Test kancasıyla seçili dosya taşıma (birim-başına Çöp Sepeti TOCTOU geri alma testi için).
    #[allow(dead_code)]
    pub fn move_selected_with_hooks(
        &mut self,
        home: &Dir,
        root: &SelectedRoot,
        file: &SelectedFile,
        after_revalidation: impl FnOnce(),
        mut before_rename: impl FnMut(),
    ) -> io::Result<()> {
        let (parent, name) = root.open_parent(file)?;
        self.move_verified(
            home,
            &parent,
            &name,
            file.identity.device,
            |directory, leaf| scanner::selected::verify_leaf(directory, leaf, file),
            (after_revalidation, &mut before_rename),
        )
    }
}

/// APFS and HFS+ limit one name to 255 bytes.
const NAME_MAX: usize = 255;

/// `leaf` within `budget` bytes: the stem is cut on a character boundary and a
/// short extension is kept, so a 250-byte file name still fits behind the
/// `maccare-<pid>-<n>-` prefix of its Trash name (which stays unique through `<n>`).
fn fit_leaf(leaf: &str, budget: usize) -> String {
    if leaf.len() <= budget {
        return leaf.to_owned();
    }
    let extension = leaf
        .rfind('.')
        .filter(|&dot| dot > 0 && leaf.len() - dot <= 16)
        .map_or("", |dot| &leaf[dot..]);
    let mut end = budget.saturating_sub(extension.len());
    while !leaf.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{extension}", &leaf[..end])
}

/// Move a selected-folder file using the same no-clobber Trash operation.
pub trait SelectedTrashBackend {
    fn move_selected(
        &mut self,
        home: &Dir,
        root: &SelectedRoot,
        file: &SelectedFile,
    ) -> io::Result<()>;

    /// Yalnız aynı aygıtta doğrulanmış birim-başına Çöp Sepeti taşıyan arka uçlar için `true`.
    fn supports_external_trash(&self, _root: &SelectedRoot) -> bool {
        false
    }
}

/// A frozen cleanup operation, grouped by duplicate keeper.
#[derive(Clone, Debug)]
pub struct SelectedCleanupPlan {
    pub groups: Vec<SelectedCleanupGroup>,
    pub confirmed: bool,
}

#[derive(Clone, Debug)]
pub struct SelectedCleanupGroup {
    pub keeper: Option<SelectedFile>,
    pub files: Vec<SelectedFile>,
}

impl SelectedTrashBackend for SystemTrash {
    fn move_selected(
        &mut self,
        home: &Dir,
        root: &SelectedRoot,
        file: &SelectedFile,
    ) -> io::Result<()> {
        self.move_selected_with_hooks(home, root, file, || {}, || {})
    }

    fn supports_external_trash(&self, root: &SelectedRoot) -> bool {
        self.mode == DisposalMode::Trash
            && self
                .trash_target
                .as_ref()
                .is_some_and(|target| target.identity.0 == root.device)
    }
}

/// Move only a reviewed whole application bundle.
pub trait AppTrashBackend {
    fn move_app(&mut self, home: &Dir, root: &SelectedRoot, bundle: &AppBundle) -> io::Result<()>;
    fn move_app_checked(
        &mut self,
        home: &Dir,
        root: &SelectedRoot,
        bundle: &AppBundle,
        check: &dyn Fn(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
        check(&root.path.join(&bundle.relative_path))?;
        self.move_app(home, root, bundle)
    }
}

impl AppTrashBackend for SystemTrash {
    fn move_app(&mut self, home: &Dir, root: &SelectedRoot, bundle: &AppBundle) -> io::Result<()> {
        self.move_app_checked(home, root, bundle, &|_| Ok(()))
    }

    fn move_app_checked(
        &mut self,
        home: &Dir,
        root: &SelectedRoot,
        bundle: &AppBundle,
        check: &dyn Fn(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
        let absolute = root.path.join(&bundle.relative_path);
        check(&absolute)?;
        apps::verify_bundle(root, bundle)?;
        let name = bundle.relative_path.as_os_str();
        self.move_verified(
            home,
            &root.dir,
            name,
            bundle.device,
            |parent, leaf| {
                // The same callback is used immediately before a Trash rename or an erase.
                check(&absolute)?;
                let metadata = parent.symlink_metadata(leaf)?;
                if metadata.file_type().is_symlink()
                    || !metadata.is_dir()
                    || metadata.dev() != bundle.device
                    || metadata.ino() != bundle.inode
                    || metadata.modified()?.into_std() != bundle.modified
                {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "bundle changed since scan",
                    ));
                }
                Ok(metadata)
            },
            (|| {}, &mut || {}),
        )
    }
}

/// Native recycle (Finder) katmanı: primary rename yolu macOS App Management
/// (TCC `kTCCServiceSystemPolicyAppBundles`) tarafından reddedilen `.app`
/// paketleri için tek başına Çöp Sepeti'ne taşıma yapar — kalıcı silme yok.
pub trait RecycleBackend {
    fn recycle(&mut self, path: &Path) -> io::Result<()>;
}

/// `trash` crate sarmalı. macOS varsayılanı `DeleteMethod::Finder`dır: Finder
/// kendi TCC haklarıyla taşır, "Put Back" çalışır, yalnız Çöp'e taşır.
pub struct TrashRecycle;

impl RecycleBackend for TrashRecycle {
    fn recycle(&mut self, path: &Path) -> io::Result<()> {
        trash::delete(path).map_err(|error| match error {
            // osascript çıkış kodu EPERM ile çakışan 1: Finder izin reddi.
            trash::Error::Os { code, description } if code == libc::EPERM => io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("native recycle reddedildi: {description}"),
            ),
            other => io::Error::other(format!("native recycle başarısız: {other}")),
        })
    }
}

const APP_MANAGEMENT_GUIDANCE: &str = "macOS bu uygulamayı koruyor. Sistem Ayarları → Gizlilik ve Güvenlik → Uygulama Yönetimi altından MacCare'e izin verin ya da uygulamayı Finder'dan Çöp Sepeti'ne elle taşıyın.";

fn is_permission_denial(error: &io::Error) -> bool {
    error.raw_os_error() == Some(libc::EPERM) || error.kind() == io::ErrorKind::PermissionDenied
}

/// Primary rename yolunu deneyen, EPERM/izin reddinde native recycle'a
/// düşen `AppTrashBackend` impl'i. Onay ve aygıt kapıları `move_app_plan`
/// içinde bu katmandan ÖNCE çalışmaya devam eder.
pub struct FallbackAppTrash<P: AppTrashBackend, R: RecycleBackend> {
    primary: P,
    recycle: R,
}

impl<P: AppTrashBackend, R: RecycleBackend> FallbackAppTrash<P, R> {
    pub fn new(primary: P, recycle: R) -> Self {
        Self { primary, recycle }
    }
}

impl<P: AppTrashBackend, R: RecycleBackend> AppTrashBackend for FallbackAppTrash<P, R> {
    fn move_app(&mut self, home: &Dir, root: &SelectedRoot, bundle: &AppBundle) -> io::Result<()> {
        self.move_app_checked(home, root, bundle, &|_| Ok(()))
    }

    fn move_app_checked(
        &mut self,
        home: &Dir,
        root: &SelectedRoot,
        bundle: &AppBundle,
        check: &dyn Fn(&Path) -> io::Result<()>,
    ) -> io::Result<()> {
        let absolute = root.path.join(&bundle.relative_path);
        let refused = std::cell::Cell::new(false);
        let primary_policy = |path: &Path| {
            let decision = check(path);
            if decision.is_err() {
                refused.set(true);
            }
            decision
        };
        if let Err(error) = self
            .primary
            .move_app_checked(home, root, bundle, &primary_policy)
        {
            if refused.get() || !is_permission_denial(&error) {
                return Err(error);
            }
            // Finder operates on a pathname, not the retained directory descriptor. Reopen the
            // path and recheck both identities and current preferences; policy denial never falls back.
            let reopened = SelectedRoot::open(&root.path)?;
            if (reopened.device, reopened.inode) != (root.device, root.inode) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Uygulama klasörü değişti.",
                ));
            }
            apps::verify_bundle(&reopened, bundle)?;
            check(&absolute)?;
            return match self.recycle.recycle(&absolute) {
                Ok(()) => Ok(()),
                Err(recycle_error) if is_permission_denial(&recycle_error) => Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    APP_MANAGEMENT_GUIDANCE,
                )),
                Err(recycle_error) => Err(recycle_error),
            };
        }
        Ok(())
    }
}

/// Confirmed, default-off selection frozen before cleanup starts.
#[derive(Clone, Debug)]
pub struct AppCleanupPlan {
    pub bundles: Vec<AppBundle>,
    pub confirmed: bool,
}

/// Move selected bundles individually, preserving per-item outcomes and cancellation.
#[cfg(test)]
pub fn move_app_plan(
    home: &Dir,
    root: &SelectedRoot,
    plan: &AppCleanupPlan,
    cancelled: &AtomicBool,
    progress: impl FnMut(usize),
    backend: &mut impl AppTrashBackend,
) -> io::Result<CleanupReport> {
    move_app_plan_with_policy(home, root, plan, cancelled, progress, &|_| Ok(()), backend)
}

pub fn move_app_plan_with_policy(
    home: &Dir,
    root: &SelectedRoot,
    plan: &AppCleanupPlan,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
    check: &dyn Fn(&Path) -> io::Result<()>,
    backend: &mut impl AppTrashBackend,
) -> io::Result<CleanupReport> {
    if !plan.confirmed {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "app removal requires confirmation",
        ));
    }
    let home_device = home.metadata(".")?.dev();
    if root.device != home_device {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "external-device applications are analysis only",
        ));
    }
    root.revalidate_identity()?;
    for bundle in &plan.bundles {
        check(&root.path.join(&bundle.relative_path))?;
    }
    let mut report = CleanupReport::default();
    for bundle in &plan.bundles {
        let outcome = if cancelled.load(Ordering::Relaxed) {
            report.cancelled += 1;
            Err("İptal edildi".to_owned())
        } else {
            let result = apps::verify_bundle(root, bundle)
                .and_then(|()| backend.move_app_checked(home, root, bundle, check));
            if result.is_ok() {
                report.moved += 1;
            } else {
                report.failed += 1;
            }
            result.map_err(|error| error.to_string())
        };
        report
            .outcomes
            .push((root.path.join(&bundle.relative_path), outcome));
        progress(report.outcomes.len());
    }
    Ok(report)
}

/// Execute a frozen plan, checking each keeper before any removal in its group.
pub fn move_selected_plan(
    home: &Dir,
    root: &SelectedRoot,
    plan: &SelectedCleanupPlan,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(usize),
    backend: &mut impl SelectedTrashBackend,
) -> io::Result<CleanupReport> {
    if !plan.confirmed {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "cleanup requires confirmation",
        ));
    }
    let home_device = home.metadata(".")?.dev();
    if root.device != home_device && !backend.supports_external_trash(root) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "selected folder is on another device; analysis only",
        ));
    }
    root.revalidate_identity()?;
    let mut report = CleanupReport::default();
    for group in &plan.groups {
        if let Some(keeper) = &group.keeper
            && group
                .files
                .iter()
                .any(|file| file.relative_path == keeper.relative_path)
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "keeper is selected for removal",
            ));
        }
        for file in &group.files {
            let outcome = if cancelled.load(Ordering::Relaxed) {
                report.cancelled += 1;
                Err("İptal edildi; devam eden taşıma tamamlandı".to_owned())
            } else {
                let result = group
                    .keeper
                    .as_ref()
                    .map_or(Ok(()), |keeper| {
                        root.open_parent(keeper)
                            .and_then(|(parent, name)| {
                                scanner::selected::verify_leaf(&parent, &name, keeper)
                            })
                            .map(|_| ())
                            .map_err(|error| {
                                io::Error::other(format!("keeper missing or changed: {error}"))
                            })
                    })
                    .and_then(|()| {
                        root.open_parent(file)
                            .and_then(|(parent, name)| {
                                scanner::selected::verify_leaf(&parent, &name, file)
                            })
                            .and_then(|_| backend.move_selected(home, root, file))
                    });
                match &result {
                    Ok(()) => report.moved += 1,
                    Err(_) => report.failed += 1,
                }
                result.map_err(|error| error.to_string())
            };
            report
                .outcomes
                .push((root.path.join(&file.relative_path), outcome));
            progress(report.outcomes.len());
        }
    }
    Ok(report)
}

/// `((dev, ino), is_dir)` of `path` relative to `directory` without following
/// a final symlink and without opening any intermediate directory as a handle
/// (kernel path lookup only, so a TCC-protected `.Trash` stays unread).
fn lstat_identity(directory: &Dir, path: &std::ffi::OsStr) -> io::Result<((u64, u64), bool)> {
    let path = CString::new(path.as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"))?;
    let mut stat = std::mem::MaybeUninit::<libc::stat>::uninit();
    // SAFETY: live directory descriptor, NUL-terminated path, valid out pointer.
    let result = unsafe {
        libc::fstatat(
            directory.as_raw_fd(),
            path.as_ptr(),
            stat.as_mut_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    };
    if result != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: fstatat succeeded and initialized the buffer.
    let stat = unsafe { stat.assume_init() };
    Ok((
        (stat.st_dev as u64, stat.st_ino),
        (stat.st_mode & libc::S_IFMT) == libc::S_IFDIR,
    ))
}

fn rename_exclusive(
    from_dir: &Dir,
    from: &std::ffi::OsStr,
    to_dir: &Dir,
    to: &std::ffi::OsStr,
) -> io::Result<()> {
    let from = CString::new(from.as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "source name contains NUL"))?;
    let to = CString::new(to.as_bytes()).map_err(|_| {
        io::Error::new(io::ErrorKind::InvalidInput, "destination name contains NUL")
    })?;
    #[cfg(target_os = "macos")]
    {
        // SAFETY: both descriptors are live directory capabilities and both names are NUL-free.
        let result = unsafe {
            libc::renameatx_np(
                from_dir.as_raw_fd(),
                from.as_ptr(),
                to_dir.as_raw_fd(),
                to.as_ptr(),
                libc::RENAME_EXCL,
            )
        };
        if result == 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (from_dir, from, to_dir, to);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "exclusive Trash rename is only available on macOS",
        ))
    }
}

#[derive(Clone, Debug, Default)]
pub struct CleanupReport {
    pub moved: usize,
    pub failed: usize,
    pub cancelled: usize,
    pub outcomes: Vec<(std::path::PathBuf, Result<(), String>)>,
}

pub fn move_selected(
    home: &Dir,
    review: &ReviewState,
    backend: &mut impl TrashBackend,
) -> io::Result<CleanupReport> {
    if !review.confirmed {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "cleanup requires confirmation",
        ));
    }
    let mut report = CleanupReport::default();
    for (candidate, selected) in review.candidates.iter().zip(&review.selected) {
        if !selected {
            continue;
        }
        let result = scanner::revalidate(home, candidate)
            .and_then(|()| backend.move_to_trash(home, candidate));
        match &result {
            Ok(()) => report.moved += 1,
            Err(_) => report.failed += 1,
        }
        report.outcomes.push((
            full_display_path(candidate),
            result.map_err(|error| error.to_string()),
        ));
    }
    Ok(report)
}

fn full_display_path(candidate: &FileCandidate) -> std::path::PathBuf {
    let mut path = std::path::PathBuf::from("~");
    for component in candidate.root.components() {
        path.push(component);
    }
    path.join(&candidate.relative_path)
}
