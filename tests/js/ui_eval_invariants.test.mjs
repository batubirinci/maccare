// MacCare Eval-Driven Development (EDD) arayüz değişmezleri:
// 1) Bellek (RAM) biçimi 1024 tabanlıdır (16 GiB → "16 GB"), disk boyutları 1000 tabanlı kalır.
// 2) Tüm onay/radyo kutuları `shrink-0` taşır (WCAG 2.5.8; 24x24 px altına ezilmez).
// 3) Tüm filtre çipleri `border` genişlik sınıfı taşır ve `syncChipGroupActive` kenarlık tonunu günceller.
// 4) Disk Haritası yapışkan çubuğu dar pencerede sarar; genel bakış hero deseni kart dışına taşmaz.
// 5) Pil ucu gövdeye bitişiktir, İstatistikler'de boşta dikey ayraç yoktur, 4'lü ızgaralar 3+1 bırakmaz.
// 6) Ayarlar HTML üst sınırı `settings-logic.js` (10000 MB) ile örtüşür ve `aria-invalid` yazarken temizlenir.
// 7) Devre dışı birincil düğme ham `opacity: 0.5` ile kontrastı bozmaz; kullanıcı metninde eski "güvenli silme" yoktur.
// 8) Önizleme/denetim araçları backend `toggleable` alanını kullanır ve Sistem İzleme/Başlangıç komutlarını taklit eder.
import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const format = require('../../ui/format-logic.js');

const indexHtml = readFileSync(new URL('../../ui/index.html', import.meta.url), 'utf8');
const SCREEN_MODULES = [
  'views-browser.js',
  'views-duplicates.js',
  'views-photos.js',
  'views-apps.js',
  'views-startup.js',
  'views-system.js',
  'views-stats.js',
  'views-settings.js',
  'views-dev.js',
  'views-caches.js',
];
const appCoreJs = readFileSync(new URL('../../ui/app.js', import.meta.url), 'utf8');
const appJs = [
  appCoreJs,
  ...SCREEN_MODULES.map((file) => readFileSync(new URL(`../../ui/${file}`, import.meta.url), 'utf8')),
].join('\n');
const auditJs = readFileSync(new URL('../../tools/ui-layout-audit.js', import.meta.url), 'utf8');
const stubJs = readFileSync(new URL('../../tools/ui-preview-stub.js', import.meta.url), 'utf8');

test('R4.1: bellek (RAM) 1024 tabanlı biçimlenir ve #sysInfoRam bunu kullanır', () => {
  assert.equal(typeof format.formatMemoryBytes, 'function', 'formatMemoryBytes dışa açılmalı');
  assert.equal(format.formatMemoryBytes(16 * 1024 ** 3), '16 GB');
  assert.equal(format.formatMemoryBytes(18 * 1024 ** 3), '18 GB');
  assert.equal(format.formatMemoryBytes(8 * 1024 ** 3), '8 GB');
  assert.equal(format.formatMemoryBytes(512 * 1024 ** 2), '512 MB');
  assert.equal(format.formatMemoryBytes(0), '0 B');
  const sysRamLine = appJs.split('\n').find((line) => line.includes('if (sysRam)'));
  assert.ok(sysRamLine && sysRamLine.includes('formatMemoryBytes('), `sysInfoRam 1024 tabanlı olmalı: ${sysRamLine}`);
});

test('R2.1: hiçbir checkbox veya radio `shrink-0` eksikliğiyle ezilmez', () => {
  const offenders = [];
  for (const [name, src] of [['ui/index.html', indexHtml], ['ui/app.js', appJs]]) {
    src.split('\n').forEach((line, idx) => {
      if (/<input[^>]+type="(checkbox|radio)"/.test(line) && !line.includes('shrink-0')) {
        offenders.push(`${name}:${idx + 1}: ${line.trim().slice(0, 90)}`);
      }
    });
  }
  assert.deepEqual(offenders, [], `shrink-0 eksik girdiler:\n${offenders.join('\n')}`);
});

