# Dr. Elif (Persona 05) — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Dr. Elif, 41 yaşında aile hekimi; hasta verisi var, gizliliğe duyarlı, klinikte ortak kullanılan bir Mac'te çalışıyor.
10 görev, arayüz öğesinden (`id`) JS işleyicisine, oradan Tauri komutuna ve Rust motoruna kadar izlendi.
İzlenen dosyalar: `ui/index.html` (Tarayıcı 1432-1680, Çöp kartı 1243-1276, İstatistikler 2396-2524, Ayarlar 2529-2645, onay penceresi 2669-2707), `ui/app.js` (onay penceresi 950-1247, Tarayıcı 2264-2511, İstatistikler 4161-4404, Ayarlar 4409-4577), `ui/diskmap.js`, `ui/permission-logic.js`.
Arka uç: `src/scanner/{browser,roots,mod,disk_map}.rs`, `src/tauri_commands/{browser,quick,system,prefs,disk_map}.rs`, `src/{persistence,eraser,cleanup,model}.rs`, `src/main.rs`.
Yapılandırma ve belgeler: `tauri.conf.json`, `capabilities/default.json`, `Cargo.toml/lock`, `README.md`, `docs/feature-map.md`, `docs/superpowers/specs/2026-10-13-ccleaner-parity-design.md`, `tests/parity_browser_scan.rs`, `tests/e2e_durability.rs`.
Salt okunur çalışıldı: derleme, test, uygulama ve tarama çalıştırılmadı; gerçek pencere görülmedi.
Platform bilgisine dayanan iddialar §6'ya, kodla kanıtlananlar §2-§3'e yazıldı.

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | Tarayıcı geçmişi/çerez/önbelleği temizle, öğe/boyut gör | 🟡 Kısmi | `browserScanBtn` `index.html:1458` → `app.js:2404-2419` → `scan_browser` `tauri_commands/browser.rs:195` → `scanner/browser.rs:112-275` → `renderBrowserResults` `app.js:2358-2398`; temizlik `app.js:2425-2510` → `clean_browser` `browser.rs:202` | Boyut ve dosya sayısı görünür, onaylı temizlik çalışır. Ama Safari okunamazsa sessizce "0 B" kalır (E2), yollar gerçek düzenle doğrulanmamış (E3), etiketler dosyalarla uyuşmuyor (E4), "(N)" öğe değil dosya sayısı (E20), yan dosyalar ve oturum izleri kalır (E14). |
| 2 | Oturum çerezlerini koru; site istisnası | ⚠️ Riskli/Hatalı | çerez kutuları varsayılan boş `index.html:1572,1615,1658`; "Tümünü seç" çerezi dışlar `app.js:2339-2342`; uyarı `app.js:2440-2451`; `protectedCookieDomains` yalnız `prefs.rs:25,44,69` ve `app.js:2444,4555`; `domain_is_protected` `scanner/browser.rs:136` yalnız testte (`parity_browser_scan.rs:216-220`) | Çerez seçilmezse oturumlar korunur (varsayılan doğru). Seçilirse TÜM çerez dosyası gider; site istisnası yok. Safari kutusu "İzleme Çerezleri" diyor ama tüm giriş oturumlarını siler. Onay uyarısı "koruma listeniz 0 etki alanı varsa uygulanamaz" diyor; listeyi düzenleyecek yer yok (E6). |
| 3 | Tarayıcı açıkken temizlemeyi dene | ⚠️ Riskli/Hatalı | `locked_hint` yalnız `open()` hatası `scanner/browser.rs:336,392`; rozet `index.html:1567`; onay cümlesi `app.js:2455`; yeniden doğrulama `scanner/mod.rs:400-418` → `browser.rs:148-149` | Açık tarayıcı tespit edilmiyor. Dosya tarama ile onay arasında değişirse İngilizce "candidate changed since scan" görür; değişmediyse işlem "başarılı" biter (E1, E17). |
| 4 | Hassas belgeyi güvenli sil (SSD/APFS uyarısı, FileVault) | 🟡 Kısmi | mod menüsü `app.js:960-981`; not `app.js:968,1176`; sıfır yazma `eraser.rs:268-275,286-341`; ön tarama `eraser.rs:141-163`; yol: Disk Haritası `diskmap.js:646-670` → `disk_map.rs:407-499`; katlama `scanner/disk_map.rs:25,81-109`, `diskmap.js:27,489` | SSD/APFS uyarısı ve FileVault önerisi onayda açık ve anlaşılır (✅). Ama tek dosya seçme yolu yok: Disk Haritası klasör seçtirir; küçük dosyalar "özet satırı"nda seçilemez, ad arama yok (E10). Uyarı Time Machine/bulut/Spotlight izlerini saymıyor (E12). |
| 5 | Ağa veri gitmediğini doğrula | 🟡 Kısmi | CSP `tauri.conf.json:33`; yetki yalnız sürükleme+sürüm `capabilities/default.json`; arayüzde `fetch/XHR/WebSocket` yok, dış URL yalnız SVG ad alanı; Rust'ta `std::net` yok (yalnız yardımcı `UnixStream` soketi); rozet `index.html:883-886`, Ayarlar `2622-2623`, KPI `2465-2467`, `README.md:7,197` | Kod ağsız görünüyor, metinler tutarlı (✅ içerik). Ama kanıt yalnız sabit metin: tooltip erişilemez, "nasıl doğrularım" yok, `tauri`→`reqwest` bağımlılığı ve sandbox'sızlık açıklanmamış (E16). |
| 6 | Yerel istatistiği kapat/sil, saklandığı yeri gör | 🟡 Kısmi | onay kutusu `index.html:2617-2619` → `app.js:4441-4443,4543-4545` → `save_preferences` `prefs.rs:105` → `persistence.rs:295`; durum KPI `index.html:1011-1013`, `app.js:1443-1447` | Kapatma çalışır ve Genel Bakış "Açık/Kapalı" gösterir (✅). Silme yolu yok, depo yolu arayüzde yazmıyor, kapatınca eski kayıt kalır ve ekranda görünmeye devam eder (E9). |
| 7 | Son kullanılanlar, Finder/Spotlight/Quick Look izlerini temizle | ❌ Yok | Hızlı Temizlik kökleri yalnız `Caches/Logs/Developer` `scanner/roots.rs:112-136`; arayüzde bu izlere dair metin/öğe yok | Bu iz kayıtlarını temizleyecek hiçbir yol yok (E11). |
| 8 | Çöp'ü güvenli boşalt, geri alınamazlığı anla | ✅ Tam | `trashEmptyBtn` `index.html:1270` → `app.js:2012-2044` (`allowTrash:false`, kırmızı pencere) → `invokeWithPermission` (FDA kapısı) `permission-logic.js:23` → `empty_trash` `system.rs:251` → `eraser::erase(secure)` `system.rs:99-131` | Kart notu "geri alınamaz" (`index.html:1259`), kırmızı bant, güvenli seçilince SSD/FileVault notu var. Küçük eksikler: ilk seçenek "Kalıcı sil", ilerleme/iptal yok, kayıt tutulmuyor (E18). |
| 9 | İndirme geçmişi, form doldurma, parolalara dokunulmadığını doğrula | ⚠️ Riskli/Hatalı | Autofill dosyaları taranır `scanner/browser.rs:183,216-217,248-249`; kutusu yok; seçim yalnız işaretli kutulardan `app.js:2427-2434`; backend süzgeci yok `browser.rs:134-146`; etiketler `index.html:1626,1669` | Arayüzden parola/otomatik doldurma gerçekten gönderilmiyor, ama bunu söyleyen tek cümle yok. Üstelik Chrome kutusu "İndirme Geçmişi", Firefox kutusu "Form & Arama Kayıtları" diyerek tam tersini ima ediyor (E4, E5). |
| 10 | "Ne zaman ne silindi" denetim günlüğü | ⚠️ Riskli/Hatalı | kayıt `persistence.rs:283-324`; DTO `quick.rs:87-93,426-435`; tablo `app.js:4284-4311`; `index.html:2506-2523` | "Son Temizlik Günlüğü" EN ESKİ 15 kaydı gösteriyor; durum sabit "Başarılı"; silme biçimi saklanıyor ama gösterilmiyor; ne silindiği hiç yok; Çöp boşaltma kayıtsız (E7, E8). |

