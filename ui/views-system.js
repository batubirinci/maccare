/** MacCare ekran modülü (ui/views-system.js) — window.MacCareUI köprüsü üzerinden çalışır (CSP 'self'). */
(function () {
  'use strict';
  const {
    MacCareMotion,
    invokeTauri,
    invokeTauriDetailed,
    ipcErrorMessage,
    showResultMotion,
    updateSysMonitorMeters,
  } = window.MacCareUI;
  const { formatBytes, formatDecimal, formatMemoryBytes } = window.MacCareFormat;

  /**
   * Pil doluluk göstergesi (#batteryGauge): 8 nötr segmentten oluşan barı
   * gerçek pil seviyesine göre doldurur. Seviye bilinmiyorsa nötr kalır.
   * Etiket (#batteryGaugeLabel) son okunan yüzdeyi gösterir.
   */
  function updateBatteryGauge(levelPercent) {
    const gauge = document.getElementById('batteryGauge');
    if (!gauge) return;
    const segments = gauge.querySelectorAll('span.h-full.flex-1');
    const label = document.getElementById('batteryGaugeLabel');

    if (levelPercent === null || levelPercent === undefined || Number.isNaN(Number(levelPercent))) {
      segments.forEach((seg) => {
        seg.classList.add('opacity-30');
        seg.classList.remove('opacity-100', 'bg-secondary-fixed', 'bg-error');
        seg.classList.add('bg-secondary-fixed-dim');
      });
      if (label) label.textContent = 'Yenile ile güncellenir';
      // Nötr durum: ölçüm attribute'ları temizlenir, gösterge gizli kalır
      gauge.setAttribute('aria-hidden', 'true');
      gauge.removeAttribute('aria-valuenow');
      return;
    }

    const level = Math.min(100, Math.max(0, Number(levelPercent)));
    const filled = Math.round((level / 100) * segments.length);
    segments.forEach((seg, i) => {
      const isFilled = i < filled;
      seg.classList.toggle('opacity-30', !isFilled);
      seg.classList.toggle('opacity-100', isFilled);
      // Kritik seviyede (<%20) mevcut uyarı tonuna, aksi halde nane dolgusuna geç
      seg.classList.toggle('bg-error', isFilled && level < 20);
      seg.classList.toggle('bg-secondary-fixed', isFilled && level >= 20);
      if (!isFilled) seg.classList.add('bg-secondary-fixed-dim');
    });
    if (label) label.textContent = `Son Okuma: %${Math.round(level)}`;
    // Ekran okuyucu: gerçek seviye geldiğinde gösterge ölçüm (meter) olarak
    // açıklanır; nötr kartta aria-hidden geri gelir.
    gauge.setAttribute('aria-hidden', 'false');
    gauge.setAttribute('role', 'meter');
    gauge.setAttribute('aria-label', 'Pil doluluk seviyesi');
    gauge.setAttribute('aria-valuemin', '0');
    gauge.setAttribute('aria-valuemax', '100');
    gauge.setAttribute('aria-valuenow', String(Math.round(level)));
  }

  /**
   * EKRAN 8: Sistem İzleme (view-sistem-izleme)
   */
  async function refreshSystemMonitorTelemetry(triggerBtn = null) {
    if (triggerBtn) {
      triggerBtn.disabled = true;
      MacCareMotion.setButtonBusy(triggerBtn, true, 'Güncelleniyor…');
      // Yenile: ibre ve bar göstergeleri mekanik döner + parlama kayar
      MacCareMotion.applyOperationMotion('refresh_gauge', triggerBtn, {
        gauges: ['sysCpuBar', 'sysRamBar', 'sysSsdBar', 'thermalBar']
      });
    }

    const [metricsRes, batteryRes, sysInfoRes] = await Promise.all([
      invokeTauriDetailed('get_system_metrics'),
      invokeTauriDetailed('get_battery'),
      invokeTauriDetailed('get_system_info')
    ]);
    const metrics = metricsRes.ok ? metricsRes.data : null;
    const battery = batteryRes.ok ? batteryRes.data : null;
    const sysInfo = sysInfoRes.ok ? sysInfoRes.data : null;

    if (triggerBtn) {
      triggerBtn.disabled = false;
      MacCareMotion.setButtonBusy(triggerBtn, false);
    }

    const anyBackendError = [metricsRes, batteryRes, sysInfoRes].some((r) => !r.ok && r.reason === 'backend');
    if (!metrics && !battery && !sysInfo) {
      if (triggerBtn) {
        if (anyBackendError) {
          const firstErr = [metricsRes, batteryRes, sysInfoRes].find((r) => !r.ok && r.reason === 'backend');
          showResultMotion(triggerBtn, false, ipcErrorMessage(firstErr.error));
        } else {
          showResultMotion(triggerBtn, false, 'Bu eylem yalnız MacCare penceresinde çalışır');
        }
      }
      return;
    }

    // 1. Update Metrics (shared with the 2.5s live polling — same telemetry on both screens)
    if (metrics) {
      updateSysMonitorMeters(
        metrics.cpuPercent ?? metrics.cpu_percent ?? 0,
        metrics.ramUsedGb ?? metrics.ram_used_gb ?? 0,
        metrics.ramTotalGb ?? metrics.ram_total_gb ?? 16,
        metrics.diskUsedGb ?? metrics.disk_used_gb ?? 0,
        metrics.diskTotalGb ?? metrics.disk_total_gb ?? 512,
        metrics.swapDiskGb ?? metrics.swap_disk_gb ?? 0
      );
    }

    // 2. Update Battery Card
    const batteryLevel = document.getElementById('batteryLevel');
    const batteryCycles = document.getElementById('batteryCycles');
    const batteryHealth = document.getElementById('batteryHealth');
    const batteryTemp = document.getElementById('batteryTemp');
    const batteryBadge = document.getElementById('batteryStatusBadge');

    if (battery) {
      const level = battery.levelPercent ?? battery.level_percent;
      const cycles = battery.cycleCount ?? battery.cycle_count;
      const health = battery.healthPercent ?? battery.health_percent;
      const temp = battery.temperatureC ?? battery.temperature_c;

      if (batteryLevel) batteryLevel.textContent = level !== null && level !== undefined ? `%${level}` : 'Bilgi yok';
      if (batteryCycles) batteryCycles.textContent = cycles !== null && cycles !== undefined ? `${cycles}` : 'Bilgi yok';
      if (batteryHealth) batteryHealth.textContent = health !== null && health !== undefined ? `%${health}` : 'Bilgi yok';
      if (batteryTemp) batteryTemp.textContent = temp !== null && temp !== undefined ? `${formatDecimal(temp)}°C` : 'Bilgi yok';

      // Pil doluluk göstergesi: 8 nötr segment gerçek seviyeye göre dolar
      updateBatteryGauge(level);

      if (batteryBadge) {
        if (level === null && cycles === null) {
          batteryBadge.textContent = 'Bilgi yok';
          batteryBadge.className = 'px-2 py-0.5 rounded-full bg-surface-container-high text-on-surface font-label-sm text-label-sm uppercase border border-ink/30';
        } else {
          batteryBadge.textContent = 'Okundu';
          batteryBadge.className = 'px-2 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-ink';
        }
      }
    } else {
      if (batteryLevel) batteryLevel.textContent = 'Bilgi yok';
      if (batteryCycles) batteryCycles.textContent = 'Bilgi yok';
      if (batteryHealth) batteryHealth.textContent = 'Bilgi yok';
      if (batteryTemp) batteryTemp.textContent = 'Bilgi yok';
      updateBatteryGauge(null);
      if (batteryBadge) {
        batteryBadge.textContent = 'Pil bilgisi yok';
        batteryBadge.className = 'px-2 py-0.5 rounded-full bg-surface-container-high text-on-surface font-label-sm text-label-sm uppercase border border-ink/30';
      }
    }

    // 2b. Thermal & Power card: real temperature from the battery sensor
    // (no separate thermal IPC exists; unsupported sensor → honest label)
    const thermalVal = document.getElementById('thermalVal');
    const thermalBar = document.getElementById('thermalBar');
    if (thermalVal) {
      const temp = battery ? (battery.temperatureC ?? battery.temperature_c) : null;
      if (temp !== null && temp !== undefined) {
        thermalVal.innerHTML = `${formatDecimal(temp)}<span class="font-headline-sm text-headline-sm text-on-surface-variant">°C</span>`;
        if (thermalBar) thermalBar.style.width = `${Math.min(100, Math.max(0, temp))}%`;
      } else {
        thermalVal.innerHTML = '<span class="font-headline-sm text-headline-sm text-on-surface-variant">Bilgi yok</span>';
        if (thermalBar) thermalBar.style.width = '0%';
      }
    }

    // 3. Update System Info Card
    const sysModel = document.getElementById('sysInfoModel');
    const sysCpu = document.getElementById('sysInfoCpu');
    const sysRam = document.getElementById('sysInfoRam');

    if (sysInfo) {
      const model = sysInfo.model;
      const processor = sysInfo.processor;
      const mem = sysInfo.memoryBytes ?? sysInfo.memory_bytes;

      if (sysModel) sysModel.textContent = model || 'Bilinmiyor';
      if (sysCpu) sysCpu.textContent = processor || 'Bilinmiyor';
      if (sysRam) sysRam.textContent = mem ? formatMemoryBytes(mem) : 'Bilinmiyor';
    }

    if (triggerBtn) {
      // Tarama tamamlandı: kart başlığına onay damgası
      const monitorHeading = document.querySelector('#view-sistem-izleme h1');
      if (monitorHeading) MacCareMotion.applyStampEffect(monitorHeading, 'GÜNCEL');
      showResultMotion(triggerBtn, true, 'Donanım telemetrisi güncellendi.');
    }
  }

  /**
   * Boot-time one-shot device identity from `get_system_info`
   * ({ model, processor, memoryBytes } — camelCase, all nullable):
   * - #sysDeviceLine (sidebar status tray): "Apple M4 • 18 GB Bellek"
   * - #sysInfoSubLine (Genel Bakış "Canlı Sistem Durumu" sub-line):
   *   "<model> Donanım İstatistikleri"
   * Deliberately separate from the 2.5s `get_system_metrics` polling: static
   * hardware facts are fetched once. In web preview (no IPC) the static
   * markup keeps its defaults. Elements missing from the DOM are skipped.
   */
  async function initStaticDeviceInfo() {
    // L5: kenar çubuğundaki sürüm Cargo'dan okunur (web önizlemede v0.1.0 kalır).
    const versionLabel = document.getElementById('appVersionLabel');
    const appApi = window.__TAURI__ && window.__TAURI__.app;
    if (versionLabel && appApi && typeof appApi.getVersion === 'function') {
      try { versionLabel.textContent = `v${await appApi.getVersion()}`; } catch (_) { /* web önizleme */ }
    }

    const sysInfo = await invokeTauri('get_system_info');
    if (!sysInfo) return;

    const model = sysInfo.model || null;
    const processor = sysInfo.processor || null;
    const memBytes = sysInfo.memoryBytes ?? sysInfo.memory_bytes ?? null;

    const deviceLine = document.getElementById('sysDeviceLine');
    if (deviceLine) {
      const head = processor || model || 'Mac';
      const tail = memBytes ? `${formatMemoryBytes(memBytes)} Bellek` : 'Bellek Bilgisi Yok';
      deviceLine.textContent = `${head} · ${tail}`;
    }

    const subLine = document.getElementById('sysInfoSubLine');
    if (subLine) {
      subLine.textContent = `${model || 'Mac'} Donanım İstatistikleri`;
    }
  }

  function initSystemMonitorControls() {
    const refreshBtn = document.getElementById('sysMonitorRefreshBtn');
    if (refreshBtn) {
      refreshBtn.addEventListener('click', () => refreshSystemMonitorTelemetry(refreshBtn));
    }
    refreshSystemMonitorTelemetry();
  }

  window.addEventListener('DOMContentLoaded', () => {
    initStaticDeviceInfo();
    initSystemMonitorControls();
  });
})();
