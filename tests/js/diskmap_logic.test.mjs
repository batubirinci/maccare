// Disk Haritası saf mantığı (ui/diskmap-logic.js) — Node yerleşik test koşucusu.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const {
  squarify, keyOf, layoutCells, isSelectable, coveringKey,
  normalizeSelection, selectAll, rangeSelect, selectionTotals,
  kindOfName, placeRelation, placeAt, bulkSelectable, selectionWarnings, visiblePlaces, placeMeasured, placeSizeText, placesSummary,
  swapLabel,
} = require('../../ui/diskmap-logic.js');

const area = (c) => c.w * c.h;
const EPS = 1e-6;
const overlap = (a, b) => {
  const w = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
  const h = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
  return w > EPS && h > EPS ? w * h : 0;
};

/* ---------------------------------------------------------------- squarify */
test('squarify: boş girdi boş çıktı verir', () => {
  assert.deepEqual(squarify([], { x: 0, y: 0, w: 100, h: 50 }), []);
});

test('squarify: sıfır alanlı dikdörtgen boş çıktı verir', () => {
  assert.deepEqual(squarify([{ value: 5 }], { x: 0, y: 0, w: 0, h: 50 }), []);
});

test('squarify: tek öğe tüm alanı kaplar', () => {
  const item = { value: 7 };
  const cells = squarify([item], { x: 10, y: 20, w: 100, h: 50 });
  assert.equal(cells.length, 1);
  assert.equal(cells[0].item, item);
  assert.deepEqual([cells[0].x, cells[0].y, cells[0].w, cells[0].h], [10, 20, 100, 50]);
});

test('squarify: sıfır ve negatif değerli öğeler atlanır', () => {
  const cells = squarify([{ value: 4 }, { value: 0 }, { value: -3 }, { value: 4 }], { x: 0, y: 0, w: 80, h: 40 });
  assert.equal(cells.length, 2);
});

test('squarify: alanlar toplamı dikdörtgen alanına eşit, hücreler içeride ve çakışmaz', () => {
  const rect = { x: 5, y: 7, w: 600, h: 400 };
  const items = [6, 6, 4, 3, 2, 2, 1].map((value) => ({ value }));
  const cells = squarify(items, rect);
  assert.equal(cells.length, items.length);
  const total = cells.reduce((s, c) => s + area(c), 0);
  assert.ok(Math.abs(total - rect.w * rect.h) < 1e-3, `toplam alan ${total}`);
  cells.forEach((c) => {
    assert.ok(c.x >= rect.x - EPS && c.y >= rect.y - EPS, 'sol/üst taşma');
    assert.ok(c.x + c.w <= rect.x + rect.w + EPS && c.y + c.h <= rect.y + rect.h + EPS, 'sağ/alt taşma');
  });
  for (let i = 0; i < cells.length; i += 1) {
    for (let j = i + 1; j < cells.length; j += 1) assert.equal(overlap(cells[i], cells[j]), 0, `${i}/${j} çakışıyor`);
  }
});

test('squarify: hücre alanı değerle orantılıdır', () => {
  const rect = { x: 0, y: 0, w: 300, h: 200 };
  const cells = squarify([{ value: 30 }, { value: 10 }], rect);
  const big = cells.find((c) => c.item.value === 30);
  const small = cells.find((c) => c.item.value === 10);
  assert.ok(Math.abs(area(big) / area(small) - 3) < 1e-6);
});

test('squarify: aynı girdi aynı çıktıyı verir (deterministik)', () => {
  const rect = { x: 0, y: 0, w: 500, h: 300 };
  const make = () => [9, 7, 5, 3, 1].map((value) => ({ value }));
  assert.deepEqual(
    squarify(make(), rect).map((c) => [c.item.value, c.x, c.y, c.w, c.h]),
    squarify(make(), rect).map((c) => [c.item.value, c.x, c.y, c.w, c.h]),
  );
});

/* -------------------------------------------------------------- layoutCells */
const file = (name, allocated) => ({ name, kind: 'file', allocated, logical: allocated, protected: false, children: [] });
const dir = (name, children) => ({
  name, kind: 'dir', allocated: children.reduce((s, c) => s + c.allocated, 0), logical: 0, protected: false, children,
});