## 3. Eksiklikler

### Yüksek

**P05-E1 · Yüksek · Çalışan tarayıcı tespiti yok; "KİLİTLİ" rozeti açık tarayıcıyı göstermiyor.**
- Bulgu: `locked_hint` yalnızca dosyanın okuma amaçlı açılamamasından türer; süreç denetimi hiç yok. Tarama ile onay arasında tarayıcı dosyayı değiştirirse yeniden doğrulama reddeder ve ekranda `İlk sorun: Chrome Profilleri/Default/History: candidate changed since scan` (İngilizce, yönlendirmesiz) görünür. Değişmeyen dosyalar sessizce taşınır. Taramadan önce uyarı yok; onayda tek, resmî olmayan cümle var: "Tarayıcıyı kapatman önerilir." Rozetin ipucu/açıklaması da yok.
- Kanıt: `scanner/browser.rs:336,392`; `tests/parity_browser_scan.rs:143-166` (kilit `chmod 000` ile simüle edilir); `scanner/mod.rs:411-415`; `app.js:2372,2386,2455,2494-2496`; `index.html:1567`. Spec "ekran bilgi kutusu tarayıcıları kapatmayı önerir" (`...-design.md:56-58`) ve feature-map "açık tarayıcının dosyaları kilitli işaretlenir" (`docs/feature-map.md:41`) uygulanmamış.
- Etiket: Kapsam içi

**P05-E2 · Yüksek · Safari verisi okunamazsa sessiz "0 B"; tarama sorunları gösterilmiyor.**
- Bulgu: `open_root_ctx` NotFound dâhil her hatada `None` döner; `scan_safari` hiçbir giriş eklemez ve `issues` boş kalır (yalnız ev klasörü açılamazsa dolar). Arayüz `res.data.issues` alanını hiç okumaz. `scan_browser` K9 kapısında değil (kapı yalnız `get_trash_size`, `empty_trash`, `clean_system_root`); AGENTS K9 "eksik izin → `#permissionModal`" der. Safari kartı "0 B" gösterir; nedeni (Safari yok / izin yok) söylenmez.
- Kanıt: `scanner/browser.rs:112-122,154-158`; `app.js:2413`; `permission-logic.js:23`. (macOS'un `~/Library/Safari` için Tam Disk Erişimi isteme bilgisi §6'da.)
- Etiket: Kapsam içi

**P05-E3 · Yüksek · Tarayıcı dosya yolları gerçek kurulumla doğrulanmamış.**
- Bulgu: Kod Chrome önbelleğini `Application Support/Google/Chrome/<profil>/Cache/Cache_Data` ve `Code Cache` altında, çerezi `<profil>/Cookies` olarak, Safari çerezini `~/Library/Safari/Cookies.binarycookies` olarak arar. Hızlı Temizlik `Caches/Google/Chrome`'u "tarayıcı ekranına ait" diye dışlar. Testler aynı yolları kendisi kurar, spec de aynı varsayımı yazar: kod ve test birbirini doğruluyor, gerçek Mac'e karşı kanıt yok. Yollar gerçek düzenle eşleşmiyorsa Chrome önbelleği/çerezi ve Safari çerezi hiçbir ekranda bulunmaz.
- Kanıt: `scanner/browser.rs:181,214,229`; `roots.rs:52`; `tests/parity_browser_scan.rs:34-54,66-72`; `...-design.md:41-48`. Kontrol komutu §6'da.
- Etiket: Kapsam içi

