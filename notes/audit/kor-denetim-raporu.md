# Kor Denetim Raporu — FE Güncelleme 2 & 3 (ui/app.js + ui/index.html)

- **Tarih:** 2026-10-14
- **Denetçi:** Bağımsız (kör) kod denetçisi — bu repoda önce çalışma geçmişi yoktur.
- **Kapsam:** `notes/session-logs/2026-10-14-fe-yonlendirmeleri.md` içindeki **GÜNCELLEME 2** (5 parite özelliği) ve **GÜNCELLEME 3** (başarı/başarısız motion sistemi) implementasyonunun `ui/app.js` (1632 satır) ve `ui/index.html` (1562 satır) üzerinde doğrulanması; ek olarak genel kod kalitesi taraması ve sağlanan canlı gözlem verisinin yorumlanması.
- **Yöntem:** Satır satır statik okuma; `src/main.rs` + `src/tauri_commands/*.rs` kontrat çapraz kontrolü; `node --check`; otomatik id/invoke çıkarma; belirsiz butonlar için bağımsız canlı tarayıcı testi (localhost:8791 üzerinden web önizleme, Tauri yok → `invokeTauri` null döner) ve `open -R` tilde davranışının komut satırında doğrulanması.
- **Dokümantasyona dokunuldu mu:** Hayır — yalnızca bu rapor dosyası yazıldı.

---

## 1. Gereksinim Karşılama Tablosu

### GÜNCELLEME 2 — Kalan CCleaner parite boşlukları (5 özellik)

| # | Özellik | Durum | Kanıt (dosya + satır) |
|---|---|---|---|
| 1 | Başlangıç envanteri ekranı: "Tara" → `scan_startup()` → salt-okunur liste (label/kind/path) + satır başına Finder'da göster | **VAR** | `index.html:1129` `startupScanBtn`; `:1152` `startupCountBadge`; `:1154` `startupListContainer` (aria-live); salt-okunur bilgi kutusu `:1136-1143` (Sistem Ayarları yönlendirmesi). `app.js:1197-1270` `initStartupControls` → `scan_startup` çağrısı `:1209`; satır render (label/kind/path) `:1234-1248`; her satırda Finder'da Göster butonu `:1250-1266`. Aç/kapa veya kaldırma YOK (salt-okunur ✓). |
| 2 | İstatistik: "Son 30 Gün / Tüm Zamanlar" çipleri + `get_statistics().history` kırılımı + eşdeğerlik kartı (1 foto=3,5 MB, 1 dk=100 MB) | **VAR** | `index.html:1345` `statsRangeAll`, `:1348` `statsRange30`, `:1352` `statsFilterSummary`; kırılım kartı `:1385-1398` (`statsBreakdown`, `statsBreakdownTotal`); eşdeğerlik kartı `:1371-1382` (`statsEquivalence`, aria-live). `app.js:1524-1564` `initStatisticsView` (çip geçişi + aktif stil); `:1398-1504` `updateStatisticsUI` — 30 gün filtresi `:1401-1406`, kategori kırılımı `:1448-1482`, eşdeğerlik `:1435-1440` (`3.5*1024*1024` ve `100*1024*1024` sabitleriyle). |
| 3 | Tarayıcı: 9 sahte switch → gerçek checkbox; çerez uyarısında `get_preferences().protectedCookieDomains` | **VAR** | `index.html:797/807/817` (Safari), `:840/850/860` (Chrome), `:883/893/903` (Firefox) — 9 adet gerçek `input[type=checkbox]`, `data-browser` + `data-category` nitelikli; çerez checkbox'ları varsayılan seçili değil ✓. `app.js:769-784` seçimleri `data-browser`/`data-category`'den okur; `:786-795` Cookies seçiliyse `get_preferences()` → `protectedCookieDomains.length` sayısıyla uyarı metni kurar; `:799-806` onay modalına `warningText` olarak taşır. |
| 4 | Geliştirme artıkları + Çöp kutusu kartı (Hızlı Temizlik ekranına) | **VAR (kısmen kusurlu — bkz. P0-1)** | `index.html:659-674` Geliştirme Artıkları kartı (`qcCheckDev`, `qcDevSize/Count`); `:677-689` `qcDevInfoCard`; `:691-720` Çöp Sepeti kartı (`trashMeasureBtn`, `trashOpenBtn`, `trashSizeDisplay`; boşaltma butonu YOK ✓, "kalıcı silme yapmaz" notu `:707`). `app.js:614,626-637` Development kategorisi tarma sonrası doldurulur; `:530-551` `get_trash_size`; `:553-571` `open_in_finder('~/.Trash')` — tilde yolu gerçek uygulamada başarısız (P0-1). |
| 5 | Pil + Sistem Bilgisi kartları (Sistem İzleme): `get_battery()`, `get_system_info()`, null alan → "Desteklenmiyor" | **VAR** | `index.html:1250-1278` Pil kartı (`batteryLevel/Cycles/Health/Temp`, `batteryStatusBadge`); `:1281-1313` Sistem Bilgisi kartı (`sysInfoModel/Cpu/Ram`); `:1303-1312` RAM Purge butonu bilinçli olarak disabled + "Desteklenmiyor" (backend RED kararına uygun ✓). `app.js:1275-1382` `refreshSystemMonitorTelemetry` — `get_battery`/`get_system_info` `:1281-1285`; null/None alanlar → "Desteklenmiyor" `:1339-1361`. |

