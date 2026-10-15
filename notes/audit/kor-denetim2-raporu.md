# MacCare Ön-Uç Bağımsız (Kör) Denetim Raporu #2 — REGRESYON + KAPSAMA

- **Tarih:** 2026-10-14
- **Denetçi:** Bağımsız ikinci denetçi (repoda ilk çalışma; önceki denetçi raporları okunmadı)
- **Kapsam:** `ui/app.js` (1632 satır) ve `ui/index.html` (1562 satır); karşılaştırma tabanı `/tmp/app.js.pre-audit-fix.bak` (327 satır) ve `/tmp/index.html.pre-audit-fix.bak` (1277 satır)
- **Arka uç doğrulama:** `src/main.rs` (komut kayıtları) + `src/tauri_commands/{quick,browser,folders,apps,system,prefs}.rs` DTO'ları + `src/scanner/{mod,selected}.rs` (yol güvenliği) + `src/persistence.rs` (tercih doğrulaması)
- **Yöntem:** Tam dosya okuma, id/envanter diff'i (`grep` + `comm`), satır satır davranış karşılaştırması, JS alan erişimlerinin Rust DTO alanlarıyla birebir eşleştirilmesi. Yalnızca okuma yapıldı; bu rapor dışında hiçbir dosyaya dokunulmadı.

---

## 1. REGRESYON DENETİMİ (eski → yeni)

### (a) Hash yönlendirme + nav-item aktif sınıf değişimi — **REGRESYON YOK**
`switchView` yeni dosyada (app.js:260-291) eski dosyadaki (bak:58-89) ile özdeş: `ACTIVE_NAV_CLASSES`/`INACTIVE_NAV_CLASSES` listeleri aynı, `view-pane` görünürlük mantığı (`hidden`/`flex`) aynı, hedef bulunursa `window.location.hash` yazımı aynı. `hashchange` dinleyicisi (yeni:323-328 ≡ eski:111-116), ilk açılışta hash veya `genel-bakis` varsayılanı (yeni:303-305 ≡ eski:100-109) ve nav-item click bağlama (yeni:294-300 ≡ eski:92-98) korunmuş. Her iki HTML'de de script gövde sonunda; IIFE tepesindeki `.nav-item`/`.view-pane` sorguları güvenli.

### (b) `get_statistics` KPI dolgusu — **REGRESYON YOK; düzeltilmiş**
`StatsDto` `#[serde(rename_all = "camelCase")]` ile serileşiyor (`cleanedGigabytes`, `taskCount` — quick.rs:74-80). **Eski kod** yalnız `stats.cleaned_gigabytes`/`stats.task_count` (snake_case) okuyordu (bak:125-130) → mevcut arka uca karşı bu alanlar her zaman `undefined` olup KPI'lar asla dolmuyordu. **Yeni kod** `stats.cleanedGigabytes ?? stats.cleaned_gigabytes` çift okuma yapıyor (app.js:349, 354) → çalışır durumda. Bu bir bozulma değil, iyileştirme.

### (c) `get_system_metrics` 2.5 sn CPU/RAM/SSD metre güncellemesi — **REGRESYON YOK; alan eşleşmeleri doğru**
`SystemMetricsDto` camelCase serileşiyor: `cpuPercent`, `ramUsedGb`, `ramTotalGb`, `diskUsedGb`, `diskTotalGb` (quick.rs:28-36). Yeni `updateMeters` her alanı camelCase-öncelikli, snake_case-yedekli okuyor (app.js:368-372: `metrics.ramUsedGb ?? metrics.ram_used_gb` vb.) → görevde belirtilen `ram_used_gb→ramUsedGb` dönüşümü eksiksiz karşılanmış. `setInterval(updateMeters, 2500)` ve ilk anlık çağrı (app.js:413-414 ≡ eski:181-182) korunmuş. `ramMeter`/`cpuMeter`/`ssdMeter` içi sınıf selektörleri (`.font-body-sm.font-bold`, `.bg-secondary-fixed-dim`, `.bg-tertiary-fixed`, `.bg-primary-container`, `.font-label-sm.text-on-surface-variant`) yeni HTML'de tamam mevcut.

