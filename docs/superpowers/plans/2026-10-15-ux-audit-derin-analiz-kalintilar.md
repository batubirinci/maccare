# UI/UX Denetimi, Derin Analiz, Uygulama Kalıntıları ve Başlangıç Aç/Kapa — Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** İki temizlik hatasını kök nedeninden düzeltmek; "Yakında" yazan Derin Analiz'i gerçek yapmak; her tarama ekranını "boş başla → tara → animasyon → sonuçları göster" akışına almak; Çift Dosyalar sonuçlarını anlaşılır hale getirmek; uygulama kaldırırken kalıntıları bulup taşımak; Başlangıç ekranını sade bir aç/kapa listesine çevirmek.

**Architecture:** Rust tarafında paylaşılan dikişler düzeltilir (`.Trash` açma tek fonksiyonda, `LAST_SCAN` tek kullanımlık, tarama kökleri tablo tabanlı). Yeni yetenekler mevcut güvenli taşıma hattına (`SystemTrash::move_verified`) bağlanır. Arayüzde ortak bir `runScanFlow` yardımcısı ve her tarama pane'inde üç işaretli bölge (`data-scan-idle` / `data-scan-progress` / `data-scan-results`) kullanılır.

**Tech Stack:** Rust 2024, Tauri 2 (`withGlobalTauri`), cap-std, plist, libc, trash 5.2.9; arayüz düz `ui/index.html` (Tailwind) + `ui/app.js`. Testler `include_str!` ile sözleşme testleri ve `#[path]` ile modül içe alan tempdir testleri.

**Kanıt kaynakları (bu oturumda toplandı):**
- CCleaner 2.11 (build 194) incelemesi. REA çalıştırılamadı: `/Users/batuhan/.zcode/workspace/default/rea` (v6.4.0) derlenmemiş ve `npm ci && npm run build:cached` internetten paket indirmeyi gerektiriyor. Bu yüzden salt-okunur statik analiz yapıldı (`plutil`, `strings`, `otool`, `tr.lproj` dizeleri).
  - En güçlü kanıt `CleaningEngine.framework/Resources/config.json`: kategori/kök/hariç tutma kural tablosu.
  - Kalıntı arayıcısı: `FolderProvider` konum listesi, bundle id ile eşleşme, `com.apple` hariç tutma.
  - Başlangıç: `launchctl enable|disable gui/<uid>/<label>` ve `print-disabled`.
- Kök neden kanıtları aşağıda görev başlarında `dosya:satır` olarak verilmiştir.

