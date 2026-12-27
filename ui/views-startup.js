/** MacCare ekran modülü (ui/views-startup.js) — window.MacCareUI köprüsü üzerinden çalışır (CSP 'self'). */
(function () {
  'use strict';
  const {
    MacCareMotion,
    escapeAttr,
    escapeHtml,
    invokeTauri,
    invokeTauriDetailed,
    resetScanFlow,
    runScanFlow,
    showConfirmModal,
    showInvokeError,
  } = window.MacCareUI;

  /**
   * EKRAN 7: Başlangıç — "Öğeleri Tara" → aç/kapatılabilir LaunchAgent listesi
   * + salt okunur arka plan hizmetleri. Aç/kapatılabilirlik backend'in `toggleable`
   * alanından gelir; arayüz kendi kuralını üretmez. macOS'un /System öğeleri listelenmez.
   */
  let startupItems = [];
  let startupScanIssues = [];
  let startupSearchQuery = '';
  let startupReadonlyWasOpen = null;
  let startupBusy = false;
  const { friendlyStartupName, matchesStartupItem } = window.MacCareStartupLogic;

  function startupStateText(item) {
    if (item.keepAlive) return 'Sürekli çalışır';
    if (item.runAtLoad) return 'Açılışta çalışır';
    return 'Gerektiğinde çalışır';
  }

  /** Anahtarı yerinde boyar (knob kayar, durum metni değişir): liste yeniden kurulmaz, odak kalır. */
  function paintStartupSwitch(button, on) {
    button.classList.toggle('is-on', !!on);
    button.setAttribute('aria-checked', String(!!on));
    const state = button.closest('li')?.querySelector('[data-startup-state]');
    if (state) state.textContent = on ? 'Açık' : 'Kapalı';
  }

  function startupToggleRow(item, index) {
    const name = friendlyStartupName(item.label);
    const on = !!item.enabled;
    return `<li class="flex items-center gap-4 p-4 rounded-2xl border-2 border-ink bg-canvas">
      <span class="flex-1 min-w-0">
        <span class="block truncate font-headline-sm text-headline-sm text-on-surface">${escapeHtml(name)}</span>
        <span class="block truncate font-body-sm text-body-sm text-on-surface-variant" title="${escapeAttr(item.path)}">${escapeHtml(item.label)} · ${startupStateText(item)}</span>
      </span>
      <span data-startup-state class="font-label-sm text-label-sm uppercase font-bold text-on-surface-variant" aria-hidden="true">${on ? 'Açık' : 'Kapalı'}</span>
      <button type="button" role="switch" aria-checked="${on}" aria-label="${escapeAttr(name)} oturum açılışında çalışsın" data-startup-index="${index}"
        class="maccare-switch shrink-0 cursor-pointer ${on ? 'is-on' : ''}"><span class="maccare-switch-knob" aria-hidden="true"></span></button>
    </li>`;
  }

  function renderStartupList() {
    const container = document.getElementById('startupListContainer');
    if (!container) return;
    const active = document.activeElement;
    const focusIndex = active && container.contains(active) ? active.dataset.startupIndex : null;
    const query = startupSearchQuery.trim();
    const clearBtn = document.getElementById('startupSearchClearBtn');
    if (clearBtn) clearBtn.hidden = !query;
    const matches = (item) => matchesStartupItem(item, query);
    const indexed = startupItems.map((item, index) => ({ item, index }));
    const visible = indexed.filter(({ item }) => !String(item.path || '').startsWith('/System/'));
    const toggleable = visible.filter(({ item }) => item.toggleable && matches(item));
    const readonly = visible.filter(({ item }) => !item.toggleable && matches(item));

    const emptyToggleableText = !query
      ? 'Aç/kapatılabilir başlangıç öğesi bulunamadı.'
      : (readonly.length > 0
        ? `Aç/kapatılabilir öğelerde eşleşme yok; aşağıdaki salt okunur arka plan hizmetlerinde ${readonly.length} eşleşme bulundu.`
        : 'Aramayla eşleşen öğe yok.');
    container.innerHTML = toggleable.length
      ? `<ul class="flex flex-col gap-3">${toggleable.map(({ item, index }) => startupToggleRow(item, index)).join('')}</ul>`
      : `<p class="p-4 rounded-xl bg-canvas border border-ink/20 font-body-md text-body-md text-on-surface-variant">${emptyToggleableText}</p>`;
    const badge = document.getElementById('startupCountBadge');
    if (badge) badge.textContent = `${toggleable.length} öğe`;
    const readonlyList = document.getElementById('startupReadonlyList');
    if (readonlyList) {
      readonlyList.innerHTML = readonly.length
        ? readonly
          .map(({ item }) => `<li class="truncate" title="${escapeAttr(item.path)}">${escapeHtml(friendlyStartupName(item.label))} <span class="text-on-surface-variant">· ${escapeHtml(item.label)}</span></li>`)
          .join('')
        : `<li class="text-on-surface-variant">${query ? 'Aramayla eşleşen salt okunur hizmet yok.' : 'Salt okunur arka plan hizmeti bulunamadı.'}</li>`;
    }
    const details = document.getElementById('startupReadonlyDetails');
    if (details) {
      if (query) {
        if (startupReadonlyWasOpen === null) startupReadonlyWasOpen = details.open;
        if (readonly.length > 0) details.open = true;
      } else if (startupReadonlyWasOpen !== null) {
        details.open = startupReadonlyWasOpen;
        startupReadonlyWasOpen = null;
      }
    }
    const summary = document.querySelector('#startupReadonlyDetails summary');
    if (summary) summary.textContent = `Arka plan hizmetleri (salt okunur) — ${readonly.length}`;
    const hidden = startupItems.length - visible.length;
    const hiddenNote = document.getElementById('startupHiddenNote');
    if (hiddenNote) {
      hiddenNote.textContent = hidden ? `macOS'un kendi ${hidden} hizmeti gizlendi.` : '';
      hiddenNote.hidden = !hidden;
    }
    const issuesEl = document.getElementById('startupIssues');
    if (issuesEl) {
      // Kısmi tarama: liste eksiksiz gibi sunulmaz.
      issuesEl.innerHTML = startupScanIssues.length
        ? `<div role="alert" class="p-3.5 rounded-xl bg-tertiary-fixed text-on-surface border-2 border-ink font-body-sm text-body-sm"><strong>${startupScanIssues.length} sorun bildirildi:</strong> ${escapeHtml(startupScanIssues[0])}${startupScanIssues.length > 1 ? ` …ve ${startupScanIssues.length - 1} sorun daha` : ''}</div>`
        : '';
    }
    if (focusIndex !== null && focusIndex !== undefined) {
      container.querySelector(`[data-startup-index="${CSS.escape(focusIndex)}"]`)?.focus();
    }
  }

  async function toggleStartupItem(button) {
    const item = startupItems[Number(button.dataset.startupIndex)];
    if (!item || !item.toggleable) return;
    const label = item.label;
    const next = !item.enabled;
    if (!next) {
      const ok = await showConfirmModal({
        title: `${friendlyStartupName(label)} kapatılsın mı?`,
        description: 'Bir sonraki oturum açılışında başlamaz. İstediğiniz zaman yeniden açabilirsiniz; dosyalara dokunulmaz.',
        details: [label],
        confirmText: 'Kapat',
        cancelText: 'Vazgeç'
      });
      if (!ok) {
        button.focus();
        return;
      }
    }
    // Devre dışı bırakmak odağı gövdeye düşürürdü: anahtar meşgul işaretlenir (aria-busy), tıklamalar `startupBusy` ile yutulur.
    button.setAttribute('aria-busy', 'true');
    startupBusy = true;
    // İyimser boyama: knob hemen kayar; başarısızlıkta geri döner.
    paintStartupSwitch(button, next);
    let result;
    try {
      result = await invokeTauriDetailed('set_startup_item_enabled', { label, enabled: next });
    } finally {
      startupBusy = false;
      button.removeAttribute('aria-busy');
    }
    if (!result.ok) {
      paintStartupSwitch(button, !next);
      showInvokeError(button, result);
      button.focus();
      return;
    }
    const enabled = result.data && typeof result.data.enabled === 'boolean' ? result.data.enabled : next;
    // Aynı etiket birden çok klasörde olabilir; launchctl durumu etikete bağlıdır.
    startupItems.forEach((entry) => { if (entry.label === label) entry.enabled = enabled; });
    document.querySelectorAll('#startupListContainer [role="switch"][data-startup-index]').forEach((other) => {
      const entry = startupItems[Number(other.dataset.startupIndex)];
      if (entry && entry.label === label) paintStartupSwitch(other, entry.enabled);
    });
    button.focus();
  }

  function initStartupControls() {
    const scanBtn = document.getElementById('startupScanBtn');
    const container = document.getElementById('startupListContainer');
    const searchInput = document.getElementById('startupSearchInput');
    const clearBtn = document.getElementById('startupSearchClearBtn');

    const clearSearch = (focusInput) => {
      startupSearchQuery = '';
      if (searchInput) searchInput.value = '';
      renderStartupList();
      if (focusInput && searchInput) searchInput.focus();
    };

    searchInput?.addEventListener('input', () => {
      startupSearchQuery = searchInput.value || '';
      renderStartupList();
    });
    searchInput?.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && (searchInput.value || startupSearchQuery)) {
        event.preventDefault();
        clearSearch(false);
      }
    });
    clearBtn?.addEventListener('click', () => clearSearch(true));

    scanBtn?.addEventListener('click', async () => {
      if (startupBusy) return;
      startupBusy = true;
      scanBtn.disabled = true;
      try {
        const res = await runScanFlow('view-baslangic', () => invokeTauriDetailed('scan_startup'));
        if (!res || !res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }
        const result = res.data || {};
        startupItems = Array.isArray(result.items) ? result.items : [];
        startupScanIssues = Array.isArray(result.issues) ? result.issues : [];
        startupSearchQuery = '';
        startupReadonlyWasOpen = null;
        if (searchInput) searchInput.value = '';
        startupBusy = false;
        renderStartupList();
        const startupHeading = document.querySelector('#view-baslangic h1');
        if (startupHeading) MacCareMotion.applyStampEffect(startupHeading, 'DENETLENDİ');
      } finally {
        startupBusy = false;
        scanBtn.disabled = false;
      }
    });

    document.getElementById('startupRescanBtn')?.addEventListener('click', () => {
      if (startupBusy) return;
      startupSearchQuery = '';
      startupReadonlyWasOpen = null;
      if (searchInput) searchInput.value = '';
      resetScanFlow('view-baslangic');
    });

    // Anahtarlar: liste her çizimde yenilenir, dinleyici bir kez bağlanır.
    // <button role="switch"> Space/Enter ile zaten tıklanır.
    container?.addEventListener('click', (event) => {
      const button = event.target.closest('[role="switch"][data-startup-index]');
      if (button && !startupBusy) toggleStartupItem(button);
    });

    document.getElementById('startupOpenLoginItemsBtn')?.addEventListener('click', async () => {
      await invokeTauri('open_system_settings', { pane: 'loginItems' });
    });
  }

  window.addEventListener('DOMContentLoaded', () => { initStartupControls(); });
})();
