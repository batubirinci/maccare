Bu implementasyon rehberi, [`ui/index.html`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/index.html) ve [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) dosyalarını doğrudan üretime hazır hale getirmek üzere hazırlanmıştır. Tasarım dili [`notes/session-logs/stitch-design-rules.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/session-logs/stitch-design-rules.md) içindeki **Warm Retro-Tech** neo-brutalist kurallarına ve sabitlenmiş Rust backend komut kontratına %100 sadıktır.

---

# BÖLÜM 1: Ortak Altyapı ve Güvenlik/Erişilebilirlik Mimarisi

Tüm ekranların kullanacağı ortak yardımcılar ve güvenlik katmanı [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) ve [`ui/index.html`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/index.html) içine eklenir.

### 1.1. Standalone Neo-Brutalist Onay Modalı (HTML & JS)

Temizlik eylemlerinde kullanıcıyı karşılayacak onay penceresi native `window.confirm` yerine Stitch neo-brutalist kart dilinde olmalıdır.

#### `ui/index.html` (Modal İskeleti - `</body>` öncesine):
```html
<!-- STANDALONE NEO-BRUTALIST ONAY DİYALOĞU -->
<div id="confirmModal" role="dialog" aria-modal="true" aria-labelledby="modalTitle" aria-describedby="modalDesc" class="fixed inset-0 z-50 hidden items-center justify-center bg-[#141c29]/60 backdrop-blur-sm p-4">
  <div class="relative w-full max-w-lg bg-[#FFF8EC] border-2 border-[#2C3442] rounded-2xl p-6 shadow-[6px_6px_0px_#2C3442] flex flex-col gap-4">
    <!-- Header -->
    <div class="flex items-center gap-3 border-b-2 border-[#2C3442]/10 pb-3">
      <div class="w-10 h-10 rounded-xl bg-primary-container border-2 border-[#2C3442] flex items-center justify-center shrink-0">
        <span class="material-symbols-outlined text-[22px] text-on-surface">warning</span>
      </div>
      <div>
        <h3 id="modalTitle" class="font-headline-sm text-headline-sm text-on-surface font-bold">İşlemi Onaylayın</h3>
        <span class="font-label-sm text-label-sm text-secondary uppercase font-bold tracking-wider">MacCare Güvenli İşlem Doğrulaması</span>
      </div>
    </div>
    <!-- Body -->
    <div id="modalContent" class="flex flex-col gap-3 font-body-md text-body-md text-on-surface">
      <p id="modalDesc"></p>
      <div id="modalWarningBox" class="hidden p-3.5 rounded-xl bg-error-container/40 border border-error text-error text-body-sm leading-relaxed"></div>
      <div id="modalDetails" class="max-h-48 overflow-y-auto p-3 rounded-xl bg-surface-container-lowest border border-[#2C3442]/20 text-body-sm font-mono space-y-1"></div>
    </div>
    <!-- Actions -->
    <div class="flex items-center justify-end gap-3 pt-2 border-t-2 border-[#2C3442]/10">
      <button id="modalCancelBtn" class="px-5 py-2.5 rounded-xl bg-surface-container-lowest text-on-surface font-label-md text-label-md uppercase border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] hover:bg-surface-container-high transition-all cursor-pointer">
        Vazgeç
      </button>
      <button id="modalConfirmBtn" class="px-6 py-2.5 rounded-xl bg-primary-container text-on-surface font-label-md text-label-md uppercase font-bold border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] hover:translate-x-[1px] hover:translate-y-[1px] transition-all cursor-pointer">
        Onayla ve Çöpe Taşı
      </button>
    </div>
  </div>
</div>
```

#### `ui/app.js` (Modal Kontrolcüsü):
```javascript
let modalResolve = null;

function showConfirmModal({ title, description, warningText = null, details = [], confirmText = 'Onayla ve Çöpe Taşı', cancelText = 'Vazgeç' }) {
  const modal = document.getElementById('confirmModal');
  const titleEl = document.getElementById('modalTitle');
  const descEl = document.getElementById('modalDesc');
  const warnEl = document.getElementById('modalWarningBox');
  const detailsEl = document.getElementById('modalDetails');
  const confirmBtn = document.getElementById('modalConfirmBtn');
  const cancelBtn = document.getElementById('modalCancelBtn');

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
  cancelBtn.focus(); // Güvenlik odağı: varsayılan olarak Vazgeç odaklı

  return new Promise((resolve) => {
    modalResolve = resolve;
  });
}

function initModalListeners() {
  const modal = document.getElementById('confirmModal');
  const confirmBtn = document.getElementById('modalConfirmBtn');
  const cancelBtn = document.getElementById('modalCancelBtn');

  function closeModal(result) {
    modal.classList.add('hidden');
    modal.classList.remove('flex');
    if (modalResolve) {
      modalResolve(result);
      modalResolve = null;
    }
  }

  confirmBtn.addEventListener('click', () => closeModal(true));
  cancelBtn.addEventListener('click', () => closeModal(false));
  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && !modal.classList.contains('hidden')) {
      closeModal(false);
    }
  });
}
```

### 1.2. Toast / Bildirim ve Erişilebilirlik (A11y)
- Dinamik sayaç ve terminal kutularına `aria-live="polite"` ve `role="status"` tanımlanmalıdır.
- Sadece ikon içeren butonlara `aria-label="..."` eklenir.
- **Güvenlik Sabiti:** Hiçbir tarama `switchView` veya `DOMContentLoaded` sırasında tetiklenemez. Kullanıcının butona tıklaması şarttır.

---

# BÖLÜM 2: Ekran Ekran (10 Ekran) Doğrudan Uygulama Rehberi

---

### EKRAN 1: Genel Bakış (`#view-genel-bakis`)

#### 1. Mevcut Durum & Sorun
- `quickScanBtn` → `start_quick_scan` çalışıyor.
- `cleanBtn` → `perform_quick_clean` çalışıyor; **ancak sabit `["Caches","Logs","Development"]` gönderiyor, checkbox seçimlerini okumuyor.**
- Sistem donanım bilgisi metni ("MacBook Pro M2...") statik.

#### 2. `ui/index.html` Değişiklikleri
- `targetCache`, `targetBrowser`, `targetDownloads` içindeki checkbox'lara benzersiz `data-category` atayın:
  - Satır 382: `<input type="checkbox" data-category="Caches" id="cbOverviewCache" checked ...>`
  - Satır 403: `<input type="checkbox" data-category="Browser" id="cbOverviewBrowser" checked ...>`
  - Satır 424: `<input type="checkbox" data-category="Logs" id="cbOverviewLogs" checked ...>`
- Footer'daki temizleme butonuna `aria-label="Seçili kategorileri temizle"` ekleyin.

