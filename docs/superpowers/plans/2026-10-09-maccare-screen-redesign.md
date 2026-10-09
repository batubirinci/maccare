# MacCare 10 Ekran Kapsamlı Redesign Uygulama Planı

> **Hedef:** Tüm 10 uyguluma ekranını Overview ekranının estetik düzeyine yükseltmek; "boş çöl" hissini giderip zengin hero kartları, karakter ikonları, hızlı klasör butonları, KPI kartları ve tutarlı warm flat tasarım dilini entegre etmek.

---

### Görev 1: Ortak Tasarım Bileşenleri (`src/views/common.rs`) & Test Altyapısı
**Dosyalar:**
- Oluştur: `src/views/common.rs`
- Güncelle: `src/views/mod.rs`
- Oluştur: `tests/ui_redesign.rs`

- [ ] **Adım 1:** `tests/ui_redesign.rs` içinde test yaz:
  - `hero_header` doğru render oluyor ve erişilebilirlik düğümleri oluşturuluyor.
  - `kpi_card` başlık, formatlı değer ve alt açıklamayı çiziyor.
  - `quick_chip` tıklandığında aksiyon üretiyor.
- [ ] **Adım 2:** Testi çalıştır ve RED gör (`rtk cargo test --test ui_redesign`).
- [ ] **Adım 3:** `src/views/common.rs` modülünü yaz:
  - `hero_header(ui, destination, title, subtitle, is_dark)`
  - `kpi_card(ui, title, value, subtitle, accent_color)`
  - `quick_chip(ui, icon_str, label) -> egui::Response`
  - `info_box(ui, title, message, is_warn)`
  - `status_pill(ui, label, color)`
- [ ] **Adım 4:** Testleri çalıştır ve GREEN gör (`rtk cargo test --test ui_redesign`).
- [ ] **Adım 5:** Format ve clippy kontrolü yap, commit et (`feat: add shared warm flat UI components for view redesign`).

---

### Görev 2: Tarayıcı Temizliği Görünümü (`src/views/browser.rs`) & `app.rs` Yönlendirmesi
**Dosyalar:**
- Oluştur: `src/views/browser.rs`
- Güncelle: `src/views/mod.rs`
- Güncelle: `src/app.rs`
- Güncelle: `tests/ui_redesign.rs`

- [ ] **Adım 1:** `tests/ui_redesign.rs` içine test ekle: `browser_view_renders_hero_and_guidance_cards`.
- [ ] **Adım 2:** Testi çalıştır ve RED gör.
- [ ] **Adım 3:** `src/views/browser.rs` dosyasını oluştur:
  - `BrowserView` yapısı.
  - `hero_header` ile `Destination::Browser` karakter ikonu.
  - Gizlilik & Oturum koruma uyarı kartı.
  - Desteklenen tarayıcı kartları (Safari, Google Chrome, Firefox).
  - Hızlı Temizlik ve tarayıcı verileri tarama yönlendirmesi.
- [ ] **Adım 4:** `src/app.rs` içinde `browser: views::browser::BrowserView` tanımla ve `Destination::Browser` için çağır.
- [ ] **Adım 5:** Testleri çalıştır ve GREEN gör.
- [ ] **Adım 6:** Format ve clippy kontrolü yap, commit et (`feat: implement dedicated browser cleanup view and app routing`).

---

### Görev 3: Klasör Seçimli Temizleyiciler Redesign (Duplicates, Photos, JunkFiles)
**Dosyalar:**
- Güncelle: `src/views/selected_folder.rs`
- Güncelle: `tests/ui_redesign.rs`

- [ ] **Adım 1:** `tests/ui_redesign.rs` içine test ekle: `folder_views_render_hero_and_preset_chips`.
- [ ] **Adım 2:** Testi çalıştır ve RED gör.
- [ ] **Adım 3:** `src/views/selected_folder.rs` dosyasını güncelle:
  - Idle durumunda moduna göre (`Duplicates`, `Photos`, `Clutter`):
    - `hero_header` (ilgili karakter ikonu ve özel açıklama).
    - Hızlı Klasör Önayar Butonları (Presets):
      - Duplicates için: `İndirilenler (~/Downloads)`, `Belgeler (~/Documents)`, `Masaüstü (~/Desktop)`, `Klasör seç`
      - Photos için: `Resimler (~/Pictures)`, `İndirilenler (~/Downloads)`, `Klasör seç`
      - Clutter için: `İndirilenler (~/Downloads)`, `Önbellekler (~/Library/Caches)`, `Klasör seç`
    - Akıllı Koruma Bilgi Kartı (Warm flat kutu: Orijinal koruma garantisi ve güvenli Çöp Sepeti taşıması).
  - Taranan sonuçlar ekranında mevcut tabloyu koru ancak başlık alanını ferahlat.
- [ ] **Adım 4:** Testleri çalıştır ve GREEN gör (`rtk cargo test`).
- [ ] **Adım 5:** Format ve clippy kontrolü yap, commit et (`feat: redesign folder selection views with hero headers and quick presets`).

---

### Görev 4: Uygulamalar ve Başlangıç Ekranları Redesign (`apps.rs`, `startup.rs`)
**Dosyalar:**
- Güncelle: `src/views/apps.rs`
- Güncelle: `src/views/startup.rs`
- Güncelle: `tests/ui_redesign.rs`

