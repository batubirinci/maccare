// Renk belirteçleri (ui/index.html `--c-*`): koyu tema bir değişken takasıdır ve okunurluk iki temada da korunur (P15-E9/G5).
import test from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const html = readFileSync(new URL('../../ui/index.html', import.meta.url), 'utf8');

/** `:root { --c-x: R G B; … }` ya da `html.dark { … }` bloğundan üçlüleri okur. */
function tokens(selector) {
  const start = html.indexOf(`${selector} {`, html.indexOf('id="maccare-dark"'));
  assert.ok(start >= 0, `${selector} belirteç bloğu olmalı`);
  const block = html.slice(start, html.indexOf('}', start));
  const out = {};
  for (const match of block.matchAll(/--c-([a-z-]+):\s*(\d+)\s+(\d+)\s+(\d+);/g)) {
    out[match[1]] = [Number(match[2]), Number(match[3]), Number(match[4])];
  }
  return out;
}

const channel = (v) => { const s = v / 255; return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4; };
const luminance = ([r, g, b]) => 0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b);
const contrast = (a, b) => { const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x); return (hi + 0.05) / (lo + 0.05); };

const NAMES = [
  'canvas', 'canvas-soft', 'canvas-hover', 'canvas-bar', 'backdrop', 'ink',
  'surface-lowest', 'surface-high', 'surface-low', 'surface',
  'on-surface', 'on-surface-variant', 'secondary', 'primary', 'tertiary-container',
  'primary-container', 'secondary-fixed', 'secondary-container',
  'tertiary-fixed', 'tertiary-tint', 'error-container', 'error-ink', 'on-accent',
];

test('her belirteç açık ve koyu temada tanımlıdır', () => {
  for (const selector of [':root', 'html.dark']) {
    const set = tokens(selector);
    for (const name of NAMES) assert.ok(set[name], `${selector} --c-${name} tanımlamalı`);
  }
});

test('metin belirteçleri kartlarda ve ana alanda iki temada da okunur (≥ 4,5:1)', () => {
  for (const [theme, selector] of [['light', ':root'], ['dark', 'html.dark']]) {
    const set = tokens(selector);
    const grounds = {
      canvas: set.canvas,
      lowest: set['surface-lowest'],
      high: set['surface-high'],
      low: set['surface-low'],
    };
    for (const text of ['on-surface', 'on-surface-variant', 'secondary', 'primary', 'error-ink']) {
      for (const [ground, rgb] of Object.entries(grounds)) {
        const ratio = contrast(set[text], rgb);
        assert.ok(ratio >= 4.5, `${theme}: ${text} / ${ground} ${ratio.toFixed(2)}:1`);
      }
    }
    for (const accent of ['primary-container', 'secondary-fixed', 'tertiary-fixed']) {
      const ratio = contrast(set['on-accent'], set[accent]);
      assert.ok(ratio >= 4.5, `${theme}: on-accent / ${accent} ${ratio.toFixed(2)}:1`);
    }
  }
});