test('layoutCells: her çocuk için bir hücre ve doğru indeks üretir', () => {
  const children = [dir('A', [file('a1', 5)]), file('b', 3), file('c', 2)];
  const cells = layoutCells(children, { x: 0, y: 0, w: 400, h: 300 });
  assert.deepEqual(cells.map((c) => c.index).sort(), [0, 1, 2]);
});

test('layoutCells: tahsisi sıfır olan çocuk hücre almaz', () => {
  const cells = layoutCells([file('a', 4), file('boş', 0)], { x: 0, y: 0, w: 100, h: 100 });
  assert.deepEqual(cells.map((c) => c.index), [0]);
});

test('layoutCells: iç hücre yalnız yeterince büyük dizinlerde üretilir', () => {
  const big = dir('Büyük', [file('x', 6), file('y', 4)]);
  const bigCells = layoutCells([big], { x: 0, y: 0, w: 400, h: 300 });
  assert.equal(bigCells[0].inner.length, 2);
  const smallCells = layoutCells([big], { x: 0, y: 0, w: 80, h: 300 });
  assert.equal(smallCells[0].inner.length, 0, 'dar hücrede iç hücre yok');
  const flatCells = layoutCells([file('f', 5)], { x: 0, y: 0, w: 400, h: 300 });
  assert.equal(flatCells[0].inner.length, 0, 'dosyada iç hücre yok');
});

test('layoutCells: iç hücre sayısı innerMax ile sınırlanır ve üst hücrenin içinde kalır', () => {
  const grands = Array.from({ length: 40 }, (_, i) => file(`g${i}`, 100 - i));
  const parent = dir('P', grands);
  const [cell] = layoutCells([parent], { x: 0, y: 0, w: 500, h: 400 });
  assert.equal(cell.inner.length, 24);
  cell.inner.forEach((g) => {
    assert.ok(g.index >= 0 && g.index < 24);
    assert.ok(g.x >= cell.x - EPS && g.y >= cell.y - EPS);
    assert.ok(g.x + g.w <= cell.x + cell.w + EPS && g.y + g.h <= cell.y + cell.h + EPS);
  });
  const capped = layoutCells([parent], { x: 0, y: 0, w: 500, h: 400 }, { innerMax: 5 });
  assert.equal(capped[0].inner.length, 5);
});

/* ------------------------------------------------------------------ seçim */
const entry = (path, kind = 'file', allocated = 10, extra = {}) => {
  const segments = path.split('/');
  return { node: { name: segments[segments.length - 1], kind, allocated, protected: false, ...extra }, segments };
};

test('isSelectable: korumalı, folded ve salt-okunur kök seçilemez', () => {
  assert.equal(isSelectable({ kind: 'file', protected: false }, true), true);
  assert.equal(isSelectable({ kind: 'dir', protected: false }, true), true);
  assert.equal(isSelectable({ kind: 'package', protected: false }, true), true);
  assert.equal(isSelectable({ kind: 'file', protected: true }, true), false);
  assert.equal(isSelectable({ kind: 'folded', protected: false }, true), false);
  assert.equal(isSelectable({ kind: 'file', protected: false }, false), false);
});

test('keyOf / coveringKey: yol anahtarı ve ata bulma', () => {
  assert.equal(keyOf(['a', 'b']), 'a/b');
  const selection = new Map([['Movies', {}]]);
  assert.equal(coveringKey(selection, 'Movies/x.mov'), 'Movies');
  assert.equal(coveringKey(selection, 'Movies2/x.mov'), null, 'önek eşleşmesi ata değildir');
  assert.equal(coveringKey(selection, 'Movies'), null, 'kendisi kendini kapsamaz');
});

test('normalizeSelection: kardeşler eklenir, girdi Map değişmez', () => {
  const start = new Map();
  const result = normalizeSelection(start, [entry('a'), entry('b')]);
  assert.equal(result.selection.size, 2);
  assert.equal(result.added, 2);
  assert.equal(start.size, 0);
});

