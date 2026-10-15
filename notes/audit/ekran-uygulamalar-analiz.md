# Ekran Denetimi: Uygulamalar (`#view-uygulamalar`)

Tarih: 2026-10-14
Rol: Bağımsız denetçi (salt-okunur; bu rapor dışında dosyaya dokunulmadı)
Kapsam: `ui/index.html` (1054–1108), `ui/app.js` (1081–1192), `src/tauri_commands/apps.rs`, `src/scanner/apps.rs`, `src/scanner/selected.rs`, `src/scanner/mod.rs`, `notes/session-logs/2026-10-14-fe-yonlendirmeleri*.md`, `notes/audit/agy-fe3-fix-spec.md`

---

## 0. KULLANICI BİLDİRİMİ KÖK ANALİZİ: "Sadece 2 uygulama görünüyor"

Belirti birebir açıklandı. Listenin doldurma mekanizması **üç katmanlı sorun** içeriyor:

### Katman 1 (birincil kök): Liste statik demo HTML'si — tam olarak 2 satır

`#appsListContainer` (`index.html:1086`) boş bir konteyner DEĞİL; içine Stitch tasarımından gelme **2 adet sabitlenmiş mock satır** gömülü:

- `index.html:1087–1096` → **Slack.app** ("v4.36 • Paket: 240 MB • Artık Veri: 1.4 GB") + Kaldır butonu
- `index.html:1097–1106` → **Docker Desktop.app** ("v4.28 • Paket: 1.8 GB • Artık Veri: 8.2 GB") + Kaldır butonu

Dinamik doldurma **yalnızca** `appsScanBtn` tıklanınca çalışır (`app.js:1090–1109` → `invokeTauri('scan_apps')` → `installedApps` → `renderAppsList()`). Sayfa açılışında veya görünüm değişiminde `renderAppsList` hiç çağrılmaz (bu kısmı AGENTS.md güvenlik kuralına uygundur: "tarama asla otomatik başlamaz"). **Web önizlemede** (`window.__TAURI__` yok) `invokeTauri` her zaman `null` döner → hata toastı çıkar → statik 2 satır **kalıcı olarak** ekranda kalır. Kullanıcının gördüğü "2 uygulama" = bu 2 mock satır.

### Katman 2: IPC-null fallback "0 öğe" değil, "eski mock" gösteriyor

`scan_apps` başarısız olduğunda (web önizleme VEYA native pencerede komut hatası) kod listeye dokunmuyor; yalnızca toast basıyor (`app.js:1100–1103`). Başlangıç empty-state ("Tarama için Tara'ya basın") kavramı hiç yok — hatalı durum ile taranmamış durum aynı görünüyor.

### Katman 3: Native pencerede bile tarama kapsamı dar — gerçek uygulamalar listelenmez

- `apps.rs:49–51` `default_apps_dir()` = `home.join("Applications")` → **yalnızca `~/Applications`** taranır.
- `/Applications` (kullanıcının gerçek uygulamalarının çoğu burada) ve `/System/Applications` **hiç taranmaz**.
- `scanner/apps.rs:36–50`: yalnızca kökün **doğrudan `.app` uzantılı çocukları** sayılır (alt klasörlere inilmez), symlink ve aygıt-dışı öğeler elenir.

Bu makinede `~/Applications` içeriği: `Claude Code URL Handler.app` (tek `.app`), `Chrome Apps.localized`, `Comet Apps.localized`, `.DS_Store`, `.localized`. Yani native pencerede gerçek bir tarama **1 uygulama** döndürür. Ek not: `~/Applications` hiç olmayan bir makinede `SelectedRoot::open` → `open_verified_home` NotFound hatası verir; JS bu komut hatasını da IPC-null ile aynı şekilde yakalayıp **yanlış mesaj** ("Bağlantı yok: bu eylem uygulama penceresinde çalışır") gösterir — kullanıcı zaten uygulama penceresindedir.

### Filtre çipleri ve Kaldır butonları (özel odak soruları)

