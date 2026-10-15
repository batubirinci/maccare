**MacCare FE Denetim Agent-1 (Genel Bakış + Hızlı Temizlik + İstatistikler)** denetimi başarıyla tamamlandı.

[`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) ve [`ui/index.html`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/index.html) dosyaları **salt-okunur** olarak incelendi (hiçbir değişiklik yapılmadı).

Kapsamlı denetim raporu ve doğrudan kopyalanıp yapıştırılabilir tam kod spesifikasyonu [`notes/audit/agy-fe1-fix-spec.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/audit/agy-fe1-fix-spec.md) dosyasına yazıldı.

---

### Denetim Özeti (3 Ekran)

| Ekran | Öğe / Seçici | invokeTauri Bağlantısı | Tıklama Yanıtı | Durum | Öncelik | Temel Sorun |
|---|---|---|---|---|---|---|
| **Genel Bakış** | `#cleanBtn` | Evet (`perform_quick_clean`) | Var (Spinner) | **Kritik Hatalı** | **P0** | **Onay diyaloğu yok.** Checkbox seçimlerini yok sayıp sabit `['Caches','Logs','Development']` siliyor. |
| **Genel Bakış** | Checkbox'lar (`targetCache`, `targetBrowser`, `targetDownloads`) | Yok | Var (Native check) | **Mock / Etkisiz** | **P0** | `data-category` nitelikleri yok ve `cleanBtn` tarafından okunmuyor. |
| **Genel Bakış** | `#deepScanBtn` | Yok | Yok | **ÖLÜ** | **P1** | Event listener yok, tıklama tepkisiz. |
| **Genel Bakış** | `#quickScanBtn` | Evet (`start_quick_scan`) | Var | **Kısmi Gerçek** | **P1** | Kategorileri ayrıştırmıyor, sadece `targetCache` satırını güncelliyor. |
| **Genel Bakış** | Donanım Metni & `#selectAllBtn` | Yok | Kısmi | **Mock / Eksik** | **P2** | Donanım statik, `get_system_info` çağrılmıyor. |
| **Hızlı Temizlik** | `#qcScanBtn` | Yok | Var (1.5s spinner) | **MOCK** | **P0** | Gerçek `start_quick_scan` çağrılmıyor; sahte `setTimeout` animasyonu var. |
| **Hızlı Temizlik** | `#qcCleanBtn` | Yok | Yok | **ÖLÜ** | **P0** | Event listener yok, buton tamamen işlevsiz. |
| **Hızlı Temizlik** | 3 Kategori Kartı & Checkbox | Yok | Var (Native check) | **Mock / Etkisiz** | **P0** | Boyutlar ve adetler statik, `data-qc-cat` bağlı değil. |
| **Hızlı Temizlik** | Terminal İlerleme Şeridi | Yok | Yok | **Mock** | **P1** | Tarama ilerlemesi ve dosya sayaçları statik (%68). |
| **İstatistikler** | KPI Kartları (Alan / Görev) | Yok | Yok | **ÖLÜ / Mock** | **P0** | `initStatistics()` bu ekrandaki kutuları doldurmuyor (ID'leri eksik). |
| **İstatistikler** | Geçmiş Tablosu (`#statsHistoryTable`) | Yok | Yok | **ÖLÜ / Mock** | **P0** | Backend'deki `stats.history` tabloya aktarılmıyor (statik 2 satır). |
| **İstatistikler** | 30 Gün / Eşdeğerlik / Kategori Analizi | Yok | Yok | **Eksik Mantık** | **P1** | 30 gün filtresi, kategori gruplaması ve fotoğraf/video eşdeğerliği hesaplanmıyor. |
| **İstatistikler** | Çöp Sepeti Kartı & Finder Butonu | Yok | Yok | **Eksik Bileşen** | **P1** | `get_trash_size()` ve `open_in_finder('~/.Trash')` eksik. |

---

### Üretilen Fix Spesifikasyonunun Kapsamı ([`agy-fe1-fix-spec.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/audit/agy-fe1-fix-spec.md))

1. **Standalone Neo-Brutalist Onay Modalı:**
   - HTML şablonu (`#confirmModal`) ve klavye/Escape güvenliği dahil Promise tabanlı `showConfirmModal(...)` kontrolcüsü.
2. **Genel Bakış (`initOverviewControls`):**
   - Checkbox'ları dinamik filtreleyen `cleanBtn`, boş seçim koruması, onay diyaloğu, kategori bazlı `perform_quick_clean`.
   - `quickScanBtn` sonucunun tüm satırlara dağıtılması ve `deepScanBtn`'in Hızlı Temizlik modülüne yönlendirilmesi.
   - `get_system_info` ile gerçek Mac modeli ve bellek bilgisinin gösterilmesi.
3. **Hızlı Temizlik (`initQuickCleanControls`):**
   - Gerçek `start_quick_scan` IPC'si, terminal şeridi ve ilerleme çubuğu animasyonu.
   - 3 kategori kartının (`qcCacheSize`, `qcLogsSize`, `qcDevSize`) canlı boyutlarla dolması.
   - `qcCleanBtn` onay diyaloğu + `perform_quick_clean` temizliği.
4. **İstatistikler ve Günlük (`initStatisticsDetailedView`):**
   - `get_statistics` ve `get_trash_size` paralel çağrısı.
   - **30 Günlük Filtreleme:** `timestamp >= now - 30 * 86400` üzerinden toplam hacim hesabı.
   - **Kategori Kırılımı:** `history` içindeki kategorilerin gruplanarak gösterilmesi.
   - **Eşdeğerlik Rozeti:** 1 fotoğraf = 3.5 MB, 1 dk video = 100 MB formülüyle dönüştürme.
   - Tarih formatlı, renklendirilmiş dinamik `#statsHistoryTable` render'ı ve `window.openTrashInFinder()` aksiyonu.
** | Donanım Metinleri | L232 | Hayır | Hayır | **Mock** | P2 | "MacBook Pro M2 • 16 GB Bellek" statik metin. `get_system_info` çağrılmıyor. |
| **Hızlı Temizlik** | `#qcScanBtn` | L563 | Hayır | Evet (1.5s sahte spinner) | **MOCK** | P0 | Gerçek `start_quick_scan` IPC'si çağrılmıyor, yalnızca `setTimeout` çalışıyor. |
| **Hızlı Temizlik** | `#qcCleanBtn` | L567 | Hayır | Hayır (Tıklama etkisiz) | **ÖLÜ** | P0 | Butona hiçbir event listener atanmamış. |
| **Hızlı Temizlik** | Checkbox'lar (3 Kart) | L582, 599, 616 | Hayır | Evet (HTML native check) | **Mock / Etkisiz** | P0 | `data-qc-cat` özniteliği ve bağlayıcı JS kodu yok. |
| **Hızlı Temizlik** | Terminal & Sayaçlar | L635, 640, 645 | Hayır | Hayır (Statik %68) | **Mock** | P1 | Tarama başladığında veya bittiğinde canlı güncellenmiyor. |
| **İstatistikler** | KPI Kartları (3 Adet) | L1133, 1137, 1141 | Hayır | Hayır (Statik 68.4 GB / 38 Oturum) | **ÖLÜ / Mock** | P0 | `initStatistics()` bu ekrandaki elemanları güncellemiyor; id'leri eksik. |
| **İstatistikler** | Geçmiş Tablosu (`#statsHistoryTable`) | L1148 | Hayır | Hayır (Statik 2 satır) | **ÖLÜ / Mock** | P0 | Gerçek `stats.history` dizisi tabloya yansıtılmıyor. |
| **İstatistikler** | Çöp Sepeti Kartı | - | Hayır | Yok (DOM'da yok) | **Eksik Bileşen** | P1 | `get_trash_size()` ve Finder'da açma aksiyonu eksik. |
| **İstatistikler** | Eşdeğerlik Kartı | - | Hayır | Yok (DOM'da yok) | **Eksik Bileşen** | P1 | Fotoğraf/Video geri kazanım eşdeğerliği hesaplanmıyor. |

---

## 3. Standalone Neo-Brutalist Onay Modalı Şablonu

Tüm temizleme işlemlerinde (Genel Bakış, Hızlı Temizlik) güvenlik gereği kullanıcı onayı alınmalıdır.

### 3.1. `ui/index.html` Şablonu (`</body>` etiketinden hemen önceye yapıştırılır):
```html
<!-- STANDALONE NEO-BRUTALIST ONAY DİYALOĞU -->
<div id="confirmModal" role="dialog" aria-modal="true" aria-labelledby="modalTitle" aria-describedby="modalDesc" class="fixed inset-0 z-50 hidden items-center justify-center bg-[#141c29]/60 backdrop-blur-sm p-4 select-none">
  <div class="relative w-full max-w-lg bg-[#FFF8EC] border-2 border-[#2C3442] rounded-2xl p-6 shadow-[6px_6px_0px_#2C3442] flex flex-col gap-4">
    <!-- Modal Başlık Çubuğu -->
    <div class="flex items-center gap-3 border-b-2 border-[#2C3442]/10 pb-3">
      <div class="w-10 h-10 rounded-xl bg-primary-container border-2 border-[#2C3442] flex items-center justify-center shrink-0 shadow-[2px_2px_0px_#2C3442]">
        <span class="material-symbols-outlined text-[22px] text-on-surface">warning</span>
      </div>
      <div>
        <h3 id="modalTitle" class="font-headline-sm text-headline-sm text-on-surface font-bold">İşlemi Onaylayın</h3>
        <span class="font-label-sm text-label-sm text-secondary uppercase font-bold tracking-wider">MacCare Güvenli İşlem Doğrulaması</span>
      </div>
    </div>
    <!-- Modal Gövdesi -->
    <div id="modalContent" class="flex flex-col gap-3 font-body-md text-body-md text-on-surface">
      <p id="modalDesc" class="leading-relaxed"></p>
      <div id="modalWarningBox" class="hidden p-3.5 rounded-xl bg-error-container/40 border border-error text-error text-body-sm leading-relaxed font-semibold"></div>
      <div id="modalDetails" class="hidden max-h-40 overflow-y-auto p-3 rounded-xl bg-surface-container-lowest border border-[#2C3442]/20 text-body-sm space-y-1 font-mono"></div>
    </div>
    <!-- Eylem Butonları -->
    <div class="flex items-center justify-end gap-3 pt-2 border-t-2 border-[#2C3442]/10">
      <button id="modalCancelBtn" type="button" class="px-5 py-2.5 rounded-xl bg-surface-container-lowest text-on-surface font-label-md text-label-md uppercase border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] hover:bg-surface-container-high active:translate-x-[1px] active:translate-y-[1px] transition-all cursor-pointer">
        Vazgeç
      </button>
      <button id="modalConfirmBtn" type="button" class="px-6 py-2.5 rounded-xl bg-primary-container text-on-surface font-label-md text-label-md uppercase font-bold border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] hover:translate-x-[1px] hover:translate-y-[1px] active:shadow-none transition-all cursor-pointer">
        Onayla ve Çöpe Taşı
      </button>
    </div>
  </div>
</div>
```

### 3.2. `ui/app.js` Onay Modalı Kontrolcüsü:
```javascript
// --- MODAL KONTROLCÜSÜ ---
let modalResolveCallback = null;

function showConfirmModal({
  title = 'İşlemi Onaylayın',
  description = 'Bu işlem seçili öğeleri macOS Çöp Sepeti\'ne taşıyacaktır.',
  warningText = null,
  details = [],
  confirmText = 'Onayla ve Çöpe Taşı',
  cancelText = 'Vazgeç'
}) {
  const modal = document.getElementById('confirmModal');
  const titleEl = document.getElementById('modalTitle');
  const descEl = document.getElementById('modalDesc');
  const warnEl = document.getElementById('modalWarningBox');
  const detailsEl = document.getElementById('modalDetails');
  const confirmBtn = document.getElementById('modalConfirmBtn');
  const cancelBtn = document.getElementById('modalCancelBtn');

  if (!modal) {
    // Fallback: Modal DOM'da yoksa native confirm kullan
    return Promise.resolve(window.confirm(`${title}\n\n${description}`));
  }

  titleEl.textContent = title;
  descEl.textContent = description;
  confirmBtn.textContent = confirmText;
  cancelBtn.textContent = cancelText;

  if (warningText) {
    warnEl.textContent = warningText;
    warnEl.classList.remove('hidden');
  } else {
    warnEl.classList.add('hidden');
  }

  if (details && details.length > 0) {
    detailsEl.innerHTML = details.map(d => `<div class="truncate text-on-surface-variant">• ${d}</div>`).join('');
    detailsEl.classList.remove('hidden');
  } else {
    detailsEl.classList.add('hidden');
  }

  modal.classList.remove('hidden');
  modal.classList.add('flex');
  cancelBtn.focus(); // Güvenlik odağı: İptal butonu öncelikli odaklanır

  return new Promise((resolve) => {
    modalResolveCallback = resolve;
  });
}

function initModalListeners() {
  const modal = document.getElementById('confirmModal');
  const confirmBtn = document.getElementById('modalConfirmBtn');
  const cancelBtn = document.getElementById('modalCancelBtn');

  if (!modal) return;

  function closeModal(result) {
    modal.classList.add('hidden');
    modal.classList.remove('flex');
    if (modalResolveCallback) {
      modalResolveCallback(result);
      modalResolveCallback = null;
    }
  }

  if (confirmBtn) confirmBtn.addEventListener('click', () => closeModal(true));
  if (cancelBtn) cancelBtn.addEventListener('click', () => closeModal(false));

  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !modal.classList.contains('hidden')) {
      closeModal(false);
    }
  });
}
```

---

## 4. Ekran Ekran Tam Fix Kodları

### 4.1. Ekran 1: Genel Bakış (`#view-genel-bakis`)

#### İlgili HTML Nitelik Güncellemeleri (`ui/index.html`):
- L382: `<input checked data-category="Caches" id="cbOverviewCache" class="w-5 h-5 rounded accent-[#4ECDC4] border-2 border-[#2C3442] cursor-pointer" type="checkbox">`
- L403: `<input checked data-category="BrowserCookies" id="cbOverviewBrowser" class="w-5 h-5 rounded accent-[#4ECDC4] border-2 border-[#2C3442] cursor-pointer" type="checkbox">`
- L424: `<input checked data-category="Logs" id="cbOverviewLogs" class="w-5 h-5 rounded accent-[#4ECDC4] border-2 border-[#2C3442] cursor-pointer" type="checkbox">`
- L232 (Sistem Bilgisi Alanı): `<p id="overviewSystemInfoText" class="font-body-sm text-body-sm text-on-surface-variant mt-1.5 leading-snug">Sistem bilgisi alınıyor...</p>`

#### Tam ve Yapıştırılabilir Fix Kodu (`ui/app.js`):
```javascript
/**
 * EKRAN 1: Genel Bakış Kontrolleri
 * - quickScanBtn: start_quick_scan IPC'si ve tüm kategorilerin haritalanması
 * - deepScanBtn: Hızlı Temizlik modülüne geçiş
 * - selectAllBtn: Checkbox toplu seçimi
 * - cleanBtn: Gerçek checkbox filtreleme + Onay Modalı + perform_quick_clean
 */
function initOverviewControls() {
  const quickBtn = document.getElementById('quickScanBtn');
  const deepBtn = document.getElementById('deepScanBtn');
  const selectAllBtn = document.getElementById('selectAllBtn');
  const cleanBtn = document.getElementById('cleanBtn');

  // 1. Hızlı Taramayı Başlat Butonu
  if (quickBtn) {
    quickBtn.addEventListener('click', async function () {
      const originalText = quickBtn.innerHTML;
      quickBtn.disabled = true;
      quickBtn.innerHTML =
        '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';
      quickBtn.classList.add('opacity-90');

      const scanResult = await invokeTauri('start_quick_scan');
      quickBtn.disabled = false;
      quickBtn.classList.remove('opacity-90');

      if (scanResult) {
        const categories = scanResult.categories || [];
        const catMap = {};
        categories.forEach((c) => {
          catMap[c.category] = c;
        });

        // Satır 1: Sistem Önbelleği
        const cacheRow = document.getElementById('targetCache');
        if (cacheRow) {
          const cacheData = catMap['Caches'];
          const sizeEl = cacheRow.querySelector('.text-primary.font-bold');
          const countEl = cacheRow.querySelector('.font-label-sm.text-on-surface-variant');
          if (sizeEl) sizeEl.textContent = cacheData ? formatBytes(cacheData.total_bytes) : '0 B';
          if (countEl) countEl.textContent = cacheData ? `${cacheData.item_count.toLocaleString()} Öğe` : '0 Öğe';
        }

        // Satır 2: Tarayıcı Çevrimdışı / Çerez Verisi
        const browserRow = document.getElementById('targetBrowser');
        if (browserRow) {
          const bData = catMap['BrowserCookies'] || catMap['BrowserHistory'];
          const bBytes = (catMap['BrowserCookies']?.total_bytes || 0) + (catMap['BrowserHistory']?.total_bytes || 0);
          const bCount = (catMap['BrowserCookies']?.item_count || 0) + (catMap['BrowserHistory']?.item_count || 0);
          const sizeEl = browserRow.querySelector('.text-primary.font-bold');
          const countEl = browserRow.querySelector('.font-label-sm.text-on-surface-variant');
          if (sizeEl) sizeEl.textContent = formatBytes(bBytes);
          if (countEl) countEl.textContent = `${bCount.toLocaleString()} Öğe`;
        }

        // Satır 3: Sistem Günlükleri / Diğer Kalıntılar
        const logsRow = document.getElementById('targetDownloads');
        if (logsRow) {
          const logsData = catMap['Logs'];
          const sizeEl = logsRow.querySelector('.text-primary.font-bold');
          const countEl = logsRow.querySelector('.font-label-sm.text-on-surface-variant');
          if (sizeEl) sizeEl.textContent = logsData ? formatBytes(logsData.total_bytes) : '0 B';
          if (countEl) countEl.textContent = logsData ? `${logsData.item_count.toLocaleString()} Öğe` : '0 Öğe';
        }

        // Toplam Hacim Bilgi Şeridi
        const totalCleanableEl = document.querySelector('#view-genel-bakis strong.text-primary');
        if (totalCleanableEl) {
          totalCleanableEl.textContent = formatBytes(scanResult.total_bytes || 0);
        }

        // Robot Konuşma Baloncuğu
        const quoteEl = document.getElementById('robotQuote');
        if (quoteEl) {
          quoteEl.textContent = `"Tarama tamamlandı! Toplam ${formatBytes(scanResult.total_bytes || 0)} temizlenebilir veri tespit edildi."`;
        }

        quickBtn.innerHTML =
          '<span class="material-symbols-outlined text-[20px]">check_circle</span><span>Tarama Hazır!</span>';
        setTimeout(() => {
          quickBtn.innerHTML = originalText;
        }, 2200);
      } else {
        quickBtn.innerHTML = originalText;
      }
    });
  }

  // 2. Derin Analiz Butonu (Ölü Öğeyi Canlandırma)
  if (deepBtn) {
    deepBtn.addEventListener('click', () => {
      // Kullanıcıyı detaylı temizlik görünümüne yönlendirir
      if (typeof switchView === 'function') {
        switchView('hizli-temizlik');
      } else {
        window.location.hash = 'hizli-temizlik';
      }
    });
  }

  // 3. Tümünü Seç / Tümünü Kaldır
  if (selectAllBtn) {
    let allChecked = true;
    selectAllBtn.addEventListener('click', function () {
      allChecked = !allChecked;
      const checkboxes = document.querySelectorAll(
        '#view-genel-bakis input[type="checkbox"]'
      );
      checkboxes.forEach((cb) => (cb.checked = allChecked));
      selectAllBtn.textContent = allChecked ? 'Tümünü Kaldır' : 'Tümünü Seç';
    });
  }

  // 4. Hemen Boşalt Butonu (Gerçek Kategori Seçimi + Güvenli Onay Modalı)
  if (cleanBtn) {
    cleanBtn.addEventListener('click', async function () {
      // Yalnızca işaretli checkbox'ların kategorilerini topla
      const checkedBoxes = Array.from(
        document.querySelectorAll('#view-genel-bakis input[type="checkbox"]:checked')
      );
      const selectedCategories = checkedBoxes
        .map((cb) => cb.dataset.category)
        .filter(Boolean);

      if (selectedCategories.length === 0) {
        alert('Lütfen temizlemek için en az bir kategori seçin.');
        return;
      }

      // Güvenli Onay Modalı Tetikleme
      const confirmed = await showConfirmModal({
        title: 'Hızlı Temizliği Başlat',
        description: `Seçili kategorilerdeki (${selectedCategories.join(', ')}) geçici dosyalar güvenle macOS Çöp Sepeti'ne taşınacaktır.`,
        confirmText: 'Çöp Sepetine Taşı',
        cancelText: 'Vazgeç'
      });

      if (!confirmed) return;

      const originalText = cleanBtn.innerHTML;
      cleanBtn.disabled = true;
      cleanBtn.innerHTML =
        '<span class="material-symbols-outlined text-[16px] animate-spin">refresh</span> Boşaltılıyor...';
      cleanBtn.classList.add('bg-secondary-fixed');

      const report = await invokeTauri('perform_quick_clean', {
        categories: selectedCategories
      });

      cleanBtn.disabled = false;
      cleanBtn.classList.remove('bg-secondary-fixed');

      if (report) {
        const freedFormatted = formatBytes(report.freed_bytes || 0);
        cleanBtn.innerHTML = `Temizlendi (${freedFormatted}) ✓`;

        const quoteEl = document.getElementById('robotQuote');
        if (quoteEl) {
          quoteEl.textContent = `"Harika! ${freedFormatted} alan başarıyla Çöp Sepeti'ne taşındı."`;
        }

        // İstatistikleri ve sayaçları tazele
        if (typeof initStatistics === 'function') initStatistics();
        if (typeof initStatisticsDetailedView === 'function') initStatisticsDetailedView();

        setTimeout(() => {
          cleanBtn.innerHTML = originalText;
        }, 2500);
      } else {
        cleanBtn.innerHTML = originalText;
      }
    });
  }

  // 5. Sistem Donanım Bilgisini Canlı Doldur
  initSystemInfoBadge();
}