test('R1.4: Ayarlar onay kutusu satırlarında metin ile kutu arasında boşluk (gap) vardır', () => {
  for (const id of ['prefReduceMotion', 'prefIgnoreHidden', 'prefKeepStats']) {
    const pos = indexHtml.indexOf(`id="${id}"`);
    assert.ok(pos > 0, `${id} bulunmalı`);
    const labelStart = indexHtml.lastIndexOf('<label', pos);
    const labelOpen = indexHtml.slice(labelStart, indexHtml.indexOf('>', labelStart) + 1);
    assert.match(labelOpen, /\bgap-/, `${id} etiketi gap-* taşımalı: ${labelOpen}`);
  }
});

test('R3.3: border-ink/30 taşıyan her düğmede `border` genişlik sınıfı vardır ve syncChipGroupActive kenarlığı günceller', () => {
  const offenders = [];
  indexHtml.split('\n').forEach((line, idx) => {
    if (line.includes('<button') && line.includes('border-ink/30')) {
      const hasWidth = /\bborder\b|\bborder-2\b/.test(line);
      if (!hasWidth) offenders.push(`ui/index.html:${idx + 1}: ${line.trim().slice(0, 90)}`);
    }
  });
  assert.deepEqual(offenders, [], `border sınıfı eksik düğmeler:\n${offenders.join('\n')}`);
  const fnStart = appJs.indexOf('function syncChipGroupActive(');
  const fnBody = appJs.slice(fnStart, appJs.indexOf('\n  }', fnStart) + 4);
  assert.ok(fnBody.includes("border-ink"), 'syncChipGroupActive etkin kenarlığı açmalı');
  assert.ok(fnBody.includes("border-ink/30"), 'syncChipGroupActive pasif kenarlığı açmalı');
});

test('R1.1 & R1.2: Disk Haritası yapışkan çubuğu dar pencerede sarar; Genel Bakış hero deseni taşmaz', () => {
  const dmSummaryPos = indexHtml.indexOf('id="dmSelectionSummary"');
  const dmSummaryTag = indexHtml.slice(indexHtml.lastIndexOf('<span', dmSummaryPos), indexHtml.indexOf('>', dmSummaryPos) + 1);
  assert.ok(!dmSummaryTag.includes('whitespace-nowrap'), `#dmSelectionSummary sarmalı: ${dmSummaryTag}`);

  const dmBarStart = indexHtml.indexOf('id="dmStickyBar"');
  const dmBar = indexHtml.slice(dmBarStart, indexHtml.indexOf('</footer>', dmBarStart));
  assert.ok(!dmBar.includes('flex items-center gap-3 flex-wrap shrink-0'), '#dmStickyBar sağ grubu shrink-0 yerine min-w-0 max-w-full olmalı');
  assert.ok(dmBar.includes('min-w-0 max-w-full'), '#dmStickyBar sağ grubu daralabilmeli');

  assert.ok(!indexHtml.includes('-right-8 -bottom-8'), 'Genel Bakış hero nokta ızgarası kart dışına taşmamalı');
});

test('R3.4 & R1.4: pil ucu gövdeye bitişik, İstatistikler filtresinde boşta dikey çizgi yok, Çöp kısayolu tek satır', () => {
  const gaugeStart = indexHtml.indexOf('id="batteryGauge"');
  const gauge = indexHtml.slice(gaugeStart, indexHtml.indexOf('</div>\n            <div class="grid', gaugeStart));
  assert.ok(!gauge.includes('flex items-center gap-1.5'), 'pil ucu gövdeden ayrılmamalı');

  const statsStart = indexHtml.indexOf('id="statsRange30"');
  const statsChunk = indexHtml.slice(statsStart, indexHtml.indexOf('id="statsCategoryFilter"', statsStart));
  assert.ok(!statsChunk.includes('w-px h-5'), 'İstatistikler filtre satırında boşta asılı dikey ayraç olmamalı');

  const gbStart = indexHtml.indexOf('id="view-genel-bakis"');
  const gbTrashPos = indexHtml.indexOf('data-goto-trash', gbStart);
  const gbTrashTag = indexHtml.slice(indexHtml.lastIndexOf('<button', gbTrashPos), indexHtml.indexOf('>', gbTrashPos) + 1);
  assert.ok(gbTrashTag.includes('whitespace-nowrap'), `Genel Bakış Çöp kısayolu tek satır kalmalı: ${gbTrashTag}`);
});

