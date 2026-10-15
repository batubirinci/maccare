# UX Düzeltme Paketi — Uygulama Planı (2026-10-15)

Kaynak spec: `docs/superpowers/specs/2026-10-15-ux-düzeltme-paketi.md` (bu oturumda okundu).
Bu plandaki tüm satır referansları bu oturumda depoda doğrulandı; doğrulanamayan tek iddia spec'in ta Magnitude alıntısı olan tauri-utils config birleştirme davranışıdır (harici, kod okunmadı — spec'in aktardığıyla korunur).

Değişmez kurallar (AGENTS.md, özet): kalıcı silme YOK (aynı-aygıt Çöp Sepeti: rename no-clobber veya native recycle); testler YALNIZCA tempfile + sahte backend; tarama asla otomatik başlamaz, başlangıç envanteri salt-okunur kalır; Türkçe UI; mevcut id sözleşmeleri (`dup*|photos*|apps*|startup*|qc*|sys*|pref*|theme*`) KORUNUR; shell komutlarında `rtk` öneki; paralel ajanın dosyalarına dokunulmaz.

---

## 0. Ajan sahipliği ve paralellik modeli

Üç ajan AYNI ANDA başlar; sahiplik dosya-bazlı ve çakışmazdır:

| Ajan | Dosyalar (YALNIZCA) |
|---|---|
| **A-W1** | `ui/index.html` |
| **A-W2** | `ui/app.js` |
| **A-W3** | `src/**`, `Cargo.toml`, `tauri.conf.json`, `Info.plist` (yeni; tauri.conf.json bütünleyicisi — bkz. §7), `tests/**` |

Ajanlar arası tek dikiş **§1 Sözleşme Tablosu**dur: A-W1 markup'ı bu id/`data-*`/sınıf adlarıyla üretir, A-W2 davranışı aynı adlara bağlar, A-W3 bu adların tamamını `tests/ui_contract.rs` sözleşme testlerinde doğrular. Kimse diğerinin dosyasını okumak zorunda değildir; tablo tek doğruluk kaynağıdır.

Paralel güvenlik kuralları:

- A-W2, tüm yeni dinleyicileri mevcut null-guard deseniyle kurar (`ui/app.js:2590-2596`'daki `if (el) el.addEventListener` biçimi). A-W1'in markup'ı gecikirse JS hata vermez, özellik sessiz kapalı kalır.
- A-W3, UI sözleşme testlerini önce RED olarak yazar; GREEN, A-W1/A-W2 teslimlerine bağlıdır. A-W3 kendi turunun kapısını **Rust yüzeyi GREEN + sözleşme testleri RED→beklemede** olarak raporlar; `ui_contract` GREEN'ı yalnızca §6 entegrasyon kapısında değerlendirilir.
- `ui/index.html` ve `ui/app.js`'de revert/rebase yok; her ajan yalnız kendi diff'ini üretir. Git işlemleri (commit) yalnızca ajanların tamamı bitince koordinatörce yapılır.

Bağımlılık sırası: A-W1 ∥ A-W2 ∥ A-W3 → entegrasyon kapısı (§6). Ajanlar arasında başka sıra bağı yoktur.

---

## 1. Sözleşme Tablosu (üç ajanın ortak kılavuzu — değiştirilemez)

Mevcut ve KORUNACAK sözleşmeler (bunlara dokunan görev yoktur): `dupSortSelect`, `dupGroupsList`, `dupSummary`, `dupEmptyState`, `dupCleanBtn`, `dupOrig*`/`dupCopy*`, `dupCopiesList`, `photosScanBtn`, `photosCleanBtn`, `photosReviewPanel`, `photo-select-cb`, `appSearchInput`, `appsFilterAll|User|System`, `appsListContainer`, `appsEmptyState`, `startupScanBtn`, `startupListContainer`, `startupCountBadge`, `browserScanBtn`, `browserCleanBtn`, `browserSafariCard|ChromeCard|FirefoxCard`, `browser-size-label[data-browser][data-category]`, `statsRangeAll|30`, `statsHistoryTableBody`, `confirmModal`.

Yeni sözleşmeler:

| Amaç | id / öznitelik | Değerler / notlar |
|---|---|---|
| Pane drag şeridi | her `view-*` pane'inin ilk çocuğu `<div data-tauri-drag-region>` | `h-8`–`h-12`, içi boş, `aria-hidden="true"` |
| Hero drag zemini | her hero `<section>` içinde `<div class="absolute inset-0 z-0" data-tauri-drag-region">` | mevcut içerik sarmalayıcısı `relative z-10` yapılır (Genel Bakış'ta zaten var: `index.html:803`) |
| Dup sticky bar | `dupStickyBar` → içinde `dupStickySummary` + **taşınan** `dupCleanBtn` | `sticky bottom-0`, `data-view="cift-dosyalar"` pane'i içinde; `dupCleanBtn` id'si ve `#dupCleanBtn` trashTarget referansı (`app.js:2044`) değişmez |
| Dup tür filtresi | `dupTypeFilterChips` → `dupTypeAll`, `dupTypeVideo`, `dupTypeImage`, `dupTypeArchive`, `dupTypeDoc` | `data-kind="all\|video\|image\|archive\|doc"`; `dupSortSelect` yanına (`index.html:1492-1499`) |
| Fotoğraf filtre çipleri | `photosFilterChips` → `photosFilterAll`, `photosFilterSimilar`, `photosFilterBlurry`, `photosFilterDark`, `photosFilterScreenshot` | `data-filter="all\|similar\|blurry\|dark\|screenshot"`; sayaçlar `<span data-count-for="<filter>">`; etiketler `photoCandidateReasons` çıktısıyla eşleşir (Bulanık/Karanlık/Ekran Görüntüsü/Benzer Kopya, `app.js:2192-2199`) |
| Lightbox | `photoLightbox` (role=dialog), `photoLightboxImg`, `photoLightboxName`, `photoLightboxPath`, `photoLightboxClose` | `confirmModal` (`index.html:2241`) deseninde `fixed inset-0 z-50 hidden` |
| Fotoğraf sticky bar | `photosStickyBar` → `photosStickySummary` + **taşınan** `photosCleanBtn` | `photosCleanBtn` id'si korunur (`app.js:2081` dinleyici id tabanlı) |
| Nabız animasyonu | CSS `.btn-pulse`; bastırma `body.reduce-motion .btn-pulse { animation: none !important; }` | `index.html:672-679` reduce-motion bloğunun yanına + `html.dark` karşılıkları (`<style id="maccare-dark">`, `index.html:161`) |
| Uygulama sıralama | `appsSortSelect` | `value="size-desc" (selected) \| "name-asc" \| "name-desc"` |
| Başlangıç özet + filtre | `startupSummaryTotal`, `startupSummaryActive`, `startupFilterChips` → `startupFilterAll`(`data-source="all"`), `startupFilterSystem`(`data-source="system"`), `startupFilterUser`(`data-source="user"`), `startupFilterBoot`(`data-state="boot"`), `startupFilterAlways`(`data-state="always"`), `startupSearchInput` | mevcut `startupListContainer`/`startupCountBadge` korunur |
| Başlangıç grupları | dinamik grup başlığı: `<div class="startup-group-title" data-group="system\|user\|session">` | Sistem Hizmetleri / Kullanıcı Öğeleri / Oturum Öğeleri; satırda katlanır yol detayı `data-detail` + `startup-detail-row` sınıfı |
| Tarayıcı filtresi | `browserFilterChips` → `browserFilterAll`, `browserFilterSafari`, `browserFilterChrome`, `browserFilterFirefox` (`data-browser="all\|Safari\|Chrome\|Firefox"`); kategori: `browserCategoryFilter` çipleri (`data-category="<kategori>"`) | tarayıcı adları `scan_browser` entries `browser` alanıyla birebir (`app.js:1452-1472`); kategori çipleri kartlardaki `data-category` değerlerini kullanır |
| İstatistik kategori filtresi | `statsCategoryFilter` → `statsCatAll` + `data-cat="<anahtar>"` çipleri | anahtarlar `categoryNames` sözlüğünün anahtarlarıdır (`app.js:2992-3010`): Önbellek, Günlük, Tarayıcı, Yinelenen, Fotoğraf, Uygulama, Geliştirme, Diğer |
| Asset protocol (config) | `tauri.conf.json` → `app.security.csp` = `default-src 'self'; img-src 'self' asset: http://asset.localhost data:`; `app.security.assetProtocol.enable: true`; `scope`: `$HOME/Downloads/**`, `$HOME/Pictures/**`, `$HOME/Desktop/**`, `$HOME/Documents/**` | 4 bilinen kök = `folders.rs:151-153` kümesi; `withGlobalTauri` (`tauri.conf.json:14`) sayesinde `window.__TAURI__.core.convertFileSrc` |
| Info.plist | `NSAppBundlesUsageDescription`, `NSAppleEventsUsageDescription` | Türkçe açıklama metinli; dosya `tauri.conf.json` yanı |
| Recycle dikişi (Rust) | `pub trait RecycleBackend { fn recycle(&mut self, path: &Path) -> io::Result<()>; }` + `pub struct FallbackAppTrash<P: AppTrashBackend, R: RecycleBackend>` → `impl AppTrashBackend for FallbackAppTrash` | `AppTrashBackend` (`src/cleanup.rs:178-180`) imzası değişmez |

---

## 2. A-W1 — YALNIZCA `ui/index.html`

Ortak kurallar: mevcut kart desenini takip et (`border-2 border-[#2C3442] rounded-2xl shadow-[...]`); Türkçe etiketler; her yeni görsel sınıf için `<style id="maccare-dark">` içine `html.dark` karşılığı; filtre eklenmeyen sayfalara (Genel Bakış, Sistem İzleme, Ayarlar — spec madde 7) filtre EKLENMEZ.

### W1-1 — Pencere sürükleme zemini (spec madde 1)

- **Dosya:** `ui/index.html`
- **Dikiş:** (a) Her `view-*` pane'inin ilk çocuğu olarak `h-8`–`h-12` içi boş `<div data-tauri-drag-region aria-hidden="true">` şeridi — pane yapısı `index.html:798`'den itibaren (`view-genel-bakis` … `view-ayarlar`, 10 pane). Kenar çubuğundaki mevcut şerit (`index.html:687`) olduğu gibi kalır. (b) Her hero `<section>`'una (`relative overflow-hidden` deseni `index.html:800`, `:1608`, `:1736`, `:1774`, `:1849` …) `absolute inset-0 z-0` bir `<div data-tauri-drag-region">` zemin katmanı; bölümün mevcut içerik sarmalayıcısı `relative z-10` ile üstte tutulur (butonlar/girişler sürüklemeye düşmez).
- **Kabul:** `rtk cargo test --test ui_contract drag_regions_present_in_every_view_pane` ve `hero_sections_carry_drag_backdrop` (A-W3'ün yazdığı testler; W1-1 tamamlanana kadar RED). Manuel: üst şeritten ve hero boş zemininden pencere taşınır; Coral buton/arama girişi tıklanabilir kalır (§6 canlı liste).
- **Tahmini satır:** ~35 (10 şerit + ~8 hero zemini/z-10 düzenlemesi).

### W1-2 — Çift Dosyalar sticky alt eylem çubuğu (spec madde 2)

- **Dosya:** `ui/index.html`
- **Dikiş:** Mevcut alt footer (`index.html:1587-1600`) `dupStickyBar` kimliğiyle `sticky bottom-0` alt bara dönüştürülür (pane scroll kapsayıcısında; güvenlik notu metni korunur). `dupCleanBtn` butonu (`:1596`) **aynı id ve aynı class dizisiyle** bu bara taşınır; yanına `dupStickySummary` seçim sayacı eklenir. Boş durumda bar `hidden` başlar (JS yönetir). `dupGroupsList` (`:1502`) ve sağ kolon (`:1480` `lg:grid-cols-12`) yerinde kalır.
- **Kabul:** `rtk cargo test --test ui_contract dup_clean_button_lives_in_sticky_bar` (RED→GREEN). Manuel: 30+ grup uzunluğunda listede buton ekranın alt kenarında görünür (§6).
- **Tahmini satır:** ~20.

### W1-3 — Çift Dosyalar tür filtresi çipleri (spec madde 7)

- **Dosya:** `ui/index.html`
- **Dikiş:** `dupSortSelect` satırının yanına (`index.html:1491-1499` aralığına) `dupTypeFilterChips` çip grubu: Tümü/Video/Görsel/Arşiv/Belge — §1'deki id + `data-kind` değerleriyle, mevcut çip görsel deseniyle (`bg-primary-container` aktif / `bg-surface-container-lowest` pasif, `appsFilter*` desenine benzer).
- **Kabul:** `rtk cargo test --test ui_contract duplicate_type_filter_chip_contract` (RED→GREEN).
- **Tahmini satır:** ~12.

### W1-4 — Fotoğraflar: lightbox modalı + filtre çipleri markup'ı (spec madde 3 + 4)

- **Dosya:** `ui/index.html`
- **Dikiş:** (a) `confirmModal`'ın yanına (`index.html:2241` civarına) `photoLightbox` diyaloğu: `fixed inset-0 z-50 hidden` zemin + `photoLightboxImg` (büyük görsel) + `photoLightboxName` + `photoLightboxPath` (tam yol) + `photoLightboxClose` — mevcut modal kart stiliyle. (b) İnceleme panelinin üstünde görünecek `photosFilterChips` çip grubu: Tümü/Benzer/Bulanık/Karanlık/Ekran Görüntüsü, §1'deki id + `data-filter` + `data-count-for` sayaç span'leri (panelin kendisi `app.js:2202-2207`'de dinamik üretildiği için çip grubu panelin üstünde ayrı statik kart olarak `view-fotograflar` pane'ine eklenir). (c) `photosStickyBar`: `photosCleanBtn` (`index.html:1626`, aynı id ile) hero'dan pane altındaki sticky bara taşınır + `photosStickySummary`.
- **Kabul:** `rtk cargo test --test ui_contract photo_lightbox_markup_exists`, `photo_filter_chip_contract` (RED→GREEN).
- **Tahmini satır:** ~55.

### W1-5 — Nabız butonu CSS + dark karşılıkları (spec madde 5)

- **Dosya:** `ui/index.html`
- **Dikiş:** Ana `<style>` bloğunda reduce-motion bloğunun yanına (`index.html:666-679` civarı) `@keyframes` + `.btn-pulse` kuralı (hafif ölçek/parlama; seçim yokken CTA'ya uygulanacak) ve `body.reduce-motion .btn-pulse { animation: none !important; }` bastırması. `maccare-dark` bloğuna (`:161`) yeni yüzeylerin (sticky barlar, çipler, lightbox) `html.dark` karşılıkları. Yeni sınıflar W1-2/W1-4 markup'ıyla aynı isimlerde.
- **Kabul:** `rtk cargo test --test ui_contract btn_pulse_rule_and_reduce_motion_suppression` (RED→GREEN). Manuel: Ayarlar'dan hareket azaltma açıkken nabız durur (§6).
- **Tahmini satır:** ~25.

### W1-6 — Uygulamalar sıralama seçicisi (spec madde 7)

- **Dosya:** `ui/index.html`
- **Dikiş:** Arama/filtre çubuğuna (`index.html:1750-1757`) `appsSortSelect` (§1 değerleri), `dupSortSelect` (`:1494`) görsel deseniyle, Türkçe seçenek adlarıyla.
- **Kabul:** `rtk cargo test --test ui_contract apps_sort_select_contract` (RED→GREEN).
- **Tahmini satır:** ~8.

### W1-7 — Başlangıç bölümü refinement markup'ı (spec madde 8)

- **Dosya:** `ui/index.html`
- **Dikiş:** `view-baslangic` içinde (`index.html:1772-1843`): (a) Özet kartı (`startupSummaryTotal`, `startupSummaryActive`) — salt-okunur denetim kimliği korunur (`:1782` pülü, `:1795-1802` bilgi kutusu yerinde kalır). (b) Filtre çubuğu: `startupFilterChips` (Sistem/Kullanıcı + `[Açılışta Çalışır]`/`[Sürekli Aktif]` durum çipleri, §1 `data-source`/`data-state`) + `startupSearchInput`. (c) Tür rehberi kartları (`:1804-1826`) grup başlıklarıyla uyumlu biçimde sadeleştirilir; satırlar dinamik üretildiği için (`app.js:2663`) satır şablonu JS'te kalır — burada yalnızca `startupListContainer`'ın (`:1837`) üstünde grup başlığı tutucuları ve `startup-detail-row` katlanır satır sınıfının stil tanımı eklenir.
- **Kabul:** `rtk cargo test --test ui_contract startup_group_and_filter_contract` (RED→GREEN).
- **Tahmini satır:** ~50.

### W1-8 — Tarayıcı + İstatistik filtre markup'ı (spec madde 7)

- **Dosya:** `ui/index.html`
- **Dikiş:** (a) `view-tarayici-temizligi`: kart ızgarasının üstüne (`browserScanBtn`/`browserCleanBtn` çubuğu altına, `index.html:1240-1244` sonrası) `browserFilterChips` (Tümü/Safari/Chrome/Firefox, §1 `data-browser`) + `browserCategoryFilter` (kategori çipleri). (b) `view-istatistikler`: aralık çiplerinin yanına (`statsRangeAll|30`, `:2052-2055`) `statsCategoryFilter` (Tümü + 8 kategori, §1 `data-cat`). Mevcut tarih aralığı sözleşmesine dokunulmaz (`statsFilterRange`, `app.js:2927`).
- **Kabul:** `rtk cargo test --test ui_contract browser_filter_chip_contract stats_category_filter_contract` (RED→GREEN).
- **Tahmini satır:** ~30.

**A-W1 toplam tahmini:** ~235 satır (tek dosya).

---

## 3. A-W2 — YALNIZCA `ui/app.js`

Ortak kurallar: her yeni dinleyici null-guard'lı (`if (el) ...` deseni, `app.js:2590-2596`); mevcut id sözleşmeleri korunur; hiçbir filtre yeni tarama/komut tetiklemez (istisna yok); yeni motion davranışı yalnız `MacCareMotion` (`app.js:183`) + `body.reduce-motion` üzerinden.

### W2-1 — Lightbox aç/kapa + convertFileSrc (spec madde 3)

- **Dosya:** `ui/app.js`
- **Dikiş:** `renderPhotosReviewPanel` civarına (`app.js:2229` itibarıyla; satır render `:2271-2289`) tıklanabilir satır/başlık bağlama: tıklamada `photoLightbox` açılır, `img.src = window.__TAURI__.core.convertFileSrc(photo.path)`, `photoLightboxName` dosya adı, `photoLightboxPath` tam yol. Kapatma: `photoLightboxClose` tıklaması, zemin tıklaması, ESC (tek `keydown` dinleyicisi). `window.__TAURI__` yoksa satır tıklaması lightbox'ı açmaz (sessiz guard, mevcut `:640-643` deseni). Seçim onay kutusu tıklaması lightbox tetiklemez (yalnız ad/yol alanı, `stopPropagation` onay kutusunda).
- **Kabul:** `rtk cargo test --test ui_contract app_js_uses_convert_file_src` (RED→GREEN; A-W3 testi). Manuel: scope içi görsel açılır, scope dışı yol yüklenmez (§6).
- **Tahmini satır:** ~45.

### W2-2 — Fotoğraf filtre mantığı (spec madde 4)

- **Dosya:** `ui/app.js`
- **Dikiş:** `let photosActiveFilter = 'all'` (modül kapsamı, `currentPhotos` tanımının yanına `:2067-2077` civarı). `renderPhotosReviewPanel` içinde (`:2247-2251`) adaylar üretildikten sonra: çip sayıları `data-count-for` span'lerine yazılır; aktif filtre `reasons` dizisine uygulanır (`similar` → Benzer Kopya etiketi, `blurry` → Bulanık, `dark` → Karanlık, `screenshot` → Ekran Görüntüsü; etiketler `photoCandidateReasons` çıktıları, `:2192-2199`). Seçim yalnız görünür satırlarda: `cleanBtn.disabled` mantığı (`:2215`) ve seçim okuma (`:2361`) filtrelenmiş kümeyle tutarlı kalır; filtre değişimi seçimi sıfırlamaz, gizli seçimler temizliğe gider (görünürlük yalnız listeyedir) — güvenli davranış: gizli kalan seçimler özet sayacında görünür kalır.
- **Kabul:** `rtk cargo test --test ui_contract photo_filter_chip_contract` (RED→GREEN). Manuel: her çip ızgarayı doğru alt kümeye düşürür (§6).
- **Tahmini satır:** ~40.

### W2-3 — Çift Dosyalar tür filtresi (spec madde 7)

- **Dosya:** `ui/app.js`
- **Dikiş:** `initDuplicateControls` içinde (`app.js:1633` itibarıyla) `dupTypeFilterChips` dinleyicisi + `let activeDupTypeFilter = 'all'` (mevcut `activeDupGroupIndex` yanına, `:1631`). `renderDuplicateGroups` (`:1868`) grup listesini çizmeden önce grup dosya adı uzantısına göre filtreler: video `mp4|mov|avi|mkv|webm|m4v`, görsel `jpg|jpeg|png|gif|webp|heic|tiff|bmp|svg`, arşiv `zip|rar|7z|tar|gz|dmg|pkg`, belge `pdf|doc|docx|txt|md|rtf|xls|xlsx|ppt|pptx|csv`; `all` hepsi. Filtre hiçbir gruba uymazsa mevcut boş-durum deseninde "Bu türde çift grup yok" satırı. Karşılaştırma vitrini ve temizlik akışı (`:2020-2059`) tek grup üzerinden çalışmaya devam eder; filtre yalnızca sol listeyedir.
- **Kabul:** `rtk cargo test --test ui_contract duplicate_type_filter_chip_contract` (RED→GREEN).
- **Tahmini satır:** ~35.

### W2-4 — Uygulamalar sıralaması (spec madde 7)

- **Dosya:** `ui/app.js`
- **Dikiş:** `appsSortSelect` dinleyicisi `appSearchInput` deseniyle (`app.js:2595-2597`); `renderAppsList` (`:2469`) içinde mevcut `filtered` dizisi (`:2497-2501`) çizilmeden önce sıralanır: `size-desc` → `sizeBytes` azalan, `name-asc|name-desc` → `name` `localeCompare('tr')`. Sıralama istemci tarafıdır; arama + kaynak filtresiyle birleşir.
- **Kabul:** `rtk cargo test --test ui_contract apps_sort_select_contract` (RED→GREEN). Manuel: sıralama + arama birlikte çalışır (§6).
- **Tahmini satır:** ~20.

### W2-5 — Başlangıç: gruplama + filtre + render + açıklama sözlüğü (spec madde 8)

- **Dosya:** `ui/app.js`
- **Dikiş:** `initStartupControls` (`app.js:2603` itibarıyla; satır render `:2663-2669`) yeniden düzenlenir: (a) tarama sonrası `items` üç gruba ayrılır — `system` (LaunchDaemon + `/Library/LaunchAgents`), `user` (`~/Library/LaunchAgents`), `session` (Login/kimlik `kind` alanından); grup başlıkları `startup-group-title` + `data-group` (§1). (b) Özet kartı sayaçları: toplam öğe ve açılışta çalışan sayısı (`startupSummaryTotal`/`startupSummaryActive`; "açılışta çalışan" = `RunAtLoad`/boot işaretli öğe sayısı, tarama alanlarından). (c) Filtreler: kaynak + durum çipleri ve `startupSearchInput` — hepsi istemci tarafı, yalnız render'ı etkiler. (d) Her satır: ad + tek satır Türkçe açıklama + mevcut durum pülü deseni (`[Açılışta Çalışır]`/`[Sürekli Aktif]`); açıklama statik sözlükten (bilinen hizmetler; örn. `com.apple.*` sistem görevleri, Spotlight, update daemon'ları ~8-12 giriş) bilinmeyenler için "Sistem başlangıç görevi; ne işe yaradığından emin değilseniz dokunmayın." (e) Yol detayı `startup-detail-row` katlanır satır (satır başlığına tıklayınca açılır/kapanır; `aria-expanded` ile). **Envanter salt-okunur kalır** — davranış eklenmez, yalnızca `scan_startup` (`:2615`) sonrası render değişir.
- **Kabul:** `rtk cargo test --test ui_contract startup_group_and_filter_contract` (RED→GREEN); mevcut `tests/parity_system.rs` startup testleri değişmeden geçmeli (A-W3 kapısı). Manuel: katlanır yol, çipler, özet kartı (§6).
- **Tahmini satır:** ~95.

### W2-6 — Tarayıcı + İstatistik filtre mantığı (spec madde 7)

- **Dosya:** `ui/app.js`
- **Dikiş:** (a) Tarayıcı: `initBrowserControls` içinde (`app.js:1429` itibarıyla; `lastScannedBrowserEntries` `:1450`) `browserFilterChips` dinleyicisi — seçili tarayıcı dışındaki kartları (`browserSafariCard|ChromeCard|FirefoxCard`, `index.html:1263/1306/1349`) soluklaştırır (`opacity` + `ring` vurgu, sınıf değişimi); `browserCategoryFilter` çipleri her kartta `data-category` etiketli satırları gizler/gösterir. Filtreler yalnız görünürlük; `scan_browser`/`clean_browser` sözleşmelerine dokunulmaz. (b) İstatistik: `statsCategoryFilter` dinleyicisi + `let statsActiveCategory = 'all'`; `updateStatisticsUI` içindeki geçmiş tablosu dalında (`:3025` itibarıyla) satırlar `item.category` ile filtrelenir (anahtarlar `categoryNames`, `:2992-3010`); KPI/breakdown hesabı değişmez (yalnız tablo satırları filtrelenir — KPI'lar tarih aralığına bağlı kalır).
- **Kabul:** `rtk cargo test --test ui_contract browser_filter_chip_contract stats_category_filter_contract` (RED→GREEN). Manuel: her ekranda filtre+arama birlikte (§6).
- **Tahmini satır:** ~55.

### W2-7 — CTA 'bana dokun' nabız bağlama (spec madde 5)

- **Dosya:** `ui/app.js`
- **Dikiş:** Mevcut seçim durum güncellemelerine (`dupCleanBtn` için temizlik/selection akışı `app.js:1635-2060` içindeki mevcut güncelleme noktaları; `photosCleanBtn` için `updatePhotosSelectionSummary`/`cleanBtn.disabled` `:2215`) bağlama: seçim YOK ve tarama varsa butona `.btn-pulse` eklenir; seçim olduğunda kaldırılır. Sınıf yalnız `MacCareMotion`'ın `body.reduce-motion` gövde sınıfıyla bastırıldığı mevcut mekanizmayla uyumlu — yeni motion yolu açılmaz; `setCachedReduceMotion` (`:620-623`) çağrı zinciri değişmez. Sticky bar'a taşınan butonların id'leri aynı olduğundan mevcut dinleyiciler aynen çalışır.
- **Kabul:** `rtk cargo test --test ui_contract btn_pulse_rule_and_reduce_motion_suppression` (RED→GREEN). Manuel: seçim yokken nabız, seçimde durur, reduce-motion'da hiç başlamaz (§6).
- **Tahmini satır:** ~25.

**A-W2 toplam tahmini:** ~315 satır (tek dosya).

---

## 4. A-W3 — `src/**` + `Cargo.toml` + `tauri.conf.json` + `Info.plist` + `tests/**`

Ortak kurallar: RED-önce (her yeni davranış için önce başarısız test, komut çıktısıyla RED gözlenir); testler YALNIZCA `tempfile` + sahte backend; gerçek TCC/Finder/osascript yolu test EDİLEMEZ (§6 manuel adımı olarak kalır); `ui/index.html` ve `ui/app.js`'ye dokunulmaz — sözleşme testleri `include_str!` ile bunları yalnız OKUR.

### W3-1 — Asset protocol + Info.plist + config sözleşme testleri (spec madde 1-config + 3)

- **Dosyalar:** `tauri.conf.json`, `Info.plist` (yeni), `tests/ui_contract.rs`
- **Dikiş:** `tauri.conf.json` `app` bölümüne (`:13-26`) `security` eklenir: §1'deki CSP + `assetProtocol` (`enable: true`, scope tam olarak 4 dizin). `Info.plist` dosyası `tauri.conf.json` yanı oluşturulur: `NSAppBundlesUsageDescription` + `NSAppleEventsUsageDescription` (Türkçe metin; gerekçe spec madde 6 — birleştirme Tauri'ye ait). `tests/ui_contract.rs`'e (mevcut `include_str!` deseni `:7-8`) `INDEX_HTML` + `TAURI_CONF` + `INFO_PLIST` sabitleri ve testler: `tauri_asset_protocol_config` (parse edilmiş JSON'da `enable`, scope kümesi birebir 4 dizin, CSP'te `asset:` ve `http://asset.localhost`), `info_plist_declares_app_management_usage` (iki anahtar var), `app_js_uses_convert_file_src` (`app.js` içinde geçiyor), `drag_regions_present_in_every_view_pane`, `hero_sections_carry_drag_backdrop`, `dup_clean_button_lives_in_sticky_bar`, `photo_lightbox_markup_exists`, `photo_filter_chip_contract`, `duplicate_type_filter_chip_contract`, `apps_sort_select_contract`, `startup_group_and_filter_contract`, `browser_filter_chip_contract`, `stats_category_filter_contract`, `btn_pulse_rule_and_reduce_motion_suppression` — hepsi §1 Sözleşme Tablosu değerlerini iddia eder.
- **Kabul:** `rtk cargo test --test ui_contract` — A-W3 turunda **RED** olarak gözlemlenir (UI ajanları işini bitirmeden GREEN olamaz; bu bilinçli ve raporlanır), entegrasyon kapısında GREEN.
- **Tahmini satır:** config+plist ~25, testler ~140.

### W3-2 — EPERM native recycle fallback: `RecycleBackend` + `FallbackAppTrash` (spec madde 6)

- **Dosyalar:** `src/cleanup.rs`, `Cargo.toml`
- **Dikiş:** `Cargo.toml` `[dependencies]`'e `trash = "=5.2.9"` (MIT; macOS varsayılanı Finder recycle — yalnız Çöp'e taşır, kalıcı silme yok). `src/cleanup.rs`'te: (a) `pub trait RecycleBackend { fn recycle(&mut self, path: &Path) -> io::Result<()>; }` — `AppTrashBackend`'in (`:178-180`) yanına. (b) Gerçek impl `TrashRecycle` (`trash::delete` sarmalı). (c) `pub struct FallbackAppTrash<P, R>` + `impl AppTrashBackend for FallbackAppTrash<P, R>`: `move_app` önce primary'yi dener; hata `PermissionDenied` VE (`raw_os_error() == Some(1)` veya macOS EPERM ise) `recycle(bundle mutlak yolu)` fallback'i denenir; ikinci hata da EPERM/PermissionDenied ise Türkçe yönlendirme hatası döner: "macOS bu uygulamayı koruyor. System Settings → Privacy & Security → App Management altından MacCare'e izin verin ya da uygulamayı Finder'dan Çöp Sepeti'ne elle taşıyın." Mevcut `impl AppTrashBackend for SystemTrash` (`:182-208`) ve `rename_exclusive` (`:339-376`) DOKUNULMAZ. `move_app_plan` (`:219-262`) sözleşmesi değişmez: onay kapısı (`:227-232`) ve aygıt kapısı (`:233-239`) fallback'ten ÖNCE çalışmaya devam eder.
- **Kabul:** `rtk cargo test --test app_trash_fallback` (yeni dosya; senaryolar W3-4'te) RED-önce.
- **Tahmini satır:** ~90.

### W3-3 — `uninstall_apps_at` fallback dikişi (spec madde 6)

- **Dosyalar:** `src/tauri_commands/apps.rs`
- **Dikiş:** `uninstall_apps_at` içinde tek satırlık backend seçimi: `&mut SystemTrash::default()` (`apps.rs:213`) yerine `&mut FallbackAppTrash::new(SystemTrash::default(), TrashRecycle)` (imza neyse o). `verified_home_for` (`:134-149`) aynı-aygıt + `.Trash` kapıları fallback'ten önce çalışmaya devam eder; paket-başına sonuç raporlaması (`:215-229`) ve `apps*` komut sözleşmeleri değişmez. Hata mesajları `dto.issues`'a mevcut biçimde akar.
- **Kabul:** `rtk cargo test --test app_trash_fallback --test parity_commands` (RED-önce; parity komut yüzeyi değişmez).
- **Tahmini satır:** ~20.

### W3-4 — Rust davranış testleri (spec madde 6 kabul kriterleri)

- **Dosya:** `tests/app_trash_fallback.rs` (yeni; `tempfile` + sahte backend — `src/cleanup.rs` ve `tests/selected.rs` desenleri)
- **Dikiş:** (i) `fallback_recycles_when_primary_eperm`: sahte primary `move_app` EPERM döner, sahte `RecycleBackend` Ok → `move_app_plan` sonucu `moved == 1`. (ii) `double_eperm_reports_turkish_guidance`: ikisi de EPERM → sonuç `failed == 1` ve hata dizesi "App Management" + "Finder'dan Çöp Sepeti'ne" ifadelerini içerir. (iii) `unconfirmed_plan_still_rejected`: `confirmed: false` plan yine `PermissionDenied` ("app removal requires confirmation"). (iv) `cross_device_root_still_analysis_only`: sahte kök farklı `device` → "analysis only" hatası, recycle çağrılmaz (sahte backend çağrı sayacı 0). Gerçek `trash`/Finder/TCC yolu test edilmez.
- **Kabul:** `rtk cargo test --test app_trash_fallback` GREEN; tümü RED-önce yazılır.
- **Tahmini satır:** ~130.

### W3-5 — A-W3 kendi turunun kapıları

- **Komutlar (tam ölçek, A-W3 turunda):** `rtk cargo test`, `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`.
- **Kabul:** Rust yüzeyi GREEN; `ui_contract` içindeki UI sözleşme testleri bilinçli RED olarak raporlanır (A-W1/A-W2 teslimi beklenir — §0). fmt/clippy yalnız Rust dosyalarını denetler; UI ajanlarının dosyaları kapıya dahil değildir.
- **Tahmini satır:** 0 (doğrulama).

**A-W3 toplam tahmini:** ~405 satır.

---

## 5. Karşılıklı dokunma yasağı (özet)

- A-W1: `ui/app.js`, `src/**`, `tests/**`, config dosyalarına **dokunmaz**. Test beklentisi olarak W1 görevlerindeki `ui_contract` testlerini kendisi ÇALIŞTIRABİLİR ama DEĞİŞTİREMEZ (A-W3 sahipliği).
- A-W2: `ui/index.html`'e **dokunmaz** (lightbox/çip markup'ı dahil — hepsi W1-4'te). Rust/config/tests'e dokunmaz.
- A-W3: `ui/index.html` ve `ui/app.js`'ye **dokunmaz** (testler yalnız okur).
- Geçilemez bir kontrol/çelişki bulunursa (örn. test beklentisi sözleşmeyle çelişiyor) ajan uydurma yapmaz; koordinatöre rapor eder (§7 formatında).

---

## 6. Doğrulama bölümü (koordinatör/tester — ajanlar tamamlandıktan sonra)

### Kapılar (tam ölçek, sırayla)

```sh
rtk cargo test                                      # tüm paket (261+ mevcut + yeni ui_contract + app_trash_fallback)
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk git diff --check
```

Başarılı sayılması için dördün de sıfır uyarıyla geçmesi gerekir. `ui_contract` testleri bu noktada GREEN olmalıdır (RED kaldıysa eksik UI teslimi vardır — geçilemez kontrol olarak raporlanır).

### Canlı kontrol listesi (CUA ile, `rtk cargo run` — Tauri penceresi)

Aşağıdaki her madde ayrı ayrı işaretlenir; "doğrulandı" yalnız ekranda görülerek doldurulur:

1. **Sürükleme:** her 10 ekranın üst şeridinden ve hero kartının boş zemininden pencere taşınıyor; Coral buton, arama girişi, çip tıklamaları sürükleme tetiklemiyor (madde 1).
2. **Sticky bar:** test klasöründe 30+ çift grup üretiliyor; seçim özeti + "Seçili Kopyaları Çöp Sepeti'ne Taşı" butonu ekranın alt kenarında sabit; tarama öncesi bar gizli; temizlik akışı (onay → taşıma → "Temizlendi ✓") çalışıyor (madde 2).
3. **Lightbox:** fotoğraf satırına tıklayınca büyük önizleme + ad + tam yol; ESC ve zemin tıklaması kapatıyor; scope içi (`~/Downloads|Pictures|Desktop|Documents`) görsel açılıyor, scope dışı yol yüklenmiyor (madde 3).
4. **Fotoğraf çipleri:** Tümü/Benzer/Bulanık/Karanlık/Ekran Görüntüsü her biri ızgarayı doğru alt kümeye düşürüyor; sayılar aday listesiyle tutarlı; seçim+temizlik filtreyle karışmıyor (madde 4).
5. **Nabız:** seçim yokken dup + fotoğraf butonlarında hafif nabız; seçim yapınca duruyor; Ayarlar'dan hareket azaltma tercihinde animasyon hiç başlamıyor (madde 5).
6. **EPERM:** imzalı/ad-hoc imzalı build'de `/Applications` altından bir `.app` kaldırma deneniyor — ilk seferde macOS App Management/Finder izin diyalogu yönetiliyor; iki kez reddedilirse Türkçe yönlendirme mesajı görünüyor; Çöp Sepeti'nde `Put Back` dışında kalıcı silme YOK. İmzasız dev build'de sessiz EPERM bilinir durum — mesajdaki elle izin yolu izleniyor (madde 6 — CI'da test edilemeyen tek madde).
7. **Filtreler:** Çift Dosyalar tür çipleri + sıralama; Uygulamalar arama + kaynak + boyut sıralaması; Başlangıç Sistem/Kullanıcı + durum + arama; Tarayıcı tarayıcı + kategori; İstatistik kategori filtresi — her biri sayfasında filtre+arama birlikte; hiçbiri tarama başlatmıyor (madde 7).
8. **Başlangıç:** özet kartı, üç grup başlığı, satır başına tek satır açıklama + durum pülü, katlanır yol detayı; "Salt-Okunur Denetim" kimliği ve LaunchAgent/Daemon alt kümesi ifadesi korundu (madde 8).
9. **Dark tema:** yeni yüzeyler (sticky barlar, çipler, lightbox, filtre çubukları) `html.dark` altında doğru renklerde.
10. **Regresyon:** hiçbir ekranda otomatik tarama başlamıyor; kimlik bilgileri (`pref*`) ve istatistikler (`~/Library/Application Support/MacCare`) değişmeden çalışıyor.

### Raporlama disiplini

Her kapı/canlı madde için: çalıştırılan tam komut (veya ekran eylemi) + gözlenen çıktı. Çalıştırılmayan hiçbir şey "geçti" olarak yazılmaz.

---

## 7. Spec'ten sapmalar ve sahiplik kararları (uydurma yok — beyan)

1. **UI ajanının bölünmesi:** spec §"Plan md için görev listesi" T3–T7'nin tek UI ajanında sıralı yürütülmesini öneriyordu; bu plan istek gereği `ui/index.html` (A-W1) ∥ `ui/app.js` (A-W2) olarak böldü. Çakışmazlık dosya sahipliğiyle, dikiş §1 id sözleşmesiyle kuruldu; A-W2 null-guard şartı paralel güvenliği sağlar.
2. **README notu (spec T2):** A-W3'ün sahipliği istekte README içermiyor → README bu planda kapsam DIŞI. İmzasız build TCC bilgilendirmesi Türkçe hata mesajında (W3-2) ve §6.6 canlı maddesinde yaşar; kalıcı README güncellemesi ayrı bir takip işidir.
3. **Info.plist (spec T1):** kök dizinde yeni dosya olduğundan istekteki A-W3 liste'sinde açıkça yokdu; tauri.conf.json'ın bütünleyicisi olarak A-W3'e ATANDI (tek yazar, çakışma yok). Bu atama bu planla yapılmış açık karardır.
4. **Satır referansı düzeltmesi:** spec madde 4'te `photoCandidateReasons` üretimi `app.js:2257-2260` olarak anılıyordu; doğrulanan konum `app.js:2247-2251` (fonksiyon `:2192-2199`). Plan gerçek satırları kullanır.
5. **Sürükleme markup'ının sahibi:** spec T1'de config-ajan `ui/index.html` pane şeritlerini de taşıyordu; istek tüm `ui/index.html` değişikliklerini A-W1'e verdi — istek öncelikli.
6. **Test edilemeyen yol:** gerçek Finder/TCC recycle zinciri (madde 6) yalnızca imzalı build + manuel doğrulamayla raporlanır; CI/test ortamında taklidi sahte backend'le sınırlıdır.

## 8. Tahmini toplam

A-W1 ~235 satır · A-W2 ~315 satır · A-W3 ~405 satır → **~955 satır** (3 paralel ajan; entegrasyon kapısı §6).