#### 3. `ui/app.js` Fonksiyonu: `initOverviewControls()` Güncellemesi
```javascript
// cleanBtn listener'ı:
cleanBtn.addEventListener('click', async function () {
  const selectedCategories = Array.from(
    document.querySelectorAll('#view-genel-bakis input[type="checkbox"]:checked')
  ).map(cb => cb.dataset.category).filter(Boolean);

  if (selectedCategories.length === 0) {
    alert('Lütfen temizlemek için en az bir kategori seçin.');
    return;
  }

  // Standalone Onay Modalı
  const confirmed = await showConfirmModal({
    title: 'Hızlı Temizliği Başlat',
    description: `Seçilen ${selectedCategories.join(', ')} kategorilerindeki geçici dosyalar macOS Çöp Sepeti'ne taşınacaktır.`,
    confirmText: 'Çöp Sepetine Taşı'
  });

  if (!confirmed) return;

  const originalText = cleanBtn.innerHTML;
  cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[16px] animate-spin">refresh</span> Boşaltılıyor...';
  
  const report = await invokeTauri('perform_quick_clean', { categories: selectedCategories });
  if (report) {
    cleanBtn.innerHTML = `Temizlendi (${formatBytes(report.freed_bytes)}) ✓`;
    const quoteEl = document.getElementById('robotQuote');
    if (quoteEl) {
      quoteEl.textContent = `"Harika! ${formatBytes(report.freed_bytes)} alan Çöp Sepeti'ne taşındı."`;
    }
    initStatistics();
  }
  setTimeout(() => { cleanBtn.innerHTML = originalText; }, 2400);
});
```

#### 4. Sistem Donanım Bilgisi Doldurma (`get_system_info`)
- `initSystemInfo()` fonksiyonu oluşturulur:
  ```javascript
  async function initSystemInfo() {
    const info = await invokeTauri('get_system_info');
    if (info) {
      const bottomTrayDesc = document.querySelector('aside .font-body-sm.text-on-surface-variant');
      if (bottomTrayDesc) {
        bottomTrayDesc.textContent = `${info.model} • ${info.processor} • ${formatBytes(info.memoryBytes)} Bellek`;
      }
    }
  }
  ```

---

### EKRAN 2: Hızlı Temizlik (`#view-hizli-temizlik`)

#### 1. Mevcut Durum & Hedef
- `qcScanBtn` ve `qcCleanBtn` mock animasyonda.
- Hedef: `start_quick_scan` ve `perform_quick_clean(categories)` ile bağlamak.

#### 2. DTO Eşlemesi
- `start_quick_scan()` -> `QuickScanResultDto`:
  - `total_items`: Genel sayaç.
  - `total_bytes`: Toplam boyut.
  - `categories`: `[ { category: "Caches"|"Logs"|"Development", item_count, total_bytes } ]`.

#### 3. `ui/index.html` Değişiklikleri
- 3 kategori kartındaki checkbox'lara `data-qc-cat="Caches"`, `data-qc-cat="Logs"`, `data-qc-cat="Development"` ekleyin.
- Kartlardaki boyut elemanlarına id ekleyin: `qcCacheSize`, `qcLogsSize`, `qcDevSize`.
- Terminal şeridi ilerleme çubuğuna id ekleyin: `qcProgressBar`, durum metnine `qcStatusText`.

#### 4. `ui/app.js` Fonksiyonu: `initQuickCleanControls()`
```javascript
function initQuickCleanControls() {
  const scanBtn = document.getElementById('qcScanBtn');
  const cleanBtn = document.getElementById('qcCleanBtn');
  let lastScan = null;

  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      scanBtn.disabled = true;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';
      
      const statusText = document.getElementById('qcStatusText');
      if (statusText) statusText.textContent = 'Sistem dizinleri inceleniyor...';

      const result = await invokeTauri('start_quick_scan');
      scanBtn.disabled = false;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px]">bolt</span><span>Taramayı Başlat</span>';

      if (result) {
        lastScan = result;
        // Kategori kartlarını güncelle
        const catMap = {};
        result.categories.forEach(c => { catMap[c.category] = c; });

        const cacheEl = document.getElementById('qcCacheSize');
        if (cacheEl && catMap['Caches']) cacheEl.innerHTML = `${formatBytes(catMap['Caches'].total_bytes)}`;

        const logsEl = document.getElementById('qcLogsSize');
        if (logsEl && catMap['Logs']) logsEl.innerHTML = `${formatBytes(catMap['Logs'].total_bytes)}`;

        const devEl = document.getElementById('qcDevSize');
        if (devEl && catMap['Development']) devEl.innerHTML = `${formatBytes(catMap['Development'].total_bytes)}`;

        const pathEl = document.getElementById('qcCurrentPath');
        if (pathEl) pathEl.textContent = `Tarama bitti: ${result.total_items.toLocaleString()} öğe incelendi.`;
        
        const progressBar = document.getElementById('qcProgressBar');
        if (progressBar) progressBar.style.width = '100%';
      }
    });
  }

  if (cleanBtn) {
    cleanBtn.addEventListener('click', async () => {
      const selected = Array.from(document.querySelectorAll('#view-hizli-temizlik input[type="checkbox"]:checked'))
        .map(cb => cb.dataset.qcCat).filter(Boolean);

      if (selected.length === 0) {
        alert('Lütfen temizlenecek en az bir kategori seçin.');
        return;
      }

      const confirmed = await showConfirmModal({
        title: 'Hızlı Temizliği Onayla',
        description: 'Seçili sistem önbellekleri ve günlük dosyaları güvenle Çöp Sepeti\'ne taşınacaktır.',
        confirmText: 'Çöp Sepetine Taşı'
      });
      if (!confirmed) return;

      cleanBtn.disabled = true;
      cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Temizleniyor...</span>';
      
      const rep = await invokeTauri('perform_quick_clean', { categories: selected });
      cleanBtn.disabled = false;
      cleanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px]">delete_sweep</span><span>Temizle</span>';

      if (rep) {
        alert(`Temizlik Tamamlandı: ${rep.moved_count} dosya (${formatBytes(rep.freed_bytes)}) Çöp Sepeti'ne taşındı.`);
        initStatistics();
      }
    });
  }
}
```

---

### EKRAN 3: Tarayıcı Temizliği (`#view-tarayici-temizligi`)

#### 1. Mevcut Durum & Kontrat
- Butonlar statik. Kartlar mock HTML.
- Kontrat:
  - `scan_browser()` -> `{ browsers: [ { browser, profile, category, path, sizeBytes, lockedHint } ], issues: [], inspected }`
  - `clean_browser(selection: [ { browser, profile, category, path } ])` -> `{ movedCount, failedCount, freedBytes, issues }`
- **Çerez Güvenlik Kuralı:** Eğer `category === 'Cookies'` seçildiyse modalda:
  *"Koruma listesi bu işlemde uygulanamaz; TÜM çerez dosyası taşınır"* uyarısı ve `get_preferences()`'tan gelen `protectedCookieDomains.length` gösterilmelidir.

