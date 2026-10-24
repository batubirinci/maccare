# Mert — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Mert: 21 yaşında bilgisayar mühendisliği öğrencisi, 256 GB MacBook Pro, disk %95 dolu, İndirilenler çöplük, çok sayıda film/oyun dosyası.
Hedefi: "disk neden dolu?" sorusunu yanıtlamak, yer açmak ve açılan yerin gerçekten açıldığını görmek.
Yöntem: yalnız salt okunur kod okuma; `cargo`/`npm`/`tauri` çalıştırılmadı, uygulama açılmadı, tarama başlatılmadı.
İzlenen zincirler:
- Arayüz: `ui/index.html` (Genel Bakış 896–1090, Hızlı Temizlik 1100–1293, Disk Haritası 1298–1430, İstatistik 2390–2470, Ayarlar 2575–2644), `ui/diskmap.js`, `ui/diskmap-logic.js`, `ui/permission-logic.js`, `ui/app.js` (Genel Bakış 1654–1860, Çöp kartı 1957–2044, izin penceresi 1009–1125, metrikler 1541–1588).
- Arka uç: `src/tauri_commands/{disk_map,quick,system,folders,prefs}.rs`, `src/scanner/{disk_map,mod,roots,selected,trash_probe}.rs`, `src/persistence.rs`, `src/system_metrics.rs`.
- Ek kaynaklar: `docs/feature-map.md`, `tests/deep_scan.rs`, `tests/ui_contract.rs`, disk boş alanı için `sysinfo-0.39.6` kaynağı (salt okunur).
Gerçek pencere açılmadığı için görsel ve çalışma zamanı iddiaları §6'dadır.

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | "Disk neden dolu?" — en büyük klasör/dosyaları görsel bulmak (Disk Haritası) | ✅ Tam | `#dmScanBtn` (index.html:1336) → `startScan` (diskmap.js:586-644) → `start_disk_map_scan` (disk_map.rs:501-533) → `scan_tree` (scanner/disk_map.rs:260) → `renderTreemap` (diskmap.js:159) + boyuta göre sıralı liste (scanner/disk_map.rs:72-79); "Büyük Dosyalar" ilk 50 (disk_map.rs:32); tarama yalnız düğmeyle, iptal edilebilir (diskmap.js:754-755) | Harita yalnız seçilen kökü (varsayılan ev) gösterir; disk %95 ile haritanın toplamı arasındaki fark (sistem verisi, Çöp, kilitli/okunamayan alan) açıklanmaz (E8). Tek tık seçer, gezinmek için çift tık gerekir (diskmap.js:510-531). |
| 2 | Klasöre inip en büyük dosyayı bulmak, yol çubuğuyla dönmek | 🟡 Kısmi | `drill` (diskmap.js:571-575) → `get_disk_map_children` (disk_map.rs:544-552, 375-394); breadcrumb (diskmap.js:264-279, 773-777), Backspace/sağ tık (883-885, 842-845). "Büyük Dosyalar" ve "Türler" sekmeleri tarama kökünden gelir (`state.topFiles`/`state.kinds`, diskmap.js:338-358, 624-625); `loadNode` bunları yenilemez (556-569) | İçine inilen klasörde "Büyük Dosyalar" yine tüm ev klasörünün ilk 50'sini gösterir; satır adı tam yol + `truncate`, `title` yok (diskmap.js:300, 342) → dosya adı (yolun sonu) kırpılır (E6). |
| 3 | 30 günden eski İndirilenler'i listeleyip SEÇEREK temizlemek (Derin Analiz) | ⚠️ Riskli/Hatalı | Düğme Genel Bakış'ta (index.html:933-942) → `runOverviewScan(true)` (app.js:1749-1769) → `start_deep_scan` (quick.rs:199-232): `DOWNLOADS_MIN_AGE`=30 gün, mtime ölçütü (scanner/mod.rs:280-285). Liste salt okunur `<li>` (app.js:1684-1686); onay kutusu KATEGORİ başına (app.js:1711); `perform_quick_clean(categories, mode)` kategoriyi bütün olarak taşır (quick.rs:352-361); onay: "Seçili N grup temizlenecek" (app.js:1776-1784) | Tek tek seçim yok: ya tüm "Eski indirilenler" ya hiçbiri. Onay penceresi dosya sayısı/boyutu göstermez (E1). Noktalı adlı klasörler (`film.2021.1080p`) sessizce atlanır (E4). |
| 4 | Desktop/Documents/Movies'te 500 MB üstü dosyalar; eşiği değiştirebilmek | ⚠️ Riskli/Hatalı | `LARGE_FILE_BYTES`=500 MiB sabit (quick.rs:21, 213-224); kökler yalnız Desktop/Documents/Movies (roots.rs:84-86). Ayarlar → "Büyük dosya eşiği (MB)" (index.html:2604-2607) `clutter_minimum_bytes`'a yazılır (app.js:4533-4550) ama Tauri arka ucunda okuyan yok (yalnız DTO eşlemesi: prefs.rs:17,36,62) | Eşik kutusu var ama etkisiz (ölü kontrol); kayıtlı varsayılanı 100 MiB (persistence.rs:46), tarama 500 MiB (E2). İndirilenler/Pictures/Library/harici disk büyük-dosya taramasına girmez (E4). |
| 5 | Çöp'ün boyutunu ölçmek ve boşaltmak (Tam Disk Erişimi akışı dahil) | 🟡 Kısmi | `#trashCard` (index.html:1244-1276) `data-scan-results` İÇİNDE (1159); `trashMeasureBtn` → `invokeWithPermission('get_trash_size')` (app.js:1964-1985) → `trash_bytes` (trash_probe.rs:90-98); FDA yoksa `permissionKindOf` (permission-logic.js:23-31) → `#permissionModal` → `check_full_disk_access` yoklaması (system.rs:234-248) → işlem sürer. Boşalt: `empty_trash` (app.js:2011-2044; system.rs:99-131) | Kart yalnız Hızlı Temizlik taraması bitince görünür; tüm kategoriler temizlenince sonuç bölgesi kapanır (app.js:2244-2245) ve kart yeniden kaybolur (E5). İzin akışı ve "Vazgeç" doğru; boşalt onayı boyut/adet göstermez (E17). |
| 6 | Harici SSD'deki büyük dosyaları analiz etmek, silmeyi denemek | 🟡 Kısmi | `#dmSelectFolderBtn` → `pick_folder` (folders.rs:498-507) → `start_disk_map_scan(folder)` mutlak yol (disk_map.rs:233-240); `writable = root.device == home_device` (disk_map.rs:358) → karolar `aria-disabled`, kutular devre dışı, tıklayınca `READONLY_MESSAGE` (diskmap.js:26, 476-477, 487-490), alt çubuk "yalnız analiz" (diskmap.js:368-373); satırda "Finder'da göster" açık (diskmap.js:294) | Analiz çalışır; silme kapalıdır ama nedeni ("başka disk") ve çaresi (Finder) söylenmez; tarama öncesi ekranda da yazmaz ("başka diske geçmez" yalnız tarama sınırıdır, index.html:1360) (E9). Silme: KAPSAM DIŞI (bilinçli). |
| 7 | 100+ öğeyi toplu seçip taşımak (⌘A, ek uyarı) | 🟡 Kısmi | ⌘A → `selectAllVisible` (diskmap.js:876-889, 533-537) → `selectAll` (diskmap-logic.js:180-185); ≥100'de uyarı (diskmap.js:25, 654); onay `showConfirmModal` + biçim menüsü → `trash_disk_map_items` (disk_map.rs:407-499) | ⌘A yalnız yüklü çocukları seçer (düğüm başına 60, disk_map.rs:30); fazlası için "Tüm öğeleri göster" gerekir (diskmap.js:334-336, 808-811); klasör başına 200'den fazla dosya "özet satırı"na katlanır ve seçilemez (scanner/disk_map.rs:25, 82-112). Onay penceresi yalnız ilk 20 satırı listeler (diskmap.js:655-656) (E14). |
| 8 | Silmeden önce dosyayı Finder'da göstermek / Hızlı Bakış ile açmak | 🟡 Kısmi | Finder: satır düğmesi + üst "Finder" (diskmap.js:294, 696-706; index.html:1391) → `open_in_finder` → `open -R` (system.rs:133-152). Hızlı Bakış: `qlmanage`/önizleme kodu yok (`grep` boş); `tauri.conf.json` yalnız `asset:` küçük resim kapsamı | Disk Haritası listesinde Finder ✅; harita karosunda ve Derin Analiz listesinde (app.js:1684) yok; Hızlı Bakış ❌ (E7). |
| 9 | Sonuç listelerini boyuta/tarihe/ada göre sıralamak, filtrelemek, aramak | ❌ Yok | Disk Haritası: sekmeler yalnız Klasörler/Büyük Dosyalar/Türler (index.html:1406-1410); arama/sıralama alanı yok; DTO'daki `modified_unix_seconds` (disk_map.rs:52) arayüzde kullanılmaz. Derin Analiz listesi: yol + boyut (quick.rs:70-74; app.js:1685). Sıralama/arama yalnız Çift Dosyalar (app.js:2579-2588), Uygulamalar (app.js:3660-3680), Başlangıç'ta (index.html:2196) | Mert'in yer açtığı iki ekranda (Disk Haritası, Derin Analiz) sıra hep "büyükten küçüğe"; tarih, ad, tür filtresi ve arama yok; "Türler" satırları tıklanamaz (diskmap.js:348-357) (E6). |
| 10 | Temizlikten sonra disk doluluğunun gerçekten düştüğünü doğrulamak | ⚠️ Riskli/Hatalı | Genel Bakış göstergesi 2,5 sn'de bir `get_system_metrics` (app.js:1542-1588; quick.rs:135-174, yalnız `/` birimi). Disk Haritası sonucu: "N öğe Çöp Sepeti'ne taşındı · X GB serbest" (diskmap.js:683); "Kazanılan Alan" = Çöp'e taşınan (index.html:989, 2447) | Çöp modunda "serbest" denir ama yer Çöp boşaltılana dek açılmaz; Çöp/anlık görüntü gecikmesini anlatan metin yok (`grep` boş); sayılar 1024 tabanlı, macOS 1000 tabanlı gösterir; Disk Haritası halkası yalnız açılışta okunur (diskmap.js:907) (E3, E10). |

