# Ayşe Hanım — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Ayşe Hanım: 64 yaşında emekli öğretmen, 2019 MacBook Air, 128 GB disk dolu, "yanlış bir şey silerim" korkusu var, büyük yazı ister, İngilizce bilmez.
Beklentisi: tek düğmeyle güvenli temizlik, ne olduğunu sade dille okumak, yanlışı geri alabilmek, sonuca güvenmek.

İzlenen zincirler (salt okunur; uygulama açılmadı, derleme/test çalıştırılmadı):
- `ui/index.html`: Genel Bakış, Hızlı Temizlik, İstatistikler, Ayarlar ve üç pencere (onay, izin, kalıntı).
- `ui/app.js`: açılış 1340–1372, tarama akışı 163–230, onay penceresi 1138–1247, izin penceresi 1009–1125, Genel Bakış 1658–1835, Hızlı Temizlik 1879–2262, İstatistik 4188–4346, Ayarlar 4411–4577.
- `src/tauri_commands/{quick,system,prefs}.rs`, `src/scanner/{mod,roots,trash_probe}.rs`, `src/cleanup.rs`, `src/persistence.rs`, `tauri.conf.json`, `capabilities/default.json`, `ui/tw.config.js`, `ui/permission-logic.js`.

Doğru çalışanlar (kodla doğrulandı):
- Açılışta hiçbir tarama komutu çağrılmaz; yalnız tercih, istatistik ve donanım okunur (app.js:1340–1372).
- Onay penceresinde ilk odak "Vazgeç"te, varsayılan biçim Çöp Sepeti'dir (app.js:1205; persistence.rs:56).
- Kişisel kategoriler ön seçili değildir ve "Tümünü seç"e girmez (app.js:1662–1665, 1733–1736).
- Seçilmeyen kategoriler arka uçta korunur (quick.rs:352–367).
- Tercihler atomik yazılır; eksik alan `serde(default)` ile varsayılana düşer (persistence.rs:25–26, 366–399).
- Ağ yok (CSP `connect-src 'self' ipc:`, tauri.conf.json:33); arka planda zamanlayıcı ya da silme iş parçacığı yok (src/main.rs; tek zamanlayıcı salt okunur donanım yoklaması, app.js:1600).

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | İlk açılışta ne işe yaradığını ve neye dokunmayacağını anlamak | 🟡 Kısmi | Açılışta tarama yok ✅ (app.js:1340–1372). İlk ekran: balon "Custy Robot Bildirimi" (index.html:915–916), "Mac'iniz güvende, optimize edilmiş ve hafif tutuluyor." (921–922), iki düğme + iki onay kutusu (927–943). "Silme biçimini onay penceresinde seçersin" güvencesi yalnız tarama SONRASI görünür (960). Yardım/ilk açılış metni yok (grep: hoş geldin, yardım, nasıl çalışır → eşleşme yok) | Hiçbir şey okumadan "güvende" iddiasını görür; neyi taradığını, neye dokunulmadığını, her şeyin önce sorulacağını bilemez |
| 2 | "Bilgisayarım yavaş" → tek ana eylemle güvenli tarama | 🟡 Kısmi | `#quickScanBtn` mercan ana düğme, "Derin Analiz" beyaz ikincil (index.html:929, 933) → `runOverviewScan` (app.js:1749) → `start_quick_scan` (quick.rs:300). Hızlı Temizlik'te ikinci "Taramayı Başlat" (index.html:1123); kenar çubuğunda 11 öğe (799–864). Disk doluluğu yalnız renk (app.js:1496–1501). İlerleme sahte (app.js:163, 191–194), iptal yok (quick.rs:188) | Tek tıkla tarar ama "yavaşlığı ne giderir" söylenmez; iki giriş ve çok menü kafa karıştırır; uzun taramada takıldı sanır |
| 3 | Sonuçta neyin silineceğini sade dille anlamak | 🟡 Kısmi | Genel Bakış kartı: başlık + ipucu + boyut + "N öğe" (app.js:1658–1664, 1709–1714); kişisel kategoride "Dosyaları gör" (1706–1708). Hızlı Temizlik: kart açıklaması tarama sonrası "N öğe bulundu" ile ezilir (app.js:1942–1943; index.html:1187); "öğe" aslında tek tek DOSYA (scanner/mod.rs:286–298); "Sistem Önbellekleri" kullanıcı klasörüdür (roots.rs:65) | "14.203 öğe" ve "Sistem Önbellekleri" ona bir şey anlatmaz; açıklama karar anında ekranda yok |
| 4 | Yalnız bir kategoriyi seçip öbürlerini korumak | ✅ Tam | Kutular `data-category` (app.js:1711) → `overviewSelectedCategories` (1728) → `perform_quick_clean(categories)` → seçili kategori tüketilir, kalan korunur (quick.rs:352–367); satır tıklaması, "Tümünü seç / Seçimi kaldır" (app.js:1610–1652). Sürtünme: önbellek/günlük/geliştirici varsayılan işaretli (1659–1661, 1937) | Tek kategori için önce diğerlerini kapatması gerekir; işlev doğru çalışır |
| 5 | Onay penceresini okuyup Çöp ile kalıcı silme farkını anlamak; kalıcıyı yanlışlıkla seçmemek | 🟡 Kısmi | `showConfirmModal` (app.js:1138–1210): Çöp varsayılan, odak "Vazgeç" (1205), kalıcıda kırmızı + "geri alınamaz" (1161–1177; index.html:2692). Eksik: açıklama yalnız "Seçili N grup temizlenecek." (app.js:1778, 2204), adet/boyut yok; biçim seçici 10 px büyük harf `<select>` (index.html:2688); "Güvenli sil" (app.js:960) güvenli çağrışımlı ama en yıkıcı; notu APFS/FileVault jargonu (968) | Farkı yalnız dropdown'ı açıp seçince görür; "Güvenli sil"i en güvenli sanabilir; ne kadar gideceğini pencerede göremez |
| 6 | Yanlışlıkla temizlenen dosyayı geri getirmek (Çöp'ten geri alma yönlendirmesi) | ⚠️ Riskli | "Geri alınabilir" güvencesi var (app.js:966; index.html:1423, 1853, 2020, 2082) ama dosyalar tek tek `.Trash/maccare-<pid>-<n>-<ad>` adıyla taşınır (cleanup.rs:197–207); özgün yol saklanmaz (persistence.rs:137–146; quick.rs:88–93); "Çöp'ü Finder'da Aç" yalnız Hızlı Temizlik sonuç bölgesinde (index.html:1159, 1266) ve her şey temizlenince `resetScanFlow` onu gizler (app.js:2245, 224–230); Genel Bakış'ta yol yok; "Geri koy" yönergesi yok (grep) | "Geri alınabilir" der ama Çöp'te yüzlerce anlamsız adlı dosya bulur; klasör yapısı dağılmıştır; uygulamadan Çöp'e gidemeyebilir |
| 7 | Ne kadar yer kazandığını görmek ve sonuca güvenmek | ⚠️ Riskli | Sonuç: balon + 2,4 sn düğme + 4 sn bant (app.js:1826–1829, 305–308). KPI "Kazanılan Alan" = Çöp'e taşınan mantıksal bayt (quick.rs:385; persistence.rs:310–319); Çöp'e taşıma diski boşaltmaz, bunu söyleyen cümle yok (grep: boşaltılınca, yer açılmaz → yok); "Başarılı İşlem/Görev/Oturum" dosya sayısıdır (persistence.rs:311; app.js:1486, 4218); küçük temizlikte "0,0 GB" (1481, 4214); günlük tablosu en ESKİ 15 kaydı gösterir (app.js:4297; persistence.rs:313) | Disk ölçeri aynı kalır, KPI büyür; "1.874 Oturum" okur; günlükte son temizliğini göremez → güven sarsılır |
| 8 | Yazıyı/ekranı büyütmek; pencere küçülünce okunur kalması | ❌ Yok | Ayarlar'da yazı boyutu yok (index.html:2553–2644); zoom komutu/izni yok (grep zoom; capabilities/default.json:6 yalnız start-dragging + app-version); metin ağırlıkla 10–12 px (tw.config.js fontSize; kaynakta `text-label-sm` 154, `text-label-md` 40, `text-body-sm` 113 kez); `md:grid-cols-3` en az 800 px pencerede hep açık (tauri.conf.json:49; index.html:983, 1037…) → içerik ≈512 px'te 3 sütun | Gözlüksüz okuyamaz, büyütemez; dar pencerede sıkışma görsel doğrulanmadı (§6) |
| 9 | İzin penceresi çıkınca ne yapacağını anlamak; "Vazgeç" ile uygulamanın bozulmaması | 🟡 Kısmi | Yalnız `get_trash_size`, `empty_trash` (Tam Disk Erişimi) ve `clean_system_root` (yardımcı) kapıdadır (permission-logic.js:23) → ana akış (tara + Çöp'e taşı) izin istemez ✅. "Vazgeç" → `finish(false)` → komut `null` döner, düğme sıfırlanır, hata yok (app.js:1064–1076; permission-logic.js:38–44) ✅. Yönerge (`hint`) yalnız "İzin ver"e basınca yazılır (app.js:1090–1096); Sistem Ayarları öne geçince okunamaz; hint 12 px | İlk gördüğü ekran "ne yapacağım"ı söylemez; "İzin ver"e basınca MacCare arkada kalır; Vazgeç güvenlidir ama sessizdir |
| 10 | Kapat-aç sonrası tercihlerin korunması; arka planda kendiliğinden silme olmadığını doğrulamak | 🟡 Kısmi | Tercihler `~/Library/Application Support/MacCare/preferences.toml`'dan açılışta okunur (app.js:1449–1470; persistence.rs:183–215) ✅; arka planda silme/zamanlayıcı yok ✅ (src/main.rs). Ama tema ve "Hareketi azalt" anında uygulanır, "Ayarları Kaydet" basılmadan kalıcı olmaz (app.js:4486–4507, 4509–4575; açılışta arka uç değeri kazanır 1449–1459); "arka planda hiçbir şey silinmez" cümlesi yok; doğrulama yolu olan günlük bozuk (E6) | Koyu temayı seçip kapatınca eski temaya döner; "kendi kendine silmiyor"u uygulamadan teyit edemez |

Durum sayımı: ✅ 1 · 🟡 6 · ❌ 1 · ⚠️ 2 (toplam 10).

## 3. Eksiklikler

### Yüksek

**P01-E1 · Yüksek · Çöp'e taşıma disk alanı açmaz; arayüz "Kazanılan Alan" der, yer açma adımını anlatmaz**
- Bulgu: persona'nın asıl derdi dolu disk; Çöp'e taşınan bayt "kazanılan alan" diye sunulur, Çöp'ü boşaltma adımı ne söylenir ne de ulaşılır kılınır.
- Kanıt: `freed_bytes` mantıksal boyuttur (quick.rs:385; scanner/mod.rs:293 `metadata.len()`); KPI "Kazanılan Alan" (index.html:987); balon "Harika! X alan Çöp Sepeti'ne taşındı" (app.js:1826); disk ölçeri Çöp doluyken değişmez (app.js:1544–1600); "yer açmak için Çöp'ü boşaltın" cümlesi yok (grep); boşaltma Tam Disk Erişimi ister (E12).
- Etiket: Kapsam içi

**P01-E2 · Yüksek · Temizlik sonrası Çöp'e giden yol kopuyor**
- Bulgu: Çöp kartı (Finder'da Aç, Boyutu Ölç, Boşalt) yalnız sonuç bölgesinde yaşar; her şey temizlenince erişilemez olur. Ana ekran Genel Bakış'ta Çöp'e hiç bağlantı yok.
- Kanıt: kart `data-scan-results` içinde (index.html:1159, 1244, 1279, 1292); `resetScanFlow` sonuç bölgesini gizler (app.js:2245; 224–230); tek geri bildirim 4 sn'lik bant (app.js:306, 805–807).
- Etiket: Kapsam içi

**P01-E3 · Yüksek · Geri alma pratikte zor: dosyalar tek tek, yeniden adlandırılmış, özgün yol kayıtsız**
- Bulgu: her aday tek dosyadır; Çöp'te `maccare-<pid>-<n>-<ad>` olarak düz birikir, klasör yapısı dağılır; uygulama neyin nereden geldiğini saklamaz ve yönerge vermez.
- Kanıt: kişisel köklerde alt klasörlere inilir (scanner/mod.rs:247–267, 286–298); adlandırma (cleanup.rs:197–207); geçmiş yalnız tür/bayt/zaman/kategori/biçim saklar (persistence.rs:137–146; quick.rs:88–93); temizlik sonrası satırlar silinir (app.js:1812); "Çöp Sepeti'nden geri alınabilir" adımsız (app.js:966).
- Etiket: Kapsam içi

**P01-E4 · Yüksek · İlk açılışta açıklama ve güvence yok; hero cümlesi doğrulanmamış iddia**
- Bulgu: "Mac'iniz güvende, optimize edilmiş ve hafif tutuluyor." tarama yapılmadan görünür; "hiçbir şey sormadan silinmez / önce Çöp'e gider" güvencesi taramadan sonra çıkar; ana ekranda "önbellek/günlük/geliştirici artığı" açıklaması yok.
- Kanıt: index.html:922 (sabit metin), 960 (güvence tarama sonrası), 915 ve 910 ("Custy Robot", "CANLI"), 929 (açıklama yalnız `aria-label`'da).
- Etiket: Kapsam içi

**P01-E5 · Yüksek · Yazıyı büyütmenin yolu yok; metin küçük**
- Bulgu: ayar, kısayol ya da zoom desteği yok; çoğu metin 10–12 px; ana düğmeler 13 px büyük harf; en kritik seçici (silme biçimi) 10 px.
- Kanıt: kaynakta `text-label-sm` 138+16, `text-[10px]` 9+1, `text-label-md` 30+10, `text-body-sm` 100+13 (ui/tw.config.js fontSize); Ayarlar'da boyut yok (index.html:2553–2644); zoom çağrısı/izni yok (capabilities/default.json:6); pencere ≥800 px (tauri.conf.json:49) ve `md:` 768 px olduğundan 3 sütunlu ızgaralar her genişlikte açık; içerik ≈ 800 − 240 (kenar çubuğu, index.html:783) − 2×24 ≈ 512 px.
- Etiket: Kapsam içi

**P01-E6 · Yüksek · "Son Temizlik Günlüğü" en eski 15 kaydı gösterir; kayıt dosya başınadır**
- Bulgu: ilk büyük temizlikten sonra yeni işlemler tabloda hiç görünmez; satırlar "Hızlı Temizlik / Önbellek / 4,0 KB / Başarılı" gibi dosya başına kayıttır; geçmiş sınırsız büyür.
- Kanıt: geçmiş sona eklenir (persistence.rs:313), sıra korunur (quick.rs:426–435), tablo `.slice(0, 15)` (app.js:4297), ters çevirme/sıralama yok (grep); her DOSYA için bir `HistoryEntry` (persistence.rs:310–319); kırpma yok.
- Etiket: Kapsam içi

### Orta

**P01-E7 · Orta · İstatistik sayaçları yanlış etiketli**
- Bulgu: dosya sayısı "Görev/Oturum/işlem" diye yazılır; küçük temizlikler "0,0 GB" görünür; geri konan ya da boşaltılmayan bayt ayrılmaz; kalıcı silinenler de "Çöp Sepeti'ne taşınan" sayacındadır.
- Kanıt: `operations` dosya başına artar (persistence.rs:311); etiketler index.html:1001, 2457, app.js:1486, 4218; sabit tek ondalık GB (app.js:1481, 4214); başlık "Kazanılan Alan" (index.html:2445) ↔ alt metin "Çöp Sepeti'ne taşınan" (2447); biçim sayacı ayırmaz (persistence.rs:267–275).
- Etiket: Kapsam içi

**P01-E8 · Orta · Tarama okuma sorunları gösterilmez; "Mac'in tertemiz" yanlış olumlu olabilir**
- Bulgu: okunamayan klasör ya da açılamayan ev klasörü sessizce "bulunamadı" olur.
- Kanıt: `QuickScanResultDto.issues` döner (quick.rs:55, 290–296; ev klasörü açılamazsa bile scanner/mod.rs:162–173) ama arayüz `scan.issues`'u hiç okumaz (grep: yalnız temizlik/çift dosya raporları); "Temizlenecek bir şey bulunamadı. Mac'in tertemiz." (app.js:1698).
- Etiket: Kapsam içi

**P01-E9 · Orta · Onay penceresi içeriği zayıf; "Güvenli sil" adı yanıltıcı**
- Bulgu: adet/bayt yok; fark açıklaması yalnız seçilince çıkar; seçici 10 px; "Güvenli sil" en yıkıcı biçimdir (sıfır yazar, geri dönüşsüz) ama adı güvenlik çağrıştırır; Çöp'ü boşalt penceresinde ilk seçenek "Kalıcı sil"dir ve MacCare dışı öğeleri de siler.
- Kanıt: app.js:1778, 2204 (açıklama), 1780, 2205 (yalnız kategori adları), index.html:2692, 2688; app.js:960, 968; `allowTrash:false` (app.js:976–980, 2017); system.rs:110–129.
- Etiket: Kapsam içi

**P01-E10 · Orta · Hızlı Temizlik kart metinleri karar anında yok; adlandırma karışık**
- Bulgu: açıklamalar sonuçta "N öğe bulundu" ile değişir; "Ne taranır" kartları yalnız boş durumda; "İşaretliyse temizlenir" ve "İsteğe Bağlı Seçim" bilgi vermez; aynı ad iki ayrı şeye verilmiştir.
- Kanıt: app.js:1942–1943; index.html:1128–1144, 1207, 1224; "Sistem Önbellekleri/Günlükleri" (1181, 1198) = `~/Library` (roots.rs:65) ↔ "Sistem konumları" kartındaki "sistem önbellekleri" = `/Library/Caches` (index.html:1283); hepsi ön işaretli (app.js:1937).
- Etiket: Kapsam içi

**P01-E11 · Orta · Genel Bakış ve Hızlı Temizlik tek paylaşılan tarama slotunu kullanır**
- Bulgu: biri öbürünün sonuçlarını arka uçta ezer; eski ekrandan temizlik hata verir ve kartlar/satırlar yine de kaybolur. Kategori adıyla süzüldüğü için yanlış kategori temizlenmez.
- Kanıt: `LAST_SCAN` global (quick.rs:24, 283–288); ekran değişince sıfırlama yok (app.js:1267–1295); satır/kart silme (app.js:1812, 2236–2239); süzme (quick.rs:356–359).
- Etiket: Kapsam içi

**P01-E12 · Orta · İzin penceresi: yönerge geç, ön güvence yok, ölçüm için bile yönetici izni istenir**
- Bulgu: `reason` ilk açılışta görünür, adımlar (`hint`) yalnız "İzin ver"e basınca; parola/Touch ID ve yeniden açma ihtimali baştan söylenmez; "isteğe bağlı, Hızlı Temizlik gerektirmez" yok; "Sistem Konumlarını Ölç" doğrudan yönetici izin penceresine götürür.
- Kanıt: app.js:1056, 1090–1096, 1104; index.html:2711–2727; app.js:2109–2112.
- Etiket: Kapsam içi

**P01-E13 · Orta · Tema ve hareket seçimi "Ayarları Kaydet" olmadan kalıcı değil, uyarı yok**
- Bulgu: seçim anında uygulanır, kapat-aç sonrası arka uç değerine döner; "kaydedilmedi" göstergesi yok.
- Kanıt: app.js:4486–4507 (anında uygula), 4509–4575 (yalnız düğmeyle kaydet), 1449–1469 (açılışta arka uç, `localStorage` yalnız IPC yokken).
- Etiket: Kapsam içi

**P01-E14 · Orta · Ölü ve çelişkili ayar: "Büyük dosya eşiği (MB)"**
- Bulgu: Derin Analiz sabit 500 MiB kullanır; ayar hiçbir taramada okunmaz. İlk çalıştırmada Ayarlar 100 MB gösterir, kutu metni "500 MB" der. Hızlı Temizlik yaşı (7 gün) ne işe yaradığı açıklanmadan sunulur.
- Kanıt: quick.rs:21, 213–215; `clutter_minimum_bytes` / `clutter_minimum_age_days` yalnız persistence/prefs'te (grep); persistence.rs:45–46 varsayılanlar; app.js:4452, 4460–4461; index.html:941; app.js:1663.
- Etiket: Kapsam içi

**P01-E15 · Orta · Bozuk ya da sınır dışı ayar/istatistik dosyası sessizce varsayılana döner**
- Bulgu: ayar sorunu kullanıcıya iletilmez, istatistik kaydı sessizce atlanır; kayıt hatası başarı yolunda gösterilmez; sorunlu dosyanın üstüne varsayılanlar yazılabilir.
- Kanıt: `Loaded.issue` atılır (prefs.rs:83); persistence.rs:295 (atla); kayıt hatası `issues`'a girer ama `failed` = `failed_count` (app.js:1819–1830, 2250–2256); "Kaydet" yalnız IPC hatasında kapanır (app.js:4463–4475).
- Etiket: Kapsam içi

**P01-E16 · Orta · Sonuç ve hata bandı 4–4,5 sn'de kapanır; hata metni teknik ve İngilizce**
- Bulgu: Hızlı Temizlik'te kalıcı sonuç özeti yok; "İlk sorun: …" arka uç `io::Error` metnidir ("Operation not permitted (os error 1)" gibi).
- Kanıt: `BAND_SUCCESS_MS` 4000, `BAND_ERROR_MS` 4500 (app.js:305–308, 805–807); quick.rs:393; app.js:1822.
- Etiket: Kapsam içi

**P01-E17 · Orta · Gerçek ilerleme ve iptal yok**
- Bulgu: ilerleme üç sabit metin, zamanlayıcıyla döner ve sonda takılır; tarama iptal edilemez; temizlikte yalnız "Taşınıyor…".
- Kanıt: app.js:163, 191–194, 1788; quick.rs:188 (iptal bayrağı yerel, set edilmez); iptal komutu yalnız `cancel_disk_map_scan` (src/main.rs).
- Etiket: Kapsam içi

**P01-E18 · Orta · Birim tutarsızlığı: "GB" 1024 tabanlıdır**
- Bulgu: Finder/Depolama ayarı 1000 tabanlı gösterir; MacCare sayıları küçük görünür, 128 GB'lık disk ≈119 GB yazar.
- Kanıt: `formatBytes` 1024'e bölüp KB/MB/GB yazar (app.js:233–240); disk ölçeri `bytes/1024³` (quick.rs:148–165).
- Etiket: Kapsam içi

**P01-E19 · Orta · İki tarama girişi, 11 menü öğesi, "yavaş"a bağ yok**
- Bulgu: Genel Bakış'ta "Hızlı Tarama" ve Hızlı Temizlik'te "Taramayı Başlat" ayrı sonuç ekranlarıdır; disk doluluğu için metin önerisi yok.
- Kanıt: index.html:929, 1123, 799–864; app.js:1496–1501 (yalnız renk).
- Etiket: Kapsam içi

**P01-E20 · Orta · Kapsam dar: "disk dolu" için büyük kalemler taranmaz**
- Bulgu: iOS yedekleri, Mail ekleri, Time Machine yerel anlık görüntüleri, Fotoğraflar kitaplığı yok.
- Kanıt: `user_roots` yalnız Caches, Logs ve 3 Xcode kökü (roots.rs:112–131); isteğe bağlı İndirilenler/Masaüstü/Belgeler/Filmler (quick.rs:207–224).
- Etiket: PLANLI (alt proje 4 temizlik kapsamı; alt proje 7 Fotoğraflar.app)

### Düşük

**P01-E21 · Düşük · Dil ve ton**
- Bulgu: "sen/siz" karışık, İngilizce ve jargon kalıntıları, Sistem Ayarları adları çelişir.
- Kanıt: "seç/seçersin" (index.html:960), "kapattığın" (2154) ↔ "temizleyin" (1114); "Custy Robot Bildirimi" (915), "Hareketi Azalt (Reduce Motion)" (2582), "Retro Kağıt Teması" (2561), "bundle kimliği" (2077), "LaunchAgent" (2154), "Telemetri" (2231); "Oturum Açma Öğeleri" (2210) ↔ "Giriş Öğeleri ve Uzantılar" (app.js:1024).
- Etiket: Kapsam içi

**P01-E22 · Düşük · Sistem İzleme "NVMe SSD sağlığı ve sıcaklık sensörleri" vaadi**
- Bulgu: arka uç yalnız pil seviyesi/sağlığı/sıcaklığı okur.
- Kanıt: index.html:2233; system.rs:44–49.
- Etiket: PLANLI (alt proje 6 sensörler)

**P01-E23 · Düşük · Sürekli donanım yoklaması**
- Bulgu: her ekranda 2,5 sn'de bir `get_system_metrics`; komut async içinde 200 ms `thread::sleep` yapar (2019 Air için gereksiz iş). Arka plana alınınca davranışı doğrulanmadı.
- Kanıt: app.js:1600; quick.rs:139.
- Etiket: Kapsam içi

## 4. Geliştirme önerileri

**P01-G1 · Dürüst ilk açılış** — Fayda: korku azalır, güven kurulur · Efor: S
- Dosyalar: `ui/index.html`, `ui/app.js` (robotQuote), `ui/assets/vendor/tailwind.css` (yeniden derleme).
- Güvenlik notu: AGENTS kurallarıyla çelişmez.
- İlgili: E4, E19. İçerik: hero cümlesi durum bağımlı ("Henüz bir şey taranmadı"); 4 maddelik "MacCare böyle çalışır" şeridi (kendiliğinden tarama/silme yok, önce siz seçersiniz, varsayılan Çöp Sepeti'ne taşır, internete bağlanmaz); tek ana düğme; "Derin Analiz" "Gelişmiş" katlanır bölüme.

**P01-G2 · Kalıcı sonuç paneli: ne gitti, yer açıldı mı, sıradaki adım** — Fayda: E1/E2'yi kapatır · Efor: M
- Dosyalar: `ui/index.html` (Çöp kartını ortak bölgeye), `ui/app.js` (runOverviewClean, Hızlı Temizlik temizliği, initStatistics).
- Güvenlik notu: Boşalt aynı onay + Tam Disk Erişimi kapısıyla kalır; çelişki yok.
- İlgili: E1, E2, E7, E16. İçerik: "X GB Çöp Sepeti'ne taşındı. Disk alanı Çöp'ü boşaltınca açılır. [Çöp Sepeti'ni Aç] [Boşalt]"; KPI'yı "Çöp'e taşınan" ve "Boşaltılan" diye ayır; bandı kullanıcı kapatana kadar tut.

**P01-G3 · Geri alma yolu** — Fayda: ana korkuyu giderir · Efor: L
- Dosyalar: `src/cleanup.rs`, `src/persistence.rs` (yerel "son temizlik" kaydı: özgün göreli yol, Çöp adı, bayt, biçim), `src/tauri_commands/quick.rs`, `ui/app.js`.
- Güvenlik notu: kayıt `~/Library/Application Support/MacCare` altında kalır (izinli). Uygulama içi "Geri koy" Çöp'ü okumayı/içinden taşımayı gerektirir → AGENTS kuralını değiştirmeyi gerektirir (yalnız `get_trash_size`, `empty_trash`, `check_full_disk_access` Çöp'ü açabilir). Kayıt + yönerge bu kuralı değiştirmez.
- İlgili: E3, E6. Kısa vade: kişisel kategorilerde klasör bazında taşıma (`SystemTrash::move_directory` mevcut) ya da dosya adını ön ekten ayırt edilir kılma; sonuç panelinde adım adım "Çöp Sepeti'ni açın → dosyaya sağ tıklayın → Geri Koy / özgün klasöre sürükleyin" metni.

**P01-G4 · Yazı boyutu** — Fayda: erişilebilirlik · Efor: M
- Dosyalar: `ui/index.html` (Ayarlar), `ui/app.js`, `src/persistence.rs` + `src/tauri_commands/prefs.rs` (yeni `text_scale`, `serde(default)` geri uyumlu), `capabilities/default.json` (`core:webview:allow-set-webview-zoom` ACL'de mevcut: gen/schemas/acl-manifests.json), `ui/tw.config.js`.
- Güvenlik notu: çelişki yok.
- İlgili: E5. İçerik: Normal / Büyük / Çok büyük; ⌘+ / ⌘−; en küçük metni 12 px'e çıkar; ızgaraları pencere yerine kapsayıcı genişliğine göre kır.

**P01-G5 · Onay penceresi** — Fayda: yanlış kalıcı silme riski azalır · Efor: S
- Dosyalar: `ui/app.js` (showConfirmModal, DISPOSAL_LABELS, çağrı yerleri), `ui/index.html`.
- Güvenlik notu: "ana düğme etiketleri biçimden bağımsız" ve "kalıcıda kırmızı pencere" kuralları korunur.
- İlgili: E9. İçerik: "1.204 dosya · 2,3 GB" özet satırı; iki satırlık fark metni ("Çöp Sepeti: geri alabilirsiniz. Kalıcı: geri alamazsınız."); seçici 14 px; "Güvenli sil" → "Kalıcı sil ve üzerine yaz"; APFS/FileVault notunu "Ayrıntı" altına katla.

**P01-G6 · İstatistiği düzelt** — Fayda: güven doğrulaması · Efor: M
- Dosyalar: `src/persistence.rs`, `src/tauri_commands/{quick,folders,apps,browser}.rs` (işlem başına tek kayıt + `items` alanı, kırpma, `serde(default)`), `ui/app.js` (1475–1489, 4188–4312), testler.
- Güvenlik notu: çelişki yok.
- İlgili: E6, E7, E15. İçerik: tablo en yeni üstte; "Dosya"/"Temizlik" etiketleri; `formatBytes` ile birim.

**P01-G7 · Tarama sorunlarını göster** — Efor: S · Dosyalar: `ui/app.js` (renderOverviewResults, renderQcResults) · Güvenlik notu: çelişki yok · İlgili: E8. "N klasör okunamadı" notu; sorun varken "tertemiz" deme.

**P01-G8 · Gerçek ilerleme + iptal** — Efor: M · Dosyalar: `src/tauri_commands/quick.rs`, `src/main.rs`, `ui/app.js` · Güvenlik notu: çelişki yok (`ScanEvent::Progress` zaten var; Disk Haritası örneği) · İlgili: E17.

**P01-G9 · İzin penceresi içeriği** — Efor: S · Dosyalar: `ui/app.js` (PERMISSION_KINDS, requestPermission), `ui/index.html` · Güvenlik notu: K9 akışı (yalnız durum yoklaması) korunur · İlgili: E12. Numaralı büyük adımlar ÖNCE; "isteğe bağlı; Hızlı Temizlik gerektirmez; parola isteyebilir"; "Sistem Konumlarını Ölç" öncesi açıklama.

**P01-G10 · Ayarlar tutarlılığı** — Efor: S · Dosyalar: `ui/app.js`, `src/tauri_commands/quick.rs`, `src/tauri_commands/prefs.rs`, `ui/index.html` · Güvenlik notu: çelişki yok · İlgili: E13, E14, E15. Tema/hareketi anında kaydet ya da "Kaydedilmedi" etiketi; `LARGE_FILE_BYTES`'i tercihe bağla ve metinleri dinamik yap ya da ayarı kaldır; `Loaded.issue`'yu arayüze taşı.

**P01-G11 · Dil ve adlandırma** — Efor: S · Dosyalar: `ui/index.html`, `ui/app.js` · Güvenlik notu: çelişki yok · İlgili: E10, E21, E22. Tek hitap ("siz"), İngilizce/jargon yerine sade metin; "Uygulama önbellekleri (kullanıcı)" ↔ "Sistem klasörleri (yönetici)".

**P01-G12 · Hata metinleri ve bant** — Efor: S · Dosyalar: `ui/app.js`, `src/tauri_commands/quick.rs` · Güvenlik notu: çelişki yok · İlgili: E16. Hata türünü Türkçe sınıfla ("izin verilmedi", "dosya değişti"), teknik metni "Ayrıntı" altına koy.

**P01-G13 · Birim** — Efor: S · Dosyalar: `ui/app.js` (formatBytes), `src/tauri_commands/quick.rs` · Güvenlik notu: çelişki yok · İlgili: E18. 1000 tabanlı GB (Finder gibi) ya da GiB yaz.

**P01-G14 · Tek tarama slotu** — Efor: S · Dosyalar: `ui/app.js` (switchView/runScanFlow) ya da `src/tauri_commands/quick.rs` (ekran anahtarlı slot) · Güvenlik notu: çelişki yok · İlgili: E11, E19.

**P01-G15 · Kapsam ve gelecek otomasyon** — Efor: L · PLANLI alt proje 4/7/2 · İlgili: E20. Otomasyon (alt proje 2) eklendiğinde Ayarlar'da "Otomatik temizlik: Kapalı" açık beyanı ve ilk açılış güvencesi ("kendiliğinden silmez") buna göre güncellenmeli.

## 5. Kod/çalışma zamanı riskleri

- Veri kaybı: kesin kayıp yolu bulunamadı. Notlar:
  - Çöp'ü boşalt, MacCare dışından gelenler dahil `~/.Trash`'in tüm içeriğini siler (system.rs:99–129); pencere "tüm öğeler silinecek" der (app.js:2015) ve onaylıdır.
  - Kişisel klasörlerdeki dosyalar tek tek ve yeniden adlandırılarak Çöp'e düz taşınır, klasör yapısı dağılır (scanner/mod.rs:247–298; cleanup.rs:197–207): kayıp değil, geri alma zahmeti (E3).
- Güvenlik: bulgu yok.
  - CSP `script-src 'self'`, ağ yok, capability yalnız `start-dragging` ve `app:allow-version` (capabilities/default.json:6).
  - `open_in_finder(path)` keyfi yol alır (system.rs:133–152, 276–278) ama yalnız `open -R` (açmaz/çalıştırmaz) ve yalnız uygulama içi WebView'den çağrılır → düşük.
- Yanıltıcı başarı:
  - "Kazanılan Alan" Çöp'e taşınan baytı sayar, disk boşalmaz (E1).
  - Günlük en eski 15 kaydı "Son" diye gösterir (E6).
  - Sayaçlar dosya sayısını "Görev/Oturum" diye yazar (E7).
  - Tarama okuma sorunları gizli, "tertemiz" der (E8).
  - İstatistik kayıt hatası ve bozuk ayar dosyası kullanıcıya iletilmez (E15).
  - Hero "Mac'iniz güvende" iddiası ölçüme dayanmaz (E4).

## 6. Doğrulanmadı / ölçülemedi

1. Gerçek pencerede compact (800×600) görünüm, 3 sütunun sıkışması (yalnız hesap: ≈512 px içerik), koyu mod, VoiceOver, kontrast (AGENTS "Current handoff": doğrulanmadı).
2. ⌘+ / ⌘− ile yakınlaştırmanın çalışıp çalışmadığı: kodda zoom desteği yok (grep); WKWebView/Tauri varsayılanı gerçek pencerede denenmedi.
3. Finder'da Çöp'te "Geri Koy" (Put Back) seçeneğinin durumu: kod yalnız `renameat` kullanır, Put Back üstverisi yazan kod yok (grep); macOS'ta bu durumda seçeneğin pasif olması beklenir, denenmedi.
4. Çöp'te binlerce `maccare-…` öğenin Finder'daki açılış/boşaltma performansı ve istatistik dosyasının (sınırsız büyür) tek temizlikte büyüklüğü/süresi ölçülmedi.
5. Tam Disk Erişimi verildikten sonra uygulamanın yeniden açılmasının gerekip gerekmediği ve MacCare'in Tam Disk Erişimi listesinde otomatik görünüp görünmediği (AGENTS "Doğrulanmadı" ile aynı).
6. 2019 MacBook Air (Intel) için paket mimarisi (x86_64/arm64/universal) ve en düşük macOS: `tauri.conf.json`'da `minimumSystemVersion` yok; yardımcı `SMAppService` (macOS 13+) kullanır, sürüm koruması grep'te yok (helper.rs:25, 600–604).
7. Disk ölçerinin Finder/Depolama ekranıyla farkı (APFS temizlenebilir alan) ve "Kazanılan Alan"ın Çöp boşaltılınca gerçekte açılan alanla uyumu (mantıksal boyut, tahsis edilen blok değil: scanner/mod.rs:293).
8. "Eski indirilenler" ölçütü dosyanın değişiklik zamanıdır (scanner/mod.rs:273–285); gerçek indirme tarihiyle ilişkisi denenmedi.
9. Arka plandaki pencerede `setInterval` yoklamasının kısılıp kısılmadığı.

## 7. En önemli 3 şey

1. "Temizledim dedi, 'Kazanılan Alan' yazdı ama diskim hâlâ dolu; yer açmak için Çöp'ü boşaltmam gerektiğini söyleyen ve beni oraya götüren kimse yok." → P01-G2 (E1, E2, E7), P01-G6, P01-G8.
2. "Yazılar çok küçük ve büyütemiyorum; gözlüksüz okuyamam, en önemli seçim olan silme biçimi bile minik harflerle." → P01-G4, P01-G5 (E5, E9).
3. "Yanlış dosyayı gönderirsem Çöp'te 'maccare-…' diye garip adlar görürüm, hangi işlemde neyi sildiğimi günlükte de bulamıyorum; bana 'geri alınabilir' dendi ama nasıl olduğu yazmıyor." → P01-G3, P01-G6, P01-G1 (E3, E6, E4).
