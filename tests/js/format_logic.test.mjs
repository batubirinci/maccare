// Sayı ve birim biçimi (ui/format-logic.js) — Node yerleşik test koşucusu.
// Karar (P14-E8): disk ve dosya boyutları Finder gibi 1000 tabanlı, gereksiz ",0" yok, ondalık ayracı virgül.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const {
  formatBytes,
  formatMemoryBytes,
  formatDecimal,
  formatPercent,
  splitBytes,
  megabytesToBytes,
  bytesToMegabytes,
  gigabytesToBytes,
  bytesToGigabytes,
  swapSentence,
} = require('../../ui/format-logic.js');

test('boyutlar Finder gibi 1000 tabanında yazılır', () => {
  assert.equal(formatBytes(0), '0 B');
  assert.equal(formatBytes(999), '999 B');
  assert.equal(formatBytes(1_000), '1 KB');
  assert.equal(formatBytes(494_000_000_000), '494 GB');
  assert.equal(formatBytes(8_200_000_000), '8,2 GB');
  assert.equal(formatBytes(40_000_000), '40 MB');
});

test('bellek (RAM) macOS gibi 1024 tabanında yazılır', () => {
  assert.equal(formatMemoryBytes(0), '0 B');
  assert.equal(formatMemoryBytes(8 * 1024 ** 3), '8 GB');
  assert.equal(formatMemoryBytes(16 * 1024 ** 3), '16 GB');
  assert.equal(formatMemoryBytes(18 * 1024 ** 3), '18 GB');
  assert.equal(formatMemoryBytes(512 * 1024 ** 2), '512 MB');
  assert.equal(formatMemoryBytes(NaN), '0 B');
});

test('boyutta gereksiz ",0" yazılmaz, ondalık virgüldür', () => {
  assert.equal(formatBytes(500_000_000), '500 MB');
  assert.equal(formatBytes(11_000_000_000), '11 GB');
  assert.equal(formatBytes(1_500_000), '1,5 MB');
  assert.equal(formatDecimal(18), '18');
  assert.equal(formatDecimal(9.24), '9,2');
});

test('yuvarlama bir üst birime taşarsa birim yükselir', () => {
  assert.equal(formatBytes(999_950_000), '1 GB');
  assert.equal(formatBytes(999_949_999), '999,9 MB');
});

test('sayaç ara değerleri son değerin birimini kullanır', () => {
  assert.equal(formatBytes(500_000, 8_200_000_000), '0 GB');
  assert.equal(formatBytes(4_100_000_000, 8_200_000_000), '4,1 GB');
});

test('geçersiz boyut sıfır sayılır', () => {
  assert.equal(formatBytes(-4), '0 B');
  assert.equal(formatBytes(NaN), '0 B');
  assert.equal(formatBytes(undefined), '0 B');
});

test('bir göstergeye uyarlamalı birim: 40 MB "0,0 GB" olmaz', () => {
  assert.deepEqual(splitBytes(40_000_000), { value: '40', unit: 'MB' });
  assert.deepEqual(splitBytes(8_200_000_000), { value: '8,2', unit: 'GB' });
  assert.deepEqual(splitBytes(0), { value: '0', unit: 'B' });
});

test('yüzde Türkçe yazılır, %1 altı "<%1" olur, "%0.0" olmaz', () => {
  assert.equal(formatPercent(4.9), '%4,9');
  assert.equal(formatPercent(83), '%83');
  assert.equal(formatPercent(100), '%100');
  assert.equal(formatPercent(0.04), '<%1');
  assert.equal(formatPercent(0), '%0');
  assert.equal(formatPercent(NaN), '%0');
});

test('ayar alanları MB/GB değerini Finder birimiyle bayta çevirir ve geri okur', () => {
  assert.equal(megabytesToBytes(500), 500_000_000);
  assert.equal(gigabytesToBytes(1), 1_000_000_000);
  assert.equal(bytesToMegabytes(500_000_000), 500);
  assert.equal(bytesToGigabytes(1_000_000_000), 1);
  // Eski (1024 tabanlı) kayıt en yakın tam birime yuvarlanır, en az 1.
  assert.equal(bytesToMegabytes(500 * 1024 * 1024), 524);
  assert.equal(bytesToMegabytes(10), 1);
  assert.equal(bytesToGigabytes(1024 ** 3), 1);
});

test('takas alanı: diskteki yeri Finder birimiyle söyler, yoksa susar', () => {
  assert.match(swapSentence(13.96), /diskte 14 GB takas alanı/);
  assert.match(swapSentence(13.96), /yeniden başlatınca boşalır/);
  for (const none of [0, -1, undefined, null, NaN]) assert.equal(swapSentence(none), '');
});