**P05-E4 · Yüksek · Kart etiketleri dosyalarla uyuşmuyor.**
- Bulgu: Aynı `History` kategorisi filtrede ve onayda "Geçmiş", kartlarda ise Safari "Tarama Geçmişi", Chrome "İndirme Geçmişi", Firefox "Form & Arama Kayıtları". Taşınan dosyalar `History.db` / `History` / `places.sqlite`: Chrome'da tüm geçmiş dosyası, Firefox'ta ziyaret geçmişi dosyası; "form kayıtları" veya "yalnız indirme" değil.
- Bulgu (çerez/önbellek): Safari "İzleme Çerezleri" ama tüm çerez dosyası gider; Chrome "Web Depolama & Çerezler" yalnız `Cookies` dosyasıdır; Firefox "Başlangıç Önbelleği ve Betikler" `cache2`'dir. Elif ne sildiğini etiketten anlayamaz (Görev 1, 2, 9).
- Kanıt: `index.html:1543,1573,1583,1616,1626,1649,1669`; `app.js:2446,2459`; `scanner/browser.rs:181,214,246,270`.
- Etiket: Kapsam içi

**P05-E5 · Yüksek · "Parola/otomatik doldurma/indirme geçmişine dokunulmaz" güvencesi ne görünür ne arka uçta zorunlu.**
- Bulgu: Autofill dosyaları (Chrome `Login Data`, `Web Data`; Firefox `logins.json`, `key4.db`; Safari `Form Values`) taranır, DTO'ya "Autofill" olarak girer, kart toplamına ve özet satırına dâhil edilir ama satırı yoktur; kart toplamı görünür satırların toplamı değildir. Arayüzün hiçbir yerinde "parola, otomatik doldurma, kredi kartı silinmez" yazmaz.
- Bulgu (arka uç): güvence yalnız kutuların yokluğuna dayanır. `clean_browser` seçimi yalnız (tarayıcı, profil, kategori, yol) ile eşler, kategori allowlist'i yoktur; `Autofill`, `BrowserCookies` olarak eşlenir. "Autofill gönderilirse reddedilir" diyen test yok. CSP ve `script-src 'self'` nedeniyle sayfa dışından tetiklenme yolu görülmedi; savunma derinliği eksik.
- Kanıt: `scanner/browser.rs:58,183,216-217,248-249`; `tauri_commands/browser.rs:69,134-146`; `app.js:2363-2367,2396,2427-2434`; `Autofill` testlerde yalnız `parity_browser_scan.rs:111`; UI'da parola/şifre/otomatik doldurma aramaları boş.
- Etiket: Kapsam içi

**P05-E6 · Yüksek · Çerez koruması: site istisnası yok, `protectedCookieDomains` ölü tercih, uyarı metni anlamsız.**
- Bulgu: Tercih saklanır ve DTO'da gider ama Ayarlar'da düzenleyecek alan yoktur; hiçbir temizlik yolu listeyi uygulamaz; `domain_is_protected` ölü koddur. Onay uyarısı "koruma listeniz ${N} etki alanı varsa bu işlemde uygulanamaz"; N her zaman 0 olduğundan "koruma listeniz 0 etki alanı varsa…" okunur. Kutu kimlikleri `protect*Cookies` "koruma" der, kutu aslında "temizle"dir.
- Kanıt: `prefs.rs:25,44,69-74`; `persistence.rs:37`; `app.js:2444-2446,4555`; `tools/ui-preview-stub.js:244`; `scanner/browser.rs:5,136`; `index.html:1572,1615,1658`; `docs/feature-map.md:89` (site bazlı koruma bilinçli kapsam dışı).
- Etiket: Site istisnası: PLANLI (alt proje 3) · Ölü tercih/yanıltıcı uyarı: Kapsam içi

**P05-E7 · Yüksek · "Son Temizlik Günlüğü" en eski 15 kaydı gösteriyor.**
- Bulgu: Kayıtlar eskiden yeniye eklenir, `get_statistics_at` sırayı korur, arayüz sıralamadan `slice(0, 15)` alır. 15'ten fazla kayıttan sonra en yeni temizlikler tabloda hiç görünmez; başlık "Son" yanıltır. Durum sütunu koşulsuz "Başarılı"dır (başarısızlıklar zaten yazılmaz). Sıralamayı sınayan test yok.
- Kanıt: `persistence.rs:313`; `tests/e2e_durability.rs:84-88` (`history[0]` ilk işlem); `quick.rs:426-435`; `app.js:4297,4306` (`sort/reverse` yok).
- Not: Tabloyu çalıştırarak görmedim; kod okumasıyla kesin.
- Etiket: Kapsam içi

**P05-E8 · Yüksek · Denetim günlüğü işlevi yok; mevcut kayıt "ne silindi"yi cevaplamıyor.**
- Bulgu: `HistoryEntry` yalnız tür, bayt, zaman, kategori, biçim saklar: ad/yol/adet yok (gizlilik için bilinçli, denetim için yetersiz). `disposal` (Çöp/Kalıcı/Güvenli) diskte tutulur ama DTO'ya girmez, tabloda yoktur: Elif "bu belge güvenli silindi mi" sorusunu ekrandan cevaplayamaz.
- Bulgu (kayıt kalitesi): Tarayıcı temizliği "Hızlı Temizlik", Disk Haritası "Seçilen Klasör/Diğer" olarak yazılır; Çöp boşaltma kaydedilmez. `operations` her DOSYA için artar ama KPI "Oturum" der.
- Bulgu (gizlilik gerilimi): kayıt `keep_local_statistics` kapalıyken hiç yazılmaz; denetim ve gizlilik aynı anahtara bağlı.
- Kanıt: `persistence.rs:137-146,295,311`; `quick.rs:87-93`; `browser.rs:169`; `disk_map.rs:488-494`; `system.rs:96-98`; `index.html:2456`; `app.js:4218`.
- Etiket: Kapsam içi

