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
  const INSET = 4;
  const INNER_HEADER = 16;

  const KIND_COLORS = {
    dir: '#FFE9C7',
    image: '#4ECDC4',
    video: '#FF6B6B',
    audio: '#FFC338',
    document: '#FFA770',
    archive: '#C7B6FF',
    code: '#9ED8A3',
    package: '#8FB8FF',
    other: '#E6DFD2',
    folded: '#D9D2C5',
  };
  const KIND_ICONS = {
    dir: 'folder',
    image: 'image',
    video: 'movie',
    audio: 'music_note',
    document: 'description',
    archive: 'folder_zip',
    code: 'code',
    package: 'apps',
    other: 'draft',
    folded: 'more_horiz',
  };
  const KIND_TITLES = {
    image: 'Görsel',
    video: 'Video',
    audio: 'Müzik',
    document: 'Belge',
    archive: 'Arşiv',
    code: 'Kod ve derleme',
    package: 'Uygulama ve paket',
    other: 'Diğer',
  };
  const EXT_KIND = {
    image: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'tiff', 'tif', 'heic', 'heif', 'raw', 'dng', 'svg', 'psd'],
    video: ['mp4', 'mov', 'mkv', 'avi', 'webm', 'm4v', 'mts', 'wmv'],
    audio: ['mp3', 'wav', 'aac', 'flac', 'm4a', 'ogg', 'aiff', 'alac'],
    document: ['pdf', 'doc', 'docx', 'txt', 'md', 'rtf', 'odt', 'pages', 'xls', 'xlsx', 'numbers', 'ppt', 'pptx', 'key', 'csv'],
    archive: ['zip', 'rar', '7z', 'tar', 'gz', 'bz2', 'xz', 'dmg', 'iso', 'pkg'],
    code: ['rs', 'js', 'ts', 'py', 'swift', 'c', 'cpp', 'h', 'java', 'go', 'rb', 'json', 'toml', 'yaml', 'yml', 'html', 'css', 'o', 'a', 'rlib', 'wasm'],
  };
  const EXT_LOOKUP = new Map();
  Object.keys(EXT_KIND).forEach((kind) => EXT_KIND[kind].forEach((ext) => EXT_LOOKUP.set(ext, kind)));

  const state = {
    scanId: null,
    folder: '',
    rootPath: '',
    displayRoot: '~',
    rootIsHome: true,
    writable: true,
    root: null,
    path: [],
    node: null,
    topFiles: [],
    kinds: [],
    selection: new Map(),
    tab: 'folders',
    hover: -1,
    rects: [],
    busy: false,
    showAll: false,
  };

  const $ = (id) => document.getElementById(id);
  const ui = () => window.MacCareUI;
  const esc = (value) => ui().escapeHtml(value);
  const bytes = (value) => ui().formatBytes(value || 0);

  function kindOf(node) {
    if (node.kind === 'dir') return 'dir';
    if (node.kind === 'package') return 'package';
    if (node.kind === 'folded') return 'folded';
    const name = String(node.name || '');
    const dot = name.lastIndexOf('.');
    const ext = dot > 0 ? name.slice(dot + 1).toLowerCase() : '';
    return EXT_LOOKUP.get(ext) || 'other';
  }

  function keyOf(segments) {
    return segments.join('/');
  }

  function selectable(node) {
    return state.writable && !node.protected && node.kind !== 'folded';
  }

  /* ----------------------------------------------------------------------
   * Squarified treemap (Bruls, Huizing, van Wijk). items: [{value, ...}]
   * ---------------------------------------------------------------------- */
  function squarify(items, rect) {
    const total = items.reduce((sum, item) => sum + (item.value > 0 ? item.value : 0), 0);
    const out = [];
    if (!total || rect.w <= 0 || rect.h <= 0) return out;
    const scale = (rect.w * rect.h) / total;
    let rest = items.filter((item) => item.value > 0).map((item) => ({ item, area: item.value * scale }));
    let x = rect.x;
    let y = rect.y;
    let w = rect.w;
    let h = rect.h;
    let row = [];
    const worst = (candidates, length) => {
      const sum = candidates.reduce((acc, r) => acc + r.area, 0);
      if (!sum || !length) return Infinity;
      let max = 0;
      candidates.forEach((r) => {
        const ratio = Math.max((length * length * r.area) / (sum * sum), (sum * sum) / (length * length * r.area));
        if (ratio > max) max = ratio;
      });
      return max;
    };
    const layoutRow = () => {
      const sum = row.reduce((acc, r) => acc + r.area, 0);
      if (!sum) { row = []; return; }
      if (w >= h) {
        const rowW = sum / h;
        let yy = y;
        row.forEach((r) => {
          const rh = r.area / rowW;
          out.push({ item: r.item, x, y: yy, w: rowW, h: rh });
          yy += rh;
        });
        x += rowW;
        w -= rowW;
      } else {
        const rowH = sum / w;
        let xx = x;
        row.forEach((r) => {
          const rw = r.area / rowH;
          out.push({ item: r.item, x: xx, y, w: rw, h: rowH });
          xx += rw;
        });
        y += rowH;
        h -= rowH;
      }
      row = [];
    };
    while (rest.length || row.length) {
      if (rest.length) {
        const length = Math.min(w, h);
        const next = rest[0];
        if (!row.length || worst(row.concat(next), length) <= worst(row, length)) {
          row.push(next);
          rest = rest.slice(1);
          continue;
        }
      }
      layoutRow();
    }
    return out;
  }

  /* ----------------------------------------------------------------------
   * Canvas çizimi
   * ---------------------------------------------------------------------- */
  function truncateLabel(ctx, text, maxWidth) {
    if (ctx.measureText(text).width <= maxWidth) return text;
    let end = text.length;
    while (end > 1 && ctx.measureText(`${text.slice(0, end)}…`).width > maxWidth) end -= 1;
    return end > 1 ? `${text.slice(0, end)}…` : '';
  }

  function drawCell(ctx, cell, color, stroke, labelText, subText) {
    ctx.fillStyle = color;
    ctx.fillRect(cell.x, cell.y, cell.w, cell.h);
    ctx.strokeStyle = stroke;
    ctx.lineWidth = 1;
    ctx.strokeRect(cell.x + 0.5, cell.y + 0.5, Math.max(0, cell.w - 1), Math.max(0, cell.h - 1));
    if (cell.w >= MIN_LABEL_W && cell.h >= MIN_LABEL_H) {
      ctx.fillStyle = '#2C3442';
      ctx.font = '600 12px Inter, "Helvetica Neue", Arial, sans-serif';
      ctx.textBaseline = 'top';
      const label = truncateLabel(ctx, labelText, cell.w - 10);
      if (label) ctx.fillText(label, cell.x + 5, cell.y + 4);
      if (cell.h >= 36 && subText) {
        ctx.font = '500 11px Inter, "Helvetica Neue", Arial, sans-serif';
        const sub = truncateLabel(ctx, subText, cell.w - 10);
        if (sub) ctx.fillText(sub, cell.x + 5, cell.y + 20);
      }
    }
  }

  function draw() {
    const canvas = $('dmCanvas');
    const wrap = canvas ? canvas.parentElement : null;
    if (!canvas || !wrap || !state.node) return;
    const cssW = Math.max(10, wrap.clientWidth - 24);
    const cssH = Math.max(10, wrap.clientHeight - 24);
    const dpr = window.devicePixelRatio || 1;
    if (canvas.width !== Math.round(cssW * dpr) || canvas.height !== Math.round(cssH * dpr)) {
      canvas.width = Math.round(cssW * dpr);
      canvas.height = Math.round(cssH * dpr);
    }
    canvas.style.width = `${cssW}px`;
    canvas.style.height = `${cssH}px`;
    const ctx = canvas.getContext('2d');
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, cssW, cssH);
    ctx.fillStyle = '#FFF8EC';
    ctx.fillRect(0, 0, cssW, cssH);

    const children = state.node.children || [];
    const items = children.map((child, index) => ({ value: child.allocated, index, child }));
    const cells = squarify(items, { x: 0, y: 0, w: cssW, h: cssH });
    state.rects = [];
    cells.forEach((cell) => {
      const child = cell.item.child;
      const kind = kindOf(child);
      const hovered = state.hover === cell.item.index;
      const selected = state.selection.has(keyOf(state.path.concat(child.name)));
      let color = KIND_COLORS[kind] || KIND_COLORS.other;
      if (selected) color = '#FFB3B0';
      if (hovered) color = '#FFD8A8';
      const percent = state.node.allocated ? Math.round((child.allocated / state.node.allocated) * 100) : 0;
      drawCell(ctx, cell, color, '#2C3442', child.name, `${bytes(child.allocated)} · %${percent}`);
      if (child.kind === 'dir' && Array.isArray(child.children) && child.children.length && cell.w > 90 && cell.h > 60) {
        const inner = { x: cell.x + INSET, y: cell.y + INNER_HEADER + INSET, w: cell.w - INSET * 2, h: cell.h - INNER_HEADER - INSET * 2 };
        const innerCells = squarify(child.children.map((grand) => ({ value: grand.allocated, grand })), inner);
        innerCells.forEach((innerCell) => {
          const grand = innerCell.item.grand;
          const innerKind = kindOf(grand);
          drawCell(ctx, innerCell, KIND_COLORS[innerKind] || KIND_COLORS.other, 'rgba(44,52,66,0.35)', grand.name, null);
        });
      }
      if (selected) {
        ctx.strokeStyle = '#FF6B6B';
        ctx.lineWidth = 3;
        ctx.strokeRect(cell.x + 2, cell.y + 2, Math.max(0, cell.w - 4), Math.max(0, cell.h - 4));
      }
      if (child.protected) {
        ctx.fillStyle = '#2C3442';
        ctx.font = '11px "Material Symbols Outlined"';
        ctx.textBaseline = 'top';
        ctx.fillText('lock', cell.x + cell.w - 16, cell.y + 4);
      }
      state.rects.push({ index: cell.item.index, x: cell.x, y: cell.y, w: cell.w, h: cell.h });
    });
    if (!cells.length) {
      ctx.fillStyle = '#697585';
      ctx.font = '600 13px Inter, "Helvetica Neue", Arial, sans-serif';
      ctx.textBaseline = 'middle';
      ctx.textAlign = 'center';
      ctx.fillText('Bu klasörde yer kaplayan öğe yok', cssW / 2, cssH / 2);
      ctx.textAlign = 'start';
    }
  }

  function hitTest(event) {
    const canvas = $('dmCanvas');
    if (!canvas) return -1;
    const box = canvas.getBoundingClientRect();
    const x = event.clientX - box.left;
    const y = event.clientY - box.top;
    const hit = state.rects.find((r) => x >= r.x && x <= r.x + r.w && y >= r.y && y <= r.y + r.h);
    return hit ? hit.index : -1;
  }

  function showTooltip(event, child) {
    const tip = $('dmTooltip');
    const canvas = $('dmCanvas');
    if (!tip || !canvas) return;
    if (!child) { tip.setAttribute('hidden', ''); return; }
    const percent = state.node && state.node.allocated ? ((child.allocated / state.node.allocated) * 100).toFixed(1) : '0';
    const detail = child.kind === 'dir'
      ? `${child.files} dosya · ${child.dirs} klasör`
      : (child.kind === 'package' ? `paket · ${child.files} dosya` : 'dosya');
    tip.textContent = `${child.name} — ${bytes(child.allocated)} (%${percent}) · ${detail}`;
    tip.removeAttribute('hidden');
    const box = canvas.getBoundingClientRect();
    const wrapBox = canvas.parentElement.getBoundingClientRect();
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
    const parts = [{ label: state.displayRoot, depth: 0 }];
    state.path.forEach((segment, index) => parts.push({ label: segment, depth: index + 1 }));
    const html = parts.map((part, index) => {
      const last = index === parts.length - 1;
      const button = `<button type="button" data-depth="${part.depth}" class="px-2 py-1 rounded-lg ${last ? 'bg-primary-container font-bold' : 'hover:bg-surface-container-high'} border ${last ? 'border-[#2C3442]' : 'border-transparent'} truncate max-w-[220px] cursor-pointer" ${last ? 'aria-current="location"' : ''}>${esc(part.label)}</button>`;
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
    const lockBadge = node.protected ? '<span class="material-symbols-outlined text-[16px] text-on-surface-variant" aria-label="Korunan konum" title="Korunan konum: taşınamaz">lock</span>' : '';
    const checkbox = `<input type="checkbox" data-select="${index}" aria-label="${esc(node.name)} seç" class="w-4 h-4 accent-[#4ECDC4] border border-[#2C3442] shrink-0" ${checked ? 'checked' : ''} ${canSelect ? '' : 'disabled'}>`;
    const drill = isDir ? `<button type="button" data-drill="${index}" aria-label="${esc(node.name)} klasörüne gir" class="w-7 h-7 rounded-lg border border-[#2C3442]/30 hover:bg-[#FFF8EC] flex items-center justify-center cursor-pointer shrink-0"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">chevron_right</span></button>` : '';
    const reveal = node.kind === 'folded' ? '' : `<button type="button" data-reveal="${index}" aria-label="${esc(node.name)} öğesini Finder'da göster" class="w-7 h-7 rounded-lg border border-[#2C3442]/30 hover:bg-[#FFF8EC] flex items-center justify-center cursor-pointer shrink-0"><span class="material-symbols-outlined text-[16px]" aria-hidden="true">folder_open</span></button>`;
    return [
      `<div role="listitem" data-row="${index}" class="dm-row flex items-center gap-2 p-2 rounded-xl border border-[#2C3442]/15 bg-surface-container-lowest">`,
      checkbox,
      `<span class="w-7 h-7 rounded-lg border border-[#2C3442] flex items-center justify-center shrink-0" style="background:${KIND_COLORS[kind] || KIND_COLORS.other}"><span class="material-symbols-outlined text-[16px] text-on-surface" aria-hidden="true">${KIND_ICONS[kind] || KIND_ICONS.other}</span></span>`,
      '<div class="flex-1 min-w-0">',
      `<div class="flex items-center justify-between gap-2 min-w-0"><span class="flex items-center gap-1.5 min-w-0"><span class="font-body-sm text-body-sm text-on-surface font-bold truncate">${esc(node.name)}</span>${lockBadge}</span><span class="font-label-md text-label-md text-on-surface font-bold whitespace-nowrap shrink-0">${esc(bytes(node.allocated))}</span></div>`,
      `<div class="flex items-center gap-2 mt-0.5 min-w-0 overflow-hidden"><span class="dm-bar shrink-0" style="width:${percent.toFixed(1)}%"></span><span class="font-label-sm text-label-sm text-on-surface-variant uppercase whitespace-nowrap truncate">%${percent.toFixed(percent < 10 ? 1 : 0)} · ${esc(meta)}</span></div>`,
      '</div>',
      drill,
      reveal,
      '</div>',
    ].join('');
  }

  function renderList() {
    const list = $('dmList');
    if (!list || !state.node) return;
    let html = '';
    if (state.tab === 'folders') {
      const children = state.node.children || [];
      const total = state.node.allocated || 0;
      html = children.map((child, index) => rowHtml(child, state.path.concat(child.name), index, total)).join('');
      // DTO katlaması: sunucu çocuk sayısı gelen listeden büyükse "tümünü göster" sun.
      if ((state.node.childCount || 0) > children.filter((child) => child.kind !== 'folded').length && !state.showAll) {
        html += '<button type="button" data-show-all="1" class="mt-1 px-3 py-2 rounded-xl bg-surface-container-lowest text-on-surface border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-sm text-label-sm uppercase font-bold cursor-pointer">Tüm öğeleri göster</button>';
      }
      if (!children.length) html = '<p class="p-4 text-center font-body-sm text-body-sm text-on-surface-variant">Bu klasörde yer kaplayan öğe yok.</p>';
    } else if (state.tab === 'top') {
      const total = state.root ? state.root.allocated : 0;
      html = state.topFiles.map((file, index) => {
        const node = { name: file.path.join('/'), kind: file.kind === 'package' ? 'package' : 'file', allocated: file.allocated, logical: file.logical, files: 1, dirs: 0, protected: file.protected };
        return rowHtml(node, file.path, index, total);
      }).join('');
      if (!state.topFiles.length) html = '<p class="p-4 text-center font-body-sm text-body-sm text-on-surface-variant">Dosya bulunamadı.</p>';
    } else {
      const total = state.root ? state.root.allocated : 0;
      html = state.kinds.map((entry) => {
        const percent = total ? (entry.allocated / total) * 100 : 0;
        return [
          '<div class="p-2.5 rounded-xl border border-[#2C3442]/15 bg-surface-container-lowest flex flex-col gap-1.5">',
          `<div class="flex items-center justify-between gap-2"><span class="flex items-center gap-2 font-body-sm text-body-sm text-on-surface font-bold"><span class="w-3.5 h-3.5 rounded border border-[#2C3442]" style="background:${KIND_COLORS[entry.kind] || KIND_COLORS.other}"></span>${esc(entry.title)}</span><span class="font-label-md text-label-md font-bold">${esc(bytes(entry.allocated))}</span></div>`,
          `<div class="w-full h-2.5 rounded-full bg-[#FFF8EC] border border-[#2C3442] overflow-hidden"><div class="h-full" style="width:${percent.toFixed(1)}%;background:${KIND_COLORS[entry.kind] || KIND_COLORS.other}"></div></div>`,
          `<span class="font-label-sm text-label-sm text-on-surface-variant uppercase">%${percent.toFixed(1)} · ${entry.count} öğe</span>`,
          '</div>',
        ].join('');
      }).join('');
      if (!state.kinds.length) html = '<p class="p-4 text-center font-body-sm text-body-sm text-on-surface-variant">Tür bilgisi yok.</p>';
    }
    list.innerHTML = html;
    renderSelection();
  }

  function renderSelection() {
    const summary = $('dmSelectionSummary');
    const button = $('dmTrashBtn');
    let total = 0;
    state.selection.forEach((entry) => { total += entry.bytes; });
    if (summary) {
      summary.textContent = state.selection.size
        ? `Seçili: ${state.selection.size} öğe · ${bytes(total)}`
        : (state.writable ? 'Seçili öğe yok' : 'Bu disk yalnız analiz: taşıma kapalı');
    }
    if (button) button.disabled = state.busy || !state.writable || state.selection.size === 0;
  }

  function renderTabs() {
    const tabs = Array.from(document.querySelectorAll('#dmTabs [data-tab]'));
    tabs.forEach((tab) => {
      const active = tab.dataset.tab === state.tab;
      tab.setAttribute('aria-selected', active ? 'true' : 'false');
      tab.classList.toggle('bg-primary-container', active);
      tab.classList.toggle('border', active);
      tab.classList.toggle('border-[#2C3442]', active);
      tab.classList.toggle('bg-surface-container-lowest', !active);
    });
  }

  function renderAll() {
    renderBreadcrumb();
    renderTabs();
    renderList();
    draw();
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

  function currentChildren() {
    if (state.tab === 'top') {
      return state.topFiles.map((file) => ({ node: { name: file.path.join('/'), kind: file.kind === 'package' ? 'package' : 'file', allocated: file.allocated, logical: file.logical, protected: file.protected }, segments: file.path }));
    }
    return (state.node.children || []).map((child) => ({ node: child, segments: state.path.concat(child.name) }));
  }

  function toggleSelect(index, checked) {
    const entry = currentChildren()[index];
    if (!entry || !selectable(entry.node)) return;
    const key = keyOf(entry.segments);
    if (checked) state.selection.set(key, { segments: entry.segments, name: entry.node.name, bytes: entry.node.allocated || entry.node.logical || 0, isDir: entry.node.kind === 'dir' || entry.node.kind === 'package' });
    else state.selection.delete(key);
    renderSelection();
    draw();
  }

  /* ----------------------------------------------------------------------
   * IPC: tarama, çocuklar, taşıma, Finder
   * ---------------------------------------------------------------------- */
  async function loadNode(segments, limit) {
    const res = await ui().invokeTauriDetailed('get_disk_map_children', { scanId: state.scanId, path: segments, depth: CHILD_DEPTH, limit });
    if (!res.ok) {
      ui().showInvokeError($('dmRescanBtn'), res);
      return false;
    }
    state.node = res.data;
    state.path = segments.slice();
    state.hover = -1;
    renderAll();
    return true;
  }

  async function drill(segments) {
    if (state.busy) return;
    state.showAll = false;
    await loadNode(segments, CHILD_LIMIT);
  }

  function setBusy(busy) {
    state.busy = busy;
    ['dmScanBtn', 'dmSelectFolderBtn', 'dmTrashBtn', 'dmRescanBtn'].forEach((id) => {
      const el = $(id);
      if (el) el.disabled = busy || (id === 'dmTrashBtn' && (!state.writable || state.selection.size === 0));
    });
  }

  async function startScan(trigger) {
    if (state.busy) return;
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
      const result = await ui().runScanFlow(PANE, () => ui().invokeTauriDetailed('start_disk_map_scan', { folder: state.folder || null, onProgress }));
      if (!result || result.ok === false) {
        if (result && result.reason === 'backend' && String(result.error || '').includes('iptal')) {
          ui().showResultMotion(trigger, false, 'Tarama iptal edildi');
        } else {
          ui().showInvokeError(trigger, result);
        }
        return;
      }
      const data = result.data;
      state.scanId = data.scanId;
      state.rootPath = data.rootPath;
      state.displayRoot = data.displayRoot;
      state.rootIsHome = !!data.rootIsHome;
      state.writable = !!data.writable;
      state.root = data.root;
      state.node = data.root;
      state.path = [];
      state.topFiles = data.topFiles || [];
      state.kinds = data.kinds || [];
      state.issues = data.issues || [];
      state.selection = new Map();
      state.tab = 'folders';
      state.hover = -1;
      state.showAll = false;
      renderAll();
      // Kök bir seviye derin gelir; iç içe harita dokusu için iki seviye iste.
      await loadNode([], CHILD_LIMIT);
      ui().motion.applyOperationMotion('scan_complete', $('dmCanvas'), { active: true });
      const heading = $('dmBreadcrumb');
      if (heading) heading.setAttribute('tabindex', '-1');
      if (heading) heading.focus({ preventScroll: true });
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
    const confirmed = await ui().showConfirmModal({
      title: 'Çöp Sepeti\'ne taşı',
      description: `${entries.length} öğe (${bytes(total)}) macOS Çöp Sepeti'ne taşınacak. Kalıcı silme yapılmaz; Finder'dan geri alabilirsin.`,
      warningText: hasDir ? 'Klasörler tüm içerikleriyle birlikte taşınır.' : null,
      details: entries.slice(0, 20).map((entry) => `${state.displayRoot}/${entry.segments.join('/')}`),
      confirmText: 'Onayla ve Çöpe Taşı',
    });
    if (!confirmed) return;
    ui().motion.setButtonBusy(button, true, 'Taşınıyor…');
    setBusy(true);
    try {
      const res = await ui().invokeTauriDetailed('trash_disk_map_items', { scanId: state.scanId, paths: entries.map((entry) => entry.segments) });
      ui().motion.setButtonBusy(button, false);
      if (!res.ok) {
        ui().showInvokeError(button, res);
        return;
      }
      const report = res.data || {};
      state.selection = new Map();
      if (report.root) state.root = report.root;
      if (Array.isArray(report.kinds)) state.kinds = report.kinds;
      if (Array.isArray(report.issues) && report.issues.length) {
        report.issues.forEach((issue) => ui().maybeShowTrashAccessHelp(issue));
        ui().showToast(`${report.issues.length} öğe taşınamadı: ${report.issues[0]}`, 'error');
      }
      ui().showResultMotion(button, (report.movedCount || 0) > 0, `${report.movedCount || 0} öğe Çöp Sepeti'ne taşındı · ${bytes(report.freedBytes)} serbest`, { metrics: { items: report.movedCount || 0, bytes: report.freedBytes || 0 } });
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
    chips.forEach((chip) => {
      chip.addEventListener('click', () => {
        state.folder = chip.dataset.folder || '';
        if (scopeLabel) scopeLabel.textContent = state.folder ? `~/${state.folder}` : '~';
        ui().syncChipGroupActive(chips, (c) => c === chip);
        ui().motion.applyOperationMotion('select_folder', chip, { label: 'SEÇİLDİ' });
      });
    });
    $('dmSelectFolderBtn')?.addEventListener('click', async () => {
      const res = await ui().invokeTauriDetailed('pick_folder');
      if (!res.ok) { ui().showInvokeError($('dmSelectFolderBtn'), res); return; }
      const picked = typeof res.data === 'string' ? res.data : null;
      if (!picked) { ui().motion.showInlineAlert($('dmSelectFolderBtn'), 'Klasör seçilmedi', 'info', 2500); return; }
      state.folder = picked;
      if (scopeLabel) scopeLabel.textContent = picked;
      ui().syncChipGroupActive(chips, () => false);
    });
    $('dmScanBtn')?.addEventListener('click', () => startScan($('dmScanBtn')));
    $('dmCancelBtn')?.addEventListener('click', () => { ui().invokeTauri('cancel_disk_map_scan'); });
    $('dmRescanBtn')?.addEventListener('click', () => {
      if (state.busy) return;
      state.selection = new Map();
      state.node = null;
      state.root = null;
      state.scanId = null;
      state.path = [];
      state.topFiles = [];
      state.kinds = [];
      state.rects = [];
      state.hover = -1;
      ui().resetScanFlow(PANE);
    });
    $('dmRevealBtn')?.addEventListener('click', () => reveal(state.path, $('dmRevealBtn')));
    $('dmTrashBtn')?.addEventListener('click', () => trashSelected($('dmTrashBtn')));

    $('dmBreadcrumb')?.addEventListener('click', (event) => {
      const button = event.target.closest('[data-depth]');
      if (!button) return;
      drill(state.path.slice(0, Number(button.dataset.depth)));
    });
    document.querySelectorAll('#dmTabs [data-tab]').forEach((tab) => {
      tab.addEventListener('click', () => {
        state.tab = tab.dataset.tab || 'folders';
        renderTabs();
        renderList();
      });
    });

    const list = $('dmList');
    list?.addEventListener('change', (event) => {
      const input = event.target;
      if (input && input.dataset && input.dataset.select !== undefined) toggleSelect(Number(input.dataset.select), input.checked);
    });
    list?.addEventListener('click', async (event) => {
      const drillBtn = event.target.closest('[data-drill]');
      if (drillBtn) { await drill(state.path.concat(state.node.children[Number(drillBtn.dataset.drill)].name)); return; }
      const revealBtn = event.target.closest('[data-reveal]');
      if (revealBtn) {
        const entry = currentChildren()[Number(revealBtn.dataset.reveal)];
        if (entry) await reveal(entry.segments, revealBtn);
        return;
      }
      if (event.target.closest('[data-show-all]')) {
        state.showAll = true;
        await loadNode(state.path, 0);
      }
    });
    list?.addEventListener('mouseover', (event) => {
      const row = event.target.closest('[data-row]');
      if (!row || state.tab !== 'folders') return;
      state.hover = Number(row.dataset.row);
      draw();
    });
    list?.addEventListener('mouseleave', () => { state.hover = -1; draw(); });

    const canvas = $('dmCanvas');
    canvas?.addEventListener('mousemove', (event) => {
      const index = hitTest(event);
      if (index !== state.hover) {
        state.hover = index;
        draw();
        document.querySelectorAll('#dmList .dm-row').forEach((row) => row.classList.toggle('is-hover', Number(row.dataset.row) === index));
      }
      showTooltip(event, index >= 0 ? state.node.children[index] : null);
    });
    canvas?.addEventListener('mouseleave', () => {
      state.hover = -1;
      draw();
      showTooltip(null, null);
      document.querySelectorAll('#dmList .dm-row.is-hover').forEach((row) => row.classList.remove('is-hover'));
    });
    canvas?.addEventListener('click', (event) => {
      const index = hitTest(event);
      if (index < 0) return;
      const child = state.node.children[index];
      if (child.kind === 'dir') drill(state.path.concat(child.name));
      else if (selectable(child) && state.tab === 'folders') toggleSelect(index, !state.selection.has(keyOf(state.path.concat(child.name))));
    });
    canvas?.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      if (state.path.length) drill(state.path.slice(0, -1));
    });

    document.addEventListener('keydown', (event) => {
      if (!paneVisible() || !state.node || state.busy) return;
      const target = event.target;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT')) return;
      if (event.key === 'Backspace' && state.path.length) {
        event.preventDefault();
        drill(state.path.slice(0, -1));
      } else if (event.key === 'Escape' && state.selection.size) {
        state.selection = new Map();
        renderSelection();
        draw();
      }
    });

    if (typeof ResizeObserver === 'function' && canvas) {
      new ResizeObserver(() => { if (paneVisible()) draw(); }).observe(canvas.parentElement);
    }
    window.addEventListener('hashchange', () => { if (paneVisible()) setTimeout(draw, 50); });

    updateDiskRing();
    renderSelection();
  }

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', init);
  else init();
})();
