/**
 * MacCare — Geliştirici ve Paket Önbelleği Merkezi + Atıl Proje Derleme Klasörleri (Faz 4A).
 * window.MacCareUI köprüsünü kullanır; CSP 'self' korunur, tarama yalnız kullanıcı tıklamasıyla başlar.
 */
(function () {
  'use strict';

  const UI = window.MacCareUI;
  if (!UI) return;

  const {
    MacCareMotion,
    invokeTauriDetailed,
    showInvokeError,
    showResultMotion,
    showConfirmModal,
    renderScanNotice,
    readCleanReport,
    bindRowSelect,
    bindSelectAll,
    formatBytes,
    escapeHtml,
    escapeAttr,
    doneText,
    withNotes,
    busyText,
    failText,
    trashSpaceNote,
    initStatistics,
  } = UI;

  function safetyBadgeHtml(tier, label) {
    const isSafe = tier === 'safe';
    const shortText = isSafe ? 'Güvenli' : 'İncele';
    const bgClass = isSafe ? 'bg-secondary-fixed' : 'bg-tertiary-fixed';
    return `<span title="${escapeAttr(label || shortText)}" class="px-2 py-0.5 rounded-full ${bgClass} text-on-surface font-label-sm text-label-sm uppercase font-bold border border-ink whitespace-nowrap shrink-0">${escapeHtml(shortText)}</span>`;
  }

  /**
   * Hızlı Temizlik içindeki Geliştirme kaynak kırılımını (Homebrew, npm, Cargo, Xcode…)
   * güven katmanı rozetleriyle birlikte listeler.
   */
  function renderDevRoots(roots) {
    const list = document.getElementById('qcDevRootsList');
    if (!list) return;
    if (!Array.isArray(roots) || roots.length === 0) {
      list.innerHTML = '';
      list.hidden = true;
      return;
    }
    list.hidden = false;
    list.innerHTML = roots.map((root) => {
      const count = (root.itemCount ?? 0).toLocaleString('tr-TR');
      return `<li class="flex flex-wrap items-center justify-between gap-2 p-3 rounded-xl bg-canvas border border-ink/20">
        <div class="min-w-0 flex-1">
          <div class="flex flex-wrap items-center gap-2">
            <span class="font-bold text-on-surface">${escapeHtml(root.label || '')}</span>
            ${safetyBadgeHtml(root.safetyTier, root.safetyLabel)}
          </div>
          <span class="block font-body-sm text-body-sm text-on-surface-variant break-words">${escapeHtml(root.path || '')} · ${count} öğe · ${escapeHtml(root.description || '')}</span>
        </div>
        <span class="font-bold text-on-surface whitespace-nowrap shrink-0">${escapeHtml(formatBytes(root.totalBytes ?? 0))}</span>
      </li>`;
    }).join('');
  }

  function initDevProjectControls() {
    const scanBtn = document.getElementById('devProjectsScanBtn');
    const resultsBox = document.getElementById('devProjectsResults');
    const listEl = document.getElementById('devProjectsList');
    const summaryEl = document.getElementById('devProjectsSummary');
    const cleanBtn = document.getElementById('devProjectsCleanBtn');
    const selectAllBtn = document.getElementById('devProjectsSelectAllBtn');
    if (!scanBtn || !resultsBox || !listEl) return;

    let stateId = null;
    let items = [];
    let busy = false;
    let refreshSelectAll = () => {};

    const selectableBoxes = () => [...listEl.querySelectorAll('input[type="checkbox"][data-dev-idx]')].filter((b) => !b.disabled);
    const selectedItems = () => selectableBoxes().filter((b) => b.checked).map((b) => items[Number(b.dataset.devIdx)]).filter(Boolean);

    const updateSelection = () => {
      refreshSelectAll();
      if (cleanBtn) cleanBtn.disabled = busy || selectedItems().length === 0;
    };

    const setBusy = (next) => {
      busy = next;
      scanBtn.disabled = next;
      if (selectAllBtn) selectAllBtn.disabled = next || items.length === 0;
      selectableBoxes().forEach((b) => { b.disabled = next; });
      updateSelection();
    };

    const renderList = (rootPath, minAgeDays) => {
      resultsBox.hidden = false;
      if (summaryEl) {
        const totalBytes = items.reduce((sum, it) => sum + (Number(it.sizeBytes) || 0), 0);
        summaryEl.textContent = items.length
          ? `${rootPath} · ${items.length.toLocaleString('tr-TR')} atıl klasör (${formatBytes(totalBytes)}) · son ${minAgeDays} gündür değişmeyenler`
          : `${rootPath} · Son ${minAgeDays} gündür değişmeyen atıl derleme klasörü bulunamadı.`;
      }
      if (items.length === 0) {
        listEl.innerHTML = '';
        updateSelection();
        return;
      }
      listEl.innerHTML = items.map((item, idx) => `<li data-dev-row class="flex flex-wrap items-center justify-between gap-3 p-3 rounded-xl bg-canvas border border-ink/20 cursor-pointer">
        <div class="flex items-start gap-3 min-w-0 flex-1">
          <input type="checkbox" data-dev-idx="${idx}" aria-label="${escapeAttr(item.displayPath)} klasörünü seç" class="w-6 h-6 shrink-0 mt-0.5 rounded accent-[#4ECDC4] border-2 border-ink cursor-pointer">
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-2">
              <span class="font-bold text-on-surface break-words" title="${escapeAttr(item.displayPath)}">${escapeHtml(item.projectName || item.displayPath)}</span>
              <span class="px-2 py-0.5 rounded-full bg-surface-container-lowest text-on-surface font-label-sm text-label-sm border border-ink whitespace-nowrap shrink-0">${escapeHtml(item.artifactKind || '')}</span>
              ${safetyBadgeHtml(item.safetyTier, item.safetyLabel)}
            </div>
            <span class="block font-body-sm text-body-sm text-on-surface-variant break-words">${escapeHtml(item.displayPath || '')} · ${(item.fileCount ?? 0).toLocaleString('tr-TR')} dosya · ${item.inactiveDays ?? 0} gündür değişmedi</span>
          </div>
        </div>
        <span class="font-bold text-on-surface whitespace-nowrap shrink-0">${escapeHtml(formatBytes(item.sizeBytes ?? 0))}</span>
      </li>`).join('');

      listEl.querySelectorAll('input[type="checkbox"][data-dev-idx]').forEach((box) => {
        box.addEventListener('change', updateSelection);
      });
      updateSelection();
    };

    bindRowSelect(listEl, '[data-dev-row]', 'input[type="checkbox"][data-dev-idx]');
    refreshSelectAll = bindSelectAll('devProjectsSelectAllBtn', selectableBoxes);

    scanBtn.addEventListener('click', async () => {
      if (busy) return;
      setBusy(true);
      MacCareMotion.setButtonBusy(scanBtn, true, 'Klasör seçiliyor…');
      let folderPath = null;
      try {
        const picked = await invokeTauriDetailed('pick_folder');
        if (!picked.ok) {
          showInvokeError(scanBtn, picked);
          return;
        }
        folderPath = picked.data?.path || (typeof picked.data === 'string' ? picked.data : null);
        if (!folderPath) return;

        MacCareMotion.setButtonBusy(scanBtn, true, 'Taranıyor…');
        const res = await invokeTauriDetailed('scan_dev_projects', { path: folderPath });
        if (!res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }
        const scan = res.data || {};
        stateId = scan.stateId ?? null;
        items = Array.isArray(scan.items) ? scan.items : [];
        renderScanNotice('devProjectsNotice', scan.issues);
        renderList(scan.rootPath || folderPath, scan.minimumAgeDays ?? 30);
        showResultMotion(
          scanBtn,
          true,
          items.length
            ? `${items.length.toLocaleString('tr-TR')} atıl derleme klasörü bulundu (${formatBytes(scan.totalBytes ?? 0)}).`
            : 'Atıl derleme klasörü bulunamadı.'
        );
      } finally {
        MacCareMotion.setButtonBusy(scanBtn, false);
        setBusy(false);
      }
    });

    cleanBtn?.addEventListener('click', async () => {
      if (busy || stateId == null) return;
      const chosen = selectedItems();
      if (chosen.length === 0) return;
      const totalBytes = chosen.reduce((sum, it) => sum + (Number(it.sizeBytes) || 0), 0);
      const confirmed = await showConfirmModal({
        title: 'Seçilen atıl proje klasörleri temizlensin mi?',
        description: `Seçili ${chosen.length.toLocaleString('tr-TR')} derleme klasörü (${formatBytes(totalBytes)}) temizlenecek. Paket yöneticisiyle yeniden kurulabilir.`,
        details: chosen.map((it) => `${it.displayPath} (${formatBytes(it.sizeBytes ?? 0)})`),
        confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
        cancelText: 'Vazgeç',
        disposal: true,
      });
      if (!confirmed) return;
      const mode = confirmed;

      setBusy(true);
      MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
      let res;
      try {
        res = await invokeTauriDetailed('clean_dev_projects', {
          stateId,
          paths: chosen.map((it) => it.segments),
          mode,
        });
      } finally {
        MacCareMotion.setButtonBusy(cleanBtn, false);
        setBusy(false);
      }
      if (!res.ok) {
        showInvokeError(cleanBtn, res);
        return;
      }

      const removedKeys = new Set(chosen.map((it) => it.displayPath));
      const { moved, freed, failed, issues, notes } = readCleanReport(res.data || {});
      if (failed === 0) {
        items = items.filter((it) => !removedKeys.has(it.displayPath));
        renderList(summaryEl?.textContent?.split(' · ')[0] || 'Projeler', 30);
      }
      if (failed > 0 || moved === 0) {
        showResultMotion(cleanBtn, false, withNotes(failed > 0
          ? `${moved} klasör ${doneText(mode)}, ${failed} klasör ${failText(mode)}. İlk sorun: ${issues[0] || 'bilinmiyor'}`
          : `Hiçbir klasör ${failText(mode)}.`, notes));
      } else {
        showResultMotion(cleanBtn, true, withNotes(`Atıl proje temizliği tamamlandı: ${moved} klasör (${formatBytes(freed)}) ${doneText(mode)}.${trashSpaceNote(mode)}`, notes), { metrics: { items: moved, bytes: freed } });
      }
      if (moved > 0) {
        initStatistics();
        window.MacCareUI?.refreshStatistics?.();
      }
    });
  }

  UI.renderDevRoots = renderDevRoots;
  window.addEventListener('DOMContentLoaded', () => { initDevProjectControls(); });
})();
