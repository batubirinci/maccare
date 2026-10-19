# MacCare oturum devri

Tarih: 2026-10-08 (son güncelleme: vektör ikon + koyu tema + hareket turu tamamlandı)
Proje kökü: `/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild`
(Eski yol `/Users/batuhan/Documents/Codex/2026-10-08/https-www-ccleaner-com-tr-tr/outputs/ccleaner-pro-rebuild` bu dizine symlink’tir.)

## Amaç

MacCare, macOS için Rust/egui ile yazılan açık kaynaklı yerel bakım uygulamasıdır. Bu iş CCleaner web sayfasının veya plan seçicisinin kopyası değildir. Referans, kullanıcının verdiği CCleaner macOS uygulaması ve ürün özellikleridir. Uygulama Türkçe çalışır. Ağ bağlantısı, telemetri, ücretli üyelik ve otomatik tarama yoktur.

## Tamamlanan işler

- **Task 1:** Rust/egui kabuğu, gezinme, Genel Bakış, AccessKit etiketleri ve dar ekran menüsü.
- **Task 2:** Hızlı Temizlik; capability tabanlı Caches/Logs taraması, açık inceleme ve onay, aynı disk üzerindeki Çöp Sepeti’ne no-clobber taşıma, sanallaştırılmış sonuç listeleri.
- **Task 3:** Seçilen klasörlerde yinelenen dosya, fotoğraf ve büyük/eski dosya taraması; onaylı arka plan taşıması, korunan yinelenen kopya, responsive sonuç listeleri.
- **Task 4:** `.app` envanteri ve bütün paketi taşıma, LaunchAgent/Daemon envanteri, sistem metrikleri, yerel TOML ayarları/istatistikleri ve beş yeni ekran.
- **Task 4 inceleme düzeltmeleri (commit `3e764fb`):** doğrulanmış dizin yeteneği altında `LocalStore` (`O_NOFOLLOW` + `flock`), yalnız başarılı öğeler için tek işlemde istatistik, onay planını dondurma ve seçim değişiminde temizleme, doğrulanmamış Çöp Sepeti olan diskler için analiz-only kapısı, desteklenmeyen metriklerde `None`, Apps/Startup/System Monitor için yeniden çizim uyandırma, paket başına sonuç metni ve iptal edilebilir boyut taraması.
- **Task 5:** Aydınlık yüzey ve ikon rayı düzeltmeleri, erişilebilirlik/ölçek testleri ve dokümantasyon (aşağıda).
- **İkon seti turu (Task 5 sonrası):** font glifleri yerine `agy` CLI (`gemini-3.8-flash`) ile üretilen 12 çizimden oluşan tek renkli SVG seti (11 ekran ikonu + kalkan marka işareti); `tools/build-icons.sh` ile 96 px PNG’ye rasterlenir, `src/icons.rs` ikiliye gömer ve çizim anında renklendirir.
- **Vektör + koyu tema + hareket turu:** raster yol kaldırıldı. `src/vector.rs` kapalı bir SVG alt kümesini (`path`: `M L H V C S Q T A Z`, yay→kübik dönüşümü dahil; `circle/ellipse/rect/line`) viewBox birimlerinde geometriye çevirir ve istenen dikdörtgene ölçekleyip renklendirerek `PathShape`/kübik/kuadratik şekiller üretir. `src/icons.rs` artık `assets/icons/svg/*.svg` kaynaklarını `include_str!` ile gömer, süreç başına bir kez ayrıştırır ve çizer (doku yüklemesi yok). `src/theme.rs` tam `LIGHT_PALETTE`/`DARK_PALETTE`, `Appearance::{System, Light, Dark}` tercihi, 0,28 s palet geçişi ve Ayarlar’da erişilebilir “Görünüm” seçicisi sunar. `src/motion.rs` kare hızından bağımsız yardımcılar ekler: animasyonlu ray çipi, tarama halkası ve Sistem İzleme göstergeleri.

