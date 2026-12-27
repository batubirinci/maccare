/**
 * MacCare Başlangıç ekranı — saf yardımcılar (DOM sorgusuz).
 * Tarayıcıda `window.MacCareStartupLogic`, Node'da `module.exports` olarak açılır;
 * `tests/js/startup_logic.test.mjs` bunu `node --test` ile çalıştırır.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module && module.exports) module.exports = api;
  if (root) root.MacCareStartupLogic = api;
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';

  const NOISE = new Set(['com', 'org', 'net', 'io', 'de', 'app', 'agent', 'helper', 'daemon', 'launcher', 'plist', 'service', 'xpc', 'homebrew', 'mxcl']);

  const spaced = (word) => word.replace(/([a-z0-9])([A-Z])/g, '$1 $2');
  const capitalized = (word) => word.charAt(0).toUpperCase() + word.slice(1);

  /**
   * Etiketten okunur ad: `com.google.keystone.agent` → "Keystone". Önce gelen kesim satıcıdır
   * ve atılır; kalan kesimlerden en çok ikisi alınır, bitişik büyük harfli ad sözcüklere ayrılır.
   * Anlamlı kesim yoksa etiketin kendisi döner (satırın ikinci satırı zaten gerçek etiketi yazar).
   */
  function friendlyStartupName(label) {
    const raw = String(label ?? '');
    const words = raw.split(/[.\-_]/).filter((word) => word && !NOISE.has(word.toLowerCase()));
    const named = words.length > 1 ? words.slice(1) : words;
    return named.slice(0, 2).map(spaced).map(capitalized).join(' ') || raw;
  }

  function foldSearch(text) {
    return String(text ?? '')
      .trim()
      .replace(/[İIı]/g, 'i')
      .toLocaleLowerCase('tr-TR');
  }

  /**
   * Başlangıç öğesi arama eşleşmesi: etiket, okunur ad, program ve dosya yolunda Türkçe harf
   * duyarsız alt dize arar (`İ`/`I`/`ı` → `i`). Boş sorgu tüm öğeleri geçirir.
   */
  function matchesStartupItem(item, query) {
    if (!item || typeof item !== 'object') return false;
    const needle = foldSearch(query);
    if (!needle) return true;
    const label = String(item.label ?? '');
    return [label, friendlyStartupName(label), item.program, item.path]
      .some((field) => foldSearch(field).includes(needle));
  }

  return { friendlyStartupName, matchesStartupItem };
});