**P05-E9 · Yüksek · Yerel kaydı silme yolu yok; saklama yeri arayüzde yazmıyor; onay kutusu etiketi eylemi anlatmıyor.**
- Bulgu: Silme komutu yok: kapatmak yalnızca yeni yazmayı durdurur, eski `statistics.toml` kalır ve İstatistikler/Genel Bakış'ta görünmeye devam eder. `~/Library/Application Support/MacCare` yolu yalnız README'de; arayüzde `Application Support` geçmez. Etiket "İstatistikleri yalnızca yerel diskte sakla" kapatınca kaydın TAMAMEN duracağını söylemez (işaretli = varsayılan). Ayar "Ayarları Kaydet"e basılana kadar uygulanmaz.
- Kanıt: `main.rs:32-70` (komut listesi); `persistence.rs` (yalnız geçici dosya kaldırma, `:394`); `quick.rs:419-441`; `README.md:120`; `index.html:2618`; `app.js:4543`.
- Etiket: Kapsam içi

**P05-E10 · Yüksek · Tek hassas dosya için doğrudan "dosya seç → güvenli sil" yolu yok.**
- Bulgu: Seçim yolu Disk Haritası'dır; `pick_folder` yalnız klasör seçtirir. Her dizinde yalnız en büyük 200 dosya ayrı listelenir, kalanı "… diğer N dosya" özet düğümüne katlanır ve seçilemez ("tek tek seçilemez", kullanıcıya ne yapacağı söylenmez); ad arama/süzme yok. 200'den fazla dosyalı bir Belgeler/İndirilenler klasöründe küçük bir hasta PDF'i seçilemez; Elif doğru alt klasörü kendisi bulup seçmek zorunda. Diğer ekranlar (Çift Dosyalar, Fotoğraflar, Derin Analiz) yalnız kendi kapsamlarını sunar.
- Kanıt: `diskmap.js:27,489,745-752`; `scanner/disk_map.rs:25,81-109`; `disk_map.rs` (komut) `:473-476`.
- Etiket: Kapsam içi

**P05-E11 · Yüksek · İz kayıtları (Son kullanılanlar, Finder, Spotlight, Quick Look) için kök/özellik yok.**
- Bulgu: Hızlı Temizlik kökleri `Caches`, `Logs`, Xcode/Simülatör; tarayıcı kökleri yalnız Safari/Chrome/Firefox. Arayüzde Spotlight, Quick Look, "son kullanılan" ya da Finder izleri geçen metin/öğe yok.
- Kanıt: `scanner/roots.rs:74-82,112-136`; `ui/index.html` taraması.
- Etiket: PLANLI (alt proje 4; Finder öğeleri için alt proje 8)

### Orta

**P05-E12 · Orta · Güvenli silme notu eksik.**
- Bulgu: `SECURE_DELETE_NOTE` yalnız SSD/APFS blokları, APFS klonları, seyrek/sıkıştırılmış/çok bağlantılı dosyalar ve FileVault'u söyler. Time Machine/yerel anlık görüntü kopyaları, iCloud/bulut kopyaları, Spotlight/Quick Look/son kullanılanlar izleri sayılmaz; FileVault'un açık olup olmadığı denetlenmez, yalnız tavsiye edilir. Bir hekim "güvenli silindi"yi belge yok oldu diye okur.
- Kanıt: `app.js:968,1159,1176`; `eraser.rs:141-163`.
- Etiket: Kapsam içi

**P05-E13 · Orta · Çöp Sepeti modu tarayıcı verisi için gizlilik ipucu vermiyor.**
- Bulgu: Varsayılan biçim Çöp Sepeti'dir; onay metni "Öğeler Çöp Sepeti'nden geri alınabilir." der. Taşınan `History`/`Cookies` dosyaları `~/.Trash/maccare-<n>-<n>-<ad>` olarak düz dosya kalır; Çöp'ü boşaltmak ayrı adımdır ve başka ekrandadır (Hızlı Temizlik). Tarayıcı ekranında "gizlilik için Güvenli sil seçin / Çöp'ü boşaltın" yönlendirmesi yok. Ayarlar'daki "Varsayılan silme biçimi" ile Güvenli sil ön seçili yapılabilir ama bu keşfedilmeye bağlı.
- Kanıt: `persistence.rs:56`; `app.js:966`; `cleanup.rs:199`; `index.html:2625-2631`.
- Etiket: Kapsam içi

**P05-E14 · Orta · Tarayıcı kapsamı dar; SQLite yan dosyaları ve oturum izleri alınmıyor.**
- Bulgu: Chrome yalnız `History`, `Cookies`, `Login Data`, `Web Data` ve iki önbellek klasörü; Firefox 4 dosya + `cache2`; Safari 3 dosya + önbellek. `-wal/-shm/-journal` yan dosyaları, `Top Sites`, `Favicons`, `Sessions`, `Local Storage`, `IndexedDB` gibi izler listelenmez ve taşınmaz. "Geçmiş temizlendi" mesajı bu yüzden tam değildir; bu dosyaların içeriği §6'da doğrulanmadı.
- Kanıt: `scanner/browser.rs:180-205,213-238,245-273`.
- Etiket: PLANLI (alt proje 3)

