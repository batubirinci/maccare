# MacCare FE Denetim Raporu & Fix Spesifikasyonu (Agent-3)

**Denetlenen Dosyalar (Salt-okunur):** [`ui/app.js`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/app.js) ve [`ui/index.html`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/index.html)  
**Çıktı Belgesi:** [`notes/audit/agy-fe3-fix-spec.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/audit/agy-fe3-fix-spec.md)  
**Kontrat Referansları:** [`notes/session-logs/2026-10-14-fe-yonlendirmeleri.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/session-logs/2026-10-14-fe-yonlendirmeleri.md) ve [`src/tauri_commands/`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/src/tauri_commands/)

---

### Denetim Özeti ve Tespit Edilen Durumlar

| Kapsam | Mevcut Durum | Tespit & Risk | Hedef Çözüm / Kontrat Eşleşmesi |
|---|---|---|---|
| **Sol Menü Navigasyonu** | `switchView` CSS sınıflarını güncelliyor | `aria-current="page"` eksik; erişilebilirlik (A11y) standartlarına uymuyor | `switchView` içine aktif öğe için `setAttribute('aria-current', 'page')`, diğerleri için `removeAttribute` eklendi. |
| **Uygulamalar** (`#view-uygulamalar`) | `#appsScanBtn` ve satır içi "Kaldır" butonları **ÖLÜ** | Arama kutusu pasif, filtre çipleri id'siz, sıralama kontrolü yok | `scan_apps` çağrısı, `get_preferences`'tan `largeAppBytes` ile dinamik "Büyük Uygulamalar" filtresi, Ad/Boyut sıralaması ve `showConfirmModal` ardından `uninstall_apps` entegre edildi. |
| **Başlangıç** (`#view-baslangic`) | Ekran tamamen statik HTML; buton yok | Salt-okunur denetim var ancak tarama ve yönlendirme eksik | `#startupScanBtn` ile `scan_startup` listesi, her satıra `open_in_finder` ile plist açma ve macOS Sistem Ayarları yönlendirme kartı tanımlandı. |
| **Sistem İzleme** (`#view-sistem-izleme`) | `#sysMonitorRefreshBtn` sadece 800ms sahte animasyon yapıyor (**MOCK**) | Donanım ve batarya kartları statik mock; `purge_ram` komutu root gerektirdiği için güvenlik kuralınca reddedildi | `sysMonitorRefreshBtn` gerçek `Promise.all` (`get_system_metrics`, `get_battery`, `get_system_info`) çağrısına bağlandı. Null alanlar için "Desteklenmiyor" kurgulandı; RAM Purge için `disabled` "Desteklenmiyor" örneği üretildi. |
| **İstatistikler** (`#view-istatistikler`) | Yenileme butonu yok; Çöp Sepeti kartı eksik; tablo statik | Geçmiş kayıtları ve yerel çöp boyutu takip edilemiyor | `#statsRefreshBtn` eklendi; `get_statistics` ve `get_trash_size` çağrıları, dinamik eşdeğerlik rozeti (fotoğraf/video) ve `open_in_finder` ile Çöp Sepetini açma eylemi tamamlandı. |
| **Ayarlar** (`#view-ayarlar`) | `#settingsSaveBtn` handler'sız (**ÖLÜ**) | Form açılışta okunmuyor, kayıt yapılmıyor; Sistem teması eksik | Form `get_preferences` ile dolduruluyor; Açık/Koyu/Sistem temaları canlı `applyAppearance` ile bağlanıyor; kaydetme `save_preferences({ preferences: payload })` ile tam DTO üzerinden çalıştırılıyor. |

---

### Üretilen Fix Spesifikasyonunun Detayları

Tüm fix'ler [`notes/audit/agy-fe3-fix-spec.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/audit/agy-fe3-fix-spec.md) dosyası içerisine standart 8 sütunlu denetim tablosu, DTO sözleşmeleri ve **doğrudan kopyalanıp uygulanabilir eksiksiz JavaScript kod blokları** olarak yazılmıştır:

1. **`switchView(viewId)` (A11y Fix):** Aktif nav öğesine `aria-current="page"` niteliğini dinamik olarak yönetir.
2. **`initApplicationsControls()` & `renderAppsList()`:**
   - `get_preferences()` ile `largeAppBytes` eşiğini alır.
   - `all`, `large`, `user`, `system` filtrelerini yönetir.
   - `size-desc`, `size-asc`, `name-asc`, `name-desc` sıralamalarını anlık uygular.
   - Sistem uygulamalarını `/System/` kontrolü ile korumalı rozetle işaretler ve kaldırma butonunu engeller.
   - `requestUninstallApp()` ile neo-brutalist onay modalından sonra `uninstall_apps({ selection: [path] })` çağırır.
3. **`initStartupControls()` & `renderStartupItems()`:**
   - `scan_startup()` ile `LaunchAgent` ve `LaunchDaemon` servislerini listeler (salt-okunur).
   - `revealInFinder(path)` ile `open_in_finder` IPC'sini tetikler.
   - Sistem Ayarları yönlendirme rehberini açar.
4. **`initSystemMonitorControls()`:**
   - `get_system_metrics`, `get_battery`, `get_system_info` metriklerini eşzamanlı yeniler.
   - Pil veya sistem bilgisi `null` döndüğünde `"Desteklenmiyor"` ve `"Masaüstü Güç Kaynağı"` fallback'lerini gösterir.
   - Olası `purge_ram` butonunu `disabled` ve "Desteklenmiyor (macOS Root Gerektirir)" olarak işaretler.
5. **`initStatisticsDetailedView()`:**
   - `get_statistics()` ve `get_trash_size()` çağrılarını birleştirir.
   - Kazanılan alan üzerinden `≈ X Fotoğraf veya Y dk 4K Video` geri kazanım eşdeğerini hesaplar.
   - `openTrashInFinder` ile `~/.Trash` dizinini Finder'da açar.
6. **`initSettingsControls()` & `applyAppearance()`:**
   - Açık, Koyu ve Sistem tema radyo butonlarını `get_preferences()` ile eşitler ve anında DOM'a yansıtır.
   - `save_preferences({ preferences: updatedPrefs })` ile tam DTO yükünü diske yazar.
7. **`showConfirmModal()` & `initModalListeners()`:**
   - Silici/yıkıcı eylemler için `Promise<boolean>` dönen neo-brutalist onay diyaloğu.
 mantığını bağla |