Durum sayımı: ✅ 1 · 🟡 5 · ❌ 1 · ⚠️ 3.

## 3. Eksiklikler (önem sırasıyla)

### P02-E1 · Yüksek · Derin Analiz'de kişisel dosyalar tek tek seçilemez; onay penceresi ne taşınacağını söylemez
- Bulgu: "Dosyaları gör (N)" listesi yalnız okunur; onay kutusu, Finder düğmesi ve tarih yoktur. Seçim kategori düzeyindedir ve arka uç kategoriyi bütün olarak tüketir. Onay metni dosya sayısı/boyutu içermez. "Tümünü seç" ipucundaki "yalnız tek tek seçilir" ifadesi kategoriyi kastediyor, dosyayı değil.
- Kanıt: `overviewItemListHtml` app.js:1684-1686; kategori kutusu app.js:1711; `perform_quick_clean` quick.rs:352-361; onay app.js:1776-1784 (`Seçili ${n} grup temizlenecek.` + kategori başlıkları + "Seçimin kişisel dosyalar içeriyor."); ipucu index.html:974.
- Etiket: Kapsam içi.

### P02-E2 · Yüksek · "Büyük dosya eşiği (MB)" ayarı ölü kontrol
- Bulgu: Ayarlar'da kaydedilen eşik `clutterMinimumBytes`'a gider ama hiçbir tarama onu okumaz. Derin Analiz sabit 500 MiB ve 30 gün kullanır. Yeni kurulumda kutu 100 gösterir, etiket "500 MB üstü" der. Yaş eşiği için ayar alanı hiç yok (`prefClutterAgeDays` HTML'de yok, yalnız app.js:4422'de aranır).
- Kanıt: kayıt app.js:4533-4550, prefs.rs:36,62; tüketici yok (quick.rs yalnız `quick_clean_age_days` okur, satır 180; folders.rs yalnız `duplicate_minimum_bytes`, satır 184); sabitler quick.rs:20-21; varsayılan persistence.rs:46; kutu doldurma app.js:4460-4461; etiketler index.html:941, app.js:1663.
- Etiket: Kapsam içi.

