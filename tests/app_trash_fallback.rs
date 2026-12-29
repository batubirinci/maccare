//! EPERM native recycle fallback davranışları (spec madde 6, plan W3-2/W3-4).
//! Testler YALNIZCA tempfile + sahte backend kullanır (`tests/selected.rs`
//! deseni); gerçek `trash`/Finder/TCC yolu burada denenmez — o yol imzalı
//! build ile manuel doğrulama adımı olarak kalır.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/scanner/mod.rs"]
mod scanner;

use std::{
    cell::{Cell, RefCell},
    fs, io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::atomic::AtomicBool,
};

use scanner::{apps::AppBundle, selected::SelectedRoot};

use cleanup::{AppCleanupPlan, AppTrashBackend, FallbackAppTrash, RecycleBackend};

/// macOS App Management reddinin birebir taklidi: EPERM (os error 1).
fn eperm() -> io::Error {
    io::Error::from_raw_os_error(libc::EPERM)
}

#[derive(Clone, Default)]
struct Counter(Rc<Cell<usize>>);

impl Counter {
    fn bump(&self) {
        self.0.set(self.0.get() + 1);
    }

    fn get(&self) -> usize {
        self.0.get()
    }
}

struct FakePrimaryTrash {
    error: Option<io::Error>,
    calls: Counter,
}

impl FakePrimaryTrash {
    fn with(error: Option<io::Error>) -> Self {
        Self {
            error,
            calls: Counter::default(),
        }
    }
}

impl AppTrashBackend for FakePrimaryTrash {
    fn move_app(
        &mut self,
        _home: &cap_std::fs::Dir,
        _root: &SelectedRoot,
        _bundle: &AppBundle,
    ) -> io::Result<()> {
        self.calls.bump();
        match &self.error {
            Some(error) => Err(io::Error::new(error.kind(), error.to_string())),
            None => Ok(()),
        }
    }
}

struct FakeRecycle {
    error: Option<io::Error>,
    calls: Counter,
    last_path: Rc<RefCell<Option<PathBuf>>>,
}

impl FakeRecycle {
    fn with(error: Option<io::Error>) -> Self {
        Self {
            error,
            calls: Counter::default(),
            last_path: Rc::new(RefCell::new(None)),
        }
    }
}

impl RecycleBackend for FakeRecycle {
    fn recycle(&mut self, path: &Path) -> io::Result<()> {
        self.calls.bump();
        self.last_path.borrow_mut().replace(path.to_path_buf());
        match &self.error {
            Some(error) => Err(io::Error::new(error.kind(), error.to_string())),
            None => Ok(()),
        }
    }
}

/// `~/Applications/Demo.app` benzeri geçerli bir paket tara ve kökünü döndür.
fn scanned_bundle(apps_dir: &Path, name: &str) -> (SelectedRoot, AppBundle) {
    let executable = apps_dir.join(format!("{name}.app/Contents/MacOS/{name}"));
    fs::create_dir_all(executable.parent().unwrap()).unwrap();
    fs::write(&executable, [1u8; 2048]).unwrap();
    let root = SelectedRoot::open(&apps_dir.canonicalize().unwrap()).unwrap();
    let result = scanner::apps::scan(root.clone(), &AtomicBool::new(false), |_| {});
    let bundle = result
        .bundles
        .into_iter()
        .find(|bundle| bundle.relative_path.to_str() == Some(&format!("{name}.app")))
        .expect("paket taramada listelenmeli");
    (root, bundle)
}

fn fixture_home() -> (tempfile::TempDir, PathBuf, cap_std::fs::Dir) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    fs::create_dir_all(home.join(".Trash")).unwrap();
    let capability = scanner::open_verified_home(&home).unwrap();
    (guard, home, capability)
}

