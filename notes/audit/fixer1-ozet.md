# FE Fixer-1 Değişiklik Özeti — `ui/index.html`

Tarih: 2026-10-14
Sahiplik: Yalnızca `ui/index.html` değiştirildi. `ui/app.js` ve `src/` dokunulmadı (başka işçilerin sahipliğinde).

## Yapılan değişiklikler

### 1. Çift Dosyalar (`#view-cift-dosyalar`)
- `#dupGroupsList` içindeki 2 statik mock grup satırı (`Final_Sunum_2026.pdf`, `Xcode_Simulator_Image.dmg`) silindi.
  - Yerine boş-durum bloğu eklendi: `id="dupEmptyState"` — süpürge ikonlu (`cleaning_services`), "Tarama başlatınca çift gruplar burada listelenecek" metni. `renderDuplicateGroups()` tarama sonrası `innerHTML`'i yeniden yazdığı için otomatik yerini gerçek listeye bırakır.
- 3 hızlı konum çipine id + `data-folder` verildi (app.js'in mevcut `#view-cift-dosyalar .flex-wrap button` seçicisi korunarak):
  - `id="dupPresetDownloads" data-folder="Downloads"`
  - `id="dupPresetDocuments" data-folder="Documents"`
  - `id="dupPresetDesktop" data-folder="Desktop"`
- "Gereksiz Kopya (Seçili)" karşılaştırma kartına `id="dupCompareCard"`; kart içine seçim durumu satırı `id="dupCompareStatus"` ("Henüz grup seçilmedi" varsayılanı) eklendi.

### 2. Uygulamalar (`#view-uygulamalar`)
- `#appsListContainer` içindeki 2 statik mock satır (Slack.app, Docker Desktop.app) silindi.
  - Yerine `id="appsEmptyState"` — "Tarama başlatınca uygulamalar burada listelenecek" + `apps` ikonu.
- 3 filtre çipine id verildi ("Tümü" mevcut aktif stilinde bırakıldı): `appsFilterAll`, `appsFilterUser`, `appsFilterSystem`.
- Sahte "34/22/12" sayıları çip metinlerinden kaldırıldı; JS dolduracak sayaç şablonları eklendi: `<span id="appsCountAll"></span>`, `<span id="appsCountUser"></span>`, `<span id="appsCountSystem"></span>`.

### 3. Genel Bakış (`#view-genel-bakis`)
- `#deepScanBtn`: `disabled` + "Yakında" rozeti (mevcut `secondary-fixed` rozet stiliyle) + dosyadaki yerleşik disabled görsel dili (`opacity-60 cursor-not-allowed`) + açıklayıcı `title`.
- 3 hedef satırı:
  - Checkbox'lara id: `targetCacheCheck`, `targetBrowserCheck`, `targetDownloadsCheck`; satır `<label>`larına `for` eşlemesi yapıldı.
  - "İndirilen Eski Dosyalar" satırı `disabled` + "Yakında" rozeti yaptı (backend'de Downloads kategorisi yok). Satır `opacity-60 cursor-not-allowed`; checkbox `disabled`. **Not:** checkbox'un `checked`'i kaldırıldı — disabled+checked bırakılırsa mevcut JS `querySelectorAll(':checked')` ile sahte kategori okuyabilirdi.
- KPI3 (Gizlilik Durumu) statik "98/100" metni `<span id="kpi3Badge">` içine alındı (içteki küçük "/100" stil span'ı korunarak).

### 4. Fotoğraflar (`#view-fotograflar`)
- Hero'ya temizle aksiyon butonu eklendi: `id="photosCleanBtn"` — "Seçilenleri Çöp'e Taşı", mevcut neo-brutalist ikincil buton stiliyle (qcCleanBtn/browserCleanBtn ile aynı dil), `disabled` başlar (`opacity-60 cursor-not-allowed` + `title`). Butonlar `flex items-center gap-3 shrink-0` sarmalayıcısına alındı (diğer hero'larla paralel).

### 5. Ayarlar (`#view-ayarlar`)
- Tema radio'larına id: `themeLight`, `themeDark`; yeni "Sistem (Otomatik)" radio'su `id="themeSystem"` aynı `name="theme"` grubuna eklendi; label'lara `for` bağlandı.
- "İstatistikleri yalnızca yerel diskte sakla" → `id="prefKeepStats"` (+ `for`).
- Temizlik Eşikleri kartına yeni satır: "Gizli dosyaları yok say" → `id="prefIgnoreHidden"` (varsayılan işaretsiz; Rust `Preferences` varsayılanı `ignoreHiddenFiles: false` ile paralel).
- DTO karşılığı olmayan dekoratif checkbox'lar devre dışı bırakıldı: "Robot Maskot Canlandırmaları" ve "Canlı Gösterge Titreşimleri" (`disabled` + `cursor-not-allowed opacity-60` + açıklayıcı `title`). "30 günden eski" ve "500 MB üzeri" satırları DTO karşılığı olduğu (quickCleanAgeDays / clutterMinimumBytes) için etkin bırakıldı.

### 6. Genel
- `aria-pressed` eklenmedi (JS tarafının işi). Yalnızca id/for/disabled/rozet işleri yapıldı; mevcut Stitch/Tailwind sınıf dili korundu.

## Doğrulama sonuçları

- HTML etiket dengesi python `html.parser` ile kontrol edildi: tüm etiketler dengeli, iyi-formed.
- 23 yeni id eklendi, her biri dosyada tam 1 kez geçiyor.
- Düzenleme öncesi kaydedilen 124 id'lik envanterle karşılaştırma: **hiçbir mevcut id silinmedi** (`dupGroupsList`, `appsListContainer`, `confirmModal`, `toastRoot` dahil), yinelenen id yok.
- app.js'in kullandığı seçiciler korundu: `dupGroupsList`, `dupComparisonStage`, `appsListContainer`, `targetCache/targetBrowser/targetDownloads`, `#view-cift-dosyalar .flex-wrap button` (3 çip hâlâ eşleşiyor).
- Sahte içerik kalıntısı yok: "Tümü (34)/Kullanıcı (22)/Sistem (12)" ve Slack/Docker mock satırları dosyada 0 eşleşme.
- "Yakında" rozetleri tam 2 adet (deepScanBtn + İndirilenler satırı).
- `disabled` özniteliği: 5 yeni (deepScanBtn, targetDownloadsCheck, photosCleanBtn, maskot, titreşim) + 2 önceden var olan (Sıfır Ağ, RAM Purge).
