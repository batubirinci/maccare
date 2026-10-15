# MacCare Ekran Veri Doğruluk Denetimi (Denetçi-2)

Tarih: 2026-10-14 · Yöntem: salt okuma (fixer işçileriyle çakışma yok).
Kaynaklar: `ui/index.html`, `ui/app.js`, `src/tauri_commands/{quick,system,browser,apps,folders,prefs}.rs`, `src/main.rs` (komut kayıtları 29–48), `src/persistence.rs`, `src/scanner/duplicates.rs`, `src/charts.rs`, `tests/parity_commands.rs`.
Satır numaraları çalışma ağacının bu anki görüntüsüne göredir; dosyalar eşzamanlı düzenlendiği için küçük kaymalar olabilir.

## Sınıf tanımları

- **GERÇEK** — Tauri IPC yanıtından yazılıyor.
- **MOCK** — Statik Stitch metni; IPC geldiğinde eziliyor (IPC yoksa ekranda sahte gibi kalıyor).
- **SAHTE** — Hiçbir kaynağı yok; IPC gelse de hiç ezilmiyor, kullanıcıyı yanıltıyor.
- **BAYAT** — IPC/değer var ama güncellenmiyor ya da yanlış zamanda/yanlış anlama ile yazılıyor.

IPC kapsamı notu: `main.rs:29-48` üzerinde 21 komut kayıtlı; UI'nin kullandığı tüm komutlar (`get_statistics`, `get_system_metrics`, `start_quick_scan`, `scan_browser`, `scan_duplicates/photos/apps/startup`, `get_trash_size`, `get_battery`, `get_system_info`, `get/save_preferences`...) backend'de mevcut ve `tests/parity_commands.rs` DTO sözleşmeleri test ediyor. Sorun backend eksikliği değil, bağlanmamış/yanlış bağlanmış ekran verisi.

---

## 1. GENEL BAKIŞ (`view-genel-bakis`)

### KPI kartları

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| KPI1 "24.8 GB" Kazanılan Alan | html:363 | **MOCK** | İlk yükte Stitch mock'u; `initStatistics()` (app.js:345-359) `get_statistics.cleanedGigabytes` ile eziliyor. IPC yoksa (web önizleme) 24.8 GB sahte olarak ekranda kalır. |
| KPI1 tarama sonrası ezilmesi | app.js:446-449 | **BAYAT/yanıltıcı** | `quickScanBtn` KPI1'e **taramanın temizlenebilir toplamını** yazıyor; etiket "Kazanılan Alan". Tarama→temizlik arasında kart anlamı değişiyor; temizlik sonrası `initStatistics()` geri düzeltiyor (app.js:505). |
| KPI1 rozeti "Bu Ay +6.2 GB" | html:359 | **SAHTE** | Aylık aggregate hiçbir yerde hesaplanmıyor. |
| KPI1 alt "Kayıp Alan Oranı %3.2 Azaldı" | html:368-369 | **SAHTE** | Kaynak yok. |
| KPI2 "142 Görev" | html:382 | **MOCK** | `initStatistics()` `stats.taskCount` ile eziliyor (app.js:353-357). |
| KPI2 rozeti "%99.4 Başarı" | html:378 | **SAHTE** | Başarı oranı toplanmıyor (backend per-report `failed_count` veriyor, kalıcı değil). |
| KPI2 metni "Son 30 günde otomatik bakım ve disk izin düzeltmeleri" | html:383 | **SAHTE** | Otomatik bakım yok; güvenlik kuralı gereği her tarama kullanıcı başlatır. |
| KPI2 alt "Aktif Rutin / Haftalık Otomatik" | html:386-387 | **SAHTE** | Zamanlanmış rutin yok. |
| KPI3 "98/100" + `kpi3Badge` | html:401-402 | **SAHTE (P0)** | `kpi3`/`kpi3Badge` app.js'te **hiç geçmiyor**; hiçbir IPC bağlı değil, asla güncellenmez. |
| KPI3 rozeti "Koruma Aktif" | html:397 | **SAHTE** | Arka plan koruması yok. |
| KPI3 metni "Tarayıcı çerezleri ve izleme pikselleri sıfırlandı" | html:402 | **SAHTE** | Hiçbir işlem yapılmadan "sıfırlandı" diyor. |
| KPI3 alt "Risk Derecesi: Çok Düşük" | html:405-406 | **SAHTE** | Kaynak yok. |

