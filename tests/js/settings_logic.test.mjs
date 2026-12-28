// Ayarlar formunun "kaydedilmedi" mantığı (ui/settings-logic.js) — Node yerleşik test koşucusu.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { changedFields, unsavedNote, validateForm, validateExcludedPath } = require('../../ui/settings-logic.js');

const saved = {
  appearance: 'Açık',
  reduceMotion: false,
  keepLocalStatistics: true,
  ignoreHiddenFiles: true,
  quickCleanAgeDays: 30,
  clutterMinimumBytes: 500_000_000,
  clutterMinimumAgeDays: 30,
  largeAppBytes: 1_000_000_000,
  uiScalePercent: 100,
  defaultDisposal: 'Trash',
  excludedPaths: [],
};
const form = {
  appearance: 'Açık',
  reduceMotion: false,
  keepLocalStatistics: true,
  ignoreHiddenFiles: true,
  quickCleanAgeDays: 30,
  clutterMinimumMb: 500,
  clutterMinimumAgeDays: 30,
  largeAppGb: 1,
  uiScalePercent: 100,
  defaultDisposal: 'Trash',
  excludedPaths: [],
};
const keys = (changes) => changes.map((change) => change.key);

test('kayıtlı değerle aynı form değişiklik saymaz', () => {
  assert.deepEqual(changedFields(form, saved), []);
  assert.equal(unsavedNote([]), '');
});

test('değişen alanlar etiketiyle gelir, anında uygulananlar işaretlenir', () => {
  const changes = changedFields({ ...form, appearance: 'Koyu', quickCleanAgeDays: 45 }, saved);
  assert.deepEqual(keys(changes), ['appearance', 'quickCleanAgeDays']);
  assert.equal(changes[0].label, 'Tema');
  assert.equal(changes[0].instant, true);
  assert.equal(changes[1].label, 'Hızlı Temizlik yaşı');
  assert.equal(changes[1].instant, false);
});

test('tema, hareketi azalt ve yazı boyutu hemen uygulanır; eşikler ve kayıt tercihleri uygulanmaz', () => {
  const all = changedFields({
    appearance: 'Koyu', reduceMotion: true, keepLocalStatistics: false, ignoreHiddenFiles: false,
    quickCleanAgeDays: 7, clutterMinimumMb: 100, clutterMinimumAgeDays: 90, largeAppGb: 2,
    uiScalePercent: 125, defaultDisposal: 'Delete', excludedPaths: ['~/Projeler/koru'],
  }, saved);
  assert.equal(all.length, 11);
  const instant = all.filter((change) => change.instant).map((change) => change.key).sort();
  assert.deepEqual(instant, ['appearance', 'reduceMotion', 'uiScalePercent']);
});

test('İngilizce kayıtlı ad, snake_case anahtarlar ve sayı/metin farkı yanlış alarm vermez', () => {
  assert.deepEqual(changedFields({ ...form, appearance: 'Koyu' }, { ...saved, appearance: 'Dark' }), []);
  assert.deepEqual(changedFields({ ...form, appearance: 'Sistem' }, { ...saved, appearance: 'System' }), []);
  const snake = {
    appearance: 'Açık', reduce_motion: false, keep_local_statistics: true, ignore_hidden_files: true,
    quick_clean_age_days: 30, clutter_minimum_bytes: 500_000_000, clutter_minimum_age_days: 30,
    large_app_bytes: 1_000_000_000, ui_scale_percent: 100, default_disposal: 'Trash',
  };
  assert.deepEqual(changedFields(form, snake), []);
  assert.deepEqual(changedFields({ ...form, quickCleanAgeDays: '30', uiScalePercent: '100' }, saved), []);
});

test('MB alanı bayttan yuvarlanarak gösterilir: tam MB olmayan kayıt değişmiş görünmez', () => {
  assert.deepEqual(changedFields({ ...form, clutterMinimumMb: 2 }, { ...saved, clutterMinimumBytes: 2_000_000 }), []);
  assert.deepEqual(keys(changedFields({ ...form, clutterMinimumMb: 3 }, { ...saved, clutterMinimumBytes: 2_000_000 })), ['clutterMinimumMb']);
});

test('eksik ya da bozuk kayıt sıfır değişiklik değil güvenli varsayılanlarla karşılaştırılır', () => {
  assert.deepEqual(changedFields(form, {}), [], 'varsayılanlar: Açık, 30 gün, 500 MB, %100, Trash');
  assert.deepEqual(keys(changedFields({ ...form, appearance: 'Koyu' }, null)), ['appearance']);
});

