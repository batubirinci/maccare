/**
 * MacCare Ayarlar formu — saf yardımcılar (DOM sorgusuz).
 * Tarayıcıda `window.MacCareSettingsLogic`, Node'da `module.exports` olarak açılır;
 * `tests/js/settings_logic.test.mjs` bunu `node --test` ile çalıştırır.
 * CSP `script-src 'self'`: ayrı dosya, satır içi betik yok.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module && module.exports) module.exports = api;
  if (root) root.MacCareSettingsLogic = api;
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';

  // MB/GB Finder gibi 1000 tabanlı (ui/format-logic.js ile aynı karar).
  const MB = 1_000_000;
  const GB = 1_000_000_000;
  const MAX_EXCLUDED_PATHS = 200;
  const APPEARANCE = { Light: 'Açık', Dark: 'Koyu', System: 'Sistem', 'Açık': 'Açık', Koyu: 'Koyu', Sistem: 'Sistem' };
  const DEFAULTS = {
    appearance: 'Açık', reduceMotion: false, trayEnabled: false, keepLocalStatistics: true, ignoreHiddenFiles: true,
    quickCleanAgeDays: 30, clutterMinimumMb: 500, clutterMinimumAgeDays: 30, largeAppGb: 1,
    uiScalePercent: 100, defaultDisposal: 'Trash', excludedPaths: [],
  };

  /**
   * Formdaki denetimler (anahtar → etiket). `instant`: seçilince hemen uygulanır, kalıcı kayıt
   * yine "Ayarları Kaydet"tedir; kaydetmeden çıkınca eski ayar döner.
   */
  const FIELDS = [
    { key: 'appearance', label: 'Tema', short: 'tema', instant: true },
    { key: 'reduceMotion', label: 'Hareketi azalt', short: 'hareketi azalt', instant: true },
    { key: 'uiScalePercent', label: 'Yazı boyutu', short: 'yazı boyutu', instant: true },
    { key: 'ignoreHiddenFiles', label: 'Gizli dosyaları atla', instant: false },
    { key: 'quickCleanAgeDays', label: 'Hızlı Temizlik yaşı', instant: false },
    { key: 'clutterMinimumMb', label: 'Büyük dosya eşiği', instant: false },
    { key: 'clutterMinimumAgeDays', label: 'Eski indirilenler eşiği', instant: false },
    { key: 'largeAppGb', label: 'Büyük uygulama eşiği', instant: false },
    { key: 'trayEnabled', label: 'Menü çubuğu', instant: false },
    { key: 'keepLocalStatistics', label: 'Yerel istatistik', instant: false },
    { key: 'defaultDisposal', label: 'Varsayılan temizleme biçimi', instant: false },
    { key: 'excludedPaths', label: 'Hariç tutulan yollar', instant: false },
  ];

  const pick = (source, camel, snake) => (source ? source[camel] ?? source[snake] : undefined);
  const number = (value, fallback) => (value === undefined || value === null || value === '' ? fallback : Number(value));
  const normalizePaths = (list) => (Array.isArray(list) ? list.map((s) => String(s || '')).filter(Boolean) : []);

  function validateExcludedPath(raw) {
    const trimmed = String(raw ?? '');
    if (!trimmed) return { ok: false, message: 'Hariç tutulan yol boş olamaz.' };
    if (trimmed.includes('\0')) return { ok: false, message: 'Hariç tutulan yol geçersiz karakter içeriyor.' };
    if (!(trimmed === '/' || trimmed.startsWith('/') || trimmed.startsWith('~/'))) {
      return { ok: false, message: 'Hariç tutulan yol `/` veya `~/` ile başlamalıdır.' };
    }
    const homeRelative = trimmed.startsWith('~/');
    const rest = homeRelative ? trimmed.slice(2) : trimmed;
    const parts = rest.split('/').filter((seg) => seg !== '' && seg !== '.');
    if (parts.some((seg) => seg === '..')) {
      return { ok: false, message: 'Hariç tutulan yol `..` üst dizin bileşeni içeremez.' };
    }
    if (homeRelative && parts.length === 0) {
      return { ok: false, message: 'Ev klasörünün tamamı yerine alt bir klasör seçin.' };
    }
    const normalized = (homeRelative ? '~/' : '/') + parts.join('/');
    return { ok: true, value: normalized };
  }

  /** Kayıtlı tercih (camelCase ya da snake_case) → form şekli; eksik alan güvenli varsayılan. */
  function fromSaved(prefs) {
    const bytes = pick(prefs, 'clutterMinimumBytes', 'clutter_minimum_bytes');
    const appBytes = pick(prefs, 'largeAppBytes', 'large_app_bytes');
    return {
      appearance: APPEARANCE[pick(prefs, 'appearance', 'appearance')] ?? DEFAULTS.appearance,
      reduceMotion: !!(pick(prefs, 'reduceMotion', 'reduce_motion') ?? DEFAULTS.reduceMotion),
      trayEnabled: !!(pick(prefs, 'trayEnabled', 'tray_enabled') ?? DEFAULTS.trayEnabled),
      keepLocalStatistics: !!(pick(prefs, 'keepLocalStatistics', 'keep_local_statistics') ?? DEFAULTS.keepLocalStatistics),
      ignoreHiddenFiles: !!(pick(prefs, 'ignoreHiddenFiles', 'ignore_hidden_files') ?? DEFAULTS.ignoreHiddenFiles),
      quickCleanAgeDays: number(pick(prefs, 'quickCleanAgeDays', 'quick_clean_age_days'), DEFAULTS.quickCleanAgeDays),
      // Alan MB olarak gösterilir: tam MB olmayan kayıt değişmiş görünmesin.
      clutterMinimumMb: bytes === undefined || bytes === null ? DEFAULTS.clutterMinimumMb : Math.max(1, Math.round(Number(bytes) / MB)),
      clutterMinimumAgeDays: number(pick(prefs, 'clutterMinimumAgeDays', 'clutter_minimum_age_days'), DEFAULTS.clutterMinimumAgeDays),
      // Alan GB olarak gösterilir: tam GB olmayan kayıt değişmiş görünmesin.
      largeAppGb: appBytes === undefined || appBytes === null ? DEFAULTS.largeAppGb : Math.round(Number(appBytes) / GB),
      uiScalePercent: number(pick(prefs, 'uiScalePercent', 'ui_scale_percent'), DEFAULTS.uiScalePercent),
      defaultDisposal: pick(prefs, 'defaultDisposal', 'default_disposal') || DEFAULTS.defaultDisposal,
      excludedPaths: normalizePaths(pick(prefs, 'excludedPaths', 'excluded_paths')),
    };
  }

  function fromForm(form) {
    return {
      appearance: APPEARANCE[form && form.appearance] ?? DEFAULTS.appearance,
      reduceMotion: !!(form && form.reduceMotion),
      trayEnabled: !!(form && form.trayEnabled),
      keepLocalStatistics: !!(form && form.keepLocalStatistics),
      ignoreHiddenFiles: !!(form && form.ignoreHiddenFiles),
      quickCleanAgeDays: number(form && form.quickCleanAgeDays, NaN),
      clutterMinimumMb: number(form && form.clutterMinimumMb, NaN),
      clutterMinimumAgeDays: number(form && form.clutterMinimumAgeDays, NaN),
      largeAppGb: number(form && form.largeAppGb, NaN),
      uiScalePercent: number(form && form.uiScalePercent, NaN),
      defaultDisposal: (form && form.defaultDisposal) || DEFAULTS.defaultDisposal,
      excludedPaths: normalizePaths(form && form.excludedPaths),
    };
  }

  function valuesEqual(a, b) {
    if (Array.isArray(a) && Array.isArray(b)) {
      return a.length === b.length && a.every((item, idx) => item === b[idx]);
    }
    return a === b;
  }

  /** Formun kayıtlı tercihten ayrıldığı alanlar (FIELDS girdileri). */
  function changedFields(form, prefs) {
    const now = fromForm(form);
    const saved = fromSaved(prefs);
    return FIELDS.filter((field) => !valuesEqual(now[field.key], saved[field.key]));
  }

  const joinAnd = (items) => (items.length < 2 ? items.join('') : `${items.slice(0, -1).join(', ')} ve ${items[items.length - 1]}`);
  const capitalize = (text) => text.charAt(0).toLocaleUpperCase('tr') + text.slice(1);

  /** Kaydedilmemiş değişiklik notu: neyin hemen uygulandığını ve kaydetmezse ne olacağını söyler. */
  function unsavedNote(changes) {
    if (!changes || changes.length === 0) return '';
    const instant = changes.filter((change) => change.instant);
    const others = changes.length - instant.length;
    let text = `Kaydedilmemiş değişiklik: ${changes.map((change) => change.label).join(', ')}.`;
    if (instant.length) {
      text += ` ${capitalize(joinAnd(instant.map((change) => change.short)))} hemen uygulanır; Ayarları Kaydet'e basmazsanız uygulama yeniden açılınca eski ayarlarına döner.`;
    }
    if (others) {
      text += instant.length
        ? " Diğer değişiklikler Ayarları Kaydet'e basılana kadar uygulanmaz."
        : " Ayarları Kaydet'e basılana kadar uygulanmaz.";
    }
    return text;
  }

  /**
   * Sayısal eşikler: aralık ve cümleler arka uçtaki `BOUNDS` ile aynıdır (`persistence.rs`). Geçersiz
   * değer kelepçelenmez; kaydetme reddedilir ve alan adı + aralık söylenir. `undefined` (kutu yok)
   * denetlenmez.
   */
  const RANGES = [
    { key: 'quickCleanAgeDays', min: 1, max: 3650, message: 'Hızlı temizlik yaşı 1 ile 3650 gün arasında olmalı.' },
    { key: 'clutterMinimumMb', min: 1, max: 10000, message: 'Büyük dosya eşiği 1 ile 10000 MB arasında olmalı.' },
    { key: 'clutterMinimumAgeDays', min: 1, max: 3650, message: 'Eski indirilenler eşiği 1 ile 3650 gün arasında olmalı.' },
    { key: 'largeAppGb', min: 1, max: 512, message: 'Büyük uygulama eşiği 1 ile 512 GB arasında olmalı.' },
  ];

  function validateForm(form) {
    const problems = [];
    RANGES.forEach((range) => {
      const raw = form && form[range.key];
      if (raw === undefined) return;
      const text = String(raw === null ? '' : raw).trim();
      const value = text === '' ? NaN : Number(text);
      if (!Number.isInteger(value) || value < range.min || value > range.max) {
        problems.push({ key: range.key, message: range.message });
      }
    });
    if (form && Array.isArray(form.excludedPaths)) {
      if (form.excludedPaths.length > MAX_EXCLUDED_PATHS) {
        problems.push({ key: 'excludedPaths', message: `En fazla ${MAX_EXCLUDED_PATHS} hariç tutulan yol eklenebilir.` });
      } else {
        for (const item of form.excludedPaths) {
          const check = validateExcludedPath(item);
          if (!check.ok) {
            problems.push({ key: 'excludedPaths', message: check.message });
            break;
          }
        }
      }
    }
    return problems;
  }

  return { changedFields, unsavedNote, validateForm, validateExcludedPath, MAX_EXCLUDED_PATHS };
});