#### 2. `ui/index.html` Değişiklikleri
- Kartların dinamik doldurulabilmesi için kart gövdesi ID'leri: `browserSafariList`, `browserChromeList`, `browserFirefoxList`.
- Çerez koruma sayısı için bildirim kutusuna span: `<span id="browserProtectedDomainsCount">0</span>`.

#### 3. `ui/app.js` Fonksiyonu: `initBrowserControls()`
```javascript
let browserScanData = [];

function initBrowserControls() {
  const scanBtn = document.getElementById('browserScanBtn');
  const cleanBtn = document.getElementById('browserCleanBtn');

  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      scanBtn.disabled = true;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[18px] animate-spin">refresh</span><span>Taranıyor...</span>';

      const res = await invokeTauri('scan_browser');
      scanBtn.disabled = false;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px]">travel_explore</span><span>Tarayıcıları Tara</span>';

      if (res && res.browsers) {
        browserScanData = res.browsers;
        renderBrowserCards(res.browsers);
      }
    });
  }

  if (cleanBtn) {
    cleanBtn.addEventListener('click', async () => {
      const checkedBoxes = Array.from(document.querySelectorAll('#view-tarayici-temizligi input.browser-item-cb:checked'));
      if (checkedBoxes.length === 0) {
        alert('Lütfen temizlenecek en az bir tarayıcı öğesi seçin.');
        return;
      }

      const selection = checkedBoxes.map(cb => JSON.parse(cb.dataset.item));
      const hasCookies = selection.some(s => s.category.toLowerCase().includes('cookie') || s.category === 'Cookies');

      let warningText = null;
      if (hasCookies) {
        const prefs = await invokeTauri('get_preferences') || {};
        const count = prefs.protectedCookieDomains ? prefs.protectedCookieDomains.length : 0;
        warningText = `⚠️ DİKKAT: Çerez temizliğinde koruma listesi (${count} alan adı) bu işlemde uygulanamaz; TÜM çerez veritabanı dosyası macOS Çöp Sepeti'ne taşınır. Açık web oturumlarınız sonlanabilir.`;
      }

      const confirmed = await showConfirmModal({
        title: 'Tarayıcı Kalıntılarını Temizle',
        description: `${selection.length} öğe Çöp Sepeti'ne taşınacaktır.`,
        warningText,
        confirmText: 'Tarayıcı Verisini Temizle'
      });

      if (!confirmed) return;

      cleanBtn.disabled = true;
      const cleanRep = await invokeTauri('clean_browser', { selection });
      cleanBtn.disabled = false;

      if (cleanRep) {
        alert(`${cleanRep.movedCount} öğe taşındı. ${formatBytes(cleanRep.freedBytes)} alan kazanıldı.`);
        // Listeden temizlenenleri düş veya tekrar tara
        const scanBtn = document.getElementById('browserScanBtn');
        if (scanBtn) scanBtn.click();
      }
    });
  }
}

function renderBrowserCards(items) {
  const groups = { Safari: [], Chrome: [], Firefox: [] };
  items.forEach(it => {
    if (groups[it.browser]) groups[it.browser].push(it);
  });

  ['Safari', 'Chrome', 'Firefox'].forEach(b => {
    const container = document.getElementById(`browser${b}List`);
    if (!container) return;
    const bItems = groups[b];
    if (bItems.length === 0) {
      container.innerHTML = '<div class="p-3 text-on-surface-variant font-body-sm italic">Veri veya profil bulunamadı.</div>';
      return;
    }
    container.innerHTML = bItems.map((item, idx) => `
      <label class="flex items-center justify-between p-2.5 rounded-lg bg-[#FFF8EC] border border-[#2C3442]/20 cursor-pointer hover:bg-[#FFF8EC]/80">
        <div class="flex items-center gap-2">
          <input type="checkbox" class="browser-item-cb w-4 h-4 accent-[#4ECDC4]" data-item='${JSON.stringify({ browser: item.browser, profile: item.profile, category: item.category, path: item.path })}' ${item.category === 'Cookies' ? '' : 'checked'}>
          <span class="font-body-sm font-medium">${item.category} (${item.profile})</span>
        </div>
        <span class="font-label-sm font-bold text-primary">${formatBytes(item.sizeBytes)}</span>
      </label>
    `).join('');
  });
}
```

---

### EKRAN 4: Çift Dosyalar (`#view-cift-dosyalar`)

#### 1. Kontrat & Stitch Mimarisi
- `scan_duplicates(folder: String|null)` -> `{ groups: [ { keep: number|null, files: [ { path, sizeBytes, modified, kind } ] } ], issues }` (folder: null = `~/Downloads`).
- `clean_duplicates(selection: [ { groupIndex, fileIndex } ])` -> `{ movedCount, failedBytes, issues }`.
- **Stitch Mimarisi:** Sol tarafta 6 kolonluk gruplar listesi (`#dupGroupsList`), sağ tarafta ikili karşılaştırma vitrini (`#dupComparisonStage`: Sol orijinal kilitli, sağ kopya seçili).

#### 2. `ui/index.html` Değişiklikleri
- Preset butonlarına `data-folder` niteliği atayın:
  - `<button data-folder="Downloads" class="dup-preset-btn ...">~/Downloads (İndirilenler)</button>`
  - `<button data-folder="Documents" class="dup-preset-btn ...">~/Documents (Belgeler)</button>`
  - `<button data-folder="Desktop" class="dup-preset-btn ...">~/Desktop (Masaüstü)</button>`
- `dupSelectFolderBtn`: Klasör seçici tetikler (*bkz. BACKEND'E İSTEK*).

#### 3. `ui/app.js` Fonksiyonu: `initDuplicateControls()`
```javascript
let currentDupGroups = [];
let activeGroupIndex = 0;

function initDuplicateControls() {
  const scanFolderBtn = document.getElementById('dupSelectFolderBtn');
  const cleanBtn = document.getElementById('dupCleanBtn');
  const presetBtns = document.querySelectorAll('.dup-preset-btn');

  async function runDuplicateScan(folderPath = null) {
    if (scanFolderBtn) scanFolderBtn.disabled = true;
    const res = await invokeTauri('scan_duplicates', { folder: folderPath });
    if (scanFolderBtn) scanFolderBtn.disabled = false;

    if (res && res.groups) {
      currentDupGroups = res.groups;
      renderDuplicateGroupsList(res.groups);
      if (res.groups.length > 0) {
        renderDuplicateComparison(res.groups[0], 0);
      }
    }
  }

  presetBtns.forEach(btn => {
    btn.addEventListener('click', () => runDuplicateScan(btn.dataset.folder));
  });

  if (scanFolderBtn) {
    scanFolderBtn.addEventListener('click', () => runDuplicateScan(null));
  }

  if (cleanBtn) {
    cleanBtn.addEventListener('click', async () => {
      // Seçili kopyaları topla
      const selection = [];
      const checkboxes = document.querySelectorAll('#dupComparisonStage input.dup-file-cb:checked');
      checkboxes.forEach(cb => {
        selection.push({
          groupIndex: parseInt(cb.dataset.groupIndex, 10),
          fileIndex: parseInt(cb.dataset.fileIndex, 10)
        });
      });

      if (selection.length === 0) {
        alert('Lütfen silinmesi için en az bir kopya seçin.');
        return;
      }

      const confirmed = await showConfirmModal({
        title: 'Kopyaları Çöp Sepetine Taşı',
        description: `${selection.length} adet yinelenen kopya dosya Çöp Sepeti'ne taşınacaktır. Orijinal dosyalar kesinlikle korunur.`,
        confirmText: 'Kopyaları Çöpe Taşı'
      });

      if (!confirmed) return;

      const report = await invokeTauri('clean_duplicates', { selection });
      if (report) {
        alert(`${report.movedCount} kopya dosya Çöp Sepeti'ne taşındı.`);
        runDuplicateScan(null);
      }
    });
  }
}