test('normalizeSelection: atası seçiliyse alt öğe engellenir', () => {
  const first = normalizeSelection(new Map(), [entry('a', 'dir')]);
  const second = normalizeSelection(first.selection, [entry('a/b')]);
  assert.equal(second.selection.size, 1);
  assert.equal(second.added, 0);
  assert.deepEqual(second.blocked, [{ key: 'a/b', by: 'a' }]);
});

test('normalizeSelection: ata eklenince seçili torunlar emilir', () => {
  const first = normalizeSelection(new Map(), [entry('a/b', 'file', 5), entry('a/c', 'file', 7), entry('z', 'file', 1)]);
  const second = normalizeSelection(first.selection, [entry('a', 'dir', 12)]);
  assert.deepEqual([...second.selection.keys()].sort(), ['a', 'z']);
  assert.equal(second.absorbed, 2);
  assert.equal(second.added, 1);
});

test('normalizeSelection: zaten seçili öğe tekrar eklenmez', () => {
  const first = normalizeSelection(new Map(), [entry('a')]);
  const again = normalizeSelection(first.selection, [entry('a')]);
  assert.equal(again.added, 0);
  assert.equal(again.selection.size, 1);
});

test('selectAll: korumalı ve folded öğeler hiçbir koşulda seçilmez', () => {
  const entries = [
    entry('x'),
    entry('Library', 'dir', 50, { protected: true }),
    entry('… 143 küçük dosya', 'folded'),
    entry('y', 'dir'),
  ];
  const result = selectAll(entries, true, new Map());
  assert.deepEqual([...result.selection.keys()].sort(), ['x', 'y']);
  assert.equal(result.added, 2);
  assert.equal(result.skippedProtected, 2);
});

test('selectAll: salt-okunur kökte hiçbir öğe seçilmez', () => {
  const result = selectAll([entry('x'), entry('y')], false, new Map());
  assert.equal(result.selection.size, 0);
  assert.equal(result.added, 0);
  assert.equal(result.skippedProtected, 2);
});

test('selectAll: üst klasörü seçiliyken tüm çocuklar engellenir', () => {
  const start = normalizeSelection(new Map(), [entry('a', 'dir')]).selection;
  const result = selectAll([entry('a/x'), entry('a/y')], true, start);
  assert.equal(result.selection.size, 1);
  assert.equal(result.added, 0);
  assert.equal(result.blocked.length, 2);
});

test('rangeSelect: kapsayıcı aralık, ters yönde de, korumalıyı atlayarak', () => {
  const entries = [entry('a'), entry('b'), entry('c', 'file', 10, { protected: true }), entry('d'), entry('e')];
  const forward = rangeSelect(entries, 1, 3, true, new Map());
  assert.deepEqual([...forward.selection.keys()].sort(), ['b', 'd']);
  const backward = rangeSelect(entries, 4, 3, true, new Map());
  assert.deepEqual([...backward.selection.keys()].sort(), ['d', 'e']);
  const clamped = rangeSelect(entries, -5, 99, true, new Map());
  assert.equal(clamped.selection.size, 4);
});

test('selectionTotals: emilen torunlar çift sayılmaz', () => {
  const first = normalizeSelection(new Map(), [entry('a/b', 'file', 5), entry('a/c', 'file', 7)]);
  assert.deepEqual(selectionTotals(first.selection), { count: 2, bytes: 12 });
  const second = normalizeSelection(first.selection, [entry('a', 'dir', 12)]);
  assert.deepEqual(selectionTotals(second.selection), { count: 1, bytes: 12 });
  assert.deepEqual(selectionTotals(new Map()), { count: 0, bytes: 0 });
});

/* ------------------------------------- seçim güvenliği: keskin mutasyon testleri */
const logic = require('../../ui/diskmap-logic.js');
const forbidden = () => [
  entry('kilitli', 'file', 10, { protected: true }),
  entry('kilitli-klasör', 'dir', 10, { protected: true }),
  entry('kilitli-paket', 'package', 10, { protected: true }),
  entry('… 12 küçük dosya', 'folded'),
];

