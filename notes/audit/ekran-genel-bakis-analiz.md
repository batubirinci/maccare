# Ekran Analizi: Genel Bakış (`view-genel-bakis`)

Tarih: 2026-10-14
Denetçi: Bağımsız ön yüz denetim ajanı (yalnızca okuma; bu rapor dışında dosyaya dokunulmadı)
Kapsam: `ui/index.html` (satır 309–591 bölme + global modal/toast), `ui/app.js` (tamamı), kontrat doğrulaması `src/tauri_commands/{quick,prefs}.rs`, `src/main.rs` (komut kayıtları), gereksinimler `notes/session-logs/2026-10-14-fe-yonlendirmeleri.md`.

Doğrulanan ön kabuller: `node --check ui/app.js` sözdizimi GEÇERLİ; tüm ilgili DOM id'leri `index.html` içinde tekil (çift ID yok); `ui/` dizini git'te izlenmiyor (tauri göçü çalışma kopyası, tek sürüm mevcut).

---

## 1. Tıklanabilir Öğe Envanteri

Bu ekranda JS ile satır/öğe üretilmiyor (bölmede hiç `innerHTML` yazımı yok; `selectAllBtn` yalnızca `checked` set eder). Dolayısıyla event delegation konusu bu bölme için söz konusu değil — tüm öğeler statik HTML'de. Dinamik içerik üretimi olmayan tek " dinamik " davranış, modal/toast'ların runtime'da sınıf değiştirmesi/dökülmesidir.

