// Açılış teması (ui/theme-boot.js) — Node yerleşik test koşucusu.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { wantsDark, apply } = require('../../ui/theme-boot.js');

/** Sahte pencere/belge: `html` sınıf listesi ve (isteğe bağlı) sonradan gelen documentElement. */
function fakePage({ appearance, prefersDark = false, noMatchMedia = false, lateRoot = false, boot = true }) {
  const classes = new Set();
  const html = { classList: { add: (name) => classes.add(name), contains: (name) => classes.has(name) } };
  let callback = null;
  const observer = { disconnect() { observer.disconnected = true; }, observe() {}, disconnected: false };
  const doc = { documentElement: lateRoot ? null : html };
  const win = {
    ...(boot ? { __MACCARE_BOOT__: { appearance } } : {}),
    ...(noMatchMedia ? {} : { matchMedia: () => ({ matches: prefersDark }) }),
    MutationObserver: function MutationObserver(cb) { callback = cb; return observer; },
  };
  return {
    win, doc, classes, observer,
    rootArrives() { doc.documentElement = html; callback(); },
  };
}

test('Koyu seçim ilk boyamadan önce html.dark verir', () => {
  const page = fakePage({ appearance: 'Koyu' });
  assert.equal(apply(page.win, page.doc), true);
  assert.equal(page.classes.has('dark'), true);
});

test('Açık seçim sınıfa dokunmaz', () => {
  const page = fakePage({ appearance: 'Açık', prefersDark: true });
  assert.equal(apply(page.win, page.doc), false);
  assert.equal(page.classes.has('dark'), false);
});

test('Sistem seçimi işletim sistemini izler', () => {
  const dark = fakePage({ appearance: 'Sistem', prefersDark: true });
  apply(dark.win, dark.doc);
  assert.equal(dark.classes.has('dark'), true);
  const light = fakePage({ appearance: 'Sistem', prefersDark: false });
  apply(light.win, light.doc);
  assert.equal(light.classes.has('dark'), false);
  const none = fakePage({ appearance: 'Sistem', noMatchMedia: true });
  apply(none.win, none.doc);
  assert.equal(none.classes.has('dark'), false, 'matchMedia yoksa açık kalır');
});

test('veri yoksa (web önizleme) hiçbir şey yapmaz ve hata vermez', () => {
  const page = fakePage({ boot: false });
  assert.equal(apply(page.win, page.doc), false);
  assert.equal(page.classes.size, 0);
  assert.equal(wantsDark(undefined), false);
  assert.equal(wantsDark({}), false);
  assert.doesNotThrow(() => apply({}, undefined));
});

test('bilinmeyen ya da bozuk görünüm değeri koyu sayılmaz', () => {
  for (const appearance of ['dark', 'Dark', 'KOYU', '', null, 42, '</script><script>alert(1)', { toString: () => 'Koyu' }]) {
    const page = fakePage({ appearance });
    assert.equal(wantsDark(page.win), false, String(appearance));
    apply(page.win, page.doc);
    assert.equal(page.classes.has('dark'), false);
  }
});

test('documentElement henüz yoksa gelince uygular ve gözlemciyi bırakır', () => {
  const page = fakePage({ appearance: 'Koyu', lateRoot: true });
  assert.equal(apply(page.win, page.doc), true);
  assert.equal(page.classes.has('dark'), false, 'henüz yok');
  page.rootArrives();
  assert.equal(page.classes.has('dark'), true);
  assert.equal(page.observer.disconnected, true);
});
