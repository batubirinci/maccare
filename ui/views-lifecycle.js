// Separate from uninstall: orphan cleanup and reset never remove an application.
(function () {
  'use strict';
  const byId = (id) => document.getElementById(id);
  const review = byId('lifecycleReview');
  if (!review) return;
  const ui = window.MacCareUI;
  const status = byId('lifecycleStatus');
  const list = byId('lifecycleItems');
  const submit = byId('lifecycleConfirm');
  const close = byId('lifecycleDismiss');
  const scan = byId('orphanScanBtn');
  let snapshot = null;
  let exclusionRevision = 0;
  let pendingConfirmation = null;
  let busy = false;
  const selection = () => [...list.querySelectorAll('input:checked')].map((box) => Number(box.value));
  const sync = () => {
    scan.disabled = busy;
    close.disabled = busy;
    submit.disabled = busy || !snapshot || !selection().length;
    list.querySelectorAll('input').forEach((b) => { b.disabled = busy; });
  };
  function clear() {
    snapshot = null;
    review.hidden = true;
    list.replaceChildren();
    byId('lifecycleIssues').replaceChildren();
    sync();
  }
  function render(flow, data) {
    clear();
    if (!Number.isSafeInteger(data?.stateId) || data.stateId <= 0 || !Array.isArray(data.items)
      || !data.items.every((i, n) => i && i.index === n && typeof i.path === 'string')) {
      status.textContent = 'Önizleme doğrulanamadı; yeniden tarayın.';
      return;
    }
    snapshot = { flow, id: data.stateId, app: data.appName };
    const reset = flow === 'reset';
    byId('lifecycleHeading').textContent = reset ? `${data.appName} · Sıfırlama önizlemesi` : 'Sahipsiz kalıntı adayları';
    byId('lifecycleHint').textContent = reset
      ? 'Yalnız seçtiğiniz tercihler, önbellek ve pencere durumu taşınır. Uygulamanın kendisi kalır.'
      : 'Sahipsizlik kesin değildir. Yalnız tanıdığınız ve artık gerek duymadığınız dosyaları seçin.';
    for (const item of data.items) {
      const li = document.createElement('li');
      const label = document.createElement('label');
      label.className = 'flex items-center gap-2 font-body-sm text-body-sm';
      const box = document.createElement('input');
      box.type = 'checkbox'; box.value = String(item.index); box.checked = false;
      const info = document.createElement('span');
      info.className = 'min-w-0 break-all';
      info.textContent = `${item.category} · ${item.path} · ${window.MacCareFormat.formatBytes(item.sizeBytes || 0)}`;
      label.append(box, info); li.append(label); list.append(li);
    }
    for (const issue of data.issues || []) {
      const li = document.createElement('li'); li.textContent = String(issue); byId('lifecycleIssues').append(li);
    }
    status.textContent = data.items.length
      ? `${data.items.length} aday bulundu. Henüz hiçbir öğe seçilmedi.`
      : 'Doğrulanmış uygun öğe bulunmadı; hiçbir şey taşınmadı.';
    review.hidden = false; sync(); byId('lifecycleHeading').focus(); return true;
  }
  window.addEventListener('maccare:excluded-paths-changed', () => {
    exclusionRevision++;
    if (!busy && !snapshot) return;
    pendingConfirmation?.abort();
    clear(); status.textContent = 'Hariç tutulan yollar değişti. Güncel sonuçlar için yeniden tarayın.';
  });
  async function start(flow, path) {
    if (busy) return;
    const revision = exclusionRevision;
    busy = true; clear(); status.textContent = 'Kurulu uygulamalar ve dosyalar doğrulanıyor…';
    try {
      const res = flow === 'reset'
        ? await ui.invokeTauriDetailed('preview_app_reset', { appPath: path })
        : await ui.invokeTauriDetailed('scan_orphan_leftovers');
      if (revision !== exclusionRevision) return;
      if (!res.ok) { status.textContent = res.reason === 'no-ipc' ? 'Tarama yalnız yerel uygulamada kullanılabilir.' : ui.ipcErrorMessage(res.error); return; }
      render(flow, res.data);
    } finally { busy = false; sync(); }
  }
  scan.addEventListener('click', () => start('orphans'));
  byId('view-uygulamalar').addEventListener('click', (e) => {
    const b = e.target.closest('[data-app-reset]');
    if (b) start('reset', b.dataset.path);
  });
  window.addEventListener('maccare:show-orphan-review', (e) => { if (!busy && render('orphans', e.detail)) e.preventDefault(); });
  list.addEventListener('change', sync);
  close.addEventListener('click', () => { if (!busy) { clear(); status.textContent = 'Önizleme kapatıldı.'; scan.focus(); } });
  submit.addEventListener('click', async () => {
    if (busy || !snapshot || !byId('confirmModal') || !byId('modalConfirmBtn') || !byId('modalCancelBtn')) return;
    const indexes = selection();
    if (!indexes.length) return;
    const { id, flow, app } = snapshot;
    const revision = exclusionRevision;
    const controller = new AbortController();
    pendingConfirmation = controller;
    const reset = flow === 'reset';
    busy = true; sync();
    try {
      const confirmed = await ui.showConfirmModal({
        title: reset ? `${app} sıfırlansın mı?` : 'Seçilen kalıntılar taşınsın mı?',
        description: `${indexes.length} öğe seçtiniz. Her öğeyi gözden geçirin. Öğeler Çöp Sepeti’nde durur, oradan elle geri taşıyabilirsiniz.`,
        warningText: reset ? 'Uygulama kapalı olmalıdır. Seçili ayarlar kaybolabilir; uygulamanın kendisi korunur.' : 'Başka bir konumdaki uygulamanın verisi olabilir.',
        details: [...list.querySelectorAll('input:checked')].map((b) => b.parentElement.textContent),
        confirmText: 'Seçimi Çöp Sepeti’ne taşı',
        disposal: false, signal: controller.signal,
      });
      if (confirmed !== true || revision !== exclusionRevision || snapshot?.id !== id) return;
      const res = await ui.invokeTauriDetailed('trash_lifecycle_selection', { stateId: id, indexes, confirmed: true, flow });
      clear();
      if (!res.ok) { status.textContent = ui.ipcErrorMessage(res.error || 'İşlem doğrulanamadı.'); return; }
      const d = res.data;
      status.textContent = [`Çöp Sepeti’ne taşınan: ${d.movedCount}. Taşınmayan: ${d.failedCount}.`, ...(d.issues || []), ...(d.notes || [])].join(' ');
      if (d.movedCount) ui.refreshStatistics?.();
    } finally { pendingConfirmation = null; busy = false; sync(); }
  });
}());
