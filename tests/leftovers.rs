#[allow(dead_code)]
#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[allow(dead_code)]
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;
#[allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
#[allow(dead_code)]
#[path = "../src/motion.rs"]
mod motion;
#[allow(dead_code)]
#[path = "../src/persistence.rs"]
mod persistence;
#[allow(dead_code)]
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[allow(dead_code)]
#[path = "../src/startup.rs"]
mod startup;
#[allow(dead_code)]
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[allow(dead_code)]
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[allow(dead_code)]
#[path = "../src/theme.rs"]
mod theme;

use tauri_commands::apps as apps_cmd;

/// `LEFTOVERS` is one global scan slot; tests that scan must not interleave.
static SERIAL: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn write(path: &std::path::Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn app_at(app: &std::path::Path, bundle_id: &str, name: &str) -> String {
    write(
        &app.join("Contents/Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{bundle_id}</string>
<key>CFBundleName</key><string>{name}</string>
</dict></plist>"#
        )
        .as_bytes(),
    );
    app.display().to_string()
}

fn fake_app(home: &std::path::Path) -> String {
    app_at(
        &home.join("Applications/Foo Bar.app"),
        "com.vendor.FooBar",
        "Foo Bar",
    )
}

/// Never enumerate the runner's installed apps to decide a fixture's owner.
fn fixture_roots(home: &std::path::Path) -> [apps_cmd::AppScanRoot; 2] {
    [
        apps_cmd::AppScanRoot {
            path: home.join("Fixture Shared Applications"),
            source: "Shared",
        },
        apps_cmd::AppScanRoot {
            path: home.join("Applications"),
            source: "User",
        },
    ]
}

fn scan(home: &std::path::Path, app_path: &str) -> std::io::Result<apps_cmd::LeftoverScanDto> {
    apps_cmd::scan_app_leftovers_at(home, &fixture_roots(home), app_path)
}

#[test]
fn finds_and_moves_bundle_id_leftovers_only() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let app_path = fake_app(&home);
    write(
        &home.join("Library/Application Support/com.vendor.foobar/db.sqlite"),
        b"12345",
    );
    write(
        &home.join("Library/Application Support/Foo Bar/state.json"),
        b"1",
    );
    write(&home.join("Library/Caches/com.vendor.FooBar/c.bin"), b"1");
    write(
        &home.join("Library/Preferences/com.vendor.FooBar.plist"),
        b"1",
    );
    write(
        &home.join("Library/Group Containers/ABCDE12345.com.vendor.FooBar/x"),
        b"1",
    );
    write(
        &home.join("Library/Saved Application State/com.vendor.FooBar.savedState/w"),
        b"1",
    );
    write(
        &home.join("Library/Caches/com.vendor.FooBarHelper/keep.bin"),
        b"1",
    );
    write(&home.join("Library/Caches/com.apple.Safari/keep.bin"), b"1");
    write(
        &home.join("Library/Preferences/com.vendor.FooBar.beta.plist"),
        b"1",
    );
    write(
        &home.join("Library/Group Containers/com.apple.x.com.vendor.FooBar/x"),
        b"1",
    );
    std::fs::create_dir_all(home.join("Library/Logs")).unwrap();
    std::os::unix::fs::symlink(
        home.join("Library/Caches/com.vendor.FooBarHelper"),
        home.join("Library/Logs/com.vendor.FooBar"),
    )
    .unwrap();

    let shared_app = fixture_roots(&home)[0].path.join("Other Editor.app");
    app_at(&shared_app, "org.example.editor", "Other Editor");
    let scan = scan(&home, &app_path).unwrap();
    let mut paths: Vec<_> = scan.items.iter().map(|i| i.path.clone()).collect();
    paths.sort();
    assert_eq!(
        paths,
        vec![
            "~/Library/Application Support/Foo Bar",
            "~/Library/Application Support/com.vendor.foobar",
            "~/Library/Caches/com.vendor.FooBar",
            "~/Library/Group Containers/ABCDE12345.com.vendor.FooBar",
            "~/Library/Preferences/com.vendor.FooBar.plist",
            "~/Library/Saved Application State/com.vendor.FooBar.savedState",
        ],
        "symlink, benzer ad ve com.apple hariç tutulmalı"
    );

    let indexes: Vec<usize> = scan.items.iter().map(|i| i.index).collect();
    let still_installed = apps_cmd::clean_app_leftovers_at(scan.state_id, &indexes)
        .expect_err("uygulama yerindeyken kalıntı taşınmamalı");
    assert!(still_installed.to_string().contains("hâlâ yerinde"));
    assert!(home.join("Library/Caches/com.vendor.FooBar").exists());
    std::fs::rename(&app_path, home.join(".Trash/Foo Bar.app")).unwrap();
    let report = apps_cmd::clean_app_leftovers_at(scan.state_id, &indexes).unwrap();
    assert_eq!(report.moved_count, 6, "{:?}", report.issues);
    assert!(shared_app.join("Contents/Info.plist").exists());
    assert!(!home.join("Library/Caches/com.vendor.FooBar").exists());
    assert!(
        home.join("Library/Caches/com.vendor.FooBarHelper/keep.bin")
            .exists()
    );
    assert!(
        apps_cmd::clean_app_leftovers_at(scan.state_id, &indexes).is_err(),
        "durum tek kullanımlık"
    );
}

