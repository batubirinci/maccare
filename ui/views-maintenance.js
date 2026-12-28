/* Guided scans hand off exact results to the existing review/confirmation panes.
 * No automatic scan or cleanup; by design cancellation never stops a different scan. */
(() => {
  'use strict';
  window.addEventListener('DOMContentLoaded', () => {
    const $ = id => document.getElementById(id);
    const UI = window.MacCareUI;
    const logic = window.MacCareMaintenance;
    const start = $('guidedStart'), stop = $('guidedStop'), list = $('guidedRows'), status = $('guidedStatus');
    if (!UI || !logic || !start || !stop || !list || !status) return;
    const meta = {
      quick: ['Hızlı Temizlik', 'hizli-temizlik', 'start_quick_scan', 'maccare:show-quick-review'],
      browser: ['Tarayıcı', 'tarayici-temizligi', 'scan_browser', 'maccare:show-browser-review'],
      dev: ['Geliştirici projeleri', 'hizli-temizlik', 'scan_dev_projects', 'maccare:show-dev-review'],
      orphans: ['Sahipsiz uygulama kalıntıları', 'uygulamalar', 'scan_orphan_leftovers', 'maccare:show-orphan-review']
    };
    const labels = {waiting:'Sırada', scanning:'Taranıyor…', skipped:'Klasör seçilmedi', stopped:'Durduruldu', failed:'Okunamadı',done:'İncelemeye hazır'};
    let active = false, stopped = false, guideId = null, stale = false;
    const rulesChanged = 'Hariç tutulan yollar değişti. Güncel sonuçlar için turu yeniden başlatın.';
    const scanned = new Map();
    function append(key) {
      const li = document.createElement('li');
      li.dataset.stage = key; li.className = 'flex flex-wrap items-center justify-between gap-2 p-3 rounded-xl bg-canvas border border-ink/20';
      const label = document.createElement('strong'); label.textContent = meta[key][0];
      const text = document.createElement('span'); text.className = 'font-body-sm text-body-sm text-on-surface-variant'; text.textContent = labels.waiting;
      const button = document.createElement('button'); button.type = 'button'; button.hidden = true;
      button.className = 'maccare-target px-3 py-1.5 rounded-lg bg-surface-container-lowest border border-ink cursor-pointer';
      button.textContent = 'İncele'; button.setAttribute('aria-label', meta[key][0] + ' sonucunu incele');
      button.addEventListener('click', () => {
        const data = scanned.get(key);
        if (!data || active) return;
        window.MacCare.switchView(meta[key][1], {immediate:true});
        const accepted = !window.dispatchEvent(new CustomEvent(meta[key][3], {detail:data,cancelable:true}));
        if (!accepted) {
          window.MacCare.switchView('genel-bakis', {immediate:true});
          status.textContent = 'İnceleme ekranı şu anda açılamadı. Sonucunuz korunuyor; yeniden deneyebilirsiniz.';
          return;
        }
        scanned.delete(key); button.hidden = true; text.textContent = 'İnceleme ekranına aktarıldı';
      });
      li.append(label,text,button); list.append(li);
    }
    // A snapshot must not be handed to another screen after its exclusion policy changed.
    // The owner-scoped stop cannot cancel somebody else's scan.
    window.addEventListener('maccare:excluded-paths-changed', () => {
      if (!active && !scanned.size) return;
      stale = true; stopped = true; scanned.clear(); list.replaceChildren();
      status.textContent = rulesChanged;
      if (active) {
        stop.disabled = true;
        if (guideId !== null) UI.invokeTauriDetailed('stop_guided_scan',{guideId});
      }
    });
    function report(row) {
      if (stale) return;
      const el = list.querySelector('[data-stage="' + row.key + '"]');
      const text = el.querySelector('span'), btn = el.querySelector('button');
      if (row.state === 'scanning') status.textContent = meta[row.key][0] + ' aşamasındasınız.';
      if (row.state === 'done') {
        scanned.set(row.key,row.data);
        const n = row.key === 'quick' ? row.data.totalItems : (row.data.entries || row.data.items)?.length;
        const issues = row.data.issues?.length || 0;
        text.textContent = (Number.isInteger(n) ? n.toLocaleString('tr-TR') + ' öğe' : labels.done)
          + (issues ? ' · ' + issues + ' uyarı' : '');
        btn.hidden = false;
        btn.disabled = active;
      } else text.textContent = labels[row.state] + (row.error ? ': ' + row.error : '');
    }
    start.addEventListener('click', async () => {
      if (active) return;
      active = true; stopped = false; stale = false; guideId = null; scanned.clear(); list.replaceChildren();
      logic.stages.forEach(append); start.disabled = true; stop.hidden = false; stop.disabled = false;
      try {
        const begun = await UI.invokeTauriDetailed('begin_guided_scan');
        if (!begun.ok || !Number.isSafeInteger(begun.data) || begun.data <= 0) {
          status.textContent = UI.ipcErrorMessage(begun.error || 'Tur başlatılamadı.');
          list.replaceChildren(); return;
        }
        guideId = begun.data;
        if (stopped) await UI.invokeTauriDetailed('stop_guided_scan',{guideId});
        await logic.survey({
          stopped:()=>stopped, report,
          scan:async key => {
            const args = {guideId};
            if (key === 'dev') {
              const picked = await UI.invokeTauriDetailed('pick_folder');
              if (!picked.ok) return picked;
              const path = typeof picked.data === 'string' ? picked.data : picked.data?.path;
              if (stopped) return {stopped:true};
              if (!path) return {skipped:true};
              args.path = path;
            }
            return UI.invokeTauriDetailed(meta[key][2], args);
          }
        });
        status.textContent = stale ? rulesChanged : stopped ? 'Tur durduruldu. Tamamlanan kategorileri inceleyebilirsiniz.' : 'Tur bitti. Her kategorinin sonucunu ayrı inceleyin. Hiçbir şey temizlenmedi.';
      } finally {
        guideId = null; active = false; stop.hidden = true; start.disabled = false;
        for (const btn of list.querySelectorAll('button')) btn.disabled = false;
      }
    });
    stop.addEventListener('click', () => {
      if (!active) return;
      stopped = true; stop.disabled = true; status.textContent = 'Tur durduruluyor. Klasör seçici açıksa kapatın.';
      if (guideId !== null) UI.invokeTauriDetailed('stop_guided_scan',{guideId});
    });
    const task = $('quickLookMaintenance');
    task?.addEventListener('click', async () => {
      if (task.disabled) return;
      task.disabled = true;
      try {
        const res = await UI.invokeTauriDetailed('request_fixed_maintenance',{id:'quick-look'});
        $('fixedTaskStatus').textContent = !res.ok ? UI.ipcErrorMessage(res.error || 'Yerel uygulama bağlantısı yok.') :
          res.data === true ? 'Quick Look oluşturucu önbelleği yenilendi.' : 'Vazgeçildi; değişiklik yapılmadı.';
      } finally { task.disabled = false; }
    });
  });
})();