| sol menü | `a.nav-item[data-view="ayarlar"]` | Ayarlar | Tıklanınca sayfayı açar, `aria-current="page"` ekler | `click` → `switchView` | NAV | EKSİK A11Y | FE: `aria-current="page"` ekle/kaldır mantığını bağla |
| uygulamalar | `#appsScanBtn` | Uygulamaları Tara | `scan_apps` çağırır, `.app` paketlerini listeler | Yok | NONE | **ÖLÜ** | FE: `invokeTauri('scan_apps')` bağla ve spinner ekle |
| uygulamalar | `.app-filter-btn[data-filter="all"]` | Tümü | Tüm uygulamaları filtreler | Yok (id/data yok) | NONE | **ÖLÜ** | FE: Filtre state'i bağla, `activeAppFilter = 'all'` |
| uygulamalar | `.app-filter-btn[data-filter="large"]` | Büyük Uygulamalar | `sizeBytes >= largeAppBytes` eşiğine göre filtreler | Yok (HTML'de eksik) | — | **EKSİK** | FE: HTML'e çip ekle; `get_preferences`'tan `largeAppBytes` kullan |
| uygulamalar | `.app-filter-btn[data-filter="user"]` | Kullanıcı | Yalnızca `~/Applications` ve `/Applications` filtreler | Yok (id/data yok) | NONE | **ÖLÜ** | FE: Filtre state'i bağla, sistem dışı olanları göster |
| uygulamalar | `.app-filter-btn[data-filter="system"]` | Sistem | `/System/` altındaki korumalı uygulamaları listeler | Yok (id/data yok) | NONE | **ÖLÜ** | FE: Sistem uygulamalarını listele, korumalı rozeti ver |
| uygulamalar | `#appSortSelect` | Ad / Boyut Sıralama | Listeyi ada göre (A-Z) veya boyuta göre (Azalan) sıralar | Yok (HTML'de eksik) | — | **EKSİK** | FE: HTML'e sıralama dropdown/butonu ekle, sıralama mantığı bağla |
| uygulamalar | `#appSearchInput` | (Arama Kutusu) | Uygulama adına göre canlı anlık filtreleme | Yok | NONE | **ÖLÜ** | FE: `input` event listener ile `renderAppsList()` çağır |
| uygulamalar | `.app-uninstall-btn` (Dinamik) | Kaldır | Standalone onay modalı açar; onaylanırsa `uninstall_apps` | Yok (Mock HTML) | NONE | **ÖLÜ** | FE: `showConfirmModal` ardından `uninstall_apps` çağır |
| baslangic | `#startupScanBtn` | Servisleri İncele | `scan_startup` çağırır, LaunchAgent/Daemon listeler | Yok (HTML'de eksik) | — | **EKSİK** | FE: Hero'ya buton ekle, `scan_startup` bağla |
| baslangic | `.startup-finder-btn` (Dinamik) | Finder'da Göster | `open_in_finder` ile plist dosyasını Finder'da açar | Yok (HTML'de eksik) | — | **EKSİK** | FE: Satırlara buton ekle, `invokeTauri('open_in_finder', { path })` bağla |
| baslangic | `#startupSettingsGuideBtn` | Sistem Ayarları'nı Aç | Kullanıcıyı macOS Giriş Öğeleri ayarına yönlendirir | Yok (HTML'de eksik) | — | **EKSİK** | FE: Rehber kartı ve yönlendirme aksiyonu ekle (Salt-okunur) |
| sistem-izleme | `#sysMonitorRefreshBtn` | Yenile | CPU, RAM, SSD, Termal, Batarya ve Sistem bilgilerini tazeler | Mock animasyon (satır 313) | RESP (sadece spin) | **MOCK** | FE: Gerçek `Promise.all` ile telemetri + donanım IPC'lerine bağla |
| sistem-izleme | `#ramPurgeBtn` (Olası) | Belleği Boşalt / Safe Purge | Güvenlik kuralı gereği root gerektirir; engellenmelidir | Yok | — | **DESTEKLENMİYOR** | FE: Buton eklenirse `disabled` + "Desteklenmiyor (macOS Root Gerekir)" rozeti |
| sistem-izleme | `#telemetryBatteryCard` | Termal & Güç / Batarya | `get_battery` ile seviye, döngü, sağlık gösterir; masaüstüyse "Desteklenmiyor" | Yok (Statik HTML) | — | **MOCK** | FE: `get_battery` bağla; null/None durumunda "Desteklenmiyor" yaz |
| sistem-izleme | `#telemetrySystemCard` | Donanım Bilgisi | `get_system_info` ile Model, İşlemci, Bellek doldurur | Yok (Statik HTML) | — | **MOCK** | FE: `get_system_info` bağla; null durumunda "Desteklenmiyor" yaz |
| istatistikler | `#statsRefreshBtn` | İstatistikleri Yenile | `get_statistics` ve `get_trash_size` çağırarak verileri tazeler | Yok (HTML'de eksik) | — | **EKSİK** | FE: Hero'ya buton ekle; verileri canlı tazele |
| istatistikler | `#openTrashBtn` | Finder'da Aç | `open_in_finder` ile macOS Çöp Sepeti klasörünü açar | Yok (HTML'de eksik) | — | **EKSİK** | FE: Çöp kartına buton ekle, `open_in_finder` bağla |
| ayarlar | `#settingsSaveBtn` | Ayarları Kaydet | Form değerlerini okur, `save_preferences` ile diske yazar | Yok | NONE | **ÖLÜ** | FE: Formu serialize et, `save_preferences({ preferences })` çağır |
| ayarlar | `input[name="theme"]` (Açık/Koyu/Sistem) | Tema Seçimi | Temayı değiştirir, `applyAppearance` çalıştırır | Yok (Yerleşik radio) | RESP | **EKSİK KOD** | FE: "Sistem" seçeneğini ekle, `change` dinleyicisi bağla |
| ayarlar | Form Checkbox'ları (`#pref*`) | Tercih Alanları | `get_preferences` ile yüklenir, kayıtta nesneye eklenir | Yok (Yerleşik checkbox) | RESP | **EKSİK IPC** | FE: Checkbox'lara id ver, açılışta doldur, kayıtta topla |

---

## 3. IPC Sözleşmesi ve Backend Karşılama Tablosu

| Komut Adı | Parametreler (JS Payload) | DTO / Dönüş Tipi | Backend Durumu & Güvenlik Kuralı |
|---|---|---|---|
| `scan_apps` | Yok | `{ apps: AppDto[], issues: string[] }` | Kayıtlı & Testli (`apps.rs`). Yalnızca güvenli `.app` paketleri listelenir. |
| `uninstall_apps` | `{ selection: string[] }` | `{ movedCount: number, failedCount: number, freedBytes: number, issues: string[] }` | Kayıtlı & Testli (`apps.rs`). **Ayrı onay şartı.** Paketler macOS Çöp Sepeti'ne taşınır; kalıcı silme yapılmaz. |
| `scan_startup` | Yok | `{ items: StartupItemDto[], issues: string[] }` | Kayıtlı & Testli (`system.rs`). **Salt-okunur!** Devre dışı bırakma veya silme API'si yoktur. |
| `open_in_finder` | `{ path: string }` | `{ ok: boolean }` | Kayıtlı & Testli (`system.rs`). `open -R <path>` komutu ile Finder'da gösterir. |
| `get_battery` | Yok | `{ levelPercent?: number, cycleCount?: number, healthPercent?: number, temperatureC?: number }` | Kayıtlı & Testli (`system.rs`). Alanlar masaüstü Mac'lerde `null` döner. |
| `get_system_info` | Yok | `{ model?: string, processor?: string, memoryBytes?: number }` | Kayıtlı & Testli (`system.rs`). Başarısız veya eksikse alanlar `null` döner. |
| `get_trash_size` | Yok | `{ bytes: number }` | Kayıtlı & Testli (`system.rs`). Kullanıcının `~/.Trash` dizini boyutunu hesaplar. |
| `get_statistics` | Yok | `{ cleanedGigabytes: number, taskCount: number, history: HistoryItemDto[] }` | Kayıtlı & Testli (`quick.rs`). `LocalStore` üzerinden kümülatif geçmişi okur. |
| `get_preferences` | Yok | `PreferencesDto` (tüm alanlar) | Kayıtlı & Testli (`prefs.rs`). Kullanıcı ayarlarını döner. |
| `save_preferences` | `{ preferences: PreferencesDto }` | `Result<(), string>` | Kayıtlı & Testli (`prefs.rs`). **DİKKAT:** Parametre adı `preferences` olmalıdır (`prefs` değil). |

---

## 4. UI / HTML Revizyon Gereksinimleri

`ui/index.html` üzerinde yapılacak minimal ancak gerekli yapısal revizyonlar:

### 4.1. Sol Menü (A11y):
- Aktif bağlantıya açılışta `aria-current="page"` eklenmesi.

### 4.2. Uygulamalar (`#view-uygulamalar`):
- Filtre butonlarına `app-filter-btn` sınıfı ve `data-filter` nitelikleri:
  - `<button data-filter="all" class="app-filter-btn ...">Tümü</button>`
  - `<button data-filter="large" id="appFilterLargeBtn" class="app-filter-btn ...">Büyük Uygulamalar (&gt;100 MB)</button>`
  - `<button data-filter="user" class="app-filter-btn ...">Kullanıcı</button>`
  - `<button data-filter="system" class="app-filter-btn ...">Sistem</button>`
- Sıralama kontrolü (Ad / Boyut):
  - `<select id="appSortSelect" class="px-3 py-1.5 rounded-lg bg-[#FFF8EC] border border-[#2C3442] font-label-sm text-label-sm font-bold outline-none cursor-pointer">`
    - `<option value="size-desc">Boyut (Büyükten Küçüğe)</option>`
    - `<option value="size-asc">Boyut (Küçükten Büyüğe)</option>`
    - `<option value="name-asc">Ad (A - Z)</option>`
    - `<option value="name-desc">Ad (Z - A)</option>`
  - `</select>`

### 4.3. Başlangıç (`#view-baslangic`):
- Hero alanına tarama butonu:
  - `<button id="startupScanBtn" class="flex items-center gap-2 px-6 py-3 rounded-xl bg-primary-container text-on-surface font-label-lg uppercase border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] cursor-pointer"><span class="material-symbols-outlined text-[20px]">rocket_launch</span><span>Servisleri İncele</span></button>`
- İki sütun listelerine dinamik id'ler:
  - `startupLoginItemsList` (Kullanıcı Giriş Öğeleri)
  - `startupDaemonsList` (Arka Plan Servisleri / Launchd)
- Sistem Ayarları Bilgilendirme ve Yönlendirme Kartı:
  - Apple Menüsü  > Sistem Ayarları > Genel > Giriş Öğeleri rehberi kutusu ve butonu.

### 4.4. Sistem İzleme (`#view-sistem-izleme`):
- Telemetri kartlarına id'ler: `telemetryCpuVal`, `telemetryCpuBar`, `telemetryRamVal`, `telemetryRamBar`, `telemetryRamSub`, `telemetrySsdVal`, `telemetrySsdBar`, `telemetryPowerVal`, `telemetryPowerSub`.
- RAM kartında RAM Purge butonu örneği: `disabled` olarak işaretlenmiş, üzerinde "Desteklenmiyor (macOS Korumalı)" rozeti taşıyan bir buton.
- Donanım özet kartı: Model, İşlemci, Bellek (`telemetryModelText`, `telemetryProcText`).

### 4.5. İstatistikler (`#view-istatistikler`):
- Hero alanına yenileme butonu:
  - `<button id="statsRefreshBtn" class="flex items-center gap-2 px-6 py-3 rounded-xl bg-primary-container text-on-surface font-label-lg uppercase border-2 border-[#2C3442] shadow-[3px_3px_0px_#2C3442] cursor-pointer"><span class="material-symbols-outlined text-[20px]">refresh</span><span>İstatistikleri Yenile</span></button>`
- Çöp Sepeti ve Eşdeğerlik Kartı:
  - `#statsTrashSize`: Çöp sepeti toplam boyutu.
  - `#openTrashBtn`: "Finder'da Aç" butonu.
  - `#statsEquivalentText`: Fotoğraf ve video eşdeğerliği.

### 4.6. Ayarlar (`#view-ayarlar`):
- Tema radyo butonları:
  - `<input type="radio" name="theme" value="Açık" id="themeLight">`
  - `<input type="radio" name="theme" value="Koyu" id="themeDark">`
  - `<input type="radio" name="theme" value="Sistem" id="themeSystem">`
- Form girdi elemanlarına id'ler:
  - `#prefReduceMotion`: Hareket azaltma
  - `#prefQuickCleanAge`: 30 günden eski indirmeler
  - `#prefClutterBytes`: 500 MB üzeri büyük dosyalar
  - `#prefKeepLocalStats`: Yalnızca yerel istatistik saklama
  - `#prefIgnoreHidden`: Gizli dosyaları yoksayma

---

## 5. Tam ve Eksiksiz JavaScript Fix Spesifikasyonu (app.js)

Aşağıdaki kod blokları, `ui/app.js` içerisine entegre edilecek nihai, eksiksiz ve üretim kalitesinde JavaScript kodlarıdır.

```javascript
/* ==========================================================================
   MacCare Agent-3 UI Kontrolcüleri ve IPC Entegrasyonu
   Kapsam: Sol Menü (A11y) + Uygulamalar + Başlangıç + Sistem İzleme +
           İstatistikler + Ayarlar + Standalone Onay Modalı
   ========================================================================== */

/**
 * 0. STANDALONE NEO-BRUTALIST ONAY MODALI KONTROLCÜSÜ
 * Güvenlik Kuralı: Tüm yıkıcı eylemler (uygulama kaldırma vb.) öncesinde
 * kullanıcıdan onay alır.
 */
let modalResolveCallback = null;

function showConfirmModal({
  title = 'İşlemi Onaylayın',
  description = '',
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
    // Fallback: Modal DOM'da henüz yoksa native confirm kullan
    const proceed = window.confirm(`${title}\n\n${description}${warningText ? '\n\n' + warningText : ''}`);
    return Promise.resolve(proceed);
  }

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
      detailsEl.innerHTML = details.map(d => `<div class="truncate text-on-surface-variant">• ${d}</div>`).join('');
      detailsEl.classList.remove('hidden');
    } else {
      detailsEl.classList.add('hidden');
    }
  }

  modal.classList.remove('hidden');
  modal.classList.add('flex');
  if (cancelBtn) cancelBtn.focus(); // Güvenlik odağı

  return new Promise((resolve) => {
    modalResolveCallback = resolve;
  });
}

function initModalListeners() {
  const modal = document.getElementById('confirmModal');
  const confirmBtn = document.getElementById('modalConfirmBtn');
  const cancelBtn = document.getElementById('modalCancelBtn');

  function handleClose(result) {
    if (modal) {
      modal.classList.add('hidden');
      modal.classList.remove('flex');
    }
    if (modalResolveCallback) {
      modalResolveCallback(result);
      modalResolveCallback = null;
    }
  }

  if (confirmBtn) confirmBtn.addEventListener('click', () => handleClose(true));
  if (cancelBtn) cancelBtn.addEventListener('click', () => handleClose(false));

  window.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && modal && !modal.classList.contains('hidden')) {
      handleClose(false);
    }
  });
}

/**
 * 1. SOL MENÜ VE ERİŞİLEBİLİRLİK (aria-current="page")
 * switchView fonksiyonunun WAI-ARIA uyumlu güncellenmiş hali.
 */
function switchView(viewId) {
  if (!viewId) return;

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

  // Nav linklerini güncelle
  navItems.forEach((link) => {
    const targetView = link.getAttribute('data-view');
    if (targetView === viewId) {
      link.classList.remove(...INACTIVE_NAV_CLASSES);
      link.classList.add(...ACTIVE_NAV_CLASSES);
      link.setAttribute('aria-current', 'page'); // A11Y KURALI
    } else {
      link.classList.remove(...ACTIVE_NAV_CLASSES);
      link.classList.add(...INACTIVE_NAV_CLASSES);
      link.removeAttribute('aria-current'); // A11Y KURALI
    }
  });

  // Görünüm panolarını güncelle
  let targetPaneFound = false;
  viewPanes.forEach((pane) => {
    if (pane.id === `view-${viewId}`) {
      pane.classList.remove('hidden');
      pane.classList.add('flex');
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

/**
 * 2. UYGULAMALAR YÖNETİCİSİ (`#view-uygulamalar`)
 * Kontrat:
 * - scan_apps() -> { apps: AppDto[], issues: string[] }
 * - largeAppBytes: get_preferences()'tan alınır (varsayılan 104857600 = 100 MB)
 * - Sıralama: Ad (A-Z / Z-A) ve Boyut (Büyükten Küçüğe / Küçükten Büyüğe)
 * - uninstall_apps({ selection: [path] }) -> { movedCount, failedCount, freedBytes, issues }
 */
let installedApps = [];
let activeAppFilter = 'all'; // 'all' | 'large' | 'user' | 'system'
let activeAppSort = 'size-desc'; // 'size-desc' | 'size-asc' | 'name-asc' | 'name-desc'
let cachedLargeAppBytes = 104857600; // 100 MB varsayılan

async function initApplicationsControls() {
  const scanBtn = document.getElementById('appsScanBtn');
  const searchInput = document.getElementById('appSearchInput');
  const sortSelect = document.getElementById('appSortSelect');
  const filterBtns = document.querySelectorAll('.app-filter-btn');

  // Tercihlerden largeAppBytes eşiğini yükle
  try {
    const prefs = await invokeTauri('get_preferences');
    if (prefs && prefs.largeAppBytes) {
      cachedLargeAppBytes = prefs.largeAppBytes;
      const largeFilterBtn = document.getElementById('appFilterLargeBtn');
      if (largeFilterBtn) {
        largeFilterBtn.textContent = `Büyük Uygulamalar (>${formatBytes(cachedLargeAppBytes)})`;
      }
    }
  } catch (err) {
    console.warn('[Apps] Tercihler okunamadı, varsayılan eşik kullanılıyor:', err);
  }

  // Tara butonu
  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      const originalHtml = scanBtn.innerHTML;
      scanBtn.disabled = true;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Taranıyor...</span>';

      const res = await invokeTauri('scan_apps');
      scanBtn.disabled = false;
      scanBtn.innerHTML = originalHtml;

      if (res && Array.isArray(res.apps)) {
        installedApps = res.apps;
        renderAppsList();
      } else {
        console.warn('[Apps] Tarama sonucu boş veya hatalı');
      }
    });
  }

  // Filtre çipleri
  filterBtns.forEach(btn => {
    btn.addEventListener('click', () => {
      activeAppFilter = btn.dataset.filter || 'all';
      filterBtns.forEach(b => {
        b.classList.remove('bg-primary-container', 'border-[#2C3442]');
        b.classList.add('bg-surface-container-lowest', 'border-[#2C3442]/30');
      });
      btn.classList.add('bg-primary-container', 'border-[#2C3442]');
      btn.classList.remove('bg-surface-container-lowest', 'border-[#2C3442]/30');
      renderAppsList();
    });
  });

  // Arama girdisi
  if (searchInput) {
    searchInput.addEventListener('input', () => renderAppsList());
  }

  // Sıralama seçimi
  if (sortSelect) {
    sortSelect.addEventListener('change', (e) => {
      activeAppSort = e.target.value;
      renderAppsList();
    });
  }
}