#[test]
fn another_app_with_the_same_display_name_omits_only_the_weak_row() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let owner = fake_app(&home);
    write(
        &home.join("Library/Application Support/Foo Bar/state"),
        b"weak",
    );
    write(
        &home.join("Library/Caches/com.vendor.FooBar/state"),
        b"exact",
    );

    let other = fixture_roots(&home)[0].path.join("Different Editor.app");
    app_at(&other, "org.example.different", "Foo Bar");

    let preview = scan(&home, &owner).unwrap();
    assert_eq!(
        preview
            .items
            .iter()
            .map(|row| row.path.as_str())
            .collect::<Vec<_>>(),
        vec!["~/Library/Caches/com.vendor.FooBar"],
    );
    assert!(
        preview
            .issues
            .iter()
            .any(|issue| issue.contains("Sahibi tek bir"))
    );
    assert!(
        home.join("Library/Application Support/Foo Bar/state")
            .is_file()
    );
}

#[test]
fn apple_bundles_yield_no_leftovers() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let app = home.join("Applications/Notes.app");
    write(
        &app.join("Contents/Info.plist"),
        br#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.apple.Notes</string></dict></plist>"#,
    );
    write(&home.join("Library/Caches/com.apple.Notes/x"), b"1");
    let scan = scan(&home, &app.display().to_string()).unwrap();
    assert!(scan.items.is_empty());
}

#[test]
fn malformed_or_apple_bundle_ids_yield_no_leftovers() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    write(
        &home.join("Library/Preferences/com.apple.finder.plist"),
        b"1",
    );
    write(&home.join("Library/Application Support/Google/x"), b"1");
    write(&home.join("Library/Caches/com/x"), b"1");
    write(&home.join("Library/Caches/a/x"), b"1");
    write(&home.join("Library/Caches/google/x"), b"1");
    write(&home.join("Library/Caches/com.apple/x"), b"1");
    for (index, bundle_id) in ["com.apple", "com", "a", "google", "com..x", "com.ex_ample"]
        .into_iter()
        .enumerate()
    {
        let app = app_at(
            &home.join(format!("Applications/App{index}.app")),
            bundle_id,
            "Google",
        );
        let result = scan(&home, &app).unwrap();
        assert!(result.items.is_empty(), "{bundle_id}: {:?}", result.items);
    }
}

#[test]
fn common_vendor_names_never_match_by_name() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    write(&home.join("Library/Application Support/zoom/x"), b"1");
    write(
        &home.join("Library/Application Support/us.zoom.xos/x"),
        b"1",
    );
    let app = app_at(
        &home.join("Applications/zoom.us.app"),
        "us.zoom.xos",
        "Zoom",
    );
    let paths: Vec<_> = scan(&home, &app)
        .unwrap()
        .items
        .into_iter()
        .map(|item| item.path)
        .collect();
    assert_eq!(paths, vec!["~/Library/Application Support/us.zoom.xos"]);
}