### Hedef satırları

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| targetCache "8.4 GB / 3,410 Öğe" | html:429-447 | **MOCK→GERÇEK** | `quickScanBtn` sonrası güncelleniyor (app.js:437-443). Ancak yazılan değer `totalBytes/totalItems` = **tüm kategorilerin toplamı** (Logs+Development dahil, quick.rs:148-160); satırın etiketi "Sistem & Uygulama Önbelleği" → semantik uyumsuzluk. |
| targetBrowser "2.1 GB / 890 Öğe" | html:450-468 | **SAHTE (P0)** | app.js'te `targetBrowser` hiç geçmiyor; tarama sonrası bile ezilmiyor. `scan_browser` IPC'si var ama bu ekrana bağlanmamış. |
| targetDownloads "14.3 GB / 28 Öğe" | html:471-489 | **SAHTE (P0)** | `targetDownloads` hiç güncellenmiyor; indirmeler taraması hiç çağrılmıyor. |
| Dipçık "Temizlenebilir toplam hacim: 24.8 GB" | html:496 | **SAHTE** | Hiç güncellenmiyor; satır toplamıyla da tutarsız (8.4+2.1+14.3=24.8 yalnız mock dünyada). |
| "Hemen Boşalt" kategorileri | app.js:491-493 | **BAYAT/yanıltıcı** | Checkbox'lara bakmaksızın sabit `['Caches','Logs','Development']` temizliyor; varsayılan işaretli Tarayıcı/İndirmeler satırları temizlenmez ama kullanıcıya temizlenecek gibi görünür. Temizlik sonrası satırlar/dipçik de tazelenmiyor. |

### Canlı sistem metreleri (2.5 sn polling — app.js:364-415)

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| RAM değeri "6.4 / 16 GB" | html:527 → app.js:375-384 | **GERÇEK** | `get_system_metrics` (quick.rs:93-131, sysinfo), 2500 ms `setInterval` (app.js:414). |
| RAM bar %40 | html:533 → app.js:379-383 | **GERÇEK** | `used/total*100`, min %5 clamp (kozmetik). |
| RAM alt kırılımı "Uygulama: 4.1 / Önbellek: 2.3 / Boş: 9.6 GB" | html:535-539 | **SAHTE** | Asla güncellenmiyor; DTO'da uygulama/önbellek ayrımı yok. Ana değer değişirken "Boş: 9.6 GB" sabit kalıyor. |
| CPU değeri "%14 Yük" | html:550 → app.js:387-395 | **GERÇEK** | `%Math.round(cpuPercent)`; percent hesabı doğru (backend doğrudan yüzde veriyor). |
| CPU rozeti "Serin (38°C)" | html:551 | **SAHTE** | Sıcaklık `SystemMetricsDto`'da yok; asla güncellenmiyor. |
| CPU alt kırılımı "8 Çekirdek Aktif / Sistem: %4 / Kullanıcı: %10" | html:558-562 | **SAHTE** | Çekirdek/sistem/kullanıcı ayrımı IPC'de yok; sabit. |
| SSD değeri "%42 Dolu" | html:573 → app.js:398-404 | **GERÇEK** | `diskUsed/diskTotal*100`. |
| SSD segment barı (Sistem %22 / Uygulamalar %12 / Belgeler %8) | html:578-582 | **SAHTE + hatalı seçici** | app.js:403 `querySelector('.bg-primary-container')` yalnız **ilk segmenti** toplam yüzdeye gerdiriyor; kalan iki segment eski genişlikte kalıyor. Segment başlıkları (Sistem/Uygulamalar/Belgeler) uydurma kırılım. |
| SSD alt "214 GB Kullanılan / 298 GB Serbest" | html:583-586 → app.js:405-408 | **GERÇEK** | `diskUsed.toFixed(0)` / `(diskTotal-diskUsed).toFixed(0)` — çıkarım doğru. |
| Backend disk kapsamı | quick.rs:109-122 | **P2 not** | `get_system_metrics` **tüm mount edilmiş diskleri topluyor**; etiket "Macintosh HD (SSD)" tek disk diyor — çok birimli sistemlerde değer şişer. |