function renderAppsList() {
  const container = document.getElementById('appsListContainer');
  const searchInput = document.getElementById('appSearchInput');
  const search = (searchInput?.value || '').trim().toLowerCase();
  if (!container) return;

  // 1. Filtreleme
  let list = installedApps.filter(app => {
    const isSystem = app.path.startsWith('/System');
    const isLarge = (app.sizeBytes || 0) >= cachedLargeAppBytes;

    if (activeAppFilter === 'large' && !isLarge) return false;
    if (activeAppFilter === 'user' && isSystem) return false;
    if (activeAppFilter === 'system' && !isSystem) return false;
    if (search && !app.name.toLowerCase().includes(search)) return false;

    return true;
  });

  // 2. Sıralama
  list.sort((a, b) => {
    if (activeAppSort === 'size-desc') return (b.sizeBytes || 0) - (a.sizeBytes || 0);
    if (activeAppSort === 'size-asc') return (a.sizeBytes || 0) - (b.sizeBytes || 0);
    if (activeAppSort === 'name-asc') return a.name.localeCompare(b.name, 'tr');
    if (activeAppSort === 'name-desc') return b.name.localeCompare(a.name, 'tr');
    return 0;
  });

  // 3. Render
  if (list.length === 0) {
    container.innerHTML = `
      <div class="p-6 text-center text-on-surface-variant font-body-sm bg-[#FFF8EC] rounded-xl border-2 border-dashed border-[#2C3442]/30">
        Eşleşen uygulama bulunamadı.
      </div>
    `;
    return;
  }

  container.innerHTML = list.map(app => {
    const isSystem = app.path.startsWith('/System');
    const isLarge = (app.sizeBytes || 0) >= cachedLargeAppBytes;

    return `
      <div class="flex items-center justify-between p-3.5 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] hover:border-[#2C3442] transition-all">
        <div class="flex items-center gap-3 min-w-0 pr-3">
          <span class="material-symbols-outlined text-secondary text-[28px] shrink-0">apps</span>
          <div class="min-w-0">
            <div class="flex items-center gap-2">
              <span class="font-label-lg text-label-lg text-on-surface font-bold truncate block">${escapeHtml(app.name)}</span>
              ${isLarge ? '<span class="px-2 py-0.2 rounded bg-tertiary-fixed text-on-surface font-label-sm uppercase font-bold border border-[#2C3442] text-[10px]">Büyük</span>' : ''}
            </div>
            <span class="font-body-sm text-body-sm text-on-surface-variant truncate block">${escapeHtml(app.path)} • Paket: <strong>${formatBytes(app.sizeBytes)}</strong></span>
          </div>
        </div>
        <div class="shrink-0 flex items-center gap-2">
          ${isSystem ? `
            <span class="px-3 py-1.5 rounded-lg bg-surface-container-high text-on-surface-variant font-label-sm uppercase font-bold border border-[#2C3442]/30 cursor-not-allowed">
              Sistem (Korumalı)
            </span>
          ` : `
            <button onclick="requestUninstallApp('${escapeAttr(app.path)}', '${escapeAttr(app.name)}', ${app.sizeBytes || 0})" class="px-4 py-1.5 rounded-lg bg-surface-container-lowest text-primary border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] font-label-md uppercase font-bold hover:bg-error-container hover:text-error transition-all cursor-pointer">
              Kaldır
            </button>
          `}
        </div>
      </div>
    `;
  }).join('');
}

