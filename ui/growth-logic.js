/* Each byte count is a decimal string: JSON numbers lose precision above 2^53. */
(function (host) {
  'use strict';
  const id = /^\d+:\d+(?::\d+)?$/;
  function parseBaseline(json) {
    try {
      const v = JSON.parse(json);
      if (v?.version !== 1 || !id.test(v.root) || !Number.isSafeInteger(v.measuredAt)
          || !Array.isArray(v.rows) || v.rows.length > 4096) return null;
      const names = new Set();
      for (const r of v.rows) {
        if (typeof r.name !== 'string' || !r.name || r.name.includes('/') || names.has(r.name)
            || (r.identity !== null && !id.test(r.identity))
            || (r.bytes !== null && (typeof r.bytes !== 'string' || !/^\d{1,20}$/.test(r.bytes)))) return null;
        names.add(r.name);
      }
      return v;
    } catch { return null; }
  }
  function compare(previous, current) {
    if (previous.root !== current.root) return {kind:'changed-root', rows:[], missing:0};
    if (previous.scopeHash !== current.scopeHash) return {kind:'changed-scope', rows:[], missing:0};
    const old = new Map(previous.rows.map(r => [r.name, r]));
    const rows = current.rows.map(r => {
      const before = old.get(r.name); old.delete(r.name);
      const reason = !r.identity || r.bytes === null ? 'Ölçülemedi' : !before ? 'İlk kez görüldü'
        : before.identity !== r.identity ? 'Klasör kimliği değişti'
        : before.bytes === null ? 'İlk ölçüm eksik' : '';
      return {name:r.name, reason, delta:reason ? null : String(BigInt(r.bytes) - BigInt(before.bytes))};
    });
    rows.sort((a,b) => {
      if (a.delta === null || b.delta === null) return Number(a.delta === null) - Number(b.delta === null);
      const x = BigInt(a.delta), y = BigInt(b.delta);
      const ax = x < 0n ? -x : x, ay = y < 0n ? -y : y;
      return ax === ay ? a.name.localeCompare(b.name, 'tr') : ax > ay ? -1 : 1;
    });
    return {kind:'compared',rows,missing:old.size};
  }
  function formatDelta(value) {
    const n=BigInt(value), mag=n<0n?-n:n, sign=n<0n?'−':n>0n?'+':'';
    return sign+(mag && mag%1048576n===0n ? (mag/1048576n).toLocaleString('tr-TR')+' MiB' : mag.toLocaleString('tr-TR')+' B');
  }
  const api = Object.freeze({parseBaseline,compare,formatDelta});
  if (typeof module === 'object' && module.exports) module.exports=api;
  else host.MacCareGrowth=api;
})(globalThis);