### P02-E3 · Yüksek · Çöp modunda "X GB serbest" yanıltır; Disk Haritası'ndan Çöp'ü boşaltma yolu/uyarısı yok
- Bulgu: `trashSelected` sonucu "…Çöp Sepeti'ne taşındı · X GB serbest" der; varsayılan mod Çöp'tür ve taşıma yer açmaz. Onay penceresinin kuyruğu yalnız "geri alınabilir" der; "yer Çöp boşaltılınca açılır" yazmaz. Ekranda Çöp'ü ölç/boşalt kısayolu yok.
- Bulgu (sayı tutarsızlığı): `freedBytes` mantıksal bayttır, onaydaki toplam ayrılmış bayttır; seyrek/sıkıştırılmış dosyada (VM, Docker imajı) iki sayı farklı olur.
- Kanıt: diskmap.js:683; MODE_TAIL app.js:966; alt çubuk index.html:1423; `freed_bytes` `n.logical` disk_map.rs:480; onay toplamı `allocated || logical` diskmap-logic.js:144.
- Etiket: Kapsam içi.

### P02-E4 · Yüksek · Derin Analiz'de noktalı HER klasör "paket" sayılıp sessizce atlanır; kapsam dar
- Bulgu: Kişisel köklerde uzantısı olan her dizin paket sayılır ve içine girilmez; `film.2021.1080p`, `oyun v1.5` gibi adlar (film/oyun klasörleri) listeye hiç girmez, atlanan sayısı raporlanmaz. Bilinen paket uzantı kümesi zaten var ve Disk Haritası onu kullanır.
- Bulgu (kapsam): büyük dosya kökleri yalnız Desktop/Documents/Movies; İndirilenler'de boyut ölçütü yok; Pictures, Music, `~/Library`, harici disk yok. Yaş ölçütü mtime'dır; Finder kopyası eski tarihi korur.
- Kanıt: scanner/mod.rs:247-254 ve `continue` 268; `is_package` scanner/selected.rs:316-327; roots.rs:84-86; mtime scanner/mod.rs:273-285; testler yalnız `.imovielibrary`/`.git` dener (tests/deep_scan.rs); feature-map.md:38 "paket dizinlerini atlar" der.
- Etiket: Kapsam içi.

