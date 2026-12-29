/** MacCare ekran modülü (ui/views-apps.js) — window.MacCareUI köprüsü üzerinden çalışır (CSP 'self'). */
(function () {
  'use strict';
  const {
    MODE_TAIL,
    MacCareMotion,
    SECURE_DELETE_NOTE,
    bindRowSelect,
    doneText,
    escapeAttr,
    escapeHtml,
    failText,
    fillDisposalSelect,
    initStatistics,
    invokeTauriDetailed,
    ipcErrorMessage,
    lockBackground,
    readCleanReport,
    renderScanNotice,
    resetScanFlow,
    runScanFlow,
    showInvokeError,
    showResultMotion,
    trapFocus,
    withNotes,
  } = window.MacCareUI;
  const { formatBytes } = window.MacCareFormat;
  const fetchStatisticsDetailed = () => window.MacCareUI.refreshStatistics();

  /**
   * EKRAN 6: Uygulamalar — "Uygulamaları Tara" → liste → Kaldır (kalıntılarla birlikte).
   */
  let installedApps = [];
  let activeAppsFilter = 'all'; // 'all' | 'user' | 'shared'
  // İstemci tarafı sıralama (W2-4): 'size-desc' | 'name-asc' | 'name-desc'
  let activeAppsSort = 'size-desc';
  let appsBusy = false;

  const APPS_FILTER_ACTIVE_CLASS = 'px-3 py-1.5 rounded-lg bg-primary-container font-label-sm text-label-sm uppercase font-bold border border-ink cursor-pointer transition-all';
  const APPS_FILTER_INACTIVE_CLASS = 'px-3 py-1.5 rounded-lg bg-surface-container-lowest font-label-sm text-label-sm uppercase font-bold border border-ink/30 hover:bg-canvas-soft cursor-pointer transition-all';

  /**
   * Kurulum konumu: backend `source` alanı ("Shared" = /Applications, "User" = ~/Applications);
   * eski yükler için yol önekine düşer.
   */
  function appSource(app) {
    const s = app.source;
    if (s === 'Shared' || s === 'User') return s;
    return (app.path || '').startsWith('/Applications/') ? 'Shared' : 'User';
  }

  /**
   * Kaldırma ayrıntı modalı. Açılınca odak "Kaldır"a gider; ESC, zemin tıklaması ve
   * "Vazgeç" iptal sayılır; kapanınca odak tetikleyen düğmeye döner.
   * Sonuç: null (iptal) | { withLeftovers }.
   */
  function showLeftoverModal(app, leftovers, triggerButton) {
    const modal = document.getElementById('appLeftoverModal');
    const toggle = document.getElementById('appLeftoverToggle');
    const confirmBtn = document.getElementById('appLeftoverConfirm');
    const cancelBtn = document.getElementById('appLeftoverCancel');
    if (!modal || !toggle || !confirmBtn || !cancelBtn) return Promise.resolve(null);
    const appSize = formatBytes(app.sizeBytes ?? app.size_bytes ?? 0);
    document.getElementById('appLeftoverTitle').textContent = `${app.name} kaldırılsın mı?`;
    // Özet biçimden bağımsız; biçime özel kuyruk MODE_TAIL'den, kalıcı uyarı #appLeftoverIrreversible'dan.
    let summary;
    if (leftovers.items.length) summary = `Uygulama (${appSize}) ve ${leftovers.items.length} kalıntı (${formatBytes(leftovers.totalBytes)}) bulundu.`;
    else summary = `Uygulama (${appSize}) temizlenecek. Kalıntı bulunamadı.`;
    // Taramanın uyarıları (ör. aynı kimlikli başka kopya kurulu) silmeden önce görünür.
    if (leftovers.issues?.length) summary = [summary, ...leftovers.issues].join(' ');
    toggle.checked = true;
    const disposalSelect = document.getElementById('appLeftoverDisposal');
    const irreversible = document.getElementById('appLeftoverIrreversible');
    const secureNote = document.getElementById('appLeftoverSecureNote');
    const card = document.getElementById('appLeftoverCard');
    // Ana onay penceresindeki aynı not: güvenli silmede SSD/APFS'te tam yok etme garanti edilmez.
    if (secureNote) secureNote.textContent = SECURE_DELETE_NOTE;
    // Onay penceresiyle aynı kural: kalıcı biçimde kırmızı + "geri alınamaz"; Çöp Sepeti'nde eski görünüm.
    const applyTone = () => {
      const mode = disposalSelect ? disposalSelect.value : 'Trash';
      const danger = mode !== 'Trash';
      document.getElementById('appLeftoverSummary').textContent = [summary, MODE_TAIL[mode]].filter(Boolean).join(' ');
      if (irreversible) irreversible.hidden = !danger;
      if (secureNote) secureNote.hidden = mode !== 'SecureDelete';
      // Görünen uyarılar pencerenin tanımına dahil: ekran okuyucu açılışta hepsini okur.
      const described = ['appLeftoverSummary'];
      if (irreversible && !irreversible.hidden) described.push('appLeftoverIrreversible');
      if (secureNote && !secureNote.hidden) described.push('appLeftoverSecureNote');
      modal.setAttribute('aria-describedby', described.join(' '));
      confirmBtn.textContent = danger ? 'Kalıcı Olarak Kaldır' : 'Kaldır';
      confirmBtn.classList.toggle('bg-error', danger);
      confirmBtn.classList.toggle('text-on-primary', danger);
      confirmBtn.classList.toggle('bg-primary-container', !danger);
      confirmBtn.classList.toggle('text-on-surface', !danger);
      card?.classList.toggle('border-error', danger);
      card?.classList.toggle('border-ink', !danger);
    };
    if (disposalSelect) {
      fillDisposalSelect(disposalSelect);
      disposalSelect.onchange = applyTone;
    }
    applyTone();
    document.getElementById('appLeftoverToggleRow').hidden = leftovers.items.length === 0;
    const list = document.getElementById('appLeftoverList');
    list.hidden = leftovers.items.length === 0;
    list.innerHTML = leftovers.items
      .map((item) => `<li class="flex justify-between gap-3"><span class="truncate" title="${escapeAttr(item.path)}"><b>${escapeHtml(item.category)}</b> · ${escapeHtml(item.path)}</span><span class="shrink-0">${formatBytes(item.sizeBytes)}</span></li>`)
      .join('');
    modal.hidden = false;
    lockBackground(true);
    // Yıkıcı pencere: tek Enter hiçbir şey silmesin.
    cancelBtn.focus();

    return new Promise((resolve) => {
      const done = (value) => {
        modal.hidden = true;
        lockBackground(false);
        modal.removeEventListener('keydown', onKey);
        modal.removeEventListener('click', onBackdrop);
        confirmBtn.onclick = null;
        cancelBtn.onclick = null;
        triggerButton?.focus();
        resolve(value);
      };
      const onKey = (event) => {
        if (event.key === 'Escape') {
          event.preventDefault();
          done(null);
        } else {
          trapFocus(modal, event);
        }
      };
      const onBackdrop = (event) => { if (event.target === modal) done(null); };
      modal.addEventListener('keydown', onKey);
      modal.addEventListener('click', onBackdrop);
      confirmBtn.onclick = () => done({
        withLeftovers: toggle.checked && leftovers.items.length > 0,
        mode: disposalSelect ? disposalSelect.value : 'Trash',
      });
      cancelBtn.onclick = () => done(null);
    });
  }

  async function uninstallWithLeftovers(app, triggerButton, renderAppsList) {
    const scan = await invokeTauriDetailed('scan_app_leftovers', { appPath: app.path });
    if (!scan.ok) {
      showInvokeError(triggerButton, scan);
      return;
    }
    const data = scan.data;
    if (!Number.isSafeInteger(data?.stateId) || data.stateId <= 0
        || !Number.isSafeInteger(data.totalBytes) || data.totalBytes < 0
        || !Array.isArray(data.issues) || !data.issues.every((issue) => typeof issue === 'string')
        || !Array.isArray(data.items) || !data.items.every((item, index) => item?.index === index
          && typeof item.category === 'string' && typeof item.path === 'string' && item.path.startsWith('~/')
          && Number.isSafeInteger(item.sizeBytes) && item.sizeBytes >= 0)) {
      showResultMotion(triggerButton, false, 'Kaldırma önizlemesi doğrulanamadı. Yeniden tarayın.');
      return;
    }
    const leftovers = { stateId: scan.data.stateId, items: scan.data.items, totalBytes: scan.data.totalBytes || 0, issues: scan.data.issues || [] };
    const confirmed = await showLeftoverModal(app, leftovers, triggerButton);
    if (!confirmed) return;

    const { mode } = confirmed;
    MacCareMotion.setButtonBusy(triggerButton, true, 'Kaldırılıyor…');
    triggerButton.disabled = true;
    const removed = await invokeTauriDetailed('uninstall_apps', { selection: [app.path], mode });
    const report = removed.ok ? readCleanReport(removed.data || {}) : null;
    if (!report || report.moved === 0) {
      triggerButton.disabled = false;
      MacCareMotion.setButtonBusy(triggerButton, false);
      // Uygulama yerinde kaldı: backend kalıntı temizliğini zaten reddeder, çağrı yapılmaz.
      if (!removed.ok) showInvokeError(triggerButton, removed);
      else showResultMotion(triggerButton, false, `Uygulama kaldırılamadı: ${report.issues[0] || 'bilinmiyor'}`);
      return;
    }

    let extra = { moved: 0, freed: 0, failed: 0, issues: [], notes: [] };
    let leftoverError = null;
    if (confirmed.withLeftovers) {
      const cleaned = await invokeTauriDetailed('clean_app_leftovers', {
        stateId: leftovers.stateId,
        indexes: leftovers.items.map((item) => item.index),
        mode,
      });
      if (cleaned.ok) extra = readCleanReport(cleaned.data || {});
      else leftoverError = cleaned.reason === 'backend' ? ipcErrorMessage(cleaned.error) : 'Bu eylem yalnız MacCare penceresinde çalışır';
    }

    const appRow = triggerButton.closest('[data-app-row]');
    await MacCareMotion.applyOperationMotion('clean', triggerButton, {
      cards: appRow ? [appRow] : [],
      trashTarget: '#appsRescanBtn',
      successLabel: mode === 'Trash' ? 'Taşındı ✓' : 'Silindi ✓'
    });
    installedApps = installedApps.filter((a) => a.path !== app.path);
    renderAppsList();
    // Satır kaldırıldı: geri bildirim ve odak kalıcı bir öğeye bağlanır.
    const anchor = document.getElementById('appsRescanBtn');
    document.querySelector('#view-uygulamalar [data-scan-results] h2')?.focus();
    const freed = report.freed + extra.freed;
    const notes = [...report.notes, ...extra.notes];
    if (leftoverError || extra.failed > 0) {
      showResultMotion(anchor, false, withNotes(leftoverError
        ? `${app.name} ${doneText(mode)}, kalıntılar ${failText(mode)}: ${leftoverError}`
        : `${app.name} ve ${extra.moved} kalıntı ${doneText(mode)}, ${extra.failed} kalıntı ${failText(mode)}. İlk sorun: ${extra.issues[0] || 'bilinmiyor'}`, notes));
    } else {
      showResultMotion(anchor, true, withNotes(extra.moved
        ? `${app.name} ve ${extra.moved} kalıntı (${formatBytes(freed)}) ${doneText(mode)}.`
        : `${app.name} (${formatBytes(freed)}) ${doneText(mode)}.`, notes), { metrics: { items: report.moved + extra.moved, bytes: freed } });
    }
    initStatistics();
    if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
  }

  function initApplicationsControls() {
    // Kalıntı anahtarı zaten satır <label>'ı: toplu anahtar yeterli; yardımcı Enter tuşunu ekler.
    bindRowSelect(document.getElementById('appLeftoverModal'), '#appLeftoverToggleRow', '#appLeftoverToggle');
    const scanBtn = document.getElementById('appsScanBtn');
    const container = document.getElementById('appsListContainer');
    const searchInput = document.getElementById('appSearchInput');
    const filterAllBtn = document.getElementById('appsFilterAll');
    const filterUserBtn = document.getElementById('appsFilterUser');
    const filterSharedBtn = document.getElementById('appsFilterSystem');

    function setCounter(id, value) {
      const el = document.getElementById(id);
      if (el) el.textContent = String(value);
    }

    function syncAppsFilterChips() {
      if (filterAllBtn) filterAllBtn.className = activeAppsFilter === 'all' ? APPS_FILTER_ACTIVE_CLASS : APPS_FILTER_INACTIVE_CLASS;
      if (filterUserBtn) filterUserBtn.className = activeAppsFilter === 'user' ? APPS_FILTER_ACTIVE_CLASS : APPS_FILTER_INACTIVE_CLASS;
      if (filterSharedBtn) filterSharedBtn.className = activeAppsFilter === 'shared' ? APPS_FILTER_ACTIVE_CLASS : APPS_FILTER_INACTIVE_CLASS;
      [[filterAllBtn, 'all'], [filterUserBtn, 'user'], [filterSharedBtn, 'shared']].forEach(([btn, key]) => btn?.setAttribute('aria-pressed', String(activeAppsFilter === key)));
    }

    function setAppsFilter(filter) {
      activeAppsFilter = filter;
      syncAppsFilterChips();
      renderAppsList();
    }

    function renderAppsList() {
      if (!container) return;
      const query = (searchInput?.value || '').trim().toLowerCase();
      const sharedCount = installedApps.filter((a) => appSource(a) === 'Shared').length;
      setCounter('appsCountAll', installedApps.length);
      setCounter('appsCountUser', installedApps.length - sharedCount);
      setCounter('appsCountSystem', sharedCount);

      const filtered = installedApps.filter((a) => {
        if (activeAppsFilter === 'user' && appSource(a) !== 'User') return false;
        if (activeAppsFilter === 'shared' && appSource(a) !== 'Shared') return false;
        return !query || (a.name || '').toLowerCase().includes(query) || (a.path || '').toLowerCase().includes(query);
      });
      // Sıralama (W2-4): arama + konum filtresiyle birleşir; tarama/IPC yok.
      const sorted = filtered.slice().sort((a, b) => {
        if (activeAppsSort === 'name-asc' || activeAppsSort === 'name-desc') {
          const cmp = String(a.name || '').localeCompare(String(b.name || ''), 'tr');
          return activeAppsSort === 'name-asc' ? cmp : -cmp;
        }
        return (b.sizeBytes ?? b.size_bytes ?? 0) - (a.sizeBytes ?? a.size_bytes ?? 0);
      });

      if (sorted.length === 0) {
        container.innerHTML = `<div id="appsEmptyState" class="p-6 rounded-xl bg-canvas border border-ink/20 text-center font-body-sm text-body-sm text-on-surface-variant">${installedApps.length ? 'Bu filtreyle eşleşen uygulama yok.' : 'Uygulama bulunamadı.'}</div>`;
        return;
      }

      container.innerHTML = sorted.map((app) => {
        const shared = appSource(app) === 'Shared';
        const size = formatBytes(app.sizeBytes ?? app.size_bytes ?? 0);
        return `
          <div data-app-row class="flex flex-wrap items-center justify-between gap-y-2 p-3.5 rounded-xl bg-canvas border-2 border-ink shadow-[1px_1px_0px_var(--c-shadow)]">
            <div class="flex items-center gap-3 min-w-[12rem] flex-1 pr-2">
              <span class="material-symbols-outlined text-secondary text-[28px] shrink-0" aria-hidden="true">apps</span>
              <div class="truncate">
                <span class="font-label-lg text-label-lg text-on-surface font-bold block truncate" title="${escapeAttr(app.name)}">${escapeHtml(app.name)}</span>
                <span class="font-body-sm text-body-sm text-on-surface-variant flex items-baseline gap-1.5 min-w-0"><span class="truncate" title="${escapeAttr(app.path)}">${escapeHtml(app.path)}</span><span class="shrink-0 whitespace-nowrap">· Paket: ${size}</span></span>
              </div>
            </div>
            <div class="flex items-center gap-2 shrink-0">
              ${app.large ? '<span class="px-2.5 py-1 rounded-lg bg-surface-container-high text-on-surface font-label-sm text-label-sm uppercase font-bold border border-ink/30 whitespace-nowrap" title="Ayarlar\'daki büyük uygulama eşiğine ulaşıyor">Büyük</span>' : ''}
              <span class="px-2.5 py-1 rounded-lg ${shared ? 'bg-surface-container-high text-on-surface' : 'bg-secondary-fixed text-on-surface'} font-label-sm text-label-sm uppercase font-bold border border-ink/30">${shared ? 'Uygulamalar klasörü' : 'Kişisel'}</span>
              <button type="button" data-app-reset data-path="${escapeAttr(app.path)}" aria-label="${escapeAttr(app.name)} için sıfırlama önizlemesi" class="px-4 py-1.5 rounded-lg bg-surface-container-lowest border-2 border-ink font-label-md text-label-md cursor-pointer">Sıfırla</button>
              <button type="button" class="app-uninstall-btn flex items-center gap-1 px-4 py-1.5 rounded-lg bg-surface-container-lowest text-primary border-2 border-ink shadow-[2px_2px_0px_var(--c-shadow)] font-label-md text-label-md uppercase font-bold hover:bg-error-container cursor-pointer" data-path="${escapeAttr(app.path)}" aria-label="${escapeAttr(app.name)} uygulamasını kaldır">
                <span class="material-symbols-outlined text-[16px]" aria-hidden="true">delete</span>
                <span>Kaldır</span>
              </button>
            </div>
          </div>
        `;
      }).join('');
    }

    const guarded = (fn) => async (event) => {
      if (appsBusy) return;
      appsBusy = true;
      try {
        await fn(event);
      } finally {
        appsBusy = false;
      }
    };

    scanBtn?.addEventListener('click', guarded(async () => {
      scanBtn.disabled = true;
      try {
        const res = await runScanFlow('view-uygulamalar', () => invokeTauriDetailed('scan_apps'));
        if (!res || !res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }
        installedApps = Array.isArray(res.data?.apps) ? res.data.apps : [];
        renderScanNotice('appsNotice', res.data?.issues);
        activeAppsFilter = 'all';
        syncAppsFilterChips();
        renderAppsList();
        const appsHeroTitle = document.querySelector('#view-uygulamalar h1');
        if (appsHeroTitle) MacCareMotion.applyStampEffect(appsHeroTitle, 'LİSTELENDİ');
      } finally {
        scanBtn.disabled = false;
      }
    }));
    document.getElementById('appsRescanBtn')?.addEventListener('click', guarded(() => resetScanFlow('view-uygulamalar')));

    // Kaldır düğmeleri: liste her çizimde yenilenir, dinleyici bir kez bağlanır.
    container?.addEventListener('click', guarded(async (event) => {
      const btn = event.target.closest('.app-uninstall-btn');
      if (!btn) return;
      const app = installedApps.find((a) => a.path === btn.dataset.path);
      if (app) await uninstallWithLeftovers(app, btn, renderAppsList);
    }));

    filterAllBtn?.addEventListener('click', () => setAppsFilter('all'));
    filterUserBtn?.addEventListener('click', () => setAppsFilter('user'));
    filterSharedBtn?.addEventListener('click', () => setAppsFilter('shared'));
    syncAppsFilterChips();
    searchInput?.addEventListener('input', renderAppsList);
    const sortSelect = document.getElementById('appsSortSelect');
    sortSelect?.addEventListener('change', () => {
      activeAppsSort = sortSelect.value || 'size-desc';
      renderAppsList();
    });
  }

  window.addEventListener('DOMContentLoaded', () => { initApplicationsControls(); });
})();