### (d) `quickScanBtn` tarama akışı — **REGRESYON YOK**
`start_quick_scan` çağrısı, `targetCache` satır güncellemesi (`.text-primary.font-bold` + `.uppercase`), `kpi1_val` güncellemesi ve `robotQuote` güncellemesi eksiksiz korundu (app.js:421-461 ≡ eski:189-237). Farklar bilinçli iyileştirme: buton `disabled` koruması, animasyonlu toast geri bildirimi; web-önizleme mock'u ("Sistem İncelendi!") açıkça "Bağlantı yok" hatasına dönüştürüldü. `totalBytes ?? total_bytes` çift okuma eklendi (DTO: `totalItems`/`totalBytes`/`categories[].{category,itemCount,totalBytes}` — quick.rs:38-53 ile uyumlu).

### (e) `perform_quick_clean` — **REGRESYON YOK; dinamizm karışık**
- **Hızlı Temizlik ekranı (`qcCleanBtn`): kategoriler DİNAMİK** — `qcCheckCaches/qcCheckLogs/qcCheckDev` işaretlerine göre `selected` dizisi kuruluyor (app.js:645-648, 669). Rust tarafı `caches|logs|development` (ve Türkçe eş anlamlılarını) kabul ediyor (quick.rs:204-214) → eşleşiyor.
- **Genel Bakış `cleanBtn`: kategoriler HÂLÂ STATİK** — `['Caches','Logs','Development']` sabit gönderiliyor (app.js:491-493 ≡ eski:260-262). Ekrandaki `targetCache/targetBrowser/targetDownloads` işaret kutuları temizlik kapsamına hiç etk etmiyor (bkz. P2-2). Eski sürümle aynı → regresyon değil, taşınan kapsam eksiği.
- Not: `perform_quick_clean`, `LAST_SCAN` nedeniyle önce bir `start_quick_scan` ister (quick.rs:198-199). Taramasız temizlik girişimi backend `Err` döner → JS tarafı bunu ayırt edemeyip "Bağlantı yok" toast'u basıyor (bkz. P2-5).

### (f) `selectAllBtn` işaret kutusu çevirme — **REGRESYON YOK**
Mantık birebir korundu: `allChecked` başlangıçta `true`, `#view-genel-bakis input[type="checkbox"]` üçlüsünü çevirir, metin `Tümünü Kaldır/Tümünü Seç` arasında değişir (app.js:464-473 ≡ eski:240-251). HTML'deki üç kutu da varsayılan `checked` → başlangıç durumu tutarlı.

### (g) `init*` fonksiyonlarının DOMContentLoaded'da çağrılması — **REGRESYON YOK; tam**
Yeni `DOMContentLoaded` (app.js:303-321) şu 14 çağrıyı yapıyor: `initConfirmModal`, `loadInitialPreferences`, `initOverviewControls`, `initQuickCleanControls`, `initBrowserControls`, `initDuplicateControls`, `initPhotosControls`, `initApplicationsControls`, `initStartupControls`, `initLiveSystemMetrics`, `initStatistics`, `initStatisticsView`, `initSystemMonitorControls`, `initSettingsControls`. Dosyada tanımlı başka bir `init*` yok → hepsi çağrılıyor. Kaldırılan `initModuleMockHandlers`'ın üç butonu (`qcScanBtn`, `browserScanBtn`, `sysMonitorRefreshBtn`) yeni init'lerde gerçek IPC handler'larına kavuşmuş.

### Ek regresyon kontrolleri
- **HTML id kaybı:** Eski HTML'deki 45 id'nin TAMAMI yeni HTML'de mevcut (79 id eklenmiş, hiçbiri silinmemiş; `comm` diff'i ile doğrulandı). Tekrarlı id yok.
- **Satır içi handler kaybı:** Her iki HTML'de de `onclick`/`onchange` yok; kaybedilecek inline handler bulunmuyor.
- **`window.MacCare` API'si:** `switchView` + `invokeTauri` korunmuş, `showResultMotion`/`showToast` eklenmiş (app.js:1626-1631).
- **`invokeTauri` davranış değişikliği:** `undefined` → `{ok:true}` normalizasyonu eklendi (app.js:41-47). Bu, `()` döndüren komutlar için eklenmiş görünüyorsa da JSON `null` üretemez `undefined`'ı — bkz. P1-1.

**Regresyon sonucu: (a)-(g) maddelerinin tamamında regresyon bulunamadı; iki eski hata (KPI snake_case, ölçüm alan adları) düzeltilmiş.**

---

## 2. KAPSAMA DENETİMİ (handler var mı?)

