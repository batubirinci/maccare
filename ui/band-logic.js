/**
 * MacCare satır içi bant yerleşimi — saf yardımcılar (DOM sorgusuz).
 * Tarayıcıda `window.MacCareBandLogic`, Node'da `module.exports` olarak açılır;
 * `tests/js/band_logic.test.mjs` bunu `node --test` ile çalıştırır.
 * CSP `script-src 'self'`: ayrı dosya, satır içi betik yok.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module && module.exports) module.exports = api;
  if (root) root.MacCareBandLogic = api;
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';

  /**
   * Ekranda gerçekten görünen ilk öğe, yoksa null. Gizli (`display:none`) bir üst öğenin
   * altındaki öğe `getClientRects()` boş döndürür: bant oraya kenetlenirse görünmez.
   * Dizi ya da NodeList alır; null/undefined girdileri atlar.
   */
  function firstVisible(elements) {
    const count = elements ? elements.length : 0;
    for (let index = 0; index < count; index += 1) {
      const element = elements[index];
      if (element && element.getClientRects().length > 0) return element;
    }
    return null;
  }

  return { firstVisible };
});
