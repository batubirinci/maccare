# Ekran Denetimi: Çift Dosyalar (`view-cift-dosyalar`)

Tarih: 2026-10-14
Denetçi: Bağımsız ön yüz denetim ajanı (salt okunur)
Denetlenen dosyalar: `ui/index.html` (satır 919–999), `ui/app.js` (`initDuplicateControls`, satır 865–1039), `src/tauri_commands/folders.rs` (kontrat), `notes/session-logs/2026-10-14-fe-yonlendirmeleri.md` (gereksinim)
Kullanıcı bildirimi: **"tespit edilen çiftlerde alt satıra (kopya satırı) tıklamak çalışmıyor"** — bildirimin doğrulama sonucu aşağıda.

---

## 1. Tıklanabilir Öğe Envanteri

Bu bölmede toplam **9 tıklanabilir öğe** var (5 `<button>` + 2 statik mock satır + 2 dinamik satır şablonu; karşılaştırma kartları görsel olarak tıklanabilir izlenim veriyor ama buton bile değil). Paylaşılan onay modalı butonları ayrıca not edilmiştir.

| # | Öğe | id | Statik handler | Dinamik? | Beklenen yanıt | Durum |
|---|---|---|---|---|---|---|
| 1 | `dupSelectFolderBtn` — "Klasör Seç & Tara" (hero) | `dupSelectFolderBtn` | VAR (app.js:956–965 → `pick_folder` → `scan_duplicates`) | Hayır | Uygulamada: rfd klasör seçici → tarama → liste yenilenir + başarı toast'ı. Web önizlemede: "Bağlantı yok" hata toast'ı | **ÇALIŞIYOR** (tek sağlam yol; ancak iptal edilirse bkz. P1-1) |
| 2 | Çip "~/Downloads (İndirilenler)" | **YOK** | VAR (app.js:968–978, `#view-cift-dosyalar .flex-wrap button` seçicisiyle) | Hayır | `scan_duplicates('Downloads')` → tarama | **P0 — İŞLEVSEL ÖLÜ**: göreli yol backend'te mutlak yol validasyonuna takılıyor, tarama hiçbir ortamda başarılı olamıyor (bkz. P0-2) |
| 3 | Çip "~/Documents (Belgeler)" | **YOK** | VAR (aynı seçici) | Hayır | `scan_duplicates('Documents')` → tarama | **P0 — İŞLEVSEL ÖLÜ** (aynı neden) |
| 4 | Çip "~/Desktop (Masaüstü)" | **YOK** | VAR (aynı seçici) | Hayır | `scan_duplicates('Desktop')` → tarama | **P0 — İŞLEVSEL ÖLÜ** (aynı neden) |
| 5 | Statik grup satırı "Final_Sunum_2026.pdf" | **YOK** | **YOK** | Hayır (HTML'e gömülü mock) | Satır seçilir, vitrin güncellenir | **P0 — ÖLÜ**: `cursor-pointer` var, hiçbir dinleyici bağlanmıyor (kullanıcı bildiriminin bir yarısı, bkz. P0-1) |
| 6 | Statik grup satırı "Xcode_Simulator_Image.dmg" ("alt satır") | **YOK** | **YOK** | Hayır (HTML'e gömülü mock) | Satır seçilir, vitrin güncellenir | **P0 — ÖLÜ**: bildirilen "alt satır" tam olarak bu; tıklama hiçbir yanıt üretmez (bkz. P0-1) |
| 7 | Dinamik grup satırı `.dup-group-item` (şablon: app.js:900–915) | YOK (`data-index` var) | YOK (render sonrası satır başına bağlanır, app.js:917–922) | **EVET** | Aktif grup değişir, vurgu + vitrin güncellenir | **ÇALIŞIYOR** (delegation yerine her render'da yeniden bağlama — işlevsel, ama klavye erişimi yok, P2-1; güncel JS'te delegation KULLANILMIYOR, container'a bağlı değil) |
| 8 | Vitrin kartları "Orijinal (Kilikli)" / "Gereksiz Kopya (**Seçili**)" | **YOK** | **YOK** | Kısmen (JS yeniden üretiyor, app.js:936–952) | Etiket "Seçili" diyor: karta tıklayarak tutulacak/kaldırılacak kopya değiştirilebilmeli | **P0/P1 — SEÇİM YOK**: kart tıklanabilir değil; hangi kopyanın gideceği kullanıcı tarafından değiştirilemiyor (bkz. P0-3) |
| 9 | `dupCleanBtn` — "Kopyayı Güvenle Çöp Sepeti'ne Taşı" | `dupCleanBtn` | VAR (app.js:980–1038 → onay modalı → `clean_duplicates`) | Hayır | Onay → aktif grupta keep dışı tüm kopyalar Çöp Sepeti'ne taşınır → başarı toast'ı | **KISMEN ÇALIŞIYOR**: stateId/keepIndex/removeIndexes akışı kontrata uygun (DOĞRU); ama yalnızca aktif tek grubu temizler, temizlik sonrası listeyi güncellemez ve state tüketildiği için ikinci tıklama hataya düşer (bkz. P1-2, P1-3) |
| + | `modalConfirmBtn` / `modalCancelBtn` (paylaşılan onay modalı) | VAR | VAR (app.js:240–241) | Hayır | Onay/vazgeç | ÇALIŞIYOR (tüm ekranlarla paylaşımlı) |

### Dinamik üretim özeti

- Liste satırları: `renderDuplicateGroups()` (app.js:890–954) — `dupGroupsList.innerHTML` tamamen yeniden yazılır, ardından **satır başına** `addEventListener` bağlanır (917–922). Event delegation **kullanılmıyor** (`dupGroupsList` container'ına hiç listener bağlanmamış).
- Vitrin kartları: aynı fonksiyon içinde `stage.querySelector('.grid.grid-cols-2').innerHTML` ile yeniden üretilir (936–952); içlerine asla listener eklenmez.

---

## 2. Handler / DOM / IPC Doğrulaması

**DOM id doğrulaması (hepsi index.html'de mevcut):** `dupSelectFolderBtn` (934), `dupGroupsList` (956), `dupComparisonStage` (975), `dupCleanBtn` (994), `toastRoot` (1557), `confirmModal` + `modalTitle/modalDesc/modalWarningBox/modalDetails/modalConfirmBtn/modalCancelBtn` (1526+). Eksik id yok.

**IPC dönüş alanları (backend `src/tauri_commands/folders.rs` ile birebir):** DTO'lar `#[serde(rename_all = "camelCase")]` ile serileşiyor — FE'nin okuduğu `stateId`, `groups[].keep`, `groups[].files[].path/sizeBytes` ve `movedCount/freedBytes` tümü mevcut ve doğru isimde. FE'nin gönderdiği `clean_duplicates({ stateId, groups: [{ groupIndex, keepIndex, removeIndexes }] })` argümanları `DuplicateCleanSelection` (camelCase deserialize, satır 47–53) ile tam eşleşiyor. **Alan adı hatası yok.**

**Backend davranışları (kritik):**
- `open_verified_home` (`src/scanner/mod.rs:76–79`) mutlak yol şartı koyuyor: göreli `"Downloads"` → `Err("home directory must be absolute")` → `scan_duplicates` `Err(String)` döner.
- `invokeTauri` (app.js:38–52) backend `Err`'ini `catch` ile yutup `null` döndürüyor; yani gerçek hata metni asla kullanıcıya ulaşmıyor, her şey "Bağlantı yok" toast'ına dönüşüyor.
- `scan_duplicates(folder: null)` → boş → **`home` (tüm ev dizini)** taranıyor (folders.rs:390–399); içteki `default_folder` (`~/Downloads`, satır 140–142) komut sarmalayıcısı yüzünden erişilemez — docstring ile davranış çelişiyor.
- `clean_duplicates` state'i `take_state` ile **tüketir** (folders.rs:114–119, 206): aynı `stateId` ile ikinci temizlik `Err("Tarama durumu bulunamadı")` verir.

---

## 3. Kullanıcı Bildiriminin Kök Analizi ("kopya satırına tıklamak çalışmıyor")

Bildirim **doğru** ve üç ayrı gerçek kökten kaynaklanıyor:

1. **Statik mock satırlar dinleyicisiz (ana kaynak).** index.html:957–970'teki iki satır (`Final_Sunum_2026.pdf` ve alt satır `Xcode_Simulator_Image.dmg`) `cursor-pointer` stili taşıyor ama satır seçim listener'ı yalnızca `renderDuplicateGroups` içinde **dinamik üretim sonrası** bağlanıyor (app.js:917–922). Tarama yapılmadığı sürece (ve web önizlemede her zaman) listede görünen tek şeyler bu ölü mock satırlar. Container'a (`dupGroupsList`) delegation da yok; olsaydı statik satırlar da kapsanacaktı.
2. **Çipler taramayı hiç başlatamadığı için mock satırlar asla gerçek veriyle değiştirilemiyor.** Çipler göreli isim (`'Downloads'` vb.) gönderiyor; backend mutlak yol şartıyla reddediyor; hata `invokeTauri` içinde yutulup "Bağlantı yok" toast'ı olarak yanlış etiketle gösteriliyor. Uygulama penceresinde bile çalışan tek tarama yolu `dupSelectFolderBtn`.
3. **"Kopya" kartında seçim mekanizması hiç yok.** Vitrindeki "Gereksiz Kopya (Seçili)" kartı (web) tıklanabilir değil; egui paritesindeki dosya başına "Tut" radyosu ve "En Yeni Koru / En Eski Koru" denetimleri (`src/views/selected_folder.rs:338, 1046–1056` ve agy-fe2 fix spec bölüm 3.3'te öngörülen tasarım) web ön yüzünde uygulanmamış. Kullanıcı kopyayı "seçmeye" çalıştığında hiçbir yanıt almaz.

---

## 4. Bug Listesi

### P0

- **P0-1 — Statik mock grup satırları ölü (kullanıcı bildirimi):** index.html:957–970'teki iki satıra hiçbir listener bağlanmıyor; tarama öncesi ve web önizlemede tıklamak yanıtsız. *Fix:* statik mock'u "Tarama başlatın" boş-durum kartıyla değiştir ve `dupGroupsList` container'ına tek seferlik event delegation (`e.target.closest('.dup-group-item')` + `data-index`) ekle.
- **P0-2 — Hızlı konum çipleri işlevsiz + yanıltıcı hata:** çipler `'Downloads'/'Documents'/'Desktop'` göreli isimlerini gönderiyor, `open_verified_home` mutlak yol şartıyla reddediyor, sonuç her ortamda "Bağlantı yok" toast'ı oluyor (uygulama penceresinde bile). *Fix:* backend'de göreli isimleri doğrulanmış home'a göre çöz (`home.join(folder)` — `scan_duplicates` sarmalayıcısında) veya FE'ye preset enum/mutlak home yolu sağla.
- **P0-3 — Kopya seçimi yapılamıyor (etiket "Seçili" ama seçilemez):** vitrinde tutulacak dosyayı değiştirecek hiçbir denetim yok; `keep` backend'in belirlediği indekse sabit. *Fix:* vitrine dosya başına "Tut" radyo düğmesi ve "En Yeni Koru / En Eski Koru" hızlı seçim butonlarını ekle (agy-fe2 spec'inde kod taslağı mevcut), seçimi `keepIndex`'e yansıt.

### P1

- **P1-1 — Klasör seçici iptali tüm ev dizini taraması başlatıyor:** uygulamada `pick_folder` iptali `null` döner, koşul `!window.__TAURI__` yüzünden atlanır ve `runDuplicateScan(null)` çalışır; backend boş klasörü `home`'a çevirir (folders.rs:392–397) → kullanıcı iptal ettiği halde tüm `~` taranır (docstring'in söylediği `~/Downloads` değeri; iç `default_folder` erişilemez). *Fix:* `picked` null ise taramayı iptal et; backendde `folder` boşsa `home` yerine `default_folder(home)` kullan.
- **P1-2 — Temizlik sonrası UI bayat + state tüketildiği için ikinci temizlik düşüyor:** `clean_duplicates` başarılıysa liste/sahne güncellenmez, `currentDupStateId` arkada tüketilmiş state'i gösterir; bir sonraki `dupCleanBtn` tıklaması `Err("Tarama durumu bulunamadı")` alır ve kullanıcı bunu yanlışlıkla "Bağlantı yok" olarak görür. *Fix:* başarıdan sonra temizlenen grubu listeden düşür (veya yeniden tara) ve `currentDupStateId`/grup state'ini sıfırla.
- **P1-3 — `activeDupGroupIndex` yeni taramada sıfırlanmıyor:** önceki geniş taramadan kalan indeks, küçük sonuçlu yeni taramada sınır dışı kalır → hiçbir satır vurgulanmaz, vitrin eski içerikte kalır, `dupCleanBtn` "Taşınacak kopya dosya bulunamadı" hatası verir. *Fix:* `runDuplicateScan` başında `activeDupGroupIndex = 0` yap.
- **P1-4 — Başlık özeti sabit mock veri:** "18 Grup • 3.8 GB Tasarruf" (index.html:954, id'siz) taramadan sonra hiçbir zaman güncellenmez. *Fix:* span'e id ver ve `renderDuplicateGroups` içinde gerçek grup sayısı/toplam tasarrufla yaz.
- **P1-5 — Onay/onam uyuşmazlığı:** onay modalı taşınacak dosyaları listelemiyor (`details` boş gönderiliyor) ve vitrin tek bir kopya kartı gösterirken `clean_duplicates` o gruptaki **N−1** kopyanın tamamını taşıyor. *Fix:* `details` alanına kaldırılacak dosya yollarını ekleyip "N kopya taşınacak" ifadesini netleştir.
- **P1-6 — Gerçek hata mesajları yutuluyor:** `invokeTauri`, backend `Err(String)`'ini `console.warn` ile yutup `null` döndürüyor; mutlak yol hatası, state-bulunamadı hatası vb. her zaman "Bağlantı yok: bu eylem uygulama penceresinde çalışır" diye gösteriliyor (uygulama penceresindeyken bile anlamsız). *Fix:* `invokeTauri` hatayı ayırt etsin (ör. `{ __error: mesaj }` dönüşü) ve `showResultMotion` çağrılarında gerçek hata metni kullanılsın.

### P2

- **P2-1 — Klavye/erişilebilirlik:** grup satırları `div.cursor-pointer`, `tabindex`/`role`/`aria` yok; çipler de id yerine metin eşleştirmeye bağımlı (AGENTS.md'in açıklayıcı erişilebilirlik etiketi şartıyla çelişir). *Fix:* satırları `<button>` yap veya `role="button" tabindex="0"` + Enter/Space desteği ekle.
- **P2-2 — Kırılgan çip seçicisi:** `#view-cift-dosyalar .flex-wrap button` bugün yalnızca 3 çibi yakalıyor (doğrulandı) ama görünüme eklenecek herhangi bir `flex-wrap`'li buton yanlışlıkla tarama tetikler. *Fix:* çiplere `data-preset="downloads|documents|desktop"` verip tek sorguyla bağla.
- **P2-3 — `scan_duplicates` `issues` alanı görüntülenmiyor:** kısmi tarama sorunları kullanıcıdan gizli kalıyor. *Fix:* `issues` boş değilse bilgi toast'ı göster.
- **P2-4 — 0 sonuçlu taramada vitrin bayat:** `renderDuplicateGroups` boş durumda listeyi yazıp `return` ettiği için vitrin önceki taramanın (veya mock) içeriğinde kalıyor. *Fix:* boş durumda vitrinde de "bulunamadı" mesajı göster.
- **P2-5 — Kullanılmayan DTO alanları:** `modifiedUnixSeconds` ve `kind` backend'ten geliyor ama FE hiç kullanmıyor (En Yeni/Eski Koru için gerekli veri zaten mevcut — P0-3 ile birlikte değerlendirilmeli).

---

## 5. Genel Hüküm

Ekran **kısmen bağlanmış** durumda: id'li iki ana buton (`dupSelectFolderBtn`, `dupCleanBtn`) ve onay modalı zinciri kontrata uygun çalışıyor, dinamik grup satırları render-sonrası bağlamayla işlevsel ve IPC alan adları backend DTO'larıyla birebir doğru. Ancak kullanıcının bildirdiği hata gerçek ve üç katmanlıdır: **(1)** tarama öncesi listede görünen statik mock satırlar hiçbir dinleyiciye sahip değil (event delegation olmadığı için kapsanmıyor), **(2)** hızlı konum çipleri göreli yol gönderdiği için backend'in mutlak yol validasyonunda her koşulda başarısız oluyor ve hata yanıltıcı biçimde "Bağlantı yok" olarak etiketleniyor — böylece gerçek veri hiç gelmiyor ve mock satırlar yerinden hiç kalkmıyor, **(3)** "Gereksiz Kopya (Seçili)" kartında seçim mekanizması hiç yok (egui paritesindeki "Tut" radyosu ve En Yeni/Eski Koru denetimlerinin web karşılığı yok). Bunlara ek olarak state-tüketimi ve bayat indeks nedeniyle çoklu grup temizliği güvenilmez. Ekranın tek başına güvenle kullanılabilmesi için P0-1/2/3 ve P1-1/2/3'ün birlikte giderilmesi gerekir.
