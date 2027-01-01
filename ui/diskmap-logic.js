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
  /** Tanınan klasörler bölümünde gösterilen en küçük boyut (Finder birimi). */
  const PLACE_MIN_BYTES = 100_000_000;

  // Dosya türleri: Rust `KIND_EXTENSIONS` ile aynı tablo (`tests/disk_map.rs` ikisini karşılaştırır).
  const KIND_EXTENSIONS = {
    image: ['png', 'jpg', 'jpeg', 'gif', 'webp', 'bmp', 'tiff', 'tif', 'heic', 'heif', 'raw', 'dng', 'svg', 'psd'],
    video: ['mp4', 'mov', 'mkv', 'avi', 'webm', 'm4v', 'mts', 'wmv'],
    audio: ['mp3', 'wav', 'aac', 'flac', 'm4a', 'ogg', 'aiff', 'alac'],
    document: ['pdf', 'doc', 'docx', 'txt', 'md', 'rtf', 'odt', 'pages', 'xls', 'xlsx', 'numbers', 'ppt', 'pptx', 'key', 'csv'],
    archive: ['zip', 'rar', '7z', 'tar', 'gz', 'bz2', 'xz', 'dmg', 'iso', 'pkg'],
    code: ['rs', 'js', 'ts', 'py', 'swift', 'c', 'cpp', 'h', 'java', 'go', 'rb', 'json', 'toml', 'yaml', 'yml', 'html', 'css', 'o', 'a', 'rlib', 'wasm'],
    disk: ['img', 'qcow2', 'vmdk', 'vdi', 'vhd', 'vhdx', 'hds'],
  };
  const EXT_LOOKUP = new Map();
  Object.keys(KIND_EXTENSIONS).forEach((kind) => KIND_EXTENSIONS[kind].forEach((ext) => EXT_LOOKUP.set(ext, kind)));

  /** Dosya adının (ya da yolunun) türü. `.raw` bir fotoğraf biçimidir; Docker'ın diski ve `*.img.raw` ise sanal disktir. */
  function kindOfName(name) {
    const text = String(name || '').toLowerCase();
    const lower = text.slice(text.lastIndexOf('/') + 1);
    if (lower === 'docker.raw' || lower.endsWith('.img.raw')) return 'disk';
    const dot = lower.lastIndexOf('.');
    return (dot > 0 && EXT_LOOKUP.get(lower.slice(dot + 1))) || 'other';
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

  /* ----------------------------------------------------------------------
   * Tanınan klasörler (Rust `known_places`). place: KnownPlaceDto; `path` taranan köke göredir,
   * kök o klasörün kendisi ya da içi ise boştur.
   * ---------------------------------------------------------------------- */
  /** Öğe klasörün kendisi ('self'), içinde ('inside') ya da onu içeren bir üst klasör ('contains'); ilgisizse null. */
  function placeRelation(segments, placePath) {
    const common = Math.min(segments.length, placePath.length);
    for (let i = 0; i < common; i += 1) if (segments[i] !== placePath[i]) return null;
    if (segments.length === placePath.length) return 'self';
    return segments.length > placePath.length ? 'inside' : 'contains';
  }

  /** Öğenin tanınan klasörü; `inside` verilirse içindeki dosya da klasörün adıyla anılır. */
  function placeAt(segments, places, inside = false) {
    return (places || []).find((place) => {
      const relation = placeRelation(segments, place.path);
      return relation === 'self' || (inside && relation === 'inside');
    }) || null;
  }

  /** Öğe, kendi aracının yönettiği bir klasöre dokunuyor mu (kendisi, içi ya da onu içeren klasör). */
  function touchesManaged(segments, places) {
    return (places || []).some((place) => place.managed && placeRelation(segments, place.path));
  }

  /**
   * "Tümünü seç", ⌘A ve Shift aralığına girebilen öğeler. Kişisel ev klasörleri (İndirilenler, Belgeler, …)
   * ve kendi aracının yönettiği klasörler girmez; ikisi de tek tek tıklanınca seçilir.
   */
  function bulkSelectable(entries, writable, places) {
    return entries.filter((entry) => isSelectable(entry.node, writable) && !entry.node.personal && !touchesManaged(entry.segments, places));
  }

  /** entries: [{ node, segments }] (görünen liste). Seçilemeyenler atlanır ve sayılır. */
  function selectAll(entries, writable, selection, places = []) {
    const allowed = entries.filter((entry) => isSelectable(entry.node, writable));
    const result = normalizeSelection(selection, bulkSelectable(entries, writable, places), writable);
    result.skippedPersonal = allowed.filter((entry) => entry.node.personal).length;
    result.skippedManaged = allowed.filter((entry) => !entry.node.personal && touchesManaged(entry.segments, places)).length;
    result.skippedProtected = entries.length - allowed.length + result.skippedPersonal + result.skippedManaged;
    return result;
  }

  /** Shift+tık: anchor ile index arasındaki (kapsayıcı) aralığı seçer. */
  function rangeSelect(entries, anchor, index, writable, selection, places = []) {
    const lo = Math.max(0, Math.min(anchor, index));
    const hi = Math.min(entries.length - 1, Math.max(anchor, index));
    return selectAll(entries.slice(lo, hi + 1), writable, selection, places);
  }

  /**
   * Onay penceresinin uyarıları: seçim kendi aracının yönettiği bir klasöre dokunuyorsa adı ve ne gideceği,
   * ardından sanal disk dosyaları. entries: seçimin değerleri (`entryOf`). Klasörün içindeki sanal disk onun
   * bütün verisidir (Docker.raw); başka her parça ayrı anlatılır: eksilen klasörü aracı açamayabilir.
   */
  function selectionWarnings(entries, places) {
    const leaf = (entry) => entry.segments[entry.segments.length - 1];
    const isDisk = (entry) => !entry.isDir && kindOfName(leaf(entry)) === 'disk';
    const managed = (places || []).filter((place) => place.managed);
    const touched = managed.filter((place) => entries.some((entry) => placeRelation(entry.segments, place.path)));
    const warnings = touched.map((place) => {
      const related = (relation) => entries.filter((entry) => placeRelation(entry.segments, place.path) === relation);
      const [parent] = related('contains');
      if (parent) return `"${leaf(parent)}" klasörünün içinde ${place.title} var: ${place.loss}`;
      const parts = related('inside');
      if (related('self').length || parts.some(isDisk)) return `${place.title} seçili: ${place.loss}`;
      const which = parts.length === 1 ? `bir parçası seçili ("${leaf(parts[0])}")` : `${parts.length} parçası seçili`;
      return `${place.title} klasörünün ${which}: kalanı da kullanılamaz hâle gelebilir. Bütünü silinirse ${place.loss}`;
    });
    if (visiblePlaces(touched).length) warnings.push('Nasıl küçültüleceği "Tanınan klasörler" bölümünde yazar.');
    const disks = entries.filter((entry) => isDisk(entry) && !touchesManaged(entry.segments, managed));
    if (disks.length) {
      warnings.push(`${disks.length === 1 ? `Sanal disk dosyası seçili (${leaf(disks[0])})` : `${disks.length} sanal disk dosyası seçili`}: içindeki sistem ve dosyalar da gider.`);
    }
    return warnings;
  }

  /** Bölümde gösterilenler: büyükten küçüğe, küçükler hariç; okunamayan gizlenmez, boyutu bilinmediği için sonda durur. */
  function visiblePlaces(places) {
    return (places || [])
      .filter((place) => place.incomplete || place.allocated >= PLACE_MIN_BYTES)
      .sort((a, b) => b.allocated - a.allocated);
  }

  /** Boyutu (en azından bir kısmı) ölçülebildi mi; ölçülemeyen klasör haritada yer almaz. */
  function placeMeasured(place) {
    return !place.incomplete || place.allocated > 0;
  }

  function placeSizeText(place, formatBytes) {
    if (!placeMeasured(place)) return 'okunamadı';
    return `${place.incomplete ? 'en az ' : ''}${formatBytes(place.allocated)}`;
  }

  /** Kapalı bölümün başlığı: en büyük iki klasör boyutuyla, kalanı sayıyla. */
  function placesSummary(shown, formatBytes) {
    const parts = shown.slice(0, 2).map((place) => `${place.title} ${placeSizeText(place, formatBytes)}`);
    if (shown.length > 2) parts.push(`${shown.length - 2} klasör daha`);
    return `Tanınan klasörler: ${parts.join(' · ')}`;
  }

  /** Alan özetindeki takas satırı. Kopya (klon) dosyalar iki kez sayılınca fark takastan küçük kalabilir. */
  function swapLabel(swap, unaccounted) {
    return Number.isSafeInteger(unaccounted) && swap <= unaccounted ? 'Takas alanı (bu farkın içinde)' : 'Takas alanı';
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
    bulkSelectable,
    selectAll,
    rangeSelect,
    selectionTotals,
    selectionOutside,
    kindOfName,
    placeRelation,
    placeAt,
    selectionWarnings,
    visiblePlaces,
    placeMeasured,
    placeSizeText,
    placesSummary,
    swapLabel,
  };
});