function renderDuplicateGroupsList(groups) {
  const listEl = document.getElementById('dupGroupsList');
  if (!listEl) return;
  if (groups.length === 0) {
    listEl.innerHTML = '<div class="p-4 text-on-surface-variant font-body-sm">Hiçbir yinelenen kopya bulunamadı.</div>';
    return;
  }

  listEl.innerHTML = groups.map((g, idx) => {
    const fileName = g.files[0].path.split('/').pop();
    const totalWasted = (g.files.length - 1) * g.files[0].sizeBytes;
    return `
      <div onclick="selectDuplicateGroup(${idx})" class="p-3 rounded-xl border-2 cursor-pointer transition-all ${idx === activeGroupIndex ? 'bg-[#FFF8EC] border-[#2C3442] shadow-[2px_2px_0px_#2C3442]' : 'bg-surface-container-lowest border-[#2C3442]/30'} flex items-center justify-between">
        <div>
          <span class="font-label-md text-label-md text-on-surface font-bold block truncate max-w-xs">${fileName}</span>
          <span class="font-body-sm text-body-sm text-on-surface-variant">${g.files.length} Kopya • ${formatBytes(totalWasted)} Tasarruf</span>
        </div>
        <span class="material-symbols-outlined text-secondary">chevron_right</span>
      </div>
    `;
  }).join('');
}

window.selectDuplicateGroup = function(index) {
  activeGroupIndex = index;
  renderDuplicateGroupsList(currentDupGroups);
  renderDuplicateComparison(currentDupGroups[index], index);
};

function renderDuplicateComparison(group, groupIndex) {
  const stage = document.getElementById('dupComparisonStage');
  if (!stage || !group) return;

  const keepIdx = group.keep !== null ? group.keep : 0;
  const original = group.files[keepIdx];
  const duplicates = group.files.filter((_, idx) => idx !== keepIdx);

  const originalCard = `
    <div class="p-3.5 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] flex flex-col gap-1.5">
      <span class="font-label-sm uppercase text-secondary font-bold">Orijinal (Kilitli)</span>
      <span class="font-body-sm font-bold text-on-surface truncate">${original.path.split('/').pop()}</span>
      <span class="font-label-sm text-on-surface-variant truncate">${original.path}</span>
      <span class="font-label-sm text-secondary font-bold">${formatBytes(original.sizeBytes)} • Değiştirilmeyecek</span>
    </div>
  `;

  const duplicateCards = duplicates.map((f, i) => {
    const fileActualIndex = group.files.indexOf(f);
    return `
      <div class="p-3.5 rounded-xl bg-primary-container/20 border-2 border-[#2C3442] flex flex-col gap-1.5">
        <div class="flex items-center justify-between">
          <span class="font-label-sm uppercase text-primary font-bold">Gereksiz Kopya</span>
          <input type="checkbox" checked class="dup-file-cb w-4 h-4 accent-[#4ECDC4]" data-group-index="${groupIndex}" data-file-index="${fileActualIndex}">
        </div>
        <span class="font-body-sm font-bold text-on-surface truncate">${f.path.split('/').pop()}</span>
        <span class="font-label-sm text-on-surface-variant truncate">${f.path}</span>
        <span class="font-label-sm text-primary font-bold">${formatBytes(f.sizeBytes)} • Çöpe Taşınacak</span>
      </div>
    `;
  }).join('');

  stage.querySelector('.grid.grid-cols-2').innerHTML = originalCard + (duplicateCards || '<div class="text-body-sm">Kopya yok</div>');
}
```

---

### EKRAN 5: Fotoğraflar (`#view-fotograflar`)

#### 1. Kontrat
- `scan_photos(folder: String|null)` -> `{ photos: [ { path, width, height, sizeBytes, blurry, dark, error } ], similarGroups: [ [index...] ], issues }` (folder null = `~/Pictures`).
- `clean_photos(selection: [index])` -> `{ movedCount, freedBytes, issues }`.

#### 2. `ui/index.html` Değişiklikleri
- 3 kategori kartındaki sayılara id: `photoSimilarCount`, `photoScreenshotCount`, `photoBlurryCount`.
- Kategori kartlarının altına fotoğraf önizleme/ayıklama alanı ve temizleme butonu ekleyin:
  ```html
  <div id="photosGridContainer" class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col gap-4">
    <div class="flex items-center justify-between border-b-2 border-[#2C3442]/10 pb-3">
      <span class="font-headline-sm text-headline-sm text-on-surface">İncelenen Fotoğraflar</span>
      <button id="photosCleanBtn" class="px-5 py-2 rounded-xl bg-primary-container text-on-surface font-label-md uppercase border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] cursor-pointer">
        Seçilenleri Çöpe Taşı
      </button>
    </div>
    <div id="photosList" class="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-4">
      <div class="col-span-full text-on-surface-variant font-body-sm italic">Henüz tarama yapılmadı. Kütüphaneyi Tara butonuna basın.</div>
    </div>
  </div>
  ```

#### 3. `ui/app.js` Fonksiyonu: `initPhotosControls()`
```javascript
let currentPhotos = [];

function initPhotosControls() {
  const scanBtn = document.getElementById('photosScanBtn');
  const cleanBtn = document.getElementById('photosCleanBtn');

  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      scanBtn.disabled = true;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>İnceleniyor...</span>';

      const res = await invokeTauri('scan_photos', { folder: null });
      scanBtn.disabled = false;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px]">photo_library</span><span>Kütüphaneyi Tara</span>';

      if (res && res.photos) {
        currentPhotos = res.photos;
        renderPhotosView(res);
      }
    });
  }

  if (cleanBtn) {
    cleanBtn.addEventListener('click', async () => {
      const selected = Array.from(document.querySelectorAll('#photosList input.photo-cb:checked'))
        .map(cb => parseInt(cb.dataset.index, 10));

      if (selected.length === 0) {
        alert('Lütfen silinmesi için en az bir fotoğraf seçin.');
        return;
      }

      const confirmed = await showConfirmModal({
        title: 'Fotoğrafları Çöp Sepetine Taşı',
        description: `${selected.length} adet fotoğraf macOS Çöp Sepeti'ne taşınacaktır. Fotoğraflar kalıcı silinmez.`,
        confirmText: 'Fotoğrafları Çöpe Taşı'
      });
      if (!confirmed) return;

      const rep = await invokeTauri('clean_photos', { selection: selected });
      if (rep) {
        alert(`${rep.movedCount} fotoğraf Çöp Sepeti'ne taşındı (${formatBytes(rep.freedBytes)}).`);
        if (scanBtn) scanBtn.click();
      }
    });
  }
}