### Handler'I OLANLAR
| Hedef | Bağlanış yeri |
|---|---|
| quickScanBtn | app.js:423 (click) |
| selectAllBtn | app.js:467 (click) |
| cleanBtn | app.js:477 (click + onay modalı) |
| qcScanBtn / qcCleanBtn | app.js:574 / 644 |
| trashMeasureBtn / trashOpenBtn | app.js:531 / 554 |
| browserScanBtn / browserCleanBtn | app.js:698 / 768 |
| dupSelectFolderBtn / dupCleanBtn | app.js:957 / 981 |
| ~/Downloads, ~/Documents, ~/Desktop konum çipleri (id'siz) | app.js:968-978 (`#view-cift-dosyalar .flex-wrap button`, HTML 941-946'daki tek `.flex-wrap` konteynerine denk geliyor) |
| photosScanBtn | app.js:1048 |
| appsScanBtn | app.js:1091 |
| Dinamik "Kaldır" butonları | render sonrası `.app-uninstall-btn` ile app.js:1146-1186 |
| startupScanBtn + dinamik "Finder'da Göster" | app.js:1204 / 1250 |
| sysMonitorRefreshBtn | app.js:1387 |
| statsRefreshBtn / statsRangeAll / statsRange30 | app.js:1560 / 1529 / 1544 |
| settingsSaveBtn | app.js:1591 |
| prefReduceMotion | app.js:1585 (change) |
| modalConfirmBtn / modalCancelBtn + backdrop + ESC | app.js:240-253 |
| appSearchInput (buton değil, tamamlık) | app.js:1190 (input) |
| RAM Purge butonu (Sistem İzleme) | bilinçli `disabled` (HTML 1309) — kapsama gerekmez |

