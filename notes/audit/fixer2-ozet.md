# FE Fixer-2 Değişiklik Özeti — ui/app.js

- **Tarih:** 2026-10-14
- **Kapsam:** Yalnızca `ui/app.js` (bu özet dosyası dışında tek değişiklik). `index.html` ve `src/` dokunulmadı.
- **Doğrulama:** `node --check ui/app.js` GEÇTİ. Ek olarak yerel HTTP sunucusu + sahte Tauri köprüsüyle tüm yeni akışlar tarayıcıda uçtan uca test edildi (aşağıda madde madde).
- **Girdi:** `notes/audit/kor-denetim2-raporu.md` (P1-1..4, P2-1..5), `notes/audit/ekran-*.md`, paralel işçinin eklediği yeni HTML id'leri.

## 0. Yeni altyapı: IPC hata ayrımı

- `invokeTauriDetailed(cmd, args)`: `{ok:true, data}` / `{ok:false, reason:'backend', error}` / `{ok:false, reason:'no-ipc'}` döner. Mevcut `invokeTauri` ve sözleşmesi BOZULMADI; eski çağıranlar aynen çalışıyor.
- `ipcErrorMessage(err)`: backend `Err` değerinden okunabilir mesaj çıkarır (`err.message` → `String(err)` → genel fallback).
- `showInvokeError(btn, res)`: backend hatasında GERÇEK mesajı gösterir; Tauri yoksa "Bağlantı yok: uygulama penceresinde dene" der (web önizlemede `showResultMotion` kendi standart mesajına normalizasyonu koruyor).
- Tüm YENİ çağrılar (scan_apps, scan_duplicates, pick_folder, scan_photos, clean_photos, uninstall_apps, perform_quick_clean-overview, get/save_preferences, get_statistics-fetch) bu yardımcıyı kullanır. Bu, denetim P2-5'i çözür: taramasız temizlik gibi senaryolarda artık "Önce tarama yapılmalıdır" gibi gerçek neden görünür.

## 1. Uygulamalar (EKRAN 6)

