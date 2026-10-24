# Cem (36, eski Windows/CCleaner Pro kullanıcısı, ilk Mac'i) — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Cem 8 yıl CCleaner Pro kullanmış. "Özel Temizlik", "Sağlık Kontrolü", "Planla", Kayıt Defteri temizleyici, Sürücü Silici, Yazılım Güncelleyici ve "Temizlik geçmişi" alışkanlıklarını Mac'e taşımaya çalışıyor.
Her hedef için ekran → `id` → JS işleyici → Tauri komutu → arka uç zincirini kodda izledim. Uygulama açılmadı, hiçbir komut çalıştırılmadı (salt okunur).

İzlenen dosyalar:
- Arayüz: `ui/index.html` (nav 802-860; Genel Bakış 896; Hızlı Temizlik 1100; Tarayıcı 1435; Uygulamalar 2037; Başlangıç 2132; Sistem İzleme 2219; İstatistikler 2390; Ayarlar 2529), `ui/app.js`, `ui/diskmap.js`.
- Arka uç: `src/tauri_commands/{quick,browser,apps,system,prefs,folders,disk_map,helper}.rs`, `src/scanner/{mod,roots,browser,leftovers}.rs`, `src/persistence.rs`, `src/cleanup.rs`, `src/main.rs`, `src/startup.rs`.
- Yapılandırma/belge: `Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, `Info.plist`, `README.md`, `docs/feature-map.md`, `docs/validation.md`, spec `docs/superpowers/specs/2026-10-20-guvenlik-modeli-kalici-silme-design.md`.
- Tauri 2.12.3 kaynağındaki varsayılan menü (`~/.cargo/registry/src/*/tauri-2.12.3/src/menu/menu.rs:142-240`; sürüm `Cargo.lock` ile aynı).

Alt proje eşlemesi spec'ten alındı (design.md:14-28): 2 otomasyon, 3 tarayıcılar, 4 temizlik kapsamı (hariç tutma listesi dahil), 5 ağ (yazılım güncelleyici + MacCare'in kendi güncellemesi), 6 sistem/performans (sağlık kontrolü dahil), 7 Fotoğraflar.app, 8 Finder/Dock.
Spec'in "yapılamayacaklar" listesi (design.md:29-31): Kayıt Defteri temizleyici, sürücü güncelleyici, Sistem Geri Yükleme, APFS/SSD'de boş alan güvenli silme.

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | Özel Temizlik: kategori/alt kategori seçimi | 🟡 Kısmi | `quickScanBtn` index.html:929 → `runOverviewScan` app.js:1750 → `start_quick_scan` quick.rs:300 → `summarize_and_store` quick.rs:235 (aday = tek dosya; `items` yalnız Downloads/LargeFiles, :263-278) → `renderOverviewResults` app.js:1688 ("Dosyaları gör" yalnız kişisel kategoriler, :1707) → `perform_quick_clean(categories, mode)` quick.rs:308. Hızlı Temizlik aynı komutu 3 kartla kullanır (index.html:1177-1240; app.js:1880-1957), dosya listesi yok. Tarayıcı: 3 tarayıcı × 3 kutu (index.html:1560-1680) → `clean_browser`. | Yalnız 3 sabit kutu (Önbellek/Günlük/Geliştirme) + 2 isteğe bağlı kişisel kategori. Hangi uygulamanın/klasörün/dosyanın gideceğini göremez, alt kategori yok; onay penceresi yalnız kategori adı sayar (app.js:1778, 2204). |
| 2 | "Sağlık Kontrolü" benzeri tek tık genel kontrol (Genel Bakış ile karşılaştırma) | 🟡 Kısmi | Genel Bakış tek tık = `start_quick_scan`/`start_deep_scan` (app.js:1756): yalnız dosya taraması. Çöp (index.html:1244), sistem konumları (:1279), tarayıcı ("dahil değildir", :965), başlangıç ayrı ekranlar. Sistem İzleme (`refreshSystemMonitorTelemetry` app.js:3984) skor/öneri üretmez; disk eşiği yalnız çubuk rengi (app.js:1496-1501). | Genel Bakış, Sağlık Kontrolü'nün yalnız "Alan" bacağıdır. Gizlilik (tarayıcı), hız (başlangıç), izin/güvenlik durumu tek özette toplanmaz; "N sorun bulundu" çıktısı yok. |
| 3 | Temizlik zamanlaması ("Planla"), otomatik çalıştırma, menü çubuğu | ❌ Yok | UI'de zamanlama anlamında öğe yok; `tauri::Builder::default()` main.rs:31, komut listesi main.rs:32-67 zamanlayıcı/bildirim/tray içermez; `tauri` yalnız `protocol-asset` özelliğiyle (Cargo.toml) → tray yok; docs/feature-map.md:84-86,94 "kapsam dışı" der. | Temizliği otomatiğe bağlayamaz, menü çubuğundan başlatamaz, bildirim alamaz. Belgeler "bilinçli yok" derken spec bunu alt proje 2 olarak planlıyor: çelişki. |
| 4 | Kayıt Defteri temizleyicisinin macOS karşılığı (plist/kalıntı) anlaşılır mı | 🟡 Kısmi | Uygulamalar: `scan_apps` → `uninstallWithLeftovers` app.js:3571 → `scan_app_leftovers(appPath)` apps.rs:358 (paket yerinde olmalı, Info.plist okur :379) → `showLeftoverModal` app.js:3496 (tek anahtar, :3532) → `clean_app_leftovers` indexes = hepsi (app.js:3599). Konumlar leftovers.rs:58-90. Başlangıç: startup.rs'te yetim/kırık plist denetimi yok. "Kayıt Defteri" sözcüğü ui/README/feature-map'te geçmez (yalnız spec design.md:29). | Kalıntı mantığı yalnız "uygulama kaldırırken" çalışır; daha önce silinmiş uygulamaların artıkları bulunamaz; kalıntılar tek tek ayıklanamaz. Registry'nin Mac'te neden olmadığı ve yerine ne kullanılacağı hiçbir yerde anlatılmıyor. |
| 5 | Sürücü silici / boş alan silme muadili | 🟡 Kısmi | Dosya düzeyinde "Güvenli sil": onay penceresi app.js:960-968 → `src/eraser.rs`; Çöp'ü güvenli boşalt `empty_trash(secure)` system.rs:252; Disk Haritası `trash_disk_map_items(mode)` disk_map.rs:555. Boş alan/sürücü silme komutu yok (main.rs:32-67). Açıklama yalnız `SECURE_DELETE_NOTE` (app.js:968) ve spec'te. | Boş alan silme ve sürücü silme yok; bunun SSD/APFS'te güvenilir olmadığı ve FileVault önerildiği yalnız "Güvenli sil" seçilince çıkan notta yazıyor. Menüde arayan, ne olduğunu göremez. |
| 6 | Yazılım/Sürücü Güncelleyici ve ağ araçları beklentisi | ❌ Yok | UI'de güncelleyici/sürücü/ağ aracı anılmaz (grep). Tek açıklama README.md:194 "Kapsam dışı": "Windows'a özel sürücü/yazılım güncelleyicileri, Recuva ve Speccy yoktur"; ağ aracı hiç anılmaz. README uygulama paketinde değil (tauri.conf.json `bundle.macOS.files`: yalnız yardımcı + plist). | Cem uygulamada bunların neden/yerine ne olduğunu öğrenemez; "eksik mi, hata mı?" diye düşünür. |
| 7 | Ayarlar: dil (TR/EN), hariç tutma listesi, özel klasör ekleme | 🟡 Kısmi | Ayarlar index.html:2529-2650: tema, hareketi azalt, 3 eşik, yerel istatistik, silme biçimi, yönetici yardımcısı. Dil alanı yok (`<html lang="tr">` :2). Hariç tutma yok; `protectedCookieDomains` için alan yok (app.js:4555 yalnız taşır). Özel klasör: Disk Haritası/Çift/Foto `pick_folder` folders.rs:500, yalnız o tarama için. `clutterMinimumBytes` app.js:4533 → `save_preferences` prefs.rs:106 → okuyan yok (quick.rs:21 sabit). | Dil ve hariç tutma yok; özel klasör kalıcı eklenemez. "Büyük dosya eşiği (MB)" kaydedilir ama Derin Analiz hâlâ 500 MiB kullanır. |
| 8 | Lisans/sürüm/yardım/destek/hakkında ve güncelleme denetimi | 🟡 Kısmi | Sürüm: `#appVersionLabel` index.html:793 ← `getVersion` app.js:4126 (`core:app:allow-version`). Hakkında: yalnız Tauri varsayılan "About" öğesi (menu.rs:187; `copyright` yok: tauri.conf.json'da `bundle.copyright` tanımsız). Lisans/yardım/destek ekranı yok; güncelleme denetimi yok. Lisans metni yalnız README.md "Lisanslar" ve kökteki LICENSE-* dosyalarında; pakete konmuyor. | Sürümü kenar çubuğunda görür; lisans, yardım, iletişim ve "güncel miyim?" sorularına yanıt yok. |
| 9 | Raporlama: sonuçları dışa aktarma; İstatistikler ↔ "Temizlik geçmişi" | ⚠️ Riskli/Hatalı | Dışa aktarma kodu yok (`capabilities/default.json` yalnız sürükleme + sürüm; export/CSV/pano grep'i boş). Geçmiş: `record_batch` persistence.rs:310-311 her DOSYA için işlem+kayıt ekler → `get_statistics_at` quick.rs:426-436 sırayı çevirmez → `updateStatisticsUI` app.js:4297 `slice(0, 15)` = en ESKİ 15 kayıt; sayaç etiketi "Oturum" (app.js:4218), Genel Bakış'ta "Görev" (app.js:1486). | "Son Temizlik Günlüğü" son temizliği değil ilk 15 kaydı gösterir; "Tamamlanan İşlem: 4.812 Oturum" gerçekte dosya sayısıdır; hiçbir şey dışa aktarılamaz. |
| 10 | "Analiz Et → Temizle" ↔ Tara → Seç → Onayla → Temizle; ⌘R, ⌘, ve Dosya/Düzen/Görünüm menüleri | 🟡 Kısmi | Akış her ekranda aynı: tara düğmesi → `runScanFlow` app.js:183 → seç → `showConfirmModal` app.js:1138 → temizle; son düğme hep "Seçilenleri Temizle". Kısayol: app.js'te yalnız Esc (1115/1242/3184), Disk Haritası ⌘A (diskmap.js:880). Menü: özel menü yok → Tauri varsayılanı (menu.rs:142-240): `MacCare`, `File`, `Edit`, `View` (yalnız tam ekran), `Window`, `Help`. Eski egui'de ⌘1-9 vardı (src/app.rs:248-262), Tauri'ye taşınmadı. | ⌘R (tara/yenile), ⌘, (Ayarlar), ⌘1-9 yok; menüler İngilizce ve uygulamaya özel öğesiz. Tara düğmeleri 8 farklı fiille adlandırılmış ("Hızlı Tarama", "Taramayı Başlat", "Kopyaları Bul", "Kütüphaneyi Tara"...). |

Durum sayımı: ✅ 0 · 🟡 7 · ❌ 2 · ⚠️ 1.

## 3. Eksiklikler (önem sırasıyla)

### Yüksek

**P10-E1 · Yüksek · Özel Temizlik benzeri alt seçim ve "ne silinecek" dökümü yok**
- Bulgu: Tarama adayı tek dosyadır ama arayüze yalnız kategori toplamı gider; `items` yalnız Downloads/LargeFiles içindir. Hızlı Temizlik ve Genel Bakış'ta önbellek/günlük/geliştirme için dosya ya da uygulama listesi yok; onay penceresi yalnız kategori başlığı sayar.
- Kanıt: quick.rs:263-278; app.js:1688-1720, 1778, 2204; index.html:1177-1240.
- Etiket: Kapsam içi (yeni kategoriler E20'de).

**P10-E2 · Yüksek · "Son Temizlik Günlüğü" en eski 15 kaydı gösteriyor**
- Bulgu: Geçmiş eklenme sırasıyla (eski → yeni) saklanır, DTO sırayı çevirmez, arayüz ilk 15'i alır. Eski egui görünümü `.iter().rev().take(20)` ile doğruydu; Tauri'ye taşınırken bozuldu.
- Kanıt: persistence.rs:310-320; quick.rs:426-436; app.js:4297; src/views/statistics.rs:302.
- Etiket: Kapsam içi.

**P10-E3 · Yüksek · İstatistikte birim yanlış: her dosya bir "işlem/oturum"**
- Bulgu: `record_batch` her `size` için `operations += 1` ve bir `HistoryEntry` ekler. Stats'ta "Oturum", Genel Bakış'ta "Görev" etiketi aynı sayıyı farklı adla gösterir; 5.000 önbellek dosyası taşıyan tek temizlik "5.000 oturum" ve tabloda 5.000 satır olur. Dosya adı/yolu kaydedilmediğinden satırlar anlamsızdır.
- Kanıt: persistence.rs:296-320; index.html:1001, 2457 ("temizlik oturumları"); app.js:1486, 4218.
- Etiket: Kapsam içi.

**P10-E4 · Yüksek · Zamanlama, otomatik çalıştırma, menü çubuğu, bildirim yok**
- Bulgu: Tray/menü/bildirim/zamanlayıcı kodu ve özelliği yok. Belgeler "bilinçli yok" derken spec planlıyor (belge çelişkisi: feature-map.md:84-86,94 ↔ design.md:15).
- Kanıt: main.rs:31-67; Cargo.toml (tauri özellikleri).
- Etiket: PLANLI (alt proje 2). AGENTS "tarama kendiliğinden başlamaz / yalnız seçilen öğe, ayrı onay" kurallarını değiştirmeyi gerektirir.

**P10-E5 · Yüksek · Genel "Sağlık Kontrolü" yok**
- Bulgu: Genel Bakış yalnız dosya taraması yapar; tarayıcı bilerek dışarıda (index.html:965), Çöp ve sistem konumları yalnız Hızlı Temizlik'te, başlangıç ayrı. İzin/yardımcı durumu, disk doluluğu ve başlangıç öğesi sayısı tek özette toplanmaz.
- Kanıt: app.js:1750-1766; index.html:896-990, 1244, 1279.
- Etiket: PLANLI (alt proje 6).

**P10-E6 · Yüksek · Hariç tutma listesi yok; olmayan bir "koruma listesi"ne atıf var**
- Bulgu: Çerez onay penceresi "koruma listeniz N etki alanı varsa uygulanamaz" der; `protectedCookieDomains` için arayüz alanı yok ve arka uç hiçbir yerde okumaz.
- Kanıt: app.js:2446-2449 (uyarı metni), 4555; grep `protected_cookie_domains` yalnız prefs.rs/persistence.rs.
- Etiket: PLANLI (alt proje 4, "hariç tutma listesi").

**P10-E7 · Yüksek · Raporlama ve dışa aktarma yok**
- Bulgu: Temizlik sonrası yalnız tek satırlık toast; başarısızlıkta yalnız "İlk sorun" (`issues[0]`). Tarama sonucu ya da geçmiş CSV/JSON/pano/yazdırma ile alınamaz.
- Kanıt: app.js:1818-1830, 2249-2256; capabilities/default.json.
- Etiket: Kapsam içi. AGENTS "yalnız Application Support altına yaz" cümlesinin kullanıcı seçimli dışa aktarma için netleştirilmesi gerekir (G9).

**P10-E8 · Yüksek · Kapsam dışı/yapılamayan özelliklerin uygulamada açıklaması yok**
- Bulgu: Kayıt Defteri temizleyici, sürücü/boş alan silici, sürücü ve yazılım güncelleyici, ağ araçları için ekranda ya da Ayarlar'da açıklama yok. README yalnız Windows'a özel güncelleyicileri tek satırla anar; Kayıt Defteri ve boş alan silme yalnız spec'te geçer. README uygulama paketine girmiyor.
- Kanıt: UI'de eşleşme yok (grep); README.md:194; design.md:29-31; tauri.conf.json `bundle.macOS.files`.
- Etiket: Özellikler KAPSAM DIŞI (bilinçli: Kayıt Defteri, sürücü güncelleyici, boş alan silme); açıklama eksikliği Kapsam içi; yazılım güncelleyici PLANLI (alt proje 5).

### Orta

**P10-E9 · Orta · Ölü ve yanıltıcı ayarlar**
- Bulgu: (a) "Büyük dosya eşiği (MB)" kaydedilir ama okuyan yok; Derin Analiz sabit 500 MiB ve 30 gün kullanır; `clutter_minimum_age_days` için arayüz alanı bile yok. (b) "Gizli dosyaları yok say" yalnız Çift Dosyalar'ı etkiler. (c) Çift Dosyalar kartı "en küçük boyut Ayarlar'dan" der ama Ayarlar'da böyle alan yok. (d) `diskWarningPercent` ve `largeAppBytes` arayüzde düzenlenemez.
- Kanıt: index.html:2598, 2606, 1755; quick.rs:20-21, 199-231; folders.rs:184-185; duplicates.rs:147; app.js:4533, 4552-4555.
- Etiket: Kapsam içi.

**P10-E10 · Orta · Yanıltıcı statik metin ve adlandırma**
- Bulgu: "Mac'iniz güvende, optimize edilmiş ve hafif tutuluyor." koşulsuzdur; "CANLI" rozeti ve Hızlı Temizlik'te "Canlı Tarama" rozeti tarama yokken görünür; Sistem İzleme "NVMe SSD sağlığı ve sıcaklık sensörlerini gerçek zamanlı takip edin" der ama yalnız kullanılan alan yüzdesi ve pil sıcaklığı okunur (pili olmayan Mac'te "Desteklenmiyor"). Hızlı Temizlik'in "Sistem Önbellekleri/Günlükleri" kartları kullanıcının `~/Library`'sidir; aynı ekrandaki "Sistem konumları" kartı gerçek sistem önbelleği/günlüğüdür: aynı sözcük iki ayrı şey.
- Kanıt: index.html:910, 922, 1112, 1181, 1283, 2233; roots.rs:63-72; app.js:4084.
- Etiket: Kapsam içi.

**P10-E11 · Orta · Hakkında / Lisans / Yardım / Destek yok**
- Bulgu: Sürüm yalnız kenar çubuğunda. macOS "Hakkında" paneli Tauri varsayılanıdır (ad + sürüm; telif/lisans boş). Yardım menüsü macOS'ta boştur. MIT/Apache-2.0 metinleri pakete konmuyor. `capabilities/default.json` açıklaması "Ayarlar'daki sürüm satırı" der; sürüm Ayarlar'da değil kenar çubuğundadır.
- Kanıt: index.html:793; app.js:4126; menu.rs:142-150, 170-178, 187; tauri.conf.json (`copyright`/`resources` yok).
- Etiket: Kapsam içi.

**P10-E12 · Orta · Güncelleme denetimi yok**
- Bulgu: Ağ çağrısı yok (CSP `connect-src 'self' ipc:`); sürüm yenileme yalnız elle. Paket ad-hoc imzalı; Gatekeeper başka Mac'te reddeder.
- Kanıt: tauri.conf.json (`csp`, `signingIdentity: "-"`); docs/feature-map.md:105-107.
- Etiket: PLANLI (alt proje 5). AGENTS "ağ API'si ekleme" kuralını değiştirmeyi gerektirir.

**P10-E13 · Orta · Dil seçimi yok; menü başlıkları İngilizce**
- Bulgu: Arayüz yalnız Türkçe, Ayarlar'da dil alanı yok. Tauri varsayılan menü başlıkları ve öğeleri sabit İngilizce dizgelerdir.
- Kanıt: index.html:2; menu.rs:156, 170, 206, 216, 231.
- Etiket: Kapsam içi. İngilizce arayüz AGENTS "Türkçe arayüz" kuralının genişletilmesini gerektirir; menüyü Türkçeleştirmek gerektirmez.

**P10-E14 · Orta · Kısayol ve menü çubuğu öğeleri yok**
- Bulgu: ⌘R, ⌘, ve ⌘1-9 yok. Eski egui'de ⌘1-9 vardı; docs/validation.md'deki "keyboard shortcuts matched" eski arayüze aittir. Varsayılan menüde "View" yalnız tam ekran, Ayarlar için ⌘, öğesi yok.
- Kanıt: src/app.rs:248-262; app.js:1115, 1242, 3184; diskmap.js:880; menu.rs:231-236.
- Etiket: Kapsam içi (menü çubuğu *modu* ayrı: alt proje 2).

**P10-E15 · Orta · Kalıntı akışı sınırlı**
- Bulgu: (a) Kalıntılar tek "Kalıntıları da temizle" anahtarıyla hep-ya-hiç; arka uç `indexes` ile alt küme destekler. (b) Kalıntı taraması paketin yerinde ve Info.plist'inin okunabilir olmasına bağlı: önceden Finder'dan silinmiş uygulamanın artıkları bulunamaz. (c) Başlangıç'ta var olmayan ikiliyi gösteren kırık plist denetimi yok.
- Kanıt: app.js:3532, 3599; apps.rs:358-379; startup.rs.
- Etiket: Kapsam içi. (b) AGENTS "tam bundle kimliği / paket yerindeyken temizleme" eşleşme kurallarını değiştirmeyi gerektirir.

**P10-E16 · Orta · Tarayıcı ekranı etiket ve toplam tutarsızlıkları**
- Bulgu: Chrome `History` dosyası arayüzde "İndirme Geçmişi", Firefox `places.sqlite` "Form & Arama Kayıtları" diye adlanır; tarayıcı bu dosyaları `Geçmiş` kategorisine koyar ve onay penceresi "Geçmiş" der. Kart toplamı ve özet satırı, kutusu olmayan "Otomatik Doldurma" dosyalarını (Chrome `Login Data`/`Web Data`, Firefox `logins.json`/`key4.db`, Safari `Form Values`) da sayar: görünen üç satırın toplamı kart toplamından küçüktür.
- Kanıt: index.html:1626, 1669; scanner/browser.rs:181-183, 214-217, 246-249; app.js:2358-2375, 2459.
- Etiket: Kapsam içi (seçenek kapsamı PLANLI, alt proje 3).

**P10-E17 · Orta · Hızlı/Derin tarama durumu iki ekranda paylaşılıyor**
- Bulgu: `LAST_SCAN` tek globaldir; Genel Bakış ve Hızlı Temizlik aynı komutları çağırır ve diğer ekranın arayüzünü sıfırlamaz. Genel Bakış'ta Derin Analiz (eski indirilenler dahil) yapıp Hızlı Temizlik'te "Taramayı Başlat"a basılırsa arka uç durumu indirilen adayları olmayan yeni taramayla değişir. Genel Bakış'ta "Eski indirilenler" seçili temizlenirse `perform_quick_clean_at` hata vermez, 0 öğe döner; arayüz satırı kaldırır ve "Hiçbir öğe taşınamadı." gösterir.
- Kanıt: quick.rs:24, 235-300, 317-360; app.js:1818-1823; `resetScanFlow` çağrıları yalnız aynı ekranda (app.js:1803, 1814, 2227, 2245).
- Etiket: Kapsam içi.

**P10-E18 · Orta · "Kazanılan Alan" anlamı yanlış**
- Bulgu: Çöp modunda alan Çöp boşaltılana dek boşalmaz; boşaltma istatistiğe yazılmaz; DTO silme biçimini taşımaz (`HistoryEntry.disposal` var, `HistoryItemDto` yok). Alt yazı "Çöp Sepeti'ne taşınan alan" kalıcı/güvenli silmede yanlıştır.
- Kanıt: system.rs:99-135; quick.rs:88-95; persistence.rs:137-146; index.html:989, 2447.
- Etiket: Kapsam içi.

**P10-E19 · Orta · "Çöp Sepeti'nden geri alınabilir" vaadi zayıf**
- Bulgu: Her dosya tek tek `.Trash/maccare-<pid>-<n>-<ad>` adıyla düz taşınır; özgün klasör bilgisi saklanmaz, uygulama içinde geri alma yok. Metinler yine de "geri alınabilir" der.
- Kanıt: cleanup.rs:198-203; app.js:966; README.md:11; index.html:2082.
- Etiket: Kapsam içi.

**P10-E20 · Orta · Temizlik kategori kapsamı dar**
- Bulgu: Yalnız önbellek/günlük/geliştirme (+ isteğe bağlı İndirilenler/büyük dosya). Mail indirmeleri, Xcode Archives, Son Kullanılanlar, pano, kullanıcı geçici klasörü, iOS yedekleri yok.
- Kanıt: roots.rs:2-20, 112-135; design.md:18-21.
- Etiket: PLANLI (alt proje 4).

**P10-E21 · Orta · Özel klasör kalıcı eklenemez**
- Bulgu: `pick_folder` yalnız Disk Haritası/Çift Dosyalar/Fotoğraflar'da ve yalnız o tarama için; Hızlı Temizlik kökleri sabittir.
- Kanıt: folders.rs:500-507; roots.rs:112-135; app.js:2824, 2997.
- Etiket: Kapsam içi.

### Düşük

**P10-E22 · Düşük · Derin Analiz, kutular boşken Hızlı Tarama ile aynı işi yapar.** `DeepScanOptions` ikisi de false ise yalnız temel tarama çalışır; arayüz uyarmaz. Kanıt: quick.rs:199-231; index.html:933-945. Kapsam içi.

**P10-E23 · Düşük · İlerleme sahte, iptal yok.** Aşama metni zamanlayıcıyla döner, en az 1,2 sn beklenir; hızlı tarama iptal bayrağı hiç kurulmaz. Kanıt: app.js:163-196; quick.rs:188. Kapsam içi.

**P10-E24 · Düşük · Hızlı Temizlik'in yaş filtresi (varsayılan 7 gün) ekranda belirtilmez.** Ayarlar'daki "Hızlı Temizlik yaşı (gün)" tek başına anlam taşımaz. Kanıt: quick.rs:178-186; index.html:2602, 1122. Kapsam içi.

**P10-E25 · Düşük · "İşlem Türü" ve "Durum" sütunları yanlış/sabit.** Tarayıcı ve sistem konumu temizlikleri "Hızlı Temizlik" diye kaydedilir; Çift Dosya/Foto/Disk Haritası "Seçilen Klasör"; "Durum" hep "Başarılı". Kanıt: browser.rs:169; helper.rs:1033; folders.rs:452; disk_map.rs:490; app.js:4306. Kapsam içi.

**P10-E26 · Düşük · Disk doluluk uyarısı yalnız çubuk rengi.** Metin/öneri yok, eşik arayüzde düzenlenemez; docs/feature-map.md:46'daki `disk_recommendations_trigger_above_threshold_only` testi eski egui görünümüne aittir. Kanıt: app.js:1496-1501; system_metrics.rs:226-235; views/system_monitor.rs:389. Kapsam içi (alt proje 6 ile birleşir).

**P10-E27 · Düşük · Fotoğraf ekranı adlandırması.** Başlık "Fotoğraf Kütüphanesi", düğme "Kütüphaneyi Tara"; gerçekte seçili klasör taranır, paketler atlanır. Kanıt: index.html:1881, 1928. PLANLI (alt proje 7).

## 4. Geliştirme önerileri

**P10-G1 · Sonuçlarda "ne silinecek" dökümü ve grup bazlı seçim**
- Fayda: Çok yüksek (Özel Temizlik'in karşılığı). Efor: L. İlgili: E1, E20.
- Ne: Kategori altında uygulama/klasör grubu (ör. `Caches/<uygulama>`) + grup kutusu; onayda grup sayısı/boyutu.
- Dosyalar: `src/tauri_commands/quick.rs` (grup DTO, `perform_quick_clean` grup parametresi), `ui/app.js` (renderOverviewResults/renderQcResults), `ui/index.html`, `tests/parity_commands.rs`, `tests/ui_contract.rs`.
- Güvenlik notu: Seçimi yalnız daraltır; "yalnız seçilen, ayrı onay" kuralı korunur, seçim aday kimliklerine bağlı kalmalı.

**P10-G2 · İstatistik düzeltmesi**
- Fayda: Çok yüksek. Efor: S (hızlı), M (tam). İlgili: E2, E3, E18, E25.
- Ne: (hızlı) listeyi yeniden-eskiye çevir, "Oturum/Görev" etiketlerini düzelt; (sonra) temizlik başına tek özet kayıt (kategori + bayt + adet + biçim), kayıt tavanı, DTO'ya `disposal`.
- Dosyalar: `ui/app.js:1486, 4218, 4297`, `src/tauri_commands/quick.rs:419-436`, `src/persistence.rs:296-320`, `tests/parity_stats.rs`, `tests/disposal_commands.rs`.
- Güvenlik notu: Yalnız boyut/kategori saklanır (dosya adı yok), gizlilik kuralı değişmez; eski TOML'larla geriye uyum gerekir.

**P10-G3 · Ölü ayarları bağla ya da kaldır**
- Fayda: Orta. Efor: S. İlgili: E9.
- Ne: Büyük dosya eşiği → Derin Analiz; "gizli dosyaları yok say" etiketini düzelt (yalnız Çift Dosyalar); Çift Dosyalar için "en küçük boyut" alanı ya da kart metni düzeltmesi.
- Dosyalar: `src/tauri_commands/quick.rs:20-21, 199-231`, `ui/index.html:1755, 2598-2606`, `ui/app.js:4533-4555`.
- Güvenlik notu: Eşik yalnız kapsamı değiştirir; `persistence.rs` doğrulama aralıkları korunmalı.

**P10-G4 · "Sağlık Kontrolü" özet kartı**
- Fayda: Yüksek. Efor: L. İlgili: E5, E26.
- Ne: Kullanıcı düğmeye basınca hızlı tarama + disk doluluğu + başlangıç öğesi sayısı + izin/yardımcı durumu; "N sorun" özeti ve ilgili ekrana bağlantı.
- Dosyalar: `ui/index.html` (Genel Bakış), `ui/app.js`, yeni salt-okunur komutlar `src/tauri_commands/system.rs`.
- Güvenlik notu: Her bacak yalnız kullanıcı tıklamasıyla; açılış/gezinme tarama başlatmaz kuralı aynen korunur.

**P10-G5 · Metin/ad temizliği**
- Fayda: Orta. Efor: S. İlgili: E10, E22, E24, E27.
- Ne: Koşulsuz "güvende/optimize" cümlesini, "CANLI"/"Canlı Tarama" rozetlerini ve "NVMe SSD sağlığı" cümlesini kaldır; "Sistem Önbellekleri/Günlükleri" → "Kullanıcı önbellekleri/günlükleri"; Derin Analiz ve yaş filtresi açıklaması ekle; "Fotoğraf Kütüphanesi" → klasör odaklı ad.
- Dosyalar: `ui/index.html:910, 922, 933-945, 1112, 1181, 1881, 2233`, `ui/app.js:1880-1882` (`QC_CARDS` başlıkları), `tests/ui_contract.rs`.
- Güvenlik notu: Yok.

**P10-G6 · "Hakkında ve Yardım" + "Windows'tan geliyorum" sayfası**
- Fayda: Çok yüksek (E8'in ortak yanıtı). Efor: M. İlgili: E8, E11.
- Ne: Sürüm, lisans (MIT OR Apache-2.0) + bağımlılık lisansları, "ağa bağlanmaz" ilkesi; eşleme tablosu: Kayıt Defteri → yok, yerine Uygulamalar/Kalıntılar; Sürücü Silici → FileVault; Yazılım Güncelleyici → App Store/Sistem Ayarları; ağ araçları → Ağ Yardımcı Programı. `bundle.copyright` ve LICENSE dosyalarını pakete koy.
- Dosyalar: `ui/index.html`, `ui/app.js`, `tauri.conf.json`, `tests/ui_contract.rs`; Tailwind yeniden derleme (`ui/tw.config.js`).
- Güvenlik notu: Ağ yok, yeni IPC gerekmez.

**P10-G7 · Türkçe özel menü + kısayollar**
- Fayda: Yüksek. Efor: M. İlgili: E13 (menü), E14.
- Ne: `Menu` API ile Dosya/Düzen/Görünüm/Pencere/Yardım; ⌘, Ayarlar, ⌘R "bu ekranı tara", ⌘1-9 ekran; Düzen'de önceden tanımlı kes/kopyala/yapıştır korunmalı (giriş kutuları için).
- Dosyalar: `src/main.rs` (`.menu()`, `on_menu_event`, `emit`), `ui/app.js` (dinleyici), `capabilities/default.json` (event izni), `tests/window_capability.rs`.
- Güvenlik notu: ⌘R yalnız aktif ekranın "tara" düğmesine tıklar (kullanıcı eylemi); ⌘1-9 yalnız `switchView`; gezinme tarama başlatmaz.

**P10-G8 · Zamanlama / menü çubuğu / bildirim**
- Fayda: Yüksek. Efor: L. İlgili: E4.
- Ne: Aşama 1: yalnız hatırlatıcı bildirimi (tarama/temizlik yok). Aşama 2: zamanlanmış tarama + bildirim; temizlik hâlâ elle onaylı.
- Dosyalar: `src/main.rs`, yeni `src/automation.rs`, `macos/` (LaunchAgent/SMAppService.mainApp), `ui/app.js`, `Cargo.toml` (`tray-icon`).
- Güvenlik notu: AGENTS kuralını değiştirmeyi gerektirir ("Never start a scan when the app opens...", "Clean only items the user selected after a separate confirmation"); spec alt proje 2'de tanımlanmalı.

**P10-G9 · Dışa aktarma + temizlik raporu**
- Fayda: Yüksek. Efor: M. İlgili: E7.
- Ne: Tarama sonucu ve geçmişi CSV/JSON/panoya; temizlik sonrası "taşınan/atlanan/hata" dökümü.
- Dosyalar: `src/tauri_commands/system.rs` (rfd `save_file`), `ui/app.js`, `ui/index.html`, `tests/`.
- Güvenlik notu: Yol listesi içeren dışa aktarma ayrı onayla; varsayılan yalnız boyut/kategori özeti. AGENTS "yalnız Application Support altına yaz" cümlesi kullanıcı seçimli dosya için netleştirilmeli.

**P10-G10 · Kalıntılar: öğe bazlı seçim + yetim kalıntı taraması**
- Fayda: Orta. Efor: S (a), L (b). İlgili: E15.
- Ne: (a) Kalıntı satırlarına kutu (arka uç `indexes` zaten destekler). (b) Silinmiş uygulamaların "yetim kalıntıları".
- Dosyalar: (a) `ui/app.js:3496-3600`, `ui/index.html:2655`; (b) `src/scanner/leftovers.rs`, `src/tauri_commands/apps.rs`.
- Güvenlik notu: (a) kural değişmez; (b) AGENTS kuralını değiştirmeyi gerektirir (tam bundle kimliği + paket yerindeyken temizleme kuralı).

**P10-G11 · Tarayıcı ekranı düzeltmesi**
- Fayda: Orta. Efor: S. İlgili: E16.
- Ne: Etiketleri tarayıcı kategorisiyle hizala ("Geçmiş"); "Otomatik Doldurma/parolalar" satırını görünür ve varsayılan seçilmez yap ya da toplamdan çıkar.
- Dosyalar: `ui/index.html:1573-1669`, `ui/app.js:2358-2375`, `src/scanner/browser.rs`.
- Güvenlik notu: Parolalar varsayılan seçilmez, "Tümünü seç"e girmez (çerezle aynı kural).

**P10-G12 · Tarama kimliği**
- Fayda: Orta. Efor: M. İlgili: E17.
- Ne: `start_quick_scan/start_deep_scan` kimlik döndürsün, `perform_quick_clean` kimlik alsın; eşleşmezse arayüz sıfırlansın.
- Dosyalar: `src/tauri_commands/quick.rs`, `ui/app.js:1750-1830, 2160-2260`, `tests/parity_commands.rs`.
- Güvenlik notu: Yalnız doğrulamayı sıkılaştırır.

**P10-G13 · "Geri alınabilir" metni + oturum içi geri alma**
- Fayda: Orta. Efor: S (metin), M (geri alma). İlgili: E19, E18.
- Ne: Metni dürüstleştir ("maccare-… adıyla Çöp'te; Finder 'Geri Koy' çalışmayabilir") ve oturum içi "son temizliği geri al" (bellekte, diske yazmadan).
- Dosyalar: `ui/app.js:966`, `ui/index.html:2082`, `README.md:11`, `src/cleanup.rs`.
- Güvenlik notu: Kalıcı geri alma günlüğü AGENTS "yalnız tercih ve istatistik sakla" kuralını değiştirmeyi gerektirir; bellekte tutmak gerektirmez.

**P10-G14 · Hariç tutma listesi + kalıcı özel klasör listesi**
- Fayda: Yüksek. Efor: M. İlgili: E6, E21.
- Ne: Ayarlar'da hariç tutma ve özel klasör listesi; çerez koruma alanı dahil.
- Dosyalar: `src/persistence.rs` (Preferences), `src/tauri_commands/prefs.rs`, `src/scanner/mod.rs` (hariç tutma), `ui/index.html`, `ui/app.js`.
- Güvenlik notu: Yalnız kapsamı daraltır; yeni özel kökler capability-relative, sembolik bağ/mount reddi korunur.

**P10-G15 · Gerçek ilerleme + iptal**
- Fayda: Orta. Efor: M. İlgili: E23.
- Ne: Disk Haritası'ndaki `ipc::Channel` + iptal bayrağı desenini hızlı taramaya uygula; sahte aşama metnini kaldır.
- Dosyalar: `src/tauri_commands/quick.rs:186-231`, `ui/app.js:163-196`.
- Güvenlik notu: Yok.

**P10-G16 · Dil (tr/en)**
- Fayda: Düşük. Efor: L. İlgili: E13.
- Ne: i18n altyapısı + Ayarlar'da dil seçimi.
- Dosyalar: `ui/index.html`, `ui/app.js`, `src/persistence.rs`.
- Güvenlik notu: AGENTS "Türkçe arayüz" kuralının genişletilmesini gerektirir.

**P10-G17 · Güncelleme denetimi**
- Fayda: Orta. Efor: S (bağlantı), L (denetim). İlgili: E12.
- Ne: Ağsız seçenek: Hakkında'da "sürüm notları" bağlantısını kullanıcı tıklayınca sistem tarayıcısında aç. Asıl denetim spec alt proje 5.
- Dosyalar: `src/tauri_commands/system.rs` (beyaz listeli URL, `open_system_settings` deseni), `ui/app.js`.
- Güvenlik notu: Uygulama içi denetim AGENTS "ağ API'si yok" kuralını değiştirmeyi gerektirir; bağlantı açmanın bu kurala girip girmediği netleştirilmeli.

## 5. Kod/çalışma zamanı riskleri

- **İstatistik deposu sınırsız büyür ve her temizlikte baştan yazılır.** Her dosya bir `HistoryEntry` (TOML'da ≈110 bayt). Kayıtta tüm dosya okunup ayrıştırılır, yeniden yazılır (persistence.rs:283-320). `get_statistics` bütün geçmişi IPC ile taşır (quick.rs:419-436) ve her temizlikten sonra çağrılır (app.js:1832, 2258, 2507). Büyüme ölçeği koddan çıkarımdır; ölçülmedi.
- **Yanıltıcı başarı:** "Kazanılan Alan" Çöp modunda gerçekte kazanılmamış alanı sayar (E18); "Oturum" dosya sayısıdır (E3); tablo yanlış kayıtları gösterir (E2).
- **Hızlı Temizlik `com.apple.*` önbellek dosyalarını ve çalışan uygulamaların önbelleklerini tek tek taşır.** `excluded_dirs` yalnız üç tarayıcı yolunu dışlar (roots.rs:50-55); açık uygulama denetimi ya da tarayıcı ekranındaki "KİLİTLİ" gibi bir ipucu yok. Uygulama davranışına etkisi doğrulanmadı.
- **Çöp'e taşınan öğeler düz adla ve binlerce parçayla düşer** (cleanup.rs:198-203); "geri alınabilir" vaadini karşılayacak uygulama içi yol yok (E19).
- **Paylaşılan `LAST_SCAN`:** diğer ekranın taramasıyla değişen durum, görünen listeyle temizlenenin farklı olmasına ve 0 öğeli bir sonuç mesajına yol açabilir (E17).
- **Düşük:** `get_system_metrics` açılışta başlayıp 2,5 sn'de bir çağrılır, pencere arka plandayken de (app.js:1600), ve `async fn` içinde `thread::sleep(200 ms)` kullanır (quick.rs:139). Tarama değildir (AGENTS kuralı dosya taramasını kapsar) ama sürekli arka plan çalışmasıdır.
- Veri kaybı ya da güvenlik açığı bulgusu yok; incelenen silme akışları AGENTS güvenlik kurallarına uyuyor.

## 6. Doğrulanmadı / ölçülemedi

- Gerçek pencere açılmadı: Tauri varsayılan menüsünün (File/Edit/View/Window/Help, "About MacCare") Türkçe macOS'ta görünümü (kaynaktan okundu, görülmedi); macOS "Help" menüsünün boş arama alanıyla görünümü.
- Firefox `places.sqlite` dosyasının yer imlerini de içerip içermediği (harici bilgi; gerçek profille doğrulamak salt okunur kuralına ve kullanıcı dosyalarına dokunmama kuralına aykırı). İçeriyorsa Firefox "Geçmiş" temizliği yer imlerini de Çöp'e taşır ve P10-E16 Kritik'e yükselir.
- Chrome `History` dosyasının kapsamı (indirme dışında gezinti ve arama geçmişini de içerdiği) harici bilgiye dayanır; yalnız iç tutarsızlık (etiket ↔ kategori adı) kodla kanıtlıdır.
- Finder "Geri Koy" (Put Back) davranışının `maccare-…` adlı Çöp öğeleri için çalışıp çalışmadığı.
- İstatistik tablosunun gerçek veride "en eski 15" gösterdiği kod okumasıyla kanıtlı, çalıştırılarak görülmedi; on binlerce kayıtta performans ölçülmedi.
- Hızlı Temizlik'in `com.apple.*` önbellek dosyalarını taşımasının macOS/uygulama davranışına etkisi.
- CCleaner Pro Windows'un tam özellik seti (Sağlık Kontrolü kapsamı vb.) Cem'in tarifine dayanır; elde CCleaner kaynağı yok.
- Önerilen yeni öğelerin (G4, G6) koyu temada ve compact genişlikte sığması: gerçek pencerede görsel doğrulama gerekir.

## 7. En önemli 3 şey

1. "Ne silineceğini görmeden, alt kategori seçmeden 'Seçilenleri Temizle'ye basmak bana CCleaner'ın Özel Temizlik'ini aratıyor; en azından uygulama/klasör bazında döküm ve seçim istiyorum." → P10-E1, P10-G1.
2. "Temizlik geçmişim yanlış: 'oturum' dediği şey dosya sayısı, tablo en eski kayıtları gösteriyor ve hiçbir şeyi dışa aktaramıyorum." → P10-E2, P10-E3, P10-E7, P10-G2, P10-G9.
3. "Kayıt Defteri, Sürücü Silici, Güncelleyici, zamanlama ve hariç tutma yokluğunu uygulamanın içinde 'neden yok, yerine şunu kullan' diye anlatan bir sayfa ve ⌘, ⌘R gibi Mac alışkanlıkları olmadan buraya yerleşemem." → P10-E4, P10-E6, P10-E8, P10-E14, P10-G6, P10-G7, P10-G8, P10-G14.