### GÜNCELLEME 3 — Başarı/Başarısızlık Motion Sistemi

| Madde | Durum | Kanıt (dosya + satır) |
|---|---|---|
| `@keyframes popIn` (scale 0.8→1, 240 ms ease-out) | **VAR** | `index.html:45-54` keyframes; `:85-87` `.animate-pop-in { animation: popIn 240ms ease-out forwards; }` |
| `@keyframes shake` (±6 px, 3 salınım) | **VAR** | `index.html:55-74` (±6px, 6 yön değişimi = 3 tam salınım); `:88-90` `.animate-shake` 540 ms (≈180 ms/salınım). Specin "Tailwind config'e" notuna karşın `<style>` bloğunda tanımlı — işlevsel olarak eşdeğer. |
| Toast kökü (sağ alt) | **VAR** | `index.html:1556-1557` `#toastRoot` (fixed bottom-6 right-6, `aria-live="polite"`); `app.js:94` tarafından kullanılır; `toastIn` keyframes `index.html:75-84`. |
| `showResultMotion(el, ok, message)` ortak yardımcı | **VAR** | `app.js:86-146`. Başarı: `#4ECDC4` kenar `:97`, `check_circle` popIn `:98/:102/:108`, `role="status"` + `aria-live="polite"` `:105-106`. Hata: `#FF6B6B` kenar `:97`, `error` shake `:99/:102`, `role="alert"` `:105`. Tetikleyen butonda ikon popIn `:121-136` / buton shake `:137-144`. |
| Tüm aksiyon butonlarına bağlanma | **BÜYÜK ÖLÇÜDE VAR — 1 istisna** | Bağlı ve motion veren: quickScanBtn `:457`, cleanBtn `:504/508`, qcScanBtn `:639`, qcCleanBtn `:680`, trashMeasureBtn `:549`, trashOpenBtn `:564-568`, browserScanBtn `:763`, browserCleanBtn `:846`, dupSelectFolderBtn `:880/887`, dupCleanBtn `:1028/1034`, photosScanBtn `:1076`, appsScanBtn `:1107`, dinamik Kaldır butonları `:1177/1183`, startupScanBtn `:1230/1268`, satır Finder butonları `:1259-1263`, sysMonitorRefreshBtn `:1380`, statsRefreshBtn `:1520`, settingsSaveBtn `:1617/1619`. **İstisna:** `deepScanBtn` (`index.html:343`) — hiç handler yok (P1-3). |
| IPC-null'da asla sahte başarı; "Bağlantı yok" uyarısı | **VAR** | `app.js:38-52` `invokeTauri` köprü yoksa `null` döner; `:87-91` `showResultMotion` içinde `!window.__TAURI__` → zorla `ok=false` + "Bağlantı yok: bu eylem uygulama penceresinde çalışır". Tüm çağrı yerlerinde `if (!res) → hata` dalı var (ör. `:458-460, 507-509, 588-593, 673-676, 707-710, 839-842, 879-882, 1057-1060, 1100-1103, 1213-1219, 1292-1295, 1513-1516, 1618-1620`). Canlı doğrulandı: qcCleanBtn onayından sonra hata toastı çıkar, sahte başarı yok. |
| Yükleniyor: `animate-spin` korunur | **VAR** | Tüm handler'lar bekleme durumunda spin ikonu kurar (ör. `:426, 489, 577, 701, 833, 873, 1051, 1094, 1207, 1278, 1594`). |
| `reduceMotion` tercihine saygı (kapalıysa animasyonsuz, yalnız renk+metin) | **VAR** | `app.js:33` ilk değer `prefers-reduced-motion`'dan; `:336-339` ve `:1576-1582` tercihten (`prefs.reduceMotion`) güncellenir; `:1584-1588` checkbox anlık günceller; animasyon sınıfları `cachedReduceMotion` ile atlanır: toast `:101-102`, ikon popIn `:127-135`, buton shake `:138-143`, showToast `:160`. Kaydetmede de yazılır `:1598`. |