fn sorted_paths(home: &std::path::Path, app: &str) -> Vec<String> {
    let mut paths: Vec<_> = scan(home, app)
        .unwrap()
        .items
        .into_iter()
        .map(|item| item.path)
        .collect();
    paths.sort();
    paths
}

/// CCleaner `CommonAppScout.getPrivateLoginItems` also matches the bundle ids
/// of login-item helpers embedded in the app (notes/audit/ccleaner-kalinti-rea.md).
#[test]
fn embedded_login_item_helper_ids_are_matched() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let app_path = fake_app(&home);
    let login_items = std::path::Path::new(&app_path).join("Contents/Library/LoginItems");
    app_at(
        &login_items.join("FooBar Helper.app"),
        "com.vendor.FooBar.Helper",
        "FooBar Helper",
    );
    app_at(
        &login_items.join("Sneaky.app"),
        "com.apple.Sneaky",
        "Sneaky",
    );
    write(
        &home.join("Library/Caches/com.vendor.foobar.helper/c.bin"),
        b"1",
    );
    write(
        &home.join("Library/Preferences/com.vendor.FooBar.Helper.plist"),
        b"1",
    );
    write(&home.join("Library/Caches/com.apple.Sneaky/keep.bin"), b"1");

    assert_eq!(
        sorted_paths(&home, &app_path),
        vec![
            "~/Library/Caches/com.vendor.foobar.helper",
            "~/Library/Preferences/com.vendor.FooBar.Helper.plist",
        ],
        "yardımcı kimlikleri eşleşmeli, Apple yardımcıları atlanmalı"
    );
}

/// CCleaner ties launchd jobs to an app by where their program lives, not by
/// the plist's file name.
#[test]
fn launch_agents_running_from_the_app_are_matched() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let app_path = fake_app(&home);
    let agent = |file: &str, program_key: &str, program: &str| {
        let value = if program_key == "ProgramArguments" {
            format!("<array><string>{program}</string><string>--run</string></array>")
        } else {
            format!("<string>{program}</string>")
        };
        write(
            &home.join("Library/LaunchAgents").join(file),
            format!(
                r#"<?xml version="1.0"?><plist version="1.0"><dict><key>Label</key><string>{file}</string><key>{program_key}</key>{value}</dict></plist>"#
            )
            .as_bytes(),
        );
    };
    agent(
        "org.thirdparty.updater.plist",
        "Program",
        &format!("{app_path}/Contents/MacOS/updater"),
    );
    agent(
        "net.other.daemon.plist",
        "ProgramArguments",
        &format!("{app_path}/Contents/Resources/daemon"),
    );
    agent("org.unrelated.tool.plist", "Program", "/usr/local/bin/tool");
    agent(
        "org.escape.plist",
        "Program",
        &format!("{app_path}/../../../usr/bin/evil"),
    );

    assert_eq!(
        sorted_paths(&home, &app_path),
        vec![
            "~/Library/LaunchAgents/net.other.daemon.plist",
            "~/Library/LaunchAgents/org.thirdparty.updater.plist",
        ],
        "programı uygulama içinde olan plist'ler eşleşmeli; '..' içeren yol reddedilmeli"
    );
}

#[test]
fn duplicate_indexes_are_rejected() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let app_path = fake_app(&home);
    write(&home.join("Library/Caches/com.vendor.FooBar/c.bin"), b"1");
    let result = scan(&home, &app_path).unwrap();
    std::fs::remove_dir_all(&app_path).unwrap();
    assert!(apps_cmd::clean_app_leftovers_at(result.state_id, &[0, 0]).is_err());
    assert!(home.join("Library/Caches/com.vendor.FooBar/c.bin").exists());
}

#[test]
fn oversized_info_plist_is_rejected() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let app = home.join("Applications/Big.app");
    let mut plist = String::from(
        r#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.vendor.big</string></dict></plist><!-- "#,
    );
    plist.push_str(&" ".repeat(1024 * 1024));
    plist.push_str(" -->");
    write(&app.join("Contents/Info.plist"), plist.as_bytes());
    let error = scan(&home, &app.display().to_string()).unwrap_err();
    assert!(error.to_string().contains("çok büyük"), "{error}");
}

