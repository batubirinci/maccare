// "Uygulama önbellekleri" kategorisi klasör klasör seçilir: gerçek arayüz, Genel Bakış ve Hızlı Temizlik'te
// baştan sona yürütülür; arka uca GERÇEKTEN giden klasörler denetlenir.
import test from 'node:test';
import assert from 'node:assert/strict';
import { openPage } from './support/page.mjs';

const MB = 1_000_000;
const row = (key, owner, totalBytes, extra = {}) => ({
  key, path: key === '.' ? '~/Library/Caches' : `~/Library/Caches/${key}`, owner, whole: !owner && key !== '.',
  fileCount: 3, totalBytes, unchangedDays: owner || key === '.' ? null : 45, ...extra,
});
const SLACK = row('com.tinyspeck.slackmacgap', 'Slack', 300 * MB);
const PODS = row('CocoaPods', 'CocoaPods', 200 * MB, { whole: true, unchangedDays: 20 });
const MINE = row('yedeklerim', null, 900 * MB);
const LOOSE = row('.', null, 10 * MB);
const itemsIn = (rows) => rows.reduce((sum, { whole, fileCount }) => sum + (whole ? 1 : fileCount), 0);

function scanOf(rows, extra = []) {
  const totalBytes = rows.reduce((sum, { totalBytes: bytes }) => sum + bytes, 0);
  const categories = [{ category: 'Caches', itemCount: itemsIn(rows), totalBytes }, ...extra];
  return {
    stateId: 7, issues: [], items: [], devRoots: [], minimumAgeDays: 7, cacheFolders: rows, categories,
    totalItems: categories.reduce((sum, { itemCount }) => sum + itemCount, 0),
    totalBytes: categories.reduce((sum, { totalBytes: bytes }) => sum + bytes, 0),
  };
}
const LOGS = { category: 'Logs', itemCount: 2, totalBytes: 5 * MB };

/** Aynı davranış iki ekranda da geçerlidir. */
const SCREENS = {
  'Genel Bakış': {
    view: 'genel-bakis', scan: '#quickScanBtn', clean: '#cleanBtn', all: '#overviewSelectAllBtn',
    open: '#overviewResultList [data-overview-row="Caches"] > details > summary',
    category: '#ovCat-Caches', list: '#overviewResultList [data-cache-folders]', note: '#ovCacheNote',
    gone: (page) => !page.document.querySelector('#overviewResultList [data-overview-row="Caches"]'),
  },
  'Hızlı Temizlik': {
    view: 'hizli-temizlik', scan: '#qcScanBtn', clean: '#qcCleanBtn', all: '#qcSelectAllBtn',
    category: '#qcCheckCaches', list: '#qcCacheFolders', note: '#qcCacheNote',
    gone: (page) => !page.visible('#qcCardCaches') && !page.visible('#qcCacheFolders'),
  },
};

const report = (movedCount) => () => ({ movedCount, failedCount: 0, freedBytes: MB, issues: [], notes: [] });

async function scanned(screen, rows, { extra = [], commands = {} } = {}) {
  const page = openPage({
    commands: { start_quick_scan: () => scanOf(rows, extra), perform_quick_clean: report(1), ...commands },
  });
  await page.click(`.nav-item[data-view="${screen.view}"]`);
  await page.click(screen.scan);
  await page.until(() => page.document.querySelector(screen.category) && page.visible(screen.category), 'sonuçlar görünür');
  if (screen.open) page.$(screen.open).click();
  const box = (key) => page.$(`${screen.list} input[data-cache-folder="${key}"]`);
  return {
    page, box,
    category: page.$(screen.category),
    toggle: (key) => box(key).click(),
    sent: () => page.calls.filter(({ command }) => command === 'perform_quick_clean').map(({ args }) => args),
    async openDialog() {
      await page.click(screen.clean);
      await page.until(() => page.visible('#confirmModal'), 'onay penceresi açılır');
    },
    async confirm() {
      const before = page.calls.filter(({ command }) => command === 'perform_quick_clean').length;
      await page.click('#modalConfirmBtn');
      await page.until(() => page.calls.filter(({ command }) => command === 'perform_quick_clean').length > before);
      await page.until(() => !page.$(screen.scan).disabled, 'temizlik biter');
    },
  };
}