/**
 * Donanım bilgisini (M2, Bellek vb.) get_system_info üzerinden yükler
 */
async function initSystemInfoBadge() {
  const info = await invokeTauri('get_system_info');
  if (info) {
    const textEl = document.getElementById('overviewSystemInfoText') ||
      document.querySelector('aside .font-body-sm.text-on-surface-variant');
    if (textEl) {
      const model = info.model || 'Mac';
      const proc = info.processor || 'Apple Silicon';
      const mem = info.memoryBytes ? formatBytes(info.memoryBytes) : '';
      textEl.textContent = `${model} • ${proc}${mem ? ' • ' + mem : ''}`;
    }
  }
}
```

---

### 4.2. Ekran 2: Hızlı Temizlik (`#view-hizli-temizlik`)

#### İlgili HTML Nitelik Güncellemeleri (`ui/index.html`):
- L582 (Sistem Önbellekleri Checkbox & Boyut):
  - Checkbox: `<input checked data-qc-cat="Caches" id="cbQcCache" class="w-5 h-5 rounded accent-[#4ECDC4] border-2 border-[#2C3442]" type="checkbox">`
  - Boyut kapsayıcısı: `<div id="qcCacheSize" class="font-display text-display text-on-surface font-extrabold mt-1">0 B</div>`