- **Filtre çipleri (Tümü (34) / Kullanıcı (22) / Sistem (12))**: id'siz, `data-filter`'sız, `class="app-filter-btn"`'siz (`grep app-filter-btn ui/` → 0 sonuç). `app.js`'te bu üç çipe hiçbir listener yok → **tamamen ölü**. Sayılar (34/22/12) de sabit sahtedir; hiçbir kod güncellemez. agy rehberi (Bölüm 2 Ekran 6, satır 663–666) ve `agy-fe3-fix-spec.md` bu çiplere `data-filter` + `activeAppFilter` state'i öngörüyordu; uygulanmamış.
- **Kaldır butonları**: statik 2 mock satırdaki butonlar `.app-uninstall-btn` sınıfına sahip değil ve JS yalnızca `renderAppsList()` çıktısındaki butonları bağlar (`app.js:1146`) → **statik Kaldır butonları ölü**. Dinamik satır butonları ise her render sonrası satır başına yeniden bağlanır (delegation yok ama innerHTML yeniden üretildiği için satır başına bağlama doğrudur, leak yok) → native pencerede ÇALIŞIR.
- **Satır seçimi / toplu kaldırma**: yok. Checkbox/seçim mekanizması, "seçili N uygulamayı kaldır" akışı ve toplu onay modalı mevcut değil; tek yol = satır başına Kaldır + tekli onay modalı (`showConfirmModal`, `app.js:1152–1157`). Toplu onay ileride `showConfirmModal`'ın `details: [...]` parametresiyle kolayca genişletilebilir.

---

## 1. TIKLANABİLİR ENVANTER

| Öğe | id | Statik handler (app.js) | Dinamik? | Beklenen yanıt | Durum |
|---|---|---|---|---|---|
| Uygulamaları Tara (hero) | `appsScanBtn` | VAR (1090) | Hayır | Native: liste dolar + başarı toastı; web: hata toastı, liste değişmez | KISMEN ÇALIŞIYOR |
| "Tümü (34)" çipi | YOK | YOK | Hayır | Liste filtrelemesi | ÖLÜ (P0) |
| "Kullanıcı (22)" çipi | YOK | YOK | Hayır | Liste filtrelemesi | ÖLÜ (P0) |
| "Sistem (12)" çipi | YOK | YOK | Hayır | Liste filtrelemesi | ÖLÜ (P0) |
| Arama kutusu | `appSearchInput` | VAR (1189, `input`) | Hayır | Canlı isim/yol filtresi | ÇALIŞIYOR (ancak tarama öncesi yanıltıcı — P1) |
| Slack.app satırı "Kaldır" | YOK | YOK | Hayır (statik mock) | Onay modalı → `uninstall_apps` | ÖLÜ (P0) |
| Docker Desktop satırı "Kaldır" | YOK | YOK | Hayır (statik mock) | Onay modalı → `uninstall_apps` | ÖLÜ (P0) |
| Dinamik satır "Kaldır" butonları | YOK (`.app-uninstall-btn` sınıfı + `data-path`/`data-name`) | Render sonrası satır başına bağlama (1146–1186) | Evet (`renderAppsList` şablonu) | Onay modalı → `uninstall_apps` → satır listeden düşer, toast, istatistik yenilenir | ÇALIŞIYOR (yalnız native) |
| Dinamik satır kartı (tümü) | YOK | YOK | Evet | — (seçilebilir değil, tıklanma amaçlı değil) | N/A (seçim mekanizması yok) |

Toplam tıklanabilir öğe: **10** (1 tara, 3 çip, 1 arama, 2 statik Kaldır, 3 dinamik Kaldır sınıfı). Bunun **5'i ölü** (3 çip + 2 statik Kaldır), 1'i koşullu.

---

## 2. HANDLER DOĞRULAMA ÖZETİ

- `appsScanBtn`: `DOMContentLoaded`'da `initApplicationsControls()` (app.js:314) ile bağlanır. Spin → `scan_apps` → `res.apps` → `renderAppsList()`. IPC-null'da toast, liste dokunulmaz. Dinamik içerik için event delegation KULLANILMIYOR; her `renderAppsList` çağrısında `container.querySelectorAll('.app-uninstall-btn')` ile satır başına yeniden bağlanıyor. innerHTML tamamen yeniden yazıldığı için bu geçerli bir örüntü (kayıp/çift listener yok).
- Filtre çipleri: bağlayan hiçbir kod yok (grep: `app-filter`, `activeAppFilter`, `appSortSelect` → app.js'te 0 eşleşme; HTML'de de yok).
- Statik Kaldır butonları: bağlayan hiçbir kod yok.
- `appSearchInput`: `input` → `renderAppsList`. `installedApps` boşken filtre sonucu 0 olur → "Uygulama bulunamadı." gösterilir (statik mock satırlar silinir).

---

## 3. DOM / IPC SÖZLEŞME DOĞRULAMASI