test('R3.2: devre dışı birincil düğme ham opacity: 0.5 kullanmaz (yüksek kontrastlı token yüzeyi)', () => {
  const ruleStart = indexHtml.indexOf('.maccare-disableable:disabled');
  assert.ok(ruleStart > 0);
  const rule = indexHtml.slice(ruleStart, indexHtml.indexOf('}', ruleStart) + 1);
  assert.ok(!rule.includes('opacity: 0.5'), `devre dışı düğme opacity: 0.5 ile kontrastı düşürmemeli: ${rule}`);
  assert.ok(rule.includes('opacity: 1') && rule.includes('--c-surface-high') && rule.includes('--c-on-surface-variant'), `token tabanlı okunur devre dışı görünüm: ${rule}`);
  const diskmapJs = readFileSync(new URL('../../ui/diskmap.js', import.meta.url), 'utf8');
  assert.ok(!diskmapJs.includes("classList.toggle('border', active)"), 'Disk Haritası pasif sekmeleri border sınıfını kaybetmemeli');
});

test('R4.2 & R2.2: Ayarlar Büyük dosya eşiği HTML max="10000" ile settings-logic.js örtüşür ve aria-invalid yazarken temizlenir', () => {
  const pos = indexHtml.indexOf('id="prefClutterMinimumMb"');
  const tag = indexHtml.slice(indexHtml.lastIndexOf('<input', pos), indexHtml.indexOf('>', pos) + 1);
  assert.ok(tag.includes('max="10000"'), `prefClutterMinimumMb max="10000" olmalı: ${tag}`);
  const settingsView = readFileSync(new URL('../../ui/views-settings.js', import.meta.url), 'utf8');
  assert.ok(settingsView.includes("control.removeAttribute('aria-invalid')"), 'sayı kutusu düzenlenirken aria-invalid temizlenmeli');
});

test('R5.2: görünür HTML metninde eski "güvenli silme" ifadesi kalmamalı', () => {
  const visibleHtml = indexHtml.replace(/<!--[\s\S]*?-->/g, '');
  assert.ok(!/güvenli silme/i.test(visibleHtml), 'görünür HTML metninde "üzerine yazarak silme" kullanılmalı');
});

test('R6.2: denetim ve önizleme araçları backend DTO paritesini korur', () => {
  assert.ok(auditJs.includes('toggleable:') && !auditJs.includes('canToggle:'), 'ui-layout-audit.js toggleable kullanmalı');
  assert.ok(stubJs.includes('scan_startup') && stubJs.includes('set_startup_item_enabled'), 'ui-preview-stub.js Başlangıç komutlarını taklit etmeli');
  assert.ok(stubJs.includes('memoryBytes') && stubJs.includes('levelPercent'), 'ui-preview-stub.js Sistem İzleme verilerini taklit etmeli');
});

// --- Faz 2 EDD Rubriği (E1.1 – E6.1) ---