### P02-E5 · Orta · Çöp Sepeti kartı yalnız Hızlı Temizlik tarama sonuçlarının içinde
- Bulgu: `#trashCard` ve Sistem konumları `data-scan-results` içindedir. Ölçmek/boşaltmak için önce "Taramayı Başlat" gerekir. Tüm kategoriler temizlenince `resetScanFlow` sonuç bölgesini kapatır; Çöp kartı temizlikten hemen sonra kaybolur.
- Kanıt: index.html:1159, 1244, 1279; sözleşme tests/ui_contract.rs:1112; app.js:2244-2245.
- Etiket: Kapsam içi.

### P02-E6 · Orta · Disk Haritası listelerinde sıralama, arama, tarih, tür filtresi yok; "Büyük Dosyalar" sabit kapsamlı
- Bulgu: Liste hep boyuta göre; `modified_unix_seconds` DTO'da var ama gösterilmez. "Türler" satırı tıklanamaz: "Video 120 GB" görünür ama o videolar listelenemez. "Büyük Dosyalar" kökten ilk 50'dir, içine inilen klasöre göre değişmez, 50'nin ötesi için "daha göster" yoktur. Satır adı tam yol + `truncate` + `title` yok: dosya adı kırpılır. Klasör başına 200'den fazla dosya katlanır, katlananlar listelenemez.
- Kanıt: index.html:1406-1410; disk_map.rs:32, 52; diskmap.js:300, 338-358, 342, 348-357; scanner/disk_map.rs:82-112.
- Etiket: Kapsam içi.

### P02-E7 · Orta · Hızlı Bakış yok; "Finder'da göster" her listede yok
- Bulgu: `qlmanage`/önizleme komutu yok. Finder düğmesi Disk Haritası listesinde ve Çift Dosyalar'da var; Derin Analiz listesinde ve harita karosunda yok. Disk Haritası dosyaları için küçük resim yok (küçük resim kapsamı yalnız Çift Dosyalar'da).
- Kanıt: diskmap.js:294; app.js:1684, 2531, 2648; tauri.conf.json `assetProtocol.scope`.
- Etiket: Kapsam içi.

### P02-E8 · Orta · "Disk neden dolu?" muhasebesi yok; okunamayan alan için yönlendirme ve Türkçe hata yok
- Bulgu: Sonuç başlığı yalnız haritalanan toplamı verir. Disk kullanımıyla karşılaştırma ve Çöp, kilitli `~/Library`, sistem verisi için "haritada yok" notu yok.
- Bulgu: Okunamayan öğeler tek satır notla geçer; metin ham işletim sistemi hatasıdır ("Operation not permitted (os error 1)") ve K9 izin penceresine bağlı değildir.
- Bulgu: Kök açılabilir ama listelenemezse tarama hata değil boş harita + tek not döndürür ("Bu klasörde yer kaplayan öğe yok").
- Kanıt: `dmTotalLabel` diskmap.js:275-278; `dmIssuesNote` diskmap.js:421-428; hata biçimi scanner/disk_map.rs:315, 324; `requestPermission` app.js:1044; erken dönüş scanner/disk_map.rs:287-296; boş metin index.html:1401; korunan kökler scanner/disk_map.rs:585-625.
- Etiket: Kapsam içi.