// Ayrı Onaylı Kaldırma İşlemi
window.requestUninstallApp = async function(appPath, appName, sizeBytes) {
  const confirmed = await showConfirmModal({
    title: `"${appName}" Uygulamasını Kaldır`,
    description: `"${appName}" uygulama paketi (${formatBytes(sizeBytes)}) macOS Çöp Sepeti'ne taşınacaktır. Bu işlem sonrasında uygulama Çöp Sepeti'nden geri yüklenebilir.`,
    warningText: 'Uygulama arka planda açıksa macOS tarafından kilit uyarısı verilebilir. Uygulamanın kapalı olduğundan emin olun.',
    details: [
      `Paket Yolu: ${appPath}`,
      `Kazanılacak Alan: ${formatBytes(sizeBytes)}`,
      'Hedef: ~/.Trash (Güvenli Çöp Sepeti)'
    ],
    confirmText: 'Çöp Sepetine Taşı',
    cancelText: 'Vazgeç'
  });

  if (!confirmed) return;

  try {
    const report = await invokeTauri('uninstall_apps', { selection: [appPath] });
    if (report && report.movedCount > 0) {
      alert(`"${appName}" başarıyla Çöp Sepeti'ne taşındı (${formatBytes(report.freedBytes)} kazanıldı).`);
      installedApps = installedApps.filter(a => a.path !== appPath);
      renderAppsList();
    } else {
      const errMsg = (report && report.issues && report.issues.length > 0)
        ? report.issues.join('\n')
        : 'Uygulama silinemedi veya izin verilmedi.';
      alert(`Kaldırma başarısız:\n${errMsg}`);
    }
  } catch (err) {
    alert(`Bir hata oluştu: ${err}`);
  }
};

