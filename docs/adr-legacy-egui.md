# ADR: Eski `egui` Katmanının Opsiyonel Cargo Feature (`legacy-egui`) Arkasına Alınması

Tarih: 2026-12-27  
Durum: Kabul Edildi ve Uygulandı (Faz 3B-3)

## Bağlam

MacCare'in üretim masaüstü arayüzü Tauri 2 + `ui/` (HTML/CSS/JS) üzerinde çalışmaktadır (`src/main.rs` yalnızca `tauri::Builder` ile pencere kurar). Buna karşın ilk prototip döneminden kalan `egui`/`eframe` katmanı (`src/app.rs`, `src/views/`, `src/charts.rs`, `src/icons.rs`, `src/illustration/`, `src/vector.rs`, `src/motion.rs` ve `src/theme.rs`'nin palet yardımcıları) ile 4 ağır bağımlılık (`eframe`, `egui_kittest`, `usvg`, `lyon_tessellation`) her varsayılan `cargo build`, `cargo clippy` ve `cargo test` koşusunda derleniyordu.

## Değerlendirme: Kaldırma vs. Opsiyonel Feature

| Ölçüt | Doğrudan Kaldırma | Opsiyonel `legacy-egui` Feature (Varsayılan Kapalı) |
| --- | --- | --- |
| Varsayılan `cargo build` / `cargo test` bağımlılık yükü | `eframe`, `egui`, `glow`, `winit`, `accesskit`, `usvg`, `lyon_tessellation` düşer | Aynı: varsayılan derlemede bu crate'lerin hiçbiri derlenmez |
| CI hızı (`macos-15`) | 8 eski `egui` test paketi koşmaz; derleme grafiği ciddi biçimde küçülür | Aynı: varsayılan `cargo test` yalnız aktif Tauri/tarayıcı/güvenlik/sözleşme/QA paketlerini koşar |
| Geriye dönük erişilebilirlik | Kod ve 8 test paketi tamamen silinir | `cargo test --features legacy-egui` ile istendiğinde tüm 8 paket aynen doğrulanabilir |
| Risk (`persistence`, `boot`, `prefs`) | `Appearance` ayrılmalı | `theme::Appearance` koşulsuz kalır; diğer tüm `egui` bağları `#[cfg(feature = "legacy-egui")]` altındadır |

## Karar

1. `Cargo.toml` içinde varsayılan olarak **kapalı** `legacy-egui` özelliği tanımlandı:
   `legacy-egui = ["dep:eframe", "dep:usvg", "dep:lyon_tessellation", "dep:egui_kittest"]`.
2. `src/theme.rs` içinde üretim kodunun kullandığı `Appearance` enum'u koşulsuz tutuldu; `Palette` ve `egui::Visuals` kodu `#[cfg(feature = "legacy-egui")]` arkasına alındı. `src/motion.rs` de aynı biçimde yalnız `legacy-egui` açıkken derlenir.
3. Yalnız eski `egui` katmanını sınayan 8 entegrasyon testi (`charts`, `illustration_compile`, `illustration_rig`, `illustration_ui`, `parity_stats`, `ui`, `ui_parity`, `ui_redesign`) `Cargo.toml` içinde `required-features = ["legacy-egui"]` ile işaretlendi.
4. `tests/illustration_contract.rs` (`roxmltree` tabanlı SVG varlık sözleşmesi) `egui` gerektirmediğinden varsayılan testlerde koşmaya devam eder.
5. İleride tüm `egui` referans geçmişine gereksinim kalmadığında tek adımda temizce kaldırılabilir; o zamana dek varsayılan geliştirme ve yayın derlemelerini yavaşlatmaz.