### P02-E9 · Orta · Harici disk "yalnız analiz" davranışının nedeni ve çaresi anlatılmıyor
- Bulgu: Mesaj "Bu disk yalnız analiz için açık: taşıma ve silme kapalı." Neden (başka cihaz), çare (Finder'da göster) ve tarama öncesi uyarı yok; büyük SSD taraması bittikten sonra öğrenilir. Alt çubuktaki "SİLME BİÇİMİ: Onay penceresinde seçilir" metni salt-okunur kökte de durur.
- Kanıt: diskmap.js:26, 476-477; index.html:1360, 1423.
- Etiket: Kapsam içi (anlatım) / KAPSAM DIŞI (bilinçli) (harici diskte silme; AGENTS "analysis-only").

### P02-E10 · Orta · Disk doluluk sayıları macOS'la örtüşmez ve tanımlanmaz
- Bulgu: `formatBytes` 1024 tabanlı ama "KB/MB/GB" yazar; `get_system_metrics` `1024³` böler: 256 GB makinede toplam macOS'un "245 GB"si yerine yaklaşık 228 GB görünür.
- Bulgu: "Serbest" değeri sysinfo'da `AvailableCapacityForImportantUsage`'dır (silinebilir/purgeable alan dahil); metinde tanımlanmaz. Etiket "Macintosh HD" sabittir.
- Bulgu: Disk Haritası halkası yalnız `init`'te okunur; "Yeniden Tara" ile boş duruma dönünce bayat kalır.
- Kanıt: app.js:233-240; quick.rs:148-165; sysinfo-0.39.6/src/unix/apple/disk.rs:379-392; index.html:1077, 1348; diskmap.js:708-721, 907.
- Etiket: Kapsam içi.

### P02-E11 · Orta · İstatistik "Kazanılan Alan" gerçek kazanç değildir; biçim bilgisi arayüze taşınmaz
- Bulgu: KPI "Kazanılan Alan — Çöp Sepeti'ne taşınan alan" der; sayı her biçimin mantıksal baytını toplar. `HistoryEntry.disposal` saklanır ama DTO'ya taşınmaz. Çöp boşaltma kaydedilmez. Disk Haritası işlemleri geçmişte "Seçilen Klasör · Diğer" görünür.
- Kanıt: index.html:989, 2447; persistence.rs:143-145, 310-312; quick.rs:86-93, 426-435; system.rs:94-98; disk_map.rs:488-495; persistence.rs:98.
- Etiket: Kapsam içi.

### P02-E12 · Orta · "Derin Analiz" kutular işaretlenmeden hızlı taramayla aynıdır
- Bulgu: İki seçenek de kapalıysa yalnız hızlı kökler taranır; uyarı, otomatik işaretleme ya da düğme kilidi yok.
- Kanıt: app.js:1751-1756; quick.rs:205-206; index.html:940-941.
- Etiket: Kapsam içi.

### P02-E13 · Orta · Tarama durumu ekranlar arası paylaşılır: Hızlı Temizlik taraması Genel Bakış'ın derin sonucunu geçersiz kılar
- Bulgu: Tek `LAST_SCAN` vardır; hızlı ve derin tarama üzerine yazar. Genel Bakış listesi ekranda kalır; "Seçilenleri Temizle" `Downloads`'u gönderirse satır silinir, aday bulunamadığı için `moved=0, failed=0` döner ve "Hiçbir öğe taşınamadı." yazılır; hiçbir şey denenmemiştir.
- Kanıt: quick.rs:24, 190, 225, 283-288; app.js:1812, 1819-1823.
- Etiket: Kapsam içi.

### P02-E14 · Orta · Toplu seçim sınırları ve onay penceresinin gözden geçirme kapasitesi
- Bulgu: ⌘A yalnız yüklü çocukları seçer (düğüm başına 60); gerisi "Tüm öğeleri göster"den sonra gelir (ipucu metni var). Katlanan dosyalar seçilemez. ≥100'de "Listeyi gözden geçirdiğinizden emin olun" çıkar ama pencere ilk 20 yolu gösterir; sistem konumları onayı ise tüm satırları kaydırmalı listeler.
- Kanıt: disk_map.rs:30; diskmap.js:27, 394-401, 433-444, 533-537, 654-656; app.js:2122-2124.
- Etiket: Kapsam içi.

### P02-E15 · Orta · Paketler (`.photoslibrary`, `.app`, VM paketleri) seçilebilir; özel uyarı yok
- Bulgu: `isSelectable` yalnız korunan/katlanmış/salt-okunuru eler; korunan ağaç listesi altı girdidir. "Tümünü seç" Pictures'ta `Photos Library.photoslibrary`'yi de seçer; tek uyarı "Klasörler tüm içerikleriyle birlikte temizlenir". Kalıcı biçimde geri dönüş yoktur.
- Kanıt: diskmap-logic.js:124-126; scanner/disk_map.rs:585-592; diskmap.js:653.
- Etiket: Kapsam içi.

### P02-E16 · Orta · Kullanılmayan uygulama/oyun önerisi yok
- Bulgu: Uygulamalar ekranı boyut sıralaması ve arama sunar ama son kullanım bilgisi yoktur; feature-map "kullanılmayan uygulamalar"ı kapsam dışı yazar.
- Kanıt: app.js:3660-3680; docs/feature-map.md (kapsam dışı listesi).
- Etiket: PLANLI (alt proje 6).

### P02-E17 · Düşük · Çöp ölçümü/boşaltma küçük tutarsızlıklar
- Bulgu: `get_trash_size` `.Trash` yoksa ".Trash yok" hatası verir, `empty_trash` aynı durumda başarıyla "0 öğe" der. `sum_dir` tek okunamayan alt klasörde `?` ile bütün ölçümü düşürür. Boşalt onayı boyut/adet içermez.
- Kanıt: trash_probe.rs:92-95, 100-116; system.rs:104-107; app.js:2013-2019.
- Etiket: Kapsam içi.

### P02-E18 · Düşük · Metin ve ayar kusurları
- Bulgu: "500 MB üstü belge ve videolar" her türden ≥500 MiB dosyayı (dmg, zip, iso, imaj) kapsar; 500 MiB = 524 MB. `disk_warning_percent` Ayarlar'da yok; yalnız gösterge rengini belirler.
- Kanıt: app.js:1455, 1493-1500, 1663; persistence.rs:54.
- Etiket: Kapsam içi (disk dolunca bildirim: PLANLI (alt proje 2)).

## 4. Geliştirme önerileri

### P02-G1 · Fayda: yüksek · Efor: S–M
- Öneri: Taşıma sonucunu ve onay kuyruğunu moda göre yaz: Çöp → "N GB Çöp Sepeti'ne taşındı; yer ancak Çöp boşaltılınca açılır" + "Çöp'ü ölç / boşalt" kısayolu; kalıcı → "serbest". `freed_bytes` ayrılmış bayt olsun.
- Dokunulacak dosyalar: `ui/diskmap.js`, `ui/app.js`, `ui/index.html`, `src/tauri_commands/disk_map.rs`.
- Güvenlik kuralı notu: Boşaltma yine yalnız "Boşalt" eylemi + aynı onay; AGENTS kuralını değiştirmeyi gerektirmez.
- İlgili: E3, E5.

### P02-G2 · Fayda: yüksek · Efor: M
- Öneri: Çöp Sepeti kartını Hızlı Temizlik'te sonuç bölgesinin dışına al (her zaman görünür).
- Dokunulacak dosyalar: `ui/index.html`, `ui/app.js`, `tests/ui_contract.rs` (satır 1112 sözleşmesi).
- Güvenlik kuralı notu: Ölçüm/boşaltma yine yalnız düğmeyle, tarama kullanıcıdan başlar; AGENTS kuralını değiştirmeyi gerektirmez.
- İlgili: E5.

### P02-G3 · Fayda: yüksek · Efor: L
- Öneri: Derin Analiz kişisel adaylarını dosya başına seçilebilir yap: `ReviewItemDto`'ya kimlik + `modified_unix_seconds`, satır onay kutusu, Finder'da göster, sıralama (boyut/tarih/ad), arama; yeni komut seçili kimlikleri `scanner::revalidate` hattıyla işlesin; onay penceresi sayı + toplam boyut göstersin.
- Dokunulacak dosyalar: `src/tauri_commands/quick.rs`, `src/main.rs`, `ui/app.js`, `ui/index.html`, testler.
- Güvenlik kuralı notu: "yalnız kullanıcının seçtiğini, ayrı onayla temizle" kuralını güçlendirir; "Tümünü seç"e kişisel öğe girmez kuralı korunmalı.
- İlgili: E1, E6, E7.

### P02-G4 · Fayda: yüksek · Efor: S–M
- Öneri: Eşikleri gerçek yap: Derin Analiz kutularının yanına gün/MB alanları; `clutter_minimum_bytes` ve `clutter_minimum_age_days`'i `start_deep_scan_at` okusun (olmazsa ölü kontrolü Ayarlar'dan kaldır); varsayılan (100 MiB) ile "500 MB" etiketini hizala.
- Dokunulacak dosyalar: `src/tauri_commands/quick.rs`, `src/persistence.rs`, `ui/app.js`, `ui/index.html`.
- Güvenlik kuralı notu: Değişmez.
- İlgili: E2, E18.

