# MacCare 10 Ekran Kapsamlı Redesign Spesifikasyonu

## 1. Amaç ve Vizyon

Kullanıcı ekran görüntülerinde tespit edilen "boş çöl sendromu"nu (özellikle geniş ekranda aşırı boş krem zemin, tek başına duran küçük gri butonlar, her ekranın tepesinde tekrarlayan jenerik "Güvenli işlem" kutusu ve boş Browser ekranı) ortadan kaldırmak.
MacCare'in Genel Bakış (Overview) ekranındaki sıcak, dost canlısı, Mac ile bütünleşik "warm flat" tasarım dilini ve zengin Lyon tabanlı illüstrasyon/karakter sistemini tüm 10 ekrana yaymak.

---

## 2. Tasarım İlkeleri & Güvenlik Kriterleri

1. **Kullanıcı Başlatmalı Taramalar (Zero Auto-scan):** Hiçbir ekrana geçiş yapıldığında otomatik tarama başlamaz. Tarama sadece kullanıcının açıkça bir butona basmasıyla başlar.
2. **Karakter ve Sahne Zenginliği:** Her ekranda ilgili aracın renkli Lyon karakter ikonu (`Illustration::Character(Destination)`) veya sahne illüstrasyonu yer alır.
3. **Tek Tıkla Kolay Erişim (Presets):** Finder diyaloğu açmak yerine en sık taranan klasörler için hazır butonlar sunulur (ör. `/Applications`, `~/Downloads`, `~/Pictures`, `~/Documents`).
4. **Boş Durum (Empty/Idle State) Estetiği:** Bir ekran henüz taranmamışken sadece kuru bir buton göstermek yerine, aracın ne yaptığını, verileri nasıl koruduğunu anlatan rehber kartlar ve belirgin eylem alanı (Hero Action Card) yer alır.
5. **Dengeli & Ortalanmış Geniş Ekran Düzeni:** Geniş pencerelerde içerik aşırı yayılmayacak, maksimum 840–880px genişlikte ortalanarak zarif bir kart hiyerarşisi oluşturulacaktır.
6. **Türkçe & Erişilebilirlik:** Tüm butonlar, etiketler ve AccessKit açıklamaları Türkçe, net ve açıklayıcı olacaktır.

---

## 3. Ekran Bazında Tasarım Detayları

### 3.1. Ortak Bileşenler (`src/views/common.rs`)
- `hero_header(ui, destination, title, subtitle, is_dark)`:
  - Sol tarafta 44x44 boyutunda aracın renkli karakter ikonu (`illustration::draw_character`).
  - Sağ tarafta 22pt kalın başlık ve 14pt açıklama metni.
  - Kart şeklinde zarif arka plan dolgusu ve kenarlık.
- `quick_chip(ui, icon_text, label)`:
  - Standart klasörler (`~/Downloads`, `~/Documents` vb.) için basılabilir şık hap (pill) buton.
- `metric_card(ui, title, value_str, subtitle, color)`:
  - İstatistikler ve Sistem İzleme için KPI gösterge kartı.

### 3.2. `Destination::Browser` (`src/views/browser.rs`)
- Sıfırdan oluşturulacak yeni görünüm.
- **Hero Kartı:** `browser.svg` karakteri, "Tarayıcı Gizliliği & Çerez Temizliği".
- **Gizlilik Bildirimi Kartı:** Çerezlerin silinmesinin sitelerdeki oturumları kapatabileceğini ve MacCare'de bu verilerin her zaman korunduğunu açıklayan warm flat bilgi kartı.
- **Desteklenen Tarayıcılar Bölümü:** Safari, Google Chrome, Firefox, Brave profilleri hakkında bilgi.
- **Eylem Butonları:** "Hızlı Temizlikte Tarayıcı Verilerini İncele" ve "Önbellekleri Tara".

### 3.3. `Destination::Duplicates`, `Photos`, `JunkFiles` (`src/views/selected_folder.rs`)
- **Idle (Başlangıç) Durumu Redesign:**
  - İlgili aracın karakter ikonu ve özel hero başlığı.
  - Hızlı Klasör Önayarları (Presets):
    - *Yinelenenler:* `~/Downloads`, `~/Documents`, `~/Desktop`, `Klasör seç` (Finder diyaloğu).
    - *Fotoğraflar:* `~/Pictures`, `~/Downloads`, `Klasör seç`.
    - *Gereksiz Dosyalar:* `~/Downloads`, `~/Library/Caches`, `Klasör seç`.
  - Akıllı Koruma Bilgi Kartı: Her kopya grubunda en az 1 dosyanın korunduğunu ve yalnızca onaylananların Çöp Sepeti'ne taşındığını anlatan kart.

