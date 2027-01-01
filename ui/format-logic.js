/**
 * MacCare sayı ve birim biçimi — saf yardımcılar (DOM sorgusuz).
 * Tarayıcıda `window.MacCareFormat`, Node'da `module.exports` olarak açılır;
 * `tests/js/format_logic.test.mjs` bunu `node --test` ile çalıştırır.
 *
 * Disk ve dosya boyutları Finder gibi 1000 tabanlıdır (1 GB = 1.000.000.000 bayt; 494 GB'lık disk "494 GB" görünür).
 * Ondalık ayracı virgüldür, gereksiz ",0" yazılmaz; `toLocaleString`a bağlı değildir.
 * Bellek (RAM) istisnadır: macOS onu ikili tabanda (1024) gösterir (`formatMemoryBytes`).
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module && module.exports) module.exports = api;
  if (root) root.MacCareFormat = api;
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';

  const UNITS = ['B', 'KB', 'MB', 'GB', 'TB'];
  const MB = 1_000_000;
  const GB = 1_000_000_000;

  /** Tek ondalık, virgüllü, sonda ",0" yok: 9,2 · 18 */
  function number(value) {
    const rounded = Math.round((Number.isFinite(value) ? value : 0) * 10) / 10;
    return rounded.toFixed(1).replace(/\.0$/, '').replace('.', ',');
  }

  /**
   * Boyutu değer ve birim olarak böler. `unitBytes` birimi bu değere göre seçer (sayaç ara
   * değerleri son değerin birimini kullansın diye); varsayılan bytes'ın kendisidir.
   */
  function splitBytes(bytes, unitBytes = bytes) {
    const size = Number.isFinite(bytes) && bytes > 0 ? bytes : 0;
    if (size === 0) return { value: '0', unit: 'B' };
    const reference = Math.max(size, Number.isFinite(unitBytes) ? unitBytes : 0);
    let index = 0;
    while (index < UNITS.length - 1 && reference / Math.pow(1000, index + 1) >= 1) index += 1;
    if (index === 0) return { value: String(Math.round(size)), unit: 'B' };
    // 999,95 MB tek ondalığa "1000" yuvarlanır: bir üst birime geç.
    if (index < UNITS.length - 1 && Math.round((size / Math.pow(1000, index)) * 10) / 10 >= 1000) index += 1;
    return { value: number(size / Math.pow(1000, index)), unit: UNITS[index] };
  }

  function formatBytes(bytes, unitBytes = bytes) {
    const { value, unit } = splitBytes(bytes, unitBytes);
    return `${value} ${unit}`;
  }

  /** Bellek (RAM): macOS gibi 1024 tabanlı (16 GiB → "16 GB", 512 MiB → "512 MB"). */
  function formatMemoryBytes(bytes) {
    const size = Number.isFinite(bytes) && bytes > 0 ? bytes : 0;
    if (size === 0) return '0 B';
    let index = 0;
    while (index < UNITS.length - 1 && size / Math.pow(1024, index + 1) >= 1) index += 1;
    if (index === 0) return `${Math.round(size)} B`;
    if (index < UNITS.length - 1 && Math.round((size / Math.pow(1024, index)) * 10) / 10 >= 1024) index += 1;
    return `${number(size / Math.pow(1024, index))} ${UNITS[index]}`;
  }

  /** Tek ondalıklı Türkçe sayı: 9,2 · 18 */
  function formatDecimal(value) {
    return number(Number(value));
  }

  /** Yüzde (0–100): %83 · %4,9 · %1'in altı "<%1" (bilgi vermeyen "%0.0" yok). */
  function formatPercent(percent) {
    const value = Number(percent);
    if (!Number.isFinite(value) || value <= 0) return '%0';
    if (value < 1) return '<%1';
    return `%${number(value)}`;
  }

  // Ayar alanları: MB/GB değeri Finder birimiyle bayta çevrilir; eski (ikili tabanlı) kayıt en yakın tam birime yuvarlanır.
  const megabytesToBytes = (megabytes) => Math.round(Number(megabytes) * MB);
  const gigabytesToBytes = (gigabytes) => Math.round(Number(gigabytes) * GB);
  const bytesToMegabytes = (bytes) => Math.max(1, Math.round(Number(bytes) / MB));
  const bytesToGigabytes = (bytes) => Math.max(1, Math.round(Number(bytes) / GB));

  /**
   * Takas alanı cümlesi (GB, 1000 tabanlı); takas yoksa ya da bilinmiyorsa ''. Takas dosyaları sistem açılışında
   * silinir (Apple system_cmds, dynamic_pager `clean_swap_directory`).
   */
  function swapSentence(gigabytes) {
    const value = Number(gigabytes);
    if (!Number.isFinite(value) || value <= 0) return '';
    return `macOS, belleğe sığmayanlar için diskte ${formatBytes(value * GB)} takas alanı kullanıyor; Mac'i yeniden başlatınca boşalır.`;
  }

  return {
    formatBytes,
    formatMemoryBytes,
    formatDecimal,
    formatPercent,
    splitBytes,
    megabytesToBytes,
    gigabytesToBytes,
    bytesToMegabytes,
    bytesToGigabytes,
    swapSentence,
  };
});