**GÜNCELLEME 2 özeti: 5/5 özellik kodda mevcut (1'inde çalışma zamanı kusuru, bkz. P0-1). GÜNCELLEME 3 özeti: 8/8 madde mevcut; "tüm butonlar" maddesinde tek istisna `deepScanBtn`.**

---

## 2. Kod Kalitesi Bulguları

### 2.1 Sözdizimi
`node --check ui/app.js` → **GEÇTİ** (hata yok).

### 2.2 invokeTauri ↔ main.rs çapraz kontrol
`app.js` içinde 19 farklı komut çağrılıyor; **19'u da** `src/main.rs:28-49` `generate_handler!` listesinde kayıtlı:
`get_preferences, get_statistics, get_system_metrics, start_quick_scan, perform_quick_clean, get_trash_size, open_in_finder, scan_browser, clean_browser, scan_duplicates, clean_duplicates, pick_folder, scan_photos, scan_apps, uninstall_apps, scan_startup, get_battery, get_system_info, save_preferences`.
Ters yönden: `clean_photos` main.rs'te kayıtlı (`src/main.rs:38`) ama FE **hiç çağırmıyor** — fotoğraf temizleme akışı entirely eksik (P1-4). Argeman adları da doğru: `save_preferences` Rust parametresi `preferences` (`prefs.rs:92`) ↔ FE `{ preferences: updatedPrefs }` (`app.js:1611`); `clean_duplicates` `state_id/groups` ↔ FE `{ stateId, groups }` (`app.js:1020-1023`); `clean_browser(selection)` ↔ FE `{ selection }` (`app.js:835`).

### 2.3 HTML id analizi
- 124 id tanımlı, **çift id yok**.
- `app.js`'in `getElementById` ile refere ettiği 84 id'den yalnızca `toastContainer` HTML'de yok — ancak yalnız `toastRoot || toastContainer` yedek zincirinde kullanılıyor (`app.js:94, 157`), null-deref riski yok.
- HTML'de tanımlı ama JS'te hiç referans verilmeyen ( işlevsiz/bağlanmamış) elemanlar: `deepScanBtn` (343), uygulama filtre çipleri `Tümü/Kullanıcı/Sistem` (1078-1080, id'siz ve data-filter'sız), tema radio'ları (1456/1460, value/id'siz), `qcDevStatusBadge` (685), `kpi3_val` (401), `targetBrowser`/`targetDownloads` satırları (450/471).

### 2.4 Canlı gözlem verisinin (Bölüm C) yorumlanması
Web önizlemede (Tauri yok) bağımsız canlı testler yapıldı (localhost sunumu + gerçek tarayıcı; tıklama sonrası modal/toast durumu incelendi):