test('not: yalnız hemen uygulanan alan ise kaydetmezsen ne olacağını söyler', () => {
  const note = unsavedNote(changedFields({ ...form, appearance: 'Koyu' }, saved));
  assert.match(note, /^Kaydedilmemiş değişiklik: Tema\./);
  assert.match(note, /Tema hemen uygulanır/);
  assert.match(note, /Ayarları Kaydet'e basmazsan/);
  assert.match(note, /yeniden açılınca eski ayarlarına döner/);
  assert.doesNotMatch(note, /uygulanmaz/);
});

test('not: birden çok anlık alan "ve" ile birleşir', () => {
  const note = unsavedNote(changedFields({ ...form, appearance: 'Koyu', uiScalePercent: 125 }, saved));
  assert.match(note, /Kaydedilmemiş değişiklik: Tema, Yazı boyutu\./);
  assert.match(note, /Tema ve yazı boyutu hemen uygulanır/);
});

test('not: yalnız eşik değişirse "Kaydet\'e basılana kadar uygulanmaz" der', () => {
  const note = unsavedNote(changedFields({ ...form, clutterMinimumMb: 1000 }, saved));
  assert.match(note, /^Kaydedilmemiş değişiklik: Büyük dosya eşiği\./);
  assert.match(note, /Ayarları Kaydet'e basılana kadar uygulanmaz/);
  assert.doesNotMatch(note, /hemen uygulanır/);
});

test('not: karışık değişiklikte iki cümle de gelir', () => {
  const note = unsavedNote(changedFields({ ...form, appearance: 'Koyu', clutterMinimumMb: 1000 }, saved));
  assert.match(note, /Tema hemen uygulanır/);
  assert.match(note, /Diğer değişiklikler Ayarları Kaydet'e basılana kadar uygulanmaz/);
});

test('eski indirilenler günü ve büyük uygulama GB alanı kayıtlı değerle karşılaştırılır', () => {
  assert.deepEqual(keys(changedFields({ ...form, clutterMinimumAgeDays: 45 }, saved)), ['clutterMinimumAgeDays']);
  assert.deepEqual(keys(changedFields({ ...form, largeAppGb: 2 }, saved)), ['largeAppGb']);
  // GB alanı bayttan yuvarlanır: 1,2 GiB kayıt "1 GB" görünür, değişmiş sayılmaz.
  assert.deepEqual(changedFields(form, { ...saved, largeAppBytes: Math.round(1.2 * 1_073_741_824) }), []);
  // Kayıtlı dosyada alan yoksa form varsayılanı (30 gün, 1 GB) değişiklik sayılmaz.
  const { clutterMinimumAgeDays, largeAppBytes, ...old } = saved;
  assert.deepEqual(changedFields(form, old), []);
});

test('geçersiz sayı kelepçelenmez: alan adı ve aralıkla reddedilir (P18-B13)', () => {
  assert.deepEqual(validateForm(form), []);
  const bad = validateForm({ ...form, quickCleanAgeDays: '0', clutterMinimumMb: '99999', clutterMinimumAgeDays: '', largeAppGb: '-5' });
  assert.deepEqual(keys(bad), ['quickCleanAgeDays', 'clutterMinimumMb', 'clutterMinimumAgeDays', 'largeAppGb']);
  assert.equal(bad[0].message, 'Hızlı temizlik yaşı 1 ile 3650 gün arasında olmalı.');
  assert.equal(bad[1].message, 'Büyük dosya eşiği 1 ile 10000 MB arasında olmalı.');
  assert.equal(bad[2].message, 'Eski indirilenler eşiği 1 ile 3650 gün arasında olmalı.');
  assert.equal(bad[3].message, 'Büyük uygulama eşiği 1 ile 512 GB arasında olmalı.');
});

test('sınır değerleri kabul edilir, 3651 ve ondalık reddedilir; yazı kutusu yoksa denetlenmez', () => {
  for (const value of ['1', '3650', ' 30 ', '1e3']) assert.deepEqual(validateForm({ ...form, quickCleanAgeDays: value }), [], value);
  for (const value of ['3651', '1.5', 'abc', '-1', '1e9']) assert.equal(validateForm({ ...form, quickCleanAgeDays: value }).length, 1, value);
  assert.deepEqual(validateForm({ quickCleanAgeDays: undefined }), []);
});

test('eski 1024 tabanlı kayıt en yakın tam MB/GB olarak okunur ve kaydedilmeden değişmiş sayılmaz', () => {
  // 500 MiB = 524,3 MB → 524; 1 GiB = 1,07 GB → 1.
  assert.deepEqual(changedFields({ ...form, clutterMinimumMb: 524 }, { ...saved, clutterMinimumBytes: 524_288_000 }), []);
  assert.deepEqual(changedFields({ ...form, largeAppGb: 1 }, { ...saved, largeAppBytes: 1_073_741_824 }), []);
});

test('hariç tutulan yollar .., NUL ve göreli yolları reddeder; geçerlileri normalize eder', () => {
  assert.deepEqual(validateExcludedPath('~/Projeler/koru/'), { ok: true, value: '~/Projeler/koru' });
  assert.deepEqual(validateExcludedPath('/opt/homebrew/var/'), { ok: true, value: '/opt/homebrew/var' });
  for (const bad of ['', '   ', 'goreli/yol', '~/../etc', '/a/../b', '~/bad\0path', '~/']) {
    assert.equal(validateExcludedPath(bad).ok, false, `reddedilmeli: ${JSON.stringify(bad)}`);
  }
  assert.equal(validateForm({ ...form, excludedPaths: ['~/../etc'] }).length, 1);
});

test('hariç tutma: eşdeğer yollar aynı kurala dönüşür; kök kuralı kaybolmaz', () => {
  assert.deepEqual(validateExcludedPath('~//Projects/./keep///'), { ok: true, value: '~/Projects/keep' });
  assert.deepEqual(validateExcludedPath('///'), { ok: true, value: '/' });
  assert.equal(validateExcludedPath('~///./').ok, false);
  assert.equal(validateExcludedPath('~/archive ').value, '~/archive ');
});
