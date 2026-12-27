/**
 * MacCare yerleşim denetimi — YALNIZ geliştirme doğrulaması; uygulama paketine girmez.
 *
 * IPC taslağından (tools/ui-preview-stub.js) SONRA yüklenir; pencere boyutu `resize_window` ile ayarlanır:
 *   const s = document.createElement('script'); s.src = '/tools/ui-layout-audit.js'; document.head.appendChild(s);
 *   await window.__MC_AUDIT.scanScreens();     // sekiz tarama ekranını sonuç durumuna getirip ölçer
 *   window.__MC_AUDIT.audit('#view-ayarlar');  // tek ekranı ölçer
 *
 * `__MC_AUDIT.targets('#view-x')` etkileşimli öğelerden 24x24 px'in (WCAG 2.5.8) altında kalanları
 * listeler; onay/radyo kutusunun hedefi etiketinin tamamıdır. `scanScreens()` her ekran için
 * `smallTargets` sayısını da verir; `stickyBars()` yapışkan alt çubukların yüksekliğini ölçer.
 *
 * `__MC_AUDIT.fonts('#view-x')` görünen metnin yazı boyutu dağılımını verir (`histogram`: px → öğe
 * sayısı; simge yazı tipi hariç) ve en küçük boyuttaki öğeleri örnekler (`smallest`); SVG metni
 * `svgText` altında ayrı sayılır.
 *
 * `__MC_AUDIT.measure('#view-x')` panelin genişliğini ve en uzun paragraf satırının tahmini
 * karakter sayısını verir (geniş pencerede satır uzunluğu: 45-90 karakter okunaklıdır).
 *
 * Ölçüt: görünüm penceresini aşan öğe (`beyond`), kırpılan metin (`clipped`: overflow gizli ve
 * scrollWidth > clientWidth, bilinçli `truncate` hariç) ve ızgara çocuklarının en dar/geniş kartı
 * (`grids`). Düğme/hap çakışması ve metnin ezilmesi sayıyla çıkmaz: 800x600 ve 1080x800'de bakılır.
 */