test('normalizeSelection: korunan ve folded aday çağıran süzmese de asla eklenmez', () => {
  const result = normalizeSelection(new Map(), forbidden(), true);
  assert.equal(result.selection.size, 0);
  assert.equal(result.added, 0);
});

test('normalizeSelection: salt-okunur kökte hiçbir aday eklenmez', () => {
  const result = normalizeSelection(new Map(), [entry('a'), entry('b', 'dir')], false);
  assert.equal(result.selection.size, 0);
  assert.equal(result.added, 0);
});

test('normalizeSelection: korunan ata seçili torunları emmez', () => {
  const start = normalizeSelection(new Map(), [entry('Library/x')], true).selection;
  const result = normalizeSelection(start, [entry('Library', 'dir', 50, { protected: true })], true);
  assert.deepEqual([...result.selection.keys()], ['Library/x']);
  assert.equal(result.absorbed, 0);
});

test('selectAll: yalnız yasaklı öğeler varken seçim boş kalır, mevcut seçim korunur', () => {
  const start = new Map([['z', { bytes: 1 }]]);
  const result = selectAll(forbidden(), true, start);
  assert.deepEqual([...result.selection.keys()], ['z']);
  assert.equal(result.added, 0);
  assert.equal(result.skippedProtected, 4);
});

test('selectAll: her yasak koşulu tek başına yeterlidir', () => {
  assert.equal(selectAll([entry('p', 'file', 1, { protected: true })], true, new Map()).selection.size, 0);
  assert.equal(selectAll([entry('f', 'folded')], true, new Map()).selection.size, 0);
  assert.equal(selectAll([entry('r')], false, new Map()).selection.size, 0);
  assert.equal(selectAll([entry('ok')], true, new Map()).selection.size, 1);
});

test('rangeSelect: aralık uçları yasaklı olsa da yalnız arada kalan serbest öğe seçilir', () => {
  const entries = [...forbidden().slice(0, 2), entry('serbest'), ...forbidden().slice(2)];
  const result = rangeSelect(entries, 0, entries.length - 1, true, new Map());
  assert.deepEqual([...result.selection.keys()], ['serbest']);
  assert.equal(rangeSelect(entries, 0, entries.length - 1, false, new Map()).selection.size, 0);
});

/* --------------------------------------------------------- karo erişilebilirliği */
test('tileAria: seçilemeyen karo aria-disabled taşır, aria-selected taşımaz', () => {
  const { tileAria } = logic;
  assert.equal(tileAria({ kind: 'file', protected: true }, true, false), 'aria-disabled="true"');
  assert.equal(tileAria({ kind: 'folded', protected: false }, true, false), 'aria-disabled="true"');
  assert.equal(tileAria({ kind: 'file', protected: false }, false, false), 'aria-disabled="true"');
  assert.equal(tileAria({ kind: 'file', protected: false }, true, false), 'aria-selected="false"');
  assert.equal(tileAria({ kind: 'dir', protected: false }, true, true), 'aria-selected="true"');
});

/* ----------------------------------------------------------------- etiket kısaltma */
test('fitLabel: sığan ad aynen döner, sığmayan … ile kısalır', () => {
  const { fitLabel } = logic;
  assert.equal(fitLabel('abc', 100, 7), 'abc');
  assert.equal(fitLabel('abcdefghij', 70, 7), 'abcdefghij', 'tam sınır sığar');
  assert.equal(fitLabel('abcdefghijk', 70, 7), 'abcdefghi…');
  assert.equal(fitLabel('abcdef', 7, 7), '', 'yalnız üç noktaya yer varsa boş');
  assert.equal(fitLabel('abcdef', 0, 7), '');
  assert.equal(fitLabel('çğışöü-uzun-ad', 49, 7), 'çğışöü…');
  assert.equal(fitLabel('😀😀😀😀', 21, 7), '😀😀…', 'vekil çift bölünmez');
});

