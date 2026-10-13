# CCleaner Parite Turu Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Cihazdaki CCleaner 2.11'in AGENTS.md sınırları içinde kalan eksik fonksiyonlarını (tarayıcı taraması, geliştirme artıkları, ön seçim/sıralama, yinelenen filtreleri, fotoğraf benzerlik/kalite, büyük uygulama filtresi, pil/sistem/öneri kartları, istatistik kırılımı, kapsam ayarları) MacCare'e tests-first olarak eklemek.

**Architecture:** Yeni tarama motorları `src/scanner/` altına; paylaşılan UI kontrolleri `src/views/common.rs`'e; kalıcılık geriye dönük uyumlu (`#[serde(default)]`) büyür. Tüm taşıma işleri mevcut onaylı-Çöp-pipeline'ından (`cleanup.rs`) geçer; kalıcı silme ve otomatik tarama yok.

**Tech Stack:** Rust 2024, egui/eframe 0.36, cap-std 4, image 0.25, plist 1.10, sysinfo 0.39, libc (sysctl), egui_kittest.

**Spec:** `docs/superpowers/specs/2026-10-13-ccleaner-parity-design.md`

## Global Constraints

- Uygulama değişiklikleri **commit edilmez** (kullanıcının commit edilmemiş Stitch çalışması aynı dosyalarda; AGENTS.md "kullanıcı öncesi değişiklikleri commit etme" kuralı). Yalnızca bu plan dosyası commit edilebilir. Her görev sonunda kapılar çalışma ağacında doğrulanır.
- Her görev tests-first: önce RED, sonra en küçük düzeltme, sonra GREEN.
- Türkçe UI metni; AccessKit erişilebilir adları zorunlu (`accessible name`).
- Tarama yalnızca kullanıcı başlatır; keşifler salt okunur envanterdir.
- Sembolik bağ izlenmez; mount/device sınırı aşılmaz; taşıma yalnız `RENAME_EXCL` ile doğrulanmış Çöp'e.
- Sabit eşikler (spec'ten): dHash 8×8 Hamming ≤ 8; Laplacian varyans < 100,0 → bulanık; parlaklık < 40/255 → karanlık; eşdeğerlik 1 fotoğraf = 3,5 MB, 1 video dk = 100 MB; yinelenen min boyut varsayılan 1 MB; büyük uygulama varsayılan 1 GB; disk uyarı varsayılan %85.
- Komut önekleri `rtk` ile: `rtk cargo test`, `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`.

---

### Task 1: İstatistik kategori şeması ve yeni tercihler

**Files:**
- Modify: `src/persistence.rs:24-98` (Preferences, OperationKind, HistoryEntry, Statistics)
- Test: `tests/parity_stats.rs` (Create)

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)] pub enum StatsCategory { Cache, Log, Browser, Duplicate, Photo, Application, Development, Other }` with `pub const fn title(self) -> &'static str` (Türkçe: "Önbellek", "Günlük", "Tarayıcı", "Yinelenen", "Fotoğraf", "Uygulama", "Geliştirme", "Diğer").
  - `HistoryEntry` yeni alan: `#[serde(default)] pub category: StatsCategory` (impl `Default` → `StatsCategory::Other`).
  - `Preferences` yeni alanlar (hepsi `#[serde(default)]`): `ignore_hidden_files: bool` (default false), `duplicate_minimum_bytes: u64` (default `1024*1024`), `large_app_bytes: u64` (default `1024*1024*1024`), `disk_warning_percent: u8` (default 85), `protected_cookie_domains: Vec<String>` (default boş).
  - `Preferences::validate` yeni aralıklar: `duplicate_minimum_bytes ≤ 1024³`, `large_app_bytes ≤ 512·1024³`, `disk_warning_percent 50..=99`.

- [ ] **Step 1: Write the failing test** — `tests/parity_stats.rs`:

