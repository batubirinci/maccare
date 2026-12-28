// Pure state machine: exactly four read-only stages. No stage can clean, and
// a declined developer directory is not treated as an empty scan.
(function (root, make) {
  const api = make();
  if (typeof module !== 'undefined' && module.exports) module.exports = api;
  else root.MacCareMaintenance = api;
})(globalThis, () => {
  'use strict';
  const stages = Object.freeze(['quick', 'browser', 'dev', 'orphans']);
  function validSnapshot(key, data) {
    if (!data || typeof data !== 'object') return false;
    if (key === 'browser') return Array.isArray(data.entries);
    if (!Number.isSafeInteger(data.stateId) || data.stateId <= 0 || !Array.isArray(data.items)) return false;
    if (key === 'quick') return Array.isArray(data.categories) && Number.isSafeInteger(data.totalItems) && data.totalItems >= 0;
    if (key === 'dev') return typeof data.rootPath === 'string' && data.rootPath.startsWith('/');
    return key === 'orphans';
  }
  async function survey({scan, stopped = () => false, report = () => {}}) {
    const rows = [];
    for (const key of stages) {
      let row;
      if (stopped()) row = {key, state:'stopped'};
      else {
        report({key, state:'scanning'});
        try {
          const res = await scan(key);
          if (res?.stopped || (stopped() && typeof res?.error === 'string' && /iptal/i.test(res.error))) row = {key,state:'stopped'};
          else if (res?.skipped) row = {key, state:'skipped'};
          else if (res?.ok === true && validSnapshot(key,res.data)) row = {key,state:'done',data:res.data};
          else row = {key,state:'failed',error:String(res?.error || 'Sonuç alınamadı.')};
        } catch { row = {key,state:'failed',error:'Tarama tamamlanamadı.'}; }
      }
      rows.push(row);
      report(row);
    }
    return rows;
  }
  return {stages,survey};
});