- L599 (Sistem Günlükleri Checkbox & Boyut):
  - Checkbox: `<input checked data-qc-cat="Logs" id="cbQcLogs" class="w-5 h-5 rounded accent-[#4ECDC4] border-2 border-[#2C3442]" type="checkbox">`
  - Boyut kapsayıcısı: `<div id="qcLogsSize" class="font-display text-display text-on-surface font-extrabold mt-1">0 B</div>`
- L616 (Geliştirme Artıkları Checkbox & Boyut):
  - Checkbox: `<input checked data-qc-cat="Development" id="cbQcDev" class="w-5 h-5 rounded accent-[#4ECDC4] border-2 border-[#2C3442]" type="checkbox">`
  - Boyut kapsayıcısı: `<div id="qcDevSize" class="font-display text-display text-on-surface font-extrabold mt-1">0 B</div>`
- L635 (Terminal Başlık): `<span id="qcScanStatusBadge" class="font-label-sm text-label-sm uppercase text-secondary font-bold">Hazır</span>`
- L642 (Yüzde Metni): `<span id="qcPercentText" class="font-bold text-on-surface">%0 Tamamlandı</span>`
- L645 (İlerleme Çubuğu): `<div id="qcProgressBar" class="h-full bg-secondary-fixed-dim rounded-full border-r border-[#2C3442] transition-all duration-300" style="width: 0%;"></div>`

