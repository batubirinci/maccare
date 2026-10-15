# Ekran Denetimi: Hızlı Temizlik (`view-hizli-temizlik`)

Tarih: 2026-10-14
Denetçi: Bağımsız ön yüz denetim ajanı (salt-okunur; yalnızca bu rapor yazıldı)
Kapsam: `ui/index.html` (satır 596–742 bölmesi), `ui/app.js` (`initQuickCleanControls`, satır 517–686), kontrat karşılığı `src/tauri_commands/quick.rs` ve `src/tauri_commands/system.rs`, gereksinim kaynağı `notes/session-logs/2026-10-14-fe-yonlendirmeleri.md`.

## 1. Tıklanabilir Envanter

Bölmede dinamik satır üretimi (şablon fonksiyonu) YOKTUR; tüm öğeler statik HTML'de bulunur ve `DOMContentLoaded` içinde bir kez `initQuickCleanControls()` (app.js:310, 517) ile doğrudan `addEventListener` bağlanır. Event delegation gerekmez, kullanılmaz. Toplam 7 tıklanabilir öğe; 7'si de id'li, 0 tanesi id'siz.

| Öğe | id | Statik handler | Dinamik? | Beklenen yanıt | Durum |
|---|---|---|---|---|---|
| Taramayı Başlat (hero) | `qcScanBtn` | Var (app.js:573–641) | Hayır | Spinner → `start_quick_scan` → kart boyut/adetleri, durum satırı, progress %100, başarı toast'u; IPC-null'da "Bağlantı hatası" + hata toast'u | ÇALIŞIYOR (kontrat alanları eşleşiyor; sahte %45 ilerleme → P2-2) |
| Temizle (hero) | `qcCleanBtn` | Var (app.js:643–685) | Hayır | Checkbox'lardan kategori toplar → onay modalı → `perform_quick_clean({categories})` → başarı toast'u + istatistik yenile; IPC-null'da hata toast'u | KOŞULLU ÇALIŞIYOR (tarama öncesi tıklanırsa yanıltıcı hata → P1-1/P1-2; temizlik sonrası kartlar eskiyor → P1-3) |
| Sistem Önbellekleri checkbox | `qcCheckCaches` | Girdi; change handler gerekmez (Temizle okur, app.js:646) | Hayır | Sadece işaret durumu; `Temizle` kategorisine dahil eder | ÇALIŞIYOR (`data-category` özniteliği kullanılmıyor → P2-6) |
| Sistem Günlükleri checkbox | `qcCheckLogs` | Girdi; Temizle okur (app.js:647) | Hayır | Yukarıdaki gibi | ÇALIŞIYOR |
| Geliştirme Artıkları checkbox | `qcCheckDev` | Girdi; Temizle okur (app.js:648) | Hayır | `Development` kategorisini seçime dahil eder | ÇALIŞIYOR ("İsteğe Bağlı" yazısına rağmen varsayılan işaretli → P2-6) |
| Boyutu Ölç (Çöp Sepeti kartı) | `trashMeasureBtn` | Var (app.js:530–551) | Hayır | Spinner → `get_trash_size` → `trashSizeDisplay` güncellenir + başarı toast'u; IPC-null'da hata toast'u | ÇALIŞIYOR (komut ve `bytes` alanı doğru; Err yolu yanıltıcı → P1-1; birim stili kayboluyor → P2-3) |
| Finder'da Aç (Çöp Sepeti kartı) | `trashOpenBtn` | Var (app.js:553–571) | Hayır | Spinner → `open_in_finder({path:'~/.Trash'})` → başarı/hata toast'u | **P0 — uygulamada HEP başarısız** (backend `~` genişletmiyor → P0-1) |

Tıklanabilir görünüp handler'sız bırakılan öğe yok. `qcCardCaches`/`qcCardLogs`/`qcCardDev` kart gövdeleri buton gibi stillendirilmemiş (cursor-pointer yok) ve tıklanabilir vaat etmiyor; yalnızca `qcDevStatusBadge` statik metindir (hiç güncellenmez → P2-1).

## 2. Kontrat / DOM Doğrulaması

