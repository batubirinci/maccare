//! Executable with Cargo on macOS or with scripts/test-lifecycle-core.sh on Unix.
//! Every path is an isolated fixture; the injected mover renames to a fixture Trash.
#[path = "../src/scanner/orphans.rs"]
mod core;
use cap_std::{ambient_authority, fs::Dir};
use core::{Activity, Mode, Review, Roots, SystemLinks};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

fn dir(p: &Path) -> Dir {
    Dir::open_ambient_dir(p, ambient_authority()).unwrap()
}
fn write(p: &Path, s: &str) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, s).unwrap();
}
fn app(p: &Path, id: &str) {
    write(
        &p.join("Contents/Info.plist"),
        &format!(
            "<plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>{id}</string></dict></plist>"
        ),
    );
}
struct Fx {
    _t: tempfile::TempDir,
    home: PathBuf,
    roots: Vec<PathBuf>,
}
impl Fx {
    fn new() -> Self {
        let t = tempfile::tempdir().unwrap();
        let base = t.path().canonicalize().unwrap();
        let home = base.join("home");
        let roots = vec![
            base.join("Shared"),
            home.join("Applications"),
            base.join("System"),
        ];
        for p in &roots {
            fs::create_dir_all(p).unwrap();
        }
        fs::create_dir(home.join(".Trash")).unwrap();
        Self { _t: t, home, roots }
    }
    /// The fixture's own user and "System" folder stand in for root and `/System`.
    fn open(&self) -> std::io::Result<Roots> {
        let open =
            |p: &PathBuf| Dir::open_ambient_dir(p, ambient_authority()).map(|dir| (p.clone(), dir));
        Ok(Roots {
            shared: open(&self.roots[0])?,
            user: Some(open(&self.roots[1])?),
            system: open(&self.roots[2])?,
            links: SystemLinks {
                // SAFETY: `geteuid` has no preconditions and cannot fail.
                owner: unsafe { libc::geteuid() },
                tree: self.roots[2].clone(),
            },
        })
    }
    fn preview(&self, m: Mode, activity: Activity) -> std::io::Result<Review> {
        self.preview_in(&self.open()?, m, activity)
    }
    fn preview_in(&self, roots: &Roots, m: Mode, activity: Activity) -> std::io::Result<Review> {
        core::preview(
            &dir(&self.home),
            roots,
            m,
            &AtomicBool::new(false),
            &|_| {},
            &|_| false,
            &|_| activity,
        )
    }
}
#[test]
fn complete_inventory_protects_installed_helpers_and_vendor_names() {
    let f = Fx::new();
    app(
        &f.roots[0].join("Utilities/Editor.app"),
        "io.example.Editor",
    );
    app(
        &f.roots[0].join("Utilities/Editor.app/Contents/Library/LoginItems/Agent.app"),
        "org.other.agent",
    );
    app(&f.roots[2].join("System.app"), "net.system.tool");
    for id in [
        "io.example.editor",
        "org.other.agent",
        "net.system.tool",
        "com.apple.finder",
        "com.microsoft.shared",
        "io.example.editor.helper",
        "org.gone.tool",
        "some_name",
        "com.google",
        "org..gap",
    ] {
        write(&f.home.join(format!("Library/Preferences/{id}.plist")), "x");
    }
    let r = f.preview(Mode::Orphans, Activity::Stopped).unwrap();
    assert_eq!(r.items.len(), 1);
    assert_eq!(r.items[0].name, "org.gone.tool.plist");
}
#[test]
fn incomplete_inventory_fails_closed() {
    let f = Fx::new();
    write(&f.home.join("Library/Preferences/org.gone.tool.plist"), "x");
    let missing = f.roots[2].with_extension("held");
    fs::rename(&f.roots[2], &missing).unwrap();
    assert!(f.preview(Mode::Orphans, Activity::Stopped).is_err());
    fs::rename(missing, &f.roots[2]).unwrap();
    fs::create_dir(f.roots[2].join("Unreadable.app")).unwrap();
    assert!(f.preview(Mode::Orphans, Activity::Stopped).is_err());
}
#[test]
fn reset_requires_stopped_unique_application_and_leaves_bundle_intact() {
    let f = Fx::new();
    let target = f.roots[1].join("Editor.app");
    app(&target, "io.example.editor");
    for p in [
        "Caches/io.example.editor/cache",
        "Preferences/io.example.editor.plist",
        "Saved Application State/io.example.editor.savedState/windows",
        "Application Support/io.example.editor/document",
        "Preferences/io.example.editor.other.plist",
    ] {
        write(&f.home.join("Library").join(p), "fixture");
    }
    let mode = Mode::Reset(target.clone());
    for status in [Activity::Running, Activity::Unknown] {
        assert!(f.preview(mode.clone(), status).is_err());
    }
    let first = f.preview(mode.clone(), Activity::Stopped).unwrap();
    assert_eq!(first.items.len(), 3);
    let fresh = f.preview(mode.clone(), Activity::Stopped).unwrap();
    assert!(core::selected(&first, &fresh, &[0, 0]).is_err());
    assert!(core::selected(&first, &fresh, &[3]).is_err());
    for item in core::selected(&first, &fresh, &[0, 1, 2]).unwrap() {
        fs::rename(
            f.home.join(item.relative()),
            f.home.join(".Trash").join(&item.name),
        )
        .unwrap();
    }
    assert!(target.join("Contents/Info.plist").exists());
    assert!(
        f.home
            .join("Library/Application Support/io.example.editor/document")
            .exists()
    );
    assert!(
        f.home
            .join("Library/Preferences/io.example.editor.other.plist")
            .exists()
    );
    assert_eq!(fs::read_dir(f.home.join(".Trash")).unwrap().count(), 3);
    app(&f.roots[0].join("Duplicate.app"), "io.example.Editor");
    assert!(f.preview(mode, Activity::Stopped).is_err());
}
#[test]
fn reinstallation_or_replaced_inode_invalidates_review() {
    let f = Fx::new();
    let p = f.home.join("Library/Preferences/org.gone.tool.plist");
    write(&p, "before");
    let old = f.preview(Mode::Orphans, Activity::Stopped).unwrap();
    fs::rename(&p, p.with_extension("held")).unwrap();
    write(&p, "after");
    let fresh = f.preview(Mode::Orphans, Activity::Stopped).unwrap();
    assert!(core::selected(&old, &fresh, &[0]).is_err());
    app(&f.roots[1].join("Back.app"), "org.gone.tool");
    let fresh = f.preview(Mode::Orphans, Activity::Stopped).unwrap();
    assert!(core::selected(&old, &fresh, &[0]).is_err());
}

