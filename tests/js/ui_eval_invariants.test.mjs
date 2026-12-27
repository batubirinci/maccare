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
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const format = require('../../ui/format-logic.js');

const indexHtml = readFileSync(new URL('../../ui/index.html', import.meta.url), 'utf8');
const appJs = readFileSync(new URL('../../ui/app.js', import.meta.url), 'utf8');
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

test('R3.3: border-[#2C3442]/30 taşıyan her düğmede `border` genişlik sınıfı vardır ve syncChipGroupActive kenarlığı günceller', () => {
  const offenders = [];
  indexHtml.split('\n').forEach((line, idx) => {
    if (line.includes('<button') && line.includes('border-[#2C3442]/30')) {
      const hasWidth = /\bborder\b|\bborder-2\b/.test(line);
      if (!hasWidth) offenders.push(`ui/index.html:${idx + 1}: ${line.trim().slice(0, 90)}`);
    }
  });
  assert.deepEqual(offenders, [], `border sınıfı eksik düğmeler:\n${offenders.join('\n')}`);
  const fnStart = appJs.indexOf('function syncChipGroupActive(');
  const fnBody = appJs.slice(fnStart, appJs.indexOf('\n  }', fnStart) + 4);
  assert.ok(fnBody.includes("border-[#2C3442]"), 'syncChipGroupActive etkin kenarlığı açmalı');
  assert.ok(fnBody.includes("border-[#2C3442]/30"), 'syncChipGroupActive pasif kenarlığı açmalı');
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
  const initStart = appJs.indexOf('async function initSettingsControls(');
  const initBody = appJs.slice(initStart, appJs.indexOf('window.MacCare =', initStart));
  assert.ok(initBody.includes("control.removeAttribute('aria-invalid')"), 'sayı kutusu düzenlenirken aria-invalid temizlenmeli');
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