test('E1.1 & E1.2: Disk Haritası yapışkan çubuğu örtüşmez ve sağ liste 1080px/800px genişlikte kesilmez', () => {
  const dmStart = indexHtml.indexOf('id="view-disk-haritasi"');
  const dmEnd = indexHtml.indexOf('id="view-tarayici-temizligi"', dmStart);
  const dmPane = indexHtml.slice(dmStart, dmEnd);
  assert.ok(!dmPane.includes('grid-template-columns: minmax(0, 3fr) minmax(0, 2fr)'), 'sağ liste 3fr/2fr oranıyla daraltılmamalı');
  assert.ok(!dmPane.includes('style="height: 440px;"'), 'harita sabit 440px yerine duyarlı clamp yüksekliği kullanmalı');
  assert.ok(!dmPane.includes('style="max-height: 440px;"'), 'sağ liste sabit 440px inline max-height ile kesilmemeli');
  assert.ok(dmPane.includes('dm-list-panel'), 'sağ liste .dm-list-panel sınıfıyla duyarlı yönetilmeli');
  assert.ok(indexHtml.includes('.dm-list-panel') && indexHtml.includes('max-height: none'), 'yığınlı düzende sağ liste kesilmemeli');

  const dmBarStart = dmPane.indexOf('id="dmStickyBar"');
  const dmBar = dmPane.slice(dmBarStart, dmPane.indexOf('</footer>', dmBarStart));
  assert.ok(dmBar.includes('maccare-sticky-note') && dmBar.includes('flex-1 min-w-0'), '#dmStickyBar notu satırı paylaşarak yüksekliği küçültmeli');
});

test('E2.1: Çift Dosyalar ekranında mükerrer "Seçimi temizle" düğmesi yoktur', () => {
  const dupStart = indexHtml.indexOf('id="view-cift-dosyalar"');
  const dupEnd = indexHtml.indexOf('id="view-fotograflar"', dupStart);
  const dupPane = indexHtml.slice(dupStart, dupEnd);
  assert.ok(!dupPane.includes('id="dupSelectNoneBtn"'), 'mükerrer #dupSelectNoneBtn kaldırılmalı');
  assert.ok(!appJs.includes('dupSelectNoneBtn'), 'app.js içinde ölü dupSelectNoneBtn kalmamalı');
  assert.ok(dupPane.includes('id="dupSelectAllBtn"'), 'tek toplu seçim/temizle anahtarı #dupSelectAllBtn korunmalı');
  const recPos = dupPane.indexOf('id="dupSelectRecommendedBtn"');
  const allPos = dupPane.indexOf('id="dupSelectAllBtn"');
  const hintPos = dupPane.indexOf('id="dupSelectAllHint"');
  assert.ok(recPos < allPos && allPos < hintPos, 'ipucu metni düğme satırının altında durmalı');
});

test('E3.1: Fotoğraflar bulgu özeti kartlarında "Karanlık" kartı 4\'lü quad ızgarada yer alır ve app.js doldurur', () => {
  const photosStart = indexHtml.indexOf('id="view-fotograflar"');
  const photosEnd = indexHtml.indexOf('id="view-uygulamalar"', photosStart);
  const photosPane = indexHtml.slice(photosStart, photosEnd);
  const summaryStart = photosPane.indexOf('aria-label="Bulgu özeti"');
  assert.ok(summaryStart > 0, 'Bulgu özeti bölümü olmalı');
  const hostStart = photosPane.lastIndexOf('maccare-quad-host', summaryStart);
  assert.ok(hostStart > 0 && summaryStart - hostStart < 120, '4 kartlık Bulgu özeti .maccare-quad-host ile 3+1 yetim bırakmamalı');
  const summaryBlock = photosPane.slice(summaryStart, photosPane.indexOf('</section>', summaryStart));
  assert.ok(summaryBlock.includes('maccare-cards-quad'), 'Bulgu özeti maccare-cards-quad sınıfı taşımalı');
  assert.ok(summaryBlock.includes('id="photosDarkCount"'), 'Karanlık özet kartı #photosDarkCount içermeli');
  assert.ok(summaryBlock.includes('Karanlık'), 'Karanlık kart başlığı görünür olmalı');
  assert.ok(appJs.includes("setText('photosDarkCount'"), 'runPhotosScan #photosDarkCount alanını doldurmalı');
});