(function () {
  'use strict';
  const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
  const describe = (el) => `${el.tagName.toLowerCase()}${el.id ? '#' + el.id : ''} "${(el.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 40)}"`;

  function audit(rootSelector) {
    const root = document.querySelector(rootSelector);
    const viewport = document.documentElement.clientWidth;
    const out = { viewport, beyond: [], clipped: [], grids: [] };
    root.querySelectorAll('*').forEach((el) => {
      if (el.getClientRects().length === 0) return;
      const box = el.getBoundingClientRect();
      if (box.width === 0 || box.height === 0) return;
      // Kırpılmış not (`.maccare-sticky-note`, 1 px) ve simge dışı ölçüm artefaktları sayılmaz.
      if (box.right > viewport + 1 && !el.closest('svg, .maccare-sticky-note')) out.beyond.push({ el: describe(el), right: Math.round(box.right), width: Math.round(box.width) });
      const style = getComputedStyle(el);
      const clips = style.overflowX === 'hidden' || style.textOverflow === 'ellipsis';
      if (clips && el.scrollWidth > el.clientWidth + 1 && !el.classList.contains('truncate') && !el.classList.contains('maccare-sr-only') && !el.classList.contains('maccare-sticky-note')) {
        out.clipped.push({ el: describe(el), scrollWidth: el.scrollWidth, clientWidth: el.clientWidth });
      }
      if (style.display === 'grid' && el.children.length > 1) {
        const widths = [...el.children].filter((c) => c.getClientRects().length).map((c) => Math.round(c.getBoundingClientRect().width));
        if (widths.length) out.grids.push({ el: describe(el).slice(0, 50), columns: style.gridTemplateColumns.split(' ').length, min: Math.min(...widths), max: Math.max(...widths) });
      }
    });
    return out;
  }

  const CONTROLS = 'button, a[href], summary, select, input, textarea, [role="button"], [role="option"], [role="tab"]';

  function targets(rootSelector, minimum = 24) {
    const root = document.querySelector(rootSelector);
    const small = [];
    root.querySelectorAll(CONTROLS).forEach((el) => {
      // Treemap karoları veriye bağlı boyuttadır; aynı işlev liste satırında 24 px'lik hedefle sunulur.
      if (el.getClientRects().length === 0 || el.closest('[hidden], .hidden, .maccare-sr-only, svg')) return;
      const isCheck = el.matches('input[type="checkbox"], input[type="radio"]');
      const label = isCheck ? el.closest('label') || (el.id && document.querySelector(`label[for="${el.id}"]`)) : null;
      const box = (label || el).getBoundingClientRect();
      if (box.width === 0 || box.height === 0) return;
      if (box.width < minimum || box.height < minimum) {
        small.push({ el: describe(el).slice(0, 60), width: Math.round(box.width), height: Math.round(box.height), viaLabel: !!label });
      }
    });
    return small;
  }

  /** Görünen metnin yazı boyutu dağılımı: kendi metin düğümü olan öğeler, simge yazı tipi hariç. */
  function fonts(rootSelector) {
    const root = document.querySelector(rootSelector);
    const histogram = {};
    const svgText = {};
    const byPx = {};
    root.querySelectorAll('*').forEach((el) => {
      if (el.getClientRects().length === 0 || el.closest('[hidden], .hidden, .maccare-sr-only')) return;
      if (el.classList.contains('material-symbols-outlined')) return;
      const own = [...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim());
      if (!own) return;
      const px = Math.round(parseFloat(getComputedStyle(el).fontSize) * 10) / 10;
      const bucket = el.closest('svg') ? svgText : histogram;
      bucket[px] = (bucket[px] || 0) + 1;
      if (!el.closest('svg')) (byPx[px] = byPx[px] || []).push(`${el.tagName.toLowerCase()}.${[...el.classList].filter((c) => /^(font-|text-)/.test(c)).slice(0, 2).join('.')} "${el.textContent.trim().slice(0, 24)}"`);
    });
    const sizes = Object.keys(byPx).map(Number).sort((a, b) => a - b);
    const smallest = sizes.length ? { px: sizes[0], examples: byPx[sizes[0]].slice(0, 6) } : null;
    return { histogram, svgText, smallest };
  }

  /** Panel genişliği ve en uzun paragraf satırı (paragraf yüksekliği / satır yüksekliği → satır sayısı). */
  function measure(rootSelector) {
    const root = document.querySelector(rootSelector);
    const box = root.getBoundingClientRect();
    let longest = { chars: 0, text: '' };
    root.querySelectorAll('p').forEach((p) => {
      if (!p.getClientRects().length || p.closest('[hidden], .hidden, .maccare-sr-only')) return;
      const text = p.textContent.trim();
      if (text.length < 40) return;
      const style = getComputedStyle(p);
      const lineHeight = parseFloat(style.lineHeight) || parseFloat(style.fontSize) * 1.4;
      const lines = Math.max(1, Math.round(p.getBoundingClientRect().height / lineHeight));
      const perLine = Math.round(text.length / lines);
      if (perLine > longest.chars) longest = { chars: perLine, text: text.slice(0, 30) };
    });
    return { paneWidth: Math.round(box.width), paneLeft: Math.round(box.left), viewport: innerWidth, longest };
  }

  /** Yapışkan alt çubukların yüksekliği ve görünür alandaki payı (ekran kaydırılmadan). */
  function stickyBars() {
    return [...document.querySelectorAll('.maccare-sticky-bar')]
      .filter((el) => el.getClientRects().length)
      .map((el) => ({ id: el.id, height: Math.round(el.getBoundingClientRect().height), share: Math.round((100 * el.getBoundingClientRect().height) / innerHeight) }));
  }

  const SCREENS = [
    ['view-genel-bakis', 'Genel Bakış', 'quickScanBtn'],
    ['view-hizli-temizlik', 'Hızlı Temizlik', 'qcScanBtn'],
    ['view-disk-haritasi', 'Disk Haritası', 'dmScanBtn'],
    ['view-tarayici-temizligi', 'Tarayıcı Temizliği', 'browserScanBtn'],
    ['view-cift-dosyalar', 'Çift Dosyalar', 'dupScanBtn'],
    ['view-fotograflar', 'Fotoğraflar', 'photosScanBtn'],
    ['view-uygulamalar', 'Uygulamalar', 'appsScanBtn'],
    ['view-baslangic', 'Başlangıç', 'startupScanBtn'],
  ];

  // Uygulamalar ve Başlangıç taslakta yoktur; DTO şekilleri `src/tauri_commands` kaynağından.
  const EXTRA = {
    scan_apps: () => ({ apps: [
      { name: 'Adobe Photoshop 2025', path: '/Applications/Adobe Photoshop 2025/Adobe Photoshop 2025.app', sizeBytes: 4.2e9, lastModifiedUnixSeconds: 1.7e9, complete: true, source: 'Shared' },
      { name: 'Demo', path: '/Users/demo/Applications/Demo.app', sizeBytes: 5e7, lastModifiedUnixSeconds: 1.7e9, complete: true, source: 'User' }], issues: [] }),
    scan_startup: () => ({ items: [
      { label: 'com.example.helper', path: '/Users/demo/Library/LaunchAgents/com.example.helper.plist', kind: 'LaunchAgent', scope: 'User', runAtLoad: true, keepAlive: false, program: '/Applications/Example.app/Contents/MacOS/helper', enabled: true, toggleable: true },
      { label: 'com.vendor.updater', path: '/Library/LaunchDaemons/com.vendor.updater.plist', kind: 'LaunchDaemon', scope: 'System', runAtLoad: true, keepAlive: true, program: '/Library/PrivilegedHelperTools/updater', enabled: true, toggleable: false }], issues: [] }),
  };

  async function scanScreens() {
    const original = window.__TAURI__.core.invoke;
    window.__TAURI__.core.invoke = async (command, args) => (EXTRA[command] ? EXTRA[command]() : original(command, args));
    if (window.__MC_STUB__) window.__MC_STUB__.setScanMs(100);
    const result = {};
    for (const [paneId, label, buttonId] of SCREENS) {
      [...document.querySelectorAll('nav a, nav button, aside a, aside button')].find((e) => e.textContent.includes(label))?.click();
      await sleep(500);
      const pane = document.getElementById(paneId);
      const results = pane.querySelector('[data-scan-results]');
      if (results && !results.hidden) { pane.querySelector('[id*="escan"],[id*="Rescan"]')?.click(); await sleep(300); }
      document.getElementById(buttonId)?.click();
      for (let i = 0; i < 60 && (pane.querySelector('[data-scan-results]')?.hidden ?? true); i += 1) await sleep(50);
      await sleep(300);
      const a = audit('#' + paneId);
      result[label] = {
        results: !(pane.querySelector('[data-scan-results]')?.hidden ?? true),
        beyond: a.beyond.length, clipped: a.clipped.length,
        clippedEx: a.clipped.slice(0, 2), beyondEx: a.beyond.slice(0, 2),
        grids: a.grids.map((g) => `${g.columns}c/${g.min}px`).join(' '),
        smallTargets: targets('#' + paneId),
        fonts: fonts('#' + paneId),
        layout: measure('#' + paneId),
        bars: stickyBars(),
      };
    }
    window.__TAURI__.core.invoke = original;
    return result;
  }

  window.__MC_AUDIT = { audit, targets, fonts, measure, stickyBars, scanScreens };
})();