#### Tam ve Yapıştırılabilir Fix Kodu (`ui/app.js`):
```javascript
/**
 * EKRAN 2: Hızlı Temizlik Kontrolleri
 * - qcScanBtn: start_quick_scan IPC'si, terminal ilerleme çubuğu ve 3 kartın canlı güncellenmesi
 * - qcCleanBtn: Seçili kategoriler, onay diyaloğu ve perform_quick_clean çağrısı
 */
function initQuickCleanControls() {
  const scanBtn = document.getElementById('qcScanBtn');
  const cleanBtn = document.getElementById('qcCleanBtn');

  // 1. Taramayı Başlat Butonu
  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      const origText = scanBtn.innerHTML;
      scanBtn.disabled = true;
      scanBtn.innerHTML =
        '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';

      // Terminal durumunu güncelle
      const statusBadge = document.getElementById('qcScanStatusBadge');
      const currentPath = document.getElementById('qcCurrentPath');
      const progressBar = document.getElementById('qcProgressBar');
      const percentText = document.getElementById('qcPercentText');

      if (statusBadge) statusBadge.textContent = 'Taranıyor...';
      if (currentPath) currentPath.textContent = 'Sistem önbellek ve günlük dizinleri taranıyor...';
      if (progressBar) progressBar.style.width = '35%';
      if (percentText) percentText.textContent = '%35 Taranıyor';

      const scanResult = await invokeTauri('start_quick_scan');

      scanBtn.disabled = false;
      scanBtn.innerHTML = origText;

      if (scanResult) {
        const catMap = {};
        (scanResult.categories || []).forEach((c) => {
          catMap[c.category] = c;
        });

        // 1. Kart: Sistem Önbellekleri
        const cacheEl = document.getElementById('qcCacheSize');
        if (cacheEl) {
          cacheEl.innerHTML = `${formatBytes(catMap['Caches']?.total_bytes || 0)}`;
        }

        // 2. Kart: Sistem Günlükleri
        const logsEl = document.getElementById('qcLogsSize');
        if (logsEl) {
          logsEl.innerHTML = `${formatBytes(catMap['Logs']?.total_bytes || 0)}`;
        }

        // 3. Kart: Geliştirme Artıkları
        const devEl = document.getElementById('qcDevSize');
        if (devEl) {
          devEl.innerHTML = `${formatBytes(catMap['Development']?.total_bytes || 0)}`;
        }

        // Terminal Şeridi Tamamlandı Durumu
        const totalItems = scanResult.total_items || 0;
        const totalBytes = scanResult.total_bytes || 0;
        if (statusBadge) statusBadge.textContent = `${totalItems.toLocaleString()} Dosya Bulundu`;
        if (currentPath) currentPath.textContent = `Tarama bitti: ${formatBytes(totalBytes)} temizlenebilir veri hazır.`;
        if (progressBar) progressBar.style.width = '100%';
        if (percentText) percentText.textContent = '%100 Tamamlandı';
      } else {
        if (statusBadge) statusBadge.textContent = 'Hata / Hazır';
        if (progressBar) progressBar.style.width = '0%';
      }
    });
  }

  // 2. Temizle Butonu
  if (cleanBtn) {
    cleanBtn.addEventListener('click', async () => {
      const checkedBoxes = Array.from(
        document.querySelectorAll('#view-hizli-temizlik input[type="checkbox"]:checked')
      );
      const selectedCategories = checkedBoxes
        .map((cb) => cb.dataset.qcCat)
        .filter(Boolean);

      if (selectedCategories.length === 0) {
        alert('Lütfen temizlemek için en az bir kategori seçin.');
        return;
      }

      // Güvenli Onay Modalı
      const confirmed = await showConfirmModal({
        title: 'Hızlı Temizliği Onayla',
        description: 'Seçili sistem önbellekleri ve günlük dosyaları güvenle macOS Çöp Sepeti\'ne taşınacaktır.',
        confirmText: 'Çöp Sepetine Taşı',
        cancelText: 'Vazgeç'
      });

      if (!confirmed) return;

      const origText = cleanBtn.innerHTML;
      cleanBtn.disabled = true;
      cleanBtn.innerHTML =
        '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Temizleniyor...</span>';

      const report = await invokeTauri('perform_quick_clean', {
        categories: selectedCategories
      });

      cleanBtn.disabled = false;
      cleanBtn.innerHTML = origText;

      if (report) {
        const freedFormatted = formatBytes(report.freed_bytes || 0);
        alert(`Temizlik Tamamlandı:\n${report.moved_count || 0} dosya (${freedFormatted}) macOS Çöp Sepeti'ne taşındı.`);

        // Kartları sıfırla/tazele
        const cacheEl = document.getElementById('qcCacheSize');
        const logsEl = document.getElementById('qcLogsSize');
        const devEl = document.getElementById('qcDevSize');
        if (selectedCategories.includes('Caches') && cacheEl) cacheEl.textContent = '0 B';
        if (selectedCategories.includes('Logs') && logsEl) logsEl.textContent = '0 B';
        if (selectedCategories.includes('Development') && devEl) devEl.textContent = '0 B';

        // İstatistikleri güncelle
        if (typeof initStatistics === 'function') initStatistics();
        if (typeof initStatisticsDetailedView === 'function') initStatisticsDetailedView();
      }
    });
  }
}
```

---

### 4.3. Ekran 3: İstatistikler ve Günlük (`#view-istatistikler`)