#[test]
fn per_move_owner_check_detects_installation_between_confirmed_items() {
    let f = Fx::new();
    for n in ["biz.missing.first", "biz.missing.second"] {
        write(
            &f.home.join(format!("Library/Preferences/{n}.plist")),
            "test",
        );
    }
    let r = f.preview(Mode::Orphans, Activity::Stopped).unwrap();
    let open = || f.open().unwrap();
    let cancel = AtomicBool::new(false);
    core::verify_owner(&open(), &r, &r.items[0], &cancel, &|_| Activity::Stopped).unwrap();
    app(&f.roots[1].join("Reinstalled.app"), "biz.missing.second");
    assert!(core::verify_owner(&open(), &r, &r.items[1], &cancel, &|_| Activity::Stopped).is_err());
    assert!(f.home.join(r.items[1].relative()).exists());
}
#[test]
fn no_links_no_wrong_type_no_shared_files_no_outside_roots() {
    use std::os::unix::fs::symlink;
    let f = Fx::new();
    let lib = f.home.join("Library");
    write(&lib.join("Preferences/org.gone.real.plist"), "test");
    // A hard-linked preference cannot be presented as recoverable bytes or selected.
    fs::hard_link(
        lib.join("Preferences/org.gone.real.plist"),
        lib.join("Preferences/org.gone.link.plist"),
    )
    .unwrap();
    symlink(
        lib.join("Preferences/org.gone.real.plist"),
        lib.join("Preferences/org.gone.sym.plist"),
    )
    .unwrap();
    fs::create_dir(lib.join("Preferences/org.gone.dir.plist")).unwrap();
    write(&lib.join("Caches/org.gone.file"), "wrong type");
    write(
        &lib.join("WebKit/org.gone.name/data"),
        "outside seven fixed bases",
    );
    let r = f.preview(Mode::Orphans, Activity::Stopped).unwrap();
    assert!(r.items.is_empty());
    symlink(&f.roots[1], f.roots[0].join("linked.app")).unwrap();
    assert!(f.preview(Mode::Orphans, Activity::Stopped).is_err());
}
#[test]
fn exclusions_and_cancel_are_read_only() {
    let f = Fx::new();
    let p = f.home.join("Library/Caches/org.gone.data/a");
    write(&p, "x");
    let ds = f.open().unwrap();
    let h = dir(&f.home);
    let r = core::preview(
        &h,
        &ds,
        Mode::Orphans,
        &AtomicBool::new(false),
        &|_| {},
        &|p| p == Path::new("Library/Caches/org.gone.data"),
        &|_| Activity::Stopped,
    )
    .unwrap();
    assert!(r.items.is_empty());
    let cancel = AtomicBool::new(true);
    assert!(
        core::preview(
            &h,
            &ds,
            Mode::Orphans,
            &cancel,
            &|_| {},
            &|_| false,
            &|_| Activity::Stopped
        )
        .is_err()
    );
    assert!(p.exists());
    assert_eq!(fs::read_dir(f.home.join(".Trash")).unwrap().count(), 0);
}
#[test]
fn missing_or_malformed_login_item_blocks_all_orphan_candidates() {
    let f = Fx::new();
    let main = f.roots[2].join("Utilities/Tools.app");
    app(&main, "org.tools.main");
    write(
        &main.join("Contents/Library/LoginItems/Bad.app/Contents/Info.plist"),
        "corrupt",
    );
    write(
        &f.home.join("Library/Preferences/org.gone.data.plist"),
        "candidate",
    );
    assert!(f.preview(Mode::Orphans, Activity::Stopped).is_err());
}

