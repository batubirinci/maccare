# Burak (08) — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Burak: 26 yaşında oyuncu/performans meraklısı, 16 GB RAM, sürekli kasma yaşıyor, menü çubuğu araçlarını seviyor.
Görevleri MacCare'in gerçek kodu üzerinden uçtan uca izledim. Yalnız statik okuma yaptım; `ioreg`, `vm_stat`, derleme ve uygulama açma dahil hiçbir komut çalıştırmadım.

İzlenen dosyalar:
- Arayüz: `ui/index.html` (Sistem İzleme 2219–2385, Başlangıç 2132–2214, İstatistikler 2390–2524, Ayarlar 2529–2645, Genel Bakış "Canlı Sistem Durumu" 1021–1094), `ui/app.js` (yoklama 1503–1601, Başlangıç 3760–3933, Sistem İzleme 3935–4156, İstatistikler 4158–4404, Ayarlar 4406–4577).
- Arka uç: `src/tauri_commands/{quick,system,prefs}.rs`, `src/system_metrics.rs`, `src/startup.rs`, `src/persistence.rs`, `src/main.rs`, `Cargo.toml`, `tauri.conf.json`, `capabilities/default.json`, `Info.plist`.
- Kütüphane davranışı için `sysinfo-0.39.6` ve `tauri-macros-2.7.2` kaynakları.
- Kapsam için `AGENTS.md`, `docs/feature-map.md`, `docs/superpowers/specs/2026-10-20-guvenlik-modeli-kalici-silme-design.md` (alt proje listesi).

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | Sistem İzleme ile anlık CPU/RAM/SSD; yenilemenin otomatik mi elle mi olduğunu anlamak | ⚠️ | Açılışta `initLiveSystemMetrics` (`app.js:1366`) → `updateMeters()` + `setInterval(…, 2500)` (`app.js:1599-1600`) → `get_system_metrics` (`quick.rs:136-174`) → `updateSysMonitorMeters` (`app.js:1595`, `1513-1539`) `#sysCpu*/#sysRam*/#sysSsd*` alanlarını yazar. Açılışta ayrıca `refreshSystemMonitorTelemetry()` (`app.js:1369`, `4155`). "Yenile" (`index.html:2236` → `app.js:4153`) aynı üç metriği yeniden çeker, ek olarak `get_battery` + `get_system_info` okur. RAM: `used = total − available_memory` (`quick.rs:144-146`); sysinfo macOS'ta `available = active+inactive+free` (`sysinfo/src/unix/apple/system.rs:195-199`). | CPU/RAM/SSD zaten 2,5 sn'de bir kendiliğinden güncelleniyor, ama ekranda bunu söyleyen yok (hero "gerçek zamanlı", README "yenile ile güncellenir"). Pil/termal yalnız Yenile'de değişiyor. RAM satırı ("X / 16 GB Kullanılıyor • Y GB Serbest") Etkinlik İzleyici'den farklı bir nicelik: aktif uygulama belleği "serbest" sayılır (P08-E1, E10). |
| 2 | CPU/RAM'i en çok tüketen süreçleri adıyla görmek ve kapatmak | ❌ | `invoke_handler` 35 komut (`main.rs:32-70`): süreç komutu yok; `src/` içinde `processes()`/`refresh_processes` yok (grep); arayüzde süreç/Etkinlik İzleyici öğesi yok; `open_system_settings` yalnız `fullDiskAccess` ve `loginItems` açar (`system.rs:261-267`). Alt proje 6 listesinde de süreç yok (spec §1). | Kasmanın nedenini MacCare'de bulamaz, hiçbir şey kapatamaz; Etkinlik İzleyici'ye kısayol bile yok (P08-E2). |
| 3 | SSD sağlığı, sıcaklık, fan ve pil bilgilerine ulaşmak (SMC sensörleri) | 🟡 | Pil: `read_battery` (`system_metrics.rs:150-156`, `ioreg -r -c AppleSmartBattery -a`) → `parse_battery_plist` (`:111-147`) → `get_battery` (`system.rs:281-283`) → kart `app.js:4033-4072`. Sıcaklık: yalnız pil sıcaklığı (`app.js:4074-4087`, yorum "no separate thermal IPC exists"). SSD sağlığı/SMART, fan, CPU/GPU sıcaklığı: `src/` içinde okuyan kod yok; `sysinfo::Components` kullanılmıyor (grep). | Pil seviyesi/döngü/sağlık/sıcaklık gelir (dizüstüde). SSD sağlığı, işlemci/SSD sıcaklığı ve fan hiç yok; masaüstü Mac'te tüm pil kartları "Desteklenmiyor". Hero metni ise "NVMe SSD sağlığı ve sıcaklık sensörlerini gerçek zamanlı takip edin" diyor (`index.html:2233`) (P08-E8, E15). |
| 4 | Açılışta çalışan LaunchAgent/Daemon'ları listelemek, gereksizi kapatmak; ne olduklarını anlamak (Apple/üçüncü taraf) | 🟡 | `scan_startup` (`system.rs:187-195`) → `startup::scan_standard` 5 dizin (`startup.rs:97-124`) → DTO yalnız label/path/kind/runAtLoad/keepAlive/toggleable/enabled (`system.rs:13-21`; `program` DTO'ya girmez) → `renderStartupList` (`app.js:3798-3841`): `/System/` gizlenir (`:3808`), Apple dışı LaunchAgent anahtarlı liste (`startup.rs:201-205`), geri kalan salt-okunur `<details>` (`index.html:2201-2205`). `item.kind` JS'te kullanılmaz (grep). | Liste ve anahtar çalışır. Ama öğenin hangi programı çalıştırdığı görünmez (yalnız türetilmiş ad + label; yol yalnız fare ile `title`'da); sıralama yok; üçüncü taraf LaunchDaemon'lar Apple bileşenleriyle aynı kapalı listede, rozetsiz; yapılandırma metni "Gerektiğinde çalışır" zamanlanmış işleri de kapsar (P08-E11, E13). |
| 5 | Bir başlangıç öğesini kapatıp geri açmak; değişikliğin ne zaman etkili olduğunu bilmek | 🟡 | `toggleStartupItem` (`app.js:3843-3882`) → `set_startup_item_enabled` (`system.rs:204-217`; taze envanter) → `set_agent_enabled` (`startup.rs:232-262`, yalnız `launchctl enable\|disable gui/<uid>/<label>`). Kapatırken onay: "Bir sonraki oturum açılışında başlamaz…" (`app.js:3849-3855`). Açarken metin yok; başarı bandı yok (`:3877-3881` yalnız yeniden çizer); durum launchd'den geri okunmaz; `bootout` çağrısı yok. | Geri alma çalışır ve kapatma metni dürüst. Ama geri açınca ne zaman başlayacağı yazmaz; o an çalışan örneğin durmadığı söylenmez (kasma hemen geçmez); işlem sonrası görünür onay yok (P08-E12). |
| 6 | Haftalık otomatik temizlik zamanlamak — AGENTS "kullanıcı başlatır" ilkesiyle uyum | ❌ | Ayarlar'da zamanlama alanı yok (`index.html:2553-2644`); `Preferences`'ta zamanlama alanı yok (`persistence.rs:26-40`); `main.rs`'te arka plan görevi/ajan yok; `docs/feature-map.md:85` "zamanlanmış temizlik … bilinçli olarak yok"; spec alt proje 2 bunu planlıyor (`…-design.md:15-16`). AGENTS: "The user starts each scan" + "Clean only items the user selected after a separate confirmation". | Özellik yok ve arayüz "neden yok"u anlatmıyor (taramayı kullanıcının başlattığı notu yok). Tam otomatik temizlik AGENTS ile çelişir; uyumlu yol "hatırlatıcı" (P08-E6, G11). |
| 7 | Menü çubuğu simgesinden hızlı durum görmek/tarama başlatmak | ❌ | `Cargo.toml`: `tauri` yalnız `protocol-asset` özelliğiyle (`tray-icon` kapalı); `main.rs`'te tray/`on_window_event` yok; `capabilities/default.json` yalnız `start-dragging` + `app:version`; `Info.plist`'te `LSUIElement` yok; `docs/feature-map.md:94` "Menü çubuğu modu (tek pencere mimarisi)" kapsam dışı, spec ise alt proje 2'de planlıyor. | Menü çubuğu simgesi yok; durumu görmek için uygulamayı açıp Genel Bakış'a gitmek gerekir (P08-E7). |
| 8 | Disk eşiği aşılınca bildirim almak (Ayarlar'daki eşikler ne işe yarıyor) | ❌ | Bildirim eklentisi/izni yok (`Cargo.toml`, `capabilities/`). `disk_warning_percent` var (`persistence.rs:36,54`, `prefs.rs:23`) ama Ayarlar'da girişi yok (`index.html:2595-2608`; `diskWarning` geçmiyor); JS aynen geri yazar (`app.js:4554`); tek etkisi çubuğu kırmızıya boyamak (`app.js:1496-1500`, `1537`, `1586`). "Büyük dosya eşiği (MB)" (`index.html:2604-2607` → `app.js:4533-4534`) `clutter_minimum_bytes`'a yazılır, hiçbir tarama okumaz (grep: yalnız `persistence.rs`/`prefs.rs`); Derin Analiz sabit 500 MiB (`quick.rs:21,215`). | Bildirim gelmez; eşik ayarı gizli; görünen "Büyük dosya eşiği" değiştirilse bile hiçbir şey değişmez; hangi eşiğin neye yaradığı yazmaz (P08-E4, E5). |
| 9 | Uygulamayı 24 saat açık bırakınca Sistem İzleme'nin CPU/bellek maliyeti; arka planda yoklama | ⚠️ | `app.js:1544-1601`: `clearInterval`/`visibilitychange`/`document.hidden` yok (grep), hangi ekranda olunursa olunsun çalışır. Her çağrı `System::new()` + 2× `refresh_cpu_all` + `thread::sleep(200 ms)` (`quick.rs:137-141`, `async fn` içinde bloklayan uyku) + `Disks::new_with_refreshed_list()` (`quick.rs:152`; sysinfo `apple/disk.rs:246-305` bağlı birimleri `getfsstat` + birim başına CF özellik sorgusuyla yeniden sayar). Yeniden-giriş koruması yok. Aynı risk `notes/audit/agent2-handler-map.md:82-86`'da kayıtlı, kod değişmedi. | 24 saatte 34.560 çağrı (24·3600/2,5); yalnız uykuda geçen toplam bloklayan süre ≈ 1,9 saat. Gerçek CPU/bellek maliyeti ölçülmedi (§6). Belgelerde yoklamanın varlığı/maliyeti anlatılmıyor (P08-E9). |
| 10 | İstatistikler: zaman içinde kazanılan alan ve geçmiş temizlikler | ⚠️ | `get_statistics` (`quick.rs:419-449`) tüm geçmişi ekleme sırasıyla döndürür (`persistence.rs:313` `push`; `tests/e2e_durability.rs:84-88` sırayı doğrular) → `updateStatisticsUI` tabloyu `slice(0, 15)` ile keser, sıralama yok (`app.js:4297`) → "Son Temizlik Günlüğü" en ESKİ 15 öğedir; her dosya ayrı satır (`quick.rs:379-396`). "Oturum" = her öğe için `operations += 1` (`persistence.rs:311`). KPI metni "Çöp Sepeti'ne taşınan alan" (`index.html:2447`) ama kalıcı silmeler de yazılır (`quick.rs:398-406`, `mode`). Grafik/zaman serisi yok; `disposal` DTO'da yok (`quick.rs:426-435`). | Toplam ve kategori kırılımı görünür, 30 gün filtresi var. Ama günlük hep aynı eski 15 dosyayı gösterir, "Oturum" sayısı dosya sayısıdır, kazanılan alan Çöp'e taşınanı sayar (Çöp boşaltılana dek diskte durur) ve zaman içindeki değişimi gösteren grafik yok (P08-E3, E14). |

Durum sayımı: ✅ 0 · 🟡 3 (3, 4, 5) · ❌ 4 (2, 6, 7, 8) · ⚠️ 3 (1, 9, 10).

## 3. Eksiklikler

### P08-E1 · Yüksek · RAM "kullanılan/serbest" değeri Etkinlik İzleyici'den farklı bir nicelik
- Bulgu: `get_system_metrics` kullanılanı `total − available_memory()` diye hesaplar. sysinfo macOS'ta `available = active + inactive + free` sayar (aktif uygulama sayfaları dahil), yani uygulama belleği "serbest" olur. Aynı kütüphanede Etkinlik İzleyici benzeri `used_memory()` (`internal − purgeable + wired + compressor`) hazır dururken kullanılmıyor. Ekran "X / 16 GB Kullanılıyor • Y GB Serbest" der (`app.js:1521-1525`).
- Test boşluğu: `tests/vere-data-accuracy.rs` aynı formülü yineliyor, dış (Etkinlik İzleyici) karşılaştırması yok.
- Kanıt: `quick.rs:144-146`; `sysinfo-0.39.6/src/unix/apple/system.rs:195-209`; `tests/vere-data-accuracy.rs:196-202`.
- Etiket: Kapsam içi. (Sayısal fark ölçülmedi, §6.)

### P08-E2 · Yüksek · Süreç görünümü ve kapatma yok
- Bulgu: CPU/RAM'i en çok kullanan süreçleri listeleyen/kapatan komut ve ekran yok; Etkinlik İzleyici'yi açan kısayol da yok.
- Kanıt: `main.rs:32-70`; `src/` içinde süreç API'si yok; `system.rs:261-267` (yalnız iki sabit Ayarlar bölmesi).
- Etiket: Kapsam içi (hiçbir alt projede planlı değil). AGENTS'ta yasaklı değil ama süreç sonlandırmayı kapsayan güvenlik kuralı da yok; yeni kural gerekir (P08-G2).

### P08-E3 · Yüksek · "Son Temizlik Günlüğü" en eski 15 öğeyi gösterir
- Bulgu: Geçmiş ekleme sırasıyla saklanır, arayüz sıralamadan ilk 15'i keser; ilk 15 öğeden sonra tablo hiç değişmez. Her dosya ayrı satır olduğundan tek bir temizlik bile tabloyu doldurur.
- Kanıt: `persistence.rs:313`; `quick.rs:426-435`; `app.js:4297`; `tests/e2e_durability.rs:84-88`.
- Etiket: Kapsam içi.

### P08-E4 · Yüksek · Ayarlar'daki eşiklerden biri ölü, diğerleri açıklamasız
- Bulgu: "Büyük dosya eşiği (MB)" kaydedilir (`clutter_minimum_bytes`) ama hiçbir tarama komutu okumaz; Derin Analiz ve kart metinleri sabit 500 MB/MiB'dir.
- Bulgu: `clutter_minimum_age_days` için ne giriş ne okuyucu var (`index.html`'de `prefClutterAgeDays` yok).
- Bulgu: "Gizli dosyaları yok say" yalnız Çift Dosyalar'ı etkiler (`folders.rs:185`); "Hızlı Temizlik yaşı" yalnız önbellek/günlük taramasını (`quick.rs:176-182`). Hiçbirinin altında etki açıklaması yok.
- Kanıt: `quick.rs:21,215`; `index.html:941,2595-2608`; `app.js:1663`.
- Etiket: Kapsam içi.

### P08-E5 · Yüksek · Disk dolu uyarısı yok, eşik gizli
- Bulgu: `disk_warning_percent` (varsayılan 85, doğrulama 50–99) Ayarlar'da düzenlenemez; etkisi yalnız Genel Bakış/Sistem İzleme çubuğunun kırmızıya dönmesidir. Metinli uyarı ya da "temizle" önerisi yok: egui'deki öneri kartı (`recommendation_for_disk`) Tauri arayüzüne taşınmamış. İşletim sistemi bildirimi yok.
- Kanıt: `persistence.rs:36,54,69`; `prefs.rs:23`; `app.js:1496-1500,4554`; `system_metrics.rs:233` (kullanan yalnız `src/views/system_monitor.rs:389`).
- Etiket: Uygulama içi uyarı/ayar Kapsam içi; bildirim PLANLI (alt proje 2: "eşik uyarıları").

### P08-E6 · Yüksek · Haftalık/otomatik temizlik yok
- Bulgu: Zamanlama tercihi, arka plan görevi ve bunu açıklayan arayüz metni yok. AGENTS'a göre tarama kendiliğinden başlamaz ve temizlik yalnız ayrı onayla yapılır; tam otomatik temizlik bu kurallarla çelişir.
- Kanıt: `index.html:2553-2644`; `persistence.rs:26-40`; `docs/feature-map.md:85`; spec `…-design.md:15-16,94`.
- Etiket: PLANLI (alt proje 2). Tam otomatik temizlik AGENTS kuralını değiştirmeyi gerektirir; hatırlatıcı biçimi uyumlu.

### P08-E7 · Yüksek · Menü çubuğu simgesi/hızlı durum yok
- Bulgu: Tray, bildirim ve arka planda yaşama yok (`tauri` `tray-icon` özelliği açılmamış; pencere kapanışı için işleyici yok).
- Kanıt: `Cargo.toml` (`tauri` özellikleri), `main.rs:1-73`, `capabilities/default.json`, `Info.plist`.
- Etiket: PLANLI (alt proje 2); `docs/feature-map.md:94` ile spec çelişir (E18).

### P08-E8 · Yüksek · Sensör kapsamı: SSD sağlığı, CPU/SSD sıcaklığı, fan, güç yok
- Bulgu: "Termal & Güç" kartı yalnız pil sıcaklığını gösterir (alt metin bunu dürüstçe söyler: `index.html:2297`); çubuk °C'yi %100 üzerinden çizer (`app.js:4082`).
- Bulgu: `sysinfo` varsayılan `component` özelliği açık (`Cargo.toml`: `sysinfo = "=0.39.6"`) ama kullanılmıyor; sysinfo Apple Silicon'da sıcaklık sensörlerini `IOHIDEventSystemClient` ile okur (`sysinfo/src/unix/apple/macos/component/arm.rs`).
- Etiket: PLANLI (alt proje 6: "sensörler (fan, sıcaklık, güç)"); fan/GPU için `docs/feature-map.md:93` "kapsam dışı" der (E18).

### P08-E9 · Orta · Yoklama koşulsuz, ağır ve belgesiz
- Bulgu: 2,5 sn'lik zamanlayıcı hiçbir koşulda durmaz (başka ekran, gizli/küçültülmüş pencere). Her çağrı yeni `System` + 200 ms bloklayan uyku + tüm birimlerin yeniden sayımı yapar; çağrı 2,5 sn'yi aşarsa üst üste binmeyi engelleyen bayrak yok.
- Bulgu: Sonsuz CSS animasyonları görünür panelde sürer (`index.html:528,531`; "Hareketi Azalt" durdurur).
- Kanıt: `app.js:1544-1601`; `quick.rs:136-174`; `notes/audit/agent2-handler-map.md:82-86`.
- Etiket: Kapsam içi.

### P08-E10 · Orta · Otomatik/elle ayrımı arayüzde anlatılmıyor
- Bulgu: CPU/RAM/SSD otomatik (2,5 sn); pil/termal/sistem bilgisi yalnız açılışta ve "Yenile"de. Bu karar plan notunda var (`docs/superpowers/plans/2026-10-17-layout-audit-ve-disk-haritasi.md:1791`) ama ekranda yok.
- Bulgu: Pil rozeti okumadan sonra sürekli "Canlı" kalır (`app.js:4056-4059`); "Son güncelleme" zamanı yok; Yenile'den sonra "GÜNCEL" damgası ve "Donanım telemetrisi güncellendi." bandı (`app.js:4107-4108`) üç metrik zaten kendiliğinden güncellendiği için bilgi katmaz.
- Kanıt: `index.html:2233,2314`; `README.md` Ekranlar tablosu "(yenile ile güncellenir)".
- Etiket: Kapsam içi.

### P08-E11 · Orta · Başlangıç öğesi bilgisi yetersiz
- Bulgu: `StartupEntry.program` toplanır ama DTO'ya girmez (`startup.rs:13-20` → `system.rs:13-21`); `kind` (Kullanıcı/Sistem) JS'te kullanılmaz; yol yalnız `title` ile (klavyeyle ulaşılmaz).
- Bulgu: Ad `friendlyStartupName` ile etiketten türetilir (ör. `com.valvesoftware.steamclean` → "Valvesoftware Steamclean"); liste sırası dizin sırasıdır; salt-okunur listede Apple ve üçüncü taraf LaunchDaemon ayrımı yok; "Kapalı · Sürekli çalışır" gibi yapılandırma metni ile anahtar durumu çelişkili görünür.
- Bulgu: `/System/` öğeleri arka uçta taranıp IPC ile gönderilir, JS'te gizlenir (`app.js:3808,3825-3828`).
- Kanıt: `app.js:3772-3841`; `startup.rs:97-124`.
- Etiket: Kapsam içi.

### P08-E12 · Orta · Etki zamanı ve geri bildirim eksik
- Bulgu: Yalnız kapatma onayı "bir sonraki oturumda" der; açma için hiçbir metin yok. Çalışan örnek durmaz çünkü yalnız `enable|disable` çağrılır (AGENTS bunu tek izinli değişiklik yapar). Başarıdan sonra bant/damga yok; durum `print-disabled` ile yeniden okunmaz (`result.data.enabled` iyimser yazılır).
- Kanıt: `app.js:3849-3855,3877-3881`; `startup.rs:249-252`.
- Etiket: Kapsam içi. "Şimdi durdur" (`bootout`) AGENTS kuralını değiştirmeyi gerektirir.

### P08-E13 · Orta · LaunchDaemon ve modern Giriş Öğeleri yönetilemez
- Bulgu: Oyuncu uygulamaları çoğunlukla Giriş Öğeleri ya da üçüncü taraf Daemon ile açılır. Daemon'lar salt okunur, Giriş Öğeleri hiç listelenmez (yalnız Sistem Ayarları kısayolu).
- Kanıt: `startup.rs:201-205`; `app.js:3808-3810,3930-3932`; `index.html:2209-2212`.
- Etiket: Daemon salt-okunurluğu AGENTS gereği (değiştirmek AGENTS kuralını değiştirmeyi gerektirir); Giriş Öğeleri PLANLI (alt proje 6).

### P08-E14 · Orta · İstatistik anlamları ve kapsamı
- (a) "Tamamlanan İşlem · Oturum" öğe sayısıdır (`persistence.rs:311`).
- (b) "Kazanılan Alan" Çöp'e taşınan baytlardır; Çöp'ü boşaltma kaydedilmez (`system.rs:94-98`); kalıcı silme de dahil ama kutu metni yalnız "Çöp Sepeti'ne taşınan" der (`index.html:2447`).
- (c) Zaman serisi/grafik yok, yalnız "Tüm Zamanlar / Son 30 Gün".
- (d) Silme biçimi geçmişte saklanır ama DTO'ya girmez (`quick.rs:426-435`).
- (e) Geçmiş sınırsız büyür: her dosya bir TOML girdisi, her kayıtta dosya baştan okunup yazılır (`persistence.rs:283-322`, kırpma yok).
- Etiket: Kapsam içi.

### P08-E15 · Orta · Yanıltıcı metinler
- Sistem İzleme hero: "NVMe SSD sağlığı ve sıcaklık sensörlerini gerçek zamanlı" (`index.html:2233`); "Dahili Disk Durumu" yalnız doluluktur (`:2282`).
- "SMC Pil Sensörü" etiketi (`:2356`) oysa veri `ioreg AppleSmartBattery` çıktısıdır (`system_metrics.rs:150-156`).
- Genel Bakış'ta "CANLI" rozeti, "Mac'iniz güvende, optimize edilmiş ve hafif tutuluyor." ve "Custy Robot Bildirimi:" (`index.html:910,915,922`) arka planda koruma/bildirim varmış izlenimi verir; hiçbir arka plan işlemi yok.
- Etiket: Kapsam içi.

### P08-E16 · Orta · Bozuk `statistics.toml` sessizce sıfır gösterilir
- Bulgu: `load_statistics().value` kullanılır, `issue` atılır (`quick.rs:422`; `persistence.rs:218-231`). `get_statistics_at` yorumu "Fails loudly…" (`quick.rs:417-418`) yalnız depo açılamadığında doğrudur.
- Bulgu: Yeni kayıtlar "existing statistics are corrupt" ile reddedilir (`persistence.rs:299-304`); kullanıcı bunu temizlik raporunda görür, İstatistikler ekranında ise "0 GB, kayıt yok" görür.
- Etiket: Kapsam içi.

### P08-E17 · Düşük · Birim/etiket tutarsızlıkları
- Tüm boyutlar 1024 tabanlı ama "GB/MB" yazılır (`quick.rs:148`; `app.js:233-240`); 1 TB'lık Mac "931 GB" görünür (macOS 10 tabanlı gösterir).
- Genel Bakış diski her zaman "Macintosh HD (SSD)" yazar (`index.html:1077`).
- Çubuklar en az %5 doludur (`app.js:1517,1527,1536`) oysa yorum "bar ve metin asla farklı hikâye anlatmaz" der.
- `get_system_metrics` desteklenmeyen değerde 0 döndürür, "—" değil (`quick.rs:159-165`; `docs/feature-map.md` "Değer yoksa —").
- Etiket: Kapsam içi.

### P08-E18 · Düşük · Belge çelişkileri
- `docs/feature-map.md:85,93,94` zamanlanmış temizlik, menü çubuğu ve fan/GPU sensörlerini "kapsam dışı/bilinçli" yazar; spec bunları alt proje 2 ve 6'ya koyar.
- README Sistem İzleme'yi "yenile ile güncellenir" diye anlatır; kod CPU/RAM/SSD'yi 2,5 sn'de otomatik günceller.
- Etiket: Belge düzeltmesi.

### P08-E19 · Düşük · "Kasma" teşhisi için eksik metrikler
- Bulgu: Swap/bellek baskısı, çekirdek başına CPU, disk G/Ç ve geçmiş grafik yok; yalnız tek anlık toplam CPU yüzdesi gösterilir (200 ms'lik tek örnek: `quick.rs:137-141`).
- Kanıt: `src/` içinde `total_swap`/`Networks`/geçmiş yok (grep).
- Etiket: PLANLI (alt proje 6: "Sistem İzleme geçmişi") kısmen; swap/baskı eklemesi Kapsam içi.

## 4. Geliştirme önerileri

### P08-G1 · RAM'i doğru göster
- Öneri: `sys.used_memory()` (Etkinlik İzleyici formülü) + swap kullanımı göster; "Serbest" yerine "Kullanılabilir" yaz ya da kaldır; gerçek makinede Etkinlik İzleyici ile bir kez çaprazla.
- Fayda: Yüksek · Efor: S
- Dosyalar: `src/tauri_commands/quick.rs`, `ui/app.js` (`updateSysMonitorMeters`), `tests/vere-data-accuracy.rs`
- Güvenlik kuralı notu: Salt okunur; çatışma yok.
- İlgili: E1, E19

### P08-G2 · Süreç paneli (iki adım)
- Öneri: (1) Salt okunur "En çok kullananlar" (ilk N, ad + PID + CPU/RAM, `sysinfo` ile) ve Etkinlik İzleyici'yi açan sabit kısayol. (2) "Kapat": önce SIGTERM, ayrı onay, yalnız kendi uid'inin süreçleri, MacCare'in kendisi/PID 1/sistem süreçleri hariç, PID + başlangıç zamanı yeniden doğrulanır.
- Fayda: Yüksek · Efor: M (adım 1) / L (adım 2)
- Dosyalar: yeni `src/tauri_commands/processes.rs`, `src/main.rs`, `ui/index.html`, `ui/app.js`, `tests/`
- Güvenlik kuralı notu: Adım 2 AGENTS'ta olmayan yeni bir güvenlik kuralı ister (kural eklenmeli); adım 1 çatışmaz.
- İlgili: E2

### P08-G3 · İstatistik düzeltmesi
- Öneri: Günlüğü yeniden sırala (en yeni önce); aynı zaman damgalı kayıtları "oturum"a grupla (görev sayısı = oturum); silme biçimi sütunu; son 30 gün için günlük çubuk grafik; kutu metnini "Çöp'e taşınan / silinen" diye düzelt; geçmişe tavan ya da özetleme.
- Fayda: Yüksek · Efor: S (sıralama) / M (oturum + grafik)
- Dosyalar: `ui/app.js` (`updateStatisticsUI`), `src/tauri_commands/quick.rs` (`HistoryItemDto`), `src/persistence.rs`, `ui/index.html`, `tests/parity_stats.rs`
- Güvenlik kuralı notu: "Respect the current local-statistics privacy choice" korunur.
- İlgili: E3, E14

### P08-G4 · Ölü ayarı bağla
- Öneri: `start_deep_scan_at` içinde `config.minimum_size = prefs.clutter_minimum_bytes`; kart/onay metinlerini tercihten üret ya da girişi kaldır. Her eşiğin altına tek satır etki açıklaması ekle.
- Fayda: Yüksek · Efor: S
- Dosyalar: `src/tauri_commands/quick.rs`, `ui/app.js` (`:1663`), `ui/index.html` (`:941`, `:2595-2608`), `tests/deep_scan.rs`
- Güvenlik kuralı notu: Çatışma yok.
- İlgili: E4

### P08-G5 · Disk eşiğini Ayarlar'a taşı
- Öneri: `diskWarningPercent` alanı (50–99) ekle; eşik aşılınca Genel Bakış/Sistem İzleme'de metinli uyarı bandı ve "Hızlı Temizlik'e git" bağlantısı (taramayı başlatmadan ekrana götürür). İşletim sistemi bildirimi alt proje 2'de.
- Fayda: Orta · Efor: S
- Dosyalar: `ui/index.html`, `ui/app.js`, `src/tauri_commands/prefs.rs`
- Güvenlik kuralı notu: Taramayı kendiliğinden başlatmaz; uyumlu.
- İlgili: E5

### P08-G6 · Yoklamayı akıllıca yap
- Öneri: `document.hidden` ya da Genel Bakış/Sistem İzleme dışındaki ekranda dur, `visibilitychange`'de sürdür; yeniden-giriş bayrağı ekle; `System`/`Disks`'i yönetilen durumda (Mutex) tut, 200 ms uyku yerine kalıcı örnek farkını kullan; "Canlı izleme" anahtarı ve aralık seçeneği sun.
- Fayda: Orta · Efor: M
- Dosyalar: `ui/app.js` (`initLiveSystemMetrics`), `src/tauri_commands/quick.rs`, `src/main.rs`
- Güvenlik kuralı notu: Tarama değildir; çatışma yok.
- İlgili: E9, E10

### P08-G7 · Otomatik/elle belirginliği
- Öneri: Sistem İzleme başlığına "CPU/RAM/SSD her 2,5 sn'de otomatik güncellenir • Son güncelleme 14:03:07"; pil/termal için "Son okuma" zamanı. Rozeti "Canlı" yerine okuma saatiyle değiştir ya da pil okumasını yavaş yoklamaya (ör. 30 sn) ekle. README/feature-map'i hizala.
- Fayda: Orta · Efor: S
- Dosyalar: `ui/index.html`, `ui/app.js`, `README.md`, `docs/feature-map.md`
- Güvenlik kuralı notu: Çatışma yok.
- İlgili: E10, E18

### P08-G8 · Sensörler
- Öneri: `sysinfo::Components` ile sıcaklık listesi (bağımlılıkta zaten var); SSD için `diskutil info -plist` SMART durumu (salt okunur, kabuksuz komut); fan ve güç alt proje 6'da. Hero ve kart metinlerini bulunan veriye göre düzelt.
- Fayda: Orta · Efor: M
- Dosyalar: `src/system_metrics.rs`, `src/tauri_commands/system.rs`, `src/main.rs`, `ui/app.js`, `ui/index.html`
- Güvenlik kuralı notu: Salt okunur; yetkili yardımcıya gerek varsayılmamalı (§6 madde 9). AGENTS'a aykırı değil.
- İlgili: E8, E15

### P08-G9 · Başlangıç listesini bilgilendirici yap
- Öneri: DTO'ya `program` (yalnız dosya adı + varsa `.app` adı) ve "Apple / Üçüncü taraf", "Kullanıcı / Sistem-geneli" rozetleri ekle; alfabetik sıra; yol için görünür satır (title yerine); üçüncü taraf LaunchDaemon'ları Apple'dan ayrı başlıkla göster; `/System/` öğelerini arka uçta ele.
- Fayda: Orta · Efor: M
- Dosyalar: `src/tauri_commands/system.rs`, `src/startup.rs`, `ui/app.js`, `ui/index.html`, `tests/startup_toggle.rs`
- Güvenlik kuralı notu: Dosyalara dokunmaz, salt okunur; uyumlu.
- İlgili: E11, E13

### P08-G10 · Etki zamanı mesajı
- Öneri: Kapatma ve açma sonrası satır içi bant ("Bir sonraki oturum açılışında başlamaz/başlar; şu an çalışıyorsa çalışmaya devam eder"); işlemden sonra `print-disabled` ile durumu yeniden oku.
- Fayda: Orta · Efor: S
- Dosyalar: `ui/app.js` (`toggleStartupItem`), `src/tauri_commands/system.rs`
- Güvenlik kuralı notu: Metin ve geri okuma çatışmaz; "şimdi durdur" (`bootout`) AGENTS kuralını değiştirmeyi gerektirir.
- İlgili: E12

### P08-G11 · Zamanlama: uyumlu biçim
- Öneri: Haftalık HATIRLATICI (yerel bildirim "Haftalık temizlik zamanı", tıklayınca uygulamayı açar; tarama ve temizlik yine kullanıcıdan). Tam otomatik temizlik ayrı karar.
- Fayda: Yüksek · Efor: L
- Dosyalar: yeni arka plan ajanı/SMAppService kaydı, `src/persistence.rs`, `ui/index.html`, `AGENTS.md`
- Güvenlik kuralı notu: Hatırlatıcı AGENTS ile uyumlu; kendiliğinden tarama/temizlik AGENTS kuralını değiştirmeyi gerektirir.
- İlgili: E6

### P08-G12 · Menü çubuğu
- Öneri: `tauri` `tray-icon` özelliğini aç (kilit dosyasında mevcut); tray menüsünde disk %/RAM ve "Hızlı Taramayı Başlat" (yalnız tıklamayla); pencere kapanınca tray'de kalma seçeneği.
- Fayda: Yüksek · Efor: L
- Dosyalar: `Cargo.toml`, `src/main.rs`, `capabilities/default.json`, `tauri.conf.json`, `ui/app.js`
- Güvenlik kuralı notu: Tray'den tarama kullanıcı eylemidir, uyumlu; "tek pencere mimarisi" belgesi güncellenmeli.
- İlgili: E7

### P08-G13 · Metin düzeltmeleri
- Öneri: Hero "NVMe SSD sağlığı…" ifadesini bulunan veriye göre yaz; "SMC Pil Sensörü" → "Pil sensörü (ioreg)"; "CANLI" rozetini ve "Mac'iniz güvende, optimize edilmiş…" cümlesini kaldır ya da gerçek duruma bağla; "Custy Robot Bildirimi" → "Custy diyor ki"; GB etiketini 10 tabanlı yap ya da GiB yaz.
- Fayda: Orta · Efor: S
- Dosyalar: `ui/index.html`, `ui/app.js`, `src/tauri_commands/quick.rs`
- Güvenlik kuralı notu: Çatışma yok.
- İlgili: E15, E17

### P08-G14 · Bozuk istatistik dosyasını göster
- Öneri: `StatsDto`'ya `issue` alanı ekle; bozuk dosyada ekranda banner ve yönerge göster.
- Fayda: Orta · Efor: S
- Dosyalar: `src/tauri_commands/quick.rs`, `ui/app.js`
- Güvenlik kuralı notu: Çatışma yok.
- İlgili: E16

## 5. Kod/çalışma zamanı riskleri

- Yanıltıcı bilgi (Orta–Yüksek):
  - RAM "kullanılıyor/serbest" (E1).
  - Yenile sonrası "GÜNCEL"/başarı bandı (E10).
  - "Kazanılan Alan" Çöp'e taşınanı kazanç sayar (E14).
  - Bozuk istatistik dosyasında sessiz sıfır (E16).
  - Hero "NVMe SSD sağlığı" vaadi (E15).
- Ölü ayar (Yüksek): "Büyük dosya eşiği (MB)" kaydedilir, hiçbir taramada okunmaz (E4); kullanıcı eşiği değiştirdiğinde farkı göremez.
- Performans/kararlılık:
  - Koşulsuz 2,5 sn yoklama, `async fn` içinde bloklayan 200 ms uyku ve her çağrıda birim yeniden sayımı (E9).
  - `async` olmayan komutlar ana iş parçacığında çalışır (`tauri-macros-2.7.2/src/lib.rs:48-58`): `get_battery` her Yenile'de `ioreg` alt sürecini bekler (`system.rs:281`); `get_trash_size` Çöp'ü özyinelemeli toplar (`system.rs:219-223`, `trash_probe.rs` `sum_dir`) ve büyük Çöp'te pencereyi takabilir (yalnız kullanıcı düğmesiyle tetiklenir).
- Veri kaybı: Burak'ın akışlarında silme yok; başlangıç anahtarı geri alınabilir (`enable`). Bulgu yok.
- Güvenlik: `set_startup_item_enabled` etiketi taze envanterden doğrular (`system.rs:207-215`, `startup.rs:239-248`); `launchctl` argümanı tek `argv` öğesidir (`startup.rs:207-216,249-251`). Bulgu yok. Pil sıcaklığı birimi için §6.

## 6. Doğrulanmadı / ölçülemedi

1. 24 saatlik CPU/bellek/tanıtıcı (handle) maliyeti: gerçek pencere açılmadı, ölçüm yok. 34.560 çağrı ve ≈ 1,9 saatlik toplam uyku koddan türetilmiş aritmetiktir, gerçek CPU süresi değildir.
2. Gizli/küçültülmüş/başka Space'teki pencerede WKWebView'in `setInterval`'ı kısıp kısmadığı; pencere kapanınca uygulamanın çıkıp çıkmadığı (tray ve `on_window_event` yok, davranış Tauri varsayılanına bırakılmış).
3. RAM farkının sayısal büyüklüğü: Etkinlik İzleyici/`vm_stat` ile karşılaştırma yapılmadı; E1 sysinfo kaynağındaki formüle dayanır.
4. Pil sıcaklığı birimi: kod `Temperature`'ı 0,1 K sayar (`system_metrics.rs:137-139`); testler aynı formülü yineler (`tests/vere-data-accuracy.rs:437,480`, sentetik örnek `tests/parity_system.rs:21,34-35`). Gerçek `ioreg` değerinin başka bir araçla çaprazlanması yok; birim yanlışsa yüksek sıcaklıklarda (oyun yükünde) değer hatalı çıkar.
5. `launchctl disable`'ın macOS 13+ "Arka planda izin ver" (Giriş Öğeleri ve Uzantılar) listesiyle ilişkisi; çalışan örneğin durmadığının launchd'de fiilen doğrulanması (kod yalnız `disable` çağırır); bazı uygulamaların kendini yeniden etkinleştirmesi.
6. Başlangıç listesinin gerçek makinedeki uzunluğu/sırası; `/Library/LaunchDaemons` içindeki öğelerin okunabilirliği.
7. `Disks::new_with_refreshed_list`'in kopmuş ağ/harici birimlerde takılıp takılmadığı (yeniden-giriş koruması olmadığı için etkisi büyür; kanıt yok).
8. Görsel doğrulama (compact/wide, koyu mod, VoiceOver); bu oturumda pencere açılmadı.
9. G8: `sysinfo::Components` ve `diskutil info -plist` çıktısının kullanıcı süreci içinde (yardımcısız) yeterli sensörü/SMART durumunu verdiği çalışma zamanında denenmedi.

## 7. En önemli 3 şey

1. "RAM'im 16 GB ve kasıyor; MacCare 'serbest bellek var' diyor, hangi uygulamanın yediğini de göstermiyor ve kapatamıyorum. Önce RAM'i doğru hesaplayın, ardından en çok kaynak kullananlar paneli ekleyin (P08-G1, P08-G2)."
2. "Haftalık temizlik, menü çubuğu ve disk dolunca bildirim yok; üstelik Ayarlar'daki 'Büyük dosya eşiği' hiçbir şeyi değiştirmiyor ve %85 disk uyarısını ayarlayamıyorum. Ölü ayarı bağlayın, disk eşiğini Ayarlar'a koyun, hatırlatıcı ve menü çubuğunu alt proje 2'de teslim edin (P08-G4, P08-G5, P08-G11, P08-G12)."
3. "İstatistik günlüğü hep en eski 15 dosyayı gösteriyor, 'oturum' dediği şey dosya sayısı; başlangıç öğelerinde ne çalıştığını ve kapatmanın ne zaman etkili olduğunu bilemiyorum. Günlüğü yeniden sıralayıp oturumlayın, başlangıç satırlarına program ve etki zamanı ekleyin (P08-G3, P08-G9, P08-G10)."