**P05-E15 · Orta · `scan_browser` ve `clean_browser` senkron komut.**
- Bulgu: İkisi `#[tauri::command] pub fn`; benzer `scan_duplicates`, `clean_photos`, `trash_disk_map_items`, `empty_trash` `(async)`, `perform_quick_clean` `async fn`. Tauri belgesine göre `async` olmayan komut ana iş parçacığında çalışır. Güvenli silme binlerce önbellek dosyasının üzerine yazar ve `F_FULLFSYNC` bekler; pencerenin donup donmadığı ölçülmedi. `get_trash_size` de senkron.
- Kanıt: `tauri_commands/browser.rs:195,202`; `system.rs:219`; `eraser.rs:329-340`.
- Etiket: Kapsam içi

**P05-E16 · Orta · "Ağa bağlanmaz" güvencesi yalnız sabit metin; doğrulama yolu ve bazı bağlam eksik.**
- Bulgu (temiz): CSP `connect-src 'self' ipc:`; yetki yalnız `start-dragging`/`allow-version`; arayüzde ağ çağrısı yok; Rust'ta `std::net` yok; yazı tipleri yerel.
- Bulgu (a): rozetin açıklaması `title` özniteliğinde ve öğe `pointer-events-none`: fareyle görünmez, klavye/ekran okuyucuya ulaşmaz.
- Bulgu (b): Ayarlar'daki "Ağ erişimi / telemetri: Yok" sabit etikettir, hiçbir durum okumaz.
- Bulgu (c): "nasıl doğrularım" (ağ izleme aracı, kod imzası, bağımlılık listesi) hiçbir yerde yok.
- Bulgu (d): `Cargo.lock` `tauri` → `reqwest`/`hyper` bağımlılığını içerir; uygulama kodu çağırmıyor ama ikilide bulunur.
- Bulgu (e): depoda sandbox/entitlement tanımı yok, paket ad-hoc imzalı; işletim sistemi "ağ yok"u zorlamaz.
- Bulgu (f): CSP'de `base-uri`/`form-action`/`object-src` yok (bugün form/`<base>` kullanılmıyor).
- Kanıt: `tauri.conf.json:33`; `capabilities/default.json`; `index.html:883,2622-2623`; `Cargo.lock:4240,5097`; `tools/build-app.sh:77-78`.
- Etiket: Kapsam içi

**P05-E17 · Orta · Türkçe arayüzde İngilizce ham hata metinleri.**
- Bulgu: Yeniden doğrulama ve taşıma hataları ("candidate changed since scan", "device changed during scan", "scan root changed since scan") ve OS metinleri olduğu gibi gösterilir. Kullanıcı neden ve çözüm göremez (E1 ile birleşir).
- Kanıt: `scanner/mod.rs:356,368,387,406,415`; `tauri_commands/browser.rs:161`; `app.js:2494-2496`.
- Etiket: Kapsam içi

**P05-E18 · Orta · Çöp'ü güvenli boşaltmada küçük boşluklar.**
- Bulgu: Varsayılan biçim Çöp olduğundan, Çöp filtrelenince menünün ilk seçeneği "Kalıcı sil" olur, "Güvenli sil" ikincidir (bilinçli ama gizlilik odaklı kullanıcı için dikkat ister). Büyük Çöp'te ilerleme ve iptal yok (tek çağrı). Onay penceresi içerik/sayı göstermez (FDA nedeniyle listelenemez; boyut ayrı "Boyutu Ölç" düğmesiyle). Sonuç yalnız ilk sorunu söyler. İşlem günlüğe yazılmaz. Harici disklerin Çöp'ü ayrı, parola isteyen akıştadır.
- Kanıt: `app.js:976-981,2012-2044`; `system.rs:96-98,115-129`.
- Etiket: Kapsam içi

**P05-E19 · Orta · Paylaşımlı klinik Mac'te vardiya sonu/oturum kapanışı otomatik temizlik yok.**
- Bulgu: Elif her kullanıcıda temizliği elle yapmak zorunda. AGENTS "tarama yalnız kullanıcı başlatır" der ve feature-map zamanlanmış temizliği kapsam dışı sayar. Böyle bir özellik AGENTS Safety kuralını ("Never start a scan when the app opens…") değiştirmeyi gerektirir.
- Kanıt: `docs/feature-map.md:84-85`.
- Etiket: PLANLI (alt proje 2)

### Düşük

**P05-E20 · Düşük · Metin ve birim tutarsızlıkları.**
- Bulgu (a): kategori etiketinin yanındaki "(N)" birimsizdir; kart rozeti ve özet "dosya", görev "öğe" der; History/Cookies için 1 "dosya" binlerce kayıttır.
- Bulgu (b): "Kazanılan Alan: Çöp Sepeti'ne taşınan alan" Çöp boşaltılana kadar serbest alan değildir; kalıcı/güvenli silmede de aynı metin görünür.
- Bulgu (c): "Tarayıcıyı kapatman önerilir." diğer metinlerdeki resmî "siz" tonundan sapar.
- Bulgu (d): Önbellek/Geçmiş kutuları HTML'de `checked` gelir; spec "tümü varsayılan kapalı" der. Onay penceresi yine ayrıdır, ama spec uyuşmazlığıdır.
- Kanıt: `app.js:2376,2380,2396,2455`; `index.html:1562,1582,1605,1625,1648,1668,2447`; `...-design.md:51-52`.
- Etiket: Kapsam içi

## 4. Geliştirme önerileri