test('selectAll: kişisel ev klasörleri toplu seçime girmez ama tek tek seçilebilir (P12-E7)', () => {
  const mk = (name, extra = {}) => ({ node: { name, kind: 'dir', allocated: 10, protected: false, ...extra }, segments: [name] });
  const entries = [mk('Downloads', { personal: true }), mk('Documents', { personal: true }), mk('Projeler'), mk('Library', { protected: true })];
  const all = selectAll(entries, true, new Map());
  assert.deepEqual([...all.selection.keys()], ['Projeler']);
  assert.equal(all.skippedPersonal, 2);
  assert.equal(all.skippedProtected, 3, 'korunan + kişisel: toplam atlanan');
  // Aralık seçimi (Shift) aynı politikayı izler.
  const range = rangeSelect(entries, 0, 2, true, new Map());
  assert.deepEqual([...range.selection.keys()], ['Projeler']);
  // Tek tek (normalizeSelection) kişisel klasörü seçer: kullanıcı bilerek tıklıyor.
  const one = normalizeSelection(new Map(), [entries[0]], true);
  assert.deepEqual([...one.selection.keys()], ['Downloads']);
});

test('selectionOutside: açık klasörün dışındaki seçili öğeleri sayar (P13-E12)', () => {
  const { selectionOutside } = require('../../ui/diskmap-logic.js');
  const entry = (segments, bytes) => [segments.join('/'), { segments, bytes }];
  const selection = new Map([entry(['a', 'x'], 10), entry(['a', 'y', 'z'], 20), entry(['b'], 5), entry(['a'], 7)]);
  // Kökte her şey içeridedir.
  assert.deepEqual(selectionOutside(selection, []), { count: 0, bytes: 0 });
  // "a" açıkken yalnız a'nın altındakiler içeridedir; "b" ve "a"nın kendisi dışarıdadır.
  assert.deepEqual(selectionOutside(selection, ['a']), { count: 2, bytes: 12 });
  assert.deepEqual(selectionOutside(selection, ['a', 'y']), { count: 3, bytes: 22 });
  assert.deepEqual(selectionOutside(new Map(), ['a']), { count: 0, bytes: 0 });
});

test('fitLabel: sığmayan ad uzantısını korur (P11-E8)', () => {
  const { fitLabel } = logic;
  assert.equal(fitLabel('yedek-2024.zip', 84, 7), 'yedek-2….zip');
  assert.equal(fitLabel('rapor-final-v3.pdf', 70, 7), 'rapor….pdf');
  // Uzantısız ve nokta ile başlayan adlar eskisi gibi kısalır.
  assert.equal(fitLabel('.gizli-klasor-adi', 70, 7), '.gizli-kl…');
  // Uzantıya yer kalmıyorsa eski davranış.
  assert.equal(fitLabel('uzun-ad.markdown', 35, 7), 'uzun…');
});

/* ------------------------------------------------ tanınan klasörler (plan 2027-01-01) */
const DOCKER = { key: 'docker', title: 'Docker verileri', loss: 'imajlar ve veritabanları gider.', managed: true, folder: true, incomplete: false, path: ['Library', 'Containers', 'com.docker.docker'], allocated: 15_600_000_000 };
const NPM = { key: 'npm', title: 'npm Önbelleği', loss: '', managed: false, folder: true, incomplete: false, path: ['.npm', '_cacache'], allocated: 900_000_000 };
const PHOTOS = { key: 'photos', title: 'Fotoğraflar arşivi', loss: 'fotoğraflarınız gider.', managed: true, folder: false, incomplete: true, path: ['Pictures', 'Photos Library.photoslibrary'], allocated: 0 };
const at = (...segments) => ({ segments, name: segments[segments.length - 1], bytes: 1, isDir: true });
const listed = (...segments) => ({ node: { name: segments[segments.length - 1], kind: 'dir', protected: false, allocated: 1 }, segments });

test('placeRelation: kendisi, içi, onu içeren ve ilgisiz', () => {
  const place = DOCKER.path;
  assert.equal(placeRelation(['Library', 'Containers', 'com.docker.docker'], place), 'self');
  assert.equal(placeRelation(['Library', 'Containers', 'com.docker.docker', 'Data'], place), 'inside');
  assert.equal(placeRelation(['Library', 'Containers'], place), 'contains');
  assert.equal(placeRelation(['Library', 'Containers', 'com.docker.docker2'], place), null);
  assert.equal(placeRelation(['Downloads'], place), null);
  // Kök bu klasörün kendisi ya da içi: yol boştur, seçilen her şey içindedir.
  assert.equal(placeRelation(['Data'], []), 'inside');
});

