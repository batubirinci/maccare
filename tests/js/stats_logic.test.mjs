// İstatistik hesapları (ui/stats-logic.js) — Node yerleşik test koşucusu.
import test from 'node:test';
import assert from 'node:assert/strict';
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
const { splitByDisposal, freesSpace, disposalLabel, trashedNoteText, countOperations, statsFilterSummaryText } = require('../../ui/stats-logic.js');

const row = (bytes, disposal, kind = 'QuickClean') => ({ bytes, disposal, kind });

test('Çöp\'e taşınan bayt yer açmaz; kalıcı, güvenli silme ve boşaltılan Çöp geri açılan alandır', () => {
  const split = splitByDisposal([
    row(100, 'Trash'),
    row(40, 'Delete'),
    row(10, 'SecureDelete', 'SelectedFolder'),
    row(70, 'Delete', 'TrashEmptied'),
  ]);
  assert.deepEqual(split, { freed: 120, trashed: 100, cleaned: 150 });
});

test('boşaltılan Çöp temizlenen toplamına girmez (taşınırken zaten sayıldı)', () => {
  const split = splitByDisposal([row(100, 'Trash'), row(100, 'Delete', 'TrashEmptied')]);
  assert.equal(split.cleaned, 100);
  assert.equal(split.freed, 100);
  assert.equal(split.trashed, 100);
});

test('biçimi olmayan eski satır Çöp\'e taşındı sayılır', () => {
  assert.deepEqual(splitByDisposal([{ bytes: 5 }]), { freed: 0, trashed: 5, cleaned: 5 });
});

test('boş, eksik ya da bozuk girdi sıfır verir', () => {
  const zero = { freed: 0, trashed: 0, cleaned: 0 };
  assert.deepEqual(splitByDisposal([]), zero);
  assert.deepEqual(splitByDisposal(undefined), zero);
  assert.deepEqual(splitByDisposal(null), zero);
  assert.deepEqual(splitByDisposal([{ bytes: 'x', disposal: 'Delete' }, null]), zero);
});

test('yer açıp açmama tek yerde karar verilir', () => {
  assert.equal(freesSpace(row(1, 'Trash')), false);
  assert.equal(freesSpace(row(1, 'Delete')), true);
  assert.equal(freesSpace(row(1, 'SecureDelete')), true);
  assert.equal(freesSpace(row(1, 'Delete', 'TrashEmptied')), true);
  assert.equal(freesSpace({ bytes: 1 }), false);
});

test('günlük satırı çıkarılan öğenin ne olduğunu söyler', () => {
  assert.equal(disposalLabel(row(1, 'Trash')), "Çöp Sepeti'ne taşındı");
  assert.equal(disposalLabel(row(1, 'Delete')), 'Kalıcı silindi');
  assert.equal(disposalLabel(row(1, 'SecureDelete')), 'Üzerine yazılarak silindi');
  assert.equal(disposalLabel(row(1, 'Delete', 'TrashEmptied')), 'Çöp Sepeti boşaltıldı');
  assert.equal(disposalLabel(row(1, 'SecureDelete', 'TrashEmptied')), 'Çöp Sepeti üzerine yazılarak boşaltıldı');
  assert.equal(disposalLabel({ bytes: 1 }), "Çöp Sepeti'ne taşındı");
});

test('Çöp notu taşınan baytı söyler ve yerin ne zaman açılacağını açıklar', () => {
  const format = (bytes) => `${bytes} B`;
  const note = trashedNoteText(4300, format);
  assert.match(note, /Çöp Sepeti'ne taşınan: 4300 B/);
  assert.match(note, /boşaltılınca/);
  const none = trashedNoteText(0, format);
  assert.doesNotMatch(none, /0 B/);
  assert.match(none, /boşaltılınca/);
});

test('işlem sayısı aynı eylemin kategori satırlarını tek sayar; numarasız eski satır tek başına sayılır', () => {
  assert.equal(countOperations([]), 0);
  assert.equal(countOperations(undefined), 0);
  // Üç kategori satırı, tek tıklama.
  assert.equal(countOperations([{ operationId: 7 }, { operationId: 7 }, { operationId: 7 }]), 1);
  // İki ayrı işlem + iki numarasız eski satır.
  assert.equal(countOperations([{ operationId: 7 }, { operationId: 7 }, { operationId: 8 }, { operationId: 0 }, {}]), 4);
  assert.equal(countOperations([null, { operationId: 3 }]), 1);
});

test('E5.1: filtre özeti zaman aralığı ile günlük kategori filtresini birlikte yansıtır', () => {
  assert.equal(typeof statsFilterSummaryText, 'function', 'statsFilterSummaryText dışa açılmalı');
  assert.equal(statsFilterSummaryText('all', 'all'), 'Tüm geçmiş görüntüleniyor');
  assert.equal(statsFilterSummaryText('30', 'all'), 'Son 30 günlük veriler filtrelendi');
  assert.equal(
    statsFilterSummaryText('all', 'Önbellek', 'Uygulama önbellekleri'),
    'Tüm zamanlar · Günlük: Uygulama önbellekleri',
  );
  assert.equal(
    statsFilterSummaryText('30', 'Önbellek', 'Uygulama önbellekleri'),
    'Son 30 gün · Günlük: Uygulama önbellekleri',
  );
  assert.equal(
    statsFilterSummaryText('all', 'Tarayıcı'),
    'Tüm zamanlar · Günlük: Tarayıcı',
  );
});
