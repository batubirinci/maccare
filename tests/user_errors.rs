//! Kullanıcıya giden hata metni katmanı (`tauri_commands::describe_error`): işletim sistemi
//! hataları ve kaynaktaki İngilizce sabit iletiler Türkçe, eyleme yönelik cümleye çevrilir.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[allow(dead_code)]
#[path = "../src/eraser.rs"]
mod eraser;
#[allow(dead_code)]
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/startup.rs"]
mod startup;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use std::io;

use tauri_commands::{describe_error, describe_text};

const SCANNER_MOD: &str = include_str!("../src/scanner/mod.rs");
const SCANNER_SELECTED: &str = include_str!("../src/scanner/selected.rs");
const SOURCES: &[(&str, &str)] = &[
    ("cleanup.rs", include_str!("../src/cleanup.rs")),
    ("startup.rs", include_str!("../src/startup.rs")),
    ("scanner/apps.rs", include_str!("../src/scanner/apps.rs")),
    (
        "scanner/duplicates.rs",
        include_str!("../src/scanner/duplicates.rs"),
    ),
    ("scanner/mod.rs", SCANNER_MOD),
    ("scanner/selected.rs", SCANNER_SELECTED),
    (
        "scanner/trash_probe.rs",
        include_str!("../src/scanner/trash_probe.rs"),
    ),
];

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}

#[test]
fn operating_system_errors_become_turkish_sentences() {
    for (code, needle) in [
        (libc::ENOENT, "bulunamadı"),
        (libc::EACCES, "izin"),
        (libc::EPERM, "izin"),
        (libc::ENOSPC, "disk dolu"),
        (libc::EROFS, "salt okunur"),
        (libc::EEXIST, "zaten var"),
    ] {
        let text = describe_error(&io::Error::from_raw_os_error(code));
        assert!(text.contains(needle), "errno {code}: {text}");
        assert!(!text.contains("os error"), "errno {code}: {text}");
    }
}

#[test]
fn an_unknown_operating_system_error_keeps_only_its_code() {
    let text = describe_error(&io::Error::from_raw_os_error(9999));
    assert!(text.contains("kod 9999"), "{text}");
    assert!(!text.contains("os error"), "{text}");
}

#[test]
fn known_english_messages_are_translated_with_the_next_step() {
    for (english, needle) in [
        (
            "scan root changed since scan",
            "tarama klasörü taramadan sonra değişti",
        ),
        ("candidate changed since scan", "taramadan sonra değişti"),
        (
            "candidate changed to a non-regular file",
            "normal bir dosya olmaktan çıktı",
        ),
        (
            "selected file changed since scan",
            "taramadan sonra değişti",
        ),
        ("Trash changed during move", "Çöp Sepeti"),
        ("a path led outside of the filesystem", "dışına çıktı"),
        (
            "native recycle reddedildi: Operation not permitted",
            "Finder yöntemi reddedildi",
        ),
        (
            "selected folder is on another device; analysis only",
            "yalnız analiz",
        ),
    ] {
        let text = describe_error(&invalid(english));
        assert!(text.contains(needle), "{english} → {text}");
        assert!(
            !text.contains("changed since")
                && !text.contains("non-regular")
                && !text.contains("led outside")
                && !text.contains("native recycle")
                && !text.contains("analysis only"),
            "{english} → {text}"
        );
    }
}

#[test]
fn composed_messages_translate_each_known_part() {
    let text = describe_error(&io::Error::other(
        "Trash changed during move; restored to source",
    ));
    assert!(text.contains("Çöp Sepeti"), "{text}");
    assert!(
        !text.contains("restored to source") && !text.contains("Trash changed"),
        "{text}"
    );
}

#[test]
fn stringified_os_errors_are_translated_in_place() {
    // Temizlik katmanı hataları metne çevirip döndürür: "<açıklama> (os error N)".
    let text = describe_text("No such file or directory (os error 2)");
    assert!(
        text.contains("bulunamadı") && !text.contains("os error"),
        "{text}"
    );
    let text = describe_text("a/b.bin: Permission denied (os error 13)");
    assert!(text.starts_with("a/b.bin: "), "yol korunur: {text}");
    assert!(
        text.contains("izin") && !text.contains("Permission denied"),
        "{text}"
    );
    let text = describe_text("Trash changed during move; restored to source");
    assert!(
        text.contains("Çöp Sepeti") && text.contains("geri konuldu"),
        "{text}"
    );
}

#[test]
fn turkish_messages_pass_through_unchanged() {
    let message = "Çöp Sepeti'ne yazılamıyor (~/.Trash izinleri).";
    assert_eq!(describe_error(&io::Error::other(message)), message);
}

/// Kaynak kayması koruması: `invalid("…")` ile üretilen her İngilizce sabit çevrilmeli;
/// yeni bir sabit eklenip tabloya girmezse kullanıcıya ham İngilizce gider.
#[test]
fn every_scanner_invalid_literal_has_a_translation() {
    let mut checked = 0;
    for source in [SCANNER_MOD, SCANNER_SELECTED] {
        for part in source.split("invalid(\"").skip(1) {
            let literal = &part[..part.find("\")").expect("kapanan tırnak")];
            let english = literal.is_ascii();
            if !english {
                continue;
            }
            checked += 1;
            let text = describe_error(&invalid(literal));
            assert_ne!(text, literal, "çevrilmemiş sabit: {literal}");
        }
    }
    assert!(checked >= 20, "beklenenden az sabit bulundu: {checked}");
}