test('placeAt: satırda yalnız klasörün kendisi, istenirse içindeki dosya da adlandırılır', () => {
  const inside = DOCKER.path.concat('Data', 'Docker.raw');
  assert.equal(placeAt(DOCKER.path, [NPM, DOCKER]).key, 'docker');
  assert.equal(placeAt(inside, [NPM, DOCKER]), null);
  assert.equal(placeAt(inside, [NPM, DOCKER], true).key, 'docker');
  assert.equal(placeAt(['Library'], [NPM, DOCKER], true), null);
});

test('selectAll / rangeSelect: aracının yönettiği klasör toplu seçime girmez, tek tıkla seçilir', () => {
  const entries = [listed('Library', 'Containers'), listed('Library', 'Containers', 'com.docker.docker'), listed('Downloads2'), listed('.npm', '_cacache')];
  const all = selectAll(entries, true, new Map(), [DOCKER, NPM]);
  assert.deepEqual([...all.selection.keys()], ['Downloads2', '.npm/_cacache'], 'Hızlı Temizlik önbelleği serbesttir');
  assert.equal(all.skippedManaged, 2, 'kendisi ve onu içeren klasör');
  const range = rangeSelect(entries, 0, 3, true, new Map(), [DOCKER, NPM]);
  assert.deepEqual([...range.selection.keys()], ['Downloads2', '.npm/_cacache']);
  assert.deepEqual(bulkSelectable(entries, true, [DOCKER]).map((e) => e.segments[0]), ['Downloads2', '.npm']);
  const one = normalizeSelection(new Map(), [entries[1]], true);
  assert.equal(one.added, 1, 'tek tık engellenmez');
  // Tanınan yer verilmezse eski davranış aynen kalır.
  assert.equal(selectAll(entries, true, new Map()).selection.size, 3);
  assert.equal(selectAll(entries, true, new Map()).skippedManaged, 0);
});

test('selectionWarnings: seçim adıyla ve kaybıyla söylenir, üst klasör de', () => {
  assert.deepEqual(selectionWarnings([at(...DOCKER.path)], [DOCKER, NPM]), [
    'Docker verileri seçili: imajlar ve veritabanları gider.',
    'Nasıl küçültüleceği "Tanınan klasörler" bölümünde yazar.',
  ]);
  const parent = selectionWarnings([at('Library', 'Containers')], [DOCKER]);
  assert.equal(parent[0], '"Containers" klasörünün içinde Docker verileri var: imajlar ve veritabanları gider.');
  // Okunamayan klasör de taşınır: uyarı boyuta bağlı değildir.
  assert.match(selectionWarnings([at('Pictures')], [PHOTOS])[0], /Fotoğraflar arşivi var/);
  assert.deepEqual(selectionWarnings([at('.npm', '_cacache'), at('Downloads')], [DOCKER, NPM]), []);
});

test('selectionWarnings: klasörün bir parçası, tamamı seçilmiş gibi anlatılmaz', () => {
  const [part] = selectionWarnings([at(...DOCKER.path, 'log')], [DOCKER]);
  assert.equal(part, 'Docker verileri klasörünün bir parçası seçili ("log"): kalanı da kullanılamaz hâle gelebilir. Bütünü silinirse imajlar ve veritabanları gider.');
  const [parts] = selectionWarnings([at(...DOCKER.path, 'log'), at(...DOCKER.path, 'Data')], [DOCKER]);
  assert.match(parts, /^Docker verileri klasörünün 2 parçası seçili: kalanı da/);
  // Docker'ın bütün verisi tek bir sanal disk dosyasındadır: o dosya seçiliyse kayıp bütündür.
  const raw = { segments: DOCKER.path.concat('Data', 'Docker.raw'), name: 'Docker.raw', bytes: 1, isDir: false };
  assert.equal(selectionWarnings([at(...DOCKER.path, 'log'), raw], [DOCKER])[0], 'Docker verileri seçili: imajlar ve veritabanları gider.');
});