- **Sıcak düz illüstrasyonlar ve canlı ön yüz turu (2026-10-09):** `agy -p` ile üretilen çok katmanlı SVG varlık hattı (`tools/gen-illustrations.sh`, `tools/prompts/`), katman sözleşmesi (`tests/illustration_contract.rs`, 32 varlık: 10 sahne + 22 renkli araç karakter ikonu). `usvg` 0.48.1 + `lyon_tessellation` 1.0.22 ile katman bazlı mesh derleyicisi (`src/illustration/compile.rs`), saf matematik animasyon donatımı (`src/illustration/rig.rs`), genel çizim bileşeni ve süreç önbelleği (`src/illustration/mod.rs`), veriye dayalı dinamik Lyon vektör grafikler (`src/charts.rs`: `storage_ring`, `metric_gauge`, `cleanable_bar`). Genel Bakış kahraman sahnesi ve araç karakter kartları (`src/views/overview.rs`), Hızlı Temizlik durum sahneleri ve temizlenebilir alan çubuğu (`src/views/quick_clean.rs`), Sistem İzleme göstergeleri (`src/views/system_monitor.rs`), Ayarlar'da "Hareketi azalt" (`preferences.reduce_motion`) tercihi (`src/views/settings.rs`), ve uygulama render döngüsü entegrasyonu (`src/app.rs`).

- **10 Ekran Kapsamlı Redesign Turu (2026-10-09, commit `fedc063` ve `9a6fc21`):** Kullanıcı ekran görüntülerindeki "boş çöl sendromu" ve tek başına duran butonlar giderildi. Kullanıcının `docs/mocks/index.html` üzerinde onayladığı **Varyasyon 1 ("Warm Flat & Karakterli / Maskotlu")** tasarım dili tüm 10 görünüme eksiksiz uygulandı:
  - `src/views/common.rs`: Paylaşılan warm flat bileşenler (`hero_header`, `kpi_card`, `quick_chip`, `info_box`, `status_pill`), mercan (`#FF6B6B`) dolgulu, koyu mürekkep kenarlıklı ve yuvarlatılmış `primary_button` ve `secondary_button` yardımcıları.
  - `src/views/browser.rs`: 3 sütunlu tarayıcı kartları (Safari, Google Chrome, Mozilla Firefox), profil yolları, `[Çerezler Korunuyor]` rozetleri ve mercan renkli eylem butonu.
  - `src/views/selected_folder.rs`: Yinelenenler, Fotoğraflar ve Gereksiz Dosyalar için 2 sütunlu zengin konum kartları (`~/Downloads`, `~/Documents`, `~/Desktop`, `~/Pictures`), Finder klasör seçicisi ve güvenlik rehberliği kutuları.
  - `src/views/apps.rs`: Hero başlık + 2 sütunlu `/Applications` ve `~/Applications` önayar kartları, Finder seçici kartı ve güvenli kaldırma rehberi.
  - `src/views/startup.rs`: Hero başlık + 2 sütunlu `Launchd Arka Plan Servisleri` ve `macOS Giriş Öğeleri Rehberi` kartları, `[Açılışta Çalışır]` ve `[Sürekli Aktif]` rozetleri.
  - `src/views/system_monitor.rs`: Canlı mercan yenileme butonu, boş durumda 3 sütunlu donanım önizleme kartları (CPU, RAM, SSD), aktif durumda Lyon tessellated dinamik göstergeler (`metric_gauge`, `storage_ring`).
  - `src/views/statistics.rs`: Yenileme butonu, 3 büyük KPI kartı (`KAZANILAN ALAN`, `BAŞARILI İŞLEM`, `GİZLİLİK DURUMU`) ve formatlı işlem geçmişi kartı.
  - `src/views/settings.rs`: 2x2 ızgarada 4 tematik kart (Görünüm & Tema, Hareket & Görseller, Temizlik Eşikleri, Gizlilik & Depolama) ve alt eylem çubuğunda mercan renkli "Ayarları kaydet" butonu.
  - `src/views/quick_clean.rs`: 3 belirgin kapsam kartı (Sistem Önbellekleri, Uygulama Günlükleri, Tarayıcı Verileri), durum hapları (`[SEÇİLİ]`, `[İSTEĞE BAĞLI]`), uyuyan disk maskotu (`SceneId::Empty`) ve mercan renkli "Taramayı başlat" butonu.
  - `src/app.rs`: Mükerrer başlıkların ve jenerik uyarı kutusunun temizlenmesi, geniş ekran ortalaması, tarayıcı yönlendirmesi.

- **Çift tıklanabilir paket:** `tools/build-app.sh [--release]` derlemeyi yapıp `target/MacCare.app` paketini kurar. Dock ikonu `tools/appicon.swift` ile `assets/icons/svg/brand_maccare.svg`’den üretilir: macOS ikon ızgarasına göre ortalanmış vurgu renkli yuvarlatılmış plaka + beyaz kalkan işareti, `iconutil` ile `MacCare.icns`.

