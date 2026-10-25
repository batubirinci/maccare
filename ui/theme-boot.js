/**
 * MacCare açılış teması — ilk boyamadan önce `html.dark` sınıfını verir.
 * Rust, pencereyi kurarken `window.__MACCARE_BOOT__ = {"appearance":"Koyu"}` verisini enjekte eder;
 * bu betik `<head>`'de eşzamanlı yüklenir ve veriye göre sınıfı ilk boyamadan önce ekler.
 * Tarayıcıda `window.MacCareThemeBoot`, Node'da `module.exports` olarak açılır;
 * `tests/js/theme_boot.test.mjs` bunu `node --test` ile çalıştırır.
 * CSP `script-src 'self'`: ayrı dosya, satır içi betik yok.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module && module.exports) module.exports = api;
  if (root) {
    root.MacCareThemeBoot = api;
    api.apply(root, root.document);
  }
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';

  /**
   * Rust'ın verdiği seçim koyu bir sayfa mı istiyor: "Koyu", ya da "Sistem" ve işletim sistemi koyu.
   * Veri yoksa (web önizleme) ya da bilinmeyen/bozuk bir değerse hayır: tema sonradan `app.js`
   * tercihten uygulanır.
   */
  function wantsDark(win) {
    const boot = win && win.__MACCARE_BOOT__;
    const appearance = boot && boot.appearance;
    if (appearance === 'Koyu') return true;
    if (appearance === 'Sistem') {
      return !!(win.matchMedia && win.matchMedia('(prefers-color-scheme: dark)').matches);
    }
    return false;
  }

  /**
   * `html.dark`ı ilk boyamadan önce ekler; belge kökü henüz yoksa (betik çok erken çalışırsa) gelince.
   * Koyu sınıf eklendiyse (ya da eklenecekse) true.
   */
  function apply(win, doc) {
    if (!doc || !wantsDark(win)) return false;
    const add = () => doc.documentElement.classList.add('dark');
    if (doc.documentElement) {
      add();
      return true;
    }
    const observer = new win.MutationObserver(() => {
      if (!doc.documentElement) return;
      observer.disconnect();
      add();
    });
    observer.observe(doc, { childList: true });
    return true;
  }

  return { wantsDark, apply };
});