### P02-G5 · Fayda: yüksek · Efor: S
- Öneri: Kişisel köklerde paket tanımını `selected::is_package` kümesiyle sınırla (noktalı her klasör değil) ve atlanan klasörleri sayı olarak raporla ("N klasör paket sayılıp atlandı"). İndirilenler'e boyut ölçütü eklemek ayrıca karara bağlanmalı.
- Dokunulacak dosyalar: `src/scanner/mod.rs`, `tests/deep_scan.rs`, `docs/feature-map.md`.
- Güvenlik kuralı notu: AGENTS handoff'taki "dotted entries ve package directories atlanır" ile uyumlu; feature-map.md:38 güncellenmeli.
- İlgili: E4.

### P02-G6 · Fayda: orta · Efor: M
- Öneri: Disk Haritası listesine arama kutusu, sıralama (boyut/ad/tarih), tür filtresi ("Türler" satırı tıklanınca o türün dosyaları), satırda tarih; "Büyük Dosyalar"ı geçerli klasöre göre ver (`top_files` düğüm alır) ve 50'nin ötesi için "daha göster"; dosya adını yoldan önce göster.
- Dokunulacak dosyalar: `ui/diskmap.js`, `ui/index.html`, `src/tauri_commands/disk_map.rs`, `src/scanner/disk_map.rs`.
- Güvenlik kuralı notu: Değişmez (salt okunur görünüm).
- İlgili: E6.