#[test]
fn app_paths_outside_a_root_or_nested_are_rejected() {
    let _serial = serial();
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    app_at(&home.join("x/Foo.app"), "com.vendor.foo", "Foo");
    app_at(&home.join("Other/Foo.app"), "com.vendor.foo", "Foo");
    app_at(
        &home.join("Applications/A.app/B.app"),
        "com.vendor.foo",
        "Foo",
    );
    let applications = home.join("Applications");
    for path in [
        format!("{}/../x/Foo.app", applications.display()),
        format!("{}/A.app/B.app", applications.display()),
        home.join("Other/Foo.app").display().to_string(),
        "Applications/A.app".to_owned(),
    ] {
        assert!(scan(&home, &path).is_err(), "{path} kabul edilmemeli");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn lifecycle_reset_uses_real_exclusive_trash_and_revalidates_before_writing() {
    use scanner::orphans::{Activity, Mode};
    use std::sync::atomic::AtomicBool;
    use tauri_commands::lifecycle::{Context, preview_at, trash_at};
    let _guard = serial();
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let roots = [
        home.join("Fixture Shared"),
        home.join("Applications"),
        home.join("Fixture System"),
    ];
    for p in &roots {
        std::fs::create_dir(p).unwrap();
    }
    std::fs::create_dir(home.join(".Trash")).unwrap();
    let target = roots[1].join("Editor.app");
    app_at(&target, "io.example.editor", "Editor");
    let pref = home.join("Library/Preferences/io.example.editor.plist");
    write(&pref, b"fixture preference");
    let cat = home.join("Library/Application Support/io.example.editor/document");
    write(&cat, b"user document");
    let flag = AtomicBool::new(false);
    let process = std::cell::Cell::new(Activity::Stopped);
    let activity = |_: &std::path::Path| process.get();
    let ctx = Context {
        home: &home,
        roots,
        links: scanner::orphans::SystemLinks::native(),
        activity: &activity,
    };
    let preview = || preview_at(&ctx, Mode::Reset(target.clone()), &flag, &|_| {}).unwrap();
    let transfer = |id, yes| trash_at(&ctx, id, &[0], "reset", yes, &flag, &|_| {});
    let r = preview();
    assert_eq!(r.items.len(), 1);
    assert!(transfer(r.state_id, false).is_err());
    process.set(Activity::Running);
    assert!(transfer(r.state_id, true).is_err());
    assert!(pref.exists());
    process.set(Activity::Stopped);
    // The user protects an item after previewing it. Newly added protection wins.
    let r = preview();
    let store = persistence::LocalStore::for_home(&home).unwrap();
    let mut settings = persistence::Preferences {
        excluded_paths: vec!["~/Library/Preferences/io.example.editor.plist".into()],
        ..Default::default()
    };
    store.save_preferences(&settings).unwrap();
    assert!(transfer(r.state_id, true).is_err());
    assert!(pref.exists());
    settings.excluded_paths.clear();
    store.save_preferences(&settings).unwrap();
    let r = preview();
    let report = transfer(r.state_id, true).unwrap();
    assert_eq!((report.moved_count, report.failed_count), (1, 0));
    assert!(transfer(r.state_id, true).is_err());
    assert!(!pref.exists());
    assert!(cat.exists());
    assert!(target.join("Contents/Info.plist").exists());
    assert_eq!(std::fs::read_dir(home.join(".Trash")).unwrap().count(), 1);
}

/// Testin kendi kullanıcısı ve klasörü root ile `/System` yerine geçer.
fn fixture_links(home: &std::path::Path) -> scanner::orphans::SystemLinks {
    scanner::orphans::SystemLinks {
        // SAFETY: `geteuid` ön koşulsuzdur ve başarısız olmaz.
        owner: unsafe { libc::geteuid() },
        tree: home.join("Fixture System"),
    }
}

/// Güncel macOS'te `/Applications/Safari.app` bir bağlantıdır ve `~/Applications` çoğunlukla yoktur;
/// envanter bunlarla da tamdır. Diğer iki kök ve okunamayan `~/Applications` yine durdurur.
#[test]
fn orphan_scan_works_on_a_normal_mac_and_still_fails_closed() {
    use scanner::orphans::{Activity, Mode};
    use std::{os::unix::fs::PermissionsExt, sync::atomic::AtomicBool};
    use tauri_commands::lifecycle::{Context, preview_at};
    let _serial = serial();
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    let [shared, user, system] =
        ["Fixture Shared", "Applications", "Fixture System"].map(|name| home.join(name));
    std::fs::create_dir(&shared).unwrap();
    app_at(
        &system.join("Cryptexes/Safari.app"),
        "com.apple.Safari",
        "Safari",
    );
    std::os::unix::fs::symlink(
        system.join("Cryptexes/Safari.app"),
        shared.join("Safari.app"),
    )
    .unwrap();
    write(
        &home.join("Library/Preferences/org.gone.tool.plist"),
        b"fixture preference",
    );
    let flag = AtomicBool::new(false);
    let activity = |_: &std::path::Path| Activity::Stopped;
    let preview = || {
        let context = Context {
            home: &home,
            roots: [shared.clone(), user.clone(), system.clone()],
            links: fixture_links(&home),
            activity: &activity,
        };
        preview_at(&context, Mode::Orphans, &flag, &|_| {})
    };

    let scan = preview().unwrap();
    assert_eq!(scan.items.len(), 1, "{:?}", scan.issues);
    assert!(scan.items[0].path.ends_with("org.gone.tool.plist"));

    std::fs::create_dir(&user).unwrap();
    std::fs::set_permissions(&user, std::fs::Permissions::from_mode(0o000)).unwrap();
    let unreadable = preview();
    std::fs::set_permissions(&user, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(unreadable.is_err(), "okunamayan klasör boş sayılmaz");
    for root in [&shared, &system] {
        let held = root.with_extension("held");
        std::fs::rename(root, &held).unwrap();
        assert!(
            preview().is_err(),
            "{} olmadan envanter eksik",
            root.display()
        );
        std::fs::rename(&held, root).unwrap();
    }
    assert!(preview().is_ok());
}

/// Safari bağlantısı, adla eşleşen kalıntıları kaldırma ekranından düşürüyordu.
#[test]
fn the_safari_link_does_not_hide_leftovers_matched_by_name() {
    use std::os::unix::fs::symlink;
    let _serial = serial();
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path().canonicalize().unwrap();
    std::fs::create_dir(home.join(".Trash")).unwrap();
    let app_path = fake_app(&home);
    let leftover = home.join("Library/Application Support/Foo Bar/veri.sqlite");
    write(&leftover, b"fixture data");
    let roots = fixture_roots(&home);
    let shared = &roots[0].path;
    std::fs::create_dir(shared).unwrap();
    let safari = home.join("Fixture System/Cryptexes/Safari.app");
    app_at(&safari, "com.apple.Safari", "Safari");
    symlink(&safari, shared.join("Safari.app")).unwrap();
    let scan = |links: &scanner::orphans::SystemLinks| {
        apps_cmd::scan_app_leftovers_in(&home, &roots, &roots, links, &app_path).unwrap()
    };
    let links = fixture_links(&home);

    // Başkasının bağlantısı ve sistem dışına çıkan bağlantı sahipliği yine belirsiz bırakır.
    let mut foreign = links.clone();
    foreign.owner += 1;
    assert!(scan(&foreign).items.is_empty());
    let outside = shared.join("Disari.app");
    symlink(&app_path, &outside).unwrap();
    assert!(scan(&links).items.is_empty());
    std::fs::remove_file(&outside).unwrap();
    // Apple'ın bağlantısı kalıntıyla aynı adı taşıyorsa veri Apple'ınki olabilir.
    let same_name = shared.join("FOO BAR.app");
    symlink(&safari, &same_name).unwrap();
    assert!(scan(&links).items.is_empty());
    std::fs::remove_file(&same_name).unwrap();

    let found = scan(&links);
    assert_eq!(found.items.len(), 1, "{:?}", found.issues);
    assert!(found.issues.is_empty(), "{:?}", found.issues);
    std::fs::remove_dir_all(&app_path).unwrap();
    let report = apps_cmd::clean_app_leftovers_at(found.state_id, &[0]).unwrap();
    assert_eq!(
        (report.moved_count, report.failed_count),
        (1, 0),
        "{report:?}"
    );
    assert!(!leftover.exists());
}
