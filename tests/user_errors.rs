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
