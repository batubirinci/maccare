# Layout Düzeltmeleri + Disk Haritası — Uygulama Planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Spec `docs/superpowers/specs/2026-10-17-layout-audit-ve-disk-haritasi-design.md` içindeki L1–L10 layout düzeltmelerini uygulamak ve treemap + liste tabanlı "Disk Haritası" aracını (Rust tarayıcı + Tauri komutları + `ui/diskmap.js`) eklemek.

**Architecture:** Rust tarafında yeni `scanner::disk_map` (yetenek-göreli ağaç tarama, hard link tek sayım, paket yaprak, 200 dosya/dizin katlama) + `cleanup::SystemTrash::move_directory` + `tauri_commands::disk_map` (ilerleme `tauri::ipc::Channel`, durum `STATES`, korunan yollar). Arayüzde `app.js` küçük bir `window.MacCareUI` API'si açar; `ui/diskmap.js` treemap/liste/breadcrumb/seçim/taşıma akışını yürütür. Layout düzeltmeleri yalnız `ui/index.html`, `ui/app.js`, `tests/ui_contract.rs` dokunur.

**Tech Stack:** Rust 2024, cap-std 4, Tauri 2.12 (`ipc::Channel`), düz HTML + Tailwind 3.4 statik derleme, Canvas 2D (bağımlılık yok).

**Paralellik ve dosya sahipliği**
- **Grup A (UI düzeltmeleri):** `ui/index.html`, `ui/app.js`, `tests/ui_contract.rs` (yalnız A testleri), `ui/assets/vendor/tailwind.css` (yeniden derleme).
- **Grup B (Rust arka uç):** `src/scanner/disk_map.rs` (yeni), `src/scanner/mod.rs` (1 satır), `src/scanner/selected.rs` (`is_package` görünürlüğü), `src/cleanup.rs`, `src/tauri_commands/disk_map.rs` (yeni), `src/tauri_commands/mod.rs`, `src/main.rs`, `tests/disk_map.rs` (yeni).
- **Grup C (Disk Haritası UI):** A ve B bittikten sonra: `ui/index.html` (pane + nav), `ui/diskmap.js` (yeni), `ui/app.js` (MacCareUI dışa açma), `ui/tw.config.js`, `tests/ui_contract.rs`.
- A ve B paralel çalışabilir (dosya kesişimi yok). C sıralı.

**Ortak komutlar**
```bash
# Tailwind statik derleme (npx önbelleği, çevrimdışı)
node ~/.npm/_npx/a040215083095e7d/node_modules/tailwindcss/lib/cli.js -c ui/tw.config.js -i ui/tw-input.css -o ui/assets/vendor/tailwind.css --minify
# Kapılar
rtk cargo test
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk git diff --check
node --check ui/app.js && node --check ui/diskmap.js
```

---

## Grup A — Layout düzeltmeleri

### Task A1: Ekran geçişinde kaydırma sıfırlama ve odak (L2)

**Files:**
- Modify: `ui/app.js` (`switchView`, ~915-948)
- Test: `tests/ui_contract.rs`

- [ ] **Step 1: Başarısız sözleşme testi**

`tests/ui_contract.rs` sonuna ekle:

```rust
#[test]
fn switch_view_resets_scroll_and_focuses_heading() {
    let start = APP_JS.find("function switchView(").expect("switchView var");
    let body = &APP_JS[start..start + 2500];
    assert!(body.contains("window.scrollTo("), "switchView kaydırmayı sıfırlamalı");
    assert!(body.contains("querySelector('h1')"), "switchView hedef başlığa odaklanmalı");
}
```

- [ ] **Step 2: RED gözle** — `rtk cargo test --test ui_contract switch_view_resets_scroll_and_focuses_heading`

- [ ] **Step 3: Uygula** — `switchView` içinde `if (targetPaneFound) { window.location.hash = viewId; }` bloğunu şununla değiştir:

```js
    if (targetPaneFound) {
      window.location.hash = viewId;
      // L2: önceki ekranın kaydırma konumu taşınmasın; başlık ekran okuyucuya duyurulsun.
      window.scrollTo({ top: 0, left: 0, behavior: 'auto' });
      const pane = document.getElementById(`view-${viewId}`);
      const heading = pane ? pane.querySelector('h1') : null;
      if (heading) {
        if (!heading.hasAttribute('tabindex')) heading.setAttribute('tabindex', '-1');
        heading.focus({ preventScroll: true });
      }
      const headerTitle = document.getElementById('headerViewTitle');
      const navLabel = document.querySelector(`.nav-item[data-view="${viewId}"] span:last-child`);
      if (headerTitle && navLabel) headerTitle.textContent = navLabel.textContent;
    }
```

- [ ] **Step 4: GREEN** — aynı test + `node --check ui/app.js`
- [ ] **Step 5: Commit** — `rtk git add ui/app.js tests/ui_contract.rs && rtk git commit -m "fix(ui): reset scroll and focus heading on view switch"`

### Task A2: Header = sürükleme çubuğu, pane şeritleri kaldır, sahte kabuk temizliği (L3, L5)

