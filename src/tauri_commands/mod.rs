//! Tauri IPC command layer. Every command is a thin wrapper over the same
//! engines the egui views used; the `_at` internals take an explicit home
//! path so tests can run against temporary directories. Destructive commands
//! always revalidate through the existing verified Trash-move pipeline.

pub mod apps;
pub mod boot;
pub mod browser;
pub mod dev;
pub mod disk_map;
pub mod folders;
pub mod growth;
mod guide_owner;
pub mod helper;
pub mod lifecycle;
pub mod maintenance;
mod maintenance_plan;
pub mod prefs;
pub mod quick;
pub mod scan_control;
pub mod security;
pub mod system;
pub mod tray_summary;
pub mod volumes;

use std::path::{Path, PathBuf};

use crate::model::DisposalMode;

pub(crate) fn get_verified_home() -> Result<PathBuf, String> {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .ok_or_else(|| {
            "Ev klasörünüz bulunamadı; macOS kullanıcı hesabının ev klasörü okunamadı".to_string()
        })
}

/// Kaynakta sabit yazılmış İngilizce iletiler (`scanner`, `cleanup`, `startup`) ve karşılıkları.
/// Alt düzey testler ham iletiyi denetlediği için kaynak değişmez; çeviri yalnız kullanıcıya
/// giden metinde yapılır. Yeni bir `invalid("…")` sabiti buraya girmezse
/// `tests/user_errors.rs` kırmızı olur.
const ENGLISH_MESSAGES: &[(&str, &str)] = &[
    (
        "scan root changed since scan",
        "tarama klasörü taramadan sonra değişti; yeniden tarayın",
    ),
    (
        "scan root disappeared",
        "tarama klasörü bulunamadı; yeniden tarayın",
    ),
    (
        "scan ancestor is not a real directory",
        "üst klasörlerden biri gerçek bir klasör değil",
    ),
    (
        "scan ancestor changed while opening",
        "bir üst klasör açılırken değişti; yeniden deneyin",
    ),
    (
        "listed folder changed while opening",
        "klasör açılırken değişti; yeniden tarayın",
    ),
    (
        "device changed during scan",
        "öğe başka bir diske geçmiş; yeniden tarayın",
    ),
    ("candidate path is invalid", "dosya yolu geçersiz"),
    ("candidate path is empty", "dosya yolu geçersiz"),
    (
        "candidate parent changed while opening",
        "dosyanın üst klasörü değişti; yeniden tarayın",
    ),
    (
        "candidate changed to a non-regular file",
        "dosya taramadan sonra normal bir dosya olmaktan çıktı; atlandı",
    ),
    (
        "candidate changed since scan",
        "dosya taramadan sonra değişti; atlandı, yeniden tarayın",
    ),
    (
        "home directory must be absolute",
        "kullanıcı klasörü doğrulanamadı",
    ),
    (
        "home ancestor is not a real directory",
        "kullanıcı klasörü doğrulanamadı",
    ),
    (
        "home ancestor changed while opening",
        "kullanıcı klasörü doğrulanamadı",
    ),
    (
        "invalid home path component",
        "kullanıcı klasörü doğrulanamadı",
    ),
    (
        "selected folder is inside a package",
        "seçilen klasör bir uygulama paketinin içinde; paket içeriği taranmaz",
    ),
    (
        "selected root identity changed",
        "seçilen klasör değişti; yeniden tarayın",
    ),
    ("invalid relative file path", "dosya yolu geçersiz"),
    (
        "selected file parent changed",
        "dosyanın üst klasörü değişti; yeniden tarayın",
    ),
    (
        "selected file is no longer regular",
        "dosya artık normal bir dosya değil; atlandı",
    ),
    (
        "selected file changed since scan",
        "dosya taramadan sonra değişti; atlandı, yeniden tarayın",
    ),
    (
        "bundle changed since scan",
        "uygulama taramadan sonra değişti; yeniden tarayın",
    ),
    (
        "bundle changed while opening",
        "uygulama açılırken değişti; yeniden deneyin",
    ),
    (
        "bundle is not a same-device directory",
        "uygulama başka bir diskte ya da bir klasör değil",
    ),
    ("invalid bundle path", "uygulama yolu geçersiz"),
    (
        "file changed while hashing",
        "dosya karşılaştırılırken değişti; atlandı",
    ),
    ("choose a copy to keep", "saklanacak bir kopya seçin"),
    ("invalid duplicate selection", "kopya seçimi geçersiz"),
    ("duplicate scan cancelled", "tarama iptal edildi"),
    (
        "could not reserve a unique Trash name",
        "Çöp Sepeti'nde boş bir ad bulunamadı; yeniden deneyin",
    ),
    (
        "Trash changed during move",
        "taşıma sırasında Çöp Sepeti değişti; yeniden deneyin",
    ),
    (
        "Trash changed while opening",
        "Çöp Sepeti açılırken değişti; yeniden deneyin",
    ),
    ("; restored to source", "; öğe yerine geri konuldu"),
    (
        "; restore failed; item remains at",
        "; geri konulamadı, öğe şurada kaldı:",
    ),
    (
        "app removal requires confirmation",
        "uygulama kaldırma onay gerektirir",
    ),
    (
        "external-device applications are analysis only",
        "başka bir diskteki uygulamalar yalnız analiz edilir",
    ),
    ("cleanup requires confirmation", "temizlik onay gerektirir"),
    (
        "selected folder is on another device; analysis only",
        "seçilen klasör başka bir diskte; yalnız analiz yapılabilir",
    ),
    (
        "keeper is selected for removal",
        "saklanacak kopya silinmek üzere seçilmiş",
    ),
    (
        "keeper missing or changed",
        "saklanacak kopya yok ya da değişti",
    ),
    ("path contains NUL", "ad geçersiz karakter içeriyor"),
    ("source name contains NUL", "ad geçersiz karakter içeriyor"),
    (
        "destination name contains NUL",
        "ad geçersiz karakter içeriyor",
    ),
    (
        "exclusive Trash rename is only available on macOS",
        "Çöp Sepeti'ne taşıma yalnız macOS'ta çalışır",
    ),
    (
        "not a same-device regular plist",
        "plist normal bir dosya değil ya da başka bir diskte",
    ),
    ("plist changed while opening", "plist açılırken değişti"),
    (
        "plist root is not a dictionary",
        "plist beklenen biçimde değil",
    ),
    ("missing Label", "plist'te Label yok"),
    (
        "a path led outside of the filesystem",
        "yol dosya sisteminin dışına çıktı; ara klasör değişmiş olabilir",
    ),
    (
        ".Trash yok",
        "Çöp Sepeti klasörü (~/.Trash) bulunamadı; Finder'ı açıp Çöp Sepeti'ne bir öğe taşıyın ya da Mac'i yeniden başlatıp deneyin",
    ),
    ("native recycle reddedildi", "Finder yöntemi reddedildi"),
    ("native recycle başarısız", "Finder yöntemi başarısız"),
];