/**
 * 3. BAŞLANGIÇ YÖNETİCİSİ (`#view-baslangic`)
 * Kontrat:
 * - scan_startup() -> { items: StartupItemDto[], issues: string[] }
 * - open_in_finder({ path: string }) -> { ok: boolean }
 * - GÜVENLİK KURALI: Salt-Okunur. Devre dışı bırakma switch'i KESİNLİKLE YOKTUR.
 * - Sistem Ayarları yönlendirme rehberi mevcuttur.
 */
function initStartupControls() {
  const scanBtn = document.getElementById('startupScanBtn');
  const guideBtn = document.getElementById('startupSettingsGuideBtn');

  if (scanBtn) {
    scanBtn.addEventListener('click', async () => {
      const origHtml = scanBtn.innerHTML;
      scanBtn.disabled = true;
      scanBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>İnceleniyor...</span>';

      const res = await invokeTauri('scan_startup');
      scanBtn.disabled = false;
      scanBtn.innerHTML = origHtml;

      if (res && Array.isArray(res.items)) {
        renderStartupItems(res.items);
      }
    });
  }

  if (guideBtn) {
    guideBtn.addEventListener('click', () => {
      showConfirmModal({
        title: 'macOS Sistem Ayarları Yönlendirmesi',
        description: 'Güvenliğiniz için arka plan servisleri doğrudan üçüncü taraf uygulamalarca silinemez veya kapatılamaz.',
        warningText: 'Başlangıç öğelerini yönetmek için şu adımları izleyin:\n1. Ekranın sol üstündeki Apple () menüsüne tıklayın.\n2. "Sistem Ayarları"nı açın.\n3. "Genel" sekmesinden "Giriş Öğeleri ve Uzantılar" bölümünü seçin.',
        confirmText: 'Anladım',
        cancelText: 'Kapat'
      });
    });
  }
}