/// P14-E4: `invalid("…")`, `io::Error::other("…")` ve `io::Error::new(kind, "…")` ile üretilen her İngilizce
/// parça (biçim dizelerinde `{…}` aralarındaki sabit kısımlar) kullanıcı metninde çevrilmeli; "restored to
/// source", "bundle changed since scan" gibi ham iletiler "İlk sorun: …" satırına düşmemeli.
#[test]
fn every_error_literal_in_the_cleanup_and_scan_layers_has_a_translation() {
    // Satır içi test modüllerinden önceki üretim kodu.
    fn production(source: &str) -> &str {
        source.split("#[cfg(test)]").next().unwrap_or(source)
    }
    // Biçim dizesinde `{…}` yer tutucularının arasındaki, en az dört harfli İngilizce parçalar.
    fn english_fragments(literal: &str) -> Vec<String> {
        let mut fragments = Vec::new();
        let mut current = String::new();
        let mut depth = 0_u32;
        for c in literal.chars() {
            match c {
                '{' => {
                    depth += 1;
                    fragments.push(std::mem::take(&mut current));
                }
                '}' if depth > 0 => depth -= 1,
                _ if depth > 0 => {}
                _ => current.push(c),
            }
        }
        fragments.push(current);
        fragments
            .into_iter()
            .map(|fragment| fragment.trim().to_owned())
            .filter(|fragment| {
                fragment.is_ascii()
                    && fragment.chars().filter(char::is_ascii_alphabetic).count() >= 4
            })
            .collect()
    }
    fn literal_after(rest: &str) -> Option<&str> {
        let rest = rest.trim_start();
        let rest = rest.strip_prefix("format!(").map_or(rest, str::trim_start);
        let rest = rest.strip_prefix('"')?;
        let mut end = 0;
        let mut escaped = false;
        for (at, c) in rest.char_indices() {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                end = at;
                break;
            }
        }
        Some(&rest[..end])
    }

    let mut checked = 0;
    let mut missing = Vec::new();
    for (name, source) in SOURCES {
        let source = production(source);
        let mut literals: Vec<&str> = Vec::new();
        for marker in ["invalid(", "io::Error::other(", "Error::other("] {
            for part in source.split(marker).skip(1) {
                literals.extend(literal_after(part));
            }
        }
        for part in source.split("Error::new(").skip(1) {
            if let Some(comma) = part.find(',') {
                literals.extend(literal_after(&part[comma + 1..]));
            }
        }
        for literal in literals {
            for fragment in english_fragments(literal) {
                checked += 1;
                if describe_text(&fragment) == fragment {
                    missing.push(format!("{name}: {fragment}"));
                }
            }
        }
    }
    missing.sort();
    missing.dedup();
    assert!(checked >= 40, "beklenenden az parça bulundu: {checked}");
    assert!(
        missing.is_empty(),
        "çevrilmemiş {} ileti:\n{}",
        missing.len(),
        missing.join("\n")
    );
}

/// P14-E4: kullanıcıya düşebilecek iletilerde geliştirici dili yok ("Kilit hatası", "OSStatus", "el sıkışma",
/// "root'a ait", "HOME çevresel değişkeni"…). Açıklama satırları sayılmaz.
#[test]
fn user_facing_messages_carry_no_developer_vocabulary() {
    const FORBIDDEN: &[&str] = &[
        "Kilit hatası",
        "Aday bulunamadı",
        "HOME çevresel",
        "kalıntı kilidi",
        "durum kilidi",
        "root'a ait",
        "atomik taşıma",
        "el sıkışma",
        "OSStatus",
        "state lock poisoned",
        "AuthorizationCopyRights (",
        "AuthorizationCreateFromExternalForm (",
    ];
    let files: &[(&str, &str)] = &[
        ("cleanup.rs", include_str!("../src/cleanup.rs")),
        ("persistence.rs", include_str!("../src/persistence.rs")),
        (
            "helper_protocol.rs",
            include_str!("../src/helper_protocol.rs"),
        ),
        (
            "bin/maccare-helper.rs",
            include_str!("../src/bin/maccare-helper.rs"),
        ),
        (
            "tauri_commands/mod.rs",
            include_str!("../src/tauri_commands/mod.rs"),
        ),
        (
            "tauri_commands/quick.rs",
            include_str!("../src/tauri_commands/quick.rs"),
        ),
        (
            "tauri_commands/apps.rs",
            include_str!("../src/tauri_commands/apps.rs"),
        ),
        (
            "tauri_commands/disk_map.rs",
            include_str!("../src/tauri_commands/disk_map.rs"),
        ),
        (
            "tauri_commands/helper.rs",
            include_str!("../src/tauri_commands/helper.rs"),
        ),
    ];
    let mut found = Vec::new();
    for (name, source) in files {
        for (index, line) in source.lines().enumerate() {
            let trimmed = line.trim_start();
            if trimmed.starts_with("//") {
                continue;
            }
            for word in FORBIDDEN {
                if line.contains(word) {
                    found.push(format!("{name}:{}: {word} — {}", index + 1, trimmed));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// P14-E5: silme biçimi kullanıcı iletilerinde de "Üzerine yazarak sil" adıyla geçer (garanti ima eden "güvenli" yok).
#[test]
fn secure_delete_messages_use_the_overwrite_name() {
    let files: &[(&str, &str)] = &[
        ("eraser.rs", include_str!("../src/eraser.rs")),
        (
            "tauri_commands/helper.rs",
            include_str!("../src/tauri_commands/helper.rs"),
        ),
    ];
    let mut found = Vec::new();
    for (name, source) in files {
        for (index, line) in source.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for word in [
                "güvenli silinemez",
                "güvenli silinmedi",
                "güvenli silme yarıda",
                "Güvenli sil seçin",
            ] {
                if line.contains(word) {
                    found.push(format!("{name}:{}: {word}", index + 1));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
}