function renderPhotosView({ photos, similarGroups }) {
  const similarCount = similarGroups ? similarGroups.reduce((acc, g) => acc + g.length, 0) : 0;
  const blurryCount = photos.filter(p => p.blurry).length;
  const screenshotCount = photos.filter(p => p.path.toLowerCase().includes('screenshot') || p.path.toLowerCase().includes('ekran')).length;

  const simEl = document.getElementById('photoSimilarCount');
  if (simEl) simEl.textContent = `${similarGroups.length} Grup • ${similarCount} Fotoğraf`;

  const scrEl = document.getElementById('photoScreenshotCount');
  if (scrEl) scrEl.textContent = `${screenshotCount} Ekran Görüntüsü`;

  const blurEl = document.getElementById('photoBlurryCount');
  if (blurEl) blurEl.textContent = `${blurryCount} Bulanık Fotoğraf`;

  const listEl = document.getElementById('photosList');
  if (!listEl) return;

  listEl.innerHTML = photos.map((p, idx) => `
    <div class="relative p-2.5 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] flex flex-col gap-2">
      <div class="h-24 bg-surface-container rounded-lg flex items-center justify-center overflow-hidden">
        <span class="material-symbols-outlined text-[32px] text-on-surface-variant">image</span>
      </div>
      <div class="flex items-center justify-between">
        <span class="font-label-sm font-bold truncate max-w-[100px]">${p.path.split('/').pop()}</span>
        <input type="checkbox" class="photo-cb w-4 h-4 accent-[#4ECDC4]" data-index="${idx}" ${p.blurry ? 'checked' : ''}>
      </div>
      <div class="flex items-center justify-between font-label-sm text-on-surface-variant">
        <span>${p.width}x${p.height}</span>
        <span>${formatBytes(p.sizeBytes)}</span>
      </div>
      ${p.blurry ? '<span class="text-[10px] text-primary font-bold uppercase">Bulanık Çekim</span>' : ''}
    </div>
  `).join('');
}
```

---

### EKRAN 6: Uygulamalar (`#view-uygulamalar`)

#### 1. Kontrat & Güvenlik Sabitleri
- `scan_apps()` -> `{ apps: [ { name, path, sizeBytes, lastModified } ], issues }`
- `uninstall_apps(selection: [path])` -> `{ movedCount, failedCount, issues }`
- **GÜVENLİK SABİTİ:**
  1. *"Kullanılmayan uygulamalar"* filtresi KESİNLİKLE YOKTUR. Sadece Tümü, Kullanıcı (`/Applications`), Sistem (`/System/Applications`).
  2. Sistem uygulamaları (`/System/Applications` veya `/System/`) **kaldırılamaz**; "Korumalı" rozeti taşır ve "Kaldır" butonu devre dışıdır.
  3. Kaldırma eyleminde standalone onay penceresi **şarttır**.

#### 2. `ui/index.html` Değişiklikleri
- Filtre butonlarına `data-filter` niteliği:
  - `<button data-filter="all" class="app-filter-btn px-3 py-1.5 ...">Tümü</button>`
  - `<button data-filter="user" class="app-filter-btn px-3 py-1.5 ...">Kullanıcı</button>`
  - `<button data-filter="system" class="app-filter-btn px-3 py-1.5 ...">Sistem</button>`

#### 3. `ui/app.js` Fonksiyonu: `initApplicationsControls()`
```javascript
let installedApps = [];
let activeAppFilter = 'all';

function initApplicationsControls() {
  const scanBtn = document.getElementById('appsScanBtn');
  const searchInput = document.getElementById('appSearchInput');
  const filterBtns = document.querySelectorAll('.app-filter-btn');

  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      scanBtn.disabled = true;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';

      const res = await invokeTauri('scan_apps');
      scanBtn.disabled = false;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px]">apps</span><span>Uygulamaları Tara</span>';

      if (res && res.apps) {
        installedApps = res.apps;
        renderAppsList();
      }
    });
  }

  filterBtns.forEach(btn => {
    btn.addEventListener('click', () => {
      activeAppFilter = btn.dataset.filter;
      filterBtns.forEach(b => b.classList.remove('bg-primary-container'));
      btn.classList.add('bg-primary-container');
      renderAppsList();
    });
  });

  if (searchInput) {
    searchInput.addEventListener('input', () => renderAppsList());
  }
}

function renderAppsList() {
  const container = document.getElementById('appsListContainer');
  const search = (document.getElementById('appSearchInput')?.value || '').toLowerCase();
  if (!container) return;

  const filtered = installedApps.filter(app => {
    const isSystem = app.path.startsWith('/System');
    if (activeAppFilter === 'user' && isSystem) return false;
    if (activeAppFilter === 'system' && !isSystem) return false;
    if (search && !app.name.toLowerCase().includes(search)) return false;
    return true;
  });

  if (filtered.length === 0) {
    container.innerHTML = '<div class="p-4 text-on-surface-variant font-body-sm">Eşleşen uygulama bulunamadı.</div>';
    return;
  }

  container.innerHTML = filtered.map(app => {
    const isSystem = app.path.startsWith('/System');
    return `
      <div class="flex items-center justify-between p-3.5 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442]">
        <div class="flex items-center gap-3">
          <span class="material-symbols-outlined text-secondary text-[28px]">apps</span>
          <div>
            <span class="font-label-lg text-label-lg text-on-surface font-bold block">${app.name}</span>
            <span class="font-body-sm text-body-sm text-on-surface-variant">${app.path} • Paket: ${formatBytes(app.sizeBytes)}</span>
          </div>
        </div>
        ${isSystem ? `
          <span class="px-3 py-1 rounded-lg bg-surface-container-high text-on-surface-variant font-label-sm uppercase font-bold border border-[#2C3442]/30">Sistem (Korumalı)</span>
        ` : `
          <button onclick="requestUninstallApp('${app.path}', '${app.name}')" class="px-4 py-1.5 rounded-lg bg-surface-container-lowest text-primary border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-md uppercase font-bold hover:bg-error-container cursor-pointer">
            Kaldır
          </button>
        `}
      </div>
    `;
  }).join('');
}

window.requestUninstallApp = async function(appPath, appName) {
  const confirmed = await showConfirmModal({
    title: `"${appName}" Uygulamasını Kaldır`,
    description: `"${appName}" uygulama paketi (${appPath}) macOS Çöp Sepeti'ne taşınacaktır. Bu işlem sonrasında uygulama Çöp Sepeti'nden geri yüklenebilir.`,
    confirmText: 'Çöp Sepetine Taşı'
  });

  if (!confirmed) return;

  const rep = await invokeTauri('uninstall_apps', { selection: [appPath] });
  if (rep) {
    alert(`"${appName}" başarıyla Çöp Sepeti'ne taşındı.`);
    installedApps = installedApps.filter(a => a.path !== appPath);
    renderAppsList();
  }
};
```

---

### EKRAN 7: Başlangıç (`#view-baslangic`)

