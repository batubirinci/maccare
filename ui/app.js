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
    'shadow-[2px_2px_0px_var(--c-shadow)]',
    'border-ink'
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

  // Show a real, already-completed guided scan; never synthesize progress or rescan.
  function showReviewPane(paneId) {
    const parts = scanParts(paneId);
    parts.idle?.setAttribute('hidden', '');
    parts.progress?.setAttribute('hidden', '');
    revealScanResults(parts, true);
  }

  /** Back to idle (after a clean, or "Yeniden tara"). */
  function resetScanFlow(paneId, { focus = true } = {}) {
    const parts = scanParts(paneId);
    parts.results?.setAttribute('hidden', '');
    parts.progress?.setAttribute('hidden', '');
    parts.idle?.removeAttribute('hidden');
    if (focus) parts.idle?.querySelector('button:not([disabled])')?.focus();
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

  // HTML okunurken çıplak satır başı karakteri satır sonuna döner; öznitelikteki dosya adı aynen dönmeli.
  function escapeAttr(str) {
    return escapeHtml(str).replace(/\r/g, '&#13;');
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
      chip.classList.toggle('border-ink', isActive);
      chip.classList.toggle('border-ink/30', !isActive);
      chip.classList.toggle('hover:bg-canvas-soft', !isActive);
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
      pul.className = 'px-1.5 rounded-md bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-ink shadow-[1px_1px_0px_var(--c-shadow)] ml-1.5'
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
  let dismissOwnedModal = null;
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
  function showConfirmModal({ title, description, warningText = null, details = [], confirmText = 'Onayla ve Çöp Sepeti\'ne Taşı', cancelText = 'Vazgeç', disposal = false, allowTrash = true, irreversibleText = IRREVERSIBLE_TEXT, signal = null }) {
    if (signal?.aborted || modalResolveCallback) return Promise.resolve(false);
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

    // Görülmeyen bir onay, onay değildir. Eksik öğede hiçbir biçime düşme.
    if (!modal || !card || !titleEl || !descEl || !confirmBtn || !cancelBtn
      || (details.length > 0 && !detailsEl) || (warningText && !warnEl)
      || (disposal && (!disposalRow || !disposalSelect || !irreversibleEl || !secureNoteEl))) {
      return Promise.resolve(false);
    }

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
      card?.classList.toggle('border-ink', !danger);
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
      const complete = (value) => { signal?.removeEventListener('abort', abort); resolve(value); };
      const abort = () => { if (modalResolveCallback === complete) dismissOwnedModal?.(); };
      modalResolveCallback = complete;
      signal?.addEventListener('abort', abort, {once:true});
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

    dismissOwnedModal = () => closeModal(false);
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
    initOverviewControls();
    initQuickCleanControls();
    initTrashShortcuts();
    initDiskMapShortcut();
    initLiveSystemMetrics();
    initStatistics();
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
    document.documentElement.classList.toggle('maccare-compact-height', window.innerHeight / scale <= 700);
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
    Caches: { title: 'Uygulama önbellekleri', hint: 'Uygulamalar gerektiğinde yeniden oluşturur. Klasör klasör seçilir.', preselect: true },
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
    overviewCaches?.setBusy(busy);
    const cleanBtn = document.getElementById('cleanBtn');
    if (busy && cleanBtn) cleanBtn.disabled = true;
    refreshOverviewSelectAll();
    if (!busy) updateOverviewSelection();
  }

  function overviewItemListHtml(items) {
    return `<ul class="mt-1.5 flex flex-col gap-1">${items.map((item) => `<li class="flex justify-between gap-3 font-body-sm text-body-sm text-on-surface"><span class="truncate" title="${escapeAttr(item.path)}">${escapeHtml(item.path)}</span><span class="shrink-0">${formatBytes(item.sizeBytes)}</span><button type="button" data-quick-exclude="${escapeAttr(item.path)}" aria-label="Hariç tut: ${escapeAttr(item.path)}" class="shrink-0 underline">Hariç tut</button></li>`).join('')}</ul>`;
  }

  /** `cacheFolder`: önbellek kategorisinde yalnız bu klasörün dosyaları. */
  function bindQuickFiles(details, category, scanId, initialRows, cacheFolder) {
    let cursor = 0;
    let loading = false;
    let built = false;
    const render = async () => {
      if (loading) return;
      if (!built && initialRows.length) {
        details.insertAdjacentHTML('beforeend', overviewItemListHtml(initialRows));
        built = true;
        return;
      }
      if (cursor === null) return;
      loading = true;
      try {
        const res = await invokeTauriDetailed('quick_files_page', {stateId: scanId, category, cursor, cacheFolder});
        if (!details.isConnected) return;
        if (!res.ok) { showInvokeError(details, res); return; }
        details.querySelector('[data-next-files]')?.remove();
        details.insertAdjacentHTML('beforeend', overviewItemListHtml(res.data.items || []));
        cursor = res.data.nextCursor ?? null;
        if (cursor !== null) details.insertAdjacentHTML('beforeend', '<button type="button" data-next-files class="underline">Sonraki dosyaları göster</button>');
        built = true;
      } finally { loading = false; }
    };
    details.addEventListener('toggle', () => { if (details.open && !built) render(); });
    details.addEventListener('click', async (event) => {
      if (event.target.closest('[data-next-files]')) { await render(); return; }
      const button = event.target.closest('[data-quick-exclude]');
      if (button) {
        event.stopPropagation();
        await window.MacCareUI.excludePath(button.dataset.quickExclude, button);
      }
    });
  }

  // Kategori → { count, bytes }: onay penceresi neyin ne kadar gideceğini buradan söyler.
  let overviewCategoryTotals = new Map();
  let qcCategoryTotals = new Map();
  // Önbellek klasör klasör seçilir (views-caches.js): kategorinin toplamı seçilen satırlarınkidir,
  // kutusu kısmi seçimde `indeterminate` olur ve yine seçilidir.
  let overviewCaches = null;
  let qcCaches = null;
  const isChosen = (box) => box.checked || box.indeterminate;
  const overviewSizeHtml = ({ count, bytes }) => `<span class="font-headline-sm text-headline-sm text-on-surface block">${formatBytes(bytes)}</span><span class="font-body-sm text-body-sm text-on-surface-variant">${count.toLocaleString('tr-TR')} öğe</span>`;
  const chosenCaches = (list) => list?.selection() ?? { keys: [], lines: [], warning: '' };
  /** Temizlikten sonra ekrandan kalkan kategoriler: önbellek, son klasör satırı da gidince kalkar. */
  function consumedCategories(cleaned, cacheList, keys) {
    const cachesLeft = cleaned.includes('Caches') && cacheList?.drop(keys) > 0;
    return cleaned.filter((category) => category !== 'Caches' || !cachesLeft);
  }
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
    overviewCaches = null;
    overviewCategoryTotals = new Map((scan.categories || []).map((c) => [c.category, { count: c.itemCount ?? 0, bytes: Number(c.totalBytes) || 0 }]));
    overviewItemsByCategory = new Map();
    (scan.items || []).forEach((item) => {
      if (!overviewItemsByCategory.has(item.category)) overviewItemsByCategory.set(item.category, []);
      overviewItemsByCategory.get(item.category).push(item);
    });
    const categories = (scan.categories || []).filter((c) => (c.itemCount ?? 0) > 0);
    if (categories.length === 0) {
      list.innerHTML = '<p class="p-6 rounded-2xl border-2 border-ink font-body-md text-body-md text-on-surface">Taranan alanlarda temizlenecek bir şey bulunamadı (tarayıcı verisi ve kişisel klasörler ayrı ekranlarda taranır).</p>';
      updateOverviewSelection();
      return;
    }
    list.innerHTML = categories.map((c) => {
      const info = CATEGORY_INFO[c.category] || { title: c.category, hint: '', preselect: false };
      const key = escapeAttr(c.category);
      const itemCount = c.itemCount ?? 0;
      const summary = (text) => `<summary class="maccare-target cursor-pointer py-1.5 font-label-md text-label-md uppercase text-secondary">${text}</summary>`;
      const details = c.category === 'Caches'
        ? `<p id="ovCacheNote" hidden class="mt-1.5 font-body-sm text-body-sm text-on-surface"></p><details class="mt-1.5">${summary('Klasörleri tek tek seç')}<div data-cache-folders class="mt-1.5"></div></details>`
        : `<details class="mt-1.5" data-overview-files="${key}">${summary(`Dosyaları gör (${itemCount.toLocaleString('tr-TR')})`)}</details>`;
      return `<div data-overview-row="${key}" class="flex flex-col p-4 rounded-2xl border-2 border-ink bg-surface-container-lowest shadow-[3px_3px_0px_var(--c-shadow)]">
        <div class="flex items-center gap-3">
          <input id="ovCat-${key}" type="checkbox" class="w-6 h-6 shrink-0 accent-[#4ECDC4] cursor-pointer" data-category="${key}" aria-describedby="ovCatSize-${key}" ${info.preselect ? 'checked' : ''}>
          <label for="ovCat-${key}" class="flex-1 min-w-0 cursor-pointer"><span class="font-headline-sm text-headline-sm text-on-surface block">${escapeHtml(info.title)}</span><span class="font-body-sm text-body-sm text-on-surface-variant">${escapeHtml(info.hint)}</span></label>
          <span id="ovCatSize-${key}" class="text-right shrink-0">${overviewSizeHtml(overviewCategoryTotals.get(c.category))}</span>
        </div>${details}</div>`;
    }).join('');
    list.querySelectorAll('input[data-category]').forEach((input) => input.addEventListener('change', updateOverviewSelection));
    // Dosya listesi ilk açılışta kurulur (her taramada binlerce <li> önceden oluşmaz); tümü gösterilir.
    list.querySelectorAll('details[data-overview-files]').forEach((details) => {
      bindQuickFiles(details, details.dataset.overviewFiles, scan.stateId, overviewItemsByCategory.get(details.dataset.overviewFiles) || []);
    });
    const cacheHost = list.querySelector('[data-cache-folders]');
    if (cacheHost) {
      const size = document.getElementById('ovCatSize-Caches');
      overviewCaches = window.MacCareUI.cacheFolderList({
        host: cacheHost,
        box: document.getElementById('ovCat-Caches'),
        note: document.getElementById('ovCacheNote'),
        scan,
        onChange(chosen, found) {
          overviewCategoryTotals.set('Caches', chosen);
          size.innerHTML = overviewSizeHtml(found);
          updateOverviewSelection();
        },
      });
    }
    updateOverviewSelection();
  }

  function overviewSelectedCategories() {
    return [...document.querySelectorAll('#overviewResultList input[data-category]')].filter(isChosen).map((i) => i.dataset.category);
  }

  // Toplu seçim: kişisel kategoriler (indirilenler, büyük dosyalar) ve tanınmayan önbellek klasörleri
  // (`byHand`) yalnız tek tek seçilir.
  function overviewSelectableBoxes() {
    return overviewAllBoxes().filter((box) => !box.dataset.byHand && !PERSONAL_CATEGORIES.includes(box.dataset.category));
  }
  function overviewAllBoxes() {
    return [...document.querySelectorAll('#overviewResultList input[data-category]')].filter((box) => !box.disabled);
  }
  let refreshOverviewSelectAll = () => {};

  function updateOverviewSelection() {
    refreshOverviewSelectAll();
    const categories = overviewSelectedCategories();
    const bytes = categories.reduce((sum, category) => sum + overviewCategoryTotals.get(category).bytes, 0);
    const totalEl = document.getElementById('overviewCleanableTotal');
    if (totalEl) totalEl.textContent = formatBytes(bytes);
    const cleanBtn = document.getElementById('cleanBtn');
    if (cleanBtn) cleanBtn.disabled = overviewBusy || categories.length === 0;
  }

  // Her ekran kendi taramasının kimliğini saklar: arka uç tek küresel durum tutar; başka ekran
  // yeniden taradıysa temizlik reddedilir ve ekran boş duruma döner (bayat satır kalmaz).
  const STALE_SCAN_PREFIX = 'Tarama sonuçları güncel değil';
  let overviewScanStateId = null;
  let qcScanStateId = null;
  let reviewPolicy = new AbortController();
  const exclusionSignal = () => reviewPolicy.signal;
  window.addEventListener('maccare:excluded-paths-changed', () => {
    const old = reviewPolicy; reviewPolicy = new AbortController(); old.abort();
  });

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
    const signal = exclusionSignal();
    const result = await runScanFlow('view-genel-bakis', () =>
      deep ? invokeTauriDetailed('start_deep_scan', { options }) : invokeTauriDetailed('start_quick_scan'));
    if (signal.aborted) { resetScanFlow('view-genel-bakis', {focus:false}); setOverviewHero(OVERVIEW_IDLE_HERO); return; }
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
    const caches = chosenCaches(overviewCaches);
    const summary = confirmDetails(categories, overviewCategoryTotals, (c) => (CATEGORY_INFO[c] ? CATEGORY_INFO[c].title : c));
    const signal = exclusionSignal();
    const confirmed = await showConfirmModal({ signal,
      title: 'Seçilen gruplar temizlensin mi?',
      description: `Seçili ${categories.length} grup (${summary.items.toLocaleString('tr-TR')} öğe, ${formatBytes(summary.bytes)}) temizlenecek.`,
      warningText: [personal ? 'Seçiminizde kişisel dosyalar var.' : '', caches.warning].filter(Boolean).join(' ') || null,
      details: [...summary.lines, ...caches.lines],
      confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
      cancelText: 'Vazgeç',
      disposal: true
    });
    if (!confirmed || signal.aborted) return;
    const mode = confirmed;

    MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
    setOverviewBusy(true);
    let res;
    try {
      res = await invokeTauriDetailed('perform_quick_clean', { categories, cacheFolders: caches.keys, mode, stateId: overviewScanStateId });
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
    consumedCategories(categories, overviewCaches, caches.keys).forEach((c) => document.querySelector(`#overviewResultList [data-overview-row="${CSS.escape(c)}"]`)?.remove());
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
      window.MacCareUI?.refreshStatistics?.();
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
    return qcLiveCards().filter((c) => isChosen(document.getElementById(c.check))).map((c) => c.category);
  }

  // Dolu, görünür ve etkin kategori kutuları (boş kategori seçilmez).
  function qcAllBoxes() {
    return qcLiveCards().map((c) => document.getElementById(c.check)).filter((box) => !box.disabled);
  }
  // Toplu seçim: tanınmayan önbellek klasörleri (`byHand`) yalnız tek tek seçilir.
  function qcSelectableBoxes() {
    return qcAllBoxes().filter((box) => !box.dataset.byHand);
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
    qcCaches?.setBusy(busy);
    updateQcSelection();
  }

  function showQcTotal(c, { count, bytes }) {
    const sizeEl = document.getElementById(c.size);
    if (sizeEl) sizeEl.textContent = formatBytes(bytes);
    const countEl = document.getElementById(c.count);
    if (countEl) countEl.textContent = count ? `${count.toLocaleString('tr-TR')} öğe bulundu` : 'Temizlenecek öğe yok';
  }

  function renderQcResults(scan) {
    renderScanNotice('qcNotice', scan.issues);
    qcCategoryTotals = new Map((scan.categories || []).map((c) => [c.category, { count: c.itemCount ?? 0, bytes: Number(c.totalBytes) || 0 }]));
    const byCategory = {};
    (scan.categories || []).forEach((c) => { byCategory[c.category] = c; });
    QC_CARDS.forEach((c) => {
      const total = qcCategoryTotals.get(c.category) || { count: 0, bytes: 0 };
      const { count } = total;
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
      showQcTotal(c, total);
    });
    qcCaches = window.MacCareUI.cacheFolderList({
      host: document.getElementById('qcCacheFolders'),
      box: document.getElementById('qcCheckCaches'),
      note: document.getElementById('qcCacheNote'),
      scan,
      onChange(chosen, found) {
        qcCategoryTotals.set('Caches', chosen);
        showQcTotal(QC_CARDS[0], found);
        document.getElementById('qcCacheFoldersCard').hidden = found.count === 0;
        updateQcSelection();
      },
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
      const count = byCategory[c.category]?.itemCount ?? 0;
      // Önbelleğin dosyaları klasör satırlarındadır.
      if (!count || c.category === 'Caches') return;
      const details = document.createElement('details');
      details.className = 'mt-1';
      details.dataset.qcFiles = c.category;
      details.innerHTML = `<summary class="maccare-target cursor-pointer py-1.5 font-label-md text-label-md uppercase text-secondary">Dosyaları gör (${count.toLocaleString('tr-TR')})</summary>`;
      bindQuickFiles(details, c.category, scan.stateId, items);
      card.appendChild(details);
    });
    const dev = byCategory.Development;
    const devInfoCard = document.getElementById('qcDevInfoCard');
    if (devInfoCard) {
      devInfoCard.hidden = !dev || !dev.itemCount;
      const desc = document.getElementById('qcDevDescText');
      if (desc && dev) desc.textContent = `Geliştirme ortamında ${dev.itemCount} öğe (${formatBytes(dev.totalBytes)}) tespit edildi. Paket önbellekleri ve derleme artıklarını kapsar.`;
      window.MacCareUI?.renderDevRoots?.(scan.devRoots || []);
    }
    const status = document.getElementById('qcScanStatusText');
    if (status) status.textContent = `${(scan.totalItems ?? 0).toLocaleString('tr-TR')} öğe · ${formatBytes(scan.totalBytes ?? 0)}`;
    updateQcSelection();
  }

  function initQuickCleanControls() {
    window.addEventListener('maccare:excluded-paths-changed', () => {
      overviewScanStateId = null; qcScanStateId = null; overviewCaches = null;
      document.getElementById('overviewResultList')?.replaceChildren();
      for (const c of QC_CARDS) { const box=document.getElementById(c.check); if (box) box.checked=false; }
      qcCaches?.setAll(false);
      updateOverviewSelection(); updateQcSelection(); setOverviewHero(OVERVIEW_IDLE_HERO);
      for (const pane of ['view-genel-bakis', 'view-hizli-temizlik']) {
        const result = document.querySelector(`#${pane} [data-scan-results]`);
        if (result && !result.hidden) resetScanFlow(pane, {focus:false});
      }
    });
    window.addEventListener('maccare:show-quick-review', (e) => {
      const scan = e.detail;
      if (qcBusy || !scan || scan.stateId == null) return;
      qcScanStateId = scan.stateId;
      renderQcResults(scan);
      for (const c of QC_CARDS) {
        const box = document.getElementById(c.check);
        if (box) box.checked = false;
      }
      qcCaches.setAll(false);
      updateQcSelection();
      showReviewPane('view-hizli-temizlik');
      e.preventDefault();
    });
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
          ? '<span class="px-2 py-0.5 rounded-full bg-tertiary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-ink">Yönetici izni gerekli</span>'
          : `<span class="font-bold">${escapeHtml(formatBytes(row.bytes ?? 0))}</span>`;
        const action = row.needsAdmin
          ? `<button type="button" data-system-permission aria-label="İzin iste: ${escapeAttr(row.title)} için yönetici izni" class="maccare-disableable px-4 py-2 rounded-xl bg-primary-container text-on-surface font-label-md uppercase font-bold border-2 border-ink shadow-[2px_2px_0px_var(--c-shadow)] cursor-pointer">İzin iste</button>`
          : `<button type="button" data-system-root-index="${index}"${row.items.length ? '' : ' disabled'} aria-label="${escapeAttr(row.title)} konumunu onaydan sonra temizle" class="maccare-disableable px-4 py-2 rounded-xl bg-error text-on-primary font-label-md uppercase font-bold border-2 border-ink shadow-[2px_2px_0px_var(--c-shadow)] cursor-pointer">Temizle</button>`;
        return `<li class="flex items-center justify-between gap-3 p-3 rounded-xl bg-canvas border border-ink/20">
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
    refreshQcSelectAll = bindSelectAll('qcSelectAllBtn', qcSelectableBoxes, qcAllBoxes);

    scanBtn?.addEventListener('click', async () => {
      if (qcBusy) return;
      setQcBusy(true);
      try {
        const signal = exclusionSignal();
        const res = await runScanFlow('view-hizli-temizlik', () => invokeTauriDetailed('start_quick_scan'));
        if (signal.aborted) { resetScanFlow('view-hizli-temizlik', {focus:false}); return; }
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
      const caches = chosenCaches(qcCaches);
      const signal = exclusionSignal();
      const confirmed = await showConfirmModal({ signal,
        title: 'Seçilen kategoriler temizlensin mi?',
        description: `Seçili ${selected.length} kategori (${summary.items.toLocaleString('tr-TR')} öğe, ${formatBytes(summary.bytes)}) temizlenecek.`,
        warningText: caches.warning || null,
        details: [...summary.lines, ...caches.lines],
        confirmText: 'Onayla ve Çöp Sepeti\'ne Taşı',
        cancelText: 'Vazgeç',
        disposal: true
      });
      if (!confirmed || signal.aborted) return;
      const mode = confirmed;

      MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
      setQcBusy(true);
      let res;
      try {
        res = await invokeTauriDetailed('perform_quick_clean', { categories: selected, cacheFolders: caches.keys, mode, stateId: qcScanStateId });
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
      const consumed = consumedCategories(selected, qcCaches, caches.keys);
      QC_CARDS.filter((c) => consumed.includes(c.category)).forEach((c) => {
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
        window.MacCareUI?.refreshStatistics?.();
      }
    });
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

  /* Ekran modülleri (views-*.js ve diskmap.js) için dışa açılan köprü; CSP 'self' korunur. */
  window.MacCareUI = {
    APPEARANCE_STORAGE_KEY,
    DEFAULT_DISK_WARNING_PERCENT,
    LARGE_APP_DEFAULT_BYTES,
    MODE_TAIL,
    SECURE_DELETE_NOTE,
    MacCareMotion,
    motion: MacCareMotion,
    invokeTauri,
    invokeTauriDetailed,
    ipcErrorMessage,
    showInvokeError,
    showResultMotion,
    showToast,
    trashSpaceNote,
    showConfirmModal,
    fillDisposalSelect,
    lockBackground,
    trapFocus,
    runScanFlow,
    showReviewPane,
    exclusionSignal,
    resetScanFlow,
    renderScanNotice,
    readCleanReport,
    bindQuickFiles,
    bindRowSelect,
    bindSelectAll,
    selectAllLabel,
    bytesKpiHtml,
    formatBytes,
    escapeHtml,
    escapeAttr,
    syncChipGroupActive,
    doneText,
    withNotes,
    busyText,
    failText,
    applyAppearance,
    applyUiScale,
    initStatistics,
    renderLocalStatsKpi,
    updateSysMonitorMeters,
    setDefaultDisposal,
    setLargeFileThreshold,
    setDownloadsAge,
    setCachedReduceMotion,
    getCachedReduceMotion: () => cachedReduceMotion,
    getCachedDiskWarningPercent: () => cachedDiskWarningPercent,
    setCachedDiskWarningPercent: (v) => { cachedDiskWarningPercent = v; },
    getCurrentAppearanceMode: () => currentAppearanceMode,
    getDefaultDisposal: () => defaultDisposal,
    refreshStatistics: () => {},
  };
})();