test('selectionWarnings: kullanıcıyı yalnız ekranda olan bölüme yollar', () => {
  const small = { ...DOCKER, allocated: 5_000_000 };
  assert.deepEqual(selectionWarnings([at(...DOCKER.path)], [small, NPM]), ['Docker verileri seçili: imajlar ve veritabanları gider.']);
});

test('swapLabel: fark takastan küçükse takas "farkın içinde" denmez', () => {
  assert.equal(swapLabel(14e9, 60e9), 'Takas alanı (bu farkın içinde)');
  assert.equal(swapLabel(14e9, 3e9), 'Takas alanı');
  assert.equal(swapLabel(14e9, null), 'Takas alanı');
});

test('selectionWarnings: sanal disk dosyası adıyla söylenir, tanınan klasörde yinelenmez', () => {
  const disk = { segments: ['VM', 'ubuntu.qcow2'], name: 'VM/ubuntu.qcow2', bytes: 1, isDir: false };
  const one = selectionWarnings([disk], [DOCKER]);
  assert.equal(one.length, 1);
  assert.match(one[0], /ubuntu\.qcow2/);
  assert.doesNotMatch(one[0], /VM\//);
  const two = selectionWarnings([disk, { ...disk, segments: ['VM', 'win.vmdk'] }], []);
  assert.match(two[0], /^2 sanal disk/);
  const docker = { segments: DOCKER.path.concat('Docker.raw'), name: 'Docker.raw', bytes: 1, isDir: false };
  assert.equal(selectionWarnings([docker], [DOCKER]).filter((w) => /anal disk/.test(w)).length, 0);
  assert.equal(selectionWarnings([{ ...disk, isDir: true }], []).length, 0, 'klasör adı dosya türü değildir');
});

test('visiblePlaces / placesSummary: büyükten küçüğe, küçükler gizli, okunamayan gizlenmez', () => {
  const size = (bytes) => `${Math.round(bytes / 1e8) / 10} GB`;
  const tiny = { ...NPM, key: 'yarn', title: 'Yarn Önbelleği', allocated: 5_000_000 };
  const partial = { ...DOCKER, key: 'ollama', title: 'Ollama modelleri', incomplete: true, allocated: 2_000_000_000 };
  const shown = visiblePlaces([tiny, PHOTOS, NPM, partial, DOCKER]);
  assert.deepEqual(shown.map((p) => p.key), ['docker', 'ollama', 'npm', 'photos']);
  assert.equal(placeSizeText(DOCKER, size), '15.6 GB');
  assert.equal(placeSizeText(partial, size), 'en az 2 GB');
  assert.equal(placeSizeText(PHOTOS, size), 'okunamadı');
  assert.deepEqual([DOCKER, partial, PHOTOS].map(placeMeasured), [true, true, false]);
  assert.equal(placesSummary(shown, size), 'Tanınan klasörler: Docker verileri 15.6 GB · Ollama modelleri en az 2 GB · 2 klasör daha');
  assert.equal(placesSummary([PHOTOS], size), 'Tanınan klasörler: Fotoğraflar arşivi okunamadı');
  assert.deepEqual(visiblePlaces(undefined), []);
});

test('kindOfName: sanal diskler ayrı türdür, fotoğraf raw dosyası görsel kalır', () => {
  for (const name of ['Docker.raw', 'ubuntu.qcow2', 'disk.img.raw', 'WIN.VMDK']) assert.equal(kindOfName(name), 'disk', name);
  assert.equal(kindOfName('Library/Containers/Docker.raw'), 'disk', 'Büyük Dosyalar sekmesi yolun tamamını verir');
  assert.equal(kindOfName('IMG_0042.raw'), 'image');
  assert.equal(kindOfName('film.mp4'), 'video');
  assert.equal(kindOfName('.raw'), 'other');
  assert.equal(kindOfName('Makefile'), 'other');
});