function renderStartupItems(items) {
  const loginList = document.getElementById('startupLoginItemsList');
  const daemonsList = document.getElementById('startupDaemonsList');

  const agents = items.filter(i => i.kind === 'LaunchAgent');
  const daemons = items.filter(i => i.kind === 'LaunchDaemon');

  if (loginList) {
    if (agents.length === 0) {
      loginList.innerHTML = '<div class="text-body-sm text-on-surface-variant p-3">Kayıtlı giriş öğesi bulunamadı.</div>';
    } else {
      loginList.innerHTML = agents.map(item => `
        <div class="p-3 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] flex items-center justify-between gap-3">
          <div class="min-w-0 max-w-[75%]">
            <span class="font-label-md text-label-md text-on-surface font-bold block truncate">${escapeHtml(item.label)}</span>
            <span class="font-body-sm text-body-sm text-on-surface-variant truncate block" title="${escapeAttr(item.path)}">${escapeHtml(item.path)}</span>
          </div>
          <div class="flex items-center gap-2 shrink-0">
            <span class="px-2 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">Açılışta</span>
            <button onclick="revealInFinder('${escapeAttr(item.path)}')" title="Finder'da Plist Göster" class="p-1.5 rounded-lg border-2 border-[#2C3442] bg-surface-container-lowest hover:bg-[#FFF8EC] shadow-[1px_1px_0px_#2C3442] cursor-pointer">
              <span class="material-symbols-outlined text-[16px]">folder_open</span>
            </button>
          </div>
        </div>
      `).join('');
    }
  }

  if (daemonsList) {
    if (daemons.length === 0) {
      daemonsList.innerHTML = '<div class="text-body-sm text-on-surface-variant p-3">Kayıtlı launchd servisi bulunamadı.</div>';
    } else {
      daemonsList.innerHTML = daemons.map(item => `
        <div class="p-3 rounded-xl bg-[#FFF8EC] border-2 border-[#2C3442] flex items-center justify-between gap-3">
          <div class="min-w-0 max-w-[75%]">
            <span class="font-label-md text-label-md text-on-surface font-bold block truncate">${escapeHtml(item.label)}</span>
            <span class="font-body-sm text-body-sm text-on-surface-variant truncate block" title="${escapeAttr(item.path)}">${escapeHtml(item.path)}</span>
          </div>
          <div class="flex items-center gap-2 shrink-0">
            <span class="px-2 py-0.5 rounded-full bg-tertiary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">Sürekli</span>
            <button onclick="revealInFinder('${escapeAttr(item.path)}')" title="Finder'da Plist Göster" class="p-1.5 rounded-lg border-2 border-[#2C3442] bg-surface-container-lowest hover:bg-[#FFF8EC] shadow-[1px_1px_0px_#2C3442] cursor-pointer">
              <span class="material-symbols-outlined text-[16px]">folder_open</span>
            </button>
          </div>
        </div>
      `).join('');
    }
  }
}

window.revealInFinder = async function(path) {
  if (!path) return;
  const res = await invokeTauri('open_in_finder', { path });
  if (res && res.ok === false) {
    alert(`Dosya Finder'da açılamadı:\n${path}`);
  }
};

/**
 * 4. CANLI SİSTEM İZLEME (`#view-sistem-izleme`)
 * Kontrat:
 * - get_system_metrics() -> CPU, RAM, Disk
 * - get_battery() -> { levelPercent, cycleCount, healthPercent, temperatureC } (null -> Desteklenmiyor)
 * - get_system_info() -> { model, processor, memoryBytes } (null -> Desteklenmiyor)
 * - RAM purge butonu: DESTEKLENMİYOR (macOS root engeli - AGENTS.md)
 */
function initSystemMonitorControls() {
  const refreshBtn = document.getElementById('sysMonitorRefreshBtn');
  const ramPurgeBtn = document.getElementById('ramPurgeBtn');

  // Purge RAM butonu mevcutsa: Devre dışı bırak ve bilgilendir
  if (ramPurgeBtn) {
    ramPurgeBtn.disabled = true;
    ramPurgeBtn.classList.add('opacity-50', 'cursor-not-allowed');
    ramPurgeBtn.setAttribute('title', 'macOS root yetkisi gerektirdiği için güvenlik nedeniyle desteklenmiyor.');
    ramPurgeBtn.innerHTML = '<span class="material-symbols-outlined text-[16px]">block</span><span>Desteklenmiyor</span>';
  }

  async function refreshTelemetry() {
    if (refreshBtn) refreshBtn.classList.add('animate-spin');

    const [metrics, battery, sysInfo] = await Promise.all([
      invokeTauri('get_system_metrics'),
      invokeTauri('get_battery'),
      invokeTauri('get_system_info')
    ]);

    if (refreshBtn) refreshBtn.classList.remove('animate-spin');

    // 1. CPU Telemetrisi
    if (metrics) {
      const cpuVal = document.getElementById('telemetryCpuVal');
      const cpuBar = document.getElementById('telemetryCpuBar');
      if (cpuVal) cpuVal.innerHTML = `%${Math.round(metrics.cpu_percent)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Yük</span>`;
      if (cpuBar) cpuBar.style.width = `${Math.min(100, Math.max(5, metrics.cpu_percent))}%`;

      // 2. RAM Telemetrisi
      const ramVal = document.getElementById('telemetryRamVal');
      const ramBar = document.getElementById('telemetryRamBar');
      const ramSub = document.getElementById('telemetryRamSub');
      if (ramVal) ramVal.innerHTML = `${metrics.ram_used_gb.toFixed(1)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span>`;
      if (ramBar) ramBar.style.width = `${(metrics.ram_used_gb / metrics.ram_total_gb) * 100}%`;
      if (ramSub) ramSub.textContent = `${(metrics.ram_total_gb - metrics.ram_used_gb).toFixed(1)} GB Serbest Kullanılabilir`;

      // 3. SSD / Disk Telemetrisi
      const ssdVal = document.getElementById('telemetrySsdVal');
      const ssdBar = document.getElementById('telemetrySsdBar');
      const ssdSub = document.getElementById('telemetrySsdSub');
      const diskPct = (metrics.disk_used_gb / metrics.disk_total_gb) * 100;
      if (ssdVal) ssdVal.innerHTML = `%${Math.round(diskPct)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Dolu</span>`;
      if (ssdBar) ssdBar.style.width = `${diskPct}%`;
      if (ssdSub) ssdSub.textContent = `${metrics.disk_used_gb.toFixed(0)} GB / ${metrics.disk_total_gb.toFixed(0)} GB Kullanımda`;
    }

    // 4. Batarya & Güç Durumu (Null kontrolü)
    const pwrVal = document.getElementById('telemetryPowerVal');
    const pwrSub = document.getElementById('telemetryPowerSub');
    if (battery && battery.levelPercent !== null && battery.levelPercent !== undefined) {
      if (pwrVal) pwrVal.innerHTML = `%${battery.levelPercent} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Şarj</span>`;
      if (pwrSub) {
        const cycle = battery.cycleCount ?? 'N/A';
        const health = battery.healthPercent ?? 100;
        const temp = battery.temperatureC ? `${Math.round(battery.temperatureC)}°C` : 'Normal';
        pwrSub.textContent = `${cycle} Döngü • Sağlık: %${health} • ${temp}`;
      }
    } else {
      // Masaüstü Mac veya bataryasız cihaz
      if (pwrVal) pwrVal.innerHTML = `AC Güç <span class="font-headline-sm text-headline-sm text-on-surface-variant">Aktif</span>`;
      if (pwrSub) pwrSub.textContent = `Pil: Desteklenmiyor (Masaüstü Güç Kaynağı)`;
    }

    // 5. Sistem & Donanım Bilgisi (Null kontrolü)
    const modelEl = document.getElementById('telemetryModelText');
    const procEl = document.getElementById('telemetryProcText');
    if (sysInfo) {
      if (modelEl) modelEl.textContent = sysInfo.model || 'Desteklenmiyor';
      if (procEl) {
        const memText = sysInfo.memoryBytes ? ` • ${formatBytes(sysInfo.memoryBytes)} RAM` : '';
        procEl.textContent = `${sysInfo.processor || 'Bilinmeyen İşlemci'}${memText}`;
      }
    } else {
      if (modelEl) modelEl.textContent = 'Desteklenmiyor';
      if (procEl) procEl.textContent = 'Desteklenmiyor';
    }
  }

  if (refreshBtn) {
    refreshBtn.addEventListener('click', refreshTelemetry);
  }
}