JS'in güncellediği tüm id'ler HTML'de mevcut: `appsScanBtn` ✓ (1069), `appSearchInput` ✓ (1082), `appsListContainer` ✓ (1086), `confirmModal`/`modalTitle`/`modalDesc`/`modalWarningBox`/`modalDetails`/`modalConfirmBtn`/`modalCancelBtn` ✓ (1526–1549), `toastRoot` ✓ (1557).

IPC alan eşleşmesi (`apps.rs` `#[serde(rename_all = "camelCase")]`):

| JS erişimi | Rust DTO | Sonuç |
|---|---|---|
| `res.apps` | `AppScanDto.apps` | ✓ |
| `app.sizeBytes ?? app.size_bytes` | `AppDto.size_bytes` → `sizeBytes` | ✓ |
| `uninstall_apps({ selection: [path] })` | `uninstall_apps(selection: Vec<String>)` | ✓ |
| `rep.movedCount` / `rep.freedBytes` | `AppCleanReportDto.moved_count` / `freed_bytes` → camelCase | ✓ |
| `res.issues` | `AppScanDto.issues` | Var, JS **kullanmıyor** (P2) |
| `app.lastModifiedUnixSeconds`, `app.complete` | `AppDto` içinde var | Var, JS **kullanmıyor** (P2) |
| `rep.failedCount`, `rep.issues` | `AppCleanReportDto` içinde var | Var, JS **kullanmıyor** (P2) |

Komutlar `main.rs:40–41`'de `generate_handler`'a kayıtlı; `tests/parity_commands.rs:212` (`scan_apps_lists_bundles`) ve `tests/ui_contract.rs:73–74` ile kapılı.

Mantık uyumsuzluğu: `renderAppsList`'te `/System` ön ekiyle "Sistem (Korumalı)" rozeti basılıyor (app.js:1122, 1133) — ama backend `/System` yolu **asla döndürmüyor** (yalnız `~/Applications`) → bu dal mevcut kapsamla ölü kod; "Sistem" çipi handler'ı bugün eklese bile her zaman boş kalırdı.

---

## 4. GÖRÜNÜR YANIT YOLLARI

1. **Native + Tara + başarılı**: liste dolar (bu makinede 1 satır), başarı toastı, çip sayıları yine 34/22/12 kalır (güncellenmez).
2. **Native + Tara + `~/Applications` yok/komut hatası**: hata toastı "Bağlantı yok: bu eylem uygulama penceresinde çalışır" — **yanlış/misleading mesaj** (gerçek sebep dizin yokluğu), liste değişmez.
3. **Web önizleme + Tara**: aynı yanlış toast, statik 2 mock satır kalır (kullanıcının bildirdiği durum).
4. **Arama (taramasız)**: 2 mock satır silinir, "Uygulama bulunamadı." görünür — tarama hiç yapılmadığı halde "bulunamadı" der (yanıltıcı).
5. **Statik çipler / statik Kaldır'lar**: hiçbir yanıt yok (P0).
6. **Dinamik Kaldır (native)**: onay modalı → Çöp'e taşıma → satır düşer + başarı toastı + istatistik yenilenir. İptal edilirse modal kapanır, hiçbir şey olmaz. IPC-null'da hata toastı.

---

## 5. HATA LİSTESİ

### P0

1. **Statik 2 satırlık mock liste başlangıç/kalıcı içerik** (`index.html:1087–1106`) — kullanıcının "sadece 2 uygulama" bildiriminin birincil kökü; tarama yapılmadan (veya web önizlemede hiçbir zaman) sahte Slack/Docker satırları gösteriliyor. Fix: konteyneri boş bırak ve "Listelemek için 'Uygulamaları Tara'ya basın" empty-state'i koy (otomatik tarama ASLA eklenmemeli — AGENTS.md güvenlik kuralı).
2. **3 filtre çipi tamamen handler'sız ve sayıları sabit sahte** (`index.html:1078–1080`). Fix: `agy-fe3-fix-spec.md`'teki gibi `data-filter` + `activeAppFilter` state + `renderAppsList` filtresi bağla, sayıları scan sonrası hesapla.
3. **Statik satırlardaki 2 "Kaldır" butonu handler'sız** (id/sınıf yok, JS yalnız dinamik render'a bağlanıyor). Fix: mock satırlar P0-1 ile silinince sorunu ortadan kalkar; kalıcı mock istenirse konteynere tek seferlik click-delegation ekle.
4. **`scan_apps` yalnız `~/Applications`'ın doğrudan `.app` çocuklarını tarıyor** (`apps.rs:49–51`, `scanner/apps.rs:36–50`) — `/Applications` ve `/System/Applications` kapsam dışı; native tarama bile kullanıcının gerçek uygulama envanterini listelemez (bu makinede sonuç: 1 uygulama). Fix: backend'e salt-okunur ek envanter kökleri ekle (`/Applications` envanter+aynı-aygıt Çöp taşıması, `/System/Applications` yalnız "Korumalı" listeleme) veya FE'de kapsamı açıkça belirtip çipleri daralt.