#[test]
fn process_paths_and_permission_uncertainty_never_imply_a_stopped_application() {
    let app = Path::new("/Applications/Editor.app");
    let child = Path::new(
        "/private/Translocation/EDITOR.app/Contents/Library/LoginItems/Watch.app/Contents/MacOS/Watch",
    );
    let sibling = Path::new("/Applications/Editor.app-old/Contents/MacOS/Editor");
    assert_eq!(
        core::assess_processes(app, [(None, true), (Some(child), true)]),
        Activity::Running
    );
    assert_eq!(
        core::assess_processes(app, [(None, true), (Some(sibling), true)]),
        Activity::Unknown
    );
    assert_eq!(
        core::assess_processes(app, [(None, false), (Some(sibling), true)]),
        Activity::Stopped
    );
}

#[test]
fn system_application_root_and_apple_group_namespace_are_not_reset_targets() {
    let f = Fx::new();
    for (path, id) in [
        (f.roots[2].join("System-owned.app"), "io.example.vendor"),
        (f.roots[1].join("Pretend.app"), "group.com.apple.settings"),
    ] {
        app(&path, id);
        write(
            &f.home.join(format!("Library/Preferences/{id}.plist")),
            "do not modify",
        );
        assert!(f.preview(Mode::Reset(path), Activity::Stopped).is_err());
    }
}

/// `/Applications/Safari.app` is Apple's own link into `/System` on current macOS.
#[test]
fn only_a_root_owned_app_link_into_the_system_tree_is_skipped() {
    use std::os::unix::fs::symlink;
    let f = Fx::new();
    write(&f.home.join("Library/Preferences/org.gone.tool.plist"), "x");
    let (shared, user, system) = (&f.roots[0], &f.roots[1], &f.roots[2]);
    let safari = system.join("Cryptexes/Safari.app");
    app(&safari, "net.system.browser");
    symlink(&safari, shared.join("Safari.app")).unwrap();
    let listed = f.preview(Mode::Orphans, Activity::Stopped).unwrap();
    assert_eq!(listed.items.len(), 1, "{:?}", listed.issues);

    // The same link owned by anyone else proves nothing about its target.
    let mut foreign = f.open().unwrap();
    foreign.links.owner += 1;
    assert!(
        f.preview_in(&foreign, Mode::Orphans, Activity::Stopped)
            .is_err()
    );

    // Every other link still makes the inventory incomplete.
    app(&user.join("Real.app"), "org.real.tool");
    let on_data_volume = system.join("Volumes/Data/Users/x/Real.app");
    app(&on_data_volume, "org.data.tool");
    for (name, target) in [
        ("Outside.app", user.join("Real.app")),
        ("DataVolume.app", on_data_volume),
        ("Folder", system.join("Cryptexes")),
        ("Dangling.app", system.join("Gone.app")),
        ("Climbing.app", system.join("../home/Applications/Real.app")),
    ] {
        let link = shared.join(name);
        symlink(&target, &link).unwrap();
        assert!(
            f.preview(Mode::Orphans, Activity::Stopped).is_err(),
            "{name} must stop the inventory"
        );
        fs::remove_file(link).unwrap();
    }
    assert!(f.preview(Mode::Orphans, Activity::Stopped).is_ok());
}

/// macOS does not create `~/Applications`; without it there is simply no user application.
#[test]
fn a_mac_without_a_user_applications_folder_still_has_a_complete_inventory() {
    let f = Fx::new();
    write(&f.home.join("Library/Preferences/org.gone.tool.plist"), "x");
    app(&f.roots[0].join("Editor.app"), "io.example.editor");
    write(
        &f.home.join("Library/Preferences/io.example.editor.plist"),
        "x",
    );
    let mut roots = f.open().unwrap();
    roots.user = None;
    let orphans = f
        .preview_in(&roots, Mode::Orphans, Activity::Stopped)
        .unwrap();
    assert_eq!(orphans.items.len(), 1);
    assert_eq!(orphans.items[0].name, "org.gone.tool.plist");
    let reset = Mode::Reset(f.roots[0].join("Editor.app"));
    let reset = f.preview_in(&roots, reset, Activity::Stopped).unwrap();
    assert_eq!(reset.items.len(), 1);
}
