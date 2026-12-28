/** MacCare ekran modülü (ui/views-settings.js) — window.MacCareUI köprüsü üzerinden çalışır (CSP 'self'). */
(function () {
  'use strict';
  const {
    APPEARANCE_STORAGE_KEY,
    DEFAULT_DISK_WARNING_PERCENT,
    LARGE_APP_DEFAULT_BYTES,
    MacCareMotion,
    applyAppearance,
    applyUiScale,
    getCachedDiskWarningPercent,
    setCachedDiskWarningPercent,
    getCachedReduceMotion,
    setCachedReduceMotion,
    getCurrentAppearanceMode,
    getDefaultDisposal,
    setDefaultDisposal,
    invokeTauriDetailed,
    ipcErrorMessage,
    renderLocalStatsKpi,
    setDownloadsAge,
    setLargeFileThreshold,
    showInvokeError,
    showResultMotion,
  } = window.MacCareUI;
  const {
    megabytesToBytes,
    gigabytesToBytes,
    bytesToMegabytes,
    bytesToGigabytes,
  } = window.MacCareFormat;
  const { changedFields, unsavedNote, validateForm, validateExcludedPath, MAX_EXCLUDED_PATHS } = window.MacCareSettingsLogic;
  const { escapeHtml, escapeAttr } = window.MacCareUI;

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
    const trayCb = document.getElementById('prefTrayEnabled');
    const keepStatsCb = document.getElementById('prefKeepStats');
    const ignoreHiddenCb = document.getElementById('prefIgnoreHidden');
    const quickCleanAgeInput = document.getElementById('prefQuickCleanAgeDays');
    // L9: eşik MB cinsinden girilir; tercih alanı (clutterMinimumBytes) bayt kalır.
    const clutterMinMbInput = document.getElementById('prefClutterMinimumMb');
    const clutterAgeDaysInput = document.getElementById('prefClutterAgeDays');
    const largeAppGbInput = document.getElementById('prefLargeAppGb');
    const unsavedEl = document.getElementById('settingsUnsavedNote');
    const excludedInput = document.getElementById('prefExcludedPathInput');
    const excludedAddBtn = document.getElementById('prefExcludedPathAddBtn');
    const excludedListEl = document.getElementById('prefExcludedPathsList');
    const excludedNoticeEl = document.getElementById('prefExcludedPathsNotice');
    let draftExcludedPaths = [];

    function showExcludedNotice(message) {
      if (!excludedNoticeEl) return;
      excludedNoticeEl.textContent = message || '';
      excludedNoticeEl.hidden = !message;
    }

    function renderExcludedPaths() {
      if (!excludedListEl) return;
      if (draftExcludedPaths.length === 0) {
        excludedListEl.innerHTML = '<li class="p-3 rounded-xl bg-canvas border border-ink/15 text-on-surface-variant font-body-sm text-body-sm">Henüz hariç tutulan klasör ya da dosya yok.</li>';
        return;
      }
      excludedListEl.innerHTML = draftExcludedPaths.map((path, idx) => `<li class="flex flex-wrap items-center justify-between gap-2 p-2.5 rounded-xl bg-canvas border border-ink/20">
        <span class="font-body-sm text-body-sm text-on-surface normal-case break-all min-w-0 flex-1" title="${escapeAttr(path)}">${escapeHtml(path)}</span>
        <button type="button" data-remove-excluded="${idx}" aria-label="Kaldır: ${escapeAttr(path)}" class="px-3 py-1.5 rounded-lg bg-surface-container-lowest text-on-surface font-label-sm text-label-sm uppercase border border-ink hover:bg-canvas-soft cursor-pointer shrink-0">Kaldır</button>
      </li>`).join('');
    }

    // Form kayıtlı tercihten ayrıldıkça not görünür: tema, yazı boyutu ve hareketi azalt hemen
    // uygulanır ama kalıcı kayıt "Ayarları Kaydet"tedir (kaydetmeden çıkınca eski ayar döner).
    function refreshUnsavedNote() {
      if (!unsavedEl) return;
      const text = currentPrefs
        ? unsavedNote(changedFields({
          appearance: themeDarkRadio?.checked ? 'Koyu' : (themeSystemRadio?.checked ? 'Sistem' : 'Açık'),
          reduceMotion: reduceMotionCb?.checked,
          trayEnabled: trayCb?.checked,
          keepLocalStatistics: keepStatsCb?.checked,
          ignoreHiddenFiles: ignoreHiddenCb?.checked,
          quickCleanAgeDays: quickCleanAgeInput?.value,
          clutterMinimumMb: clutterMinMbInput?.value,
          clutterMinimumAgeDays: clutterAgeDaysInput?.value,
          largeAppGb: largeAppGbInput?.value,
          uiScalePercent: document.getElementById('prefUiScale')?.value,
          defaultDisposal: document.getElementById('prefDefaultDisposal')?.value,
          excludedPaths: draftExcludedPaths,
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
        reduceMotionCb.checked = getCachedReduceMotion();
      }
      setCachedDiskWarningPercent(currentPrefs.diskWarningPercent ?? currentPrefs.disk_warning_percent ?? DEFAULT_DISK_WARNING_PERCENT);

      // Fill the appearance radios from prefs.appearance ("Açık" | "Koyu" | "Sistem"; English accepted too)
      const appearance = currentPrefs.appearance || 'Açık';
      if (themeLightRadio) themeLightRadio.checked = appearance === 'Açık' || appearance === 'Light';
      if (themeDarkRadio) themeDarkRadio.checked = appearance === 'Koyu' || appearance === 'Dark';
      if (themeSystemRadio) themeSystemRadio.checked = appearance === 'Sistem' || appearance === 'System';
      // Radyo işaretlemenin yanında görsel tema da uygulansın (açılışta geçişsiz)
      applyAppearance(appearance, { immediate: true });

      if (trayCb) trayCb.checked = currentPrefs.trayEnabled === true;
      if (keepStatsCb) {
        keepStatsCb.checked = !!(currentPrefs.keepLocalStatistics ?? currentPrefs.keep_local_statistics);
      }
      if (ignoreHiddenCb) {
        ignoreHiddenCb.checked = !!(currentPrefs.ignoreHiddenFiles ?? currentPrefs.ignore_hidden_files);
      }
      setDefaultDisposal(currentPrefs.defaultDisposal);
      const disposalPref = document.getElementById('prefDefaultDisposal');
      if (disposalPref) disposalPref.value = getDefaultDisposal();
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
      const savedExcluded = currentPrefs.excludedPaths ?? currentPrefs.excluded_paths ?? [];
      draftExcludedPaths = Array.isArray(savedExcluded) ? savedExcluded.slice() : [];
      renderExcludedPaths();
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
      renderExcludedPaths();

      // Web önizleme: radyoları o an uygulanan görünüme göre işaretle
      if (themeLightRadio) themeLightRadio.checked = getCurrentAppearanceMode() === 'Açık';
      if (themeDarkRadio) themeDarkRadio.checked = getCurrentAppearanceMode() === 'Koyu';
      if (themeSystemRadio) themeSystemRadio.checked = getCurrentAppearanceMode() === 'Sistem';
    }

    // Başka ekranlardan (Geliştirici Merkezi, Disk Haritası) eklenen hariç tutulan yolları eşzamanla.
    window.addEventListener('maccare:excluded-paths-changed', (event) => {
      const next = event?.detail?.excludedPaths;
      if (!Array.isArray(next)) return;
      draftExcludedPaths = next.slice();
      if (currentPrefs) currentPrefs = { ...currentPrefs, excludedPaths: next.slice() };
      renderExcludedPaths();
      refreshUnsavedNote();
    });

    excludedInput?.addEventListener('input', () => {
      excludedInput.removeAttribute('aria-invalid');
      showExcludedNotice('');
    });

    excludedAddBtn?.addEventListener('click', () => {
      if (!excludedInput) return;
      const check = validateExcludedPath(excludedInput.value);
      if (!check.ok) {
        excludedInput.setAttribute('aria-invalid', 'true');
        showExcludedNotice(check.message);
        excludedInput.focus();
        return;
      }
      if (draftExcludedPaths.length >= MAX_EXCLUDED_PATHS) {
        excludedInput.setAttribute('aria-invalid', 'true');
        showExcludedNotice(`En fazla ${MAX_EXCLUDED_PATHS} hariç tutulan yol eklenebilir.`);
        return;
      }
      if (draftExcludedPaths.some((item) => item.toLowerCase() === check.value.toLowerCase())) {
        showExcludedNotice('Bu yol zaten hariç tutulanlar listesinde.');
        return;
      }
      excludedInput.removeAttribute('aria-invalid');
      draftExcludedPaths = draftExcludedPaths.concat(check.value);
      excludedInput.value = '';
      showExcludedNotice('Listeye eklendi; kalıcı olması için "Ayarları Kaydet"e basın.');
      renderExcludedPaths();
      refreshUnsavedNote();
    });

    excludedListEl?.addEventListener('click', (event) => {
      const removeBtn = event.target.closest('[data-remove-excluded]');
      if (!removeBtn) return;
      const idx = Number(removeBtn.dataset.removeExcluded);
      if (!Number.isInteger(idx) || idx < 0 || idx >= draftExcludedPaths.length) return;
      draftExcludedPaths = draftExcludedPaths.filter((_, i) => i !== idx);
      showExcludedNotice('Listeden çıkarıldı; kalıcı olması için "Ayarları Kaydet"e basın.');
      renderExcludedPaths();
      refreshUnsavedNote();
    });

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
    [trayCb, reduceMotionCb, keepStatsCb, ignoreHiddenCb, quickCleanAgeInput, clutterMinMbInput,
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
        const problems = validateForm({
          ...Object.fromEntries(
            Object.entries(numberInputs).map(([key, input]) => [key, input ? input.value : undefined]),
          ),
          excludedPaths: draftExcludedPaths,
        });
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
          reduceMotion: reduceMotionCb ? reduceMotionCb.checked : getCachedReduceMotion(),
          trayEnabled: trayCb ? trayCb.checked : !!currentPrefs?.trayEnabled,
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
          excludedPaths: draftExcludedPaths.slice(),
          uiScalePercent: Number(document.getElementById('prefUiScale')?.value) || (currentPrefs?.uiScalePercent ?? currentPrefs?.ui_scale_percent ?? 100),
          defaultDisposal: document.getElementById('prefDefaultDisposal')?.value || getDefaultDisposal()
        };

        const saveRes = await invokeTauriDetailed('save_preferences', { preferences: updatedPrefs });
        saveBtn.disabled = false;
        MacCareMotion.setButtonBusy(saveBtn, false);

        if (saveRes.ok && saveRes.data?.ok) {
          const oldPaths = currentPrefs.excludedPaths ?? currentPrefs.excluded_paths ?? [];
          currentPrefs = { ...updatedPrefs, issue: undefined };
          if (JSON.stringify(oldPaths) !== JSON.stringify(updatedPrefs.excludedPaths)) {
            window.dispatchEvent(new CustomEvent('maccare:excluded-paths-changed', {
              detail: { excludedPaths: updatedPrefs.excludedPaths.slice() }
            }));
          }
          const fileIssue = document.getElementById('settingsFileIssue');
          if (fileIssue) fileIssue.hidden = true;
          showExcludedNotice('');
          setDefaultDisposal(updatedPrefs.defaultDisposal);
          setLargeFileThreshold(updatedPrefs.clutterMinimumBytes);
          setDownloadsAge(updatedPrefs.clutterMinimumAgeDays);
          applyUiScale(updatedPrefs.uiScalePercent);
          renderLocalStatsKpi(updatedPrefs);
          setCachedReduceMotion(updatedPrefs.reduceMotion);
          setCachedDiskWarningPercent(updatedPrefs.diskWarningPercent ?? getCachedDiskWarningPercent());
          refreshUnsavedNote();
          const trayResult = await invokeTauriDetailed('apply_tray_preference');
          if (!trayResult.ok) {
            showResultMotion(saveBtn, false, 'Ayarlar kaydedildi ancak menü çubuğu tercihi uygulanamadı.');
          } else {
            showResultMotion(saveBtn, true, 'Ayarlar başarıyla kaydedildi.');
          }
        } else if (saveRes.ok) {
          showResultMotion(saveBtn, false, 'Ayarlar kaydedilemedi.');
        } else {
          showInvokeError(saveBtn, saveRes);
        }
      });
    }
  }

  window.addEventListener('DOMContentLoaded', () => { initSettingsControls(); });
})();