#### 1. Kontrat & Güvenlik Sabitleri
- `scan_startup()` -> `{ items: [ { label, path, kind } ], issues }` (kind: `LaunchAgent` | `LaunchDaemon`).
- `open_in_finder(path: String)` -> `{ ok: bool }`.
- **GÜVENLİK SABİTİ:**
  - **SALT OKUNUR!** Aç/kapa switch'i veya kaldırma butonu KESİNLİKLE YOKTUR.
  - Sadece bilgi listeleme + `Finder'da Aç` aksiyonu.
  - Açıklama kutusu: "Güvenliğiniz için servisler doğrudan devre dışı bırakılamaz. Yönetim için: **Apple Menüsü  > Sistem Ayarları > Genel > Giriş Öğeleri ve Uzantılar** bölümünü kullanın."

#### 2. `ui/index.html` Değişiklikleri
- Header alanına tara butonu: `<button id="startupScanBtn" class="flex items-center gap-2 px-6 py-3 rounded-xl bg-primary-container text-on-surface font-label-lg uppercase border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] cursor-pointer"><span class="material-symbols-outlined text-[20px]">rocket_launch</span><span>Servisleri İncele</span></button>`
- 2 sütun listelerine id atayın: `startupLoginItemsList` ve `startupDaemonsList`.

#### 3. `ui/app.js` Fonksiyonu: `initStartupControls()`
```javascript
function initStartupControls() {
  const scanBtn = document.getElementById('startupScanBtn');
  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      scanBtn.disabled = true;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>İnceleniyor...</span>';

      const res = await invokeTauri('scan_startup');
      scanBtn.disabled = false;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px]">rocket_launch</span><span>Servisleri İncele</span>';

      if (res && res.items) {
        renderStartupItems(res.items);
      }
    });
  }
}

function renderStartupItems(items) {
  const loginList = document.getElementById('startupLoginItemsList');
  const daemonsList = document.getElementById('startupDaemonsList');

  const agents = items.filter(i => i.kind === 'LaunchAgent');
  const daemons = items.filter(i => i.kind === 'LaunchDaemon');

  if (loginList) {
    loginList.innerHTML = agents.map(item => `
      <div class="p-3 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] flex items-center justify-between">
        <div class="max-w-[80%]">
          <span class="font-label-md text-label-md text-on-surface font-bold block truncate">${item.label}</span>
          <span class="font-body-sm text-body-sm text-on-surface-variant truncate block">${item.path}</span>
        </div>
        <button onclick="openInFinder('${item.path}')" title="Finder'da Göster" class="p-1.5 rounded-lg border border-[#2C3442]/30 hover:bg-[#FFF8EC] cursor-pointer">
          <span class="material-symbols-outlined text-[18px]">folder_open</span>
        </button>
      </div>
    `).join('') || '<div class="text-body-sm text-on-surface-variant">Öğe bulunamadı.</div>';
  }

  if (daemonsList) {
    daemonsList.innerHTML = daemons.map(item => `
      <div class="p-3 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] flex items-center justify-between">
        <div class="max-w-[80%]">
          <span class="font-label-md text-label-md text-on-surface font-bold block truncate">${item.label}</span>
          <span class="font-body-sm text-body-sm text-on-surface-variant truncate block">${item.path}</span>
        </div>
        <button onclick="openInFinder('${item.path}')" title="Finder'da Göster" class="p-1.5 rounded-lg border border-[#2C3442]/30 hover:bg-[#FFF8EC] cursor-pointer">
          <span class="material-symbols-outlined text-[18px]">folder_open</span>
        </button>
      </div>
    `).join('') || '<div class="text-body-sm text-on-surface-variant">Servis bulunamadı.</div>';
  }
}

window.openInFinder = async function(path) {
  await invokeTauri('open_in_finder', { path });
};
```

---

### EKRAN 8: Sistem İzleme (`#view-sistem-izleme`)

#### 1. Kontrat & Bileşenler
- `get_system_metrics()` -> `{ cpu_percent, ram_used_gb, ram_total_gb, disk_used_gb, disk_total_gb }`
- `get_battery()` -> `{ levelPercent, cycleCount, healthPercent, temperatureC }` (null ise "Masaüstü Güç Kaynağı")
- `get_system_info()` -> `{ model, processor, memoryBytes }`
- `sysMonitorRefreshBtn`: Tıklandığında tüm metrikleri tazeler.

#### 2. `ui/index.html` Değişiklikleri
- 4 telemetri kartındaki değer alanlarına id atayın:
  - `telemetryCpuVal`, `telemetryCpuBar`
  - `telemetryRamVal`, `telemetryRamBar`, `telemetryRamSub`
  - `telemetrySsdVal`, `telemetrySsdBar`, `telemetrySsdSub`
  - `telemetryPowerVal`, `telemetryPowerSub`