**Files:**
- Modify: `ui/index.html` (657-668 kenar çubuğu marka, 737-744 durum tepsisi, 750-764 header, her pane'in ilk `<div class="h-10 shrink-0" data-tauri-drag-region aria-hidden="true"></div>` satırı)
- Modify: `ui/app.js` (`initStaticDeviceInfo`)
- Test: `tests/ui_contract.rs` (`drag_regions_present_in_every_view_pane` yeniden yazılır)

- [ ] **Step 1: Sözleşme testini yeni tasarıma çevir** — `drag_regions_present_in_every_view_pane` gövdesini değiştir:

```rust
#[test]
fn header_is_the_drag_region_and_panes_have_no_dead_strip() {
    let header_start = INDEX_HTML.find("<header").expect("header var");
    let header_tag = &INDEX_HTML[header_start..header_start + INDEX_HTML[header_start..].find('>').unwrap()];
    assert!(header_tag.contains("data-tauri-drag-region"), "header sürükleme bölgesi olmalı");
    assert!(
        !INDEX_HTML.contains("class=\"h-10 shrink-0\" data-tauri-drag-region"),
        "pane başındaki ölü sürükleme şeridi kaldırılmalı"
    );
    require_id(INDEX_HTML, "headerViewTitle");
    for fake in ["Canlı Koruma", "v3.4", "Sistem Harika"] {
        assert!(!INDEX_HTML.contains(fake), "sahte kabuk metni kaldırılmalı: {fake}");
    }
    require_id(INDEX_HTML, "appVersionLabel");
}
```
Eski test adını tamamen bu testle değiştir (10 pane sayımı siliniyor; pane sayımı Task C1'de 11 olarak ayrı test alır).

- [ ] **Step 2: RED gözle** — `rtk cargo test --test ui_contract header_is_the_drag_region_and_panes_have_no_dead_strip`

- [ ] **Step 3: HTML** —
  1. Tüm pane'lerdeki `<!-- Pencere sürükleme şeridi ... -->` yorumu + `<div class="h-10 shrink-0" data-tauri-drag-region aria-hidden="true"></div>` satırlarını sil (10 yer).
  2. Header'ı (750-764) şununla değiştir:
```html
    <header data-tauri-drag-region class="fixed top-0 left-60 right-0 h-12 bg-[#FFF8EC]/90 backdrop-blur-md border-b-2 border-[#2C3442] z-40 flex items-center justify-between gap-2 px-6 select-none">
      <span id="headerViewTitle" class="font-label-md text-label-md uppercase tracking-wider text-on-surface-variant font-bold min-w-0 truncate pointer-events-none">Genel Bakış</span>
      <span class="flex items-center gap-1.5 px-2.5 py-1 rounded-full bg-surface-container-lowest border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] shrink-0 pointer-events-none" title="MacCare ağa bağlanmaz; her şey bu Mac'te kalır">
        <span class="material-symbols-outlined text-secondary text-[16px]" aria-hidden="true">lock</span>
        <span class="font-label-sm text-label-sm text-on-surface uppercase">Yalnız Yerel</span>
      </span>
    </header>
```
  3. Kenar çubuğu marka satırı 667: `<span class="... uppercase mt-0.5">v3.4 Yardımcı</span>` → `<span id="appVersionLabel" class="font-label-sm text-label-sm text-secondary font-semibold uppercase mt-0.5">v0.1.0</span>`
  4. Durum tepsisi 739-743:
```html
      <div class="flex items-center gap-2">
        <span class="inline-block w-2.5 h-2.5 rounded-full bg-secondary-fixed-dim border border-[#2C3442]"></span>
        <span class="font-label-sm text-label-sm text-on-surface uppercase">Bu Mac</span>
      </div>
      <p class="font-body-sm text-body-sm text-on-surface-variant mt-1.5 leading-snug"><span id="sysDeviceLine">Donanım bilgisi bekleniyor</span></p>
```

- [ ] **Step 4: JS** — `initStaticDeviceInfo` sonuna (fonksiyon içinde, `if (!sysInfo) return;` satırından ÖNCE) sürüm okuma ekle:
```js
    const versionLabel = document.getElementById('appVersionLabel');
    const appApi = window.__TAURI__ && window.__TAURI__.app;
    if (versionLabel && appApi && typeof appApi.getVersion === 'function') {
      try { versionLabel.textContent = `v${await appApi.getVersion()}`; } catch (_) { /* web önizleme */ }
    }
```

- [ ] **Step 5: GREEN** — `rtk cargo test --test ui_contract` (hero_sections_carry_drag_backdrop hâlâ geçmeli: hero zeminleri korunuyor) + `node --check ui/app.js`
- [ ] **Step 6: Commit** — `rtk git commit -am "fix(ui): make header the drag region, drop dead strips and decorative chrome"`

### Task A3: Genel Bakış hero + KPI birliği (L4, L6)

**Files:** `ui/index.html` 784-909 (hero + KPI), 2065-2078 (istatistik KPI)

- [ ] **Step 1: Hero** — 789 `<div class="flex flex-col lg:flex-row flex-wrap items-center justify-between gap-8 relative z-10">` → `<div class="flex flex-col gap-6 relative z-10">`; 791 `<div class="flex items-center gap-6 max-w-xl min-w-0">` → `<div class="flex items-center gap-6 min-w-0">`; CTA bloğunu (813-829) şununla değiştir:
```html
            <div data-scan-idle class="flex flex-col gap-3 w-full">
              <div class="grid grid-cols-1 sm:grid-cols-2 gap-3">
                <button class="flex items-center justify-center gap-2.5 px-6 py-3.5 rounded-xl bg-primary-container text-on-surface font-label-lg text-label-lg uppercase border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] hover:shadow-[1px_1px_0px_#2C3442] hover:translate-x-[2px] hover:translate-y-[2px] active:shadow-none transition-all cursor-pointer whitespace-nowrap" id="quickScanBtn" type="button" aria-label="Hızlı Tarama: önbellek, günlük ve geliştirici artıklarını tara">
                  <span class="material-symbols-outlined text-[20px]" aria-hidden="true">bolt</span>
                  <span>Hızlı Tarama</span>
                </button>
                <button id="deepScanBtn" type="button" aria-label="Derin Analiz: hızlı taramaya ek olarak seçili kişisel klasörleri de incele" class="flex items-center justify-center gap-2 px-6 py-3.5 rounded-xl bg-surface-container-lowest text-on-surface font-label-lg text-label-lg uppercase border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] hover:shadow-[1px_1px_0px_#2C3442] hover:translate-x-[2px] hover:translate-y-[2px] transition-all cursor-pointer whitespace-nowrap">
                  <span class="material-symbols-outlined text-[18px]" aria-hidden="true">manage_search</span>
                  <span>Derin Analiz</span>
                </button>
              </div>
              <fieldset class="grid grid-cols-1 sm:grid-cols-2 gap-x-6 gap-y-1.5 p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20">
                <legend class="font-label-sm text-label-sm uppercase text-on-surface-variant font-bold tracking-wider px-1">Derin Analiz'e ekle (isteğe bağlı)</legend>
                <label class="flex items-center gap-2 font-body-md text-body-md text-on-surface cursor-pointer"><input id="deepIncludeDownloads" type="checkbox" class="w-5 h-5 accent-[#4ECDC4] cursor-pointer"> 30 günden eski İndirilenler'i de incele</label>
                <label class="flex items-center gap-2 font-body-md text-body-md text-on-surface cursor-pointer"><input id="deepIncludeLarge" type="checkbox" class="w-5 h-5 accent-[#4ECDC4] cursor-pointer"> 500 MB üstü büyük dosyaları da incele</label>
              </fieldset>
            </div>
```
- [ ] **Step 2: KPI (Genel Bakış)** — üç tile'ı yatay karta çevir; her biri:
```html
          <div class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-4 shadow-[3px_3px_0px_#2C3442] flex items-center justify-between gap-3">
            <div class="min-w-0">
              <span class="font-label-sm text-label-sm uppercase text-on-surface-variant font-bold tracking-wider block">Kazanılan Alan</span>
              <div id="kpi1_val" class="font-headline-md text-headline-md text-on-surface font-extrabold mt-0.5">—</div>
              <p class="font-body-sm text-body-sm text-on-surface-variant mt-0.5 leading-snug">Çöp Sepeti'ne taşınan toplam alan.</p>
            </div>
            <div class="w-11 h-11 rounded-xl bg-primary-container/30 border-2 border-[#2C3442] flex items-center justify-center text-primary shrink-0">
              <span class="material-symbols-outlined text-[24px]" aria-hidden="true">save</span>
            </div>
          </div>
```
(`kpi2_val` ikon `verified_user` / `bg-secondary-container/40 text-secondary`, metin "Tamamlanan temizlik işlemleri."; `kpi3_val` ikon `lock` / `bg-tertiary-fixed`, etiket "Yerel İstatistik Kaydı", metin "Veriler yalnız bu Mac'te tutulur.")
- [ ] **Step 3: KPI (İstatistikler)** — 2066-2077 üç kartı aynı yatay bileşene çevir; sağ ikonlar: `save`, `task_alt`, `lock`; id'ler (`statsCleanedDisplay`, `statsTasksDisplay`) korunur.
- [ ] **Step 4: Doğrula** — `rtk cargo test --test ui_contract` (overview_deep_analysis_and_clean_contract geçmeli: id'ler korunuyor).
- [ ] **Step 5: Commit** — `rtk git commit -am "fix(ui): keep overview hero intact at 1080px and unify KPI tiles"`

### Task A4: Sistem İzleme ve hero sarmalama (L7, L8)

**Files:** `ui/index.html` 1872, 1887, 1902 (sahte sıfırlar); hero'larda metin bloğu (1845, 2018, 2141 satırlarındaki `<div class="flex items-center gap-5 min-w-0 relative z-10">`)

- [ ] **Step 1:** `%0 <span…>Yük</span>` → `— <span…>Yük</span>`; `0.0 <span…>GB</span>` → `— <span…>GB</span>`; `%0 <span…>Dolu</span>` → `— <span…>Dolu</span>`.
- [ ] **Step 2:** Sistem İzleme, İstatistikler ve Ayarlar hero'larında metin bloğu sınıfını `flex items-center gap-5 min-w-0 relative z-10 flex-1` yap (buton sağda kalır, uzun alt başlık sarar; 1080'de butonun alt satıra düşmesi biter).
- [ ] **Step 3: Test** — `tests/ui_contract.rs` ekle:
```rust
#[test]
fn system_monitor_starts_with_placeholders_not_zero() {
    let pane = pane_body(INDEX_HTML, "view-sistem-izleme");
    for id in ["sysCpuVal", "sysRamVal", "sysSsdVal"] {
        let tag_start = pane.find(&format!("id=\"{id}\"")).unwrap();
        let after = &pane[tag_start..tag_start + 200];
        assert!(after.contains(">— <span"), "{id} veri gelmeden — göstermeli");
    }
}
```
- [ ] **Step 4:** GREEN + commit `fix(ui): placeholders before telemetry and non-wrapping hero actions`

### Task A5: Boş durum içerikleri (L1)

**Files:** `ui/index.html` idle bölümleri: 1012-1018 (hızlı), 1169-1175 (tarayıcı), 1396-1430 (çift), 1562-1602 (foto), 1712-1721 (uygulama), 1790-1796 (başlangıç)

- [ ] **Step 1:** Her `data-scan-idle` bölümünü `<div data-scan-idle class="flex flex-col gap-4">` sarmalayıcıya al (mevcut tarama kartı ilk çocuk olarak kalır; id'ler ve `aria-label` korunur) ve altına şu 3'lü bilgi ızgarasını ekle (metinler ekran başına):

```html
          <section aria-label="Ne taranır" class="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-4 shadow-[2px_2px_0px_#2C3442] flex flex-col gap-2">
              <span class="material-symbols-outlined text-primary text-[24px]" aria-hidden="true">folder_zip</span>
              <span class="font-label-lg text-label-lg uppercase text-on-surface font-bold">Önbellekler</span>
              <p class="font-body-sm text-body-sm text-on-surface-variant">~/Library/Caches — uygulamalar gerektiğinde yeniden üretir.</p>
            </div>
            <!-- 2. ve 3. kart aynı yapı -->
          </section>
```
Metinler:
- Hızlı Temizlik: Önbellekler (`folder_zip`, yukarıdaki), Günlükler (`description`, "~/Library/Logs — eski tanı ve kilitlenme kayıtları."), Geliştirme artıkları (`code`, "Xcode DerivedData, simülatör ve derleme önbellekleri."). Altına not kartı: "Tarayıcı önbellekleri (Safari, Chrome, Firefox) bu taramada atlanır; Tarayıcı Temizliği ekranından yönetilir."
- Tarayıcı: Safari (`explore`, "Önbellek, geçmiş ve çerez dosyaları salt-okunur bulunur."), Chrome (`language`, "Profil başına önbellek ve veri dosyaları."), Firefox (`travel_explore`, "Profil önbelleği ve veritabanları."). Not: "Çerezler varsayılan seçilmez; açık oturumlar kapanmaz."
- Çift Dosyalar: İçerik karşılaştırması (`difference`, "Dosyalar bayt bayt karşılaştırılır; ad benzerliği yetmez."), En eski korunur (`shield`, "Her grupta en eski kopya önerilen 'tutulacak' olur."), Kapsam (`rule`, "Paketler atlanır; gizli dosya ve en küçük boyut Ayarlar'dan.").
- Fotoğraflar: Benzer seri (`burst_mode`), Bulanık/karanlık (`blur_on`), Ekran görüntüleri (`screenshot`).
- Uygulamalar: Konumlar (`apps`, "/Applications ve ~/Applications paketleri."), Kalıntılar (`inventory_2`, "~/Library altında bundle kimliği eşleşen kalıntılar listelenir."), Geri alınabilir (`restore_from_trash`, "Her şey Çöp Sepeti'ne gider; Finder'dan geri alınır.").
- Başlangıç: LaunchAgent'lar (`rocket_launch`, "Kullanıcı ve sistem LaunchAgent listesi."), Aç/Kapat (`toggle_on`, "launchctl ile; dosya silinmez, düzenlenmez."), Apple öğeleri (`lock`, "Apple servisleri yalnız listelenir.").

- [ ] **Step 2: Test** — `tests/ui_contract.rs`:
```rust
#[test]
fn idle_states_explain_what_is_scanned() {
    for pane_id in ["view-hizli-temizlik", "view-tarayici-temizligi", "view-cift-dosyalar", "view-fotograflar", "view-uygulamalar", "view-baslangic"] {
        let idle = element_with_attr(pane_body(INDEX_HTML, pane_id), "data-scan-idle");
        assert!(idle.contains("aria-label=\"Ne taranır\""), "{pane_id} boş durumu bilgi ızgarası taşımalı");
        assert!(!idle.contains("<h1"), "{pane_id} başlığı idle dışında");
    }
}
```
`element_with_attr` tüm öğeyi (kapanışa dek) döndürdüğü için sarmalayıcı `div` gerekir; `remaining_scan_screens_reveal_results_after_scan` tarama düğmelerinin idle içinde kalmasını ister (korunur).
- [ ] **Step 3:** GREEN, Tailwind yeniden derle, commit `feat(ui): informative idle states on every scan screen`

### Task A6: Ayarlar (L9)

**Files:** `ui/index.html` 2211-2214, 2228-2231; `ui/app.js` `initSettingsControls` (3653+) içindeki `prefClutterMinimumBytes` okuma/yazma yerleri

- [ ] **Step 1:** 2228-2231 devre dışı onay kutusunu şununla değiştir:
```html
              <div class="flex items-center justify-between p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20">
                <span>Ağ erişimi / telemetri</span>
                <span class="px-2 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">Yok</span>
              </div>
```
- [ ] **Step 2:** 2211-2214: etiket "Büyük dosya eşiği (MB)", `<input id="prefClutterMinimumMb" ... type="number" min="1" max="10240" step="1" value="500">`.
- [ ] **Step 3:** `app.js`: `rtk proxy rg -n prefClutterMinimumBytes ui/app.js` ile her kullanımı bul; okuma `Math.round(prefs.clutterMinimumBytes / (1024*1024))` → inputa; kaydetme `clutterMinimumBytes: parseBoundedInt(input.value, 1, 10240, 500) * 1024 * 1024`.
- [ ] **Step 4:** Test: `assert!(INDEX_HTML.contains("id=\"prefClutterMinimumMb\""))` ve `assert!(!INDEX_HTML.contains("checked disabled"))` (yeni test `settings_use_mb_and_no_fake_controls`). GREEN, commit `fix(ui): settings threshold in MB and no decorative controls`

### Task A7: 800 px çip düzeni (L10)

**Files:** `ui/index.html` 1417-1420 ve 1589-1592 (Finder düğmeleri) → alt satıra taşı.

- [ ] **Step 1:** `dupSelectFolderBtn` düğmesini üst satırdan kaldırıp 1422 satırındaki alt satırda `dupScanBtn` önüne bir `<div class="flex items-center gap-2 flex-wrap">` içinde koy; `photosSelectFolderBtn` için aynı (1594 satırı). Üst satırın `justify-between`'i `gap-3`'e düşür.
- [ ] **Step 2:** `rtk cargo test --test ui_contract` (mevcut id testleri geçmeli), commit `fix(ui): keep scope chips on two rows at 800px`

### Task A8: A grubu kapanış

- [ ] Tailwind derle, `node --check ui/app.js`, tüm kapılar, `tools/`'suz: `node ~/.npm/_npx/81a0b12969b730e4/node_modules/@tauri-apps/cli/tauri.js build` ile paket, `http.server` önizlemesinde 1080×800 ve 800×600 görüntü denetimi.

---

## Grup B — Disk Haritası arka ucu

### Task B1: `scanner::disk_map` tarayıcı

**Files:**
- Create: `src/scanner/disk_map.rs`
- Modify: `src/scanner/mod.rs` (`pub mod disk_map;`), `src/scanner/selected.rs` (`fn is_package` → `pub(crate) fn is_package`)
- Test: `tests/disk_map.rs` (yeni)

- [ ] **Step 1: Başarısız testler** — `tests/disk_map.rs`:

```rust
//! Disk Haritası tarayıcı ve komut testleri. Yalnız tempdir; gerçek kullanıcı
//! dosyalarına dokunulmaz; sahte HOME altında kendi `.Trash` dizini kullanılır.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/startup.rs"]
mod startup;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use std::{
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use scanner::disk_map::{self, NodeKind};
use scanner::selected::SelectedRoot;

fn write(path: &Path, bytes: usize) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![b'x'; bytes]).unwrap();
}

fn home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    std::fs::create_dir_all(home.join(".Trash")).unwrap();
    (guard, home)
}

#[test]
fn tree_aggregates_sizes_counts_hardlinks_once_and_skips_symlinks() {
    let (_guard, home) = home();
    let root = home.join("Downloads");
    write(&root.join("a/big.bin"), 4096);
    write(&root.join("a/small.txt"), 10);
    write(&root.join("b/clip.mov"), 2048);
    std::fs::hard_link(root.join("a/big.bin"), root.join("b/big-link.bin")).unwrap();
    std::os::unix::fs::symlink(root.join("a"), root.join("link-to-a")).unwrap();
    write(&root.join("Tool.app/Contents/MacOS/tool"), 8192);
    let tree = disk_map::scan_tree(
        &SelectedRoot::open(&root).unwrap(),
        &AtomicBool::new(false),
        |_| {},
    );
    assert!(!tree.cancelled);
    assert_eq!(tree.root.logical, 4096 + 10 + 2048 + 8192, "hard link bir kez, symlink hiç");
    assert_eq!(tree.root.files, 4);
    assert_eq!(tree.root.dirs, 3, "a, b ve paket");
    let names: Vec<&str> = tree.root.children.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names[0], "Tool.app", "en büyük önce");
    let package = &tree.root.children[0];
    assert_eq!(package.kind, NodeKind::Package);
    assert!(package.children.is_empty(), "paket yaprak kalır");
    assert!(!names.contains(&"link-to-a"));
    let a = tree.root.find(&["a".to_string()]).unwrap();
    assert_eq!(a.kind, NodeKind::Dir);
    assert_eq!(a.children[0].name, "big.bin");
    assert!(tree.root.allocated >= tree.root.logical.min(4096), "ayrılmış boyut blok bazlı");
}

#[test]
fn files_beyond_limit_fold_into_one_node() {
    let (_guard, home) = home();
    let root = home.join("Many");
    for index in 0..(disk_map::FILES_PER_DIR + 5) {
        write(&root.join(format!("f{index:04}.bin")), 1 + index);
    }
    let tree = disk_map::scan_tree(&SelectedRoot::open(&root).unwrap(), &AtomicBool::new(false), |_| {});
    let folded: Vec<_> = tree.root.children.iter().filter(|c| c.kind == NodeKind::Folded).collect();
    assert_eq!(folded.len(), 1);
    assert_eq!(folded[0].folded_count, 5);
    assert_eq!(tree.root.children.len(), disk_map::FILES_PER_DIR + 1);
    assert_eq!(tree.root.files, (disk_map::FILES_PER_DIR + 5) as u64);
}

#[test]
fn cancelled_scan_is_flagged() {
    let (_guard, home) = home();
    let root = home.join("Big");
    for index in 0..600 {
        write(&root.join(format!("d{}/f{index}.bin", index % 20)), 1);
    }
    let cancelled = AtomicBool::new(true);
    let tree = disk_map::scan_tree(&SelectedRoot::open(&root).unwrap(), &cancelled, |_| {});
    assert!(tree.cancelled);
}

#[test]
fn progress_is_reported_during_scan() {
    let (_guard, home) = home();
    let root = home.join("Prog");
    for index in 0..(disk_map::PROGRESS_EVERY as usize * 2 + 3) {
        write(&root.join(format!("f{index}.bin")), 1);
    }
    let mut calls = 0;
    let _ = disk_map::scan_tree(&SelectedRoot::open(&root).unwrap(), &AtomicBool::new(false), |p| {
        calls += 1;
        assert!(p.entries > 0);
    });
    assert!(calls >= 2);
}

#[test]
fn protected_paths_cover_home_root_library_and_dotfiles() {
    let seg = |parts: &[&str]| parts.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(disk_map::is_protected(true, &seg(&[])), "kökün kendisi");
    assert!(disk_map::is_protected(true, &seg(&["Library"])));
    assert!(disk_map::is_protected(true, &seg(&["Library", "Keychains"])));
    assert!(disk_map::is_protected(true, &seg(&[".ssh"])));
    assert!(!disk_map::is_protected(true, &seg(&["Library", "Caches"])));
    assert!(!disk_map::is_protected(true, &seg(&["Downloads", ".hidden"])));
    assert!(!disk_map::is_protected(false, &seg(&["Library"])), "ev dışı kökte kural yok");
    assert!(disk_map::is_protected(false, &seg(&[])));
}

#[test]
fn top_files_and_kind_breakdown() {
    let (_guard, home) = home();
    let root = home.join("Mix");
    write(&root.join("x/photo.JPG"), 300);
    write(&root.join("film.mp4"), 900);
    write(&root.join("notes.txt"), 100);
    write(&root.join("y/z/archive.zip"), 500);
    let tree = disk_map::scan_tree(&SelectedRoot::open(&root).unwrap(), &AtomicBool::new(false), |_| {});
    let top = disk_map::top_files(&tree.root, 2);
    assert_eq!(top.len(), 2);
    assert_eq!(top[0].0, vec!["film.mp4".to_string()]);
    assert_eq!(top[1].0, vec!["y".to_string(), "z".to_string(), "archive.zip".to_string()]);
    let kinds = disk_map::kind_breakdown(&tree.root);
    let video = kinds.iter().find(|k| k.0 == disk_map::DiskKind::Video).unwrap();
    assert_eq!(video.2, 1);
    assert!(kinds.iter().any(|k| k.0 == disk_map::DiskKind::Image));
    assert!(kinds.iter().any(|k| k.0 == disk_map::DiskKind::Archive));
}

#[test]
fn remove_subtracts_from_every_ancestor() {
    let (_guard, home) = home();
    let root = home.join("R");
    write(&root.join("a/b/c.bin"), 100);
    write(&root.join("a/d.bin"), 50);
    let mut tree = disk_map::scan_tree(&SelectedRoot::open(&root).unwrap(), &AtomicBool::new(false), |_| {});
    let removed = tree.root.remove(&["a".to_string(), "b".to_string()]).unwrap();
    assert_eq!(removed.logical, 100);
    assert_eq!(tree.root.logical, 50);
    assert_eq!(tree.root.files, 1);
    assert_eq!(tree.root.dirs, 1);
    assert!(tree.root.find(&["a".to_string(), "b".to_string()]).is_none());
}
```

- [ ] **Step 2: RED** — `rtk cargo test --test disk_map` (derleme hatası: modül yok)

- [ ] **Step 3: `src/scanner/selected.rs`** — `fn is_package(name: &OsStr)` → `pub(crate) fn is_package(name: &OsStr)`. `src/scanner/mod.rs` başına `pub mod disk_map;` ekle (alfabetik: `apps`, `browser`?, `disk_map`, …; mevcut sıra korunur).

- [ ] **Step 4: `src/scanner/disk_map.rs`**

```rust
//! Disk Haritası tarayıcısı: seçilen kökün altındaki her klasör ve dosyanın
//! mantıksal/ayrılmış boyutunu ağaç olarak toplar.
//!
//! Güvenlik: yetenek-göreli gezinme (`cap_std`), symlink izlenmez, aygıt sınırı
//! geçilmez, paketler (`.app` vb.) yalnız boyut için salt-okunur gezilir ve
//! yaprak olur. Hiçbir şey yazılmaz.

use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::SystemTime,
};

use cap_std::fs::{Dir, MetadataExt, ReadDir};
use serde::{Deserialize, Serialize};

use super::selected::{SelectedRoot, is_package};

/// Dizin başına tek tek listelenen dosya sayısı; kalanı `Folded` düğümde toplanır.
pub const FILES_PER_DIR: usize = 200;
/// İlerleme bildirimi sıklığı (girdi sayısı).
pub const PROGRESS_EVERY: u64 = 256;
/// Paket içi gezinme derinlik sınırı.
const PACKAGE_MAX_DEPTH: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Dir,
    File,
    Package,
    Folded,
}

#[derive(Clone, Debug)]
pub struct DiskNode {
    pub name: String,
    pub kind: NodeKind,
    pub logical: u64,
    pub allocated: u64,
    pub files: u64,
    pub dirs: u64,
    pub device: u64,
    pub inode: u64,
    pub modified: Option<SystemTime>,
    pub folded_count: u64,
    pub children: Vec<DiskNode>,
}

impl DiskNode {
    pub fn new(name: String, kind: NodeKind, device: u64, inode: u64) -> Self {
        Self {
            name,
            kind,
            logical: 0,
            allocated: 0,
            files: 0,
            dirs: 0,
            device,
            inode,
            modified: None,
            folded_count: 0,
            children: Vec::new(),
        }
    }

    fn sort_children(&mut self) {
        self.children.sort_by(|a, b| {
            b.allocated
                .cmp(&a.allocated)
                .then_with(|| b.logical.cmp(&a.logical))
                .then_with(|| a.name.cmp(&b.name))
        });
    }

    /// Children largest first; files beyond `FILES_PER_DIR` folded into one node.
    fn finalize(&mut self) {
        self.sort_children();
        let file_count = self.children.iter().filter(|c| c.kind == NodeKind::File).count();
        if file_count <= FILES_PER_DIR {
            return;
        }
        let mut folded = DiskNode::new(String::new(), NodeKind::Folded, self.device, 0);
        let mut kept = Vec::with_capacity(FILES_PER_DIR + 8);
        let mut seen_files = 0;
        for child in self.children.drain(..) {
            if child.kind == NodeKind::File {
                seen_files += 1;
                if seen_files > FILES_PER_DIR {
                    folded.logical += child.logical;
                    folded.allocated += child.allocated;
                    folded.files += 1;
                    folded.folded_count += 1;
                    continue;
                }
            }
            kept.push(child);
        }
        folded.name = format!("… diğer {} dosya", folded.folded_count);
        kept.push(folded);
        self.children = kept;
        self.sort_children();
    }

    /// Resolve a descendant by name segments (folded nodes are not addressable).
    pub fn find(&self, segments: &[String]) -> Option<&DiskNode> {
        let mut node = self;
        for segment in segments {
            node = node
                .children
                .iter()
                .find(|c| c.kind != NodeKind::Folded && &c.name == segment)?;
        }
        Some(node)
    }

    /// Remove a descendant and subtract its totals from every ancestor.
    pub fn remove(&mut self, segments: &[String]) -> Option<DiskNode> {
        let (first, rest) = segments.split_first()?;
        let index = self
            .children
            .iter()
            .position(|c| c.kind != NodeKind::Folded && &c.name == first)?;
        let removed = if rest.is_empty() {
            self.children.remove(index)
        } else {
            self.children[index].remove(rest)?
        };
        self.logical = self.logical.saturating_sub(removed.logical);
        self.allocated = self.allocated.saturating_sub(removed.allocated);
        self.files = self.files.saturating_sub(removed.files);
        let own_dir = u64::from(matches!(removed.kind, NodeKind::Dir | NodeKind::Package));
        self.dirs = self.dirs.saturating_sub(removed.dirs + own_dir);
        Some(removed)
    }
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub entries: u64,
    pub bytes: u64,
    pub current: String,
}

#[derive(Clone, Debug)]
pub struct DiskTree {
    pub root: DiskNode,
    pub issues: Vec<String>,
    pub entries: u64,
    pub cancelled: bool,
}

struct Frame {
    dir: Dir,
    entries: ReadDir,
    node: DiskNode,
    relative: PathBuf,
}

fn modified_of(metadata: &cap_std::fs::Metadata) -> Option<SystemTime> {
    metadata.modified().ok().map(|time| time.into_std())
}

fn allocated_of(metadata: &cap_std::fs::Metadata) -> u64 {
    metadata.blocks().saturating_mul(512)
}

/// Pop the deepest frame, finalize it and fold it into its parent (or the slot).
fn pop_frame(stack: &mut Vec<Frame>, root_slot: &mut Option<DiskNode>) {
    let Some(mut finished) = stack.pop() else {
        return;
    };
    finished.node.finalize();
    match stack.last_mut() {
        Some(parent) => {
            parent.node.logical += finished.node.logical;
            parent.node.allocated += finished.node.allocated;
            parent.node.files += finished.node.files;
            parent.node.dirs += finished.node.dirs + 1;
            parent.node.children.push(finished.node);
        }
        None => *root_slot = Some(finished.node),
    }
}

/// Size-only, read-only traversal of a package (`.app`, `.photoslibrary`, …).
#[allow(clippy::too_many_arguments)]
fn sum_package(
    dir: &Dir,
    device: u64,
    node: &mut DiskNode,
    seen_links: &mut HashSet<(u64, u64)>,
    cancelled: &AtomicBool,
    issues: &mut Vec<String>,
    entries_seen: &mut u64,
    depth: usize,
) {
    if depth > PACKAGE_MAX_DEPTH {
        return;
    }
    let read = match dir.read_dir(".") {
        Ok(read) => read,
        Err(error) => {
            issues.push(format!("{}: {error}", node.name));
            return;
        }
    };
    for entry in read {
        if cancelled.load(Ordering::Relaxed) {
            return;
        }
        let Ok(entry) = entry else { continue };
        let name = entry.file_name();
        let Ok(meta) = dir.symlink_metadata(&name) else {
            continue;
        };
        *entries_seen += 1;
        if meta.file_type().is_symlink() || meta.dev() != device {
            continue;
        }
        if meta.is_dir() {
            if let Ok(child) = dir.open_dir(&name)
                && let Ok(opened) = child.metadata(".")
                && opened.dev() == meta.dev()
                && opened.ino() == meta.ino()
            {
                sum_package(&child, device, node, seen_links, cancelled, issues, entries_seen, depth + 1);
            }
        } else if meta.is_file() {
            if meta.nlink() > 1 && !seen_links.insert((meta.dev(), meta.ino())) {
                continue;
            }
            node.files += 1;
            node.logical += meta.len();
            node.allocated += allocated_of(&meta);
        }
    }
}

/// Build the size tree under `root`. Never follows symlinks, never crosses the
/// root's device, never writes.
pub fn scan_tree(
    root: &SelectedRoot,
    cancelled: &AtomicBool,
    mut progress: impl FnMut(&Progress),
) -> DiskTree {
    let root_name = root
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| root.path.display().to_string());
    let mut issues = Vec::new();
    let mut seen_links: HashSet<(u64, u64)> = HashSet::new();
    let mut entries_seen: u64 = 0;
    let mut bytes_seen: u64 = 0;
    let mut root_slot: Option<DiskNode> = None;
    let mut stack: Vec<Frame> = Vec::new();
    let root_node = DiskNode::new(root_name.clone(), NodeKind::Dir, root.device, root.inode);
    match root.dir.try_clone().and_then(|dir| {
        let entries = dir.read_dir(".")?;
        Ok((dir, entries))
    }) {
        Ok((dir, entries)) => stack.push(Frame {
            dir,
            entries,
            node: root_node,
            relative: PathBuf::new(),
        }),
        Err(error) => {
            issues.push(error.to_string());
            return DiskTree {
                root: root_node,
                issues,
                entries: 0,
                cancelled: false,
            };
        }
    }
    loop {
        if cancelled.load(Ordering::Relaxed) {
            break;
        }
        let next = match stack.last_mut() {
            Some(frame) => frame.entries.next(),
            None => break,
        };
        let Some(entry) = next else {
            pop_frame(&mut stack, &mut root_slot);
            continue;
        };
        let mut new_frame: Option<Frame> = None;
        {
            let frame = stack.last_mut().expect("frame");
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    issues.push(format!("{}: {error}", frame.relative.display()));
                    continue;
                }
            };
            let name = entry.file_name();
            let relative = frame.relative.join(&name);
            let metadata = match frame.dir.symlink_metadata(&name) {
                Ok(meta) => meta,
                Err(error) => {
                    issues.push(format!("{}: {error}", relative.display()));
                    continue;
                }
            };
            entries_seen += 1;
            if entries_seen.is_multiple_of(PROGRESS_EVERY) {
                progress(&Progress {
                    entries: entries_seen,
                    bytes: bytes_seen,
                    current: frame.relative.display().to_string(),
                });
            }
            if metadata.file_type().is_symlink() || metadata.dev() != root.device {
                continue;
            }
            let display = name.to_string_lossy().into_owned();
            if metadata.is_dir() {
                if is_package(&name) {
                    match frame.dir.open_dir(&name) {
                        Ok(package_dir) => {
                            let mut node =
                                DiskNode::new(display, NodeKind::Package, metadata.dev(), metadata.ino());
                            node.modified = modified_of(&metadata);
                            sum_package(
                                &package_dir,
                                root.device,
                                &mut node,
                                &mut seen_links,
                                cancelled,
                                &mut issues,
                                &mut entries_seen,
                                0,
                            );
                            bytes_seen += node.allocated;
                            frame.node.logical += node.logical;
                            frame.node.allocated += node.allocated;
                            frame.node.files += node.files;
                            frame.node.dirs += 1;
                            frame.node.children.push(node);
                        }
                        Err(error) => issues.push(format!("{}: {error}", relative.display())),
                    }
                    continue;
                }
                match frame.dir.open_dir(&name) {
                    Ok(child) => match child.metadata(".") {
                        Ok(opened) if opened.dev() == metadata.dev() && opened.ino() == metadata.ino() => {
                            match child.read_dir(".") {
                                Ok(entries) => {
                                    let mut node =
                                        DiskNode::new(display, NodeKind::Dir, metadata.dev(), metadata.ino());
                                    node.modified = modified_of(&metadata);
                                    new_frame = Some(Frame {
                                        dir: child,
                                        entries,
                                        node,
                                        relative,
                                    });
                                }
                                Err(error) => issues.push(format!("{}: {error}", relative.display())),
                            }
                        }
                        Ok(_) => issues.push(format!("{}: dizin değişti", relative.display())),
                        Err(error) => issues.push(format!("{}: {error}", relative.display())),
                    },
                    Err(error) => issues.push(format!("{}: {error}", relative.display())),
                }
            } else if metadata.is_file() {
                if metadata.nlink() > 1 && !seen_links.insert((metadata.dev(), metadata.ino())) {
                    continue;
                }
                let mut node = DiskNode::new(display, NodeKind::File, metadata.dev(), metadata.ino());
                node.logical = metadata.len();
                node.allocated = allocated_of(&metadata);
                node.files = 1;
                node.modified = modified_of(&metadata);
                bytes_seen += node.allocated;
                frame.node.logical += node.logical;
                frame.node.allocated += node.allocated;
                frame.node.files += 1;
                frame.node.children.push(node);
            }
        }
        if let Some(frame) = new_frame {
            stack.push(frame);
        }
    }
    let was_cancelled = cancelled.load(Ordering::Relaxed);
    while !stack.is_empty() {
        pop_frame(&mut stack, &mut root_slot);
    }
    let root_node = root_slot
        .unwrap_or_else(|| DiskNode::new(root_name, NodeKind::Dir, root.device, root.inode));
    DiskTree {
        root: root_node,
        issues,
        entries: entries_seen,
        cancelled: was_cancelled,
    }
}

/// Largest files (and packages) anywhere in the tree, with their name path.
pub fn top_files(root: &DiskNode, limit: usize) -> Vec<(Vec<String>, &DiskNode)> {
    let mut heap: BinaryHeap<Reverse<(u64, Vec<String>, usize)>> = BinaryHeap::new();
    let mut nodes: Vec<&DiskNode> = Vec::new();
    let mut stack: Vec<(&DiskNode, Vec<String>)> = vec![(root, Vec::new())];
    while let Some((node, path)) = stack.pop() {
        for child in &node.children {
            match child.kind {
                NodeKind::Dir => {
                    let mut next = path.clone();
                    next.push(child.name.clone());
                    stack.push((child, next));
                }
                NodeKind::File | NodeKind::Package => {
                    if heap.len() < limit || heap.peek().is_some_and(|Reverse((min, _, _))| child.allocated > *min) {
                        let mut next = path.clone();
                        next.push(child.name.clone());
                        nodes.push(child);
                        heap.push(Reverse((child.allocated, next, nodes.len() - 1)));
                        if heap.len() > limit {
                            heap.pop();
                        }
                    }
                }
                NodeKind::Folded => {}
            }
        }
    }
    let mut out: Vec<(Vec<String>, &DiskNode)> = heap
        .into_iter()
        .map(|Reverse((_, path, index))| (path, nodes[index]))
        .collect();
    out.sort_by(|a, b| b.1.allocated.cmp(&a.1.allocated).then_with(|| a.0.cmp(&b.0)));
    out
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DiskKind {
    Image,
    Video,
    Audio,
    Document,
    Archive,
    Code,
    Package,
    Other,
}

impl DiskKind {
    pub const ALL: [Self; 8] = [
        Self::Video,
        Self::Image,
        Self::Audio,
        Self::Document,
        Self::Archive,
        Self::Code,
        Self::Package,
        Self::Other,
    ];

    pub fn of_name(name: &str) -> Self {
        let extension = Path::new(name)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        match extension.as_str() {
            "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "tiff" | "tif" | "heic" | "heif" | "raw" | "dng" | "svg" | "psd" => Self::Image,
            "mp4" | "mov" | "mkv" | "avi" | "webm" | "m4v" | "mts" | "wmv" => Self::Video,
            "mp3" | "wav" | "aac" | "flac" | "m4a" | "ogg" | "aiff" | "alac" => Self::Audio,
            "pdf" | "doc" | "docx" | "txt" | "md" | "rtf" | "odt" | "pages" | "xls" | "xlsx" | "numbers" | "ppt" | "pptx" | "key" | "csv" => Self::Document,
            "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "dmg" | "iso" | "pkg" => Self::Archive,
            "rs" | "js" | "ts" | "py" | "swift" | "c" | "cpp" | "h" | "java" | "go" | "rb" | "json" | "toml" | "yaml" | "yml" | "html" | "css" | "o" | "a" | "rlib" | "wasm" => Self::Code,
            _ => Self::Other,
        }
    }

    pub const fn title(self) -> &'static str {
        match self {
            Self::Image => "Görsel",
            Self::Video => "Video",
            Self::Audio => "Müzik",
            Self::Document => "Belge",
            Self::Archive => "Arşiv",
            Self::Code => "Kod ve derleme",
            Self::Package => "Uygulama ve paket",
            Self::Other => "Diğer",
        }
    }
}

/// Allocated bytes and item count per kind over the whole tree.
pub fn kind_breakdown(root: &DiskNode) -> Vec<(DiskKind, u64, u64)> {
    let mut totals: HashMap<DiskKind, (u64, u64)> = HashMap::new();
    let mut stack: Vec<&DiskNode> = vec![root];
    while let Some(node) = stack.pop() {
        for child in &node.children {
            let kind = match child.kind {
                NodeKind::Dir => {
                    stack.push(child);
                    continue;
                }
                NodeKind::Package => DiskKind::Package,
                NodeKind::File => DiskKind::of_name(&child.name),
                NodeKind::Folded => DiskKind::Other,
            };
            let entry = totals.entry(kind).or_insert((0, 0));
            entry.0 += child.allocated;
            entry.1 += child.files.max(1);
        }
    }
    let mut out: Vec<(DiskKind, u64, u64)> = DiskKind::ALL
        .iter()
        .filter_map(|kind| totals.get(kind).map(|(bytes, count)| (*kind, *bytes, *count)))
        .collect();
    out.sort_by(|a, b| b.1.cmp(&a.1));
    out
}

/// Home-relative locations that are never offered for moving to Trash.
pub const HOME_PROTECTED: [&str; 7] = [
    "Library",
    "Library/Keychains",
    "Library/Application Support/MacCare",
    "Library/Mobile Documents",
    ".Trash",
    ".ssh",
    ".gnupg",
];

/// The scan root itself is always protected; under the home folder the fixed
/// list plus every top-level dot entry are protected as well.
pub fn is_protected(root_is_home: bool, segments: &[String]) -> bool {
    if segments.is_empty() {
        return true;
    }
    if !root_is_home {
        return false;
    }
    let joined = segments.join("/");
    if HOME_PROTECTED.contains(&joined.as_str()) {
        return true;
    }
    segments.len() == 1 && segments[0].starts_with('.')
}
```

- [ ] **Step 5: GREEN** — `rtk cargo test --test disk_map` (tauri_commands::disk_map henüz yok; Task B3'e kadar `tests/disk_map.rs` derlenir çünkü `tauri_commands/mod.rs` değişmedi). `rtk cargo clippy --all-targets -- -D warnings`.
- [ ] **Step 6: Commit** — `rtk git add src/scanner/disk_map.rs src/scanner/mod.rs src/scanner/selected.rs tests/disk_map.rs && rtk git commit -m "feat(scanner): capability-relative disk map tree scanner"`

### Task B2: `SystemTrash::move_directory`

**Files:** `src/cleanup.rs` (impl SystemTrash içine, `move_leftover` sonrası), `tests/disk_map.rs`

- [ ] **Step 1: Başarısız test** — `tests/disk_map.rs` ekle:
```rust
#[test]
fn move_directory_moves_whole_folder_into_trash() {
    let (_guard, home) = home();
    let root = home.join("Downloads");
    write(&root.join("old/a.bin"), 10);
    write(&root.join("old/b/c.bin"), 20);
    write(&root.join("keep.bin"), 5);
    let selected = SelectedRoot::open(&root).unwrap();
    let meta = std::fs::metadata(root.join("old")).unwrap();
    use std::os::unix::fs::MetadataExt as _;
    let home_dir = scanner::open_verified_home(&home).unwrap();
    let mut backend = cleanup::SystemTrash::default();
    backend
        .move_directory(&home_dir, &selected, Path::new("old"), meta.dev(), meta.ino())
        .unwrap();
    assert!(!root.join("old").exists());
    assert!(root.join("keep.bin").exists());
    let moved: Vec<_> = std::fs::read_dir(home.join(".Trash")).unwrap().flatten().collect();
    assert_eq!(moved.len(), 1);
    assert!(moved[0].path().join("b/c.bin").exists(), "alt ağaç bütün taşınır");
    // Yanlış inode ile ikinci deneme reddedilir, Çöp'e yeni öğe eklenmez.
    assert!(backend.move_directory(&home_dir, &selected, Path::new("keep.bin"), meta.dev(), meta.ino()).is_err());
}
```
- [ ] **Step 2: RED**
- [ ] **Step 3: Uygula** — `src/cleanup.rs` import satırına `FileIdentity` ekle (`scanner::{self, FileCandidate, FileIdentity, …}`) ve `std::time::SystemTime`; `impl SystemTrash` içine:
```rust
    /// Move a reviewed directory or package through the same verified Trash
    /// rename. Identity is dev/ino only: a directory's mtime changes whenever a
    /// child changes, so it cannot be part of the check.
    pub fn move_directory(
        &mut self,
        home: &Dir,
        root: &SelectedRoot,
        relative_path: &Path,
        device: u64,
        inode: u64,
    ) -> io::Result<()> {
        let probe = SelectedFile {
            relative_path: relative_path.to_path_buf(),
            identity: FileIdentity {
                size: 0,
                modified: SystemTime::UNIX_EPOCH,
                device,
                inode,
            },
        };
        let (parent, name) = root.open_parent(&probe)?;
        self.move_verified(
            home,
            &parent,
            &name,
            device,
            |directory, leaf| {
                let meta = directory.symlink_metadata(leaf)?;
                if meta.file_type().is_symlink()
                    || !meta.is_dir()
                    || meta.dev() != device
                    || meta.ino() != inode
                {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "klasör taramadan sonra değişti",
                    ));
                }
                Ok(())
            },
            (|| {}, &mut || {}),
        )
    }
```
- [ ] **Step 4: GREEN + clippy**, commit `feat(cleanup): verified whole-directory move to Trash`

### Task B3: `tauri_commands::disk_map` ve kayıt

**Files:**
- Create: `src/tauri_commands/disk_map.rs`
- Modify: `src/tauri_commands/mod.rs` (`pub mod disk_map;`), `src/main.rs` (4 komut)
- Test: `tests/disk_map.rs`, `tests/ui_contract.rs` (`parity_command_surface_is_fully_registered` listesine 4 ad)

- [ ] **Step 1: Başarısız testler** — `tests/disk_map.rs`:
```rust
use tauri_commands::disk_map as cmd;

#[test]
fn scan_command_returns_root_with_children_top_files_and_kinds() {
    let (_guard, home) = home();
    write(&home.join("Downloads/movie.mp4"), 5000);
    write(&home.join("Downloads/docs/a.pdf"), 100);
    let dto = cmd::scan_disk_map_at(&home, Path::new("Downloads"), &AtomicBool::new(false), |_| {}).unwrap();
    assert!(dto.scan_id > 0);
    assert_eq!(dto.display_root, "~/Downloads");
    assert!(!dto.root_is_home);
    assert_eq!(dto.root.children.len(), 2);
    assert_eq!(dto.root.children[0].name, "movie.mp4");
    assert_eq!(dto.top_files[0].path, vec!["movie.mp4".to_string()]);
    assert!(dto.kinds.iter().any(|k| k.title == "Video"));
    assert!(dto.writable);
    let docs = cmd::get_disk_map_children_at(dto.scan_id, &["docs".to_string()], 1, 0).unwrap();
    assert_eq!(docs.children.len(), 1);
    assert_eq!(docs.children[0].name, "a.pdf");
}

#[test]
fn home_scan_marks_protected_entries() {
    let (_guard, home) = home();
    write(&home.join("Library/Caches/x.bin"), 10);
    write(&home.join(".ssh/id"), 1);
    write(&home.join("Documents/d.txt"), 1);
    let dto = cmd::scan_disk_map_at(&home, Path::new(""), &AtomicBool::new(false), |_| {}).unwrap();
    assert!(dto.root_is_home);
    assert_eq!(dto.display_root, "~");
    let by_name = |name: &str| dto.root.children.iter().find(|c| c.name == name).unwrap();
    assert!(by_name("Library").protected);
    assert!(by_name(".ssh").protected);
    assert!(!by_name("Documents").protected);
    assert!(by_name(".Trash").protected);
}

#[test]
fn children_dto_folds_beyond_limit_and_limit_zero_shows_all() {
    let (_guard, home) = home();
    for index in 0..(cmd::MAX_CHILDREN + 10) {
        write(&home.join(format!("Many/f{index:03}.bin")), 1 + index);
    }
    let dto = cmd::scan_disk_map_at(&home, Path::new("Many"), &AtomicBool::new(false), |_| {}).unwrap();
    assert_eq!(dto.root.children.len(), cmd::MAX_CHILDREN + 1);
    let last = dto.root.children.last().unwrap();
    assert_eq!(last.kind, NodeKind::Folded);
    assert!(last.name.contains("10"));
    let all = cmd::get_disk_map_children_at(dto.scan_id, &[], 1, 0).unwrap();
    assert_eq!(all.children.len(), cmd::MAX_CHILDREN + 10);
}

#[test]
fn trash_command_moves_files_and_folders_updates_tree_and_refuses_protected() {
    let (_guard, home) = home();
    write(&home.join("Downloads/big.bin"), 4000);
    write(&home.join("Downloads/sub/x.bin"), 300);
    write(&home.join("Downloads/sub/y.bin"), 200);
    write(&home.join("Downloads/keep.txt"), 7);
    let dto = cmd::scan_disk_map_at(&home, Path::new("Downloads"), &AtomicBool::new(false), |_| {}).unwrap();
    let report = cmd::trash_disk_map_items_at(
        &home,
        dto.scan_id,
        &[vec!["big.bin".to_string()], vec!["sub".to_string()], vec![]],
    )
    .unwrap();
    assert_eq!(report.moved_count, 2);
    assert_eq!(report.freed_bytes, 4500);
    assert_eq!(report.issues.len(), 1, "kök korunur: {:?}", report.issues);
    assert!(!home.join("Downloads/big.bin").exists());
    assert!(!home.join("Downloads/sub").exists());
    assert!(home.join("Downloads/keep.txt").exists());
    assert_eq!(std::fs::read_dir(home.join(".Trash")).unwrap().count(), 2);
    let root = report.root.unwrap();
    assert_eq!(root.children.len(), 1);
    assert_eq!(root.logical, 7);
    // Taşınan öğe ikinci kez istenirse ağaçta bulunmaz, hata olarak raporlanır.
    let again = cmd::trash_disk_map_items_at(&home, dto.scan_id, &[vec!["big.bin".to_string()]]).unwrap();
    assert_eq!(again.moved_count, 0);
    assert_eq!(again.issues.len(), 1);
}

#[test]
fn cancelled_scan_command_returns_interrupted() {
    let (_guard, home) = home();
    write(&home.join("Downloads/a.bin"), 1);
    let cancelled = AtomicBool::new(true);
    let error = cmd::scan_disk_map_at(&home, Path::new("Downloads"), &cancelled, |_| {}).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::Interrupted);
}
```
- [ ] **Step 2: RED**
- [ ] **Step 3: `src/tauri_commands/disk_map.rs`**

```rust
//! Disk Haritası komutları: ilerleme kanallı ağaç tarama, derinlik sınırlı
//! çocuk sorgusu ve seçili öğelerin doğrulanmış Çöp Sepeti taşıması.

use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Instant, SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

use crate::{
    cleanup::{SelectedTrashBackend, SystemTrash},
    persistence::{OperationKind, StatsCategory},
    scanner::{
        self, FileIdentity,
        disk_map::{self, DiskKind, DiskNode, DiskTree, NodeKind},
        selected::{SelectedFile, SelectedRoot},
    },
};

/// Bir düğüm için DTO'ya yazılan en fazla çocuk (kalanı katlanır).
pub const MAX_CHILDREN: usize = 60;
/// "En Büyük Dosyalar" sekmesi uzunluğu.
pub const TOP_FILES: usize = 50;
const KEEP_STATES: usize = 2;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiskMapProgressDto {
    pub entries: u64,
    pub bytes: u64,
    pub current: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskNodeDto {
    pub name: String,
    pub kind: NodeKind,
    pub logical: u64,
    pub allocated: u64,
    pub files: u64,
    pub dirs: u64,
    pub modified_unix_seconds: u64,
    pub protected: bool,
    pub child_count: usize,
    pub children: Vec<DiskNodeDto>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopFileDto {
    pub path: Vec<String>,
    pub allocated: u64,
    pub logical: u64,
    pub kind: DiskKind,
    pub protected: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KindTotalDto {
    pub kind: DiskKind,
    pub title: String,
    pub allocated: u64,
    pub count: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMapScanDto {
    pub scan_id: u64,
    pub root_path: String,
    pub display_root: String,
    pub root_is_home: bool,
    pub writable: bool,
    pub root: DiskNodeDto,
    pub top_files: Vec<TopFileDto>,
    pub kinds: Vec<KindTotalDto>,
    pub issues: Vec<String>,
    pub entries: u64,
    pub elapsed_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DiskTrashReportDto {
    pub moved_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
    pub root: Option<DiskNodeDto>,
}

struct DiskState {
    root: SelectedRoot,
    tree: DiskTree,
    root_is_home: bool,
}

static STATES: Mutex<Option<HashMap<u64, DiskState>>> = Mutex::new(None);
static CANCEL: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn store_state(state: DiskState) -> u64 {
    let id = super::next_state_id();
    if let Ok(mut states) = STATES.lock() {
        let map = states.get_or_insert_with(HashMap::new);
        map.insert(id, state);
        while map.len() > KEEP_STATES {
            let Some(oldest) = map.keys().copied().min() else { break };
            map.remove(&oldest);
        }
    }
    id
}

fn not_found() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "Tarama durumu bulunamadı; yeniden tarayın")
}

/// `""`/`"~"` → ev; bilinen adlar → ev altı; diğerleri olduğu gibi.
fn resolve_folder(home: &Path, folder: &Path) -> PathBuf {
    let text = folder.to_str().unwrap_or_default();
    if text.is_empty() || text == "~" {
        return home.to_path_buf();
    }
    if matches!(text, "Downloads" | "Documents" | "Desktop" | "Pictures" | "Movies" | "Music") {
        return home.join(text);
    }
    folder.to_path_buf()
}

fn display_root(home: &Path, path: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

fn unix_seconds(time: Option<SystemTime>) -> u64 {
    time.and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// Depth-limited DTO; children sorted largest first, folded beyond `limit`
/// (`limit == 0` → hepsi).
fn to_dto(node: &DiskNode, root_is_home: bool, path: &[String], depth: u8, limit: usize) -> DiskNodeDto {
    let mut children = Vec::new();
    if depth > 0 {
        let mut rest = DiskNode::new(String::new(), NodeKind::Folded, node.device, 0);
        for (index, child) in node.children.iter().enumerate() {
            if limit == 0 || index < limit {
                let mut child_path = path.to_vec();
                child_path.push(child.name.clone());
                children.push(to_dto(child, root_is_home, &child_path, depth - 1, limit));
            } else {
                rest.logical += child.logical;
                rest.allocated += child.allocated;
                rest.files += child.files;
                rest.dirs += child.dirs;
                rest.folded_count += 1;
            }
        }
        if rest.folded_count > 0 {
            rest.name = format!("… diğer {} öğe", rest.folded_count);
            children.push(to_dto(&rest, root_is_home, path, 0, limit));
        }
    }
    DiskNodeDto {
        name: node.name.clone(),
        kind: node.kind,
        logical: node.logical,
        allocated: node.allocated,
        files: node.files,
        dirs: node.dirs,
        modified_unix_seconds: unix_seconds(node.modified),
        protected: node.kind != NodeKind::Folded && disk_map::is_protected(root_is_home, path),
        child_count: node.children.len(),
        children,
    }
}

pub(crate) fn scan_disk_map_at(
    home: &Path,
    folder: &Path,
    cancelled: &AtomicBool,
    progress: impl FnMut(&disk_map::Progress),
) -> io::Result<DiskMapScanDto> {
    let path = resolve_folder(home, folder);
    let root = SelectedRoot::open(&path)?;
    let home_device = scanner::open_verified_home(home)?.metadata(".")?;
    let home_device = cap_std::fs::MetadataExt::dev(&home_device);
    let started = Instant::now();
    let tree = disk_map::scan_tree(&root, cancelled, progress);
    if tree.cancelled {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "Tarama iptal edildi"));
    }
    let root_is_home = path == home;
    let top_files = disk_map::top_files(&tree.root, TOP_FILES)
        .into_iter()
        .map(|(segments, node)| TopFileDto {
            protected: disk_map::is_protected(root_is_home, &segments),
            kind: if node.kind == NodeKind::Package { DiskKind::Package } else { DiskKind::of_name(&node.name) },
            path: segments,
            allocated: node.allocated,
            logical: node.logical,
        })
        .collect();
    let kinds = disk_map::kind_breakdown(&tree.root)
        .into_iter()
        .map(|(kind, allocated, count)| KindTotalDto { kind, title: kind.title().to_owned(), allocated, count })
        .collect();
    let dto_root = to_dto(&tree.root, root_is_home, &[], 1, MAX_CHILDREN);
    let issues = tree.issues.clone();
    let entries = tree.entries;
    let writable = root.device == home_device;
    let scan_id = store_state(DiskState { root, tree, root_is_home });
    Ok(DiskMapScanDto {
        scan_id,
        root_path: path.display().to_string(),
        display_root: display_root(home, &path),
        root_is_home,
        writable,
        root: dto_root,
        top_files,
        kinds,
        issues,
        entries,
        elapsed_ms: started.elapsed().as_millis() as u64,
    })
}

pub(crate) fn get_disk_map_children_at(scan_id: u64, path: &[String], depth: u8, limit: usize) -> io::Result<DiskNodeDto> {
    let states = STATES.lock().map_err(|_| io::Error::other("durum kilidi"))?;
    let state = states.as_ref().and_then(|m| m.get(&scan_id)).ok_or_else(not_found)?;
    let node = state.tree.root.find(path).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "klasör ağaçta yok"))?;
    Ok(to_dto(node, state.root_is_home, path, depth.clamp(1, 2), limit))
}

pub(crate) fn trash_disk_map_items_at(home: &Path, scan_id: u64, paths: &[Vec<String>]) -> io::Result<DiskTrashReportDto> {
    let home_dir = scanner::open_verified_home(home)?;
    scanner::trash_probe::check_trash(&home_dir)?;
    let home_device = cap_std::fs::MetadataExt::dev(&home_dir.metadata(".")?);
    let mut states = STATES.lock().map_err(|_| io::Error::other("durum kilidi"))?;
    let state = states.as_mut().and_then(|m| m.get_mut(&scan_id)).ok_or_else(not_found)?;
    if state.root.device != home_device {
        return Err(io::Error::new(io::ErrorKind::Unsupported, "Bu klasör başka bir diskte; yalnız analiz yapılabilir"));
    }
    state.root.revalidate_identity()?;
    let mut backend = SystemTrash::default();
    let mut report = DiskTrashReportDto::default();
    let mut moved_sizes = Vec::new();
    for segments in paths {
        let display = if segments.is_empty() { "(kök)".to_owned() } else { segments.join("/") };
        if disk_map::is_protected(state.root_is_home, segments) {
            report.issues.push(format!("{display}: korunan konum, taşınmadı"));
            continue;
        }
        let Some(node) = state.tree.root.find(segments) else {
            report.issues.push(format!("{display}: ağaçta bulunamadı (zaten taşınmış olabilir)"));
            continue;
        };
        let relative: PathBuf = segments.iter().collect();
        let outcome = match node.kind {
            NodeKind::File => {
                let file = SelectedFile {
                    relative_path: relative,
                    identity: FileIdentity {
                        size: node.logical,
                        modified: node.modified.unwrap_or(UNIX_EPOCH),
                        device: node.device,
                        inode: node.inode,
                    },
                };
                backend.move_selected(&home_dir, &state.root, &file)
            }
            NodeKind::Dir | NodeKind::Package => backend.move_directory(&home_dir, &state.root, &relative, node.device, node.inode),
            NodeKind::Folded => Err(io::Error::new(io::ErrorKind::InvalidInput, "katlanmış öğe taşınamaz")),
        };
        match outcome {
            Ok(()) => {
                let bytes = state.tree.root.remove(segments).map_or(0, |n| n.logical);
                report.moved_count += 1;
                report.freed_bytes += bytes;
                moved_sizes.push(bytes);
            }
            Err(error) => report.issues.push(format!("{display}: {error}")),
        }
    }
    super::record_stats_or_issue(home, OperationKind::SelectedFolder, StatsCategory::Other, &moved_sizes, &mut report.issues);
    report.root = Some(to_dto(&state.tree.root, state.root_is_home, &[], 1, MAX_CHILDREN));
    Ok(report)
}

#[tauri::command(async)]
pub fn start_disk_map_scan(
    folder: Option<String>,
    on_progress: tauri::ipc::Channel<DiskMapProgressDto>,
) -> Result<DiskMapScanDto, String> {
    let home = super::get_verified_home()?;
    let cancelled = Arc::new(AtomicBool::new(false));
    if let Ok(mut slot) = CANCEL.lock()
        && let Some(previous) = slot.replace(Arc::clone(&cancelled))
    {
        previous.store(true, Ordering::Relaxed);
    }
    let result = scan_disk_map_at(&home, Path::new(&folder.unwrap_or_default()), &cancelled, |p| {
        let _ = on_progress.send(DiskMapProgressDto { entries: p.entries, bytes: p.bytes, current: p.current.clone() });
    });
    if let Ok(mut slot) = CANCEL.lock()
        && slot.as_ref().is_some_and(|flag| Arc::ptr_eq(flag, &cancelled))
    {
        *slot = None;
    }
    result.map_err(|error| error.to_string())
}

#[tauri::command]
pub fn cancel_disk_map_scan() {
    if let Ok(slot) = CANCEL.lock()
        && let Some(flag) = slot.as_ref()
    {
        flag.store(true, Ordering::Relaxed);
    }
}

#[tauri::command(async)]
pub fn get_disk_map_children(scan_id: u64, path: Vec<String>, depth: u8, limit: usize) -> Result<DiskNodeDto, String> {
    get_disk_map_children_at(scan_id, &path, depth, limit).map_err(|error| error.to_string())
}

#[tauri::command(async)]
pub fn trash_disk_map_items(scan_id: u64, paths: Vec<Vec<String>>) -> Result<DiskTrashReportDto, String> {
    let home = super::get_verified_home()?;
    trash_disk_map_items_at(&home, scan_id, &paths).map_err(|error| error.to_string())
}
```
`src/tauri_commands/mod.rs`: `pub mod disk_map;` (alfabetik, `browser` sonrası). `src/main.rs` `generate_handler!` listesine (`prefs::save_preferences` sonrası):
```rust
            tauri_commands::disk_map::start_disk_map_scan,
            tauri_commands::disk_map::cancel_disk_map_scan,
            tauri_commands::disk_map::get_disk_map_children,
            tauri_commands::disk_map::trash_disk_map_items,
```
`tests/ui_contract.rs` `parity_command_surface_is_fully_registered` listesine aynı 4 ad.

- [ ] **Step 4: GREEN** — `rtk cargo test --test disk_map --test ui_contract`, fmt, clippy. Not: `cap_std::fs::MetadataExt::dev(&…)` tam yol çağrısı trait import gerektirmez.
- [ ] **Step 5: Commit** — `feat(tauri): disk map scan, children and verified trash commands`

---

## Grup C — Disk Haritası arayüzü

### Task C1: Pane, nav, `diskmap.js`, MacCareUI köprüsü

**Files:**
- Modify: `ui/index.html` (nav 680 sonrası; pane `view-hizli-temizlik` kapanışından sonra; `<script src="app.js">` sonrası `<script src="diskmap.js"></script>`; `<style>` bloğuna `.dm-*` kuralları)
- Modify: `ui/app.js` (IIFE sonu: `window.MacCareUI = {...}`)
- Create: `ui/diskmap.js`
- Modify: `ui/tw.config.js` (`content` dizisine `"ui/diskmap.js"`)
- Test: `tests/ui_contract.rs`

- [ ] **Step 1: Sözleşme testleri** — `tests/ui_contract.rs`:
  - `frontend_invoked_commands` içine `const DISKMAP_JS: &str = include_str!("../ui/diskmap.js");` ve aynı marker döngüsünü `DISKMAP_JS` için tekrarla.
  - `SCAN_PANES` dizisine `"view-disk-haritasi"` (uzunluk 8).
  - Yeni test:
```rust
#[test]
fn disk_map_pane_contract() {
    let panes = view_pane_ids(INDEX_HTML);
    assert_eq!(panes.len(), 11, "Disk Haritası ile 11 pane: {panes:?}");
    assert_eq!(panes[2], "view-disk-haritasi", "Hızlı Temizlik'ten sonra gelir");
    assert!(INDEX_HTML.contains("data-view=\"disk-haritasi\""));
    let pane = pane_body(INDEX_HTML, "view-disk-haritasi");
    let idle = element_with_attr(pane, "data-scan-idle");
    for id in ["dmScanBtn", "dmScopeChips", "dmSelectFolderBtn", "dmDiskRing"] {
        assert!(idle.contains(&format!("id=\"{id}\"")), "{id} idle içinde");
    }
    let progress = element_with_attr(pane, "data-scan-progress");
    for id in ["dmProgEntries", "dmProgBytes", "dmProgCurrent", "dmCancelBtn"] {
        assert!(progress.contains(&format!("id=\"{id}\"")), "{id} ilerleme içinde");
    }
    assert!(!progress.contains("data-scan-stage"), "sahte aşama metni yok");
    let results = element_with_attr(pane, "data-scan-results");
    for id in ["dmBreadcrumb", "dmCanvas", "dmList", "dmTabs", "dmStickyBar", "dmTrashBtn", "dmRescanBtn", "dmSelectionSummary", "dmTooltip"] {
        assert!(results.contains(&format!("id=\"{id}\"")), "{id} sonuç içinde");
    }
    assert_sticky_bottom(INDEX_HTML, "dmStickyBar");
    assert!(INDEX_HTML.contains("<script src=\"diskmap.js\"></script>"));
    assert!(APP_JS.contains("window.MacCareUI = {"));
    for command in ["start_disk_map_scan", "cancel_disk_map_scan", "get_disk_map_children", "trash_disk_map_items"] {
        assert!(DISKMAP_JS.contains(&format!("'{command}'")), "diskmap.js {command} çağırmalı");
    }
    assert!(DISKMAP_JS.contains("core.Channel"), "ilerleme Channel ile gelir");
    assert!(!DISKMAP_JS.contains("innerHTML = `${"), "ham şablon innerHTML yok; escapeHtml kullan");
    let tw = include_str!("../ui/tw.config.js");
    assert!(tw.contains("\"ui/diskmap.js\""), "Tailwind içerik taraması diskmap.js'i kapsamalı");
}
```
- [ ] **Step 2: RED**
- [ ] **Step 3: `ui/app.js` köprü** — IIFE'nin son satırından (`})();`) hemen önce:
```js
  /* Disk Haritası (diskmap.js) için dışa açılan küçük API; CSP 'self' korunur. */
  window.MacCareUI = {
    invokeTauri,
    invokeTauriDetailed,
    showInvokeError,
    showResultMotion,
    showToast,
    showConfirmModal,
    runScanFlow,
    resetScanFlow,
    formatBytes,
    escapeHtml,
    syncChipGroupActive,
    maybeShowTrashAccessHelp,
    motion: MacCareMotion,
  };
```
- [ ] **Step 4: Nav** — 680 satırındaki Hızlı Temizlik `<a>`'sından sonra:
```html
          <!-- 2b. Disk Haritası -->
          <a class="nav-item flex items-center gap-2.5 px-3 py-2 rounded-lg text-on-surface-variant hover:bg-surface-container-high hover:text-on-surface transition-all font-body-sm text-body-sm border border-transparent" data-view="disk-haritasi" href="#disk-haritasi">
            <span class="material-symbols-outlined text-[18px]" aria-hidden="true">pie_chart</span>
            <span>Disk Haritası</span>
          </a>
```
- [ ] **Step 5: CSS** — `</style>` öncesine:
```css
    .dm-canvas-wrap { position: relative; min-height: 320px; }
    #dmCanvas { display: block; width: 100%; height: 100%; border-radius: 12px; cursor: pointer; }
    #dmTooltip { position: absolute; pointer-events: none; z-index: 20; }
    .dm-bar { height: 6px; border-radius: 9999px; background: #2C3442; opacity: .85; }
    .dm-row.is-hover { background: #FFF4DC; }
    @media (max-width: 1100px) { .dm-split { grid-template-columns: 1fr; } }
```
- [ ] **Step 6: Pane** — `view-hizli-temizlik` kapanış `</div>`'inden sonra:
```html
      <!-- VIEW 2b: DİSK HARİTASI -->
      <div id="view-disk-haritasi" class="view-pane hidden flex-col w-full gap-6">
        <section class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 lg:p-8 shadow-[4px_4px_0px_#2C3442] relative overflow-hidden flex flex-col sm:flex-row flex-wrap items-center justify-between gap-6">
          <div class="absolute inset-0 z-0" data-tauri-drag-region aria-hidden="true"></div>
          <div class="flex items-center gap-5 min-w-0 relative z-10 flex-1">
            <div class="w-20 h-20 rounded-2xl bg-[#FFF8EC] border-2 border-[#2C3442] p-2 flex items-center justify-center shadow-[3px_3px_0px_#2C3442] shrink-0">
              <img alt="Disk Haritası Maskotu" class="w-full h-full object-contain" src="assets/icons/system_monitor.svg">
            </div>
            <div class="min-w-0">
              <div class="flex items-center gap-2 flex-wrap">
                <h1 class="font-headline-lg text-headline-lg text-on-surface tracking-tight">Disk Haritası</h1>
                <span class="px-2 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">Ne nerede yer kaplıyor</span>
              </div>
              <p class="font-body-md text-body-md text-on-surface-variant mt-1">Klasörlerin ağırlığını haritada gör, içine in, büyük öğeleri seçip Çöp Sepeti'ne taşı.</p>
            </div>
          </div>
        </section>

        <div data-scan-idle class="flex flex-col gap-4">
          <section aria-label="Tarama kapsamı" class="w-full bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-4 shadow-[3px_3px_0px_#2C3442] flex flex-col gap-4">
            <div class="flex items-center gap-2 flex-wrap">
              <span class="font-label-sm text-label-sm uppercase text-on-surface-variant font-bold tracking-wider flex items-center gap-1.5 mr-1 shrink-0">
                <span class="material-symbols-outlined text-[16px]" aria-hidden="true">folder_supervised</span>
                Nereyi haritalayalım?
              </span>
              <div id="dmScopeChips" role="group" aria-label="Harita kapsamı" class="flex items-center gap-2 flex-wrap">
                <button type="button" data-folder="" aria-pressed="true" class="dm-scope-chip flex items-center gap-2 px-3.5 py-1.5 rounded-xl bg-primary-container border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-sm text-label-sm uppercase text-on-surface cursor-pointer whitespace-nowrap"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">home</span><span>Ev klasörü (~)</span></button>
                <button type="button" data-folder="Downloads" aria-pressed="false" class="dm-scope-chip flex items-center gap-2 px-3.5 py-1.5 rounded-xl bg-surface-container-lowest border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-sm text-label-sm uppercase text-on-surface hover:bg-surface-container-low cursor-pointer whitespace-nowrap"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">download</span><span>İndirilenler</span></button>
                <button type="button" data-folder="Documents" aria-pressed="false" class="dm-scope-chip flex items-center gap-2 px-3.5 py-1.5 rounded-xl bg-surface-container-lowest border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-sm text-label-sm uppercase text-on-surface hover:bg-surface-container-low cursor-pointer whitespace-nowrap"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">description</span><span>Belgeler</span></button>
                <button type="button" data-folder="Desktop" aria-pressed="false" class="dm-scope-chip flex items-center gap-2 px-3.5 py-1.5 rounded-xl bg-surface-container-lowest border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-sm text-label-sm uppercase text-on-surface hover:bg-surface-container-low cursor-pointer whitespace-nowrap"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">desktop_mac</span><span>Masaüstü</span></button>
                <button type="button" data-folder="Movies" aria-pressed="false" class="dm-scope-chip flex items-center gap-2 px-3.5 py-1.5 rounded-xl bg-surface-container-lowest border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-sm text-label-sm uppercase text-on-surface hover:bg-surface-container-low cursor-pointer whitespace-nowrap"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">movie</span><span>Filmler</span></button>
                <button type="button" data-folder="Pictures" aria-pressed="false" class="dm-scope-chip flex items-center gap-2 px-3.5 py-1.5 rounded-xl bg-surface-container-lowest border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-sm text-label-sm uppercase text-on-surface hover:bg-surface-container-low cursor-pointer whitespace-nowrap"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">photo_library</span><span>Resimler</span></button>
              </div>
            </div>
            <div class="flex flex-wrap items-center justify-between gap-3 pt-3 border-t border-[#2C3442]/10">
              <p class="font-body-md text-body-md text-on-surface">Seçili konum: <strong id="dmScopeLabel">~</strong></p>
              <div class="flex items-center gap-2 flex-wrap">
                <button id="dmSelectFolderBtn" type="button" class="flex items-center gap-2 px-3.5 py-2 rounded-xl bg-secondary-fixed text-on-surface border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-sm text-label-sm uppercase font-bold cursor-pointer whitespace-nowrap"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">drive_folder_upload</span><span>Klasör Seç... (Finder)</span></button>
                <button id="dmScanBtn" type="button" aria-label="Seçili konumun disk haritasını çıkar" class="maccare-disableable flex items-center justify-center gap-2.5 px-7 py-3 rounded-xl bg-primary-container text-on-surface font-label-lg text-label-lg uppercase border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] hover:translate-x-[1px] hover:translate-y-[1px] cursor-pointer whitespace-nowrap"><span class="material-symbols-outlined text-[20px]" aria-hidden="true">pie_chart</span><span>Haritayı Çıkar</span></button>
              </div>
            </div>
          </section>
          <section class="grid grid-cols-1 md:grid-cols-3 gap-4">
            <div class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-4 shadow-[2px_2px_0px_#2C3442] flex items-center gap-4 md:col-span-1">
              <svg id="dmDiskRing" viewBox="0 0 80 80" width="72" height="72" role="img" aria-label="Macintosh HD doluluk" class="shrink-0">
                <circle cx="40" cy="40" r="32" fill="none" stroke="#FFE9C7" stroke-width="12"></circle>
                <circle id="dmDiskRingFill" cx="40" cy="40" r="32" fill="none" stroke="#FF6B6B" stroke-width="12" stroke-linecap="round" stroke-dasharray="0 201" transform="rotate(-90 40 40)"></circle>
                <text id="dmDiskRingText" x="40" y="45" text-anchor="middle" font-size="16" font-weight="700" fill="#2C3442">—</text>
              </svg>
              <div class="min-w-0">
                <span class="font-label-sm text-label-sm uppercase text-on-surface-variant font-bold block">Macintosh HD</span>
                <span id="dmDiskRingDetail" class="font-body-sm text-body-sm text-on-surface block">Disk bilgisi bekleniyor</span>
              </div>
            </div>
            <div class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-4 shadow-[2px_2px_0px_#2C3442] flex flex-col gap-2">
              <span class="material-symbols-outlined text-primary text-[24px]" aria-hidden="true">account_tree</span>
              <span class="font-label-lg text-label-lg uppercase text-on-surface font-bold">Ne yapar</span>
              <p class="font-body-sm text-body-sm text-on-surface-variant">Her klasörün gerçek ağırlığını ölçer; sabit bağlantılar bir kez sayılır, uygulama paketleri tek parça görünür.</p>
            </div>
            <div class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-4 shadow-[2px_2px_0px_#2C3442] flex flex-col gap-2">
              <span class="material-symbols-outlined text-secondary text-[24px]" aria-hidden="true">shield</span>
              <span class="font-label-lg text-label-lg uppercase text-on-surface font-bold">Ne yapmaz</span>
              <p class="font-body-sm text-body-sm text-on-surface-variant">Symlink izlemez, başka diske geçmez, kalıcı silmez. Library kökü, anahtar zinciri ve iCloud klasörü kilitlidir.</p>
            </div>
          </section>
        </div>

        <div data-scan-progress hidden role="status" aria-live="polite" class="flex flex-col items-center justify-center gap-4 p-6 rounded-2xl border-2 border-[#2C3442] bg-surface-container-lowest shadow-[4px_4px_0px_#2C3442]">
          <div class="scan-orb" aria-hidden="true"></div>
          <div class="grid grid-cols-2 gap-x-8 gap-y-1 text-center">
            <span class="font-label-sm text-label-sm uppercase text-on-surface-variant font-bold">Taranan öğe</span>
            <span class="font-label-sm text-label-sm uppercase text-on-surface-variant font-bold">Toplanan</span>
            <span id="dmProgEntries" class="font-headline-sm text-headline-sm text-on-surface font-extrabold">0</span>
            <span id="dmProgBytes" class="font-headline-sm text-headline-sm text-on-surface font-extrabold">0 B</span>
          </div>
          <p id="dmProgCurrent" class="font-body-sm text-body-sm text-on-surface-variant font-mono truncate max-w-full">~</p>
          <button id="dmCancelBtn" type="button" class="px-4 py-2 rounded-xl bg-surface-container-lowest text-on-surface border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-md text-label-md uppercase cursor-pointer">İptal</button>
        </div>

        <div data-scan-results hidden class="flex flex-col gap-4">
          <div class="flex flex-wrap items-center justify-between gap-3">
            <nav id="dmBreadcrumb" aria-label="Klasör yolu" class="flex items-center gap-1 flex-wrap font-label-md text-label-md text-on-surface min-w-0"></nav>
            <div class="flex items-center gap-2 flex-wrap">
              <span id="dmTotalLabel" class="font-label-sm text-label-sm uppercase text-secondary font-bold">—</span>
              <button id="dmRevealBtn" type="button" aria-label="Geçerli klasörü Finder'da göster" class="px-3 py-2 rounded-xl bg-surface-container-lowest text-on-surface border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-md text-label-md uppercase cursor-pointer">Finder</button>
              <button id="dmRescanBtn" type="button" aria-label="Sonuçları kapat ve yeniden tara" class="px-4 py-2 rounded-xl bg-surface-container-lowest text-on-surface border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-md text-label-md uppercase cursor-pointer">Yeniden Tara</button>
            </div>
          </div>
          <div id="dmIssuesNote" hidden class="font-body-sm text-body-sm text-on-surface-variant"></div>
          <div class="dm-split grid gap-4" style="grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);">
            <section aria-label="Harita" class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-3 shadow-[3px_3px_0px_#2C3442] dm-canvas-wrap" style="height: 440px;">
              <canvas id="dmCanvas" role="img" aria-label="Klasör ağırlık haritası"></canvas>
              <div id="dmTooltip" hidden class="px-2.5 py-1.5 rounded-lg bg-[#2C3442] text-[#FFF8EC] font-body-sm text-body-sm shadow"></div>
            </section>
            <section aria-label="Liste" class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-3 shadow-[3px_3px_0px_#2C3442] flex flex-col gap-3 min-w-0" style="max-height: 440px;">
              <div id="dmTabs" role="tablist" class="flex items-center gap-1.5 flex-wrap">
                <button type="button" role="tab" data-tab="folders" aria-selected="true" class="px-3 py-1.5 rounded-lg bg-primary-container font-label-sm text-label-sm uppercase font-bold border border-[#2C3442] cursor-pointer">Klasörler</button>
                <button type="button" role="tab" data-tab="top" aria-selected="false" class="px-3 py-1.5 rounded-lg bg-surface-container-lowest font-label-sm text-label-sm uppercase font-bold border-[#2C3442]/30 hover:bg-[#FFF8EC] cursor-pointer">En Büyük Dosyalar</button>
                <button type="button" role="tab" data-tab="kinds" aria-selected="false" class="px-3 py-1.5 rounded-lg bg-surface-container-lowest font-label-sm text-label-sm uppercase font-bold border-[#2C3442]/30 hover:bg-[#FFF8EC] cursor-pointer">Türe Göre</button>
              </div>
              <div id="dmList" role="list" class="flex flex-col gap-1.5 overflow-y-auto min-h-0 pr-1"></div>
            </section>
          </div>
          <footer id="dmStickyBar" class="maccare-sticky-bar w-full bg-[#FFF8EC]/90 backdrop-blur-md border-2 border-[#2C3442] rounded-2xl shadow-[3px_3px_0px_#2C3442] p-4 flex flex-col sm:flex-row flex-wrap items-center justify-between gap-4 select-none">
            <p class="font-body-sm text-body-sm text-on-surface-variant font-medium"><strong class="text-on-surface font-bold">GÜVENLİ TAŞIMA:</strong> Seçtiklerin macOS Çöp Sepeti'ne gider; Finder'dan geri alınabilir. Kalıcı silme yok.</p>
            <div class="flex items-center gap-3 flex-wrap shrink-0">
              <span id="dmSelectionSummary" aria-live="polite" class="font-label-sm text-label-sm uppercase text-secondary font-bold whitespace-nowrap">Seçili öğe yok</span>
              <button id="dmTrashBtn" type="button" disabled class="maccare-disableable flex items-center gap-2 px-5 py-2.5 rounded-xl bg-primary-container text-on-surface font-label-lg text-label-lg uppercase font-bold border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] cursor-pointer whitespace-nowrap"><span class="material-symbols-outlined text-[18px]" aria-hidden="true">delete_sweep</span><span>Seçilenleri Çöp Sepeti'ne Taşı</span></button>
            </div>
          </footer>
        </div>
      </div>
```
`maccare-sticky-bar` sınıfının mevcut CSS'i (`position: sticky; bottom: ...`) `assert_sticky_bottom` için yeterlidir; test gövdesine göre gerekirse `sticky bottom-4` sınıflarını da ekle (test 189-204 satırlarına bak).

- [ ] **Step 7: `ui/diskmap.js`** — tam içerik (uzun; ayrı dosya). Mimari:
  - `state = { scanId, folder, display, rootIsHome, writable, root, path[], node, topFiles, kinds, selection: Map(key→{segments,name,bytes}), tab, hover, busy, rects[] }`
  - `squarify(items, rect)` (yukarıda spec'teki algoritma, `row`/`rest` döngüsü, son satır boş bırakılmaz)
  - `draw()` — DPR ölçekli canvas; üst seviye düğümler tür rengiyle; dizinlerde 2. seviye iç treemap (inset 4 px, 16 px başlık); etiket w>56&&h>20; hover vurgusu; `state.rects` hit-test listesi
  - `renderBreadcrumb()`, `renderList()` (sekmeye göre: `folders` → `state.node.children`; `top` → `state.topFiles`; `kinds` → `state.kinds` çubukları), `renderSelection()`
  - `drill(segments)` → `get_disk_map_children` (depth 2, limit MAX 60) → `state.node`; "Tümünü göster" satırı limit 0 ile yeniden ister
  - `startScan()` → `UI.runScanFlow(PANE, …)` + `Channel` ilerleme (`dmProgEntries/Bytes/Current`); hata → `UI.showInvokeError`
  - `trashSelected()` → `UI.showConfirmModal({ title: 'Çöp Sepeti\'ne taşı', description: \`${n} öğe (${bytes}) Çöp Sepeti'ne taşınacak.\`, warningText: klasör varsa 'Klasörler tüm içerikleriyle taşınır.', details: ilk 20 yol })` → `trash_disk_map_items` → `state.root = report.root`, `drill(state.path)`, seçim temizle, `UI.showResultMotion(btn, true, ...)`, `report.issues` → `UI.showToast(..., 'error')` + `UI.maybeShowTrashAccessHelp`
  - Finder: `open_in_finder` ile `rootPath + '/' + segments.join('/')`
  - Klavye: pane görünürken `Backspace` → yukarı; `Escape` → seçim temizle
  - Idle disk halkası: `get_system_metrics` → `stroke-dasharray = \`${pct*2.01} 201\``
  - Tüm DOM yazımları `UI.escapeHtml` ile; `innerHTML = \`${` kalıbı yasak (sözleşme testi) — şablonlar `['<div…', …].join('')` veya `escapeHtml` ile parça parça.
  - Yazarken `node --check ui/diskmap.js`.

- [ ] **Step 8:** `ui/tw.config.js` → `content: ["ui/index.html", "ui/app.js", "ui/diskmap.js"]`; Tailwind derle.
- [ ] **Step 9: GREEN** — `rtk cargo test --test ui_contract`, tüm kapılar, `node --check`.
- [ ] **Step 10: Commit** — `feat(ui): disk map screen with treemap, list, drill-down and verified trash`

### Task C2: Uçtan uca doğrulama ve kurulum

- [ ] `rtk cargo test` (tümü), fmt, clippy, `git diff --check`.
- [ ] `node ~/.npm/_npx/81a0b12969b730e4/node_modules/@tauri-apps/cli/tauri.js build` → `target/release/bundle/macos/MacCare.app` → `/Applications/MacCare.app` (eski kopya `rm -rf` ile yalnız bu paket; kullanıcı verisi değil).
- [ ] Web önizlemede (`python3 -m http.server --directory ui`) 1080×800 ve 800×600: Genel Bakış hero, 6 boş durum, Disk Haritası boş/ilerleme/sonuç düzenleri; ekran geçişinde üstten başlama.
- [ ] Gerçek uygulamada: `~/Downloads` veya sahte bir klasörde harita çıkar (tarama kullanıcı tıklamasıyla), içine in, Finder'da göster; taşıma yalnız geçici klasörde oluşturulan test dosyalarıyla denenir (gerçek kullanıcı verisi taşınmaz).
- [ ] `AGENTS.md` "Current handoff" ve `notes/session-logs/2026-10-08-maccare-handoff.md` sonuna 2026-10-17 maddesi.

---

## Self-review (plan)
- Spec kapsamı: L1→A5, L2→A1, L3/L5→A2, L4/L6→A3, L7/L8→A4, L9→A6, L10→A7; Disk Haritası mimari→B1–B3, arayüz→C1, hata/FDA→B3+C1, testler→B1–C1, kapılar→A8/C2. Spec'teki "Canlı izle" anahtarı: mevcut 2,5 sn `initLiveSystemMetrics` zaten Sistem İzleme metrelerini besliyor; anahtar eklenmez (spec L7 bu yönde düzeltilir).
- Tip tutarlılığı: `DiskNode::{find, remove}`, `disk_map::{scan_tree, top_files, kind_breakdown, is_protected, FILES_PER_DIR, PROGRESS_EVERY}`, `cmd::{scan_disk_map_at, get_disk_map_children_at, trash_disk_map_items_at, MAX_CHILDREN}` testlerle birebir.
- Yer tutucu yok; C1 Step 7 `diskmap.js` davranış sözleşmesi madde madde verilmiştir (kod uzunluğu nedeniyle uygulayıcı yazar, sözleşme testi denetler).

## SDD kararları (inceleme bulguları — nonblocking)

Spec uyum incelemesi (2026-10-17) şu üç sapmayı bildirdi; aşağıdaki gerekçelerle **kapsam dışı/nonblocking** sayıldı:

1. **L7 "Canlı izle" anahtarı eklenmedi.** Sistem İzleme ekranının CPU/RAM/Disk metreleri zaten `initLiveSystemMetrics` ile 2,5 sn'de bir güncelleniyor (`updateSysMonitorMeters`); "Canlı" ifadesi bu metreler için doğrudur. Elle "Yenile" yalnız pil ve sistem bilgisi kartları içindir. Spec'teki bulgu web önizlemede (IPC yok) gözlemlendiği için yanlış pozitifti.
2. **L1 "Son tarama özeti" eklenmedi.** Ekran başına istatistik eşlemesi gerektirir (OperationKind/kategori → ekran); boş durum sorunu 3'lü bilgi kartlarıyla çözüldü. YAGNI; istenirse ayrı görev.
3. **L6 Çift Dosyalar KPI kartları değiştirilmedi.** Yatay kart dili zaten Çift Dosyalar'daki bileşendir; Genel Bakış ve İstatistikler ona hizalandı.

Rust incelemesinin "ev altı önek koruması" notu (ör. `~/Library` kökü) uygulandı: `tauri_commands::disk_map::Scope` + `library_scanned_directly_still_protects_keychains` testi; kök kimliği dev/ino ile karşılaştırılıyor.