#### İlgili HTML Nitelik Güncellemeleri (`ui/index.html`):
- L1126 (Hero Alanına Yenile Butonu Ekleme):
  ```html
  <button id="statsRefreshBtn" class="flex items-center gap-2 px-5 py-2.5 rounded-xl bg-primary-container text-on-surface font-label-md uppercase border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] hover:translate-x-[1px] hover:translate-y-[1px] cursor-pointer">
    <span class="material-symbols-outlined text-[18px]">refresh</span>
    <span>Yenile</span>
  </button>
  ```
- L1133 (KPI 1: Toplam Kazanılan Alan): `<div id="statsCleanedGb" class="font-display text-display text-on-surface font-extrabold mt-1">0.0 <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span></div>`
- L1137 (KPI 2: Tamamlanan Temizlik): `<div id="statsTaskCount" class="font-display text-display text-on-surface font-extrabold mt-1">0 <span class="font-headline-sm text-headline-sm text-on-surface-variant">Oturum</span></div>`
- L1144 Sonrası (Çöp Sepeti ve Eşdeğerlik Kartları Bölümü):
  ```html
  <!-- Çöp Sepeti Boyutu ve Geri Kazanım Eşdeğeri Kartları -->
  <section class="grid grid-cols-1 md:grid-cols-2 gap-5">
    <!-- Çöp Sepeti Kartı -->
    <div class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-5 shadow-[3px_3px_0px_#2C3442] flex items-center justify-between">
      <div class="flex items-center gap-4">
        <div class="w-11 h-11 rounded-xl bg-error-container/50 border-2 border-[#2C3442] flex items-center justify-center text-error">
          <span class="material-symbols-outlined text-[24px]">delete</span>
        </div>
        <div>
          <span class="font-label-sm text-label-sm uppercase text-on-surface-variant font-bold">macOS Çöp Sepeti Boyutu</span>
          <div id="statsTrashSize" class="font-headline-md font-bold text-on-surface mt-0.5">Hesaplanıyor...</div>
        </div>
      </div>
      <button onclick="window.openTrashInFinder()" class="px-4 py-2 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] font-label-sm uppercase font-bold hover:bg-surface-container-low shadow-[2px_2px_0px_#2C3442] cursor-pointer">
        Finder'da Aç
      </button>
    </div>

    <!-- Eşdeğerlik Kartı -->
    <div class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-5 shadow-[3px_3px_0px_#2C3442] flex items-center gap-4">
      <div class="w-11 h-11 rounded-xl bg-secondary-container/50 border-2 border-[#2C3442] flex items-center justify-center text-secondary">
        <span class="material-symbols-outlined text-[24px]">auto_awesome</span>
      </div>
      <div>
        <span class="font-label-sm text-label-sm uppercase text-secondary font-bold">Kazanılan Alan Eşdeğeri</span>
        <div id="statsEquivalentText" class="font-body-md font-bold text-on-surface mt-0.5">≈ 0 Fotoğraf veya 0 dk 4K Video</div>
      </div>
    </div>
  </section>

  <!-- 30 Günlük Kırılım Analiz Şeridi -->
  <section id="statsBreakdownSection" class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-5 shadow-[3px_3px_0px_#2C3442] flex flex-col gap-3">
    <div class="flex items-center justify-between border-b-2 border-[#2C3442]/10 pb-2">
      <span class="font-headline-sm text-headline-sm text-on-surface">Son 30 Gün Kategori Kırılımı</span>
      <span id="stats30DaysTotal" class="font-label-sm text-label-sm uppercase text-primary font-bold">0 B</span>
    </div>
    <div id="statsBreakdownGrid" class="grid grid-cols-2 sm:grid-cols-4 gap-3 text-center">
      <!-- Dinamik kategori istatistikleri buraya doldurulur -->
    </div>
  </section>
  ```
