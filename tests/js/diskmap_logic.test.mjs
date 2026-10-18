// Disk Haritası saf mantığı (ui/diskmap-logic.js) — Node yerleşik test koşucusu.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { squarify, layoutCells } = require('../../ui/diskmap-logic.js');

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