fn os_error_text(code: i32) -> String {
    let text = match code {
        libc::ENOENT => "dosya ya da klasör bulunamadı (zaten silinmiş olabilir)",
        libc::EACCES => "izin yok (dosya ya da klasör için erişim izni gerekiyor)",
        libc::EPERM => "işleme izin verilmedi (kilitli dosya ya da macOS koruması)",
        libc::EEXIST => "hedef zaten var",
        libc::ENOTEMPTY => "klasör boş değil",
        libc::ENOTDIR => "bir klasör bekleniyordu ama bu bir dosya",
        libc::EISDIR => "bir dosya bekleniyordu ama bu bir klasör",
        libc::ENOSPC => "disk dolu",
        libc::EDQUOT => "disk kotası aşıldı",
        libc::EROFS => "disk salt okunur",
        libc::EBUSY => "öğe şu anda kullanımda",
        libc::EXDEV => "başka bir diske taşınamaz",
        libc::ELOOP => "sembolik bağlantı döngüsü",
        libc::ENAMETOOLONG => "ad çok uzun",
        libc::EIO => "disk okuma ya da yazma hatası",
        libc::EMFILE | libc::ENFILE => "çok fazla açık dosya var",
        _ => return format!("işletim sistemi hatası (kod {code})"),
    };
    text.to_owned()
}

/// `"<açıklama> (os error N)"` parçalarını Türkçe cümleyle değiştirir; açıklama, önceki
/// `": "` ayracından (yoksa baştan) hata kodunun önüne kadardır.
fn translate_os_errors(text: &str) -> String {
    const MARKER: &str = " (os error ";
    let mut out = String::new();
    let mut rest = text;
    while let Some(marker) = rest.find(MARKER) {
        let after = &rest[marker + MARKER.len()..];
        let Some(code) = after
            .find(')')
            .and_then(|end| after[..end].parse::<i32>().ok())
        else {
            break;
        };
        let head = &rest[..marker];
        let start = head.rfind(": ").map_or(0, |at| at + 2);
        out.push_str(&head[..start]);
        out.push_str(&os_error_text(code));
        rest = &after[after.find(')').map_or(0, |end| end + 1)..];
    }
    out.push_str(rest);
    out
}

