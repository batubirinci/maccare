# Düğme Geri Bildirim Envanteri

**Tarih:** 2026-10-17 (Faz 3 ve düzeltmeleri F3b) · **Kaynak:** `ui/app.js` ve `ui/diskmap.js` içindeki tüm `addEventListener('click', …)` işleyicileri (68 yer) ve bağlandıkları düğmeler.
**Sözlük:** *Süre* — **anlık** (arayüz durumu), **kısa** (< 1 sn IPC / Finder), **uzun** (tarama, taşıma). *Geri bildirim* — **var** (mevcut), **gerekmez** (gerekçeyle).
**Kural:** Sıfır Toast — geri bildirim tetikleyicinin yanında (düğme durumu + satır içi bant). Taşıma/silme düğmeleri her zaman ayrı onaydan sonra çalışır.

## Taşıma ve kaldırma eylemleri (uzun, onaylı)

Hepsi: onay penceresi → `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` (Faz 2) → IPC → `showResultMotion(btn, ok, message, { metrics })` → `buttonResult` (Faz 3: "N öğe · X ✓", 2,4 sn sonra özgün içerik) ya da hata durumunda sarsıntı + uyarı bandı. Tıklanan düğme ya da satır yeniden çizilir/kaybolursa sonuç (sayaç + bant) kalıcı bir komşu düğmede gösterilir: son sütun hangi düğmede olduğunu söyler.

| Düğme | Ekran | Süre | Geri bildirim | Sonuç (sayaç + bant) |
|---|---|---|---|---|
| `cleanBtn` | Genel Bakış | uzun | var | `cleanBtn`; hiç satır kalmadıysa `quickScanBtn` |
| `qcCleanBtn` | Hızlı Temizlik | uzun | var | `qcCleanBtn`; hiç kart kalmadıysa `qcScanBtn` |
| `browserCleanBtn` | Tarayıcı Temizliği | uzun | var | `browserCleanBtn` |
| `dupCleanBtn` | Çift Dosyalar | uzun | var | `dupScanBtn` (ekran boş duruma döner) |
| `photosCleanBtn` | Fotoğraflar | uzun | var | `photosScanBtn` (ekran boş duruma döner) |
| `.app-uninstall-btn` | Uygulamalar | uzun | var (kalıntı penceresi + "Kaldırılıyor…" + "Taşındı ✓" ve satır uçuşu) | `appsRescanBtn` (satır kaybolur) |
| `dmTrashBtn` | Disk Haritası | uzun | var (Faz 2 + 3; ≥ 100 öğede ek uyarı) | `dmTrashBtn` |

## Tarama başlatma (uzun) ve yeniden tarama (anlık)

| Düğme | Süre | Geri bildirim | Gerekçe |
|---|---|---|---|
| `quickScanBtn`, `deepScanBtn`, `qcScanBtn`, `browserScanBtn`, `dupScanBtn`, `photosScanBtn`, `appsScanBtn`, `startupScanBtn`, `dmScanBtn` | uzun | var | `runScanFlow`: ilerleme paneli (geçen süre; Hızlı Temizlik, Genel Bakış, Çift Dosyalar, Fotoğraflar ve Uygulamalar'da arka ucun gerçek öğe sayacı ve İptal, Disk Haritası'nda kendi sayaçları), hata bandı, iptalde bilgi bandı; tarama yalnız bu düğmelerle başlar |
| `dmCancelBtn` | anlık | var | ilerleme paneli kapanır; iptal metni satır içi bantta |
| `overviewRescanBtn`, `qcRescanBtn`, `browserRescanBtn`, `dupRescanBtn`, `photosRescanBtn`, `appsRescanBtn`, `startupRescanBtn`, `dmRescanBtn` | anlık | gerekmez | ekran anında boşta durumuna döner; durum değişimi geri bildirimdir |

## Klasör seçme, Finder ve sistem ayarları (kısa)

| Düğme | Süre | Geri bildirim | Gerekçe |
|---|---|---|---|
| `dupSelectFolderBtn`, `photosSelectFolderBtn`, `dmSelectFolderBtn` | kısa | var | seçilen yol çipe/etikete yazılır; "Klasör seçilmedi" satır içi bant |
| Klasör çipleri (`[data-folder]`, Çift Dosyalar / Fotoğraflar / Disk Haritası) | anlık | var | `applyOperationMotion('select_folder')` çip yaylanması + "SEÇİLDİ" pulu |
| `dmRevealBtn`, satırlardaki "Finder'da göster", Çift Dosyalar "Finder'da göster" | kısa | var | `applyOperationMotion('open_in_finder')` |
| `trashOpenBtn` | kısa | var | "Açılıyor…" (`setButtonBusy`) + `open_in_finder` halkası (`animate-finder-launch`) + `buttonResult` (F3b) |
| `trashMeasureBtn` | kısa | var | "Ölçülüyor…" (`setButtonBusy`) + `buttonResult` + sonuç bandı (F3b) |
| `fdaOpenSettingsBtn`, `startupOpenLoginItemsBtn` | kısa | gerekmez | Sistem Ayarları açılır (uygulama odağı değişir); bant/pano kapanması yeterli |

## Yenile ve kaydet (kısa)

| Düğme | Süre | Geri bildirim | Gerekçe |
|---|---|---|---|
| `sysMonitorRefreshBtn` | kısa | var | "Güncelleniyor…" (`setButtonBusy`) + `refresh_gauge` + `buttonResult` (F3b) |
| `statsResetBtn` | kısa | var | onay penceresi ("geri alınamaz") → "Siliniyor…" (`setButtonBusy`) → `buttonResult` ("İstatistik kayıtları silindi."); bozuk defteri de onarır, hata `showInvokeError` bandında |
| `statsRefreshBtn` | kısa | var | düğmenin kendisi `animate-spin` (önceden vardı) + `refresh_gauge`; sonuç `buttonResult` ("Tamamlandı ✓") ve bant |
| `settingsSaveBtn` | kısa | var | "Kaydediliyor…" (`setButtonBusy`) + `buttonResult` + bant (F3b) |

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
| Işık kutusu (`photoLightboxClose`, arka plan), kalıntı penceresi (`appLeftoverConfirm`, `appLeftoverCancel`, arka plan), onay penceresi (`modalConfirmBtn`, `modalCancelBtn`, arka plan), satır içi uyarı kapatma | pencere/bant kapanması geri bildirimdir |
| Disk Haritası: kırıntı yolu, sekmeler, karo ve satır dokunuşu, "Tümünü seç", "Seçimi temizle" | seçim/gezinme durumu karo, satır ve özet çubuğunda anında görünür |

## Sonuç

Uzun işlemlerin tamamında (7 taşıma/kaldırma, 9 tarama) geri bildirim vardır. Kısa eylemler de aynı durum makinesindedir: elle yazılmış döndürücü/etiket değişimi kalmadı (F3b: `trashOpenBtn`, `trashMeasureBtn`, `sysMonitorRefreshBtn`, `settingsSaveBtn` artık `setButtonBusy` + `buttonResult` kullanır; sonuç gösterilirken yeniden basılınca iki ayrı yedek birbirinin geçici içeriğini yakalayıp etiketi kalıcı bozuyordu).
