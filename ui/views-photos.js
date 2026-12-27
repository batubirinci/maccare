/** MacCare ekran modülü (ui/views-photos.js) — window.MacCareUI köprüsü üzerinden çalışır (CSP 'self'). */
(function () {
  'use strict';
  const {
    MacCareMotion,
    bindRowSelect,
    busyText,
    doneText,
    escapeAttr,
    escapeHtml,
    failText,
    initStatistics,
    invokeTauriDetailed,
    ipcErrorMessage,
    lockBackground,
    readCleanReport,
    resetScanFlow,
    runScanFlow,
    selectAllLabel,
    showConfirmModal,
    showInvokeError,
    showResultMotion,
    syncChipGroupActive,
    withNotes,
  } = window.MacCareUI;
  const { formatBytes } = window.MacCareFormat;
  const fetchStatisticsDetailed = () => window.MacCareUI.refreshStatistics();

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
        placeholder.className = 'hidden w-full max-w-2xl aspect-[4/3] rounded-xl bg-canvas border-2 border-ink flex flex-col items-center justify-center gap-2 text-on-surface-variant';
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
        panel.innerHTML = `<div class="p-4 rounded-xl bg-canvas border border-ink/20 text-center font-body-sm text-on-surface-variant">${escapeHtml(message)}</div>`;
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
        <div class="flex items-center justify-between border-b-2 border-ink/10 pb-3">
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
        panel.innerHTML = `${headerHtml}<div class="p-4 rounded-xl bg-canvas border border-ink/20 text-center font-body-sm text-on-surface-variant">Ayıklanacak fotoğraf bulunamadı.</div>`;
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
        panel.innerHTML = `${headerHtml}<div class="p-4 rounded-xl bg-canvas border border-ink/20 text-center font-body-sm text-on-surface-variant">Bu bulgu türüne uyan fotoğraf yok.</div>`;
        updatePhotosSelectionSummary();
        updatePhotosCleanButtonState();
        return;
      }

      const rows = visibleCandidates.map(({ index, photo, reasons }) => {
        const fileName = (photo.path || '').split('/').pop();
        const size = formatBytes(photo.sizeBytes ?? photo.size_bytes ?? 0);
        const badges = reasons
          .map((r) => `<span class="px-1.5 py-0.5 rounded bg-surface-container-high text-on-surface text-[11px] font-bold border border-ink/30 uppercase">${r}</span>`)
          .join('');
        return `
          <label class="flex items-center justify-between p-3 rounded-xl bg-canvas border border-ink/20 cursor-pointer hover:bg-canvas-hover transition-colors gap-3">
            <div class="flex items-center gap-2.5 min-w-0">
              <input type="checkbox" class="photo-select-cb w-6 h-6 accent-[#4ECDC4] border border-ink cursor-pointer shrink-0" data-index="${index}" ${photoSelection.has(index) ? 'checked' : ''}>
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
      const selectAllHtml = photosVisibleIndexes.length === 0 ? '' : `<div class="flex justify-end"><button id="photosSelectAllBtn" type="button"${photosBusy ? ' disabled' : ''} class="px-3 py-1.5 rounded-lg bg-surface-container-lowest text-on-surface font-label-sm text-label-sm uppercase font-bold border border-ink cursor-pointer"></button></div>`;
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

  window.addEventListener('DOMContentLoaded', () => { initPhotosControls(); });
})();
