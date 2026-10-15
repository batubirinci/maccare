//! LaunchAgent aç/kapa: yalnız sahte `Launchctl`; gerçek launchd'ye dokunulmaz.
#![allow(dead_code)]
#[path = "../src/model.rs"]
mod model;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/startup.rs"]
mod startup;

use std::io;

#[derive(Default)]
struct FakeLaunchctl(Vec<Vec<String>>);
struct FailingLaunchctl(&'static str);
impl startup::Launchctl for FailingLaunchctl {
    fn run(&mut self, _args: &[&str]) -> io::Result<String> {
        Err(io::Error::other(self.0))
    }
}
impl startup::Launchctl for FakeLaunchctl {
    fn run(&mut self, args: &[&str]) -> io::Result<String> {
        self.0
            .push(args.iter().map(|arg| (*arg).to_owned()).collect());
        Ok(String::new())
    }
}

fn agent(dir: &std::path::Path, label: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(
        dir.join(format!("{label}.plist")),
        format!(r#"<?xml version="1.0"?><plist version="1.0"><dict><key>Label</key><string>{label}</string><key>RunAtLoad</key><true/></dict></plist>"#),
    )
    .unwrap();
}

#[test]
fn parse_disabled_accepts_both_formats() {
    let output = "disabled services = {\n\t\"com.a\" => disabled\n\t\"com.b\" => enabled\n\t\"com.c\" => true\n}\n";
    let set = startup::parse_disabled(output);
    assert!(set.contains("com.a") && set.contains("com.c") && !set.contains("com.b"));

    let real =
        "disabled services = {\n\tcom.vendor.bare => disabled\n\t\"com.vendor.q\" => enabled\n}\n";
    let set = startup::parse_disabled(real);
    assert!(set.contains("com.vendor.bare") && !set.contains("com.vendor.q"));
    assert!(!set.iter().any(|label| label.contains("disabled services")));
}

#[test]
fn toggles_only_known_non_apple_user_agents() {
    let guard = tempfile::tempdir().unwrap();
    let dir = guard.path().canonicalize().unwrap().join("LaunchAgents");
    agent(&dir, "com.vendor.updater");
    agent(&dir, "com.apple.sneaky");
    let inventory = startup::scan_directory(&dir, "Kullanıcı LaunchAgents");
    let mut ctl = FakeLaunchctl::default();

    startup::set_agent_enabled(&inventory, 501, "com.vendor.updater", false, &mut ctl).unwrap();
    assert_eq!(
        ctl.0,
        vec![vec![
            "disable".to_string(),
            "gui/501/com.vendor.updater".to_string()
        ]]
    );

    for label in ["com.apple.sneaky", "com.unknown", "bad label;rm"] {
        assert!(
            startup::set_agent_enabled(&inventory, 501, label, false, &mut ctl).is_err(),
            "{label}"
        );
    }
    assert_eq!(
        ctl.0.len(),
        1,
        "reddedilen etiketler launchctl'e ulaşmamalı"
    );
}

#[test]
fn daemons_and_macos_items_are_not_toggleable() {
    let guard = tempfile::tempdir().unwrap();
    let dir = guard.path().canonicalize().unwrap().join("d");
    agent(&dir, "com.vendor.daemon");
    for category in [
        "Sistem LaunchDaemons",
        "macOS LaunchAgents",
        "macOS LaunchDaemons",
    ] {
        let inventory = startup::scan_directory(&dir, category);
        let mut ctl = FakeLaunchctl::default();
        assert!(
            startup::set_agent_enabled(&inventory, 501, "com.vendor.daemon", true, &mut ctl)
                .is_err(),
            "{category}"
        );
        assert!(ctl.0.is_empty());
    }
    let inventory = startup::scan_directory(&dir, "Sistem LaunchAgents");
    let mut ctl = FakeLaunchctl::default();
    startup::set_agent_enabled(&inventory, 501, "com.vendor.daemon", true, &mut ctl).unwrap();
    assert_eq!(ctl.0[0][0], "enable");
}

fn user_inventory(labels: &[&str]) -> (tempfile::TempDir, startup::StartupInventory) {
    let guard = tempfile::tempdir().unwrap();
    let dir = guard.path().canonicalize().unwrap().join("LaunchAgents");
    for label in labels {
        // Dosya adında '/' olamaz; Label yine de plist içinde taşınır.
        let file = label.replace('/', "_");
        agent(&dir, &file);
        std::fs::write(
            dir.join(format!("{file}.plist")),
            format!(r#"<?xml version="1.0"?><plist version="1.0"><dict><key>Label</key><string>{label}</string></dict></plist>"#),
        )
        .unwrap();
    }
    let inventory = startup::scan_directory(&dir, "Kullanıcı LaunchAgents");
    (guard, inventory)
}

#[test]
fn enable_passes_enable_arguments() {
    let (_guard, inventory) = user_inventory(&["com.vendor.updater"]);
    let mut ctl = FakeLaunchctl::default();
    startup::set_agent_enabled(&inventory, 501, "com.vendor.updater", true, &mut ctl).unwrap();
    assert_eq!(
        ctl.0,
        vec![vec![
            "enable".to_string(),
            "gui/501/com.vendor.updater".to_string()
        ]]
    );
}

#[test]
fn label_shared_with_apple_item_is_rejected() {
    let (_g1, mut inventory) = user_inventory(&["com.openssh.ssh-agent"]);
    let guard = tempfile::tempdir().unwrap();
    let dir = guard.path().canonicalize().unwrap().join("macos");
    agent(&dir, "com.openssh.ssh-agent");
    let mut system = startup::scan_directory(&dir, "macOS LaunchAgents");
    inventory.entries.append(&mut system.entries);

    let mut ctl = FakeLaunchctl::default();
    assert!(
        startup::set_agent_enabled(&inventory, 501, "com.openssh.ssh-agent", false, &mut ctl)
            .is_err()
    );
    assert!(ctl.0.is_empty());
    assert!(
        inventory
            .entries
            .iter()
            .all(|entry| !startup::can_toggle(&inventory, entry))
    );
}

#[test]
fn label_validity_allows_at_and_plus_but_not_slash() {
    let (_guard, inventory) = user_inventory(&["homebrew.mxcl.postgresql@15", "a/b", "-dash"]);
    let mut ctl = FakeLaunchctl::default();
    startup::set_agent_enabled(
        &inventory,
        501,
        "homebrew.mxcl.postgresql@15",
        false,
        &mut ctl,
    )
    .unwrap();
    assert_eq!(
        ctl.0,
        vec![vec![
            "disable".to_string(),
            "gui/501/homebrew.mxcl.postgresql@15".to_string()
        ]]
    );
    for label in ["a/b", "-dash"] {
        assert!(
            inventory.entries.iter().any(|entry| entry.label == label),
            "{label} envanterde olmalı"
        );
        assert!(
            startup::set_agent_enabled(&inventory, 501, label, false, &mut ctl).is_err(),
            "{label}"
        );
    }
    assert_eq!(ctl.0.len(), 1);
}

#[test]
fn launchctl_failure_has_turkish_prefix() {
    let (_guard, inventory) = user_inventory(&["com.vendor.updater"]);
    let error = startup::set_agent_enabled(
        &inventory,
        501,
        "com.vendor.updater",
        false,
        &mut FailingLaunchctl("Boot-out failed: 5"),
    )
    .unwrap_err();
    assert_eq!(
        error.to_string(),
        "launchctl komutu başarısız oldu: Boot-out failed: 5"
    );
    let error = startup::set_agent_enabled(
        &inventory,
        501,
        "com.vendor.updater",
        false,
        &mut FailingLaunchctl(""),
    )
    .unwrap_err();
    assert_eq!(error.to_string(), "launchctl komutu başarısız oldu");
}
