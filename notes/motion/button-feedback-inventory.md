# Düğme Geri Bildirim Envanteri

**Tarih:** 2026-10-17 (Faz 3 sonu) · **Kaynak:** `ui/app.js` ve `ui/diskmap.js` içindeki tüm `addEventListener('click', …)` işleyicileri (68 yer) ve bağlandıkları düğmeler.
**Sözlük:** *Süre* — **anlık** (arayüz durumu), **kısa** (< 1 sn IPC / Finder), **uzun** (tarama, taşıma). *Geri bildirim* — **var** (mevcut), **eklenecek (Faz 6)** (elle yazılmış değişim `setButtonBusy` / `buttonResult` sistemine taşınabilir), **gerekmez** (gerekçeyle).
**Kural:** Sıfır Toast — geri bildirim tetikleyicinin yanında (düğme durumu + satır içi bant). Taşıma/silme düğmeleri her zaman ayrı onaydan sonra çalışır.

## Taşıma ve kaldırma eylemleri (uzun, onaylı)

Hepsi: onay penceresi → `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` (Faz 2) → IPC → `showResultMotion(btn, ok, message, { metrics })` → `buttonResult` (Faz 3: "N öğe · X ✓", 2,4 sn sonra özgün içerik) ya da hata durumunda sarsıntı + uyarı bandı.

| Düğme | Ekran | Süre | Geri bildirim |
|---|---|---|---|
| `cleanBtn` | Genel Bakış | uzun | var |
| `qcCleanBtn` | Hızlı Temizlik | uzun | var |
| `browserCleanBtn` | Tarayıcı Temizliği | uzun | var |
| `dupCleanBtn` | Çift Dosyalar | uzun | var |
| `photosCleanBtn` | Fotoğraflar | uzun | var |
| `.app-uninstall-btn` | Uygulamalar | uzun | var (kalıntı penceresi + "Kaldırılıyor…" + sonuç) |
| `dmTrashBtn` | Disk Haritası | uzun | var (Faz 2 + 3; ≥ 100 öğede ek uyarı) |

## Tarama başlatma (uzun) ve yeniden tarama (anlık)

| Düğme | Süre | Geri bildirim | Gerekçe |
|---|---|---|---|
| `quickScanBtn`, `deepScanBtn`, `qcScanBtn`, `browserScanBtn`, `dupScanBtn`, `photosScanBtn`, `appsScanBtn`, `startupScanBtn`, `dmScanBtn` | uzun | var | `runScanFlow`: ilerleme paneli (gerçek sayaçlar) ve hata bandı; tarama yalnız bu düğmelerle başlar |
| `dmCancelBtn` | anlık | var | ilerleme paneli kapanır; iptal metni satır içi bantta |
| `overviewRescanBtn`, `qcRescanBtn`, `browserRescanBtn`, `dupRescanBtn`, `photosRescanBtn`, `appsRescanBtn`, `startupRescanBtn`, `dmRescanBtn` | anlık | gerekmez | ekran anında boşta durumuna döner; durum değişimi geri bildirimdir |

## Klasör seçme, Finder ve sistem ayarları (kısa)

| Düğme | Süre | Geri bildirim | Gerekçe |
|---|---|---|---|
| `dupSelectFolderBtn`, `photosSelectFolderBtn`, `dmSelectFolderBtn` | kısa | var | seçilen yol çipe/etikete yazılır; "Klasör seçilmedi" satır içi bant |
| Klasör çipleri (`[data-folder]`, Çift Dosyalar / Fotoğraflar / Disk Haritası) | anlık | var | `applyOperationMotion('select_folder')` çip yaylanması + "SEÇİLDİ" pulu |
| `dmRevealBtn`, satırlardaki "Finder'da göster", Çift Dosyalar "Finder'da göster" | kısa | var | `applyOperationMotion('open_in_finder')` |
| `trashOpenBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Açılıyor…" değişimi + `open_in_finder`; `setButtonBusy`'e taşınabilir |
| `trashMeasureBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Ölçülüyor…" değişimi + sonuç bandı |
| `fdaOpenSettingsBtn`, `startupOpenLoginItemsBtn` | kısa | gerekmez | Sistem Ayarları açılır (uygulama odağı değişir); bant/pano kapanması yeterli |

## Yenile ve kaydet (kısa)

| Düğme | Süre | Geri bildirim | Gerekçe |
|---|---|---|---|
| `sysMonitorRefreshBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Güncelleniyor…" değişimi + `refresh_gauge`; `setButtonBusy`'e taşınabilir |
| `statsRefreshBtn` | kısa | var | `animate-spin` + `refresh_gauge`; içerik değişmediği için ayrı iş yok |
| `settingsSaveBtn` | kısa | eklenecek (Faz 6) | elle yazılmış "Kaydediliyor…" değişimi + `showResultMotion`; `setButtonBusy` + `buttonResult`'a taşınabilir |

## Başlangıç öğeleri

| Düğme | Süre | Geri bildirim | Gerekçe |
|---|---|---|---|
| `[role="switch"][data-startup-index]` | kısa | var | kapatırken onay penceresi; çalışırken `aria-busy` + `disabled`; hata satır içi bantta |

## Anlık arayüz durumu düğmeleri (geri bildirim gerekmez)

| Düğme | Gerekçe |
|---|---|
| Kenar çubuğu bağlantıları (`.nav-item[data-view]`), `goBrowserCleanBtn` | ekran geçişi (çıkış → takas → giriş) geri bildirimdir |
| Filtre/kategori çipleri (Tarayıcı, Çift Dosyalar türü, Fotoğraflar, İstatistik kategorileri), `appsFilterAll` / `appsFilterUser` / `appsFilterSystem`, `statsRangeAll` / `statsRange30` | seçili durum anında görünür (`syncChipGroupActive`, aktif sınıf) |
| `dupSelectRecommendedBtn`, `dupSelectNoneBtn`, liste içi `[data-more]` / `[data-toggle]`, fotoğraf onay kutusu ve küçük resim | liste anında yeniden çizilir |
| Işık kutusu (`photoLightboxClose`, arka plan), kalıntı penceresi arka planı, onay penceresi (`modalConfirmBtn`, `modalCancelBtn`, arka plan), satır içi uyarı kapatma | pencere/bant kapanması geri bildirimdir |
| Disk Haritası: kırıntı yolu, sekmeler, karo ve satır dokunuşu, "Tümünü seç", "Seçimi temizle" | seçim/gezinme durumu karo, satır ve özet çubuğunda anında görünür |

## Sonuç

Uzun işlemlerin tamamında (7 taşıma/kaldırma, 9 tarama) geri bildirim vardır. Elle yazılmış döndürücü/etiket değişimi kalan 4 düğme (`trashOpenBtn`, `trashMeasureBtn`, `sysMonitorRefreshBtn`, `settingsSaveBtn`) Faz 6 (isteğe bağlı, G3'te sorulur) kapsamındadır; bu planda dokunulmaz.