### P02-G7 · Fayda: orta · Efor: M
- Öneri: Hızlı Bakış: Space/düğme ile `qlmanage -p`; yol webview dizesinden değil tarama durumundan (scanId + segments) çözülsün, kabuk kullanılmasın. Finder düğmesi karoya ve Derin Analiz listesine de eklensin.
- Dokunulacak dosyalar: `src/tauri_commands/disk_map.rs` (veya `system.rs`), `src/main.rs`, `ui/diskmap.js`, `ui/app.js`.
- Güvenlik kuralı notu: Yeni komut yalnız okuma; AGENTS kuralını değiştirmeyi gerektirmez.
- İlgili: E7.

### P02-G8 · Fayda: orta · Efor: S
- Öneri: Harici disk anlatımı: tarama öncesi ekranda "Harici disk: yalnız analiz"; sonuçta nedeni ve "Finder'da göster ile silin" çaresi; /Volumes birimlerini kapsam çipi olarak sun.
- Dokunulacak dosyalar: `ui/diskmap.js`, `ui/index.html`.
- Güvenlik kuralı notu: Analiz-yalnız kuralı korunur.
- İlgili: E9.

### P02-G9 · Fayda: orta · Efor: M
- Öneri: Disk muhasebesi: sonuç başlığında "Haritalanan X / Disk kullanılan Y; fark: kilitli Library, Çöp, sistem verisi"; okunamayan öğe varsa "Tam Disk Erişimi ver" (`requestPermission('fda')`) ve Türkçeleştirilmiş hata; birim macOS gibi 1000 tabanlı (ya da "GiB" yazılsın); "Serbest" tanımı için ipucu; halka tarama/temizlik sonrası yenilensin.
- Dokunulacak dosyalar: `ui/diskmap.js`, `ui/app.js`, `src/tauri_commands/quick.rs`, `src/scanner/disk_map.rs`.
- Güvenlik kuralı notu: Taramayı yine kullanıcı başlatır; izin penceresi yalnız izin ister.
- İlgili: E8, E10.

### P02-G10 · Fayda: orta · Efor: S–M
- Öneri: İstatistik: `disposal`'ı `HistoryItemDto`'ya ekle, "Kazanılan Alan"ı "Çöp'e taşınan / kalıcı silinen" diye ayır, Disk Haritası için ayrı `OperationKind` tanımla.
- Dokunulacak dosyalar: `src/tauri_commands/quick.rs`, `src/persistence.rs`, `ui/app.js`, `ui/index.html`.
- Güvenlik kuralı notu: `keep_local_statistics` tercihi korunur.
- İlgili: E11.

### P02-G11 · Fayda: orta · Efor: S
- Öneri: ≥100 onayında listeyi kaydırmalı tam göster; "Derin Analiz" kutusuz tıklanırsa uyar ya da kutuları işaretle; Genel Bakış ve Hızlı Temizlik için ayrı tarama durumu ya da "tarama eskidi, yeniden tarayın" iletisi.
- Dokunulacak dosyalar: `ui/diskmap.js`, `ui/app.js`, `src/tauri_commands/quick.rs`.
- Güvenlik kuralı notu: Değişmez.
- İlgili: E12, E13, E14.

### P02-G12 · Fayda: orta · Efor: S
- Öneri: Paket (`.photoslibrary`, `.app`, `.pvm`) seçiminde onay penceresine ayrı uyarı; Çöp ölçümü `.Trash` yokken "0 B" göstersin ve okunamayan alt klasörü atlayıp not düşsün; boşalt onayına son ölçülen boyut eklensin.
- Dokunulacak dosyalar: `ui/diskmap.js`, `src/scanner/trash_probe.rs`, `ui/app.js`.
- Güvenlik kuralı notu: Sıkılaştırma; AGENTS kuralıyla çelişmez.
- İlgili: E17, E15.

## 5. Kod/çalışma zamanı riskleri

