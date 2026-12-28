/** MacCare ekran modülü (ui/views-browser.js) — window.MacCareUI köprüsü üzerinden çalışır (CSP 'self'). */
(function () {
  'use strict';
  const {
    MacCareMotion,
    bindRowSelect,
    bindSelectAll,
    busyText,
    doneText,
    failText,
    initStatistics,
    invokeTauriDetailed,
    readCleanReport,
    renderScanNotice,
    resetScanFlow,
    runScanFlow,
    showConfirmModal,
    showInvokeError,
    showResultMotion,
    syncChipGroupActive,
    withNotes,
  } = window.MacCareUI;
  const { formatBytes } = window.MacCareFormat;
  const fetchStatisticsDetailed = () => window.MacCareUI.refreshStatistics();

  /**
   * EKRAN 3: Tarayıcı Temizliği interactive controls (view-tarayici-temizligi)
   */
  let lastScannedBrowserEntries = [];
  // Ekran-yerel görünürlük filtreleri (W2-6): tarama/temizlik sözleşmelerine dokunmaz
  let activeBrowserFilter = 'all'; // 'all' | 'Safari' | 'Chrome' | 'Firefox'
  let activeBrowserCategory = null; // null | kartlardaki data-category değerleri

  /** Kartta okunan satır etiketi: onay penceresi aynı adı kullanır (genel kategori adı yok). */
  function browserRowLabel(browser, category) {
    const box = document.querySelector(`input[type="checkbox"][data-browser="${browser}"][data-category="${category}"]`);
    return box?.closest('label')?.querySelector('span')?.textContent.trim() || category;
  }

  const ALL_BROWSERS = ['Safari', 'Chrome', 'Firefox', 'Arc', 'Brave', 'Edge', 'Vivaldi'];
  const OPTIONAL_BROWSERS = new Set(['Arc', 'Brave', 'Edge', 'Vivaldi']);
  const BROWSER_CARDS = [
    { id: 'browserSafariCard', badgeId: 'safariTotalBadge', browser: 'Safari' },
    { id: 'browserChromeCard', badgeId: 'chromeTotalBadge', browser: 'Chrome' },
    { id: 'browserFirefoxCard', badgeId: 'firefoxTotalBadge', browser: 'Firefox' },
    { id: 'browserArcCard', badgeId: 'arcTotalBadge', browser: 'Arc' },
    { id: 'browserBraveCard', badgeId: 'braveTotalBadge', browser: 'Brave' },
    { id: 'browserEdgeCard', badgeId: 'edgeTotalBadge', browser: 'Edge' },
    { id: 'browserVivaldiCard', badgeId: 'vivaldiTotalBadge', browser: 'Vivaldi' },
  ];

  function initBrowserControls() {
    const scanBtn = document.getElementById('browserScanBtn');
    const cleanBtn = document.getElementById('browserCleanBtn');
    const presentBrowsers = new Set();

    /**
     * Tarayıcı + kategori çiplerinin görünürlük etkisi (W2-6 + Faz 4B):
     * - Tarayıcı çipi: seçili olmayan kart soluklaşır (opacity-40), seçili
     *   kart nane (mint) ring ile vurgulanır; 'all' → hiçbir efekt yok.
     * - Modern tarayıcı kartları (Arc/Brave/Edge/Vivaldi) taramada veri bulunmadıysa
     *   'all' görünümünde gizlenir; ilgili çipe tıklanınca görünür olur.
     * - Kategori çipi: kartlardaki data-category etiketli satırlar (label)
     *   seçili kategori dışında gizlenir; null → tümü görünür.
     */
    function applyBrowserVisibilityFilters() {
      const hasBrowserPick = activeBrowserFilter !== 'all';
      BROWSER_CARDS.forEach(({ id, browser }) => {
        const card = document.getElementById(id);
        if (!card) return;
        const isOptional = OPTIONAL_BROWSERS.has(browser);
        const shouldShow = !isOptional || presentBrowsers.has(browser) || activeBrowserFilter === browser;
        card.classList.toggle('hidden', !shouldShow);
        const selected = !hasBrowserPick || activeBrowserFilter === browser;
        card.classList.toggle('opacity-40', hasBrowserPick && !selected);
        card.classList.toggle('ring-2', hasBrowserPick && selected);
        card.classList.toggle('ring-[#4ECDC4]', hasBrowserPick && selected);
      });

      document.querySelectorAll('#view-tarayici-temizligi input[data-category]').forEach((input) => {
        const row = input.closest('label');
        if (!row) return;
        const rowCategory = input.getAttribute('data-category');
        const visible = !activeBrowserCategory || rowCategory === activeBrowserCategory;
        row.classList.toggle('hidden', !visible);
      });
      updateBrowserSelection();
    }

    // Tarayıcı filtresi çipleri (A-W1 markup'ı yoksa liste boş → sessiz kapalı)
    const browserChips = Array.from(document.querySelectorAll('#browserFilterChips [data-browser]'));
    browserChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        activeBrowserFilter = chip.getAttribute('data-browser') || 'all';
        syncChipGroupActive(browserChips, (c) => (c.getAttribute('data-browser') || 'all') === activeBrowserFilter);
        applyBrowserVisibilityFilters();
      });
    });

    // Kategori filtresi çipleri: aktif kategoriye tekrar tıklamak filtreyi kaldırır
    const browserCatChips = Array.from(document.querySelectorAll('#browserCategoryFilter [data-category]'));
    browserCatChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        const value = chip.getAttribute('data-category') || '';
        activeBrowserCategory = value === 'all' ? null : (activeBrowserCategory === value ? null : value);
        syncChipGroupActive(browserCatChips, (c) => {
          const chipValue = c.getAttribute('data-category') || '';
          return chipValue === 'all' ? activeBrowserCategory === null : chipValue === activeBrowserCategory;
        });
        applyBrowserVisibilityFilters();
      });
    });

    let browserBusy = false;
    const browserBoxes = () => Array.from(document.querySelectorAll('#view-tarayici-temizligi input[type="checkbox"][data-browser][data-category]'));

    // Toplu seçim yalnız temizleme kutuları (önbellek, geçmiş): çerez kutusu, kilitli (açık
    // tarayıcı), boş ve filtreyle gizlenen satırlar dışarıda kalır. Yer imleriyle aynı dosyada olan
    // Firefox geçmişi (`places.sqlite`) toplu seçime girmez: yer imi kaybı yalnız elle seçilir.
    function browserSelectableBoxes() {
      return browserBoxes().filter((cb) => ['Cache', 'History'].includes(cb.dataset.category)
        && cb.dataset.bookmarks !== '1'
        && !cb.disabled && cb.dataset.locked !== '1' && !cb.closest('.hidden'));
    }
    const refreshBrowserSelectAll = bindSelectAll('browserSelectAllBtn', browserSelectableBoxes);

    function updateBrowserSelection() {
      refreshBrowserSelectAll();
      if (cleanBtn) cleanBtn.disabled = browserBusy || !browserBoxes().some((cb) => cb.checked);
    }

    function setBrowserBusy(busy) {
      browserBusy = busy;
      [scanBtn, document.getElementById('browserRescanBtn')].forEach((el) => { if (el) el.disabled = busy; });
      browserBoxes().forEach((cb) => { cb.disabled = busy || cb.dataset.empty === '1'; });
      updateBrowserSelection();
    }

    /** Tarama sonucunu kartlara yazar (tarama ve temizlik sonrası tazeleme ortak). */
    function renderBrowserResults(entries) {
      lastScannedBrowserEntries = entries;
      const totals = Object.fromEntries(ALL_BROWSERS.map((b) => [b, { bytes: 0, count: 0 }]));
      presentBrowsers.clear();
      const categoryMap = {};
      entries.forEach((e) => {
        const size = e.sizeBytes ?? e.size_bytes ?? 0;
        if (totals[e.browser]) {
          totals[e.browser].bytes += size;
          totals[e.browser].count += 1;
          presentBrowsers.add(e.browser);
        }
        const key = `${e.browser}:${e.category}`;
        if (!categoryMap[key]) categoryMap[key] = { bytes: 0, count: 0, locked: false };
        categoryMap[key].bytes += size;
        categoryMap[key].count += 1;
        if (e.lockedHint ?? e.locked_hint) categoryMap[key].locked = true;
      });
      BROWSER_CARDS.forEach(({ badgeId, browser }) => {
        const badge = document.getElementById(badgeId);
        if (badge) badge.textContent = `${formatBytes(totals[browser].bytes)} (${totals[browser].count} dosya)`;
      });
      document.querySelectorAll('.browser-size-label').forEach((el) => {
        const data = categoryMap[`${el.getAttribute('data-browser')}:${el.getAttribute('data-category')}`];
        el.textContent = data ? `${formatBytes(data.bytes)} (${data.count})` : '0 B';
      });
      document.querySelectorAll('.browser-locked-badge').forEach((el) => {
        const data = categoryMap[`${el.getAttribute('data-browser')}:${el.getAttribute('data-category')}`];
        el.classList.toggle('hidden', !(data && data.locked));
      });
      // Boş kategori seçilemez; açık tarayıcının kilitli dosyaları varsayılan olarak seçilmez.
      browserBoxes().forEach((cb) => {
        const data = categoryMap[`${cb.getAttribute('data-browser')}:${cb.getAttribute('data-category')}`];
        cb.dataset.empty = data ? '0' : '1';
        cb.dataset.locked = data && data.locked ? '1' : '0';
        cb.disabled = browserBusy || !data;
        if (!data || data.locked) cb.checked = false;
      });
      const totalBytes = entries.reduce((acc, e) => acc + (e.sizeBytes ?? e.size_bytes ?? 0), 0);
      const summary = document.getElementById('browserScanSummary');
      if (summary) {
        summary.textContent = entries.length === 0
          ? 'Temizlenecek tarayıcı verisi bulunamadı: tarayıcı kurulu olmayabilir ya da veri zaten temiz. Başka bir yeri incelemek için Disk Haritası\'nı kullanabilirsiniz.'
          : `${entries.length.toLocaleString('tr-TR')} dosya · ${formatBytes(totalBytes)}`;
      }
      applyBrowserVisibilityFilters();
    }

    window.addEventListener('maccare:excluded-paths-changed', () => {
      if (!browserBusy && !lastScannedBrowserEntries.length) return;
      renderBrowserResults([]); resetScanFlow('view-tarayici-temizligi', {focus:false});
    });
    window.addEventListener('maccare:show-browser-review', (e) => {
      const scan = e.detail;
      if (browserBusy || !Array.isArray(scan?.entries)) return;
      renderBrowserResults(scan.entries);
      browserBoxes().forEach(cb => { cb.checked = false; });
      updateBrowserSelection();
      renderScanNotice('browserNotice', scan.issues);
      window.MacCareUI.showReviewPane('view-tarayici-temizligi');
      e.preventDefault();
    });

    browserBoxes().forEach((cb) => cb.addEventListener('change', updateBrowserSelection));
    // Satırlar zaten <label>: dokunuş yereldir; yardımcı Enter tuşunu ekler.
    bindRowSelect(document.getElementById('view-tarayici-temizligi'), 'label', 'input[data-browser][data-category]');

    scanBtn?.addEventListener('click', async () => {
      if (browserBusy) return;
      setBrowserBusy(true);
      try {
        const signal = window.MacCareUI.exclusionSignal();
        const res = await runScanFlow('view-tarayici-temizligi', () => invokeTauriDetailed('scan_browser'));
        if (signal.aborted) { resetScanFlow('view-tarayici-temizligi', {focus:false}); return; }
        if (!res || !res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }
        renderBrowserResults(Array.isArray(res.data?.entries) ? res.data.entries : []);
        renderScanNotice('browserNotice', res.data?.issues);
        const browserHeroTitle = document.querySelector('#view-tarayici-temizligi h1');
        if (browserHeroTitle) MacCareMotion.applyStampEffect(browserHeroTitle, 'İNCELENDİ');
      } finally {
        setBrowserBusy(false);
      }
    });

    document.getElementById('browserRescanBtn')?.addEventListener('click', () => {
      if (!browserBusy) resetScanFlow('view-tarayici-temizligi');
    });

    cleanBtn?.addEventListener('click', async () => {
      if (browserBusy) return;
      const signal = window.MacCareUI.exclusionSignal();
      const selectedFilters = browserBoxes()
        .filter((cb) => cb.checked)
        .map((cb) => ({ browser: cb.getAttribute('data-browser'), category: cb.getAttribute('data-category') }));
      if (selectedFilters.length === 0) return;
      // Seçim, ekranda gösterilen son taramanın dosyalarıdır (onay modal'ından önce kurulur).
      const selection = lastScannedBrowserEntries
        .filter((entry) => selectedFilters.some((f) => f.browser === entry.browser && f.category === entry.category))
        .map((entry) => ({ browser: entry.browser, profile: entry.profile, category: entry.category, path: entry.path }));
      if (selection.length === 0) {
        showResultMotion(cleanBtn, false, 'Seçilen kategorilerde taşınacak dosya bulunamadı.');
        return;
      }

      let warningText = null;
      const bookmarkWarning = selectedFilters.some((f) => f.browser === 'Firefox' && f.category === 'History')
        ? 'Uyarı: Firefox geçmişi ve yer imleri aynı dosyada tutulur; yer imleriniz de bu işlemle birlikte gider.'
        : null;
      if (selectedFilters.some((f) => f.category === 'Cookies')) {
        const prefsRes = await invokeTauriDetailed('get_preferences');
        if (prefsRes.ok && prefsRes.data) {
          const list = prefsRes.data.protectedCookieDomains ?? prefsRes.data.protected_cookie_domains ?? [];
          const protectedCount = Array.isArray(list) ? list.length : 0;
          warningText = `Uyarı: çerez temizliği seçilen tarayıcının TÜM çerez dosyasını kapsar; koruma listeniz ${protectedCount} etki alanı varsa bu işlemde uygulanamaz.`;
        } else {
          // Koruma listesi okunamadı: sayı uydurmak yerine kapsam uyarısı verilir.
          warningText = 'Uyarı: çerez temizliği seçilen tarayıcının TÜM çerez dosyasını kapsar; koruma listesi okunamadığı için bu işlemde uygulanamaz.';
        }
      }

      if (signal.aborted) return;
      const confirmed = await showConfirmModal({ signal,
        title: 'Seçilen tarayıcı verileri temizlensin mi?',
        description: `Seçili tarayıcı verileri (${selection.length} dosya) temizlenecek. Tarayıcıyı kapatmanız önerilir.`,
        warningText: [warningText, bookmarkWarning].filter(Boolean).join(' ') || null,
        // Onay, gerçekten taşınacak dosyaları tarayıcı/kategori bazında sayar.
        details: Object.values(selection.reduce((groups, item) => {
          const key = `${item.browser} · ${browserRowLabel(item.browser, item.category)}`;
          const entry = lastScannedBrowserEntries.find((e) => e.path === item.path);
          groups[key] = groups[key] || { key, count: 0, bytes: 0 };
          groups[key].count += 1;
          groups[key].bytes += entry ? (entry.sizeBytes ?? entry.size_bytes ?? 0) : 0;
          return groups;
        }, {})).map((g) => `${g.key}: ${g.count} dosya (${formatBytes(g.bytes)})`),
        confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
        cancelText: 'Vazgeç',
        disposal: true
      });
      if (!confirmed || signal.aborted) return;
      const mode = confirmed;

      MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
      setBrowserBusy(true);
      let res;
      try {
        res = await invokeTauriDetailed('clean_browser', { selection, mode });
      } finally {
        MacCareMotion.setButtonBusy(cleanBtn, false);
        setBrowserBusy(false);
      }

      if (!res.ok) {
        // Ön kontrol hatası (ör. Tam Disk Erişimi): hiçbir şey taşınmadı, sonuçlar yerinde kalır.
        showInvokeError(cleanBtn, res);
        return;
      }

      // Raporun failedCount/issues alanları dürüstçe yansıtılır.
      const { moved, freed, failed, issues, notes } = readCleanReport(res.data || {});
      const firstIssue = issues[0] || 'bilinmiyor';
      if (failed > 0 && moved === 0) {
        showResultMotion(cleanBtn, false, withNotes(`Hiçbir öğe ${failText(mode)} (${failed} başarısız). İlk sorun: ${firstIssue}`, notes));
      } else if (failed > 0) {
        MacCareMotion.showInlineAlert(cleanBtn, withNotes(`${moved} öğe ${doneText(mode)}, ${failed} öğe ${failText(mode)}. İlk sorun: ${firstIssue}`, notes), 'warning', 6000);
      } else if (moved === 0) {
        showResultMotion(cleanBtn, false, withNotes(`Hiçbir öğe ${failText(mode)}.`, notes));
      } else {
        showResultMotion(cleanBtn, true, withNotes(`Tarayıcı temizliği tamamlandı: ${moved} öğe (${formatBytes(freed)}) ${doneText(mode)}.`, notes), { metrics: { items: moved, bytes: freed } });
      }

      // Tarayıcı taraması durumsuzdur: sonuçlar görünür kalır ve sessizce tazelenir.
      if (signal.aborted) return;
      const postScanRes = await invokeTauriDetailed('scan_browser');
      if (signal.aborted) return;
      if (postScanRes.ok && Array.isArray(postScanRes.data?.entries)) {
        renderBrowserResults(postScanRes.data.entries);
        renderScanNotice('browserNotice', postScanRes.data.issues);
      }
      if (moved > 0) {
        initStatistics();
        if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
      }
    });
  }

  window.addEventListener('DOMContentLoaded', () => { initBrowserControls(); });
})();
