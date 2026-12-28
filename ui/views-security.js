/* Yerel ve salt okunur: Denetle seçilmeden hiçbir yoklama başlatılmaz. */
(function () {
  'use strict';
  const { invokeTauriDetailed } = window.MacCareUI;
  const by = (id) => document.getElementById(id);
  const node = (tag, text) => { const el = document.createElement(tag); el.textContent = String(text); return el; };
  const risk = { apple: 'Apple imzalı', verified: 'Geliştirici doğrulandı', review: 'İncelenecek', attention: 'Yüksek dikkat', unknown: 'Doğrulanamadı', info: 'Bilgi' };
  const scope = { loopback: 'Yalnızca bu Mac', wildcard: 'Tüm yerel arayüzler', interface: 'Belirli bir ağ arayüzü' };
  const state = { on: 'Açık', off: 'Kapalı', unknown: 'Doğrulanamadı' };
  const number = (n) => Number.isSafeInteger(n) && n >= 0 ? String(n) : 'Doğrulanamadı';
  let data = null, busy = false, shown = 30;
  function renderEntries() {
    const all = data?.inventory?.entries || [];
    const f = by('securityFilter').value;
    const entries = all.filter((e) => f === 'all' || (f === 'notApple' ? e.risk !== 'apple' : e.risk === f));
    const list = by('securityEntries'); list.replaceChildren();
    for (const e of entries.slice(0, shown)) {
      const row = document.createElement('li');
      row.append(node('strong', e.name || 'Adı okunamadı'), node('p', [e.group, risk[e.risk] || risk.unknown, e.note].filter(Boolean).join(' · ')));
      if (Number.isSafeInteger(e.sizeBytes)) {
        const meta = [window.MacCareFormat.formatBytes(e.sizeBytes)];
        if (Number.isSafeInteger(e.modifiedSeconds) && e.modifiedSeconds > 0) {
          meta.push('Son değişiklik: ' + new Intl.DateTimeFormat('tr-TR', { dateStyle: 'medium', timeStyle: 'short' }).format(new Date(e.modifiedSeconds * 1000)));
        } row.append(node('p', meta.join(' · ')));
      }
      if (typeof e.path === 'string' && e.path.startsWith('/')) {
        const reveal = node('button', 'Finder’da göster'); reveal.type = 'button'; reveal.className = 'maccare-security-button';
        reveal.addEventListener('click', async () => {
          const r = await invokeTauriDetailed('open_in_finder', { path: e.path });
          if (!r.ok || r.data?.ok !== true) by('securityStatus').textContent = 'Bu öğe Finder’da gösterilemedi.';
        }); row.append(reveal);
      }
      list.append(row);
    }
    if (!entries.length) list.append(node('li', 'Bu görünümde listelenecek öğe yok.'));
    by('securityMore').hidden = entries.length <= shown;
  }
  function render() {
    const cards = by('securityCards'); cards.replaceChildren();
    for (const c of data.checks) {
      const box = document.createElement('article'); box.className = 'maccare-security-card';
      box.append(node('h3', c.name), node('strong', state[c.state] || state.unknown), node('p', c.note)); cards.append(box);
    }
    const health = by('securityHealth'); health.replaceChildren();
    for (const pair of [
      ['Disk erişimi (örnek klasör)', data.diskAccess], ['Yardımcı kaydı', data.helperRegistration],
      ['Yardımcı süreç', data.helperRunning], ['Yetki kuralı', data.helperRule],
      ['Kullanıcı cron görevleri', number(data.cron) + (data.cronSkipped ? ' · ' + number(data.cronSkipped) + ' satır sınıflandırılamadı.' : '')],
      ['Kullanıcı at görevleri', number(data.at)]]) health.append(node('li', pair.join(': ')));
    by('securityListenerNote').textContent = data.listenerNote + (data.listenerSkipped ? ' · Atlanan kayıt: ' + number(data.listenerSkipped) : '');
    const ls = by('securityListeners'); ls.replaceChildren();
    for (const l of data.listeners) ls.append(node('li', [l.name, 'PID ' + number(l.pid), 'Port ' + number(l.port), scope[l.scope] || 'Arayüz bilinmiyor', l.signature?.note || risk.unknown].join(' · ')));
    if (!data.listeners.length) ls.append(node('li', 'Görüntülenebilir süreç kaydı yok.'));
    const i = data.inventory;
    by('securityCoverage').textContent = number(i.entries.length) + ' öğe listelendi · Atlanan veya okunamayan kayıt: ' + number(i.skipped) + ' · Tercihlere göre dışarıda bırakılan: ' + number(i.excluded) + (i.limited ? ' · Okuma sınırına ulaşıldı; envanter kısmi.' : '.') + ' İmza denetiminde süre veya kapsam sınırına girenler “Doğrulanamadı” olarak gösterilir. Kayıtlar bir zararlı yazılım kararı değildir.';
    shown = 30; renderEntries(); by('securityResults').hidden = false;
  }
  async function inspect() {
    if (busy) return;
    busy = true; by('securityInspect').disabled = true; by('securityCancel').hidden = false;
    by('securityStatus').textContent = 'Yerel denetim sürüyor…';
    // Hide the previous snapshot on every new request; a failure must not look like fresh data.
    data = null; by('securityResults').hidden = true;
    try {
      const r = await invokeTauriDetailed('inspect_security');
      if (!r.ok || !Array.isArray(r.data?.checks) || !Array.isArray(r.data?.listeners) || !Array.isArray(r.data?.inventory?.entries)) {
        by('securityStatus').textContent = r.reason === 'no-ipc' ? 'Denetim yalnızca MacCare uygulamasında kullanılabilir.' : 'Denetim tamamlanamadı. İptal edilmiş olabilir veya başka bir tarama sürüyor olabilir.'; return;
      }
      data = r.data; render(); by('securityStatus').textContent = 'Yerel denetim tamamlandı. Okunamayan alanlar ayrıca belirtildi.';
    } catch (_) { by('securityResults').hidden = true; by('securityStatus').textContent = 'Denetim sonucu okunamadı.'; }
    finally { busy = false; by('securityInspect').disabled = false; by('securityCancel').hidden = true; }
  }
  by('securityInspect').addEventListener('click', inspect);
  by('securityCancel').addEventListener('click', async () => { if (busy) await invokeTauriDetailed('cancel_security'); });
  by('securityFilter').addEventListener('change', () => { shown = 30; renderEntries(); });
  by('securityMore').addEventListener('click', () => { shown += 30; renderEntries(); });
})();