### Diğer

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| robotQuote | html:327 → app.js:452-455, 500-503 | **MOCK** | Tarama/temizlik sonrası gerçek toplamlarla eziliyor. |
| deepScanBtn "Derin Analiz" | html:343 | İşlevsiz | app.js'te işleyici yok (öldü buton). |
| Sidebar "macOS Ventura" | html:205 | **SAHTE** | OS algısı yok. |
| Sidebar "v3.4 Yardımcı" | html:213 | **SAHTE** | Gerçek sürüm v0.1.0. |
| Sidebar "Sistem Harika / MacBook Pro M2 • 16 GB Bellek" | html:279-281 | **SAHTE** | `get_system_info` var (system.rs:135-137) ama buraya bağlanmamış; donanım sabit yazılmış. |
| Header "Canlı Koruma" | html:294-297 | **SAHTE** | Böyle bir özellik yok. |
| Hero "CANLI" rozeti | html:321 | Dekoratif | Sayı değil. |

---

## 2. HIZLI TEMİZLİK (`view-hizli-temizlik`)

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| qcCacheSize/Count, qcLogsSize/Count, qcDevSize/Count | html:634-669 → app.js:616-629 | **GERÇEK** | `start_quick_scan` `categories[]` içinden `Caches/Logs/Development` anahtarlarıyla (quick.rs:149-155 ile birebir) dolduruluyor; tarama öncesi "--" yer tutucu (dürüst). |
| "Geliştirme Artıkları" bilgi kartı | html:678-689 → app.js:631-637 | **GERÇEK** | Tarama sonucu `devData` sayı/boyutıyla gösteriliyor; başta `hidden`. |
| Kart içi "Tespit Edildi" rozeti | html:685 | **P2** | `devData.count==0` olsa bile kart açılıp rozet "Tespit Edildi" kalıyor. |
| Çöp boyutu `trashSizeDisplay` | html:703 → app.js:545-549 | **GERÇEK** | `get_trash_size` → `TrashSizeDto{bytes}` (system.rs:27-29, 119-122; parity testi 248-254). |
| formatBytes birim dönüşümü | app.js:54-59 | **GERÇEK, tutarlı** | 1024-bazlı, B/KB/MB/GB/TB, 1 ondalık — Rust `charts.rs:59-75 format_bytes` ile aynı kural. Tek kozmetik fark: <1024 B'de JS "333.0 B", Rust "333 B". |
| Tarama ilerlemesi "%45 İnceleniyor" / bar %45 | app.js:581-582 | **SAHTE (P2)** | IPC'den ilerleme olayı gelmiyor; sabit %45 sahte ara adım, sonra %100. |
| Durum metni/yol satırı | html:729/734/736 → app.js:579-601 | **GERÇEK** | Tarama öncesi/sonrası gerçek toplam öğe sayısıyla yazılıyor. |

---

## 3. TARAYICI TEMİZLİĞİ (`view-tarayici-temizligi`)

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| safariTotalBadge / chromeTotalBadge / firefoxTotalBadge | html:792/835/878 → app.js:737-742 | **GERÇEK** | `scan_browser` girdilerinden tarayıcı bazlı toplam; başlangıç "0 B" dürüst yer tutucu. |
| Satır içi boyutlar `browser-size-label` | html:801 vd. → app.js:744-749 | **GERÇEK** | `data-browser`/`data-category` (Cache/Cookies/History) Rust `category_title` çıktılarıyla (browser.rs:63-71) birebir eşleşiyor. |
| "KİLİTLİ" rozetleri `browser-locked-badge` | html:802 vd. → app.js:751-760 | **GERÇEK** | `locked_hint` alanına (browser.rs:25, 92) bağlı; kategoride tek bir kilitli girdi olsa rozet açılıyor. |
| Temizlik sonrası yeniden tarama | app.js:848-851 | **GERÇEK** | Kartlar tazelıyor. |

