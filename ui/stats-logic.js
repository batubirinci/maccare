/**
 * MacCare istatistik hesapları — saf yardımcılar (DOM sorgusuz).
 * Tarayıcıda `window.MacCareStatsLogic`, Node'da `module.exports` olarak açılır;
 * `tests/js/stats_logic.test.mjs` bunu `node --test` ile çalıştırır.
 * CSP `script-src 'self'`: ayrı dosya, satır içi betik yok.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module && module.exports) module.exports = api;
  if (root) root.MacCareStatsLogic = api;
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';

  const bytesOf = (value) => (Number.isFinite(Number(value)) && Number(value) > 0 ? Number(value) : 0);

  /**
   * Çöp'e taşınan bayt yer açmaz; yer kalıcı/güvenli silmede ve Çöp boşaltılınca açılır.
   * Biçimi olmayan eski satır "Çöp'e taşındı" sayılır (arka uç da öyle okur).
   */
  function freesSpace(item) {
    return !!item && (item.kind === 'TrashEmptied' || item.disposal === 'Delete' || item.disposal === 'SecureDelete');
  }

  /**
   * `freed`: geri açılan alan; `trashed`: Çöp'e taşınan alan; `cleaned`: temizlenen toplamı
   * (taşınan + silinen). Boşaltılan Çöp `cleaned`a girmez: taşınırken zaten sayılmıştır.
   */
  function splitByDisposal(history) {
    const out = { freed: 0, trashed: 0, cleaned: 0 };
    (Array.isArray(history) ? history : []).forEach((item) => {
      if (!item) return;
      const bytes = bytesOf(item.bytes);
      if (freesSpace(item)) out.freed += bytes;
      else out.trashed += bytes;
      if (item.kind !== 'TrashEmptied') out.cleaned += bytes;
    });
    return out;
  }

  /** Günlük satırı hapı: çıkarılan öğenin ne olduğu ("Başarılı" her satırda aynı kalmaz). */
  function disposalLabel(item) {
    const secure = !!item && item.disposal === 'SecureDelete';
    if (item && item.kind === 'TrashEmptied') return secure ? 'Çöp Sepeti üzerine yazılarak boşaltıldı' : 'Çöp Sepeti boşaltıldı';
    if (secure) return 'Üzerine yazılarak silindi';
    if (item && item.disposal === 'Delete') return 'Kalıcı silindi';
    return "Çöp Sepeti'ne taşındı";
  }

  /** Çöp'e taşınanın yer açmadığını, ne zaman açacağıyla birlikte söyler. */
  function trashedNoteText(trashedBytes, format) {
    return bytesOf(trashedBytes) > 0
      ? `Çöp Sepeti'ne taşınan: ${format(bytesOf(trashedBytes))}. Yer ancak Çöp Sepeti boşaltılınca açılır.`
      : "Çöp Sepeti'ne taşınan alan yer açmaz; Çöp Sepeti boşaltılınca açılır.";
  }

  /**
   * İşlem sayısı: bir eylemin (tek tıklama) kategori satırları aynı `operationId`'yi taşır ve tek
   * sayılır; numarasız eski satırların her biri tek başına bir işlemdir.
   */
  function countOperations(history) {
    const seen = new Set();
    let alone = 0;
    (Array.isArray(history) ? history : []).forEach((item) => {
      if (!item) return;
      const id = Number(item.operationId);
      if (id > 0) seen.add(id);
      else alone += 1;
    });
    return seen.size + alone;
  }

  /**
   * Filtre özet satırı: zaman aralığını ve etkinse günlük tablosuna uygulanan kategori filtresini
   * birlikte söyler (KPI kartları zaman aralığını izler, kategori yalnız günlüğü süzer).
   */
  function statsFilterSummaryText(range, category, categoryLabel) {
    const is30 = range === '30';
    const hasCategory = !!category && category !== 'all';
    if (!hasCategory) {
      return is30 ? 'Son 30 günlük veriler filtrelendi' : 'Tüm geçmiş görüntüleniyor';
    }
    const rangeLabel = is30 ? 'Son 30 gün' : 'Tüm zamanlar';
    return `${rangeLabel} · Günlük: ${categoryLabel || category}`;
  }

  return { splitByDisposal, freesSpace, disposalLabel, trashedNoteText, countOperations, statsFilterSummaryText };
});