| Gözlenen | Gözlem sonucu | Denetçinin canlı bulgusu ve yorumu |
|---|---|---|
| cleanBtn | "yanıt yok" | **YANLIŞ ALGI — buton çalışıyor.** Tık, neo-brutalist onay modalını açıyor (canlı test: modal görünür, başlık "Hızlı Temizliği Onaylayın"). Gözlemci modalı "yanıt" saymamış; onaylanırsa IPC-null hata toastı gelir (doğru davranış). |
| browserCleanBtn | "yanıt yok" | **YANLIŞ ALGI — çalışıyor.** Modal açılıyor ("Tarayıcı Temizliğini Onaylayın"); onay sonrası hata toastı. |
| dupSelectFolderBtn | "yanıt yok" | **YANLIŞ ALGI — çalışıyor.** Canlı testte 3,5 sn'lik "Bağlantı yok..." hata toastı sağ altta göründü; gözlemci geçici toastı kaçırmış. |
| çift-dosyalar konum çipleri | "yanıt yok" | **Kısmen yanlış algı.** Canlı testte toast çıkıyor (3 çip de bağlı, `app.js:968-978`); ancak IPC'li gerçek uygulamada çipler göreli klasör adı gönderdiği için **gerçekten bozuk** (P1-2). |
| deepScanBtn | "yanıt yok + disabled değil" | **DOĞRULANDI — ölü buton.** Ne modal ne toast; `app.js`'te hiç handler yok (P1-3). |
| uygulamalar filtre çipleri | "yanıt yok" | **DOĞRULANDI — ölü.** Handler yok (P1-5). |
| uygulamalar statik "Kaldır" butonları | "yanıt yok" | **DOĞRULANDI — ölü (tasarım gereği kısmi).** Slack/Docker mock satırlarındaki butonlar handler'sız; yalnız tarama sonrası render edilen dinamik butonlar çalışır (`app.js:1146-1186`). Mock satırlar P2-7. |
| qcCleanBtn, dupCleanBtn | "toast var" | Doğrulandı: modal → onay → IPC-null hata toastı (G3 gereği sahte başarı yok ✓). |
| appsScan/photosScan/startupScan/settingsSave/trashMeasure/trashOpen/statsRefresh/statsRange30/qcScan/browserScan/sysMonitorRefresh/quickScan | "yanıt var" | Tutarlı: hepsi IPC-null'da hata toastı/inline hata veriyor; `statsRange30` filtre metnini değiştiriyor. |

Sonuç: gözlem listesindeki 5 "yanıt yok"'tan 3'ü aslında çalışan (modal/toast) geri bildirimdir; 2'si (deepScanBtn, filtre çipleri) gerçekten ölü.

### 2.5 Diğer kalite bulguları
- **Hata iletişimi sistemik kusuru:** `invokeTauri` catch bloğu backend `Err(String)` mesajını `console.warn`'e gömer ve `null` döner (`app.js:48-51`). Kullanıcı, backend'in gerçek hata metinlerini ("Önce tarama yapılmalıdır" `quick.rs:199`; "Tarama durumu bulunamadı" `folders.rs:207`; "Önce tarayıcı taraması gerekli" `browser.rs:111-113`) asla görmez; hepsi "Bağlantı yok" olarak sunulur (P1-6).
- **`save_preferences` başarı dönüşü:** Rust tarafı `Result<(), String>` döner (`prefs.rs:92-95`); Tauri IPC'si birim tipi JSON `null` olarak getirir. `invokeTauri` yalnızca `undefined`'ı `{ok:true}`'ya sarar (`app.js:42, 46`) — `null` olduğu için başarı durumu `if (res)` tarafından hata dalına düşebilir (`app.js:1615-1620`): paket uygulamada kaydetme başarılı olsa bile "Bağlantı yok" hatası gösterme riski (P1-7).
- **Etiket kayması:** `sysMonitorRefreshBtn` HTML'de "Yenile" (`index.html:1182`) ama handler bitince butona "Verileri Güncelle" yazar (`app.js:1289`) — ilk yenilemeden sonra etiket değişir (P2-2).
- **Ölü eşleme sözlüğü:** istatistik kırılımındaki `categoryNames` İngilizce anahtarlar kullanır (`app.js:1461-1469`: 'Cache', 'Log'...); backend Türkçe başlık gönderir (`src/persistence.rs:117-128`: "Önbellek", "Günlük"...). Eşleşme hiçbir zaman tutmaz; fallback ham Türkçe başlığı gösterdiğinden ekran yine doğrudur, ancak sözlük ölü koddur ve "Sistem Günlükleri" gibi amaçlanan etiketler hiç görünmez (P2-3).
- **XSS hijyeni iyi:** tüm dinamik `innerHTML` girişlerinde `escapeHtml`/`escapeAttr` kullanılmış (`app.js:208, 908-949, 1129-1141, 1238-1247, 1495-1497`); onay modalı `textContent` ile doldurulur (`:192-195`).
- **Onay-modalı disiplini iyi:** tüm yıkıcı aksiyonlar (temizle/kaldır/çöp) ayrı onay diyaloğundan geçer; Vazgeç varsayılan odak (`:217`), ESC ve arka-plan tıklaması kapatır (`:243-253`) — AGENTS.md güvenlik kurallarıyla uyumlu.
- **Genel Bakış tarama sonucu yanıltıcı:** `start_quick_scan` toplamını (Caches+Logs+Development hepsi) yalnız "Sistem & Uygulama Önbelleği" satırına yazar (`app.js:437-443`); Browser/İndirilenler satırları güncellenmez.
- **Ayarlar ekranı büyük ölçüde dekoralatif:** yalnız `prefReduceMotion` gerçek; kaydetme diğer tüm tercihleri hardcoded değerlerle yazar (`app.js:1596-1609`: `quickCleanAgeDays:30`, `appearance:'Light'`, `keepLocalStatistics:true`...). Tema radio'ları ve 4 statik checkbox bağlanmamış; `protectedCookieDomains` yalnızkorunur, düzenlenemez.

