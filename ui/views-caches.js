/**
 * MacCare — "Uygulama önbellekleri" kategorisinin satırları (Genel Bakış ve Hızlı Temizlik).
 * Her önbellek klasörü ayrı seçilir. MacCare'in tanımadığı klasör işaretsiz gelir ve toplu seçime
 * girmez: içinde kullanıcının kendi dosyaları olabilir.
 */
(function () {
  'use strict';

  const UI = window.MacCareUI;
  if (!UI) return;

  const {
    invokeTauriDetailed,
    showInvokeError,
    showResultMotion,
    bindQuickFiles,
    bindRowSelect,
    formatBytes,
    escapeHtml,
    escapeAttr,
  } = UI;

  // Klasör dışındaki dosyaların satırı (Rust: `cache_folders::LOOSE`).
  const LOOSE = '.';
  const SHOWN = 5;
  const ROW_BUTTON = 'px-2.5 py-1 rounded-lg bg-surface-container-lowest text-on-surface font-label-sm text-label-sm uppercase border border-ink/40 hover:bg-canvas-soft cursor-pointer whitespace-nowrap';

  const number = (value) => Number(value || 0).toLocaleString('tr-TR');
  const nameOf = (row) => row.owner || (row.key === LOOSE ? 'Klasör dışındaki dosyalar' : row.key);
  // Bütün klasör bir öğedir: temizlik de onu bir kez taşır.
  const totalOf = (rows) => ({
    count: rows.reduce((sum, row) => sum + (row.whole ? 1 : row.fileCount), 0),
    bytes: rows.reduce((sum, row) => sum + row.totalBytes, 0),
  });

  function rowHtml(row, days, { ticked, hidden }) {
    const key = escapeAttr(row.key);
    const path = escapeAttr(row.path);
    const files = `${number(row.fileCount)} dosya`;
    const content = row.whole
      ? `bütün klasör, ${files}, ${number(row.unchangedDays)} gündür değişmedi`
      : `${files}, ${number(days)} günden eski`;
    const exclude = row.key === LOOSE ? ''
      : `<button type="button" data-cache-exclude="${path}" aria-label="Hariç tut: ${path}" class="${ROW_BUTTON}">Hariç tut</button>`;
    const list = row.whole ? ''
      : `<details data-cache-files="${key}" class="basis-full"><summary class="maccare-target cursor-pointer py-1.5 font-label-sm text-label-sm uppercase text-secondary">Dosyaları gör (${number(row.fileCount)})</summary></details>`;
    return `<li data-cache-row${hidden ? ' hidden' : ''} class="flex flex-wrap items-center justify-between gap-2 p-3 rounded-xl bg-canvas border border-ink/20">
      <label class="flex items-start gap-3 flex-1 min-w-[12rem] cursor-pointer">
        <input type="checkbox" data-cache-folder="${key}" ${ticked ? 'checked' : ''} class="w-6 h-6 shrink-0 mt-0.5 accent-[#4ECDC4] cursor-pointer">
        <span class="min-w-0 flex-1">
          <span class="block font-bold text-on-surface break-words">${escapeHtml(nameOf(row))}</span>
          <span class="block font-body-sm text-body-sm text-on-surface-variant break-words">${escapeHtml(row.path)} · ${content}</span>
        </span>
      </label>
      <div class="flex flex-wrap items-center gap-2">
        <span class="font-bold text-on-surface whitespace-nowrap">${formatBytes(row.totalBytes)}</span>
        <button type="button" data-cache-reveal="${path}" aria-label="Finder'da göster: ${path}" class="${ROW_BUTTON}"><span lang="en">Finder</span>'da göster</button>
        ${exclude}
      </div>${list}
    </li>`;
  }

  function groupHtml(title, hint, rows, days, isTicked) {
    if (!rows.length) return '';
    const more = rows.length > SHOWN
      ? `<div><button type="button" data-cache-more class="maccare-target font-label-md text-label-md text-secondary underline cursor-pointer">${number(rows.length - SHOWN)} tane daha göster</button></div>`
      : '';
    return `<section aria-label="${title}" class="flex flex-col gap-2">
      <div>
        <h3 class="font-label-lg text-label-lg uppercase font-bold text-on-surface">${title} (${number(rows.length)})</h3>
        <p class="maccare-measure font-body-sm text-body-sm text-on-surface-variant">${hint}</p>
      </div>
      <ul class="flex flex-col gap-2">${rows.map((row, at) => rowHtml(row, days, { ticked: isTicked(row), hidden: at >= SHOWN })).join('')}</ul>${more}
    </section>`;
  }

  /**
   * Satırları `host` içine kurar. `box` kategorinin kutusudur: işaretlenince yalnız tanınanlar seçilir,
   * kalkınca hepsi bırakılır. `note` seçimin özetidir. `onChange(seçilen, bulunan)` toplamları verir.
   */
  function cacheFolderList({ host, box, note, scan, onChange }) {
    const rows = new Map((scan.cacheFolders || []).map((row) => [row.key, row]));
    const days = scan.minimumAgeDays;
    const list = document.createElement('div');
    list.className = 'flex flex-col gap-4';
    host.replaceChildren(list);
    let busy = false;

    const boxes = () => [...list.querySelectorAll('input[data-cache-folder]')];
    const rowOf = (input) => rows.get(input.dataset.cacheFolder);
    const isKnown = (input) => !!rowOf(input).owner;

    const sync = () => {
      const all = boxes();
      const known = all.filter(isKnown);
      const picked = all.filter((input) => input.checked);
      box.checked = picked.length > 0 && known.every((input) => input.checked);
      box.indeterminate = picked.length > 0 && !box.checked;
      // Tanınan klasör yoksa toplu seçim de yoktur; kutu o zaman yalnız elle seçileni bırakır.
      if (known.length) delete box.dataset.byHand;
      else box.dataset.byHand = '1';
      box.disabled = busy || (!known.length && !picked.length);
      all.forEach((input) => { input.disabled = busy; });

      const chosen = totalOf(picked.map(rowOf));
      const found = totalOf(all.map(rowOf));
      const left = totalOf(all.filter((input) => !input.checked && !isKnown(input)).map(rowOf));
      note.hidden = chosen.count === found.count;
      note.textContent = note.hidden ? ''
        : `Seçili: ${formatBytes(chosen.bytes)}.${left.count ? ` Tanınmayanlar seçili değil (${formatBytes(left.bytes)}).` : ''}`;
      onChange(chosen, found);
    };

    const draw = (isTicked) => {
      const all = [...rows.values()];
      list.innerHTML = groupHtml(
        'Tanınmayanlar',
        'MacCare bunların hangi uygulamaya ait olduğunu bilmiyor; içlerinde kendi dosyalarınız olabilir. Seçtiğiniz klasör, içindeki her şeyle birlikte gider.',
        all.filter((row) => !row.owner), days, isTicked,
      ) + groupHtml(
        'Tanınanlar',
        `Yüklü uygulamaların ve bilinen araçların önbelleği; gerektiğinde yeniden oluşur. Uygulama klasörlerinden yalnız ${number(days)} günden eski dosyalar gider.`,
        all.filter((row) => row.owner), days, isTicked,
      ) + (scan.recentCacheFolders
        ? `<p class="maccare-measure font-body-sm text-body-sm text-on-surface-variant">Son ${number(days)} günde değişen ${number(scan.recentCacheFolders)} klasör listelenmedi.</p>`
        : '');
      list.querySelectorAll('details[data-cache-files]').forEach((details) => {
        bindQuickFiles(details, 'Caches', scan.stateId, [], details.dataset.cacheFiles);
      });
      sync();
    };

    const setAll = (on) => {
      boxes().filter((input) => !on || isKnown(input)).forEach((input) => { input.checked = on; });
      sync();
    };

    box.onchange = () => setAll(box.checked);
    bindRowSelect(list, '[data-cache-row]', 'input[data-cache-folder]');
    list.addEventListener('change', sync);
    list.addEventListener('click', async (event) => {
      const more = event.target.closest('[data-cache-more]');
      if (more) {
        const hidden = [...more.closest('section').querySelectorAll('[data-cache-row][hidden]')];
        hidden.forEach((row) => { row.hidden = false; });
        hidden[0].querySelector('input').focus();
        more.remove();
        return;
      }
      const exclude = event.target.closest('[data-cache-exclude]');
      if (exclude) {
        await UI.excludePath(exclude.dataset.cacheExclude, exclude);
        return;
      }
      const reveal = event.target.closest('[data-cache-reveal]');
      if (!reveal) return;
      const res = await invokeTauriDetailed('open_in_finder', { path: reveal.dataset.cacheReveal });
      if (!res.ok) showInvokeError(reveal, res);
      else if (!res.data?.ok) showResultMotion(reveal, false, 'Finder açılamadı');
    });
    draw((row) => !!row.owner);

    return {
      setAll,
      setBusy(next) { busy = next; sync(); },
      /** Temizlenecek satırların anahtarları ve onay penceresine düşen cümleler. */
      selection() {
        const picked = boxes().filter((input) => input.checked).map(rowOf);
        const strangers = picked.filter((row) => !row.owner);
        return {
          keys: picked.map((row) => row.key),
          lines: strangers.map((row) => `Tanınmayan: ${nameOf(row)} (${number(row.fileCount)} dosya, ${formatBytes(row.totalBytes)})`),
          warning: strangers.length ? 'Seçiminizde MacCare\'in tanımadığı önbellek klasörleri var; içlerinde kendi dosyalarınız olabilir.' : '',
        };
      },
      /** Temizlenen satırları kaldırır; kalanlar seçilmeden durur. Kalan satır sayısını döndürür. */
      drop(keys) {
        keys.forEach((key) => rows.delete(key));
        draw(() => false);
        return rows.size;
      },
    };
  }

  UI.cacheFolderList = cacheFolderList;
})();