```rust
use maccare::persistence::{HistoryEntry, OperationKind, Preferences, StatsCategory};

#[test]
fn old_statistics_entries_decode_with_default_category() {
    let json = r#"{"kind":"QuickClean","logical_bytes":10,"at_unix_seconds":5}"#;
    let entry: HistoryEntry = serde_json_bridge(json);
    assert_eq!(entry.category, StatsCategory::Other);
    assert_eq!(entry.kind, OperationKind::QuickClean);
}

#[test]
fn new_preferences_have_safe_defaults_and_validate() {
    let prefs = Preferences::default();
    assert!(!prefs.ignore_hidden_files);
    assert_eq!(prefs.duplicate_minimum_bytes, 1024 * 1024);
    assert_eq!(prefs.large_app_bytes, 1024 * 1024 * 1024);
    assert_eq!(prefs.disk_warning_percent, 85);
    assert!(prefs.protected_cookie_domains.is_empty());
    assert!(prefs.validate().is_ok());
}

#[test]
fn out_of_range_disk_warning_is_rejected() {
    let mut prefs = Preferences::default();
    prefs.disk_warning_percent = 10;
    assert!(prefs.validate().is_err());
}
```

`serde_json_bridge` yardımcısı: `toml::from_str` yerine JSON kullanılamıyorsa (serde_json yok) `HistoryEntry` için elle `toml` tabanlı çözümleme yaz: `let value: toml::Value = toml::from_str(&format!("kind = \"QuickClean\"\nlogical_bytes = 10\nat_unix_seconds = 5\n"))?; let entry: HistoryEntry = value.try_into()?;` — bağımlılık eklenmez; test bu TOML yolunu kullanır (serde path attribute'ları aynı çalışır).

- [ ] **Step 2:** `rtk cargo test --test parity_stats` → RED (StatsCategory yok).
- [ ] **Step 3:** Implement: `StatsCategory`, `HistoryEntry.category`, `Preferences` alanları + `validate` genişletmesi. `Statistics` değişmez.
- [ ] **Step 4:** `rtk cargo test --test parity_stats` → GREEN; `rtk cargo test` tam pas.
- [ ] **Step 5:** Commit yok (Global Constraints). `rtk cargo fmt --check`.

---

### Task 2: Geliştirme artıkları kökleri ve Çöp kutusu göstergesi

**Files:**
- Modify: `src/scanner/roots.rs`, `src/model.rs:20-42` (CleanCategory), `src/scanner/mod.rs:133` (user_roots kullanımı)
- Create: `src/scanner/trash_probe.rs`
- Modify: `src/views/quick_clean.rs` (yeni kapsam kartı + çöp kartı)
- Test: `tests/parity_development.rs` (Create)

**Interfaces:**
- Consumes: Task 1 `Preferences.quick_clean_age_days` (mevcut).
- Produces:
  - `CleanCategory::Development` (+ `ALL` dizisi genişler; `title()` → "Geliştirme Artıkları").
  - `RootKind::{Caches, Logs, Development}`; `components(self) -> &'static [&'static str]` (Caches: `["Library","Caches"]`, Logs: `["Library","Logs"]`, Development: `["Library","Developer","Xcode","DerivedData"]` VE ayrı kökler `DevDeviceSupport: ["Library","Developer","Xcode","iOS DeviceSupport"]`, `SimulatorCaches: ["Library","Developer","CoreSimulator","Caches"]` — `RootKind` 5 varyanta çıkar).
  - `user_roots() -> Vec<ScanRoot>` (sabit dizi boyutu kalkar).
  - `src/scanner/trash_probe.rs`: `pub fn trash_bytes(home: &Path) -> std::io::Result<u64>` — `~/.Trash` altında cap-std ile salt okunur özyinelemeli toplam; symlink reddi; hata → `Err` (UI "Desteklenmiyor" gösterir).

- [ ] **Step 1: Write the failing test** — temp HOME fixture'ı ile:

```rust
// tests/parity_development.rs
use std::time::{Duration, SystemTime};
use maccare::scanner::{scan_with_root_opener, ScanConfig};
use maccare::scanner::roots::RootKind;
use maccare::model::CleanCategory;

fn fixture(home: &std::path::Path) {
    // DerivedData altına eski tarihli bir dosya, yaş eşiğini geçsin
    let dir = home.join("Library/Developer/Xcode/DerivedData/MyApp");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("index.dat");
    std::fs::write(&file, vec![0u8; 4096]).unwrap();
    let old = SystemTime::now() - Duration::from_secs(60 * 60 * 24 * 30);
    set_mtime(&file, old);
}

#[test]
fn development_root_yields_development_category() {
    let home = tempfile::tempdir().unwrap();
    fixture(home.path());
    let config = ScanConfig::for_home(home.path().to_path_buf(), Duration::from_secs(0), SystemTime::now());
    let result = scan_with_root_opener(&config, &Default::default(), |_, _| panic!("explicit opener"), |_e| {});
    // gerçek open_root kullan: yukarıdaki closure yerine scan() çağır
    assert!(result.candidates.iter().any(|c| c.category == CleanCategory::Development));
}
```

Test düzeltmesi: root_opener parametresi olarak `maccare::scanner::open_root`'u geçir (panic closure değil). `set_mtime` yardımcısını `filetime` olmadan `std::fs::File::set_times` (Rust 1.75+) ile yaz. Ayrıca `trash_bytes` testi: temp HOME'da `.Trash/a.bin` yaz → boyut döner; symlink koy → hata/0 dışında güvenli yol (symlink atlanır).

- [ ] **Step 2:** `rtk cargo test --test parity_development` → RED.
- [ ] **Step 3:** Implement: `RootKind` genişletmesi (`components` slice dönüşü; `open_root` döngüsü değişmez — zaten `kind.components()` iterasyonu), `CleanCategory::Development`, `user_roots()` 5 kök, `trash_probe.rs`. `views/quick_clean.rs`'e "Geliştirme Artıkları" kapsam kartı (mevcut kapsam kartı desenini izler, `hero_header` altında) + "Çöp Sepeti" bilgi kartı (`trash_bytes` sonucu, "Finder'da Aç" butonu Task 4'ten `reveal_in_finder` gelene kadar pasif metin; boşaltma eylemi YOK).
- [ ] **Step 4:** GREEN + tam `rtk cargo test` (mevcut task4/selected testleri kök değişiminden etkilenmemeli; etkilenirse çağrı yerlerini güncelle).
- [ ] **Step 5:** `rtk cargo fmt --check` + `rtk cargo clippy --all-targets -- -D warnings`.

---

### Task 3: Tarayıcı keşif motoru

**Files:**
- Create: `src/scanner/browser.rs`
- Modify: `src/scanner/mod.rs` (mod kaydı)
- Test: `tests/parity_browser_scan.rs` (Create)

**Interfaces:**
- Consumes: `open_verified_home` (`scanner/mod.rs:74`), `ensure_same_device`, cap-std `Dir`.
- Produces:
  - `#[derive(Clone, Copy, Debug, Eq, PartialEq)] pub enum BrowserKind { Safari, Chrome, Firefox }` — `pub const fn title(self) -> &'static str` ("Safari", "Google Chrome", "Mozilla Firefox").
  - `#[derive(Clone, Copy, Debug, Eq, PartialEq)] pub enum BrowserCategory { Cache, History, Cookies, Autofill }` — `title()`: "Önbellek", "Geçmiş", "Çerezler", "Otomatik Doldurma"; `pub const ALL: [Self; 4]`.
  - `#[derive(Clone, Debug)] pub struct BrowserEntry { pub browser: BrowserKind, pub profile: String, pub category: BrowserCategory, pub relative_path: PathBuf, pub size: u64, pub modified: SystemTime, pub device: u64, pub inode: u64, pub locked_hint: bool }`
  - `pub struct BrowserScanResult { pub entries: Vec<BrowserEntry>, pub issues: Vec<String>, pub inspected: usize }`
  - `pub fn scan(home: &Path, now: SystemTime) -> BrowserScanResult` — keşif yolları (spec Bölüm 1):
    - Safari Cache: `Library/Caches/com.apple.Safari` (özyinelemeli); Safari History: `Library/Safari/History.db`; Cookies: `Library/Safari/Cookies.binarycookies`; Autofill: `Library/Safari/Form Values`.
    - Chrome `<profil>` = `Library/Application Support/Google/Chrome` altında `Default`, `Profile *` dizinleri; kategori dosyaları: Cache → `<p>/Cache/Cache_Data/**` + `<p>/Code Cache/**`; History → `<p>/History`; Cookies → `<p>/Cookies`; Autofill → `<p>/Login Data` + `<p>/Web Data`.
    - Firefox profil = `Library/Application Support/Firefox/Profiles/*.default*`; Cache → `Library/Caches/Firefox/Profiles/<p>/cache2/**`; History → `places.sqlite`; Cookies → `cookies.sqlite`; Autofill → `logins.json` + `key4.db`.
    - Tüm gezinme `open_verified_home` üzerinden cap-std ile; her bileşen symlink/mount kontrolü (`metadata.dev()` home device'ı ile karşılaştır); dosya açılamıyorsa (EBUSY/EACCES) `locked_hint: true` ve tarama devam eder.
  - `pub fn revalidate(home: &Path, entry: &BrowserEntry) -> std::io::Result<()>` — boyut/mtime/inode/device yeniden doğrulama (taşıma öncesi).
  - Domain koruma: `pub fn domain_is_protected(domain: &str, protected: &[String]) -> bool` — sonek eşleşmesi (`ornek.com` → `x.ornek.com`); `protected` boşsa false.

- [ ] **Step 1: Write the failing test** — fake HOME (tempfile) içinde sahte profil ağaçları kur; Chrome `Default/Cache/Cache_Data/data_1` (4 KB), `Default/History` (1 KB), `Default/Cookies`, Firefox `Profiles/abc.default-release/places.sqlite` + `Caches/Firefox/Profiles/abc.default-release/cache2/entries/x`, Safari `History.db`; sonuç: tarayıcı×kategori sayıları, boyutlar, `locked_hint=false`. İkinci test: `Library/Google/Chrome/Default/History` yerine erişilemez (chmod 000) dosya → `locked_hint=true`, sonuç listesi dolu, `issues` boş değil. Üçüncü test: `domain_is_protected("a.ornek.com", &["ornek.com".into()]) == true`, `"baskasi.com"` false, boş liste false. Dördüncü: profil ağacına symlink dizin → o dal atlanır, panic yok.

- [ ] **Step 2:** `rtk cargo test --test parity_browser_scan` → RED.
- [ ] **Step 3:** Implement `scanner/browser.rs` (yukarıdaki imzalar; gezinme deseni `scanner/mod.rs:152-238` özyinelemeli pending yığını gibi; yaş eşiği YOK — tarayıcı verisi taze de temizlenebilir; tüm satırlar varsayılan seçili DEĞİL, seçim UI'da).
- [ ] **Step 4:** GREEN + `rtk cargo test` tam pas.
- [ ] **Step 5:** `rtk cargo fmt --check` + clippy.

---

### Task 4: Ortak kontroller — ön seçim, sıralama, Finder'da göster

**Files:**
- Modify: `src/views/common.rs`
- Test: `tests/ui_parity.rs` (Create; egui_kittest)

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub enum SelectionPreset { Recommended, All, None }` — `title()`: "Önerilen", "Tümü", "Hiçbiri".
  - `pub fn selection_preset_buttons(ui: &mut egui::Ui, current: &mut SelectionPreset) -> Option<SelectionPreset>` — üç çip; erişilebilir adlar (`Ön seçim: Önerilen` vb.); dönen değer değişikliği varsa `Some(yeni)`.
  - `#[derive(Clone, Copy, Debug, PartialEq)] pub enum SortKey { Name, Size, Modified }` — `title()`: "Ad", "Boyut", "Tarih".
  - `pub fn sort_selector(ui: &mut egui::Ui, current: &mut SortKey) -> Option<SortKey>` — üçlü çip grubu.
  - `pub fn preset_applies(preset: SelectionPreset, kind_hint: PresetKind, selected: &mut [bool])` — `PresetKind::{CacheLike, DocumentLike}`; Recommended: CacheLike→hepsi seçili, DocumentLike→hiçbiri; All→hepsi; None→hiçbiri.
  - `pub fn reveal_in_finder(path: &Path) -> bool` — `std::process::Command::new("open").args(["-R"]).arg(path).status()` başarı → true; hata → false (UI durum metni "Finder açılamadı").

- [ ] **Step 1: Write the failing test** — egui_kittest ile: preset çipleri tıklanınca `SelectionPreset` değişir ve AccessKit adı okunur; `preset_applies(Recommended, CacheLike, &mut [false,false])` → `[true,true]`, `DocumentLike` → `[false,false]`; `reveal_in_finder` varolmayan yol → false (test ortamında `open` çağrısı hata döner; gerçek yol testi yok — yan etkisiz).
- [ ] **Step 2:** RED.
- [ ] **Step 3:** Implement `views/common.rs` (mevcut `quick_chip`/`status_pill` desenleri izlenir; buton görselleri mevcut `secondary_button` stili).
- [ ] **Step 4:** GREEN + tam test.
- [ ] **Step 5:** fmt + clippy.

---

### Task 5: Tarayıcı görünümü — tarama, seçim, onaylı taşıma

**Files:**
- Modify: `src/views/browser.rs`, `src/model.rs` (gerekirse `BrowserReviewState`), `src/app.rs` (worker bağlantıları — mevcut pattern)
- Test: `tests/parity_browser_scan.rs` (UI bölümleri eklenir) + `tests/ui_parity.rs`

**Interfaces:**
- Consumes: Task 3 `scanner::browser::{scan, revalidate, BrowserCategory, BrowserEntry, domain_is_protected}`; Task 4 `selection_preset_buttons, sort_selector, reveal_in_finder`; `cleanup::SystemTrash::move_to_trash_with_hooks` (mevcut); Task 1 `Preferences.protected_cookie_domains`.
- Produces: `BrowserView` durum makinesi: `Idle → Scanning → Review(entries, selected, sort, preset) → Confirm(frozen) → Moving → Done(report)`. Kategori satırları tarayıcı×profil kartlarında; Çerez kategorisi seçiliyken onay metni: "Çerez koruma listesi bu işlemde uygulanamaz; seçilen çerez dosyalarının tümü Çöp'e taşınır." Taşıma `revalidate` sonrası `move_to_trash_with_hooks` ile; satır sonuç metni mevcut outcome desenine uygun.

- [ ] **Step 1: Write the failing test** — kittest: Idle'da "Tara" butonu; tarama sahte `scan` sonucuyla Review'a geçer; kategori checkbox'ı seçimi değiştirir; ön seçim "Önerilen" CacheLike satırlarını seçer (Önerilen: Cache seçili, History/Cookies/Autofill değil); onay butonu ayrı ve dondurma (seçim değişince onay sıfırlanır — mevcut `ReviewState` davranışı); Çerez uyarı metni görünürlük testi.
- [ ] **Step 2:** RED → **Step 3:** Implement (mevcut `selected_folder.rs` worker/onay deseni kopya edilir; ağ yok; tarama butonu kullanıcı başlatır).
- [ ] **Step 4:** GREEN + tam test. **Step 5:** fmt + clippy.

---

### Task 6: Yinelenenler — tür filtreleri, koru ön seçimi, tarama tercihleri

**Files:**
- Modify: `src/scanner/duplicates.rs`, `src/views/selected_folder.rs` (yinelenen listesi bölümü), `src/views/common.rs` (varsa ortak kullanım)
- Test: `tests/parity_duplicates.rs` (Create)

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy, Debug, Eq, PartialEq)] pub enum FileKindGroup { Document, Image, Audio, Video, Other }` — `pub fn from_extension(ext: &str) -> Self` (pdf/doc/docx/txt/md→Document; png/jpg/jpeg/gif/webp/bmp/tiff/heic→Image; mp3/wav/aac/flac/m4a→Audio; mp4/mov/mkv/avi/webm→Video; diğer→Other); `title()`: "Belge", "Resim", "Müzik", "Video", "Diğer".
  - `duplicates::scan` imzası tercih alır: `pub struct DuplicateOptions { pub minimum_bytes: u64, pub ignore_hidden: bool }` — `scan(root, options, cancelled, progress)`; gizli dosya (adı `.` ile başlayan bileşen) yok sayılır; `minimum_bytes` altı dosya gruplara girmez.
  - Koru ön seçimi (UI): `pub fn protect_oldest(groups: &mut [DuplicateGroup], protected: &mut [bool])` / `pub fn protect_newest(...)` — her grupta en eski/en yeni olmayan kopyalar seçilebilir bırakılır, korunan kopya asla seçilemez (mevcut keeper kuralı).

- [ ] **Step 1: Write the failing test** — temp kökte: aynı içerikli `a.png`/`b.png` (Image), `rapor.pdf` kopyası (Document), 512 baytlık kopya çifti (minimum_bytes=1MB iken çıkmaz), gizli `.hidden.txt` çifti (ignore_hidden=true iken çıkmaz); `from_extension` birim testleri; `protect_newest` — eski+yeni kopyalı grupta yeni korunur.
- [ ] **Step 2:** RED → **Step 3:** Implement + `views/selected_folder.rs` yinelenen bölümüne tür çipleri + "En yeni/eski kopyayı koru" butonları + sıralama çipi.
- [ ] **Step 4:** GREEN + tam test. **Step 5:** fmt + clippy.

---

### Task 7: Fotoğraf benzerlik + kalite

**Files:**
- Modify: `src/scanner/photos.rs`
- Test: `tests/parity_photos.rs` (Create)

**Interfaces:**
- Produces:
  - `ImageResult` yeni alanlar: `pub dhash: Option<u64>`, `pub quality: Option<QualityFlags>`.
  - `#[derive(Clone, Copy, Debug, Eq, PartialEq, Default)] pub struct QualityFlags { pub blurry: bool, pub dark: bool }`
  - `pub fn dhash_value(img: &image::DynamicImage) -> u64` — 9×8 gri `thumbnail_exact` → satır bazlı bit karşılaştırması.
  - `pub fn hamming(a: u64, b: u64) -> u32` — `(a^b).count_ones()`.
  - `pub fn quality_flags(img: &image::DynamicImage) -> QualityFlags` — 64×64 gri: 3×3 Laplacian çekirdeği varyansı < 100,0 → blurry; parlaklık ortalaması < 40/255 → dark.
  - `PhotoResult` yeni alan: `pub similar_groups: Vec<Vec<usize>>` — dHash birebir eşit kovalar birleşimi; kova içi çiftler Hamming ≤ 8 ile birleştir (birleşik-bulma/union-find); `None` hashli görüntüler dışlanır.
- Not: `decode_image` bugün yalnızca `into_dimensions` + `decode` yapar; benzerlik için `decode` çıktısındaki `DynamicImage` korunur (128 MiB/256 MiB limitler aynen).

- [ ] **Step 1: Write the failing test** — prosedürel görüntüler (image crate ile kodda üret): (a) aynı görüntünün iki kopyası → aynı dhash, benzer grubu {0,1}; (b) %10 kırpılmış/yeniden boyutlanmış kopya → Hamming ≤ 8 → benzer grup; (c) tamamen farklı görüntü (sinek Siyah/beyaz dama) → farklı grup; (d) hafif Gaussian benzeri bulanık (komşu piksel ortalaması) → blurry=true; (e) 16/255 ortalamalı gri → dark=true; (f) bozuk dosya → `dhash=None`, hata mesajı korunur, tarama devam eder.
- [ ] **Step 2:** RED → **Step 3:** Implement (hash/kalite hesapları decode sonrası; ilerleme/iptal korunur).
- [ ] **Step 4:** `views` rozetleri: satırda `[BENZER]`, `[BİREBİR AYNI]` (BLAKE3 grubu), `[BULANIK]`, `[KARANLIK]` status_pill'leri; GREEN + tam test.
- [ ] **Step 5:** fmt + clippy.

---

### Task 8: Uygulamalar — büyük uygulama filtresi + sıralama

**Files:**
- Modify: `src/views/apps.rs`
- Test: `tests/parity_apps.rs` (Create)

**Interfaces:**
- Consumes: `scanner::apps::AppScanResult/AppBundle` (mevcut), Task 1 `Preferences.large_app_bytes`, Task 4 `SortKey/sort_selector`.
- Produces: UI: `AppFilter {All, Large}` çipleri ("Tümü", "Büyük uygulamalar"); sıralama Ad/Boyut; filtre `bundle.size_bytes >= prefs.large_app_bytes`.

- [ ] **Step 1: Write the failing test** — kittest: sahte app listesi (isim/boyut alanlı iç yardımcı ile veya varsa model fonksiyonu) — `AppFilter::Large` eşik altını gizler; sıralama çipi adı erişilebilir; "kullanılmayan" kategorisi olmadığına dair bilgi kutusu metni görünür.
- [ ] **Step 2:** RED → **Step 3:** Implement. **Step 4:** GREEN + tam test. **Step 5:** fmt + clippy.

---

### Task 9: Sistem İzleme — pil, sistem bilgisi, öneriler + Genel Bakış uyarısı

**Files:**
- Modify: `src/system_metrics.rs`
- Modify: `src/views/system_monitor.rs`, `src/views/overview.rs`
- Test: `tests/parity_system.rs` (Create)

**Interfaces:**
- Produces:
  - `#[derive(Clone, Debug, Default, PartialEq)] pub struct BatteryInfo { pub level_percent: Option<u8>, pub cycle_count: Option<u32>, pub health_percent: Option<u8>, pub temperature_c: Option<f32> }`
  - `pub fn parse_battery_plist(xml: &str) -> Option<BatteryInfo>` — `ioreg -r -c AppleSmartBattery -a` çıktısından (plist crate): AppleMaxCapacity/MaxCapacity, DesignCapacity, CycleCount, Temperature (K→C: v/100 - 273.15).
  - `pub fn read_battery() -> Option<BatteryInfo>` — `std::process::Command::new("ioreg").args(["-r","-c","AppleSmartBattery","-a"]).output()`; hata/boş → None.
  - `#[derive(Clone, Debug, Default, PartialEq)] pub struct SystemInfo { pub model: Option<String>, pub processor: Option<String>, pub memory_bytes: Option<u64> }`
  - `pub fn read_system_info() -> SystemInfo` — `libc::sysctlbyname` ile `hw.model`, `machdep.cpu.brand_string`, `hw.memsize`; hata → None alan. (sysinfo `System::cpus()` brand alternatifi olabilir; sysctlbyname birincil.)
  - `pub fn recommendation_for_disk(used_percent: u8) -> Option<Recommendation>` — `#[derive(Clone, Copy, Debug, PartialEq)] pub enum Recommendation { CleanClutter, EmptyTrashHint, None_ }` — ≥85 → CleanClutter. Öneri kartları pasif yönlendirme butonları (mevcut `quick_chip`).
  - Genel Bakış: `pub fn disk_warning(used_percent: u8, threshold: u8) -> bool` → pasif uyarı çipi (`info_box`), tarama başlatmaz.

- [ ] **Step 1: Write the failing test** — gömülü gerçekçi `ioreg` plist örneği (test sabiti; `AppleSmartBattery` sözlüğü) → level/cycle/health değerleri; bozuk xml → None; eksik alanlar → ilgili `Option None`; `parse_battery_plist("<plist><dict><key>CycleCount</key><integer>42</integer></dict></plist>")` → yalnız cycle_count dolu; `sysctlbyname` test edilemez → `read_system_info` yalnız null-güvenlik testi (dönüş tipi derlenir, alanlar Option); `recommendation_for_disk(90, 85) == Some(CleanClutter)`, `(50, 85) == None`.
- [ ] **Step 2:** RED → **Step 3:** Implement + `system_monitor.rs` "Pil" kartı (Değer yoksa "Desteklenmiyor" — mevcut desen) + "Sistem" kartı + öneri kartları; `overview.rs` pasif çip.
- [ ] **Step 4:** GREEN + tam test. **Step 5:** fmt + clippy.

---

### Task 10: İstatistikler görünümü + Ayarlar kapsamı + belgeler

**Files:**
- Modify: `src/views/statistics.rs`, `src/views/settings.rs`, `src/views/quick_clean.rs` (çöp kartı butonu), `docs/feature-map.md`
- Test: `tests/parity_stats.rs` (UI ekleri), `tests/ui_parity.rs`

**Interfaces:**
- Consumes: Task 1 (`StatsCategory`, tercihler), Task 2 (`trash_bytes`), Task 4 (`reveal_in_finder`).
- Produces:
  - `record_success` çağrılarına kategori geçirimi: `pub fn record_success_with_category(&self, kind: OperationKind, category: StatsCategory, logical_bytes: u64)` (eski `record_success` kalsın, `StatsCategory::Other` yazsın — geriye dönük uyum).
  - İstatistikler ekranı: "Son 30 Gün / Tüm Zamanlar" çipi; kategori kırılım kartı (kategori adı + toplam bayt + işlem sayısı; yalnız dolu kategoriler); eşdeğerlik kartı — `pub fn equivalence(bytes: u64) -> (u64, u64)` (fotoğraf = `bytes / 3_500_000`; video dk = `bytes / 100_000_000`).
  - Ayarlar: "Tarama Kapsamı" kartı — gizli dosya yok say (switch), yinelenen min boyut (DragValue, MB), büyük uygulama eşiği (DragValue, GB), disk uyarı yüzdesi (DragValue 50-99), çerez koruma listesi (multi-line `TextEdit`, satır=domain). Kaydet mevcut akış (validate + prefs write).
  - Quick Clean çöp kartına "Finder'da Aç" (`reveal_in_finder(~/.Trash)`).

- [ ] **Step 1: Write the failing test** — `equivalence(350_000_000) == (100, 3)`; eski formatlı istatistik dosyası yüklenip 30 gün filtresi eski kayıtları "Tüm Zamanlar"da gösterir; kategori kırılımı toplamları HistoryEntry toplamına eşit; Ayarlar kartı erişilebilir adları; çerez listesi kaydedilip yeniden yüklenir.
- [ ] **Step 2:** RED → **Step 3:** Implement + `docs/feature-map.md` güncelle (tarayıcı "var", yeni satırlar: geliştirme artıkları, çöp göstergesi, pil, öneriler; kapsam dışı bölümüne v1 çerez listesi sınırı notu).
- [ ] **Step 4:** GREEN + tam test. **Step 5:** fmt + clippy.

---

### Kapanış kapıları (her görevde + tur sonunda)

- `rtk cargo test` (264+ yeni testler; tüm suite'ler yeşil)
- `rtk cargo fmt --check`
- `rtk cargo clippy --all-targets -- -D warnings`
- `rtk git diff --check`
- `rtk cargo run` + CUA ile macOS uygulama kontrolü (AGENTS.md gereği görsel doğrulama; compact + wide)
- Commit YOK (Global Constraints); plan dosyası ve spec zaten commitli.

## Self-Review Sonuçları

- **Spec kapsamı:** Bölüm 1→Task 3+5; Bölüm 2→Task 2; Bölüm 3→Task 4 (+5/6 uygulama yerleri); Bölüm 4→Task 6; Bölüm 5→Task 7; Bölüm 6→Task 8; Bölüm 7→Task 9; Bölüm 8→Task 10; Bölüm 9→Task 10. Boşluk yok.
- **Yer tutucu taraması:** "benzer şekilde/uygun şekilde" yok; tüm adımlarda kod veya kesin imza var.
- **Tip tutarlılığı:** `StatsCategory`, `BrowserCategory`, `SortKey`, `SelectionPreset`, `FileKindGroup`, `BatteryInfo` adları görevler arası aynı; `components()` dönüş tipi değişimi Task 2 içinde bütünsel.
