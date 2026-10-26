/**
 * MacCare Disk Haritası — saf mantık (DOM'suz).
 * Tarayıcıda `window.MacCareDiskMapLogic`, Node'da `module.exports` olarak açılır;
 * `tests/js/diskmap_logic.test.mjs` bunu `node --test` ile çalıştırır.
 * CSP `script-src 'self'`: ayrı dosya, satır içi betik yok.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module && module.exports) module.exports = api;
  if (root) root.MacCareDiskMapLogic = api;
})(typeof window !== 'undefined' ? window : null, function () {
  'use strict';

  const INSET = 4;
  const INNER_HEADER = 16;
  const INNER_MAX = 24;
  const INNER_MIN_W = 90;
  const INNER_MIN_H = 60;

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

  function keyOf(segments) {
    return segments.join('/');
  }

  /**
   * Dış + iç hücre yerleşimi. children: DiskNodeDto[]; rect: {x,y,w,h}.
   * Dönen: [{ index, x, y, w, h, inner: [{ index, x, y, w, h }] }]
   * `index`, `children` içindeki konumdur; `inner[].index` ilgili dizinin `children`'ındaki konumdur.
   * İç hücre yalnız yeterince büyük dizinlerde ve en çok `innerMax` çocuk için üretilir.
   */
  function layoutCells(children, rect, opts) {
    const o = Object.assign(
      { inset: INSET, innerHeader: INNER_HEADER, innerMax: INNER_MAX, innerMinW: INNER_MIN_W, innerMinH: INNER_MIN_H },
      opts || {},
    );
    const items = (children || []).map((child, index) => ({ value: child.allocated, index }));
    return squarify(items, rect).map((cell) => {
      const child = children[cell.item.index];
      const out = { index: cell.item.index, x: cell.x, y: cell.y, w: cell.w, h: cell.h, inner: [] };
      if (child.kind === 'dir' && Array.isArray(child.children) && child.children.length
        && cell.w > o.innerMinW && cell.h > o.innerMinH) {
        const box = {
          x: cell.x + o.inset,
          y: cell.y + o.innerHeader + o.inset,
          w: cell.w - o.inset * 2,
          h: cell.h - o.innerHeader - o.inset * 2,
        };
        const grands = child.children
          .slice(0, o.innerMax)
          .map((grand, index) => ({ value: grand.allocated, index }));
        out.inner = squarify(grands, box).map((g) => ({ index: g.item.index, x: g.x, y: g.y, w: g.w, h: g.h }));
      }
      return out;
    });
  }

  /* ----------------------------------------------------------------------
   * Seçim mantığı (Faz 5). Seçim: Map<anahtar, { segments, name, bytes, isDir }>
   * ---------------------------------------------------------------------- */
  function isSelectable(node, writable) {
    return !!writable && !node.protected && node.kind !== 'folded';
  }

  function isAncestorKey(ancestor, key) {
    return key.length > ancestor.length && key.startsWith(`${ancestor}/`);
  }

  /** Seçili bir atası varsa onun anahtarı, yoksa null. */
  function coveringKey(selection, key) {
    for (const existing of selection.keys()) {
      if (isAncestorKey(existing, key)) return existing;
    }
    return null;
  }

  function entryOf(node, segments) {
    return {
      segments,
      name: node.name,
      bytes: node.allocated || node.logical || 0,
      isDir: node.kind === 'dir' || node.kind === 'package',
    };
  }

  /**
   * Adayları seçime ekler ve üst/alt çakışmasını normalleştirir. Girdi Map değişmez.
   * candidates: [{ node, segments }]. Seçilemeyen aday (korunan / folded / salt-okunur kök)
   * çağıran süzmese de sessizce atlanır: güvenlik bu fonksiyondan geçmez.
   * Atası zaten seçiliyse aday ENGELLENİR; adayın seçili torunları varsa torunlar EMİLİR.
   */
  function normalizeSelection(selection, candidates, writable = true) {
    const next = new Map(selection);
    const result = { selection: next, added: 0, absorbed: 0, blocked: [] };
    candidates.forEach(({ node, segments }) => {
      if (!isSelectable(node, writable)) return;
      const key = keyOf(segments);
      if (next.has(key)) return;
      const cover = coveringKey(next, key);
      if (cover) {
        result.blocked.push({ key, by: cover });
        return;
      }
      Array.from(next.keys()).forEach((existing) => {
        if (isAncestorKey(key, existing)) {
          next.delete(existing);
          result.absorbed += 1;
        }
      });
      next.set(key, entryOf(node, segments));
      result.added += 1;
    });
    return result;
  }

  /** entries: [{ node, segments }] (görünen liste). Seçilemeyenler atlanır ve sayılır. */
  function selectAll(entries, writable, selection) {
    // Kişisel ev klasörleri (İndirilenler, Belgeler, …) toplu seçime girmez; tek tek tıklanınca seçilir.
    const selectable = entries.filter((entry) => isSelectable(entry.node, writable) && !entry.node.personal);
    const result = normalizeSelection(selection, selectable, writable);
    result.skippedProtected = entries.length - selectable.length;
    result.skippedPersonal = entries.filter((entry) => isSelectable(entry.node, writable) && entry.node.personal).length;
    return result;
  }

  /** Shift+tık: anchor ile index arasındaki (kapsayıcı) aralığı seçer. */
  function rangeSelect(entries, anchor, index, writable, selection) {
    const lo = Math.max(0, Math.min(anchor, index));
    const hi = Math.min(entries.length - 1, Math.max(anchor, index));
    return selectAll(entries.slice(lo, hi + 1), writable, selection);
  }

  function selectionTotals(selection) {
    let bytes = 0;
    selection.forEach((entry) => { bytes += entry.bytes; });
    return { count: selection.size, bytes };
  }

  /**
   * Açık klasörün (`path`) DIŞINDA kalan seçili öğeler: özet "N öğe bu klasörün dışında" diyebilsin diye.
   * Açık klasörün altındakiler (herhangi bir derinlikte) içeridedir; klasörün kendisi ve kardeşleri dışarıdadır.
   */
  function selectionOutside(selection, path) {
    let count = 0;
    let bytes = 0;
    selection.forEach((entry) => {
      const inside = entry.segments.length > path.length && path.every((segment, index) => entry.segments[index] === segment);
      if (inside) return;
      count += 1;
      bytes += entry.bytes;
    });
    return { count, bytes };
  }

  /** Karonun ARIA durumu: seçilemeyen karo seçilebilir sanılmasın diye aria-selected taşımaz. */
  function tileAria(node, writable, selected) {
    return isSelectable(node, writable) ? `aria-selected="${selected ? 'true' : 'false'}"` : 'aria-disabled="true"';
  }

  /**
   * Adı `maxPx` genişliğe sığdırır; sığmazsa kısaltıp "…" ekler. charPx: ortalama glif
   * genişliği (12 px Inter yarı kalın için ~7). Kod noktası bazlı: vekil çift bölünmez.
   */
  function fitLabel(text, maxPx, charPx) {
    const chars = Array.from(String(text));
    const fit = Math.floor(Math.max(0, maxPx) / charPx);
    if (chars.length <= fit) return chars.join('');
    if (fit < 2) return '';
    // Uzantı kalır (dosya türü adın en bilgilendirici kısmıdır): "yedek-2….zip"; nokta ile başlayan ad uzantı sayılmaz.
    const dot = chars.lastIndexOf('.');
    const ext = dot > 0 ? chars.slice(dot) : [];
    if (ext.length >= 2 && ext.length <= 6 && fit >= ext.length + 3) {
      return `${chars.slice(0, fit - 1 - ext.length).join('')}…${ext.join('')}`;
    }
    return `${chars.slice(0, fit - 1).join('')}…`;
  }

  return {
    squarify,
    tileAria,
    fitLabel,
    keyOf,
    layoutCells,
    isSelectable,
    coveringKey,
    normalizeSelection,
    selectAll,
    rangeSelect,
    selectionTotals,
    selectionOutside,
  };
});