/// Kullanıcıya giden tek hata metni katmanı (metin hâli): işletim sistemi hatalarını
/// (`errno`) ve kaynaktaki bilinen İngilizce sabit iletileri Türkçe, eyleme yönelik cümleye
/// çevirir. Zaten Türkçe olan ileti olduğu gibi geçer. Temizlik katmanı hataları metne
/// çevirip döndürdüğü için sonuç satırları da buradan geçer.
pub(crate) fn describe_text(text: &str) -> String {
    let mut text = translate_os_errors(text);
    for (english, turkish) in ENGLISH_MESSAGES {
        text = text.replace(english, turkish);
    }
    text
}

/// `io::Error` için `describe_text`: tüm komutların `issues` satırları ve `Err(String)`
/// dönüşleri buradan geçer; ham `Display` metni kullanıcıya gitmez.
pub(crate) fn describe_error(error: &std::io::Error) -> String {
    match error.raw_os_error() {
        Some(code) => os_error_text(code),
        None => describe_text(&error.to_string()),
    }
}

/// Record successful sizes locally; a recording failure must stay visible in
/// the report instead of being swallowed. The cleaning itself already
/// happened, so the error is surfaced as a report issue, not an Err.
pub(crate) fn record_stats_or_issue(
    home: &Path,
    kind: crate::persistence::OperationKind,
    category: crate::persistence::StatsCategory,
    disposal: DisposalMode,
    sizes: &[u64],
    issues: &mut Vec<String>,
) {
    record_operation_or_issue(home, kind, disposal, &[(category, sizes)], None, issues);
}

/// `record_stats_or_issue` for one user action that spans several categories (one click = one
/// operation, one history row per category) or that continues an earlier operation (`join`: a
/// bundle uninstall and the cleanup of its leftovers). Returns the operation number, `None` when
/// nothing was recorded.
pub(crate) fn record_operation_or_issue(
    home: &Path,
    kind: crate::persistence::OperationKind,
    disposal: DisposalMode,
    parts: &[(crate::persistence::StatsCategory, &[u64])],
    join: Option<u64>,
    issues: &mut Vec<String>,
) -> Option<u64> {
    if parts.iter().all(|(_, sizes)| sizes.is_empty()) {
        return None;
    }
    match crate::persistence::LocalStore::for_home(home)
        .and_then(|store| store.record_operation(kind, disposal, parts, join))
    {
        Ok(id) => id,
        Err(error) => {
            issues.push(format!(
                "İstatistik kaydı yapılamadı: {}",
                describe_error(&error)
            ));
            None
        }
    }
}

/// Komut biçim göndermezse Ayarlar'daki varsayılan; okunamazsa `Trash`. Tercih klasörü yoksa
/// oluşturulmaz (`LocalStore::read_preferences`); biçim açıkça gelirse diske bakılmaz.
pub(crate) fn resolve_mode(home: &Path, mode: Option<DisposalMode>) -> DisposalMode {
    mode.unwrap_or_else(|| {
        let loaded = crate::persistence::LocalStore::read_preferences(home);
        // Bozuk dosyada kurtarılan biçim bile kullanılmaz: güvenli varsayılan Çöp.
        if loaded.issue.is_some() {
            DisposalMode::Trash
        } else {
            loaded.value.default_disposal
        }
    })
}

/// `"<yol>: <ileti>"` sorun satırı. Silme motorunun ret iletisi öğenin kendi adıyla
/// (`linked.bin: neden; …`) ya da altındaki yolla (`proj/sub/x.bin: neden; …`) başlar; öğe yolunun
/// önüne olduğu gibi konunca ad iki kez yazılıyordu. Öğe adı bir kez yazılır, alttaki yol korunur.
pub(crate) fn issue_line(path: &Path, message: &str) -> String {
    if let Some(leaf) = path.file_name().and_then(|leaf| leaf.to_str()) {
        if let Some(reason) = message.strip_prefix(&format!("{leaf}: ")) {
            return format!("{}: {reason}", path.display());
        }
        if message.starts_with(&format!("{leaf}/"))
            && let (Some((below, reason)), Some(parent)) = (message.split_once(": "), path.parent())
        {
            return format!("{}: {reason}", parent.join(below).display());
        }
    }
    format!("{}: {message}", path.display())
}

/// Fresh state handle for scan → review → clean flows.
pub(crate) fn next_state_id() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}