Bu ekran örnek davranış: hiç mock sayı yok, her değer IPC'ye bağlı.

---

## 4. ÇİFT DOSYALAR (`view-cift-dosyalar`) / FOTOĞRAFLAR (`view-fotograflar`)

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| Başlık "18 Grup • 3.8 GB Tasarruf" | html:954 | **SAHTE (P0)** | `renderDuplicateGroups` (app.js:890-953) listeyi ve karşılaştırma sahnesini yeniler ama bu başlık span'ine **hiç dokunmaz** — gerçek tarama sonrası bile "18 Grup • 3.8 GB" kalır. |
| İlk mock grup satırları (Final_Sunum_2026.pdf, Xcode_Simulator…) | html:957-970 | **MOCK** | Tarama çalışınca `dupGroupsList.innerHTML` değişiyor; IPC yoksa kalır. |
| Karşılaştırma vitrini mock kartları | html:980-993 | **MOCK** | Tarama sonrası gerçek tutulacak/kopya dosya ve boyutlarla yeniden çiziliyor (app.js:925-952). |
| Grup başına "N Kopya • X Tasarruf" | app.js:900-915 | **GERÇEK** | `(files.length-1)*sizeBytes` — eş içerik = eş boyut varsayımı geçerli. |
| "SHA-256 Doğrulamalı" rozeti | html:929 | **SAHTE teknik beyan (P1)** | Backend `duplicates.rs:160,230-242` **BLAKE3** kullanıyor; SHA-256 yok. |
| Fotoğraf kartları "14 Grup • 34 Fotoğraf • 180 MB / 52 Dosya • 240 MB / 8 Fotoğraf • 35 MB" | html:1031/1038/1045 | **MOCK** | `scan_photos` sonrası app.js:1069-1074 gerçek `similarGroups.length`, `screenshotCount`, `blurryCount` ile eziliyor (IPC yoksa kalır). |
| screenshotCount | app.js:1067 | **GERÇEK (heuristik)** | Yol içinde 'screenshot'/'ekran' araması — gerçek veriden türetilmiş yaklaşım sınıflandırması. |
| "Kütüphaneyi Tara" kapsamı | app.js:1053 + folders.rs:140-142 | **P2 not** | Buton "kütüphane" diyor; `folder:null` → `~/Downloads` taranıyor. |

---

## 5. UYGULAMALAR (`view-uygulamalar`)

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| Filtre çipleri "Tümü (34) / Kullanıcı (22) / Sistem (12)" | html:1078-1080 | **SAHTE (P1)** | Sayıların kaynağı yok; çipler tıklanabilir görünüp işlevsiz. Rust `AppDto.source` ("System"/"User", apps.rs:23-24, 60-67) gerçek sayıyı sağlayabilir ama bağlanmamış. |
| Mock satırlar Slack/Docker ("v4.36 • Paket: 240 MB • Artık Veri: 1.4 GB" vb.) | html:1087-1107 | **MOCK** | `scan_apps` sonrası `renderAppsList` gerçek ad/yol/`Paket: formatBytes(sizeBytes)` ile değiştiriyor (app.js:1121-1143); sahte "Artık Veri"/sürüm alanları render'da correctly düşüyor. |
| Satır boyutları | app.js:1123 | **GERÇEK** | `formatBytes(app.sizeBytes)` = `bundle.logical_bytes` (apps.rs:87). |
| Sayaç | app.js:1107 | **GERÇEK** | Toast'ta "N uygulama paketi listelendi". |

---

## 6. BAŞLANGIÇ (`view-baslangic`)

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| `startupCountBadge` | html:1152 → app.js:1221-1224 | **GERÇEK** | `scan_startup` → `items.length` "N Öğe Bulundu"; başlangıç "Henüz Taranmadı" dürüst. |
| Liste içeriği | html:1154-1158 → app.js:1234-1248 | **GERÇEK** | label/path/kind Rust DTO'dan (system.rs:12-16); salt-okunur denetim metni politikayla uyumlu. |

---

