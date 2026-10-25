// Tarama akışı saf mantığı (ui/scan-logic.js) — Node yerleşik test koşucusu.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { formatElapsed, progressText, paneLabel, busyMessage, isCancelledResult, createScanSlot } = require('../../ui/scan-logic.js');

test('geçen süre saniye, dakika ve saat olarak Türkçe yazılır', () => {
  assert.equal(formatElapsed(0), '0 sn');
  assert.equal(formatElapsed(999), '0 sn');
  assert.equal(formatElapsed(12_400), '12 sn');
  assert.equal(formatElapsed(59_999), '59 sn');
  assert.equal(formatElapsed(65_000), '1 dk 05 sn');
  assert.equal(formatElapsed(10 * 60_000 + 7_000), '10 dk 07 sn');
  assert.equal(formatElapsed(3_600_000 + 2 * 60_000), '1 sa 02 dk');
});

test('geçersiz ya da eksi süre sıfır sayılır', () => {
  assert.equal(formatElapsed(-5), '0 sn');
  assert.equal(formatElapsed(NaN), '0 sn');
  assert.equal(formatElapsed(undefined), '0 sn');
});

test('ilerleme metni yalnız gerçek sayaç varsa öğe sayısı söyler', () => {
  assert.equal(progressText({ elapsedMs: 3_000, inspected: 0 }), '3 sn');
  assert.equal(progressText({ elapsedMs: 3_000 }), '3 sn');
  assert.equal(progressText({ elapsedMs: 12_000, inspected: 48_230 }), '48.230 öğe incelendi · 12 sn');
  assert.equal(progressText({ elapsedMs: 1_000, inspected: 7 }), '7 öğe incelendi · 1 sn');
  assert.equal(progressText({ elapsedMs: 0, inspected: 1_234_567 }), '1.234.567 öğe incelendi · 0 sn');
});

test('ekran adları tanınır, bilinmeyen kimlik olduğu gibi döner', () => {
  assert.equal(paneLabel('view-genel-bakis'), 'Genel Bakış');
  assert.equal(paneLabel('view-hizli-temizlik'), 'Hızlı Temizlik');
  assert.equal(paneLabel('view-tarayici-temizligi'), 'Tarayıcı Temizliği');
  assert.equal(paneLabel('view-cift-dosyalar'), 'Çift Dosyalar');
  assert.equal(paneLabel('view-fotograflar'), 'Fotoğraflar');
  assert.equal(paneLabel('view-uygulamalar'), 'Uygulamalar');
  assert.equal(paneLabel('view-baslangic'), 'Başlangıç');
  assert.equal(paneLabel('view-disk-haritasi'), 'Disk Haritası');
  assert.equal(paneLabel('view-yok'), 'view-yok');
});

test('meşgul iletisi hangi ekranın taradığını ve ne yapılacağını söyler', () => {
  const text = busyMessage('view-fotograflar');
  assert.match(text, /Başka bir tarama sürüyor/);
  assert.match(text, /Fotoğraflar/);
  assert.match(text, /iptal/);
});

test('iptal yalnız arka uçtan gelen "iptal" iletisiyle tanınır', () => {
  assert.equal(isCancelledResult({ ok: false, reason: 'backend', error: 'Tarama iptal edildi' }), true);
  assert.equal(isCancelledResult({ ok: false, reason: 'backend', error: { message: 'Tarama iptal edildi' } }), true);
  assert.equal(isCancelledResult({ ok: false, reason: 'backend', error: 'Disk dolu' }), false);
  assert.equal(isCancelledResult({ ok: false, reason: 'unavailable', error: 'iptal' }), false);
  assert.equal(isCancelledResult({ ok: true, data: {} }), false);
  assert.equal(isCancelledResult(null), false);
  assert.equal(isCancelledResult(undefined), false);
});

test('tek seferde tek tarama: ikincisi reddedilir ve çalışan ekranı söyler', () => {
  const slot = createScanSlot();
  assert.equal(slot.active, null);
  assert.deepEqual(slot.tryStart('view-genel-bakis'), { ok: true });
  assert.equal(slot.active, 'view-genel-bakis');
  assert.deepEqual(slot.tryStart('view-fotograflar'), { ok: false, active: 'view-genel-bakis' });
  assert.equal(slot.active, 'view-genel-bakis', 'reddedilen tarama yuvayı almaz');
});

test('yuvayı yalnız onu alan ekran bırakır', () => {
  const slot = createScanSlot();
  slot.tryStart('view-genel-bakis');
  slot.finish('view-fotograflar');
  assert.equal(slot.active, 'view-genel-bakis');
  slot.finish('view-genel-bakis');
  assert.equal(slot.active, null);
  assert.deepEqual(slot.tryStart('view-fotograflar'), { ok: true });
});
