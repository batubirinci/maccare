# Agent 3 — Backend Karşılama Denetimi (Tauri Komut Yüzeyi)

Tarih: 2026-10-14
Kapsam: `src/main.rs`, `src/tauri_commands/{quick,browser,folders,apps,system,prefs}.rs`, `src/tauri_commands/mod.rs`, `ui/app.js`, `tests/ui_contract.rs`, `tests/parity_commands.rs` (+ diğer `tests/parity_*.rs` kapsam doğrulaması için).
Yöntem: Yalnız kod okuma; hiçbir kod çalıştırılmadı, hiçbir dosya değiştirilmedi (bu rapor hariç).

---

## 1. generate_handler Komut Listesi (main.rs)

`tauri::generate_handler!` tam **20 komut** kayıtlı:

| # | Komut (modül::isim) |
|---|---|
| 1 | `tauri_commands::quick::get_system_metrics` |
| 2 | `tauri_commands::quick::start_quick_scan` |
| 3 | `tauri_commands::quick::perform_quick_clean` |
| 4 | `tauri_commands::quick::get_statistics` |
| 5 | `tauri_commands::browser::scan_browser` |
| 6 | `tauri_commands::browser::clean_browser` |
| 7 | `tauri_commands::folders::scan_duplicates` |
| 8 | `tauri_commands::folders::clean_duplicates` |
| 9 | `tauri_commands::folders::scan_photos` |
| 10 | `tauri_commands::folders::clean_photos` |
| 11 | `tauri_commands::folders::pick_folder` |
| 12 | `tauri_commands::apps::scan_apps` |
| 13 | `tauri_commands::apps::uninstall_apps` |
| 14 | `tauri_commands::system::scan_startup` |
| 15 | `tauri_commands::system::get_trash_size` |
| 16 | `tauri_commands::system::open_in_finder` |
| 17 | `tauri_commands::system::get_battery` |
| 18 | `tauri_commands::system::get_system_info` |
| 19 | `tauri_commands::prefs::get_preferences` |
| 20 | `tauri_commands::prefs::save_preferences` |

---

## 2. Tablo 1 — Komut / İmza / DTO / Test / FE Karşılığı

Serileştirilen alan adları serde çıkış adlarıdır. **Önemli:** `quick.rs` DTO'larında `#[serde(rename_all = "camelCase")]` YOK → alanlar **snake_case** serileşir (`total_bytes` gibi). Diğer 5 modül camelCase. FE (app.js) quick komutlarında bugün snake_case okuyor → şu an tutarlı, ama modüller arası konvansiyon tutarsız (bkz. Riskler).

"Testi var mı" sütunu komut sarmalayıcısını ya da test edilebilir `_at` iç fonksiyonunu kapsar (parity_commands.rs `_at` desenini kullanır; `#[tauri::command]` makrosu sarmalayıcısının kendisi hiçbir testte çağrılmaz).