- Yanıltıcı başarı: Çöp modunda "X GB serbest" (diskmap.js:683); "Kazanılan Alan" taşınan baytı kazanç diye sunar (index.html:989) (E3, E11).
- Yanıltıcı kontrol: "Büyük dosya eşiği (MB)" kaydedilir, hiçbir tarama okumaz (app.js:4533-4550; quick.rs'de tüketici yok) (E2).
- Toplu kişisel veri hareketi: "Eski indirilenler" ve "Büyük dosyalar" tek kutuyla bütün olarak taşınır (quick.rs:352-361); onay penceresi sayı/boyut göstermez; biçim menüsü kalıcı silmeye de izin verir (app.js:1776-1784).
- Yaş ölçütü mtime: Finder kopyası eski tarihi korur (scanner/mod.rs:273-285), yeni konmuş dosya "eski" listelenebilir. Büyük dosya taramasında yaş sıfırdır (quick.rs:214): açık kullanılan büyük dosya da adaydır; yeniden doğrulama yalnız boyut/mtime/inode değişimini yakalar (scanner/mod.rs:400-417).
- Sessiz kapsam kaybı: noktalı klasör adları listelenmez, sayı verilmez (scanner/mod.rs:247-268) (E4).
- Bayat durumda sessiz no-op: paylaşılan `LAST_SCAN` yüzünden satır silinir, işlem yapılmaz, mesaj yanlıştır ("taşınamadı") (E13).
- Uzun işlemlerde ilerleme/iptal yok: Disk Haritası taşıma/silme tek IPC çağrısıdır; `STATES` kilidi işlem boyunca tutulur (disk_map.rs:418-423, kodun kendi `ponytail` notu), bu sürede başka Disk Haritası komutları bekler. Çöp'ü "Güvenli sil" ile boşaltmak (system.rs:99-131; app.js:2024) ilerleme ve iptal göstermez.
- Performans (ölçülmedi): `get_system_metrics` her 2,5 sn'de tüm bağlı birimleri listeler (`Disks::new_with_refreshed_list`, quick.rs:152) ve yalnız `/`'i kullanır; harici SSD takılıyken maliyeti ölçülmedi.
- Veri kaybı/güvenlik ihlali bulgusu yok: seçilmemiş öğe silinmez; korunan yollar, kimlik doğrulaması ve onay hatları kodda sağlam görüldü (disk_map.rs:428-433, 444-448).

## 6. Doğrulanmadı / ölçülemedi

- Gerçek pencere: treemap'in 100+ karoda okunabilirliği, 800×600 genişlikte liste/harita yerleşimi, koyu mod, VoiceOver (kod yalnız 940 px altında tek sütuna geçişi gösterir, index.html:675).
- Ev klasörü taramasında macOS izin istemleri (Masaüstü/Belgeler/İndirilenler, harici birim) ve hangi alt klasörlerin Tam Disk Erişimi olmadan okunamadığı; `.Trash`'in FDA ile haritaya girip girmediği (kod okumayı dener, çalışma zamanı sonucu bilinmiyor).
- Harici SSD'de kök açılamazsa kullanıcının gördüğü gerçek metin (hata mı, boş harita mı): iki yol da kodda var (disk_map.rs:532; scanner/disk_map.rs:287-296).
- `open -R ~/.Trash` (app.js:1992; system.rs:144) Finder'da Çöp penceresini mi açar, ev klasöründe gizli `.Trash`'i mi seçer: gerçek Finder'da denenmedi.
- Çöp boşaltınca ve yerel anlık görüntü varken göstergenin ne zaman düştüğü; Çöp içeriğinin `AvailableCapacityForImportantUsage` hesabına girip girmediği.
- Tam Disk Erişimi verildikten sonra yeniden açılış gereği (AGENTS handoff'ta da "doğrulanmadı").
- `/` veya `/System/Volumes/Data` seçilirse ne tarandığı (firmlink aygıt kimliği); `/Applications` seçiminin yazılabilir sayılıp sayılmadığı.
- 256 GB bir ev klasöründe tarama süresi ve bellek kullanımı (node_modules, Docker imajları).

## 7. En önemli 3 şey

1. "Eski indirilenleri listeledi ama tek tek seçemiyorum; ya hepsi ya hiçbiri, onay penceresi kaç dosya gittiğini de söylemiyor, film klasörlerim listeye bile girmiyor." → P02-E1, P02-E4; öneri P02-G3, P02-G5.
2. "Ayarlar'da büyük dosya eşiğini değiştirdim, hiçbir şey olmadı; Disk Haritası 'GB serbest' diyor ama disk yüzdesi düşmüyor ve Çöp'ü boşaltacağım yer ekranda yok." → P02-E2, P02-E3, P02-E5; öneri P02-G4, P02-G1, P02-G2.
3. "Haritada gezebiliyorum ama sıralayamıyor, arayamıyor, önizleyemiyorum; harici diskte silme neden kapalı onu da yazmıyor." → P02-E6, P02-E7, P02-E9; öneri P02-G6, P02-G7, P02-G8.