## 7. SİSTEM İZLEME (`view-sistem-izleme`)

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| sysCpuVal/Bar, sysRamVal/Bar/Sub, sysSsdVal/Bar/Sub | html:1195-1231 → app.js:1298-1324 | **GERÇEK ama BAYAT (P1)** | Değerler `refreshSystemMonitorTelemetry` ile gerçek IPC'den geliyor; ANCAK 2.5 sn polling'e **dahil değil** (meter id'leri farklı: `ramMeter/cpuMeter/ssdMeter` vs `sys*`). Yalnızca DOMContentLoaded'da bir kez (app.js:1389) ve "Yenile" butonunda güncelleniyor; ekran "Canlı ... gerçek zamanlı takip" iddiasında. |
| RAM "Serbest Kullanılabilir" | app.js:1312-1313 | **GERÇEK** | `ramTotal-ramUsed` = available (quick.rs:102-103 kullanım tanımıyla tutarlı). |
| SSD "X GB / Y GB" | app.js:1321 | **GERÇEK** | Doğru çıkarım. |
| "Termal & Güç" kartı ("Aktif İzleme", %100 bar) | html:1234-1246 | **SAHTE (P1)** | Hiç id yok, hiç IPC bağlı değil; `battery.temperatureC` mevcut olmasına rağmen kullanılmıyor. |
| Pil kartı (Seviye/Döngü/Sağlık/Sıcaklık) | html:1263-1275 → app.js:1333-1362 | **GERÇEK** | `get_battery` Option alanları (system.rs:38-44); null → "Desteklenmiyor", rozet "Canlı"/"Desteklenmiyor" gerçek bağlı (parity: 296-305). |
| Sistem bilgisi (Model/CPU/RAM) | html:1292-1300 → app.js:1369-1377 | **GERÇEK** | `get_system_info`; memoryBytes→formatBytes. |
| "RAM Boşaltma: Desteklenmiyor" (disabled) | html:1304-1311 | Dürüst | Politik beyan, sayı değil. |

---

## 8. İSTATİSTİKLER (`view-istatistikler`)

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| statsCleanedDisplay / statsTasksDisplay | html:1359/1363 → app.js:1422-1429 | **GERÇEK** | `get_statistics` (quick.rs:269-291); açılışta `fetchStatisticsDetailed` (app.js:1563). |
| Kırılım toplamı = history toplamı mı? | app.js:1408-1418 vs 1448-1455 | **EVET, tutarlı** | Backend `logical_bytes` ile `history.push`'u aynı anda artırıyor ve kesilme yok (persistence.rs:290-299) → 'all' modunda cleanedGigabytes * 1024³ == Σhistory.bytes; `statsBreakdownTotal` (app.js:1444-1446) aynı `totalBytes`'tan. |
| 30 gün filtresi | app.js:1401-1406 | **GERÇEK** | `timestamp >= now-30gün` (her ikisi de saniye) doğru. |
| Eşdeğerlik "≈ N fotoğraf veya M dk video" | app.js:1436-1440 | **GERÇEK (türetilmiş)** | foto = 3.5 MB, dk = 100 MB — spec ile birebir; `tr-TR` locale formatlı. |
| Kategori kırılım kartları | app.js:1461-1469 | **GERÇEK sayı / P2 eşleşme** | Sayılar history'den doğru toplanıyor; ANCAK JS eşleme anahtarları İngilizce ('Cache','Log'...) tutarken Rust `StatsCategory::title()` **Türkçe** gönderiyor ("Önbellek","Günlük","Yinelenen","Diğer" — persistence.rs:117-128). Eşleme asla tutmaz, `|| k` fallback'i ham Türkçe başlığı basar: örn. "Sistem Günlükleri" yerine "Günlük", "Çift Dosyalar" yerine "Yinelenen". Ölü kod + tutarsız etiket. |
| Tarih sütunu | app.js:1490-1491 | **GERÇEK** | `timestamp*1000` → `Date` → `toLocaleDateString('tr-TR', {...saat/dakika})` — yerel saat + Intl, doğru. (timestamp eksikse `new Date()` şimdiye düşer — P2.) |
| Durum sütunu hep "Başarılı" | app.js:1498 | **GERÇEK** | Store'a yalnız başarı kaydı yazılıyor (record_success*). |
| "Gizlilik Güvencesi %100 Yerel" | html:1367 | Politika beyanı | Ölçüm değil; yerel tasarım gerçeğiyle uyumlu. |

---

## 9. AYARLAR (`view-ayarlar`)

| Öğe | Konum | Sınıf | Not |
|---|---|---|---|
| Form açılış doldurması | app.js:1571-1582 | **KISMEN GERÇEK, büyük kısmı BAYAT (P1)** | `get_preferences` çağrılıyor ama yalnız `prefReduceMotion` (html:1473) dolduruluyor. Tema radyoları, "30 günden eski", "500 MB üzeri", "İstatistikleri yerel sakla" vb. (html:1454-1516) statik `checked`; kayıtlı gerçek prefs yansımıyor. |
| Kaydet davranışı | app.js:1596-1609 | **SAHTE form semantiği (P0)** | Kaydetme reduceMotion dışında **sabit değer** gönderiyor: `quickCleanAgeDays:30`, `clutterMinimumBytes:524288000`, `keepLocalStatistics:true`, `appearance:'Light'`, `duplicateMinimumBytes:1048576`... Kullanıcı "Karanlık Mod"'u seçip kaydetsé Light yazılır; "İstatistikleri yerel sakla"nın işaretini kaldırsa bile `true` kaydedilir (AGENTS.md gizlilik kuralıyla çelişki riski). Görünen form ile yazılan veri farklı. |
| "Sıfır Ağ / Telemetri kapalı" (disabled, işaretli) | html:1513-1516 | Dürüst | Politika beyanı. |

---

## P0 — Kullanıcıyı doğrudan yanıltan sayılar/beyanlar

1. **KPI3 "98/100 Gizlilik" + "Koruma Aktif" + "çerezler sıfırlandı"** (html:397-407) — SAHTE. Fix: kartı IPC'den türetilen gerçek bir göstergeye bağla (ör. korumalı çerez etki alanı sayısı) ya da ölçüm iddiası olmayan "Yerel & Sıfır Telemetri" beyanına çevir.
2. **Genel Bakış targetBrowser "2.1 GB/890" ve targetDownloads "14.3 GB/28" satırları + "24.8 GB" dipçiği** (html:450-489, 496) — SAHTE, hiç güncellenmiyor. Fix: tarama sonrası `scan_browser` toplamı ve indirmeler analiziyle doldur; güncelleyemiyorsan satırları "--" başlat.
3. **Genel Bakış "Hemen Boşalt" sabit kategori listesi** (app.js:491-493) — işaretli Tarayıcı/İndirmeler satırları hiç temizlenmez. Fix: `perform_quick_clean` kategorilerini işaretli satırlardan türet ve temizlik sonrası satır/KPI'ları tazele.
4. **Ayarlar kaydetme sabitleri** (app.js:1596-1609) — form ne derse desin `keepLocalStatistics:true`, `appearance:'Light'` vb. yazılıyor. Fix: kaydetmede form girişlerinin gerçek değerlerini oku (öncelikle keepLocalStatistics ve appearance).
5. **Çift Dosyalar "18 Grup • 3.8 GB Tasarruf" başlığı** (html:954) — gerçek tarama sonrası bile sabit. Fix: `renderDuplicateGroups` içinde `currentDupGroups.length` ve Σ(grup tasarrufu) yaz.

## P1 — Bayat/yanıltıcı ama kaynak mevcut

6. **Sistem İzleme "Canlı" metreleri polling dışı** (app.js:1384-1390) — Fix: `initLiveSystemMetrics` döngüsü `sys*` id'lerini de güncellesin (veya ekran görünürken ayrı interval).
7. **"Termal & Güç" kartı** (html:1234-1246) — Fix: `battery.temperatureC`'yi bağla, yoksa kartı "Desteklenmiyor" yap.
8. **KPI1'in tarama toplamıyla ezilmesi** (app.js:446-449) — Fix: quickScan KPI1 yazmasın; "Temizlenebilir" için ayrı gösterge kullan.
9. **"SHA-256 Doğrulamalı" rozeti** (html:929) — Fix: "BLAKE3 Doğrulamalı" olarak düzelt.
10. **Uygulamalar filtre çip sayıları** (html:1078-1080) — Fix: `scan_apps` sonrası `source` alanından Tümü/Kullanıcı/Sistem sayılarını hesapla.
11. **Ayarlar formu açılışta tek alan dolu** (app.js:1571-1582) — Fix: prefs'ten tüm karşılık gelen girişleri doldur.
12. **Sidebar/header sabit donanım-sürüm beyanları** ("MacBook Pro M2 • 16 GB", "v3.4", "Canlı Koruma", "macOS Ventura" — html:205/213/279-281/296) — Fix: `get_system_info` ile doldur ya da kaldır.
13. **KPI rozet/alt metinleri** ("Bu Ay +6.2 GB", "%99.4 Başarı", "Haftalık Otomatik", "Kayıp Alan Oranı %3.2") — Fix: history'den hesapla ya da kaldır (otomatik rutin imajı güvenlik ilkesine de aykırı).
14. **targetCache satırına tüm-kategori toplamının yazılması** (app.js:437-443) — Fix: `categories` içinden yalnız `Caches` girdisini kullan.
15. **CPU/RAM/SSD alt kırılım satırları + CPU sıcaklık rozeti + SSD segment başlıkları** (html:535-539/551/558-562/578-582) — Fix: DTO'da karşılığı olmayan alt kırılımları kaldır; SSD barını tek segmente indir.

## P2 — Küçük tutarlılıklar

16. Hızlı temizlik "%45 İnceleniyor" sahte ara ilerleme (app.js:581-582) → belirsiz (indeterminate) animasyona çevir.
17. qcDevInfoCard 0 öğede de "Tespit Edildi" rozeti (html:685) → count>0 koşula bağla.
18. İstatistik kırılım eşleme anahtarları Türkçe title'larla eşleşmiyor (app.js:1461-1469 vs persistence.rs:117-128) → anahtarları Rust title'larına çevir.
19. `formatBytes` <1024 B'de "333.0 B" (Rust "333 B") (app.js:54-59) → tam sayı bas.
20. "Kütüphaneyi Tara" aslında `~/Downloads` tarıyor (folders.rs:140-142) → buton metnini "İndirilenleri Tara" yap veya klasör seçtir.
21. `get_system_metrics` tüm mount'ları topluyor (quick.rs:109-122) → yalnız kök birimi raporla.
22. `pick_folder` iptalinde sessizce varsayılan Downloads taraması (app.js:958-964) → iptalde hiçbir şey yapma.
23. Mock ilk içerikler web önizlemede (Tauri'siz) sahte gibi kalır (Genel Bakış satırları, Çift/Uygulamalar mock kayıtları) → IPC yoksa yer tutucu "--" göster.

## Özet sayısal dağılım

- **GERÇEK:** Genel Bakış 3 metre ana değeri + SSD GB çıkarımı; Hızlı Temizlik kategori kartları + çöp boyutu; Tarayıcı ekranının tamamı; Çift/Fotoğraf tarama sonrası listeleri; Uygulamalar satırları; Başlangıç; Sistem İzleme CPU/RAM/SSD/pil/sistem bilgisi; İstatistikler tamamı; Ayarlar yalnız reduceMotion.
- **MOCK (IPC gelince eziliyor):** KPI1/KPI2, robotQuote, çift dosya listesi+vitrin, fotoğraf kartları, uygulama mock satırları, targetCache.
- **SAHTE:** KPI3 ve tüm KPI rozet/alt beyanları, targetBrowser/targetDownloads + 24.8 GB dipçiği, RAM/CPU alt kırılımları + 38°C + SSD segmentleri, "Termal & Güç" kartı, "18 Grup • 3.8 GB", "SHA-256" rozeti, uygulama filtre çip sayıları, sidebar/header donanım-sürüm-koruma beyanları, Ayarlar kaydet sabitleri (form yalanı).
- **BAYAT:** Sistem İzleme "canlı" ama yenile-düğmeli değerler; KPI1'in yanlış semantikle ezilmesi; temizlik sonrası güncellenmeyen Genel Bakış satırları; Ayarlar formunun çoğu alan.