**P05-G1 · Çalışan tarayıcıyı algıla ve anlaşılır hata ver** · Fayda: Yüksek · Efor: S–M
- Salt okunur süreç denetimi (`sysinfo` zaten bağımlılık); taramadan önce ve onayda "X açık; kapatın" bandı; "KİLİTLİ" için `title`/açıklama; `candidate changed` hatasını Türkçe ve yönlendirmeli çevir.
- Dosyalar: `src/tauri_commands/browser.rs`, `ui/app.js`, `ui/index.html`
- Güvenlik notu: süreç sonlandırma yok (spec ile uyumlu); yalnız okuma. · İlgili: E1, E17

**P05-G2 · Kart etiketlerini dosyalara göre düzelt** · Fayda: Yüksek · Efor: S
- Doğrulanmış adlar ("Tarama + indirme geçmişi (tek dosya)", Firefox için geçmiş/yer imi veritabanı notu); Safari "İzleme Çerezleri" → "Tüm çerezler (oturumlar kapanır)"; kutu kimliklerinden `protect*` kaldır.
- Dosyalar: `ui/index.html`, `tests/ui_contract.rs`
- Güvenlik notu: yok. · İlgili: E4, E6

**P05-G3 · "Dokunulmaz" güvencesini görünür ve zorunlu kıl** · Fayda: Yüksek · Efor: S
- "Parola, otomatik doldurma ve kredi kartı kayıtlarına MacCare dokunmaz" notu; Autofill'i kart toplamından çıkar veya ayrı "dokunulmaz" satırı yap; `clean_browser`'da `Autofill` reddi + test.
- Dosyalar: `ui/index.html`, `ui/app.js`, `src/tauri_commands/browser.rs`, `tests/parity_commands.rs`
- Güvenlik notu: AGENTS "yalnız seçilen öğeler" kuralını güçlendirir. · İlgili: E5

**P05-G4 · Safari izin eksikliğini göster** · Fayda: Yüksek · Efor: M
- `open_root_ctx`'te `PermissionDenied`'ı ayır, `issues`'a "Safari için Tam Disk Erişimi gerekir" yaz, arayüzde `issues`'ı göster ve K9 `#permissionModal` ile bağla.
- Dosyalar: `src/scanner/browser.rs`, `src/tauri_commands/browser.rs`, `ui/app.js`, `ui/permission-logic.js`, `tests/ui_contract.rs`
- Güvenlik notu: K9 ile uyumlu; izin yine uygulamadan verilmez. · İlgili: E2

**P05-G5 · Yolları gerçek Mac'te doğrula ve düzelt** · Fayda: Yüksek · Efor: S–M
- §6 komutlarıyla doğrula; gerekirse Chrome `Network/Cookies`, `Caches/Google/Chrome/<profil>`, Safari kapsayıcı çerez yolunu ekle; Hızlı Temizlik dışlama listesini buna göre eşle.
- Dosyalar: `src/scanner/browser.rs`, `src/scanner/roots.rs`, `tests/parity_browser_scan.rs`
- Güvenlik notu: sabit kök listesi AGENTS kuralı içinde kalır. · İlgili: E3, E14

**P05-G6 · SQLite yan dosyalarını grup olarak temizle** · Fayda: Orta · Efor: M
- `-wal/-shm/-journal` dosyalarını ana dosyayla birlikte listele ve taşı/sil.
- Dosyalar: `src/scanner/browser.rs`, `src/tauri_commands/browser.rs`
- Güvenlik notu: aynı kimlik doğrulamalı hat; ek dosyalar da `revalidate` ister. · İlgili: E14, E1

**P05-G7 · Günlüğü düzelt** · Fayda: Yüksek · Efor: S
- Yeniden eskiye sırala; "Biçim" sütunu için `disposal`'ı DTO'ya ekle; işlem türünü doğru yaz (Tarayıcı, Disk Haritası, Çöp boşaltma); "Oturum" yerine "Öğe" yaz.
- Dosyalar: `src/tauri_commands/quick.rs`, `src/tauri_commands/browser.rs`, `src/tauri_commands/system.rs`, `ui/app.js`, `ui/index.html`
- Güvenlik notu: `keep_local_statistics` kapalıyken yazmama kuralı korunur. · İlgili: E7, E8, E20

**P05-G8 · İsteğe bağlı denetim günlüğü** · Fayda: Yüksek · Efor: M
- İşlem, biçim, adet, bayt, kök klasör (dosya adı yok), başarısızlık sayısı; CSV dışa aktarım; ayrı onay kutusu.
- Dosyalar: `src/persistence.rs`, `src/tauri_commands/*`, `ui/index.html`, `ui/app.js`
- Güvenlik notu: `~/Library/Application Support/MacCare` altında kalır; "yerel istatistik gizlilik tercihine uy" kuralıyla çakışmaması için AYRI bir tercih gerekir (ürün kararı). · İlgili: E8

**P05-G9 · "Gizlilik ve Veri" kartı** · Fayda: Yüksek · Efor: S–M
- Depo yolu, "Finder'da göster" (`open_in_finder` var), onaylı "Kayıtları sil"; etiket "İstatistik kaydı tut (kapalıysa yeni kayıt yazılmaz)".
- Dosyalar: `ui/index.html`, `ui/app.js`, `src/persistence.rs`, `src/tauri_commands/prefs.rs`, `src/main.rs`
- Güvenlik notu: silme yetenek-göreli (`directory.remove_file`) olmalı; yalnız MacCare deposu. · İlgili: E9

**P05-G10 · Tek dosya seç ve sil** · Fayda: Yüksek · Efor: M
- "Dosya seç ve sil" (`rfd` zaten bağımlılık) ya da Disk Haritası'nda ad arama + özet satırı için "klasöre gir" ipucu; tek dosya için üst klasörü kök olarak aç.
- Dosyalar: `src/tauri_commands/folders.rs` veya `disk_map.rs`, `ui/diskmap.js`, `ui/index.html`
- Güvenlik notu: aynı doğrulamalı silme hattı ve `Scope` koruması. · İlgili: E10