### DOLAYLI KAPSAMDA OLANLAR (kendi listener'ı yok; bir üst akışta okunuyorlar)
- `qcCheckCaches`, `qcCheckLogs`, `qcCheckDev` — `qcCleanBtn` akışında `?.checked` ile okunuyor (app.js:546-548). İşaret kutusu oldukları için doğrudan click handler'ı gerekmiyor; işlevsellikleri `perform_quick_clean` kategorilerine akıyor.
- `protectSafariCookies`, `protectChromeCookies`, `protectFirefoxCookies` ve `safari/chrome/firefoxCheck{Cache,History}` — `browserCleanBtn`, `#view-tarayici-temizligi input[type="checkbox"]:checked` + `data-browser`/`data-category` öznitelikleriyle okuyor (app.js:769-784; HTML'de 9 kutunun tamamında bu öznitelikler mevcut, kategori adları `Cache/Cookies/History` backend `category_title` çıktılarıyla birebir). Dolaylı ama işlevsel.

### KAPSAMA DIŞI (handler'I OLMAYANLAR)
1. **`deepScanBtn`** (Genel Bakış hero, HTML:343) — app.js'te hiç geçmiyor; click sonucu hiçbir şey olmaz. Eski app.js'te de handler'ı yoktu → regresyon değil, iki sürümde de ölü buton.
2. **"Tümü (34)" / "Kullanıcı (22)" / "Sistem (12)" çipleri** (Uygulamalar ekranı, id'siz; HTML:1078-1080) — `initApplicationsControls` bu butonlara dokunmuyor; filtre davranışı yok. Ayrıca backend yalnız `~/Applications`'ı taradığından (apps.rs:172-175) "Sistem" sayısı kurgusaldır.
3. **Statik demo "Kaldır" butonları** (Slack.app / Docker Desktop.app satırları, HTML:1095, 1105) — `.app-uninstall-btn` sınıfı taşımadıkları için bağlı değiller; tarama yapılana kadar tıklanabilir ama etkisiz butonlardır (tarama sonrası `innerHTML` ile dinamik liste bunların yerini alır).
4. **Ayarlar ekranındaki tema radyoları ve id'siz işaret kutuları** ("Karanlık Mod", "Robot Maskot Canlandırmaları", "Canlı Gösterge Titreşimleri", "30 günden eski indirilenler", "500 MB büyük dosya", "İstatistikleri yerel sakla") — yalnızca `prefReduceMotion` bağlı; diğerleri kaydetme akışına hiç okunmuyor (bkz. P2-3).

---

## 3. ALAN ADI DOĞRULAMASI (app.js ↔ src/tauri_commands/*.rs)

Tüm komutlar `src/main.rs:28-49`'da kayıtlı; app.js'te çağrılan 19 komutun tamamı mevcut. JS erişimleri tek tek DTO'larla eşleştirildi:

| Komut | JS erişimi (app.js) | Rust DTO | Sonuç |
|---|---|---|---|
| get_system_metrics | `cpuPercent`/`ramUsedGb`/`ramTotalGb`/`diskUsedGb`/`diskTotalGb` (+snake yedek) | SystemMetricsDto (quick.rs:30-36) | ✅ |
| start_quick_scan | `totalItems`/`totalBytes`/`categories[].{category,itemCount,totalBytes}` | QuickScanResultDto/CategoryScanDto (quick.rs:38-53) | ✅ |
| perform_quick_clean | `movedCount`/`freedBytes`; istek `categories: String[]` | CleanReportDto (quick.rs:55-63) | ✅ |
| get_statistics | `cleanedGigabytes`/`taskCount`/`history[].{operation,category,bytes,timestamp}` | StatsDto/HistoryItemDto (quick.rs:65-80) | ✅ (timestamp unix-sn; JS `*1000` ile doğru) |
| scan_browser / clean_browser | `entries[].{browser,profile,category,path,sizeBytes,lockedHint}`; istek `selection[].{browser,profile,category,path}` | BrowserScanDto/BrowserEntryDto/BrowserSelectionDto (browser.rs:17-43) | ✅ |
| scan_duplicates | `stateId`/`groups[].{keep,files[].{path,sizeBytes}}` | DuplicateScanDto/DuplicateGroupDto/DuplicateFileDto (folders.rs:23-45) | ✅ |
| clean_duplicates | istek `{stateId, groups[].{groupIndex,keepIndex,removeIndexes}}` | DuplicateCleanSelection camelCase Deserialize (folders.rs:47-53) | ✅ |
| scan_photos | `photos[].{path,sizeBytes,blurry}`/`similarGroups` | PhotoScanDto/PhotoDto (folders.rs:63-82) | ✅ |
| scan_apps | `apps[].{name,path,sizeBytes}` | AppScanDto/AppDto (apps.rs:15-30) | ✅ |
| uninstall_apps | `movedCount`/`freedBytes`; istek `selection: String[]` | AppCleanReportDto (apps.rs:32-39) | ✅ |
| scan_startup | `items[].{label,kind,path}` | StartupScanDto (system.rs:18-23) | ✅ |
| get_trash_size | `bytes` | TrashSizeDto (system.rs:25-29) | ✅ |
| open_in_finder | `ok` | FinderOpenDto (system.rs:31-35) | ✅ |
| get_battery | `levelPercent`/`cycleCount`/`healthPercent`/`temperatureC` (+snake yedek) | BatteryDto (system.rs:37-44) | ✅ |
| get_system_info | `model`/`processor`/`memoryBytes` | SystemInfoDto (system.rs:46-52) | ✅ |
| get_preferences / save_preferences | `reduceMotion`/`protectedCookieDomains`; istek gövdesi 11 alanın tamamı | PreferencesDto (prefs.rs:10-24) | ✅ (değerler `Preferences::validate` sınırları içinde) |

**Uydurma alan erişimi YOK.** Tüm okumalar camelCase-öncelikli + snake_case-yedekli desenle DTO'da karşılığı olan alanları kullanıyor. Tek ters eşleşme alan düzeyinde değil, dönüş tipi düzeyinde: `save_preferences` başarıda `()` → JSON `null` döner (bkz. P1-1).

---

## 4. İD BÜTÜNLÜĞÜ

app.js'te `getElementById` ile aranan **84 farklı id**'nin **83'ü** index.html'de mevcut. `view-*` panları `pane.id === \`view-${viewId}\`` şablonuyla eşleşiyor; 10 view'in tamamı HTML'de var.

- **`toastContainer`** app.js:94 ve 157'de aranıyor ama HTML'de yok → **P0 değil**: `getElementById('toastRoot') || getElementById('toastContainer')` zincirinin birincisi (`toastRoot`, HTML:1557) her zaman bulunduğundan null-pointer oluşmaz; ikinci dal ölü koddur (P2-8).
- **Başka null-pointer riski yok.** Tüm `getElementById` sonuçları kullanılmadan önce `if (...)` ile korunmuş; dinamik render'lar (`dup-group-item`, `app-uninstall-btn`, `startup-reveal-btn`, `.browser-size-label`, `.browser-locked-badge`, fotoğraf kartları) hedef sınıf/yapıları yeni HTML'de üretiyor veya içeriyor.
- HTML'de var ama app.js'te kullanılmayan (zararsız ölü) id'ler: `kpi3_val`, `targetBrowser`, `targetDownloads`, `deepScanBtn`, `protect*Cookies`/`*Check*` (dolaylı akış dışı doğrudan kullanım yok), `qcCard*`, `qcDevStatusBadge`, `sidebarNav`, `statsHistoryTable`, `sys*Card`, `sysCpuSub`, `batteryCard`, `browser*Card`, `modalContent`, `trashCard`, `tailwind-config`.

---

## 5. BULGU LİSTESİ

### P0 — Yok
Null-pointer, uydurma alan veya veri kaybı riski taşıyan bulgu bulunamadı.

### P1 — Kullanıcıya görünür yanlış davranış (4 adet)
1. **"Ayarları Kaydet" başarılı kayıtta hata bildirir.** `save_preferences` başarıda `()` döndürür → Tauri IPC JSON `null` iletir. `invokeTauri` yalnız `res === undefined` için `{ok:true}` üretir (app.js:42-46); `null !== undefined` olduğundan `null` döner ve `if (res)` (app.js:1615) yanlış olur → başarılı kayıt sonrası "Bağlantı yok: bu eylem uygulama penceresinde çalışır" hata toast'u. Backend `Err` (doğrulama hatası) ile başarı bu yüzden JS tarafında ayrılamaz. (Not: eski sürümde `settingsSaveBtn` handler'ı hiç yoktu → yeni işlevin kusuru, regresyon değil.)
2. **Çift dosya konum çipleri hiç çalışmaz.** Çipler `runDuplicateScan('Downloads'|'Documents'|'Desktop')` ile **göreli** dizin adı gönderiyor (app.js:968-978). Rust tarafı `PathBuf::from("Downloads")` → `SelectedRoot::open` → `open_verified_home` göreli yolu `"home directory must be absolute"` ile reddediyor (scanner/mod.rs:76-79) → her çip tıklaması backend `Err` → JS "Bağlantı yok" toast'u. Doğru davranış mutlak `~/...` yolu (veya backend'de home'a çözüm) gerektirir.
3. **Klasör seçici iptali tüm-ev taraması başlatır.** `pick_folder` iptalde `null` döner; app.js:959-964 yalnız `!window.__TAURI__` durumunda durur. Tauri penceresinde kullanıcı iptal ederse `runDuplicateScan(null)` çalışır → backend `folder: None` → **ev dizininin tamamı** çift dosya için taranır (folders.rs:390-398: boş değil `home.clone()`; docstring'deki "~/Downloads varsayılan" yalnız iç fonksiyondaki boş-yol dalında geçerli). İptal, istenmeyen uzun taramaya dönüşür.
4. **Çöp Sepeti "Finder'da Aç" muhtemelen hep başarısız.** app.js:559 `open_in_finder`'a `'~/.Trash'` **literal** yolu gönderiyor; Rust `open -R ~/.Trash`'ı kabuk olmadan çalıştırdığından (system.rs:74-84) tilde genişletilmez, yol CWD'ye göre çözümlenir → büyük olasılıkla `ok:false` → "Finder açılamadı" hatası. Mutlak yol gerekir. (Başlangıç ekranındaki "Finder'da Göster" butonları backend'den gelen mutlak yolları kullandığından sağlam.)

### P2 — Kapsama/kalite eksikleri (sıralı)
1. `deepScanBtn` kapsama dışı — iki sürümde de handler yok; görünürlüğü yüksek, ölü bir ana eylem butonu.
2. Genel Bakış `cleanBtn` kategorileri statik; `targetBrowser`/`targetDownloads` işaret kutuları ve "Tarayıcı Geçmişi & Çerezler", "İndirilen Eski Dosyalar" satırları temizlik kapsamını etkilemiyor (backend zaten `BrowserCookies`/`BrowserHistory` dışında bu kavramları desteklemiyor) — dekoratif işaret kutuları.
3. Ayarlar ekranı büyük ölçüde dekoratif: tema radyoları ve id'siz kutular kaydetme akışına okunmuyor; `save_preferences` gövdesi sabit değerler ve `appearance: 'Light'` ile kuruluyor (app.js:1596-1609) → "Karanlık Mod" seçimi asla kalıcı olmaz; `keepLocalStatistics` her kayıtta `true` yazılır.
4. "Tümü/Kullanıcı/Sistem" çipleri kapsama dışı; ayrıca backend yalnız `~/Applications` taradığından "Sistem (12)" içeriği temsili değil.
5. `invokeTauri`, IPC-bulunamadı ile backend `Err(...)` ayrımı yapamıyor: "Bağlantı yok" mesajı, tarama yapılmadan temizlik (backend: "Önce tarama yapılmalıdır") gibi senaryolarda da gösteriliyor — yanıltıcı neden bildirimi (eski sürümdeki koşulsuz sahte başarıdan iyidir, ama doğru mesaj değil).
6. Statik demo "Kaldır" butonları (Slack/Docker) handler'sız; ilk taramaya kadar ölü tıklanabilir öğe olarak duruyor.
7. SSD çok segmentli çubuğunda yalnız ilk segment (`.bg-primary-container`) güncelleniyor; diğer iki segment eski genişliklerinde kalıyor → güncelleme sonrası toplam taşabilir/görsel tutarsızlık (eski sürümden taşıma).
8. `toastContainer` ölü fallback dalı (bkz. Bölüm 4).
9. Başlangıçta yinelenen IPC çağrıları: `get_statistics` iki kez (`initStatistics` + `initStatisticsView→fetchStatisticsDetailed`), `get_preferences` iki kez (`loadInitialPreferences` + `initSettingsControls`).
10. `scan_photos` her zaman `folder: null` gönderiyor (app.js:1053) → backend tüm ev dizinini dolaşır; fotoğraf taraması beklenmedik biçimde ağır olabilir (docstring'teki "~/Downloads varsayılan" davranışına ulaşmaz).
11. `showConfirmModal` modal DOM'u yoksa `resolve(true)` ile **fail-open** davranır (app.js:190) — mevcut HTML'de modal mevcut olduğundan pratik risk yok, fakat dayanıklılık açısından not edilir.
12. Ölü id'ler (Bölüm 4 listesi) ve hiç güncellenmeyen `qcDevStatusBadge` — temizlik niteliğinde.

---

## 6. GENEL HÜKÜM

**Regresyon: YOK.** Görevle istenen (a)-(g) davranışlarının tamamı yeni sürümde ya birebir korunmuş ya da düzeltilmiştir; eski sürümde arka uca karşı zaten bozuk olan iki nokta (KPI snake_case okuma, ölçüm alan adları) yeni çift-okuma deseniyle onarılmıştır. Hiçbir id kaybolmamış, boş inline handler yok, tüm `init*` fonksiyonları DOMContentLoaded'a bağlı.

**Kapsama:** Denetim listesindeki 30+ hedefin 26'sı doğrudan ya da dolaylı handler kapsamında; **kapsama dışı dört grup** var: `deepScanBtn`, Tümü/Kullanıcı/Sistem çipleri, statik demo Kaldır butonları ve Ayarlar'daki id'siz tercihler. Bunların hiçbiri eski sürümde çalışan bir davranışın kaybı değildir.

**Hüküm: KOŞULLU GEÇER — P1'ler düzeltilmeden özellik tamamlanmış sayılmamalı.** Dört P1'in üçü (konum çipleri, klasör-iptal akışı, `~/.Trash`) bu güncellemeyle eklenen yeni işlevlerin kusurları; dördüncüsü (kayıt başarı algısı) kullanıcıya yanlış geri bildirim veriyor. Olumlu yön: güvenlik modeli korunmuş — tüm yıkıcı eylemler onay modalı + macOS Çöp Sepeti hattından geçiyor, uydurma alan erişimi ve null-pointer yok; P1'lerin hiçbiri veri kaybı/yanlış silme riski taşımıyor, yalnızca özellik çalışmıyorluğu ve yanlış geri bildirim üretiyor.

**Önerilen düzeltme önceliği:** P1-2 (çipler mutlak yol alsın) → P1-1 (`invokeTauri` null-success normalizasyonu veya `save_preferences`'un `FinderOpenDto` benzeri `{ok:true}` döndürmesi) → P1-3 (iptal ≠ varsayılan tarama) → P1-4 (mutlak `.Trash` yolu) → P2-1/P2-3 (ölü buton/ayar kapsamı).
