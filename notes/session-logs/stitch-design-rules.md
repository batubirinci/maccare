# Stitch MacCare UI Tasarım Sistemi ve Proje Ekran Hafızası

Bu doküman, Google Stitch MCP projesindeki (`4170053851867556720` - "MacCare Cleaner UI") **tüm ekranların** tasarım kodlarını, mimarisini ve ekran hafızasını içerir.

---

## 1. Google Stitch Proje Bilgileri
- **Proje URL:** [Google Stitch Canvas](https://stitch.withgoogle.com/projects/4170053851867556720?pli=1)
- **Proje ID:** `4170053851867556720`
- **Tasarım Konsepti:** `Warm Retro-Tech macOS Utility`
- **Genel Bakış (Ana Referans):** Kullanıcının doğrudan belirttiği tam orijinal Stitch tasarımı [`notes/session-logs/stitch-genel-bakis-original.html`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/session-logs/stitch-genel-bakis-original.html) dosyasına birebir kaydedilmiştir.

---

## 2. Projedeki Tüm Ekranlar ve Durumları

| # | Ekran Başlığı | Stitch Screen ID | Boyut / Mod | Açıklama & Durum |
|---|---|---|---|---|
| 1 | **MacCare Sistem Bakımı (Genel Bakış)** | `3c9cfa8585444fea908d2226752f10c8` | 2560x2216 | **Kullanıcının ana referans Genel Bakış ekranı**. Robot maskot, 3 KPI karo (24.8 GB, 142 Görev, 98/100 Gizlilik), 7:5 bölünmüş Hızlı Temizlik Hedefleri ve Canlı Donanım göstergeleri. |
| 2 | **Hızlı Temizlik - Canlı Tarama** | `ff182db8d2d54777880aeb72f6479662` | 2560x2048 | Dairesel %68 ilerleme radarı, 1.420 taranan dosya sayacı, canlı taranan dosya terminal şeridi, duraklat/iptal butonları. |
| 3 | **Tarayıcı Temizliği ve Çerez Yönetimi** | `3a081ff1ace64d54bebcc4019d640e12` | 2560x2048 | 3 sütunlu tarayıcı kartları (Safari, Google Chrome, Mozilla Firefox), oturum koruma switch'leri, beyaz liste bildirim kutusu. |
| 4 | **Yinelenen Dosya Analizi (Çift Dosyalar)** | `3149233693708262571` | 2560x1856 | 1280x903 standart neo-brutalist pencere. Sol liste (18 kopya grubu) ve sağ ikili karşılaştırma vitrini (Orijinal kilitli vs Gereksiz kopya seçili). |
| 5 | **Fotoğraflar (Kütüphane Temizliği)** | `9791395001489841029` | 2560x1856 | Benzer / bulanık çekim analizleri, fotoğraf önizleme ızgarası, akıllı çöp sepeti taşıma aksiyonu. |
| 6 | **Uygulama Yöneticisi** | `10296403785606326493` | 2560x1856 | Kaldırılabilir uygulamalar listesi, artık dosyalar/önbellek ayıklama paneli, güvenli kaldırma güvencesi. |
| 7 | **Bellek Temizliği (RAM Purge)** | `6156751562496743053` | 2560x1856 | 4.2 GB boşaltılabilir RAM tespiti, pasif sekmeler listesi, Safe Purge kernel güvencesi. |
| 8 | **Sistem İzleme (Hardware & Telemetry)** | `16442347756042515399` | 2560x1856 | M2 CPU 8 çekirdek yük dağılımı (4E + 4P), GPU, NVMe SSD %99 sağlık skoru, 4.8W güç tüketimi ve Wi-Fi 6 bant genişliği. |
| 9 | **MacCare Sistem Bakımı (Karanlık Mod)** | `c6b174be02d444c1be6b3e55dc9c4eee` | 2560x2224 | Koyu temalı dashboard varyasyonu. |

---

## 3. Orijinal Genel Bakış Tasarımının Mimarisi ve Bileşenleri

Kullanıcının talep ettiği ve hafızaya alınan orijinal Genel Bakış sayfası şu ana bloklardan oluşur:

1. **Sabit Sol Menü (`aside.w-60`):**
   - macOS Ventura trafik ışıkları
   - Disket robot logolu `MacCare v3.4 Yardımcı` başlığı
   - `Temizlik Modülleri` altında 10 navigasyon bağlantısı:
     1. Genel Bakış (`space_dashboard`)
     2. Hızlı Temizlik (`mop`)
     3. Tarayıcı Temizliği (`travel_explore`)
     4. Çift Dosyalar (`content_copy`)
     5. Fotoğraflar (`photo_library`)
     6. Uygulamalar (`apps`)
     7. Başlangıç (`rocket_launch`)
     8. Sistem İzleme (`monitoring`)
     9. İstatistikler (`insights`)
     10. Ayarlar (`settings`)
   - Alt durum kutusu: `SİSTEM HARİKA / MacBook Pro M2 • 16 GB Bellek`

2. **Üst Çubuk (`header.fixed`):**
   - Robot maskot, `MacCare — Sistem Bakımı` başlığı, `Canlı Koruma` rozeti ve profil ikonu.

3. **Üst Hero Durum Vitrini (`section`):**
   - Disket robot maskot görseli (`AEtjO1Vw2QKsSko...`)
   - Çizgi roman konuşma balonu: *"Custy Robot Bildirimi: Sistem durumu harika görünüyor! Biraz gereksiz önbellek temizleyebiliriz."*
   - Büyük Başlık: `MacCare Sistem Bakımı`
   - Mercan Hızlı Temizlik CTA butonu (`#quickScanBtn`) ve `Derin Analiz (Deep Scan)` butonu.

4. **3 Adet KPI Karo Kartı:**
   - **Kazanılan Alan:** 24.8 GB (Bu Ay +6.2 GB, Kayıp Alan %3.2 Azaldı)
   - **Başarılı İşlemler:** 142 Görev (%99.4 Başarı, Haftalık Otomatik Rutin)
   - **Gizlilik Durumu:** 98/100 (Koruma Aktif, Çok Düşük Risk)

5. **7:5 İkili İnceleme ve Sağlık Alanı:**
   - **Sol (7 Kolon - Hızlı Temizlik Hedefleri):**
     - Sistem & Uygulama Önbelleği (8.4 GB - 3,410 Öğe)
     - Tarayıcı Geçmişi & Çerezler (2.1 GB - 890 Öğe)
     - İndirilen Eski Dosyalar (14.3 GB - 28 Öğe)
     - Alt çubuk: Temizlenebilir toplam hacim `24.8 GB`, "Hemen Boşalt" butonu.
   - **Sağ (5 Kolon - Canlı Sistem Durumu):**
     - Bellek (RAM): 6.4 / 16 GB (Normal, %40 dolu)
     - İşlemci (CPU): %14 Yük (Serin 38°C)
     - Macintosh HD (SSD): 214 GB / 512 GB (%42 Dolu, Sağlıklı)

---

## 4. Renk Paleti ve Tasarım Token'ları
- **Kağıt Fildişi Zemin:** `#FFF8EC`
- **Kontur ve Mürekkep Çizgiler:** `#2C3442` / `#141c29` (2px solid)
- **Mercan Kırmızı (Primary):** `#FF6B6B` / `#ae2f34`
- **Nane Yeşili (Secondary):** `#4ECDC4` / `#7cf6ec` / `#006a65`
- **Kehribar Sarısı (Tertiary):** `#FFDF9B` / `#FFD166`
- **Neo-Brutalist Gölgeler:** `shadow-[2px_2px_0px_#2C3442]`, `shadow-[3px_3px_0px_#2C3442]`, `shadow-[4px_4px_0px_#2C3442]`
