/**
 * MacCare UI Controller & Router
 * Connects 1:1 Stitch HTML/Tailwind frontend to native Rust backend via Tauri v2 IPC.
 */

(function () {
  'use strict';

  // Navigation Items & View Panes
  const navItems = document.querySelectorAll('.nav-item');
  const viewPanes = document.querySelectorAll('.view-pane');

  const ACTIVE_NAV_CLASSES = [
    'bg-primary-container',
    'text-on-surface',
    'font-bold',
    'shadow-[2px_2px_0px_#2C3442]',
    'border-2',
    'border-[#2C3442]'
  ];

  const INACTIVE_NAV_CLASSES = [
    'text-on-surface-variant',
    'hover:bg-surface-container-high',
    'hover:text-on-surface',
    'border',
    'border-transparent'
  ];

  /**
   * Cached Reduce Motion setting from preferences
   */
  let cachedReduceMotion = typeof window !== 'undefined' && window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  /**
   * Cached disk warning threshold (percent) from preferences — used to decide
   * whether the SSD fill bars stay in their normal tone or switch to the
   * existing warning tone. Defaults to 85 until preferences arrive.
   */
  const DEFAULT_DISK_WARNING_PERCENT = 85;
  let cachedDiskWarningPercent = DEFAULT_DISK_WARNING_PERCENT;

  /**
   * Appearance preference storage key for the web preview (no IPC). The Tauri
   * app persists the choice through save_preferences instead.
   */
  const APPEARANCE_STORAGE_KEY = 'maccare-appearance';

  /**
   * Normalized appearance mode currently applied: 'Açık' | 'Koyu' | 'Sistem'
   */
  let currentAppearanceMode = 'Açık';
  let systemThemeListenerAttached = false;

  /**
   * Apply the visual theme by toggling `html.dark` (the CSS override block for
   * `html.dark` ships with index.html). Accepts Turkish or English values.
   * 'Sistem' follows the OS and keeps live-updating via a single matchMedia
   * listener registered on first use.
   * @param {string} value 'Açık'/'Light' | 'Koyu'/'Dark' | 'Sistem'/'System'
   */
  function applyAppearance(value) {
    const mode = String(value || 'Açık').trim();
    const isDark = mode === 'Koyu' || mode === 'Dark' || mode === 'dark';
    const isSystem = mode === 'Sistem' || mode === 'System' || mode === 'system';
    currentAppearanceMode = isDark ? 'Koyu' : (isSystem ? 'Sistem' : 'Açık');

    const prefersDark = !!(window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches);
    const enableDark = isDark || (isSystem && prefersDark);
    // Tema değişimi: yumuşak morfolojik geçiş (reduceMotion'da anında)
    MacCareMotion.motionThemeChange(document.documentElement, () => {
      document.documentElement.classList.toggle('dark', enableDark);
    });

    if (isSystem && !systemThemeListenerAttached && window.matchMedia) {
      const mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
      const onSystemThemeChange = () => {
        if (currentAppearanceMode === 'Sistem') applyAppearance('Sistem');
      };
      if (typeof mediaQuery.addEventListener === 'function') {
        mediaQuery.addEventListener('change', onSystemThemeChange);
      } else if (typeof mediaQuery.addListener === 'function') {
        mediaQuery.addListener(onSystemThemeChange);
      }
      systemThemeListenerAttached = true;
    }
  }

  /**
   * Safe Tauri invoke helper with fallback for web preview
   */
  async function invokeTauri(command, args = {}) {
    try {
      if (window.__TAURI__ && window.__TAURI__.core && typeof window.__TAURI__.core.invoke === 'function') {
        const res = await window.__TAURI__.core.invoke(command, args);
        return res === undefined ? { ok: true } : res;
      }
      if (window.__TAURI__ && typeof window.__TAURI__.invoke === 'function') {
        const res = await window.__TAURI__.invoke(command, args);
        return res === undefined ? { ok: true } : res;
      }
    } catch (err) {
      console.warn(`[Tauri IPC error] ${command}:`, err);
    }
    return null;
  }

  /**
   * Detailed Tauri invoke helper that distinguishes three outcomes:
   * - { ok: true,  reason: 'ok',      data }           → command succeeded
   * - { ok: false, reason: 'backend', error }           → command ran but returned Err (real message)
   * - { ok: false, reason: 'no-ipc',  error: null }     → no Tauri bridge (web preview)
   * Keeps the legacy `invokeTauri` contract intact for existing callers.
   */
  async function invokeTauriDetailed(command, args = {}) {
    const bridge = window.__TAURI__;
    const invoke = bridge && bridge.core && typeof bridge.core.invoke === 'function'
      ? bridge.core.invoke
      : (bridge && typeof bridge.invoke === 'function' ? bridge.invoke : null);

    if (!invoke) {
      return { ok: false, reason: 'no-ipc', error: null, data: null };
    }

    try {
      const res = await invoke(command, args);
      return { ok: true, reason: 'ok', error: null, data: res === undefined ? { ok: true } : res };
    } catch (err) {
      console.warn(`[Tauri IPC error] ${command}:`, err);
      return { ok: false, reason: 'backend', error: err, data: null };
    }
  }

  /**
   * Human-readable message from a backend Err value.
   */
  function ipcErrorMessage(err) {
    if (err && typeof err === 'object' && typeof err.message === 'string' && err.message) {
      return err.message;
    }
    const text = String(err || '').trim();
    return text && text !== '[object Object]' ? text : 'İşlem başarısız oldu';
  }

  /**
   * Error feedback for detailed invoke results: real backend message vs. preview hint.
   */
  function showInvokeError(triggerButton, detailed) {
    if (detailed && detailed.reason === 'backend') {
      showResultMotion(triggerButton, false, ipcErrorMessage(detailed.error));
    } else {
      showResultMotion(triggerButton, false, 'Bağlantı yok: uygulama penceresinde dene');
    }
  }

  function formatBytes(bytes) {
    if (!bytes || bytes <= 0) return '0 B';
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    const i = Math.floor(Math.log(bytes) / Math.log(1024));
    return `${(bytes / Math.pow(1024, i)).toFixed(1)} ${units[i]}`;
  }

  function escapeHtml(str) {
    if (str === null || str === undefined) return '';
    return String(str)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#039;');
  }

  function escapeAttr(str) {
    return escapeHtml(str);
  }

  /* ==========================================================================
   * FILTRE ÇİPİ + CTA NABZI ORTAK YARDIMCILARI (UX düzeltme paketi 2026-10-15)
   * Ekran başına yerel filtre durumları bu yardımcılarla senkronize edilir.
   * Hiçbir filtre yeni tarama/komut tetiklemez — yalnızca önbellekteki
   * taranan verinin render'ını etkiler (AGENTS.md: taramayı kullanıcı başlatır).
   * ======================================================================== */

  /**
   * Filtre çipi grubunu mevcut sıcak-retro görsel sözleşmeyle senkronlar:
   * aktif çip bg-primary-container, pasif çip bg-surface-container-lowest.
   * Sınıflar yalnız toggle edilir; çipin diğer sınıfları (padding, kenarlık)
   * A-W1 markup'ından geldiği gibi korunur. aria-pressed her zaman takip eder.
   */
  function syncChipGroupActive(chipEls, isActiveFn) {
    chipEls.forEach((chip) => {
      const isActive = !!isActiveFn(chip);
      chip.classList.toggle('bg-primary-container', isActive);
      chip.classList.toggle('bg-surface-container-lowest', !isActive);
      chip.classList.toggle('hover:bg-surface-container-low', !isActive);
      chip.setAttribute('aria-pressed', isActive ? 'true' : 'false');
    });
  }

  /**
   * CTA 'bana dokun' nabzı (spec madde 5): tarama var + seçim yokken butona
   * .btn-pulse eklenir; seçim yapıldığında veya buton devre dışıyken kaldırılır.
   * reduceMotion bastırması CSS sözleşmesiyle yapılır
   * (body.reduce-motion .btn-pulse { animation: none !important; }) —
   * MacCareMotion'un mevcut body.reduce-motion gövde sınıfı kilidiyle uyumlu,
   * yeni bağımsız bir motion yolu açılmaz (setCachedReduceMotion zinciri değişmez).
   */
  function syncCtaPulse(button, pulseActive) {
    if (!button) return;
    button.classList.toggle('btn-pulse', !!pulseActive && !button.disabled);
  }

  /* ==========================================================================
   * MACCARE WARM RETRO-TECH MOTION & INLINE FEEDBACK ENGINE
   * (notes/motion/motion-system.md — Sıfır Toast, 10 İşlem Animasyonu)
   * Tüm bildirimler eylemin bağlamına kenetlenir: satır içi uyarı bandı,
   * buton durum dönüşümü, damga efekti, kart uçuşu. Toast ÜRETİMEZ.
   * ======================================================================== */
  const MacCareMotion = (function () {
    let _cachedReduceMotion = typeof window !== 'undefined'
      && window.matchMedia
      && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

    function setReduceMotion(enabled) {
      _cachedReduceMotion = !!enabled;
      if (typeof document !== 'undefined' && document.body) {
        document.body.classList.toggle('reduce-motion', _cachedReduceMotion);
      }
    }

    function isReduceMotionActive() {
      return _cachedReduceMotion;
    }

    // Aktif görünümün ilk kartı: uyarı bandı için varsayılan kenetleme noktası
    function activePaneAnchor() {
      const pane = document.querySelector('.view-pane:not(.hidden)');
      return pane ? (pane.querySelector('section') || pane) : null;
    }

    // (1) TARAMA BAŞLAMA: Radar Süzülmesi
    function motionScanStart(triggerElement, options = {}) {
      const trackId = options.trackId || 'qcProgressBar';
      const track = document.getElementById(trackId);
      if (!track) return;
      const parent = track.parentElement;
      if (!parent) return;
      parent.classList.add('radar-sweep-track');
      let beam = parent.querySelector('.radar-sweep-beam');
      if (!beam && !_cachedReduceMotion) {
        beam = document.createElement('div');
        beam.className = 'radar-sweep-beam';
        parent.appendChild(beam);
      }
    }

    function stopRadarBeam(trackId) {
      const track = document.getElementById(trackId || 'qcProgressBar');
      if (track && track.parentElement) {
        const beam = track.parentElement.querySelector('.radar-sweep-beam');
        if (beam) beam.remove();
      }
    }

    // (2) TARAMA TAMAMLANMA: KPI Sayacı + Damga Vurma
    function motionScanComplete(containerElement, options = {}) {
      stopRadarBeam(options.trackId);

      const valEl = typeof options.valElement === 'string'
        ? document.getElementById(options.valElement)
        : (options.valElement || (containerElement ? containerElement.querySelector('.font-display') : null));

      if (valEl && options.countTo !== undefined) {
        animateNumberCount(valEl, options.countFrom || 0, options.countTo, {
          duration: options.duration || 600,
          suffix: options.suffix || '',
          formatFn: options.formatFn
        });
      }

      const stampTarget = containerElement || valEl;
      if (stampTarget && options.stampText) {
        applyStampEffect(stampTarget, options.stampText);
      }
    }

    function animateNumberCount(element, start, end, { duration = 600, suffix = '', formatFn = null }) {
      if (_cachedReduceMotion || duration <= 0) {
        element.innerHTML = formatFn ? formatFn(end) : `${end} ${suffix}`;
        return;
      }

      const startTime = performance.now();
      const isFloating = String(end).includes('.') || String(start).includes('.');

      function finalWrite() {
        if (formatFn) {
          element.innerHTML = formatFn(end);
        } else {
          const displayed = isFloating ? Number(end).toFixed(1) : String(Math.round(end));
          element.innerHTML = `${displayed} <span class="font-headline-sm text-headline-sm text-on-surface-variant">${suffix}</span>`;
        }
      }

      function update(now) {
        const elapsed = now - startTime;
        const progress = Math.min(1, elapsed / duration);
        if (progress >= 1) {
          finalWrite();
          element.classList.add('animate-kpi-rebound');
          setTimeout(() => element.classList.remove('animate-kpi-rebound'), 380);
          return;
        }
        // easeOutExpo
        const ease = 1 - Math.pow(2, -10 * progress);
        const current = start + (end - start) * ease;
        if (formatFn) {
          element.innerHTML = formatFn(current);
        } else {
          const displayed = isFloating ? current.toFixed(1) : String(Math.round(current));
          element.innerHTML = `${displayed} <span class="font-headline-sm text-headline-sm text-on-surface-variant">${suffix}</span>`;
        }
        requestAnimationFrame(update);
      }

      requestAnimationFrame(update);
    }

    function applyStampEffect(targetElement, stampText) {
      const mount = targetElement && targetElement.parentElement
        ? targetElement.parentElement
        : null;
      if (!mount) return;
      const existing = mount.querySelector('.maccare-stamp-badge');
      if (existing) existing.remove();

      const stamp = document.createElement('span');
      stamp.className = 'maccare-stamp-badge' + (_cachedReduceMotion ? '' : ' animate-stamp-slam');
      stamp.innerHTML = `<span class="material-symbols-outlined" style="font-size:14px;">verified</span> ${escapeHtml(stampText)}`;

      targetElement.insertAdjacentElement('afterend', stamp);

      setTimeout(() => {
        if (!stamp.parentElement) return;
        stamp.style.transition = 'opacity 240ms ease, transform 240ms ease';
        stamp.style.opacity = '0';
        stamp.style.transform = 'scale(0.8) rotate(-6deg)';
        setTimeout(() => stamp.remove(), 260);
      }, 4500);
    }

    // (3) TEMİZLİK: Kartların Çöpe Uçuşu & Buton Başarı Dönüşümü
    // Kartlar seçici (string) ya da doğrudan eleman listesi ile verilebilir.
    // Promise döner: kart uçuşları bittiğinde (ya da reduceMotion'da anında) çözülür.
    function motionClean(cleanButton, options = {}) {
      const cards = Array.isArray(options.cards)
        ? options.cards.filter(Boolean)
        : Array.from(document.querySelectorAll(options.cardSelector || '.cleanable-card-item'));
      const trashTarget = typeof options.trashTarget === 'string'
        ? document.querySelector(options.trashTarget)
        : (options.trashTarget || document.getElementById('trashCard'));

      const flyMs = 620;
      const staggerMs = 40;

      // Çöp kutusu yutma refleksi: kart uçuşu olsun ya da olmamalı tetiklenir
      if (trashTarget) {
        const swallowDelay = _cachedReduceMotion ? 0 : (cards.length * staggerMs + 200);
        setTimeout(() => {
          if (_cachedReduceMotion) return;
          trashTarget.classList.add('animate-trash-swallow');
          setTimeout(() => trashTarget.classList.remove('animate-trash-swallow'), 460);
        }, swallowDelay);
      }

      const flyDone = new Promise((resolve) => {
        if (_cachedReduceMotion || cards.length === 0 || !trashTarget) {
          if (!_cachedReduceMotion) { resolve(); return; }
          cards.forEach((card) => card.remove());
          resolve();
          return;
        }
        const trashRect = trashTarget.getBoundingClientRect();
        const trashCenterX = trashRect.left + trashRect.width / 2;
        const trashCenterY = trashRect.top + trashRect.height / 2;

        let pending = cards.length;
        cards.forEach((card, index) => {
          const cardRect = card.getBoundingClientRect();
          const deltaX = trashCenterX - (cardRect.left + cardRect.width / 2);
          const deltaY = trashCenterY - (cardRect.top + cardRect.height / 2);
          card.style.setProperty('--target-x', `${deltaX}px`);
          card.style.setProperty('--target-y', `${deltaY}px`);

          setTimeout(() => {
            card.classList.add('animate-card-fly');
            const onEnd = () => {
              card.remove();
              pending -= 1;
              if (pending <= 0) resolve();
            };
            card.addEventListener('animationend', onEnd, { once: true });
            // Animasyon olayı her webview'de garantili değil: süre bazlı yedek
            setTimeout(() => {
              if (card.parentElement) {
                card.remove();
                pending -= 1;
                if (pending <= 0) resolve();
              }
            }, flyMs + 60);
          }, index * staggerMs);
        });
      });

      // Buton Başarıya Dönüşür ("Temizlendi ✓")
      if (cleanButton) {
        const originalHtml = cleanButton.innerHTML;
        cleanButton.classList.add('btn-status-success');
        cleanButton.innerHTML = `
          <span class="material-symbols-outlined text-[18px]">check_circle</span>
          <span>${escapeHtml(options.successLabel || 'Temizlendi ✓')}</span>
        `;
        setTimeout(() => {
          cleanButton.classList.remove('btn-status-success');
          cleanButton.innerHTML = originalHtml;
        }, options.resetDelay || 2600);
      }

      return flyDone;
    }

    // (4) KLASÖR SEÇME: Çip Yaylanması & Seçim Pulu
    function motionSelectFolder(chipElement, options = {}) {
      if (!chipElement) return;

      if (!_cachedReduceMotion) {
        chipElement.classList.add('animate-chip-select');
        setTimeout(() => chipElement.classList.remove('animate-chip-select'), 340);
      }

      const pulId = 'folderSelectPul';
      const existing = chipElement.querySelector(`#${pulId}`);
      if (existing) existing.remove();

      const pul = document.createElement('span');
      pul.id = pulId;
      pul.className = 'px-1.5 rounded-md bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442] shadow-[1px_1px_0px_#2C3442] ml-1.5'
        + (_cachedReduceMotion ? '' : ' animate-pul-pop');
      pul.textContent = options.label || 'SEÇİLDİ';
      chipElement.appendChild(pul);

      setTimeout(() => {
        if (pul.parentElement) pul.remove();
      }, 2800);
    }

    // (5) TEMA DEĞİŞİMİ: Yumuşak Morfolojik Geçiş
    function motionThemeChange(rootElement, applyFn) {
      const root = rootElement || document.documentElement;
      if (_cachedReduceMotion) {
        applyFn();
        return;
      }
      root.classList.add('theme-transitioning');
      applyFn();
      setTimeout(() => root.classList.remove('theme-transitioning'), 360);
    }

    // (6) EKRAN GEÇİŞİ: Kaydır + Otur (Slide & Settle)
    function motionScreenTransition(targetPane) {
      if (!targetPane) return;
      if (_cachedReduceMotion) return;
      targetPane.classList.add('animate-view-settle');
      targetPane.addEventListener(
        'animationend',
        () => targetPane.classList.remove('animate-view-settle'),
        { once: true }
      );
      // Yedek: animasyon olayı gelmezse sınıf kalmasın
      setTimeout(() => targetPane.classList.remove('animate-view-settle'), 400);
    }

    // (7) YENİLE: Gauge & Barların Dolumu
    function motionRefreshGauge(triggerButton, options = {}) {
      if (triggerButton && !_cachedReduceMotion) {
        const icon = triggerButton.querySelector('.material-symbols-outlined');
        if (icon) {
          icon.classList.add('animate-gauge-spin');
          setTimeout(() => icon.classList.remove('animate-gauge-spin'), 680);
        }
      }

      const gaugeIds = options.gauges || ['sysCpuBar', 'sysRamBar', 'sysSsdBar', 'thermalBar'];
      gaugeIds.forEach((id) => {
        const bar = document.getElementById(id);
        if (!bar) return;
        const track = bar.parentElement;
        if (!track || _cachedReduceMotion) return;
        track.classList.add('gauge-track-wrapper', 'gauge-shimmer-bar');
        setTimeout(() => track.classList.remove('gauge-track-wrapper', 'gauge-shimmer-bar'), 1000);
      });
    }

    // (8) FINDER'DA AÇ: Dışa Doğru Radar Halka Yayılması
    function motionOpenInFinder(openButton) {
      if (!openButton) return;
      if (!_cachedReduceMotion) {
        openButton.classList.add('animate-finder-launch');
        setTimeout(() => openButton.classList.remove('animate-finder-launch'), 500);
      }
    }

    // (9) HATA: Sarsıntı + SATIR İÇİ UYARI BANDI (TOAST YOK!)
    function motionError(triggerElement, options = {}) {
      const message = options.message || 'İşlem gerçekleştirilemedi';
      const alertType = options.type === 'warning' ? 'warning' : 'error';

      if (triggerElement && !_cachedReduceMotion) {
        triggerElement.classList.add('animate-shake');
        setTimeout(() => triggerElement.classList.remove('animate-shake'), 540);
      }

      showInlineAlert(triggerElement, message, alertType, options.autoDismissMs === undefined ? 4500 : options.autoDismissMs);
    }

    /**
     * Tamamen toast-free Satır İçi Uyarı Bandı yerleştirir.
     * Tetikleyicinin bulunduğu kartın (section) altına kenetlenir;
     * kart yoksa aktif görünümün ilk bölümüne, o da yoksa tetikleyicinin
     * ebeveynine eklenir.
     */
    function showInlineAlert(anchorElement, message, type = 'error', autoDismissMs = 4500) {
      const mount = (anchorElement && (anchorElement.closest('section') || anchorElement.parentElement))
        || activePaneAnchor()
        || document.querySelector('main')
        || document.body;

      // Aynı karta kenetlenmiş eski bandı kaldır (tek bant ilkesi)
      const existing = mount.querySelector(':scope > .maccare-inline-alert');
      if (existing) existing.remove();

      const banner = document.createElement('div');
      const typeClass = type === 'warning' ? 'alert-warning' : (type === 'success' ? 'alert-success' : '');
      const animClass = _cachedReduceMotion ? '' : 'animate-inline-alert';
      const iconName = type === 'warning' ? 'warning' : (type === 'success' ? 'check_circle' : 'error');

      banner.className = `maccare-inline-alert ${typeClass} ${animClass}`.trim();
      banner.setAttribute('role', type === 'success' ? 'status' : 'alert');
      banner.setAttribute('aria-live', type === 'success' ? 'polite' : 'assertive');

      banner.innerHTML = `
        <div class="flex items-center gap-2.5 min-w-0">
          <span class="material-symbols-outlined shrink-0" style="font-size:20px;">${iconName}</span>
          <span class="font-bold break-words">${escapeHtml(message)}</span>
        </div>
        <button type="button" class="maccare-inline-alert-dismiss" aria-label="Uyarıyı Kapat">
          <span class="material-symbols-outlined" style="font-size:16px;">close</span>
        </button>
        <div class="maccare-inline-alert-timer"></div>
      `;

      const closeBtn = banner.querySelector('.maccare-inline-alert-dismiss');
      if (closeBtn) {
        closeBtn.addEventListener('click', (e) => {
          e.stopPropagation();
          dismissInlineAlert(banner);
        });
      }

      mount.appendChild(banner);

      const timerBar = banner.querySelector('.maccare-inline-alert-timer');
      if (timerBar && !_cachedReduceMotion && autoDismissMs > 0) {
        timerBar.style.transition = `transform ${autoDismissMs}ms linear`;
        requestAnimationFrame(() => {
          timerBar.style.transform = 'scaleX(0)';
        });
      }

      if (autoDismissMs > 0) {
        setTimeout(() => dismissInlineAlert(banner), autoDismissMs);
      }
    }

    function dismissInlineAlert(banner) {
      if (!banner || !banner.parentElement) return;
      if (_cachedReduceMotion) {
        banner.remove();
        return;
      }
      banner.style.transition = 'opacity 180ms ease, max-height 200ms ease, transform 180ms ease';
      banner.style.opacity = '0';
      banner.style.transform = 'translateY(-6px)';
      banner.style.maxHeight = '0';
      setTimeout(() => banner.remove(), 210);
    }

    // (10) BOŞ DURUM: Maskot Hafif Salınımı
    function motionEmptyIdle(mascotElement, options = {}) {
      if (!mascotElement) return;
      if (_cachedReduceMotion || options.active === false) {
        mascotElement.classList.remove('animate-mascot-bob');
        return;
      }
      mascotElement.classList.add('animate-mascot-bob');
    }

    /**
     * Tüm 10 işlemi tek sözleşme üzerinden çalıştıran ana fonksiyon.
     * @param {'scan_start'|'scan_complete'|'clean'|'select_folder'|'theme_change'|'screen_transition'|'refresh_gauge'|'open_in_finder'|'error'|'empty_idle'} op
     */
    function applyOperationMotion(op, element, options = {}) {
      switch (op) {
        case 'scan_start': return motionScanStart(element, options);
        case 'scan_complete': return motionScanComplete(element, options);
        case 'clean': return motionClean(element, options);
        case 'select_folder': return motionSelectFolder(element, options);
        case 'theme_change': return motionThemeChange(element, options.applyFn);
        case 'screen_transition': return motionScreenTransition(element);
        case 'refresh_gauge': return motionRefreshGauge(element, options);
        case 'open_in_finder': return motionOpenInFinder(element);
        case 'error': return motionError(element, options);
        case 'empty_idle': return motionEmptyIdle(element, options);
        default:
          console.warn(`[MacCareMotion] Bilinmeyen işlem: ${op}`);
          return undefined;
      }
    }

    return {
      applyOperationMotion,
      setReduceMotion,
      isReduceMotionActive,
      showInlineAlert,
      dismissInlineAlert,
      stopRadarBeam,
      animateNumberCount,
      applyStampEffect,
      motionScanStart,
      motionScanComplete,
      motionClean,
      motionSelectFolder,
      motionThemeChange,
      motionScreenTransition,
      motionRefreshGauge,
      motionOpenInFinder,
      motionError,
      motionEmptyIdle
    };
  })();

  /**
   * Central setter for the cached reduce-motion flag: keeps the module
   * state and the body.reduce-motion class in sync with preferences.
   */
  function setCachedReduceMotion(enabled) {
    cachedReduceMotion = !!enabled;
    MacCareMotion.setReduceMotion(cachedReduceMotion);
  }

  /**
   * Motion feedback system for Action Buttons — TOAST-FREE (Sıfır Toast).
   * - Success: triggerButton ikonu 2 sn check_circle'a dönüşür + nane yeşili
   *   kontur; bilgi metni tetikleyicinin kartına SATIR İÇİ başarı bandı
   *   olarak kenetlenir (motion-system.md §5.1).
   * - Failure: tetikleyici mekanik sarsıntı yapar ve hemen altına 2px mürekkep
   *   çerçeveli Satır İçi Uyarı Bandı açılır (Toast YOK).
   * - If window.__TAURI__ is missing, always failure with dedicated message.
   * - If reduceMotion is active, animation classes are skipped (color + text only).
   *
   * @param {HTMLElement|null} triggerButton Button element that triggered the action
   * @param {boolean} ok Success (true) or Failure (false)
   * @param {string} message Feedback description or report text
   */
  function showResultMotion(triggerButton, ok, message) {
    const hasTauri = typeof window !== 'undefined' && !!window.__TAURI__;
    if (!hasTauri) {
      ok = false;
      message = 'Bağlantı yok: bu eylem uygulama penceresinde çalışır';
    }

    if (ok) {
      // 1. Trigger Button Feedback: check dönüşümü + nane konturu
      if (triggerButton) {
        const iconEl = triggerButton.querySelector('.material-symbols-outlined');
        if (iconEl) {
          const origIcon = iconEl.textContent;
          iconEl.textContent = 'check_circle';
          iconEl.classList.remove('animate-spin');
          if (!cachedReduceMotion) {
            iconEl.classList.add('animate-pop-in');
          }
          setTimeout(() => {
            iconEl.textContent = origIcon;
            if (!cachedReduceMotion) {
              iconEl.classList.remove('animate-pop-in');
            }
          }, 2000);
        }
        triggerButton.classList.add('border-[#4ECDC4]');
        setTimeout(() => triggerButton.classList.remove('border-[#4ECDC4]'), 2200);
      }
      // 2. Satır içi başarı bandı: bilgi metni bağlama kenetlenir
      if (message) {
        MacCareMotion.showInlineAlert(triggerButton, message, 'success', 4000);
      }
    } else {
      // Hata: sarsıntı + satır içi uyarı bandı (TOAST YOK)
      MacCareMotion.applyOperationMotion('error', triggerButton, {
        message: message || 'İşlem başarısız',
        type: 'error',
        autoDismissMs: 4500
      });
    }
  }

  /**
   * Toast-free notification wrapper: asla #toastRoot/#toastContainer içine
   * yüzen eleman basmaz (motion-system.md §5.2). Mesaj aktif görünümdeki
   * bağlama satır içi bant olarak kenetlenir.
   */
  function showToast(message, type = 'info') {
    const activePane = document.querySelector('.view-pane:not(.hidden)');
    const anchor = activePane ? (activePane.querySelector('button') || activePane.querySelector('.font-headline-sm')) : null;

    if (type === 'error') {
      MacCareMotion.applyOperationMotion('error', anchor, { message, type: 'error' });
    } else if (type === 'success') {
      showResultMotion(anchor, true, message);
    } else {
      // Bilgi / Nötr durum: kehribar tonlu satır içi bant
      MacCareMotion.showInlineAlert(anchor, message, 'warning', 3800);
    }
  }

  /**
   * Standalone Neo-Brutalist confirmation modal controller
   */
  let modalResolveCallback = null;

  function showConfirmModal({ title, description, warningText = null, details = [], confirmText = 'Onayla ve Çöpe Taşı', cancelText = 'Vazgeç' }) {
    const modal = document.getElementById('confirmModal');
    const titleEl = document.getElementById('modalTitle');
    const descEl = document.getElementById('modalDesc');
    const warnEl = document.getElementById('modalWarningBox');
    const detailsEl = document.getElementById('modalDetails');
    const confirmBtn = document.getElementById('modalConfirmBtn');
    const cancelBtn = document.getElementById('modalCancelBtn');

    if (!modal) return Promise.resolve(true);

    if (titleEl) titleEl.textContent = title;
    if (descEl) descEl.textContent = description;
    if (confirmBtn) confirmBtn.textContent = confirmText;
    if (cancelBtn) cancelBtn.textContent = cancelText;

    if (warnEl) {
      if (warningText) {
        warnEl.textContent = warningText;
        warnEl.classList.remove('hidden');
      } else {
        warnEl.classList.add('hidden');
      }
    }

    if (detailsEl) {
      if (details && details.length > 0) {
        detailsEl.innerHTML = details.map((d) => `<div class="truncate text-on-surface-variant">• ${escapeHtml(d)}</div>`).join('');
        detailsEl.classList.remove('hidden');
      } else {
        detailsEl.classList.add('hidden');
      }
    }

    modal.classList.remove('hidden');
    modal.classList.add('flex');
    if (cancelBtn) cancelBtn.focus();

    return new Promise((resolve) => {
      modalResolveCallback = resolve;
    });
  }

  function initConfirmModal() {
    const modal = document.getElementById('confirmModal');
    const confirmBtn = document.getElementById('modalConfirmBtn');
    const cancelBtn = document.getElementById('modalCancelBtn');

    function closeModal(result) {
      if (modal) {
        modal.classList.add('hidden');
        modal.classList.remove('flex');
      }
      if (modalResolveCallback) {
        modalResolveCallback(result);
        modalResolveCallback = null;
      }
    }

    if (confirmBtn) confirmBtn.addEventListener('click', () => closeModal(true));
    if (cancelBtn) cancelBtn.addEventListener('click', () => closeModal(false));

    if (modal) {
      modal.addEventListener('click', (e) => {
        if (e.target === modal) closeModal(false);
      });
    }

    window.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && modal && !modal.classList.contains('hidden')) {
        closeModal(false);
      }
    });
  }

  /**
   * Switch active view by view ID
   * @param {string} viewId e.g. 'genel-bakis', 'hizli-temizlik'
   */
  function switchView(viewId) {
    if (!viewId) return;

    // Update Nav Links
    navItems.forEach((link) => {
      const targetView = link.getAttribute('data-view');
      if (targetView === viewId) {
        link.classList.remove(...INACTIVE_NAV_CLASSES);
        link.classList.add(...ACTIVE_NAV_CLASSES);
      } else {
        link.classList.remove(...ACTIVE_NAV_CLASSES);
        link.classList.add(...INACTIVE_NAV_CLASSES);
      }
    });

    // Update View Panes
    let targetPaneFound = false;
    viewPanes.forEach((pane) => {
      if (pane.id === `view-${viewId}`) {
        pane.classList.remove('hidden');
        pane.classList.add('flex');
        // Ekran geçişi: Kaydır + Otur (Slide & Settle)
        MacCareMotion.motionScreenTransition(pane);
        targetPaneFound = true;
      } else {
        pane.classList.add('hidden');
        pane.classList.remove('flex');
      }
    });

    if (targetPaneFound) {
      window.location.hash = viewId;
    }
  }

  // Bind Click Handlers to Navigation
  navItems.forEach((link) => {
    link.addEventListener('click', (e) => {
      e.preventDefault();
      const viewId = link.getAttribute('data-view');
      switchView(viewId);
    });
  });

  // Handle Initial Route via Hash or Default to 'genel-bakis'
  window.addEventListener('DOMContentLoaded', () => {
    const initialHash = window.location.hash.replace('#', '') || 'genel-bakis';
    switchView(initialHash);

    // Motion engine sync: body.reduce-motion kilidi + maskot boş durum salınımı
    setCachedReduceMotion(cachedReduceMotion);
    document.querySelectorAll('main .view-pane > section:first-of-type img').forEach((img) => {
      MacCareMotion.applyOperationMotion('empty_idle', img, { active: true });
    });
    const robotQuoteEl = document.getElementById('robotQuote');
    const robotBubble = robotQuoteEl ? robotQuoteEl.parentElement : null;
    if (robotBubble && !cachedReduceMotion) {
      robotBubble.classList.add('animate-bubble-float');
    }

    initConfirmModal();
    loadInitialPreferences();
    initStaticDeviceInfo();
    initOverviewControls();
    initQuickCleanControls();
    initBrowserControls();
    initDuplicateControls();
    initPhotosControls();
    initApplicationsControls();
    initStartupControls();
    initLiveSystemMetrics();
    initStatistics();
    initStatisticsView();
    initSystemMonitorControls();
    initSettingsControls();
  });

  window.addEventListener('hashchange', () => {
    const hash = window.location.hash.replace('#', '');
    if (hash) {
      switchView(hash);
    }
  });

  /**
   * Load initial preferences & cache reduceMotion
   */
  async function loadInitialPreferences() {
    const prefs = await invokeTauri('get_preferences');
    if (prefs) {
      setCachedReduceMotion(!!(prefs.reduceMotion ?? prefs.reduce_motion));
      const rmInput = document.getElementById('prefReduceMotion');
      if (rmInput) rmInput.checked = cachedReduceMotion;
      cachedDiskWarningPercent = prefs.diskWarningPercent ?? prefs.disk_warning_percent ?? DEFAULT_DISK_WARNING_PERCENT;
      // Temayı boot'ta uygula (Ayarlar ekranındaki radyo işaretlemesinden bağımsız)
      applyAppearance(prefs.appearance || 'Açık');
    } else {
      // Web önizleme (IPC yok): tema yalnızca localStorage'dan gelir
      let storedAppearance = null;
      try {
        storedAppearance = localStorage.getItem(APPEARANCE_STORAGE_KEY);
      } catch (storageErr) {
        console.warn('[MacCare] Görünüm tercihi okunamadı:', storageErr);
      }
      applyAppearance(storedAppearance || 'Açık');
    }
  }

  /**
   * Load initial statistics from Rust LocalStore
   */
  async function initStatistics() {
    const stats = await invokeTauri('get_statistics');
    if (stats) {
      const kpi1 = document.getElementById('kpi1_val');
      const cleanedGb = stats.cleanedGigabytes ?? stats.cleaned_gigabytes;
      if (kpi1 && cleanedGb !== undefined) {
        kpi1.innerHTML = `${cleanedGb.toFixed(1)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span>`;
      }
      const kpi2 = document.getElementById('kpi2_val');
      const taskCount = stats.taskCount ?? stats.task_count;
      if (kpi2 && taskCount !== undefined) {
        kpi2.innerHTML = `${taskCount} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Görev</span>`;
      }
    }
  }

  /**
   * Switch a disk fill bar between the existing normal tone and the existing
   * warning tone based on the cached disk_warning_percent preference. Only
   * swaps classes that already exist in the design system; markup stays as-is.
   */
  function applyDiskFillTone(bar, diskPct) {
    if (!bar) return;
    const warning = diskPct >= cachedDiskWarningPercent;
    bar.classList.toggle('bg-error', warning);
    bar.classList.toggle('bg-primary-container', !warning);
  }

  /**
   * Write CPU/RAM/SSD values into the Sistem İzleme screen meters
   * (sysCpuVal, sysRamVal, sysSsdVal and their bars). Shared by the 2.5s
   * live polling and the manual "Yenile" flow so both screens always show
   * the same telemetry.
   *
   * Bar/text consistency: every bar reflects used/total*100 and the text
   * lines spell out the same ratio, so the fill width and the numbers can
   * never tell different stories.
   */
  function updateSysMonitorMeters(cpuPercent, ramUsed, ramTotal, diskUsed, diskTotal) {
    const cpuVal = document.getElementById('sysCpuVal');
    if (cpuVal) cpuVal.innerHTML = `%${Math.round(cpuPercent)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Yük</span>`;
    const cpuBar = document.getElementById('sysCpuBar');
    if (cpuBar) cpuBar.style.width = `${Math.min(100, Math.max(5, cpuPercent))}%`;

    const ramUsedPct = ramTotal > 0 ? (ramUsed / ramTotal) * 100 : 0;
    const ramVal = document.getElementById('sysRamVal');
    if (ramVal) ramVal.innerHTML = `${ramUsed.toFixed(1)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span>`;
    const ramSub = document.getElementById('sysRamSub');
    if (ramSub) {
      ramSub.textContent = `${ramUsed.toFixed(1)} / ${ramTotal.toFixed(0)} GB Kullanılıyor • ${Math.max(0, ramTotal - ramUsed).toFixed(1)} GB Serbest`;
    }
    const ramBar = document.getElementById('sysRamBar');
    if (ramBar) ramBar.style.width = `${Math.min(100, Math.max(5, ramUsedPct))}%`;

    const diskPct = diskTotal > 0 ? (diskUsed / diskTotal) * 100 : 0;
    const ssdVal = document.getElementById('sysSsdVal');
    if (ssdVal) ssdVal.innerHTML = `%${Math.round(diskPct)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Dolu</span>`;
    const ssdSub = document.getElementById('sysSsdSub');
    if (ssdSub) ssdSub.textContent = `${diskUsed.toFixed(0)} GB / ${diskTotal.toFixed(0)} GB`;
    const ssdBar = document.getElementById('sysSsdBar');
    if (ssdBar) {
      ssdBar.style.width = `${Math.min(100, Math.max(5, diskPct))}%`;
      applyDiskFillTone(ssdBar, diskPct);
    }
  }

  /**
   * Live Hardware Meters Polling (CPU, RAM, SSD)
   */
  function initLiveSystemMetrics() {
    async function updateMeters() {
      const metrics = await invokeTauri('get_system_metrics');
      if (metrics) {
        const ramUsed = metrics.ramUsedGb ?? metrics.ram_used_gb ?? 0;
        const ramTotal = metrics.ramTotalGb ?? metrics.ram_total_gb ?? 16;
        const cpuPercent = metrics.cpuPercent ?? metrics.cpu_percent ?? 0;
        const diskUsed = metrics.diskUsedGb ?? metrics.disk_used_gb ?? 0;
        const diskTotal = metrics.diskTotalGb ?? metrics.disk_total_gb ?? 512;

        // RAM
        const ramMeter = document.getElementById('ramMeter');
        if (ramMeter) {
          const valEl = ramMeter.querySelector('.font-body-sm.font-bold');
          if (valEl) valEl.textContent = `${ramUsed.toFixed(1)} / ${ramTotal.toFixed(0)} GB`;
          const bar = ramMeter.querySelector('.bg-secondary-fixed-dim');
          if (bar) {
            const pct = Math.min(100, Math.max(5, (ramUsed / ramTotal) * 100));
            bar.style.width = `${pct}%`;
          }
        }

        // CPU
        const cpuMeter = document.getElementById('cpuMeter');
        if (cpuMeter) {
          const valEl = cpuMeter.querySelector('.font-body-sm.font-bold');
          if (valEl) valEl.textContent = `%${Math.round(cpuPercent)} Yük`;
          const bar = cpuMeter.querySelector('.bg-tertiary-fixed');
          if (bar) {
            bar.style.width = `${Math.min(100, Math.max(5, cpuPercent))}%`;
          }
        }

        // SSD (single-fill bar in this screen)
        const ssdMeter = document.getElementById('ssdMeter');
        if (ssdMeter) {
          const valEl = ssdMeter.querySelector('.font-body-sm.font-bold');
          const pct = Math.min(100, Math.max(5, (diskUsed / diskTotal) * 100));
          if (valEl) valEl.textContent = `%${Math.round(pct)} Dolu`;
          const bar = document.getElementById('ssdBarFill') || ssdMeter.querySelector('.bg-primary-container, .bg-error');
          if (bar) {
            bar.style.width = `${pct}%`;
            applyDiskFillTone(bar, pct);
          }
          const subText = ssdMeter.querySelector('.font-label-sm.text-on-surface-variant');
          if (subText) {
            subText.innerHTML = `<span>${diskUsed.toFixed(0)} GB Kullanılan</span><span>${(diskTotal - diskUsed).toFixed(0)} GB Serbest</span>`;
          }
        }

        // Sistem İzleme ekranının metreleri aynı telemetriyle canlı kalsın
        updateSysMonitorMeters(cpuPercent, ramUsed, ramTotal, diskUsed, diskTotal);
      }
    }

    updateMeters();
    setInterval(updateMeters, 2500);
  }

  /**
   * EKRAN 1: Genel Bakış interactive controls & buttons
   */
  function initOverviewControls() {
    const quickBtn = document.getElementById('quickScanBtn');
    if (quickBtn) {
      quickBtn.addEventListener('click', async function () {
        const originalHtml = quickBtn.innerHTML;
        quickBtn.disabled = true;
        quickBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';

        const scanRes = await invokeTauriDetailed('start_quick_scan');
        quickBtn.disabled = false;
        quickBtn.innerHTML = originalHtml;

        if (!scanRes.ok) {
          showInvokeError(quickBtn, scanRes);
          return;
        }
        const scanResult = scanRes.data || {};
        {
          const totalBytes = scanResult.totalBytes ?? scanResult.total_bytes ?? 0;
          const totalItems = scanResult.totalItems ?? scanResult.total_items ?? 0;

          // Update cache row — only the "Caches" category belongs to this row
          // (Logs/Development totals are surfaced on the Hızlı Temizlik screen).
          const categories = Array.isArray(scanResult.categories) ? scanResult.categories : [];
          const cachesCat = categories.find((c) => (c.category || '') === 'Caches');
          const cacheBytes = cachesCat ? (cachesCat.totalBytes ?? cachesCat.total_bytes ?? 0) : 0;
          const cacheItems = cachesCat ? (cachesCat.itemCount ?? cachesCat.item_count ?? 0) : 0;

          const cacheSizeEl = document.getElementById('targetCacheSize');
          if (cacheSizeEl) {
            cacheSizeEl.textContent = formatBytes(cacheBytes);
          } else {
            const cacheRow = document.getElementById('targetCache');
            const sizeEl = cacheRow ? cacheRow.querySelector('.text-primary.font-bold') : null;
            if (sizeEl) sizeEl.textContent = formatBytes(cacheBytes);
          }
          const cacheCountEl = document.getElementById('targetCacheCount');
          if (cacheCountEl) {
            cacheCountEl.textContent = `${cacheItems.toLocaleString()} Öğe`;
          } else {
            const cacheRow = document.getElementById('targetCache');
            const countEl = cacheRow ? cacheRow.querySelector('.uppercase') : null;
            if (countEl) countEl.textContent = `${cacheItems.toLocaleString()} Öğe`;
          }

          // Honest footer total: what THIS screen can actually empty. The
          // Overview clean only carries the checked overview rows (Caches);
          // Logs/Development belong to the Hızlı Temizlik screen and browser
          // data to the Tarayıcı Temizliği screen, so the footer shows the
          // Caches category total — falling back to the scan total only when
          // the result has no category breakdown at all.
          const footerTotalEl = document.getElementById('overviewCleanableTotal');
          if (footerTotalEl) footerTotalEl.textContent = formatBytes(cachesCat ? cacheBytes : totalBytes);

          // Update KPI 1 — sayaç 0'dan hedefe yukarı sayar, sonra damga iner
          const kpi1 = document.getElementById('kpi1_val');
          if (kpi1) {
            MacCareMotion.animateNumberCount(kpi1, 0, totalBytes, {
              duration: 600,
              formatFn: (val) => `${(val / (1024 * 1024 * 1024)).toFixed(1)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span>`
            });
          }

          // Update Robot speech bubble
          const quoteEl = document.getElementById('robotQuote');
          if (quoteEl) {
            quoteEl.textContent = `"Tarama bitti! ${formatBytes(totalBytes)} temizlenebilir dosya hazır."`;
          }

          // Privacy KPI badge: scan finished, targets are ready to clean
          const kpi3Badge = document.getElementById('kpi3Badge');
          if (kpi3Badge) {
            kpi3Badge.textContent = 'Hazır';
          }

          // Tarama tamamlandı: kart üzerine onay damgası vur
          const heroSection = quickBtn.closest('section');
          if (heroSection) {
            MacCareMotion.applyStampEffect(heroSection.querySelector('h1') || heroSection, 'TEMİZLİĞE HAZIR');
          }
          showResultMotion(quickBtn, true, `Hızlı tarama tamamlandı: ${totalItems.toLocaleString()} öğe (${formatBytes(totalBytes)})`);
        }
      });
    }

    const selectAllBtn = document.getElementById('selectAllBtn');
    if (selectAllBtn) {
      let allChecked = true;
      selectAllBtn.addEventListener('click', function () {
        allChecked = !allChecked;
        const checkboxes = document.querySelectorAll('#view-genel-bakis input[type="checkbox"]');
        checkboxes.forEach((cb) => (cb.checked = allChecked));
        selectAllBtn.textContent = allChecked ? 'Tümünü Kaldır' : 'Tümünü Seç';
      });
    }

    const cleanBtn = document.getElementById('cleanBtn');
    if (cleanBtn) {
      cleanBtn.addEventListener('click', async function () {
        // Derive clean categories from the target checkboxes.
        // - Downloads row is disabled/"Yakında" and contributes no category.
        // - The browser row never contributes a category here: it is a
        //   redirect card to the Tarayıcı Temizliği screen (goBrowserCleanBtn)
        //   and start_quick_scan never produces browser candidates (browser
        //   data roots are Quick Clean-excluded), so no browser line is ever
        //   sent to perform_quick_clean or listed in the modal details.
        const cacheChecked = overviewTargetChecked('targetCache', 'targetCacheCheck');

        const categories = [];
        if (cacheChecked) categories.push('Caches');

        if (categories.length === 0) {
          showResultMotion(cleanBtn, false, 'Önce bir hedef seçin');
          return;
        }

        const confirmed = await showConfirmModal({
          title: 'Hızlı Temizliği Onaylayın',
          description: 'Seçili sistem önbellekleri güvenle macOS Çöp Sepeti\'ne taşınacaktır.',
          details: categories.map((c) => `Kategori: ${c}`),
          confirmText: 'Onayla ve Çöpe Taşı',
          cancelText: 'Vazgeç'
        });

        if (!confirmed) return;

        const originalHtml = cleanBtn.innerHTML;
        cleanBtn.disabled = true;
        cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[16px] animate-spin">refresh</span> Boşaltılıyor...';

        const res = await invokeTauriDetailed('perform_quick_clean', { categories });
        cleanBtn.disabled = false;
        cleanBtn.innerHTML = originalHtml;

        if (!res.ok) {
          showInvokeError(cleanBtn, res);
          return;
        }

        const report = res.data || {};
        const { moved, freed, failed, issues } = readCleanReport(report);
        const quoteEl = document.getElementById('robotQuote');
        if (quoteEl) {
          quoteEl.textContent = `"Harika! ${formatBytes(freed)} alan Çöp Sepeti'ne taşındı."`;
        }

        if (failed > 0) {
          // Kısmi başarısızlık dürüst raporlanır: uyarı bandı + sarsıntı
          showResultMotion(cleanBtn, false, `${moved} öğe taşındı, ${failed} öğe taşınamadı. İlk sorun: ${issues[0] || 'bilinmiyor'}`);
          return;
        }

        // Temizlik tamamlandı: buton "Temizlendi ✓" rozetine dönüşür + damga
        MacCareMotion.applyOperationMotion('clean', cleanBtn, { cards: [], successLabel: 'Temizlendi ✓' });
        MacCareMotion.applyStampEffect(cleanBtn.parentElement || cleanBtn, 'TEMİZLENDİ');
        showResultMotion(cleanBtn, true, `Temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
        initStatistics();
        if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
      });
    }

    // Tarayıcı satırı bir yönlendirme kartıdır: tarayıcı verisi yalnızca kendi
    // ekranında taranır/temizlenir. Buton (HTML ajanı ekliyor) panele taşır.
    const goBrowserCleanBtn = document.getElementById('goBrowserCleanBtn');
    if (goBrowserCleanBtn) {
      goBrowserCleanBtn.addEventListener('click', () => switchView('tarayici-temizligi'));
    }
  }

  /**
   * Shared clean-report reader: moved/freed/failed/issues from any
   * *CleanReportDto shape (quick, browser, duplicates, photos, apps).
   * `failed` falls back to issues.length for DTOs without failed_count.
   */
  function readCleanReport(report) {
    const moved = report.movedCount ?? report.moved_count ?? 0;
    const freed = report.freedBytes ?? report.freed_bytes ?? 0;
    const issues = Array.isArray(report.issues) ? report.issues : [];
    const failed = report.failedCount ?? report.failed_count ?? issues.length;
    return { moved, freed, failed, issues };
  }

  /**
   * Resolve a Genel Bakış target checkbox: prefers the dedicated *Check id,
   * falls back to the checkbox inside the target row for older markup.
   */
  function overviewTargetChecked(rowId, checkId) {
    const direct = document.getElementById(checkId);
    if (direct) return !!direct.checked;
    const row = document.getElementById(rowId);
    if (!row) return false;
    const cb = row.querySelector('input[type="checkbox"]');
    return cb ? !!cb.checked : false;
  }

  /**
   * EKRAN 2: Hızlı Temizlik interactive controls (view-hizli-temizlik)
   */
  function initQuickCleanControls() {
    const scanBtn = document.getElementById('qcScanBtn');
    const cleanBtn = document.getElementById('qcCleanBtn');
    const trashMeasureBtn = document.getElementById('trashMeasureBtn');
    const trashOpenBtn = document.getElementById('trashOpenBtn');
    const trashDisplay = document.getElementById('trashSizeDisplay');

    const devInfoCard = document.getElementById('qcDevInfoCard');
    const statusText = document.getElementById('qcScanStatusText');
    const currentPath = document.getElementById('qcCurrentPath');
    const progressBar = document.getElementById('qcProgressBar');
    const percentText = document.getElementById('qcPercentText');

    if (trashMeasureBtn) {
      trashMeasureBtn.addEventListener('click', async () => {
        const origHtml = trashMeasureBtn.innerHTML;
        trashMeasureBtn.disabled = true;
        trashMeasureBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Ölçülüyor...</span>';

        const res = await invokeTauriDetailed('get_trash_size');
        trashMeasureBtn.disabled = false;
        trashMeasureBtn.innerHTML = origHtml;

        if (!res.ok) {
          showInvokeError(trashMeasureBtn, res);
          return;
        }

        const bytes = res.data?.bytes ?? 0;
        if (trashDisplay) {
          trashDisplay.innerHTML = `${formatBytes(bytes)}`;
        }
        showResultMotion(trashMeasureBtn, true, `Çöp Sepeti hacmi: ${formatBytes(bytes)}`);
      });
    }

    if (trashOpenBtn) {
      trashOpenBtn.addEventListener('click', async () => {
        const origHtml = trashOpenBtn.innerHTML;
        trashOpenBtn.disabled = true;
        trashOpenBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Açılıyor...</span>';

        const res = await invokeTauriDetailed('open_in_finder', { path: '~/.Trash' });
        trashOpenBtn.disabled = false;
        trashOpenBtn.innerHTML = origHtml;

        if (res.ok && res.data?.ok) {
          // Finder'da aç: radar halka atımı + buton geri bildirimi
          MacCareMotion.applyOperationMotion('open_in_finder', trashOpenBtn);
          showResultMotion(trashOpenBtn, true, "Çöp Sepeti Finder'da açıldı ✓");
        } else if (!res.ok && res.reason === 'backend') {
          showInvokeError(trashOpenBtn, res);
        } else if (!res.ok) {
          showResultMotion(trashOpenBtn, false, 'Bağlantı yok: bu eylem uygulama penceresinde çalışır');
        } else {
          showResultMotion(trashOpenBtn, false, 'Finder açılamadı');
        }
      });
    }

    if (scanBtn) {
      scanBtn.addEventListener('click', async () => {
        const origHtml = scanBtn.innerHTML;
        scanBtn.disabled = true;
        scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';

        if (statusText) statusText.textContent = 'Taranıyor...';
        if (currentPath) currentPath.textContent = '~/Library/Caches ve Logs dizinleri inceleniyor...';
        if (progressBar) progressBar.style.width = '45%';
        if (percentText) percentText.textContent = '%45 İnceleniyor';
        // Tarama başlama: ilerleme rayı üzerinde radar lazeri süzülür
        MacCareMotion.applyOperationMotion('scan_start', scanBtn, { trackId: 'qcProgressBar' });

        const scanRes = await invokeTauriDetailed('start_quick_scan');
        scanBtn.disabled = false;
        scanBtn.innerHTML = origHtml;

        if (!scanRes.ok) {
          MacCareMotion.stopRadarBeam('qcProgressBar');
          if (statusText) statusText.textContent = 'Tarama başarısız';
          if (progressBar) progressBar.style.width = '0%';
          showInvokeError(scanBtn, scanRes);
          return;
        }
        const scanResult = scanRes.data || {};

        const totalItems = scanResult.totalItems ?? scanResult.total_items ?? 0;
        const totalBytes = scanResult.totalBytes ?? scanResult.total_bytes ?? 0;

        if (progressBar) progressBar.style.width = '100%';
        if (percentText) percentText.textContent = '%100 Tamamlandı';
        if (statusText) statusText.textContent = `${totalItems.toLocaleString()} Dosya Taranıldı`;
        if (currentPath) currentPath.textContent = 'Tarama tamamlandı - Temizliğe hazır';

        const categories = Array.isArray(scanResult.categories) ? scanResult.categories : [];
        const catMap = {};
        categories.forEach((c) => {
          catMap[c.category] = {
            count: c.itemCount ?? c.item_count ?? 0,
            bytes: c.totalBytes ?? c.total_bytes ?? 0
          };
        });

        const cacheData = catMap['Caches'] || { count: 0, bytes: 0 };
        const logsData = catMap['Logs'] || { count: 0, bytes: 0 };
        const devData = catMap['Development'] || { count: 0, bytes: 0 };

        const cacheEl = document.getElementById('qcCacheSize');
        if (cacheEl) cacheEl.textContent = formatBytes(cacheData.bytes);
        const cacheCountEl = document.getElementById('qcCacheCount');
        if (cacheCountEl) cacheCountEl.textContent = `${cacheData.count.toLocaleString()} Öğe Bulundu`;

        const logsEl = document.getElementById('qcLogsSize');
        if (logsEl) logsEl.textContent = formatBytes(logsData.bytes);
        const logsCountEl = document.getElementById('qcLogsCount');
        if (logsCountEl) logsCountEl.textContent = `${logsData.count.toLocaleString()} Öğe Bulundu`;

        const devEl = document.getElementById('qcDevSize');
        if (devEl) devEl.textContent = formatBytes(devData.bytes);
        const devCountEl = document.getElementById('qcDevCount');
        if (devCountEl) devCountEl.textContent = `${devData.count.toLocaleString()} Öğe Bulundu`;

        if (devInfoCard) {
          devInfoCard.classList.remove('hidden');
          const desc = document.getElementById('qcDevDescText');
          if (desc) {
            desc.textContent = `Geliştirme ortamında ${devData.count} öğe (${formatBytes(devData.bytes)}) tespit edildi. Xcode DerivedData, Gradle ve Cargo önbelleklerini kapsar.`;
          }
        }

        // Tarama tamamlandı: radar kalkar, kart değerleri tepme yapar, damga iner
        MacCareMotion.applyOperationMotion('scan_complete', statusText, {
          trackId: 'qcProgressBar',
          stampText: 'TARAMA TAMAM'
        });
        [cacheEl, logsEl, devEl].forEach((el) => {
          if (el && !cachedReduceMotion) {
            el.classList.add('animate-kpi-rebound');
            setTimeout(() => el.classList.remove('animate-kpi-rebound'), 380);
          }
        });
        showResultMotion(scanBtn, true, `Hızlı Tarama tamamlandı: ${totalItems.toLocaleString()} öğe (${formatBytes(totalBytes)}) hazır.`);
      });
    }

    if (cleanBtn) {
      cleanBtn.addEventListener('click', async () => {
        const selected = [];
        if (document.getElementById('qcCheckCaches')?.checked) selected.push('Caches');
        if (document.getElementById('qcCheckLogs')?.checked) selected.push('Logs');
        if (document.getElementById('qcCheckDev')?.checked) selected.push('Development');

        if (selected.length === 0) {
          showResultMotion(cleanBtn, false, 'Lütfen temizlenecek en az bir kategori seçin.');
          return;
        }

        const confirmed = await showConfirmModal({
          title: 'Hızlı Temizliği Onaylayın',
          description: 'Seçili önbellek, sistem günlükleri ve geliştirme kalıntıları Çöp Sepeti\'ne taşınacak.',
          details: selected.map((c) => `Kategori: ${c}`),
          confirmText: 'Onayla ve Çöpe Taşı',
          cancelText: 'Vazgeç'
        });

        if (!confirmed) return;

        const origHtml = cleanBtn.innerHTML;
        cleanBtn.disabled = true;
        cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Temizleniyor...</span>';

        const res = await invokeTauriDetailed('perform_quick_clean', { categories: selected });
        cleanBtn.disabled = false;
        cleanBtn.innerHTML = origHtml;

        if (!res.ok) {
          showInvokeError(cleanBtn, res);
          return;
        }

        const { moved, freed, failed, issues } = readCleanReport(res.data || {});

        if (failed > 0) {
          showResultMotion(cleanBtn, false, `${moved} öğe taşındı, ${failed} öğe taşınamadı. İlk sorun: ${issues[0] || 'bilinmiyor'}`);
        } else {
          // Temizlik: buton başarı rozetine dönüşür, çöp kartı yutma refleksi yapar
          MacCareMotion.applyOperationMotion('clean', cleanBtn, {
            cards: [],
            trashTarget: '#trashCard',
            successLabel: 'Temizlendi ✓'
          });
          showResultMotion(cleanBtn, true, `Hızlı temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) taşındı.`);
        }

        initStatistics();
        fetchStatisticsDetailed();
      });
    }
  }

  /**
   * EKRAN 3: Tarayıcı Temizliği interactive controls (view-tarayici-temizligi)
   */
  let lastScannedBrowserEntries = [];
  // Ekran-yerel görünürlük filtreleri (W2-6): tarama/temizlik sözleşmelerine dokunmaz
  let activeBrowserFilter = 'all'; // 'all' | 'Safari' | 'Chrome' | 'Firefox'
  let activeBrowserCategory = null; // null | kartlardaki data-category değerleri

  function initBrowserControls() {
    const scanBtn = document.getElementById('browserScanBtn');
    const cleanBtn = document.getElementById('browserCleanBtn');

    /**
     * Tarayıcı + kategori çiplerinin görünürlük etkisi (W2-6):
     * - Tarayıcı çipi: seçili olmayan kart soluklaşır (opacity-40), seçili
     *   kart nane (mint) ring ile vurgulanır; 'all' → hiçbir efekt yok.
     * - Kategori çipi: kartlardaki data-category etiketli satırlar (label)
     *   seçili kategori dışında gizlenir; null → tümü görünür.
     * Yalnız sınıf değişimi — scan_browser/clean_browser akışları değişmez.
     */
    function applyBrowserVisibilityFilters() {
      const browserCards = [
        { id: 'browserSafariCard', browser: 'Safari' },
        { id: 'browserChromeCard', browser: 'Chrome' },
        { id: 'browserFirefoxCard', browser: 'Firefox' }
      ];
      const hasBrowserPick = activeBrowserFilter !== 'all';
      browserCards.forEach(({ id, browser }) => {
        const card = document.getElementById(id);
        if (!card) return;
        const selected = !hasBrowserPick || activeBrowserFilter === browser;
        card.classList.toggle('opacity-40', hasBrowserPick && !selected);
        card.classList.toggle('ring-2', hasBrowserPick && selected);
        card.classList.toggle('ring-[#4ECDC4]', hasBrowserPick && selected);
      });

      document.querySelectorAll('#view-tarayici-temizligi input[data-category]').forEach((input) => {
        const row = input.closest('label');
        if (!row) return;
        const rowCategory = input.getAttribute('data-category');
        const visible = !activeBrowserCategory || rowCategory === activeBrowserCategory;
        row.classList.toggle('hidden', !visible);
      });
    }

    // Tarayıcı filtresi çipleri (A-W1 markup'ı yoksa liste boş → sessiz kapalı)
    const browserChips = Array.from(document.querySelectorAll('#browserFilterChips [data-browser]'));
    browserChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        activeBrowserFilter = chip.getAttribute('data-browser') || 'all';
        syncChipGroupActive(browserChips, (c) => (c.getAttribute('data-browser') || 'all') === activeBrowserFilter);
        applyBrowserVisibilityFilters();
      });
    });

    // Kategori filtresi çipleri: aktif kategoriye tekrar tıklamak filtreyi kaldırır
    const browserCatChips = Array.from(document.querySelectorAll('#browserCategoryFilter [data-category]'));
    browserCatChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        const value = chip.getAttribute('data-category') || '';
        activeBrowserCategory = value === 'all' ? null : (activeBrowserCategory === value ? null : value);
        syncChipGroupActive(browserCatChips, (c) => {
          const chipValue = c.getAttribute('data-category') || '';
          return chipValue === 'all' ? activeBrowserCategory === null : chipValue === activeBrowserCategory;
        });
        applyBrowserVisibilityFilters();
      });
    });

    if (scanBtn) {
      scanBtn.addEventListener('click', async () => {
        const origHtml = scanBtn.innerHTML;
        scanBtn.disabled = true;
        scanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Taranıyor...</span>';

        const res = await invokeTauriDetailed('scan_browser');
        scanBtn.disabled = false;
        scanBtn.innerHTML = origHtml;

        if (!res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }
        const result = res.data || {};

        const entries = Array.isArray(result.entries) ? result.entries : [];
        lastScannedBrowserEntries = entries;

        const totals = { Safari: { bytes: 0, count: 0 }, Chrome: { bytes: 0, count: 0 }, Firefox: { bytes: 0, count: 0 } };
        const categoryMap = {};

        entries.forEach((e) => {
          const b = e.browser;
          const c = e.category;
          const size = e.sizeBytes ?? e.size_bytes ?? 0;
          const locked = !!(e.lockedHint ?? e.locked_hint);

          if (totals[b]) {
            totals[b].bytes += size;
            totals[b].count += 1;
          }
          const key = `${b}:${c}`;
          if (!categoryMap[key]) {
            categoryMap[key] = { bytes: 0, count: 0, locked: false };
          }
          categoryMap[key].bytes += size;
          categoryMap[key].count += 1;
          if (locked) categoryMap[key].locked = true;
        });

        const safariBadge = document.getElementById('safariTotalBadge');
        if (safariBadge) safariBadge.textContent = `${formatBytes(totals.Safari.bytes)} (${totals.Safari.count} dosya)`;
        const chromeBadge = document.getElementById('chromeTotalBadge');
        if (chromeBadge) chromeBadge.textContent = `${formatBytes(totals.Chrome.bytes)} (${totals.Chrome.count} dosya)`;
        const firefoxBadge = document.getElementById('firefoxTotalBadge');
        if (firefoxBadge) firefoxBadge.textContent = `${formatBytes(totals.Firefox.bytes)} (${totals.Firefox.count} dosya)`;

        document.querySelectorAll('.browser-size-label').forEach((el) => {
          const b = el.getAttribute('data-browser');
          const c = el.getAttribute('data-category');
          const data = categoryMap[`${b}:${c}`];
          el.textContent = data ? `${formatBytes(data.bytes)} (${data.count})` : '0 B';
        });

        document.querySelectorAll('.browser-locked-badge').forEach((el) => {
          const b = el.getAttribute('data-browser');
          const c = el.getAttribute('data-category');
          const data = categoryMap[`${b}:${c}`];
          if (data && data.locked) {
            el.classList.remove('hidden');
          } else {
            el.classList.add('hidden');
          }
        });

        const totalBytes = entries.reduce((acc, e) => acc + (e.sizeBytes ?? e.size_bytes ?? 0), 0);
        // Tarama tamamlandı: hero başlığına onay damgası
        const browserHeroTitle = document.querySelector('#view-tarayici-temizligi h1');
        if (browserHeroTitle) MacCareMotion.applyStampEffect(browserHeroTitle, 'İNCELENDİ');
        showResultMotion(scanBtn, true, `${entries.length} tarayıcı dosyası (${formatBytes(totalBytes)}) incelendi.`);
      });
    }

    if (cleanBtn) {
      cleanBtn.addEventListener('click', async () => {
        const checkedBoxes = document.querySelectorAll('#view-tarayici-temizligi input[type="checkbox"]:checked');
        if (checkedBoxes.length === 0) {
          showResultMotion(cleanBtn, false, 'Lütfen temizlemek için en az bir tarayıcı kategorisi seçin.');
          return;
        }

        let cookiesSelected = false;
        const selectedFilters = [];
        checkedBoxes.forEach((cb) => {
          const b = cb.getAttribute('data-browser');
          const c = cb.getAttribute('data-category');
          if (b && c) {
            selectedFilters.push({ browser: b, category: c });
            if (c === 'Cookies') cookiesSelected = true;
          }
        });

        let warningText = null;
        if (cookiesSelected) {
          const prefsRes = await invokeTauriDetailed('get_preferences');
          if (prefsRes.ok && prefsRes.data) {
            const list = prefsRes.data.protectedCookieDomains ?? prefsRes.data.protected_cookie_domains ?? [];
            const protectedCount = Array.isArray(list) ? list.length : 0;
            warningText = `Uyarı: çerez temizliği seçilen tarayıcının TÜM çerez dosyasını kapsar; koruma listeniz ${protectedCount} etki alanı varsa bu işlemde uygulanamaz.`;
          } else {
            // Koruma listesi okunamadı (backend hatası ya da önizleme): sayı
            // uydurmak yerine kapsam uyarısı olduğu gibi verilir.
            warningText = 'Uyarı: çerez temizliği seçilen tarayıcının TÜM çerez dosyasını kapsar; koruma listesi okunamadığı için bu işlemde uygulanamaz.';
          }
        }

        const details = selectedFilters.map((f) => `${f.browser} - ${f.category}`);

        const confirmed = await showConfirmModal({
          title: 'Tarayıcı Temizliğini Onaylayın',
          description: 'Seçili tarayıcı kategorilerine ait önbellek ve çevrimdışı veriler Çöp Sepeti\'ne taşınacak.',
          warningText: warningText,
          details: details,
          confirmText: 'Onayla ve Çöpe Taşı',
          cancelText: 'Vazgeç'
        });

        if (!confirmed) return;

        if (lastScannedBrowserEntries.length === 0) {
          const scanRes = await invokeTauriDetailed('scan_browser');
          if (!scanRes.ok) {
            // Seçim listesi ancak bu taramayla kurulur; hata halinde sahte
            // "dosya bulunamadı" yerine gerçek neden gösterilir (bağlantı yok
            // mesajı yalnızca gerçek no-ipc durumunda düşer).
            showInvokeError(cleanBtn, scanRes);
            return;
          }
          if (Array.isArray(scanRes.data?.entries)) {
            lastScannedBrowserEntries = scanRes.data.entries;
          }
        }

        const selection = lastScannedBrowserEntries.filter((entry) => {
          return selectedFilters.some((f) => f.browser === entry.browser && f.category === entry.category);
        }).map((entry) => ({
          browser: entry.browser,
          profile: entry.profile,
          category: entry.category,
          path: entry.path
        }));

        if (selection.length === 0) {
          showResultMotion(cleanBtn, false, 'Seçilen kategorilerde silinecek dosya bulunamadı.');
          return;
        }

        const origHtml = cleanBtn.innerHTML;
        cleanBtn.disabled = true;
        cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Temizleniyor...</span>';

        const res = await invokeTauriDetailed('clean_browser', { selection });
        cleanBtn.disabled = false;
        cleanBtn.innerHTML = origHtml;

        if (!res.ok) {
          showInvokeError(cleanBtn, res);
          return;
        }

        // Raporun failedCount/issues alanları dürüstçe yansıtılır: kısmi
        // başarısızlık kehribar uyarı bandıyla, hiç taşınamayan tur kırmızı
        // hata bandıyla raporlanır; "0 öğe taşındı" başarı mesajı asla çıkmaz.
        const { moved, freed, failed, issues } = readCleanReport(res.data || {});
        const firstIssue = issues[0] || 'bilinmiyor';
        if (failed > 0 && moved === 0) {
          showResultMotion(cleanBtn, false, `Hiçbir öğe Çöp Sepeti'ne taşınamadı (${failed} başarısız). İlk sorun: ${firstIssue}`);
        } else if (failed > 0) {
          MacCareMotion.showInlineAlert(cleanBtn, `${moved} öğe taşındı, ${failed} öğe taşınamadı. İlk sorun: ${firstIssue}`, 'warning', 6000);
        } else if (moved === 0) {
          showResultMotion(cleanBtn, false, 'Hiçbir öğe Çöp Sepeti\'ne taşınamadı.');
        } else {
          MacCareMotion.applyOperationMotion('clean', cleanBtn, {
            cards: [],
            successLabel: 'Temizlendi ✓'
          });
          showResultMotion(cleanBtn, true, `Tarayıcı temizliği tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
        }

        // Temizlik sonrası sessiz tazeleme: başarısızlıkta eski liste kalır
        // (bir sonraki temizlik önünde yine taranır); ana sonuç yukarıda
        // raporlandı.
        const postScanRes = await invokeTauriDetailed('scan_browser');
        if (postScanRes.ok && Array.isArray(postScanRes.data?.entries)) {
          lastScannedBrowserEntries = postScanRes.data.entries;
        }
        initStatistics();
        fetchStatisticsDetailed();
      });
    }
  }

  /**
   * EKRAN 4: Çift Dosyalar interactive controls (view-cift-dosyalar)
   */
  let currentDupStateId = null;
  let currentDupGroups = [];
  let activeDupGroupIndex = 0;
  // Tür filtresi (W2-3): yalnızca sol grup listesini süzer; karşılaştırma
  // vitrini ve temizlik akışı tek grup üzerinden çalışmaya devam eder.
  let activeDupTypeFilter = 'all'; // 'all' | 'video' | 'image' | 'archive' | 'doc'

  function initDuplicateControls() {
    const selectFolderBtn = document.getElementById('dupSelectFolderBtn');
    const cleanBtn = document.getElementById('dupCleanBtn');
    // Cache the empty state before any list re-render can detach it
    const dupEmptyStateEl = document.getElementById('dupEmptyState');

    // Preset scope chips (data-folder carries the relative folder name)
    const dupPresetChips = ['dupPresetDownloads', 'dupPresetDocuments', 'dupPresetDesktop']
      .map((presetId) => document.getElementById(presetId))
      .filter(Boolean);

    // Active chip = coral fill (primary-container), mirroring the action-button style
    const DUP_CHIP_ACTIVE_BG = 'bg-primary-container';
    const DUP_CHIP_IDLE_BG = 'bg-surface-container-lowest';
    const DUP_CHIP_IDLE_HOVER = 'hover:bg-surface-container-low';

    /**
     * Toggle the scanned-scope chip state. Only one chip (or none, after a
     * Finder-picked folder) may be active; aria-pressed always tracks it.
     */
    function setDupChipActive(activeChip) {
      dupPresetChips.forEach((chip) => {
        const isActive = !!activeChip && chip === activeChip;
        chip.classList.toggle(DUP_CHIP_ACTIVE_BG, isActive);
        chip.classList.toggle(DUP_CHIP_IDLE_BG, !isActive);
        chip.classList.toggle(DUP_CHIP_IDLE_HOVER, !isActive);
        chip.setAttribute('aria-pressed', isActive ? 'true' : 'false');
      });
    }

    function dupFilesOf(group) {
      return group && Array.isArray(group.files) ? group.files : [];
    }

    function sizeBytesOf(file) {
      return file ? (file.sizeBytes ?? file.size_bytes ?? 0) : 0;
    }

    function modifiedTsOf(file) {
      return file ? (file.modifiedUnixSeconds ?? file.modified_unix_seconds ?? 0) : 0;
    }

    function dupBaseName(path) {
      return typeof path === 'string' && path ? path.split('/').pop() : '';
    }

    // Tür filtresi uzantı kümeleri (W2-3): grup, temsil dosyasının uzantısıyla eşleşir
    const DUP_TYPE_EXTENSIONS = {
      video: ['mp4', 'mov', 'avi', 'mkv', 'webm', 'm4v'],
      image: ['jpg', 'jpeg', 'png', 'gif', 'webp', 'heic', 'tiff', 'bmp', 'svg'],
      archive: ['zip', 'rar', '7z', 'tar', 'gz', 'dmg', 'pkg'],
      doc: ['pdf', 'doc', 'docx', 'txt', 'md', 'rtf', 'xls', 'xlsx', 'ppt', 'pptx', 'csv']
    };

    function dupGroupMatchesTypeFilter(group) {
      if (activeDupTypeFilter === 'all') return true;
      const exts = DUP_TYPE_EXTENSIONS[activeDupTypeFilter];
      if (!exts) return true;
      const name = dupBaseName(dupFilesOf(group)[0] && dupFilesOf(group)[0].path);
      const dot = name.lastIndexOf('.');
      if (dot < 0 || dot === name.length - 1) return false;
      return exts.includes(name.slice(dot + 1).toLowerCase());
    }

    /**
     * "14 Ocak 2024 • 11:24" from unix seconds; "—" when unknown/epoch.
     */
    function formatDupDate(ts) {
      const seconds = Number(ts);
      if (!seconds || seconds <= 0 || Number.isNaN(seconds)) return '—';
      const d = new Date(seconds * 1000);
      if (Number.isNaN(d.getTime())) return '—';
      const datePart = d.toLocaleDateString('tr-TR', { day: 'numeric', month: 'long', year: 'numeric' });
      const timePart = d.toLocaleTimeString('tr-TR', { hour: '2-digit', minute: '2-digit' });
      return `${datePart} • ${timePart}`;
    }

    // Same empty row the inline index.html helper writes; keeps both writers idempotent
    const DUP_EMPTY_COPIES_ROW = '<div class="p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-body-sm text-on-surface-variant">Henüz tarama yok</div>';

    /**
     * Render one card per removable copy (every file except the locked keep
     * original) into #dupCopiesList, with a Finder reveal button each.
     */
    function renderCopiesList(copies) {
      const copiesListEl = document.getElementById('dupCopiesList');
      if (!copiesListEl) return;
      if (!copies || copies.length === 0) {
        copiesListEl.innerHTML = DUP_EMPTY_COPIES_ROW;
        return;
      }

      copiesListEl.innerHTML = copies.map((file) => {
        const path = (file && file.path) || '';
        const name = dupBaseName(path) || 'Dosya';
        const size = formatBytes(sizeBytesOf(file));
        const date = formatDupDate(modifiedTsOf(file));
        return `
          <div class="p-3 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442]/20 flex flex-col gap-2">
            <div class="flex items-center justify-between gap-2 flex-wrap">
              <span class="inline-flex items-center gap-1 px-2.5 py-1 rounded-lg bg-tertiary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">
                <span class="material-symbols-outlined text-[14px]">delete</span>
                Gereksiz Kopya
              </span>
              <span class="font-label-sm text-label-sm text-secondary font-bold shrink-0 whitespace-nowrap">${escapeHtml(size)}</span>
            </div>
            <div class="p-2.5 rounded-lg bg-surface-container-low border border-[#2C3442]/20 flex flex-col gap-1 min-w-0">
              <span class="font-body-sm text-body-sm font-bold text-on-surface truncate" title="${escapeAttr(path)}">${escapeHtml(name)}</span>
              <span class="font-label-sm text-label-sm text-on-surface-variant font-mono truncate" title="${escapeAttr(path)}">${escapeHtml(path)}</span>
              <span class="font-body-sm text-body-sm text-on-surface-variant">Değiştirilme: <span class="font-semibold">${escapeHtml(date)}</span></span>
            </div>
            <div class="flex justify-end">
              <button type="button" class="dup-copy-finder flex items-center gap-1 font-label-sm text-label-sm text-secondary hover:underline cursor-pointer" data-path="${escapeAttr(path)}">
                Finder'da Aç <span class="material-symbols-outlined text-[14px]">open_in_new</span>
              </button>
            </div>
          </div>
        `;
      }).join('');

      copiesListEl.querySelectorAll('.dup-copy-finder').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const path = btn.getAttribute('data-path') || '';
          if (!path) return;
          const res = await invokeTauriDetailed('open_in_finder', { path });
          if (!res.ok) {
            // Önizleme (IPC yok) durumunda sessiz kal; gerçek hatayı göster
            if (res.reason === 'backend') showInvokeError(btn, res);
            return;
          }
          if (res.data && res.data.ok === false) {
            showResultMotion(btn, false, 'Dosya Finder\'da açılamadı');
          } else {
            MacCareMotion.applyOperationMotion('open_in_finder', btn);
            showResultMotion(btn, true, `Finder'da gösterildi: ${dupBaseName(path) || path}`);
          }
        });
      });
    }

    /**
     * Clean-button label carries the active group's reclaimable size.
     * Icon span is preserved (delete_sweep), matching the static markup.
     * Sticky bar özeti (dupStickySummary) ve CTA nabzı da burada senkronlanır:
     * etiket, özet ve nabız her zaman aynı aktif grup/scan durumunu anlatır.
     */
    function updateDupCleanLabel() {
      const files = dupFilesOf(currentDupGroups[activeDupGroupIndex]);
      let label = "Seçili Kopyaları Çöp Sepeti'ne Taşı";
      let wasted = 0;
      if (files.length > 1) {
        wasted = Math.max(0, files.length - 1) * sizeBytesOf(files[0]);
        label += ` (${formatBytes(wasted)})`;
      }
      if (cleanBtn) {
        cleanBtn.innerHTML = `<span class="material-symbols-outlined text-[18px]">delete_sweep</span><span>${escapeHtml(label)}</span>`;
        // CTA nabzı (W2-7): tarama varken buton davetkâr; temizlik sırasında
        // (disabled) ve tarama yokken sakin. reduceMotion CSS ile bastırılır.
        syncCtaPulse(cleanBtn, !!currentDupStateId && currentDupGroups.length > 0);
      }
      const stickySummaryEl = document.getElementById('dupStickySummary');
      if (stickySummaryEl) {
        const copyCount = Math.max(0, files.length - 1);
        stickySummaryEl.textContent = copyCount > 0
          ? `${copyCount} gereksiz kopya • ${formatBytes(wasted)} kazanç`
          : 'Taşınacak kopya yok';
      }
    }

    /**
     * Sync the comparison showcase with the active duplicate group.
     * Fully id-based: #dupCompareStatus, #dupOrigName/#dupOrigPath/#dupOrigSize/#dupOrigDate,
     * #dupCopyName/#dupCopyPath/#dupCopySize (temsilî gereksiz kopya),
     * #dupCopiesList, #dupComparePlaceholder, plus the `hidden` signal on
     * #dupCompareCard that the inline index.html helper observes to toggle
     * the orig/copy grid. The copy list render is deferred to a microtask so
     * it lands after the inline helper's observer-driven write.
     */
    function updateDupCompareCard() {
      const statusEl = document.getElementById('dupCompareStatus');
      const cardEl = document.getElementById('dupCompareCard');
      const placeholderEl = document.getElementById('dupComparePlaceholder');
      const origPathEl = document.getElementById('dupOrigPath');
      const origSizeEl = document.getElementById('dupOrigSize');
      const origDateEl = document.getElementById('dupOrigDate');
      const copyNameEl = document.getElementById('dupCopyName');
      const copyPathEl = document.getElementById('dupCopyPath');
      const copySizeEl = document.getElementById('dupCopySize');

      const files = dupFilesOf(currentDupGroups[activeDupGroupIndex]);
      const hasGroup = files.length > 0;
      const keepIdx = hasGroup && currentDupGroups[activeDupGroupIndex].keep !== null
        && currentDupGroups[activeDupGroupIndex].keep !== undefined
        ? currentDupGroups[activeDupGroupIndex].keep
        : 0;

      // Showcase signal: the inline helper watches this class flip and swaps
      // placeholder <-> orig/copy grid accordingly. Idempotent placeholder
      // double-check keeps the state consistent even without the observer.
      if (cardEl) {
        if (hasGroup) cardEl.classList.remove('hidden');
        else cardEl.classList.add('hidden');
      }
      if (placeholderEl) placeholderEl.classList.toggle('hidden', hasGroup);

      if (statusEl) {
        statusEl.textContent = hasGroup
          ? (dupBaseName(files[keepIdx] && files[keepIdx].path) || 'Dosya')
          : 'Henüz grup seçilmedi';
      }

      const origFile = hasGroup ? files[keepIdx] : null;
      // Korunan orijinalin adı (HTML ajanının eklediği #dupOrigName); yoksa —
      const origNameEl = document.getElementById('dupOrigName');
      if (origNameEl) origNameEl.textContent = origFile ? (dupBaseName(origFile.path) || '—') : '—';
      if (origPathEl) origPathEl.textContent = (origFile && origFile.path) || '—';
      if (origSizeEl) origSizeEl.textContent = origFile ? formatBytes(sizeBytesOf(origFile)) : '—';
      if (origDateEl) origDateEl.textContent = formatDupDate(modifiedTsOf(origFile));

      // Temsilî gereksiz kopya: keep dışındaki ilk dosya vitrin kartını doldurur
      const copies = hasGroup ? files.filter((_, i) => i !== keepIdx) : [];
      const copyFile = copies[0] || null;
      if (copyNameEl) copyNameEl.textContent = (copyFile && dupBaseName(copyFile.path)) || '—';
      if (copyPathEl) copyPathEl.textContent = (copyFile && copyFile.path) || '—';
      if (copySizeEl) copySizeEl.textContent = copyFile ? formatBytes(sizeBytesOf(copyFile)) : '—';

      queueMicrotask(() => renderCopiesList(copies));

      updateDupCleanLabel();
    }

    async function runDuplicateScan(folderPath = null, triggerChip = null) {
      const trigger = triggerChip || selectFolderBtn;
      let origHtml = null;
      if (trigger) {
        origHtml = trigger.innerHTML;
        trigger.disabled = true;
        trigger.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';
      }

      const res = await invokeTauriDetailed('scan_duplicates', { folder: folderPath });

      if (trigger) {
        trigger.disabled = false;
        trigger.innerHTML = origHtml;
      }

      if (!res.ok) {
        showInvokeError(trigger, res);
        return;
      }

      const data = res.data || {};
      currentDupStateId = data.stateId ?? data.state_id ?? null;
      currentDupGroups = Array.isArray(data.groups) ? data.groups : [];
      activeDupGroupIndex = 0;

      // Scan succeeded: mark the scanned scope chip (Finder picks clear all)
      setDupChipActive(triggerChip || null);

      renderDuplicateGroups();
      // Tarama tamamlandı: grup listesi kartına onay damgası
      const dupHeroTitle = document.querySelector('#view-cift-dosyalar h1');
      if (dupHeroTitle) MacCareMotion.applyStampEffect(dupHeroTitle, 'TARANDI');
      showResultMotion(trigger, true, `${currentDupGroups.length} çift dosya grubu tespit edildi.`);
    }

    function renderDuplicateGroups() {
      const listEl = document.getElementById('dupGroupsList');
      if (!listEl) return;

      // Tür filtresi uygulanmış görünür gruplar (W2-3): data-index özgün
      // currentDupGroups indeksini korur — seçim/temizlik akışı değişmez.
      const visibleGroups = currentDupGroups
        .map((g, idx) => ({ group: g, idx }))
        .filter(({ group }) => dupGroupMatchesTypeFilter(group));

      // Sticky alt eylem çubuğu (W2-2/W2-7): yalnız tarama sonucu varken görünür
      const stickyBarEl = document.getElementById('dupStickyBar');
      if (stickyBarEl) stickyBarEl.classList.toggle('hidden', currentDupGroups.length === 0);

      // Header summary: görünen grup sayısı + taşınabilir kopyaların toplamı
      // (filtreyle tutarlı özet — filtre yokken toplam setin birebir kendisi)
      const summaryEl = document.getElementById('dupSummary');
      if (summaryEl) {
        const totalWasted = visibleGroups.reduce((acc, { group: g }) => {
          const files = Array.isArray(g.files) ? g.files : [];
          const first = files[0];
          const unitSize = first ? (first.sizeBytes ?? first.size_bytes ?? 0) : 0;
          return acc + Math.max(0, files.length - 1) * unitSize;
        }, 0);
        summaryEl.textContent = `${visibleGroups.length} Grup • ${formatBytes(totalWasted)} Tasarruf`;
      }

      // Empty-state lives inside the list; clear stale group cards and
      // re-attach it when there is nothing (or nothing left) to show
      if (currentDupGroups.length === 0) {
        if (dupEmptyStateEl) {
          listEl.innerHTML = '';
          dupEmptyStateEl.classList.remove('hidden');
          if (dupEmptyStateEl.parentElement !== listEl) listEl.appendChild(dupEmptyStateEl);
        } else {
          listEl.innerHTML = '<div class="p-4 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-body-sm text-on-surface-variant">Yinelenen çift dosya bulunamadı.</div>';
        }
        updateDupCompareCard();
        return;
      }

      // Tarama var ama aktif tür filtresine uyan grup yok (W2-3 boş durumu)
      if (visibleGroups.length === 0) {
        listEl.innerHTML = '<div class="p-4 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-body-sm text-on-surface-variant">Bu türde çift grup yok.</div>';
        updateDupCompareCard();
        return;
      }

      listEl.innerHTML = visibleGroups.map(({ group: g, idx }) => {
        const file = g.files[0];
        const fileName = file ? file.path.split('/').pop() : 'Dosya';
        const wasted = (g.files.length - 1) * (file ? (file.sizeBytes ?? file.size_bytes ?? 0) : 0);
        const isActive = idx === activeDupGroupIndex;
        return `
          <div class="dup-group-item p-3 rounded-xl border-2 cursor-pointer transition-all ${isActive ? 'bg-[#FFF8EC] border-[#2C3442] shadow-[2px_2px_0px_#2C3442]' : 'bg-surface-container-lowest border-[#2C3442]/30'}" data-index="${idx}" role="button" tabindex="0"${isActive ? ' aria-current="true"' : ''}>
            <div class="flex items-center justify-between">
              <div class="min-w-0 pr-2">
                <span class="font-label-md text-label-md text-on-surface font-bold block truncate">${escapeHtml(fileName)}</span>
                <span class="font-body-sm text-body-sm text-on-surface-variant">${g.files.length} Kopya • ${formatBytes(wasted)} Tasarruf</span>
              </div>
              <span class="material-symbols-outlined text-secondary shrink-0">chevron_right</span>
            </div>
          </div>
        `;
      }).join('');

      listEl.querySelectorAll('.dup-group-item').forEach((item) => {
        item.addEventListener('click', () => {
          activeDupGroupIndex = parseInt(item.getAttribute('data-index'), 10) || 0;
          renderDuplicateGroups();
        });
        // Klavye erişimi: Enter/Space tıklama ile aynı grup seçimini yapar
        item.addEventListener('keydown', (e) => {
          if (e.key === 'Enter' || e.key === ' ' || e.key === 'Spacebar') {
            e.preventDefault();
            item.click();
          }
        });
      });

      // Sync the comparison showcase (id contract) with the active group
      updateDupCompareCard();
    }

    if (selectFolderBtn) {
      selectFolderBtn.addEventListener('click', async () => {
        const res = await invokeTauriDetailed('pick_folder');
        if (!res.ok) {
          showInvokeError(selectFolderBtn, res);
          return;
        }
        const picked = typeof res.data === 'string' ? res.data : null;
        if (!picked) {
          // User cancelled the dialog (or preview): never fall back to a default scan
          MacCareMotion.showInlineAlert(selectFolderBtn, 'Klasör seçilmedi', 'info', 2500);
          return;
        }
        // Klasör seçme: Finder butonuna yaylanma + seçim pulu
        MacCareMotion.applyOperationMotion('select_folder', selectFolderBtn, {
          label: (picked.split('/').pop() || 'SEÇİLDİ').toUpperCase()
        });
        await runDuplicateScan(picked);
      });
    }

    // Quick location presets (data-folder carries the relative folder name)
    dupPresetChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        const folder = chip.getAttribute('data-folder') || (chip.id || '').replace('dupPreset', '');
        // Klasör seçme: çip yaylanması + [SEÇİLDİ] pulu
        MacCareMotion.applyOperationMotion('select_folder', chip, { label: 'SEÇİLDİ' });
        runDuplicateScan(folder, chip);
      });
    });
    // Normalize the initial aria state of the scope chips
    setDupChipActive(null);

    // Legacy fallback for preset markup without ids
    const presetBtns = document.querySelectorAll('#view-cift-dosyalar .flex-wrap button:not([id])');
    presetBtns.forEach((btn) => {
      btn.addEventListener('click', () => {
        const txt = btn.textContent || '';
        let folder = null;
        if (txt.includes('Downloads')) folder = 'Downloads';
        else if (txt.includes('Documents')) folder = 'Documents';
        else if (txt.includes('Desktop')) folder = 'Desktop';
        if (folder) runDuplicateScan(folder, btn);
      });
    });

    // Tür filtresi çipleri (W2-3): Tümü/Video/Görsel/Arşiv/Belge.
    // Yalnız listeyi yeniden çizer — yeni tarama tetiklemez. A-W1 markup'ı
    // gecikirse seçici boş küme döner ve özellik sessiz kapalı kalır.
    const dupTypeChips = Array.from(document.querySelectorAll('#dupTypeFilterChips [data-kind]'));
    dupTypeChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        activeDupTypeFilter = chip.getAttribute('data-kind') || 'all';
        syncChipGroupActive(dupTypeChips, (c) => (c.getAttribute('data-kind') || 'all') === activeDupTypeFilter);
        renderDuplicateGroups();
      });
    });

    if (cleanBtn) {
      cleanBtn.addEventListener('click', async () => {
        if (!currentDupStateId || currentDupGroups.length === 0) {
          showResultMotion(cleanBtn, false, 'Lütfen önce çift dosya taraması yapın.');
          return;
        }

        const selections = [];
        const group = currentDupGroups[activeDupGroupIndex];
        if (group && group.files && group.files.length > 1) {
          const keepIndex = group.keep !== null && group.keep !== undefined ? group.keep : 0;
          const removeIndexes = [];
          group.files.forEach((_, i) => {
            if (i !== keepIndex) removeIndexes.push(i);
          });
          selections.push({
            groupIndex: activeDupGroupIndex,
            keepIndex: keepIndex,
            removeIndexes: removeIndexes
          });
        }

        if (selections.length === 0) {
          showResultMotion(cleanBtn, false, 'Taşınacak kopya dosya bulunamadı.');
          return;
        }

        const confirmed = await showConfirmModal({
          title: 'Çift Dosyaları Çöpe Taşı',
          description: 'Seçili gereksiz kopyalar macOS Çöp Sepeti\'ne taşınacaktır. Orijinal dosyalar kesinlikle korunur.',
          confirmText: 'Onayla ve Çöpe Taşı',
          cancelText: 'Vazgeç'
        });

        if (!confirmed) return;

        const origHtml = cleanBtn.innerHTML;
        cleanBtn.disabled = true;
        syncCtaPulse(cleanBtn, false);
        cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Taşınıyor...</span>';

        const res = await invokeTauriDetailed('clean_duplicates', {
          stateId: currentDupStateId,
          groups: selections
        });
        cleanBtn.disabled = false;
        cleanBtn.innerHTML = origHtml;

        if (!res.ok) {
          showInvokeError(cleanBtn, res);
          return;
        }

        const { moved, freed, failed, issues } = readCleanReport(res.data || {});
        if (failed > 0 || moved === 0) {
          const firstIssue = issues[0] || 'bilinmiyor';
          showResultMotion(cleanBtn, false,
            failed > 0
              ? `${moved} dosya taşındı, ${failed} dosya taşınamadı. İlk sorun: ${firstIssue}`
              : 'Hiçbir kopya Çöp Sepeti\'ne taşınamadı.');
        } else {
          // Temizlik: seçili grup kartları temizle butonuna doğru uçar,
          // buton "Temizlendi ✓" rozetine dönüşür.
          await MacCareMotion.applyOperationMotion('clean', cleanBtn, {
            cardSelector: '.dup-group-item',
            trashTarget: '#dupCleanBtn',
            successLabel: 'Temizlendi ✓'
          });
          showResultMotion(cleanBtn, true, `Çift dosyalar temizlendi: ${moved} dosya (${formatBytes(freed)}) taşındı.`);
        }

        // The backend consumed the scan state with the clean; drop the stale
        // snapshot so groups/KPIs/showcase reset to the empty state.
        currentDupStateId = null;
        currentDupGroups = [];
        activeDupGroupIndex = 0;
        setDupChipActive(null);
        renderDuplicateGroups();

        initStatistics();
        if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
      });
    }
  }

  /**
   * EKRAN 5: Fotoğraflar interactive controls (view-fotograflar)
   */
  let currentPhotoStateId = null;
  let currentPhotos = [];
  let currentPhotoSimilarGroups = [];
  let photoSelection = new Set();
  // Aktif bulgu filtresi (W2-2): 'all' | 'similar' | 'blurry' | 'dark' | 'screenshot'
  // Filtre yalnızca satır görünürlüğünü etkiler; seçim kümesi korunur.
  let photosActiveFilter = 'all';
  /**
   * Aktif fotoğraf tarama kapsamı. egui paritesiyle uyumlu birincil konum
   * ~/Pictures; önayar çipleri göreli ad, Finder seçici mutlak yol taşır.
   * Backend (folders.rs resolve_folder) boş değerde ~/Downloads'a düşer —
   * bu yüzden her tarama açık bir klasör adıyla gönderilir.
   */
  let photosScanFolder = 'Pictures';

  function initPhotosControls() {
    const scanBtn = document.getElementById('photosScanBtn');
    const cleanBtn = document.getElementById('photosCleanBtn');
    const selectFolderBtn = document.getElementById('photosSelectFolderBtn');
    if (!scanBtn) return;

    // Kapsam çipleri: tek aktif çip (ya da hiçbiri, Finder seçiminden sonra)
    const photosPresetChips = ['photosPresetPictures', 'photosPresetDownloads', 'photosPresetDocuments', 'photosPresetDesktop']
      .map((presetId) => document.getElementById(presetId))
      .filter(Boolean);
    const PHOTOS_CHIP_ACTIVE_BG = 'bg-primary-container';
    const PHOTOS_CHIP_IDLE_BG = 'bg-surface-container-lowest';
    const PHOTOS_CHIP_IDLE_HOVER = 'hover:bg-surface-container-low';

    function setPhotosChipActive(activeChip) {
      photosPresetChips.forEach((chip) => {
        const isActive = !!activeChip && chip === activeChip;
        chip.classList.toggle(PHOTOS_CHIP_ACTIVE_BG, isActive);
        chip.classList.toggle(PHOTOS_CHIP_IDLE_BG, !isActive);
        chip.classList.toggle(PHOTOS_CHIP_IDLE_HOVER, !isActive);
        chip.setAttribute('aria-pressed', isActive ? 'true' : 'false');
      });
    }

    function applyPhotosScope(folder, activeChip) {
      photosScanFolder = folder;
      setPhotosChipActive(activeChip || null);
    }

    if (selectFolderBtn) {
      selectFolderBtn.addEventListener('click', async () => {
        const res = await invokeTauriDetailed('pick_folder');
        if (!res.ok) {
          showInvokeError(selectFolderBtn, res);
          return;
        }
        const picked = typeof res.data === 'string' ? res.data : null;
        if (!picked) {
          MacCareMotion.showInlineAlert(selectFolderBtn, 'Klasör seçilmedi', 'info', 2500);
          return;
        }
        MacCareMotion.applyOperationMotion('select_folder', selectFolderBtn, {
          label: (picked.split('/').pop() || 'SEÇİLDİ').toUpperCase()
        });
        applyPhotosScope(picked, null);
        runPhotosScan();
      });
    }

    photosPresetChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        const folder = chip.getAttribute('data-folder') || 'Pictures';
        MacCareMotion.applyOperationMotion('select_folder', chip, { label: 'SEÇİLDİ' });
        applyPhotosScope(folder, chip);
        runPhotosScan();
      });
    });

    // Başlangıç durumu: Pictures birincil önayarı işaretli
    setPhotosChipActive(photosPresetChips[0] || null);

    async function runPhotosScan() {
      const origHtml = scanBtn.innerHTML;
      scanBtn.disabled = true;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';

      // Aktif kapsamı açıkça gönder: backend boş değerde ~/Downloads tarar
      const res = await invokeTauriDetailed('scan_photos', { folder: photosScanFolder });
      scanBtn.disabled = false;
      scanBtn.innerHTML = origHtml;

      if (!res.ok) {
        showInvokeError(scanBtn, res);
        return;
      }

      const data = res.data || {};
      currentPhotos = Array.isArray(data.photos) ? data.photos : [];
      currentPhotoSimilarGroups = Array.isArray(data.similarGroups) ? data.similarGroups : (data.similar_groups || []);
      currentPhotoStateId = data.stateId ?? data.state_id ?? null;
      photoSelection = new Set();

      const totalBytes = currentPhotos.reduce((acc, p) => acc + (p.sizeBytes ?? p.size_bytes ?? 0), 0);
      const similarCount = currentPhotoSimilarGroups.reduce((acc, g) => acc + (Array.isArray(g) ? g.length : 0), 0);
      const blurryCount = currentPhotos.filter((p) => p.blurry).length;
      const screenshotCount = currentPhotos.filter((p) => isScreenshotPhoto(p)).length;

      const cards = document.querySelectorAll('#view-fotograflar .grid.grid-cols-1.md\\:grid-cols-3 > div p');
      if (cards.length >= 3) {
        cards[0].textContent = `${currentPhotoSimilarGroups.length} Grup • ${similarCount} Fotoğraf`;
        cards[1].textContent = `${screenshotCount} Dosya`;
        cards[2].textContent = `${blurryCount} Fotoğraf • Bulanık`;
      }

      // Tarama gerçek sonuç döndürdüyse tarama-öncesi bilgi kartı gizlenir;
      // sonuç boşsa veya bölüm DOM'da yoksa dokunulmaz.
      const photosIdleHint = document.getElementById('photosIdleHint');
      if (photosIdleHint && currentPhotos.length > 0) {
        photosIdleHint.classList.add('hidden');
      }

      renderPhotosReviewPanel();
      // Tarama tamamlandı: hero başlığına onay damgası
      const photosHeroTitle = document.querySelector('#view-fotograflar h1');
      if (photosHeroTitle) MacCareMotion.applyStampEffect(photosHeroTitle, 'TARANDI');
      showResultMotion(scanBtn, true, `${currentPhotos.length} fotoğraf (${formatBytes(totalBytes)}) incelendi.`);
    }

    function isScreenshotPhoto(p) {
      const lower = (p.path || '').toLowerCase();
      return lower.includes('screenshot') || lower.includes('ekran');
    }

    function photoCandidateReasons(index, p, similarExtras) {
      const reasons = [];
      if (p.blurry) reasons.push('Bulanık');
      if (p.dark) reasons.push('Karanlık');
      if (isScreenshotPhoto(p)) reasons.push('Ekran Görüntüsü');
      if (similarExtras.has(index)) reasons.push('Benzer Kopya');
      return reasons;
    }

    // Bulgu filtresi → aday neden etiketi eşlemesi (W2-2): etiketler
    // photoCandidateReasons çıktılarıyla birebir eşleşir.
    const PHOTOS_FILTER_REASON = {
      similar: 'Benzer Kopya',
      blurry: 'Bulanık',
      dark: 'Karanlık',
      screenshot: 'Ekran Görüntüsü'
    };

    function photosFilterMatchesReasons(filter, reasons) {
      if (filter === 'all') return true;
      const reason = PHOTOS_FILTER_REASON[filter];
      return !!reason && reasons.includes(reason);
    }

    /**
     * Çip sayaçlarını yazar: <span data-count-for="<filter>"> sözleşmesi.
     * Span önce çipin içinde, yoksa çip grubu kapsamında aranır;
     * A-W1 markup'ı gecikirse sessizce hiçbir şey yazmaz.
     */
    function setPhotoFilterCount(filter, count) {
      const scope = document.getElementById('photosFilterChips');
      if (!scope) return;
      let span = scope.querySelector(`[data-count-for="${filter}"]`);
      if (!span) {
        const chip = scope.querySelector(`[data-filter="${filter}"]`);
        span = chip ? chip.querySelector('[data-count-for]') : null;
      }
      if (span) span.textContent = String(count);
    }

    /* ---- Lightbox (W2-1): büyük önizleme + ad + tam yol ---- */

    function ensurePhotoLightboxPlaceholder(modal) {
      let placeholder = document.getElementById('photoLightboxPlaceholder');
      if (!placeholder) {
        // Web önizlemesi (__TAURI__ yok): büyük görsel yerine placeholder renk kutusu
        placeholder = document.createElement('div');
        placeholder.id = 'photoLightboxPlaceholder';
        placeholder.className = 'hidden w-full max-w-2xl aspect-[4/3] rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] flex flex-col items-center justify-center gap-2 text-on-surface-variant';
        placeholder.innerHTML = `
          <span class="material-symbols-outlined" style="font-size:44px;">image_not_supported</span>
          <span class="font-body-sm text-body-sm">Büyük önizleme uygulama penceresinde görüntülenir</span>
        `;
        const img = document.getElementById('photoLightboxImg');
        if (img && img.parentElement) img.parentElement.insertBefore(placeholder, img.nextSibling);
        else modal.appendChild(placeholder);
      }
      return placeholder;
    }

    function openPhotoLightbox(photo) {
      const modal = document.getElementById('photoLightbox');
      if (!modal || !photo) return;
      const img = document.getElementById('photoLightboxImg');
      const nameEl = document.getElementById('photoLightboxName');
      const pathEl = document.getElementById('photoLightboxPath');

      // Asset protocol köprüsü (tauri.conf.json assetProtocol): bundle'sız
      // window.__TAURI__.core.convertFileSrc ile güvenli img.src üretilir.
      const bridge = window.__TAURI__;
      const convert = bridge && bridge.core && typeof bridge.core.convertFileSrc === 'function'
        ? bridge.core.convertFileSrc.bind(bridge.core)
        : null;

      if (nameEl) nameEl.textContent = (photo.path || '').split('/').pop() || 'Fotoğraf';
      if (pathEl) pathEl.textContent = photo.path || '';

      const placeholder = ensurePhotoLightboxPlaceholder(modal);
      if (convert) {
        if (img) {
          img.src = convert(photo.path);
          img.classList.remove('hidden');
        }
        if (placeholder) placeholder.classList.add('hidden');
      } else {
        // Bağlantı yok (web önizleme): placeholder renk kutusu + yol gösterilir
        if (img) {
          img.removeAttribute('src');
          img.classList.add('hidden');
        }
        if (placeholder) placeholder.classList.remove('hidden');
      }

      modal.classList.remove('hidden');
      modal.classList.add('flex');
    }

    function closePhotoLightbox() {
      const modal = document.getElementById('photoLightbox');
      if (!modal) return;
      modal.classList.add('hidden');
      modal.classList.remove('flex');
      const img = document.getElementById('photoLightboxImg');
      if (img) img.removeAttribute('src');
    }

    // Lightbox kapatma: buton + zemin tıklaması + tek ESC dinleyicisi
    const lightboxCloseBtn = document.getElementById('photoLightboxClose');
    if (lightboxCloseBtn) lightboxCloseBtn.addEventListener('click', closePhotoLightbox);
    const lightboxModalEl = document.getElementById('photoLightbox');
    if (lightboxModalEl) {
      lightboxModalEl.addEventListener('click', (e) => {
        if (e.target === lightboxModalEl) closePhotoLightbox();
      });
    }
    window.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape') return;
      const modal = document.getElementById('photoLightbox');
      if (modal && !modal.classList.contains('hidden')) closePhotoLightbox();
    });

    function ensurePhotosReviewPanel() {
      let panel = document.getElementById('photosReviewPanel');
      if (!panel) {
        const view = document.getElementById('view-fotograflar');
        if (!view) return null;
        panel = document.createElement('section');
        panel.id = 'photosReviewPanel';
        panel.className = 'bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col gap-4';
        view.appendChild(panel);
      }
      return panel;
    }

    function updatePhotosCleanButtonState() {
      if (cleanBtn) {
        cleanBtn.disabled = photoSelection.size === 0 || !currentPhotoStateId;
        // CTA nabzı (W2-7): tarama var + seçim yokken davetkâr nabız; seçim
        // yapılınca durur. reduceMotion CSS sözleşmesiyle bastırılır.
        syncCtaPulse(cleanBtn, !!currentPhotoStateId && photoSelection.size === 0);
      }
      // Sticky alt bar (W2-2): yalnızca geçerli tarama durumu varken görünür;
      // temizlik sonrası (state tüketildi) gizlenir. Tarama öncesi bar gizli.
      const stickyBarEl = document.getElementById('photosStickyBar');
      if (stickyBarEl) stickyBarEl.classList.toggle('hidden', !currentPhotoStateId);
    }

    function updatePhotosSelectionSummary() {
      let bytes = 0;
      photoSelection.forEach((idx) => {
        const p = currentPhotos[idx];
        if (p) bytes += p.sizeBytes ?? p.size_bytes ?? 0;
      });
      // Özet, görünürlük filtresinden bağımsız olarak SEÇİM kümesinin tamamını
      // sayar: filtre altında gizli kalan seçimler temizliğe gider ve sayaçta
      // görünür kalır (güvenli davranış — kullanıcı kayıp seçim yaşamaz).
      const summaryText = `${photoSelection.size} Fotoğraf Seçildi • ${formatBytes(bytes)}`;
      const summaryEl = document.getElementById('photosReviewSummary');
      if (summaryEl) summaryEl.textContent = summaryText;
      const stickySummaryEl = document.getElementById('photosStickySummary');
      if (stickySummaryEl) stickySummaryEl.textContent = summaryText;
    }

    function renderPhotosReviewPanel(message = null) {
      const panel = ensurePhotosReviewPanel();
      if (!panel) return;

      if (message) {
        panel.innerHTML = `<div class="p-4 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-on-surface-variant">${escapeHtml(message)}</div>`;
        return;
      }

      const similarExtras = new Set();
      currentPhotoSimilarGroups.forEach((g) => {
        if (Array.isArray(g)) {
          g.slice(1).forEach((idx) => {
            if (Number.isInteger(idx)) similarExtras.add(idx);
          });
        }
      });

      const candidates = [];
      currentPhotos.forEach((p, idx) => {
        const reasons = photoCandidateReasons(idx, p, similarExtras);
        if (reasons.length > 0) candidates.push({ index: idx, photo: p, reasons });
      });

      // Çip sayaçları (W2-2): her bulgu filtresinin aday sayısı yazılır;
      // 'all' toplam aday sayısıdır. Sonraki render'lara dek kalıcıdır.
      setPhotoFilterCount('all', candidates.length);
      Object.keys(PHOTOS_FILTER_REASON).forEach((filter) => {
        setPhotoFilterCount(filter, candidates.filter(({ reasons }) => reasons.includes(PHOTOS_FILTER_REASON[filter])).length);
      });

      const headerHtml = `
        <div class="flex items-center justify-between border-b-2 border-[#2C3442]/10 pb-3">
          <div class="flex items-center gap-2.5">
            <span class="material-symbols-outlined text-secondary text-[22px]">fact_check</span>
            <div>
              <h2 class="font-headline-sm text-headline-sm text-on-surface">İnceleme Listesi</h2>
              <p class="font-body-sm text-body-sm text-on-surface-variant">Bulanık, karanlık, ekran görüntüsü ve benzer kopya adayları</p>
            </div>
          </div>
          <span id="photosReviewSummary" class="font-label-sm text-label-sm uppercase font-bold text-secondary shrink-0">0 Fotoğraf Seçildi</span>
        </div>
      `;

      if (candidates.length === 0) {
        panel.innerHTML = `${headerHtml}<div class="p-4 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-on-surface-variant">Ayıklanacak fotoğraf bulunamadı.</div>`;
        updatePhotosSelectionSummary();
        updatePhotosCleanButtonState();
        return;
      }

      // Aktif bulgu filtresi satır görünürlüğünü belirler (W2-2); seçim kümesi
      // ve temizlik akışı filtrelenmemiş adayların tamamı üzerinden çalışır.
      const visibleCandidates = candidates.filter(({ reasons }) => photosFilterMatchesReasons(photosActiveFilter, reasons));
      if (visibleCandidates.length === 0) {
        panel.innerHTML = `${headerHtml}<div class="p-4 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-on-surface-variant">Bu bulgu türüne uyan fotoğraf yok.</div>`;
        updatePhotosSelectionSummary();
        updatePhotosCleanButtonState();
        return;
      }

      const rows = visibleCandidates.map(({ index, photo, reasons }) => {
        const fileName = (photo.path || '').split('/').pop();
        const size = formatBytes(photo.sizeBytes ?? photo.size_bytes ?? 0);
        const badges = reasons
          .map((r) => `<span class="px-1.5 py-0.5 rounded bg-surface-container-high text-on-surface text-[10px] font-bold border border-[#2C3442]/30 uppercase">${r}</span>`)
          .join('');
        return `
          <label class="flex items-center justify-between p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 cursor-pointer hover:bg-[#FFF4DC] transition-colors gap-3">
            <div class="flex items-center gap-2.5 min-w-0">
              <input type="checkbox" class="photo-select-cb w-4 h-4 accent-[#4ECDC4] border border-[#2C3442] cursor-pointer shrink-0" data-index="${index}" ${photoSelection.has(index) ? 'checked' : ''}>
              <span class="material-symbols-outlined text-[20px] text-secondary shrink-0">photo</span>
              <div class="min-w-0 cursor-pointer photo-lightbox-trigger" data-lightbox-index="${index}" title="Büyük önizleme için tıklayın">
                <span class="font-label-md text-label-md text-on-surface font-bold block truncate" title="${escapeAttr(photo.path)}">${escapeHtml(fileName)}</span>
                <span class="font-body-sm text-body-sm text-on-surface-variant">${size}</span>
              </div>
            </div>
            <div class="flex items-center gap-1.5 shrink-0">${badges}</div>
          </label>
        `;
      }).join('');

      panel.innerHTML = `${headerHtml}<div class="flex flex-col gap-2 max-h-96 overflow-y-auto">${rows}</div>`;

      panel.querySelectorAll('.photo-select-cb').forEach((cb) => {
        // Onay kutusu tıklaması lightbox tetiklemez (W2-1): yalnız seçim değiştirir
        cb.addEventListener('click', (e) => e.stopPropagation());
        cb.addEventListener('change', () => {
          const idx = parseInt(cb.getAttribute('data-index'), 10);
          if (Number.isNaN(idx)) return;
          if (cb.checked) photoSelection.add(idx);
          else photoSelection.delete(idx);
          updatePhotosSelectionSummary();
          updatePhotosCleanButtonState();
        });
      });

      // Ad/boyut alanına tıklama: büyük önizleme (lightbox) açar; preventDefault
      // label'ın onay kutusunu dolaylı değiştirmesini engeller (yalnız ad alanı).
      panel.querySelectorAll('.photo-lightbox-trigger').forEach((trigger) => {
        trigger.addEventListener('click', (e) => {
          e.preventDefault();
          e.stopPropagation();
          const idx = parseInt(trigger.getAttribute('data-lightbox-index'), 10);
          const photo = currentPhotos[idx];
          if (!photo || !photo.path) return;
          openPhotoLightbox(photo);
        });
      });

      updatePhotosSelectionSummary();
      updatePhotosCleanButtonState();
    }

    // Bulgu filtresi çipleri (W2-2): Tümü/Benzer/Bulanık/Karanlık/Ekran Görüntüsü.
    // Filtre değişimi seçimi sıfırlamaz, tarama tetiklemez; yalnız render.
    const photosFilterChipEls = Array.from(document.querySelectorAll('#photosFilterChips [data-filter]'));
    photosFilterChipEls.forEach((chip) => {
      chip.addEventListener('click', () => {
        photosActiveFilter = chip.getAttribute('data-filter') || 'all';
        syncChipGroupActive(photosFilterChipEls, (c) => (c.getAttribute('data-filter') || 'all') === photosActiveFilter);
        renderPhotosReviewPanel();
      });
    });

    scanBtn.addEventListener('click', () => runPhotosScan());

    if (cleanBtn) {
      cleanBtn.addEventListener('click', async () => {
        if (!currentPhotoStateId) {
          showResultMotion(cleanBtn, false, 'Önce fotoğraf taraması yapın.');
          return;
        }
        if (photoSelection.size === 0) {
          showResultMotion(cleanBtn, false, 'Önce taşınacak fotoğrafları seçin.');
          return;
        }

        const selectedIndexes = Array.from(photoSelection).sort((a, b) => a - b);
        const names = selectedIndexes
          .map((i) => currentPhotos[i])
          .filter(Boolean)
          .map((p) => (p.path || '').split('/').pop());
        const selectedBytes = selectedIndexes.reduce((acc, i) => {
          const p = currentPhotos[i];
          return acc + (p ? (p.sizeBytes ?? p.size_bytes ?? 0) : 0);
        }, 0);

        const details = names.slice(0, 10).concat(names.length > 10 ? [`… ve ${names.length - 10} fotoğraf daha`] : []);

        const confirmed = await showConfirmModal({
          title: 'Fotoğrafları Çöpe Taşı',
          description: `Seçili ${selectedIndexes.length} fotoğraf (${formatBytes(selectedBytes)}) macOS Çöp Sepeti'ne taşınacaktır. Bu işlem kalıcı silme yapmaz.`,
          details: details,
          confirmText: 'Onayla ve Çöpe Taşı',
          cancelText: 'Vazgeç'
        });

        if (!confirmed) return;

        const origHtml = cleanBtn.innerHTML;
        cleanBtn.disabled = true;
        syncCtaPulse(cleanBtn, false);
        cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taşınıyor...</span>';

        const res = await invokeTauriDetailed('clean_photos', {
          stateId: currentPhotoStateId,
          selection: selectedIndexes
        });
        cleanBtn.innerHTML = origHtml;

        if (!res.ok) {
          showInvokeError(cleanBtn, res);
          updatePhotosCleanButtonState();
          return;
        }

        const { moved, freed, failed, issues } = readCleanReport(res.data || {});
        const checkedRows = Array.from(document.querySelectorAll('#photosReviewPanel .photo-select-cb'))
          .filter((cb) => cb.checked)
          .map((cb) => cb.closest('label'))
          .filter(Boolean);

        if (failed > 0 || moved === 0) {
          const firstIssue = issues[0] || 'bilinmiyor';
          showResultMotion(cleanBtn, false,
            failed > 0
              ? `${moved} fotoğraf taşındı, ${failed} fotoğraf taşınamadı. İlk sorun: ${firstIssue}`
              : 'Hiçbir fotoğraf Çöp Sepeti\'ne taşınamadı.');
        } else {
          // Temizlik: seçili satırlar çöpe uçar, buton "Taşındı ✓" olur
          await MacCareMotion.applyOperationMotion('clean', cleanBtn, {
            cards: checkedRows,
            trashTarget: cleanBtn,
            successLabel: 'Taşındı ✓'
          });
          showResultMotion(cleanBtn, true, `${moved} fotoğraf (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`);
        }

        // Backend consumes the scan state on clean; a new scan is required for the next batch
        currentPhotoStateId = null;
        photoSelection = new Set();
        currentPhotos = [];
        currentPhotoSimilarGroups = [];
        renderPhotosReviewPanel('Seçili fotoğraflar Çöp Sepeti\'ne taşındı. Yeni bir seçim için kütüphaneyi yeniden tarayın.');
        updatePhotosCleanButtonState();

        initStatistics();
        if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
      });
    }
  }

  /**
   * EKRAN 6: Uygulamalar interactive controls (view-uygulamalar)
   */
  let installedApps = [];
  let activeAppsFilter = 'all'; // 'all' | 'user' | 'system'
  // İstemci tarafı sıralama (W2-4): 'size-desc' | 'name-asc' | 'name-desc'
  let activeAppsSort = 'size-desc';

  const APPS_FILTER_ACTIVE_CLASS = 'px-3 py-1.5 rounded-lg bg-primary-container font-label-sm text-label-sm uppercase font-bold border border-[#2C3442] cursor-pointer transition-all';
  const APPS_FILTER_INACTIVE_CLASS = 'px-3 py-1.5 rounded-lg bg-surface-container-lowest font-label-sm text-label-sm uppercase font-bold border border-[#2C3442]/30 hover:bg-[#FFF8EC] cursor-pointer transition-all';

  function initApplicationsControls() {
    const scanBtn = document.getElementById('appsScanBtn');
    const container = document.getElementById('appsListContainer');
    const searchInput = document.getElementById('appSearchInput');
    const filterAllBtn = document.getElementById('appsFilterAll');
    const filterUserBtn = document.getElementById('appsFilterUser');
    const filterSystemBtn = document.getElementById('appsFilterSystem');
    // Cache the empty state before any list re-render can detach it
    const appsEmptyStateEl = document.getElementById('appsEmptyState');

    /**
     * App install source: prefer the backend DTO `source` field
     * ("System" for /Applications, "User" for ~/Applications),
     * fall back to the path prefix for older payloads.
     */
    function appSource(app) {
      const s = app.source;
      if (s === 'System' || s === 'User') return s;
      const path = app.path || '';
      return path.startsWith('/Applications') || path.startsWith('/System') ? 'System' : 'User';
    }

    function setCounter(id, value) {
      const el = document.getElementById(id);
      if (el) el.textContent = String(value);
    }

    function syncAppsFilterChips() {
      if (filterAllBtn) filterAllBtn.className = activeAppsFilter === 'all' ? APPS_FILTER_ACTIVE_CLASS : APPS_FILTER_INACTIVE_CLASS;
      if (filterUserBtn) filterUserBtn.className = activeAppsFilter === 'user' ? APPS_FILTER_ACTIVE_CLASS : APPS_FILTER_INACTIVE_CLASS;
      if (filterSystemBtn) filterSystemBtn.className = activeAppsFilter === 'system' ? APPS_FILTER_ACTIVE_CLASS : APPS_FILTER_INACTIVE_CLASS;
    }

    function setAppsFilter(filter) {
      activeAppsFilter = filter;
      syncAppsFilterChips();
      renderAppsList();
    }

    if (scanBtn) {
      scanBtn.addEventListener('click', async () => {
        const origHtml = scanBtn.innerHTML;
        scanBtn.disabled = true;
        scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';

        const res = await invokeTauriDetailed('scan_apps');
        scanBtn.disabled = false;
        scanBtn.innerHTML = origHtml;

        if (!res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }

        installedApps = Array.isArray(res.data?.apps) ? res.data.apps : [];
        activeAppsFilter = 'all';
        renderAppsList();
        // Tarama tamamlandı: hero başlığına onay damgası
        const appsHeroTitle = document.querySelector('#view-uygulamalar h1');
        if (appsHeroTitle) MacCareMotion.applyStampEffect(appsHeroTitle, 'LİSTELENDİ');
        showResultMotion(scanBtn, true, `${installedApps.length} uygulama paketi listelendi.`);
      });
    }

    function renderAppsList() {
      if (!container) return;
      const query = (searchInput?.value || '').trim().toLowerCase();

      let userCount = 0;
      let systemCount = 0;
      installedApps.forEach((a) => {
        if (appSource(a) === 'System') systemCount += 1;
        else userCount += 1;
      });
      setCounter('appsCountAll', installedApps.length);
      setCounter('appsCountUser', userCount);
      setCounter('appsCountSystem', systemCount);

      // Real scan data replaces the static mock rows; the empty state only
      // stays visible when a scan finds no applications at all
      if (installedApps.length === 0) {
        container.innerHTML = '';
        if (appsEmptyStateEl) {
          appsEmptyStateEl.classList.remove('hidden');
          if (appsEmptyStateEl.parentElement !== container) container.appendChild(appsEmptyStateEl);
        } else {
          container.innerHTML = '<div class="p-6 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-on-surface-variant">Uygulama bulunamadı.</div>';
        }
        return;
      }
      if (appsEmptyStateEl) appsEmptyStateEl.classList.add('hidden');

      const filtered = installedApps.filter((a) => {
        if (activeAppsFilter === 'user' && appSource(a) !== 'User') return false;
        if (activeAppsFilter === 'system' && appSource(a) !== 'System') return false;
        return !query || (a.name || '').toLowerCase().includes(query) || (a.path || '').toLowerCase().includes(query);
      });

      // Sıralama (W2-4): arama + kaynak filtresiyle birleşir; tarama/IPC yok.
      // size-desc → sizeBytes azalan; name-asc|name-desc → Türkçe localeCompare.
      const sorted = filtered.slice().sort((a, b) => {
        if (activeAppsSort === 'name-asc' || activeAppsSort === 'name-desc') {
          const cmp = String(a.name || '').localeCompare(String(b.name || ''), 'tr');
          return activeAppsSort === 'name-asc' ? cmp : -cmp;
        }
        const aSize = a.sizeBytes ?? a.size_bytes ?? 0;
        const bSize = b.sizeBytes ?? b.size_bytes ?? 0;
        return bSize - aSize;
      });

      if (sorted.length === 0) {
        container.innerHTML = '<div class="p-6 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-on-surface-variant">Uygulama bulunamadı.</div>';
        return;
      }

      container.innerHTML = sorted.map((app) => {
        const source = appSource(app);
        const isProtectedSystem = (app.path || '').startsWith('/System');
        const size = formatBytes(app.sizeBytes ?? app.size_bytes ?? 0);
        return `
          <div class="flex items-center justify-between p-3.5 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] shadow-[1px_1px_0px_#2C3442]">
            <div class="flex items-center gap-3 min-w-0 pr-2">
              <span class="material-symbols-outlined text-secondary text-[28px] shrink-0">apps</span>
              <div class="truncate">
                <span class="font-label-lg text-label-lg text-on-surface font-bold block truncate">${escapeHtml(app.name)}</span>
                <span class="font-body-sm text-body-sm text-on-surface-variant truncate block">${escapeHtml(app.path)} • Paket: ${size}</span>
              </div>
            </div>
            <div class="flex items-center gap-2 shrink-0">
              <span class="px-2.5 py-1 rounded-lg ${source === 'System' ? 'bg-surface-container-high text-on-surface' : 'bg-secondary-fixed text-on-surface'} font-label-sm text-label-sm uppercase font-bold border border-[#2C3442]/30">${source === 'System' ? 'Sistem' : 'Kullanıcı'}</span>
              ${isProtectedSystem ? `
                <span class="px-3 py-1.5 rounded-lg bg-surface-container-high text-on-surface font-label-sm uppercase font-bold border border-[#2C3442]/30">Sistem (Korumalı)</span>
              ` : `
                <button type="button" class="app-uninstall-btn flex items-center gap-1 px-4 py-1.5 rounded-lg bg-surface-container-lowest text-primary border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-md text-label-md uppercase font-bold hover:bg-error-container cursor-pointer" data-path="${escapeAttr(app.path)}" data-name="${escapeAttr(app.name)}">
                  <span class="material-symbols-outlined text-[16px]">delete</span>
                  <span>Kaldır</span>
                </button>
              `}
            </div>
          </div>
        `;
      }).join('');

      // Bind Kaldır buttons (confirmation modal + Trash move flow)
      container.querySelectorAll('.app-uninstall-btn').forEach((btn) => {
        btn.addEventListener('click', async () => {
          const appPath = btn.getAttribute('data-path');
          const appName = btn.getAttribute('data-name');
          if (!appPath) return;

          const confirmed = await showConfirmModal({
            title: `"${appName}" Uygulamasını Kaldır`,
            description: `"${appName}" uygulama paketi (${appPath}) macOS Çöp Sepeti'ne taşınacaktır. Bu işlem kalıcı silme yapmaz.`,
            confirmText: 'Onayla ve Çöpe Taşı',
            cancelText: 'Vazgeç'
          });

          if (!confirmed) return;

          const origBtnHtml = btn.innerHTML;
          btn.disabled = true;
          btn.innerHTML = '<span class="material-symbols-outlined text-[16px] animate-spin">refresh</span><span>Kaldırılıyor...</span>';

          const res = await invokeTauriDetailed('uninstall_apps', { selection: [appPath] });
          btn.disabled = false;
          btn.innerHTML = origBtnHtml;

          if (!res.ok) {
            showInvokeError(btn, res);
            return;
          }

          const rep = res.data || {};
          const { moved, freed, failed, issues } = readCleanReport(rep);
          if (moved > 0) {
            // Kaldırma: uygulama satırı çöpe uçar, buton rozete dönüşür
            const appRow = btn.closest('.flex.items-center.justify-between');
            await MacCareMotion.applyOperationMotion('clean', btn, {
              cards: appRow ? [appRow] : [],
              trashTarget: '#appsScanBtn',
              successLabel: 'Taşındı ✓'
            });
            showResultMotion(btn, true, `"${appName}" Çöp Sepeti'ne taşındı (${formatBytes(freed)}).`);
            installedApps = installedApps.filter((a) => a.path !== appPath);
            renderAppsList();
            initStatistics();
            if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
          } else {
            const issueList = Array.isArray(issues) ? issues : [];
            showResultMotion(btn, false, (failed > 0 || issueList.length > 0)
              ? `Uygulama kaldırılamadı: ${issueList[0] || 'bilinmiyor'}`
              : 'Uygulama kaldırılamadı.');
          }
        });
      });
    }

    if (filterAllBtn) filterAllBtn.addEventListener('click', () => setAppsFilter('all'));
    if (filterUserBtn) filterUserBtn.addEventListener('click', () => setAppsFilter('user'));
    if (filterSystemBtn) filterSystemBtn.addEventListener('click', () => setAppsFilter('system'));
    syncAppsFilterChips();

    if (searchInput) {
      searchInput.addEventListener('input', renderAppsList);
    }

    // Sıralama seçicisi (W2-4): appSearchInput deseniyle null-guard'lı;
    // yalnız listeyi yeniden çizer, yeni tarama tetiklemez.
    const sortSelect = document.getElementById('appsSortSelect');
    if (sortSelect) {
      sortSelect.addEventListener('change', () => {
        activeAppsSort = sortSelect.value || 'size-desc';
        renderAppsList();
      });
    }
  }

  /**
   * EKRAN 7: Başlangıç Yöneticisi (view-baslangic) — W2-5 yeniden düzeni:
   * özet kartı + üç grup (Sistem Hizmetleri / Kullanıcı Öğeleri / Oturum
   * Öğeleri) + kaynak/durum çipleri + arama + satır başına tek satır Türkçe
   * açıklama + katlanır yol detayı. Envanter SALT-OKUNUR kalır: davranış
   * eklenmez, yalnızca scan_startup sonrası render değişir; filtreler yeni
   * tarama tetiklemez (AGENTS.md: taramayı her zaman kullanıcı başlatır).
   */
  let startupItems = [];
  let startupScanIssues = [];
  let startupScanCompleted = false;
  let startupActiveSource = 'all'; // 'all' | 'system' | 'user'
  let startupActiveState = null; // null | 'boot' | 'always'
  let startupSearchQuery = '';

  // Bilinen hizmetler için statik Türkçe açıklama sözlüğü (W2-5d): eşleşme
  // label alt kümesiyle (büyük/küçük harf duyarsız) yapılır.
  const STARTUP_KNOWN_DESCRIPTIONS = [
    { any: ['mds', 'metadata', 'spotlight'], desc: 'Spotlight arama dizinini oluşturan ve güncelleyen sistem servisi.' },
    { any: ['softwareupdate'], desc: 'macOS yazılım güncellemelerini denetleyip yükleyen sistem servisi.' },
    { any: ['locationd'], desc: 'Konum ve hareket servislerini yöneten arka plan görevi.' },
    { any: ['bluetooth'], desc: 'Bluetooth donanımını ve cihaz eşleştirmelerini yönetir.' },
    { any: ['cups', 'print'], desc: 'Yazdırma biriktiricisini (CUPS) yöneten sistem servisi.' },
    { any: ['powerd'], desc: 'Güç yönetimi ve pil politikalarını yürütür.' },
    { any: ['trustd', 'securityd', 'keychain'], desc: 'Sertifika ve güven doğrulamasını yürüten güvenlik servisi.' },
    { any: ['airportd', 'awdd'], desc: 'Kablosuz ağ tanılama bileşenlerini yönetir.' },
    { any: ['usbd'], desc: 'USB aygıt bağlantılarını izleyen sistem servisi.' },
    { any: ['screensharing'], desc: 'Uzak masaüstü ekran paylaşımını sağlar.' },
    { any: ['chronod', 'timezone'], desc: 'Sistem saatini ve saat dilimini eşitler.' },
    { any: ['usernoted'], desc: 'Kullanıcı bildirimlerini gösteren sistem görevi.' }
  ];
  const STARTUP_APPLE_GENERIC_DESCRIPTION = 'macOS bileşeni; sistem tarafından yönetilir, kaldırılması gerekmez.';
  const STARTUP_UNKNOWN_DESCRIPTION = 'Sistem başlangıç görevi; ne işe yaradığından emin değilseniz dokunmayın.';

  function startupDescription(item) {
    const label = String(item.label || '').toLowerCase();
    for (const entry of STARTUP_KNOWN_DESCRIPTIONS) {
      if (entry.any.some((needle) => label.includes(needle))) return entry.desc;
    }
    if (label.startsWith('com.apple.')) return STARTUP_APPLE_GENERIC_DESCRIPTION;
    return STARTUP_UNKNOWN_DESCRIPTION;
  }

  // Gruplama tarama verisinin kind alanından türetilir: kullanıcı LaunchAgent'ları
  // 'user'; Login/oturum kökenli öğeler 'session'; kalanlar (Sistem/macOS
  // LaunchAgents + LaunchDaemons) 'system'.
  function startupGroupOf(item) {
    const kind = String(item.kind || '').toLowerCase();
    if (kind.includes('login') || kind.includes('oturum') || kind.includes('session')) return 'session';
    if (kind.includes('kullanıcı') || kind.includes('user')) return 'user';
    return 'system';
  }

  /**
   * Durum pülü: Tauri DTO'su (src/tauri_commands/system.rs StartupItemDto)
   * yalnızca label/path/kind taşır — runAtLoad/keepAlive bayrakları yerel
   * egui görünümünde kalır. Bayrak DTO'ya eklenirse öncelik kazanır; bugün
   * durum taramanın kendi sınıflandırmasından türetilir: LaunchDaemon'lar
   * önyükleme sırasında başlar ("Açılışta Çalışır"). "Sürekli Aktif"
   * (keepAlive) doğrulanabilir veri olmadan uydurulmaz — yalnız DTO bayrağıyla.
   */
  function startupStateOf(item) {
    if (item.keepAlive ?? item.keep_alive) return 'always';
    if (item.runAtLoad ?? item.run_at_load) return 'boot';
    const kind = String(item.kind || '').toLowerCase();
    return kind.includes('daemon') ? 'boot' : null;
  }

  const STARTUP_GROUP_ORDER = ['system', 'user', 'session'];
  const STARTUP_GROUP_TITLES = {
    system: 'Sistem Hizmetleri',
    user: 'Kullanıcı Öğeleri',
    session: 'Oturum Öğeleri'
  };

  function startupIssuesHtml() {
    if (startupScanIssues.length === 0) return '';
    // Kısmi tarama uyarıları: liste eksiksiz gibi sunulmaz, satır içi bant
    // kartın içine kehribar tonlu uyarı olarak yazılır.
    return `<div role="alert" class="p-3.5 rounded-xl bg-tertiary-fixed text-on-surface border-2 border-[#2C3442] flex items-start gap-2.5">
             <span class="material-symbols-outlined text-[20px] shrink-0">warning</span>
             <div class="min-w-0">
               <span class="font-label-md text-label-md uppercase font-bold block">${startupScanIssues.length} öğe okunamadı</span>
               <p class="font-body-sm text-body-sm leading-snug mt-0.5 break-words">${escapeHtml(startupScanIssues[0])}${startupScanIssues.length > 1 ? ` …ve ${startupScanIssues.length - 1} uyarı daha` : ''}</p>
             </div>
           </div>`;
  }

  function startupRowHtml(item) {
    const state = startupStateOf(item);
    const pillHtml = state === 'always'
      ? '<span class="px-2 py-0.5 rounded-full bg-error-container text-error font-label-sm text-label-sm uppercase border border-[#2C3442]/30 shrink-0">Sürekli Aktif</span>'
      : (state === 'boot'
        ? '<span class="px-2 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442] shrink-0">Açılışta Çalışır</span>'
        : '');
    return `
      <div class="p-3.5 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] flex flex-col gap-1 shadow-[1px_1px_0px_#2C3442]">
        <div class="startup-row-head flex items-center gap-2 flex-wrap cursor-pointer min-w-0" role="button" tabindex="0" aria-expanded="false">
          <span class="material-symbols-outlined text-[18px] text-secondary shrink-0">chevron_right</span>
          <span class="font-label-md text-label-md text-on-surface font-bold truncate">${escapeHtml(item.label)}</span>
          ${pillHtml}
        </div>
        <span class="font-body-sm text-body-sm text-on-surface-variant truncate pl-7">${escapeHtml(startupDescription(item))}</span>
        <div class="startup-detail-row hidden pl-7" data-detail>
          <div class="flex flex-col sm:flex-row sm:items-center justify-between gap-2 pt-1">
            <span class="font-body-sm text-body-sm text-on-surface-variant font-mono break-all text-xs" title="${escapeAttr(item.path)}">${escapeHtml(item.kind)} • ${escapeHtml(item.path)}</span>
            <button type="button" class="startup-reveal-btn flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-surface-container-lowest border-2 border-[#2C3442] text-on-surface font-label-sm text-label-sm uppercase font-bold shadow-[2px_2px_0px_#2C3442] hover:bg-[#FFF8EC] shrink-0 cursor-pointer" data-path="${escapeAttr(item.path)}">
              <span class="material-symbols-outlined text-[16px]">folder_open</span>
              <span>Finder'da Göster</span>
            </button>
          </div>
        </div>
      </div>
    `;
  }

  function bindStartupRows(container) {
    // Katlanır yol detayı: satır başlığı tıklaması açar/kapatır (aria-expanded)
    container.querySelectorAll('.startup-row-head').forEach((head) => {
      const toggle = () => {
        const row = head.parentElement;
        const detail = row ? row.querySelector('.startup-detail-row') : null;
        if (!detail) return;
        const willExpand = detail.classList.contains('hidden');
        detail.classList.toggle('hidden', !willExpand);
        head.setAttribute('aria-expanded', willExpand ? 'true' : 'false');
      };
      head.addEventListener('click', toggle);
      head.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' || e.key === ' ' || e.key === 'Spacebar') {
          e.preventDefault();
          toggle();
        }
      });
    });

    // Finder'da Göster — salt-okunur envanterdeki tek eylem, aynen korunur
    container.querySelectorAll('.startup-reveal-btn').forEach((btn) => {
      btn.addEventListener('click', async () => {
        const path = btn.getAttribute('data-path');
        if (!path) return;
        const origText = btn.innerHTML;
        btn.innerHTML = '<span class="material-symbols-outlined text-[16px] animate-spin">refresh</span><span>Açılıyor...</span>';
        const revealRes = await invokeTauriDetailed('open_in_finder', { path });
        btn.innerHTML = origText;
        if (revealRes.ok && revealRes.data?.ok) {
          MacCareMotion.applyOperationMotion('open_in_finder', btn);
          showResultMotion(btn, true, `Finder'da gösterildi: ${path.split('/').pop()}`);
        } else if (revealRes.ok) {
          showResultMotion(btn, false, 'Dosya açılamadı');
        } else if (revealRes.reason === 'backend') {
          showInvokeError(btn, revealRes);
        } else {
          showResultMotion(btn, false, 'Bağlantı yok: bu eylem uygulama penceresinde çalışır');
        }
      });
    });
  }

  function renderStartupList() {
    const container = document.getElementById('startupListContainer');
    // İlk tarama öncesi statik yer tutucu markup'a dokunulmaz
    if (!container || !startupScanCompleted) return;

    const issuesHtml = startupIssuesHtml();

    if (startupItems.length === 0) {
      container.innerHTML = issuesHtml
        || '<div class="p-6 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-body-sm text-on-surface-variant">Kayıtlı başlangıç veya launchd öğesi bulunamadı.</div>';
      return;
    }

    const query = startupSearchQuery.trim().toLowerCase();
    const filtered = startupItems.filter((item) => {
      if (startupActiveSource !== 'all' && startupGroupOf(item) !== startupActiveSource) return false;
      if (startupActiveState && startupStateOf(item) !== startupActiveState) return false;
      if (query) {
        const hay = `${item.label || ''} ${item.path || ''} ${startupDescription(item)}`.toLowerCase();
        if (!hay.includes(query)) return false;
      }
      return true;
    });

    if (filtered.length === 0) {
      container.innerHTML = '<div class="p-6 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-body-sm text-on-surface-variant">Bu filtreyle eşleşen öğe yok.</div>' + issuesHtml;
      return;
    }

    const byGroup = { system: [], user: [], session: [] };
    filtered.forEach((item) => byGroup[startupGroupOf(item)].push(item));

    container.innerHTML = STARTUP_GROUP_ORDER
      .filter((group) => byGroup[group].length > 0)
      .map((group) => `
        <div class="startup-group-title font-label-md text-label-md uppercase font-bold text-on-surface-variant tracking-wider pt-1" data-group="${group}">
          ${STARTUP_GROUP_TITLES[group]} <span class="text-secondary">(${byGroup[group].length})</span>
        </div>
        ${byGroup[group].map((item) => startupRowHtml(item)).join('')}
      `).join('') + issuesHtml;

    bindStartupRows(container);
  }

  function initStartupControls() {
    const scanBtn = document.getElementById('startupScanBtn');
    const badge = document.getElementById('startupCountBadge');

    // Kaynak + durum çipleri ve arama (W2-5): hepsi istemci tarafı, yalnız
    // render'ı etkiler. Durum çipine tekrar tıklamak filtreyi kaldırır.
    // A-W1 markup'ı gecikirse seçiciler boş küme döner → sessiz kapalı.
    const startupSourceChips = Array.from(document.querySelectorAll('#startupFilterChips [data-source]'));
    startupSourceChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        startupActiveSource = chip.getAttribute('data-source') || 'all';
        syncChipGroupActive(startupSourceChips, (c) => (c.getAttribute('data-source') || 'all') === startupActiveSource);
        renderStartupList();
      });
    });
    const startupStateChips = Array.from(document.querySelectorAll('#startupFilterChips [data-state]'));
    startupStateChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        const value = chip.getAttribute('data-state') || '';
        startupActiveState = startupActiveState === value ? null : value;
        syncChipGroupActive(startupStateChips, (c) => startupActiveState !== null && (c.getAttribute('data-state') || '') === startupActiveState);
        renderStartupList();
      });
    });
    const searchInput = document.getElementById('startupSearchInput');
    if (searchInput) {
      searchInput.addEventListener('input', () => {
        startupSearchQuery = searchInput.value || '';
        renderStartupList();
      });
    }

    if (!scanBtn) return;

    scanBtn.addEventListener('click', async () => {
      const origHtml = scanBtn.innerHTML;
      scanBtn.disabled = true;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';

      const res = await invokeTauriDetailed('scan_startup');
      scanBtn.disabled = false;
      scanBtn.innerHTML = origHtml;

      if (!res.ok) {
        showInvokeError(scanBtn, res);
        const container = document.getElementById('startupListContainer');
        if (container) {
          container.innerHTML = '<div class="p-4 rounded-xl bg-error-container/30 border border-error text-error text-body-sm text-center">Başlangıç taraması başarısız: Tauri IPC yanıt vermedi.</div>';
        }
        return;
      }

      const result = res.data || {};
      startupItems = Array.isArray(result.items) ? result.items : [];
      // Tarama sırasında oluşan dizin/plist hataları eksiksiz sunulur (issues)
      startupScanIssues = Array.isArray(result.issues) ? result.issues : [];
      startupScanCompleted = true;

      if (badge) {
        badge.textContent = startupScanIssues.length > 0
          ? `${startupItems.length} Öğe Bulundu • ${startupScanIssues.length} Uyarı`
          : `${startupItems.length} Öğe Bulundu`;
      }

      // Özet kartı sayaçları (W2-5): toplam öğe + açılışta çalışan sayısı
      const totalEl = document.getElementById('startupSummaryTotal');
      if (totalEl) totalEl.textContent = String(startupItems.length);
      const activeEl = document.getElementById('startupSummaryActive');
      if (activeEl) {
        activeEl.textContent = String(startupItems.filter((item) => startupStateOf(item) === 'boot').length);
      }

      renderStartupList();

      // Tarama tamamlandı: hero başlığına onay damgası
      const startupHeading = document.querySelector('#view-baslangic h1');
      if (startupHeading) MacCareMotion.applyStampEffect(startupHeading, 'DENETLENDİ');
      if (startupItems.length === 0 && startupScanIssues.length > 0) {
        showResultMotion(scanBtn, false, `Başlangıç öğeleri listelenemedi: ${startupScanIssues[0]}`);
      } else if (startupItems.length === 0) {
        showResultMotion(scanBtn, true, 'Kayıtlı başlangıç öğesi bulunamadı.');
      } else {
        showResultMotion(scanBtn, true, `${startupItems.length} başlangıç ve arka plan servisi incelendi.`);
      }
    });
  }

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
      if (label) label.textContent = 'Veri Yenile ile Güncellenir';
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
      triggerBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Güncelleniyor...</span>';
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
      triggerBtn.innerHTML = '<span class="material-symbols-outlined text-[20px]">refresh</span><span>Verileri Güncelle</span>';
    }

    const anyBackendError = [metricsRes, batteryRes, sysInfoRes].some((r) => !r.ok && r.reason === 'backend');
    if (!metrics && !battery && !sysInfo) {
      if (triggerBtn) {
        if (anyBackendError) {
          const firstErr = [metricsRes, batteryRes, sysInfoRes].find((r) => !r.ok && r.reason === 'backend');
          showResultMotion(triggerBtn, false, ipcErrorMessage(firstErr.error));
        } else {
          showResultMotion(triggerBtn, false, 'Bağlantı yok: bu eylem uygulama penceresinde çalışır');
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
        metrics.diskTotalGb ?? metrics.disk_total_gb ?? 512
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

      if (batteryLevel) batteryLevel.textContent = level !== null && level !== undefined ? `%${level}` : 'Desteklenmiyor';
      if (batteryCycles) batteryCycles.textContent = cycles !== null && cycles !== undefined ? `${cycles}` : 'Desteklenmiyor';
      if (batteryHealth) batteryHealth.textContent = health !== null && health !== undefined ? `%${health}` : 'Desteklenmiyor';
      if (batteryTemp) batteryTemp.textContent = temp !== null && temp !== undefined ? `${temp.toFixed(1)}°C` : 'Desteklenmiyor';

      // Pil doluluk göstergesi: 8 nötr segment gerçek seviyeye göre dolar
      updateBatteryGauge(level);

      if (batteryBadge) {
        if (level === null && cycles === null) {
          batteryBadge.textContent = 'Desteklenmiyor';
          batteryBadge.className = 'px-2 py-0.5 rounded-full bg-surface-container-high text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]/30';
        } else {
          batteryBadge.textContent = 'Canlı';
          batteryBadge.className = 'px-2 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]';
        }
      }
    } else {
      if (batteryLevel) batteryLevel.textContent = 'Desteklenmiyor';
      if (batteryCycles) batteryCycles.textContent = 'Desteklenmiyor';
      if (batteryHealth) batteryHealth.textContent = 'Desteklenmiyor';
      if (batteryTemp) batteryTemp.textContent = 'Desteklenmiyor';
      updateBatteryGauge(null);
      if (batteryBadge) {
        batteryBadge.textContent = 'Desteklenmiyor';
        batteryBadge.className = 'px-2 py-0.5 rounded-full bg-surface-container-high text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]/30';
      }
    }

    // 2b. Thermal & Power card: real temperature from the battery sensor
    // (no separate thermal IPC exists; unsupported sensor → honest label)
    const thermalVal = document.getElementById('thermalVal');
    const thermalBar = document.getElementById('thermalBar');
    if (thermalVal) {
      const temp = battery ? (battery.temperatureC ?? battery.temperature_c) : null;
      if (temp !== null && temp !== undefined) {
        thermalVal.innerHTML = `${temp.toFixed(1)}<span class="font-headline-sm text-headline-sm text-on-surface-variant">°C</span>`;
        if (thermalBar) thermalBar.style.width = `${Math.min(100, Math.max(5, temp))}%`;
      } else {
        thermalVal.innerHTML = '<span class="font-headline-sm text-headline-sm text-on-surface-variant">Desteklenmiyor</span>';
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
      if (sysRam) sysRam.textContent = mem ? formatBytes(mem) : 'Bilinmiyor';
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
    const sysInfo = await invokeTauri('get_system_info');
    if (!sysInfo) return;

    const model = sysInfo.model || null;
    const processor = sysInfo.processor || null;
    const memBytes = sysInfo.memoryBytes ?? sysInfo.memory_bytes ?? null;

    const deviceLine = document.getElementById('sysDeviceLine');
    if (deviceLine) {
      const head = processor || model || 'Mac';
      const tail = memBytes ? `${Math.round(memBytes / (1024 ** 3))} GB Bellek` : 'Bellek Bilgisi Yok';
      deviceLine.textContent = `${head} • ${tail}`;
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
  const STATS_CATEGORY_KEYS = ['Önbellek', 'Günlük', 'Tarayıcı', 'Yinelenen', 'Fotoğraf', 'Uygulama', 'Geliştirme', 'Diğer'];
  const STATS_LEGACY_CATEGORY_KEYS = {
    'Cache': 'Önbellek',
    'Log': 'Günlük',
    'Development': 'Geliştirme',
    'Browser': 'Tarayıcı',
    'Duplicate': 'Yinelenen',
    'Photo': 'Fotoğraf',
    'Application': 'Uygulama'
  };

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

    let totalBytes = 0;
    if (statsFilterRange === 'all') {
      const gb = cachedStatsData.cleanedGigabytes ?? cachedStatsData.cleaned_gigabytes;
      if (gb !== undefined && gb > 0) {
        totalBytes = gb * 1024 * 1024 * 1024;
      } else {
        totalBytes = filtered.reduce((acc, h) => acc + (h.bytes || 0), 0);
      }
    } else {
      totalBytes = filtered.reduce((acc, h) => acc + (h.bytes || 0), 0);
    }

    const taskCount = statsFilterRange === '30' ? filtered.length : (cachedStatsData.taskCount ?? cachedStatsData.task_count ?? filtered.length);

    const cleanedEl = document.getElementById('statsCleanedDisplay');
    if (cleanedEl) {
      cleanedEl.innerHTML = `${(totalBytes / (1024 * 1024 * 1024)).toFixed(1)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span>`;
    }
    const tasksEl = document.getElementById('statsTasksDisplay');
    if (tasksEl) {
      tasksEl.innerHTML = `${taskCount} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Oturum</span>`;
    }
    const filterSummary = document.getElementById('statsFilterSummary');
    if (filterSummary) {
      filterSummary.textContent = statsFilterRange === '30' ? 'Son 30 günlük veriler filtrelendi' : 'Tüm geçmiş görüntüleniyor';
    }

    const eqEl = document.getElementById('statsEquivalence');
    if (eqEl) {
      const photoCount = Math.round(totalBytes / (3.5 * 1024 * 1024));
      const videoMinutes = Math.round(totalBytes / (100 * 1024 * 1024));
      eqEl.textContent = `≈ ${photoCount.toLocaleString('tr-TR')} fotoğraf veya ${videoMinutes.toLocaleString('tr-TR')} dk video`;
    }

    const breakdownEl = document.getElementById('statsBreakdown');
    const breakdownTotal = document.getElementById('statsBreakdownTotal');
    if (breakdownTotal) {
      breakdownTotal.textContent = formatBytes(totalBytes);
    }

    if (breakdownEl) {
      const groups = {};
      filtered.forEach((item) => {
        const cat = item.category || 'Genel';
        if (!groups[cat]) groups[cat] = { bytes: 0, count: 0 };
        groups[cat].bytes += (item.bytes || 0);
        groups[cat].count += 1;
      });

      const groupKeys = Object.keys(groups);
      if (groupKeys.length === 0) {
        breakdownEl.innerHTML = '<div class="col-span-full p-4 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-on-surface-variant">Bu dönem için kayıt bulunmuyor.</div>';
      } else {
        const categoryNames = {
          // Backend sends Turkish category titles in history entries
          'Önbellek': 'Sistem Önbellekleri',
          'Günlük': 'Sistem Günlükleri',
          'Tarayıcı': 'Tarayıcı Verileri',
          'Yinelenen': 'Çift Dosyalar',
          'Fotoğraf': 'Fotoğraflar',
          'Uygulama': 'Uygulamalar',
          'Geliştirme': 'Geliştirme Kalıntıları',
          'Diğer': 'Diğer',
          // Legacy keys from older records (kept as fallback)
          'Cache': 'Sistem Önbellekleri',
          'Log': 'Sistem Günlükleri',
          'Development': 'Geliştirme Kalıntıları',
          'Browser': 'Tarayıcı Verileri',
          'Duplicate': 'Çift Dosyalar',
          'Photo': 'Fotoğraflar',
          'Application': 'Uygulamalar'
        };
        breakdownEl.innerHTML = groupKeys.map((k) => {
          const g = groups[k];
          const title = categoryNames[k] || k;
          return `
            <div class="p-4 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] flex flex-col justify-between gap-2">
              <span class="font-label-sm text-label-sm uppercase font-bold text-on-surface-variant truncate">${escapeHtml(title)}</span>
              <div class="font-headline-sm text-headline-sm font-extrabold text-on-surface">${formatBytes(g.bytes)}</div>
              <div class="pt-1.5 border-t border-[#2C3442]/10 font-label-sm text-label-sm text-secondary font-bold uppercase">${g.count} Adet Temizlendi</div>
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
              <td class="py-3 text-on-surface-variant">${escapeHtml(item.category || 'Genel')}</td>
              <td class="py-3 text-primary font-bold">${formatBytes(item.bytes)}</td>
              <td class="py-3 text-right"><span class="px-2 py-0.5 rounded-full bg-secondary-fixed font-label-sm text-label-sm uppercase border border-[#2C3442]">Başarılı</span></td>
            </tr>
          `;
        }).join('');
      }
    }
  }

  let statsOfflineNotified = false;

  async function fetchStatisticsDetailed(triggerBtn = null) {
    const refreshBtn = triggerBtn || document.getElementById('statsRefreshBtn');
    if (refreshBtn) {
      refreshBtn.classList.add('animate-spin');
      // Yenile: ikon mekanik 360° döner (bu ekranda bar yok)
      MacCareMotion.applyOperationMotion('refresh_gauge', refreshBtn, { gauges: [] });
    }

    const res = await invokeTauriDetailed('get_statistics');
    if (refreshBtn) refreshBtn.classList.remove('animate-spin');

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
      if (!statsOfflineNotified) {
        statsOfflineNotified = true;
        showResultMotion(null, false, 'Bağlantı yok: istatistikler uygulama penceresinde görüntülenir');
      }
      return;
    }

    if (triggerBtn) {
      showResultMotion(triggerBtn, false, ipcErrorMessage(res.error));
    }
  }

  function initStatisticsView() {
    const rangeAll = document.getElementById('statsRangeAll');
    const range30 = document.getElementById('statsRange30');
    const refreshBtn = document.getElementById('statsRefreshBtn');

    if (rangeAll) {
      rangeAll.addEventListener('click', () => {
        statsFilterRange = 'all';
        rangeAll.className = 'px-4 py-2 rounded-xl bg-primary-container text-on-surface font-label-md text-label-md font-bold uppercase border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] cursor-pointer transition-all';
        if (range30) {
          range30.className = 'px-4 py-2 rounded-xl bg-[#FFF8EC] text-on-surface-variant font-label-md text-label-md font-bold uppercase border-2 border-[#2C3442]/20 hover:border-[#2C3442] cursor-pointer transition-all';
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
        range30.className = 'px-4 py-2 rounded-xl bg-primary-container text-on-surface font-label-md text-label-md font-bold uppercase border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] cursor-pointer transition-all';
        if (rangeAll) {
          rangeAll.className = 'px-4 py-2 rounded-xl bg-[#FFF8EC] text-on-surface-variant font-label-md text-label-md font-bold uppercase border-2 border-[#2C3442]/20 hover:border-[#2C3442] cursor-pointer transition-all';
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

    fetchStatisticsDetailed();
  }

  /**
   * EKRAN 10: Ayarlar (view-ayarlar)
   */
  let currentPrefs = null;

  async function initSettingsControls() {
    const saveBtn = document.getElementById('settingsSaveBtn');
    const reduceMotionCb = document.getElementById('prefReduceMotion');
    const themeLightRadio = document.getElementById('themeLight');
    const themeDarkRadio = document.getElementById('themeDark');
    const themeSystemRadio = document.getElementById('themeSystem');
    const keepStatsCb = document.getElementById('prefKeepStats');
    const ignoreHiddenCb = document.getElementById('prefIgnoreHidden');
    const quickCleanAgeInput = document.getElementById('prefQuickCleanAgeDays');
    const clutterMinimumInput = document.getElementById('prefClutterMinimumBytes');
    // Yeni eşik girdileri (HTML ajanı ekliyor): gün ve MB — null-check'li
    const clutterAgeDaysInput = document.getElementById('prefClutterAgeDays');
    const clutterMinMbInput = document.getElementById('prefClutterMinMb');

    const res = await invokeTauriDetailed('get_preferences');
    if (res.ok && res.data) {
      currentPrefs = res.data;
      setCachedReduceMotion(!!(currentPrefs.reduceMotion ?? currentPrefs.reduce_motion));
      if (reduceMotionCb) {
        reduceMotionCb.checked = cachedReduceMotion;
      }
      cachedDiskWarningPercent = currentPrefs.diskWarningPercent ?? currentPrefs.disk_warning_percent ?? DEFAULT_DISK_WARNING_PERCENT;

      // Fill the appearance radios from prefs.appearance ("Açık" | "Koyu" | "Sistem"; English accepted too)
      const appearance = currentPrefs.appearance || 'Açık';
      if (themeLightRadio) themeLightRadio.checked = appearance === 'Açık' || appearance === 'Light';
      if (themeDarkRadio) themeDarkRadio.checked = appearance === 'Koyu' || appearance === 'Dark';
      if (themeSystemRadio) themeSystemRadio.checked = appearance === 'Sistem' || appearance === 'System';
      // Radyo işaretlemenin yanında görsel tema da uygulansın
      applyAppearance(appearance);

      if (keepStatsCb) {
        keepStatsCb.checked = !!(currentPrefs.keepLocalStatistics ?? currentPrefs.keep_local_statistics);
      }
      if (ignoreHiddenCb) {
        ignoreHiddenCb.checked = !!(currentPrefs.ignoreHiddenFiles ?? currentPrefs.ignore_hidden_files);
      }
      // Temizlik eşikleri: egui paritesindeki sayısal alanların karşılığı
      if (quickCleanAgeInput) {
        quickCleanAgeInput.value = String(currentPrefs.quickCleanAgeDays ?? currentPrefs.quick_clean_age_days ?? 30);
      }
      if (clutterMinimumInput) {
        clutterMinimumInput.value = String(currentPrefs.clutterMinimumBytes ?? currentPrefs.clutter_minimum_bytes ?? 524288000);
      }
      // Yeni girdiler: tercihler bayt cinsinden tutulur; MB alanı bayt
      // değerinden, gün alanı doğrudan clutterMinimumAgeDays'ten türetilir.
      if (clutterAgeDaysInput) {
        clutterAgeDaysInput.value = String(currentPrefs.clutterMinimumAgeDays ?? currentPrefs.clutter_minimum_age_days ?? 30);
      }
      if (clutterMinMbInput) {
        const clutterBytes = currentPrefs.clutterMinimumBytes ?? currentPrefs.clutter_minimum_bytes ?? 524288000;
        clutterMinMbInput.value = String(Math.max(1, Math.round(clutterBytes / (1024 * 1024))));
      }
    } else {
      // Tercihler YÜKLENEMEDİ (backend hatası ya da önizleme): Kaydet devre
      // dışı ve başlığında uyarı bandı. Aksi halde ?? varsayılanları
      // kullanıcının kayıtlı eşiklerinin üzerine yazırdı. Tek deneme
      // boot'tadır; ekran değişince yeniden denenmez, retry butonu yok.
      if (saveBtn) {
        saveBtn.disabled = true;
        saveBtn.title = 'Ayarlar yüklenemedi; üzerine yazmayı engellemek için Kaydet kapalı';
      }
      const loadErrorMessage = res.reason === 'backend'
        ? `Ayarlar yüklenemedi: ${ipcErrorMessage(res.error)} — üzerine yazmayı engellemek için Kaydet kapalı`
        : 'Ayarlar yüklenemedi (bağlantı yok) — üzerine yazmayı engellemek için Kaydet kapalı';
      MacCareMotion.showInlineAlert(saveBtn, loadErrorMessage, 'warning', 0);

      // Web önizleme: radyoları o an uygulanan görünüme göre işaretle
      if (themeLightRadio) themeLightRadio.checked = currentAppearanceMode === 'Açık';
      if (themeDarkRadio) themeDarkRadio.checked = currentAppearanceMode === 'Koyu';
      if (themeSystemRadio) themeSystemRadio.checked = currentAppearanceMode === 'Sistem';
    }

    // Görünüm radyoları: seçim ANINDA uygulanır ve web önizlemesi için
    // localStorage'a yazılır. Kalıcı kayıt, kullanıcı Ayarlar'daki
    // "Ayarları Kaydet"e basınca mevcut akışla (appearanceFromForm) yapılır.
    [
      { radio: themeLightRadio, value: 'Açık' },
      { radio: themeDarkRadio, value: 'Koyu' },
      { radio: themeSystemRadio, value: 'Sistem' }
    ].forEach(({ radio, value }) => {
      if (!radio) return;
      radio.addEventListener('change', () => {
        if (!radio.checked) return;
        applyAppearance(value);
        try {
          localStorage.setItem(APPEARANCE_STORAGE_KEY, value);
        } catch (storageErr) {
          console.warn('[MacCare] Görünüm tercihi saklanamadı:', storageErr);
        }
      });
    });

    if (reduceMotionCb) {
      reduceMotionCb.addEventListener('change', () => {
        setCachedReduceMotion(reduceMotionCb.checked);
      });
    }

    if (saveBtn) {
      saveBtn.addEventListener('click', async () => {
        // Guard: tercihler hiç yüklenemediyse Kaydet asla yazmaz — aksi halde
        // form varsayılanları kayıtlı eşiklerin üzerine yazırdı.
        if (!currentPrefs) {
          saveBtn.disabled = true;
          MacCareMotion.showInlineAlert(saveBtn, 'Ayarlar yüklenemedi; üzerine yazmayı engellemek için Kaydet kapalı', 'warning', 4500);
          return;
        }

        const origHtml = saveBtn.innerHTML;
        saveBtn.disabled = true;
        saveBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Kaydediliyor...</span>';

        // Read the full DTO from the form; carry the remaining fields over from the prefs cache
        const appearanceFromForm = themeDarkRadio?.checked
          ? 'Koyu'
          : (themeSystemRadio?.checked ? 'Sistem' : 'Açık');

        // Formdaki sayısal eşikler önceliklidir; geçersiz girişte prefs
        // önbelleği, o da yoksa bilinen sabit varsayılanlar kullanılır.
        const quickCleanAgeDays = parseBoundedInt(quickCleanAgeInput?.value, 1, 3650,
          currentPrefs.quickCleanAgeDays ?? currentPrefs.quick_clean_age_days ?? 30);
        // clutterMinimumBytes: yeni MB girdisi (prefClutterMinMb) önceliklidir
        // (MB * 1024 * 1024); o DOM'da yoksa eski bayt girdisine düşülür.
        const clutterBytesFallback = currentPrefs.clutterMinimumBytes ?? currentPrefs.clutter_minimum_bytes ?? 524288000;
        const clutterMinimumBytes = clutterMinMbInput
          ? parseBoundedInt(clutterMinMbInput.value, 1, 10240,
              Math.max(1, Math.round(clutterBytesFallback / (1024 * 1024)))) * 1024 * 1024
          : parseBoundedInt(clutterMinimumInput?.value, 1, 10 * 1024 * 1024 * 1024, clutterBytesFallback);
        // clutterMinimumAgeDays: yeni gün girdisi (prefClutterAgeDays)
        const clutterMinimumAgeDays = parseBoundedInt(clutterAgeDaysInput?.value, 1, 3650,
          currentPrefs.clutterMinimumAgeDays ?? currentPrefs.clutter_minimum_age_days ?? 30);

        const updatedPrefs = {
          ...(currentPrefs || {}),
          appearance: appearanceFromForm,
          reduceMotion: reduceMotionCb ? reduceMotionCb.checked : cachedReduceMotion,
          keepLocalStatistics: keepStatsCb
            ? keepStatsCb.checked
            : (currentPrefs?.keepLocalStatistics ?? currentPrefs?.keep_local_statistics ?? true),
          ignoreHiddenFiles: ignoreHiddenCb
            ? ignoreHiddenCb.checked
            : (currentPrefs?.ignoreHiddenFiles ?? currentPrefs?.ignore_hidden_files ?? true),
          quickCleanAgeDays,
          clutterMinimumBytes,
          clutterMinimumAgeDays,
          duplicateMinimumBytes: currentPrefs?.duplicateMinimumBytes ?? currentPrefs?.duplicate_minimum_bytes ?? 1048576,
          largeAppBytes: currentPrefs?.largeAppBytes ?? currentPrefs?.large_app_bytes ?? 104857600,
          diskWarningPercent: currentPrefs?.diskWarningPercent ?? currentPrefs?.disk_warning_percent ?? 85,
          protectedCookieDomains: currentPrefs?.protectedCookieDomains ?? currentPrefs?.protected_cookie_domains ?? []
        };

        const saveRes = await invokeTauriDetailed('save_preferences', { preferences: updatedPrefs });
        saveBtn.disabled = false;
        saveBtn.innerHTML = origHtml;

        if (saveRes.ok && saveRes.data?.ok) {
          currentPrefs = updatedPrefs;
          setCachedReduceMotion(updatedPrefs.reduceMotion);
          cachedDiskWarningPercent = updatedPrefs.diskWarningPercent ?? cachedDiskWarningPercent;
          showResultMotion(saveBtn, true, 'Ayarlar başarıyla kaydedildi.');
        } else if (saveRes.ok) {
          showResultMotion(saveBtn, false, 'Ayarlar kaydedilemedi.');
        } else {
          showInvokeError(saveBtn, saveRes);
        }
      });
    }
  }

  /**
   * Sayısal eşik girişini güvenle oku: aralık dışı/geçersiz değerde
   * fallback değerine düşer (prefs.rs validate'in reddedeceği payload üretmez).
   */
  function parseBoundedInt(raw, min, max, fallback) {
    const parsed = Number.parseInt(String(raw ?? '').trim(), 10);
    if (Number.isNaN(parsed)) return fallback;
    return Math.min(max, Math.max(min, parsed));
  }

  // Global API for external or test callers
  window.MacCare = {
    switchView,
    invokeTauri,
    showResultMotion,
    showToast,
    applyAppearance,
    MacCareMotion
  };
})();
