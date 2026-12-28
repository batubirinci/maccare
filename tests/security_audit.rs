//! Read-only security audit; test doubles, fixture folders, no host queries.
#[path = "../src/tauri_commands/security/engine.rs"]
mod engine;
#[path = "../src/tauri_commands/security/inventory.rs"]
mod inventory;
use engine::*;
use std::path::Path;
struct FakePostureProbe;
impl PostureProbe for FakePostureProbe {
    fn read(&self, check: Check) -> Option<String> {
        match check {
            Check::FileVault => Some("FileVault is On.".into()),
            Check::Sip => Some("System Integrity Protection status: disabled.".into()),
            Check::Gatekeeper => None,
            Check::Firewall => Some("unknown".into()),
        }
    }
}
struct FakeSignatureVerifier;
impl SignatureVerifier for FakeSignatureVerifier {
    fn verify(&mut self, _: &Path) -> Signature {
        Signature::Developer("A23456789Z".into())
    }
}
#[test]
fn status_probes_fail_unknown_not_disabled_or_healthy() {
    let cards = posture(&FakePostureProbe);
    assert_eq!(
        cards.iter().map(|c| c.state).collect::<Vec<_>>(),
        [State::On, State::Off, State::Unknown, State::Unknown]
    );
    assert_eq!(
        parse_check(
            Check::FileVault,
            "FileVault is Off.\nEncryption in progress: 24%"
        ),
        State::Unknown
    );
    assert_eq!(
        parse_check(
            Check::Sip,
            "System Integrity Protection status: unknown (Custom Configuration)."
        ),
        State::Unknown
    );
}
#[test]
fn listener_parser_records_only_local_endpoint_and_deduplicates() {
    let (rows, skipped) = listeners(
        "p101\ncDev\nn127.0.0.1:3210\nn127.0.0.1:3210\nn[::1]:9090\np102\ncTool\nn*:4512\np102\ncTool\nn10.0.0.8:99\nnother\n",
    );
    assert_eq!(skipped, 1);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].scope, Scope::Loopback);
    assert_eq!(rows[1].scope, Scope::Loopback);
    assert_eq!(rows[2].scope, Scope::Wildcard);
    assert_eq!(rows[3].scope, Scope::Interface);
    assert!(!format!("{rows:?}").contains("10.0.0.8"));
}
#[test]
fn temp_location_outranks_valid_signature_without_querying_arbitrary_paths() {
    let mut v = FakeSignatureVerifier;
    let home = Path::new("/Users/example");
    assert_eq!(
        evaluate(
            &mut v,
            Some(Path::new("/Users/example/Downloads/Tool")),
            home
        )
        .risk,
        Risk::Attention
    );
    assert_eq!(
        evaluate(&mut v, Some(Path::new("/Applications/Tool.app")), home).risk,
        Risk::Verified
    );
    assert_eq!(
        evaluate(&mut v, Some(Path::new("Tool")), home).risk,
        Risk::Unknown
    );
}
#[test]
fn benign_cron_metadata_does_not_return_or_count_environment_values() {
    let (count, rejected) = cron_counts(
        "# sample fixture\nSHELL=/bin/sh\nLABEL = example\n15 8 * * 1-5 example-note\n@reboot example-note\nunknown line\n",
    );
    assert_eq!((count, rejected), (2, 1));
}
#[test]
fn passive_inventory_only_reads_intended_regular_metadata_under_fixture_roots() {
    use cap_std::{ambient_authority, fs::Dir};
    use std::fs;
    let root = tempfile::tempdir().unwrap();
    let home = root.path().join("fixture");
    fs::create_dir_all(home.join("Library/Application Support/Google/Chrome/Default/Extensions/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1_0")).unwrap();
    fs::write(
        home.join(".zshrc"),
        "# example\nexport PRIVATE_TOKEN=demo-only-never-return\n",
    )
    .unwrap();
    fs::write(home.join("Library/Application Support/Google/Chrome/Default/Extensions/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/1_0/manifest.json"),
       r#"{"manifest_version":3,"name":"Fixture extension","version":"1.0","permissions":["tabs"],"host_permissions":["<all_urls>"],"private":"demo-only-never-return"}"#).unwrap();
    let anchor = Dir::open_ambient_dir(&home, ambient_authority()).unwrap();
    let result = inventory::inventory(
        &inventory::Roots {
            home: &home,
            home_dir: &anchor,
            lib: None,
            systemlib: None,
            scope: &|_: &Path| true,
        },
        &mut FakeSignatureVerifier,
        &mut |_| true,
    );
    let json = serde_json::to_string(&result).unwrap();
    assert!(json.contains("Fixture extension") && json.contains("tabs") && json.contains("zshrc"));
    assert!(!json.contains("demo-only-never-return") && !json.contains("PRIVATE_TOKEN"));
    assert!(home.join(".zshrc").is_file());
}

#[test]
fn every_attestation_has_a_distinct_evidence_semantic() {
    #[derive(Clone)]
    struct One(Signature);
    impl SignatureVerifier for One {
        fn verify(&mut self, _: &Path) -> Signature {
            self.0.clone()
        }
    }
    for (s, expected) in [
        (Signature::Apple, Risk::Apple),
        (Signature::Developer("AB12345678".into()), Risk::Verified),
        (Signature::AdHoc, Risk::Review),
        (Signature::Unsigned, Risk::Review),
        (Signature::Broken, Risk::Attention),
        (Signature::Unknown, Risk::Unknown),
    ] {
        assert_eq!(
            evaluate(
                &mut One(s),
                Some(Path::new("/Applications/Fixture.app")),
                Path::new("/Users/example")
            )
            .risk,
            expected
        );
    }
}
#[test]
fn safe_fixture_mixed_state_is_unknown_not_mislabeled_disabled() {
    for s in [
        "",
        "FileVault is On.\nDecryption in progress",
        "status temporarily unavailable",
    ] {
        assert_eq!(parse_check(Check::FileVault, s), State::Unknown);
    }
    assert_eq!(
        parse_check(Check::Firewall, "Firewall is enabled. (State = 1)"),
        State::On
    );
    assert_eq!(
        parse_check(Check::Gatekeeper, "assessments disabled"),
        State::Off
    );
}
#[test]
fn excluded_fixture_paths_never_read_or_shown() {
    use cap_std::{ambient_authority, fs::Dir};
    use inventory::{Roots, inventory};
    use std::fs;
    let t = tempfile::tempdir().unwrap();
    let home = t.path();
    let folder = home.join("Library/Application Support/Firefox/Profiles/alpha");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("extensions.json"),r#"{"addons":[{"type":"extension","id":"example-fixture@test.invalid","defaultLocale":{"name":"Profile Fixture"},"version":"1","userPermissions":{"permissions":["tabs"]}}]}"#).unwrap();
    fs::write(home.join(".bashrc"), "fixture only").unwrap();
    let open = Dir::open_ambient_dir(home, ambient_authority()).unwrap();
    let exclusion = home.join("Library/Application Support/Firefox");
    let r = inventory(
        &Roots {
            home,
            home_dir: &open,
            lib: None,
            systemlib: None,
            scope: &|p: &Path| {
                !p.starts_with(&exclusion) && p.file_name().is_none_or(|n| n != ".bashrc")
            },
        },
        &mut FakeSignatureVerifier,
        &mut |_| true,
    );
    assert_eq!(r.excluded, 2);
    assert!(r.entries.is_empty());
}
#[test]
fn routine_firefox_and_launch_plist_fixtures_get_correct_group_and_signature() {
    use cap_std::{ambient_authority, fs::Dir};
    use std::fs;
    let t = tempfile::tempdir().unwrap();
    let home = t.path();
    let profile = home.join("Library/Application Support/Firefox/Profiles/alpha");
    fs::create_dir_all(&profile).unwrap();
    fs::write(profile.join("extensions.json"),r#"{"addons":[{"type":"extension","id":"example-fixture@test.invalid","defaultLocale":{"name":"Example"},"version":"2","userPermissions":{"permissions":["tabs"],"origins":["<all_urls>"]}}]}"#).unwrap();
    let launch = home.join("Library/LaunchAgents");
    fs::create_dir_all(&launch).unwrap();
    let mut d = plist::Dictionary::new();
    d.insert("Label".to_string(), "example.fixture".into());
    d.insert("Program".to_string(), "/Applications/Fixture.app".into());
    plist::to_file_xml(launch.join("fixture.plist"), &d).unwrap();
    let open = Dir::open_ambient_dir(home, ambient_authority()).unwrap();
    let r = inventory::inventory(
        &inventory::Roots {
            home,
            home_dir: &open,
            lib: None,
            systemlib: None,
            scope: &|_: &Path| true,
        },
        &mut FakeSignatureVerifier,
        &mut |_| true,
    );
    let ff = r.entries.iter().find(|e| e.name == "Example").unwrap();
    assert_eq!(ff.group, "Firefox · yerel kayıt");
    assert_eq!(ff.risk, Risk::Review);
    assert!(ff.note.contains("tüm siteler"));
    let ag = r
        .entries
        .iter()
        .find(|e| e.name == "example.fixture")
        .unwrap();
    assert_eq!(ag.risk, Risk::Verified);
}
#[test]
fn absent_and_unreadable_schedules_are_not_treated_as_new_cron_jobs() {
    for t in [
        "",
        "# no entries\n",
        "MAILTO = a@invalid.test",
        "ENV=example text",
    ] {
        assert_eq!(cron_counts(t), (0, 0));
    }
    assert_eq!(cron_counts("not a job"), (0, 1));
}
#[test]
fn annotations_keep_localized_text_but_drop_invisible_control_characters() {
    assert_eq!(short_label("Örnek\t\n– Firma"), "Örnek– Firma");
    assert_eq!(short_label(&"a".repeat(400)).len(), 160);
}
#[test]
fn cancel_before_first_read_returns_no_inventory() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    std::fs::write(h.join(".zshrc"), "example").unwrap();
    let d = cap_std::fs::Dir::open_ambient_dir(h, cap_std::ambient_authority()).unwrap();
    let r = inventory::inventory(
        &inventory::Roots {
            home: h,
            home_dir: &d,
            lib: None,
            systemlib: None,
            scope: &|_: &Path| true,
        },
        &mut FakeSignatureVerifier,
        &mut |_| false,
    );
    assert!(r.limited && r.entries.is_empty());
}

#[path = "../src/scanner/bundle_identity.rs"]
mod bundle_identity;
#[test]
fn only_ascii_normalized_bundle_identities_are_eligible() {
    assert_eq!(
        bundle_identity::normalize_bundle_id("org.Example.Fixture").as_deref(),
        Some("org.example.fixture")
    );
    for id in ["", "sample", "Örnek.Uygulama", "com.apple.sample"] {
        assert!(bundle_identity::normalize_bundle_id(id).is_none());
    }
}

#[test]
fn localized_extension_name_and_optional_permissions_are_explicit() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    let rel = "Library/Application Support/Firefox/Profiles/default/extensions/mock-addon";
    let dir = h.join(rel);
    std::fs::create_dir_all(dir.join("_locales/tr")).unwrap();
    std::fs::write(dir.join("manifest.json"),r#"{"manifest_version":3,"name":"__MSG_title__","version":"3","default_locale":"tr","optional_permissions":["history"]}"#).unwrap();
    std::fs::write(dir.join("_locales/tr/messages.json"),r#"{"title":{"message":"Yerel örnek eklenti"},"other":{"message":"DO_NOT_RENDER_UNUSED_MESSAGE"}}"#).unwrap();
    let anchor = cap_std::fs::Dir::open_ambient_dir(h, cap_std::ambient_authority()).unwrap();
    let r = inventory::inventory(
        &inventory::Roots {
            home: h,
            home_dir: &anchor,
            lib: None,
            systemlib: None,
            scope: &|_: &Path| true,
        },
        &mut FakeSignatureVerifier,
        &mut |_| true,
    );
    assert_eq!(r.entries.len(), 1);
    assert_eq!(r.entries[0].name, "Yerel örnek eklenti");
    assert_eq!(r.entries[0].risk, Risk::Review);
    assert!(r.entries[0].note.contains("İsteğe bağlı") && r.entries[0].note.contains("history"));
    assert!(
        !serde_json::to_string(&r)
            .unwrap()
            .contains("DO_NOT_RENDER_UNUSED_MESSAGE")
    );
}
#[test]
fn oversized_profile_is_reported_as_skipped_not_read() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path();
    std::fs::write(h.join(".zprofile"), vec![b' '; 129 * 1024]).unwrap();
    let d = cap_std::fs::Dir::open_ambient_dir(h, cap_std::ambient_authority()).unwrap();
    let r = inventory::inventory(
        &inventory::Roots {
            home: h,
            home_dir: &d,
            lib: Some(&d),
            systemlib: Some(&d),
            scope: &|_: &Path| true,
        },
        &mut FakeSignatureVerifier,
        &mut |_| true,
    );
    assert_eq!(r.skipped, 1);
    assert!(r.entries.is_empty());
}

#[test]
fn auth_rule_observation_describes_only_fields_actually_seen() {
    let mut d = plist::Dictionary::new();
    d.insert("class".into(), "user".into());
    d.insert("group".into(), "admin".into());
    d.insert("shared".into(), false.into());
    d.insert("authenticate-user".into(), true.into());
    let mut bytes = Vec::new();
    plist::to_writer_xml(&mut bytes, &d).unwrap();
    assert!(rule_summary(&bytes).contains("Tüm kuralın geçerliliği sınanmadı"));
    assert_eq!(rule_summary(b""), "Okunamadı.");
}
