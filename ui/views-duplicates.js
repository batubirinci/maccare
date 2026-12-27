/** MacCare ekran modülü (ui/views-duplicates.js) — window.MacCareUI köprüsü üzerinden çalışır (CSP 'self'). */
(function () {
  'use strict';
  const {
    MacCareMotion,
    bindRowSelect,
    busyText,
    doneText,
    escapeAttr,
    escapeHtml,
    failText,
    initStatistics,
    invokeTauriDetailed,
    ipcErrorMessage,
    readCleanReport,
    resetScanFlow,
    runScanFlow,
    selectAllLabel,
    showConfirmModal,
    showInvokeError,
    showResultMotion,
    syncChipGroupActive,
    withNotes,
  } = window.MacCareUI;
  const { formatBytes } = window.MacCareFormat;
  const fetchStatisticsDetailed = () => window.MacCareUI.refreshStatistics();

  /**
   * EKRAN 4: Çift Dosyalar — kapsam seç → "Kopyaları Bul" → grup kartları → Çöp Sepeti.
   * Tek durum (dupView) ve tek renderer (renderDupResults); kapsam çipleri taramayı başlatmaz.
   */
  const dupView = {
    stateId: null,
    groups: [],
    filter: 'all',
    sort: 'size',
    expanded: new Set(),
    folder: 'Downloads',
    busy: false,
    limit: 100,
  };
  const DUP_ARCHIVE = /\.(zip|rar|7z|tar|gz|bz2|xz|dmg|iso|pkg)$/i;
  // Backend `kind` İngilizce gelir (Document/Image/Audio/Video/Other); Türkçe karşılıklar da kabul edilir.
  const DUP_KIND = { Video: 'video', Image: 'image', Resim: 'image', Document: 'doc', Belge: 'doc', Audio: 'audio', Müzik: 'audio' };
  // tauri.conf.json assetProtocol kapsamı: yalnız bu klasörlerdeki görseller küçük resim olarak yüklenir.
  const DUP_THUMB_SCOPE = /^~\/(Downloads|Pictures|Desktop|Documents)(\/|$)/;

  function dupBaseName(path) {
    return typeof path === 'string' && path ? path.split('/').pop() : '';
  }

  function dupKindOf(file) {
    if (DUP_ARCHIVE.test(file.path)) return 'archive';
    return DUP_KIND[file.kind] || 'other';
  }

  function dupWasted(group) {
    return group.files.reduce((sum, f, i) => sum + (group.remove.has(i) ? f.sizeBytes : 0), 0);
  }

  /** Saklanan dışındaki her kopyanın toplamı: seçimden bağımsız, sabit sıralama/KPI için. */
  function dupPotential(group) {
    return group.files.reduce((sum, f, i) => sum + (i === group.keep ? 0 : f.sizeBytes), 0);
  }

  function dupInitGroups(groups) {
    return groups.map((g, index) => {
      const keep = g.keep ?? 0;
      return { index, files: g.files, keep, recommended: keep, included: true, remove: new Set(g.files.map((_, i) => i).filter((i) => i !== keep)) };
    });
  }

  function dupDate(seconds) {
    if (!seconds) return 'Tarih bilinmiyor';
    return new Date(seconds * 1000).toLocaleDateString('tr-TR', { day: 'numeric', month: 'short', year: 'numeric' });
  }

  function dupIconHtml(kind) {
    const icon = { video: 'movie', image: 'image', archive: 'folder_zip', doc: 'description', audio: 'music_note' }[kind] || 'draft';
    return `<span class="material-symbols-outlined w-12 h-12 shrink-0 grid place-items-center rounded-lg border-2 border-ink" aria-hidden="true">${icon}</span>`;
  }

  function dupThumb(file) {
    const convert = window.__TAURI__?.core?.convertFileSrc;
    const kind = dupKindOf(file);
    if (kind === 'image' && typeof convert === 'function' && DUP_THUMB_SCOPE.test(file.displayFolder || '')) {
      return `<img data-dup-thumb="${kind}" src="${escapeAttr(convert(file.path))}" alt="" loading="lazy" class="w-12 h-12 shrink-0 rounded-lg object-cover border-2 border-ink">`;
    }
    return dupIconHtml(kind);
  }

  const DUP_PAGE = 100;

  function dupVisibleGroups() {
    const sorters = {
      size: (a, b) => dupPotential(b) - dupPotential(a),
      copies: (a, b) => b.files.length - a.files.length,
      name: (a, b) => dupBaseName(a.files[0].path).localeCompare(dupBaseName(b.files[0].path), 'tr'),
    };
    return dupView.groups
      .filter((g) => dupView.filter === 'all' || dupKindOf(g.files[0]) === dupView.filter)
      .sort(sorters[dupView.sort] || sorters.size);
  }

  /** Temizliğe girecek seçimi tek yerde kurar (modal ve çağrı aynı yükü kullanır). */
  function dupSelection() {
    return dupView.groups
      .filter((g) => g.included && g.remove.size > 0)
      .map((g) => ({ groupIndex: g.index, keepIndex: g.keep, removeIndexes: [...g.remove].filter((i) => i !== g.keep) }))
      .filter((s) => s.removeIndexes.length > 0);
  }

  /** Listede görünmeyen ama temizliğe dahil grupların açıklaması ("" = hepsi görünür). */
  function dupHiddenIncludedNote() {
    const counts = (g) => g.included && g.remove.size > 0;
    const filteredOut = dupView.groups.filter((g) => counts(g) && dupView.filter !== 'all' && dupKindOf(g.files[0]) !== dupView.filter).length;
    const beyondLimit = dupVisibleGroups().slice(dupView.limit).filter(counts).length;
    const parts = [];
    if (filteredOut) parts.push(`${filteredOut} grup filtre dışında`);
    if (beyondLimit) parts.push(`${beyondLimit} grup listede görünmüyor`);
    return parts.length ? `${parts.join(', ')}, dahil` : '';
  }

  function renderDupResults() {
    const list = document.getElementById('dupGroupsList');
    if (!list) return;
    // Yeniden çizimde klavye odağı aynı kontrole döner.
    const active = document.activeElement;
    const focusKey = active && list.contains(active)
      ? ['data-toggle', 'data-include', 'data-keep', 'data-remove', 'data-reveal', 'data-more']
        .filter((a) => active.hasAttribute(a))
        .map((a) => `[${a}="${CSS.escape(active.getAttribute(a))}"]${active.dataset.group ? `[data-group="${CSS.escape(active.dataset.group)}"]` : ''}`)[0]
      : null;
    const found = dupView.groups.length > 0;
    // 0 grup: yalnız mesaj + "Yeniden Tara"; filtre, sıralama, seçim, özet ve yapışkan çubuk gizli.
    document.querySelectorAll('#view-cift-dosyalar [data-dup-when-found]').forEach((el) => { el.hidden = !found; });
    const dis = dupView.busy ? ' disabled' : '';

    const groups = dupVisibleGroups();
    if (!found) {
      list.innerHTML = '<p class="p-6 rounded-2xl border-2 border-ink bg-surface-container-lowest font-body-md text-body-md text-on-surface">Kopya bulunamadı. Bu konumda aynı içerikli dosya yok.</p>';
    } else if (groups.length === 0) {
      list.innerHTML = '<p class="p-6 rounded-2xl border-2 border-ink/20 bg-canvas font-body-md text-body-md text-on-surface-variant">Bu türde kopya grubu yok.</p>';
    } else {
      const shown = groups.slice(0, dupView.limit);
      const rest = groups.length - shown.length;
      list.innerHTML = shown.map((g) => {
        const open = dupView.expanded.has(g.index);
        const name = dupBaseName(g.files[0].path);
        const rows = g.files.map((f, i) => {
          const keep = i === g.keep;
          const removing = g.included && g.remove.has(i);
          const role = i === g.recommended ? 'En eski' : 'Kopya';
          const badge = `${role} · ${keep ? 'Saklanacak' : (removing ? 'Temizlenecek' : 'Dokunulmayacak')}`;
          const where = escapeAttr(f.displayFolder || f.path);
          const fileName = dupBaseName(f.path);
          const nameLine = fileName !== name ? `<span class="block truncate font-label-md text-label-md text-on-surface" title="${escapeAttr(f.path)}">${escapeHtml(fileName)}</span>` : '';
          return `<li class="flex flex-wrap items-center gap-3 p-3 rounded-xl border-2 ${keep ? 'border-ink bg-canvas' : 'border-ink/20'}">
            <label class="maccare-target flex items-center gap-2 cursor-pointer"><input type="radio" name="dupKeep${g.index}" data-group="${g.index}" data-keep="${i}" aria-label="${where} konumundaki kopyayı sakla" ${keep ? 'checked' : ''}${dis} class="w-6 h-6 shrink-0 accent-[#4ECDC4] cursor-pointer"> <span class="font-label-md text-label-md uppercase text-on-surface" aria-hidden="true">Bunu sakla</span></label>
            <span class="flex-1 min-w-0" style="min-width:12rem">${nameLine}<span class="block break-words font-body-md text-body-md text-on-surface" title="${escapeAttr(f.path)}">${escapeHtml(f.displayFolder || f.path)}</span><span class="font-body-sm text-body-sm text-on-surface-variant">${escapeHtml(dupDate(f.modifiedUnixSeconds))} · ${formatBytes(f.sizeBytes)}</span></span>
            <span class="px-2 py-0.5 rounded-full border border-ink font-label-sm text-label-sm uppercase ${keep ? 'bg-secondary-fixed text-on-surface' : (removing ? 'bg-tertiary-fixed text-on-surface' : 'text-on-surface-variant')}">${badge}</span>
            ${keep ? '' : `<label class="maccare-target flex items-center gap-2 cursor-pointer"><input type="checkbox" data-group="${g.index}" data-remove="${i}" aria-label="${where} konumundaki kopyayı temizle" ${removing ? 'checked' : ''}${g.included ? dis : ' disabled'} class="w-6 h-6 shrink-0 accent-[#4ECDC4] cursor-pointer"> <span class="font-label-md text-label-md uppercase text-on-surface" aria-hidden="true">Temizle</span></label>`}
            <button type="button" data-reveal="${escapeAttr(f.path)}" aria-label="${where} konumunu Finder'da göster"${dis} class="maccare-target inline-flex items-center font-label-sm text-label-sm uppercase text-secondary hover:underline font-bold cursor-pointer">Finder'da göster</button>
          </li>`;
        }).join('');
        return `<article class="dup-group-item rounded-2xl border-2 border-ink bg-surface-container-lowest shadow-[3px_3px_0px_var(--c-shadow)]">
          <header class="flex items-center gap-3 p-4">
            <input type="checkbox" aria-label="${escapeAttr(name)} grubunu temizliğe dahil et" data-include="${g.index}" ${g.included ? 'checked' : ''}${dis} class="w-6 h-6 shrink-0 accent-[#4ECDC4] cursor-pointer">
            ${dupThumb(g.files[0])}
            <button type="button" data-toggle="${g.index}" aria-expanded="${open}"${open ? ` aria-controls="dupRows${g.index}"` : ''}${dis} class="flex-1 min-w-0 text-left cursor-pointer">
              <span class="block truncate font-headline-sm text-headline-sm text-on-surface" title="${escapeAttr(name)}">${escapeHtml(name)}</span>
              <span class="font-body-sm text-body-sm text-on-surface-variant">${g.files.length} yerde aynı dosya · ${formatBytes(g.included ? dupWasted(g) : 0)} kazanırsınız</span>
            </button>
            <span class="material-symbols-outlined text-on-surface" aria-hidden="true">${open ? 'expand_less' : 'expand_more'}</span>
          </header>
          ${open ? `<div id="dupRows${g.index}" role="radiogroup" aria-label="${escapeAttr(name)}: saklanacak kopyayı seç" class="px-4 pb-4"><ul class="flex flex-col gap-2">${rows}</ul></div>` : ''}
        </article>`;
      }).join('') + (rest > 0
        ? `<button type="button" data-more="1"${dis} class="self-center px-4 py-2 rounded-xl bg-surface-container-lowest text-on-surface border-2 border-ink shadow-[2px_2px_0px_var(--c-shadow)] font-label-lg text-label-lg uppercase cursor-pointer">Daha fazla göster (${rest})</button>`
        : '');
    }
    if (focusKey) list.querySelector(focusKey)?.focus();
    updateDupTotals();
  }

  function updateDupTotals() {
    const included = dupView.groups.filter((g) => g.included && g.remove.size > 0);
    const copies = included.reduce((n, g) => n + g.remove.size, 0);
    const bytes = included.reduce((n, g) => n + dupWasted(g), 0);
    const setText = (id, text) => { const el = document.getElementById(id); if (el) el.textContent = text; };
    setText('dupKpiGroups', `${dupView.groups.length}`);
    setText('dupKpiCopies', `${dupView.groups.reduce((n, g) => n + g.files.length - 1, 0)}`);
    setText('dupKpiReclaim', formatBytes(dupView.groups.reduce((n, g) => n + dupPotential(g), 0)));
    const hidden = dupHiddenIncludedNote();
    setText('dupStickySummary', copies
      ? `${included.length} grup · ${copies} kopya · ${formatBytes(bytes)}${hidden ? ` (${hidden})` : ''}`
      : 'Seçili kopya yok');
    const allBtn = document.getElementById('dupSelectAllBtn');
    if (allBtn) {
      allBtn.textContent = selectAllLabel(dupView.groups.length, dupAllIncluded());
      allBtn.disabled = dupView.busy || dupView.groups.length === 0;
    }
    const cleanBtn = document.getElementById('dupCleanBtn');
    if (cleanBtn) {
      cleanBtn.disabled = dupView.busy || copies === 0;
    }
  }

  // Toplu seçim tüm grupları dahil eder; her grupta "saklanacak" kopya (g.keep) hep dışarıda kalır.
  function dupIncludeAll() {
    dupView.groups.forEach((g) => {
      g.included = true;
      if (g.remove.size === 0) g.remove = new Set(g.files.map((_, i) => i).filter((i) => i !== g.keep));
    });
  }

  function dupAllIncluded() {
    return dupView.groups.length > 0 && dupView.groups.every((g) => g.included && g.remove.size > 0);
  }

  function setDupBusy(busy) {
    dupView.busy = busy;
    ['dupScanBtn', 'dupRescanBtn', 'dupSelectRecommendedBtn', 'dupSelectFolderBtn', 'dupPresetDownloads', 'dupPresetDocuments', 'dupPresetDesktop', 'dupSortSelect'].forEach((id) => {
      const el = document.getElementById(id);
      if (el) el.disabled = busy;
    });
    document.querySelectorAll('#dupTypeFilterChips [data-kind]').forEach((chip) => { chip.disabled = busy; });
    renderDupResults();
  }

  async function runDuplicateScan() {
    const scanBtn = document.getElementById('dupScanBtn');
    const result = await runScanFlow('view-cift-dosyalar', () => invokeTauriDetailed('scan_duplicates', { folder: dupView.folder }));
    if (!result || !result.ok) {
      showInvokeError(scanBtn, result);
      return;
    }
    const data = result.data || {};
    dupView.stateId = data.stateId ?? null;
    dupView.groups = dupInitGroups(Array.isArray(data.groups) ? data.groups : []);
    dupView.limit = DUP_PAGE;
    dupView.expanded = new Set(dupView.groups.slice(0, 1).map((g) => g.index));
    const issues = Array.isArray(data.issues) ? data.issues : [];
    const note = document.getElementById('dupIssuesNote');
    if (note) {
      note.hidden = issues.length === 0;
      note.textContent = `${issues.length} dosya okunamadı ve atlandı.`;
    }
    renderDupResults();
    // Tarama tamamlandı: hero başlığına onay damgası (öteki ekranlarla aynı dil)
    const dupHeroTitle = document.querySelector('#view-cift-dosyalar h1');
    if (dupHeroTitle) MacCareMotion.applyStampEffect(dupHeroTitle, 'TARANDI');
  }

  async function cleanSelectedDuplicates(cleanBtn) {
    // Yük modal'dan önce bir kez kurulur; modal ve çağrı aynı seçimi kullanır.
    const stateId = dupView.stateId;
    const selection = dupSelection();
    if (!stateId || selection.length === 0) return;
    const byIndex = new Map(dupView.groups.map((g) => [g.index, g]));
    const copies = selection.reduce((n, s) => n + s.removeIndexes.length, 0);
    const bytes = selection.reduce((n, s) => n + s.removeIndexes.reduce((m, i) => m + byIndex.get(s.groupIndex).files[i].sizeBytes, 0), 0);
    const details = selection.slice(0, 20).map((s) => `${dupBaseName(byIndex.get(s.groupIndex).files[0].path)} — ${s.removeIndexes.length} kopya`);
    if (selection.length > 20) details.push(`… ve ${selection.length - 20} grup daha`);
    const hidden = dupHiddenIncludedNote();
    const confirmed = await showConfirmModal({
      title: 'Seçilen kopyalar temizlensin mi?',
      description: `${selection.length} gruptan ${copies} kopya (${formatBytes(bytes)}) temizlenecek. Her grupta "Saklanacak" dosyaya dokunulmaz.`,
      warningText: hidden ? `Not: ${hidden}. Bu gruplar da temizliğe dahildir.` : null,
      details,
      confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
      cancelText: 'Vazgeç',
      disposal: true
    });
    if (!confirmed) return;
    const mode = confirmed;

    MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
    setDupBusy(true);
    let res;
    try {
      res = await invokeTauriDetailed('clean_duplicates', { stateId, groups: selection, mode });
    } finally {
      MacCareMotion.setButtonBusy(cleanBtn, false);
      setDupBusy(false);
    }
    const scanBtn = document.getElementById('dupScanBtn');

    if (!res.ok) {
      // İzin hatasında backend durumu korur (Çöp Sepeti ön kontrolü durumu tüketmeden önce):
      // sonuçlar ve seçim yerinde kalır. Durum yoksa boş duruma dön.
      if (res.reason === 'backend' && ipcErrorMessage(res.error).includes('Tarama durumu bulunamadı')) {
        dupView.stateId = null;
        dupView.groups = [];
        resetScanFlow('view-cift-dosyalar');
        showInvokeError(scanBtn, res);
        return;
      }
      showInvokeError(cleanBtn, res);
      return;
    }

    // Başarılı çağrı backend durumunu tüketir: boş duruma dön.
    dupView.stateId = null;
    dupView.groups = [];
    resetScanFlow('view-cift-dosyalar');
    const { moved, freed, failed, issues, notes } = readCleanReport(res.data || {});
    if (failed > 0 || moved === 0) {
      showResultMotion(scanBtn, false,
        withNotes(failed > 0
          ? `${moved} dosya ${doneText(mode)}, ${failed} dosya ${failText(mode)}. İlk sorun: ${issues[0] || 'bilinmiyor'}`
          : `Hiçbir kopya ${failText(mode)}.`, notes));
    } else {
      showResultMotion(scanBtn, true, withNotes(`Kopyalar temizlendi: ${moved} dosya (${formatBytes(freed)}) ${doneText(mode)}.`, notes), { metrics: { items: moved, bytes: freed } });
    }
    if (moved > 0) {
      initStatistics();
      if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
    }
  }

  function initDuplicateControls() {
    const list = document.getElementById('dupGroupsList');
    const scopeLabel = document.getElementById('dupScopeLabel');
    const presetChips = ['dupPresetDownloads', 'dupPresetDocuments', 'dupPresetDesktop']
      .map((id) => document.getElementById(id))
      .filter(Boolean);

    // Kapsam çipleri yalnız kapsamı seçer; taramayı kullanıcı "Kopyaları Bul" ile başlatır.
    presetChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        dupView.folder = chip.dataset.folder || 'Downloads';
        if (scopeLabel) scopeLabel.textContent = `~/${dupView.folder}`;
        syncChipGroupActive(presetChips, (c) => c === chip);
        MacCareMotion.applyOperationMotion('select_folder', chip, { label: 'SEÇİLDİ' });
      });
    });

    const selectFolderBtn = document.getElementById('dupSelectFolderBtn');
    selectFolderBtn?.addEventListener('click', async () => {
      const res = await invokeTauriDetailed('pick_folder');
      if (!res.ok) {
        showInvokeError(selectFolderBtn, res);
        return;
      }
      const picked = typeof res.data === 'string' ? res.data : null;
      if (!picked) {
        MacCareMotion.showInlineAlert(selectFolderBtn, 'Klasör seçilmedi', 'info', 2500);
        return;
      }
      dupView.folder = picked;
      if (scopeLabel) scopeLabel.textContent = picked;
      syncChipGroupActive(presetChips, () => false);
      MacCareMotion.applyOperationMotion('select_folder', selectFolderBtn, {
        label: (picked.split('/').pop() || 'SEÇİLDİ').toUpperCase()
      });
    });

    const guarded = (fn) => async () => {
      if (dupView.busy) return;
      await fn();
    };
    document.getElementById('dupScanBtn')?.addEventListener('click', guarded(async () => {
      setDupBusy(true);
      try {
        await runDuplicateScan();
      } finally {
        setDupBusy(false);
      }
    }));
    document.getElementById('dupRescanBtn')?.addEventListener('click', guarded(() => resetScanFlow('view-cift-dosyalar')));
    const cleanBtn = document.getElementById('dupCleanBtn');
    cleanBtn?.addEventListener('click', guarded(() => cleanSelectedDuplicates(cleanBtn)));

    document.getElementById('dupSelectRecommendedBtn')?.addEventListener('click', () => {
      dupView.groups = dupInitGroups(dupView.groups.map((g) => ({ files: g.files, keep: g.recommended })));
      renderDupResults();
    });
    document.getElementById('dupSelectAllBtn')?.addEventListener('click', () => {
      if (dupView.busy) return;
      if (dupAllIncluded()) dupView.groups.forEach((g) => { g.included = false; });
      else dupIncludeAll();
      renderDupResults();
    });

    const typeChips = Array.from(document.querySelectorAll('#dupTypeFilterChips [data-kind]'));
    typeChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        dupView.filter = chip.dataset.kind || 'all';
        syncChipGroupActive(typeChips, (c) => c === chip);
        renderDupResults();
      });
    });
    document.getElementById('dupSortSelect')?.addEventListener('change', (event) => {
      dupView.sort = event.target.value;
      renderDupResults();
    });

    if (!list) return;
    // Satıra dokununca: grup başlığı grubu dahil eder, kopya satırı "Temizle"yi çevirir.
    // "Saklanacak" satırda çöpe taşı kutusu yoktur; radyo yalnız kendi label'ıyla değişir.
    bindRowSelect(list, 'article > header', 'input[data-include]');
    bindRowSelect(list, 'li', 'input[data-remove]');
    // Küçük resim yüklenemezse (kapsam dışı, silinmiş) tür ikonuna dön; error olayı kabarmaz → capture.
    list.addEventListener('error', (event) => {
      const img = event.target;
      if (img instanceof HTMLImageElement && img.dataset.dupThumb) img.outerHTML = dupIconHtml(img.dataset.dupThumb);
    }, true);
    // Olay devri: liste her çizimde yenilenir, dinleyiciler bir kez bağlanır.
    list.addEventListener('click', async (event) => {
      if (event.target.closest('[data-more]')) {
        dupView.limit += DUP_PAGE;
        renderDupResults();
        return;
      }
      const toggle = event.target.closest('[data-toggle]');
      if (toggle) {
        const index = Number(toggle.dataset.toggle);
        if (dupView.expanded.has(index)) dupView.expanded.delete(index);
        else dupView.expanded.add(index);
        renderDupResults();
        return;
      }
      const reveal = event.target.closest('[data-reveal]');
      if (reveal) {
        const path = reveal.dataset.reveal;
        const res = await invokeTauriDetailed('open_in_finder', { path });
        if (!res.ok) {
          showInvokeError(reveal, res);
        } else if (res.data && res.data.ok === false) {
          showResultMotion(reveal, false, 'Dosya Finder\'da açılamadı');
        } else {
          MacCareMotion.applyOperationMotion('open_in_finder', reveal);
        }
      }
    });
    list.addEventListener('change', (event) => {
      const input = event.target;
      const group = dupView.groups[Number(input.dataset.group ?? input.dataset.include)];
      if (!group) return;
      if (input.dataset.include !== undefined) {
        group.included = input.checked;
      } else if (input.dataset.keep !== undefined) {
        group.keep = Number(input.dataset.keep);
        group.remove = new Set(group.files.map((_, i) => i).filter((i) => i !== group.keep));
        group.included = true;
      } else if (input.dataset.remove !== undefined) {
        const index = Number(input.dataset.remove);
        if (input.checked) group.remove.add(index);
        else group.remove.delete(index);
      }
      renderDupResults();
    });
  }

  window.addEventListener('DOMContentLoaded', () => { initDuplicateControls(); });
})();