test('E4.1: Başlangıç arama kutusu salt okunur eşleşmeleri görünür kılar, Türkçe duyarsızdır ve temizleme sunar', () => {
  const startupStart = indexHtml.indexOf('id="view-baslangic"');
  const startupEnd = indexHtml.indexOf('id="view-sistem-izleme"', startupStart);
  const startupPane = indexHtml.slice(startupStart, startupEnd);
  assert.ok(startupPane.includes('id="startupSearchClearBtn"'), 'arama kutusunda temizleme düğmesi olmalı');
  assert.ok(appJs.includes('matchesStartupItem'), 'renderStartupList saf matchesStartupItem işlevini kullanmalı');
  assert.ok(appJs.includes('startupReadonlyDetails') && appJs.includes('details.open ='), 'arama salt okunur eşleşmede details bölümünü açıp kapatabilmeli');
  assert.ok(appJs.includes("event.key === 'Escape'"), 'Escape tuşu Başlangıç aramasını temizlemeli');
});

test('E5.1 & E5.2: İstatistikler kategori filtresi kapsamını açıklar ve çip/sekme hedefleri en az 32 px olur', () => {
  const statsStart = indexHtml.indexOf('id="view-istatistikler"');
  const statsEnd = indexHtml.indexOf('id="view-ayarlar"', statsStart);
  const statsPane = indexHtml.slice(statsStart, statsEnd);
  assert.ok(statsPane.includes('id="statsCategoryScopeNote"'), 'kategori filtresi kapsam notu #statsCategoryScopeNote olmalı');
  const noteStart = statsPane.indexOf('id="statsCategoryScopeNote"');
  const noteText = statsPane.slice(noteStart, statsPane.indexOf('</p>', noteStart));
  assert.ok(noteText.includes('Son Temizlik Günlüğü'), 'kapsam notu kategori filtresinin Son Temizlik Günlüğü tablosunu süzdüğünü söylemeli');
  assert.ok(appJs.includes('statsFilterSummaryText('), 'updateStatisticsUI statsFilterSummaryText kullanmalı');

  assert.ok(indexHtml.includes('.maccare-chip-target') || indexHtml.includes('#statsCategoryFilter button'), 'çip/sekme hedef boyutu kuralı tanımlı olmalı');
  const chipRuleAt = indexHtml.indexOf('#statsCategoryFilter button');
  assert.ok(chipRuleAt > 0, '#statsCategoryFilter button hedef boyutu kuralı olmalı');
  const chipRule = indexHtml.slice(chipRuleAt, indexHtml.indexOf('}', chipRuleAt) + 1);
  assert.ok(chipRule.includes('min-height: 2rem'), `çip ve sekmeler en az 2rem (32 px) yüksekliğe ulaşmalı: ${chipRule}`);
  for (const sel of ['#dmTabs [role="tab"]', '#dupTypeFilterChips button', '#photosFilterChips button', '#browserFilterChips button']) {
    assert.ok(chipRule.includes(sel), `hedef boyutu kuralı ${sel} kapsamalı`);
  }
});

test('E6.1: .github/workflows/ci.yml PR ve main üzerinde macOS cargo test / clippy / fmt / node --test koşar', () => {
  const ciUrl = new URL('../../.github/workflows/ci.yml', import.meta.url);
  assert.ok(existsSync(ciUrl), '.github/workflows/ci.yml dosyası mevcut olmalı');
  const ci = readFileSync(ciUrl, 'utf8');
  assert.ok(ci.includes('pull_request:'), 'PR tetikleyicisi olmalı');
  assert.ok(/runs-on:\s*macos-/.test(ci), 'macOS koşucusu seçilmeli');
  assert.ok(ci.includes('cargo fmt --check'), 'cargo fmt --check adımı olmalı');
  assert.ok(ci.includes('cargo clippy --all-targets -- -D warnings'), 'cargo clippy adımı olmalı');
  assert.ok(ci.includes('node --test'), 'node --test adımı olmalı');
  assert.ok(ci.includes('cargo test'), 'cargo test adımı olmalı');
});

// --- Faz 3A EDD Rubriği (F3A.1 – F3A.3) ---