Tüm kapılar temiz: `cargo test` 261 test (10 suite: 26 birim, 22 charts, 5 compile, 1 contract, 8 rig, 2 illustration_ui, 25 selected, 21 task4, 117 ui, 34 ui_redesign), `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `git diff --check`.

## Task 5 özeti

- Siyah içerik yüzeyi düzeltildi: egui 0.36 `ThemePreference` varsayılanı `System` olduğundan macOS koyu tema bildirdiğinde varsayılan koyu stile düşülüyordu; ayrıca eframe’in varsayılan `clear_color` değeri koyu. `theme::configure` artık `Theme::Light` sabitliyor, aynı aydınlık `Visuals`’ı iki tema yuvasına da yazıyor, `MacCareApp` `clear_color`’ı aydınlık yüzeye çeviriyor ve içerik `BACKGROUND` çerçevesiyle boyanıyor.
- İçerik sütunu satır düzeninde kalıyordu (`ScrollArea` üst düzeni devralıyor); sütun artık açıkça dikey.
- Kenar çubuğu ~88 px ikon rayına indirildi (kenar boşluklarıyla ~104 px), tam yükseklikte ve kısa pencerelerde kaydırılabilir.
- `strong()` başlıklar beyaz kaldığı için görünmezdi; etkin widget metin rengi koyuya çekildi (WCAG AA kontrast testi eklendi).
- Ray ikonları artık özel tek renkli SVG seti (`assets/icons/svg` → `assets/icons/png`, `src/icons.rs`); seçili çip üzerinde beyaz, diğer durumlarda metin rengiyle boyanır. Marka kalkanı ray başlığında, kompakt başlıkta ve Genel Bakış başlığında görünür.
- Onay pencereleri Escape ile kapanıyor; 320/390/1280 genişlik, uzun Türkçe metin, AccessKit ad taraması ve yüzey boyama testleri eklendi.
- Yeni dokümanlar: `README.md`, `docs/feature-map.md`, `docs/validation.md`.

## Doğrulama ve kanıtlar

- `.superpowers/sdd/2026-10-08-maccare-egui/task5-report.md` ve `task6-report.md` (vektör/koyu tema/hareket turu: kök nedenler, düzeltmeler, RED/GREEN, komutlar, sınırlar, kararlar).
- `docs/validation.md` (komutlar, test envanteri, yerel doğrulama, erişilebilirlik notları, görsel fark notları).
- Yerel çalıştırma: `./target/debug/maccare` ile 1060×792 pencere; `screencapture` ile aydınlık, koyu ve Ayarlar ekranı görüntüleri alındı. Koyu/aydınlık görünüm `target/verify-*` altındaki geçici HOME’larda `preferences.toml` ile sabitlendi (uygulamanın kendi verisine dokunulmadı); 390×700 dar pencere görüntüleri geçici `with_inner_size([390, 700])` ile alınıp geri alındı. Hiçbir tarama/taşıma/kaldırma çalıştırılmadı.
- Paket doğrulaması: `tools/build-app.sh` (hata ayıklama, 38 MB) ve `tools/build-app.sh --release` (9,6 MB) paket üretip `open target/MacCare.app` ile açıldı; süreç ve pencere görüntüsü doğrulandı, ardından uygulama kapatıldı. İkon `NSWorkspace.icon(forFile:)` ve çalışan süreçte `NSRunningApplication.icon` üzerinden kontrol edildi: 1024 px plaka, jenerik yer tutucu değil (`plutil -lint` OK). Not: Dock jenerik simgeyi önbellekten göstermeye devam ediyorsa `killall Dock` gerekir.
- Not: macOS’ta `/tmp` bir symlink olduğu için `open_verified_home` geçici HOME olarak `/tmp/...` yollarını bilinçli olarak reddeder (aksi halde tercihler sessizce varsayılana düşer).

## Kalan öneriler

1. Elle VoiceOver/Accessibility Inspector turu (bu terminal oturumunda mümkün değildi; otomatik AccessKit taraması alt sınır).
2. Kart aralıklarının referansa biraz daha yaklaştırılması; istenirse araç başına ikinci bir ikon varyantı (şu an tek çizim).
3. Ayarlar ekranına “Kompakt yoğunluk” veya araç başına yoğunluk seçenekleri eklemek (şu an iki kırılım noktası: 650 px).
4. `src/vector.rs` alt kümesini genişletmek: `<g>` ve `transform` desteği (yeni sanat eserleri için), `fill`/gradient yerine yalnız vuruş politikası korunarak.
5. Farklı disklerde taşıma için güvenli birim başına Çöp Sepeti uyarlayıcısı.
6. Modern macOS Giriş Öğeleri için Apple genel API’si çıkarsa envanter genişletmesi.

## Güvenlik ve ürün sınırları

- Tarama yalnızca kullanıcının başlattığı ve seçtiği kökte çalışır. Testler geçici klasör ve sahte backend kullanır.
- Capability-relative erişim; symlink izlenmez, `.app` içinde yalnızca boyut tahmini için salt okunur gezinme yapılır, mount/device sınırı geçilmez.
- Taşıma yalnızca açık seçim ve ayrı onaydan sonra, aynı disk üzerindeki doğrulanmış Çöp Sepeti’ne `RENAME_EXCL` ile yapılır; mevcut öğe ezilmez. Farklı diskler v1’de analiz-only.
- Startup ekranı yalnızca LaunchAgents/LaunchDaemons plist envanterini gösterir; modern Login Items için tam liste iddiası yoktur.
- Tercihler/istatistikler yalnızca `~/Library/Application Support/MacCare` altında tutulur; gizlilik tercihi kapatıldığında yeni kayıt yazılmaz.

## Doğrulama komutları

```sh
rtk cargo test
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk git diff --check
rtk cargo run
```

Rust crate/API araştırmasında kullanılan kaynaklar: [sysinfo 0.39.6](https://docs.rs/sysinfo/0.39.6/sysinfo/), [plist 1.10.1](https://docs.rs/plist/1.10.1/plist/), [egui 0.36.2 Context](https://docs.rs/egui/0.36.2/egui/struct.Context.html), [eframe 0.36.2 App](https://docs.rs/eframe/0.36.2/eframe/trait.App.html), [Apple SMAppService](https://developer.apple.com/documentation/servicemanagement/smappservice?language=objc%2Cobjc), [Apple Launch Daemons and Agents](https://developer.apple.com/library/archive/documentation/MacOSX/Conceptual/BPSystemStartup/Chapters/CreatingLaunchdJobs.html).


## 2026-10-16 — UX denetimi, Derin Analiz, kalıntılar, başlangıç aç/kapa

Ayrıntılar: `AGENTS.md` → "Current handoff" (2026-10-16 maddesi) ve plan `docs/superpowers/plans/2026-10-15-ux-audit-derin-analiz-kalintilar.md`. Değişiklikler commit edilmedi; kapılar yeşil (558 test). Yerel pencerede görsel doğrulama (CSP, küçük resimler, koyu mod, kompakt genişlik) bekliyor.

## 2026-10-17 — Layout denetimi (L1–L10) ve Disk Haritası

Ayrıntı: `AGENTS.md` → "Current handoff" (2026-10-17 maddesi), spec ve plan dosyaları (plan sonunda SDD kararları). Çalışma `claude/ui-audit-disk-size-ff5329` dalında; eski egui `/Applications/MacCare.app` Çöp Sepeti'ne taşındı, yerine Tauri release paketi kuruldu. Gerçek pencerede görsel doğrulama (ekran kaydı izni) ve gerçek bir klasörde harita taraması kullanıcıya bırakıldı; tarama yalnız kullanıcı tıklamasıyla başlar.

## 2026-10-17 — Hareket, düğme durumları, sonuç yanıtı ve SVG Disk Haritası

Ayrıntı: `AGENTS.md` → "Current handoff" (2026-10-17 "Hareket…" maddesi), spec `docs/superpowers/specs/2026-10-17-hareket-buton-disk-haritasi-design.md` ve plan `docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`. Çalışma `claude/hareket-buton-disk-haritasi` dalında. Disk Haritası artık SVG; seçim tek dokunuşla yapılır; "Tümünü seç" onay adımını atlamaz. Gerçek Tauri penceresinde görsel doğrulama (ekran kaydı izni) kullanıcıya bırakıldı; web önizlemede (IPC taslağı) tüm faz betikleri yeşildi. Paket (`tauri build`) bu işte yapılmadı.