| Komut | Kaynak dosya | İmza | DTO alanları (serde) | Testi var mı | FE çağırıyor mu |
|---|---|---|---|---|---|
| `get_system_metrics` | src/tauri_commands/quick.rs:87 | `fn get_system_metrics() -> Result<SystemMetricsDto, String>` (sync) | `cpu_percent, ram_used_gb, ram_total_gb, disk_used_gb, disk_total_gb` (snake_case) | Hayır (yalnız ui_contract kayıt kontrolü) | **EVET** (2.5 sn'de bir polling) |
| `start_quick_scan` | quick.rs:129 | `fn start_quick_scan() -> Result<QuickScanResultDto, String>` (sync) | `total_items, total_bytes, categories[{category, item_count, total_bytes}], issues` (snake_case) | Hayır (motor `scanner::scan` ayrı testli; kategori harmanlama testi yok) | **EVET** |
| `perform_quick_clean` | quick.rs:185 | `fn perform_quick_clean(categories: Vec<String>) -> Result<CleanReportDto, String>` (sync) | arg: `categories`; dönüş: `moved_count, failed_count, cancelled_count, freed_bytes, issues` (snake_case) | Hayır (kategori eşleşme/Trash akışı komut katmanında testli değil) | **EVET** (`{categories:['Caches','Logs','Development']}`) |
| `get_statistics` | quick.rs:263 | `fn get_statistics() -> Result<StatsDto, String>` (sync) | `cleaned_gigabytes, task_count, history[{operation, category, bytes, timestamp}]` (snake_case) | Hayır (persistence motoru ayrı; sarmalayıcı testi yok) | **EVET** |
| `scan_browser` | src/tauri_commands/browser.rs:180 | `fn scan_browser() -> Result<BrowserScanDto, String>` (sync) | `entries[{browser, profile, category, path, sizeBytes, lockedHint}], issues, inspected` | **Evet** — `scan_browser_at` (parity_commands.rs + parity_browser_scan.rs) | Hayır (FE'de mock animasyon) |
| `clean_browser` | browser.rs:187 | `fn clean_browser(selection: Vec<BrowserSelectionDto>) -> Result<CleanReportDto, String>` (sync) | arg: `selection[{browser, profile, category, path}]`; dönüş: `movedCount, failedCount, freedBytes, issues` | **Evet** — `clean_browser_at` (parity_commands.rs) | Hayır |
| `scan_duplicates` | src/tauri_commands/folders.rs:386 | `fn scan_duplicates(folder: Option<String>) -> Result<DuplicateScanDto, String>` (sync) | arg: `folder`; dönüş: `stateId, groups[{keep, files[{path, sizeBytes, modifiedUnixSeconds, kind}]}], issues` | **Evet** — `scan_duplicates_at` (parity_commands.rs + parity_duplicates.rs) | Hayır |
| `clean_duplicates` | folders.rs:398 | `fn clean_duplicates(state_id: u64, groups: Vec<DuplicateCleanSelection>) -> Result<FolderCleanReportDto, String>` (sync) | arg (JS): `stateId, groups[{groupIndex, keepIndex, removeIndexes}]`; dönüş: `movedCount, freedBytes, issues` | **Evet** — `clean_duplicates_at` (parity_commands.rs) | Hayır |
| `scan_photos` | folders.rs:407 | `fn scan_photos(folder: Option<String>) -> Result<PhotoScanDto, String>` (sync) | arg: `folder` (**kabul eder ama yok sayar**, hep `~/Downloads` tarar); dönüş: `stateId, photos[{path, width, height, sizeBytes, blurry, dark, error}], similarGroups, issues` | **Evet** — `scan_photos_at` (parity_commands.rs + parity_photos.rs) | Hayır |
| `clean_photos` | folders.rs:414 | `fn clean_photos(state_id: u64, selection: Vec<usize>) -> Result<FolderCleanReportDto, String>` (sync) | arg (JS): `stateId, selection`; dönüş: `movedCount, freedBytes, issues` | **Evet** — `clean_photos_at` (parity_commands.rs) | Hayır |
| `pick_folder` | folders.rs:421 | `async fn pick_folder() -> Result<Option<String>, String>` (**tek async komut**, `rfd::AsyncFileDialog`) | `Option<String>` (seçilen yol) | Hayır (native diyalog, CI'da test edilemez) | Hayır |
| `scan_apps` | src/tauri_commands/apps.rs:172 | `fn scan_apps() -> Result<AppScanDto, String>` (sync) | `apps[{name, path, sizeBytes, lastModifiedUnixSeconds, complete}], issues` | **Evet** — `scan_apps_at` (parity_commands.rs) | Hayır |
| `uninstall_apps` | apps.rs:178 | `fn uninstall_apps(selection: Vec<String>) -> Result<AppCleanReportDto, String>` (sync) | arg: `selection`; dönüş: `movedCount, failedCount, freedBytes, issues` | **Hayır** — `uninstall_apps_at` test edilmiyor (alt motor `move_app_plan` task4.rs'te testli) | Hayır |
| `scan_startup` | src/tauri_commands/system.rs:104 | `fn scan_startup() -> StartupScanDto` (sync, Result'suz — hata durumunda boş DTO) | `items[{label, path, kind}], issues` | **Evet** — `scan_startup_at` (parity_commands.rs) | Hayır |
| `get_trash_size` | system.rs:110 | `fn get_trash_size() -> Result<TrashSizeDto, String>` (sync) | `bytes` | **Evet** — `trash_size_at` (parity_commands.rs) | Hayır |
| `open_in_finder` | system.rs:116 | `fn open_in_finder(path: String) -> FinderOpenDto` (sync) | arg: `path`; dönüş: `ok` | **Evet** — `open_in_finder_at` negatif vaka (parity_commands.rs) | Hayır |
| `get_battery` | system.rs:121 | `fn get_battery() -> BatteryDto` (sync) | `levelPercent, cycleCount, healthPercent, temperatureC` (hepsi Option) | **Evet** — smoke test (parity_commands.rs `battery_and_system_info_dtos_never_panic`) | Hayır |
| `get_system_info` | system.rs:126 | `fn get_system_info() -> SystemInfoDto` (sync) | `model, processor, memoryBytes` (hepsi Option) | **Evet** — smoke test (parity_commands.rs) | Hayır |
| `get_preferences` | src/tauri_commands/prefs.rs:86 | `fn get_preferences() -> Result<PreferencesDto, String>` (sync) | `quickCleanAgeDays, clutterMinimumBytes, clutterMinimumAgeDays, keepLocalStatistics, reduceMotion, duplicateMinimumBytes, largeAppBytes, diskWarningPercent, ignoreHiddenFiles, protectedCookieDomains, appearance` | **Evet** — round-trip (parity_commands.rs `preferences_round_trip_through_store`) | Hayır |
| `save_preferences` | prefs.rs:92 | `fn save_preferences(preferences: PreferencesDto) -> Result<(), String>` (sync) | arg: `preferences` (yukarıdaki 11 alan, camelCase) | **Evet** — round-trip (aynı test) | Hayır |

### 3. FE ↔ Backend Çağrı Karşılaştırması (ui/app.js)

`invokeTauri('...')` çağrıları app.js içinde **4 adet**:

| FE çağrısı | Konum | Backend'te kayıtlı | Argümman uyumu |
|---|---|---|---|
| `get_statistics` | app.js:122 (`initStatistics`) | Evet | — |
| `get_system_metrics` | app.js:140 (`updateMeters`, `setInterval` 2500 ms) | Evet | — |
| `start_quick_scan` | app.js:197 (`quickScanBtn`) | Evet | — |
| `perform_quick_clean` | app.js:260 (`cleanBtn`) | Evet | `{categories: [...]}` → `categories: Vec<String>` ✓ (ad aynı, kısa olduğu için case farkı yok) |

- **Eksik (FE çağırıyor ama backend yok): YOK.**
- **Fazla (backend kayıtlı ama FE çağırmıyor): 16 komut** — `scan_browser, clean_browser, scan_duplicates, clean_duplicates, scan_photos, clean_photos, pick_folder, scan_apps, uninstall_apps, scan_startup, get_trash_size, open_in_finder, get_battery, get_system_info, get_preferences, save_preferences`. Bunlar ileri bağlantı için hazır bekliyor; app.js'te tarayıcı/klasör/uygulama ekranları hâlâ `initModuleMockHandlers` içindeki sahte `setTimeout` animasyonlarıyla çalışıyor. Bu bir hata değil, bağlanmamış arayüz.
- Not: quick DTO'ları snake_case serileştiği için FE'nin `scanResult.total_bytes`, `report.freed_bytes`, `stats.cleaned_gigabytes`, `metrics.ram_used_gb` okumaları bugün doğru çalışır. **Ancak** diğer modüllerle FE arayüzken `folders`/`apps`/`system`/`prefs` camelCase'tir ve Tauri 2 argüman adlarını otomatik camelCase'e çevirir (`state_id` → JS `stateId`). Gelecek FE bağlantısında iki farklı konvansiyonun karışması riski var (bkz. Riskler).

### 4. tests/ui_contract.rs Zorunlu 20 Komut Örtüşmesi

`parity_command_surface_is_fully_registered` testindeki 20 isimlik küme, main.rs kayıtlarıyla **birebir (1:1, fazlası ya da eksiği olmadan)** örtüşüyor — iki yönlü küme farkı boş. `every_frontend_invoked_command_is_registered` testi FE-invoked ⊆ registered yönünü, `registered` kümesi de tam bu 20'yi ürettiği için kapanışı garanti ediyor.

---

## 5. Risk Taraması (kod okuyarak, çalıştırmadan)

### (a) Blocking `std::thread::sleep` ve Tauri 2 sync komut davranışı

**Tauri 2 resmî dokümanı (v2.tauri.app/develop/calling-rust) doğrulandı.** Tam alıntılar:

> "Commands without the `async` keyword are executed on the main thread unless defined with `#[tauri::command(async)]`."
> "Async commands are executed on a separate async task using `async_runtime::spawn`."
> "Asynchronous commands are preferred in Tauri to perform heavy work in a manner that doesn't result in UI freezes or slowdowns."

Yani: **sync `#[tauri::command]` fonksiyonlar main thread'de çalışır ve main thread'i bloklar.** Buna göre:

- **`get_system_metrics` (quick.rs:90): `std::thread::sleep(Duration::from_millis(200))` her çağrıda main thread'i 200 ms bloklar.** FE bu komutu `setInterval(updateMeters, 2500)` ile 2.5 saniyede bir çağırıyor → **kalıcı olarak her 2.5 sn'de 200 ms'lik main-thread donması**. Sleep, iki CPU örneği arasında geçiş süresi ölçmek için bilinçli (sysinfo CPU kullanımı iki refresh arası deltayla hesaplanır); sorun mantık değil, sync komut olarak main thread'de çalışması.
- **`start_quick_scan`: tüm ev önbellek/günlük taraması (`scanner::scan`) sync komut olarak main thread'de koşar** → tarama süresince ana event loop kilitli. `perform_quick_clean`'in Trash'a çok dosyalı taşıma döngüsü de aynı şekilde main thread'de.
- Not (doğrulanmalı): macOS'ta WKWebView render'ı ayrı süreçte olduğundan web içeriği donması birebir görünmeyebilir; ancak native event loop, pencere/menü etkileşimi ve sıradaki IPC mesajlarının işlenmesi bloklanır. Görsel etkinin derecesi gerçek uygulamada (`rtk cargo run` + CUA) gözlemlenmelidir.

### (b) Mutex'li global durum

| Global | Dosya | Amaç | Değerlendirme |
|---|---|---|---|
| `LAST_SCAN: Mutex<Option<ScanState>>` | quick.rs:21 | scan → clean arası aday önbelleği | Kilit disiplini iyi: iç içe kilit yok, kritik bölüm kısa (atama/klon). Zehirlenme (poison) durumunda `start_quick_scan` sessizce önbellek yazmayı atlar (`if let Ok`), `perform_quick_clean` hata döndürür. **Bayat-veri riski:** temizlik sonrası `LAST_SCAN` temizlenmiyor; sonraki `perform_quick_clean` eski adayları kullanır — `scanner::revalidate` aday başına koruma sağlıyor (değişen/silinen dosya başarısız sayılır). Bellek: tüm aday vektörü klonlanıyor. |
| `CACHE: Mutex<Option<(PathBuf, Vec<BrowserEntry>)>>` | browser.rs:163 | tarayıcı scan → clean önbelleği | Aynı desen. folders'tan farklı olarak **state_id token yok**: eşleştirme (browser, profile, category, path) dize eşitliğiyle yapılıyor; bayat önbellek kabul edilir, gerçek koruma `browser::revalidate`'ta. `HOME` değişse bile önbellek invalidate edilmiyor (tek kullanıcılı masaüstü uygulamasında düşük risk). |
| `STATES: Mutex<Option<HashMap<u64, FolderState>>>` | folders.rs:95 | duplicates/photos tarama durumu | En sağlıklı desen: tek kullanımlık `take_state` (kullan-unut), 8 girişlik üst sınır + en eski id atımı (sızıntı koruması; sınır aşımında harita kısa süreliğine 9 olabilir, sonra 8'e düşer). Kilit hatası `None` ile sonuçlanır → kullanıcıya "Tarama durumu bulunamadı" döner. |

**Kilitlenme (deadlock) bulunmadı:** üç Mutex de hiçbir zaman başka bir kilit tutuluyorken edinilmiyor ve kilit tutulurken I/O yapılmıyor. `next_state_id` ayrı bir `AtomicU64` (mod.rs:28) — Mutex yok, çekişme yaratmaz.

### (c) async komut doğruluğu

- `pick_folder` (folders.rs:421) **tek async komut** ve doğru kurulmuş: `rfd::AsyncFileDialog` + `.await`, dolayısıyla `async_runtime::spawn` ile main thread dışında koşar; bu, Tauri dokümantasyonunun önerdiği desendir. Doğrulanmalı notu: rfd'nin macOS'ta diyalogu ana thread'de sunma detayı native uygulamada smoke-test edilmeli (AGENTS.md zaten `rtk cargo run` + CUA kapısını şart koşuyor).
- Diğer 19 komutun tamamı sync `fn` — hiçbirinde `#[tauri::command(async)]` işareti yok.

### (d) Uzun sürecek sync komutlar — async'e alınması gerekenler

Öncelik sırasıyla (kullanıcı tetiklemeli taramalar/temizlikler main thread'i saniyeler-dakikalar bloklayabilir):

1. **`start_quick_scan`** — tüm HOME altında önbellek/günlük taraması; en uzun sürebilecek aday.
2. **`perform_quick_clean`** — çok dosyalı Trash taşıma + revalidate döngüsü.
3. **`scan_duplicates`** — klasör yürüyüşü + içerik karma (hashing).
4. **`scan_photos`** — görüntü çözme + dHash karşılaştırmaları (CPU yoğun).
5. **`clean_duplicates` / `clean_photos` / `uninstall_apps`** — Trash taşıma planları; `uninstall_apps` ayrıca önce tüm Applications dizinini yeniden tarıyor (çift I/O).
6. **`scan_apps`** — `.app` paket boyutlandırma (paket içi yürüyüş).
7. **`get_system_metrics`** — 200 ms sleep; 2.5 sn'lik polling ile birleşince en sık tekrarlayan ihlal.
8. Orta: `scan_browser`, `clean_browser`, `get_trash_size` (`.Trash` yürüyüşü büyük çöp kutularında uzayabilir).
9. Düşük: `get_statistics`, `scan_startup`, `get_battery`, `get_system_info`, `open_in_finder`, `get_preferences`, `save_preferences` (yerel/hızlı; async'e alma önceliği düşük).

---

## 6. Özel Değerlendirme (Görev 6)

- **`get_system_metrics` içindeki 200 ms sleep main thread'de mi çalışıyor? EVET.** Sync `#[tauri::command]` fn — Tauri 2 dokümanına göre "commands without the async keyword are executed on the main thread unless defined with `#[tauri::command(async)]`". İstatistiksel gerekçesi anlaşılır (sysinfo delta örnekleme) ama komutun kendisi sync olduğu için UI'ın native döngüsünü 200 ms bloklar; FE 2.5 sn'de bir poll'ladığından bu kalıcı bir duruma dönüşmüş.
- **`start_quick_scan` tam önbellek/log taraması UI thread'inde mi çalışıyor? EVET** — aynı kural; sync komut main thread'de, `scanner::scan` tamamlanana kadar döner değil. (WKWebView'in ayrı süreçte render olması görsel etkiyi yumuşatabilir — deneysel teyit gerektirir, doğrulanmalı.)
- Bu iki bulgu "doğrulanmalı" değil, dokümanla doğrulanmıştır; yalnızca *görünür donuma dönüşme derecesi* çalışma zamanında teyit edilmelidir.

---

## 7. Öneriler

**async'e alma (en küçük değişiklikten etkiye doğru):**
1. Tüm scan/clean komutlarına `#[tauri::command(async)]` ekle (gövde aynı kalır, main thread yerine async runtime'da koşar) — 19 sync komutun en az (d) listesindeki 1–8 aralığına uygulanmalı.
2. Tercihen uzun taramalarda `async fn` + `tauri::async_runtime::spawn_blocking` (blocking I/O'yu tokio worker'ına taşır; saf `async fn` içine blocking gövde koymak bu kez worker thread'i bloklar).
3. `get_system_metrics` için ek seçenek: polling'i backend olayına (channel/event) çevirmek veya sleep'i `tokio::time::sleep` ile async örnekleme yapmak.

**Kontrat tutarlılığı:**
4. `quick.rs` DTO'larına `#[serde(rename_all = "camelCase")]` ekle **veya** app.js'i snake_case okumalarla bilinçli sabitleyip konvansiyonu belgele. Bugün iki konvansiyon karışık duruyor; diğer 5 modül camelCase. (Değişiklik FE ile eşgüdümli yapılmalı — app.js:126,146,158,169,203,205,211,265 snake_case okuyor.)
5. `CleanReportDto` adı hem quick.rs'te (snake_case + `cancelled_count`) hem browser.rs'te (camelCase, `cancelled_count` yok) tanımlı — modül-lokal çakışma yok ama bakım tuzağı; ortaklaştırılmalı ya da yeniden adlandırılmalı.
6. `scan_photos`'un `folder` parametresi yok sayılıyor (`let _ = folder;`) — ya uygula ya imzadan kaldır; FE kontratını yanıltıyor.
7. `scan_startup` Result döndürmüyor (hata → sessiz boş liste); tutarlılık için `Result<StartupScanDto, String>` düşünülebilir.

**Eklenecek testler (tests-first, geçici dizinlerle):**
8. `uninstall_apps_at` için temp dizin + sahte `.app` + `.Trash` ile taşıma/başarısızlık testi (şimdilik komut katmanında hiç kapsanmıyor).
9. quick.rs komut iç mantığı test edilebilir hale getir: `start_quick_scan`/`perform_quick_clean`'in gövdesini `super::get_verified_home()` yerine `_at(home)` desenine taşı (diğer modüllerdeki gibi), sonra kategori harmanlama + Türkçe/İngilizce kategori eşleşmesi (`"önbellekler"` vs `"Caches"`) ve "tarama yokken clean hatası" testleri ekle.
10. `LAST_SCAN` bayat-veri senaryosu: scan → clean → tekrar clean çağrısında revalidate'in bayat adayları güvenli biçimde reddettiğini doğrulayan test.
11. `get_statistics` sarmalayıcı için geçici home'da kayıt→okuma round-trip testi.

---

## 8. Sonuç

- **Kontrat %100 örtüşüyor mu? EVET.**
  - main.rs'te 20 komut kayıtlı; `tests/ui_contract.rs`'teki zorunlu 20 komutluk yüzey ile birebir aynı küme.
  - FE'nin çağırdığı 4 komutun (`get_statistics`, `get_system_metrics`, `start_quick_scan`, `perform_quick_clean`) tamamı backend'te kayıtlı; argüman uyumlu; eksik çağrı yok.
  - "Fazla" 16 kayıtlı komut bilinçli olarak ileri FE bağlantısını bekliyor (FE'de ilgili ekranlar hâlâ mock) — bu yön testle de güvence altında.
- **Ancak kalite kapılarından geçmez nitelikte iki main-thread riski var:** `get_system_metrics`'in 200 ms sleep'i (2.5 sn'de bir polling) ve `start_quick_scan`'in tam ev taraması, Tauri 2'de sync komut main thread'de çalıştığı için UI'ın native döngüsünü blokluyor (resmî dokümanla doğrulandı). Komut yüzeyi sağlam; icra modeli (sync/async) düzeltilmeli.

Kaynak (Tauri 2 davranış teyidi): https://v2.tauri.app/develop/calling-rust/