- [ ] **Adım 1:** `tests/ui_redesign.rs` içine test ekle: `apps_and_startup_render_redesigned_cards_and_badges`.
- [ ] **Adım 2:** Testi çalıştır ve RED gör.
- [ ] **Adım 3:** `src/views/apps.rs` güncelle:
  - `hero_header` (`Destination::Applications`).
  - Birincil Buton: 🚀 **"Sistem Uygulamalarını Tara (/Applications)"** (Tek tıkla doğrudan `/Applications` dizinini tarar).
  - İkincil Buton: 📂 **"Kullanıcı Uygulamalarını Tara (~/Applications)"** ve **"Uygulamalar klasörünü seç"** (Finder diyaloğu).
  - Güvenli Çöp Sepeti koruma kartı.
- [ ] **Adım 4:** `src/views/startup.rs` güncelle:
  - `hero_header` (`Destination::Startup`).
  - "Başlangıç öğelerini tara" butonu + Sistem Ayarları Giriş Öğeleri rehber kartı.
  - Taranan liste tasarımı: Ham metin yerine her servis için `status_pill` ile `[RunAtLoad]` (Nane yeşili) ve `[KeepAlive]` (Mercan) rozetleri içeren kart satırları.
- [ ] **Adım 5:** Testleri çalıştır ve GREEN gör (`rtk cargo test`).
- [ ] **Adım 6:** Format ve clippy kontrolü yap, commit et (`feat: redesign applications and startup views with presets and status badges`).

---

### Görev 5: Sistem İzleme, İstatistikler ve Ayarlar Redesign
**Dosyalar:**
- Güncelle: `src/views/system_monitor.rs`
- Güncelle: `src/views/statistics.rs`
- Güncelle: `src/views/settings.rs`
- Güncelle: `tests/ui_redesign.rs`

- [ ] **Adım 1:** `tests/ui_redesign.rs` içine test ekle: `dashboard_kpis_and_grouped_settings_render_properly`.
- [ ] **Adım 2:** Testi çalıştır ve RED gör.
- [ ] **Adım 3:** `src/views/system_monitor.rs` güncelle:
  - `hero_header` (`Destination::System`) + "Sistem bilgilerini yenile" butonu.
  - 3 Sütunlu Yan Yana Dashboard Grid:
    - 🟢 CPU Gösterge Kartı (`metric_gauge`)
    - 🔵 Bellek Gösterge Kartı (`metric_gauge`) + Kullanılan/Toplam GB
    - 🟣 Disk Gösterge Kartı (`storage_ring`) + Kullanılan/Toplam Disk
- [ ] **Adım 4:** `src/views/statistics.rs` güncelle:
  - `hero_header` (`Destination::Statistics`) + "Yerel istatistikleri yenile" butonu.
  - 3 Büyük `kpi_card`:
    - 💾 **Kazanılan Alan** (`format_bytes(logical_bytes)`)
    - 🎯 **Toplam Temizlik** (`operations` adet)
    - 🛡️ **Gizlilik Durumu** ("%100 Yerel")
  - Geçmiş tablosu: Tarih, işlem türü rozeti ve temizlenen boyut içeren şık kart listesi; boşken dost canlısı boş durum kartı.
- [ ] **Adım 5:** `src/views/settings.rs` güncelle:
  - `hero_header` (`Destination::Settings`).
  - Gruplanmış Tematik Kartlar:
    - Görünüm & Tema (Açık / Koyu / Sistem)
    - Hareket & Animasyonlar ("Hareketi azalt" toggle'ı ve rehber)
    - Temizlik Eşikleri (MB/GB dönüştürücülü etiketler)
    - Gizlilik & Yerel Depolama (Yerel istatistik toggle'ı ve yerel yol)
  - Altta belirgin "Ayarları kaydet" butonu ve kaydedildi bildirimi.
- [ ] **Adım 6:** Testleri çalıştır ve GREEN gör (`rtk cargo test`).
- [ ] **Adım 7:** Format ve clippy kontrolü yap, commit et (`feat: redesign system monitor, statistics, and settings views`).

---

### Görev 6: Genel Bakış, Hızlı Temizlik & `app.rs` Son Entegrasyon ve Doğrulama
**Dosyalar:**
- Güncelle: `src/app.rs`
- Güncelle: `src/views/quick_clean.rs`
- Güncelle: `tests/ui.rs`

- [ ] **Adım 1:** `src/app.rs` içindeki tekrarlayan sarı "Güvenli işlem" kutusunu kaldır (artık her ekran kendi entegre hero ve koruma kartına sahip).
- [ ] **Adım 2:** Geniş ekranlarda içeriği maksimum 860px genişliğinde ortalayarak dengeli kenar boşlukları sağla.
- [ ] **Adım 3:** `quick_clean.rs` idle ekranına taranacak kapsam kartlarını (Önbellekler, Günlükler, Tarayıcı Verileri) ekle.
- [ ] **Adım 4:** Tüm testleri çalıştır (`rtk cargo test`).
- [ ] **Adım 5:** Format, clippy ve diff kontrolü yap:
  ```sh
  rtk cargo fmt --check
  rtk cargo clippy --all-targets -- -D warnings
  rtk git diff --check
  ```
- [ ] **Adım 6:** macOS uygulamasını derle (`tools/build-app.sh --release`), çalıştır ve doğrula.
- [ ] **Adım 7:** Commit et (`feat: finalize cohesive 10-screen warm flat redesign`).