---

## 3. Hata Listesi (P0 / P1 / P2)

### P0 — Çalışmıyor / Kritik

| # | Bulgu | Kanıt | Beklenen | Düzeltme (tek cümle) |
|---|---|---|---|---|
| P0-1 | Çöp Sepeti "Finder'da Aç" butonu paket uygulamada **her zaman başarısız**: FE `'~/.Trash'` gönderiyor, backend bunu kabuk olmadan `open -R`'ye veriyor; macOS `open` tildeyi genişletmez (canlı doğrulandı: `open -R '~/.Trash'` → "~/…/~/.Trash does not exist", çıkış 1) | `app.js:559` (`invokeTauri('open_in_finder', { path: '~/.Trash' })`); `src/system.rs:74-84` (argüman olduğu gibi `open -R`'ye gider); canlı `open -R` testi | Finder'da Çöp Sepeti açılmalı ve `res.ok → başarı toastı` gösterilmeli | Backend `open_in_finder`'ı (veya ayrı bir `open_trash` komutunu) `~` önekini `$HOME` ile genişletecek şekilde düzelt; FE aynı çağrıyı korur. |

### P1 — Eksik / Tutarsız

| # | Bulgu | Kanıt | Beklenen | Düzeltme (tek cümle) |
|---|---|---|---|---|
| P1-1 | Genel Bakış `cleanBtn` sabit `['Caches','Logs','Development']` gönderir; ekrandaki 3 kategori checkbox'ının (`targetCache/targetBrowser/targetDownloads`) seçimi okunmaz, `data-category` bile yoktur; "Tarayıcı Geçmişi & Çerezler" satırı işaretli olsa da tarayıcı verisine dokunulmaz, Development her zaman zorla temizlenir | `app.js:491-493` (sabit liste); `index.html:431, 452, 473` (data-category'siz checkbox'lar) | Temizlik, kullanıcının işaretlediği kategorilere göre yapılmalı | Genel Bakış checkbox'larına anlamlı `data-category` ekleyip `cleanBtn`'yi Hızlı Temizlik'teki gibi seçili kategorilerden kuran listeyi gönderen yapıya çevir (tarayıcı satırı için tarayıcı ekranına yönlendirme metni koy). |
| P1-2 | Çift Dosyalar hızlı konum çipleri backend'e **göreli** klasör adı ('Downloads'/'Documents'/'Desktop') gönderir; `PathBuf::from("Downloads")` süreç CWD'sine göre çözülür → gerçek uygulamada yanlış dizin/hata | `app.js:968-978` (chip metninden `folder='Downloads'` türetme); `src/tauri_commands/folders.rs:390-398` (boş değilse PathBuf'e aynen çevrilir) | Çipler `~/Downloads` vb. anlamlı hedefi tarayabilmeli | Backend'e `pick_folder`/state üzerinden home tabanlı mutlak yolu çözecek bir söz dizimi ekleyen (ör. "Downloads" → `home/Downloads` çözümleyen) küçük bir FE-BE anlaşması yap ve çipleri o şemayla çağır. |
| P1-3 | `deepScanBtn` ("Derin Analiz") tamamen ölü: handler yok, disabled değil — kullanıcıya işlevsiz vaat | `index.html:343-346`; `app.js`'te hiç referans yok (canlı test: ne modal ne toast) | Ya çalışan bir derin tarama akışı ya da butonun kaldırılması/gizlenmesi | Butonu şimdilik `disabled` + "Yakında" rozetiyle netleştir (veya Hızlı Temizlik ekranına yönlendir). |
| P1-4 | Fotoğraflar ekranında temizleme akışı hiç yok: `clean_photos` backend'de kayıtlı olmasına rağmen FE hiç çağırmıyor; HTML'de `photosCleanBtn`/fotoğraf listesi/önizleme alanı yok, tarama yalnızca 3 sayaç kartını kırılgan bir CSS seçiciyle günceller | `src/main.rs:38` (kayıtlı); `app.js:1044-1078` (yalnızca scan + sayaç); `index.html:1004-1049` (temizleme UI'ı yok); seçici `app.js:1069` | Agy Bölüm 2 Ekran 5: taranan fotoğraflar listelenmeli, seçilenler onayla Çöp Sepeti'ne taşınmalı | Agy'deki `photosList` + `photosCleanBtn` + `clean_photos(stateId, selection)` akımını (stateId'yi `scan_photos` çıktısından saklayarak) ekleyin. |
| P1-5 | Uygulamalar filtre çipleri (Tümü/Kullanıcı/Sistem) ölü: `data-filter` yok, handler yok; sayaçlar da sahte ("Tümü (34)") | `index.html:1078-1080` (canlı test: tıklama hiçbir etki yapmıyor); `app.js:1085-1192`'te filtre mantığı yok | Agy Bölüm 2 Ekran 6: çipler listeyi `path.startsWith('/System')`'e göre filtrelemeli | Çiplere `data-filter` verip `renderAppsList` içinde sistem/kullanıcı filtresi uygulayan ve aktif çip stilini yöneten listener'ları ekleyin. |
| P1-6 | Backend hata mesajları kayboluyor: `invokeTauri` tüm `Err(String)` reddi `null`'a çevirir → taramasız temizlik, tüketilmiş stateId, eşleşmeyen seçim gibi durumlar kullanıcıya yanlışlıkla "Bağlantı yok: … uygulama penceresinde çalışır" olarak sunulur (uygulama penceresindeyken bile) | `app.js:48-51` (catch → warn → null); ör. `quick.rs:199`, `folders.rs:206-208`, `browser.rs:108-113` hata stringleri | Gerçek hata metni hata toastında görünmeli | `invokeTauri`'yi hatayı `{ __error: err }` gibi işaretli bir değerle döndürecek şekilde değiştirip `showResultMotion(btn, false, hataMetni)` çağrılarında bu metni kullan. |
| P1-7 | `save_preferences` başarı dönüşü `()` → IPC `null` döner; `invokeTauri` yalnız `undefined`'ı `{ok:true}` yapar → başarılı kaydetme "Bağlantı yok" hata toastı gösterebilir | `app.js:40-47` (`res === undefined ? {ok:true} : res`); `src/tauri_commands/prefs.rs:92-95` (`Result<(), String>`); tüketim `app.js:1615-1620` | Kaydetme başarısı başarı toastı göstermeli | `invokeTauri`'de `res === undefined || res === null` durumunu başarı işaretiyle sar (veya `save_preferences`'i anlamlı bir `{ok:true}` DTO'su döndürecek şekilde backend'le uyumla). |
| P1-8 | `folder: null` kontrat uyumsuzluğu: dokümana göre null = `~/Downloads` (çift) / `~/Pictures` (foto) olması gerekirken backend null'u **tüm HOME** olarak tarar (`folders.rs:393-397` ve `:413-418` boş → `home`); FE fotoğraf taramasını hep `folder: null` ile çağırır ve `pick_folder` iptalinde de `runDuplicateScan(null)` ile home geneli tarama tetiklenir | `app.js:1053` (`scan_photos {folder:null}`); `app.js:957-964` (iptal → null ile tarama); `src/tauri_commands/folders.rs:390-398, 411-419` | Varsayılanlar dokümandaki gibi dar kapsamlı olmalı; iptal tarama başlatmamalı | Backend'de null/boş klasörleri `home/Downloads` ve `home/Pictures` varsayılanlarına çözümleyen düzeltmeyle birlikte FE'de `pick_folder` iptalinde (`picked === null`) taramayı hiç başlatmayan bir erken çıkış ekle. |

### P2 — Cilalama

| # | Bulgu | Kanıt | Düzeltme tarifi |
|---|---|---|---|
| P2-1 | Genel Bakış tarama toplamı yalnız "Önbellek" satırına yazılır; Browser/İndirilenler satırları mock kalır | `app.js:437-446` | Kategori bazlı değerleri ilgili satırlara yaz; scope dışı satırlar için "Bu ekranda temizlenmez" ibaresi ekle. |
| P2-2 | `sysMonitorRefreshBtn` etiketi ilk yenilemeden sonra "Yenile"den "Verileri Güncelle"ye kayar | `index.html:1182` vs `app.js:1287-1290` | Geri yüklemede hardcoded metin yerine kaydedilen `origHtml`'i kullan (diğer butonlardaki desen). |
| P2-3 | İstatistik kırılım sözlüğü İngilizce anahtarlı, backend Türkçe gönderiyor → sözlük ölü kod | `app.js:1461-1469`; `src/persistence.rs:117-128` | Anahtarları backendin gönderdiği Türkçe başlıklarla değiştir veya sözlüğü sil. |
| P2-4 | Ayarlar ekranı dekoralatif: tema radio'ları (value/id'siz) ve 4 checkbox bağlanmamış; kaydetme tüm tercihleri hardcoded yazar | `index.html:1454-1517`; `app.js:1596-1609` | Radio/checkbox'lara id-value verip kaydetmede UI'dan oku; `protectedCookieDomains` için basit düzenleme alanı ekle. |
| P2-5 | `pick_folder` iptali toast'tan sonra home taramasını tetikleme riski P1-8'in UX yarısı; ayrıca çift dosya clean sonrası otomatik yeniden tarama yok ve stateId tek kullanımlık olduğundan ikinci clean "Bağlantı yok" maskesiyle başarısız olur | `app.js:957-964, 1020-1036`; `folders.rs:114-119` (`take_state`) | Clean başarısından sonra `runDuplicateScan` ile listeyi tazele; iptalde erken çıkış ekle. |
| P2-6 | Statik mock veriler: KPI3 "98/100", kenar "Bu Ay +6.2 GB", sidebar "MacBook Pro M2 • 16 GB" (agy `get_system_info` ile doldurulmasını istemişti), `qcDevStatusBadge` hep "Tespit Edildi" | `index.html:359, 367, 401, 281, 685` | `get_system_info` ile sidebar'ı doldur; mock rozetleri gerçek veri gelene kadar nötr metne düşür. |
| P2-7 | Uygulamalar ekranındaki statik Slack/Docker mock satırları ve "Artık Veri: …" vaadi tarama öncesi kafa karıştırır ( AGENTS.md "uygulama artıkları" kapsam dışı) | `index.html:1086-1107, 1064` | Tarama öncesi boş-durum kartı göster; "artık veri" ibaresini kaldır. |
| P2-8 | Fotoğraf kartı güncellemesi kırılgan CSS seçiciye bağlı (`grid grid-cols-1 md:grid-cols-3 > div p` sıra bağımlı) | `app.js:1069-1074` | Kart metinlerine `photoSimilarCount` vb. id'ler verip doğrudan güncelle (agy zaten öyle öneriyordu). |

---

## 4. Genel Hüküm

**Prod'a hazır DEĞİL; temel sağlam, düzeltme listesi kısa ve net.**

GÜNCELLEME 2'nin beş özelliği de ve GÜNCELLEME 3'ün motion sistemi (keyframes, toast kökü, `showResultMotion`, IPC-null'da sahte başarı yasağı, reduceMotion saygısı) kodda eksiksiz denecek düzeyde mevcut ve canlı testlerle doğrulandı; onay-modalı disiplini ve XSS hijyeni övgüye değer. Ancak: 1 P0 (Çöp Sepeti Finder butonu gerçek uygulamada hiç çalışmıyor — tilde) ve 8 P1 (ölü deepScan ve filtre çipleri, fotoğraf temizlik akısız, Genel Bakış seçimsiz temizlik, göreli klasör çipleri, hata mesajlarının maskelenmesi, kaydetme başarı yanlışsı, folder:null kapsamı) düzeltilmeden sürüm çıkartılmamalı. P0-1, P1-2 ve P1-8 backend koordinasyonu gerektirir; kalanlar saf FE düzeltmesidir. Sağlanan canlı gözlem verisindeki "yanıt yok" işaretlerinin üçü (cleanBtn, browserCleanBtn, dupSelectFolderBtn) gerçekte çalışan modal/toast geri bildirimleridir — bu butonlar için düzeltme gerekmez, yalnızca gözlem yönteminin modal + 3,5 sn'lik toast pencerelerini kapsaması önerilir.

---

*Bu rapor yalnızca okuma-analiz ürünüdür; repo içinde tek değişiklik bu dosyanın kendisidir. Çalışma ağacındaki diğer uncommitted değişiklikler denetim öncesi mevcuttu ve korunmuştur.*