test('F3A.1: kalıcı Playwright UI-EDD paketi mevcuttur ve .github/workflows/ci.yml ubuntu-latest üzerinde koşar', () => {
  const eddUrl = new URL('../e2e/ui_edd.py', import.meta.url);
  assert.ok(existsSync(eddUrl), 'tests/e2e/ui_edd.py kalıcı Playwright eval dosyası olmalı');
  const edd = readFileSync(eddUrl, 'utf8');
  assert.ok(edd.includes('(800, 600)') && edd.includes('(1080, 800)') && edd.includes('(1440, 900)'), 'üç viewport kapısı tanımlı olmalı');
  assert.ok(edd.includes('125') && edd.includes('150'), '%125 ve %150 UI ölçeği stres evali tanımlı olmalı');
  const ci = readFileSync(new URL('../../.github/workflows/ci.yml', import.meta.url), 'utf8');
  assert.ok(/runs-on:\s*ubuntu-latest/.test(ci), 'ubuntu-latest UI-EDD işi olmalı');
  assert.ok(ci.includes('tests/e2e/ui_edd.py'), 'CI işi tests/e2e/ui_edd.py çalıştırmalı');
});

test('F3A.2: UI ölçeği %125/%150 seçeneklerini sunar ve ölçek altında yapışkan çubuk ezilmez', () => {
  const selAt = indexHtml.indexOf('id="prefUiScale"');
  const sel = indexHtml.slice(selAt, indexHtml.indexOf('</select>', selAt));
  for (const pct of ['100', '115', '125', '130', '150']) {
    assert.ok(sel.includes(`value="${pct}"`), `#prefUiScale %${pct} seçeneğini içermeli`);
  }
  assert.ok(indexHtml.includes('.maccare-sticky-bar .maccare-sticky-note { flex-basis: 18rem; }'), 'yapışkan not 18rem tabanıyla dikey ezilmeyi önlemeli');
  assert.ok(indexHtml.includes('html.maccare-compact-height footer.maccare-sticky-bar'), 'ölçek altında etkin kısa pencere kuralı olmalı');
  assert.ok(appJs.includes("classList.toggle('maccare-compact-height'"), 'applyUiScale etkin kısa pencere sınıfını güncellemeli');
});

test('F3A.3: koyu tema belirteç tamamlaması (P15-E9) maccare-dark bloğunu ≤6 kural / 0 !important sınırına çeker', () => {
  const start = indexHtml.indexOf('<style id="maccare-dark">');
  const block = indexHtml.slice(start, indexHtml.indexOf('</style>', start));
  const darkCount = (block.match(/html\.dark/g) || []).length;
  const importantCount = (block.match(/!important/g) || []).length;
  assert.ok(darkCount <= 6, `html.dark seçici sayısı ≤6 olmalı, gelen: ${darkCount}`);
  assert.equal(importantCount, 0, `maccare-dark içinde !important kalmamalı, gelen: ${importantCount}`);
});

// --- Faz 3B-3 EDD Rubriği (legacy-egui + ui/app.js modülerleştirme) ---

test('F3B.3a: eski egui katmanı Cargo.toml içinde varsayılan kapalı legacy-egui feature arkasındadır', () => {
  const cargo = readFileSync(new URL('../../Cargo.toml', import.meta.url), 'utf8');
  assert.ok(cargo.includes('default = []'), 'default feature boş olmalı');
  assert.ok(cargo.includes('legacy-egui = ["dep:eframe", "dep:usvg", "dep:lyon_tessellation", "dep:egui_kittest"]'), 'legacy-egui tüm egui bağımlılıklarını kapsamalı');
  assert.ok(cargo.includes('required-features = ["legacy-egui"]'), 'egui test hedefleri required-features ile korunmalı');
  assert.ok(existsSync(new URL('../../docs/adr-legacy-egui.md', import.meta.url)), 'legacy-egui değerlendirme ADR belgesi olmalı');
});