- `appsScanBtn` → `scan_apps` sonrası: mock satırlar dinamik listeyle değişir; `appsEmptyState` gizlenir (kart `appsListContainer` içinde olduğu için init'te referansı cachelenir; 0 sonuçlu taramada geri takılır).
- Satır şablonu: ad, yol • boyut, **source rozeti** (`source:"System"` → "Sistem", `"User"` → "Kullanıcı"; alan yoksa yol öneki fallback'i), `class="app-uninstall-btn"` + `data-path`/`data-name` içeren Kaldır butonu. `/System` önekli yollar savunmacı olarak "Sistem (Korumalı)" (butonsuz) kalır.
- Sayaçlar: `appsCountAll` / `appsCountUser` / `appsCountSystem` span'larına yazılır.
- Filtre çipleri `appsFilterAll/User/System`: tıklamada aktif stil değişimi (primary-container aktif / lowest pasif) + `source`'a göre listeyi filtreler; arama kutusu mevcut davranışla birleşik.
- Kaldır akışı: mevcut onay modalı hattı korundu → `uninstall_apps {selection:[path]}` → başarı/hata `invokeTauriDetailed` ile; `moved===0` iken `issues[0]` mesajı gösterilir.

## 2. Çift Dosyalar (EKRAN 4)

- Preset çipler `dupPresetDownloads/Documents/Desktop`: `data-folder` değerini okur → `scan_duplicates {folder:'Downloads'}` (göreli ad; backend `resolve_folder` ile home'a çözer — denetim P1-2 düzeltisinin FE tarafı). id'siz eski çipler için metin tabanlı legacy fallback bırakıldı (`:not([id])` seçiciyle çift bağlama yok).
- Tarama sonrası: `dupEmptyState` gizlenir (0 gruplu taramada geri gösterilir; listeden kopabildiği için referans cache'lendi), gruplar render edilir, `activeDupGroupIndex=0`.
- `updateDupCompareCard()`: `dupCompareStatus`'a aktif grubun KOPYA dosya adı yazılır; `dupCompareCard` ve soldaki Orijinal kartı (ad/yol/boyut satırları) aktif grupla güncellenir. Grup satırı tıklaması seçimi değiştirip karşılaştırma kartını yeniden besler. Eski `dupComparisonStage` grid yapısı tespit edilirse legacy tam-grid render fallback'i çalışır.
- `dupSelectFolderBtn` → `pick_folder`: **iptal/`null` dönerse TARAMA BAŞLATMAZ**, "Klasör seçilmedi" bilgi toast'u gösterir (denetim P1-3 düzeltisi). Gerçek yol dönerse o yolla tarar.

## 3. Genel Bakış (EKRAN 1)

- `cleanBtn`: kategoriler artık checkbox'lardan türetilir — `targetCacheCheck` → `['Caches']`, `targetBrowserCheck` → `['BrowserCookies','BrowserHistory']`; İndirilenler satırı (disabled/Yakında) kategori üretmez. Hiçbiri seçili değilse hata toast'u **"Önce bir hedef seçin"** (modal açılmadan). Eski id-only HTML için `#targetCache input` fallback'i vardır.
- Onay modalı detayında seçilen kategoriler listelenir; temizlik sonrası KPI/robot/istatistik güncellemeleri korundu.
- `quickScanBtn` başarılı tarama sonrası `kpi3Badge`'i **"Hazır"** yapar.
- `deepScanBtn`: app.js'te referansı zaten yoktu; temizlenecek eski kod bulunmadı (doğrulandı).

## 4. Fotoğraflar (EKRAN 5)

- Yeni state: `currentPhotoStateId`, `currentPhotos`, `currentPhotoSimilarGroups`, `photoSelection` (Set).
- `photosScanBtn` → `scan_photos {folder:null}` (backend default `~/Downloads`): 3 kategori kartı güncellenir + görünüme dinamik **"İnceleme Listesi"** paneli (`#photosReviewPanel`) eklenir: yalnız aday fotoğraflar (bulanık / karanlık / ekran görüntüsü / benzer-grup kopyaları) rozetleriyle listelenir, her satırda checkbox.
- `photosCleanBtn`: seçim >0 VE state varken enabled. Tıklamada: state yoksa veya seçim boşsa hata toast → onay modalı (dosya adları + toplam hacim) → `clean_photos {stateId, selection}` (artan index sıralı).
- Backend `take_state` tarama durumunu tükettiği için temizlik sonrası `stateId=null`, panel "yeniden tarayın" bilgilendirmesine döner, buton tekrar disable olur.

## 5. İstatistikler (EKRAN 9)

- `categoryNames` artık TÜRKÇE anahtarlara göre tasarım başlıkları verir: "Önbellek"→"Sistem Önbellekleri", "Günlük"→"Sistem Günlükleri", "Tarayıcı"→"Tarayıcı Verileri", "Yinelenen"→"Çift Dosyalar", "Fotoğraf"→"Fotoğraflar", "Uygulama"→"Uygulamalar", "Geliştirme"→"Geliştirme Kalıntıları", "Diğer"→"Diğer". Eski İngilizce kayıtlar için legacy anahtarlar fallback olarak kaldı.
- `fetchStatisticsDetailed`: IPC yoksa sessiz kalmaz — boş veriyle render eder ve **tek seferlik** "Bağlantı yok" toast'u basar (`statsOfflineNotified` bayrağı; çip/refresh tıklarında tekrarlanmaz). Backend hatasında gerçek mesaj gösterilir.

## 6. Ayarlar (EKRAN 10)

- `initSettingsControls` artık `get_preferences` ile formu DOLDURUR: `themeLight/themeDark/themeSystem` radyoları `prefs.appearance`'e ("Açık"|"Koyu"|"Sistem"; "Light/Dark/System" de kabul), `prefKeepStats` ← `keepLocalStatistics`, `prefIgnoreHidden` ← `ignoreHiddenFiles`, `prefReduceMotion` ← `reduceMotion` (mevcut davranış).
- `settingsSaveBtn`: FORMDAN OKUYARAK tam DTO gönderir — appearance radyodan ("Açık"|"Koyu"|"Sistem"; backend `appearance_from` kabul ediyor), `keepLocalStatistics`, `ignoreHiddenFiles`, `reduceMotion`; kalan alanlar prefs cache'inden (cache yoksa eski varsayılanlar). Başarı/hata ayrımı `res?.ok` ile (backend artık `{ok:true}` DTO döndürüyor — denetim P1-1 düzeltisi). Sabit `appearance:'Light'` / `keepLocalStatistics:true` yazımları kalktı (denetim P2-3).

## 7. Korunan davranışler (regresyon yok)

- Nav/hash yönlendirme, `switchView`, 2.5sn sistem metriği polling'i, onay modalı, toast/motion sistemi, Hızlı Temizlik (qc*), Tarayıcı, Başlangıç, Sistem İzleme ekranları ve tüm legacy `invokeTauri` çağrıları değiştirilmedi.
- `window.MacCare` API'si aynen korundu.

## Tarayıcıda doğrulanan senaryolar (sahte Tauri köprüsüyle)

1. `scan_apps` → 3 satır, "Sistem/Sistem/Kullanıcı" rozetleri, sayaçlar 3/1/2, empty state gizli; Kullanıcı filtresi → 1 satır, Sistem → 2, Tümü → 3; çip aktif stil değişimi çalışıyor.
2. `dupPresetDownloads` → `scan_duplicates {folder:'Downloads'}` çağrıldı; `dupCompareStatus`="rapor_kopya.pdf", orijinal kart "rapor.pdf"; 2. grup tıklaması → "video.mov"; `dupEmptyState` gizli.
3. `pick_folder → null` → 0 tarama + "Klasör seçilmedi" toast; yol dönerse o yolla tarama.
4. Boş hedef + `cleanBtn` → "Önce bir hedef seçin", modal açılmıyor; işaretli + onay → `perform_quick_clean {categories:['Caches','BrowserCookies','BrowserHistory']}`; `quickScanBtn` sonrası `kpi3Badge`="Hazır".
5. `scan_photos` → 4 fotoğraftan 3 adaylı panel; checkbox → temizleme butonu enable/disable; onay → `clean_photos {stateId:7, selection:[0]}`; sonrasında panel "yeniden tarayın" + buton disabled.
6. Ayarlar: prefs `appearance:'Koyu'` → themeDark işaretli; `keepLocalStatistics:false` → kutu boş; kaydet → radyo "Sistem" → DTO `appearance:"Sistem"` gönderildi, başarı toast'u.
7. İstatistikler: "Önbellek"→"Sistem Önbellekleri", "Tarayıcı"→"Tarayıcı Verileri" kartları; köprü yokken boş render + tek seferlik "Bağlantı yok" toast (çip tıklarında tekrarlanmıyor); backend `Err`'inde gerçek mesaj ("Önce tarama yapılmalıdır") gösteriliyor.

## Bilinen notlar

- `showResultMotion` web önizlemede kendi standart "Bağlantı yok" mesajına zorlar; yeni çağrılar `showInvokeError` ile ayrımı korur, mevcut yardımcının sözleşmesi bilinçli olarak değiştirilmedi.
- `initStatistics` (KPI) ve `loadInitialPreferences` legacy `invokeTauri` ile bırakıldı; görev kapsamı dışıydılar ve çalışıyorlar.
