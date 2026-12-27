/** MacCare ekran modülü (ui/views-stats.js) — window.MacCareUI köprüsü üzerinden çalışır (CSP 'self'). */
(function () {
  'use strict';
  const {
    MacCareMotion,
    bytesKpiHtml,
    escapeHtml,
    initStatistics,
    invokeTauriDetailed,
    ipcErrorMessage,
    showConfirmModal,
    showInvokeError,
    showResultMotion,
    syncChipGroupActive,
  } = window.MacCareUI;
  const { formatBytes, formatPercent } = window.MacCareFormat;
  const {
    splitByDisposal,
    disposalLabel,
    freesSpace,
    trashedNoteText,
    countOperations,
    statsFilterSummaryText,
  } = window.MacCareStatsLogic;

  /**
   * EKRAN 9: İstatistik Ekranı (view-istatistikler)
   */
  let cachedStatsData = null;
  let statsFilterRange = 'all'; // 'all' | '30'
  // Kategori filtresi (W2-6): yalnız geçmiş tablosu satırlarını süzer;
  // KPI/breakdown hesabı tarih aralığına bağlı kalır, değişmez.
  let statsActiveCategory = 'all';

  // Geçmiş kayıtlarındaki eski İngilizce kategori anahtarları → güncel
  // Türkçe anahtarlar (categoryNames sözlüğünün anahtar uzayı).
  const STATS_CATEGORY_KEYS = ['Önbellek', 'Günlük', 'Tarayıcı', 'Çift dosya', 'Fotoğraf', 'Uygulama', 'Geliştirme', 'Diğer'];
  const STATS_LEGACY_CATEGORY_KEYS = {
    'Cache': 'Önbellek',
    'Log': 'Günlük',
    'Development': 'Geliştirme',
    'Browser': 'Tarayıcı',
    'Duplicate': 'Çift dosya',
    'Photo': 'Fotoğraf',
    'Application': 'Uygulama'
  };

  // Günlükteki kategori anahtarı (arka uç Türkçe başlık yollar; eski kayıtlar İngilizce) → ekranda tek ad.
  const STATS_CATEGORY_NAMES = {
    'Önbellek': 'Uygulama önbellekleri',
    'Günlük': 'Günlük dosyaları',
    'Tarayıcı': 'Tarayıcı verileri',
    'Çift dosya': 'Çift dosyalar',
    'Fotoğraf': 'Fotoğraflar',
    'Uygulama': 'Uygulamalar',
    'Geliştirme': 'Geliştirme artıkları',
    'Diğer': 'Diğer',
    'Cache': 'Uygulama önbellekleri',
    'Log': 'Günlük dosyaları',
    'Development': 'Geliştirme artıkları',
    'Browser': 'Tarayıcı verileri',
    'Duplicate': 'Çift dosyalar',
    'Photo': 'Fotoğraflar',
    'Application': 'Uygulamalar',
  };

  function statsCategoryName(category) {
    const key = String(category || '').trim();
    return STATS_CATEGORY_NAMES[key] || key || 'Genel';
  }

  function normalizeStatsCategory(category) {
    const key = String(category || '').trim();
    if (Object.prototype.hasOwnProperty.call(STATS_LEGACY_CATEGORY_KEYS, key)) {
      return STATS_LEGACY_CATEGORY_KEYS[key];
    }
    return STATS_CATEGORY_KEYS.includes(key) ? key : 'Diğer';
  }

  function updateStatisticsUI() {
    if (!cachedStatsData) return;
    const history = Array.isArray(cachedStatsData.history) ? cachedStatsData.history : [];
    const nowSec = Math.floor(Date.now() / 1000);
    const thirtyDaysAgo = nowSec - (30 * 86400);

    const filtered = statsFilterRange === '30'
      ? history.filter((item) => (item.timestamp || 0) >= thirtyDaysAgo)
      : history;

    // Çöp'e taşınan bayt yer açmaz: KPI yalnız geri açılan alanı sayar, taşınan ayrı yazılır.
    const split = splitByDisposal(filtered);

    // İşlem = kullanıcı eylemi: bir tıklamanın kategori satırları tek sayılır.
    const taskCount = statsFilterRange === '30' ? countOperations(filtered) : (cachedStatsData.taskCount ?? cachedStatsData.task_count ?? countOperations(filtered));

    const cleanedEl = document.getElementById('statsCleanedDisplay');
    if (cleanedEl) {
      cleanedEl.innerHTML = bytesKpiHtml(split.freed);
    }
    const tasksEl = document.getElementById('statsTasksDisplay');
    if (tasksEl) {
      tasksEl.innerHTML = `${taskCount} <span class="font-headline-sm text-headline-sm text-on-surface-variant">İşlem</span>`;
    }
    const trashedNote = document.getElementById('statsTrashedNote');
    if (trashedNote) trashedNote.textContent = trashedNoteText(split.trashed, formatBytes);
    const filterSummary = document.getElementById('statsFilterSummary');
    if (filterSummary) {
      const catLabel = statsActiveCategory === 'all' ? '' : statsCategoryName(statsActiveCategory);
      filterSummary.textContent = statsFilterSummaryText(statsFilterRange, statsActiveCategory, catLabel);
    }

    const eqEl = document.getElementById('statsEquivalence');
    if (eqEl) {
      const photoCount = Math.round(split.freed / 3_500_000);
      const videoMinutes = Math.round(split.freed / 100_000_000);
      eqEl.textContent = `≈ ${photoCount.toLocaleString('tr-TR')} fotoğraf veya ${videoMinutes.toLocaleString('tr-TR')} dk video`;
    }

    const breakdownEl = document.getElementById('statsBreakdown');
    const breakdownTotal = document.getElementById('statsBreakdownTotal');
    if (breakdownTotal) {
      breakdownTotal.textContent = formatBytes(split.cleaned);
    }

    if (breakdownEl) {
      const groups = {};
      filtered.forEach((item) => {
        // Boşaltılan Çöp bir kategori temizliği değil; taşınırken zaten sayıldı.
        if (item.kind === 'TrashEmptied') return;
        const cat = item.category || 'Genel';
        if (!groups[cat]) groups[cat] = { bytes: 0, count: 0 };
        groups[cat].bytes += (item.bytes || 0);
        groups[cat].count += 1;
      });

      // Büyükten küçüğe: 12,8 GB ile 90 MB aynı ağırlıkta görünmesin; her kartta toplamdaki payı yazılır.
      const groupKeys = Object.keys(groups).sort((a, b) => groups[b].bytes - groups[a].bytes);
      if (groupKeys.length === 0) {
        breakdownEl.innerHTML = '<div class="col-span-full p-4 rounded-xl bg-canvas border border-ink/20 text-center font-body-sm text-on-surface-variant">Bu dönem için kayıt bulunmuyor.</div>';
      } else {
        const breakdownBytes = groupKeys.reduce((sum, k) => sum + groups[k].bytes, 0);
        breakdownEl.innerHTML = groupKeys.map((k) => {
          const g = groups[k];
          const title = statsCategoryName(k);
          const share = breakdownBytes > 0 ? ` · ${formatPercent((g.bytes / breakdownBytes) * 100)}` : '';
          return `
            <div class="p-4 rounded-xl bg-canvas border-2 border-ink shadow-[2px_2px_0px_var(--c-shadow)] flex flex-col justify-between gap-2">
              <span class="font-label-sm text-label-sm uppercase font-bold text-on-surface-variant truncate">${escapeHtml(title)}</span>
              <div class="font-headline-sm text-headline-sm font-extrabold text-on-surface">${formatBytes(g.bytes)}</div>
              <div class="pt-1.5 border-t border-ink/10 font-label-sm text-label-sm text-secondary font-bold uppercase">${g.count} işlem${share}</div>
            </div>
          `;
        }).join('');
      }
    }

    const tableBody = document.getElementById('statsHistoryTableBody');
    if (tableBody) {
      // Kategori filtresi (W2-6) yalnız tablo satırlarına uygulanır; tarih
      // aralığı filtresiyle birleşir, KPI/breakdown'a dokunmaz.
      const categoryFiltered = statsActiveCategory === 'all'
        ? filtered
        : filtered.filter((item) => normalizeStatsCategory(item.category) === statsActiveCategory);
      if (categoryFiltered.length === 0) {
        const emptyText = statsActiveCategory === 'all'
          ? 'Kayıtlı işlem bulunmuyor.'
          : 'Bu kategoride kayıtlı işlem bulunmuyor.';
        tableBody.innerHTML = `<tr><td colspan="5" class="py-4 text-center text-on-surface-variant font-body-sm">${emptyText}</td></tr>`;
      } else {
        tableBody.innerHTML = categoryFiltered.slice(0, 15).map((item) => {
          const d = item.timestamp ? new Date(item.timestamp * 1000) : new Date();
          const dateStr = d.toLocaleDateString('tr-TR', { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit' });
          return `
            <tr>
              <td class="py-3 text-on-surface-variant">${dateStr}</td>
              <td class="py-3 font-bold text-on-surface">${escapeHtml(item.operation || 'Hızlı Temizlik')}</td>
              <td class="py-3 text-on-surface-variant">${escapeHtml(statsCategoryName(item.category))}</td>
              <td class="py-3 text-on-surface font-bold">${formatBytes(item.bytes)}</td>
              <td class="py-3 text-right"><span class="px-2 py-0.5 rounded-full ${freesSpace(item) ? 'bg-secondary-fixed' : 'bg-surface-container-high'} text-on-surface font-label-sm text-label-sm uppercase border border-ink">${escapeHtml(disposalLabel(item))}</span></td>
            </tr>
          `;
        }).join('');
      }
    }
  }

  /**
   * Arka uç hatasında ekran "yükleniyor…" yer tutucularında takılı kalmaz: toplamlar "—", kırılım ve
   * günlük "okunamadı" der. Neden `#statsLoadError` bandındadır; tekrar deneme "Yenile" düğmesidir.
   */
  function showStatisticsUnavailable() {
    const dash = '<span class="font-headline-sm text-headline-sm text-on-surface-variant">—</span>';
    const cleaned = document.getElementById('statsCleanedDisplay');
    if (cleaned) cleaned.innerHTML = dash;
    const tasks = document.getElementById('statsTasksDisplay');
    if (tasks) tasks.innerHTML = dash;
    const breakdown = document.getElementById('statsBreakdown');
    if (breakdown) {
      breakdown.innerHTML = '<div class="col-span-full p-4 rounded-xl bg-canvas border border-ink/20 text-center font-body-sm text-on-surface-variant">Kayıtlar okunamadı. Yenile ile yeniden deneyin.</div>';
    }
    const body = document.getElementById('statsHistoryTableBody');
    if (body) {
      body.innerHTML = '<tr><td colspan="5" class="py-4 text-center text-on-surface-variant font-body-sm">Geçmiş kayıtlar okunamadı.</td></tr>';
    }
  }

  async function fetchStatisticsDetailed(triggerBtn = null) {
    const refreshBtn = triggerBtn || document.getElementById('statsRefreshBtn');
    if (refreshBtn) {
      refreshBtn.classList.add('animate-spin');
      // Yenile: ikon mekanik 360° döner (bu ekranda bar yok)
      MacCareMotion.applyOperationMotion('refresh_gauge', refreshBtn, { gauges: [] });
    }

    const res = await invokeTauriDetailed('get_statistics');
    if (refreshBtn) refreshBtn.classList.remove('animate-spin');
    const loadError = document.getElementById('statsLoadError');
    if (loadError) {
      // Defter okunamıyorsa (bozuk dosya) neden ekranda kalır; yenilemek ve "Kayıtları sil" yolu açık.
      loadError.hidden = res.ok || res.reason !== 'backend';
      loadError.textContent = loadError.hidden ? '' : ipcErrorMessage(res.error);
    }

    if (res.ok) {
      cachedStatsData = res.data;
      updateStatisticsUI();
      if (triggerBtn) {
        showResultMotion(triggerBtn, true, 'İstatistikler güncellendi.');
      }
      return;
    }

    if (res.reason === 'no-ipc') {
      // Web preview: render empty data instead of staying silent; notify only once
      cachedStatsData = { history: [], cleanedGigabytes: 0, taskCount: 0 };
      updateStatisticsUI();
      // Açılışta sessiz kal; yalnız kullanıcı yenile düğmesine bastıysa bildir.
      if (triggerBtn) showResultMotion(triggerBtn, false, 'İstatistikler yalnız MacCare penceresinde görüntülenir');
      return;
    }

    showStatisticsUnavailable();
    if (triggerBtn) {
      showResultMotion(triggerBtn, false, ipcErrorMessage(res.error));
    }
  }

  /** "Kayıtları sil": ayrı onaydan sonra defteri siler (bozuk defteri de onarır). */
  async function resetStatistics(triggerBtn) {
    const confirmed = await showConfirmModal({
      title: 'İstatistik kayıtları silinsin mi?',
      description: 'Bu Mac\'taki temizlik geçmişi ve toplamlar silinir. Dosyalarınıza ve ayarlarınıza dokunulmaz.',
      warningText: 'Bu işlem geri alınamaz.',
      confirmText: 'Kayıtları sil',
    });
    if (!confirmed) return;
    MacCareMotion.setButtonBusy(triggerBtn, true, 'Siliniyor…');
    const res = await invokeTauriDetailed('reset_statistics');
    MacCareMotion.setButtonBusy(triggerBtn, false);
    if (!res.ok) {
      showInvokeError(triggerBtn, res);
      return;
    }
    cachedStatsData = null;
    await fetchStatisticsDetailed();
    initStatistics();
    showResultMotion(triggerBtn, true, 'İstatistik kayıtları silindi.');
  }

  function initStatisticsView() {
    const rangeAll = document.getElementById('statsRangeAll');
    const range30 = document.getElementById('statsRange30');
    const refreshBtn = document.getElementById('statsRefreshBtn');

    if (rangeAll) {
      rangeAll.addEventListener('click', () => {
        statsFilterRange = 'all';
        rangeAll.className = 'px-4 py-2 rounded-xl bg-primary-container text-on-surface font-label-md text-label-md font-bold uppercase border-2 border-ink shadow-[2px_2px_0px_var(--c-shadow)] cursor-pointer transition-all';
        if (range30) {
          range30.className = 'px-4 py-2 rounded-xl bg-canvas text-on-surface-variant font-label-md text-label-md font-bold uppercase border-2 border-ink/20 hover:border-ink cursor-pointer transition-all';
        }
        if (!cachedStatsData) {
          fetchStatisticsDetailed();
        } else {
          updateStatisticsUI();
        }
      });
    }

    if (range30) {
      range30.addEventListener('click', () => {
        statsFilterRange = '30';
        range30.className = 'px-4 py-2 rounded-xl bg-primary-container text-on-surface font-label-md text-label-md font-bold uppercase border-2 border-ink shadow-[2px_2px_0px_var(--c-shadow)] cursor-pointer transition-all';
        if (rangeAll) {
          rangeAll.className = 'px-4 py-2 rounded-xl bg-canvas text-on-surface-variant font-label-md text-label-md font-bold uppercase border-2 border-ink/20 hover:border-ink cursor-pointer transition-all';
        }
        if (!cachedStatsData) {
          fetchStatisticsDetailed();
        } else {
          updateStatisticsUI();
        }
      });
    }

    // Kategori filtresi çipleri (W2-6): statsCatAll + data-cat çipleri.
    // Yalnız tabloyu süzer; mevcut tarih aralığı sözleşmesi değişmez.
    // A-W1 markup'ı gecikirse seçici boş küme döner → sessiz kapalı.
    const statsCatChips = Array.from(document.querySelectorAll('#statsCategoryFilter [data-cat]'));
    statsCatChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        statsActiveCategory = chip.getAttribute('data-cat') || 'all';
        syncChipGroupActive(statsCatChips, (c) => (c.getAttribute('data-cat') || 'all') === statsActiveCategory);
        if (!cachedStatsData) {
          fetchStatisticsDetailed();
        } else {
          updateStatisticsUI();
        }
      });
    });

    if (refreshBtn) {
      refreshBtn.addEventListener('click', () => fetchStatisticsDetailed(refreshBtn));
    }
    const resetBtn = document.getElementById('statsResetBtn');
    if (resetBtn) {
      resetBtn.addEventListener('click', () => resetStatistics(resetBtn));
    }

    fetchStatisticsDetailed();
  }

  window.MacCareUI.refreshStatistics = fetchStatisticsDetailed;
  window.addEventListener('DOMContentLoaded', () => { initStatisticsView(); });
})();