### P1

5. **Komut hatası ile IPC-null aynı mesaja düşüyor** — `~/Applications` yokluğu gibi backend hataları native pencerede "Bağlantı yok: bu eylem uygulama penceresinde çalışır" diye yanlış raporlanıyor (`app.js:38–52` catch-all). Fix: `invokeTauri` hatayı ayırt etsin (IPC yoksa bağlantı mesajı; komut Err'si onun metniyle toast).
6. **Hero "Artık Dosya Korumalı" rozeti + mock satırlardaki "Artık Veri: … GB" metni var olmayan özellik vaat ediyor** — backend kapsamında "uygulama artıkları" bilinçli olarak YOK (fe-yonlendirmeleri GÜNCELLEME 2) ve dinamik satırlarda artık veri hiç render edilmiyor. Fix: rozet ve artık-veri metnini kaldır (ya da "yakında" diye açıkça işaretle).
7. **Tarama öncesi arama "Uygulama bulunamadı." gösteriyor** — tarama hiç yapılmamışsa bu ileti yanıltıcı; mock satırlar sessizce siliniyor (`app.js:1116–1118`). Fix: `installedApps` boş + hiç tarama yapılmamışsa "Önce Tara" empty-state göster.
8. **`/System` korumalı rozet dalı ölü kod** — backend `/System` yolu döndürmediği için "Sistem (Korumalı)" rozeti ve (bağlansa bile) Sistem çipi hiçbir zaman dolamaz (`app.js:1122,1133`). Fix: P0-4 kapsam genişletilene kadar Sistem çipini gizle.

### P2

9. **`scan_apps` `issues` alanı ve `complete`/`lastModifiedUnixSeconds` alanları kullanılmıyor** — okunamayan/eksik paketler ve tarama uyarıları kullanıcıya görünmüyor. Fix: satıra "tam boyutlanamadı" çipi + toast'ta issues özeti.
10. **`uninstall_apps` yanıtındaki `failedCount`/`issues` yok sayılıyor** — kısmi başarısızlıkta "kaldırılamadı" genel mesajı basılıyor (`app.js:1176–1184`). Fix: failedCount > 0 ise issues'tan nedenleri toastla.
11. **Toplu seçim/Toplu kaldırma yok** — satır seçimi ve tek onaylı toplu kaldırma akışı tasarım gereği bekleniyor olabilir (CCleaner paritesi); mevcut kod tekil kaldırmayla sınırlı. Fix: satırlara checkbox + "Seçilenleri Kaldır" ve `showConfirmModal({ details: [...] })` ile toplu onay.
12. **Çip sayıları ve satır ikonları tasarım paritesini yitiriyor** — dinamik satırlarda hep aynı `apps` ikonu kullanılıyor (mock'ta satıra özel chat/terminal ikonu vardı). Fix: ikon çeşitliliği için isim tabanlı basit eşleme.

---

## 6. GENEL HÜKÜM

Ekran **üstten bakışta dolu, işlevsel olarak yarı bağlı** durumda: çalışan omurga (Tara → `scan_apps` → dinamik render → satır Kaldır → onay modalı → `uninstall_apps` → istatistik) doğru kurulmuş, IPC sözleşmesi alan alan eşleşiyor ve dinamik buton bağlama örüntüsü sağlam. Ancak ekranın **görünür kimliğini taşıyan parçalar sahte**: liste içeriği taranmayı bekleyen boş bir konteyner yerine 2 satırlık kalıcı mock, filtre çipleri üçü de ölü ve sayıları uydurma, statik Kaldır butonları ölü, hero ise var olmayan "artık dosya koruması"nı vaat ediyor. Kullanıcının "sadece 2 uygulama görünüyor" bildirimi üç bağımsız katmanın bileşimi: (1) statik 2 mock satır başlangıç ve fallback içeriği, (2) IPC-null/hata durumunda listenin eski haline dokunulmaması, (3) native taraferde bile `~/Applications`-dar kapsamlı arka uç taraması. Düzeltme sırası: önce mock'tan empty-state'e geçiş + çip/buton bağlama (P0-1..3, düşük risk), ardından arka uç kapsam kararı (P0-4, güvenlik kurallarıyla birlikte tasarlanmalı).