for (const [name, screen] of Object.entries(SCREENS)) {
  test(`${name}: tanınmayan klasör işaretsiz gelir ve seçilmeden gitmez`, async () => {
    const ui = await scanned(screen, [MINE, SLACK, PODS, LOOSE]);
    assert.deepEqual([SLACK, PODS, MINE, LOOSE].map(({ key }) => ui.box(key).checked), [true, true, false, false]);
    assert.ok(ui.category.checked && !ui.category.indeterminate, 'kategori eskisi gibi seçili gelir');
    assert.match(ui.page.$(screen.note).textContent, /Seçili: 500 MB.*Tanınmayanlar seçili değil \(910 MB\)/s);

    await ui.openDialog();
    const details = ui.page.$('#modalDetails').textContent;
    assert.match(details, /Uygulama önbellekleri: 4 öğe \(500 MB\)/);
    assert.ok(!ui.page.visible('#modalWarningBox'), 'yalnız tanınan klasörler: uyarı yok');
    assert.doesNotMatch(details, /yedeklerim/);
    await ui.confirm();
    const [{ categories, cacheFolders, stateId }] = ui.sent();
    assert.deepEqual([categories, [...cacheFolders].sort(), stateId], [['Caches'], [PODS.key, SLACK.key].sort(), 7]);
  });

  test(`${name}: seçilen tanınmayan klasör onay penceresinde adıyla ve uyarıyla geçer`, async () => {
    const ui = await scanned(screen, [MINE, SLACK, PODS, LOOSE]);
    ui.toggle(SLACK.key);
    assert.ok(!ui.category.checked && ui.category.indeterminate, 'kısmi seçim');
    ui.toggle(MINE.key);
    await ui.openDialog();
    const details = ui.page.$('#modalDetails').textContent;
    assert.match(details, /Uygulama önbellekleri: 2 öğe \(1,1 GB\)/);
    assert.match(details, /yedeklerim/);
    assert.match(ui.page.$('#modalWarningBox').textContent, /tanımadığı/);
    assert.ok(ui.page.visible('#modalWarningBox'));
    await ui.confirm();
    assert.deepEqual([...ui.sent()[0].cacheFolders].sort(), [PODS.key, MINE.key].sort());
  });

  test(`${name}: temizlenen satırlar gider, seçilmeyenler aynı taramayla temizlenebilir kalır`, async () => {
    const ui = await scanned(screen, [MINE, SLACK, PODS]);
    await ui.openDialog();
    await ui.confirm();
    assert.equal(ui.page.document.querySelector(`${screen.list} input[data-cache-folder="${SLACK.key}"]`), null);
    assert.ok(!ui.box(MINE.key).checked, 'kalan satır kendiliğinden seçilmez');
    assert.ok(ui.page.$(screen.clean).disabled, 'seçim yokken temizlenemez');

    ui.toggle(MINE.key);
    await ui.openDialog();
    await ui.confirm();
    assert.deepEqual(ui.sent()[1].cacheFolders, [MINE.key]);
    assert.ok(screen.gone(ui.page), 'satır kalmayınca kategori de gider');
  });

  test(`${name}: son klasör de temizlendikten sonra yeniden taranır`, async () => {
    const ui = await scanned(screen, [SLACK]);
    await ui.openDialog();
    await ui.confirm();
    assert.ok(screen.gone(ui.page));
    await ui.page.click(screen.scan);
    await ui.page.until(() => ui.page.document.querySelector(screen.category) && ui.page.visible(screen.category), 'ikinci sonuç');
    assert.ok(ui.page.$(screen.category).checked);
  });

  test(`${name}: kategori kutusu ve "Tümünü seç" yalnız tanınanları seçer`, async () => {
    const ui = await scanned(screen, [MINE, SLACK, PODS], { extra: [LOGS] });
    const state = () => [SLACK, PODS, MINE].map(({ key }) => ui.box(key).checked);
    ui.toggle(MINE.key);
    ui.category.click();
    assert.deepEqual(state(), [false, false, false], 'kutu kalkınca bütün satırlar kalkar');
    ui.category.click();
    assert.deepEqual(state(), [true, true, false]);
    ui.toggle(PODS.key);
    ui.category.click();
    assert.deepEqual(state(), [true, true, false], 'kısmi seçimden tanınanların hepsine');
    ui.toggle(PODS.key);
    await ui.page.click(screen.all);
    assert.deepEqual(state(), [true, true, false]);
    ui.toggle(MINE.key);
    await ui.page.click(screen.all);
    assert.deepEqual(state(), [false, false, false], 'seçimi kaldırmak elle seçileni de kaldırır');
  });

  test(`${name}: tanınan klasör yoksa toplu seçim yoktur, satır tek tek seçilir`, async () => {
    const ui = await scanned(screen, [MINE, LOOSE]);
    assert.ok(ui.category.disabled && !ui.category.checked);
    assert.match(ui.page.$(screen.all).textContent, /\(0\)/);
    assert.ok(ui.page.$(screen.clean).disabled);
    ui.toggle(MINE.key);
    assert.ok(!ui.category.disabled && ui.category.checked);
    assert.match(ui.page.$(screen.all).textContent, /\(0\)/, 'elle seçilen satır toplu seçime girmez');
    await ui.openDialog();
    await ui.confirm();
    assert.deepEqual(ui.sent()[0].cacheFolders, [MINE.key]);
  });

  test(`${name}: önbellek seçili değilken başka kategori temizlenince klasörlere dokunulmaz`, async () => {
    const ui = await scanned(screen, [MINE, SLACK], { extra: [LOGS] });
    ui.category.click();
    await ui.openDialog();
    await ui.confirm();
    assert.deepEqual([ui.sent()[0].categories, ui.sent()[0].cacheFolders], [['Logs'], []]);
    assert.ok(ui.box(SLACK.key) && ui.box(MINE.key));
  });

  test(`${name}: bir satırın dosyaları ayrı istenir; klasör Finder'da açılır ve hariç tutulur`, async () => {
    const ui = await scanned(screen, [MINE, SLACK], {
      commands: {
        quick_files_page: () => ({ items: [{ category: 'Caches', path: `${SLACK.path}/a.bin`, sizeBytes: 1 }], nextCursor: null }),
        open_in_finder: () => ({ ok: true }),
      },
    });
    const files = ui.page.$(`${screen.list} details[data-cache-files="${SLACK.key}"]`);
    files.open = true;
    files.dispatchEvent(new ui.page.window.Event('toggle'));
    await ui.page.until(() => /a\.bin/.test(files.textContent), 'dosyalar gelir');
    const of = (command) => ui.page.calls.filter((call) => call.command === command).map(({ args }) => args);
    assert.deepEqual(of('quick_files_page'), [{ stateId: 7, category: 'Caches', cursor: 0, cacheFolder: SLACK.key }]);
    assert.equal(ui.page.document.querySelector(`details[data-cache-files="${MINE.key}"]`), null, 'bütün klasör Finder\'da incelenir');

    await ui.page.click(`${screen.list} [data-cache-reveal="${MINE.path}"]`);
    await ui.page.until(() => of('open_in_finder').length === 1);
    assert.deepEqual(of('open_in_finder'), [{ path: MINE.path }]);
    await ui.page.click(`${screen.list} [data-cache-exclude="${MINE.path}"]`);
    await ui.page.until(() => of('add_excluded_path').length === 1);
    assert.deepEqual(of('add_excluded_path'), [{ path: MINE.path }]);
  });

  test(`${name}: yakınlarda değiştiği için listelenmeyen klasörlerin sayısı yazar`, async () => {
    const note = (ui) => /Son 7 günde değişen.*?listelenmedi/.exec(ui.page.$(screen.list).textContent)?.[0];
    const start = { start_quick_scan: () => ({ ...scanOf([SLACK]), recentCacheFolders: 3 }) };
    assert.equal(note(await scanned(screen, [SLACK], { commands: start })), 'Son 7 günde değişen 3 klasör listelenmedi');
    assert.equal(note(await scanned(screen, [SLACK, MINE])), undefined);
  });

  test(`${name}: adında satır başı karakteri olan klasör de seçilir ve adıyla gider`, async () => {
    const odd = row('yedek\rler', null, MB);
    const ui = await scanned(screen, [odd, SLACK]);
    ui.toggle(odd.key);
    await ui.openDialog();
    await ui.confirm();
    assert.deepEqual(ui.sent()[0].cacheFolders.sort(), [SLACK.key, odd.key]);
  });

  test(`${name}: uzun liste kısaltılır ama seçim bütün satırları kapsar`, async () => {
    const many = Array.from({ length: 12 }, (_, i) => row(`com.vendor.app${i}`, `Uygulama ${i}`, (12 - i) * MB));
    const ui = await scanned(screen, [...many, MINE]);
    const shown = () => many.filter(({ key }) => !ui.box(key).closest('[hidden]')).length;
    assert.equal(shown(), 5);
    await ui.page.click(`${screen.list} [data-cache-more]`);
    assert.equal(shown(), 12);
    assert.equal(ui.page.document.activeElement, ui.box('com.vendor.app5'), 'odak ilk yeni satırda');
    await ui.openDialog();
    await ui.confirm();
    assert.equal(ui.sent()[0].cacheFolders.length, 12);
  });
}

test('rehberli turun sonucu hiçbir klasör seçili olmadan açılır', async () => {
  const page = openPage();
  await page.click('.nav-item[data-view="hizli-temizlik"]');
  page.window.dispatchEvent(new page.window.CustomEvent('maccare:show-quick-review', { detail: scanOf([MINE, SLACK]) }));
  await page.until(() => page.visible('#qcCacheFolders'));
  assert.deepEqual([...page.document.querySelectorAll('#qcCacheFolders input')].map((box) => box.checked), [false, false]);
  assert.ok(page.$('#qcCleanBtn').disabled);
});

test('klasör adı HTML olarak yorumlanmaz', async () => {
  const odd = row('<img src=x onerror=alert(1)>"', null, MB);
  const ui = await scanned(SCREENS['Hızlı Temizlik'], [odd, SLACK]);
  const list = ui.page.$('#qcCacheFolders');
  assert.equal(list.querySelector('img'), null);
  assert.ok(list.textContent.includes(odd.key));
});