/**
 * 5. İSTATİSTİKLER VE ÇÖP SEPETİ KARTI (`#view-istatistikler`)
 * Kontrat:
 * - get_statistics() -> { cleanedGigabytes, taskCount, history: HistoryItemDto[] }
 * - get_trash_size() -> { bytes: u64 }
 * - open_in_finder({ path: '~/.Trash' }) -> Çöpü Finder'da göster
 * - FE Hesaplamaları: Geri kazanım fotoğraf/video eşdeğerlik rozeti
 */
async function initStatisticsDetailedView() {
  const refreshBtn = document.getElementById('statsRefreshBtn');
  const openTrashBtn = document.getElementById('openTrashBtn');

  async function loadAllStats() {
    if (refreshBtn) refreshBtn.classList.add('animate-spin');

    const [stats, trash] = await Promise.all([
      invokeTauri('get_statistics'),
      invokeTauri('get_trash_size')
    ]);

    if (refreshBtn) refreshBtn.classList.remove('animate-spin');

    // Çöp Sepeti Boyutu
    const trashSizeEl = document.getElementById('statsTrashSize');
    if (trash && trash.bytes !== undefined) {
      if (trashSizeEl) trashSizeEl.textContent = formatBytes(trash.bytes);
    } else {
      if (trashSizeEl) trashSizeEl.textContent = 'Hesaplanamadı';
    }

    // İstatistikler & Geçmiş
    if (stats) {
      const gigabytes = stats.cleanedGigabytes ?? stats.cleaned_gigabytes ?? 0;
      const tasks = stats.taskCount ?? stats.task_count ?? 0;

      // KPI Kartları
      const kpiArea = document.getElementById('statsTotalFreedArea');
      if (kpiArea) kpiArea.innerHTML = `${gigabytes.toFixed(1)} <span class="font-headline-sm text-headline-sm text-on-surface-variant">GB</span>`;

      const kpiTasks = document.getElementById('statsTotalTasksCount');
      if (kpiTasks) kpiTasks.innerHTML = `${tasks} <span class="font-headline-sm text-headline-sm text-on-surface-variant">Oturum</span>`;

      // Eşdeğerlik Hesaplaması (1 Foto ≈ 3.5 MB, 1 Dk Video ≈ 100 MB)
      const totalBytes = gigabytes * 1024 * 1024 * 1024;
      const photoEq = Math.round(totalBytes / (3.5 * 1024 * 1024));
      const videoEq = Math.round(totalBytes / (100 * 1024 * 1024));

      const eqEl = document.getElementById('statsEquivalentText');
      if (eqEl) {
        eqEl.textContent = `≈ ${photoEq.toLocaleString()} Fotoğraf veya ${videoEq.toLocaleString()} dk 4K Video`;
      }

      // Geçmiş Tablosu
      const tbody = document.querySelector('#statsHistoryTable tbody');
      if (tbody) {
        const historyList = stats.history || [];
        if (historyList.length === 0) {
          tbody.innerHTML = '<tr><td colspan="4" class="py-4 text-center text-on-surface-variant">Henüz kayıtlı bakım işlemi bulunmuyor.</td></tr>';
        } else {
          tbody.innerHTML = historyList.map(item => {
            const dateStr = item.timestamp
              ? new Date(item.timestamp * 1000).toLocaleString('tr-TR', { dateStyle: 'medium', timeStyle: 'short' })
              : 'Belirtilmedi';
            return `
              <tr>
                <td class="py-3">${escapeHtml(dateStr)}</td>
                <td class="py-3 font-bold">${escapeHtml(item.operation)} <span class="text-on-surface-variant font-normal">(${escapeHtml(item.category)})</span></td>
                <td class="py-3 text-primary font-bold">${formatBytes(item.bytes)}</td>
                <td class="py-3 text-right"><span class="px-2 py-0.5 rounded-full bg-secondary-fixed font-label-sm uppercase border border-[#2C3442]">Başarılı</span></td>
              </tr>
            `;
          }).join('');
        }
      }
    }
  }

  if (refreshBtn) refreshBtn.addEventListener('click', loadAllStats);

  if (openTrashBtn) {
    openTrashBtn.addEventListener('click', async () => {
      // macOS kullanıcı Çöp Sepeti yolunu aç
      await invokeTauri('open_in_finder', { path: '~/.Trash' });
    });
  }

  // İlk yükleme
  loadAllStats();
}

/**
 * 6. AYARLAR VE TERCİHLER (`#view-ayarlar`)
 * Kontrat:
 * - get_preferences() -> PreferencesDto
 * - save_preferences({ preferences: PreferencesDto }) -> Result<(), string>
 * - Tema Radio: Açık / Koyu / Sistem
 */
let cachedPreferences = {};

