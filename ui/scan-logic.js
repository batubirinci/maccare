/**
 * MacCare tarama akışı — saf yardımcılar (DOM sorgusuz).
 * Tarayıcıda `window.MacCareScanLogic`, Node'da `module.exports` olarak açılır;
 * `tests/js/scan_logic.test.mjs` bunu `node --test` ile çalıştırır.
 * CSP `script-src 'self'`: ayrı dosya, satır içi betik yok.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module && module.exports) module.exports = api;
  if (root) root.MacCareScanLogic = api;
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';

  const PANE_LABELS = {
    'view-genel-bakis': 'Genel Bakış',
    'view-hizli-temizlik': 'Hızlı Temizlik',
    'view-disk-haritasi': 'Disk Haritası',
    'view-tarayici-temizligi': 'Tarayıcı Temizliği',
    'view-cift-dosyalar': 'Çift Dosyalar',
    'view-fotograflar': 'Fotoğraflar',
    'view-uygulamalar': 'Uygulamalar',
    'view-baslangic': 'Başlangıç',
  };

  const pad = (value) => String(value).padStart(2, '0');

  /** Geçen süre: "12 sn", "1 dk 05 sn", "1 sa 02 dk". Geçersiz ya da eksi değer 0 sayılır. */
  function formatElapsed(ms) {
    const seconds = Number.isFinite(ms) && ms > 0 ? Math.floor(ms / 1000) : 0;
    if (seconds < 60) return `${seconds} sn`;
    if (seconds < 3600) return `${Math.floor(seconds / 60)} dk ${pad(seconds % 60)} sn`;
    return `${Math.floor(seconds / 3600)} sa ${pad(Math.floor((seconds % 3600) / 60))} dk`;
  }

  /** Binlik ayracı nokta (Türkçe); `toLocaleString`a bağlı değil. */
  const thousands = (value) => String(Math.trunc(value)).replace(/\B(?=(\d{3})+(?!\d))/g, '.');

  /** İlerleme satırı: yalnız arka ucun gerçek sayacı varsa öğe sayısını söyler. */
  function progressText({ elapsedMs, inspected } = {}) {
    const elapsed = formatElapsed(elapsedMs);
    return inspected > 0 ? `${thousands(inspected)} öğe incelendi · ${elapsed}` : elapsed;
  }

  function paneLabel(paneId) {
    return PANE_LABELS[paneId] || paneId;
  }

  /** Başka bir tarama sürerken ikincisinin reddedilme iletisi. */
  function busyMessage(activePaneId) {
    return `Başka bir tarama sürüyor (${paneLabel(activePaneId)}). Bitmesini bekleyin ya da o ekrandan iptal edin.`;
  }

  /** Arka uç "… iptal edildi" derse tarama kullanıcı isteğiyle durmuştur; hata değildir. */
  function isCancelledResult(result) {
    if (!result || result.ok !== false || result.reason !== 'backend') return false;
    const error = result.error;
    const message = error && typeof error === 'object' ? error.message : error;
    return /iptal/i.test(String(message || ''));
  }

  /** Tek seferde tek tarama: yuvayı yalnız onu alan ekran bırakır. */
  function createScanSlot() {
    let active = null;
    return {
      tryStart(paneId) {
        if (active) return { ok: false, active };
        active = paneId;
        return { ok: true };
      },
      finish(paneId) {
        if (active === paneId) active = null;
      },
      get active() {
        return active;
      },
    };
  }

  return { formatElapsed, progressText, paneLabel, busyMessage, isCancelledResult, createScanSlot };
});
