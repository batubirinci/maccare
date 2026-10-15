# Ekran Denetimi: Sistem İzleme (`view-sistem-izleme`)

- Tarih: 2026-10-14
- Denetçi: Bağımsız ön yüz denetim ajanı (salt-okunur inceleme)
- Kapsam: `ui/index.html` (satır 1165–1315), `ui/app.js` (satır 1275–1390 + ortak altyapı), `src/tauri_commands/{quick,system}.rs` kontratları, `src/main.rs` komut kayıtları, `notes/session-logs/2026-10-14-fe-yonlendirmeleri.md` gereksinimleri
- Yöntem: Ekran bölmesindeki tüm öğeler çıkarıldı; her öğenin handler'ı, hedeflediği DOM id'leri ve IPC alanları Rust DTO'larla tek tek karşılaştırıldı. Kod değiştirilmedi.

---

## 1. Tıklanabilir Öğe Envanteri

Bölmede toplam **2 buton** vardır (1 id'li, 1 id'siz); JS ile üretilen dinamik satır/şablon **yoktur** (bu ekranda event delegation gerektiren bir yapı bulunmuyor). Görüntü öğeleri (kart, çip, badge) tıklanabilir değildir.

| Öğe | id | Statik handler | Dinamik? | Beklenen yanıt | Durum |
|---|---|---|---|---|---|
| "Yenile" butonu (hero başlık) | `sysMonitorRefreshBtn` | Var — `initSystemMonitorControls()` (app.js:1384–1390), `DOMContentLoaded`'de bağlanır (app.js:319) | Hayır | Buton kilitlenir + spinner "Güncelleniyor..."; `Promise.all` ile `get_system_metrics` + `get_battery` + `get_system_info`; CPU/RAM/SSD değer ve barları, pil kartı, sistem bilgi kartı güncellenir; başarı toast'u "Donanım telemetrisi güncellendi." | ÇALIŞIYOR (P2 kozmetik kusurlar var, bkz. §4) |
| "RAM Purge (Root Gerekir)" butonu | **Yok (id'siz)** | Hayır — `disabled` + `cursor-not-allowed` (index.html:1309) | Hayır | Tıklanamaz; yanında "Desteklenmiyor" badge'i + `title` açıklaması | BİLİNÇLİ PASIF — backend kararıyla uyumlu (session-log: purge_ram RED; AGENTS.md ayrıcalıklı işlem yasak) |
| Yan menü linki "Sistem İzleme" (bölme dışı, giriş yolu) | yok (`data-view="sistem-izleme"`) | Var — `navItems.forEach` click bağlama (app.js:294–300) | Hayır | `switchView('sistem-izleme')` (app.js:260–291): pane görünür, hash güncellenir | ÇALIŞIYOR |
| CPU / RAM / SSD / Termal kartları, pil ve sistem bilgi kartları, çipler (`batteryStatusBadge`, "Donanım Telemetrisi", "Donanım", "Desteklenmiyor") | — | — (görüntü öğesi) | `batteryStatusBadge` içeriği JS ile değişir | Tıklanma beklenmez | UYGUN (Termal kartı istisnası için P1-3) |

## 2. Handler → DOM → IPC Doğrulaması

### 2.1 Handler'ın güncellediği id'ler (hepsi index.html'de mevcut — eksik yok)

| app.js referansı | HTML satırı | Var mı |
|---|---|---|
| `sysCpuVal` / `sysCpuBar` | 1195 / 1199 | ✓ |
| `sysRamVal` / `sysRamSub` / `sysRamBar` | 1210 / 1211 / 1214 | ✓ |
| `sysSsdVal` / `sysSsdSub` / `sysSsdBar` | 1225 / 1226 / 1229 | ✓ |
| `batteryLevel` / `batteryCycles` / `batteryHealth` / `batteryTemp` / `batteryStatusBadge` | 1263 / 1267 / 1271 / 1275 / 1258 | ✓ |
| `sysInfoModel` / `sysInfoCpu` / `sysInfoRam` | 1292 / 1296 / 1300 | ✓ |
| `sysCpuSub` ("Canlı Yük İzleniyor") | 1196 | HTML'de var, **app.js hiç yazmıyor** (P2-1) |

### 2.2 IPC alanları ↔ Rust DTO'ları (camelCase — hepsi eşleşiyor)

| Komut | DTO (kaynak) | FE'nin okuduğu alanlar | Sonuç |
|---|---|---|---|
| `get_system_metrics` | `SystemMetricsDto` (quick.rs:28–36; `serde(rename_all="camelCase")`) | `cpuPercent`, `ramUsedGb`, `ramTotalGb`, `diskUsedGb`, `diskTotalGb` (+ snake_case yedeği) | ✓ eşleşir; komut kayıtlı (main.rs:29) |
| `get_battery` | `BatteryDto` (system.rs:37–44) | `levelPercent`, `cycleCount`, `healthPercent`, `temperatureC` (+ yedekler) | ✓; kayıtlı (main.rs:45) |
| `get_system_info` | `SystemInfoDto` (system.rs:46–52) | `model`, `processor`, `memoryBytes` (+ yedek) | ✓; kayıtlı (main.rs:46) |

## 3. Görünür Yanıt Yolları

| Senaryo | Kullanıcının gördüğü |
|---|---|
| Uygulama penceresi, Yenile tıklaması, üç çağrı başarılı | Spinner → değerler/barlar/pil/sistem kartı dolar → yeşil kenarlı toast "Donanım telemetrisi güncellendi." + `check_circle` pop-in; `reduceMotion` kapalıysa animasyonsuz (app.js:86–146) |
| Web önizleme (`__TAURI__` yok) | Üç çağrı da `null` → erken dönüş (app.js:1292–1295) → mercan kenarlı hata toast'u "Bağlantı yok: bu eylem uygulama penceresinde çalışır" + shake. **Sahte başarı yok** — GÜNCELLEME 3 gereğine uygun |
| IPC çalışma zamanı hatası (Tauri var, komut hata verir) | `invokeTauri` hatayı yutar ve `null` döner (app.js:38–52) → üsttekiyle aynı yol; `Promise.all` asla reject olmaz, buton kilidi her durumda açılır (app.js:1287–1290) |
| Kısmi hata (ör. sadece pil `null`) | İlgili bölüm guard'lı: pil kartı "Desteklenmiyor" basar; diğer kartlar dolar; toast yine tam başarı söyler (P2-4) |
| İlk yükleme (`DOMContentLoaded`, butonsuz çağrı) | Uygulamada değerler dolu gelir; web önizlemede sessiz — yer tutucular (`%0 Yük`, `0.0 GB`, `--`) kalır (yanıtsız ama tıklama yolu değil, P0 değil) |

## 4. Hata Listesi

### P0 — Yok

Ekranın tek etkin butonunun handler'ı bağlı, hedeflediği tüm DOM id'leri mevcut, tüm tıklama yolları görünür yanıt üretiyor. Ölü/id'siz-etkin öğe yok.

### P1

1. **Bu ekranın meter'ları 2,5 sn polling ile güncellenmiyor.** `initLiveSystemMetrics` (app.js:364–415, `setInterval` 414. satır) yalnızca **Genel Bakış** meter'larını (`ramMeter`/`cpuMeter`/`ssdMeter`, index.html:520/543/566) hedefler; `sysCpu*`/`sysRam*`/`sysSsd*` bu döngünün dışındadır. Sistem İzleme değerleri yalnızca ilk yüklemede ve manuel Yenile'de dolar; ekran başlığı "Canlı Sistem İzleme ... gerçek zamanlı takip edin" iddiasında. Fix: `refreshSystemMonitorTelemetry`'i (yalnızca pane görünürken) 2,5–5 sn'lik bir `setInterval`'a bağla ya da mevcut polling fonksiyonuna `sys*` id'lerini de ekleyip tek kaynağa çevir.
2. **Görünüme girişte veri yenilenmiyor.** `switchView` yalnızca class toggle yapar (app.js:260–291); kullanıcı ekrana dakikalar sonra girdiğinde ilk yüklemeden kalma bayat değerleri görür. Fix: `switchView('sistem-izleme')` girişinde `refreshSystemMonitorTelemetry()` çağır (salt-okunur telemetri olduğundan AGENTS.md'in "navigasyonda tarama başlatma" kuralını ihlal etmez).
3. **"Termal & Güç" kartı tamamen statik sahte veri.** Hiçbir id'si, handler'ı, IPC bağlantısı yok; "Aktif İzleme", "Sistem sensörleri devrede" metni ve %100 dolu bar sabit (index.html:1234–1246). Backend kararında fan/GPU bilinçli olarak yok; kopya ise canlı görünümü taklit ediyor. Fix: kartı gerçek bir kaynağa bağla (ör. `get_battery().temperatureC`) ya da kopyayı "Yakında" olarak işaretle.

### P2

1. **`sysCpuSub` hiç güncellenmiyor** (index.html:1196 "Canlı Yük İzleniyor" sabit). Fix: metrics güncellemesinde alt metni de yaz veya kopyayı nötrleştir.
2. **Yenile butonu etiketi kayması:** ilk tıklamadan sonra geri yüklenen etiket "Verileri Güncelle" (app.js:1289), HTML'deki başlangıç metni "Yenile" (index.html:1182). Fix: restore metnini "Yenile" yap veya HTML'i güncelle.
3. **`sysInfo` null'ta else dalı yok:** pil kartı "Desteklenmiyor" basarken sistem bilgi kartı `--` kalır; ayrıca spec "null alan → Desteklenmiyor" derken bu kart "Bilinmiyor" basıyor (app.js:1369–1377). Fix: null/else dalı ekle ve metinleri tek terime indirge.
4. **Kısmi IPC hatası tam başarı olarak bildiriliyor:** çağrılardan biri `null` döndüğünde toast yine "Donanım telemetrisi güncellendi." diyor; hata ile "desteklenmiyor" durumu birbirine karışıyor. Fix: hangi çağrının boş geldiğini toasta yaz.
5. **`sysMonitorRefreshBtn`'de `type="button"` yok** (form içinde değil, risk düşük; diğer ekran butonlarında var). Fix: özniteliği ekle.

## 5. Özel Odak Özeti (kullanıcının bildirdiği noktalar)

- **`sysMonitorRefreshBtn` Promise.all akışı:** Sağlam — `invokeTauri` reddetmeyi yuttuğu için `Promise.all` asla patlamaz; buton kilidi erken dönüşten önce açılır; üç-ü-null durumunda web önizleme uyarısı çıkar; bölüm bazlı null guard'lar var. Tek kusur P2-4 (kısmi başarıda tam başarı toast'u).
- **Pil/sistem kartları null → "Desteklenmiyor":** Pil kartında hem alan hem sonuç düzeyinde uygulanmış ve doğru; sistem bilgi kartında sonuç-null yolu eksik, alan-null metni spec'ten sapıyor (P2-3).
- **RAM Purge disabled mı:** Evet — `disabled` buton + "Desteklenmiyor" badge'i + `title` gerekçesi; backend RED kararıyla tam uyumlu.
- **Meter'lar 2,5 sn polling ile güncelleniyor mu (camelCase ile):** Hayır — polling yalnızca Genel Bakış meter'larını güncelliyor; bu ekranın meter'ları polling dışı (P1-1). Alan adları her iki yolda da doğru camelCase (`cpuPercent`, `ramUsedGb`, `ramTotalGb`, `diskUsedGb`, `diskTotalGb`) ve DTO'larla birebir eşleşiyor.

## 6. Genel Hüküm

Ekran kablolama düzeyinde sağlıklı: tek etkin buton gerçek IPC'ye bağlı, tüm hedef DOM id'leri mevcut, DTO alan adları camelCase olarak birebir doğru, web önizlemede sahte başarı yerine açık "Bağlantı yok" uyarısı çıkıyor, RAM Purge bilinçli ve açıklamalı şekilde devre dışı. **P0 yok.** Asıl sorun vaat ile gerçek arasındaki fark: ekran "canlı/gerçek zamanlı" dediği halde meter'lar polling döngüsünün dışında ve yalnızca manuel yenilemeyle tazeleniyor (P1-1/P1-2), bir kart ise tamamen statik sahte telemetri gösteriyor (P1-3). Bunlar küçük, odaklı fix'lerle kapatılabilir.