| # | Öğe | id | Statik handler (app.js) | Dinamik? | Beklenen yanıt | Durum |
|---|-----|----|--------------------------|----------|----------------|-------|
| 1 | Hızlı Taramayı Başlat (hero CTA) | `quickScanBtn` | VAR — `initOverviewControls`, satır 421–462 | Hayır | `start_quick_scan` IPC → `targetCache` satırı, `kpi1_val`, `robotQuote` güncellenir + başarı toast; IPC-null'da hata toast + shake | ÇALIŞIYOR (Tauri'de canlı; web önizlemede hata toast ile yanıt verir) — ama bkz. P1-3/P2-5 |
| 2 | Derin Analiz (Deep Scan) (hero CTA) | `deepScanBtn` | **YOK** — repoda tek referans `index.html:343` | Hayır | Hiçbir şey | **ÖLÜ — P0** (web önizlemede değil, Tauri penceresinde de ölü) |
| 3 | Tümünü Seç (liste başı) | `selectAllBtn` | VAR — satır 464–473 | Hayır | Bölmedeki 3 checkbox'ı toplu aç/kapa + etiket değişimi | ÇALIŞIYOR ama işlevsel sonuç YOK (temizlik seçimi yok sayılıyor — P0-2); başlangıç etiketi tutarsız (P2-4) |
| 4 | "Sistem & Uygulama Önbelleği" satırı | label `targetCache` (checkbox **id'siz**, `data-*` yok) | Native label↔checkbox toggle dışında YOK (`change` dinlenmiyor) | Hayır | Checkbox işaretlenir/kalkar | Görsel only; `quickScanBtn` satırı toplam tarama boyutuyla günceller (P1-3) |
| 5 | "Tarayıcı Geçmişi & Çerezler" satırı | label `targetBrowser` (checkbox **id'siz**) | YOK | Hayır | Checkbox toggle | Görsel only; hiçbir IPC akışına bağlı değil (P1-2), veri kalıcı mock (P2-1) |
| 6 | "İndirilen Eski Dosyalar" satırı | label `targetDownloads` (checkbox **id'siz**) | YOK | Hayır | Checkbox toggle | Görsel only; backend'de karşılığı yok (P1-2), veri kalıcı mock (P2-1) |
| 7 | Hemen Boşalt (alt tepsi) | `cleanBtn` | VAR — satır 475–511 | Hayır | Önce onay modalı (`showConfirmModal`), onayda `perform_quick_clean` | **Modal kod düzeyinde AÇILIYOR** (kanıt aşağıda); ancak kategoriler SABİT (P0-2) ve taramasız tıklamada yanıltıcı hata (P1-4) |
| 8 | Chevron ikonları (3 satırda) | yok | YOK | Hayır | Detay görünümü ima eder | Dekoratif; affordance yanlışı (P2-6) |
| 9 | Onay modalı: Vazgeç / Onayla ve Çöpe Taşı | `modalCancelBtn` / `modalConfirmBtn` (global) | VAR — `initConfirmModal`, satır 224–254 (DOMContentLoaded'te bağlanır; ESC + backdrop kapatma dahil) | Kısmen (içeriği her açılışta doldurulur) | Promise resolve(true/false) | ÇALIŞIYOR |
| 10 | Bilgi/gösterge öğeleri: `robotQuote`, `kpi1/2/3_val`, `ramMeter`, `cpuMeter`, `ssdMeter`, rozetler | id'li ama tıklanamaz | — (meter'lar `initLiveSystemMetrics` ile 2,5 sn'de bir güncellenir, satır 364–415) | Hayır | Görüntü | kpi1/kpi2 + meter ana değerleri Tauri'de canlı; kpi3 ve tüm rozetler statik mock (P2-1) |

Özet sayım: bölmede **10 tıklanabilir öğe** (7'si bölme içi + 3 chevron), global akışta **2 modal butonu**. id'siz tıklanabilirler: **3 checkbox** (id yalnızca sarmalayan `<label>`de) ve **3 chevron**.

### DOM / IPC alan doğrulaması (adım 3)

Handler'ların dokunduğu tüm id'ler `index.html`'de mevcut ve tekil: `targetCache`, `kpi1_val`, `kpi2_val`, `robotQuote`, `ramMeter`, `cpuMeter`, `ssdMeter`, `confirmModal*`, `toastRoot`. IPC dönüş alanları backend ile birebir uyumlu (serde `rename_all = "camelCase"`):

- `start_quick_scan` → `QuickScanResultDto { totalItems, totalBytes, categories[] }` (`quick.rs:48`) — FE okuması doğru.
- `perform_quick_clean(categories)` → `CleanReportDto { movedCount, freedBytes, ... }` (`quick.rs:57`) — FE okuması doğru.
- `get_statistics` → `StatsDto { cleanedGigabytes, taskCount, history }` (`quick.rs:76`) — doğru.
- `get_system_metrics` → `SystemMetricsDto { cpuPercent, ramUsedGb, ramTotalGb, diskUsedGb, diskTotalGb }` (`quick.rs:30`) — doğru.
- Kullanılan 5 komutun tamamı `main.rs` `generate_handler` listesinde kayıtlı.

Sonuç: isim/alan düzeyinde sözleşme sağlam; bulguların tamamı **bağ mantığı** hatalarıdır.

---

## 2. Özel Odak: Kullanıcı Bildiriminin Kesinleştirilmesi

**"deepScanBtn web önizlemede hiç yanıt vermiyor" → DOĞRU ve daha kötü.**
`deepScanBtn` için app.js'te hiç `addEventListener`/`onclick` yok (tüm repo taraması: tek eşleşme `ui/index.html:343` buton tanımı). Backend'de de "deep scan" komutu mevcut değil (`main.rs` kayıt listesinde yok). Buton web önizlemede değil, **Tauri penceresinde de** ölüdür; hover stili vardır, tıklama hiçbir şey yapmaz.

**"cleanBtn web önizlemede hiç yanıt vermiyor" → KOD DÜZEYİNDE YANLIŞ: modal AÇILIYOR.**
Kanıt zinciri: `DOMContentLoaded` → `initOverviewControls()` (app.js:309, 420) → `cleanBtn.addEventListener('click', ...)` (475–477) → handler'ın **ilk işlemi** `await showConfirmModal({...})` (478–483) → `showConfirmModal` `#confirmModal` üzerinde `classList.remove('hidden')` + `add('flex')` yapar (215–216); `#confirmModal` ve alt id'leri `index.html:1526–1554`'te mevcut ve tekildir. Yani app.js yüklendiği sürece cleanBtn tıklaması her ortamda (web önizleme dahil) onay modalını açar. Onaylanırsa web önizlemede `invokeTauri` null döner → kırmızı kenarlı hata toast'u "Bağlantı yok: bu eylem uygulama penceresinde çalışır" + buton shake. Bildirimdeki "hiç yanıt yok" algısı için olası açıklamalar: (a) ölü `deepScanBtn` ile karıştırma, (b) onay sonrası gerçek eylem gerçekleşmediği için "yanıt yok" sayma, (c) önizleme kabuğunun app.js'i hiç çalıştırmaması — bu senaryoda quickScanBtn de çalışmazdı. Ayrıca bkz. P1-4: Tauri penceresinde tarama yapılmadan cleanBtn'e basıldığında backend `Err("Önce tarama yapılmalıdır")` döner ve FE bunu aynı "Bağlantı yok" mesajına ezer — gerçek anlamda yanıtsız kalan yol budur.

**"Kategori checkbox'ları temizlik kategorilerine yansıyor mu?" → HAYIR.**
`cleanBtn` handler'ı `perform_quick_clean` çağrısında kategorileri **sabit** gönderir: `categories: ['Caches', 'Logs', 'Development']` (app.js:491–493). `targetCache`/`targetBrowser`/`targetDownloads` checkbox'larının durumu hiçbir noktada okunmaz. Üçünün de işareti kaldırılsa bile aynı üç kategori temizlenir. Ek çift yönlü eşlemsizlik: ekranda **olmayan** "Logs" ve "Development" temizlenir; ekranda **gösterilen** "Tarayıcı" ve "İndirilenler" satırlarına karşılık gelen hiçbir şey temizlenmez (backend `perform_quick_clean` yalnızca `caches|logs|development|browsercookies|browserhistory` kabul eder — `'Browser'` dizesi filtrede `None`'a düşer, `Downloads` kategorisi hiç yoktur; `quick.rs:204–214`).

---

## 3. Hata Listesi

### P0

1. **`deepScanBtn` tamamen ölü buton.** Fix: butona bir handler bağla (mevcut `start_quick_scan`'i kapsamı genişletilmiş bir derin tarama komutuna yönlendir) ya da backend komutu hazır olana kadar `disabled` + "Yakında" açıklamasıyla göster.
2. **`cleanBtn` kullanıcı seçimini yok sayıyor: kategoriler sabit `['Caches','Logs','Development']`.** Fix: tıklamada üç satır checkbox'ından seçim seti okunup `categories` parametresine dinamik geçirilsin; hiçbiri seçili değilse "en az bir kategori" uyarısı verilsin (Hızlı Temizlik ekranındaki `qcCleanBtn` deseni zaten mevcut, app.js:644–653).

### P1

3. **Satır ↔ kategori eşlemsizliği (çift yönlü).** Ekranda olmayan Logs/Development temizleniyor; ekrandaki Tarayıcı/İndirmeler satırları hiçbir IPC'ye bağlanmıyor. Fix: satırları gerçek kategorilere yeniden adlandır/eşle (Önbellek/Günlük/Geliştirme) veya Tarayıcı satırını `scan_browser`/`clean_browser` akışına, İndirmeler satırını klasör tarama akışına yönlendir.
4. **Hata yolu karışması: backend `Err` ile web-önizleme-null aynı mesaja düşüyor.** `invokeTauri` her hatayı yakalayıp `null` döndürüyor (app.js:48–51); taramasız `perform_quick_clean` ("Önce tarama yapılmalıdır", `quick.rs:199`) dahi kullanıcıya "Bağlantı yok: bu eylem uygulama penceresinde çalışır" olarak görünür. Fix: `invokeTauri` hata durumunda ayırt edici bir nesne döndürsün ve arayüz backend'in Türkçe hata mesajını göstersin.
5. **`quickScanBtn` yalnız ilk satırı güncelliyor üstelik toplamı o satıra yazıyor.** Tarama sonucu `totalBytes` (Logs+Development dahil TOPLAM) "Sistem & Uygulama Önbelleği" satırına yazılıyor (app.js:437–443); `targetBrowser` ve `targetDownloads` satırları hiç güncellenmeyip kalıcı mock ("2.1 GB / 890 Öğe", "14.3 GB / 28 Öğe") gösteriyor. Fix: `scanResult.categories` dizisinden satır bazlı güncelleme yap; bağlanmayacak satırların mock değerlerini "—" ile değiştir.
6. **Taramasız temizlik denemesi sessiz/yanıltıcı.** Kullanıcı açılışta doğrudan "Hemen Boşalt"a basarsa backend Err verir ve FE bunu P1-4'teki yanıltıcı toast'a ezer; `quickScanBtn` sonuçları da `LAST_SCAN` durumuna bağlıdır. Fix: cleanBtn handler'ı tarama yapılmamışsa önce taramayı öneren açık bir mesaj göstersin (veya otomatik tarama+onay zinciri kurulsun — AGENTS.md gereği tarama yine kullanıcı isteğiyle başlamalı).

### P2

7. **KPI3 ve tüm rozetler statik mock.** `kpi3_val` (98/100), "Bu Ay +6.2 GB", "%99.4 Başarı", "Kayıp Alan Oranı %3.2 Azaldı", "Aktif Rutin Haftalık Otomatik", "Risk Derecesi Çok Düşük" hiçbir veriye bağlı değil. Fix: gerçek istatistik/tarayıcı koruma verisine bağla ya da görünüm "örnek veri" olarak etiketle.
8. **"Temizlenebilir toplam hacim: 24.8 GB" statik.** Tarama sonrası güncellenmiyor. Fix: `quickScanBtn` sonunda `totalBytes` ile güncelle.
9. **`quickScanBtn` KAZANILAN alanı tarama boyutuyla eziyor.** `kpi1_val` ("Kazanılan Alan") tarama sonucuyla yazılıyor (app.js:445–449); kazanılabilecek ≠ kazanılmış. Fix: kpi1 yalnızca temizlik sonrası `initStatistics` ile güncellensin.
10. **`selectAllBtn` başlangıç etiketi tutarsız.** HTML etiketi "Tümünü Seç" iken üç checkbox da işaretli; ilk tıklamada hepsi KALKAR. Fix: başlangıç etiketini "Tümünü Kaldır" yap veya durumu checkbox'ların anlık hâlinden türet.
11. **Chevron ikonları boş affordance.** Satırlardaki `chevron_right` detay görünümü ima ediyor; tıklama yalnızca checkbox toggle. Fix: ikonları kaldır veya satır detay paneli ekle.
12. **SSD çok segmentli bar bozuluyor + meter alt kırılımları ölü.** Canlı güncelleme yalnız ilk segmenti (`.bg-primary-container`) yeniden boyutlandırıyor (app.js:403–404); diğer iki segment sabit kalıyor, toplam oran "X% Dolu" etiketiyle çelişiyor; RAM/SSD alt etiketleri ("Uygulama: 4.1 GB…", "8 Çekirdek Aktif…") hiç güncellenmiyor. Fix: segmentleri oranla hesapla veya tek segmentli bara geç; alt etiketleri gizle/gerçek değerlere bağla.
13. **Modalda odak tuzağı yok.** ESC ve backdrop kapatma var ama Tab ile arka plana gezilebilir. Fix: basit focus-trap ekle.
14. **(Minör) `get_statistics` açılışta iki kez çağrılıyor** (`initStatistics` + `initStatisticsView→fetchStatisticsDetailed`). Fix: başlangıç çekimini tekilleştir.

---

## 4. Genel Hüküm

Genel Bakış ekranı görsel olarak tamamlanmış görünse de etkileşim omurgası yarım: 7 bölme-içi tıklanabilir öğeden biri tamamen ölü (`deepScanBtn`), temizlik akışı kullanıcı seçimini hiç okumuyor ve ekrandaki satırlarla backend kategorileri iki yönlü örtüşmüyor. Buna karşılık altyapı sağlam: tüm komutlar kayıtlı, DTO alan adları (camelCase) FE ile birebir uyumlu, DOM id'lerinin tamamı mevcut ve tekil, `quickScanBtn`/KPI1-2/canlı meter'lar Tauri penceresinde gerçek veriyle çalışıyor, onay modalı + toast + IPC-null'da sahte başarı göstermeme disiplini (GÜNCELLEME 3 gereksinimi) büyük ölçüde uygulanmış. Kullanıcının bildirdiği iki semptomdan ilki (deepScanBtn) tam olarak doğrulandı; ikincisi (cleanBtn) kod düzeyinde doğrulanmadı — modal açılıyor, asıl sorun onay sonrası sabit kategori gönderimi, taramasız çağrıda yanıltıcı "Bağlantı yok" mesajı ve web önizlemede IPC'nin doğası gereği eylem yapmamasıdır. Önerilen sıra: önce iki P0 (ölü buton kararı + seçime saygılı temizlik), sonra P1-4 (hata ayrımı) ve P1-3/P1-5 (satır bazlı gerçek veri), en son P2 kozmetik/mock temizliği.