#[test]
fn fallback_recycles_when_primary_eperm() {
    let (_guard, home, home_dir) = fixture_home();
    let (root, bundle) = scanned_bundle(&home.join("Applications"), "Demo");
    let plan = AppCleanupPlan {
        bundles: vec![bundle],
        confirmed: true,
    };
    let recycle = FakeRecycle::with(None);
    let recycle_calls = recycle.calls.clone();
    let last_path = recycle.last_path.clone();
    let mut backend = FallbackAppTrash::new(FakePrimaryTrash::with(Some(eperm())), recycle);
    let report = cleanup::move_app_plan(
        &home_dir,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap();
    assert_eq!((report.moved, report.failed), (1, 0), "{report:?}");
    assert_eq!(
        recycle_calls.get(),
        1,
        "EPERM sonrası native recycle denenmeli"
    );
    assert_eq!(
        last_path.borrow().as_deref(),
        Some(root.path.join("Demo.app").as_path()),
        "recycle mutlak paket yoluyla çağrılmalı"
    );
}

#[test]
fn double_eperm_reports_turkish_guidance() {
    let (_guard, home, home_dir) = fixture_home();
    let (root, bundle) = scanned_bundle(&home.join("Applications"), "Demo");
    let plan = AppCleanupPlan {
        bundles: vec![bundle],
        confirmed: true,
    };
    let recycle = FakeRecycle::with(Some(eperm()));
    let recycle_calls = recycle.calls.clone();
    let mut backend = FallbackAppTrash::new(FakePrimaryTrash::with(Some(eperm())), recycle);
    let report = cleanup::move_app_plan(
        &home_dir,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap();
    assert_eq!((report.moved, report.failed), (0, 1), "{report:?}");
    let error = report.outcomes[0]
        .1
        .as_ref()
        .expect_err("çift EPERM başarısız sayılmalı");
    assert!(
        error.contains("Uygulama Yönetimi"),
        "Türkçe yönlendirme Uygulama Yönetimi içermeli: {error}"
    );
    assert!(
        error.contains("Finder'dan Çöp Sepeti'ne"),
        "Türkçe yönlendirme Finder alternatifini içermeli: {error}"
    );
    assert_eq!(recycle_calls.get(), 1);
}

#[test]
fn unconfirmed_plan_still_rejected() {
    let (_guard, home, home_dir) = fixture_home();
    let (root, bundle) = scanned_bundle(&home.join("Applications"), "Demo");
    let plan = AppCleanupPlan {
        bundles: vec![bundle],
        confirmed: false,
    };
    let recycle = FakeRecycle::with(None);
    let recycle_calls = recycle.calls.clone();
    let mut backend = FallbackAppTrash::new(FakePrimaryTrash::with(None), recycle);
    let error = cleanup::move_app_plan(
        &home_dir,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(
        error
            .to_string()
            .contains("app removal requires confirmation"),
        "onay kapısı fallback'ten önce çalışmalı: {error}"
    );
    assert_eq!(recycle_calls.get(), 0, "onaysız planda recycle denenmemeli");
}

#[test]
fn cross_device_root_still_analysis_only() {
    let (_guard, home, home_dir) = fixture_home();
    let (mut root, bundle) = scanned_bundle(&home.join("Applications"), "Demo");
    root.device += 1;
    let plan = AppCleanupPlan {
        bundles: vec![bundle],
        confirmed: true,
    };
    let recycle = FakeRecycle::with(None);
    let recycle_calls = recycle.calls.clone();
    let mut backend = FallbackAppTrash::new(FakePrimaryTrash::with(None), recycle);
    let error = cleanup::move_app_plan(
        &home_dir,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Unsupported);
    assert!(
        error.to_string().contains("analysis only"),
        "aygıt kapısı fallback'ten önce çalışmalı: {error}"
    );
    assert_eq!(
        recycle_calls.get(),
        0,
        "aygıtlar-arası kökte recycle denenmemeli"
    );
}

#[test]
fn non_eperm_primary_error_propagates_without_recycle() {
    let (_guard, home, home_dir) = fixture_home();
    let (root, bundle) = scanned_bundle(&home.join("Applications"), "Demo");
    let plan = AppCleanupPlan {
        bundles: vec![bundle],
        confirmed: true,
    };
    let recycle = FakeRecycle::with(None);
    let recycle_calls = recycle.calls.clone();
    let mut backend = FallbackAppTrash::new(
        FakePrimaryTrash::with(Some(io::Error::other("fixture failure"))),
        recycle,
    );
    let report = cleanup::move_app_plan(
        &home_dir,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &mut backend,
    )
    .unwrap();
    assert_eq!((report.moved, report.failed), (0, 1), "{report:?}");
    assert_eq!(
        report.outcomes[0]
            .1
            .as_ref()
            .expect_err("EPERM olmayan hata aynen görünmeli"),
        "fixture failure",
        "EPERM olmayan hata değiştirilmeden yayılmalı"
    );
    assert_eq!(
        recycle_calls.get(),
        0,
        "EPERM olmayan hatada native recycle denenmemeli"
    );
}

#[test]
fn a_policy_change_after_primary_denial_refuses_recycle_and_preserves_bundle() {
    let (_guard, home, home_dir) = fixture_home();
    let (root, bundle) = scanned_bundle(&home.join("Applications"), "Fixture");
    let primary = FakePrimaryTrash::with(Some(eperm()));
    let calls = primary.calls.clone();
    let recycle = FakeRecycle::with(None);
    let recycle_calls = recycle.calls.clone();
    let mut backend = FallbackAppTrash::new(primary, recycle);
    let check = |_: &Path| {
        if calls.get() == 0 {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "Bu uygulama hariç tutuluyor.",
            ))
        }
    };
    let plan = AppCleanupPlan {
        bundles: vec![bundle],
        confirmed: true,
    };
    let report = cleanup::move_app_plan_with_policy(
        &home_dir,
        &root,
        &plan,
        &AtomicBool::new(false),
        |_| {},
        &check,
        &mut backend,
    )
    .unwrap();
    assert_eq!(
        (
            report.moved,
            report.failed,
            calls.get(),
            recycle_calls.get()
        ),
        (0, 1, 1, 0)
    );
    assert_eq!(
        report.outcomes[0].1.as_ref().unwrap_err(),
        "Bu uygulama hariç tutuluyor."
    );
    assert!(root.path.join("Fixture.app").is_dir());
}
