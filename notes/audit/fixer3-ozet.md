# FE Fixer-3 Değişiklik Özeti — Veri Doğruluğu Kalıntıları

- **Tarih:** 2026-10-14
- **Sahiplik:** `ui/index.html` + `ui/app.js` (bu özet dosyası dışındaki tek değişiklikler). `src/` ve `tests/` dokunulmadı.
- **Girdi:** `notes/audit/veri-ekran-raporu.md` (P0/P1), `notes/audit/ekran-sistem-izleme-analiz.md` (P1-1/P1-3), görev brief'i (7 madde).
- **Doğrulama:** `node --check ui/app.js` GEÇTİ · HTML etiket dengesi python `html.parser` ile OK · 157 id, yinelenen yok · `rtk cargo test --test ui_contract` 3/3 GEÇTİ (app.js'i `include_str` ile derleyen tek test) · sahte Tauri köprüsüyle tarayıcıda uçtan uca senaryolar doğrulandı (aşağıda).

## 1. GENEL BAKIŞ hedef satırları (görev 1a/1b/1c + dipçik)

- **(a) targetBrowser satırı** — ÖNCE: mock `2.1 GB / 890 Öğe`, hiçbir akış ezmıyor (SAHTE/P0). SONRA: değer alanlarına `id="targetBrowserSize"` / `id="targetBrowserCount"` verildi, varsayılan `—`; altına küçük not eklendi: "Tarayıcı ekranından tarayın" (start_quick_scan tarayıcı verisi döndürmez; kullanıcı Tarayıcı Temizliği ekranına yönlendirilir). Satırın temizlik kategorisi katkısı (BrowserCookies/BrowserHistory) korunuyor.
- **(b) targetDownloads satırı (disabled/Yakında)** — ÖNCE: mock `14.3 GB / 28 Öğe`. SONRA: `id="targetDownloadsSize"` + `—`; öğe sayısı alanı da `—` (mock "28" kaldırıldı). Satır disabled/Yakında olarak değişmedi.
- **(c) targetCache** — ÖNCE: quickScan sonrası satıra `totalBytes/totalItems` yazılıyordu = **tüm kategorilerin toplamı** (Logs+Development dahil; etiket "Sistem & Uygulama Önbelleği" ile çelişiyordu — denetim P1-14). SONRA: `categories` dizisinden yalnız `'Caches'` elemanı seçilip onun `totalBytes/itemCount`'i yazılıyor (`targetCacheSize`/`targetCacheCount` id'leri; eski işaretleme için querySelector fallback'i korundu). Mock `8.4 GB / 3,410 Öğe` başlangıcı da dürüst `—` yer tutucusuna indirildi. Tarayıcıda doğrulandı: Caches 8.4 GB / 3,410 Öğe yazarken dipçik 9.4 GB toplamı gösteriyor (önce ikisi de aynı toplamı gösteriyordu).
- **Dipçik "Temizlenebilir toplam hacim: 24.8 GB"** (P0 kaleminin parçası; mock satır toplamıydı) — SONRA: `id="overviewCleanableTotal"`, varsayılan `—`; quickScan sonrası taramanın gerçek `totalBytes`'ı (formatBytes) yazılıyor.
- KPI1/robotQuote/kpi3Badge yazımları (fixer-2 davranışı) aynen korundu.

## 2. ÇİFT DOSYALAR başlık özeti (görev 2)

- ÖNCE: başlıkta statik `18 Grup • 3.8 GB Tasarruf` — `renderDuplicateGroups` hiç dokunmuyordu (P0-5). SONRA: span'e `id="dupSummary"` verildi, varsayılan "Henüz tarama yok"; `renderDuplicateGroups` başında gerçek `currentDupGroups.length` + Σ(grup başına `(files.length-1) × sizeBytes`, formatBytes) yazılıyor. Grup satırı tıklamalarında (yeniden render) de tazelenir. Tarayıcıda doğrulandı: tarama → "2 Grup • 1.1 GB Tasarruf"; 0 gruplu tarama → "0 Grup • 0 B Tasarruf" + boş durum kartı geri gelir.

## 3. Rozet metni (görev 3)

- ÖNCE: hero rozeti "SHA-256 Doğrulamalı" (backend `duplicates.rs` BLAKE3 kullanıyor — yanlış teknik beyan, P1-9). SONRA: "BLAKE3 Doğrulamalı".

## 4. SİSTEM İZLEME metreleri polling'e bağlandı (görev 4)

- ÖNCE: 2.5 sn `updateMeters` yalnız Genel Bakış id'lerini (`ramMeter`/`cpuMeter`/`ssdMeter`) güncelliyordu; `sys*` id'leri yalnız ilk yükleme + manuel Yenile'de doluyordu ("canlı/gerçek zamanlı" iddiasıyla çelişki — analiz P1-1). SONRA: yeni ortak yardımcı `updateSysMonitorMeters(cpu, ramUsed, ramTotal, diskUsed, diskTotal)` hem polling'e hem `refreshSystemMonitorTelemetry`'ye bağlandı — her iki ekran her 2.5 sn'de aynı telemetriyi yazıyor (`sysCpuVal/Bar`, `sysRamVal/Sub/Bar`, `sysSsdVal/Sub/Bar`; innerHTML birim span'leri eskiYLE birebir aynı, davranış korundu). refreshSystemMonitorTelemetry'deki yinelenen blok bu yardımcıya indirildi. Tarayıcıda doğrulandı: köprü kurulduktan ~3 sn sonra sys ekranı %23 Yük / 10.5 GB / 5.5 GB Serbest / %42 Dolu / 214-512 GB gösteriyor; `get_system_metrics` polling çağrı sayısı artmaya devam ediyor. `diskTotal/ramTotal=0` için bölme guard'ı eklendi (NaN'a karşı; normal değerlerde davranış değişmez).

## 5. SAHTE alt kırılım ve kartlar (görev 5)

- **RAM "Uygulama: 4.1 / Önbellek: 2.3 / Boş: 9.6 GB" üçlüsü** — SİLİNDİ (DTO'da uygulama/önbellek ayrımı yok; ana değer değişirken sabit kalıyordu). Kart bar ile bitiyor, görsel dil korundu.
- **CPU "8 Çekirdek Aktif / Sistem: %4 / Kullanıcı: %10"** üçlüsü — SİLİNDİ (IPC'de çekirdek/sistem/kullanıcı kırılımı yok).
- **CPU "Serin (38°C)" rozeti** — SİLİNDİ (2.5 sn polling akışında sıcaklık kaynağı yok; sahte kalırdı).
- **SSD segment başlıkları (Sistem/Uygulamalar/Belgeler)** — madde 6 kapsamında tek barla birlikte kaldırıldı.
- **Termal & Güç kartı** — ÖNCE: `Aktif İzleme` + "Sistem sensörleri devrede" + %100 sabit bar, hiçbir bağ yok (P1-3/analiz P1-7). SONRA: `id="thermalVal"` + `id="thermalBar"`; `refreshSystemMonitorTelemetry` (ilk yükleme + Yenile) akışında `get_battery().temperatureC` yazılıyor: gerçek sıcaklık → `36.5°C` (bar = clamp(temp,5,100)%), alan null / IPC yok → "Desteklenmiyor" (bar 0%). Alt metin dürün kaynak beyanı: "Pil sıcaklık sensöründen okunur". Tarayıcıda her iki senaryo doğrulandı; pil kartının `batteryTemp` ile tutarlı.

## 6. SSD çok segmentli bar (görev 6)

- ÖNCE: 3 parçalı bar (Sistem %22 / Uygulamalar %12 / Belgeler %8) ve `querySelector('.bg-primary-container')` yalnız İLK segmenti toplam yüzdeye gerdiriyordu (hatalı seçici + uydurma kırılım). SONRA: tek dolgu barı `id="ssdBarFill"` (RAM/CPU göstergeleriyle aynı `p-0.5` + `rounded-full` iz stili, `transition-all`); app.js `getElementById('ssdBarFill')` ile genişliği yazıyor (eski işaretleme için class fallback'i korundu). Tarayıcıda doğrulandı: 214/512 GB → %41.8 tek segment.

## 7. KPI3 (görev 7)

- ÖNCE: statik `98/100` (hiçbir IPC bağlı değildi — P0-1). SONRA: `kpi3Badge` varsayılan `—` (ilk açılış, IPC olsun ya da olmasın ölçüm iddiası yok); quickScan sonrası "Hazır" (fixer-2 davranışı, korundu — tarayıcıda doğrulandı). Dosyada `98`, `/100`, `SHA-256`, `24.8 GB`, `18 Grup`, `3.8 GB`, `38°C` vb. mock dizgilerin 0 eşleşme kaldığı grep'le doğrulandı (tek "98" eşleşmesi `298 GB Serbest` SSD alt satırı — polling'in ezdiği GERÇEK sınıfı başlangıç değeri, bilinçli olarak bırakıldı).

## Korunan davranışler (regresyon yok)

- Nav/hash yönlendirme, 2.5 sn polling, onay modalı (kategori listesi + Vazgeç), toast/motion sistemi, Hızlı Temizlik (qc*), Tarayıcı, Çift Dosyalar preset/pick_folder/Kaldır akışları, Başlangıç, İstatistikler, Ayarlar — değiştirilmedi. Tarayıcıda örneklendi: `selectAllBtn` üç durumu toggle'lıyor; işaretli hedeflerle `cleanBtn` modalı `Caches, BrowserCookies, BrowserHistory` listesiyle açılıyor, Vazgeç kapatıyor; grup tıklaması karşılaştırma kartını (`rapor_kopya.pdf`) yeniden besliyor.
- Yeni `invokeTauri('<komut>')` çağrısı eklenmedi/çıkarılmadı → `tests/ui_contract.rs` sözleşmesi aynen geçiyor (3/3).
- Yeni/değişen id envanteri: `targetCacheSize`, `targetCacheCount`, `targetBrowserSize`, `targetBrowserCount`, `targetDownloadsSize`, `overviewCleanableTotal`, `ssdBarFill`, `dupSummary`, `thermalVal`, `thermalBar` (hepsi dosyada tam 1 kez; hiçbir mevcut id silinmedi).

## Bilinen notlar

- KPI1'in tarama toplamıyla ezilmesi (denetim P1-8) ve sidebar/header donanım-sürüm beyanları (P1-12) bu görevin kapsamı dışında bırakıldı.
- Sıcaklık yalnız Sistem İzleme yenile akışında güncellenir (polling'e `get_battery` bilinçli olarak eklenmedi — görev tanımı "yenile akışında zaten çağrılıyor" diyordu).