**P05-G11 · Güvenli silme notunu tamamla** · Fayda: Orta · Efor: S
- Time Machine/anlık görüntü, bulut kopyaları, Spotlight/Quick Look izlerini ekle; FileVault durumunu salt okunur göster (ör. `fdesetup status`).
- Dosyalar: `ui/app.js`, `src/tauri_commands/system.rs`
- Güvenlik notu: yok. · İlgili: E12

**P05-G12 · Tarayıcı onayında Çöp modu için gizlilik ipucu** · Fayda: Orta · Efor: S
- "Geçmiş/çerez dosyası Çöp'te kalır; gizlilik için Güvenli sil seçin veya Çöp'ü boşaltın" ipucu ve Hızlı Temizlik'teki Çöp kartına bağlantı.
- Dosyalar: `ui/app.js`
- Güvenlik notu: biçim yine kullanıcı seçimi. · İlgili: E13

**P05-G13 · Ölü çerez koruma tercihini temizle; istisna için seçenek** · Fayda: Yüksek (istisna) · Efor: S (metin) / L (istisna)
- Yanıltıcı uyarıyı kaldır ya da tercihi gerçekten kullan; site bazlı istisna için tarayıcı kapalıyken SQLite satır silme (yedekli).
- Dosyalar: `ui/app.js`, `src/scanner/browser.rs`, yeni SQLite bağımlılığı
- Güvenlik notu: yeni bir SQLite yazma yeteneği ve bağımlılık gerektirir; "dosya taşıma" modelinden ayrılır, AGENTS kapsamı için ürün kararı. · İlgili: E6

**P05-G14 · İz kayıtları kökleri** · Fayda: Yüksek · Efor: M–L
- Salt okunur keşif + onaylı silme: son kullanılanlar listeleri, Quick Look/Spotlight önbellekleri.
- Dosyalar: `src/scanner/roots.rs`, `src/scanner/mod.rs`, `src/tauri_commands/quick.rs`, `ui/*`
- Güvenlik notu: AGENTS "ev klasörü altında sabit liste" ile uyumlu; `com.apple.*` yasağı bu kökler için yeniden değerlendirilmeli → AGENTS kuralını değiştirmeyi gerektirebilir. · İlgili: E11

**P05-G15 · Komutları `async` yap** · Fayda: Orta · Efor: S
- `scan_browser`/`clean_browser`/`get_trash_size` için `#[tauri::command(async)]`.
- Dosyalar: `src/tauri_commands/browser.rs`, `src/tauri_commands/system.rs`
- Güvenlik notu: yok. · İlgili: E15

**P05-G16 · Gizlilik paneli ve CSP sıkılaştırma** · Fayda: Orta · Efor: S–M
- Ağ yok güvencesi + nasıl doğrulanır (ağ izleme aracı, `codesign -d --entitlements`, bağımlılık listesi); rozet `title`'ını erişilebilir yap; CSP'ye `base-uri 'none'; form-action 'none'; object-src 'none'`; `src` içinde ağ API'si olmadığını bekleyen bir test.
- Dosyalar: `ui/index.html`, `tauri.conf.json`, `tests/ui_contract.rs`
- Güvenlik notu: ağ API'si eklememe kuralını korur. · İlgili: E16

**P05-G17 · Çöp boşaltmada ilerleme ve iptal** · Fayda: Orta · Efor: M
- İlerleme + iptal; tüm sorunları göster; işlemi günlüğe yaz.
- Dosyalar: `src/tauri_commands/system.rs`, `ui/app.js`
- Güvenlik notu: "Empty Trash yalnız Boşalt + onay" kuralı korunur. · İlgili: E18

**P05-G18 · Vardiya sonu hatırlatma/planlı temizlik** · Fayda: Orta · Efor: L
- Bildirim ya da planlı temizlik.
- Dosyalar: yeni modül
- Güvenlik notu: AGENTS "tarama yalnız kullanıcı başlatır" kuralını değiştirmeyi gerektirir. · İlgili: E19

## 5. Kod/çalışma zamanı riskleri

- **Yanıltıcı kayıt (kodla kanıtlı):** İstatistikler tablosu "Son" başlığıyla en eski 15 kaydı gösterir (E7). Denetim amacıyla bakan biri son işlemlerini göremez.
- **Yanıltıcı beyan (kodla kanıtlı):** Chrome kutusu "İndirme Geçmişi", Firefox kutusu "Form & Arama Kayıtları" der; taşınan dosyalar bütün geçmiş dosyalarıdır (E4). Safari "İzleme Çerezleri" tüm çerezleri kapsar (E4, E6).
- **Savunma derinliği eksik:** `clean_browser` kategori allowlist'i yok; `Autofill` (parola/kredi kartı veritabanları) arka uçta seçilebilir durumdadır (E5). Sayfa dışından tetiklenme yolu görülmedi; güvence yalnız arayüz seçimine dayanır.
- **Açık tarayıcı:** Süreç denetimi yok, hata metni İngilizce (E1, E17). Dosya taşınırken tarayıcının açık tutamaçlarının sonucu §6'da doğrulanmadı.
- **Gizlilik izi:** Çöp modunda `History`/`Cookies` düz dosya olarak `~/.Trash`'te kalır (E13); güvenli silme `-wal/-shm/-journal` yan dosyalarına dokunmaz (E14).
- **Ana iş parçacığı:** `scan_browser`/`clean_browser`/`get_trash_size` senkron (E15); güvenli silmede pencere donması ölçülmedi.
- **İstatistik deposu büyümesi:** Her dosya ayrı kayıt olarak eklenir ve her işlemde tüm `statistics.toml` okunup yeniden yazılır (`persistence.rs:283-322`); budama yok. Binlerce önbellek dosyası temizlendiğinde dosya şişer. Veri kaybı riski yok, performans/okunabilirlik riski var.
- **Veri kaybı/güvenlik açığı bulgusu yok:** Parola/form veritabanlarına arayüzden gönderim yolu bulunmadı (`app.js:2427-2434`); sembolik bağ, aygıt geçişi ve kimlik doğrulaması `scanner/mod.rs:400-418`, `eraser.rs:34-52` ile korunuyor.
- **Bilgi (bulgu değil):** Fotoğraf küçük resimleri için `asset:` kapsamı `$HOME/Documents/**` dâhil dört klasörü okur (`tauri.conf.json:36-41`); yalnız salt okunur ve CSP `connect-src` ile dışarı çıkarılamaz.