- Handler'ın dokunduğu tüm id'ler (`qcCacheSize/Count`, `qcLogsSize/Count`, `qcDevSize/Count`, `qcDevInfoCard`, `qcDevDescText`, `qcScanStatusText`, `qcCurrentPath`, `qcPercentText`, `qcProgressBar`, `trashSizeDisplay`) index.html'de mevcut (satır 631–739). Onay modalı ve toast kök id'leri (`confirmModal`, `modalConfirmBtn/CancelBtn`, `toastRoot`) de mevcut (satır 1526–1557).
- IPC alan eşleşmeleri (DTO'lar `#[serde(rename_all = "camelCase")]`, quick.rs:38–63):
  - `start_quick_scan` → `totalItems`, `totalBytes`, `categories[].category/itemCount/totalBytes` — FE `?? snake_case` yedeğiyle okuyor, eşleşiyor (app.js:595–609).
  - `perform_quick_clean` → `movedCount`, `freedBytes` — eşleşiyor (app.js:678–679); `categories: Vec<String>` argüman adı doğru; backend `"caches"|"logs"|"development"` kabul ediyor (quick.rs:204–214).
  - `get_trash_size` → `TrashSizeDto { bytes }` — FE `res.bytes` doğru (app.js:545; system.rs:25–29).
  - `open_in_finder` → arg `path: String` doğru; `FinderOpenDto { ok }` doğru okunuyor (app.js:563; system.rs:116–118). **Değer** `~/.Trash` hatalı (aşağıda).
- Dört komut da `main.rs` `generate_handler!` listesinde kayıtlı (satır 29–47) ve `tests/ui_contract.rs` ile kapılı (satır 63–64, 76–77).
- Navigasyon güvenliği: `switchView` yalnızca sınıf değiştirir; bu ekrana geçişte otomatik tarama/ölçüm başlatılmıyor (AGENTS.md kuralına uygun).

## 3. Hata Listesi

### P0

- **P0-1 — `trashOpenBtn` gerçek uygulamada hiçbir zaman başarılı olamaz.** FE `'~/.Trash'` sabit dizgisini gönderiyor (app.js:559); backend bu dizgiyi doğrudan `open -R`'ye veriyor (system.rs:74–84) — `std::process::Command` kabuk çalıştırmadığı için `~` asla genişletilmez, `open` mevcut olmayan göreli yolu bulur, `ok:false` döner ve kullanıcı her seferinde "Finder açılamadı" görür. Fix: `open_in_finder_at` içinde yolu `HOME` ile genişlet (baştaki `~`), dizinler için `-R` yerine düz `open <mutlak-yol>` kullan.

### P1

- **P1-1 — Backend `Err` mesajları "Bağlantı yok" sanısına dönüşüyor.** `invokeTauri` hatayı yakalayıp `console.warn` ile yutup `null` döndürüyor (app.js:38–52); dolayısıyla tarama yapılmadan `Temizle`'ye basıldığında backend'in `Err("Önce tarama yapılmalıdır (Aday bulunamadı)")` yanıtı (quick.rs:199) ve `get_trash_size`'ın G/Ç hataları, uygulama penceresindeyken bile "Bağlantı yok: bu eylem uygulama penceresinde çalışır" toast'u olarak gösteriliyor. Fix: `invokeTauri` Err durumunda `{ error: mesaj }` döndürsün (veya throw etsin) ve çağrı yerleri backend mesajını göstersin.
- **P1-2 — `Temizle` öncesi tarama zorunluluğu FE'de denenmiyor.** `perform_quick_clean` yalnızca `LAST_SCAN` doluyken çalışır ama ekran bunu bilmüyor; P1-1 ile birleşince kullanıcı yanlış teşhis alıyor. Fix: JS'te `lastScanDone` bayrağı tutup temizlik öncesi açık "Önce 'Taramayı Başlat' çalıştırın" uyarısı ver.
- **P1-3 — Temizlik sonrası kartlar bayat veriyle kalıyor.** Başarılı `perform_quick_clean` sonrası `qcCacheSize/qcLogsSize/qcDevSize` ve `qcDevInfoCard` eski tarama değerlerini göstermeye devam ediyor (app.js:669–684'te kart güncellemesi yok). Fix: rapor geldikten sonra `start_quick_scan`'i yeniden çağır (veya kartları sıfırla + bilgi kartını gizle).

### P2

- **P2-1 — Geliştirme Artıkları bilgi kartı koşulsuz gösteriliyor.** `qcDevInfoCard` sayısı 0 olsa bile açılıyor ve `qcDevStatusBadge` her durumda sabit "Tespit Edildi" kalıyor (app.js:631–637; index.html:685). Fix: kartı yalnızca `devData.count > 0` iken göster, badge metnini sayıya göre güncelle.
- **P2-2 — Sahte ilerleme göstergesi.** Tarama sırasında progress %45'e sabitlenip sonunda %100'e atlıyor; `qcCurrentPath` uydurma metin gösteriyor (app.js:581–582) — backend olay akışı göndermiyor. Fix: belirsiz-süreli (indeterminate) animasyon kullan veya ara yüzdesini kaldır.
- **P2-3 — Birim tipografisi kayboluyor.** `trashSizeDisplay.innerHTML`/`qcXSize.textContent` atamaları, HTML'deki `font-headline-sm` stilli `B` birim span'ını siliyor (index.html:634/651/668/703; app.js:547, 617, 622, 627). Fix: sayıyı ayrı bir değeri-span'ına yaz, birim span'ını koru.
- **P2-4 — Web önizlemede onay modalı boşa açılıyor.** `window.__TAURI__` yokken `Temizle` yine onay modalı açıyor ve ardından her zaman "Bağlantı yok" hatası veriyor (app.js:655–675). Fix: IPC yokluğunu modal öncesinde kontrol edip doğrudan uyarı göster.
- **P2-5 — Kart başlığı tıklamaya tepkisiz.** Genel Bakış'taki satırların aksine bu ekranda checkbox'lar `<label>` sarmalanmadığı için başlık metnine tıklamak seçimi değiştirmiyor (index.html:625–674). Fix: başlık satırını `label[for=...]` ile sar veya karta toggle dinleyicisi ekle.
- **P2-6 — Küçük tutarlılıklar.** `qcCheckDev` "İsteğe Bağlı Seçim" notuna rağmen varsayılan işaretli geliyor; `data-category` öznitelikleri JS'te hiç kullanılmıyor (id'den okunuyor, app.js:646–648). Fix: `Development`'ı varsayılan işaretsiz yap ve kategori okumasını `data-category` üzerinden tek noktadan yürüt.

## 4. Özel Odak Soruları (kullanıcı bildirimi)

- **`qcCleanBtn` IPC-null'da ne gösteriyor?** Doğru davranış: sahte başarı YOK. `invokeTauri` null döndürünce buton eski haline döner, `showResultMotion(cleanBtn, false, ...)` ile mercur kenarlı, `role="alert"` toast + (reduce-motion kapalıysa) shake gösterir ve mesaj "Bağlantı yok: bu eylem uygulama penceresinde çalışır" olur (app.js:673–676; 86–146) — GÜNCELLEME 3 şartına uygun. Tek kusur sıralama (modal önce açılır, P2-4) ve gerçek backend hatalarının da aynı mesaja karışması (P1-1).
- **`trashMeasureBtn` doğru komutu mu çağırıyor?** Evet: `get_trash_size` → `TrashSizeDto.bytes` alan eşleşmesi doğru, komut kayıtlı; uygulamada çalışır, IPC-null'da hata toast'u verir (P1-1/P2-3 istisnalarıyla).
- **`trashOpenBtn` doğru komutu mu çağırıyor?** Komut adı ve argüman anahtarı doğru (`open_in_finder`, `path`), ancak gönderilen değer `'~/.Trash'` backend tarafında genişletilmediği için düğme üretimde her zaman başarısız — P0-1.
- **Geliştirme Artıkları kartının butonu?** Kartta ayrı buton yok; yalnızca `qcCheckDev` checkbox'ı var ve `Temizle` üzerinden `Development` kategorisini backend'e doğru şekilde taşıyor (quick.rs:209). Kartın kendisi buton gibi davranmıyor (P2-5 yalnızca başlık tıklaması ile ilgili).

## 5. Genel Hüküm

Ekranın iskeleti sağlam: 7/7 tıklanabilir öğenin statik handler'ı var, hiçbir öğe "ölü" değil, IPC-null politikası spec'e uygun (sahte başarı yok), DTO alanları camelCase kontratıyla birebir eşleşiyor, komutlar kayıtlı ve kontrat testleriyle kapılı, navigasyonda otomatik tarama başlatılmıyor. Kritik sorun tek bir P0: **"Finder'da Aç" düğmesi tilda genişletmesi yapılmadığı için gerçek uygulamada her zaman başarısız** — kullanıcının bildirdiği hatanın en olası kaynağı budur; ikinci aday ise tarama yapılmadan `Temizle`'ye basıldığında backend hatasının "Bağlantı yok" sanısına dönüşmesi (P1-1/P1-2). P0-1 tek satırlık backend düzeltmesiyle, P1 kümesi ise hata ayrıştırma + tarama-öncesi bekçi + temizlik-sonrası yenileme ile kapatılabilir; P2 maddeleri kozmetik/tutarlılık düzeyindedir.