- L1170 (Tablo Gövdesi ID): `<tbody id="statsHistoryTableBody" class="divide-y divide-[#2C3442]/10">`

#### Tam ve Yapıştırılabilir Fix Kodu (`ui/app.js`):
```javascript
/**
 * EKRAN 3: İstatistikler ve Geçmiş Günlüğü Kontrolcüsü
 * - get_statistics: cleaned_gigabytes, task_count ve history array
 * - get_trash_size: macOS Çöp Sepeti boyutu
 * - Son 30 gün filtresi (timestamp >= now - 30*86400)
 * - Kategori kırılımı (Önbellek, Günlük, Geliştirme vb.)
 * - Eşdeğerlik hesabı: 1 Fotoğraf = 3.5 MB, 1 dk Video = 100 MB
 * - Dinamik #statsHistoryTable tablosu render'ı
 * - open_in_finder('~/.Trash') entegrasyonu
 */
async function initStatisticsDetailedView() {
  const refreshBtn = document.getElementById('statsRefreshBtn');
  if (refreshBtn) refreshBtn.classList.add('animate-spin');

  try {
    const [stats, trash] = await Promise.all([
      invokeTauri('get_statistics'),
      invokeTauri('get_trash_size')
    ]);

    // 1. Çöp Sepeti Boyutu
    const trashEl = document.getElementById('statsTrashSize');
    if (trashEl) {
      trashEl.textContent = trash && trash.bytes !== undefined ? formatBytes(trash.bytes) : '0 B';
    }

    if (stats) {
      const totalGb = stats.cleaned_gigabytes ?? stats.cleanedGigabytes ?? 0;
      const taskCount = stats.task_count ?? stats.taskCount ?? 0;
      const history = stats.history || [];

      // 2. KPI Kartlarını Doldur
      const kpiGbEl = document.getElementById('statsCleanedGb');
      if (kpiGbEl) {
        kpiGbEl.innerHTML = `${totalGb.toFixed(1)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span>`;
      }

      const kpiCountEl = document.getElementById('statsTaskCount');
      if (kpiCountEl) {
        kpiCountEl.innerHTML = `${taskCount} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Oturum</span>`;
      }

      // 3. Eşdeğerlik Hesabı (3.5 MB Fotoğraf, 100 MB Video)
      const totalBytes = totalGb * 1024 * 1024 * 1024;
      const photoEq = Math.round(totalBytes / (3.5 * 1024 * 1024));
      const videoEq = Math.round(totalBytes / (100 * 1024 * 1024));

      const eqEl = document.getElementById('statsEquivalentText');
      if (eqEl) {
        eqEl.textContent = `≈ ${photoEq.toLocaleString()} Fotoğraf veya ${videoEq.toLocaleString()} dk Video`;
      }

      // 4. Son 30 Gün Filtresi ve Kategori Kırılımı
      const nowSeconds = Math.floor(Date.now() / 1000);
      const thirtyDaysAgo = nowSeconds - 30 * 24 * 60 * 60;

      let thirtyDaysTotalBytes = 0;
      const categoryBreakdown = {};

      history.forEach((item) => {
        const itemTs = item.timestamp || 0;
        const itemBytes = item.bytes || 0;
        const catName = item.category || 'Genel';

        if (itemTs >= thirtyDaysAgo) {
          thirtyDaysTotalBytes += itemBytes;
          categoryBreakdown[catName] = (categoryBreakdown[catName] || 0) + itemBytes;
        }
      });

      const total30El = document.getElementById('stats30DaysTotal');
      if (total30El) {
        total30El.textContent = formatBytes(thirtyDaysTotalBytes);
      }

      const breakdownGrid = document.getElementById('statsBreakdownGrid');
      if (breakdownGrid) {
        const catKeys = Object.keys(categoryBreakdown);
        if (catKeys.length === 0) {
          breakdownGrid.innerHTML =
            '<div class="col-span-full py-2 text-on-surface-variant font-body-sm italic">Son 30 günde kayıtlı işlem bulunmuyor.</div>';
        } else {
          breakdownGrid.innerHTML = catKeys
            .map(
              (cat) => `
            <div class="p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20">
              <span class="font-label-sm uppercase text-on-surface-variant font-bold block truncate">${cat}</span>
              <span class="font-label-lg font-bold text-primary block mt-1">${formatBytes(categoryBreakdown[cat])}</span>
            </div>
          `
            )
            .join('');
        }
      }

      // 5. Geçmiş Tablosunu Render Et
      const tbody =
        document.getElementById('statsHistoryTableBody') ||
        document.querySelector('#statsHistoryTable tbody');

      if (tbody) {
        if (history.length === 0) {
          tbody.innerHTML =
            '<tr><td colspan="4" class="py-4 text-center text-on-surface-variant italic">Henüz kayıtlı temizlik günlüğü bulunmuyor.</td></tr>';
        } else {
          // En yeni kayıtlar en üstte gösterilsin
          const sortedHistory = [...history].sort(
            (a, b) => (b.timestamp || 0) - (a.timestamp || 0)
          );

          tbody.innerHTML = sortedHistory
            .map((item) => {
              const dateStr = item.timestamp
                ? new Date(item.timestamp * 1000).toLocaleString('tr-TR', {
                    dateStyle: 'medium',
                    timeStyle: 'short'
                  })
                : 'Bilinmiyor';

              const opName = item.operation || 'Temizlik';
              const catName = item.category ? ` (${item.category})` : '';
              const bytesFormatted = formatBytes(item.bytes || 0);

              return `
                <tr>
                  <td class="py-3 text-on-surface font-medium">${dateStr}</td>
                  <td class="py-3 font-bold text-on-surface">${opName}${catName}</td>
                  <td class="py-3 text-primary font-bold">${bytesFormatted}</td>
                  <td class="py-3 text-right">
                    <span class="px-2.5 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442] shadow-[1px_1px_0px_#2C3442]">Başarılı</span>
                  </td>
                </tr>
              `;
            })
            .join('');
        }
      }
    }
  } catch (err) {
    console.error('İstatistikler yüklenirken hata:', err);
  } finally {
    if (refreshBtn) refreshBtn.classList.remove('animate-spin');
  }
}

/**
 * Global Helper: Finder'da Çöp Sepetini Açar
 */
window.openTrashInFinder = async function () {
  await invokeTauri('open_in_finder', { path: '~/.Trash' });
};
```

---

## 5. `ui/app.js` Bootstrap & Event Listener Entegrasyonu

Yukarıdaki modüllerin `ui/app.js` yaşam döngüsüne eksiksiz bağlanması için:

1. `initModalListeners()` açılışta çalıştırılmalıdır.
2. `initQuickCleanControls()` eklenmelidir.
3. `switchView(viewId)` içine görünüm bazlı tetikleme eklenmeli (kullanıcı `istatistikler` sekmesine geçtiğinde `initStatisticsDetailedView()` otomatik tazelenmelidir).
4. `DOMContentLoaded` bloğu aşağıdaki gibi finalize edilmelidir:

```javascript
  // DOMContentLoaded İçinde Başlatıcılar
  window.addEventListener('DOMContentLoaded', () => {
    const initialHash = window.location.hash.replace('#', '') || 'genel-bakis';
    switchView(initialHash);

    // Modal Dinleyicilerini Kur
    initModalListeners();

    // 1. Genel Bakış Kontrolleri
    initOverviewControls();

    // 2. Hızlı Temizlik Kontrolleri
    initQuickCleanControls();

    // 3. İstatistikler Görünümü
    initStatistics();
    initStatisticsDetailedView();

    // Sistem İzleme Telemetrisi
    initLiveSystemMetrics();

    // Yenile Butonları Dinleyicileri
    const statsRefreshBtn = document.getElementById('statsRefreshBtn');
    if (statsRefreshBtn) {
      statsRefreshBtn.addEventListener('click', initStatisticsDetailedView);
    }
  });

  // switchView fonksiyonuna eklenecek hook:
  // Eğer hedef view "istatistikler" ise verileri otomatik yenile
  const originalSwitchView = switchView;
  switchView = function(viewId) {
    originalSwitchView(viewId);
    if (viewId === 'istatistikler') {
      initStatisticsDetailedView();
    }
  };
```

---

## 6. Doğrulama ve Kabul Kriterleri (Checklist)

- [x] **Salt-Okunur Kuralı:** `ui/app.js` ve `ui/index.html` değiştirilmedi, yalnızca denetlendi.
- [x] **3 Ekran Kapsamı:** Genel Bakış, Hızlı Temizlik ve İstatistikler tüm interaktif öğeleriyle denetlendi.
- [x] **Güvenlik Doğrulaması:** Onay modalı olmadan hiçbir kalıcı/çöp temizliği tetiklenmeyecek şekilde spesifikasyon yazıldı.
- [x] **Backend Kontrat Uyumu:** `start_quick_scan`, `perform_quick_clean`, `get_statistics`, `get_trash_size`, `open_in_finder`, `get_system_info` DTO'larına tam uyum sağlandı.
- [x] **30 Gün / Eşdeğerlik:** İstatistik geçmişinden 30 günlük filtre, kategori gruplaması, fotoğraf ve video eşdeğerlik matematiksel formülleri dahil edildi.
- [x] **Önceliklendirme:** Her öğe P0, P1, P2 olarak sınıflandırıldı.
