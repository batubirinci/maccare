/**
 * MacCare Disk Haritası (view-disk-haritasi)
 * Treemap + boyut sıralı liste + breadcrumb + seçim + doğrulanmış Çöp Sepeti
 * taşıması. app.js'in `window.MacCareUI` ile dışa açtığı yardımcıları kullanır.
 * CSP `script-src 'self'`: bu dosya ayrı yüklenir, inline script yok.
 *
 * Tarama yalnız kullanıcı "Haritayı Çıkar" düğmesine basınca başlar.
 */
(function () {
  'use strict';

  const PANE = 'view-disk-haritasi';
  const CHILD_DEPTH = 2;
  const CHILD_LIMIT = 60;
  const MIN_LABEL_W = 56;
  const MIN_LABEL_H = 20;
  const SIZE_LINE_MIN_H = 36;
  const LABEL_CHAR_PX = 7; // 12 px Inter 600 ortalama glif genişliği (fitLabel tahmini)
  // ponytail: liste ilk LIST_PAGE satırı çizer, "daha göster" ile büyür; çok binlerce satırda sanallaştırma gerekir.
  const LIST_PAGE = 300;

  const {
    layoutCells, keyOf, isSelectable, normalizeSelection, bulkSelectable, selectAll, rangeSelect, selectionTotals, selectionOutside, tileAria, fitLabel,
    kindOfName, placeAt, selectionWarnings, visiblePlaces, placeMeasured, placeSizeText, placesSummary, swapLabel,
  } = window.MacCareDiskMapLogic;
  const BULK_WARN_COUNT = 100;
  const READONLY_MESSAGE = 'Bu disk yalnız analiz için açık: taşıma ve silme kapalı.';
  const FOLDED_MESSAGE = 'Bu satır birçok küçük öğenin özeti: tek tek seçilemez.';
  // Arka uç korunan ağacı ve onu içeren üst klasörü her biçimde (taşı/kalıcı/güvenli) reddeder.
  const PROTECTED_MESSAGE = 'Korunan konum ya da korunan bir klasörü içerir: seçilemez, hiçbir biçimde silinmez.';

  const KIND_COLORS = {
    dir: '#FFE9C7',
    image: '#4ECDC4',
    video: '#FF6B6B',
    audio: '#FFC338',
    document: '#FFA770',
    archive: '#C7B6FF',
    code: '#9ED8A3',
    disk: '#F2A7D0',
    package: '#8FB8FF',
    other: '#E6DFD2',
    folded: '#D9D2C5',
  };
  const KIND_TITLES = {
    image: 'Görsel',
    video: 'Video',
    audio: 'Müzik',
    document: 'Belge',
    archive: 'Arşiv',
    code: 'Kod ve derleme',
    disk: 'Sanal disk',
    package: 'Uygulama ve paket',
    other: 'Diğer',
  };

  const state = {
    scanId: null,
    folder: '',
    volume: null,
    unavailableVolume: false,
    rootPath: '',
    displayRoot: '~',
    rootIsHome: true,
    writable: true,
    root: null,
    path: [],
    node: null,
    topFiles: [],
    kinds: [],
    places: [],
    selection: new Map(),
    tab: 'folders',
    hover: -1,
    focus: 0,
    anchorKey: '',
    tapUndo: null,
    busy: false,
    exclusionRevision: 0,
    invalidated: false,
    showAll: false,
    listLimit: LIST_PAGE,
  };

  const $ = (id) => document.getElementById(id);
  const ui = () => window.MacCareUI;
  const esc = (value) => ui().escapeHtml(value);
  const bytes = (value) => ui().formatBytes(value || 0);
  const percentText = (value) => window.MacCareFormat.formatPercent(value);

  function kindOf(node) {
    if (node.kind === 'dir') return 'dir';
    if (node.kind === 'package') return 'package';
    if (node.kind === 'folded') return 'folded';
    return kindOfName(node.name);
  }

  /** Haritadaki ad: tanınan klasörde okunur ad önce gelir ("Docker verileri · com.docker.docker"), dar karoda o kalır. */
  function mapName(name, segments) {
    const place = placeAt(segments, state.places);
    return place ? `${place.title} · ${name}` : name;
  }

  function selectable(node) {
    return isSelectable(node, state.writable);
  }

  /* ----------------------------------------------------------------------
   * SVG treemap (spec Faz 4): karo = <g role="option">; yerleşim saf mantıktan
   * (diskmap-logic.js). Harita tek Tab durağıdır (roving tabindex).
   * ---------------------------------------------------------------------- */
  function treemapBox() {
    const svg = $('dmTreemap');
    const wrap = svg ? svg.parentElement : null;
    if (!svg || !wrap) return null;
    return { svg, wrap, w: Math.max(10, wrap.clientWidth - 24), h: Math.max(10, wrap.clientHeight - 24) };
  }

  function tileLabel(child, percent) {
    const kind = kindOf(child);
    const what = child.kind === 'dir' ? 'klasör' : (child.kind === 'package' ? 'paket' : (child.kind === 'folded' ? 'özet satırı' : (KIND_TITLES[kind] || 'dosya')));
    return `${mapName(child.name, state.path.concat(child.name))}, ${bytes(child.allocated)}, yüzde ${percent}, ${what}${child.protected ? ', korunan konum' : ''}`;
  }

  function tileSvg(child, cell, order, selected, focusable) {
    const kind = kindOf(child);
    const x = cell.x + 1;
    const y = cell.y + 1;
    const w = Math.max(0, cell.w - 2);
    const h = Math.max(0, cell.h - 2);
    const percent = state.node.allocated ? Math.round((child.allocated / state.node.allocated) * 100) : 0;
    const showName = w >= MIN_LABEL_W && h >= MIN_LABEL_H;
    const showSize = showName && h >= SIZE_LINE_MIN_H && !cell.inner.length;
    const inner = [];
    cell.inner.forEach((g) => {
      const grand = child.children[g.index];
      const gw = Math.max(0, g.w);
      const gh = Math.max(0, g.h);
      const gLabel = gw >= MIN_LABEL_W && gh >= MIN_LABEL_H ? `<text class="dm-nm" x="5" y="15">${esc(fitLabel(mapName(grand.name, state.path.concat(child.name, grand.name)), gw - 10, LABEL_CHAR_PX))}</text>` : '';
      // İç içe <svg> kendi sınırında kırpar: uzun ad komşu hücreye taşmaz.
      inner.push(`<svg x="${g.x}" y="${g.y}" width="${gw}" height="${gh}"><rect width="${gw}" height="${gh}" fill="${KIND_COLORS[kindOf(grand)] || KIND_COLORS.other}" stroke="rgba(44,52,66,0.35)" stroke-width="1"></rect>${gLabel}</svg>`);
    });
    if (w >= 24 && h >= 22) inner.push(`<use class="dm-ico" href="#dm-i-${kind}" x="${x + 5}" y="${y + 4}" width="14" height="14"></use>`);
    if (showName) inner.push(`<text class="dm-nm" x="${x + 23}" y="${y + 15}">${esc(fitLabel(mapName(child.name, state.path.concat(child.name)), w - 29 - (child.protected && w >= 40 ? 20 : 0), LABEL_CHAR_PX))}</text>`);
    if (showSize) inner.push(`<text class="dm-sz" x="${x + 5}" y="${y + 31}">${esc(bytes(child.allocated))} · %${percent}</text>`);
    const parts = [
      `<rect class="dm-tile-bg" x="${x}" y="${y}" width="${w}" height="${h}" rx="6" fill="${KIND_COLORS[kind] || KIND_COLORS.other}"></rect>`,
      `<clipPath id="dm-clip-${cell.index}"><rect x="${x}" y="${y}" width="${w}" height="${h}" rx="6"></rect></clipPath>`,
      `<g clip-path="url(#dm-clip-${cell.index})" aria-hidden="true">${inner.join('')}</g>`,
    ];
    if (child.protected && w >= 40) parts.push(`<use class="dm-ico" href="#dm-i-lock" x="${x + w - 19}" y="${y + 4}" width="14" height="14"></use>`);
    parts.push(`<rect class="dm-ring" x="${x + 1.5}" y="${y + 1.5}" width="${Math.max(0, w - 3)}" height="${Math.max(0, h - 3)}" rx="5"></rect>`);
    if (w >= 36 && h >= 36) {
      parts.push(`<g transform="translate(${x + w - 24} ${y + h - 24})"><g class="dm-check"><circle cx="9" cy="9" r="9" fill="#4ECDC4" stroke="#2C3442" stroke-width="2"></circle><use class="dm-ico" href="#dm-i-check" x="3" y="3" width="12" height="12" style="color:#141C29"></use></g></g>`);
    }
    const classes = `dm-tile${selected ? ' is-selected' : ''}${child.protected ? ' is-protected' : ''}`;
    // Seçilebilir karo aria-selected="true|false", seçilemeyen (korunan/folded/salt-okunur) aria-disabled="true" taşır.
    return `<g class="${classes}" data-index="${cell.index}" style="--i:${Math.min(order, 30)}" role="option" ${tileAria(child, state.writable, selected)} aria-label="${esc(tileLabel(child, percent))}" tabindex="${focusable ? 0 : -1}">${parts.join('')}</g>`;
  }

  function renderTreemap(animate) {
    const box = treemapBox();
    if (!box || !state.node) return;
    // Ölçüm kancası: performance.getEntriesByName('dm-render') son çizimin süresini verir (bütçe < 16 ms).
    performance.clearMeasures('dm-render');
    performance.mark('dm-render-start');
    const children = state.node.children || [];
    const cells = layoutCells(children, { x: 0, y: 0, w: box.w, h: box.h });
    if (!cells.some((cell) => cell.index === state.focus)) state.focus = cells.length ? cells[0].index : 0;
    const keepFocus = box.svg.contains(document.activeElement);
    const html = cells.map((cell, order) => {
      const child = children[cell.index];
      return tileSvg(child, cell, order, state.selection.has(keyOf(state.path.concat(child.name))), cell.index === state.focus);
    }).join('');
    box.svg.setAttribute('width', String(box.w));
    box.svg.setAttribute('height', String(box.h));
    box.svg.setAttribute('viewBox', `0 0 ${box.w} ${box.h}`);
    box.svg.classList.toggle('enter', !!animate);
    state.drawnSize = `${box.w}x${box.h}`;
    box.svg.innerHTML = html;
    const empty = $('dmMapEmpty');
    if (empty) empty.hidden = children.length > 0;
    if (keepFocus) focusTile(state.focus);
    performance.mark('dm-render-end');
    performance.measure('dm-render', 'dm-render-start', 'dm-render-end');
    performance.clearMarks('dm-render-start');
    performance.clearMarks('dm-render-end');
  }

  /** Roving tabindex: yalnız odaktaki karo Tab durağıdır. */
  function setRoving(index) {
    state.focus = index;
    document.querySelectorAll('#dmTreemap .dm-tile').forEach((tile) => {
      tile.setAttribute('tabindex', Number(tile.dataset.index) === index ? '0' : '-1');
    });
  }

  function focusTile(index) {
    setRoving(index);
    const tile = document.querySelector(`#dmTreemap .dm-tile[data-index="${index}"]`);
    if (tile && typeof tile.focus === 'function') tile.focus({ preventScroll: true });
  }

  function neighbourTile(from, step) {
    const indexes = Array.from(document.querySelectorAll('#dmTreemap .dm-tile')).map((tile) => Number(tile.dataset.index));
    const at = indexes.indexOf(from);
    if (!indexes.length) return -1;
    if (step === 'first') return indexes[0];
    if (step === 'last') return indexes[indexes.length - 1];
    return indexes[Math.max(0, Math.min(indexes.length - 1, (at < 0 ? 0 : at) + step))];
  }

  function setHover(index) {
    state.hover = index;
    document.querySelectorAll('#dmTreemap .dm-tile.is-hover, #dmList .dm-row.is-hover').forEach((el) => el.classList.remove('is-hover'));
    if (index < 0) return;
    document.querySelector(`#dmTreemap .dm-tile[data-index="${index}"]`)?.classList.add('is-hover');
    document.querySelector(`#dmList .dm-row[data-row="${index}"]`)?.classList.add('is-hover');
  }

  /** Seçim değişince karo ve satır durumunu yerinde günceller (yeniden çizim yok). */
  function syncSelectionView() {
    const children = state.node ? (state.node.children || []) : [];
    document.querySelectorAll('#dmTreemap .dm-tile').forEach((tile) => {
      const child = children[Number(tile.dataset.index)];
      const on = !!child && state.selection.has(keyOf(state.path.concat(child.name)));
      tile.classList.toggle('is-selected', on);
      if (child && selectable(child)) tile.setAttribute('aria-selected', on ? 'true' : 'false');
      else tile.removeAttribute('aria-selected');
    });
    const entries = currentChildren();
    document.querySelectorAll('#dmList .dm-row').forEach((row) => {
      const entry = entries[Number(row.dataset.row)];
      const box = row.querySelector('input[data-select]');
      const on = !!entry && state.selection.has(keyOf(entry.segments));
      row.classList.toggle('is-selected', on);
      if (box) box.checked = on;
    });
    renderSelection();
  }

  function showTooltip(event, child) {
    const tip = $('dmTooltip');
    const svg = $('dmTreemap');
    if (!tip || !svg) return;
    if (!child) { tip.setAttribute('hidden', ''); return; }
    const percent = state.node && state.node.allocated ? (child.allocated / state.node.allocated) * 100 : 0;
    const detail = child.kind === 'dir'
      ? `${child.files} dosya · ${child.dirs} klasör`
      : (child.kind === 'package' ? `paket · ${child.files} dosya` : (child.kind === 'folded' ? 'özet satırı' : 'dosya'));
    tip.textContent = `${mapName(child.name, state.path.concat(child.name))} — ${bytes(child.allocated)} (${percentText(percent)}) · ${detail}`;
    tip.removeAttribute('hidden');
    const box = svg.getBoundingClientRect();
    const wrapBox = svg.parentElement.getBoundingClientRect();
    let left = event.clientX - wrapBox.left + 12;
    let top = event.clientY - wrapBox.top + 12;
    if (left + tip.offsetWidth > box.width) left = Math.max(0, left - tip.offsetWidth - 24);
    if (top + tip.offsetHeight > box.height + 12) top = Math.max(0, top - tip.offsetHeight - 24);
    tip.style.left = `${left}px`;
    tip.style.top = `${top}px`;
  }

  /* ----------------------------------------------------------------------
   * Liste, breadcrumb, seçim
   * ---------------------------------------------------------------------- */
  function renderBreadcrumb() {
    const nav = $('dmBreadcrumb');
    if (!nav) return;
    // Çıplak "~" yerine okunur ad; yol satırlarında (onay penceresi) `~/…` yazımı korunur.
    const parts = [{ label: state.displayRoot === '~' ? 'Ev klasörü' : state.displayRoot, depth: 0 }];
    state.path.forEach((segment, index) => parts.push({ label: segment, depth: index + 1 }));
    const html = parts.map((part, index) => {
      const last = index === parts.length - 1;
      const button = `<button type="button" data-depth="${part.depth}" class="px-2 py-1 rounded-lg ${last ? 'bg-primary-container font-bold' : 'hover:bg-surface-container-high'} border ${last ? 'border-ink' : 'border-transparent'} truncate max-w-[220px] cursor-pointer" ${last ? 'aria-current="location"' : ''}>${esc(part.label)}</button>`;
      return index === 0 ? button : `<span class="material-symbols-outlined text-[16px] text-on-surface-variant" aria-hidden="true">chevron_right</span>${button}`;
    }).join('');
    nav.innerHTML = html;
    const total = $('dmTotalLabel');
    if (total && state.node) {
      total.textContent = `${bytes(state.node.allocated)} · ${state.node.files} dosya · ${state.node.dirs} klasör`;
    }
  }

  function rowHtml(node, segments, index, percentOf) {
    const kind = kindOf(node);
    const percent = percentOf ? Math.max(0, Math.min(100, (node.allocated / percentOf) * 100)) : 0;
    const key = keyOf(segments);
    const checked = state.selection.has(key);
    const canSelect = selectable(node);
    const isDir = node.kind === 'dir';
    const meta = isDir
      ? `${node.files} dosya`
      : (node.kind === 'package' ? 'paket' : (node.kind === 'folded' ? 'küçük dosyalar' : KIND_TITLES[kind] || 'dosya'));
    const place = placeAt(segments, state.places, state.tab === 'top');
    const placeLine = place ? `<p class="font-label-md text-label-md text-secondary font-bold truncate" title="${esc(place.title)}">${esc(place.title)}</p>` : '';
    const lockBadge = node.protected ? '<span class="material-symbols-outlined text-[16px] text-on-surface-variant" aria-label="Korunan konum" title="Korunan konum: hiçbir biçimde silinmez">lock</span>' : '';
    const checkbox = `<input type="checkbox" data-select="${index}" aria-label="${esc(node.name)} seç" class="w-6 h-6 accent-[#4ECDC4] border border-ink shrink-0" ${checked ? 'checked' : ''} ${canSelect ? '' : 'disabled'}>`;
    const drill = isDir ? `<button type="button" data-drill="${index}" aria-label="${esc(node.name)} klasörüne gir" class="w-7 h-7 rounded-lg border border-ink/30 hover:bg-canvas-soft flex items-center justify-center cursor-pointer shrink-0"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">chevron_right</span></button>` : '';
    const exclude = (node.kind === 'folded' || node.protected) ? '' : `<button type="button" data-exclude="${index}" aria-label="${esc(node.name)} öğesini hariç tut" title="Hariç tut" class="w-7 h-7 rounded-lg border border-ink/30 hover:bg-canvas-soft flex items-center justify-center cursor-pointer shrink-0"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">block</span></button>`;
    const reveal = node.kind === 'folded' ? '' : `<button type="button" data-reveal="${index}" aria-label="${esc(node.name)} öğesini Finder'da göster" class="w-7 h-7 rounded-lg border border-ink/30 hover:bg-canvas-soft flex items-center justify-center cursor-pointer shrink-0"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">folder_open</span></button>`;
    return [
      `<div role="listitem" data-row="${index}" class="dm-row${checked ? ' is-selected' : ''} flex shrink-0 items-center gap-2 p-2 rounded-xl border border-ink/15 bg-surface-container-lowest">`,
      checkbox,
      `<span class="w-7 h-7 rounded-lg border border-ink flex items-center justify-center shrink-0" style="background:${KIND_COLORS[kind] || KIND_COLORS.other};color:#2C3442"><svg class="dm-ico" width="16" height="16" aria-hidden="true" focusable="false"><use href="#dm-i-${kind}"></use></svg></span>`,
      '<div class="flex-1 min-w-0">',
      `<div class="flex items-center justify-between gap-2 min-w-0"><span class="flex items-center gap-1.5 min-w-0"><span class="font-body-sm text-body-sm text-on-surface font-bold truncate" title="${esc(node.name)}">${esc(node.name)}</span>${lockBadge}</span><span class="font-label-md text-label-md text-on-surface font-bold whitespace-nowrap shrink-0">${esc(bytes(node.allocated))}</span></div>`,
      placeLine,
      `<div class="flex items-center gap-2 mt-0.5 min-w-0 overflow-hidden"><span class="dm-bar shrink-0" style="width:${percent.toFixed(1)}%"></span><span class="font-label-sm text-label-sm text-on-surface-variant uppercase whitespace-nowrap truncate">${percentText(percent)} · ${esc(meta)}</span></div>`,
      '</div>',
      drill,
      exclude,
      reveal,
      '</div>',
    ].join('');
  }

  /** Liste boş durumu: haritadaki boş durum çizimiyle aynı desen. */
  function emptyHtml(text) {
    return `<div class="flex flex-col items-center justify-center gap-2 p-4"><img alt="" aria-hidden="true" class="w-48 h-auto" src="assets/illustrations/disk_map_empty.svg"><p class="font-body-sm text-body-sm text-on-surface-variant">${esc(text)}</p></div>`;
  }

  /** Büyük listede yalnız ilk `state.listLimit` satır çizilir; kalanı için "daha göster" satırı. */
  function cappedRows(count, row) {
    const shown = Math.min(count, state.listLimit);
    let html = '';
    for (let index = 0; index < shown; index += 1) html += row(index);
    if (count > shown) {
      html += `<button type="button" data-list-more="1" class="mt-1 px-3 py-2 rounded-xl bg-surface-container-lowest text-on-surface border-2 border-ink shadow-[2px_2px_0px_var(--c-shadow)] font-label-sm text-label-sm uppercase font-bold cursor-pointer">${(count - shown).toLocaleString('tr-TR')} öğe daha göster</button>`;
    }
    return html;
  }

  function renderList() {
    const list = $('dmList');
    if (!list || !state.node) return;
    let html = '';
    if (state.tab === 'folders') {
      const children = state.node.children || [];
      const total = state.node.allocated || 0;
      html = cappedRows(children.length, (index) => rowHtml(children[index], state.path.concat(children[index].name), index, total));
      // DTO katlaması: sunucu çocuk sayısı gelen listeden büyükse "tümünü göster" sun.
      if ((state.node.childCount || 0) > children.filter((child) => child.kind !== 'folded').length && !state.showAll) {
        html += '<button type="button" data-show-all="1" class="mt-1 px-3 py-2 rounded-xl bg-surface-container-lowest text-on-surface border-2 border-ink shadow-[2px_2px_0px_var(--c-shadow)] font-label-sm text-label-sm uppercase font-bold cursor-pointer">Tüm öğeleri göster</button>';
      }
      if (!children.length) html = emptyHtml('Bu klasörde yer kaplayan öğe yok.');
    } else if (state.tab === 'top') {
      const total = state.root ? state.root.allocated : 0;
      html = cappedRows(state.topFiles.length, (index) => {
        const file = state.topFiles[index];
        const node = { name: file.path.join('/'), kind: file.kind === 'package' ? 'package' : 'file', allocated: file.allocated, logical: file.logical, files: 1, dirs: 0, protected: file.protected };
        return rowHtml(node, file.path, index, total);
      });
      if (!state.topFiles.length) html = emptyHtml('Dosya bulunamadı.');
    } else {
      const total = state.root ? state.root.allocated : 0;
      html = state.kinds.map((entry) => {
        const percent = total ? (entry.allocated / total) * 100 : 0;
        return [
          '<div class="p-2.5 rounded-xl border border-ink/15 bg-surface-container-lowest flex flex-col gap-1.5">',
          `<div class="flex items-center justify-between gap-2"><span class="flex items-center gap-2 font-body-sm text-body-sm text-on-surface font-bold"><span class="w-6 h-6 rounded-md border border-ink flex items-center justify-center shrink-0" style="background:${KIND_COLORS[entry.kind] || KIND_COLORS.other};color:#2C3442"><svg class="dm-ico" width="14" height="14" aria-hidden="true" focusable="false"><use href="#dm-i-${entry.kind}"></use></svg></span>${esc(entry.title)}</span><span class="font-label-md text-label-md font-bold">${esc(bytes(entry.allocated))}</span></div>`,
          `<div class="w-full h-2.5 rounded-full bg-canvas border border-ink overflow-hidden"><div class="h-full" style="width:${percent.toFixed(1)}%;background:${KIND_COLORS[entry.kind] || KIND_COLORS.other}"></div></div>`,
          `<span class="font-label-sm text-label-sm text-on-surface-variant uppercase">${percentText(percent)} · ${entry.count} öğe</span>`,
          '</div>',
        ].join('');
      }).join('');
      if (!state.kinds.length) html = emptyHtml('Tür bilgisi yok.');
    }
    list.innerHTML = html;
    renderSelection();
  }

  function renderSelection() {
    const summary = $('dmSelectionSummary');
    const button = $('dmTrashBtn');
    const totals = selectionTotals(state.selection);
    const outside = selectionOutside(state.selection, state.path);
    if (summary) {
      summary.textContent = totals.count
        ? `Seçili: ${totals.count} öğe · ${bytes(totals.bytes)}${outside.count ? ` · ${outside.count} öğe bu klasörün dışında` : ''}`
        : (state.writable ? 'Seçili öğe yok' : 'Bu disk yalnız analiz: taşıma ve silme kapalı');
    }
    if (button) button.disabled = state.busy || !state.writable || totals.count === 0;
    updateSelectAllUi();
  }

  /** Liste başlığı: üç durumlu "Tümünü seç", temizle düğmesi ve ipucu (Türler sekmesinde gizli). */
  function updateSelectAllUi() {
    const header = $('dmListHeader');
    const box = $('dmSelectAll');
    if (!header || !box) return;
    const entries = state.node ? currentChildren() : [];
    header.hidden = state.tab === 'kinds' || entries.length === 0;
    if (header.hidden) return;
    const selectableEntries = bulkSelectable(entries, state.writable, state.places);
    const outside = entries.filter((entry) => selectable(entry.node) && !selectableEntries.includes(entry));
    const leftOut = [];
    if (outside.some((entry) => entry.node.personal)) leftOut.push('kişisel klasörler');
    if (outside.some((entry) => !entry.node.personal)) leftOut.push('uygulama verisi içerenler');
    const selected = selectableEntries.filter((entry) => state.selection.has(keyOf(entry.segments))).length;
    box.disabled = state.busy || selectableEntries.length === 0;
    box.checked = selectableEntries.length > 0 && selected === selectableEntries.length;
    box.indeterminate = selected > 0 && selected < selectableEntries.length;
    const label = $('dmSelectAllLabel');
    if (label) label.textContent = `Tümünü seç (${selectableEntries.length})`;
    const clear = $('dmClearSelection');
    if (clear) clear.disabled = state.busy || state.selection.size === 0;
    const hint = $('dmListHint');
    if (hint) {
      const loaded = ((state.node && state.node.children) || []).filter((child) => child.kind !== 'folded').length;
      const truncated = state.tab === 'folders' && (state.node.childCount || 0) > loaded && !state.showAll;
      const base = truncated
        ? `Tek tık seçer · çift tık klasöre girer · yalnız yüklü ${selectableEntries.length} öğe seçilir ("Tüm öğeleri göster" ile gerisini yükle).`
        : 'Tek tık seçer · çift tık klasöre girer';
      hint.textContent = leftOut.length ? `${base} · Toplu seçime girmez: ${leftOut.join(', ')}.` : base;
    }
  }

  function renderTabs() {
    const tabs = Array.from(document.querySelectorAll('#dmTabs [data-tab]'));
    tabs.forEach((tab) => {
      const active = tab.dataset.tab === state.tab;
      tab.setAttribute('aria-selected', active ? 'true' : 'false');
      tab.classList.toggle('bg-primary-container', active);
      tab.classList.add('border');
      tab.classList.toggle('border-ink', active);
      tab.classList.toggle('bg-surface-container-lowest', !active);
      // Seçili sekmede soluk kenarlık ve hover zemini kalmaz (üzerine gelince seçili görünüm bozulmasın).
      tab.classList.toggle('border-ink/30', !active);
      tab.classList.toggle('hover:bg-canvas-soft', !active);
    });
  }

  // `animate`: karolar yalnız ilk yüklemede kademeli kurulur; klasöre inişte anında çizilir (her inişte ~1 sn beklemek yok).
  function renderAll(animate = false) {
    renderBreadcrumb();
    renderTabs();
    renderList();
    renderTreemap(animate);
    const note = $('dmIssuesNote');
    if (note) {
      if (state.issues && state.issues.length) {
        note.textContent = `${state.issues.length} öğe okunamadı ve atlandı (ör. ${state.issues[0]}).`;
        note.removeAttribute('hidden');
      } else {
        note.setAttribute('hidden', '');
      }
    }
  }

  /** Haritadaki karoların karşılığı: geçerli klasörün çocukları (sekmeden bağımsız). */
  function childEntries() {
    return ((state.node && state.node.children) || []).map((child) => ({ node: child, segments: state.path.concat(child.name) }));
  }

  /** Görünen listenin öğeleri: Klasörler / Büyük Dosyalar sekmesi (Türler seçilemez). */
  function currentChildren() {
    if (state.tab === 'kinds') return [];
    if (state.tab === 'top') {
      return state.topFiles.map((file) => ({ node: { name: file.path.join('/'), kind: file.kind === 'package' ? 'package' : 'file', allocated: file.allocated, logical: file.logical, protected: file.protected }, segments: file.path }));
    }
    return childEntries();
  }

  /* ----------------------------------------------------------------------
   * Seçim (spec Faz 5): tek dokunuş seçer, çift tık girer; tümünü seç; Shift+tık aralık.
   * Mantık saf modülde (diskmap-logic.js); burada yalnız arayüze bağlanır.
   * ---------------------------------------------------------------------- */
  function notify(message) {
    ui().motion.showInlineAlert($('dmList'), message, 'warning', 8000);
  }

  function shakeEntry(index, source) {
    if (ui().motion.isReduceMotionActive()) return;
    const selector = source === 'tile' ? `#dmTreemap .dm-tile[data-index="${index}"]` : `#dmList .dm-row[data-row="${index}"]`;
    const el = document.querySelector(selector);
    if (!el) return;
    el.classList.add('animate-shake');
    setTimeout(() => el.classList.remove('animate-shake'), 540);
  }

  function describeSelection(result) {
    const parts = [];
    if (result.added) parts.push(`${result.added} öğe seçildi`);
    if (result.absorbed) parts.push(`${result.absorbed} alt öğe üst klasöre katıldı`);
    if (result.blocked && result.blocked.length) parts.push(`${result.blocked.length} öğe, seçili üst klasörün içinde olduğu için eklenmedi`);
    const skippedOther = (result.skippedProtected || 0) - (result.skippedPersonal || 0) - (result.skippedManaged || 0);
    if (skippedOther > 0) parts.push(`${skippedOther} korunan veya özet satırı atlandı`);
    const leftOut = [];
    if (result.skippedPersonal) leftOut.push(`${result.skippedPersonal} kişisel klasör`);
    if (result.skippedManaged) leftOut.push(`uygulama verisi içeren ${result.skippedManaged} öğe`);
    if (leftOut.length) parts.push(`${leftOut.join(' ve ')} toplu seçime dahil değil; tek tek seçebilirsiniz`);
    return parts.join(' · ');
  }

  /** Seçim sonucunu uygular; yalnız dikkat çeken durumlar (emilme, engel, atlanan) satır içi bantla bildirilir. */
  function applySelection(result) {
    state.selection = result.selection;
    syncSelectionView();
    if (!state.writable) {
      notify(READONLY_MESSAGE); // salt okunur kökte hiçbir öğe seçilemez; "korunan" demek yanıltır
    } else if (result.absorbed || (result.blocked && result.blocked.length) || result.skippedProtected) {
      notify(`${describeSelection(result)}.`);
    }
  }

  /** entries: dokunulan listenin öğeleri (harita: childEntries, liste: currentChildren); on: true seç, false bırak, yoksa değiştir. */
  function toggleEntry(entries, index, source, on) {
    const entry = entries[index];
    if (!entry) return;
    if (!selectable(entry.node)) {
      if (!state.writable) notify(READONLY_MESSAGE);
      else notify(entry.node.kind === 'folded' ? FOLDED_MESSAGE : PROTECTED_MESSAGE);
      shakeEntry(index, source);
      return;
    }
    const key = keyOf(entry.segments);
    const wantOn = on === undefined ? !state.selection.has(key) : on;
    if (wantOn) {
      applySelection(normalizeSelection(state.selection, [entry], state.writable));
    } else {
      const next = new Map(state.selection);
      next.delete(key);
      state.selection = next;
      syncSelectionView();
    }
  }

  /**
   * Tek dokunuş seçer / bırakır; Shift+tık aralık seçer; klasörde çift tık içine girer.
   * Çift tığın ilk tıkı klasörü seçmişti: girmeden önce geri alınır (aksi hâlde içeride
   * seçtiğin dosya "seçili üst klasörün içinde" diye reddedilirdi).
   */
  function activateEntry(entries, index, source, event) {
    if (state.busy) return;
    const entry = entries[index];
    if (!entry) return;
    const key = keyOf(entry.segments);
    const anchor = state.anchorKey ? entries.findIndex((item) => keyOf(item.segments) === state.anchorKey) : -1;
    if (event.shiftKey && anchor >= 0 && anchor !== index) {
      applySelection(rangeSelect(entries, anchor, index, state.writable, state.selection, state.places));
      return;
    }
    if (event.detail >= 2 && entry.node.kind === 'dir') {
      if (state.tapUndo && state.tapUndo.key === key) {
        state.selection = state.tapUndo.selection;
        syncSelectionView();
      }
      drill(entry.segments);
      return;
    }
    state.anchorKey = key;
    state.tapUndo = { key, selection: state.selection }; // Map hep yenisiyle değişir: referans = anlık görüntü
    toggleEntry(entries, index, source);
  }

  function selectAllVisible() {
    const entries = currentChildren();
    if (!entries.length || state.busy) return;
    applySelection(selectAll(entries, state.writable, state.selection, state.places));
  }

  function deselectVisible() {
    const next = new Map(state.selection);
    currentChildren().forEach((entry) => next.delete(keyOf(entry.segments)));
    state.selection = next;
    syncSelectionView();
  }

  function clearSelection() {
    if (!state.selection.size) return;
    state.selection = new Map();
    state.anchorKey = '';
    syncSelectionView();
  }

  /* ----------------------------------------------------------------------
   * IPC: tarama, çocuklar, taşıma, Finder
   * ---------------------------------------------------------------------- */
  /** Sekme listesiyle birlikte değişir: satır tıklamaları `state.tab`e göre okunur. */
  function showTab(tab) {
    state.tab = tab;
    state.listLimit = LIST_PAGE;
    renderTabs();
    renderList();
  }

  async function loadNode(segments, limit, animate = false) {
    const scanId = state.scanId;
    const revision = state.exclusionRevision;
    if (!scanId || state.invalidated) return false;
    const res = await ui().invokeTauriDetailed('get_disk_map_children', { scanId, path: segments, depth: CHILD_DEPTH, limit });
    if (scanId !== state.scanId || revision !== state.exclusionRevision) return false;
    if (!res.ok) {
      ui().showInvokeError($('dmRescanBtn'), res);
      return false;
    }
    state.node = res.data;
    state.focus = 0;
    if (keyOf(segments) !== keyOf(state.path)) state.listLimit = LIST_PAGE;
    state.path = segments.slice();
    state.hover = -1;
    renderAll(animate);
    return true;
  }

  /** Ekran okuyucuya duyuru: canlı bölge önce boşaltılır, aynı metin tekrar da okunur. */
  function announce(message) {
    const live = $('dmAnnouncer');
    if (!live) return;
    live.textContent = '';
    setTimeout(() => {
      live.textContent = message;
    }, 60);
  }

  /** Liste ve breadcrumb yeniden çizilince odak gövdeye düşmesin: liste bölgesine taşınır. */
  function focusList() {
    const list = $('dmList');
    if (!list) return;
    if (!list.hasAttribute('tabindex')) list.setAttribute('tabindex', '-1');
    list.focus({ preventScroll: true });
  }

  async function drill(segments) {
    if (state.busy) return;
    state.showAll = false;
    if (!(await loadNode(segments, CHILD_LIMIT))) return;
    focusList();
    const name = state.path.length ? state.path[state.path.length - 1] : 'kök klasör';
    announce(`Klasöre girildi: ${name}, ${currentChildren().length} öğe`);
  }

  /* ----------------------------------------------------------------------
   * Tanınan klasörler bölümü: ad, boyut, içerik ve küçültme yolu. Yalnız bilgi verir; komut kopyalanır, çalıştırılmaz.
   * ---------------------------------------------------------------------- */
  const PLACE_BUTTON = 'dm-volume-action rounded-xl border-2 border-ink bg-surface-container-lowest text-on-surface px-3 py-1.5 font-label-sm text-label-sm font-bold cursor-pointer';

  function placeHtml(place, index) {
    const where = `${state.displayRoot}${place.path.map((segment) => `/${segment}`).join('')}`;
    const unread = place.incomplete
      ? `<p class="font-body-sm text-body-sm maccare-measure"><strong>${placeMeasured(place) ? 'Tam ölçülemedi:</strong> klasörün bir kısmı' : 'Ölçülemedi:</strong> klasör'} okunamadı. Çoğu zaman Sistem Ayarları → Gizlilik ve Güvenlik → Tam Disk Erişimi'nde MacCare'i açıp yeniden taramak yeter.</p>`
      : '';
    const command = place.command
      ? `<code class="font-mono text-body-sm px-2 py-0.5 rounded-lg border border-ink/30 bg-canvas">${esc(place.command)}</code><button type="button" data-place-copy="${index}" aria-label="Kopyala: ${esc(place.command)}" class="${PLACE_BUTTON}">Kopyala</button>`
      : '';
    // Ölçülemeyen klasör ağaçta yoktur: haritada gösterilecek bir yeri olmaz.
    const open = place.path.length && placeMeasured(place)
      ? `<button type="button" data-place-open="${index}" aria-label="Haritada göster: ${esc(place.title)}" class="${PLACE_BUTTON}">Haritada göster</button>`
      : '';
    // Satır bir `section`: kopyalama uyarısı (`showInlineAlert`) en yakın section'a, yani bu satıra konur.
    return [
      '<li><section class="flex flex-col gap-1.5 p-3 rounded-xl border border-ink/15">',
      `<div class="flex items-baseline justify-between gap-2 flex-wrap"><h3 class="font-body-md text-body-md font-bold">${esc(place.title)}</h3><span class="font-label-lg text-label-lg font-bold whitespace-nowrap">${esc(placeSizeText(place, bytes))}</span></div>`,
      `<p class="font-body-sm text-body-sm text-on-surface-variant">${place.path.length ? '' : 'Taradığınız konum bu klasörde: '}${esc(where)}</p>`,
      `<p class="font-body-sm text-body-sm maccare-measure">${esc(place.what)}</p>`,
      `<p class="font-body-sm text-body-sm maccare-measure"><strong>Yer açmak için:</strong> ${esc(place.advice)}</p>`,
      unread,
      command || open ? `<div class="flex items-center gap-2 flex-wrap">${command}${open}</div>` : '',
      '</section></li>',
    ].join('');
  }

  function renderPlaces() {
    const shown = visiblePlaces(state.places);
    $('dmKnownPanel').hidden = shown.length === 0;
    $('dmKnownSummary').textContent = shown.length ? placesSummary(shown, bytes) : 'Tanınan klasörler';
    const html = shown.map(placeHtml).join('');
    $('dmKnownRows').innerHTML = html;
  }

  /** Komutu panoya koyar. Pano kapalıysa komut seçili bırakılır ki ⌘C ile alınabilsin. */
  async function copyCommand(button) {
    const code = button.parentElement.querySelector('code');
    const selection = window.getSelection();
    let copied = true;
    try {
      await navigator.clipboard.writeText(code.textContent);
    } catch (error) {
      selection.selectAllChildren(code);
      copied = document.execCommand('copy');
      if (copied) selection.removeAllRanges();
    }
    if (copied) {
      ui().motion.buttonResult(button, true, { label: 'Kopyalandı ✓' });
      announce('Komut kopyalandı');
    } else {
      ui().motion.showInlineAlert(button, 'Kopyalanamadı. Komut seçili: ⌘C ile kopyalayın.', 'warning', 8000);
    }
  }

  /** Klasörü haritada açar; içine girilemeyeni (paket) bulunduğu klasörde gösterir. */
  async function showPlace(place) {
    if (state.busy) return;
    showTab('folders');
    await drill(place.folder ? place.path : place.path.slice(0, -1));
    $('dmBreadcrumb').scrollIntoView({ block: 'start' });
  }

  function resetResults() {
    state.selection = new Map();
    state.anchorKey = '';
    state.tapUndo = null;
    state.node = null;
    state.root = null;
    state.scanId = null;
    state.path = [];
    state.topFiles = [];
    state.kinds = [];
    state.places = [];
    renderPlaces();
    state.hover = -1;
    resetSpace();
    ui().resetScanFlow(PANE);
    state.invalidated = false;
  }

  function clearVolume() {
    state.volume = null; state.unavailableVolume = false;
    if (!state.busy) $('dmScanBtn').disabled = false;
    document.querySelectorAll('#dmExternalVolumes button').forEach(b => b.setAttribute('aria-pressed', 'false'));
  }

  async function listVolumes(chips) {
    const button = $('dmVolumesBtn'), group = $('dmExternalVolumes'), status = $('dmVolumesStatus');
    if (state.busy || button.disabled) return;
    button.disabled = true;
    const previous = state.volume;
    if (previous) { state.unavailableVolume = true; $('dmScanBtn').disabled = true; }
    group.replaceChildren();
    status.textContent = 'Bağlı birimler okunuyor…';
    try {
      const result = await ui().invokeTauriDetailed('list_disk_volumes');
      if (!result.ok || !Array.isArray(result.data)) {
        status.textContent = 'Birim listesi okunamadı. Tekrar deneyebilirsin.'; return;
      }
      const rows = result.data.filter(r => r && typeof r.path === 'string' && typeof r.name === 'string'
        && typeof r.identity?.device === 'string' && typeof r.identity?.inode === 'string');
      for (const row of rows) {
        const b = document.createElement('button');
        b.type = 'button'; b.className = 'dm-volume-action rounded-xl border-2 border-ink bg-surface-container-lowest text-on-surface px-3 py-1.5 font-body-sm';
        b.textContent = row.name + (row.trashSupported ? ' · Çöp desteği var' : ' · Yalnız analiz');
        b.setAttribute('aria-pressed', 'false');
        b.addEventListener('click', () => {
          if (state.busy) return;
          clearVolume(); state.folder = row.path; state.volume = row.identity;
          $('dmScopeLabel').textContent = row.path; b.setAttribute('aria-pressed', 'true');
          ui().syncChipGroupActive(chips, () => false);
        });
        group.append(b);
        if (previous && previous === state.volume && state.folder === row.path &&
            previous.device === row.identity.device && previous.inode === row.identity.inode) {
          state.unavailableVolume = false; $('dmScanBtn').disabled = state.busy;
          b.setAttribute('aria-pressed', 'true'); $('dmScopeLabel').textContent = row.path;
        }
      }
      if (previous && previous === state.volume && state.unavailableVolume) {
        $('dmScopeLabel').textContent = state.folder + ' (bağlantı değişti)';
        status.textContent = 'Seçilen birim artık doğrulanamadı. Başka bir konum seç veya birimleri yeniden listele.'; return;
      }
      status.textContent = rows.length ? 'Bir birim seç, ardından Haritayı Çıkar’a bas. Harici diskler Disk Haritası’nda yalnızca analiz edilir.'
        : 'Haritalanabilecek bağlı yerel birim bulunamadı.';
    } finally { button.disabled = state.busy; }
  }

  function resetSpace() {
    $('dmSpaceDetails').hidden = true; $('dmSpaceMetrics').replaceChildren(); $('dmSnapshotDetails').replaceChildren();
    $('dmSpaceStatus').textContent = ''; $('dmSpaceBtn').disabled = false;
  }

  async function showSpace() {
    const id = state.scanId, button = $('dmSpaceBtn'), status = $('dmSpaceStatus');
    if (id === null || button.disabled || state.busy) return;
    resetSpace(); button.disabled = true; status.textContent = 'Birim bilgisi okunuyor…';
    try {
      const result = await ui().invokeTauriDetailed('get_disk_volume_space', { scanId: id });
      if (id !== state.scanId || state.busy) return;
      if (!result.ok || !result.data) { status.textContent = 'Alan bilgisi okunamadı. Disk değişmiş veya çıkarılmış olabilir.'; return; }
      const r = result.data, list = $('dmSpaceMetrics');
      // Takas yalnız başlangıç diskinde vardır; başka diskte satırı hiç yazılmaz.
      const swap = Number.isSafeInteger(r.swap) ? [[swapLabel(r.swap, r.unaccounted), r.swap]] : [];
      for (const [label, value] of [['Toplam kapasite', r.total], ['Birimde kullanılan', r.used],
        ['Seçilen konumda taranan', r.scanned], ['Tarama dışında kalan fark', r.unaccounted], ...swap,
        ['Geri kazanılabilir (tahmin)', r.purgeableEstimate]]) {
        const pair = document.createElement('div'), key = document.createElement('dt'), v = document.createElement('dd');
        key.textContent = label;
        v.textContent = Number.isSafeInteger(value) && value >= 0 ? bytes(value) : 'Ölçülemedi';
        pair.append(key, v); list.append(pair);
      }
      const wrap = $('dmSnapshotDetails'), dates = r.snapshots;
      if (Array.isArray(dates) && dates.length) {
        const details = document.createElement('details'), summary = document.createElement('summary'), items = document.createElement('ul');
        summary.textContent = 'Yerel Time Machine anlık görüntüleri (' + dates.length + ') · Tarihleri göster';
        for (const date of dates) { const li = document.createElement('li'); li.textContent = date; items.append(li); }
        details.append(summary, items); wrap.append(details);
      } else {
        wrap.textContent = !r.apfs ? 'Bu birim APFS değil; yerel APFS anlık görüntüleri gösterilmez.'
          : (Array.isArray(dates) ? 'Yerel Time Machine anlık görüntüsü yok (0).' : 'Yerel Time Machine anlık görüntüleri okunamadı.');
      }
      $('dmSpaceDetails').hidden = false;
      status.textContent = 'Bu bilgiler yalnızca okunur. Anlık görüntülerin boyutu ölçülmez.';
    } finally { if (id === state.scanId) button.disabled = false; }
  }

  function setBusy(busy) {
    state.busy = busy;
    if (!busy && state.invalidated) resetResults();
    ['dmScanBtn', 'dmSelectFolderBtn', 'dmVolumesBtn', 'dmTrashBtn', 'dmRescanBtn'].forEach((id) => {
      const el = $(id);
      if (el) el.disabled = busy || (id === 'dmScanBtn' && state.unavailableVolume) || (id === 'dmTrashBtn' && (!state.writable || state.selection.size === 0));
    });
    updateSelectAllUi();
  }

  async function startScan(trigger) {
    if (state.busy || state.unavailableVolume) return;
    resetSpace();
    setBusy(true);
    const entriesEl = $('dmProgEntries');
    const bytesEl = $('dmProgBytes');
    const currentEl = $('dmProgCurrent');
    if (entriesEl) entriesEl.textContent = '0';
    if (bytesEl) bytesEl.textContent = '0 B';
    if (currentEl) currentEl.textContent = state.folder ? state.folder : '~';
    const core = window.__TAURI__ && window.__TAURI__.core;
    const onProgress = core && typeof core.Channel === 'function' ? new core.Channel() : null;
    if (onProgress) {
      onProgress.onmessage = (progress) => {
        if (entriesEl) entriesEl.textContent = Number(progress.entries || 0).toLocaleString('tr-TR');
        if (bytesEl) bytesEl.textContent = bytes(progress.bytes);
        if (currentEl) currentEl.textContent = progress.current || '~';
      };
    }
    try {
      const result = await ui().runScanFlow(PANE, () => ui().invokeTauriDetailed('start_disk_map_scan', { folder: state.folder || null, volume: state.volume, onProgress }));
      if (!result || result.ok === false) {
        ui().showInvokeError(trigger, result);
        return;
      }
      if (state.invalidated) return;
      const data = result.data;
      state.scanId = data.scanId;
      state.rootPath = data.rootPath;
      state.displayRoot = data.displayRoot;
      state.rootIsHome = !!data.rootIsHome;
      state.writable = !!data.writable;
      state.root = data.root;
      state.node = data.root;
      state.focus = 0;
      state.path = [];
      state.topFiles = data.topFiles || [];
      state.kinds = data.kinds || [];
      state.places = data.knownPlaces || [];
      $('dmKnownPanel').open = false;
      renderPlaces();
      state.issues = data.issues || [];
      state.selection = new Map();
      state.anchorKey = '';
      state.tapUndo = null;
      state.tab = 'folders';
      state.hover = -1;
      state.showAll = false;
      state.listLimit = LIST_PAGE;
      renderAll();
      // Kök bir seviye derin gelir; iç içe harita dokusu için iki seviye iste.
      await loadNode([], CHILD_LIMIT, true);
      ui().motion.applyOperationMotion('scan_complete', $('dmTreemap'), { active: true });
      const heading = $('dmBreadcrumb');
      if (heading) heading.setAttribute('tabindex', '-1');
      if (heading) heading.focus({ preventScroll: true });
      if (state.node) announce(`Tarama bitti: ${bytes(state.node.allocated)}, ${state.node.files} dosya, ${state.node.dirs} klasör`);
    } finally {
      setBusy(false);
    }
  }

  async function trashSelected(button) {
    if (state.busy || !state.selection.size) return;
    const entries = Array.from(state.selection.values());
    let total = 0;
    entries.forEach((entry) => { total += entry.bytes; });
    const hasDir = entries.some((entry) => entry.isDir);
    const warnings = selectionWarnings(entries, state.places);
    if (hasDir) warnings.push('Klasörler tüm içerikleriyle birlikte temizlenir.');
    if (entries.length >= BULK_WARN_COUNT) warnings.push(`Çok sayıda öğe seçili (${entries.length}). Listeyi gözden geçirdiğinizden emin olun.`);
    const details = entries.slice(0, 20).map((entry) => `${state.displayRoot}/${entry.segments.join('/')}`);
    if (entries.length > 20) details.push(`… ve ${entries.length - 20} öğe daha`);
    const revision = state.exclusionRevision;
    const confirmed = await ui().showConfirmModal({
      title: 'Seçilen öğeler temizlensin mi?',
      irreversibleText: 'Bu işlem geri alınamaz. Seçilen öğeler Çöp Sepeti\'ne gitmeden silinir. Klasör seçiliyse taramadan sonra klasöre eklenen dosyalar da silinir.',
      description: `${entries.length} öğe (${bytes(total)}) temizlenecek.`,
      warningText: warnings.length ? warnings.join(' ') : null,
      details,
      confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
      disposal: true,
    });
    if (!confirmed || revision !== state.exclusionRevision) return;
    const mode = confirmed;
    ui().motion.setButtonBusy(button, true, ui().busyText(mode));
    setBusy(true);
    try {
      const res = await ui().invokeTauriDetailed('trash_disk_map_items', { scanId: state.scanId, paths: entries.map((entry) => entry.segments), mode });
      ui().motion.setButtonBusy(button, false);
      if (!res.ok) {
        ui().showInvokeError(button, res);
        return;
      }
      const report = res.data || {};
      state.selection = new Map();
      if (report.root) state.root = report.root;
      if (Array.isArray(report.kinds)) state.kinds = report.kinds;
      if (Array.isArray(report.knownPlaces)) state.places = report.knownPlaces;
      renderPlaces();
      const movedCount = report.movedCount || 0;
      const issues = Array.isArray(report.issues) ? report.issues : [];
      const notes = Array.isArray(report.notes) ? report.notes : [];
      // Diğer ekranlarla aynı kalıp: kısmi ya da boş sonuç TEK hata bandıyla bildirilir. Ayrı bir
      // hata bandı + başarı bandı aynı karta kenetlenip birbirini siliyordu (ret nedeni kayboluyordu).
      if (issues.length || movedCount === 0) {
        const parts = [`${movedCount} öğe ${ui().doneText(mode)}`];
        if (issues.length) parts.push(`${issues.length} öğe ${ui().failText(mode)}`);
        ui().showResultMotion(button, false, ui().withNotes(`${parts.join(', ')}. İlk sorun: ${issues[0] || 'bilinmiyor'}`, notes));
      } else {
        ui().showResultMotion(button, true, ui().withNotes(`${movedCount} öğe ${ui().doneText(mode)} · ${bytes(report.freedBytes)}.${ui().trashSpaceNote(mode)}`, notes), { metrics: { items: report.movedCount || 0, bytes: report.freedBytes || 0 } });
      }
      // Geçerli klasör ağaçta hâlâ var (yalnız çocuklar seçilebilir); yerinde yenile.
      const ok = await loadNode(state.path, state.showAll ? 0 : CHILD_LIMIT);
      if (!ok) await loadNode([], CHILD_LIMIT);
      // En büyük dosyalar listesini de ayıkla (taşınanlar düşer).
      const moved = new Set(entries.map((entry) => keyOf(entry.segments)));
      state.topFiles = state.topFiles.filter((file) => !moved.has(keyOf(file.path)) && !entries.some((entry) => entry.isDir && keyOf(file.path).startsWith(`${keyOf(entry.segments)}/`)));
      renderList();
    } finally {
      setBusy(false);
    }
  }

  async function reveal(segments, trigger) {
    const path = segments.length ? `${state.rootPath}/${segments.join('/')}` : state.rootPath;
    const res = await ui().invokeTauriDetailed('open_in_finder', { path });
    if (!res.ok) {
      ui().showInvokeError(trigger, res);
    } else if (res.data && res.data.ok === false) {
      ui().showResultMotion(trigger, false, 'Finder\'da açılamadı');
    } else {
      ui().motion.applyOperationMotion('open_in_finder', trigger);
    }
  }

  async function excludeEntry(segments, trigger) {
    const cleanRoot = (state.rootPath || '').replace(/\/+$/, '');
    const path = state.rootIsHome && segments.length
      ? `~/${segments.join('/')}`
      : (segments.length ? `${cleanRoot}/${segments.join('/')}` : cleanRoot);
    if (!path) return;
    const res = await ui().invokeTauriDetailed('add_excluded_path', { path });
    if (!res.ok) {
      ui().showInvokeError(trigger, res);
      return;
    }
    const list = res.data?.excludedPaths ?? res.data?.excluded_paths;
    if (Array.isArray(list)) {
      window.dispatchEvent(new CustomEvent('maccare:excluded-paths-changed', { detail: { excludedPaths: list } }));
    }
    ui().showResultMotion(trigger, true, `Hariç tutulanlara eklendi: ${path}`);
  }

  async function updateDiskRing() {
    const metrics = await ui().invokeTauri('get_system_metrics');
    const fill = $('dmDiskRingFill');
    const text = $('dmDiskRingText');
    const detail = $('dmDiskRingDetail');
    if (!metrics || !fill) return;
    const used = metrics.diskUsedGb ?? metrics.disk_used_gb ?? 0;
    const total = metrics.diskTotalGb ?? metrics.disk_total_gb ?? 0;
    const pct = total > 0 ? Math.max(0, Math.min(100, (used / total) * 100)) : 0;
    const circumference = 2 * Math.PI * 32;
    fill.setAttribute('stroke-dasharray', `${((pct / 100) * circumference).toFixed(1)} ${circumference.toFixed(1)}`);
    if (text) text.textContent = `%${Math.round(pct)}`;
    if (detail) detail.textContent = `${used.toFixed(0)} GB kullanılan · ${Math.max(0, total - used).toFixed(0)} GB boş`;
  }

  /* ----------------------------------------------------------------------
   * Kurulum
   * ---------------------------------------------------------------------- */
  function paneVisible() {
    const pane = $(PANE);
    return !!pane && !pane.classList.contains('hidden');
  }

  function init() {
    const pane = $(PANE);
    if (!pane || !ui()) return;

    const chips = Array.from(document.querySelectorAll('#dmScopeChips [data-folder]'));
    const scopeLabel = $('dmScopeLabel');
    $('dmVolumesBtn')?.addEventListener('click', () => listVolumes(chips));
    $('dmSpaceBtn')?.addEventListener('click', showSpace);
    chips.forEach((chip) => {
      chip.addEventListener('click', () => {
        if (state.busy) return;
        clearVolume(); state.folder = chip.dataset.folder || '';
        if (scopeLabel) scopeLabel.textContent = state.folder ? `~/${state.folder}` : '~';
        ui().syncChipGroupActive(chips, (c) => c === chip);
        ui().motion.applyOperationMotion('select_folder', chip, { label: 'SEÇİLDİ' });
      });
    });
    $('dmSelectFolderBtn')?.addEventListener('click', async () => {
      const res = await ui().invokeTauriDetailed('pick_folder');
      if (!res.ok) { ui().showInvokeError($('dmSelectFolderBtn'), res); return; }
      const picked = typeof res.data === 'string' ? res.data : null;
      if (!picked) { ui().motion.showInlineAlert($('dmSelectFolderBtn'), 'Klasör seçilmedi', 'info', 6000); return; }
      clearVolume(); state.folder = picked;
      if (scopeLabel) scopeLabel.textContent = picked;
      ui().syncChipGroupActive(chips, () => false);
    });
    window.addEventListener('maccare:excluded-paths-changed', () => {
      state.exclusionRevision++;
      if (!state.scanId && !state.busy) return;
      state.invalidated = true;
      if (!state.busy) resetResults();
      announce('Hariç tutulan yollar değişti. Güncel sonuçlar için yeniden tarayın.');
    });
    $('dmScanBtn')?.addEventListener('click', () => startScan($('dmScanBtn')));
    $('dmCancelBtn')?.addEventListener('click', () => { ui().invokeTauri('cancel_disk_map_scan'); });
    $('dmRescanBtn')?.addEventListener('click', () => {
      if (state.busy) return;
      resetResults();
    });
    $('dmRevealBtn')?.addEventListener('click', () => reveal(state.path, $('dmRevealBtn')));
    $('dmTrashBtn')?.addEventListener('click', () => trashSelected($('dmTrashBtn')));
    $('dmKnownRows')?.addEventListener('click', (event) => {
      const copy = event.target.closest('[data-place-copy]');
      const open = event.target.closest('[data-place-open]');
      if (copy) copyCommand(copy);
      else if (open) showPlace(visiblePlaces(state.places)[Number(open.dataset.placeOpen)]);
    });

    $('dmBreadcrumb')?.addEventListener('click', (event) => {
      const button = event.target.closest('[data-depth]');
      if (!button) return;
      drill(state.path.slice(0, Number(button.dataset.depth)));
    });
    document.querySelectorAll('#dmTabs [data-tab]').forEach((tab) => {
      tab.addEventListener('click', () => showTab(tab.dataset.tab || 'folders'));
    });

    const list = $('dmList');
    list?.addEventListener('change', (event) => {
      const input = event.target;
      if (!input || !input.dataset || input.dataset.select === undefined) return;
      if (state.busy) { input.checked = !input.checked; return; }
      toggleEntry(currentChildren(), Number(input.dataset.select), 'row', input.checked);
    });
    list?.addEventListener('click', async (event) => {
      const drillBtn = event.target.closest('[data-drill]');
      if (drillBtn) { await drill(state.path.concat(state.node.children[Number(drillBtn.dataset.drill)].name)); return; }
      const excludeBtn = event.target.closest('[data-exclude]');
      if (excludeBtn) {
        const entry = currentChildren()[Number(excludeBtn.dataset.exclude)];
        if (entry) await excludeEntry(entry.segments, excludeBtn);
        return;
      }
      const revealBtn = event.target.closest('[data-reveal]');
      if (revealBtn) {
        const entry = currentChildren()[Number(revealBtn.dataset.reveal)];
        if (entry) await reveal(entry.segments, revealBtn);
        return;
      }
      if (event.target.closest('[data-list-more]')) {
        state.listLimit += LIST_PAGE;
        renderList();
        focusList();
        announce('Daha fazla öğe gösterildi');
        return;
      }
      if (event.target.closest('[data-show-all]')) {
        state.showAll = true;
        if (await loadNode(state.path, 0)) {
          focusList();
          announce('Tüm öğeler gösterildi');
        }
        return;
      }
      if (event.target.closest('input[data-select]')) return; // onay kutusu 'change' ile işlenir
      const row = event.target.closest('.dm-row');
      if (row) activateEntry(currentChildren(), Number(row.dataset.row), 'row', event);
    });
    list?.addEventListener('mouseover', (event) => {
      const row = event.target.closest('[data-row]');
      if (!row || state.tab !== 'folders') return;
      setHover(Number(row.dataset.row));
    });
    list?.addEventListener('mouseleave', () => setHover(-1));

    const svg = $('dmTreemap');
    svg?.addEventListener('mousemove', (event) => {
      const tile = event.target.closest('.dm-tile');
      const index = tile ? Number(tile.dataset.index) : -1;
      if (index !== state.hover) setHover(index);
      showTooltip(event, index >= 0 ? state.node.children[index] : null);
    });
    svg?.addEventListener('mouseleave', () => {
      setHover(-1);
      showTooltip(null, null);
    });
    svg?.addEventListener('click', (event) => {
      const tile = event.target.closest('.dm-tile');
      if (!tile) return;
      const index = Number(tile.dataset.index);
      setRoving(index);
      activateEntry(childEntries(), index, 'tile', event);
    });
    svg?.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      if (state.path.length) drill(state.path.slice(0, -1));
    });
    svg?.parentElement.addEventListener('focusin', (event) => {
      const tile = event.target.closest('.dm-tile');
      if (!tile) return;
      const index = Number(tile.dataset.index);
      setRoving(index);
      // Klavye odağında da ipucu: karonun sol üst köşesine yakın gösterilir.
      const rect = tile.getBoundingClientRect();
      showTooltip({ clientX: rect.left + 8, clientY: rect.top + 8 }, state.node && state.node.children ? state.node.children[index] : null);
    });
    svg?.parentElement.addEventListener('focusout', () => showTooltip(null, null));
    svg?.addEventListener('keydown', (event) => {
      const tile = event.target.closest('.dm-tile');
      if (!tile) return;
      const index = Number(tile.dataset.index);
      const moves = new Map([['ArrowRight', 1], ['ArrowDown', 1], ['ArrowLeft', -1], ['ArrowUp', -1], ['Home', 'first'], ['End', 'last']]);
      if (moves.has(event.key)) {
        event.preventDefault();
        const next = neighbourTile(index, moves.get(event.key));
        if (next >= 0) focusTile(next);
      } else if (event.key === ' ') {
        event.preventDefault(); // sayfa kaymasın; Space = seç / bırak (Shift+Space aralık)
        activateEntry(childEntries(), index, 'tile', { shiftKey: event.shiftKey, detail: 1 });
      } else if (event.key === 'Enter') {
        event.preventDefault();
        const child = state.node.children[index];
        if (child && child.kind === 'dir') drill(state.path.concat(child.name));
      }
    });

    // Yazı alanları klavyeyi kendine alır; onay kutusu/radyo/düğme almaz.
    const isEditable = (target) => !!target && (
      target.isContentEditable
      || target.tagName === 'TEXTAREA'
      || target.tagName === 'SELECT'
      || (target.tagName === 'INPUT' && !['checkbox', 'radio', 'button'].includes(target.type))
    );
    document.addEventListener('keydown', (event) => {
      if (!paneVisible() || !state.node || state.busy || isEditable(event.target)) return;
      const modal = $('confirmModal');
      if (modal && !modal.classList.contains('hidden')) return; // onay penceresi klavyeyi kendine alır
      if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'a') {
        event.preventDefault();
        selectAllVisible();
      } else if (event.key === 'Backspace' && state.path.length) {
        event.preventDefault();
        drill(state.path.slice(0, -1));
      } else if (event.key === 'Escape') {
        clearSelection();
      }
    });

    $('dmSelectAll')?.addEventListener('change', (event) => {
      if (state.busy) { event.target.checked = !event.target.checked; return; }
      if (event.target.checked) selectAllVisible();
      else deselectVisible();
    });
    $('dmClearSelection')?.addEventListener('click', () => { if (!state.busy) clearSelection(); });

    if (typeof ResizeObserver === 'function' && svg) {
      // Boyut gerçekten değiştiyse çiz: sonuç paneli görününce gelen ilk bildirim giriş kademesini silmesin
      new ResizeObserver(() => {
        const box = paneVisible() ? treemapBox() : null;
        if (box && `${box.w}x${box.h}` !== state.drawnSize) renderTreemap(false);
      }).observe(svg.parentElement);
    }
    window.addEventListener('hashchange', () => { if (paneVisible()) setTimeout(() => renderTreemap(false), 50); });

    updateDiskRing();
    renderSelection();
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
