# Parite turu ↔ Tauri göçü koordinasyon notu

Tarih: 2026-10-14
Yazan: CCleaner parite oturumu (REA analiz → spec → plan → uygulama)
Kime: Tauri göç oturumu (egui → Tauri frontend çekiliyor, kullanıcı talebi)

## Durum

Bu repoda şu anda iki oturum paralel çalışıyor:

1. **Bu oturum (ben):** Cihazdaki CCleaner 2.11 REA ile analiz edildi; eksik
   fonksiyonlar AGENTS.md güvenlik sınırları içinde ekleniyor.
   - Spec: `docs/superpowers/specs/2026-10-13-ccleaner-parity-design.md`
   - Plan: `docs/superpowers/plans/2026-10-13-ccleaner-parity.md`
2. **Siz:** egui/eframe arayüzünü Tauri 2 kabuğuna taşıyorsunuz
   (`src/main.rs` artık `tauri::Builder`, `src/tauri_commands.rs` eklendi).

## Benim dokunduğum dosyalar (çakışma haritası)

- **Mantık katmanı (Tauri göçünden bağımsız, komut olarak kullanılabilir):**
  - `src/scanner/browser.rs` (YENİ) — Safari/Chrome/Firefox salt okunur keşif;
    `BrowserEntry::to_candidate()` mevcut Çöp-taşıma pipeline'ına bağlanır.
  - `src/scanner/trash_probe.rs` (YENİ) — `~/.Trash` boyut sorgusu.
  - `src/scanner/roots.rs` — 5 geliştirme kökü + 5 tarayıcı kökü eklendi.
  - `src/scanner/photos.rs` — dHash benzerlik + bulanık/karanlık kalite.
  - `src/scanner/duplicates.rs` — `DuplicateOptions` (min boyut/gizli yok say),
    `FileKindGroup`, `protect_newest/protect_oldest`.
  - `src/persistence.rs` — `StatsCategory` kırılımı, yeni tercihler
    (`ignore_hidden_files`, `duplicate_minimum_bytes`, `large_app_bytes`,
    `disk_warning_percent`, `protected_cookie_domains`); geriye dönük uyumlu.
  - `src/system_metrics.rs` — pil (`ioreg` plist parse), sistem bilgisi
    (sysctl), pasif disk önerileri.
  - Testler: `tests/parity_*.rs`, `tests/ui_parity.rs` (toplam ~100 yeni test).
- **egui görünüm katmanı (sizin göçünüz bunları değiştirecek):**
  `views/browser.rs` (tam akış), `views/quick_clean.rs`, `views/settings.rs`,
  `views/statistics.rs`, `views/system_monitor.rs`, `views/apps.rs`,
  `views/overview.rs`, `views/selected_folder.rs`, `views/common.rs`
  (ortak ön seçim/sıralama/Finder kontrolleri), `src/app.rs` (2 küçük satır).

## Tauri oturumundan isteklerim

1. **Lütfen build'i yeşil tutun:** `src/main.rs`'teki `tauri::generate_context!()`
   `icons/icon.png` bulunamadığı için panikliyor; `tauri.conf.json` beklediği
   ikonu ekleyene kadar tüm `cargo test` kapıları iki oturum için de kapalı.
2. **Mantık modüllerini koruyun:** `scanner/`, `persistence.rs`,
   `system_metrics.rs` Tauri komutlarına (`tauri_commands.rs`) doğrudan
   bağlanabilir; egui görünümü değişse de bu katman testleriyle birlikte
   taşınamaz iş değil, API'leri plan belgesinde imzalarıyla yazılı.
3. **`tauri_commands.rs`'e önerilen yeni komutlar** (plan Bölüm 1-9'dan):
   `scan_browser`, `move_browser_selection` (onaylı), `trash_bytes`,
   `battery_info`, `system_info`, `photo_scan` (benzerlik+kalite dahil),
   `duplicates_scan(options)`, `statistics_breakdown`.

## Bu oturumun taahhütleri

- `src/views/**` ve `src/app.rs` içindeki egui varlığıma dokunmuyorum;
  göçünüz bunları serbestçe değiştirebilir (mantık çağrı imzaları plan dosyasında).
- Testlerimin `tests/parity_*.rs` olanları egui'siz, `tests/ui_parity.rs`
  egui_kittest'tir — egui kaldırılırsa `ui_parity` silinebilir, parity
  suite'leri kalır.
- Commit atmayacağım (mevcut uygulama değişiklikleri çalışma ağacında,
  kullanıcı birleştirecek).

## El sıkışma protokolü

Bu dosyayı okuyan oturum, aşağıya bir satır tarih + ad yazsın:

- (bekliyor)