**Değişmez kurallar:** AGENTS.md (kalıcı silme yok, yalnız Çöp Sepeti'ne aynı aygıtta no-clobber taşıma, tempdir + sahte backend testleri, otomatik tarama yok, Türkçe arayüz, her komut önüne `rtk`). Mevcut id sözleşmeleri korunur: `dupCleanBtn`, `dupStickyBar`, `dupStickySummary`, `dupTypeFilterChips`, `dupType*`, `photo*`, `apps*`, `startupListContainer`, `startupCountBadge`.

---

## 0. Denetim Bulguları (önem sırasıyla)

| # | Önem | Bulgu | Kanıt | Görev |
|---|---|---|---|---|
| A1 | Kritik | Her taşıma `~/.Trash` açılırken EPERM alıyor. macOS TCC, Tam Disk Erişimi olmayan uygulamanın `~/.Trash`'i açmasını engelliyor. 17 öğenin 17'si aynı kapıda düşüyor. | `src/cleanup.rs:82` `home.open_dir(".Trash")?`. Salt-okunur deneme: `os.open(~/.Trash, O_DIRECTORY)` → errno 1. Dosyanın kendisinde bayrak/ACL yok. | T1 |
| A2 | Kritik | Genel Bakış "Hemen Boşalt" butonu tarama yapılmadan da aktif. Backend `LAST_SCAN` boşken "Önce tarama yapılmalıdır (Aday bulunamadı)" hatası veriyor. `LAST_SCAN` temizlikten sonra da sıfırlanmıyor, bu yüzden ikinci tıklama eski adayları tekrar deniyor. | `ui/index.html:975` `#cleanBtn`, `ui/app.js:1158-1220`, `src/tauri_commands/quick.rs:201-208` | T2, T8 |
| A3 | Yüksek | Hızlı tarama `~/Library/Caches/com.apple.Safari`, `Google/Chrome` ve `Firefox` alt ağaçlarına da iniyor. Oysa arayüz tarayıcı verisinin hariç olduğunu söylüyor. | `src/scanner/mod.rs:191-208`, `ui/app.js:1164-1167` | T2 |
| A4 | Yüksek | Hiçbir tarama ekranı "önce boş" değil. KPI'lar, filtreler ve yapışkan çubuklar tarama öncesi görünüyor. Genel Bakış'ta sahte rakamlar var ("24.8 GB", "142 Görev", "%99.4"). | `ui/index.html:836-883`, sticky bar'lar `1630`, `1789` | T7, T8, T12 |
| A5 | Yüksek | Çift Dosyalar: "Orijinal" alfabetik ilk dosya. Buton yalnız aktif grubu temizliyor ve diğer sonuçları atıyor. Kopya iki yerde tekrar listeleniyor. İki ayrı yazıcı aynı listeye yazıyor (inline `<script>` regex + MutationObserver). "BLAKE3" gibi teknik jargon var. Grup sayısı ile KPI sayısı uyuşmuyor. | `duplicates.rs:194` `keep: None`, `app.js:1923`, `app.js:2148-2161`, `index.html:2475-2650`, `index.html:1433,1497` | T6, T9 |
| A6 | Yüksek | Uygulamalar ekranı "gizli artık dosyaları kaldırın" diyor ama kalıntı arama kodu hiç yok. | `index.html:1825-1827` | T4, T10 |
| A7 | Orta | Başlangıç ekranı kalabalık: bilgi kutusu, 2 KPI, 5 çip, 2 rehber kartı ve yüzlerce `/System` hizmeti. "Sürekli Aktif" çipi hiçbir öğeyle eşleşmiyor, çünkü DTO `keep_alive` alanını düşürüyor. | `system.rs:12-16`, `startup.rs:13-20`, `index.html:1868-1984` | T5, T11 |
| A8 | Orta | `/Applications` uygulamaları "Sistem" olarak etiketleniyor. | `apps.rs:60-69` | T10 |
| A9 | Düşük | `selectAllBtn` devre dışı satırları da işaretliyor. Ölü "RAM Purge (Root Gerekir)" butonu duruyor. | `app.js:1147-1156`, `index.html:2155-2163` | T8, T12 |
| A10 | Düşük | `kpi1_val` ("Kazanılan Alan") temizlenebilir baytla canlandırılıyor. Bu yanlış anlam taşıyor. | `app.js:1117-1123` | T8 |

## 1. Dosya Haritası

| Dosya | Sorumluluk | Görevler |
|---|---|---|
| `AGENTS.md` | Kalıntı ve başlangıç aç/kapa için daraltılmış kurallar | T0 |
| `src/scanner/trash_probe.rs` | `open_trash`: `.Trash` için tek doğrulanmış açılış ve TCC iletisi | T1 |
| `src/cleanup.rs` | `move_verified` → `open_trash` kullanır; `move_leftover` | T1, T4 |
| `src/scanner/mod.rs` | `open_components`, kök listesiyle tarama, `minimum_size`, paket atlama, hariç dizinler | T2, T3, T4 |
| `src/scanner/roots.rs` | Yeni kökler (`Downloads`, `LargeDesktop`, `LargeDocuments`, `LargeMovies`), `excluded_dirs` | T2, T3 |
| `src/model.rs` | `CleanCategory::{Downloads, LargeFiles}` | T3 |
| `src/scanner/leftovers.rs` (yeni) | Info.plist kimliği ve kalıntı eşleşmesi | T4 |
| `src/startup.rs` | `Launchctl` trait'i, `parse_disabled`, `is_toggleable`, `set_agent_enabled` | T5 |
| `src/tauri_commands/quick.rs` | Tek kullanımlık durum, `.Trash` ön kontrolü, `start_deep_scan` | T1, T2, T3 |
| `src/tauri_commands/apps.rs` | `scan_app_leftovers`, `clean_app_leftovers`, kaynak etiketi | T4, T10 |
| `src/tauri_commands/system.rs` | Başlangıç DTO alanları, `set_startup_item_enabled`, `open_system_settings` | T1, T5 |
| `src/tauri_commands/folders.rs`, `browser.rs` | `.Trash` ön kontrolü, en eski kopyayı koru, `display_folder` | T1, T6 |
| `src/main.rs` | Yeni komutların kaydı | T1, T3, T4, T5 |
| `ui/index.html`, `ui/app.js` | Tarama akışı, ekran yeniden düzenleri | T7–T12 (**sıralı, tek UI ajanı**) |
| `tests/trash_permission.rs` (yeni), `tests/deep_scan.rs` (yeni), `tests/leftovers.rs` (yeni), `tests/startup_toggle.rs` (yeni), `tests/parity_commands.rs`, `tests/ui_contract.rs` | Testler | Her görev |

**Paralellik:** T1–T6 Rust görevleridir. `src/main.rs`, `quick.rs` ve `scanner/mod.rs` paylaşıldığı için **T1 → T2 → T3 → T4 → T5 → T6 sırayla** yürütülür. T7–T12 tamamen `ui/` ve `tests/ui_contract.rs` üzerinde çalışır ve T6'dan sonra sırayla yürütülür.

---

### Task 0: AGENTS.md kural güncellemesi

Kullanıcı bu turda iki yeni yeteneği açıkça istedi: kalıntı kaldırma ve başlangıç aç/kapa. Mevcut kurallar ikisini de yasaklıyor (`AGENTS.md` "never… remove app support files outside the selected `.app` bundle" ve "Keep startup inventory read-only"). Kurallar silinmez, dar bir kapsama çekilir.

**Files:**
- Modify: `AGENTS.md` (Safety rules bölümü)

- [ ] **Step 1: Kural satırlarını değiştir**

"Move only items the user selected…" satırındaki `or remove app support files outside the selected `.app` bundle` ifadesini şununla değiştir:

```markdown
- App leftovers: after the user confirms an uninstall, MacCare may move leftovers to the same-device Trash only from the fixed `~/Library` location list in `src/scanner/leftovers.rs`. Match the exact bundle id case-insensitively. Match by app name only in Application Support and Logs, and only for names of 4+ characters. Never touch `com.apple.*`, anything outside the home folder, symlinks, or mount crossings. Show every leftover before the confirmation.
```

"Keep startup inventory read-only…" satırını şununla değiştir:

```markdown
- Startup inventory stays read-only for files: never edit, move or remove launchd plists. The only allowed mutation is `launchctl enable|disable gui/<uid>/<label>` for non-Apple LaunchAgents found in `~/Library/LaunchAgents` or `/Library/LaunchAgents`, after a fresh inventory lookup and a user action. LaunchDaemons and `/System` items are read-only. Call the LaunchAgent/Daemon subset what it is; do not claim a complete Login Items inventory.
```

- [ ] **Step 2: Commit**

```bash
rtk git add AGENTS.md
rtk git commit -m "docs: narrow safety rules for app leftovers and LaunchAgent toggles"
```

---

### Task 1: `.Trash` erişimi (Hata 2 kök nedeni)

**Kök neden:** `SystemTrash::move_verified` (`src/cleanup.rs:72-88`) önce `.Trash` için `symlink_metadata` alıyor; macOS buna izin veriyor. Ardından `open_dir(".Trash")` çağrısı TCC tarafından reddediliyor (EPERM). Tüm taşıma yolları bu paylaşılan kapıdan geçiyor: hızlı temizlik, tarayıcı, çift dosyalar, fotoğraflar ve Çöp boyutu (`trash_probe.rs`). Düzeltme tek yerde yapılır: `.Trash` açılışı tek fonksiyona taşınır ve izin reddi eyleme dönük Türkçe tek bir iletiye çevrilir. Komutlar döngüden önce bu kontrolü bir kez yapar; böylece kullanıcı "17 kez aynı hata" yerine "Tam Disk Erişimi verin" iletisini ve ayarları açan bir buton görür.

**Files:**
- Modify: `src/scanner/trash_probe.rs`
- Modify: `src/cleanup.rs:72-88`
- Modify: `src/tauri_commands/quick.rs` (`perform_quick_clean`), `src/tauri_commands/browser.rs` (`clean_browser` taşıma döngüsünden önce), `src/tauri_commands/folders.rs` (`clean_duplicates_at` ve `clean_photos_at`, **`take_state`'ten önce**)
- Modify: `src/tauri_commands/system.rs`, `src/main.rs`
- Test: `tests/trash_permission.rs` (yeni)

- [ ] **Step 1: Başarısız testi yaz**

`tests/trash_permission.rs`:

```rust
//! `.Trash` açılamadığında (macOS TCC / Tam Disk Erişimi yok) tek, eyleme
//! dönük Türkçe ileti. Yalnız tempdir; chmod 000 aynı PermissionDenied
//! türünü üretir.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/scanner/mod.rs"]
mod scanner;

use std::{
    fs,
    io,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    sync::atomic::AtomicBool,
    time::{Duration, SystemTime},
};

use cleanup::{SystemTrash, TrashBackend};

struct RestoreMode(PathBuf);
impl Drop for RestoreMode {
    fn drop(&mut self) {
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
    }
}

#[test]
fn unreadable_trash_reports_full_disk_access_guidance() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    fs::create_dir_all(home.join("Library/Caches")).unwrap();
    fs::write(home.join("Library/Caches/old.bin"), b"x").unwrap();
    fs::create_dir(home.join(".Trash")).unwrap();
    fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o000)).unwrap();
    let _restore = RestoreMode(home.join(".Trash"));

    let config = scanner::ScanConfig::for_home(home.clone(), Duration::ZERO, SystemTime::now());
    let result = scanner::scan(&config, &AtomicBool::new(false), |_| {});
    let candidate = result.candidates.first().expect("önbellek adayı bulunmalı");
    let home_dir = scanner::open_verified_home(&home).unwrap();

    let error = SystemTrash::default()
        .move_to_trash(&home_dir, candidate)
        .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(error.to_string().contains("Tam Disk Erişimi"), "{error}");
    assert!(home.join("Library/Caches/old.bin").exists(), "kaynak yerinde kalmalı");

    let probe = scanner::trash_probe::open_trash(&home_dir).unwrap_err();
    assert!(probe.to_string().contains("Tam Disk Erişimi"), "{probe}");
}
```

- [ ] **Step 2: RED gözle**

Run: `rtk cargo test --test trash_permission`
Expected: derleme hatası, `open_trash` bulunamıyor.

- [ ] **Step 3: `open_trash`'i yaz** (`src/scanner/trash_probe.rs`, dosya başına)

```rust
pub const TRASH_ACCESS_GUIDANCE: &str = "MacCare Çöp Sepeti'ne erişemiyor. Sistem Ayarları → Gizlilik ve Güvenlik → Tam Disk Erişimi'nden MacCare'i açın ve yeniden deneyin.";

/// Open `~/.Trash` as a verified real directory. A permission denial (macOS
/// TCC without Full Disk Access) becomes one actionable Turkish message.
pub fn open_trash(home: &Dir) -> io::Result<(Dir, cap_std::fs::Metadata)> {
    let before = home.symlink_metadata(".Trash")?;
    if before.file_type().is_symlink() || !before.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Trash is not a verified same-volume directory",
        ));
    }
    let trash = home.open_dir(".Trash").map_err(|error| {
        if error.kind() == io::ErrorKind::PermissionDenied || error.raw_os_error() == Some(libc::EPERM) {
            io::Error::new(io::ErrorKind::PermissionDenied, TRASH_ACCESS_GUIDANCE)
        } else {
            error
        }
    })?;
    let opened = trash.metadata(".")?;
    if opened.dev() != before.dev() || opened.ino() != before.ino() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Trash changed while opening"));
    }
    Ok((trash, before))
}
```

`trash_bytes` içindeki `.open_dir(".Trash").map_err(...)` bloğunu `open_trash` çağrısıyla değiştir. Yol kökten kendisi yürüdüğü için önce ev dizinini `crate::scanner::open_verified_home(home)?` ile aç, sonra şunu çağır:

```rust
let home_dir = super::open_verified_home(home)?;
let (trash, _) = open_trash(&home_dir).map_err(|error| match error.kind() {
    io::ErrorKind::NotFound => io::Error::new(io::ErrorKind::NotFound, ".Trash yok"),
    _ => error,
})?;
```

- [ ] **Step 4: `move_verified`'ı paylaşılan fonksiyona bağla** (`src/cleanup.rs:72-88`)

`let trash_meta = …` satırından `"Trash changed while opening"` bloğunun sonuna kadar olan kısmı şununla değiştir:

```rust
        let (trash, trash_meta) = scanner::trash_probe::open_trash(home)?;
        if trash_meta.dev() != source_device {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Trash is not a verified same-volume directory",
            ));
        }
```

`FallbackAppTrash` izin reddinde Finder geri dönüşüne düşmeye devam eder, çünkü tür hâlâ `PermissionDenied` (`is_permission_denial`, `cleanup.rs:237`). Uygulama kaldırma bu yüzden etkilenmez.

- [ ] **Step 5: GREEN gözle**

Run: `rtk cargo test --test trash_permission`
Expected: PASS

- [ ] **Step 6: Komut katmanında döngü öncesi ön kontrol**

`perform_quick_clean`'de `home_dir` açıldıktan hemen sonra:

```rust
    scanner::trash_probe::open_trash(&home_dir).map_err(|error| error.to_string())?;
```

Aynı satırı `browser.rs` temizlik komutunda ev `Dir`'i açıldıktan sonra ekle. `folders.rs` `clean_duplicates_at` / `clean_photos_at` içinde ise **`take_state` çağrısından önce** ekle; böylece izin hatasında tarama durumu kaybolmaz. Bu iki fonksiyonda ev dizini için `let home_dir = scanner::open_verified_home(home)?;` ve ardından `scanner::trash_probe::open_trash(&home_dir)?;` kullan.

- [ ] **Step 7: Sistem Ayarları'nı açan komut** (`src/tauri_commands/system.rs`)

```rust
/// Open a fixed System Settings privacy pane. Only whitelisted panes; the
/// argument never reaches the shell.
#[tauri::command]
pub fn open_system_settings(pane: String) -> Result<FinderOpenDto, String> {
    let url = match pane.as_str() {
        "fullDiskAccess" => "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
        "loginItems" => "x-apple.systempreferences:com.apple.LoginItems-Settings.extension",
        _ => return Err("bilinmeyen ayar bölmesi".to_string()),
    };
    let ok = std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .is_ok_and(|status| status.success());
    Ok(FinderOpenDto { ok })
}
```

`src/main.rs` `generate_handler!` listesine `tauri_commands::system::open_system_settings,` ekle.

- [ ] **Step 8: Tüm testler**

Run: `rtk cargo test`
Expected: tüm suite'ler PASS. `.Trash` izni olan tempdir testleri davranış değiştirmez.

- [ ] **Step 9: Commit**

```bash
rtk git add src/scanner/trash_probe.rs src/cleanup.rs src/tauri_commands src/main.rs tests/trash_permission.rs
rtk git commit -m "fix: surface Full Disk Access guidance when ~/.Trash is TCC-protected"
```

---

### Task 2: Tek kullanımlık hızlı tarama durumu ve tarayıcı önbelleği hariç tutma (Hata 1 backend kısmı + A3)

**Kök neden:** `perform_quick_clean` `LAST_SCAN`'i klonluyor (`quick.rs:203-204`) ve hiç temizlemiyor. Tarama yapılmadan çağrılırsa hata veriyor; temizlikten sonra çağrılırsa eski adayları tekrar deniyor. Arayüz kısmı (buton tarama öncesi devre dışı) T8'de yapılır.

**Files:**
- Modify: `src/tauri_commands/quick.rs:199-215`
- Modify: `src/scanner/roots.rs`, `src/scanner/mod.rs` (dizin dalı)
- Test: `tests/parity_commands.rs`, `tests/deep_scan.rs` (yeni; T3'te genişletilir)

- [ ] **Step 1: Başarısız testleri yaz**

`tests/parity_commands.rs` sonuna ekle. Dosyadaki `canonical`, `write` ve `make_trash` yardımcıları kullanılır. Dosyada HOME değiştiren testler için bir kilit varsa onu kullan; yoksa `tests/e2e_adversarial.rs`'teki `serial()`/`lock_home()`/`RestoreHome` desenini bu dosyaya kopyala.

```rust
#[test]
fn quick_clean_consumes_scan_state() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    make_trash(&home);
    let file = home.join("Library/Caches/app/old.bin");
    write(&file, b"cache");
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(30 * 86_400))
        .unwrap();

    quick_cmd::start_quick_scan_at(&home).unwrap();
    let first = futures::executor::block_on(quick_cmd::perform_quick_clean(vec!["Caches".into()])).unwrap();
    assert_eq!(first.moved_count, 1);
    let second = futures::executor::block_on(quick_cmd::perform_quick_clean(vec!["Caches".into()]));
    assert!(
        second.unwrap_err().contains("Önce tarama"),
        "ikinci temizlik eski adayları denememeli"
    );
}
```

> `block_on` için dosyada hangi yürütücü kullanılıyorsa onu kullan (`tests/e2e_adversarial.rs` `block_on`'u nasıl içe alıyorsa öyle). Yeni bağımlılık ekleme.

`tests/deep_scan.rs` (yeni). Başlığı `tests/trash_permission.rs` ile aynı `#[path]` modülleri olsun:

```rust
#[test]
fn quick_scan_skips_browser_cache_trees() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    for rel in [
        "Library/Caches/com.apple.Safari/a.db",
        "Library/Caches/Google/Chrome/Default/b.bin",
        "Library/Caches/Firefox/Profiles/c.bin",
        "Library/Caches/com.vendor.app/keep.bin",
    ] {
        let path = home.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"x").unwrap();
    }
    let config = scanner::ScanConfig::for_home(home, std::time::Duration::ZERO, std::time::SystemTime::now());
    let result = scanner::scan(&config, &std::sync::atomic::AtomicBool::new(false), |_| {});
    let paths: Vec<String> = result
        .candidates
        .iter()
        .map(|c| c.relative_path.display().to_string())
        .collect();
    assert_eq!(paths, vec!["com.vendor.app/keep.bin".to_string()], "{paths:?}");
}
```

- [ ] **Step 2: RED gözle**

Run: `rtk cargo test --test parity_commands quick_clean_consumes_scan_state` ve `rtk cargo test --test deep_scan`
Expected: ilki ikinci çağrının `Ok` dönmesiyle FAIL; ikincisi 4 adayla FAIL.

- [ ] **Step 3: Durumu tüket** (`quick.rs`, `perform_quick_clean` başı)

```rust
    let home_path = LAST_SCAN
        .lock()
        .map_err(|e| format!("Kilit hatası: {e}"))?
        .as_ref()
        .map(|state| state.home_path.clone())
        .ok_or_else(|| "Önce tarama yapılmalıdır (Aday bulunamadı)".to_string())?;
    let home_dir = scanner::open_verified_home(&home_path)
        .map_err(|e| format!("Kullanıcı klasörü açılamadı: {e}"))?;
    // İzin hatası tarama durumunu tüketmemeli: önce Çöp Sepeti kontrolü.
    scanner::trash_probe::open_trash(&home_dir).map_err(|error| error.to_string())?;
    let candidates = LAST_SCAN
        .lock()
        .map_err(|e| format!("Kilit hatası: {e}"))?
        .take()
        .map(|state| state.candidates)
        .ok_or_else(|| "Önce tarama yapılmalıdır (Aday bulunamadı)".to_string())?;
```

T1 Step 6'da eklenen ön kontrol satırını buradaki ile birleştir; iki kez çağırma.

- [ ] **Step 4: Hariç dizinler** (`src/scanner/roots.rs`, `impl RootKind` içine)

```rust
    /// Root-relative directories Quick Clean never descends into. Browser
    /// caches belong to the browser screen (CCleaner `Cache.User` excludes too).
    pub const fn excluded_dirs(self) -> &'static [&'static str] {
        match self {
            Self::Caches => &["com.apple.Safari", "Google/Chrome", "Firefox"],
            _ => &[],
        }
    }
```

`src/scanner/mod.rs` dizin dalında (`if metadata.is_dir() {` hemen sonrası):

```rust
                    if root
                        .kind
                        .excluded_dirs()
                        .iter()
                        .any(|excluded| relative == Path::new(excluded))
                    {
                        continue;
                    }
```

- [ ] **Step 5: GREEN gözle, tam test, commit**

Run: `rtk cargo test`
Expected: PASS. `tests/e2e_adversarial.rs:768` taramasız temizliğin `is_err()` olduğunu doğrular; bu hâlâ geçer.

```bash
rtk git add src/tauri_commands/quick.rs src/scanner tests/parity_commands.rs tests/deep_scan.rs
rtk git commit -m "fix: consume quick-scan state on clean and skip browser cache trees"
```

---

### Task 3: Derin Analiz backend'i

CCleaner `config.json` kural tablosundan ev dizinine düşen alt küme alınır. Her zaman açık olanlar: önbellek, günlük ve geliştirici artıkları (mevcut kökler). İsteğe bağlı olanlar: **Eski İndirilenler** (`~/Downloads`, 30 günden eski) ve **Büyük Dosyalar** (`~/Desktop`, `~/Documents`, `~/Movies`; 500 MB ve üstü). Root/System/DARWIN önbellekleri, Mail ve sandbox kapsayıcıları alınmaz (root gerektirir veya ev dışında kalır). Belge köklerinde paket dizinleri atlanır, yani uzantılı her dizin: `.photoslibrary`, `.imovielibrary`, `.fcpbundle` vb. Böylece bir kütüphane paketinin içinden tek dosya taşınıp paket bozulamaz.

**Files:**
- Modify: `src/model.rs`, `src/scanner/roots.rs`, `src/scanner/mod.rs`, `src/tauri_commands/quick.rs`, `src/main.rs`
- Test: `tests/deep_scan.rs`

- [ ] **Step 1: Başarısız testleri yaz** (`tests/deep_scan.rs`'e ekle; bu dosya `tauri_commands`'ı da içe almalı, başlığı `tests/parity_commands.rs` ile aynı yap)

```rust
fn aged(path: &std::path::Path, bytes: usize, days: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![0u8; bytes]).unwrap();
    std::fs::File::options().write(true).open(path).unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400))
        .unwrap();
}

#[test]
fn deep_scan_adds_opt_in_downloads_and_large_files() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    aged(&home.join("Downloads/old.dmg"), 10, 45);
    aged(&home.join("Downloads/new.dmg"), 10, 1);
    aged(&home.join("Movies/big.mov"), 600 * 1024 * 1024, 0);
    aged(&home.join("Movies/Lib.imovielibrary/inner.mov"), 600 * 1024 * 1024, 0);
    aged(&home.join("Documents/small.pdf"), 10, 400);

    let none = quick::DeepScanOptions { downloads: false, large_files: false };
    let base = quick::start_deep_scan_at(&home, &none).unwrap();
    assert!(base.categories.iter().all(|c| c.category != "Downloads" && c.category != "LargeFiles"));

    let all = quick::DeepScanOptions { downloads: true, large_files: true };
    let result = quick::start_deep_scan_at(&home, &all).unwrap();
    let count = |name: &str| result.categories.iter().find(|c| c.category == name).map_or(0, |c| c.item_count);
    assert_eq!(count("Downloads"), 1, "yalnız 30 günden eski indirilen");
    assert_eq!(count("LargeFiles"), 1, "paket içi dosya atlanmalı");
    assert!(result.items.iter().any(|item| item.path == "~/Movies/big.mov"));
}
```

> 600 MB'lık yazmalar yavaşsa `File::set_len` ile seyrek (sparse) dosya oluştur: `File::create(p)?.set_len(600 << 20)`. Boyut kontrolü `metadata.len()` olduğu için test yine geçer.

- [ ] **Step 2: RED gözle**

Run: `rtk cargo test --test deep_scan`
Expected: derleme hatası (`DeepScanOptions` yok).

- [ ] **Step 3: Kategoriler** (`src/model.rs`)

`CleanCategory`'ye `Downloads, LargeFiles` ekle. `ALL`'u `[Self; 7]` yap. `title`'a şu kolları ekle: `Self::Downloads => "Eski İndirilenler"`, `Self::LargeFiles => "Büyük Dosyalar"`. `ReviewState::new` (`model.rs:62`) yalnız Caches/Logs/Development'ı ön seçer; yenileri varsayılan olarak seçilmez, dokunma.

- [ ] **Step 4: Kökler** (`src/scanner/roots.rs`)

`RootKind`'e `Downloads, LargeDesktop, LargeDocuments, LargeMovies` ekle:
- `category`: `Self::Downloads => CleanCategory::Downloads`, üç `Large*` → `CleanCategory::LargeFiles`
- `components`: `["Downloads"]`, `["Desktop"]`, `["Documents"]`, `["Movies"]`
- `label`: "İndirilenler", "Masaüstü", "Belgeler", "Filmler"

Şu yardımcıyı ekle:

```rust
    /// Personal-document roots: never descend into packages (any dotted dir).
    pub const fn is_personal(self) -> bool {
        matches!(self, Self::Downloads | Self::LargeDesktop | Self::LargeDocuments | Self::LargeMovies)
    }
```

`user_roots()` değişmez; hızlı tarama yeni köklere girmez.

- [ ] **Step 5: Kök listesiyle tarama** (`src/scanner/mod.rs`)

`ScanConfig`'e `pub minimum_size: u64` ekle; `for_home` içinde `minimum_size: 0` ver. `scan_with_root_opener` gövdesini şu imzaya taşı:

```rust
pub fn scan_kinds_with_opener(
    config: &ScanConfig,
    kinds: &[roots::RootKind],
    cancelled: &AtomicBool,
    mut root_opener: impl FnMut(&Dir, roots::RootKind) -> std::io::Result<Option<Dir>>,
    mut emit: impl FnMut(ScanEvent),
) -> ScanResult
```

Döngü `for root in roots::user_roots()` yerine `for &kind in kinds` olur; gövdede `root.kind` yerine `kind` kullan. Mevcut iki giriş noktası ince sarmalayıcıya dönüşür (`tests/ui.rs:1021` imzası korunur):

```rust
pub fn scan_with_root_opener(
    config: &ScanConfig,
    cancelled: &AtomicBool,
    root_opener: impl FnMut(&Dir, roots::RootKind) -> std::io::Result<Option<Dir>>,
    emit: impl FnMut(ScanEvent),
) -> ScanResult {
    let kinds = roots::user_roots().map(|root| root.kind);
    scan_kinds_with_opener(config, &kinds, cancelled, root_opener, emit)
}

pub fn scan_roots(
    config: &ScanConfig,
    kinds: &[roots::RootKind],
    cancelled: &AtomicBool,
    emit: impl FnMut(ScanEvent),
) -> ScanResult {
    scan_kinds_with_opener(config, kinds, cancelled, open_root, emit)
}
```

Dizin dalında `.app` kontrolünü şu kuralla değiştir (kişisel köklerde uzantılı her dizin paket sayılır):

```rust
                    let extension = Path::new(&name).extension();
                    let is_package = if kind.is_personal() {
                        extension.is_some()
                    } else {
                        extension.is_some_and(|extension| extension == "app")
                    };
                    if !is_package {
```

Aday filtresine boyutu ekle:

```rust
                if metadata.len() >= config.minimum_size
                    && config
                        .now
                        .duration_since(modified)
                        .is_ok_and(|age| age >= config.minimum_age)
                {
```

- [ ] **Step 6: Komut** (`src/tauri_commands/quick.rs`)

`start_quick_scan_at`'in `category_map`'ten `Ok(...)`'a kadar olan kuyruğunu `summarize_and_store` fonksiyonuna taşı. Ardından derin taramayı ekle:

```rust
const DOWNLOADS_MIN_AGE: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const LARGE_FILE_BYTES: u64 = 500 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeepScanOptions {
    pub downloads: bool,
    pub large_files: bool,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReviewItemDto {
    pub category: String,
    pub path: String,
    pub size_bytes: u64,
}

fn category_key(category: CleanCategory) -> &'static str {
    match category {
        CleanCategory::Caches => "Caches",
        CleanCategory::Logs => "Logs",
        CleanCategory::Development => "Development",
        CleanCategory::BrowserCookies => "BrowserCookies",
        CleanCategory::BrowserHistory => "BrowserHistory",
        CleanCategory::Downloads => "Downloads",
        CleanCategory::LargeFiles => "LargeFiles",
    }
}

fn display_path(candidate: &FileCandidate) -> String {
    let mut path = std::path::PathBuf::from("~");
    for component in candidate.root.components() {
        path.push(component);
    }
    path.push(&candidate.relative_path);
    path.display().to_string()
}

pub(crate) fn start_deep_scan_at(home: &Path, options: &DeepScanOptions) -> std::io::Result<QuickScanResultDto> {
    let now = SystemTime::now();
    let cancelled = AtomicBool::new(false);
    let base = ScanConfig::for_home(home.to_path_buf(), quick_clean_age(home), now);
    let mut result = scanner::scan(&base, &cancelled, |_| {});
    if options.downloads {
        let config = ScanConfig::for_home(home.to_path_buf(), DOWNLOADS_MIN_AGE, now);
        let extra = scanner::scan_roots(&config, &[RootKind::Downloads], &cancelled, |_| {});
        result.candidates.extend(extra.candidates);
        result.issues.extend(extra.issues);
    }
    if options.large_files {
        let mut config = ScanConfig::for_home(home.to_path_buf(), Duration::ZERO, now);
        config.minimum_size = LARGE_FILE_BYTES;
        let kinds = [RootKind::LargeDesktop, RootKind::LargeDocuments, RootKind::LargeMovies];
        let extra = scanner::scan_roots(&config, &kinds, &cancelled, |_| {});
        result.candidates.extend(extra.candidates);
        result.issues.extend(extra.issues);
    }
    Ok(summarize_and_store(home, result.candidates, result.issues))
}

#[tauri::command]
pub async fn start_deep_scan(options: DeepScanOptions) -> Result<QuickScanResultDto, String> {
    let home = super::get_verified_home()?;
    start_deep_scan_at(&home, &options).map_err(|error| error.to_string())
}
```

`summarize_and_store(home, candidates, issues)` içinde kategori eşlemesi `category_key` kullanır. `QuickScanResultDto`'ya `pub items: Vec<ReviewItemDto>` ekle ve şöyle doldur: Downloads ile LargeFiles adayları boyuta göre azalan sıralanır ve **tamamı** listelenir (sınır yok: kullanıcı taşınacak her kişisel dosyayı onaydan önce görmeli), `path: display_path(c)`. Kişisel köklerde adı `.` ile başlayan girdiler (`.localized`, `.DS_Store`, `.git`) atlanır. `perform_quick_clean` içindeki kategori ayrıştırmasına `"downloads" => Some(CleanCategory::Downloads)` ve `"largefiles" => Some(CleanCategory::LargeFiles)` kollarını ekle. `stats_category`'ye `CleanCategory::Downloads | CleanCategory::LargeFiles => StatsCategory::Other` ekle.

`src/main.rs`'e `tauri_commands::quick::start_deep_scan,` ekle.

- [ ] **Step 7: Kapsamlı olmayan eşleşmeleri düzelt**

Run: `rtk cargo build --all-targets 2>&1 | grep -n "non-exhaustive"`
Listelenen her `match`'e yeni kolları ekle (ör. `src/tauri_commands/browser.rs`, `src/views/*`, egui görünümleri). egui görünümlerinde yeni kategori gösterilmeyecekse `_ => {}` yerine açık kollar yaz.

- [ ] **Step 8: GREEN gözle, tam test, commit**

Run: `rtk cargo test`
Expected: PASS

```bash
rtk git add src tests/deep_scan.rs
rtk git commit -m "feat: deep analysis with opt-in old downloads and large files"
```

---

### Task 4: Uygulama kalıntı tarayıcısı (backend)

CCleaner `FolderProvider` listesinin ev dizini alt kümesi kullanılır. Root gerektiren `pkgutil`, `/Library/*`, PrivilegedHelperTools ve Dock düzenleme kapsam dışıdır. Akış: kullanıcı "Kaldır"a basar → uygulama hâlâ yerindeyken `Info.plist` okunur ve kalıntılar listelenir → tek onay ekranında uygulama ve kalıntılar birlikte gösterilir → önce uygulama, sonra seçilen kalıntılar Çöp Sepeti'ne taşınır.

**Files:**
- Create: `src/scanner/leftovers.rs`
- Modify: `src/scanner/mod.rs` (`pub mod leftovers;`, `open_components`), `src/cleanup.rs` (`move_leftover`), `src/tauri_commands/apps.rs`, `src/main.rs`
- Test: `tests/leftovers.rs`

- [ ] **Step 1: Başarısız test** (`tests/leftovers.rs`, başlığı `tests/parity_commands.rs` ile aynı `#[path]` modülleri)

```rust
fn write(path: &std::path::Path, bytes: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, bytes).unwrap();
}

fn fake_app(home: &std::path::Path) -> String {
    let app = home.join("Applications/Foo Bar.app");
    write(
        &app.join("Contents/Info.plist"),
        br#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>com.vendor.FooBar</string>
<key>CFBundleName</key><string>Foo Bar</string>
</dict></plist>"#,
    );
    app.display().to_string()
}

#[test]
fn finds_and_moves_bundle_id_leftovers_only() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    let app_path = fake_app(&home);
    write(&home.join("Library/Application Support/com.vendor.foobar/db.sqlite"), b"12345");
    write(&home.join("Library/Application Support/Foo Bar/state.json"), b"1");
    write(&home.join("Library/Caches/com.vendor.FooBar/c.bin"), b"1");
    write(&home.join("Library/Preferences/com.vendor.FooBar.plist"), b"1");
    write(&home.join("Library/Group Containers/ABCDE12345.com.vendor.FooBar/x"), b"1");
    write(&home.join("Library/Saved Application State/com.vendor.FooBar.savedState/w"), b"1");
    write(&home.join("Library/Caches/com.vendor.FooBarHelper/keep.bin"), b"1");
    write(&home.join("Library/Caches/com.apple.Safari/keep.bin"), b"1");
    std::os::unix::fs::symlink(
        home.join("Library/Caches/com.vendor.FooBarHelper"),
        home.join("Library/Logs/com.vendor.FooBar"),
    ).unwrap();

    let roots = apps_cmd::app_roots(&home);
    let scan = apps_cmd::scan_app_leftovers_at(&home, &roots, &app_path).unwrap();
    let mut paths: Vec<_> = scan.items.iter().map(|i| i.path.clone()).collect();
    paths.sort();
    assert_eq!(paths, vec![
        "~/Library/Application Support/Foo Bar",
        "~/Library/Application Support/com.vendor.foobar",
        "~/Library/Caches/com.vendor.FooBar",
        "~/Library/Group Containers/ABCDE12345.com.vendor.FooBar",
        "~/Library/Preferences/com.vendor.FooBar.plist",
        "~/Library/Saved Application State/com.vendor.FooBar.savedState",
    ], "symlink, benzer ad ve com.apple hariç tutulmalı");

    let indexes: Vec<usize> = scan.items.iter().map(|i| i.index).collect();
    let report = apps_cmd::clean_app_leftovers_at(scan.state_id, &indexes).unwrap();
    assert_eq!(report.moved_count, 6, "{:?}", report.issues);
    assert!(!home.join("Library/Caches/com.vendor.FooBar").exists());
    assert!(home.join("Library/Caches/com.vendor.FooBarHelper/keep.bin").exists());
    assert!(apps_cmd::clean_app_leftovers_at(scan.state_id, &indexes).is_err(), "durum tek kullanımlık");
}

#[test]
fn apple_bundles_yield_no_leftovers() {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let app = home.join("Applications/Notes.app");
    write(&app.join("Contents/Info.plist"), br#"<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.apple.Notes</string></dict></plist>"#);
    write(&home.join("Library/Caches/com.apple.Notes/x"), b"1");
    let scan = apps_cmd::scan_app_leftovers_at(&home, &apps_cmd::app_roots(&home), &app.display().to_string()).unwrap();
    assert!(scan.items.is_empty());
}
```

> `app_roots` şu an özel ise `pub(crate)` yap. Testte `/Applications` kökü de listede olur, ancak eşleşme `strip_prefix` ile `~/Applications`'a düşer.

- [ ] **Step 2: RED gözle**

Run: `rtk cargo test --test leftovers`
Expected: derleme hatası.

- [ ] **Step 3: `open_components`** (`src/scanner/mod.rs`)

`open_root` gövdesini `open_components(home, kind.components())`'a taşı:

```rust
pub fn open_root(home: &Dir, kind: roots::RootKind) -> std::io::Result<Option<Dir>> {
    open_components(home, kind.components())
}

/// Open a home-relative directory chain without following symlinks or
/// crossing devices. `Ok(None)` when any component is missing.
pub fn open_components(home: &Dir, components: &[&str]) -> std::io::Result<Option<Dir>> {
    // mevcut open_root gövdesi; `kind.components()` yerine `components`
}
```

Dosyaya `pub mod leftovers;` ekle.

- [ ] **Step 4: `src/scanner/leftovers.rs`**

```rust
//! Leftovers an application keeps under the user's `~/Library`: the
//! home-folder subset of CCleaner's AppUninstaller location list. Read-only;
//! moving goes through `cleanup::SystemTrash::move_leftover`.

use std::{ffi::OsString, io, path::PathBuf, time::SystemTime};

use cap_std::fs::{Dir, MetadataExt};

use super::open_components;

const MAX_ENTRIES: usize = 100_000;

#[derive(Clone, Copy, Debug)]
enum Rule {
    BundleId,
    BundleOrName,
    PlistPrefix,
    GroupSuffix,
    SavedState,
    BinaryCookies,
}

const LOCATIONS: &[(&[&str], &str, Rule)] = &[
    (&["Library", "Application Support"], "Destek dosyaları", Rule::BundleOrName),
    (&["Library", "Caches"], "Önbellekler", Rule::BundleId),
    (&["Library", "Preferences"], "Tercihler", Rule::PlistPrefix),
    (&["Library", "Containers"], "Kapsayıcılar", Rule::BundleId),
    (&["Library", "Group Containers"], "Paylaşılan dosyalar", Rule::GroupSuffix),
    (&["Library", "Application Scripts"], "Betikler", Rule::BundleId),
    (&["Library", "Saved Application State"], "Pencere durumu", Rule::SavedState),
    (&["Library", "HTTPStorages"], "Ağ önbelleği", Rule::BundleId),
    (&["Library", "WebKit"], "Web verileri", Rule::BundleId),
    (&["Library", "Cookies"], "Çerezler", Rule::BinaryCookies),
    (&["Library", "Logs"], "Günlükler", Rule::BundleOrName),
    (&["Library", "LaunchAgents"], "Başlatılan hizmetler", Rule::PlistPrefix),
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppIdentity {
    pub bundle_id: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct Leftover {
    pub location: &'static [&'static str],
    pub name: OsString,
    pub category: &'static str,
    pub device: u64,
    pub inode: u64,
    pub modified: SystemTime,
    pub is_dir: bool,
    pub bytes: u64,
}

impl Leftover {
    pub fn display_path(&self) -> String {
        let mut path = PathBuf::from("~");
        path.extend(self.location);
        path.push(&self.name);
        path.display().to_string()
    }
}

/// Read the bundle id and display name from `<app>/Contents/Info.plist`.
pub fn read_identity(app: &Dir) -> io::Result<AppIdentity> {
    let contents = app.open_dir("Contents")?;
    let meta = contents.symlink_metadata("Info.plist")?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(invalid("Info.plist gerçek bir dosya değil"));
    }
    let file = contents.open("Info.plist")?.into_std();
    let value = plist::Value::from_reader(file).map_err(|error| invalid(&error.to_string()))?;
    let dictionary = value.as_dictionary().ok_or_else(|| invalid("Info.plist sözlük değil"))?;
    let text = |key: &str| dictionary.get(key).and_then(plist::Value::as_string).map(str::to_owned);
    Ok(AppIdentity {
        bundle_id: text("CFBundleIdentifier").ok_or_else(|| invalid("CFBundleIdentifier yok"))?,
        name: text("CFBundleDisplayName").or_else(|| text("CFBundleName")).unwrap_or_default(),
    })
}

/// List leftovers for `identity`. Apple bundles yield nothing.
pub fn find(home: &Dir, identity: &AppIdentity) -> (Vec<Leftover>, Vec<String>) {
    let bundle_id = identity.bundle_id.to_lowercase();
    let name = identity.name.to_lowercase();
    let mut found = Vec::new();
    let mut issues = Vec::new();
    if bundle_id.is_empty() || bundle_id.starts_with("com.apple.") {
        return (found, issues);
    }
    for (location, category, rule) in LOCATIONS {
        let directory = match open_components(home, location) {
            Ok(Some(directory)) => directory,
            Ok(None) => continue,
            Err(error) => {
                issues.push(format!("~/{}: {error}", location.join("/")));
                continue;
            }
        };
        let Ok(device) = directory.metadata(".").map(|meta| meta.dev()) else { continue };
        let entries = match directory.read_dir(".") {
            Ok(entries) => entries,
            Err(error) => {
                issues.push(format!("~/{}: {error}", location.join("/")));
                continue;
            }
        };
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            if !matches(*rule, &file_name.to_string_lossy().to_lowercase(), &bundle_id, &name) {
                continue;
            }
            let Ok(meta) = directory.symlink_metadata(&file_name) else { continue };
            if meta.file_type().is_symlink() || meta.dev() != device {
                continue;
            }
            let Ok(modified) = meta.modified().map(|time| time.into_std()) else { continue };
            let bytes = if meta.is_dir() {
                directory.open_dir(&file_name).map_or(0, |child| tree_bytes(&child, device))
            } else {
                meta.len()
            };
            found.push(Leftover {
                location,
                name: file_name,
                category,
                device: meta.dev(),
                inode: meta.ino(),
                modified,
                is_dir: meta.is_dir(),
                bytes,
            });
        }
    }
    (found, issues)
}

fn matches(rule: Rule, entry: &str, bundle_id: &str, name: &str) -> bool {
    match rule {
        Rule::BundleId => entry == bundle_id,
        Rule::BundleOrName => entry == bundle_id || (name.chars().count() >= 4 && entry == name),
        Rule::PlistPrefix => entry.starts_with(&format!("{bundle_id}.")) && entry.ends_with(".plist"),
        Rule::GroupSuffix => entry == bundle_id || entry.ends_with(&format!(".{bundle_id}")),
        Rule::SavedState => entry == format!("{bundle_id}.savedstate"),
        Rule::BinaryCookies => entry == format!("{bundle_id}.binarycookies"),
    }
}

// ponytail: bounded size estimate (MAX_ENTRIES); exact sizing not needed for review.
fn tree_bytes(root: &Dir, device: u64) -> u64 {
    let mut total = 0u64;
    let mut seen = 0usize;
    let Ok(first) = root.try_clone() else { return 0 };
    let mut pending = vec![first];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = directory.read_dir(".") else { continue };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MAX_ENTRIES {
                return total;
            }
            let name = entry.file_name();
            let Ok(meta) = directory.symlink_metadata(&name) else { continue };
            if meta.file_type().is_symlink() || meta.dev() != device {
                continue;
            }
            if meta.is_dir() {
                if let Ok(child) = directory.open_dir(&name) {
                    pending.push(child);
                }
            } else if meta.is_file() {
                total = total.saturating_add(meta.len());
            }
        }
    }
    total
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.to_owned())
}
```

- [ ] **Step 5: `move_leftover`** (`src/cleanup.rs`, `impl SystemTrash` içine)

```rust
    /// Move one reviewed leftover through the same verified Trash rename.
    pub fn move_leftover(&mut self, home: &Dir, item: &scanner::leftovers::Leftover) -> io::Result<()> {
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
                    || meta.modified()?.into_std() != item.modified
                {
                    return Err(io::Error::new(io::ErrorKind::InvalidData, "kalıntı taramadan sonra değişti"));
                }
                Ok(())
            },
            (|| {}, &mut || {}),
        )
    }
```

- [ ] **Step 6: Komutlar** (`src/tauri_commands/apps.rs`)

```rust
static LEFTOVERS: std::sync::Mutex<Option<(u64, std::path::PathBuf, Vec<scanner::leftovers::Leftover>)>> =
    std::sync::Mutex::new(None);

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverDto {
    pub index: usize,
    pub category: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverScanDto {
    pub state_id: u64,
    pub app_name: String,
    pub items: Vec<LeftoverDto>,
    pub total_bytes: u64,
    pub issues: Vec<String>,
}

fn invalid_input(message: &str) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidInput, message.to_owned())
}

pub(crate) fn scan_app_leftovers_at(home: &Path, roots: &[AppScanRoot], app_path: &str) -> std::io::Result<LeftoverScanDto> {
    let (root_path, relative) = roots
        .iter()
        .find_map(|root| {
            let relative = Path::new(app_path).strip_prefix(&root.path).ok()?;
            let is_app = relative.components().count() == 1
                && relative.extension().is_some_and(|extension| extension == "app");
            is_app.then(|| (root.path.clone(), relative.to_path_buf()))
        })
        .ok_or_else(|| invalid_input("uygulama bilinen bir Uygulamalar klasöründe değil"))?;
    let root = SelectedRoot::open(&root_path)?;
    let meta = root.dir.symlink_metadata(&relative)?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(invalid_input("uygulama gerçek bir paket değil"));
    }
    let identity = scanner::leftovers::read_identity(&root.dir.open_dir(&relative)?)?;
    let home_dir = scanner::open_verified_home(home)?;
    let (items, issues) = scanner::leftovers::find(&home_dir, &identity);
    let state_id = super::next_state_id();
    let dto = LeftoverScanDto {
        state_id,
        app_name: identity.name.clone(),
        total_bytes: items.iter().map(|item| item.bytes).sum(),
        items: items
            .iter()
            .enumerate()
            .map(|(index, item)| LeftoverDto {
                index,
                category: item.category.to_owned(),
                path: item.display_path(),
                size_bytes: item.bytes,
            })
            .collect(),
        issues,
    };
    *LEFTOVERS.lock().map_err(|_| std::io::Error::other("kalıntı kilidi bozuk"))? =
        Some((state_id, home.to_path_buf(), items));
    Ok(dto)
}

pub(crate) fn clean_app_leftovers_at(state_id: u64, indexes: &[usize]) -> std::io::Result<AppCleanReportDto> {
    let mut guard = LEFTOVERS.lock().map_err(|_| std::io::Error::other("kalıntı kilidi bozuk"))?;
    match guard.as_ref() {
        Some((stored, _, _)) if *stored == state_id => {}
        _ => return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Kalıntı taraması bulunamadı")),
    }
    let (_, home, items) = guard.take().expect("az önce doğrulandı");
    drop(guard);
    if indexes.iter().any(|&index| index >= items.len()) {
        return Err(invalid_input("geçersiz kalıntı indeksi"));
    }
    let home_dir = scanner::open_verified_home(&home)?;
    scanner::trash_probe::open_trash(&home_dir)?;
    let mut trash = SystemTrash::default();
    let mut dto = AppCleanReportDto::default();
    let mut sizes = Vec::new();
    for &index in indexes {
        let item = &items[index];
        match trash.move_leftover(&home_dir, item) {
            Ok(()) => {
                dto.moved_count += 1;
                dto.freed_bytes += item.bytes;
                sizes.push(item.bytes);
            }
            Err(error) => {
                dto.failed_count += 1;
                dto.issues.push(format!("{}: {error}", item.display_path()));
            }
        }
    }
    super::record_stats_or_issue(&home, OperationKind::Application, StatsCategory::Application, &sizes, &mut dto.issues);
    Ok(dto)
}

#[tauri::command(async)]
pub fn scan_app_leftovers(app_path: String) -> Result<LeftoverScanDto, String> {
    let home = super::get_verified_home()?;
    scan_app_leftovers_at(&home, &app_roots(&home), &app_path).map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn clean_app_leftovers(state_id: u64, indexes: Vec<usize>) -> Result<AppCleanReportDto, String> {
    clean_app_leftovers_at(state_id, &indexes).map_err(|error| error.to_string())
}
```

`src/main.rs`'e `tauri_commands::apps::scan_app_leftovers,` ve `tauri_commands::apps::clean_app_leftovers,` ekle.

- [ ] **Step 7: GREEN gözle, tam test, commit**

Run: `rtk cargo test --test leftovers`, ardından `rtk cargo test`
Expected: PASS

```bash
rtk git add src tests/leftovers.rs
rtk git commit -m "feat: find and trash app leftovers in ~/Library by bundle id"
```

---

### Task 5: Başlangıç aç/kapa backend'i

`launchctl disable gui/<uid>/<label>` kullanıcıya özgü bir geçersiz kılmadır. Dosya değiştirmez, root gerektirmez, geri alınabilir (`enable`) ve bir sonraki oturum açılışında etkili olur. LaunchAgent'lar (hem `~/Library` hem `/Library` altındakiler) `gui/<uid>` alanına yüklendiği için ikisi de aç/kapatılabilir. LaunchDaemon'lar ve `/System` öğeleri salt-okunur kalır.

**Files:**
- Modify: `src/startup.rs`, `src/tauri_commands/system.rs`, `src/main.rs`
- Test: `tests/startup_toggle.rs`

- [ ] **Step 1: Başarısız test** (`tests/startup_toggle.rs`)

```rust
#![allow(dead_code)]
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/startup.rs"]
mod startup;

use std::io;

#[derive(Default)]
struct FakeLaunchctl(Vec<Vec<String>>);
impl startup::Launchctl for FakeLaunchctl {
    fn run(&mut self, args: &[&str]) -> io::Result<String> {
        self.0.push(args.iter().map(|arg| (*arg).to_owned()).collect());
        Ok(String::new())
    }
}

fn agent(dir: &std::path::Path, label: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(
        dir.join(format!("{label}.plist")),
        format!(r#"<?xml version="1.0"?><plist version="1.0"><dict><key>Label</key><string>{label}</string><key>RunAtLoad</key><true/></dict></plist>"#),
    ).unwrap();
}

#[test]
fn parse_disabled_accepts_both_formats() {
    let output = "disabled services = {\n\t\"com.a\" => disabled\n\t\"com.b\" => enabled\n\t\"com.c\" => true\n}\n";
    let set = startup::parse_disabled(output);
    assert!(set.contains("com.a") && set.contains("com.c") && !set.contains("com.b"));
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
    assert_eq!(ctl.0, vec![vec!["disable".to_string(), "gui/501/com.vendor.updater".to_string()]]);

    for label in ["com.apple.sneaky", "com.unknown", "bad label;rm"] {
        assert!(startup::set_agent_enabled(&inventory, 501, label, false, &mut ctl).is_err(), "{label}");
    }
    assert_eq!(ctl.0.len(), 1, "reddedilen etiketler launchctl'e ulaşmamalı");
}
```

- [ ] **Step 2: RED gözle**

Run: `rtk cargo test --test startup_toggle`
Expected: derleme hatası.

- [ ] **Step 3: Uygulama** (`src/startup.rs` sonuna)

```rust
/// Runs `/bin/launchctl`; a trait so tests never touch real launchd state.
pub trait Launchctl {
    fn run(&mut self, args: &[&str]) -> io::Result<String>;
}

pub struct SystemLaunchctl;

impl Launchctl for SystemLaunchctl {
    fn run(&mut self, args: &[&str]) -> io::Result<String> {
        let output = std::process::Command::new("/bin/launchctl").args(args).output()?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(io::Error::other(String::from_utf8_lossy(&output.stderr).trim().to_owned()))
        }
    }
}

/// Labels marked disabled in `launchctl print-disabled gui/<uid>` output
/// (`=> disabled` on macOS 13+, `=> true` on older releases).
pub fn parse_disabled(output: &str) -> std::collections::HashSet<String> {
    output
        .lines()
        .filter_map(|line| {
            let (label, state) = line.trim().split_once("=>")?;
            matches!(state.trim(), "disabled" | "true").then(|| label.trim().trim_matches('"').to_owned())
        })
        .collect()
}

/// Non-Apple LaunchAgents load into `gui/<uid>`; only they may be toggled.
pub fn is_toggleable(entry: &StartupEntry) -> bool {
    entry.category.ends_with("LaunchAgents")
        && !entry.category.starts_with("macOS")
        && !entry.label.starts_with("com.apple.")
}

/// Enable/disable a LaunchAgent for this user only. The label must come
/// from `inventory` and be toggleable; plists are never touched.
pub fn set_agent_enabled(
    inventory: &StartupInventory,
    uid: u32,
    label: &str,
    enabled: bool,
    launchctl: &mut impl Launchctl,
) -> io::Result<()> {
    let well_formed = !label.is_empty()
        && label.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    let known = inventory.entries.iter().any(|entry| entry.label == label && is_toggleable(entry));
    if !well_formed || !known {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bu öğe MacCare'den açılıp kapatılamaz"));
    }
    let target = format!("gui/{uid}/{label}");
    launchctl
        .run(&[if enabled { "enable" } else { "disable" }, &target])
        .map(|_| ())
}
```

- [ ] **Step 4: DTO ve komut** (`src/tauri_commands/system.rs`)

`StartupItemDto`'ya `pub run_at_load: bool, pub keep_alive: bool, pub toggleable: bool, pub enabled: bool` ekle. `scan_startup_at` imzasını `scan_startup_at(home: &Path, disabled: &std::collections::HashSet<String>)` yap ve eşlemede şu alanları doldur: `run_at_load: entry.run_at_load`, `keep_alive: entry.keep_alive`, `toggleable: startup::is_toggleable(entry)`, `enabled: !disabled.contains(&entry.label)`. Eski çağıranları güncelle (`rtk grep -rn "scan_startup_at" src tests`); testler `&Default::default()` geçer.

```rust
fn current_uid() -> u32 {
    // SAFETY: getuid has no preconditions and cannot fail.
    unsafe { libc::getuid() }
}

fn disabled_labels(issues: &mut Vec<String>) -> std::collections::HashSet<String> {
    let target = format!("gui/{}", current_uid());
    match startup::SystemLaunchctl.run(&["print-disabled", &target]) {
        Ok(output) => startup::parse_disabled(&output),
        Err(error) => {
            issues.push(format!("Açık/kapalı durumu okunamadı: {error}"));
            Default::default()
        }
    }
}

#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StartupToggleDto {
    pub label: String,
    pub enabled: bool,
}

#[tauri::command(async)]
pub fn set_startup_item_enabled(label: String, enabled: bool) -> Result<StartupToggleDto, String> {
    let home = super::get_verified_home()?;
    let inventory = startup::scan_standard(&home);
    startup::set_agent_enabled(&inventory, current_uid(), &label, enabled, &mut startup::SystemLaunchctl)
        .map_err(|error| error.to_string())?;
    Ok(StartupToggleDto { label, enabled })
}
```

`scan_startup` komutu `let mut issues = Vec::new(); let disabled = disabled_labels(&mut issues);` ile başlar, `scan_startup_at(&home, &disabled)` çağırır ve `issues`'u sonuca ekler. `use crate::startup::Launchctl;` ekle. `src/main.rs`'e `tauri_commands::system::set_startup_item_enabled,` ekle. `startup` modülü `main.rs`'te `#[allow(dead_code)]` taşıyor; artık kullanıldığı için bu özniteliği kaldır, clippy ölü kod bildirirse kodu sil.

- [ ] **Step 5: GREEN gözle, tam test, commit**

Run: `rtk cargo test`
Expected: PASS

```bash
rtk git add src tests/startup_toggle.rs
rtk git commit -m "feat: per-user LaunchAgent enable/disable via launchctl"
```

---

### Task 6: Çift Dosyalar backend'i — en eski kopyayı koru, okunur klasör

**Files:**
- Modify: `src/tauri_commands/folders.rs` (`scan_duplicates_at`, `DuplicateFileDto`)
- Test: `tests/parity_commands.rs`

- [ ] **Step 1: Başarısız test**

```rust
#[test]
fn duplicate_scan_keeps_oldest_copy_and_reports_folder() {
    let guard = tempfile::tempdir().unwrap();
    let home = canonical(&guard);
    let bytes = vec![7u8; 1_100_000];
    // Alfabetik ilk dosya YENİ olan: eski davranış (index 0) yanlış dosyayı saklardı.
    write(&home.join("Downloads/a/new.bin"), &bytes);
    write(&home.join("Downloads/b/old.bin"), &bytes);
    std::fs::File::options().write(true).open(home.join("Downloads/b/old.bin")).unwrap()
        .set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(86_400)).unwrap();

    let scan = folders_cmd::scan_duplicates_at(&home, &home.join("Downloads")).unwrap();
    let group = &scan.groups[0];
    let keep = group.keep.expect("tutulacak kopya seçilmeli");
    assert!(group.files[keep].path.ends_with("b/old.bin"));
    assert_eq!(group.files[keep].display_folder, "~/Downloads/b");
}
```

> `LAST_SCAN`, `STATES` ve `LEFTOVERS` global durumdur. Bu dosyadaki komut testleri aynı süreçte paralel çalışırsa birbirinin durumunu ezebilir. Dosyada bir `serial()` kilidi varsa yeni testlerin başında onu al; yoksa `tests/e2e_adversarial.rs`'teki `SERIAL` desenini ekle.

- [ ] **Step 2: RED gözle** — `rtk cargo test --test parity_commands duplicate_scan_keeps_oldest` → FAIL (`keep` `None`, `display_folder` yok).

- [ ] **Step 3: Uygulama**

`DuplicateFileDto`'ya `pub display_folder: String` ekle. `scan_duplicates_at` içinde `let result = duplicates::scan(...)` satırını `let mut result` yap ve hemen ardından `duplicates::protect_oldest(&mut result.groups);` çağır. Eşlemede şunu ekle:

```rust
                    display_folder: tilde_folder(home, &path.join(&file.relative_path)),
```

```rust
fn tilde_folder(home: &Path, file: &Path) -> String {
    let parent = file.parent().unwrap_or(file);
    match parent.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => parent.display().to_string(),
    }
}
```

- [ ] **Step 4: GREEN gözle, tam test, commit**

```bash
rtk cargo test
rtk git add src/tauri_commands/folders.rs tests/parity_commands.rs
rtk git commit -m "feat: keep oldest duplicate by default and expose readable folder"
```

---

### Task 7: Ortak tarama akışı (boş → animasyon → sonuçlar), FDA bandı

Her tarama pane'i üç işaretli bölgeye ayrılır:
- `data-scan-idle`: maskot, kısa açıklama, tarama butonu ve seçenekler. Başta görünür.
- `data-scan-progress hidden`: dönen halka ve aşama metni (`role="status" aria-live="polite"`).
- `data-scan-results hidden`: KPI'lar, filtreler, listeler ve yapışkan çubuklar dahil sonuçla ilgili her şey.

Aşama metinleri CCleaner'ın akışından uyarlandı: "Tarama hazırlanıyor…" → "Dosyalar inceleniyor…" → "Sonuçlar derleniyor…". En kısa görünme süresi 1,2 sn'dir; böylece hızlı taramalarda animasyon göz kırpması gibi kalmaz. `reduce-motion` açıksa gecikme ve animasyon yoktur.

**Files:**
- Modify: `ui/app.js` (yardımcılar `showInvokeError`'ın yanına, `app.js:148` civarı), `ui/index.html` (stil bloğu ve FDA bandı), `tests/ui_contract.rs`

- [ ] **Step 1: Başarısız sözleşme testi** (`tests/ui_contract.rs`)

```rust
const SCAN_PANES: [&str; 7] = [
    "view-genel-bakis",
    "view-hizli-temizlik",
    "view-tarayici-temizligi",
    "view-cift-dosyalar",
    "view-fotograflar",
    "view-uygulamalar",
    "view-baslangic",
];

fn tag_with_attr<'a>(pane: &'a str, attr: &str) -> &'a str {
    let at = pane.find(attr).unwrap_or_else(|| panic!("eksik {attr}"));
    let start = pane[..at].rfind('<').unwrap();
    let end = at + pane[at..].find('>').unwrap();
    &pane[start..=end]
}

#[test]
fn scan_panes_hide_results_until_scan() {
    for pane_id in SCAN_PANES {
        let pane = pane_body(INDEX_HTML, pane_id);
        assert!(!tag_with_attr(pane, "data-scan-idle").contains(" hidden"), "{pane_id} idle görünür olmalı");
        for attr in ["data-scan-progress", "data-scan-results"] {
            assert!(tag_with_attr(pane, attr).contains(" hidden"), "{pane_id} {attr} başta gizli olmalı");
        }
        assert!(tag_with_attr(pane, "data-scan-progress").contains("aria-live=\"polite\""));
    }
    assert!(APP_JS.contains("function runScanFlow("));
    assert!(INDEX_HTML.contains("body.reduce-motion .animate-reveal"));
}

#[test]
fn full_disk_access_banner_is_wired() {
    require_id(INDEX_HTML, "fdaBanner");
    require_id(INDEX_HTML, "fdaOpenSettingsBtn");
    assert!(APP_JS.contains("invokeTauri('open_system_settings'"));
}
```

> `pane_body` `hidden` özniteliğinin tam yazımına bakmaz. Gizlilik markup'ta ` hidden` (boşluklu öznitelik) olarak yazılmalı; Tailwind'in `hidden` sınıfı **değil**, çünkü JS `setAttribute('hidden','')` kullanıyor.

- [ ] **Step 2: RED gözle** — `rtk cargo test --test ui_contract` → FAIL.

- [ ] **Step 3: CSS** (`ui/index.html` stil bloğu, `body.reduce-motion` kurallarının yanı)

```css
@keyframes revealUp { from { opacity: 0; transform: translateY(12px); } to { opacity: 1; transform: none; } }
.animate-reveal { animation: revealUp 420ms cubic-bezier(.2,.8,.2,1) both; }
@keyframes scanSpin { to { transform: rotate(360deg); } }
.scan-orb { width: 72px; height: 72px; border-radius: 9999px; border: 6px solid #2C3442; border-top-color: #FF6B6B; animation: scanSpin 900ms linear infinite; }
body.reduce-motion .animate-reveal, body.reduce-motion .scan-orb { animation: none !important; }
[hidden] { display: none !important; }
```

İlerleme bloğu şablonu; T8–T12'de her pane'e kopyalanır:

```html
<div data-scan-progress hidden role="status" aria-live="polite"
     class="flex flex-col items-center justify-center gap-4 py-16 rounded-2xl border-2 border-[#2C3442] bg-surface-container-lowest shadow-[4px_4px_0px_#2C3442]">
  <div class="scan-orb" aria-hidden="true"></div>
  <p data-scan-stage class="font-headline-sm text-headline-sm text-on-surface">Tarama hazırlanıyor…</p>
</div>
```

FDA bandı (`<main>` içeriğinin en üstü):

```html
<div id="fdaBanner" hidden role="alert"
     class="mx-6 mt-4 flex flex-wrap items-center justify-between gap-3 p-4 rounded-2xl border-2 border-[#2C3442] bg-[#FFE9A8] shadow-[3px_3px_0px_#2C3442]">
  <p class="font-body-md text-body-md text-on-surface"><strong>İzin gerekiyor:</strong> MacCare'in dosyaları Çöp Sepeti'ne taşıyabilmesi için Tam Disk Erişimi'ne izin verin, sonra işlemi yeniden deneyin.</p>
  <button id="fdaOpenSettingsBtn" type="button" class="px-4 py-2 rounded-xl bg-[#FF6B6B] text-white font-label-lg border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442]">Ayarları Aç</button>
</div>
```

- [ ] **Step 4: JS yardımcıları** (`ui/app.js`, `showInvokeError` yakınına)

```js
const SCAN_STAGES = ['Tarama hazırlanıyor…', 'Dosyalar inceleniyor…', 'Sonuçlar derleniyor…'];
const SCAN_MIN_MS = 1200;
const waitMs = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

function scanParts(paneId) {
  const pane = document.getElementById(paneId);
  return {
    idle: pane?.querySelector('[data-scan-idle]'),
    progress: pane?.querySelector('[data-scan-progress]'),
    results: pane?.querySelector('[data-scan-results]'),
    stage: pane?.querySelector('[data-scan-stage]'),
  };
}

/** Idle → progress → results. `scanFn` returns the invoke result; the
 *  results region is revealed only when `scanFn` resolves with `ok`. */
async function runScanFlow(paneId, scanFn) {
  const parts = scanParts(paneId);
  const reduce = document.body.classList.contains('reduce-motion');
  parts.idle?.setAttribute('hidden', '');
  parts.results?.setAttribute('hidden', '');
  parts.progress?.removeAttribute('hidden');
  let index = 0;
  if (parts.stage) parts.stage.textContent = SCAN_STAGES[0];
  const timer = setInterval(() => {
    index = Math.min(index + 1, SCAN_STAGES.length - 1);
    if (parts.stage) parts.stage.textContent = SCAN_STAGES[index];
  }, 900);
  try {
    const [result] = await Promise.all([scanFn(), waitMs(reduce ? 0 : SCAN_MIN_MS)]);
    if (result && result.ok === false) {
      parts.idle?.removeAttribute('hidden');
      return result;
    }
    revealScanResults(parts, reduce);
    return result;
  } finally {
    clearInterval(timer);
    parts.progress?.setAttribute('hidden', '');
  }
}

function revealScanResults(parts, reduce) {
  if (!parts.results) return;
  parts.results.removeAttribute('hidden');
  if (reduce) return;
  [...parts.results.children].forEach((child, i) => {
    child.classList.remove('animate-reveal');
    void child.offsetWidth;
    child.style.animationDelay = `${i * 70}ms`;
    child.classList.add('animate-reveal');
  });
}

/** Back to idle (after a clean, or "Yeniden tara"). */
function resetScanFlow(paneId) {
  const parts = scanParts(paneId);
  parts.results?.setAttribute('hidden', '');
  parts.progress?.setAttribute('hidden', '');
  parts.idle?.removeAttribute('hidden');
}

function maybeShowTrashAccessHelp(message) {
  if (String(message || '').includes('Tam Disk Erişimi')) {
    document.getElementById('fdaBanner')?.removeAttribute('hidden');
  }
}
```

`invokeTauriDetailed`'ın döndürdüğü nesnede `ok` alanının adını doğrula (`app.js:115-147`); farklıysa `result.ok === false` koşulunu ona göre uyarla. `showInvokeError` gövdesinin başına `maybeShowTrashAccessHelp(ipcErrorMessage(detailed.error));` ekle. Sonuç raporunda `issues[0]` gösterilen her yere (`app.js:1210`, `1443`, `1696` ve `rtk grep -n "issues\[0\]" ui/app.js` ile bulunan diğerleri) `maybeShowTrashAccessHelp(issues[0]);` ekle. Başlangıçta şu bağlamayı yap:

```js
document.getElementById('fdaOpenSettingsBtn')?.addEventListener('click', async () => {
  await invokeTauri('open_system_settings', { pane: 'fullDiskAccess' });
  document.getElementById('fdaBanner')?.setAttribute('hidden', '');
});
```

- [ ] **Step 5: GREEN gözle (yalnız `full_disk_access_banner_is_wired`)**

`scan_panes_hide_results_until_scan` T8–T12 tamamlanınca geçer. O zamana kadar testi `#[ignore = "T8-T12 ile yeşile döner"]` ile işaretle ve T12 Step 3'te işareti kaldır.

- [ ] **Step 6: Commit**

```bash
rtk git add ui tests/ui_contract.rs
rtk git commit -m "feat(ui): shared scan flow helpers and Full Disk Access banner"
```

---

### Task 8: Genel Bakış — Derin Analiz, boşalt butonu, sahte KPI temizliği

**Files:**
- Modify: `ui/index.html:781-1055`, `ui/app.js:1065-1225` (`initOverviewControls` ve ilgili işleyiciler), `tests/ui_contract.rs`

- [ ] **Step 1: Başarısız sözleşme testi**

```rust
#[test]
fn overview_deep_analysis_and_clean_contract() {
    let pane = pane_body(INDEX_HTML, "view-genel-bakis");
    assert!(!pane.contains("Yakında"), "Genel Bakış'ta 'Yakında' kalmamalı");
    assert!(!opening_tag(pane, "deepScanBtn").contains("disabled"));
    assert!(opening_tag(pane, "cleanBtn").contains(" disabled"), "boşalt tarama öncesi devre dışı");
    for id in ["deepIncludeDownloads", "deepIncludeLarge", "overviewResultList", "overviewRescanBtn"] {
        require_id(pane, id);
    }
    for fake in ["24.8 GB", "142 Görev", "%99.4", "%3.2 Azaldı"] {
        assert!(!pane.contains(fake), "sahte KPI kaldırılmalı: {fake}");
    }
    assert!(APP_JS.contains("invokeTauriDetailed('start_deep_scan'"));
}
```

- [ ] **Step 2: RED gözle** — `rtk cargo test --test ui_contract overview_deep` → FAIL.

- [ ] **Step 3: Markup**

Hero kartı `data-scan-idle` olur. İçinde `quickScanBtn` ("Hızlı Tara") ve `deepScanBtn` ("Derin Analiz"; `disabled`, `opacity-60`, `cursor-not-allowed` ve "Yakında" rozeti kaldırılır) yer alır. Altına iki isteğe bağlı onay kutusu gelir; ikisi de varsayılan **işaretsiz**:

```html
<label class="flex items-center gap-2 font-body-md"><input id="deepIncludeDownloads" type="checkbox" class="w-5 h-5 accent-[#FF6B6B]"> 30 günden eski İndirilenler'i de incele</label>
<label class="flex items-center gap-2 font-body-md"><input id="deepIncludeLarge" type="checkbox" class="w-5 h-5 accent-[#FF6B6B]"> 500 MB üstü büyük dosyaları da incele</label>
```

Statik `targetCache`, `targetDownloads` ve üçüncü hedef satırı (index.html:900-975 arası) ile `selectAllBtn` silinir. Yerine şu gelir:

```html
<section data-scan-results hidden class="flex flex-col gap-4">
  <div id="overviewResultList" class="flex flex-col gap-3"></div>
  <div class="flex flex-wrap items-center justify-between gap-3">
    <p class="font-label-lg uppercase">Seçilen: <span id="overviewCleanableTotal">0 B</span></p>
    <div class="flex gap-3">
      <button id="overviewRescanBtn" type="button" class="px-4 py-3 rounded-xl border-2 border-[#2C3442] font-label-lg uppercase">Yeniden Tara</button>
      <button id="cleanBtn" type="button" disabled class="…mevcut Coral sınıflar… disabled:opacity-50 disabled:cursor-not-allowed">Seçilenleri Çöp Sepeti'ne Taşı</button>
    </div>
  </div>
</section>
```

Arasına T7 ilerleme bloğu (`data-scan-progress hidden`) konur. Sahte KPI rozet metinleri ("24.8 GB", "Bu Ay +6.2 GB", "142 Görev", "%99.4 Başarı", "%3.2 Azaldı", "Koruma Aktif", "Çok Düşük") `—` ile değiştirilir; gerçek değeri `initStatistics` yazar. Sistem göstergeleri (RAM/disk) tarama sonucu değildir, idle'ın dışında görünür kalır.

> Testlerde `targetCacheCheck`, `targetDownloads`, `selectAllBtn` referansı yok (doğrulandı: `rtk grep -rn "targetCacheCheck\|targetDownloads" tests` boş). `app.js` referanslarını Step 4'te kaldır.

- [ ] **Step 4: JS** (eski hızlı tarama/boşalt işleyicilerinin yerine)

```js
const CATEGORY_INFO = {
  Caches: { title: 'Uygulama önbellekleri', hint: 'Uygulamalar gerektiğinde yeniden oluşturur.', preselect: true },
  Logs: { title: 'Günlük dosyaları', hint: 'Eski tanılama kayıtları.', preselect: true },
  Development: { title: 'Geliştirici artıkları', hint: 'Xcode DerivedData ve simülatör önbellekleri.', preselect: true },
  Downloads: { title: 'Eski indirilenler', hint: '30 günden eski indirilen dosyalar. Kişisel olabilir, listeye göz atın.', preselect: false },
  LargeFiles: { title: 'Büyük dosyalar', hint: '500 MB üstü belge ve videolar. Kişisel olabilir, listeye göz atın.', preselect: false },
};

function renderOverviewResults(scan) {
  const list = document.getElementById('overviewResultList');
  const cleanBtn = document.getElementById('cleanBtn');
  const categories = (scan.categories || []).filter((c) => c.itemCount > 0);
  if (categories.length === 0) {
    list.innerHTML = '<p class="p-6 rounded-2xl border-2 border-[#2C3442] font-body-lg">Temizlenecek bir şey bulunamadı. Mac\'in tertemiz.</p>';
    cleanBtn.disabled = true;
    return;
  }
  list.innerHTML = categories.map((c) => {
    const info = CATEGORY_INFO[c.category] || { title: c.category, hint: '', preselect: false };
    const items = (scan.items || []).filter((item) => item.category === c.category);
    const details = items.length ? `<details class="mt-2"><summary class="cursor-pointer font-label-md uppercase">Dosyaları gör (${items.length})</summary><ul class="mt-2 flex flex-col gap-1">${items.map((item) => `<li class="flex justify-between gap-3 text-body-sm"><span class="truncate">${escapeHtml(item.path)}</span><span class="shrink-0">${formatBytes(item.sizeBytes)}</span></li>`).join('')}</ul></details>` : '';
    return `<label class="flex flex-col p-4 rounded-2xl border-2 border-[#2C3442] bg-surface-container-lowest shadow-[3px_3px_0px_#2C3442]">
      <span class="flex items-center gap-3">
        <input type="checkbox" class="w-5 h-5 accent-[#FF6B6B]" data-category="${c.category}" data-bytes="${c.totalBytes}" ${info.preselect ? 'checked' : ''}>
        <span class="flex-1"><span class="font-headline-sm block">${escapeHtml(info.title)}</span><span class="text-body-sm text-on-surface-variant">${escapeHtml(info.hint)}</span></span>
        <span class="text-right"><span class="font-headline-sm block">${formatBytes(c.totalBytes)}</span><span class="text-body-sm">${c.itemCount.toLocaleString('tr-TR')} öğe</span></span>
      </span>${details}</label>`;
  }).join('');
  list.querySelectorAll('input[data-category]').forEach((input) => input.addEventListener('change', updateOverviewSelection));
  updateOverviewSelection();
}

function updateOverviewSelection() {
  const checked = [...document.querySelectorAll('#overviewResultList input[data-category]:checked')];
  const bytes = checked.reduce((sum, input) => sum + Number(input.dataset.bytes || 0), 0);
  document.getElementById('overviewCleanableTotal').textContent = formatBytes(bytes);
  document.getElementById('cleanBtn').disabled = checked.length === 0;
}

async function runOverviewScan(deep) {
  const options = {
    downloads: document.getElementById('deepIncludeDownloads').checked,
    largeFiles: document.getElementById('deepIncludeLarge').checked,
  };
  const result = await runScanFlow('view-genel-bakis', () =>
    deep ? invokeTauriDetailed('start_deep_scan', { options }) : invokeTauriDetailed('start_quick_scan'));
  if (!result.ok) {
    showInvokeError(document.getElementById(deep ? 'deepScanBtn' : 'quickScanBtn'), result);
    return;
  }
  renderOverviewResults(result.data);
}
```

`invokeTauriDetailed` dönüş alanlarını (`ok`/`data`/`error`) `app.js:115-147`'de doğrula ve isimleri uyarla.

`quickScanBtn` → `runOverviewScan(false)`, `deepScanBtn` → `runOverviewScan(true)`, `overviewRescanBtn` → `resetScanFlow('view-genel-bakis')`. `cleanBtn` işleyicisi `categories`'i şuradan alır: `[...document.querySelectorAll('#overviewResultList input[data-category]:checked')].map((i) => i.dataset.category)`. Onay modalında Downloads veya LargeFiles seçiliyse `warningText: 'Seçimin kişisel dosyalar içeriyor. Dosyalar Çöp Sepeti\'nden geri alınabilir.'` ver. Başarılı ya da başarısız her temizlikten sonra backend durumu tükendiği için `resetScanFlow('view-genel-bakis')` çağır ve `cleanBtn.disabled = true` yap. `kpi1_val`'i temizlenebilir baytla canlandıran satırı (`app.js:1117-1123`) sil (A10). Robot sözü/damga efektleri isteğe bağlı olarak `renderOverviewResults` sonunda tutulabilir.

- [ ] **Step 5: GREEN gözle, commit**

```bash
rtk cargo test --test ui_contract
rtk git add ui tests/ui_contract.rs
rtk git commit -m "feat(ui): overview deep analysis with scan-then-reveal results"
```

---

### Task 9: Çift Dosyalar — anlaşılır sonuçlar

Hedef görünüm: Her grup bir kart. Başlıkta küçük resim (görseller için `convertFileSrc`, diğerleri için tür ikonu), dosya adı, "**3 yerde aynı dosya**" ve "**2,5 MB kazanırsın**" yazar. Kart açılınca her kopya bir satır: klasör (`~/Downloads/a`), tarih ("12 Mar 2025"), boyut ve rozet ("En eski · Saklanacak" veya "Kopya · Çöpe gidecek"). Hangisinin saklanacağı radyo düğmesiyle değiştirilebilir. Varsayılan "Önerilen seçim"dir: tüm gruplar dahil, en eski saklanır. Tek buton tüm seçili grupları temizler.

**Files:**
- Modify: `ui/index.html:1419-1647` ve **`index.html:2475-2650` arasındaki inline `<script>` tamamen silinir**
- Modify: `ui/app.js` — `renderDuplicateGroups` (`1999`), `updateDupCompareCard` (`1910`), `renderCopiesList` (`1816`) ve sıralama/tür filtresi kodu tek renderer ile değiştirilir; `runDuplicateScan` (`1963`) `runScanFlow`'a alınır
- Test: `tests/ui_contract.rs`

- [ ] **Step 1: Başarısız sözleşme testi**

```rust
#[test]
fn duplicate_results_are_plain_language_single_renderer() {
    let pane = pane_body(INDEX_HTML, "view-cift-dosyalar");
    assert!(!pane.contains(">BLAKE3") && !pane.contains("BLAKE3 Doğrulamalı"), "teknik jargon görünmemeli");
    for gone in ["dupCompareCard", "dupOrigCard", "dupCopiesList", "dupSmartHint"] {
        assert!(!pane.contains(&format!("id=\"{gone}\"")), "{gone} kaldırılmalı");
    }
    for id in ["dupScanBtn", "dupGroupsList", "dupSelectRecommendedBtn", "dupSelectNoneBtn", "dupIssuesNote"] {
        require_id(pane, id);
    }
    assert_eq!(INDEX_HTML.matches("<script").count(), 1, "inline script kaldırılmalı");
    assert!(APP_JS.contains("selection: dupView.groups"), "tüm seçili gruplar gönderilmeli");
}
```

> Mevcut `dup_clean_button_lives_in_sticky_bar` ve `duplicate_type_filter_chip_contract` testleri değişmeden geçmeli. `dupTypeAudio` (data-kind="audio") çipi eklenebilir; ekleniyorsa sözleşme listesine de ekle.

- [ ] **Step 2: RED gözle** — `rtk cargo test --test ui_contract duplicate_results` → FAIL.

- [ ] **Step 3: Markup**

- Kapsam çipleri (`dupPreset*`, `dupSelectFolderBtn`) artık yalnız kapsamı seçer, taramayı başlatmaz. Kapsam kartının altına `dupScanBtn` ("Kopyaları Bul", Coral) eklenir. Kapsam kartı ve buton `data-scan-idle` içindedir.
- Başlık rozeti "BLAKE3 Doğrulamalı" → `<span title="Dosyalar bayt bayt karşılaştırıldı">İçerik birebir aynı</span>`.
- `data-scan-results hidden` içine şunlar girer: 3 KPI (`dupKpiGroups` "Kopya grubu", `dupKpiCopies` "Fazla kopya", `dupKpiReclaim` "Kazanılabilir alan"; "Bütünlük Denetimi/BLAKE3" kutusu silinir), tür çipleri, sıralama (`dupSortSelect`: "En çok yer kaplayan", "En çok kopyası olan", "Ada göre"), seçim düğmeleri, `dupGroupsList` (tam genişlik; sağ "Karşılaştırma vitrini" sütunu silinir), `<p id="dupIssuesNote" hidden>` ve `dupStickyBar` (id'ler aynı).
- T7 ilerleme bloğu eklenir.

- [ ] **Step 4: JS — tek durum, tek renderer**

```js
const dupView = { stateId: null, groups: [], filter: 'all', sort: 'size', expanded: new Set() };
const DUP_ARCHIVE = /\.(zip|rar|7z|tar|gz|bz2|xz|dmg|iso|pkg)$/i;

function dupKindOf(file) {
  if (DUP_ARCHIVE.test(file.path)) return 'archive';
  return { Video: 'video', Resim: 'image', Belge: 'doc', Müzik: 'audio' }[file.kind] || 'other';
}

function dupWasted(group) {
  return group.files.reduce((sum, f, i) => sum + (group.remove.has(i) ? f.sizeBytes : 0), 0);
}

function dupInitGroups(groups) {
  return groups.map((g, index) => {
    const keep = g.keep ?? 0;
    return { index, files: g.files, keep, included: true, remove: new Set(g.files.map((_, i) => i).filter((i) => i !== keep)) };
  });
}

function dupDate(seconds) {
  return new Date(seconds * 1000).toLocaleDateString('tr-TR', { day: 'numeric', month: 'short', year: 'numeric' });
}

function dupThumb(file) {
  const convert = window.__TAURI__?.core?.convertFileSrc;
  if (dupKindOf(file) === 'image' && convert) {
    return `<img src="${convert(file.path)}" alt="" class="w-12 h-12 rounded-lg object-cover border-2 border-[#2C3442]">`;
  }
  const icon = { video: 'movie', archive: 'folder_zip', doc: 'description', audio: 'music_note' }[dupKindOf(file)] || 'draft';
  return `<span class="material-symbols-outlined w-12 h-12 grid place-items-center rounded-lg border-2 border-[#2C3442]">${icon}</span>`;
}

function renderDupResults() {
  const list = document.getElementById('dupGroupsList');
  let groups = dupView.groups.filter((g) => dupView.filter === 'all' || dupKindOf(g.files[0]) === dupView.filter);
  const sorters = {
    size: (a, b) => dupWasted(b) - dupWasted(a),
    copies: (a, b) => b.files.length - a.files.length,
    name: (a, b) => dupBaseName(a.files[0].path).localeCompare(dupBaseName(b.files[0].path), 'tr'),
  };
  groups = [...groups].sort(sorters[dupView.sort] || sorters.size);
  list.innerHTML = groups.map((g) => {
    const open = dupView.expanded.has(g.index);
    const rows = g.files.map((f, i) => {
      const keep = i === g.keep;
      return `<li class="flex flex-wrap items-center gap-3 p-3 rounded-xl border-2 ${keep ? 'border-[#2BB673] bg-[#E9FBF1]' : 'border-[#2C3442]/20'}">
        <label class="flex items-center gap-2"><input type="radio" name="dupKeep${g.index}" data-group="${g.index}" data-keep="${i}" ${keep ? 'checked' : ''} class="accent-[#2BB673]"> <span class="font-label-md">Bunu sakla</span></label>
        <span class="flex-1 min-w-0"><span class="block truncate font-body-md">${escapeHtml(f.displayFolder || f.path)}</span><span class="text-body-sm text-on-surface-variant">${dupDate(f.modifiedUnixSeconds)} · ${formatBytes(f.sizeBytes)}</span></span>
        <span class="px-2 py-0.5 rounded-full border border-[#2C3442] font-label-sm uppercase">${keep ? 'Saklanacak' : (g.remove.has(i) ? 'Çöpe gidecek' : 'Dokunulmayacak')}</span>
        ${keep ? '' : `<input type="checkbox" aria-label="Bu kopyayı çöpe taşı" data-group="${g.index}" data-remove="${i}" ${g.remove.has(i) ? 'checked' : ''} class="w-5 h-5 accent-[#FF6B6B]">`}
        <button type="button" class="dup-reveal underline font-label-sm" data-path="${escapeHtml(f.path)}">Finder'da göster</button>
      </li>`;
    }).join('');
    return `<article class="rounded-2xl border-2 border-[#2C3442] bg-surface-container-lowest shadow-[3px_3px_0px_#2C3442]">
      <header class="flex items-center gap-3 p-4">
        <input type="checkbox" aria-label="Bu grubu temizliğe dahil et" data-include="${g.index}" ${g.included ? 'checked' : ''} class="w-5 h-5 accent-[#FF6B6B]">
        ${dupThumb(g.files[0])}
        <button type="button" data-toggle="${g.index}" aria-expanded="${open}" class="flex-1 min-w-0 text-left">
          <span class="block truncate font-headline-sm">${escapeHtml(dupBaseName(g.files[0].path))}</span>
          <span class="text-body-sm text-on-surface-variant">${g.files.length} yerde aynı dosya · ${formatBytes(dupWasted(g))} kazanırsın</span>
        </button>
        <span class="material-symbols-outlined" aria-hidden="true">${open ? 'expand_less' : 'expand_more'}</span>
      </header>
      ${open ? `<ul class="flex flex-col gap-2 px-4 pb-4">${rows}</ul>` : ''}
    </article>`;
  }).join('');
  updateDupTotals();
}

function updateDupTotals() {
  const included = dupView.groups.filter((g) => g.included && g.remove.size > 0);
  const copies = included.reduce((n, g) => n + g.remove.size, 0);
  const bytes = included.reduce((n, g) => n + dupWasted(g), 0);
  document.getElementById('dupKpiGroups').textContent = `${dupView.groups.length}`;
  document.getElementById('dupKpiCopies').textContent = `${dupView.groups.reduce((n, g) => n + g.files.length - 1, 0)}`;
  document.getElementById('dupKpiReclaim').textContent = formatBytes(dupView.groups.reduce((n, g) => n + g.files.slice(1).reduce((s, f) => s + f.sizeBytes, 0), 0));
  document.getElementById('dupStickySummary').textContent = copies
    ? `${included.length} grup · ${copies} kopya · ${formatBytes(bytes)}`
    : 'Seçili kopya yok';
  document.getElementById('dupCleanBtn').disabled = copies === 0;
  syncCtaPulse?.();
}
```

Olay devri `dupGroupsList` üzerine bir kez bağlanır:
- `data-toggle` → `expanded` aç/kapa
- `data-include` → `included`
- `data-keep` → `keep` değişir; `remove` bu durumda "saklanan hariç hepsi" olarak yeniden kurulur
- `data-remove` → `remove` ekle/çıkar
- `.dup-reveal` → mevcut `open_in_finder` çağrısı

Her olaydan sonra `renderDupResults()` çağrılır. `dupSelectRecommendedBtn` `dupInitGroups`'u yeniden uygular. `dupSelectNoneBtn` tüm `included`'ı false yapar. Tür çipleri ve `dupSortSelect` `dupView.filter` / `dupView.sort` değerini değiştirip yeniden render eder.

Tarama ve temizlik:

```js
async function runDuplicateScan(folderPath) {
  const result = await runScanFlow('view-cift-dosyalar', () => invokeTauriDetailed('scan_duplicates', { folder: folderPath }));
  if (!result.ok) { showInvokeError(document.getElementById('dupScanBtn'), result); return; }
  dupView.stateId = result.data.stateId;
  dupView.groups = dupInitGroups(result.data.groups);
  dupView.expanded = new Set(dupView.groups.slice(0, 1).map((g) => g.index));
  const note = document.getElementById('dupIssuesNote');
  note.hidden = !result.data.issues.length;
  note.textContent = `${result.data.issues.length} dosya okunamadı ve atlandı.`;
  renderDupResults();
}

async function cleanSelectedDuplicates() {
  const payload = {
    stateId: dupView.stateId,
    selection: dupView.groups
      .filter((g) => g.included && g.remove.size > 0)
      .map((g) => ({ groupIndex: g.index, keepIndex: g.keep, removeIndexes: [...g.remove] })),
  };
  // mevcut onay modalı + invokeTauriDetailed('clean_duplicates', payload) + sonuç mesajı
}
```

Sözleşme testi `selection: dupView.groups` dizesini aradığı için `selection:` anahtarı nesne değişmezinde bu şekilde yazılmalı. Mevcut `clean_duplicates` çağrısındaki argüman adlarını (`folder`, `stateId`, `selection`) koru; `rtk grep -n "clean_duplicates" ui/app.js` ile doğrula. Temizlikten sonra backend durumu tükenir (`take_state`), bu yüzden `resetScanFlow('view-cift-dosyalar')` çağrılır.

- [ ] **Step 5: GREEN gözle, commit**

```bash
rtk cargo test --test ui_contract
rtk git add ui tests/ui_contract.rs
rtk git commit -m "feat(ui): plain-language duplicate groups with recommended selection"
```

---

### Task 10: Uygulamalar — kaldırırken kalıntılar ve kaynak etiketi

**Files:**
- Modify: `ui/app.js:2784-2938` (`scan_apps` işleyicisi, `renderAppsList`, `.app-uninstall-btn`), `ui/index.html:1811-1863`, `src/tauri_commands/apps.rs:60-69`, `tests/ui_contract.rs`

- [ ] **Step 1: Başarısız sözleşme testi**

```rust
#[test]
fn uninstall_flow_offers_leftovers() {
    assert!(APP_JS.contains("invokeTauriDetailed('scan_app_leftovers'"));
    assert!(APP_JS.contains("invokeTauriDetailed('clean_app_leftovers'"));
    require_id(pane_body(INDEX_HTML, "view-uygulamalar"), "appLeftoverToggle");
}
```

- [ ] **Step 2: RED gözle**

- [ ] **Step 3: Kaynak etiketi** (`src/tauri_commands/apps.rs:60-69`)

`/Applications` kökünün `source` değeri `"System"` → `"Shared"` olur; arayüzde "Uygulamalar klasörü" diye gösterilir. `~/Applications` için "Kişisel" gösterilir. `app.js`'te `source === 'System'` karşılaştırmalarını `'Shared'` olarak güncelle (`rtk grep -n "'System'" ui/app.js`). Ölü `/System` koruma kontrolünü (`app.js:2861`) kaldır.

- [ ] **Step 4: Kaldırma akışı**

Mevcut onay modal'ının yanına (`index.html`, diğer modalların yanı) şu ayrıntı modalını ekle:

```html
<div id="appLeftoverModal" hidden role="dialog" aria-modal="true" aria-labelledby="appLeftoverTitle" class="fixed inset-0 z-50 grid place-items-center bg-black/40 p-4">
  <div class="w-full max-w-lg max-h-[80vh] overflow-auto rounded-2xl border-2 border-[#2C3442] bg-surface p-6 shadow-[4px_4px_0px_#2C3442]">
    <h2 id="appLeftoverTitle" class="font-headline-md"></h2>
    <p id="appLeftoverSummary" class="mt-2 font-body-md"></p>
    <label class="mt-4 flex items-center gap-2 font-label-lg"><input id="appLeftoverToggle" type="checkbox" checked class="w-5 h-5 accent-[#FF6B6B]"> Kalıntıları da Çöp Sepeti'ne taşı</label>
    <ul id="appLeftoverList" class="mt-3 flex flex-col gap-1 text-body-sm"></ul>
    <div class="mt-6 flex justify-end gap-3">
      <button id="appLeftoverCancel" type="button" class="px-4 py-2 rounded-xl border-2 border-[#2C3442] font-label-lg">Vazgeç</button>
      <button id="appLeftoverConfirm" type="button" class="px-4 py-2 rounded-xl bg-[#FF6B6B] text-white border-2 border-[#2C3442] font-label-lg">Kaldır</button>
    </div>
  </div>
</div>
```

> Modal pane dışında duruyorsa test `pane_body(…"view-uygulamalar")` yerine `INDEX_HTML` üzerinde `require_id` kullanmalı. Modalın yerine göre Step 1'deki testi uyarla.

`.app-uninstall-btn` işleyicisi:

```js
async function uninstallWithLeftovers(app, triggerButton) {
  const scan = await invokeTauriDetailed('scan_app_leftovers', { appPath: app.path });
  const leftovers = scan.ok ? scan.data : { stateId: null, items: [], totalBytes: 0 };
  const confirmed = await showLeftoverModal(app, leftovers);
  if (!confirmed) return;
  const removed = await invokeTauriDetailed('uninstall_apps', { selection: [app.path] });
  if (!removed.ok || removed.data.movedCount === 0) {
    showInvokeError(triggerButton, removed.ok ? { error: removed.data.issues[0] } : removed);
    return;
  }
  let extra = { movedCount: 0, freedBytes: 0, issues: [] };
  if (confirmed.withLeftovers && leftovers.items.length) {
    const cleaned = await invokeTauriDetailed('clean_app_leftovers', {
      stateId: leftovers.stateId,
      indexes: leftovers.items.map((item) => item.index),
    });
    if (cleaned.ok) extra = cleaned.data;
    else maybeShowTrashAccessHelp(ipcErrorMessage(cleaned.error));
  }
  const freed = removed.data.freedBytes + extra.freedBytes;
  showResultMotion(triggerButton, true,
    extra.movedCount
      ? `${app.name} ve ${extra.movedCount} kalıntı (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`
      : `${app.name} (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
  // mevcut: installedApps'tan çıkar, renderAppsList, istatistik yenile
}

function showLeftoverModal(app, leftovers) {
  const modal = document.getElementById('appLeftoverModal');
  document.getElementById('appLeftoverTitle').textContent = `${app.name} kaldırılsın mı?`;
  document.getElementById('appLeftoverSummary').textContent = leftovers.items.length
    ? `Uygulama (${formatBytes(app.sizeBytes)}) ve ${leftovers.items.length} kalıntı (${formatBytes(leftovers.totalBytes)}) bulundu. Hepsi Çöp Sepeti'nden geri alınabilir.`
    : `Uygulama (${formatBytes(app.sizeBytes)}) Çöp Sepeti'ne taşınacak. Kalıntı bulunamadı.`;
  const toggle = document.getElementById('appLeftoverToggle');
  toggle.checked = true;
  toggle.closest('label').hidden = leftovers.items.length === 0;
  document.getElementById('appLeftoverList').innerHTML = leftovers.items
    .map((item) => `<li class="flex justify-between gap-3"><span class="truncate"><b>${escapeHtml(item.category)}</b> · ${escapeHtml(item.path)}</span><span class="shrink-0">${formatBytes(item.sizeBytes)}</span></li>`)
    .join('');
  modal.hidden = false;
  return new Promise((resolve) => {
    const done = (value) => { modal.hidden = true; resolve(value); };
    document.getElementById('appLeftoverConfirm').onclick = () => done({ withLeftovers: toggle.checked });
    document.getElementById('appLeftoverCancel').onclick = () => done(null);
    modal.onkeydown = (event) => { if (event.key === 'Escape') done(null); };
  });
}
```

Mevcut "kart uçuşu" hareketi korunabilir; çağrıyı `showResultMotion` öncesine koy. `scan_apps` işleyicisi `runScanFlow('view-uygulamalar', …)` ile sarılır. Pane markup'ı `data-scan-idle` (hero + `appsScanBtn`), ilerleme bloğu ve `data-scan-results hidden` (çipler, arama, sıralama, liste, `appsEmptyState`) olarak bölünür.

- [ ] **Step 5: GREEN gözle, tam test, commit**

```bash
rtk cargo test
rtk git add ui src/tauri_commands/apps.rs tests/ui_contract.rs
rtk git commit -m "feat(ui): uninstall shows and trashes app leftovers"
```

---

### Task 11: Başlangıç — sade aç/kapa listesi

Yeni düzen yukarıdan aşağıya:
1. Tek satır açıklama ve arama.
2. **"Uygulamaların başlangıç öğeleri"**: yalnız `toggleable` öğeler. Her satırda okunur ad (etiketten türetilir: `com.google.keystone.agent` → "Google Keystone"), alt satırda "Açılışta çalışır" / "Sürekli çalışır" ve sağda bir anahtar (`role="switch"`, `aria-checked`).
3. Katlanır **"Arka plan hizmetleri (salt okunur) — N"** (`<details id="startupReadonlyDetails">`): LaunchDaemon'lar.
4. macOS'un kendi `/System` öğeleri listelenmez; yalnız "macOS'un N hizmeti gizlendi" notu gösterilir.
5. Alt not: "Oturum açma öğelerinin tamamı Sistem Ayarları › Genel › Oturum Açma Öğeleri'ndedir." ve `startupOpenLoginItemsBtn` (`open_system_settings` `loginItems`).

Kaldırılanlar: bilgi kutusu, 2 KPI, 5 çip, 2 rehber kartı.

**Files:**
- Modify: `ui/index.html:1868-1984`, `ui/app.js:2969-3245`, `tests/ui_contract.rs` (`startup_group_and_filter_contract` yeniden yazılır)

- [ ] **Step 1: Sözleşme testini değiştir**

`startup_group_and_filter_contract`'ı sil ve yerine şunu koy:

```rust
#[test]
fn startup_is_a_simple_toggle_list() {
    let pane = pane_body(INDEX_HTML, "view-baslangic");
    for id in ["startupSearchInput", "startupListContainer", "startupCountBadge", "startupReadonlyDetails", "startupOpenLoginItemsBtn"] {
        require_id(pane, id);
    }
    for gone in ["startupFilterAll", "startupFilterBoot", "startupSummaryTotal"] {
        assert!(!pane.contains(&format!("id=\"{gone}\"")), "{gone} kaldırılmalı");
    }
    assert!(pane.contains("LaunchAgent"), "LaunchAgent/Daemon alt kümesi ifadesi korunmalı");
    assert!(APP_JS.contains("invokeTauriDetailed('set_startup_item_enabled'"));
    assert!(APP_JS.contains("role=\"switch\""));
}
```

- [ ] **Step 2: RED gözle**

- [ ] **Step 3: Markup**

Idle bölgesinde hero, tek satır açıklama ("MacCare yalnız LaunchAgent/Daemon alt kümesini gösterir; kapattığın öğe bir sonraki oturum açılışında başlamaz.") ve `startupScanBtn` bulunur. Ardından ilerleme bloğu gelir. `data-scan-results hidden` içinde şunlar yer alır: `startupSearchInput`, `startupCountBadge`, `startupListContainer` (aç/kapatılabilir liste), `<details id="startupReadonlyDetails">` ve içinde `startupReadonlyList`, `startupHiddenNote` ve alt not ile `startupOpenLoginItemsBtn`.

- [ ] **Step 4: JS**

```js
const STARTUP_NOISE = new Set(['com', 'org', 'net', 'io', 'de', 'app', 'agent', 'helper', 'daemon', 'launcher', 'plist', 'service', 'xpc']);

function friendlyStartupName(label) {
  const words = label.split(/[.\-_]/).filter((w) => w && !STARTUP_NOISE.has(w.toLowerCase()));
  const picked = words.slice(0, 2).map((w) => w.charAt(0).toUpperCase() + w.slice(1));
  return picked.join(' ') || label;
}

function startupToggleRow(item) {
  const state = item.keepAlive ? 'Sürekli çalışır' : (item.runAtLoad ? 'Açılışta çalışır' : 'Gerektiğinde çalışır');
  return `<li class="flex items-center gap-4 p-4 rounded-2xl border-2 border-[#2C3442] bg-surface-container-lowest">
    <span class="flex-1 min-w-0">
      <span class="block font-headline-sm truncate">${escapeHtml(friendlyStartupName(item.label))}</span>
      <span class="block text-body-sm text-on-surface-variant truncate" title="${escapeHtml(item.path)}">${escapeHtml(item.label)} · ${state}</span>
    </span>
    <button type="button" role="switch" aria-checked="${item.enabled}" aria-label="${escapeHtml(friendlyStartupName(item.label))} başlangıçta çalışsın"
      data-startup-label="${escapeHtml(item.label)}"
      class="relative w-14 h-8 rounded-full border-2 border-[#2C3442] transition-colors ${item.enabled ? 'bg-[#2BB673]' : 'bg-[#D9D4CA]'}">
      <span class="absolute top-0.5 ${item.enabled ? 'left-6' : 'left-0.5'} w-6 h-6 rounded-full bg-white border-2 border-[#2C3442] transition-all"></span>
    </button>
  </li>`;
}

function renderStartupList() {
  const query = startupSearchQuery.trim().toLowerCase();
  const visible = startupItems.filter((item) => !item.path.startsWith('/System/'));
  const matches = (item) => !query || item.label.toLowerCase().includes(query) || friendlyStartupName(item.label).toLowerCase().includes(query);
  const toggleable = visible.filter((item) => item.toggleable && matches(item));
  const readonly = visible.filter((item) => !item.toggleable && matches(item));
  document.getElementById('startupListContainer').innerHTML = toggleable.length
    ? `<ul class="flex flex-col gap-3">${toggleable.map(startupToggleRow).join('')}</ul>`
    : '<p class="p-4 font-body-md">Aç/kapatılabilir başlangıç öğesi bulunamadı.</p>';
  document.getElementById('startupCountBadge').textContent = `${toggleable.length} öğe`;
  document.getElementById('startupReadonlyList').innerHTML = readonly
    .map((item) => `<li class="truncate text-body-sm" title="${escapeHtml(item.path)}">${escapeHtml(friendlyStartupName(item.label))} <span class="text-on-surface-variant">· ${escapeHtml(item.label)}</span></li>`)
    .join('');
  document.querySelector('#startupReadonlyDetails summary').textContent = `Arka plan hizmetleri (salt okunur) — ${readonly.length}`;
  const hidden = startupItems.length - visible.length;
  document.getElementById('startupHiddenNote').textContent = hidden ? `macOS'un kendi ${hidden} hizmeti gizlendi.` : '';
}

async function toggleStartupItem(button) {
  const label = button.dataset.startupLabel;
  const item = startupItems.find((entry) => entry.label === label);
  const next = !item.enabled;
  if (!next) {
    const ok = await showConfirmModal({
      title: `${friendlyStartupName(label)} kapatılsın mı?`,
      description: 'Bir sonraki oturum açılışında başlamaz. İstediğin zaman yeniden açabilirsin; dosyalara dokunulmaz.',
    });
    if (!ok) return;
  }
  button.disabled = true;
  const result = await invokeTauriDetailed('set_startup_item_enabled', { label, enabled: next });
  button.disabled = false;
  if (!result.ok) { showInvokeError(button, result); return; }
  item.enabled = next;
  renderStartupList();
}
```

`startupListContainer` üzerine tek bir olay devri: `[role="switch"]` tıklaması → `toggleStartupItem`. Eski çip/özet/rehber kodunu sil: `startupActiveSource`, `startupActiveState`, `startupRowHtml`, `bindStartupRows` ve sezgisel açıklama sözlüğü (`app.js:2978-3001`) artık gerekmiyorsa kaldır. `startupScanBtn` işleyicisini `runScanFlow('view-baslangic', …)` ile sar. `startupOpenLoginItemsBtn` → `invokeTauri('open_system_settings', { pane: 'loginItems' })`.

- [ ] **Step 5: GREEN gözle, commit**

```bash
rtk cargo test --test ui_contract
rtk git add ui tests/ui_contract.rs
rtk git commit -m "feat(ui): simplify startup screen into a LaunchAgent toggle list"
```

---

### Task 12: Kalan tarama ekranları ve küçük denetim düzeltmeleri

**Files:**
- Modify: `ui/index.html` (Hızlı Temizlik `1060-1210`, Tarayıcı `1215-1415`, Fotoğraflar `1652-1806`, Sistem İzleme `2155-2163`), `ui/app.js` (`1321-1401`, `1529-1600`, `2290-2345`, `2478`), `tests/ui_contract.rs`

- [ ] **Step 1: Hızlı Temizlik**

`data-scan-idle`: hero + `qcScanBtn`. Ardından ilerleme bloğu. `data-scan-results hidden`: 3 kategori kartı, Çöp kartı, `qcDevInfoCard` ve durum terminali. Sahte ilerleme (`app.js:1328` %45 → `1348` %100) silinir; `runScanFlow` aşama metni yeterli. Temizlikten sonra `resetScanFlow('view-hizli-temizlik')` çağrılır (backend durumu T2 ile tükeniyor).

- [ ] **Step 2: Tarayıcı ve Fotoğraflar**

Tarayıcı: filtre çubuğu ve 3 tarayıcı kartı `data-scan-results hidden` içine taşınır; idle'da hero + `browserScanBtn` kalır. Fotoğraflar: kapsam çipleri artık taramayı başlatmaz (`app.js:2290` otomatik taramayı kaldır), yalnız kapsamı seçer; `photosScanBtn` taramayı başlatır. Kategori kartları, filtre çipleri, `photosReviewPanel` ve `photosStickyBar` `data-scan-results` içine girer. `#photosReviewPanel` artık pane sonuna değil (`app.js:2478`), markup'ta sticky bar'dan **önce** duran sabit bir kapsayıcıya render edilir. Kategori kartı metinleri kırılgan seçici (`app.js:2333`) yerine id'lerle yazılır.

- [ ] **Step 3: Küçük düzeltmeler**

- Sistem İzleme'deki ölü "RAM Purge (Root Gerekir)" butonu (`index.html:2155-2163`) silinir.
- T7'deki `#[ignore]` işareti `scan_panes_hide_results_until_scan` testinden kaldırılır.

- [ ] **Step 4: GREEN gözle, commit**

```bash
rtk cargo test --test ui_contract
rtk git add ui tests/ui_contract.rs
rtk git commit -m "feat(ui): scan-then-reveal flow on quick clean, browser and photos"
```

---

### Task 13: Kapılar, CUA doğrulaması, devir notu

- [ ] **Step 1: Tam kapılar**

```bash
rtk cargo test
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk git diff --check
```

Expected: hepsi yeşil. Test sayısını devir notuna yaz.

- [ ] **Step 2: Gerçek uygulamada doğrulama** (`rtk cargo run`, CUA; kompakt 800×600 ve geniş boyut)

Her ekran için: açılışta sonuç bileşeni yok → tara → dönen halka ve aşama metinleri → sonuçlar sırayla beliriyor. Hareket azaltma açıkken animasyon yok.

İzin senaryosu:
1. Tam Disk Erişimi **yokken** Genel Bakış → Hızlı Tara → seç → Taşı. Beklenen: tek iletili FDA bandı; "Ayarları Aç" doğru bölmeyi açar.
2. İzin verilip uygulama yeniden başlatıldıktan sonra aynı akış. Beklenen: "N öğe taşındı".
3. İkinci tıklama mümkün değil (buton devre dışı, ekran idle'a döndü).

Derin Analiz: iki kutu işaretsizken İndirilenler/Büyük Dosyalar satırı yok. İşaretliyken satırlar var, varsayılan olarak seçili değil, "Dosyaları gör" listeyi açıyor.

Çift Dosyalar: bir test klasöründe en eskinin "Saklanacak" olduğu doğrulanır; birden çok grup tek seferde temizlenir.

Uygulamalar: **yalnız bu iş için oluşturulmuş sahte bir test uygulamasıyla** (`~/Applications/MacCareTest.app` + `~/Library/Caches/com.maccare.test`) kalıntı modalı ve taşıma doğrulanır. Gerçek uygulamalarla deneme yapılmaz.

Başlangıç: yalnız bu iş için `~/Library/LaunchAgents/com.maccare.test.plist` oluşturulur; anahtar kapatılır, `launchctl print-disabled gui/$UID | grep maccare` ile `disabled` görülür, yeniden açılır, ardından test plist'i elle Çöp Sepeti'ne taşınır.

- [ ] **Step 3: Devir notu**

`notes/session-logs/2026-10-08-maccare-handoff.md` ve `AGENTS.md` "Current handoff" bölümüne şunları ekle: FDA gerekliliği, Derin Analiz kapsamı, kalıntı konum listesi, başlangıç aç/kapa sınırları ve yeni test suite'leri.

- [ ] **Step 4: Commit**

```bash
rtk git add AGENTS.md notes/session-logs/2026-10-08-maccare-handoff.md
rtk git commit -m "docs: handoff for deep analysis, leftovers and startup toggles"
```

---

## Kapsam dışı (bilinçli)

- **Finder geri dönüşümünü tüm kategorilere genellemek** (FDA olmadan taşıma): AGENTS.md'nin capability-relative no-clobber garantisinden ödün verir ve her dosya için Finder Automation gerektirir. Ayrı bir karar ister; şimdilik FDA yönlendirmesi yeterli.
- **Kalıntıları tek tek seçmek:** tek "Kalıntıları da taşı" anahtarı var. Tek tek seçim istenirse modal listesine onay kutusu eklenir (backend `indexes` zaten destekliyor).
- **Önceden silinmiş uygulamaların sahipsiz kalıntılarını aramak** (CCleaner `TrashedAppsMonitor`): uygulama gittikten sonra `Info.plist` okunamadığı için ayrı bir tasarım gerektirir.
- **Derin Analiz'de dosya bazında seçim:** temizlik kategori bazındadır; liste yalnız inceleme içindir.
- **Root gerektiren konumlar** (`/Library/*`, LaunchDaemon aç/kapa, `pkgutil` makbuzları): kapsam dışı.
