# MacCare Tauri Ön Yüz — Handler Haritası (Agent 2)

Tarih: 2026-10-14
Kapsam: `ui/app.js` (328 satır, salt okunur) + `ui/index.html` (1278 satır, salt okunur).
Amaç: Event listener / invokeTauri envanteri, handler'sız (ölü) interaktif öğelerin tespiti, polling ve yan etki riskleri.

---

## Tablo 1: Event Listener Bağlantıları (app.js)

| id / Selektör | Olay | Handler fonksiyonu | Davranış özeti | invokeTauri | Sınıf |
|---|---|---|---|---|---|
| `.nav-item` (10 adet, `data-view` attribute'lü `<a>`) | click | isimsiz arrow (satır 93) → `switchView(viewId)` (satır 58) | `preventDefault` sonrası aktif nav sınıflarını değiştirir, `#view-*` panolarında `hidden`/`flex` toggler, `window.location.hash` günceller. IPC yok, saf istemci yönlendirme. | Yok | GERÇEK (istemci-tarafı yönlendirme) |
| `window` | DOMContentLoaded | isimsiz arrow (satır 101) | Hash'ten (veya varsayılan `genel-bakis`) ilk görünümü açar; ardından `initOverviewControls()`, `initModuleMockHandlers()`, `initLiveSystemMetrics()`, `initStatistics()` başlatır. | Dolaylı (4 init fonksiyonu) | GERÇEK (bootstrap) |
| `window` | hashchange | isimsiz arrow (satır 111) | Hash değişince `switchView(hash)` çağırır; görünüm değişir, IPC yok. | Yok | GERÇEK (istemci-tarafı) |
| `#quickScanBtn` (HTML satır 290) | click | isimsiz async (satır 191) | Butonu "Taranıyor..." spinner'ına çevirir; `start_quick_scan` IPC'sini bekler. Sonuç gelirse `#targetCache` boyut/öğe sayısı, `#kpi1_val` (GB) ve `#robotQuote` metnini günceller, 2400 ms sonra butonu eski haline döndürür. IPC `null` dönerse 1000 ms sahte "Sistem İncelendi!" animasyonu + 2000 ms geri dönüş (hiçbir DOM verisi güncellenmez). | `start_quick_scan` | GERÇEK IPC + MOCK fallback (Tauri dışında sahte animasyon) |
| `#selectAllBtn` (HTML satır 374) | click | isimsiz (satır 243) | `#view-genel-bakis` içindeki tüm checkbox'ları tek tuşla seçer/kaldırır (`allChecked` closure flag'i ile toggle); buton metni "Tümünü Seç"/"Tümünü Kaldır" arasında geçer. IPC yok. | Yok | GERÇEK (istemci-tarafı) |
| `#cleanBtn` (HTML satır 449) | click | isimsiz async (satır 255) | "Boşaltılıyor..." spinner + `bg-secondary-fixed` sınıfı; sabit `categories: ['Caches','Logs','Development']` ile `perform_quick_clean` çağırır. Rapor gelirse butona "Temizlendi (X) ✓", `#robotQuote`'a miktar yazar ve `initStatistics()` ile KPI'ları tazeler; 2200 ms sonra buton eski haline döner. `null` dönerse sahte "Temizlendi ✓" gösterir (gerçek temizlik olmaz). | `perform_quick_clean` | GERÇEK IPC + RİSKLİ MOCK fallback (sahte başarı) |
| `#qcScanBtn` (HTML satır 563) | click | isimsiz arrow (satır 289) | Butonu 1500 ms boyunca "Analiz Ediliyor..." spinner'ına çevirip geri döndürür. Hiçbir IPC çağrısı ve DOM veri güncellemesi yok; `#qcCurrentPath`/ilerleme çubuğu statik kalır. | Yok | MOCK (yalnızca sahte animasyon) |
| `#browserScanBtn` (HTML satır 669) | click | isimsiz arrow (satır 301) | Butonu 1500 ms boyunca "Taranıyor..." spinner'ına çevirip geri döndürür. Tarayıcı kartlarındaki (Safari/Chrome/Firefox) MB/adet değerleri statik kalır, IPC yok. | Yok | MOCK (yalnızca sahte animasyon) |
| `#sysMonitorRefreshBtn` (HTML satır 1039) | click | isimsiz arrow (satır 313) | Butona 800 ms `animate-spin` ekleyip kaldırır. Sistem İzleme kartları (CPU/RAM/SSD/Termal) hiç güncellenmez; IPC yok. (Genel Bakış'taki metricler zaten ayrı 2.5 sn polling ile güncelleniyor.) | Yok | MOCK (yalnızca sahte animasyon) |

Not: app.js'te `onclick` / inline attribute bağlantısı yok; tüm bağlantılar `addEventListener` ile. `window.MacCare` (satır 323-326) global API olarak `switchView` ve `invokeTauri`'yi dışarıya/testlere açar.

---

## Tablo 2: invokeTauri Çağrı Envanteri

Yardımcı tanım: satır 33-45. Önce Tauri v2 (`window.__TAURI__.core.invoke`), yoksa v1 (`window.__TAURI__.invoke`) denenir; hata olursa `console.warn` + `null` döner. Tarayıcıda (Tauri dışı) her zaman `null` döner.

| # | Satır | Komut | Argümanlar | Çağıran | Dönüşte güncellenen DOM | `null` dönüşte (Tauri dışı) davranış |
|---|---|---|---|---|---|---|
| 1 | 122 | `get_statistics` | — | `initStatistics()` (DOMContentLoaded'de ve cleanBtn başarısından sonra) | `#kpi1_val` (`cleaned_gigabytes` → GB), `#kpi2_val` (`task_count` → Görev). `#kpi3_val` asla güncellenmez. | Sessizce atlanır; KPI'lar HTML'deki sabit değerlerde (24.8 GB / 142 Görev) kalır. |
| 2 | 140 | `get_system_metrics` | — | `updateMeters()` (`initLiveSystemMetrics` içinde; açılışta 1 kez + `setInterval` 2500 ms) | `#ramMeter` (değer metni + `.bg-secondary-fixed-dim` bar genişliği), `#cpuMeter` (metin + `.bg-tertiary-fixed` bar), `#ssdMeter` (metin + `.bg-primary-container` bar + alt bilgi satırı). Yalnızca Genel Bakış view'ı; Sistem İzleme kartları hariç. | Sessizce atlanır; göstergeler statik HTML değerlerinde (6.4/16 GB, %14, %42) kalır. |
| 3 | 197 | `start_quick_scan` | — | `#quickScanBtn` click handler | `#targetCache` (`.text-primary.font-bold` boyut + `.uppercase` öğe sayısı), `#kpi1_val`, `#robotQuote`; buton "Tarama Hazır!" durumu. Yalnızca 1. satır (`targetCache`) güncellenir; `#targetBrowser` ve `#targetDownloads` satırları statik kalır. | 1000 ms sonra sahte "Sistem İncelendi!" + 2000 ms'de geri dönüş; hiçbir veri güncellenmez (sahte tarama animasyonu). |
| 4 | 260 | `perform_quick_clean` | `{ categories: ['Caches', 'Logs', 'Development'] }` (her zaman sabit) | `#cleanBtn` click handler | Butona `freed_bytes` ile "Temizlendi (X) ✓"; `#robotQuote` güncellenir; `initStatistics()` yeniden çağrılır (KPI tazeleme). | Buton "Temizlendi ✓" gösterir — hiçbir temizlik yapılmadığı halde sahte başarı mesajı (risk, bkz. Notlar). |

Toplam 4 benzersiz IPC komutu; hepsi yalnızca Genel Bakış akışına bağlı. Diğer 9 görünüm hiç IPC kullanmıyor.

---

## HANDLER YOK (ÖLÜ aday) — index.html'de `<button id=...>` var, app.js'te hiç geçmiyor

| id | HTML satırı | Görünüm | Etiket | Not |
|---|---|---|---|---|
| `deepScanBtn` | 294 | Genel Bakış | "Derin Analiz (Deep Scan)" | Tamamen ölü; hiçbir davranış bağlı değil. |
| `qcCleanBtn` | 567 | Hızlı Temizlik | "Temizle" | Ölü; `quickScanBtn`/`cleanBtn` akışlarıyla ilgisi yok. |
| `browserCleanBtn` | 673 | Tarayıcı Temizliği | "Seçilenleri Temizle" | Ölü; çerez temizliği hiç tetiklenmiyor. |
| `dupSelectFolderBtn` | 786 | Çift Dosyalar | "Klasör Seç & Tara" | Ölü; klasör seçme/tarama yok. |
| `dupCleanBtn` | 846 | Çift Dosyalar | "Kopyayı Güvenle Çöp Sepeti'ne Taşı" | Ölü; kritik çöp taşıma aksiyonu bağlanmamış. |
| `photosScanBtn` | 871 | Fotoğraflar | "Kütüphaneyi Tara" | Ölü. |
| `appsScanBtn` | 921 | Uygulamalar | "Uygulamaları Tara" | Ölü. |
| `settingsSaveBtn` | 1193 | Ayarlar | "Ayarları Kaydet" | Ölü; tercih kaydı yok (radio/checkbox'lar hiç okunmuyor). |

İd'siz ama interaktif görünümlü ölü öğeler (uyarı amaçlı):

- HTML satır 795-797: Çift Dosyalar "Hızlı Konumlar" çipleri (`~/Downloads`, `~/Documents`, `~/Desktop`) — id'leri yok, handler yok.
- HTML satır 930-932: Uygulamalar filtre çipleri ("Tümü (34)", "Kullanıcı (22)", "Sistem (12)") — id'siz, handler yok.
- HTML satır 947 ve 957: Uygulamalar listesindeki iki "Kaldır" butonu — id'siz, handler yok. Tehlikeli görünümlü ama işlevsiz.
- `#appSearchInput` (satır 934): metin girişi, `input`/`change` listener yok — ölü arama kutusu.

### Kontrol noktası — bilinen id'lerin durumu

| id | Durum | Açıklama |
|---|---|---|
| `quickScanBtn` | GERÇEK IPC (+mock fallback) | `start_quick_scan` çağrılır; null'da sahte "Sistem İncelendi!" animasyonu. |
| `selectAllBtn` | GERÇEK (istemci) | Checkbox toplu seçme/kaldırma; IPC yok. |
| `cleanBtn` | GERÇEK IPC (+riskli fallback) | `perform_quick_clean` sabit kategorilerle; null'da sahte "Temizlendi ✓". |
| `qcScanBtn` | MOCK | Sadece 1500 ms spinner animasyonu. |
| `browserScanBtn` | MOCK | Sadece 1500 ms spinner animasyonu. |
| `browserCleanBtn` | HANDLER YOK (ÖLÜ) | app.js'te hiç geçmiyor. |
| `dupSelectFolderBtn` | HANDLER YOK (ÖLÜ) | app.js'te hiç geçmiyor. |
| `dupCleanBtn` | HANDLER YOK (ÖLÜ) | app.js'te hiç geçmiyor. |
| `photosScanBtn` | HANDLER YOK (ÖLÜ) | app.js'te hiç geçmiyor. |
| `appsScanBtn` | HANDLER YOK (ÖLÜ) | app.js'te hiç geçmiyor. |
| `sysMonitorRefreshBtn` | MOCK | Sadece 800 ms dönme animasyonu; veri tazeleme yok. |

Özet: 14 id'li butondan 6'sında handler var (3 gerçek IPC/istemci, 3 mock), 8'i tamamen ölü.

---

## Not: setInterval'ler ve Yan Etki Riskleri

### setInterval / polling

- **Satır 182:** `setInterval(updateMeters, 2500)` — her 2.5 saniyede bir `get_system_metrics` IPC çağrısı. Hiçbir koşulda `clearInterval` edilmez; görünüm Genel Bakış dışında olsa bile (ör. Ayarlar'da dolaşırken) arka planda sonsuz polling devam eder. Tauri dışında `invokeTauri` null döndüğünden işlem sessizce atlanır ama zamanlayıcı yine çalışır.
- `updateMeters()` ayrıca açılışta bir kez daha çağrılır (satır 181).
- Başka `setInterval`/`requestAnimationFrame` yok.

### setTimeout'lar (tek seferlik animasyonlar)

- Satır 222: 2400 ms — quickScanBtn geri dönüşü.
- Satır 228 + içte 231: 1000 ms / 2000 ms — quickScanBtn sahte fallback animasyonu.
- Satır 275: 2200 ms — cleanBtn geri dönüşü.
- Satır 293: 1500 ms — qcScanBtn geri dönüşü.
- Satır 305: 1500 ms — browserScanBtn geri dönüşü.
- Satır 315: 800 ms — sysMonitorRefreshBtn spin bitişi.

### Yan etki / risk listesi

1. **Sahte başarı mesajları (en yüksek risk):** Tauri dışı/IPC hatası durumunda `cleanBtn` "Temizlendi ✓", `quickScanBtn` "Sistem İncelendi!" gösterir — kullanıcı işlem gerçekleşmiş sanır. `get_statistics`/`get_system_metrics` null'da sessiz kalıp statik mock verileri bırakır; bu durumda ekrandaki 24.8 GB / 142 Görev / 6.4 GB değerleri gerçek değil Stitch mock'larıdır ve kullanıcı bunları gerçek sanabilir.
2. **Checkbox seçimleri ignore ediliyor:** `perform_quick_clean` çağrısında kategoriler hardcoded (`['Caches','Logs','Development']`); Genel Bakış'daki 3 hedef satırının (`targetCache`, `targetBrowser`, `targetDownloads`) checkbox durumu ve `selectAllBtn` toggle'ı temizlik kararına hiç yansımıyor. Ayrı bir onay diyaloğu da yok.
3. **Buton metni yarış durumu:** `originalText` closure'da yakalanıp setTimeout ile geri yazılıyor; zamanlayıcı bitmeden tekrar tıklanırsa spinner içeriği "orijinal" olarak kaydedilir ve buton metni kalıcı olarak bozulabilir. Aynı buton için üst üste binen zamanlayıcılar da temizlenmiyor.
4. **Sonsuz polling kaynak israfı:** 2.5 sn'lik `get_system_metrics` zamanlayıcısı görünüm görünürlüğüne/document görünürlüğüne bakmaz; uygulama açık kaldığı sürece arka planda IPC trafiği üretir.
5. **Kısmi DOM güncellemesi:** `start_quick_scan` sonucu yalnızca `#targetCache` satırına yazılır; `#targetBrowser` ve `#targetDownloads` satırları ile toplam hacim metni (24.8 GB) statik kalır — tutarsız görüntü. `#kpi3_val` hiçbir IPC tarafından güncellenmez.
6. **Global API açığı:** `window.MacCare.invokeTauri` dışarıya açıktır; konsoldan/ek enjeksiyonla `perform_quick_clean` dahil her komut çağrılabilir.
7. **Ölü ama tehlikeli görünümlü butonlar:** İki "Kaldır" butonu (satır 947, 957) ve `dupCleanBtn` gibi çöp/ silme iddialı butonların hiçbiri çalışmıyor; yanlışlıkla çalışır hale gelirse onaysız destructive aksiyon riski taşıdıklarından bağlanacakları zamanda onay akışı gerektirirler (AGENTS.md güvenlik kuralları gereği).
8. **`formatBytes` kenar durumu:** `bytes <= 0` korumalı; `null/undefined` güvenli, ancak negatif ya da NaN girişte `Math.log` nedeniyle bozulabilir — mevcut çağrılarda sorun görünmüyor.