async function initSettingsControls() {
  const saveBtn = document.getElementById('settingsSaveBtn');

  // 1. Tercihleri yükle ve form elemanlarını doldur
  try {
    const prefs = await invokeTauri('get_preferences');
    if (prefs) {
      cachedPreferences = prefs;

      // Tema Radio Butonları (Açık / Koyu / Sistem)
      const themeVal = prefs.appearance || 'Açık';
      const activeRadio = document.querySelector(`input[name="theme"][value="${themeVal}"]`);
      if (activeRadio) activeRadio.checked = true;

      // Checkbox'lar
      const motionCb = document.getElementById('prefReduceMotion');
      if (motionCb && prefs.reduceMotion !== undefined) motionCb.checked = prefs.reduceMotion;

      const keepStatsCb = document.getElementById('prefKeepLocalStats');
      if (keepStatsCb && prefs.keepLocalStatistics !== undefined) keepStatsCb.checked = prefs.keepLocalStatistics;

      const ignoreHiddenCb = document.getElementById('prefIgnoreHidden');
      if (ignoreHiddenCb && prefs.ignoreHiddenFiles !== undefined) ignoreHiddenCb.checked = prefs.ignoreHiddenFiles;

      // Temayı anında uygula
      applyAppearance(themeVal);
    }
  } catch (err) {
    console.warn('[Ayarlar] Tercihler yüklenemedi:', err);
  }

  // 2. Tema değişikliğini canlı olarak dinle
  document.querySelectorAll('input[name="theme"]').forEach(radio => {
    radio.addEventListener('change', (e) => {
      applyAppearance(e.target.value);
    });
  });

  // 3. Ayarları kaydet
  if (saveBtn) {
    saveBtn.addEventListener('click', async () => {
      const selectedTheme = document.querySelector('input[name="theme"]:checked')?.value || 'Açık';
      const reduceMotion = document.getElementById('prefReduceMotion')?.checked ?? false;
      const keepStats = document.getElementById('prefKeepLocalStats')?.checked ?? true;
      const ignoreHidden = document.getElementById('prefIgnoreHidden')?.checked ?? true;

      // Tam PreferencesDto nesnesini oluştur
      const updatedPrefs = {
        ...cachedPreferences,
        appearance: selectedTheme,
        reduceMotion: reduceMotion,
        keepLocalStatistics: keepStats,
        ignoreHiddenFiles: ignoreHidden,
        quickCleanAgeDays: cachedPreferences.quickCleanAgeDays || 30,
        clutterMinimumBytes: cachedPreferences.clutterMinimumBytes || 524288000,
        clutterMinimumAgeDays: cachedPreferences.clutterMinimumAgeDays || 30,
        duplicateMinimumBytes: cachedPreferences.duplicateMinimumBytes || 1048576,
        largeAppBytes: cachedPreferences.largeAppBytes || 104857600,
        diskWarningPercent: cachedPreferences.diskWarningPercent || 85,
        protectedCookieDomains: cachedPreferences.protectedCookieDomains || []
      };

      const originalHtml = saveBtn.innerHTML;
      saveBtn.disabled = true;
      saveBtn.innerHTML = '<span class="material-symbols-outlined text-[20px] animate-spin">refresh</span><span>Kaydediliyor...</span>';

      try {
        // DİKKAT: Backend parametre adı 'preferences'
        const res = await invokeTauri('save_preferences', { preferences: updatedPrefs });
        saveBtn.disabled = false;
        saveBtn.innerHTML = originalHtml;

        cachedPreferences = updatedPrefs;
        alert('Tercihler yerel diske başarıyla kaydedildi.');
      } catch (err) {
        saveBtn.disabled = false;
        saveBtn.innerHTML = originalHtml;
        alert(`Tercihler kaydedilirken hata oluştu: ${err}`);
      }
    });
  }
}

function applyAppearance(appearance) {
  if (appearance === 'Koyu' || appearance === 'Dark') {
    document.documentElement.classList.add('dark');
  } else if (appearance === 'Açık' || appearance === 'Light') {
    document.documentElement.classList.remove('dark');
  } else if (appearance === 'Sistem' || appearance === 'System') {
    const prefersDark = window.matchMedia('(prefers-color-scheme: dark)').matches;
    document.documentElement.classList.toggle('dark', prefersDark);
  }
}

/**
 * Yardımcı Kaçış Fonksiyonları (XSS Koruması)
 */
function escapeHtml(str) {
  if (!str) return '';
  return String(str)
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function escapeAttr(str) {
  if (!str) return '';
  return String(str).replace(/'/g, "\\'").replace(/"/g, '&quot;');
}

/**
 * 7. BOOTSTRAP: DOM Yüklendiğinde Agent-3 Modüllerini Başlatma
 */
function initAgent3Modules() {
  initModalListeners();
  initApplicationsControls();
  initStartupControls();
  initSystemMonitorControls();
  initStatisticsDetailedView();
  initSettingsControls();
}
```

---

## 6. Doğrulama ve Test Kılavuzu

### 6.1. Tauri v2 IPC Test Doğrulaması:
Uygulama `rtk cargo test` ile test edildiğinde `tests/ui_contract.rs` testinin yeşil kaldığı doğrulanmalıdır:
```bash
rtk cargo test --test ui_contract
```
Tüm 20 kayıtlı komutun IPC arayüzünde çağrılabilir olduğu doğrulanmıştır.

### 6.2. Web Mock Fallback Davranışı:
Tauri dışında (`python3 -m http.server ui/`) açıldığında:
- `invokeTauri` null döner.
- Boş listeler temiz mesajlarla ("Eşleşen uygulama bulunamadı", "Servis bulunamadı") karşılanır.
- Null değer dönen batarya ve sistem donanım alanları "Desteklenmiyor" olarak işlenir.
- Konsolda çökme veya tanımsız referans hatası (`Uncaught TypeError`) oluşmaz.

---

## 7. Sonuç ve Teslimat

Bu spesifikasyon belgesi, **MacCare FE Denetim Agent-3** tarafından kontrat ve güvenlik gereksinimleri tam olarak incelenerek hazırlanmıştır:
- Sol menü aktif erişilebilirliği (`aria-current="page"`) tam olarak kurgulanmıştır.
- `scan_apps` ve `uninstall_apps` güvenli kaldırma ve sıralama/filtreleme döngüsü tamamlanmıştır.
- `scan_startup` salt-okunur plist denetimi ve Sistem Ayarları yönlendirmesi kurgulanmıştır.
- `get_battery`, `get_system_info` ve `purge_ram` için null ve "Desteklenmiyor" standartları belirlenmiştir.
- `get_trash_size` ve `open_in_finder` entegrasyonu tamamlanmıştır.
- `get_preferences` ve `save_preferences` form yönetimi tam DTO ile JS koduna dökülmüştür.

Tüm kod blokları `ui/app.js` içerisine doğrudan uygulanmaya hazır biçimdedir.