## 6. Doğrulanmadı / ölçülemedi

1. **Gerçek pencere ve çalışma zamanı.** Hiçbir ekran görüntülenmedi, uygulama çalıştırılmadı; tüm arayüz iddiaları kod okumasıdır. Onay penceresinin küçük pencerede taşması için ayrıca bakıldı: `#modalCard { max-height:100%; overflow-y:auto }` var (`index.html:634`), bulgu yok.
2. **Chrome ve Safari gerçek düzeni (E3).** Chrome'un HTTP önbelleğini macOS'ta `~/Library/Caches/Google/Chrome/<profil>/Cache/Cache_Data` altında, çerezlerini Chrome 96+ sürümlerinde `<profil>/Network/Cookies` altında, Safari çerezlerini `~/Library/Cookies` veya `~/Library/Containers/com.apple.Safari/Data/Library/Cookies` altında tuttuğu bilgisi dış platform bilgisidir; bu makinedeki gerçek profillere bakılmadı (kural gereği). Kod bunlardan hiçbirini aramıyor. Maintainer kontrolü: gerçek Mac'te `ls "$HOME/Library/Caches/Google/Chrome/Default"` ile `ls "$HOME/Library/Application Support/Google/Chrome/Default"` karşılaştırması.
3. **Safari + Tam Disk Erişimi (E2).** `~/Library/Safari` içeriğinin Tam Disk Erişimi olmadan açılamadığı platform bilgisidir; kodun bu hatayı sessizce yuttuğu ise kanıtlıdır.
4. **Açık tarayıcı davranışı (E1).** macOS'ta çalışan tarayıcının dosyalarının okuma amaçlı açılabildiği ve `rename` ile taşınabildiği, SQLite'ın tarama–onay arasında dosya boyutunu/mtime'ını değiştirip yeniden doğrulamayı düşürdüğü, taşınan dosyaya açık tutamaçla yazmanın sürdüğü ve eksik yan dosyaların (`-wal`) bir sonraki açılışta ne yaptığı çalıştırılarak görülmedi.
5. **Firefox `places.sqlite` içeriği.** Yer imlerinin de bu dosyada olduğu ve Firefox'un eksik dosyada yedekten geri yüklediği bilgisi doğrulanmadı; doğruysa "Geçmiş" temizliği yer imlerini de etkiler (E4, E14).
6. **Finder "Geri Koy".** `SystemTrash` kendi `rename` yolunu kullanır (`cleanup.rs:199`); taşınan öğede Finder'ın "Geri Koy" seçeneğinin görünüp görünmediği ölçülmedi. Arayüz "Çöp Sepeti'nden geri alınabilir" der (`app.js:966`).
7. **Ana iş parçacığı bloklama süresi (E15).** Tauri belgesindeki senkron komut davranışı esas alındı; gerçek donma ölçülmedi.
8. **Ağ.** Statik inceleme: arayüz, `std::net` ve yetkiler temiz; `tauri` → `reqwest` bağımlılığının çalışma zamanında kullanılıp kullanılmadığı ve gerçek ağ trafiği (ağ izleme) ölçülmedi; sandbox'sızlığın fiilî sonucu da ölçülmedi.
9. **Chrome/Safari/Firefox'un yan ve iz dosyalarının içeriği (E14).** `Top Sites`, `Favicons`, `Sessions`, yerel depolama gibi dosyaların URL içerdiği bilgisi profil incelenmeden varsayıldı.
10. **Güvenli silmenin disk üzerindeki etkisi.** Sıfır yazmanın SSD/APFS'te blokları gerçekten yok edip etmediği ölçülemez; arayüz de bunu söylüyor (doğru).

## 7. En önemli 3 şey

1. "Hangi dosyaya dokunduğunuzu bana etiketten söyleyemiyorsunuz: Chrome'da 'İndirme Geçmişi', Firefox'ta 'Form & Arama Kayıtları' yazıyor ama aslında tüm geçmiş dosyası gidiyor, parolalara dokunmadığınıza dair tek cümle yok, çerez 'korumam' ise bir liste olarak var ama hiçbir işe yaramıyor." → P05-E4, E5, E6 · P05-G2, G3, G13
2. "Temizlik kaydınız 'Son Temizlik Günlüğü' diyor ama bana en eski 15 satırı gösteriyor, silme biçimini ve ne silindiğini hiç yazmıyor, kaydı kapatsam bile eskisini silemiyorum ve nerede durduğunu söylemiyorsunuz." → P05-E7, E8, E9 · P05-G7, G8, G9
3. "Tarayıcı açıkken temizlerseniz ne olduğunu söylemiyorsunuz (İngilizce 'candidate changed since scan' görüyorum), Safari'yi okuyamazsanız sessizce '0 B' diyorsunuz ve yolların gerçek tarayıcılarla eşleştiğini hiçbir yerde kanıtlamıyorsunuz; tek bir hasta belgesini güvenle silmek için de klasör taramak zorundayım." → P05-E1, E2, E3, E10 · P05-G1, G4, G5, G10