### 3.4. `Destination::Applications` (`src/views/apps.rs`)
- **Idle Durumu Redesign:**
  - `applications.svg` karakter ikonu ile hero başlık.
  - Birincil Buton: **"Sistem Uygulamalarını Tara (/Applications)"** (Tek tıkla doğrudan standart sistem dizinini tarar).
  - İkincil Butonlar: **"Kullanıcı Uygulamalarını Tara (~/Applications)"** ve **"Uygulamalar klasörünü seç"** (Finder diyaloğu).
  - Güvenli Kaldırma Kartı: Yalnızca seçilen `.app` paketinin Çöp Sepeti'ne taşındığını ve kalıcı silme yapılmadığını açıklar.

### 3.5. `Destination::Startup` (`src/views/startup.rs`)
- **Redesign:**
  - `startup.svg` karakter ikonu ile hero başlık.
  - "Başlangıç öğelerini tara" butonu.
  - macOS Giriş Öğeleri (Login Items) ile LaunchAgents/LaunchDaemons farkını anlatan şık bilgi kartı.
  - Taranan sonuçlar için: Her servis bir kart satırı olarak gösterilir; `[RunAtLoad]` (Yeşil/Nane) ve `[KeepAlive]` (Mercan/Şeftali) renkli pill rozetleriyle vurgulanır.

### 3.6. `Destination::System` (`src/views/system_monitor.rs`)
- **Redesign:**
  - `system_monitor.svg` karakter ikonu ile üst bar ve "Sistem bilgilerini yenile" butonu.
  - 3 Sütunlu Responsive Dashboard:
    - 🟢 CPU Gösterge Kartı (`metric_gauge`)
    - 🔵 Bellek Gösterge Kartı (`metric_gauge`) + Kullanılan / Toplam GB
    - 🟣 Disk Gösterge Kartı (`storage_ring` veya `metric_gauge`) + Kullanılan / Toplam Alan

### 3.7. `Destination::Statistics` (`src/views/statistics.rs`)
- **Redesign:**
  - `statistics.svg` karakter ikonu ile hero başlık.
  - 3 Büyük KPI Kartı:
    - 💾 **Toplam Temizlenen:** Formatlı GB/MB (ör. `0 MB` veya `1.2 GB`)
    - 🎯 **Toplam İşlem:** Formatlı sayı (ör. `0 işlem`)
    - 🛡️ **Gizlilik Durumu:** "%100 Yerel"
  - Geçmiş Listesi: Formatlı zaman, işlem türü rozeti ve temizlenen boyut içeren şık kart listesi; boşken dost canlısı boş durum mesajı.

### 3.8. `Destination::Settings` (`src/views/settings.rs`)
- **Redesign:**
  - Jenerik sarı uyarı kartı kaldırılır.
  - Gruplanmış Tematik Kartlar:
    - 🎨 Görünüm & Tema (Açık, Koyu, Sistem ikonlu butonlar)
    - ⚡ Hareket & Animasyonlar ("Hareketi azalt" toggle'ı ve açıklayıcı rehber)
    - 🧹 Temizlik Eşikleri (MB/GB formatlı eşikler, gün sınırları)
    - 🔒 Gizlilik & Depolama ("Yerel istatistikleri sakla" toggle'ı ve yerel yol bilgisi)
  - Altta belirgin "Ayarları kaydet" butonu ve kaydedildi bildirimi.

### 3.9. `Destination::QuickClean` (`src/views/quick_clean.rs`)
- **Idle Durumu Geliştirmesi:**
  - Hero bölümünde `quick_clean.svg` karakteri.
  - Kapsam kartları: Sistem Önbellekleri, Uygulama Günlükleri ve Tarayıcı Verileri kartları.
  - Büyük "Hızlı taramayı başlat" butonu.

### 3.10. `src/app.rs`
- `render_content` içindeki tekrarlayan sarı "Güvenli işlem" kartını temizlemek.
- `Destination::Browser` yönlendirmesini eklemek.
- Her ekranın kendi zengin tasarımını doğrudan çizmesine izin vermek.
