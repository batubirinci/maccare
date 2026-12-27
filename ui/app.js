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
    'border-[#2C3442]'
  ];

  const INACTIVE_NAV_CLASSES = [
    'text-on-surface-variant',
    'hover:bg-surface-container-high',
    'hover:text-on-surface',
    'border-transparent'
  ];
  // Her nav öğesi işaretlemede `border-2` taşır (etkin ve pasif aynı yükseklik: ekran değişince menü kaymaz).

  /**
   * Kayıtlı uygulama tercihi "hareketi azalt" (Ayarlar onay kutusu ve kaydetme yolu bunu okur;
   * tercih yüklenene dek başlangıç değeri işletim sistemi sorgusudur).
   * ETKİN bayrak değildir: JS ile sürülen animasyonlar `MacCareMotion.isReduceMotionActive()` okur
   * (uygulama tercihi YA DA işletim sistemi tercihi).
   */
  let cachedReduceMotion = typeof window !== 'undefined' && window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  /**
   * Cached disk warning threshold (percent) from preferences — used to decide
   * whether the SSD fill bars stay in their normal tone or switch to the
   * existing warning tone. Defaults to 85 until preferences arrive.
   */
  const DEFAULT_DISK_WARNING_PERCENT = 85;
  let cachedDiskWarningPercent = DEFAULT_DISK_WARNING_PERCENT;
  const LARGE_APP_DEFAULT_BYTES = 1_000_000_000; // backend varsayılanı (1 GB)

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
  function applyAppearance(value, { immediate = false } = {}) {
    const mode = String(value || 'Açık').trim();
    const isDark = mode === 'Koyu' || mode === 'Dark' || mode === 'dark';
    const isSystem = mode === 'Sistem' || mode === 'System' || mode === 'system';
    currentAppearanceMode = isDark ? 'Koyu' : (isSystem ? 'Sistem' : 'Açık');

    const prefersDark = !!(window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches);
    const enableDark = isDark || (isSystem && prefersDark);
    // Tema değişimi: yumuşak morfolojik geçiş (reduceMotion'da anında). Açılışta geçiş yok:
    // sayfa zaten `theme-boot.js` ile doğru temada açılır, ikinci bir geçiş yanıp sönme olurdu.
    const setDark = () => document.documentElement.classList.toggle('dark', enableDark);
    if (immediate) setDark();
    else MacCareMotion.motionThemeChange(document.documentElement, setDark);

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
    rescueFocus(triggerButton);
    // Kullanıcı taramayı iptal ettiyse bu hata değil, bilgidir.
    if (isCancelledResult(detailed)) {
      MacCareMotion.showInlineAlert(triggerButton, 'Tarama iptal edildi', 'info', 2500);
    } else if (detailed && (detailed.reason === 'backend' || detailed.reason === 'busy')) {
      showResultMotion(triggerButton, false, ipcErrorMessage(detailed.error));
    } else {
      showResultMotion(triggerButton, false, 'Bu eylem yalnız MacCare penceresinde çalışır');
    }
  }

  /* ==========================================================================
   * ORTAK TARAMA AKIŞI: data-scan-idle → data-scan-progress → data-scan-results
   * Tarama yalnız kullanıcı tıklamasıyla başlar; bu yardımcılar yalnız görünürlüğü yönetir.
   * ======================================================================== */
  const { progressText, busyMessage, isCancelledResult, createScanSlot } = window.MacCareScanLogic;
  const { splitByDisposal, disposalLabel, freesSpace, trashedNoteText, countOperations, statsFilterSummaryText } = window.MacCareStatsLogic;
  const { changedFields, unsavedNote, validateForm } = window.MacCareSettingsLogic;
  const { formatBytes, formatMemoryBytes, formatDecimal, formatPercent, splitBytes, megabytesToBytes, gigabytesToBytes, bytesToMegabytes, bytesToGigabytes } = window.MacCareFormat;
  // Tek seferde tek tarama: yuvayı alan ekran bitene kadar başka ekranın taraması reddedilir.
  const scanSlot = createScanSlot();
  const SCAN_TICK_MS = 500;
  const waitMs = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

  function scanParts(paneId) {
    const pane = document.getElementById(paneId);
    return {
      idle: pane?.querySelector('[data-scan-idle]'),
      progress: pane?.querySelector('[data-scan-progress]'),
      results: pane?.querySelector('[data-scan-results]'),
      detail: pane?.querySelector('[data-scan-progress] [data-scan-detail]'),
      cancel: pane?.querySelector('[data-scan-progress] [data-scan-cancel]'),
    };
  }

  /**
   * Odak devre dışı kalan ya da gizlenen bir öğede (ya da gövdede) kaldıysa etkin ekranın
   * başlığına, mümkünse `preferred` öğeye taşır; klavye ve ekran okuyucu kullanıcısı kaybolmaz.
   * Gecikme: çağıranların `finally` blokları düğmeleri yeniden etkinleştirdikten sonra çalışır.
   */
  function rescueFocus(preferred = null) {
    setTimeout(() => {
      const active = document.activeElement;
      const lost = !active || active === document.body || active.disabled || active.getClientRects().length === 0;
      if (!lost) return;
      // `preferred` bir işlev olabilir: gecikmeden sonra, düğmeler yeniden etkinleşince çözülür.
      const target = typeof preferred === 'function' ? preferred() : preferred;
      if (target && !target.disabled && target.getClientRects().length > 0) {
        target.focus();
        return;
      }
      const heading = document.querySelector('.view-pane:not(.hidden) h1');
      if (!heading) return;
      if (!heading.hasAttribute('tabindex')) heading.setAttribute('tabindex', '-1');
      heading.focus({ preventScroll: true });
    }, 80);
  }

  /**
   * Idle → progress → results. `scanFn` returns an `invokeTauriDetailed` result
   * ({ ok, reason, error, data }); the results region is revealed only when it
   * resolves with ok !== false. On failure the idle region comes back and the
   * caller shows the error (e.g. via showInvokeError).
   * İlerleme uydurulmaz: panel geçen süreyi yazar; iptal edilebilen taramalarda arka ucun
   * `scan_progress` sayacı (incelenen öğe) eklenir ve İptal düğmesi `cancel_scan` çağırır.
   * Sonuç hemen gösterilir (yapay alt süre yok); başarısız tarama da gecikmeden döner.
   */
  async function runScanFlow(paneId, scanFn) {
    const slot = scanSlot.tryStart(paneId);
    if (!slot.ok) return { ok: false, reason: 'busy', error: busyMessage(slot.active) };
    const parts = scanParts(paneId);
    const reduce = document.body.classList.contains('reduce-motion');
    parts.idle?.setAttribute('hidden', '');
    parts.results?.setAttribute('hidden', '');
    parts.progress?.removeAttribute('hidden');
    if (parts.progress) {
      // Tarama düğmesi devre dışı, boşta bölge gizli: odak ilerleme bölgesine geçer (okunur, kaybolmaz).
      if (!parts.progress.hasAttribute('tabindex')) parts.progress.setAttribute('tabindex', '-1');
      parts.progress.focus({ preventScroll: true });
    }
    const startedAt = Date.now();
    let inspected = 0;
    let polling = false;
    const paint = () => {
      if (parts.detail) parts.detail.textContent = progressText({ elapsedMs: Date.now() - startedAt, inspected });
    };
    const resetCancel = () => {
      if (!parts.cancel) return;
      parts.cancel.disabled = false;
      parts.cancel.textContent = 'İptal';
    };
    const onCancel = () => {
      parts.cancel.disabled = true;
      parts.cancel.textContent = 'İptal ediliyor…';
      invokeTauriDetailed('cancel_scan');
    };
    resetCancel();
    parts.cancel?.addEventListener('click', onCancel);
    paint();
    const timer = setInterval(async () => {
      // Sayaç yalnız iptal edilebilen (tek yuvalı) taramalarda vardır; yoklama üst üste binmez.
      if (parts.cancel && !polling) {
        polling = true;
        const progress = await invokeTauriDetailed('scan_progress');
        polling = false;
        if (progress.ok && progress.data && progress.data.active) inspected = progress.data.inspected || 0;
      }
      paint();
    }, SCAN_TICK_MS);
    let revealed = false;
    try {
      const result = await scanFn();
      if (!result || result.ok === false) return result;
      revealScanResults(parts, reduce);
      revealed = true;
      return result;
    } finally {
      clearInterval(timer);
      parts.cancel?.removeEventListener('click', onCancel);
      resetCancel();
      scanSlot.finish(paneId);
      parts.progress?.setAttribute('hidden', '');
      if (!revealed) parts.idle?.removeAttribute('hidden');
      // Başarısız taramada odak boşta bölgenin ilk etkin düğmesine (tarama düğmesine) döner.
      rescueFocus(revealed ? null : () => parts.idle?.querySelector('button:not([disabled])'));
    }
  }

  function revealScanResults(parts, reduce) {
    if (!parts.results) return;
    parts.results.removeAttribute('hidden');
    // Odak: sonuç bölgesinin ilk başlığı (tabindex="-1"); reduce-motion'dan bağımsız.
    parts.results.querySelector('[tabindex="-1"]')?.focus();
    if (reduce) return;
    [...parts.results.children].forEach((child, i) => {
      child.classList.remove('animate-reveal');
      void child.offsetWidth;
      child.style.animationDelay = `${i * 70}ms`;
      child.classList.add('animate-reveal');
    });
  }

  /** Back to idle (after a clean, or "Yeniden tara"). */
  function resetScanFlow(paneId) {
    const parts = scanParts(paneId);
    parts.results?.setAttribute('hidden', '');
    parts.progress?.setAttribute('hidden', '');
    parts.idle?.removeAttribute('hidden');
    parts.idle?.querySelector('button:not([disabled])')?.focus();
  }

  /** Göstergedeki büyük sayı + küçük birim: boyuta göre MB/GB seçilir ("0,0 GB" olmaz). */
  function bytesKpiHtml(bytes) {
    const { value, unit } = splitBytes(bytes);
    return `${value} <span class="font-headline-sm text-headline-sm text-on-surface-variant">${unit}</span>`;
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
      chip.classList.toggle('border-[#2C3442]', isActive);
      chip.classList.toggle('border-[#2C3442]/30', !isActive);
      chip.classList.toggle('hover:bg-[#FFF8EC]', !isActive);
      chip.classList.toggle('hover:bg-surface-container-low', false);
      chip.setAttribute('aria-pressed', isActive ? 'true' : 'false');
    });
  }

  /* ==========================================================================
   * MACCARE WARM RETRO-TECH MOTION & INLINE FEEDBACK ENGINE
   * (notes/motion/motion-system.md — Sıfır Toast, 10 İşlem Animasyonu)
   * Tüm bildirimler eylemin bağlamına kenetlenir: satır içi uyarı bandı,
   * buton durum dönüşümü, damga efekti, kart uçuşu. Toast ÜRETİMEZ.
   * ======================================================================== */
  // showResultMotion yolunun (düğme + bant) süreleri yalnız bu dört sabitten gelir (spec Faz 3); doğrudan
  // showInlineAlert çağıran bildirimler, kart uçuşu ve damga gibi animasyonlar kendi sürelerini taşır.
  const RESULT_HOLD_MS = 2400; // başarı sonrası düğmenin eski hâline dönme süresi
  const BAND_SUCCESS_MS = 8000; // başarı bandının kendiliğinden kapanması (fare/odak üzerindeyken durur)
  const BAND_ERROR_MS = 0; // hata bandı kullanıcı kapatana dek kalır (WCAG 2.2.1: okuma süresi ayarlanabilir)
  const COUNT_UP_MS = 520; // düğme etiketindeki sayaç animasyonu

  const MacCareMotion = (function () {
    // Etkin bayrak: uygulama tercihi YA DA işletim sistemi tercihi. JS ile sürülen animasyonlar CSS
    // @media'ya bakmaz; kayıtlı uygulama tercihi işletim sistemi ayarını ezmemeli.
    function osReducesMotion() {
      return typeof window !== 'undefined'
        && !!window.matchMedia
        && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    }

    let _cachedReduceMotion = osReducesMotion();

    function setReduceMotion(enabled) {
      _cachedReduceMotion = !!enabled || osReducesMotion();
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
          const displayed = isFloating ? formatDecimal(end) : String(Math.round(end));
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
          const displayed = isFloating ? formatDecimal(current) : String(Math.round(current));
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
      stamp.innerHTML = `<span class="material-symbols-outlined" style="font-size:14px;" aria-hidden="true">verified</span> ${escapeHtml(stampText)}`;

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
            const onEnd = (event) => {
              // Kartın İÇİNDEKİ öğelerin animasyonları (ör. başarı gösteren düğme) kabarıp uçuşu kesmesin
              if (event.target !== card) return;
              card.removeEventListener('animationend', onEnd);
              card.remove();
              pending -= 1;
              if (pending <= 0) resolve();
            };
            card.addEventListener('animationend', onEnd);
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

      // Buton Başarıya Dönüşür ("Temizlendi ✓"): tek durum makinesi (buttonResult)
      if (cleanButton) buttonResult(cleanButton, true, { label: options.successLabel || 'Temizlendi ✓' });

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

    // (6b) EKRAN ÇIKIŞI: eski pane hızla solar (WAAPI). Promise HER durumda çözülür
    // (animasyon olayı gelmezse yedek zamanlayıcı, animate() fırlatırsa catch): gezinme asla kilitlenmez.
    const PANE_EXIT_MS = 50;
    function paneExit(pane) {
      return new Promise((resolve) => {
        if (!pane || _cachedReduceMotion || typeof pane.animate !== 'function') {
          resolve();
          return;
        }
        try {
          const animation = pane.animate(
            [{ opacity: 1, transform: 'translateY(0)' }, { opacity: 0, transform: 'translateY(-4px)' }],
            { duration: PANE_EXIT_MS, easing: 'ease-in', fill: 'forwards' }
          );
          animation.onfinish = () => resolve();
          animation.oncancel = () => resolve();
          setTimeout(resolve, PANE_EXIT_MS + 120);
        } catch (error) {
          resolve(); // animasyon başlatılamadı: beklemeden takas
        }
      });
    }

    // (11) DÜĞME DURUMU: çalışıyor ↔ boşta. Özgün içerik ilk geçişte saklanır;
    // buttonReset (ya da setButtonBusy(false)) geri yazar. Tek durum makinesi (spec Faz 2-3).
    const _buttonStore = new WeakMap(); // button → { orig, timer, minWidth }

    function buttonEntry(button) {
      let entry = _buttonStore.get(button);
      if (!entry) {
        entry = { orig: null, timer: null, minWidth: '' };
        _buttonStore.set(button, entry);
      }
      return entry;
    }

    function buttonCapture(button, entry) {
      if (entry.orig !== null) return;
      entry.orig = button.innerHTML;
      entry.minWidth = button.style.minWidth;
      const width = button.offsetWidth;
      if (width > 0) button.style.minWidth = `${width}px`; // etiket değişince düğme zıplamasın
    }

    function buttonContentHtml(icon, label, spin) {
      return `<span class="material-symbols-outlined text-[18px]${spin ? ' animate-spin' : ''}" aria-hidden="true">${icon}</span>`
        + `<span class="maccare-btn-label">${escapeHtml(label)}</span>`;
    }

    /** busy=true: aria-busy + (label verilirse) dönen ikonlu "Taşınıyor…" içeriği; busy=false: eski hâline döner. */
    function setButtonBusy(button, busy, label) {
      if (!button) return;
      if (!busy) {
        // Sonuç gösterilirken (başarı) geç gelen bir "busy=false" onu bozmasın.
        if (button.dataset.state !== 'success') buttonReset(button);
        return;
      }
      const entry = buttonEntry(button);
      if (entry.timer) {
        clearTimeout(entry.timer);
        entry.timer = null;
      }
      buttonCapture(button, entry);
      button.setAttribute('aria-busy', 'true');
      delete button.dataset.state;
      if (label) button.innerHTML = buttonContentHtml('refresh', label, true);
    }

    /** Düğmeyi boşta durumuna döndürür: aria-busy/state kalkar, özgün içerik ve genişlik geri yazılır. */
    function buttonReset(button) {
      if (!button) return;
      button.removeAttribute('aria-busy');
      delete button.dataset.state;
      const entry = _buttonStore.get(button);
      if (!entry) return;
      if (entry.timer) clearTimeout(entry.timer);
      if (entry.orig !== null) button.innerHTML = entry.orig;
      button.style.minWidth = entry.minWidth;
      _buttonStore.delete(button);
    }

    function metricsLabel(metrics, progress) {
      const items = Math.round((metrics.items || 0) * progress);
      const total = metrics.bytes || 0;
      const size = formatBytes(Math.round(total * progress), total); // birim sayaç boyunca son değerinki: etiket MB → GB geçişinde genişlemez
      return `${items.toLocaleString('tr-TR')} öğe · ${size} ✓`;
    }

    function animateButtonMetrics(button, entry, metrics) {
      const label = button.querySelector('.maccare-btn-label');
      if (!label) return;
      const start = performance.now();
      const step = (now) => {
        if (_buttonStore.get(button) !== entry || !label.isConnected) return; // sıfırlandı
        const progress = Math.max(0, Math.min(1, (now - start) / COUNT_UP_MS)); // rAF zaman damgası start'tan önce olabilir
        const eased = progress === 1 ? 1 : 1 - Math.pow(2, -10 * progress);
        label.textContent = metricsLabel(metrics, eased);
        if (progress < 1) requestAnimationFrame(step);
      };
      requestAnimationFrame(step);
    }

    /**
     * Sonuç: başarıda etiket "N öğe · X ✓"e (ya da opts.label'a, varsayılan "Tamamlandı ✓") döner,
     * mint dolgu soldan süpürür (CSS: button[data-state="success"]); RESULT_HOLD_MS sonra boşta
     * durumuna dönülür. Hatada etiket değişmez (sarsıntı + bant motionError'dan gelir); varsa
     * çalışıyor içeriği geri yazılır.
     * @param {{label?: string, metrics?: {items: number, bytes: number}}} [opts]
     */
    function buttonResult(button, ok, opts = {}) {
      if (!button || button.tagName !== 'BUTTON') return;
      if (!ok) {
        buttonReset(button);
        return;
      }
      const entry = buttonEntry(button);
      if (entry.timer) clearTimeout(entry.timer);
      buttonCapture(button, entry);
      button.removeAttribute('aria-busy');
      button.dataset.state = 'success';
      const metrics = opts.metrics || null;
      const animate = !!metrics && !_cachedReduceMotion;
      button.innerHTML = buttonContentHtml('check_circle', metrics ? metricsLabel(metrics, 1) : (opts.label || 'Tamamlandı ✓'), false);
      if (animate) {
        // Sayaç boyunca düğme genişliği oynamasın (komşular kaymasın): son etiketle ölç, min-width'i ona kilitle, sonra 0'dan say
        const width = Math.ceil(parseFloat(getComputedStyle(button).width)) || 0; // kesirli yerleşim genişliği (dönüşümlerden etkilenmez)
        if (width > 0) button.style.minWidth = `${width}px`;
        button.querySelector('.maccare-btn-label').textContent = metricsLabel(metrics, 0);
        animateButtonMetrics(button, entry, metrics);
      }
      entry.timer = setTimeout(() => buttonReset(button), RESULT_HOLD_MS);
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

      showInlineAlert(triggerElement, message, alertType, options.autoDismissMs === undefined ? BAND_ERROR_MS : options.autoDismissMs);
    }

    /**
     * Tamamen toast-free Satır İçi Uyarı Bandı yerleştirir.
     * Tetikleyicinin bulunduğu kartın (section) altına kenetlenir;
     * kart yoksa aktif görünümün ilk bölümüne, o da yoksa tetikleyicinin
     * ebeveynine eklenir.
     */
    function showInlineAlert(anchorElement, message, type = 'error', autoDismissMs = BAND_ERROR_MS) {
      // Yapışkan çubuk ya da bölüm: rastgele bir flex satırı (ör. `shrink-0`) uyarıyı
      // metin genişliğine büyütüp pencereyi taşırıyordu.
      // Gizli bir bölüme kenetlenen bant görünmez: yalnız görünür kenetleme noktaları sayılır.
      const mount = MacCareBandLogic.firstVisible([
        anchorElement && (anchorElement.closest('.maccare-sticky-bar') || anchorElement.closest('section')),
        activePaneAnchor(),
        document.querySelector('main'),
        document.body,
      ]) || document.body;

      // Aynı karta kenetlenmiş eski bandı kaldır (tek bant ilkesi)
      const existing = mount.querySelector(':scope > .maccare-inline-alert');
      if (existing) existing.remove();

      const banner = document.createElement('div');
      const typeClass = type === 'warning' ? 'alert-warning' : (type === 'success' ? 'alert-success' : (type === 'info' ? 'alert-info' : ''));
      const animClass = _cachedReduceMotion ? '' : 'animate-inline-alert';
      const iconName = type === 'warning' ? 'warning' : (type === 'success' ? 'check_circle' : (type === 'info' ? 'info' : 'error'));

      banner.className = `maccare-inline-alert ${typeClass} ${animClass}`.trim();
      banner.setAttribute('role', type === 'success' || type === 'info' ? 'status' : 'alert');
      banner.setAttribute('aria-live', type === 'success' || type === 'info' ? 'polite' : 'assertive');

      banner.innerHTML = `
        <div class="flex items-center gap-2.5 min-w-0">
          <span class="material-symbols-outlined shrink-0" style="font-size:20px;" aria-hidden="true">${iconName}</span>
          <span class="font-bold break-words" data-alert-text></span>
        </div>
        <button type="button" class="maccare-inline-alert-dismiss" aria-label="Uyarıyı Kapat">
          <span class="material-symbols-outlined" style="font-size:16px;" aria-hidden="true">close</span>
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
      // Canlı bölge önce boş eklenir, metin sonra yazılır: ekran okuyucu eklemeyi güvenle duyurur.
      const textEl = banner.querySelector('[data-alert-text]');
      setTimeout(() => {
        if (textEl) textEl.textContent = message;
      }, 60);

      const timerBar = banner.querySelector('.maccare-inline-alert-timer');
      if (timerBar && !_cachedReduceMotion && autoDismissMs > 0) {
        timerBar.style.transition = `transform ${autoDismissMs}ms linear`;
        requestAnimationFrame(() => {
          timerBar.style.transform = 'scaleX(0)';
        });
      }

      if (autoDismissMs > 0) {
        // Fare ya da klavye odağı bandın üzerindeyken süre durur; ayrılınca kalan süreyle sürer.
        let remaining = autoDismissMs;
        let startedAt = Date.now();
        let timer = setTimeout(() => dismissInlineAlert(banner), remaining);
        const pause = () => {
          if (timer === null) return;
          clearTimeout(timer);
          timer = null;
          remaining = Math.max(2500, remaining - (Date.now() - startedAt));
          if (timerBar) timerBar.hidden = true;
        };
        const resume = () => {
          if (timer !== null || !banner.isConnected) return;
          startedAt = Date.now();
          timer = setTimeout(() => dismissInlineAlert(banner), remaining);
        };
        banner.addEventListener('mouseenter', pause);
        banner.addEventListener('focusin', pause);
        banner.addEventListener('mouseleave', resume);
        banner.addEventListener('focusout', resume);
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
      paneExit,
      setButtonBusy,
      buttonReset,
      buttonResult,
      motionRefreshGauge,
      motionOpenInFinder,
      motionError,
      motionEmptyIdle
    };
  })();

  /**
   * Kayıtlı uygulama tercihini günceller ve motion modülüne bildirir; modül, etkin bayrağı
   * (tercih YA DA işletim sistemi) ile body.reduce-motion sınıfını kendisi kurar.
   */
  function setCachedReduceMotion(enabled) {
    cachedReduceMotion = !!enabled;
    MacCareMotion.setReduceMotion(cachedReduceMotion);
  }

  const REDUCE_MOTION_HELP = 'Ekran geçişlerindeki ve sayaçlardaki animasyonları kapatır.';
  /** Ayarlar'daki hareketi azalt satırı: sistem ayarı zaten azaltıyorsa bunu söyler (kutu yalnız uygulama tercihini gösterir). */
  function refreshReduceMotionHelp() {
    const help = document.querySelector('label:has(#prefReduceMotion) [data-pref-help]');
    if (!help) return;
    const osReduces = !!(window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches);
    help.textContent = osReduces ? `${REDUCE_MOTION_HELP} Sistem ayarınız hareketi zaten azaltıyor.` : REDUCE_MOTION_HELP;
  }
  // Uygulama açıkken sistem ayarı değişirse etkin bayrak ve ipucu yeniden hesaplanır.
  if (window.matchMedia) {
    window.matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change', () => {
      setCachedReduceMotion(cachedReduceMotion);
      refreshReduceMotionHelp();
    });
  }

  /**
   * Motion feedback system for Action Buttons — TOAST-FREE (Sıfır Toast).
   * - Success: tetikleyici düğme tek durum makinesinden geçer (buttonResult): mint dolgu
   *   soldan süpürür, etiket "N öğe · X ✓"e (ya da opts.label'a) döner, RESULT_HOLD_MS
   *   sonra eski hâline döner; bilgi metni tetikleyicinin kartına SATIR İÇİ başarı bandı
   *   olarak kenetlenir (motion-system.md §5.1).
   * - Failure: çalışıyor içeriği geri yazılır; tetikleyici mekanik sarsıntı yapar ve hemen
   *   altına 2px mürekkep çerçeveli Satır İçi Uyarı Bandı açılır (Toast YOK).
   * - If window.__TAURI__ is missing, always failure with dedicated message.
   * - If reduceMotion is active, animation classes are skipped (color + text only).
   *
   * @param {HTMLElement|null} triggerButton Button element that triggered the action
   * @param {boolean} ok Success (true) or Failure (false)
   * @param {string} message Feedback description or report text
   * @param {{label?: string, metrics?: {items: number, bytes: number}}} [opts] Düğme etiketi: metrics varsa sayaçlı "N öğe · X ✓"
   */
  function showResultMotion(triggerButton, ok, message, opts = {}) {
    rescueFocus(triggerButton);
    const hasTauri = typeof window !== 'undefined' && !!window.__TAURI__;
    if (!hasTauri) {
      ok = false;
      message = 'Bu eylem yalnız MacCare penceresinde çalışır';
    }

    if (ok) {
      // 1. Tetikleyici düğme: mint dolgu süpürmesi + etiket dönüşümü
      MacCareMotion.buttonResult(triggerButton, true, opts);
      // 2. Satır içi başarı bandı: bilgi metni bağlama kenetlenir
      if (message) {
        MacCareMotion.showInlineAlert(triggerButton, message, 'success', BAND_SUCCESS_MS);
      }
    } else {
      // Hata: çalışıyor içeriği geri yazılır; sarsıntı + satır içi uyarı bandı (TOAST YOK)
      MacCareMotion.buttonResult(triggerButton, false);
      MacCareMotion.applyOperationMotion('error', triggerButton, {
        message: message || 'İşlem başarısız',
        type: 'error',
        autoDismissMs: BAND_ERROR_MS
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
    // Tarama sonrası boşta bölümü gizlenir: ilk düğme gizliyse bant ve sarsıntı görünmez kalır.
    const anchor = activePane
      ? (MacCareBandLogic.firstVisible(activePane.querySelectorAll('button')) || activePane.querySelector('.font-headline-sm'))
      : null;

    if (type === 'error') {
      MacCareMotion.applyOperationMotion('error', anchor, { message, type: 'error' });
    } else if (type === 'success') {
      showResultMotion(anchor, true, message);
    } else {
      // Bilgi / Nötr durum: kehribar tonlu satır içi bant
      MacCareMotion.showInlineAlert(anchor, message, 'warning', 8000);
    }
  }

  /**
   * Standalone Neo-Brutalist confirmation modal controller
   */
  let modalResolveCallback = null;
  let modalDisposalActive = false;
  // Pencere kapanınca klavye odağı onu açan düğmeye döner.
  let modalReturnFocus = null;

  /* Temizleme biçimi: seçim onay penceresinde yapılır, ilk seçenek Ayarlar'daki
   * varsayılandır. Kalıcı biçimlerde pencere kırmızıya döner ve "geri alınamaz" der. */
  const DISPOSAL_LABELS = { Trash: 'Çöp Sepeti\'ne taşı', Delete: 'Kalıcı sil', SecureDelete: 'Üzerine yazarak sil' };
  const DISPOSAL_CONFIRM = { Trash: 'Onayla ve Çöp Sepeti\'ne Taşı', Delete: 'Kalıcı Olarak Sil', SecureDelete: 'Üzerine Yazarak Sil' };
  const DISPOSAL_DONE = { Trash: 'Çöp Sepeti\'ne taşındı', Delete: 'kalıcı olarak silindi', SecureDelete: 'üzerine yazılarak silindi' };
  const DISPOSAL_BUSY = { Trash: 'Taşınıyor…', Delete: 'Siliniyor…', SecureDelete: 'Üzerine yazılıyor…' };
  const DISPOSAL_FAIL = { Trash: 'taşınamadı', Delete: 'silinemedi', SecureDelete: 'üzerine yazılarak silinemedi' };
  // Akış açıklamaları biçimden bağımsızdır; biçime özel kuyruk buradan eklenir (kalıcı uyarıyı #modalIrreversible verir).
  const MODE_TAIL = { Trash: 'Öğeler Çöp Sepeti\'nden geri alınabilir; alan Çöp Sepeti boşaltılınca açılır.', Delete: '', SecureDelete: '' };

  /** Çöp'e taşıma alan açmaz: sonuç metinleri bunu söyler (kalıcı biçimlerde ek not yok). */
  function trashSpaceNote(mode) {
    return mode === 'Trash' ? ' Alan, Çöp Sepeti boşaltılınca açılır.' : '';
  }
  const IRREVERSIBLE_TEXT = 'Bu işlem geri alınamaz. Seçilen öğeler Çöp Sepeti\'ne gitmeden silinir.';
  const SECURE_DELETE_NOTE = 'Bu biçim, dosyanın içeriğini sıfırlarla üzerine yazarak siler. SSD ve APFS disklerde verinin tamamen yok edildiği garanti edilmez; hassas veriler için FileVault\'u açık tutmanız önerilir. Üzerine yazılamayan bir dosya (örneğin sıkıştırılmış ya da başka bağlantısı olan) içeren öğeye hiç dokunulmaz; nedeni sonuçta yazılır.';
  let defaultDisposal = 'Trash';

  function setDefaultDisposal(mode) {
    defaultDisposal = DISPOSAL_LABELS[mode] ? mode : 'Trash';
  }

  /** Seçenekleri doldurur: ilk seçenek varsayılan; `allowTrash` false ise Çöp Sepeti yok. */
  function fillDisposalSelect(select, allowTrash = true) {
    const order = [defaultDisposal, ...Object.keys(DISPOSAL_LABELS).filter((mode) => mode !== defaultDisposal)]
      .filter((mode) => allowTrash || mode !== 'Trash');
    select.innerHTML = order.map((mode) => `<option value="${mode}">${DISPOSAL_LABELS[mode]}</option>`).join('');
    select.value = order[0];
  }

  const doneText = (mode) => DISPOSAL_DONE[mode] || DISPOSAL_DONE.Trash;
  const busyText = (mode) => DISPOSAL_BUSY[mode] || DISPOSAL_BUSY.Trash;
  const failText = (mode) => DISPOSAL_FAIL[mode] || DISPOSAL_FAIL.Trash;

  /** Ortak Tab tuzağı: odak açık pencerenin görünür denetimleri içinde döner. */
  // Pencere açıkken arka plan (menü, başlık, ekran) etkileşime kapanır (`inert`): odak ve ekran okuyucu
  // içeri sızmaz, sayfa kaymaz. Kapanışta odak geri verilmeden ÖNCE çağrılır: inert içindeki öğeye odaklanılamaz.
  function lockBackground(locked) {
    document.documentElement.classList.toggle('modal-open', !!locked);
    document.querySelectorAll('aside, header, main').forEach((el) => {
      if (locked) el.setAttribute('inert', '');
      else el.removeAttribute('inert');
    });
  }

  function trapFocus(modal, event) {
    if (event.key !== 'Tab') return;
    const focusables = [...modal.querySelectorAll('input, select, button')]
      .filter((el) => !el.disabled && !el.closest('[hidden]') && !el.closest('.hidden'));
    if (!focusables.length) return;
    const first = focusables[0];
    const last = focusables[focusables.length - 1];
    // Odak pencere dışındaysa (ör. gövde) pencereye geri getir.
    if (!modal.contains(document.activeElement)) { event.preventDefault(); first.focus(); return; }
    if (event.shiftKey && document.activeElement === first) { event.preventDefault(); last.focus(); }
    else if (!event.shiftKey && document.activeElement === last) { event.preventDefault(); first.focus(); }
  }

  /* ==========================================================================
   * İZİN PENCERESİ (spec K9): Tam Disk Erişimi ya da yönetici yardımcısı eksikken
   * hata yerine izin penceresi. macOS izni uygulamadan verdirmez; pencere
   * doğru Sistem Ayarları sayfasını açar ve izni YALNIZ durum sorgusuyla bekler.
   * ======================================================================== */
  // Durum makinesi (kapı, sürdürme, yoklama) saf modülde: ui/permission-logic.js (Node testli).
  const permissionLogic = () => window.MacCarePermissionLogic;
  // Pencere hangi işlem için açıldıysa ona özel not (izin gelince işlem kendiliğinden sürer).
  const PERMISSION_NOTES = {
    empty_trash: 'İzin geldiğinde Çöp Sepeti\'ndeki o anki tüm öğeler silinir.',
  };
  const PERMISSION_KINDS = {
    fda: {
      title: 'Tam Disk Erişimi gerekiyor',
      reason: 'Çöp Sepeti\'nin içeriğini ölçmek ve boşaltmak için macOS, MacCare\'e Tam Disk Erişimi verilmesini istiyor. MacCare bu izni yalnız Çöp Sepeti için kullanır.',
      hint: 'Sistem Ayarları → Gizlilik ve Güvenlik → Tam Disk Erişimi\'nde MacCare\'i açın; izin gelince işlem kendiliğinden sürer. İzin verdikten sonra MacCare\'i yeniden açmanız gerekebilir.',
      open: () => invokeTauriDetailed('open_system_settings', { pane: 'fullDiskAccess' }),
      status: 'check_full_disk_access',
      granted: (data) => !!data?.granted,
    },
    helper: {
      title: 'Yönetici izni gerekiyor',
      reason: 'Sistem önbelleklerini, sistem günlüklerini ve harici disklerdeki Çöp Sepetlerini temizlemek yönetici izni ister. MacCare bunun için küçük bir yardımcı program kullanır; istek geldiğinde başlar, iş bitince kapanır. macOS, onu arka planda çalıştırmak için sizin onayınızı bekler.',
      hint: 'Sistem Ayarları → Genel → Giriş Öğeleri ve Uzantılar → Arka planda izin ver altında MacCare\'i açın; izin gelince işlem kendiliğinden sürer. MacCare güncellendiyse kayıt yenilenir ve onay yeniden istenebilir.',
      // Kayıt ister; onay gerekiyorsa arka uç Giriş Öğeleri sayfasını kendisi açar (helper.rs register_with).
      // Uygulama paketi değiştirildikten sonra kayıt bayat kalabilir (yardımcı başlatılamaz):
      // o zaman kayıt yenilenir (repair_with: unregister → register). Yalnız bu düğmeyle.
      open: async () => {
        const before = await invokeTauriDetailed('helper_status');
        return invokeTauriDetailed(before.ok && before.data?.needsRepair ? 'repair_helper' : 'register_helper');
      },
      status: 'helper_status',
      granted: (data) => data?.registration === 'enabled' && !!data?.reachable,
    },
  };
  /** Açık pencere `{ kind, promise }`; aynı anda tek pencere. */
  let permissionPending = null;

  /**
   * Pencereyi açar; izin gelince true, Vazgeç / Esc / dış tıklama false. Aynı türde ikinci
   * istek aynı sözü alır; farklı türdeki istek ilk pencere kapanınca açılır. `command`:
   * pencere hangi işlem için açıldı (ona özel not).
   */
  function requestPermission(kind, command) {
    if (permissionPending) {
      if (permissionPending.kind === kind) return permissionPending.promise;
      return permissionPending.promise.then(() => requestPermission(kind, command));
    }
    const spec = PERMISSION_KINDS[kind];
    const modal = document.getElementById('permissionModal');
    const grantBtn = document.getElementById('permissionGrantBtn');
    const cancelBtn = document.getElementById('permissionCancelBtn');
    const statusEl = document.getElementById('permissionStatus');
    if (!spec || !modal || !grantBtn || !cancelBtn) return Promise.resolve(false);
    document.getElementById('permissionTitle').textContent = spec.title;
    document.getElementById('permissionReason').textContent = [spec.reason, PERMISSION_NOTES[command]].filter(Boolean).join(' ');
    // Canlı bölge hep görünür (boşken yer kaplamaz): metin değişimi ekran okuyucuya ulaşır.
    const setStatus = (text) => {
      if (statusEl) statusEl.textContent = text;
    };
    const previousFocus = document.activeElement;
    const token = { cancelled: false };
    const promise = new Promise((resolve) => {
      const finish = (granted) => {
        token.cancelled = true;
        MacCareMotion.setButtonBusy(grantBtn, false);
        grantBtn.disabled = false;
        modal.hidden = true;
        lockBackground(false);
        window.removeEventListener('keydown', onKey, true);
        modal.removeEventListener('click', onBackdrop);
        grantBtn.onclick = null;
        cancelBtn.onclick = null;
        permissionPending = null;
        previousFocus?.focus?.();
        // Odak gövdeye düştüyse (düğme o sırada devre dışıysa) ekran başlığına kurtarılır.
        rescueFocus(previousFocus);
        resolve(granted);
      };
      const onKey = (event) => {
        // Pencere açıkken genel kısayollar (ör. Disk Haritası ⌘A, onay penceresinin Esc'i) çalışmaz.
        event.stopPropagation();
        // ⌘A/Ctrl+A WebView'in "tümünü seç"ini çalıştırıp arka plandaki metni seçmesin.
        if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'a' && !event.target.matches?.('input, textarea')) event.preventDefault();
        if (event.key === 'Escape') {
          event.preventDefault();
          finish(false);
        } else {
          trapFocus(modal, event);
        }
      };
      const onBackdrop = (event) => { if (event.target === modal) finish(false); };
      grantBtn.onclick = async () => {
        // Devre dışı düğme odağı gövdeye düşürür: önce odak Vazgeç'e (Esc/Tab çalışmaya devam eder).
        cancelBtn.focus();
        grantBtn.disabled = true;
        MacCareMotion.setButtonBusy(grantBtn, true, 'İzin bekleniyor…');
        setStatus(spec.hint);
        const opened = await spec.open();
        if (token.cancelled) return;
        if (!opened.ok) {
          setStatus(opened.reason === 'backend' ? ipcErrorMessage(opened.error) : 'Bu eylem yalnız MacCare penceresinde çalışır.');
        } else {
          const granted = await permissionLogic().waitForPermission(spec.status, spec.granted, token, { invoke: invokeTauriDetailed, sleep: waitMs, now: Date.now });
          if (token.cancelled) return;
          if (granted) { finish(true); return; }
          setStatus('İzin henüz verilmedi. Sistem Ayarları\'nda MacCare\'i açtıysanız Tekrar dene ile yeniden denetleyin. Gerekirse MacCare\'i kapatıp yeniden açın.');
        }
        MacCareMotion.setButtonBusy(grantBtn, false);
        grantBtn.disabled = false;
        grantBtn.textContent = 'Tekrar dene';
        grantBtn.focus();
      };
      cancelBtn.onclick = () => finish(false);
      // Pencere (window) yakalama evresinde dinlenir: odak pencere dışına düşse de Esc kapatır,
      // Tab pencereye döner; stopPropagation belgedeki ve öğelerdeki diğer keydown dinleyicilerine
      // olayı ulaştırmaz (belgedeki dinleyici önce kaydedildiği için kabarcık evresi yetmez).
      window.addEventListener('keydown', onKey, true);
      modal.addEventListener('click', onBackdrop);
    });
    permissionPending = { kind, promise };
    grantBtn.textContent = 'Sistem Ayarları\'nı aç';
    setStatus('');
    modal.hidden = false;
    lockBackground(true);
    // Yıkıcı değil: birincil eylem "Sistem Ayarları'nı aç"a odaklanmak uygundur.
    grantBtn.focus();
    return promise;
  }

  /** Vazgeç ile izin verilmedi: hata değil, işlemin yapılmadığı bilgisi (sessiz iptal yok). */
  function showPermissionDeclined(button, what) {
    MacCareMotion.showInlineAlert(button, `${what} yapılmadı: izin verilmedi.`, 'info', 4000);
  }

  /** Kapıdaki komut (ui/permission-logic.js PERMISSION_GATE) izin eksikse pencereyi açar ve sürer. */
  async function invokeWithPermission(command, args) {
    const logic = permissionLogic();
    if (!logic) return invokeTauriDetailed(command, args);
    return logic.invokeWithPermission(command, args, { invoke: invokeTauriDetailed, request: requestPermission, messageOf: ipcErrorMessage });
  }

  /**
   * `disposal: true` → pencere biçim menüsünü gösterir ve onayda seçilen biçimi
   * ('Trash' | 'Delete' | 'SecureDelete') döndürür; vazgeçte false. Tek onay (K4).
   */
  function showConfirmModal({ title, description, warningText = null, details = [], confirmText = 'Onayla ve Çöp Sepeti\'ne Taşı', cancelText = 'Vazgeç', disposal = false, allowTrash = true, irreversibleText = IRREVERSIBLE_TEXT }) {
    const modal = document.getElementById('confirmModal');
    const titleEl = document.getElementById('modalTitle');
    const descEl = document.getElementById('modalDesc');
    const warnEl = document.getElementById('modalWarningBox');
    const detailsEl = document.getElementById('modalDetails');
    const confirmBtn = document.getElementById('modalConfirmBtn');
    const cancelBtn = document.getElementById('modalCancelBtn');
    const disposalRow = document.getElementById('modalDisposalRow');
    const disposalSelect = document.getElementById('modalDisposal');
    const irreversibleEl = document.getElementById('modalIrreversible');
    const secureNoteEl = document.getElementById('modalSecureNote');
    const card = document.getElementById('modalCard');

    // Pencere yoksa kalıcı biçim asla sessizce seçilmez: yalnız Çöp Sepeti varsayılanı geçer.
    if (!modal) return Promise.resolve(disposal ? (allowTrash && defaultDisposal === 'Trash' ? 'Trash' : false) : true);

    // Pencerenin tanımı: açıklama + O AN GÖRÜNEN uyarılar ("geri alınamaz", güvenli silme notu,
    // kişisel dosya uyarısı); ekran okuyucu pencere açılınca hepsini okur.
    const syncDescription = () => {
      const ids = ['modalDesc'];
      if (irreversibleEl && !irreversibleEl.hidden) ids.push('modalIrreversible');
      if (secureNoteEl && !secureNoteEl.hidden) ids.push('modalSecureNote');
      if (warnEl && !warnEl.classList.contains('hidden')) ids.push('modalWarningBox');
      modal.setAttribute('aria-describedby', ids.join(' '));
    };
    modalDisposalActive = disposal && !!disposalSelect;
    if (titleEl) titleEl.textContent = title;
    if (cancelBtn) cancelBtn.textContent = cancelText;
    if (disposalRow) disposalRow.hidden = !modalDisposalActive;
    if (secureNoteEl) secureNoteEl.textContent = SECURE_DELETE_NOTE;
    if (irreversibleEl) irreversibleEl.textContent = irreversibleText;
    const applyTone = () => {
      const mode = modalDisposalActive ? disposalSelect.value : 'Trash';
      const danger = mode !== 'Trash';
      // Akış açıklaması (adet, bayt, güvenceler) her biçimde aynen kalır; yalnız kuyruk biçime bağlı.
      if (descEl) descEl.textContent = modalDisposalActive ? [description, MODE_TAIL[mode]].filter(Boolean).join(' ') : description;
      if (confirmBtn) {
        confirmBtn.textContent = modalDisposalActive ? DISPOSAL_CONFIRM[mode] : confirmText;
        confirmBtn.classList.toggle('bg-error', danger);
        confirmBtn.classList.toggle('text-on-primary', danger);
        confirmBtn.classList.toggle('bg-primary-container', !danger);
        confirmBtn.classList.toggle('text-on-surface', !danger);
      }
      card?.classList.toggle('border-error', danger);
      card?.classList.toggle('border-[#2C3442]', !danger);
      if (irreversibleEl) irreversibleEl.hidden = !danger;
      if (secureNoteEl) secureNoteEl.hidden = mode !== 'SecureDelete';
    };
    if (modalDisposalActive) {
      fillDisposalSelect(disposalSelect, allowTrash);
      disposalSelect.onchange = () => {
        applyTone();
        syncDescription();
      };
    }
    applyTone();

    if (warnEl) {
      if (warningText) {
        warnEl.textContent = warningText;
        warnEl.classList.remove('hidden');
      } else {
        warnEl.classList.add('hidden');
      }
    }

    syncDescription();

    if (detailsEl) {
      if (details && details.length > 0) {
        detailsEl.innerHTML = details.map((d) => `<div class="truncate text-on-surface-variant" title="${escapeAttr(d)}">· ${escapeHtml(d)}</div>`).join('');
        detailsEl.classList.remove('hidden');
      } else {
        detailsEl.classList.add('hidden');
      }
    }

    modal.classList.remove('hidden');
    modal.classList.add('flex');
    modalReturnFocus = document.activeElement;
    lockBackground(true);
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
      lockBackground(false);
      modalReturnFocus?.focus?.();
      modalReturnFocus = null;
      if (modalResolveCallback) {
        // Biçim menüsü açıksa onay seçilen biçimi döndürür (truthy dize).
        const select = document.getElementById('modalDisposal');
        modalResolveCallback(result && modalDisposalActive && select ? select.value : result);
        modalResolveCallback = null;
      }
    }

    if (confirmBtn) confirmBtn.addEventListener('click', () => closeModal(true));
    if (cancelBtn) cancelBtn.addEventListener('click', () => closeModal(false));

    if (modal) {
      modal.addEventListener('click', (e) => {
        if (e.target === modal) closeModal(false);
      });
      modal.addEventListener('keydown', (e) => trapFocus(modal, e));
    }

    window.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && modal && !modal.classList.contains('hidden')) {
        closeModal(false);
      }
    });
  }

  /**
   * Ekran geçişi (K4-A): sıralı çıkış → takas → giriş. Çıkış sürerken eski pane hâlâ
   * TEK görünür pane'dir (`.view-pane:not(.hidden)` sinyaline güvenen yerler yanılmaz);
   * takas tek hamlede olur. Hızlı tıklamada son hedef kazanır. Gezinme tarama başlatmaz.
   */
  let exitingPane = false;
  let pendingViewId = null;
  let shownViewId = null; // son takas edilen ekran: kendi adres yazımımızın hashchange yankısını ayırt eder

  function updateNav(viewId) {
    navItems.forEach((link) => {
      const isTarget = link.getAttribute('data-view') === viewId;
      link.classList.remove(...(isTarget ? INACTIVE_NAV_CLASSES : ACTIVE_NAV_CLASSES));
      link.classList.add(...(isTarget ? ACTIVE_NAV_CLASSES : INACTIVE_NAV_CLASSES));
      // Etkin ekran yalnız renkle değil ekran okuyucuya da bildirilir.
      if (isTarget) link.setAttribute('aria-current', 'page');
      else link.removeAttribute('aria-current');
    });
  }

  /** Görünür pane'i değiştirir: hidden/flex, giriş animasyonu, adres, kaydırma, odak, başlık. */
  function swapToView(viewId) {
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
    if (!targetPaneFound) return;
    shownViewId = viewId;
    window.location.hash = viewId;
    // L2: önceki ekranın kaydırma konumu taşınmasın; başlık ekran okuyucuya duyurulsun.
    window.scrollTo({ top: 0, left: 0, behavior: 'auto' });
    const pane = document.getElementById(`view-${viewId}`);
    const heading = pane ? pane.querySelector('h1') : null;
    if (heading) {
      if (!heading.hasAttribute('tabindex')) heading.setAttribute('tabindex', '-1');
      heading.focus({ preventScroll: true });
    }
    const headerTitle = document.getElementById('headerViewTitle');
    const navLabel = document.querySelector(`.nav-item[data-view="${viewId}"] span:last-child`);
    if (headerTitle && navLabel) headerTitle.textContent = navLabel.textContent;
  }

  /**
   * Switch active view by view ID
   * @param {string} viewId e.g. 'genel-bakis', 'hizli-temizlik'
   * @param {{immediate?: boolean}} [options] immediate: çıkış animasyonsuz doğrudan takas (ilk yükleme)
   */
  function switchView(viewId, { immediate = false } = {}) {
    const target = viewId ? document.getElementById(`view-${viewId}`) : null;
    if (!target) return;
    updateNav(viewId); // tıklama hissi: kenar çubuğu ANINDA son hedefi gösterir
    if (exitingPane) {
      pendingViewId = viewId; // çıkış sürüyor: son hedef kazanır
      return;
    }
    const from = document.querySelector('.view-pane:not(.hidden)');
    if (!immediate && from === target) return; // aynı ekran: animasyon yeniden oynamaz
    // Giriş sürerken (animate-view-settle: ≈ 200 ms, animationend gelmezse en çok 400 ms) çıkış
    // oynatılmaz: WAAPI çıkışı CSS girişinin üstüne binip bir kare tam opaklığa parlatırdı;
    // doğrudan takas bunu önler.
    if (immediate || !from || MacCareMotion.isReduceMotionActive() || from.classList.contains('animate-view-settle')) {
      swapToView(viewId);
      return;
    }
    exitingPane = true;
    MacCareMotion.paneExit(from).then(() => {
      exitingPane = false;
      // fill:forwards izi takastan ÖNCE temizlenir: A→B→A'da A'nın girişi oynar, takas fırlatsa da iz kalmaz
      if (typeof from.getAnimations === 'function') from.getAnimations().forEach((animation) => animation.cancel());
      const next = pendingViewId || viewId;
      pendingViewId = null;
      swapToView(next);
    });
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
    const requestedView = window.location.hash.replace('#', '');
    const initialHash = document.getElementById(`view-${requestedView}`) ? requestedView : 'genel-bakis';
    switchView(initialHash, { immediate: true });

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
    initTrashShortcuts();
    initDiskMapShortcut();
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
    initHelperControls();
  });

  /** Ayarlar → yönetici izni: yalnız düğmelerle sorgulanır/değiştirilir (açılışta istek yok). */
  const HELPER_STATUS_TEXT = {
    enabled: 'Yönetici izni: verildi',
    requiresApproval: 'Yönetici izni: Sistem Ayarları\'nda onay bekliyor',
    notRegistered: 'Yönetici izni: verilmedi',
    notFound: 'Yönetici izni: verilmedi',
  };

  /** `issue`: sürüm uyuşmazlığı, yetki kuralı hazır değil ya da bağlantı sorunu (helper.rs status_with). */
  function renderHelperStatus(status) {
    const el = document.getElementById('helperStatusText');
    const approveBtn = document.getElementById('helperApproveBtn');
    if (!el || !status) return;
    // Kayıt "enabled" olsa da yardımcı yanıt vermiyorsa (bayat kayıt) "verildi" denmez.
    const base = status.registration === 'enabled' && !status.reachable
      ? 'Yönetici izni: kayıtlı ama yardımcı çalışmıyor'
      : HELPER_STATUS_TEXT[status.registration] || HELPER_STATUS_TEXT.notRegistered;
    // Onay bekleme sorunu zaten aynı cümleyle başlar: tekrarlamadan yalnız yönergeyi ekle.
    const issue = (status.issue || '').replace(/^Sistem Ayarları'nda onay bekliyor:\s*/, '');
    el.textContent = issue ? `${base} — ${issue}` : base;
    if (approveBtn) approveBtn.hidden = status.registration !== 'requiresApproval';
  }

  function initHelperControls() {
    [['helperRefreshBtn', 'helper_status', 'Sorgulanıyor…'],
      ['helperUnregisterBtn', 'unregister_helper', 'Kaldırılıyor…']].forEach(([id, command, busy]) => {
      const button = document.getElementById(id);
      button?.addEventListener('click', async () => {
        MacCareMotion.setButtonBusy(button, true, busy);
        const res = await invokeTauriDetailed(command);
        MacCareMotion.setButtonBusy(button, false);
        if (!res.ok) {
          showInvokeError(button, res);
          return;
        }
        renderHelperStatus(res.data);
      });
    });
    // K9: "İzin iste" ve (onay bekliyorsa) "Sistem Ayarları'nı aç" ortak izin penceresini açar;
    // pencere kapanınca durum bir kez sorgulanır ve yazılır.
    ['helperRegisterBtn', 'helperApproveBtn'].forEach((id) => {
      const button = document.getElementById(id);
      button?.addEventListener('click', async () => {
        // Önce durum: izin zaten hazırsa pencere açılmaz, yalnız durum yazılır.
        const before = await invokeTauriDetailed('helper_status');
        if (before.ok && PERMISSION_KINDS.helper.granted(before.data)) {
          renderHelperStatus(before.data);
          return;
        }
        await requestPermission('helper');
        const res = await invokeTauriDetailed('helper_status');
        if (res.ok) renderHelperStatus(res.data);
      });
    });
  }

  window.addEventListener('hashchange', () => {
    const hash = window.location.hash.replace('#', '');
    // swapToView'in kendi adres yazımının yankısı (hash === shownViewId) yok sayılır: çıkış
    // sürerken gelen bayat yankı, kullanıcının son tıklamasını ezmesin.
    if (hash && hash !== shownViewId) {
      switchView(hash);
    }
  });

  /**
   * Load initial preferences & cache reduceMotion
   */
  /** Genel Bakış KPI 3: gerçek gizlilik tercihi (yerel istatistik kaydı açık/kapalı). */
  function renderLocalStatsKpi(prefs) {
    const el = document.getElementById('kpi3_val');
    const keep = prefs?.keepLocalStatistics ?? prefs?.keep_local_statistics;
    if (el && keep !== undefined) el.textContent = keep ? 'Açık' : 'Kapalı';
  }

  // İstenen yazı boyutu (%100–150); gerçek zoom pencere genişliğiyle sınırlanır.
  let uiScaleRequested = 1;
  const UI_MIN_CSS_WIDTH = 800; // düzen bunun altında sıkışır (pencere en az 800 px)

  /**
   * Yazı boyutu tercihi (%100–150): tüm arayüz CSS zoom ile ölçeklenir; geçersiz değer %100.
   * Düzen en az 800 CSS piksel genişlik ister: zoom `innerWidth / 800` ile sınırlanır, dar
   * pencerede büyütme uygulanmaz (800 px'te %115 başlıkları tek sözcüklük sütuna sıkıştırıyordu).
   */
  function applyUiScale(percent) {
    if (percent !== undefined) {
      const value = Number(percent);
      uiScaleRequested = Number.isFinite(value) && value >= 100 && value <= 150 ? value / 100 : 1;
    }
    const scale = Math.max(1, Math.min(uiScaleRequested, window.innerWidth / UI_MIN_CSS_WIDTH));
    document.documentElement.style.zoom = scale === 1 ? '' : String(Number(scale.toFixed(3)));
  }
  window.addEventListener('resize', () => applyUiScale());

  async function loadInitialPreferences() {
    const prefs = await invokeTauri('get_preferences');
    if (prefs) {
      setCachedReduceMotion(!!(prefs.reduceMotion ?? prefs.reduce_motion));
      const rmInput = document.getElementById('prefReduceMotion');
      if (rmInput) rmInput.checked = cachedReduceMotion;
      refreshReduceMotionHelp();
      cachedDiskWarningPercent = prefs.diskWarningPercent ?? prefs.disk_warning_percent ?? DEFAULT_DISK_WARNING_PERCENT;
      applyUiScale(prefs.uiScalePercent ?? prefs.ui_scale_percent);
      setLargeFileThreshold(prefs.clutterMinimumBytes ?? prefs.clutter_minimum_bytes);
      setDownloadsAge(prefs.clutterMinimumAgeDays ?? prefs.clutter_minimum_age_days);
      renderLocalStatsKpi(prefs);
      setDefaultDisposal(prefs.defaultDisposal);
      // Temayı boot'ta uygula (Ayarlar ekranındaki radyo işaretlemesinden bağımsız). Geçişsiz:
      // sayfa `theme-boot.js` ile zaten doğru temada açıldı; geçiş yanıp sönme olurdu.
      applyAppearance(prefs.appearance || 'Açık', { immediate: true });
    } else {
      // Web önizleme (IPC yok): tema yalnızca localStorage'dan gelir
      let storedAppearance = null;
      try {
        storedAppearance = localStorage.getItem(APPEARANCE_STORAGE_KEY);
      } catch (storageErr) {
        console.warn('[MacCare] Görünüm tercihi okunamadı:', storageErr);
      }
      applyAppearance(storedAppearance || 'Açık', { immediate: true });
    }
  }

  /**
   * Load initial statistics from Rust LocalStore
   */
  async function initStatistics() {
    const stats = await invokeTauri('get_statistics');
    if (stats) {
      // Yer açan alan (kalıcı/güvenli silme + boşaltılan Çöp); Çöp'e taşınan ayrı yazılır.
      const kpi1 = document.getElementById('kpi1_val');
      const freedBytes = stats.freedBytes ?? stats.freed_bytes ?? 0;
      const trashedBytes = stats.trashedBytes ?? stats.trashed_bytes ?? 0;
      if (kpi1) {
        kpi1.innerHTML = bytesKpiHtml(freedBytes);
      }
      const kpi1Note = document.getElementById('kpi1_note');
      if (kpi1Note) kpi1Note.textContent = trashedNoteText(trashedBytes, formatBytes);
      const kpi2 = document.getElementById('kpi2_val');
      const taskCount = stats.taskCount ?? stats.task_count;
      if (kpi2 && taskCount !== undefined) {
        kpi2.innerHTML = `${taskCount} <span class="font-headline-sm text-headline-sm text-on-surface-variant">İşlem</span>`;
      }
    }
  }

  /**
   * Switch a disk fill bar between the existing normal tone and the existing
   * warning tone based on the cached disk_warning_percent preference. Only
   * swaps classes that already exist in the design system; markup stays as-is.
   */
  /**
   * Disk uyarı eşiğini aşınca çubuğun renginin yanında yazılı öneri de gösterilir
   * (yalnız renk yetmez): ne olduğu, eşik ve yer açmak için nereye bakılacağı.
   */
  function updateDiskFullNotice(diskPct) {
    const notice = document.getElementById('diskFullNotice');
    if (!notice) return;
    const full = diskPct >= cachedDiskWarningPercent;
    notice.hidden = !full;
    const text = document.getElementById('diskFullText');
    if (full && text) {
      text.textContent = `Disk %${Math.round(diskPct)} dolu (uyarı eşiği %${cachedDiskWarningPercent}). Yer açmak için Disk Haritası'nda en büyük klasörlere bakın; Çöp Sepeti'ne taşınanlar Çöp Sepeti boşaltılınca yer açar.`;
    }
  }

  /** `[data-goto-diskmap]` düğmeleri Disk Haritası'nı açar. */
  function initDiskMapShortcut() {
    document.querySelectorAll('[data-goto-diskmap]').forEach((button) => {
      button.addEventListener('click', () => switchView('disk-haritasi'));
    });
  }

  function applyDiskFillTone(bar, diskPct) {
    if (!bar) return;
    const warning = diskPct >= cachedDiskWarningPercent;
    bar.classList.toggle('bg-error', warning);
    bar.classList.toggle('bg-secondary-fixed-dim', !warning);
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
    if (cpuBar) cpuBar.style.width = `${Math.min(100, Math.max(0, cpuPercent))}%`;

    const ramUsedPct = ramTotal > 0 ? (ramUsed / ramTotal) * 100 : 0;
    const ramVal = document.getElementById('sysRamVal');
    if (ramVal) ramVal.innerHTML = `${formatDecimal(ramUsed)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span>`;
    const ramSub = document.getElementById('sysRamSub');
    if (ramSub) {
      ramSub.textContent = `${formatDecimal(ramUsed)} / ${ramTotal.toFixed(0)} GB Kullanılıyor · ${formatDecimal(Math.max(0, ramTotal - ramUsed))} GB Serbest`;
    }
    const ramBar = document.getElementById('sysRamBar');
    if (ramBar) ramBar.style.width = `${Math.min(100, Math.max(0, ramUsedPct))}%`;

    const diskPct = diskTotal > 0 ? (diskUsed / diskTotal) * 100 : 0;
    const ssdVal = document.getElementById('sysSsdVal');
    if (ssdVal) ssdVal.innerHTML = `%${Math.round(diskPct)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Dolu</span>`;
    const ssdSub = document.getElementById('sysSsdSub');
    if (ssdSub) ssdSub.textContent = `${diskUsed.toFixed(0)} GB / ${diskTotal.toFixed(0)} GB`;
    const ssdBar = document.getElementById('sysSsdBar');
    if (ssdBar) {
      ssdBar.style.width = `${Math.min(100, Math.max(0, diskPct))}%`;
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
          if (valEl) valEl.textContent = `${formatDecimal(ramUsed)} / ${ramTotal.toFixed(0)} GB`;
          const bar = ramMeter.querySelector('.bg-secondary-fixed-dim');
          if (bar) {
            const pct = Math.min(100, Math.max(0, (ramUsed / ramTotal) * 100));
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
            bar.style.width = `${Math.min(100, Math.max(0, cpuPercent))}%`;
          }
        }

        // SSD (single-fill bar in this screen)
        const ssdMeter = document.getElementById('ssdMeter');
        if (ssdMeter) {
          const valEl = ssdMeter.querySelector('.font-body-sm.font-bold');
          const pct = Math.min(100, Math.max(0, (diskUsed / diskTotal) * 100));
          if (valEl) valEl.textContent = `%${Math.round(pct)} Dolu`;
          const bar = document.getElementById('ssdBarFill') || ssdMeter.querySelector('.bg-primary-container, .bg-error');
          if (bar) {
            bar.style.width = `${pct}%`;
            applyDiskFillTone(bar, pct);
          }
          updateDiskFullNotice(diskTotal > 0 ? (diskUsed / diskTotal) * 100 : 0);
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
    // Gizli pencerede (başka uygulamaya geçilmiş, küçültülmüş) yoklama durur; görününce hemen tazelenir.
    setInterval(() => {
      if (document.visibilityState === 'hidden') return;
      updateMeters();
    }, 2500);
    document.addEventListener('visibilitychange', () => {
      if (document.visibilityState === 'visible') updateMeters();
    });
  }

  /**
   * Faz 6 seçim yardımcıları (Disk Haritası'ndaki "satıra dokununca seç" + "Tümünü seç (N)").
   * Yalnız seçimi değiştirir: taşıma her ekranın kendi onay penceresinden geçer, tarama başlatmaz.
   */
  // Satıra dokununca satırdaki kutuyu çevirir. İç kontrol/düğme/bağlantı/label tıklaması yerel
  // davranışına bırakılır (çift sayılmaz); devre dışı kutu seçilmez. Klavye: kutu odaktayken
  // Space (yerel) ve Enter çevirir.
  function bindRowSelect(container, rowSelector, boxSelector) {
    if (!container) return;
    const flip = (box) => { if (box && !box.disabled) box.click(); };
    container.addEventListener('click', (event) => {
      if (event.target.closest('input, button, a, label, summary, details, select, textarea')) return;
      const row = event.target.closest(rowSelector);
      if (row && container.contains(row)) flip(row.querySelector(boxSelector));
    });
    container.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter' || !event.target.matches?.(boxSelector) || !event.target.closest(rowSelector)) return;
      event.preventDefault();
      flip(event.target);
    });
  }

  function selectAllLabel(count, all) {
    return `${all ? 'Seçimi temizle' : 'Tümünü seç'} (${count})`;
  }

  // "Tümünü seç (N)": boxes() yalnız güvenli, etkin kutuları döndürür; hepsi seçiliyse kaldırır.
  // Kutular `change` olayıyla değişir, ekranın kendi özet/düğme mantığı çalışır. Etiket tazeleyiciyi döndürür.
  // `clearBoxes`: "Seçimi temizle" bu kümeyi temizler (varsayılan `boxes`); kişisel satırlar gibi toplu seçime
  // girmeyen ama elle seçilmiş kutular da kaldırılsın diye ekran kendi tam kümesini verebilir.
  function bindSelectAll(btnId, boxes, clearBoxes = boxes) {
    const btn = document.getElementById(btnId);
    if (!btn) return () => {};
    const refresh = () => {
      const list = boxes();
      const count = list.length;
      const all = count > 0 && list.every((b) => b.checked);
      btn.textContent = selectAllLabel(count, all);
      btn.disabled = count === 0;
    };
    btn.addEventListener('click', () => {
      const list = boxes();
      const on = !list.every((b) => b.checked);
      (on ? list : clearBoxes()).forEach((b) => {
        if (b.checked === on) return;
        b.checked = on;
        b.dispatchEvent(new Event('change', { bubbles: true }));
      });
      refresh();
    });
    return refresh;
  }

  /**
   * EKRAN 1: Genel Bakış — Hızlı Tarama / Derin Analiz → kategori sonuçları → Çöp Sepeti.
   * Tarama yalnız kullanıcı tıklamasıyla başlar; sonuçlar ancak tarama bitince görünür.
   */
  const CATEGORY_INFO = {
    Caches: { title: 'Uygulama önbellekleri', hint: 'Uygulamalar gerektiğinde yeniden oluşturur.', preselect: true },
    Logs: { title: 'Günlük dosyaları', hint: 'Eski tanılama kayıtları.', preselect: true },
    Development: { title: 'Geliştirme artıkları', hint: 'Xcode DerivedData ve simülatör önbellekleri.', preselect: true },
    Downloads: { title: 'Eski indirilenler', hint: '30 günden eski indirilen dosyalar. Kişisel olabilir, listeye göz atın.', preselect: false },
    LargeFiles: { title: 'Büyük dosyalar', hint: 'Ayarlar\'daki eşiğin üstünde belge ve videolar. Kişisel olabilir, listeye göz atın.', preselect: false },
  };
  const PERSONAL_CATEGORIES = ['Downloads', 'LargeFiles'];

  // Derin Analiz "büyük dosyalar" eşiği Ayarlar'daki kayıtlı değerdir (varsayılan 500 MB).
  function setLargeFileThreshold(bytes) {
    const mb = bytesToMegabytes(Number(bytes) || 500_000_000);
    const label = document.getElementById('deepLargeThresholdMb');
    if (label) label.textContent = String(mb);
    CATEGORY_INFO.LargeFiles.hint = `${mb} MB üstü belge ve videolar. Kişisel olabilir, listeye göz atın.`;
  }
  // Derin Analiz "eski indirilenler" günü de Ayarlar'daki kayıtlı değerdir (varsayılan 30).
  function setDownloadsAge(days) {
    const value = Math.max(1, Math.round(Number(days) || 30));
    const label = document.getElementById('deepDownloadsAgeDays');
    if (label) label.textContent = String(value);
    CATEGORY_INFO.Downloads.hint = `${value} günden eski indirilen dosyalar. Kişisel olabilir, listeye göz atın.`;
  }
  // Kategori → gözden geçirme dosyaları; liste <details> ilk açıldığında kurulur.
  let overviewItemsByCategory = new Map();
  // Tarama ya da temizlik sürerken tüm Genel Bakış kontrolleri kilitlenir.
  let overviewBusy = false;

  function setOverviewBusy(busy) {
    overviewBusy = busy;
    ['quickScanBtn', 'deepScanBtn', 'overviewRescanBtn', 'deepIncludeDownloads', 'deepIncludeLarge'].forEach((id) => {
      const el = document.getElementById(id);
      if (el) el.disabled = busy;
    });
    document.querySelectorAll('#overviewResultList input[data-category]').forEach((input) => { input.disabled = busy; });
    const cleanBtn = document.getElementById('cleanBtn');
    if (busy && cleanBtn) cleanBtn.disabled = true;
    refreshOverviewSelectAll();
    if (!busy) updateOverviewSelection();
  }

  function overviewItemListHtml(items) {
    return `<ul class="mt-1.5 flex flex-col gap-1">${items.map((item) => `<li class="flex justify-between gap-3 font-body-sm text-body-sm text-on-surface"><span class="truncate" title="${escapeAttr(item.path)}">${escapeHtml(item.path)}</span><span class="shrink-0">${formatBytes(item.sizeBytes)}</span></li>`).join('')}</ul>`;
  }

  // Kategori → { count, bytes }: onay penceresi neyin ne kadar gideceğini buradan söyler.
  let overviewCategoryTotals = new Map();
  let qcCategoryTotals = new Map();
  /** `"<kategori>: N öğe (X)"` satırları ve toplam: onay pencerelerinin ortak metni. */
  function confirmDetails(selected, totals, titleOf) {
    let items = 0;
    let bytes = 0;
    const lines = selected.map((category) => {
      const total = totals.get(category) || { count: 0, bytes: 0 };
      items += total.count;
      bytes += total.bytes;
      return `${titleOf(category)}: ${total.count.toLocaleString('tr-TR')} öğe (${formatBytes(total.bytes)})`;
    });
    return { lines, items, bytes };
  }

  function renderOverviewResults(scan) {
    renderScanNotice('overviewNotice', scan.issues);
    const list = document.getElementById('overviewResultList');
    if (!list) return;
    overviewCategoryTotals = new Map((scan.categories || []).map((c) => [c.category, { count: c.itemCount ?? 0, bytes: Number(c.totalBytes) || 0 }]));
    overviewItemsByCategory = new Map();
    (scan.items || []).forEach((item) => {
      if (!overviewItemsByCategory.has(item.category)) overviewItemsByCategory.set(item.category, []);
      overviewItemsByCategory.get(item.category).push(item);
    });
    const categories = (scan.categories || []).filter((c) => (c.itemCount ?? 0) > 0);
    if (categories.length === 0) {
      list.innerHTML = '<p class="p-6 rounded-2xl border-2 border-[#2C3442] font-body-md text-body-md text-on-surface">Taranan alanlarda temizlenecek bir şey bulunamadı (tarayıcı verisi ve kişisel klasörler ayrı ekranlarda taranır).</p>';
      updateOverviewSelection();
      return;
    }
    list.innerHTML = categories.map((c) => {
      const info = CATEGORY_INFO[c.category] || { title: c.category, hint: '', preselect: false };
      const key = escapeAttr(c.category);
      const itemCount = (overviewItemsByCategory.get(c.category) || []).length;
      const details = itemCount
        ? `<details class="mt-1.5" data-overview-files="${key}"><summary class="maccare-target cursor-pointer py-1.5 font-label-md text-label-md uppercase text-secondary">Dosyaları gör (${itemCount.toLocaleString('tr-TR')})</summary></details>`
        : '';
      return `<div data-overview-row="${key}" class="flex flex-col p-4 rounded-2xl border-2 border-[#2C3442] bg-surface-container-lowest shadow-[3px_3px_0px_#2C3442]">
        <div class="flex items-center gap-3">
          <input id="ovCat-${key}" type="checkbox" class="w-6 h-6 shrink-0 accent-[#4ECDC4] cursor-pointer" data-category="${key}" data-bytes="${Number(c.totalBytes) || 0}" aria-describedby="ovCatSize-${key}" ${info.preselect ? 'checked' : ''}>
          <label for="ovCat-${key}" class="flex-1 min-w-0 cursor-pointer"><span class="font-headline-sm text-headline-sm text-on-surface block">${escapeHtml(info.title)}</span><span class="font-body-sm text-body-sm text-on-surface-variant">${escapeHtml(info.hint)}</span></label>
          <span id="ovCatSize-${key}" class="text-right shrink-0"><span class="font-headline-sm text-headline-sm text-on-surface block">${formatBytes(c.totalBytes)}</span><span class="font-body-sm text-body-sm text-on-surface-variant">${Number(c.itemCount).toLocaleString('tr-TR')} öğe</span></span>
        </div>${details}</div>`;
    }).join('');
    list.querySelectorAll('input[data-category]').forEach((input) => input.addEventListener('change', updateOverviewSelection));
    // Dosya listesi ilk açılışta kurulur (her taramada binlerce <li> önceden oluşmaz); tümü gösterilir.
    list.querySelectorAll('details[data-overview-files]').forEach((details) => {
      details.addEventListener('toggle', () => {
        if (!details.open || details.dataset.built) return;
        details.dataset.built = '1';
        details.insertAdjacentHTML('beforeend', overviewItemListHtml(overviewItemsByCategory.get(details.dataset.overviewFiles) || []));
      });
    });
    updateOverviewSelection();
  }

  function overviewSelectedCategories() {
    return [...document.querySelectorAll('#overviewResultList input[data-category]:checked')].map((i) => i.dataset.category);
  }

  // Toplu seçim: kişisel kategoriler (indirilenler, büyük dosyalar) yalnız tek tek seçilir.
  function overviewSelectableBoxes() {
    return [...document.querySelectorAll('#overviewResultList input[data-category]')]
      .filter((box) => !box.disabled && !PERSONAL_CATEGORIES.includes(box.dataset.category));
  }
  function overviewAllBoxes() {
    return [...document.querySelectorAll('#overviewResultList input[data-category]')].filter((box) => !box.disabled);
  }
  let refreshOverviewSelectAll = () => {};

  function updateOverviewSelection() {
    refreshOverviewSelectAll();
    const checked = [...document.querySelectorAll('#overviewResultList input[data-category]:checked')];
    const bytes = checked.reduce((sum, input) => sum + Number(input.dataset.bytes || 0), 0);
    const totalEl = document.getElementById('overviewCleanableTotal');
    if (totalEl) totalEl.textContent = formatBytes(bytes);
    const cleanBtn = document.getElementById('cleanBtn');
    if (cleanBtn) cleanBtn.disabled = overviewBusy || checked.length === 0;
  }

  // Her ekran kendi taramasının kimliğini saklar: arka uç tek küresel durum tutar; başka ekran
  // yeniden taradıysa temizlik reddedilir ve ekran boş duruma döner (bayat satır kalmaz).
  const STALE_SCAN_PREFIX = 'Tarama sonuçları güncel değil';
  let overviewScanStateId = null;
  let qcScanStateId = null;

  /** Tarama durumu yok ya da başka bir ekranın taramasıyla değişti. */
  function isScanGone(res) {
    if (res.reason !== 'backend') return false;
    const message = ipcErrorMessage(res.error);
    return message.includes('Önce tarama yapılmalıdır') || message.startsWith(STALE_SCAN_PREFIX);
  }

  // Genel Bakış robot cümlesi ve alt başlık gerçek duruma göre değişir; ölçülemeyen güvence yazılmaz.
  const OVERVIEW_IDLE_HERO = {
    quote: '"Hazırım; taramayı başlatabilirsiniz."',
    subtitle: 'Taramayı siz başlatırsınız; MacCare yalnız seçtiğiniz öğeleri, onayınızdan sonra temizler.',
  };

  function setOverviewHero({ quote, subtitle }) {
    const quoteEl = document.getElementById('robotQuote');
    if (quoteEl && quote !== undefined) quoteEl.textContent = quote;
    const subtitleEl = document.getElementById('heroSubtitle');
    if (subtitleEl && subtitle !== undefined) subtitleEl.textContent = subtitle;
  }

  async function runOverviewScan(deep) {
    const trigger = document.getElementById(deep ? 'deepScanBtn' : 'quickScanBtn');
    const options = {
      downloads: !!document.getElementById('deepIncludeDownloads')?.checked,
      largeFiles: !!document.getElementById('deepIncludeLarge')?.checked,
    };
    setOverviewHero({ quote: '"Taranıyor, lütfen bekleyin…"', subtitle: 'Seçili alanlar taranıyor; hiçbir dosyaya dokunulmuyor.' });
    const result = await runScanFlow('view-genel-bakis', () =>
      deep ? invokeTauriDetailed('start_deep_scan', { options }) : invokeTauriDetailed('start_quick_scan'));
    if (!result || !result.ok) {
      setOverviewHero(OVERVIEW_IDLE_HERO);
      showInvokeError(trigger, result);
      return;
    }
    const scan = result.data || {};
    overviewScanStateId = scan.stateId;
    renderOverviewResults(scan);

    const totalBytes = scan.totalBytes ?? 0;
    if (totalBytes > 0) {
      setOverviewHero({
        quote: `"Tarama bitti! ${formatBytes(totalBytes)} temizlenebilir dosya hazır."`,
        subtitle: `${formatBytes(totalBytes)} temizlenebilir dosya bulundu. Seçip onaylarsanız temizlenir.`,
      });
    } else {
      setOverviewHero({
        quote: '"Tarama bitti: bu alanlarda temizlenecek bir şey bulunamadı."',
        subtitle: 'Taranan alanlarda (önbellek, günlük, geliştirici artıkları) temizlenecek bir şey yok. Tarayıcı verisi ve kişisel klasörler ayrı ekranlarda taranır.',
      });
    }
    const heroTitle = document.querySelector('#view-genel-bakis h1');
    if (heroTitle && totalBytes > 0) MacCareMotion.applyStampEffect(heroTitle, 'TEMİZLİĞE HAZIR');
  }

  async function runOverviewClean(cleanBtn) {
    const categories = overviewSelectedCategories();
    if (categories.length === 0) return;

    const personal = categories.some((c) => PERSONAL_CATEGORIES.includes(c));
    const summary = confirmDetails(categories, overviewCategoryTotals, (c) => (CATEGORY_INFO[c] ? CATEGORY_INFO[c].title : c));
    const confirmed = await showConfirmModal({
      title: 'Seçilen gruplar temizlensin mi?',
      description: `Seçili ${categories.length} grup (${summary.items.toLocaleString('tr-TR')} öğe, ${formatBytes(summary.bytes)}) temizlenecek.`,
      warningText: personal ? 'Seçiminizde kişisel dosyalar var.' : null,
      details: summary.lines,
      confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
      cancelText: 'Vazgeç',
      disposal: true
    });
    if (!confirmed) return;
    const mode = confirmed;

    MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
    setOverviewBusy(true);
    let res;
    try {
      res = await invokeTauriDetailed('perform_quick_clean', { categories, mode, stateId: overviewScanStateId });
    } finally {
      MacCareMotion.setButtonBusy(cleanBtn, false);
      setOverviewBusy(false);
    }
    const scanBtn = document.getElementById('quickScanBtn');

    if (!res.ok) {
      // İzin hatası vb.: backend tarama durumunu korur → sonuçlar ve seçim yerinde kalır,
      // kullanıcı izni verip yeniden deneyebilir. Tarama durumu yoksa ya da başka ekran
      // yeniden taradıysa boş duruma dön.
      if (isScanGone(res)) {
        resetScanFlow('view-genel-bakis');
        showInvokeError(scanBtn, res);
        return;
      }
      showInvokeError(cleanBtn, res);
      return;
    }

    // Seçilen kategoriler backend'de tüketildi (taşınan ya da taşınamayan); seçilmeyenler korunur.
    categories.forEach((c) => document.querySelector(`#overviewResultList [data-overview-row="${CSS.escape(c)}"]`)?.remove());
    const remaining = document.querySelectorAll('#overviewResultList [data-overview-row]').length;
    if (remaining === 0) resetScanFlow('view-genel-bakis');
    updateOverviewSelection();
    const feedbackBtn = remaining === 0 ? scanBtn : cleanBtn;

    const { moved, freed, failed, issues, notes } = readCleanReport(res.data || {});
    if (failed > 0 || moved === 0) {
      showResultMotion(feedbackBtn, false,
        withNotes(failed > 0
          ? `${moved} öğe ${doneText(mode)}, ${failed} öğe ${failText(mode)}. İlk sorun: ${issues[0] || 'bilinmiyor'}`
          : `Hiçbir öğe ${failText(mode)}.`, notes));
    } else {
      setOverviewHero({
        quote: `"Harika! ${formatBytes(freed)} ${doneText(mode)}.${trashSpaceNote(mode)}"`,
        subtitle: 'Temizlik bitti. Yeniden kontrol etmek için Hızlı Tarama\'yı kullanabilirsiniz.',
      });
      const heroTitle = document.querySelector('#view-genel-bakis h1');
      if (heroTitle) MacCareMotion.applyStampEffect(heroTitle, 'TEMİZLENDİ');
      showResultMotion(feedbackBtn, true, withNotes(`Temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) ${doneText(mode)}.${trashSpaceNote(mode)}`, notes), { metrics: { items: moved, bytes: freed } });
    }
    if (moved > 0) {
      initStatistics();
      if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
    }
  }

  /** `[data-goto-trash]` düğmeleri (Genel Bakış, Disk Haritası) Çöp Sepeti kartına götürür. */
  function initTrashShortcuts() {
    document.querySelectorAll('[data-goto-trash]').forEach((button) => {
      button.addEventListener('click', () => {
        switchView('hizli-temizlik');
        // Görünüm geçişi sürerken kart henüz görünür değil: geçiş bitince kaydır.
        setTimeout(() => {
          const card = document.getElementById('trashCard');
          if (card) card.scrollIntoView({ behavior: cachedReduceMotion ? 'auto' : 'smooth', block: 'start' });
        }, 320);
      });
    });
  }

  function initOverviewControls() {
    const guarded = (fn) => async (event) => {
      if (overviewBusy) return;
      await fn(event);
    };
    const guardedScan = (deep) => guarded(async () => {
      setOverviewBusy(true);
      try {
        await runOverviewScan(deep);
      } finally {
        setOverviewBusy(false);
      }
    });
    document.getElementById('quickScanBtn')?.addEventListener('click', guardedScan(false));
    document.getElementById('deepScanBtn')?.addEventListener('click', guardedScan(true));
    document.getElementById('overviewRescanBtn')?.addEventListener('click', guarded(() => resetScanFlow('view-genel-bakis')));
    refreshOverviewSelectAll = bindSelectAll('overviewSelectAllBtn', overviewSelectableBoxes, overviewAllBoxes);
    bindRowSelect(document.getElementById('overviewResultList'), '[data-overview-row]', 'input[data-category]');
    const cleanBtn = document.getElementById('cleanBtn');
    cleanBtn?.addEventListener('click', guarded(() => runOverviewClean(cleanBtn)));

    // Tarayıcı verisi yalnız kendi ekranında taranır/temizlenir.
    document.getElementById('goBrowserCleanBtn')?.addEventListener('click', () => switchView('tarayici-temizligi'));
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
    // `notes`: dosya hatası olmayan bildirimler (ör. istatistik kaydedilemedi); `failed`e girmez.
    const notes = Array.isArray(report.notes) ? report.notes : [];
    return { moved, freed, failed, issues, notes };
  }

  /**
   * Tarama sorunları ("locked: izin yok…", okunamayan kök) sessizce "0 B" olmaz: ilk üç
   * satır yazılır, kalanı sayılır (Fotoğraflar'daki `#photosNotice` kalıbı).
   */
  function renderScanNotice(id, issues) {
    const notice = document.getElementById(id);
    if (!notice) return;
    const list = Array.isArray(issues) ? issues : [];
    const lines = list.slice(0, 3);
    if (list.length > 3) lines.push(`… ve ${list.length - 3} ayrıntı daha.`);
    notice.replaceChildren(...lines.map((line) => Object.assign(document.createElement('span'), { textContent: line })));
    notice.hidden = lines.length === 0;
  }

  /** Dosya hatası olmayan bildirimleri sonuç cümlesinin yanına ekler. */
  function withNotes(message, notes) {
    return Array.isArray(notes) && notes.length ? `${message} ${notes.join(' ')}` : message;
  }

  /**
   * EKRAN 2: Hızlı Temizlik — "Taramayı Başlat" → kategori kartları → Çöp Sepeti.
   * perform_quick_clean yalnız seçili kategorileri tüketir; seçilmeyenler temizlenebilir kalır.
   */
  const QC_CARDS = [
    { category: 'Caches', card: 'qcCardCaches', check: 'qcCheckCaches', size: 'qcCacheSize', count: 'qcCacheCount', title: 'Uygulama önbellekleri' },
    { category: 'Logs', card: 'qcCardLogs', check: 'qcCheckLogs', size: 'qcLogsSize', count: 'qcLogsCount', title: 'Günlük dosyaları' },
    { category: 'Development', card: 'qcCardDev', check: 'qcCheckDev', size: 'qcDevSize', count: 'qcDevCount', title: 'Geliştirme artıkları' },
  ];
  let qcBusy = false;

  /** Temizlenebilir (görünür ve öğesi olan) kategori kartları. */
  function qcLiveCards() {
    return QC_CARDS.filter((c) => {
      const card = document.getElementById(c.card);
      const box = document.getElementById(c.check);
      return card && !card.hidden && box && !box.dataset.empty;
    });
  }

  function qcSelectedCategories() {
    return qcLiveCards().filter((c) => document.getElementById(c.check).checked).map((c) => c.category);
  }

  // Toplu seçim: yalnız dolu, görünür ve etkin kategori kutuları (boş kategori seçilmez).
  function qcSelectableBoxes() {
    return qcLiveCards().map((c) => document.getElementById(c.check)).filter((box) => !box.disabled);
  }
  let refreshQcSelectAll = () => {};

  function updateQcSelection() {
    refreshQcSelectAll();
    const cleanBtn = document.getElementById('qcCleanBtn');
    if (cleanBtn) cleanBtn.disabled = qcBusy || qcSelectedCategories().length === 0;
  }

  function setQcBusy(busy) {
    qcBusy = busy;
    ['qcScanBtn', 'qcRescanBtn'].forEach((id) => {
      const el = document.getElementById(id);
      if (el) el.disabled = busy;
    });
    QC_CARDS.forEach((c) => {
      const box = document.getElementById(c.check);
      if (box) box.disabled = busy || !!box.dataset.empty;
    });
    updateQcSelection();
  }

  function renderQcResults(scan) {
    renderScanNotice('qcNotice', scan.issues);
    qcCategoryTotals = new Map((scan.categories || []).map((c) => [c.category, { count: c.itemCount ?? 0, bytes: Number(c.totalBytes) || 0 }]));
    const byCategory = {};
    (scan.categories || []).forEach((c) => { byCategory[c.category] = c; });
    QC_CARDS.forEach((c) => {
      const data = byCategory[c.category] || { itemCount: 0, totalBytes: 0 };
      const count = data.itemCount ?? 0;
      const card = document.getElementById(c.card);
      const box = document.getElementById(c.check);
      if (card) card.hidden = false;
      if (box) {
        // Boş kategori seçilemez; dolu kategoriler varsayılan olarak seçili gelir.
        if (count === 0) box.dataset.empty = '1';
        else delete box.dataset.empty;
        box.checked = count > 0;
        box.disabled = count === 0;
      }
      const sizeEl = document.getElementById(c.size);
      if (sizeEl) sizeEl.textContent = formatBytes(data.totalBytes ?? 0);
      const countEl = document.getElementById(c.count);
      if (countEl) countEl.textContent = count ? `${count.toLocaleString('tr-TR')} öğe bulundu` : 'Temizlenecek öğe yok';
    });
    // Her kartın dosyaları (Genel Bakış'taki gibi): liste ilk açılışta kurulur, tümü gösterilir.
    const itemsByCategory = new Map();
    (scan.items || []).forEach((item) => {
      if (!itemsByCategory.has(item.category)) itemsByCategory.set(item.category, []);
      itemsByCategory.get(item.category).push(item);
    });
    QC_CARDS.forEach((c) => {
      const card = document.getElementById(c.card);
      if (!card) return;
      card.querySelector('details[data-qc-files]')?.remove();
      const items = itemsByCategory.get(c.category) || [];
      if (items.length === 0) return;
      const details = document.createElement('details');
      details.className = 'mt-1';
      details.dataset.qcFiles = c.category;
      details.innerHTML = `<summary class="maccare-target cursor-pointer py-1.5 font-label-md text-label-md uppercase text-secondary">Dosyaları gör (${items.length.toLocaleString('tr-TR')})</summary>`;
      details.addEventListener('toggle', () => {
        if (!details.open || details.dataset.built) return;
        details.dataset.built = '1';
        details.insertAdjacentHTML('beforeend', overviewItemListHtml(items));
      });
      card.appendChild(details);
    });
    const dev = byCategory.Development;
    const devInfoCard = document.getElementById('qcDevInfoCard');
    if (devInfoCard) {
      devInfoCard.hidden = !dev || !dev.itemCount;
      const desc = document.getElementById('qcDevDescText');
      if (desc && dev) desc.textContent = `Geliştirme ortamında ${dev.itemCount} öğe (${formatBytes(dev.totalBytes)}) tespit edildi. Xcode DerivedData ve derleme önbelleklerini kapsar.`;
    }
    const status = document.getElementById('qcScanStatusText');
    if (status) status.textContent = `${(scan.totalItems ?? 0).toLocaleString('tr-TR')} öğe · ${formatBytes(scan.totalBytes ?? 0)}`;
    updateQcSelection();
  }

  function initQuickCleanControls() {
    const scanBtn = document.getElementById('qcScanBtn');
    const cleanBtn = document.getElementById('qcCleanBtn');
    const trashMeasureBtn = document.getElementById('trashMeasureBtn');
    const trashOpenBtn = document.getElementById('trashOpenBtn');
    const trashDisplay = document.getElementById('trashSizeDisplay');
    // Son ölçülen Çöp boyutu (bilinmiyorsa null): "Boşalt" onayı neyin gideceğini söyler.
    let trashKnownBytes = null;

    if (trashMeasureBtn) {
      trashMeasureBtn.addEventListener('click', async () => {
        trashMeasureBtn.disabled = true;
        MacCareMotion.setButtonBusy(trashMeasureBtn, true, 'Ölçülüyor…');

        const res = await invokeWithPermission('get_trash_size');
        trashMeasureBtn.disabled = false;
        MacCareMotion.setButtonBusy(trashMeasureBtn, false);

        if (res === null) {
          showPermissionDeclined(trashMeasureBtn, 'Çöp Sepeti ölçümü');
          return;
        }
        if (!res.ok) {
          showInvokeError(trashMeasureBtn, res);
          return;
        }

        const bytes = res.data?.bytes ?? 0;
        trashKnownBytes = bytes;
        if (trashDisplay) {
          trashDisplay.innerHTML = `${formatBytes(bytes)}`;
        }
        showResultMotion(trashMeasureBtn, true, `Çöp Sepeti hacmi: ${formatBytes(bytes)}`);
      });
    }

    if (trashOpenBtn) {
      trashOpenBtn.addEventListener('click', async () => {
        trashOpenBtn.disabled = true;
        MacCareMotion.setButtonBusy(trashOpenBtn, true, 'Açılıyor…');

        const res = await invokeTauriDetailed('open_in_finder', { path: '~/.Trash' });
        trashOpenBtn.disabled = false;
        MacCareMotion.setButtonBusy(trashOpenBtn, false);

        if (res.ok && res.data?.ok) {
          // Finder'da aç: radar halka atımı + buton geri bildirimi
          MacCareMotion.applyOperationMotion('open_in_finder', trashOpenBtn);
          showResultMotion(trashOpenBtn, true, "Çöp Sepeti Finder'da açıldı ✓");
        } else if (!res.ok && res.reason === 'backend') {
          showInvokeError(trashOpenBtn, res);
        } else if (!res.ok) {
          showResultMotion(trashOpenBtn, false, 'Bu eylem yalnız MacCare penceresinde çalışır');
        } else {
          showResultMotion(trashOpenBtn, false, 'Finder açılamadı');
        }
      });
    }

    // Çöp'ü boşalt: Çöp Sepeti biçimi anlamsız (allowTrash: false); FDA ister.
    const trashEmptyBtn = document.getElementById('trashEmptyBtn');
    trashEmptyBtn?.addEventListener('click', async () => {
      const confirmed = await showConfirmModal({
        title: 'Çöp Sepeti boşaltılsın mı?',
        description: trashKnownBytes === null
          ? 'Çöp Sepeti\'ndeki tüm öğeler silinecek (boyut ölçülmedi); Çöp Sepeti klasörünün kendisi kalır.'
          : `Çöp Sepeti\'ndeki tüm öğeler (${formatBytes(trashKnownBytes)}) silinecek; Çöp Sepeti klasörünün kendisi kalır.`,
        disposal: true,
        allowTrash: false,
        irreversibleText: 'Bu işlem geri alınamaz. Öğeler kalıcı olarak silinir.',
      });
      if (!confirmed) return;
      const mode = confirmed;
      trashEmptyBtn.disabled = true;
      MacCareMotion.setButtonBusy(trashEmptyBtn, true, busyText(mode));
      const res = await invokeWithPermission('empty_trash', { secure: mode === 'SecureDelete' });
      trashKnownBytes = null;
      trashEmptyBtn.disabled = false;
      MacCareMotion.setButtonBusy(trashEmptyBtn, false);
      if (res === null) {
        showPermissionDeclined(trashEmptyBtn, 'Çöp Sepeti boşaltma');
        return;
      }
      if (!res.ok) {
        showInvokeError(trashEmptyBtn, res);
        return;
      }
      const report = res.data || {};
      const issues = Array.isArray(report.issues) ? report.issues : [];
      const notes = Array.isArray(report.notes) ? report.notes : [];
      const removed = report.removedCount ?? 0;
      const freed = report.freedBytes ?? 0;
      if (issues.length) {
        // Kalan boyut bilinmiyor: yeniden ölçülene kadar '—'.
        if (trashDisplay) trashDisplay.textContent = '—';
        showResultMotion(trashEmptyBtn, false, withNotes(`${removed} öğe ${doneText(mode)}, ${issues.length} öğe ${failText(mode)}. İlk sorun: ${issues[0]}`, notes));
      } else {
        if (trashDisplay) trashDisplay.textContent = formatBytes(0);
        showResultMotion(trashEmptyBtn, true, withNotes(`Çöp Sepeti boşaltıldı: ${removed} öğe · ${formatBytes(freed)} ${doneText(mode)}.`, notes), { metrics: { items: removed, bytes: freed } });
      }
    });

    // Sistem konumları (Görev 8 sözleşmesi): öğe `{rel, dev, ino}`; `rel` sistem
    // köklerinde `<satıcı>/<öğe>`. `unlistedFolders`: uygulamanın okuyamadığı
    // satıcı klasörleri (seçilemez, ama `bytes` toplamına dahil). `truncatedCount`:
    // 5000 öğe sınırından sonra listelenmeyenler. Temizlik yalnız son taramadaki
    // öğeleri kabul eder; raporun `attempted` öğeleri taramadan düşer.
    let systemRoots = [];
    const systemList = document.getElementById('systemRootsList');
    const systemScanBtn = document.getElementById('systemRootsScanBtn');
    // İşlem sürerken (parola istemi + öğe başına yardımcı çağrısı) ölçme ve diğer
    // "Temizle" düğmeleri kapalı: aynı anda iki yetki/işlem açılmaz.
    const setSystemBusy = (busy) => {
      if (systemScanBtn) systemScanBtn.disabled = busy;
      systemList?.querySelectorAll('[data-system-root-index]').forEach((btn) => {
        const row = systemRoots[Number(btn.dataset.systemRootIndex)];
        btn.disabled = busy || !row || row.needsAdmin || !row.items.length;
      });
      systemList?.querySelectorAll('[data-system-permission]').forEach((btn) => { btn.disabled = busy; });
    };
    const systemRowNote = (row) => {
      const notes = [];
      if (row.truncatedCount) notes.push(`+${row.truncatedCount} öğe daha listelenmedi (5000 öğe sınırı); yeniden ölçünce görünür`);
      if (row.unlistedFolders) notes.push(`${row.unlistedFolders} klasör okunamadı; içerikleri seçilemez ama toplam boyuta dahildir`);
      if (row.issue && !row.needsAdmin) notes.push(row.issue);
      return notes.map((note) => ` · ${escapeHtml(note)}`).join('');
    };
    const renderSystemRoots = () => {
      if (!systemList) return;
      systemList.innerHTML = systemRoots.map((row, index) => {
        // K9: yönetici izni eksik satır temizlenemez; düğmesi doğrudan izin penceresini açar.
        const size = row.needsAdmin
          ? '<span class="px-2 py-0.5 rounded-full bg-tertiary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">Yönetici izni gerekli</span>'
          : `<span class="font-bold">${escapeHtml(formatBytes(row.bytes ?? 0))}</span>`;
        const action = row.needsAdmin
          ? `<button type="button" data-system-permission aria-label="İzin iste: ${escapeAttr(row.title)} için yönetici izni" class="maccare-disableable px-4 py-2 rounded-xl bg-primary-container text-on-surface font-label-md uppercase font-bold border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] cursor-pointer">İzin iste</button>`
          : `<button type="button" data-system-root-index="${index}"${row.items.length ? '' : ' disabled'} aria-label="${escapeAttr(row.title)} konumunu onaydan sonra temizle" class="maccare-disableable px-4 py-2 rounded-xl bg-error text-on-primary font-label-md uppercase font-bold border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] cursor-pointer">Temizle</button>`;
        return `<li class="flex items-center justify-between gap-3 p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20">
          <div class="min-w-0"><span class="font-bold text-on-surface">${escapeHtml(row.title)}</span>
          <span class="block text-body-sm text-on-surface-variant">${escapeHtml(row.path)} · ${row.items.length} öğe${systemRowNote(row)}</span></div>
          <div class="flex items-center gap-3 shrink-0">${size}
          ${action}</div>
        </li>`;
      }).join('');
    };
    const measureSystemRoots = async () => {
      setSystemBusy(true);
      MacCareMotion.setButtonBusy(systemScanBtn, true, 'Ölçülüyor…');
      const res = await invokeTauriDetailed('scan_system_roots');
      MacCareMotion.setButtonBusy(systemScanBtn, false);
      if (res.ok) {
        systemRoots = Array.isArray(res.data) ? res.data : [];
        renderSystemRoots();
      }
      setSystemBusy(false);
      if (!res.ok) {
        showInvokeError(systemScanBtn, res);
        return null;
      }
      return systemRoots;
    };
    // Yönetici izni eksikse hata yerine izin penceresi; izin gelince ölçüm bir kez yinelenir.
    const grantAndRemeasure = async () => {
      if (await requestPermission('helper')) await measureSystemRoots();
    };
    systemScanBtn?.addEventListener('click', async () => {
      const rows = await measureSystemRoots();
      if (rows && rows.some((row) => row.needsAdmin)) await grantAndRemeasure();
    });
    systemList?.addEventListener('click', async (event) => {
      const permission = event.target.closest('[data-system-permission]');
      if (permission) {
        if (!permission.disabled) await grantAndRemeasure();
        return;
      }
      const button = event.target.closest('[data-system-root-index]');
      const row = button && systemRoots[Number(button.dataset.systemRootIndex)];
      if (!row || button.disabled) return;
      // Onay penceresinde TÜM öğeler (#modalDetails kaydırılabilir: max-h-40 overflow-y-auto).
      const details = row.items.map((item) => item.rel);
      if (row.truncatedCount) details.push(`+${row.truncatedCount} öğe daha listelenmedi ve silinmeyecek`);
      const confirmed = await showConfirmModal({
        title: `${row.title} temizlensin mi?`,
        description: `${row.items.length} öğe yönetici yardımcısıyla silinecek. Parola ya da Touch ID istenir. Uzun süren işlemde parola yeniden istenebilir; süre dolarsa bir öğe kısmen silinmiş kalabilir.`,
        details,
        disposal: true,
        allowTrash: false,
      });
      if (!confirmed) return;
      const mode = confirmed;
      setSystemBusy(true);
      MacCareMotion.setButtonBusy(button, true, busyText(mode));
      const res = await invokeWithPermission('clean_system_root', { root: row.root, items: row.items, mode });
      MacCareMotion.setButtonBusy(button, false);
      if (res === null) {
        setSystemBusy(false);
        showPermissionDeclined(button, 'Sistem konumu temizliği');
        return;
      }
      if (!res.ok) {
        setSystemBusy(false);
        showInvokeError(button, res);
        return;
      }
      // Yalnız yardımcıya gönderilip sonuç alan öğeler (`attempted`) sunucu
      // taramasından düştü; durma/iptal yüzünden gönderilmeyenler satırda kalır.
      const report = res.data || {};
      const attempted = Array.isArray(report.attempted) ? report.attempted : [];
      const sameItem = (a, b) => a.rel === b.rel && a.dev === b.dev && a.ino === b.ino;
      row.items = row.items.filter((item) => !attempted.some((done) => sameItem(done, item)));
      const { moved, freed, failed, issues, notes } = readCleanReport(report);
      row.bytes = Math.max(0, (row.bytes ?? 0) - freed);
      renderSystemRoots();
      setSystemBusy(false);
      const skipped = report.skippedCount ?? 0;
      // Yeniden çizimde düğme değişti: sonuç bandı aynı satırın yeni düğmesinde ya da ölçme düğmesinde.
      const anchor = systemList.querySelector(`[data-system-root-index="${systemRoots.indexOf(row)}"]`) || systemScanBtn;
      if (failed > 0 || skipped > 0 || moved === 0) {
        const parts = [`${moved} öğe ${doneText(mode)}`];
        if (failed) parts.push(`${failed} öğe ${failText(mode)}`);
        if (skipped) parts.push(`${skipped} öğe atlandı (işlem durdu; satırda kalır, yeniden denenebilir)`);
        showResultMotion(anchor, false, withNotes(`${parts.join(', ')}. İlk sorun: ${issues[0] || 'bilinmiyor'}`, notes));
      } else {
        showResultMotion(anchor, true, withNotes(`${moved} öğe · ${formatBytes(freed)} ${doneText(mode)}.`, notes), { metrics: { items: moved, bytes: freed } });
      }
    });

    QC_CARDS.forEach((c) => {
      document.getElementById(c.check)?.addEventListener('change', updateQcSelection);
      bindRowSelect(document.getElementById(c.card), `#${c.card}`, `#${c.check}`);
    });
    refreshQcSelectAll = bindSelectAll('qcSelectAllBtn', qcSelectableBoxes);

    scanBtn?.addEventListener('click', async () => {
      if (qcBusy) return;
      setQcBusy(true);
      try {
        const res = await runScanFlow('view-hizli-temizlik', () => invokeTauriDetailed('start_quick_scan'));
        if (!res || !res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }
        const scan = res.data || {};
        qcScanStateId = scan.stateId;
        renderQcResults(scan);
        const heroTitle = document.querySelector('#view-hizli-temizlik h1');
        if (heroTitle) MacCareMotion.applyStampEffect(heroTitle, 'TARAMA TAMAM');
      } finally {
        setQcBusy(false);
      }
    });

    document.getElementById('qcRescanBtn')?.addEventListener('click', () => {
      if (!qcBusy) resetScanFlow('view-hizli-temizlik');
    });

    cleanBtn?.addEventListener('click', async () => {
      if (qcBusy) return;
      const selected = qcSelectedCategories();
      if (selected.length === 0) return;
      const titleOf = (category) => QC_CARDS.find((c) => c.category === category)?.title ?? category;
      const summary = confirmDetails(selected, qcCategoryTotals, titleOf);
      const confirmed = await showConfirmModal({
        title: 'Seçilen kategoriler temizlensin mi?',
        description: `Seçili ${selected.length} kategori (${summary.items.toLocaleString('tr-TR')} öğe, ${formatBytes(summary.bytes)}) temizlenecek.`,
        details: summary.lines,
        confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
        cancelText: 'Vazgeç',
        disposal: true
      });
      if (!confirmed) return;
      const mode = confirmed;

      MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
      setQcBusy(true);
      let res;
      try {
        res = await invokeTauriDetailed('perform_quick_clean', { categories: selected, mode, stateId: qcScanStateId });
      } finally {
        MacCareMotion.setButtonBusy(cleanBtn, false);
        setQcBusy(false);
      }

      if (!res.ok) {
        // İzin hatası: backend tarama durumunu korur → sonuçlar yerinde kalır.
        // Durum yoksa ya da Genel Bakış yeniden taradıysa boş duruma dön.
        if (isScanGone(res)) {
          resetScanFlow('view-hizli-temizlik');
          showInvokeError(scanBtn, res);
          return;
        }
        showInvokeError(cleanBtn, res);
        return;
      }

      // Seçilen kategoriler tüketildi: kartları gizle, kalanlar temizlenebilir kalır.
      QC_CARDS.filter((c) => selected.includes(c.category)).forEach((c) => {
        const card = document.getElementById(c.card);
        if (card) card.hidden = true;
      });
      if (selected.includes('Development')) {
        const devInfoCard = document.getElementById('qcDevInfoCard');
        if (devInfoCard) devInfoCard.hidden = true;
      }
      const remaining = qcLiveCards().length;
      if (remaining === 0) resetScanFlow('view-hizli-temizlik');
      updateQcSelection();
      const feedbackBtn = remaining === 0 ? scanBtn : cleanBtn;

      const { moved, freed, failed, issues, notes } = readCleanReport(res.data || {});
      if (failed > 0 || moved === 0) {
        showResultMotion(feedbackBtn, false, withNotes(failed > 0
          ? `${moved} öğe ${doneText(mode)}, ${failed} öğe ${failText(mode)}. İlk sorun: ${issues[0] || 'bilinmiyor'}`
          : `Hiçbir öğe ${failText(mode)}.`, notes));
      } else {
        showResultMotion(feedbackBtn, true, withNotes(`Hızlı temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) ${doneText(mode)}.${trashSpaceNote(mode)}`, notes), { metrics: { items: moved, bytes: freed } });
      }
      if (moved > 0) {
        initStatistics();
        if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
      }
    });
  }

  /**
   * EKRAN 3: Tarayıcı Temizliği interactive controls (view-tarayici-temizligi)
   */
  let lastScannedBrowserEntries = [];
  // Ekran-yerel görünürlük filtreleri (W2-6): tarama/temizlik sözleşmelerine dokunmaz
  let activeBrowserFilter = 'all'; // 'all' | 'Safari' | 'Chrome' | 'Firefox'
  let activeBrowserCategory = null; // null | kartlardaki data-category değerleri

  /** Kartta okunan satır etiketi: onay penceresi aynı adı kullanır (genel kategori adı yok). */
  function browserRowLabel(browser, category) {
    const box = document.querySelector(`input[type="checkbox"][data-browser="${browser}"][data-category="${category}"]`);
    return box?.closest('label')?.querySelector('span')?.textContent.trim() || category;
  }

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
      updateBrowserSelection();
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

    let browserBusy = false;
    const browserBoxes = () => Array.from(document.querySelectorAll('#view-tarayici-temizligi input[type="checkbox"][data-browser][data-category]'));

    // Toplu seçim yalnız temizleme kutuları (önbellek, geçmiş): çerez kutusu, kilitli (açık
    // tarayıcı), boş ve filtreyle gizlenen satırlar dışarıda kalır. Yer imleriyle aynı dosyada olan
    // Firefox geçmişi (`places.sqlite`) toplu seçime girmez: yer imi kaybı yalnız elle seçilir.
    function browserSelectableBoxes() {
      return browserBoxes().filter((cb) => ['Cache', 'History'].includes(cb.dataset.category)
        && cb.dataset.bookmarks !== '1'
        && !cb.disabled && cb.dataset.locked !== '1' && !cb.closest('.hidden'));
    }
    const refreshBrowserSelectAll = bindSelectAll('browserSelectAllBtn', browserSelectableBoxes);

    function updateBrowserSelection() {
      refreshBrowserSelectAll();
      if (cleanBtn) cleanBtn.disabled = browserBusy || !browserBoxes().some((cb) => cb.checked);
    }

    function setBrowserBusy(busy) {
      browserBusy = busy;
      [scanBtn, document.getElementById('browserRescanBtn')].forEach((el) => { if (el) el.disabled = busy; });
      browserBoxes().forEach((cb) => { cb.disabled = busy || cb.dataset.empty === '1'; });
      updateBrowserSelection();
    }

    /** Tarama sonucunu kartlara yazar (tarama ve temizlik sonrası tazeleme ortak). */
    function renderBrowserResults(entries) {
      lastScannedBrowserEntries = entries;
      const totals = { Safari: { bytes: 0, count: 0 }, Chrome: { bytes: 0, count: 0 }, Firefox: { bytes: 0, count: 0 } };
      const categoryMap = {};
      entries.forEach((e) => {
        const size = e.sizeBytes ?? e.size_bytes ?? 0;
        if (totals[e.browser]) {
          totals[e.browser].bytes += size;
          totals[e.browser].count += 1;
        }
        const key = `${e.browser}:${e.category}`;
        if (!categoryMap[key]) categoryMap[key] = { bytes: 0, count: 0, locked: false };
        categoryMap[key].bytes += size;
        categoryMap[key].count += 1;
        if (e.lockedHint ?? e.locked_hint) categoryMap[key].locked = true;
      });
      [['safariTotalBadge', 'Safari'], ['chromeTotalBadge', 'Chrome'], ['firefoxTotalBadge', 'Firefox']].forEach(([id, b]) => {
        const badge = document.getElementById(id);
        if (badge) badge.textContent = `${formatBytes(totals[b].bytes)} (${totals[b].count} dosya)`;
      });
      document.querySelectorAll('.browser-size-label').forEach((el) => {
        const data = categoryMap[`${el.getAttribute('data-browser')}:${el.getAttribute('data-category')}`];
        el.textContent = data ? `${formatBytes(data.bytes)} (${data.count})` : '0 B';
      });
      document.querySelectorAll('.browser-locked-badge').forEach((el) => {
        const data = categoryMap[`${el.getAttribute('data-browser')}:${el.getAttribute('data-category')}`];
        el.classList.toggle('hidden', !(data && data.locked));
      });
      // Boş kategori seçilemez; açık tarayıcının kilitli dosyaları varsayılan olarak seçilmez.
      browserBoxes().forEach((cb) => {
        const data = categoryMap[`${cb.getAttribute('data-browser')}:${cb.getAttribute('data-category')}`];
        cb.dataset.empty = data ? '0' : '1';
        cb.dataset.locked = data && data.locked ? '1' : '0';
        cb.disabled = browserBusy || !data;
        if (!data || data.locked) cb.checked = false;
      });
      const totalBytes = entries.reduce((acc, e) => acc + (e.sizeBytes ?? e.size_bytes ?? 0), 0);
      const summary = document.getElementById('browserScanSummary');
      if (summary) {
        summary.textContent = entries.length === 0
          ? 'Temizlenecek tarayıcı verisi bulunamadı: tarayıcı kurulu olmayabilir ya da veri zaten temiz. Başka bir yeri incelemek için Disk Haritası\'nı kullanabilirsiniz.'
          : `${entries.length.toLocaleString('tr-TR')} dosya · ${formatBytes(totalBytes)}`;
      }
      updateBrowserSelection();
    }

    browserBoxes().forEach((cb) => cb.addEventListener('change', updateBrowserSelection));
    // Satırlar zaten <label>: dokunuş yereldir; yardımcı Enter tuşunu ekler.
    bindRowSelect(document.getElementById('view-tarayici-temizligi'), 'label', 'input[data-browser][data-category]');

    scanBtn?.addEventListener('click', async () => {
      if (browserBusy) return;
      setBrowserBusy(true);
      try {
        const res = await runScanFlow('view-tarayici-temizligi', () => invokeTauriDetailed('scan_browser'));
        if (!res || !res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }
        renderBrowserResults(Array.isArray(res.data?.entries) ? res.data.entries : []);
        renderScanNotice('browserNotice', res.data?.issues);
        const browserHeroTitle = document.querySelector('#view-tarayici-temizligi h1');
        if (browserHeroTitle) MacCareMotion.applyStampEffect(browserHeroTitle, 'İNCELENDİ');
      } finally {
        setBrowserBusy(false);
      }
    });

    document.getElementById('browserRescanBtn')?.addEventListener('click', () => {
      if (!browserBusy) resetScanFlow('view-tarayici-temizligi');
    });

    cleanBtn?.addEventListener('click', async () => {
      if (browserBusy) return;
      const selectedFilters = browserBoxes()
        .filter((cb) => cb.checked)
        .map((cb) => ({ browser: cb.getAttribute('data-browser'), category: cb.getAttribute('data-category') }));
      if (selectedFilters.length === 0) return;
      // Seçim, ekranda gösterilen son taramanın dosyalarıdır (onay modal'ından önce kurulur).
      const selection = lastScannedBrowserEntries
        .filter((entry) => selectedFilters.some((f) => f.browser === entry.browser && f.category === entry.category))
        .map((entry) => ({ browser: entry.browser, profile: entry.profile, category: entry.category, path: entry.path }));
      if (selection.length === 0) {
        showResultMotion(cleanBtn, false, 'Seçilen kategorilerde taşınacak dosya bulunamadı.');
        return;
      }

      let warningText = null;
      const bookmarkWarning = selectedFilters.some((f) => f.browser === 'Firefox' && f.category === 'History')
        ? 'Uyarı: Firefox geçmişi ve yer imleri aynı dosyada tutulur; yer imleriniz de bu işlemle birlikte gider.'
        : null;
      if (selectedFilters.some((f) => f.category === 'Cookies')) {
        const prefsRes = await invokeTauriDetailed('get_preferences');
        if (prefsRes.ok && prefsRes.data) {
          const list = prefsRes.data.protectedCookieDomains ?? prefsRes.data.protected_cookie_domains ?? [];
          const protectedCount = Array.isArray(list) ? list.length : 0;
          warningText = `Uyarı: çerez temizliği seçilen tarayıcının TÜM çerez dosyasını kapsar; koruma listeniz ${protectedCount} etki alanı varsa bu işlemde uygulanamaz.`;
        } else {
          // Koruma listesi okunamadı: sayı uydurmak yerine kapsam uyarısı verilir.
          warningText = 'Uyarı: çerez temizliği seçilen tarayıcının TÜM çerez dosyasını kapsar; koruma listesi okunamadığı için bu işlemde uygulanamaz.';
        }
      }

      const confirmed = await showConfirmModal({
        title: 'Seçilen tarayıcı verileri temizlensin mi?',
        description: `Seçili tarayıcı verileri (${selection.length} dosya) temizlenecek. Tarayıcıyı kapatmanız önerilir.`,
        warningText: [warningText, bookmarkWarning].filter(Boolean).join(' ') || null,
        // Onay, gerçekten taşınacak dosyaları tarayıcı/kategori bazında sayar.
        details: Object.values(selection.reduce((groups, item) => {
          const key = `${item.browser} · ${browserRowLabel(item.browser, item.category)}`;
          const entry = lastScannedBrowserEntries.find((e) => e.path === item.path);
          groups[key] = groups[key] || { key, count: 0, bytes: 0 };
          groups[key].count += 1;
          groups[key].bytes += entry ? (entry.sizeBytes ?? entry.size_bytes ?? 0) : 0;
          return groups;
        }, {})).map((g) => `${g.key}: ${g.count} dosya (${formatBytes(g.bytes)})`),
        confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
        cancelText: 'Vazgeç',
        disposal: true
      });
      if (!confirmed) return;
      const mode = confirmed;

      MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
      setBrowserBusy(true);
      let res;
      try {
        res = await invokeTauriDetailed('clean_browser', { selection, mode });
      } finally {
        MacCareMotion.setButtonBusy(cleanBtn, false);
        setBrowserBusy(false);
      }

      if (!res.ok) {
        // Ön kontrol hatası (ör. Tam Disk Erişimi): hiçbir şey taşınmadı, sonuçlar yerinde kalır.
        showInvokeError(cleanBtn, res);
        return;
      }

      // Raporun failedCount/issues alanları dürüstçe yansıtılır.
      const { moved, freed, failed, issues, notes } = readCleanReport(res.data || {});
      const firstIssue = issues[0] || 'bilinmiyor';
      if (failed > 0 && moved === 0) {
        showResultMotion(cleanBtn, false, withNotes(`Hiçbir öğe ${failText(mode)} (${failed} başarısız). İlk sorun: ${firstIssue}`, notes));
      } else if (failed > 0) {
        MacCareMotion.showInlineAlert(cleanBtn, withNotes(`${moved} öğe ${doneText(mode)}, ${failed} öğe ${failText(mode)}. İlk sorun: ${firstIssue}`, notes), 'warning', 6000);
      } else if (moved === 0) {
        showResultMotion(cleanBtn, false, withNotes(`Hiçbir öğe ${failText(mode)}.`, notes));
      } else {
        showResultMotion(cleanBtn, true, withNotes(`Tarayıcı temizliği tamamlandı: ${moved} öğe (${formatBytes(freed)}) ${doneText(mode)}.`, notes), { metrics: { items: moved, bytes: freed } });
      }

      // Tarayıcı taraması durumsuzdur: sonuçlar görünür kalır ve sessizce tazelenir.
      const postScanRes = await invokeTauriDetailed('scan_browser');
      if (postScanRes.ok && Array.isArray(postScanRes.data?.entries)) {
        renderBrowserResults(postScanRes.data.entries);
        renderScanNotice('browserNotice', postScanRes.data.issues);
      }
      if (moved > 0) {
        initStatistics();
        if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
      }
    });
  }

  /**
   * EKRAN 4: Çift Dosyalar — kapsam seç → "Kopyaları Bul" → grup kartları → Çöp Sepeti.
   * Tek durum (dupView) ve tek renderer (renderDupResults); kapsam çipleri taramayı başlatmaz.
   */
  const dupView = {
    stateId: null,
    groups: [],
    filter: 'all',
    sort: 'size',
    expanded: new Set(),
    folder: 'Downloads',
    busy: false,
    limit: 100,
  };
  const DUP_ARCHIVE = /\.(zip|rar|7z|tar|gz|bz2|xz|dmg|iso|pkg)$/i;
  // Backend `kind` İngilizce gelir (Document/Image/Audio/Video/Other); Türkçe karşılıklar da kabul edilir.
  const DUP_KIND = { Video: 'video', Image: 'image', Resim: 'image', Document: 'doc', Belge: 'doc', Audio: 'audio', Müzik: 'audio' };
  // tauri.conf.json assetProtocol kapsamı: yalnız bu klasörlerdeki görseller küçük resim olarak yüklenir.
  const DUP_THUMB_SCOPE = /^~\/(Downloads|Pictures|Desktop|Documents)(\/|$)/;

  function dupBaseName(path) {
    return typeof path === 'string' && path ? path.split('/').pop() : '';
  }

  function dupKindOf(file) {
    if (DUP_ARCHIVE.test(file.path)) return 'archive';
    return DUP_KIND[file.kind] || 'other';
  }

  function dupWasted(group) {
    return group.files.reduce((sum, f, i) => sum + (group.remove.has(i) ? f.sizeBytes : 0), 0);
  }

  /** Saklanan dışındaki her kopyanın toplamı: seçimden bağımsız, sabit sıralama/KPI için. */
  function dupPotential(group) {
    return group.files.reduce((sum, f, i) => sum + (i === group.keep ? 0 : f.sizeBytes), 0);
  }

  function dupInitGroups(groups) {
    return groups.map((g, index) => {
      const keep = g.keep ?? 0;
      return { index, files: g.files, keep, recommended: keep, included: true, remove: new Set(g.files.map((_, i) => i).filter((i) => i !== keep)) };
    });
  }

  function dupDate(seconds) {
    if (!seconds) return 'Tarih bilinmiyor';
    return new Date(seconds * 1000).toLocaleDateString('tr-TR', { day: 'numeric', month: 'short', year: 'numeric' });
  }

  function dupIconHtml(kind) {
    const icon = { video: 'movie', image: 'image', archive: 'folder_zip', doc: 'description', audio: 'music_note' }[kind] || 'draft';
    return `<span class="material-symbols-outlined w-12 h-12 shrink-0 grid place-items-center rounded-lg border-2 border-[#2C3442]" aria-hidden="true">${icon}</span>`;
  }

  function dupThumb(file) {
    const convert = window.__TAURI__?.core?.convertFileSrc;
    const kind = dupKindOf(file);
    if (kind === 'image' && typeof convert === 'function' && DUP_THUMB_SCOPE.test(file.displayFolder || '')) {
      return `<img data-dup-thumb="${kind}" src="${escapeAttr(convert(file.path))}" alt="" loading="lazy" class="w-12 h-12 shrink-0 rounded-lg object-cover border-2 border-[#2C3442]">`;
    }
    return dupIconHtml(kind);
  }

  const DUP_PAGE = 100;

  function dupVisibleGroups() {
    const sorters = {
      size: (a, b) => dupPotential(b) - dupPotential(a),
      copies: (a, b) => b.files.length - a.files.length,
      name: (a, b) => dupBaseName(a.files[0].path).localeCompare(dupBaseName(b.files[0].path), 'tr'),
    };
    return dupView.groups
      .filter((g) => dupView.filter === 'all' || dupKindOf(g.files[0]) === dupView.filter)
      .sort(sorters[dupView.sort] || sorters.size);
  }

  /** Temizliğe girecek seçimi tek yerde kurar (modal ve çağrı aynı yükü kullanır). */
  function dupSelection() {
    return dupView.groups
      .filter((g) => g.included && g.remove.size > 0)
      .map((g) => ({ groupIndex: g.index, keepIndex: g.keep, removeIndexes: [...g.remove].filter((i) => i !== g.keep) }))
      .filter((s) => s.removeIndexes.length > 0);
  }

  /** Listede görünmeyen ama temizliğe dahil grupların açıklaması ("" = hepsi görünür). */
  function dupHiddenIncludedNote() {
    const counts = (g) => g.included && g.remove.size > 0;
    const filteredOut = dupView.groups.filter((g) => counts(g) && dupView.filter !== 'all' && dupKindOf(g.files[0]) !== dupView.filter).length;
    const beyondLimit = dupVisibleGroups().slice(dupView.limit).filter(counts).length;
    const parts = [];
    if (filteredOut) parts.push(`${filteredOut} grup filtre dışında`);
    if (beyondLimit) parts.push(`${beyondLimit} grup listede görünmüyor`);
    return parts.length ? `${parts.join(', ')}, dahil` : '';
  }

  function renderDupResults() {
    const list = document.getElementById('dupGroupsList');
    if (!list) return;
    // Yeniden çizimde klavye odağı aynı kontrole döner.
    const active = document.activeElement;
    const focusKey = active && list.contains(active)
      ? ['data-toggle', 'data-include', 'data-keep', 'data-remove', 'data-reveal', 'data-more']
        .filter((a) => active.hasAttribute(a))
        .map((a) => `[${a}="${CSS.escape(active.getAttribute(a))}"]${active.dataset.group ? `[data-group="${CSS.escape(active.dataset.group)}"]` : ''}`)[0]
      : null;
    const found = dupView.groups.length > 0;
    // 0 grup: yalnız mesaj + "Yeniden Tara"; filtre, sıralama, seçim, özet ve yapışkan çubuk gizli.
    document.querySelectorAll('#view-cift-dosyalar [data-dup-when-found]').forEach((el) => { el.hidden = !found; });
    const dis = dupView.busy ? ' disabled' : '';

    const groups = dupVisibleGroups();
    if (!found) {
      list.innerHTML = '<p class="p-6 rounded-2xl border-2 border-[#2C3442] bg-surface-container-lowest font-body-md text-body-md text-on-surface">Kopya bulunamadı. Bu konumda aynı içerikli dosya yok.</p>';
    } else if (groups.length === 0) {
      list.innerHTML = '<p class="p-6 rounded-2xl border-2 border-[#2C3442]/20 bg-[#FFF8EC] font-body-md text-body-md text-on-surface-variant">Bu türde kopya grubu yok.</p>';
    } else {
      const shown = groups.slice(0, dupView.limit);
      const rest = groups.length - shown.length;
      list.innerHTML = shown.map((g) => {
        const open = dupView.expanded.has(g.index);
        const name = dupBaseName(g.files[0].path);
        const rows = g.files.map((f, i) => {
          const keep = i === g.keep;
          const removing = g.included && g.remove.has(i);
          const role = i === g.recommended ? 'En eski' : 'Kopya';
          const badge = `${role} · ${keep ? 'Saklanacak' : (removing ? 'Temizlenecek' : 'Dokunulmayacak')}`;
          const where = escapeAttr(f.displayFolder || f.path);
          const fileName = dupBaseName(f.path);
          const nameLine = fileName !== name ? `<span class="block truncate font-label-md text-label-md text-on-surface" title="${escapeAttr(f.path)}">${escapeHtml(fileName)}</span>` : '';
          return `<li class="flex flex-wrap items-center gap-3 p-3 rounded-xl border-2 ${keep ? 'border-[#2C3442] bg-[#FFF8EC]' : 'border-[#2C3442]/20'}">
            <label class="maccare-target flex items-center gap-2 cursor-pointer"><input type="radio" name="dupKeep${g.index}" data-group="${g.index}" data-keep="${i}" aria-label="${where} konumundaki kopyayı sakla" ${keep ? 'checked' : ''}${dis} class="w-6 h-6 shrink-0 accent-[#4ECDC4] cursor-pointer"> <span class="font-label-md text-label-md uppercase text-on-surface" aria-hidden="true">Bunu sakla</span></label>
            <span class="flex-1 min-w-0" style="min-width:12rem">${nameLine}<span class="block break-words font-body-md text-body-md text-on-surface" title="${escapeAttr(f.path)}">${escapeHtml(f.displayFolder || f.path)}</span><span class="font-body-sm text-body-sm text-on-surface-variant">${escapeHtml(dupDate(f.modifiedUnixSeconds))} · ${formatBytes(f.sizeBytes)}</span></span>
            <span class="px-2 py-0.5 rounded-full border border-[#2C3442] font-label-sm text-label-sm uppercase ${keep ? 'bg-secondary-fixed text-on-surface' : (removing ? 'bg-tertiary-fixed text-on-surface' : 'text-on-surface-variant')}">${badge}</span>
            ${keep ? '' : `<label class="maccare-target flex items-center gap-2 cursor-pointer"><input type="checkbox" data-group="${g.index}" data-remove="${i}" aria-label="${where} konumundaki kopyayı temizle" ${removing ? 'checked' : ''}${g.included ? dis : ' disabled'} class="w-6 h-6 shrink-0 accent-[#4ECDC4] cursor-pointer"> <span class="font-label-md text-label-md uppercase text-on-surface" aria-hidden="true">Temizle</span></label>`}
            <button type="button" data-reveal="${escapeAttr(f.path)}" aria-label="${where} konumunu Finder'da göster"${dis} class="maccare-target inline-flex items-center font-label-sm text-label-sm uppercase text-secondary hover:underline font-bold cursor-pointer">Finder'da göster</button>
          </li>`;
        }).join('');
        return `<article class="dup-group-item rounded-2xl border-2 border-[#2C3442] bg-surface-container-lowest shadow-[3px_3px_0px_#2C3442]">
          <header class="flex items-center gap-3 p-4">
            <input type="checkbox" aria-label="${escapeAttr(name)} grubunu temizliğe dahil et" data-include="${g.index}" ${g.included ? 'checked' : ''}${dis} class="w-6 h-6 shrink-0 accent-[#4ECDC4] cursor-pointer">
            ${dupThumb(g.files[0])}
            <button type="button" data-toggle="${g.index}" aria-expanded="${open}"${open ? ` aria-controls="dupRows${g.index}"` : ''}${dis} class="flex-1 min-w-0 text-left cursor-pointer">
              <span class="block truncate font-headline-sm text-headline-sm text-on-surface" title="${escapeAttr(name)}">${escapeHtml(name)}</span>
              <span class="font-body-sm text-body-sm text-on-surface-variant">${g.files.length} yerde aynı dosya · ${formatBytes(g.included ? dupWasted(g) : 0)} kazanırsınız</span>
            </button>
            <span class="material-symbols-outlined text-on-surface" aria-hidden="true">${open ? 'expand_less' : 'expand_more'}</span>
          </header>
          ${open ? `<div id="dupRows${g.index}" role="radiogroup" aria-label="${escapeAttr(name)}: saklanacak kopyayı seç" class="px-4 pb-4"><ul class="flex flex-col gap-2">${rows}</ul></div>` : ''}
        </article>`;
      }).join('') + (rest > 0
        ? `<button type="button" data-more="1"${dis} class="self-center px-4 py-2 rounded-xl bg-surface-container-lowest text-on-surface border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-lg text-label-lg uppercase cursor-pointer">Daha fazla göster (${rest})</button>`
        : '');
    }
    if (focusKey) list.querySelector(focusKey)?.focus();
    updateDupTotals();
  }

  function updateDupTotals() {
    const included = dupView.groups.filter((g) => g.included && g.remove.size > 0);
    const copies = included.reduce((n, g) => n + g.remove.size, 0);
    const bytes = included.reduce((n, g) => n + dupWasted(g), 0);
    const setText = (id, text) => { const el = document.getElementById(id); if (el) el.textContent = text; };
    setText('dupKpiGroups', `${dupView.groups.length}`);
    setText('dupKpiCopies', `${dupView.groups.reduce((n, g) => n + g.files.length - 1, 0)}`);
    setText('dupKpiReclaim', formatBytes(dupView.groups.reduce((n, g) => n + dupPotential(g), 0)));
    const hidden = dupHiddenIncludedNote();
    setText('dupStickySummary', copies
      ? `${included.length} grup · ${copies} kopya · ${formatBytes(bytes)}${hidden ? ` (${hidden})` : ''}`
      : 'Seçili kopya yok');
    const allBtn = document.getElementById('dupSelectAllBtn');
    if (allBtn) {
      allBtn.textContent = selectAllLabel(dupView.groups.length, dupAllIncluded());
      allBtn.disabled = dupView.busy || dupView.groups.length === 0;
    }
    const cleanBtn = document.getElementById('dupCleanBtn');
    if (cleanBtn) {
      cleanBtn.disabled = dupView.busy || copies === 0;
    }
  }

  // Toplu seçim tüm grupları dahil eder; her grupta "saklanacak" kopya (g.keep) hep dışarıda kalır.
  function dupIncludeAll() {
    dupView.groups.forEach((g) => {
      g.included = true;
      if (g.remove.size === 0) g.remove = new Set(g.files.map((_, i) => i).filter((i) => i !== g.keep));
    });
  }

  function dupAllIncluded() {
    return dupView.groups.length > 0 && dupView.groups.every((g) => g.included && g.remove.size > 0);
  }

  function setDupBusy(busy) {
    dupView.busy = busy;
    ['dupScanBtn', 'dupRescanBtn', 'dupSelectRecommendedBtn', 'dupSelectFolderBtn', 'dupPresetDownloads', 'dupPresetDocuments', 'dupPresetDesktop', 'dupSortSelect'].forEach((id) => {
      const el = document.getElementById(id);
      if (el) el.disabled = busy;
    });
    document.querySelectorAll('#dupTypeFilterChips [data-kind]').forEach((chip) => { chip.disabled = busy; });
    renderDupResults();
  }

  async function runDuplicateScan() {
    const scanBtn = document.getElementById('dupScanBtn');
    const result = await runScanFlow('view-cift-dosyalar', () => invokeTauriDetailed('scan_duplicates', { folder: dupView.folder }));
    if (!result || !result.ok) {
      showInvokeError(scanBtn, result);
      return;
    }
    const data = result.data || {};
    dupView.stateId = data.stateId ?? null;
    dupView.groups = dupInitGroups(Array.isArray(data.groups) ? data.groups : []);
    dupView.limit = DUP_PAGE;
    dupView.expanded = new Set(dupView.groups.slice(0, 1).map((g) => g.index));
    const issues = Array.isArray(data.issues) ? data.issues : [];
    const note = document.getElementById('dupIssuesNote');
    if (note) {
      note.hidden = issues.length === 0;
      note.textContent = `${issues.length} dosya okunamadı ve atlandı.`;
    }
    renderDupResults();
    // Tarama tamamlandı: hero başlığına onay damgası (öteki ekranlarla aynı dil)
    const dupHeroTitle = document.querySelector('#view-cift-dosyalar h1');
    if (dupHeroTitle) MacCareMotion.applyStampEffect(dupHeroTitle, 'TARANDI');
  }

  async function cleanSelectedDuplicates(cleanBtn) {
    // Yük modal'dan önce bir kez kurulur; modal ve çağrı aynı seçimi kullanır.
    const stateId = dupView.stateId;
    const selection = dupSelection();
    if (!stateId || selection.length === 0) return;
    const byIndex = new Map(dupView.groups.map((g) => [g.index, g]));
    const copies = selection.reduce((n, s) => n + s.removeIndexes.length, 0);
    const bytes = selection.reduce((n, s) => n + s.removeIndexes.reduce((m, i) => m + byIndex.get(s.groupIndex).files[i].sizeBytes, 0), 0);
    const details = selection.slice(0, 20).map((s) => `${dupBaseName(byIndex.get(s.groupIndex).files[0].path)} — ${s.removeIndexes.length} kopya`);
    if (selection.length > 20) details.push(`… ve ${selection.length - 20} grup daha`);
    const hidden = dupHiddenIncludedNote();
    const confirmed = await showConfirmModal({
      title: 'Seçilen kopyalar temizlensin mi?',
      description: `${selection.length} gruptan ${copies} kopya (${formatBytes(bytes)}) temizlenecek. Her grupta "Saklanacak" dosyaya dokunulmaz.`,
      warningText: hidden ? `Not: ${hidden}. Bu gruplar da temizliğe dahildir.` : null,
      details,
      confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
      cancelText: 'Vazgeç',
      disposal: true
    });
    if (!confirmed) return;
    const mode = confirmed;

    MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
    setDupBusy(true);
    let res;
    try {
      res = await invokeTauriDetailed('clean_duplicates', { stateId, groups: selection, mode });
    } finally {
      MacCareMotion.setButtonBusy(cleanBtn, false);
      setDupBusy(false);
    }
    const scanBtn = document.getElementById('dupScanBtn');

    if (!res.ok) {
      // İzin hatasında backend durumu korur (Çöp Sepeti ön kontrolü durumu tüketmeden önce):
      // sonuçlar ve seçim yerinde kalır. Durum yoksa boş duruma dön.
      if (res.reason === 'backend' && ipcErrorMessage(res.error).includes('Tarama durumu bulunamadı')) {
        dupView.stateId = null;
        dupView.groups = [];
        resetScanFlow('view-cift-dosyalar');
        showInvokeError(scanBtn, res);
        return;
      }
      showInvokeError(cleanBtn, res);
      return;
    }

    // Başarılı çağrı backend durumunu tüketir: boş duruma dön.
    dupView.stateId = null;
    dupView.groups = [];
    resetScanFlow('view-cift-dosyalar');
    const { moved, freed, failed, issues, notes } = readCleanReport(res.data || {});
    if (failed > 0 || moved === 0) {
      showResultMotion(scanBtn, false,
        withNotes(failed > 0
          ? `${moved} dosya ${doneText(mode)}, ${failed} dosya ${failText(mode)}. İlk sorun: ${issues[0] || 'bilinmiyor'}`
          : `Hiçbir kopya ${failText(mode)}.`, notes));
    } else {
      showResultMotion(scanBtn, true, withNotes(`Kopyalar temizlendi: ${moved} dosya (${formatBytes(freed)}) ${doneText(mode)}.`, notes), { metrics: { items: moved, bytes: freed } });
    }
    if (moved > 0) {
      initStatistics();
      if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
    }
  }

  function initDuplicateControls() {
    const list = document.getElementById('dupGroupsList');
    const scopeLabel = document.getElementById('dupScopeLabel');
    const presetChips = ['dupPresetDownloads', 'dupPresetDocuments', 'dupPresetDesktop']
      .map((id) => document.getElementById(id))
      .filter(Boolean);

    // Kapsam çipleri yalnız kapsamı seçer; taramayı kullanıcı "Kopyaları Bul" ile başlatır.
    presetChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        dupView.folder = chip.dataset.folder || 'Downloads';
        if (scopeLabel) scopeLabel.textContent = `~/${dupView.folder}`;
        syncChipGroupActive(presetChips, (c) => c === chip);
        MacCareMotion.applyOperationMotion('select_folder', chip, { label: 'SEÇİLDİ' });
      });
    });

    const selectFolderBtn = document.getElementById('dupSelectFolderBtn');
    selectFolderBtn?.addEventListener('click', async () => {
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
      dupView.folder = picked;
      if (scopeLabel) scopeLabel.textContent = picked;
      syncChipGroupActive(presetChips, () => false);
      MacCareMotion.applyOperationMotion('select_folder', selectFolderBtn, {
        label: (picked.split('/').pop() || 'SEÇİLDİ').toUpperCase()
      });
    });

    const guarded = (fn) => async () => {
      if (dupView.busy) return;
      await fn();
    };
    document.getElementById('dupScanBtn')?.addEventListener('click', guarded(async () => {
      setDupBusy(true);
      try {
        await runDuplicateScan();
      } finally {
        setDupBusy(false);
      }
    }));
    document.getElementById('dupRescanBtn')?.addEventListener('click', guarded(() => resetScanFlow('view-cift-dosyalar')));
    const cleanBtn = document.getElementById('dupCleanBtn');
    cleanBtn?.addEventListener('click', guarded(() => cleanSelectedDuplicates(cleanBtn)));

    document.getElementById('dupSelectRecommendedBtn')?.addEventListener('click', () => {
      dupView.groups = dupInitGroups(dupView.groups.map((g) => ({ files: g.files, keep: g.recommended })));
      renderDupResults();
    });
    document.getElementById('dupSelectAllBtn')?.addEventListener('click', () => {
      if (dupView.busy) return;
      if (dupAllIncluded()) dupView.groups.forEach((g) => { g.included = false; });
      else dupIncludeAll();
      renderDupResults();
    });

    const typeChips = Array.from(document.querySelectorAll('#dupTypeFilterChips [data-kind]'));
    typeChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        dupView.filter = chip.dataset.kind || 'all';
        syncChipGroupActive(typeChips, (c) => c === chip);
        renderDupResults();
      });
    });
    document.getElementById('dupSortSelect')?.addEventListener('change', (event) => {
      dupView.sort = event.target.value;
      renderDupResults();
    });

    if (!list) return;
    // Satıra dokununca: grup başlığı grubu dahil eder, kopya satırı "Temizle"yi çevirir.
    // "Saklanacak" satırda çöpe taşı kutusu yoktur; radyo yalnız kendi label'ıyla değişir.
    bindRowSelect(list, 'article > header', 'input[data-include]');
    bindRowSelect(list, 'li', 'input[data-remove]');
    // Küçük resim yüklenemezse (kapsam dışı, silinmiş) tür ikonuna dön; error olayı kabarmaz → capture.
    list.addEventListener('error', (event) => {
      const img = event.target;
      if (img instanceof HTMLImageElement && img.dataset.dupThumb) img.outerHTML = dupIconHtml(img.dataset.dupThumb);
    }, true);
    // Olay devri: liste her çizimde yenilenir, dinleyiciler bir kez bağlanır.
    list.addEventListener('click', async (event) => {
      if (event.target.closest('[data-more]')) {
        dupView.limit += DUP_PAGE;
        renderDupResults();
        return;
      }
      const toggle = event.target.closest('[data-toggle]');
      if (toggle) {
        const index = Number(toggle.dataset.toggle);
        if (dupView.expanded.has(index)) dupView.expanded.delete(index);
        else dupView.expanded.add(index);
        renderDupResults();
        return;
      }
      const reveal = event.target.closest('[data-reveal]');
      if (reveal) {
        const path = reveal.dataset.reveal;
        const res = await invokeTauriDetailed('open_in_finder', { path });
        if (!res.ok) {
          showInvokeError(reveal, res);
        } else if (res.data && res.data.ok === false) {
          showResultMotion(reveal, false, 'Dosya Finder\'da açılamadı');
        } else {
          MacCareMotion.applyOperationMotion('open_in_finder', reveal);
        }
      }
    });
    list.addEventListener('change', (event) => {
      const input = event.target;
      const group = dupView.groups[Number(input.dataset.group ?? input.dataset.include)];
      if (!group) return;
      if (input.dataset.include !== undefined) {
        group.included = input.checked;
      } else if (input.dataset.keep !== undefined) {
        group.keep = Number(input.dataset.keep);
        group.remove = new Set(group.files.map((_, i) => i).filter((i) => i !== group.keep));
        group.included = true;
      } else if (input.dataset.remove !== undefined) {
        const index = Number(input.dataset.remove);
        if (input.checked) group.remove.add(index);
        else group.remove.delete(index);
      }
      renderDupResults();
    });
  }

  /**
   * EKRAN 5: Fotoğraflar interactive controls (view-fotograflar)
   */
  let currentPhotoStateId = null;
  let currentPhotos = [];
  let currentPhotoSimilarGroups = [];
  let photoSelection = new Set();
  // Filtreye uyan, listede görünen aday indeksleri ("Tümünü seç" yalnız bunları seçer).
  let photosVisibleIndexes = [];
  // Aktif bulgu filtresi (W2-2): 'all' | 'similar' | 'blurry' | 'dark' | 'screenshot' | 'unreadable'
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

    // Kapsam çipleri ve Finder seçici yalnız kapsamı seçer; taramayı "Kütüphaneyi Tara" başlatır.
    function applyPhotosScope(folder, activeChip) {
      photosScanFolder = folder;
      setPhotosChipActive(activeChip || null);
      const label = document.getElementById('photosScopeLabel');
      if (label) label.textContent = activeChip ? `~/${folder}` : folder;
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
      });
    }

    photosPresetChips.forEach((chip) => {
      chip.addEventListener('click', () => {
        const folder = chip.getAttribute('data-folder') || 'Pictures';
        MacCareMotion.applyOperationMotion('select_folder', chip, { label: 'SEÇİLDİ' });
        applyPhotosScope(folder, chip);
      });
    });

    // Başlangıç durumu: Pictures birincil önayarı işaretli
    setPhotosChipActive(photosPresetChips[0] || null);

    let photosBusy = false;
    function setPhotosBusy(busy) {
      photosBusy = busy;
      [scanBtn, selectFolderBtn, document.getElementById('photosRescanBtn'), ...photosPresetChips].forEach((el) => { if (el) el.disabled = busy; });
      document.querySelectorAll('#photosReviewPanel .photo-select-cb, #photosSelectAllBtn').forEach((cb) => { cb.disabled = busy; });
      updatePhotosCleanButtonState();
    }

    async function runPhotosScan() {
      // Aktif kapsamı açıkça gönder: backend boş değerde ~/Downloads tarar
      const res = await runScanFlow('view-fotograflar', () => invokeTauriDetailed('scan_photos', { folder: photosScanFolder }));
      if (!res || !res.ok) {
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
      const darkCount = currentPhotos.filter((p) => p.dark).length;
      const screenshotCount = currentPhotos.filter((p) => isScreenshotPhoto(p)).length;

      // Taranmayan HEIC/HEIF ve okunamayan öğeler sessizce kaybolmaz: ilk üç satır yazılır, kalanı sayılır.
      const issues = Array.isArray(data.issues) ? data.issues : [];
      const notice = document.getElementById('photosNotice');
      if (notice) {
        const lines = issues.slice(0, 3);
        if (issues.length > 3) lines.push(`… ve ${issues.length - 3} ayrıntı daha (okunamayan dosya ya da klasör).`);
        notice.replaceChildren(...lines.map((line) => Object.assign(document.createElement('span'), { textContent: line })));
        notice.hidden = lines.length === 0;
      }

      const setText = (id, text) => { const el = document.getElementById(id); if (el) el.textContent = text; };
      setText('photosSimilarCount', `${currentPhotoSimilarGroups.length} grup · ${similarCount} fotoğraf`);
      setText('photosScreenshotCount', `${screenshotCount} dosya`);
      setText('photosBlurryCount', `${blurryCount} bulanık fotoğraf`);
      setText('photosDarkCount', `${darkCount} karanlık fotoğraf`);
      const unreadableCount = currentPhotos.filter((p) => p.error).length;
      setText('photosScanSummary', currentPhotos.length === 0 ? 'Seçili konumda fotoğraf bulunamadı; başka bir klasör seçebilirsiniz.' : `${currentPhotos.length.toLocaleString('tr-TR')} fotoğraf · ${formatBytes(totalBytes)}${unreadableCount ? ` · ${unreadableCount} okunamadı` : ''}`);

      renderPhotosReviewPanel();
      // Tarama tamamlandı: hero başlığına onay damgası
      const photosHeroTitle = document.querySelector('#view-fotograflar h1');
      if (photosHeroTitle) MacCareMotion.applyStampEffect(photosHeroTitle, 'TARANDI');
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
      // Okunamayan görüntü nedeniyle (p.error) listelenir; geçerli ama büyük bir dosya olabilir.
      if (p.error) reasons.push('Okunamadı');
      return reasons;
    }

    // Bulgu filtresi → aday neden etiketi eşlemesi (W2-2): etiketler
    // photoCandidateReasons çıktılarıyla birebir eşleşir.
    const PHOTOS_FILTER_REASON = {
      similar: 'Benzer Kopya',
      blurry: 'Bulanık',
      dark: 'Karanlık',
      screenshot: 'Ekran Görüntüsü',
      unreadable: 'Okunamadı'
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
          <span class="material-symbols-outlined" style="font-size:44px;" aria-hidden="true">image_not_supported</span>
          <span class="font-body-sm text-body-sm">Büyük önizleme uygulama penceresinde görüntülenir</span>
        `;
        const img = document.getElementById('photoLightboxImg');
        if (img && img.parentElement) img.parentElement.insertBefore(placeholder, img.nextSibling);
        else modal.appendChild(placeholder);
      }
      return placeholder;
    }

    let lightboxReturnFocus = null;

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

      lightboxReturnFocus = document.activeElement;
      modal.classList.remove('hidden');
      modal.classList.add('flex');
      lockBackground(true);
      document.getElementById('photoLightboxClose')?.focus();
    }

    function closePhotoLightbox() {
      const modal = document.getElementById('photoLightbox');
      if (!modal) return;
      modal.classList.add('hidden');
      modal.classList.remove('flex');
      lockBackground(false);
      lightboxReturnFocus?.focus?.();
      lightboxReturnFocus = null;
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

    // İnceleme paneli markup'ta sabit kapsayıcıdır (yapışkan çubuktan önce).
    function ensurePhotosReviewPanel() {
      return document.getElementById('photosReviewPanel');
    }

    function updatePhotosCleanButtonState() {
      if (cleanBtn) {
        cleanBtn.disabled = photosBusy || photoSelection.size === 0 || !currentPhotoStateId;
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
      const summaryText = `${photoSelection.size} Fotoğraf Seçildi · ${formatBytes(bytes)}`;
      const summaryEl = document.getElementById('photosReviewSummary');
      if (summaryEl) summaryEl.textContent = summaryText;
      const stickySummaryEl = document.getElementById('photosStickySummary');
      if (stickySummaryEl) stickySummaryEl.textContent = summaryText;
      const allBtn = document.getElementById('photosSelectAllBtn');
      if (allBtn) allBtn.textContent = selectAllLabel(photosVisibleIndexes.length, photosVisibleIndexes.every((idx) => photoSelection.has(idx)));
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
            <span class="material-symbols-outlined text-secondary text-[22px]" aria-hidden="true">fact_check</span>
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
      // "Tümünü seç" okunamayan satırları dışlar: "128 MiB sınırını aşıyor" gibi geçerli bir fotoğraf
      // toplu seçimle çöpe gitmemeli; o satırlar yalnız tek tek işaretlenir.
      photosVisibleIndexes = visibleCandidates.filter(({ reasons }) => !reasons.includes('Okunamadı')).map(({ index }) => index);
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
          .map((r) => `<span class="px-1.5 py-0.5 rounded bg-surface-container-high text-on-surface text-[11px] font-bold border border-[#2C3442]/30 uppercase">${r}</span>`)
          .join('');
        return `
          <label class="flex items-center justify-between p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 cursor-pointer hover:bg-[#FFF4DC] transition-colors gap-3">
            <div class="flex items-center gap-2.5 min-w-0">
              <input type="checkbox" class="photo-select-cb w-6 h-6 accent-[#4ECDC4] border border-[#2C3442] cursor-pointer shrink-0" data-index="${index}" ${photoSelection.has(index) ? 'checked' : ''}>
              <span class="material-symbols-outlined text-[20px] text-secondary shrink-0" aria-hidden="true">photo</span>
              <div class="min-w-0 cursor-pointer photo-lightbox-trigger" data-lightbox-index="${index}" title="Büyük önizleme için tıklayın">
                <span class="font-label-md text-label-md text-on-surface font-bold block truncate" title="${escapeAttr(photo.path)}">${escapeHtml(fileName)}</span>
                <span class="font-body-sm text-body-sm text-on-surface-variant">${size}</span>
                ${photo.error ? `<span class="font-body-sm text-body-sm text-on-surface-variant block">${escapeHtml(photo.error)}</span>` : ''}
              </div>
            </div>
            <div class="flex items-center gap-1.5 shrink-0">${badges}</div>
          </label>
        `;
      }).join('');

      // Etiketi updatePhotosSelectionSummary yazar.
      const selectAllHtml = photosVisibleIndexes.length === 0 ? '' : `<div class="flex justify-end"><button id="photosSelectAllBtn" type="button"${photosBusy ? ' disabled' : ''} class="px-3 py-1.5 rounded-lg bg-surface-container-lowest text-on-surface font-label-sm text-label-sm uppercase font-bold border border-[#2C3442] cursor-pointer"></button></div>`;
      panel.innerHTML = `${headerHtml}${selectAllHtml}<div class="flex flex-col gap-2 max-h-96 overflow-y-auto">${rows}</div>`;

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

    // "Tümünü seç": yalnız görünen adaylar; hepsi seçiliyse görünenlerin seçimini kaldırır.
    // Filtre dışındaki seçimler korunur; taşıma yine ayrı onay penceresinden geçer.
    function photosToggleVisible() {
      const all = photosVisibleIndexes.every((idx) => photoSelection.has(idx));
      photosVisibleIndexes.forEach((idx) => (all ? photoSelection.delete(idx) : photoSelection.add(idx)));
      renderPhotosReviewPanel();
      document.getElementById('photosSelectAllBtn')?.focus();
    }
    const photosPanel = ensurePhotosReviewPanel();
    photosPanel?.addEventListener('click', (event) => {
      if (!photosBusy && event.target.closest('#photosSelectAllBtn')) photosToggleVisible();
    });
    // Satırlar zaten <label>: dokunuş yereldir; yardımcı Enter tuşunu ekler.
    bindRowSelect(photosPanel, 'label', '.photo-select-cb');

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

    scanBtn.addEventListener('click', async () => {
      if (photosBusy) return;
      setPhotosBusy(true);
      try {
        await runPhotosScan();
      } finally {
        setPhotosBusy(false);
      }
    });
    document.getElementById('photosRescanBtn')?.addEventListener('click', () => {
      if (!photosBusy) resetScanFlow('view-fotograflar');
    });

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
          title: 'Seçilen fotoğraflar temizlensin mi?',
          description: `Seçili ${selectedIndexes.length} fotoğraf (${formatBytes(selectedBytes)}) temizlenecek.`,
          details: details,
          confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
          cancelText: 'Vazgeç',
          disposal: true
        });

        if (!confirmed) return;
        const mode = confirmed;

        MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
        setPhotosBusy(true);
        let res;
        try {
          res = await invokeTauriDetailed('clean_photos', {
            stateId: currentPhotoStateId,
            selection: selectedIndexes,
            mode
          });
        } finally {
          MacCareMotion.setButtonBusy(cleanBtn, false);
          setPhotosBusy(false);
        }

        if (!res.ok) {
          // İzin hatası: backend durumu korur (ön kontrol durumu tüketmeden önce) →
          // sonuçlar ve seçim yerinde kalır. Durum yoksa boş duruma dön.
          if (res.reason === 'backend' && ipcErrorMessage(res.error).includes('Tarama durumu bulunamadı')) {
            currentPhotoStateId = null;
            photoSelection = new Set();
            resetScanFlow('view-fotograflar');
            showInvokeError(scanBtn, res);
            return;
          }
          showInvokeError(cleanBtn, res);
          return;
        }

        // Başarılı çağrı backend durumunu tüketir: yeni seçim için yeniden tarama gerekir.
        currentPhotoStateId = null;
        photoSelection = new Set();
        currentPhotos = [];
        currentPhotoSimilarGroups = [];
        resetScanFlow('view-fotograflar');
        const { moved, freed, failed, issues, notes } = readCleanReport(res.data || {});
        if (failed > 0 || moved === 0) {
          showResultMotion(scanBtn, false,
            withNotes(failed > 0
              ? `${moved} fotoğraf ${doneText(mode)}, ${failed} fotoğraf ${failText(mode)}. İlk sorun: ${issues[0] || 'bilinmiyor'}`
              : `Hiçbir fotoğraf ${failText(mode)}.`, notes));
        } else {
          showResultMotion(scanBtn, true, withNotes(`${moved} fotoğraf (${formatBytes(freed)}) ${doneText(mode)}.`, notes), { metrics: { items: moved, bytes: freed } });
        }
        if (moved === 0) return;

        initStatistics();
        if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
      });
    }
  }

  /**
   * EKRAN 6: Uygulamalar — "Uygulamaları Tara" → liste → Kaldır (kalıntılarla birlikte).
   */
  let installedApps = [];
  let activeAppsFilter = 'all'; // 'all' | 'user' | 'shared'
  // İstemci tarafı sıralama (W2-4): 'size-desc' | 'name-asc' | 'name-desc'
  let activeAppsSort = 'size-desc';
  let appsBusy = false;

  const APPS_FILTER_ACTIVE_CLASS = 'px-3 py-1.5 rounded-lg bg-primary-container font-label-sm text-label-sm uppercase font-bold border border-[#2C3442] cursor-pointer transition-all';
  const APPS_FILTER_INACTIVE_CLASS = 'px-3 py-1.5 rounded-lg bg-surface-container-lowest font-label-sm text-label-sm uppercase font-bold border border-[#2C3442]/30 hover:bg-[#FFF8EC] cursor-pointer transition-all';

  /**
   * Kurulum konumu: backend `source` alanı ("Shared" = /Applications, "User" = ~/Applications);
   * eski yükler için yol önekine düşer.
   */
  function appSource(app) {
    const s = app.source;
    if (s === 'Shared' || s === 'User') return s;
    return (app.path || '').startsWith('/Applications/') ? 'Shared' : 'User';
  }

  /**
   * Kaldırma ayrıntı modalı. Açılınca odak "Kaldır"a gider; ESC, zemin tıklaması ve
   * "Vazgeç" iptal sayılır; kapanınca odak tetikleyen düğmeye döner.
   * Sonuç: null (iptal) | { withLeftovers }.
   */
  function showLeftoverModal(app, leftovers, triggerButton) {
    const modal = document.getElementById('appLeftoverModal');
    const toggle = document.getElementById('appLeftoverToggle');
    const confirmBtn = document.getElementById('appLeftoverConfirm');
    const cancelBtn = document.getElementById('appLeftoverCancel');
    if (!modal || !toggle || !confirmBtn || !cancelBtn) return Promise.resolve(null);
    const appSize = formatBytes(app.sizeBytes ?? app.size_bytes ?? 0);
    document.getElementById('appLeftoverTitle').textContent = `${app.name} kaldırılsın mı?`;
    // Özet biçimden bağımsız; biçime özel kuyruk MODE_TAIL'den, kalıcı uyarı #appLeftoverIrreversible'dan.
    let summary;
    if (leftovers.failed) summary = `Uygulama (${appSize}) temizlenecek. Kalıntılar taranamadı; yalnız uygulama paketi temizlenir.`;
    else if (leftovers.items.length) summary = `Uygulama (${appSize}) ve ${leftovers.items.length} kalıntı (${formatBytes(leftovers.totalBytes)}) bulundu.`;
    else summary = `Uygulama (${appSize}) temizlenecek. Kalıntı bulunamadı.`;
    // Taramanın uyarıları (ör. aynı kimlikli başka kopya kurulu) silmeden önce görünür.
    if (leftovers.issues?.length) summary = [summary, ...leftovers.issues].join(' ');
    toggle.checked = true;
    const disposalSelect = document.getElementById('appLeftoverDisposal');
    const irreversible = document.getElementById('appLeftoverIrreversible');
    const secureNote = document.getElementById('appLeftoverSecureNote');
    const card = document.getElementById('appLeftoverCard');
    // Ana onay penceresindeki aynı not: güvenli silmede SSD/APFS'te tam yok etme garanti edilmez.
    if (secureNote) secureNote.textContent = SECURE_DELETE_NOTE;
    // Onay penceresiyle aynı kural: kalıcı biçimde kırmızı + "geri alınamaz"; Çöp Sepeti'nde eski görünüm.
    const applyTone = () => {
      const mode = disposalSelect ? disposalSelect.value : 'Trash';
      const danger = mode !== 'Trash';
      document.getElementById('appLeftoverSummary').textContent = [summary, MODE_TAIL[mode]].filter(Boolean).join(' ');
      if (irreversible) irreversible.hidden = !danger;
      if (secureNote) secureNote.hidden = mode !== 'SecureDelete';
      // Görünen uyarılar pencerenin tanımına dahil: ekran okuyucu açılışta hepsini okur.
      const described = ['appLeftoverSummary'];
      if (irreversible && !irreversible.hidden) described.push('appLeftoverIrreversible');
      if (secureNote && !secureNote.hidden) described.push('appLeftoverSecureNote');
      modal.setAttribute('aria-describedby', described.join(' '));
      confirmBtn.textContent = danger ? 'Kalıcı Olarak Kaldır' : 'Kaldır';
      confirmBtn.classList.toggle('bg-error', danger);
      confirmBtn.classList.toggle('text-on-primary', danger);
      confirmBtn.classList.toggle('bg-primary-container', !danger);
      confirmBtn.classList.toggle('text-on-surface', !danger);
      card?.classList.toggle('border-error', danger);
      card?.classList.toggle('border-[#2C3442]', !danger);
    };
    if (disposalSelect) {
      fillDisposalSelect(disposalSelect);
      disposalSelect.onchange = applyTone;
    }
    applyTone();
    document.getElementById('appLeftoverToggleRow').hidden = leftovers.items.length === 0;
    const list = document.getElementById('appLeftoverList');
    list.hidden = leftovers.items.length === 0;
    list.innerHTML = leftovers.items
      .map((item) => `<li class="flex justify-between gap-3"><span class="truncate" title="${escapeAttr(item.path)}"><b>${escapeHtml(item.category)}</b> · ${escapeHtml(item.path)}</span><span class="shrink-0">${formatBytes(item.sizeBytes)}</span></li>`)
      .join('');
    modal.hidden = false;
    lockBackground(true);
    // Yıkıcı pencere: tek Enter hiçbir şey silmesin.
    cancelBtn.focus();

    return new Promise((resolve) => {
      const done = (value) => {
        modal.hidden = true;
        lockBackground(false);
        modal.removeEventListener('keydown', onKey);
        modal.removeEventListener('click', onBackdrop);
        confirmBtn.onclick = null;
        cancelBtn.onclick = null;
        triggerButton?.focus();
        resolve(value);
      };
      const onKey = (event) => {
        if (event.key === 'Escape') {
          event.preventDefault();
          done(null);
        } else {
          trapFocus(modal, event);
        }
      };
      const onBackdrop = (event) => { if (event.target === modal) done(null); };
      modal.addEventListener('keydown', onKey);
      modal.addEventListener('click', onBackdrop);
      confirmBtn.onclick = () => done({
        withLeftovers: toggle.checked && leftovers.items.length > 0,
        mode: disposalSelect ? disposalSelect.value : 'Trash',
      });
      cancelBtn.onclick = () => done(null);
    });
  }

  async function uninstallWithLeftovers(app, triggerButton, renderAppsList) {
    const scan = await invokeTauriDetailed('scan_app_leftovers', { appPath: app.path });
    // Kalıntı taraması başarısız olsa da (ör. Info.plist okunamadı) uygulama kaldırılabilir.
    const leftovers = scan.ok && scan.data
      ? { stateId: scan.data.stateId, items: scan.data.items || [], totalBytes: scan.data.totalBytes || 0, issues: scan.data.issues || [], failed: false }
      : { stateId: null, items: [], totalBytes: 0, issues: [], failed: true };
    const confirmed = await showLeftoverModal(app, leftovers, triggerButton);
    if (!confirmed) return;

    const { mode } = confirmed;
    MacCareMotion.setButtonBusy(triggerButton, true, 'Kaldırılıyor…');
    triggerButton.disabled = true;
    const removed = await invokeTauriDetailed('uninstall_apps', { selection: [app.path], mode });
    const report = removed.ok ? readCleanReport(removed.data || {}) : null;
    if (!report || report.moved === 0) {
      triggerButton.disabled = false;
      MacCareMotion.setButtonBusy(triggerButton, false);
      // Uygulama yerinde kaldı: backend kalıntı temizliğini zaten reddeder, çağrı yapılmaz.
      if (!removed.ok) showInvokeError(triggerButton, removed);
      else showResultMotion(triggerButton, false, `Uygulama kaldırılamadı: ${report.issues[0] || 'bilinmiyor'}`);
      return;
    }

    let extra = { moved: 0, freed: 0, failed: 0, issues: [], notes: [] };
    let leftoverError = null;
    if (confirmed.withLeftovers) {
      const cleaned = await invokeTauriDetailed('clean_app_leftovers', {
        stateId: leftovers.stateId,
        indexes: leftovers.items.map((item) => item.index),
        mode,
      });
      if (cleaned.ok) extra = readCleanReport(cleaned.data || {});
      else leftoverError = cleaned.reason === 'backend' ? ipcErrorMessage(cleaned.error) : 'Bu eylem yalnız MacCare penceresinde çalışır';
    }

    const appRow = triggerButton.closest('[data-app-row]');
    await MacCareMotion.applyOperationMotion('clean', triggerButton, {
      cards: appRow ? [appRow] : [],
      trashTarget: '#appsRescanBtn',
      successLabel: mode === 'Trash' ? 'Taşındı ✓' : 'Silindi ✓'
    });
    installedApps = installedApps.filter((a) => a.path !== app.path);
    renderAppsList();
    // Satır kaldırıldı: geri bildirim ve odak kalıcı bir öğeye bağlanır.
    const anchor = document.getElementById('appsRescanBtn');
    document.querySelector('#view-uygulamalar [data-scan-results] h2')?.focus();
    const freed = report.freed + extra.freed;
    const notes = [...report.notes, ...extra.notes];
    if (leftoverError || extra.failed > 0) {
      showResultMotion(anchor, false, withNotes(leftoverError
        ? `${app.name} ${doneText(mode)}, kalıntılar ${failText(mode)}: ${leftoverError}`
        : `${app.name} ve ${extra.moved} kalıntı ${doneText(mode)}, ${extra.failed} kalıntı ${failText(mode)}. İlk sorun: ${extra.issues[0] || 'bilinmiyor'}`, notes));
    } else {
      showResultMotion(anchor, true, withNotes(extra.moved
        ? `${app.name} ve ${extra.moved} kalıntı (${formatBytes(freed)}) ${doneText(mode)}.`
        : `${app.name} (${formatBytes(freed)}) ${doneText(mode)}.`, notes), { metrics: { items: report.moved + extra.moved, bytes: freed } });
    }
    initStatistics();
    if (typeof fetchStatisticsDetailed === 'function') fetchStatisticsDetailed();
  }

  function initApplicationsControls() {
    // Kalıntı anahtarı zaten satır <label>'ı: toplu anahtar yeterli; yardımcı Enter tuşunu ekler.
    bindRowSelect(document.getElementById('appLeftoverModal'), '#appLeftoverToggleRow', '#appLeftoverToggle');
    const scanBtn = document.getElementById('appsScanBtn');
    const container = document.getElementById('appsListContainer');
    const searchInput = document.getElementById('appSearchInput');
    const filterAllBtn = document.getElementById('appsFilterAll');
    const filterUserBtn = document.getElementById('appsFilterUser');
    const filterSharedBtn = document.getElementById('appsFilterSystem');

    function setCounter(id, value) {
      const el = document.getElementById(id);
      if (el) el.textContent = String(value);
    }

    function syncAppsFilterChips() {
      if (filterAllBtn) filterAllBtn.className = activeAppsFilter === 'all' ? APPS_FILTER_ACTIVE_CLASS : APPS_FILTER_INACTIVE_CLASS;
      if (filterUserBtn) filterUserBtn.className = activeAppsFilter === 'user' ? APPS_FILTER_ACTIVE_CLASS : APPS_FILTER_INACTIVE_CLASS;
      if (filterSharedBtn) filterSharedBtn.className = activeAppsFilter === 'shared' ? APPS_FILTER_ACTIVE_CLASS : APPS_FILTER_INACTIVE_CLASS;
      [[filterAllBtn, 'all'], [filterUserBtn, 'user'], [filterSharedBtn, 'shared']].forEach(([btn, key]) => btn?.setAttribute('aria-pressed', String(activeAppsFilter === key)));
    }

    function setAppsFilter(filter) {
      activeAppsFilter = filter;
      syncAppsFilterChips();
      renderAppsList();
    }

    function renderAppsList() {
      if (!container) return;
      const query = (searchInput?.value || '').trim().toLowerCase();
      const sharedCount = installedApps.filter((a) => appSource(a) === 'Shared').length;
      setCounter('appsCountAll', installedApps.length);
      setCounter('appsCountUser', installedApps.length - sharedCount);
      setCounter('appsCountSystem', sharedCount);

      const filtered = installedApps.filter((a) => {
        if (activeAppsFilter === 'user' && appSource(a) !== 'User') return false;
        if (activeAppsFilter === 'shared' && appSource(a) !== 'Shared') return false;
        return !query || (a.name || '').toLowerCase().includes(query) || (a.path || '').toLowerCase().includes(query);
      });
      // Sıralama (W2-4): arama + konum filtresiyle birleşir; tarama/IPC yok.
      const sorted = filtered.slice().sort((a, b) => {
        if (activeAppsSort === 'name-asc' || activeAppsSort === 'name-desc') {
          const cmp = String(a.name || '').localeCompare(String(b.name || ''), 'tr');
          return activeAppsSort === 'name-asc' ? cmp : -cmp;
        }
        return (b.sizeBytes ?? b.size_bytes ?? 0) - (a.sizeBytes ?? a.size_bytes ?? 0);
      });

      if (sorted.length === 0) {
        container.innerHTML = `<div id="appsEmptyState" class="p-6 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-body-sm text-on-surface-variant">${installedApps.length ? 'Bu filtreyle eşleşen uygulama yok.' : 'Uygulama bulunamadı.'}</div>`;
        return;
      }

      container.innerHTML = sorted.map((app) => {
        const shared = appSource(app) === 'Shared';
        const size = formatBytes(app.sizeBytes ?? app.size_bytes ?? 0);
        return `
          <div data-app-row class="flex flex-wrap items-center justify-between gap-y-2 p-3.5 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] shadow-[1px_1px_0px_#2C3442]">
            <div class="flex items-center gap-3 min-w-[12rem] flex-1 pr-2">
              <span class="material-symbols-outlined text-secondary text-[28px] shrink-0" aria-hidden="true">apps</span>
              <div class="truncate">
                <span class="font-label-lg text-label-lg text-on-surface font-bold block truncate" title="${escapeAttr(app.name)}">${escapeHtml(app.name)}</span>
                <span class="font-body-sm text-body-sm text-on-surface-variant flex items-baseline gap-1.5 min-w-0"><span class="truncate" title="${escapeAttr(app.path)}">${escapeHtml(app.path)}</span><span class="shrink-0 whitespace-nowrap">· Paket: ${size}</span></span>
              </div>
            </div>
            <div class="flex items-center gap-2 shrink-0">
              ${app.large ? '<span class="px-2.5 py-1 rounded-lg bg-surface-container-high text-on-surface font-label-sm text-label-sm uppercase font-bold border border-[#2C3442]/30 whitespace-nowrap" title="Ayarlar\'daki büyük uygulama eşiğine ulaşıyor">Büyük</span>' : ''}
              <span class="px-2.5 py-1 rounded-lg ${shared ? 'bg-surface-container-high text-on-surface' : 'bg-secondary-fixed text-on-surface'} font-label-sm text-label-sm uppercase font-bold border border-[#2C3442]/30">${shared ? 'Uygulamalar klasörü' : 'Kişisel'}</span>
              <button type="button" class="app-uninstall-btn flex items-center gap-1 px-4 py-1.5 rounded-lg bg-surface-container-lowest text-primary border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-md text-label-md uppercase font-bold hover:bg-error-container cursor-pointer" data-path="${escapeAttr(app.path)}" aria-label="${escapeAttr(app.name)} uygulamasını kaldır">
                <span class="material-symbols-outlined text-[16px]" aria-hidden="true">delete</span>
                <span>Kaldır</span>
              </button>
            </div>
          </div>
        `;
      }).join('');
    }

    const guarded = (fn) => async (event) => {
      if (appsBusy) return;
      appsBusy = true;
      try {
        await fn(event);
      } finally {
        appsBusy = false;
      }
    };

    scanBtn?.addEventListener('click', guarded(async () => {
      scanBtn.disabled = true;
      try {
        const res = await runScanFlow('view-uygulamalar', () => invokeTauriDetailed('scan_apps'));
        if (!res || !res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }
        installedApps = Array.isArray(res.data?.apps) ? res.data.apps : [];
        renderScanNotice('appsNotice', res.data?.issues);
        activeAppsFilter = 'all';
        syncAppsFilterChips();
        renderAppsList();
        const appsHeroTitle = document.querySelector('#view-uygulamalar h1');
        if (appsHeroTitle) MacCareMotion.applyStampEffect(appsHeroTitle, 'LİSTELENDİ');
      } finally {
        scanBtn.disabled = false;
      }
    }));
    document.getElementById('appsRescanBtn')?.addEventListener('click', guarded(() => resetScanFlow('view-uygulamalar')));

    // Kaldır düğmeleri: liste her çizimde yenilenir, dinleyici bir kez bağlanır.
    container?.addEventListener('click', guarded(async (event) => {
      const btn = event.target.closest('.app-uninstall-btn');
      if (!btn) return;
      const app = installedApps.find((a) => a.path === btn.dataset.path);
      if (app) await uninstallWithLeftovers(app, btn, renderAppsList);
    }));

    filterAllBtn?.addEventListener('click', () => setAppsFilter('all'));
    filterUserBtn?.addEventListener('click', () => setAppsFilter('user'));
    filterSharedBtn?.addEventListener('click', () => setAppsFilter('shared'));
    syncAppsFilterChips();
    searchInput?.addEventListener('input', renderAppsList);
    const sortSelect = document.getElementById('appsSortSelect');
    sortSelect?.addEventListener('change', () => {
      activeAppsSort = sortSelect.value || 'size-desc';
      renderAppsList();
    });
  }

  /**
   * EKRAN 7: Başlangıç — "Öğeleri Tara" → aç/kapatılabilir LaunchAgent listesi
   * + salt okunur arka plan hizmetleri. Aç/kapatılabilirlik backend'in `toggleable`
   * alanından gelir; arayüz kendi kuralını üretmez. macOS'un /System öğeleri listelenmez.
   */
  let startupItems = [];
  let startupScanIssues = [];
  let startupSearchQuery = '';
  let startupReadonlyWasOpen = null;
  let startupBusy = false;
  const { friendlyStartupName, matchesStartupItem } = window.MacCareStartupLogic;

  function startupStateText(item) {
    if (item.keepAlive) return 'Sürekli çalışır';
    if (item.runAtLoad) return 'Açılışta çalışır';
    return 'Gerektiğinde çalışır';
  }

  /** Anahtarı yerinde boyar (knob kayar, durum metni değişir): liste yeniden kurulmaz, odak kalır. */
  function paintStartupSwitch(button, on) {
    button.classList.toggle('is-on', !!on);
    button.setAttribute('aria-checked', String(!!on));
    const state = button.closest('li')?.querySelector('[data-startup-state]');
    if (state) state.textContent = on ? 'Açık' : 'Kapalı';
  }

  function startupToggleRow(item, index) {
    const name = friendlyStartupName(item.label);
    const on = !!item.enabled;
    return `<li class="flex items-center gap-4 p-4 rounded-2xl border-2 border-[#2C3442] bg-[#FFF8EC]">
      <span class="flex-1 min-w-0">
        <span class="block truncate font-headline-sm text-headline-sm text-on-surface">${escapeHtml(name)}</span>
        <span class="block truncate font-body-sm text-body-sm text-on-surface-variant" title="${escapeAttr(item.path)}">${escapeHtml(item.label)} · ${startupStateText(item)}</span>
      </span>
      <span data-startup-state class="font-label-sm text-label-sm uppercase font-bold text-on-surface-variant" aria-hidden="true">${on ? 'Açık' : 'Kapalı'}</span>
      <button type="button" role="switch" aria-checked="${on}" aria-label="${escapeAttr(name)} oturum açılışında çalışsın" data-startup-index="${index}"
        class="maccare-switch shrink-0 cursor-pointer ${on ? 'is-on' : ''}"><span class="maccare-switch-knob" aria-hidden="true"></span></button>
    </li>`;
  }

  function renderStartupList() {
    const container = document.getElementById('startupListContainer');
    if (!container) return;
    const active = document.activeElement;
    const focusIndex = active && container.contains(active) ? active.dataset.startupIndex : null;
    const query = startupSearchQuery.trim();
    const clearBtn = document.getElementById('startupSearchClearBtn');
    if (clearBtn) clearBtn.hidden = !query;
    const matches = (item) => matchesStartupItem(item, query);
    const indexed = startupItems.map((item, index) => ({ item, index }));
    const visible = indexed.filter(({ item }) => !String(item.path || '').startsWith('/System/'));
    const toggleable = visible.filter(({ item }) => item.toggleable && matches(item));
    const readonly = visible.filter(({ item }) => !item.toggleable && matches(item));

    const emptyToggleableText = !query
      ? 'Aç/kapatılabilir başlangıç öğesi bulunamadı.'
      : (readonly.length > 0
        ? `Aç/kapatılabilir öğelerde eşleşme yok; aşağıdaki salt okunur arka plan hizmetlerinde ${readonly.length} eşleşme bulundu.`
        : 'Aramayla eşleşen öğe yok.');
    container.innerHTML = toggleable.length
      ? `<ul class="flex flex-col gap-3">${toggleable.map(({ item, index }) => startupToggleRow(item, index)).join('')}</ul>`
      : `<p class="p-4 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 font-body-md text-body-md text-on-surface-variant">${emptyToggleableText}</p>`;
    const badge = document.getElementById('startupCountBadge');
    if (badge) badge.textContent = `${toggleable.length} öğe`;
    const readonlyList = document.getElementById('startupReadonlyList');
    if (readonlyList) {
      readonlyList.innerHTML = readonly.length
        ? readonly
          .map(({ item }) => `<li class="truncate" title="${escapeAttr(item.path)}">${escapeHtml(friendlyStartupName(item.label))} <span class="text-on-surface-variant">· ${escapeHtml(item.label)}</span></li>`)
          .join('')
        : `<li class="text-on-surface-variant">${query ? 'Aramayla eşleşen salt okunur hizmet yok.' : 'Salt okunur arka plan hizmeti bulunamadı.'}</li>`;
    }
    const details = document.getElementById('startupReadonlyDetails');
    if (details) {
      if (query) {
        if (startupReadonlyWasOpen === null) startupReadonlyWasOpen = details.open;
        if (readonly.length > 0) details.open = true;
      } else if (startupReadonlyWasOpen !== null) {
        details.open = startupReadonlyWasOpen;
        startupReadonlyWasOpen = null;
      }
    }
    const summary = document.querySelector('#startupReadonlyDetails summary');
    if (summary) summary.textContent = `Arka plan hizmetleri (salt okunur) — ${readonly.length}`;
    const hidden = startupItems.length - visible.length;
    const hiddenNote = document.getElementById('startupHiddenNote');
    if (hiddenNote) {
      hiddenNote.textContent = hidden ? `macOS'un kendi ${hidden} hizmeti gizlendi.` : '';
      hiddenNote.hidden = !hidden;
    }
    const issuesEl = document.getElementById('startupIssues');
    if (issuesEl) {
      // Kısmi tarama: liste eksiksiz gibi sunulmaz.
      issuesEl.innerHTML = startupScanIssues.length
        ? `<div role="alert" class="p-3.5 rounded-xl bg-tertiary-fixed text-on-surface border-2 border-[#2C3442] font-body-sm text-body-sm"><strong>${startupScanIssues.length} sorun bildirildi:</strong> ${escapeHtml(startupScanIssues[0])}${startupScanIssues.length > 1 ? ` …ve ${startupScanIssues.length - 1} sorun daha` : ''}</div>`
        : '';
    }
    if (focusIndex !== null && focusIndex !== undefined) {
      container.querySelector(`[data-startup-index="${CSS.escape(focusIndex)}"]`)?.focus();
    }
  }

  async function toggleStartupItem(button) {
    const item = startupItems[Number(button.dataset.startupIndex)];
    if (!item || !item.toggleable) return;
    const label = item.label;
    const next = !item.enabled;
    if (!next) {
      const ok = await showConfirmModal({
        title: `${friendlyStartupName(label)} kapatılsın mı?`,
        description: 'Bir sonraki oturum açılışında başlamaz. İstediğiniz zaman yeniden açabilirsiniz; dosyalara dokunulmaz.',
        details: [label],
        confirmText: 'Kapat',
        cancelText: 'Vazgeç'
      });
      if (!ok) {
        button.focus();
        return;
      }
    }
    // Devre dışı bırakmak odağı gövdeye düşürürdü: anahtar meşgul işaretlenir (aria-busy), tıklamalar `startupBusy` ile yutulur.
    button.setAttribute('aria-busy', 'true');
    startupBusy = true;
    // İyimser boyama: knob hemen kayar; başarısızlıkta geri döner.
    paintStartupSwitch(button, next);
    let result;
    try {
      result = await invokeTauriDetailed('set_startup_item_enabled', { label, enabled: next });
    } finally {
      startupBusy = false;
      button.removeAttribute('aria-busy');
    }
    if (!result.ok) {
      paintStartupSwitch(button, !next);
      showInvokeError(button, result);
      button.focus();
      return;
    }
    const enabled = result.data && typeof result.data.enabled === 'boolean' ? result.data.enabled : next;
    // Aynı etiket birden çok klasörde olabilir; launchctl durumu etikete bağlıdır.
    startupItems.forEach((entry) => { if (entry.label === label) entry.enabled = enabled; });
    document.querySelectorAll('#startupListContainer [role="switch"][data-startup-index]').forEach((other) => {
      const entry = startupItems[Number(other.dataset.startupIndex)];
      if (entry && entry.label === label) paintStartupSwitch(other, entry.enabled);
    });
    button.focus();
  }

  function initStartupControls() {
    const scanBtn = document.getElementById('startupScanBtn');
    const container = document.getElementById('startupListContainer');
    const searchInput = document.getElementById('startupSearchInput');
    const clearBtn = document.getElementById('startupSearchClearBtn');

    const clearSearch = (focusInput) => {
      startupSearchQuery = '';
      if (searchInput) searchInput.value = '';
      renderStartupList();
      if (focusInput && searchInput) searchInput.focus();
    };

    searchInput?.addEventListener('input', () => {
      startupSearchQuery = searchInput.value || '';
      renderStartupList();
    });
    searchInput?.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && (searchInput.value || startupSearchQuery)) {
        event.preventDefault();
        clearSearch(false);
      }
    });
    clearBtn?.addEventListener('click', () => clearSearch(true));

    scanBtn?.addEventListener('click', async () => {
      if (startupBusy) return;
      startupBusy = true;
      scanBtn.disabled = true;
      try {
        const res = await runScanFlow('view-baslangic', () => invokeTauriDetailed('scan_startup'));
        if (!res || !res.ok) {
          showInvokeError(scanBtn, res);
          return;
        }
        const result = res.data || {};
        startupItems = Array.isArray(result.items) ? result.items : [];
        startupScanIssues = Array.isArray(result.issues) ? result.issues : [];
        startupSearchQuery = '';
        startupReadonlyWasOpen = null;
        if (searchInput) searchInput.value = '';
        startupBusy = false;
        renderStartupList();
        const startupHeading = document.querySelector('#view-baslangic h1');
        if (startupHeading) MacCareMotion.applyStampEffect(startupHeading, 'DENETLENDİ');
      } finally {
        startupBusy = false;
        scanBtn.disabled = false;
      }
    });

    document.getElementById('startupRescanBtn')?.addEventListener('click', () => {
      if (startupBusy) return;
      startupSearchQuery = '';
      startupReadonlyWasOpen = null;
      if (searchInput) searchInput.value = '';
      resetScanFlow('view-baslangic');
    });

    // Anahtarlar: liste her çizimde yenilenir, dinleyici bir kez bağlanır.
    // <button role="switch"> Space/Enter ile zaten tıklanır.
    container?.addEventListener('click', (event) => {
      const button = event.target.closest('[role="switch"][data-startup-index]');
      if (button && !startupBusy) toggleStartupItem(button);
    });

    document.getElementById('startupOpenLoginItemsBtn')?.addEventListener('click', async () => {
      await invokeTauri('open_system_settings', { pane: 'loginItems' });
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

      if (batteryLevel) batteryLevel.textContent = level !== null && level !== undefined ? `%${level}` : 'Bilgi yok';
      if (batteryCycles) batteryCycles.textContent = cycles !== null && cycles !== undefined ? `${cycles}` : 'Bilgi yok';
      if (batteryHealth) batteryHealth.textContent = health !== null && health !== undefined ? `%${health}` : 'Bilgi yok';
      if (batteryTemp) batteryTemp.textContent = temp !== null && temp !== undefined ? `${formatDecimal(temp)}°C` : 'Bilgi yok';

      // Pil doluluk göstergesi: 8 nötr segment gerçek seviyeye göre dolar
      updateBatteryGauge(level);

      if (batteryBadge) {
        if (level === null && cycles === null) {
          batteryBadge.textContent = 'Bilgi yok';
          batteryBadge.className = 'px-2 py-0.5 rounded-full bg-surface-container-high text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]/30';
        } else {
          batteryBadge.textContent = 'Okundu';
          batteryBadge.className = 'px-2 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]';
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
        breakdownEl.innerHTML = '<div class="col-span-full p-4 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-on-surface-variant">Bu dönem için kayıt bulunmuyor.</div>';
      } else {
        const breakdownBytes = groupKeys.reduce((sum, k) => sum + groups[k].bytes, 0);
        breakdownEl.innerHTML = groupKeys.map((k) => {
          const g = groups[k];
          const title = statsCategoryName(k);
          const share = breakdownBytes > 0 ? ` · ${formatPercent((g.bytes / breakdownBytes) * 100)}` : '';
          return `
            <div class="p-4 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] flex flex-col justify-between gap-2">
              <span class="font-label-sm text-label-sm uppercase font-bold text-on-surface-variant truncate">${escapeHtml(title)}</span>
              <div class="font-headline-sm text-headline-sm font-extrabold text-on-surface">${formatBytes(g.bytes)}</div>
              <div class="pt-1.5 border-t border-[#2C3442]/10 font-label-sm text-label-sm text-secondary font-bold uppercase">${g.count} işlem${share}</div>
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
              <td class="py-3 text-right"><span class="px-2 py-0.5 rounded-full ${freesSpace(item) ? 'bg-secondary-fixed' : 'bg-surface-container-high'} text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">${escapeHtml(disposalLabel(item))}</span></td>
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
      breakdown.innerHTML = '<div class="col-span-full p-4 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 text-center font-body-sm text-on-surface-variant">Kayıtlar okunamadı. Yenile ile yeniden deneyin.</div>';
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
    const resetBtn = document.getElementById('statsResetBtn');
    if (resetBtn) {
      resetBtn.addEventListener('click', () => resetStatistics(resetBtn));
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
    // L9: eşik MB cinsinden girilir; tercih alanı (clutterMinimumBytes) bayt kalır.
    const clutterMinMbInput = document.getElementById('prefClutterMinimumMb');
    const clutterAgeDaysInput = document.getElementById('prefClutterAgeDays');
    const largeAppGbInput = document.getElementById('prefLargeAppGb');
    const unsavedEl = document.getElementById('settingsUnsavedNote');

    // Form kayıtlı tercihten ayrıldıkça not görünür: tema, yazı boyutu ve hareketi azalt hemen
    // uygulanır ama kalıcı kayıt "Ayarları Kaydet"tedir (kaydetmeden çıkınca eski ayar döner).
    function refreshUnsavedNote() {
      if (!unsavedEl) return;
      const text = currentPrefs
        ? unsavedNote(changedFields({
          appearance: themeDarkRadio?.checked ? 'Koyu' : (themeSystemRadio?.checked ? 'Sistem' : 'Açık'),
          reduceMotion: reduceMotionCb?.checked,
          keepLocalStatistics: keepStatsCb?.checked,
          ignoreHiddenFiles: ignoreHiddenCb?.checked,
          quickCleanAgeDays: quickCleanAgeInput?.value,
          clutterMinimumMb: clutterMinMbInput?.value,
          clutterMinimumAgeDays: clutterAgeDaysInput?.value,
          largeAppGb: largeAppGbInput?.value,
          uiScalePercent: document.getElementById('prefUiScale')?.value,
          defaultDisposal: document.getElementById('prefDefaultDisposal')?.value,
        }, currentPrefs))
        : '';
      unsavedEl.textContent = text;
      unsavedEl.hidden = !text;
    }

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
      // Radyo işaretlemenin yanında görsel tema da uygulansın (açılışta geçişsiz)
      applyAppearance(appearance, { immediate: true });

      if (keepStatsCb) {
        keepStatsCb.checked = !!(currentPrefs.keepLocalStatistics ?? currentPrefs.keep_local_statistics);
      }
      if (ignoreHiddenCb) {
        ignoreHiddenCb.checked = !!(currentPrefs.ignoreHiddenFiles ?? currentPrefs.ignore_hidden_files);
      }
      setDefaultDisposal(currentPrefs.defaultDisposal);
      const disposalPref = document.getElementById('prefDefaultDisposal');
      if (disposalPref) disposalPref.value = defaultDisposal;
      const uiScalePref = document.getElementById('prefUiScale');
      if (uiScalePref) {
        uiScalePref.value = String(currentPrefs.uiScalePercent ?? currentPrefs.ui_scale_percent ?? 100);
        uiScalePref.addEventListener('change', () => applyUiScale(uiScalePref.value));
      }
      // Temizlik eşikleri: egui paritesindeki sayısal alanların karşılığı
      if (quickCleanAgeInput) {
        quickCleanAgeInput.value = String(currentPrefs.quickCleanAgeDays ?? currentPrefs.quick_clean_age_days ?? 30);
      }
      // Tercihler bayt cinsinden tutulur; MB alanı bayt değerinden, gün alanı
      // doğrudan clutterMinimumAgeDays'ten türetilir.
      if (clutterAgeDaysInput) {
        clutterAgeDaysInput.value = String(currentPrefs.clutterMinimumAgeDays ?? currentPrefs.clutter_minimum_age_days ?? 30);
      }
      if (largeAppGbInput) {
        const appBytes = currentPrefs.largeAppBytes ?? currentPrefs.large_app_bytes ?? LARGE_APP_DEFAULT_BYTES;
        largeAppGbInput.value = String(bytesToGigabytes(appBytes));
      }
      if (clutterMinMbInput) {
        const clutterBytes = currentPrefs.clutterMinimumBytes ?? currentPrefs.clutter_minimum_bytes ?? 500_000_000;
        clutterMinMbInput.value = String(bytesToMegabytes(clutterBytes));
      }
      refreshUnsavedNote();
      // Kayıtlı dosya bozuk ya da aralık dışıysa Ayarlar bunu söyler (Kaydet bozuk dosyayı yedekler).
      const fileIssue = document.getElementById('settingsFileIssue');
      if (fileIssue && currentPrefs.issue) {
        fileIssue.textContent = currentPrefs.issue;
        fileIssue.hidden = false;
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
        // Tercih yalnız Application Support altında durur (AGENTS.md); localStorage yalnız
        // Tauri köprüsü olmayan web önizlemesi içindir.
        if (!window.__TAURI__) {
          try {
            localStorage.setItem(APPEARANCE_STORAGE_KEY, value);
          } catch (storageErr) {
            console.warn('[MacCare] Görünüm tercihi saklanamadı:', storageErr);
          }
        }
        refreshUnsavedNote();
      });
    });

    // Öteki denetimler de aynı notu günceller (sayı alanları yazarken, öbürleri değişince).
    [reduceMotionCb, keepStatsCb, ignoreHiddenCb, quickCleanAgeInput, clutterMinMbInput,
      clutterAgeDaysInput, largeAppGbInput, document.getElementById('prefUiScale'), document.getElementById('prefDefaultDisposal')]
      .forEach((control) => {
        if (!control) return;
        control.addEventListener('change', () => {
          control.removeAttribute('aria-invalid');
          refreshUnsavedNote();
        });
        control.addEventListener('input', () => {
          control.removeAttribute('aria-invalid');
          refreshUnsavedNote();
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

        // Geçersiz sayı sessizce kelepçelenmez: alan adı ve aralıkla reddedilir, kutu işaretlenir.
        const numberInputs = {
          quickCleanAgeDays: quickCleanAgeInput,
          clutterMinimumMb: clutterMinMbInput,
          clutterMinimumAgeDays: clutterAgeDaysInput,
          largeAppGb: largeAppGbInput,
        };
        const problems = validateForm(Object.fromEntries(
          Object.entries(numberInputs).map(([key, input]) => [key, input ? input.value : undefined]),
        ));
        Object.values(numberInputs).forEach((input) => input?.removeAttribute('aria-invalid'));
        if (problems.length) {
          problems.forEach((problem) => numberInputs[problem.key]?.setAttribute('aria-invalid', 'true'));
          numberInputs[problems[0].key]?.focus();
          showResultMotion(saveBtn, false, problems.map((problem) => problem.message).join(' '));
          return;
        }

        saveBtn.disabled = true;
        MacCareMotion.setButtonBusy(saveBtn, true, 'Kaydediliyor…');

        // Read the full DTO from the form; carry the remaining fields over from the prefs cache
        const appearanceFromForm = themeDarkRadio?.checked
          ? 'Koyu'
          : (themeSystemRadio?.checked ? 'Sistem' : 'Açık');

        // Sayısal eşikler yukarıda doğrulandı (tam sayı, aralık içinde); kutu sayfada yoksa kayıtlı değer kalır.
        const numberOf = (input, fallback) => (input ? Number(String(input.value).trim()) : fallback);
        const quickCleanAgeDays = numberOf(quickCleanAgeInput,
          currentPrefs.quickCleanAgeDays ?? currentPrefs.quick_clean_age_days ?? 30);
        // clutterMinimumBytes: MB girdisi (Finder birimi, 1 MB = 1.000.000 bayt).
        const clutterBytesFallback = currentPrefs.clutterMinimumBytes ?? currentPrefs.clutter_minimum_bytes ?? 500_000_000;
        const clutterMinimumBytes = megabytesToBytes(numberOf(clutterMinMbInput,
          bytesToMegabytes(clutterBytesFallback)));
        // clutterMinimumAgeDays: gün girdisi (prefClutterAgeDays)
        const clutterMinimumAgeDays = numberOf(clutterAgeDaysInput,
          currentPrefs.clutterMinimumAgeDays ?? currentPrefs.clutter_minimum_age_days ?? 30);
        // largeAppBytes: GB girdisi (1 GB = 1.000.000.000 bayt).
        const largeAppFallback = currentPrefs.largeAppBytes ?? currentPrefs.large_app_bytes ?? LARGE_APP_DEFAULT_BYTES;
        const largeAppBytes = gigabytesToBytes(numberOf(largeAppGbInput,
          bytesToGigabytes(largeAppFallback)));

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
          largeAppBytes,
          diskWarningPercent: currentPrefs?.diskWarningPercent ?? currentPrefs?.disk_warning_percent ?? 85,
          protectedCookieDomains: currentPrefs?.protectedCookieDomains ?? currentPrefs?.protected_cookie_domains ?? [],
          uiScalePercent: Number(document.getElementById('prefUiScale')?.value) || (currentPrefs?.uiScalePercent ?? currentPrefs?.ui_scale_percent ?? 100),
          defaultDisposal: document.getElementById('prefDefaultDisposal')?.value || defaultDisposal
        };

        const saveRes = await invokeTauriDetailed('save_preferences', { preferences: updatedPrefs });
        saveBtn.disabled = false;
        MacCareMotion.setButtonBusy(saveBtn, false);

        if (saveRes.ok && saveRes.data?.ok) {
          currentPrefs = { ...updatedPrefs, issue: undefined };
          const fileIssue = document.getElementById('settingsFileIssue');
          if (fileIssue) fileIssue.hidden = true;
          setDefaultDisposal(updatedPrefs.defaultDisposal);
          setLargeFileThreshold(updatedPrefs.clutterMinimumBytes);
          setDownloadsAge(updatedPrefs.clutterMinimumAgeDays);
          applyUiScale(updatedPrefs.uiScalePercent);
          renderLocalStatsKpi(updatedPrefs);
          setCachedReduceMotion(updatedPrefs.reduceMotion);
          cachedDiskWarningPercent = updatedPrefs.diskWarningPercent ?? cachedDiskWarningPercent;
          refreshUnsavedNote();
          showResultMotion(saveBtn, true, 'Ayarlar başarıyla kaydedildi.');
        } else if (saveRes.ok) {
          showResultMotion(saveBtn, false, 'Ayarlar kaydedilemedi.');
        } else {
          showInvokeError(saveBtn, saveRes);
        }
      });
    }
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

  /* Disk Haritası (diskmap.js) için dışa açılan küçük API; CSP 'self' korunur. */
  window.MacCareUI = {
    invokeTauri,
    invokeTauriDetailed,
    showInvokeError,
    showResultMotion,
    showToast,
    trashSpaceNote,
    showConfirmModal,
    runScanFlow,
    resetScanFlow,
    formatBytes,
    escapeHtml,
    syncChipGroupActive,
    doneText,
    withNotes,
    busyText,
    failText,
    motion: MacCareMotion,
  };
})();