#### 3. `ui/app.js` Fonksiyonu: `initSystemMonitorControls()`
```javascript
function initSystemMonitorControls() {
  const refreshBtn = document.getElementById('sysMonitorRefreshBtn');

  async function refreshTelemetry() {
    if (refreshBtn) refreshBtn.classList.add('animate-spin');

    const [metrics, battery, sysInfo] = await Promise.all([
      invokeTauri('get_system_metrics'),
      invokeTauri('get_battery'),
      invokeTauri('get_system_info')
    ]);

    if (refreshBtn) refreshBtn.classList.remove('animate-spin');

    // CPU
    if (metrics) {
      const cpuVal = document.getElementById('telemetryCpuVal');
      const cpuBar = document.getElementById('telemetryCpuBar');
      if (cpuVal) cpuVal.innerHTML = `%${Math.round(metrics.cpu_percent)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Yük</span>`;
      if (cpuBar) cpuBar.style.width = `${Math.min(100, Math.max(5, metrics.cpu_percent))}%`;

      // RAM
      const ramVal = document.getElementById('telemetryRamVal');
      const ramBar = document.getElementById('telemetryRamBar');
      const ramSub = document.getElementById('telemetryRamSub');
      if (ramVal) ramVal.innerHTML = `${metrics.ram_used_gb.toFixed(1)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span>`;
      if (ramBar) ramBar.style.width = `${(metrics.ram_used_gb / metrics.ram_total_gb) * 100}%`;
      if (ramSub) ramSub.textContent = `${(metrics.ram_total_gb - metrics.ram_used_gb).toFixed(1)} GB Serbest Kullanılabilir`;

      // SSD
      const ssdVal = document.getElementById('telemetrySsdVal');
      const ssdBar = document.getElementById('telemetrySsdBar');
      const ssdSub = document.getElementById('telemetrySsdSub');
      const diskPct = (metrics.disk_used_gb / metrics.disk_total_gb) * 100;
      if (ssdVal) ssdVal.innerHTML = `%${Math.round(diskPct)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Dolu</span>`;
      if (ssdBar) ssdBar.style.width = `${diskPct}%`;
      if (ssdSub) ssdSub.textContent = `${metrics.disk_used_gb.toFixed(0)} GB / ${metrics.disk_total_gb.toFixed(0)} GB Kullanımda`;
    }

    // Batarya & Güç
    const pwrVal = document.getElementById('telemetryPowerVal');
    const pwrSub = document.getElementById('telemetryPowerSub');
    if (battery && battery.levelPercent !== null) {
      if (pwrVal) pwrVal.innerHTML = `%${battery.levelPercent} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Şarj</span>`;
      if (pwrSub) pwrSub.textContent = `${battery.cycleCount || 0} Döngü • Sağlık: %${battery.healthPercent || 100} • ${battery.temperatureC || 30}°C`;
    } else {
      if (pwrVal) pwrVal.innerHTML = `AC <span class="font-headline-sm text-headline-sm text-on-surface-variant">Güç</span>`;
      if (pwrSub) pwrSub.textContent = `Masaüstü Güç Kaynağı / Pil Yok`;
    }
  }

  if (refreshBtn) {
    refreshBtn.addEventListener('click', refreshTelemetry);
  }
}
```

---

### EKRAN 9: İstatistikler ve Günlük (`#view-istatistikler`)

#### 1. Kontrat & FE Hesaplamaları
- `get_statistics()` -> `{ cleanedGigabytes, taskCount, history: [ { operation, category, bytes, timestamp } ] }`
- `get_trash_size()` -> `{ bytes }`
- `open_in_finder(path: '~/.Trash')`
- **FE Hesaplamaları:**
  1. Son 30 gün filtresi: `timestamp >= (now - 30 * 86400)`.
  2. Eşdeğerlik rozeti hesabı:
     - 1 fotoğraf = 3,5 MB (`bytes / (3.5 * 1024 * 1024)`)
     - 1 dk video = 100 MB (`bytes / (100 * 1024 * 1024)`)
- **GÜVENLİK SABİTİ:**
  - Çöp Sepeti boşaltma butonu KESİNLİKLE YOKTUR. Sadece boyut gösterilir ve `Finder'da Çöp Sepetini Göster` butonu bulunur.

#### 2. `ui/index.html` Değişiklikleri
- Hero bölümü altına Çöp Sepeti ve Eşdeğerlik Bilgi Kartı ekleyin:
  ```html
  <div class="grid grid-cols-1 md:grid-cols-2 gap-5">
    <div class="p-4 rounded-xl bg-surface-container-lowest border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] flex items-center justify-between">
      <div>
        <span class="font-label-sm uppercase text-on-surface-variant font-bold">macOS Çöp Sepeti Boyutu</span>
        <div id="statsTrashSize" class="font-headline-md font-bold text-on-surface">Hesaplanıyor...</div>
      </div>
      <button onclick="openTrashInFinder()" class="px-4 py-2 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] font-label-sm uppercase font-bold hover:bg-surface cursor-pointer">
        Finder'da Aç
      </button>
    </div>
    <div class="p-4 rounded-xl bg-surface-container-lowest border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] flex items-center gap-3">
      <span class="material-symbols-outlined text-[32px] text-primary">auto_awesome</span>
      <div>
        <span class="font-label-sm uppercase text-secondary font-bold">Geri Kazanım Eşdeğeri</span>
        <div id="statsEquivalentText" class="font-body-sm font-bold text-on-surface mt-0.5">≈ 0 Fotoğraf veya 0 dk Video</div>
      </div>
    </div>
  </div>
  ```

#### 3. `ui/app.js` Fonksiyonu: `initStatisticsDetailedView()`
```javascript
async function initStatisticsDetailedView() {
  const [stats, trash] = await Promise.all([
    invokeTauri('get_statistics'),
    invokeTauri('get_trash_size')
  ]);

  if (trash) {
    const trashEl = document.getElementById('statsTrashSize');
    if (trashEl) trashEl.textContent = formatBytes(trash.bytes);
  }

  if (stats) {
    const totalBytes = (stats.cleaned_gigabytes || 0) * 1024 * 1024 * 1024;
    const photoEq = Math.round(totalBytes / (3.5 * 1024 * 1024));
    const videoEq = Math.round(totalBytes / (100 * 1024 * 1024));

    const eqEl = document.getElementById('statsEquivalentText');
    if (eqEl) eqEl.textContent = `≈ ${photoEq.toLocaleString()} Fotoğraf veya ${videoEq.toLocaleString()} dk Video`;

    // Tabloyu doldur
    const tbody = document.querySelector('#statsHistoryTable tbody');
    if (tbody && stats.history) {
      if (stats.history.length === 0) {
        tbody.innerHTML = '<tr><td colspan="4" class="py-4 text-center text-on-surface-variant">Henüz kayıtlı temizlik günlüğü bulunmuyor.</td></tr>';
      } else {
        tbody.innerHTML = stats.history.map(item => {
          const dateStr = new Date(item.timestamp * 1000).toLocaleString('tr-TR', { dateStyle: 'medium', timeStyle: 'short' });
          return `
            <tr>
              <td class="py-3">${dateStr}</td>
              <td class="py-3 font-bold">${item.operation} (${item.category})</td>
              <td class="py-3 text-primary font-bold">${formatBytes(item.bytes)}</td>
              <td class="py-3 text-right"><span class="px-2 py-0.5 rounded-full bg-secondary-fixed font-label-sm uppercase border border-[#2C3442]">Başarılı</span></td>
            </tr>
          `;
        }).join('');
      }
    }
  }
}

window.openTrashInFinder = async function() {
  await invokeTauri('open_in_finder', { path: '~/.Trash' });
};
```

---

### EKRAN 10: Ayarlar (`#view-ayarlar`)

#### 1. Kontrat
- `get_preferences()` -> Tercihleri yükle.
- `save_preferences(prefs)` -> `{ ok: bool }`.
- `prefs` Alanları:
  - `quickCleanAgeDays` (sayı)
  - `clutterMinimumBytes` (sayı)
  - `clutterMinimumAgeDays` (sayı)
  - `duplicateMinimumBytes` (sayı)
  - `largeAppBytes` (sayı)
  - `diskWarningPercent` (sayı)
  - `ignoreHiddenFiles` (boolean)
  - `keepLocalStatistics` (boolean)
  - `protectedCookieDomains` (string[])
  - `appearance` ("Light" | "Dark" | "System")

#### 2. `ui/index.html` Değişiklikleri
- Tema radio butonlarına `value` atayın:
  - `<input name="theme" type="radio" value="Light" id="themeLight" class="w-4 h-4 ...">`
  - `<input name="theme" type="radio" value="Dark" id="themeDark" class="w-4 h-4 ...">`
  - `<input name="theme" type="radio" value="System" id="themeSystem" class="w-4 h-4 ...">` (Açık/Koyu yanına eklenebilir)
- Form checkbox'larına id atayın:
  - `prefQuickCleanAge`: "30 günden eski indirilenleri vurgula"
  - `prefClutterBytes`: "500 MB üzeri büyük dosyaları uyar"
  - `prefKeepLocalStats`: "İstatistikleri yalnızca yerel diskte sakla"
  - `prefIgnoreHidden`: "Gizli sistem dosyalarını yoksay"

#### 3. `ui/app.js` Fonksiyonu: `initSettingsControls()`
```javascript
let currentPrefs = {};

async function initSettingsControls() {
  const saveBtn = document.getElementById('settingsSaveBtn');

  // Tercihleri yükle
  const prefs = await invokeTauri('get_preferences');
  if (prefs) {
    currentPrefs = prefs;

    // Tema Radio Seçimi
    const themeRadio = document.querySelector(`input[name="theme"][value="${prefs.appearance}"]`);
    if (themeRadio) themeRadio.checked = true;

    // Checkbox'lar
    const keepStatsCb = document.getElementById('prefKeepLocalStats');
    if (keepStatsCb && prefs.keepLocalStatistics !== undefined) keepStatsCb.checked = prefs.keepLocalStatistics;

    const ignoreHiddenCb = document.getElementById('prefIgnoreHidden');
    if (ignoreHiddenCb && prefs.ignoreHiddenFiles !== undefined) ignoreHiddenCb.checked = prefs.ignoreHiddenFiles;

    // Görünümü anında uygula
    applyAppearance(prefs.appearance);
  }

  // Tema değişikliğini anında dinle
  document.querySelectorAll('input[name="theme"]').forEach(radio => {
    radio.addEventListener('change', (e) => {
      applyAppearance(e.target.value);
    });
  });

  if (saveBtn) {
    saveBtn.addEventListener('click', async () => {
      const selectedTheme = document.querySelector('input[name="theme"]:checked')?.value || 'Light';
      const keepStats = document.getElementById('prefKeepLocalStats')?.checked ?? true;
      const ignoreHidden = document.getElementById('prefIgnoreHidden')?.checked ?? true;

      const updatedPrefs = {
        ...currentPrefs,
        appearance: selectedTheme,
        keepLocalStatistics: keepStats,
        ignoreHiddenFiles: ignoreHidden,
        quickCleanAgeDays: 30,
        clutterMinimumBytes: 524288000, // 500 MB
        diskWarningPercent: 85
      };

      saveBtn.disabled = true;
      saveBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Kaydediliyor...</span>';

      const res = await invokeTauri('save_preferences', { prefs: updatedPrefs });
      saveBtn.disabled = false;
      saveBtn.innerHTML = '<span class="material-symbols-outlined text-[20px]">save</span><span>Ayarları Kaydet</span>';

      if (res && res.ok) {
        alert('Tercihler yerel diske başarıyla kaydedildi.');
      }
    });
  }
}

function applyAppearance(appearance) {
  if (appearance === 'Dark') {
    document.documentElement.classList.add('dark');
  } else if (appearance === 'Light') {
    document.documentElement.classList.remove('dark');
  } else if (appearance === 'System') {
    const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
    document.documentElement.classList.toggle('dark', prefersDark);
  }
}
```

---

# BÖLÜM 3: Backend Geliştiricisine İstek Listesi (`[BACKEND'E İSTEK]`)

Sabitlenen kontrat 10 ekranın neredeyse tamamını karşılamaktadır. Aşağıdaki 2 madde ek konfor ve güvenlik için Rust tarafına önerilir:

1. **`[BACKEND'E İSTEK]` Klasör Seçici Diyaloğu (`pick_folder`):**
   - Çift Dosyalar ve Fotoğraflar ekranında kullanıcının `~/Downloads` dışında özel bir klasör seçebilmesi için `pick_folder() -> Option<String>` komutu.
2. **`[BACKEND'E İSTEK]` RAM Purge Kernel Komutu (`purge_ram`):**
   - Sistem İzleme ekranındaki RAM kartında Stitch tasarımında yer alan "Safe Purge" düğmesinin tetikleyebileceği `purge_ram() -> { freedBytes }` komutu.

---

# BÖLÜM 4: Ön Yüz Uygulama Adımları Kontrol Listesi

| Sıra | Dosya | Yapılacak İşlem | İlgili Bölüm |
|---|---|---|---|
| **1** | [`ui/index.html`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/index.html) | `confirmModal` neo-brutalist HTML iskeletini `</body>` öncesine yerleştir. | Bölüm 1.1 |
| **2** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `showConfirmModal` ve `initModalListeners` fonksiyonlarını ekle. | Bölüm 1.1 |
| **3** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initOverviewControls` içindeki `cleanBtn` seçimlerini dinamik checkbox'lara bağla. | Bölüm 2 - Ekran 1 |
| **4** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initQuickCleanControls` ile `start_quick_scan` ve `perform_quick_clean` bağla. | Bölüm 2 - Ekran 2 |
| **5** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initBrowserControls` ile çerez uyarılı temizlik onayı kur. | Bölüm 2 - Ekran 3 |
| **6** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initDuplicateControls` ikili vitrin ve kopyaları silme bağla. | Bölüm 2 - Ekran 4 |
| **7** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initPhotosControls` ile benzer/bulanık fotoğraf ayıklama kur. | Bölüm 2 - Ekran 5 |
| **8** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initApplicationsControls` sistem korumalı kaldırma diyaloğu kur. | Bölüm 2 - Ekran 6 |
| **9** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initStartupControls` salt-okunur liste ve Finder entegrasyonunu kur. | Bölüm 2 - Ekran 7 |
| **10** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initSystemMonitorControls` canlı telemetri ve batarya kartlarını doldur. | Bölüm 2 - Ekran 8 |
| **11** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initStatisticsDetailedView` Çöp Sepeti boyutu ve fotoğraf/video eşdeğerliğini hesapla. | Bölüm 2 - Ekran 9 |
| **12** | [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) | `initSettingsControls` ile `get_preferences` / `save_preferences` ve tema değişimini bağla. | Bölüm 2 - Ekran 10 |