test('F3B.3b: ui/app.js ekran bazlı modüllere ayrılmıştır ve tüm modüller index.html ile tw.config.js içinde kayıtlıdır', () => {
  const coreLines = appCoreJs.split('\n').length;
  assert.ok(coreLines < 3000, `ui/app.js çekirdek boyutu 3000 satırın altında olmalı, gelen: ${coreLines}`);
  const twConfig = readFileSync(new URL('../../ui/tw.config.js', import.meta.url), 'utf8');
  assert.ok(twConfig.includes('"ui/*.js"'), 'tw.config.js tüm ui/*.js modüllerini taramalı');
  for (const mod of SCREEN_MODULES) {
    assert.ok(indexHtml.includes(`<script src="${mod}"></script>`), `index.html ${mod} yüklemeli`);
    const body = readFileSync(new URL(`../../ui/${mod}`, import.meta.url), 'utf8');
    assert.ok(body.includes('window.MacCareUI'), `${mod} window.MacCareUI köprüsünü kullanmalı`);
  }
});

// --- Faz 3B-4 EDD Rubriği (Yayınlama iş akışı + yerel macOS doğrulama rehberi) ---

test('F3B.4a: .github/workflows/release.yml v* etiketiyle macOS .app ve .dmg üretip SHA-256 ile taslak yayın hazırlar', () => {
  const releasePath = new URL('../../.github/workflows/release.yml', import.meta.url);
  assert.ok(existsSync(releasePath), '.github/workflows/release.yml dosyası mevcut olmalı');
  const yml = readFileSync(releasePath, 'utf8');
  assert.ok(!yml.includes('\t'), 'release.yml içinde sekme (tab) karakteri olmamalı');
  assert.match(yml, /tags:\s*\[\s*["']v\*["']\s*\]|-\s*["']?v\*["']?/, 'release.yml v* etiketiyle tetiklenmeli');
  assert.ok(yml.includes('workflow_dispatch'), 'release.yml elle tetiklemeyi (workflow_dispatch) desteklemeli');
  assert.ok(yml.includes('macos-15'), 'release.yml macos-15 üzerinde koşmalı');
  assert.ok(yml.includes('cargo test'), 'yayın öncesi cargo test kapısı çalışmalı');
  assert.ok(yml.includes('cargo clippy'), 'yayın öncesi cargo clippy kapısı çalışmalı');
  assert.ok(yml.includes('tauri build') || yml.includes('tauri-cli'), 'Tauri .app paketi üretilmeli');
  assert.ok(yml.includes('maccare-helper'), 'yetkili yardımcı ikilisi paket doğrulamasına dahil olmalı');
  assert.ok(yml.includes('hdiutil create') && yml.includes('.dmg'), '.dmg disk kalıbı üretilmeli');
  assert.ok(yml.includes('shasum -a 256'), 'SHA-256 doğrulama özetleri üretilmeli');
  assert.ok(yml.includes('draft: true') || yml.includes('--draft'), 'GitHub Release taslak (draft) olarak oluşturulmalı');
});

test('F3B.4b: docs/macos-release-checklist.md gerçek macOS penceresinde doğrulanacak tüm kritik akışları içerir', () => {
  const docPath = new URL('../../docs/macos-release-checklist.md', import.meta.url);
  assert.ok(existsSync(docPath), 'docs/macos-release-checklist.md mevcut olmalı');
  const md = readFileSync(docPath, 'utf8');
  const requiredTopics = [
    ['CSP', 'convertFileSrc'],
    ['Touch ID', 'com.maccare.helper.erase'],
    ['SMAppService', '/Applications/MacCare.app'],
    ['Tam Disk Erişimi', '#permissionModal'],
    ['kırmızı onay', 'FileVault'],
    ['HEIC', 'ImageIO'],
    ['.Trashes', '/Volumes/'],
    ['VoiceOver', 'Koyu'],
  ];
  for (const [a, b] of requiredTopics) {
    assert.ok(md.includes(a) && md.includes(b), `kontrol listesi "${a}" ve "${b}" adımlarını içermeli`);
  }
});

// --- Faz 4A EDD Rubriği (Geliştirici & Paket Önbelleği Merkezi + Atıl Proje Tarayıcısı) ---

test('F4A.1: views-dev.js ekran modülü kayıtlıdır, güven rozetlerini ve atıl proje tarayıcısını sunar', () => {
  const devViewUrl = new URL('../../ui/views-dev.js', import.meta.url);
  assert.ok(existsSync(devViewUrl), 'ui/views-dev.js modülü oluşturulmalı');
  assert.ok(indexHtml.includes('<script src="views-dev.js"></script>'), 'index.html views-dev.js yüklemeli');
  const devViewJs = readFileSync(devViewUrl, 'utf8');
  assert.ok(devViewJs.includes('window.MacCareUI'), 'views-dev.js window.MacCareUI köprüsünü kullanmalı');
  assert.ok(devViewJs.includes('scan_dev_projects') && devViewJs.includes('clean_dev_projects'), 'views-dev.js atıl proje komutlarını çağırmalı');
  assert.ok(devViewJs.includes('disposal: true') && devViewJs.includes('mode'), 'atıl proje temizliği onay penceresinden seçilen mode değerini göndermeli');
  assert.ok(indexHtml.includes('id="qcDevRootsList"'), 'Hızlı Temizlik geliştirici kaynak kırılımı #qcDevRootsList içermeli');
  assert.ok(indexHtml.includes('id="devProjectsCard"') && indexHtml.includes('id="devProjectsScanBtn"'), 'Atıl proje tarayıcı kartı ve düğmesi tanımlı olmalı');
  assert.ok(indexHtml.includes('id="devProjectsCleanBtn"') && indexHtml.includes('id="devProjectsSelectAllBtn"'), 'Atıl proje seçim ve temizleme düğmeleri tanımlı olmalı');
  assert.ok(stubJs.includes('scan_dev_projects') && stubJs.includes('clean_dev_projects'), 'ui-preview-stub.js atıl proje komutlarını taklit etmeli');
});

// --- Faz 4B EDD Rubriği (Modern Tarayıcılar + Kalıcı Hariç Tutma Listesi) ---

test('F4B.1: Tarayıcı Temizliği Arc, Brave, Edge ve Vivaldi filtre çipleri ile kartlarını sunar', () => {
  const paneStart = indexHtml.indexOf('id="view-tarayici-temizligi"');
  const paneEnd = indexHtml.indexOf('id="view-cift-dosyalar"', paneStart);
  const pane = indexHtml.slice(paneStart, paneEnd);
  for (const browser of ['Arc', 'Brave', 'Edge', 'Vivaldi']) {
    assert.ok(pane.includes(`data-browser="${browser}"`), `${browser} filtresi ve satırları tanımlı olmalı`);
    assert.ok(pane.includes(`id="browser${browser}Card"`), `browser${browser}Card kartı tanımlı olmalı`);
  }
  const browserJs = readFileSync(new URL('../../ui/views-browser.js', import.meta.url), 'utf8');
  for (const browser of ['Arc', 'Brave', 'Edge', 'Vivaldi']) {
    assert.ok(browserJs.includes(browser), `views-browser.js ${browser} desteğini işlemeli`);
  }
});

test('F4B.2: Ayarlar kalıcı hariç tutma listesini yönetir ve geliştirme/disk haritası satırları Hariç tut sunar', () => {
  const settingsStart = indexHtml.indexOf('id="view-ayarlar"');
  const settingsPane = indexHtml.slice(settingsStart);
  for (const id of ['prefExcludedPathsCard', 'prefExcludedPathInput', 'prefExcludedPathAddBtn', 'prefExcludedPathsList']) {
    assert.ok(settingsPane.includes(`id="${id}"`), `Ayarlar ekranında #${id} tanımlı olmalı`);
  }
  const devJs = readFileSync(new URL('../../ui/views-dev.js', import.meta.url), 'utf8');
  const diskmapJs = readFileSync(new URL('../../ui/diskmap.js', import.meta.url), 'utf8');
  assert.ok(devJs.includes('add_excluded_path'), 'views-dev.js Hariç tut eylemini desteklemeli');
  assert.ok(diskmapJs.includes('add_excluded_path'), 'diskmap.js Hariç tut eylemini desteklemeli');
  assert.ok(stubJs.includes('add_excluded_path'), 'ui-preview-stub.js add_excluded_path komutunu taklit etmeli');
});
