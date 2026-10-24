# Zeynep (07) — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Zeynep, 38 yaşında bir öğretmen ve ev kullanıcısı. Mac'i 6 yıldır kullanıyor, sık sık uygulama deneyip siliyor. Teknik terim bilmiyor; "paket kimliği", "launchd" ya da "Containers" onun için bir anlam taşımıyor. Bu yüzden her görevde ekranda ne gördüğüne ve metnin kendisine ne söylettiğine baktım.

İzlediğim zincir: `ui/index.html` (`#view-uygulamalar` 2037–2128, `#appLeftoverModal` 2651–2670, `#view-baslangic` 2128–2215) → `ui/app.js` (`showLeftoverModal` 3496, `uninstallWithLeftovers` 3571, `initApplicationsControls` 3631, Başlangıç 3760–3960, istatistik tablosu ~4296) → `src/tauri_commands/apps.rs`, `src/scanner/apps.rs`, `src/scanner/leftovers.rs`, `src/cleanup.rs`, `src/eraser.rs`, `src/startup.rs`, `src/tauri_commands/system.rs`, `src/persistence.rs`. Karşılaştırma için `docs/feature-map.md`, `tests/leftovers.rs` ve `tests/ui_contract.rs` da okundu. Uygulama açılmadı, derleme ve test çalıştırılmadı; her bulgu kodla kanıtlıdır, çalışma zamanı gerektirenler 6. bölümdedir.

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | Uygulamaları boyuta göre sıralı listele, Tümü/Kullanıcı/Sistem süz | 🟡 Kısmi | `#appsScanBtn` (index.html:2063) → `runScanFlow` + `scan_apps` (app.js:3720–3731) → `scan_apps_roots` yalnız `/Applications` ve `~/Applications` (apps.rs:61–72, 107–133) → `scanner::apps::scan` yalnız kökteki `.app` girdileri (scanner/apps.rs:73) → liste `size-desc` varsayılan, `name-asc/desc` seçeneği (app.js:3673–3681; index.html:2111–2115); süzgeç çipleri "Tümü / Uygulamalar klasörü / Kişisel" (index.html:2103–2106) + arama | Boyut sırası ve süzme çalışıyor. Ama alt klasördeki uygulamalar (ör. `/Applications/Utilities`, `Adobe …/…app`) ve sembolik bağlantılı paketler listede hiç yok ve bunun uyarısı çıkmıyor. "Sistem" adlı süzgeç yok; karşılığı "Uygulamalar klasörü" ve Apple'ın `/System/Applications` uygulamaları orada da yok. |
| 2 | Uygulamayı seç, kaldır (onay), ardından kalıntıları gör ve temizle | ⚠️ Riskli | "Kaldır" (`.app-uninstall-btn`, app.js:3741–3746) → `scan_app_leftovers` (apps.rs:358–412) → `#appLeftoverModal` onayı (app.js:3496–3569) → `uninstall_apps` (apps.rs:178–295, mod menüden) → `clean_app_leftovers` (apps.rs:430–492) → sonuç bandı (app.js:3612–3626) | Akış uçtan uca çalışıyor ve her adımda `mode` gönderiliyor. Ancak kalıntı taramasının hataları ekrana hiç ulaşmıyor ("Kalıntı bulunamadı" yazabiliyor, E2), kalıntı temizliği kısmen başarısız olursa yeniden deneme yolu yok (E3), kalıntılar parça parça seçilemiyor (E11). |
| 3 | Uygulama yerindeyken kalıntı temizliğinin reddi + nedeni | 🟡 Kısmi | Backend: `app_still_present` dev+ino ile yoklar, "Uygulama hâlâ yerinde; önce uygulamayı kaldırın" der ve durumu tüketmez (apps.rs:447–451, 308–325; test `tests/leftovers.rs:146`). UI: `clean_app_leftovers` yalnız `uninstall_apps` başarılı olduktan sonra çağrılıyor (app.js:3583–3604) | Güvenlik kuralı sağlam. Fakat arayüz kalıntıyı ayrı başlatmaya izin vermediği için Zeynep bu reddi ve gerekçesini hiç göremiyor. Uygulama kaldırılamazsa (`app.js:3590`) mesaj yalnız "Uygulama kaldırılamadı: …" diyor; "kalıntılara dokunulmadı" bilgisi yok (E16). |
| 4 | Elle Çöp'e attığı uygulamanın kalıntılarını bul | ❌ Yok | `scan_app_leftovers_at` yalnız bilinen Uygulamalar klasörünün doğrudan çocuğu olan, yerinde duran `.app`'i kabul eder ve `Info.plist`'ten kimlik okur (apps.rs:363–379). Tek global durum yuvası `LEFTOVERS` (apps.rs:330). Yetim kalıntı taraması, elle kimlik girişi ya da Çöp'teki `.app`'ten kimlik okuma yok; Disk Haritası `~/Library`'yi korur | Uygulamayı Finder'dan sürükleyip attıysa MacCare kalıntılarını bulamaz. Sonradan açıp "kalıntıları temizle" diyebileceği hiçbir ekran yok (E1). |
| 5 | Kaldırmadan önce toplam alan (uygulama + Library verisi) | 🟡 Kısmi | Liste satırı yalnız "Paket: X" gösterir (app.js:3695); `lastModifiedUnixSeconds` ve `complete` DTO'da var (apps.rs:18–26) ama UI kullanmıyor. Library boyutu ancak "Kaldır"a basınca `scan_app_leftovers` ile hesaplanır ve modalda "Uygulama (X) ve N kalıntı (Y) bulundu" yazar (app.js:3506–3508) | Toplam tek rakam olarak hiçbir yerde yok; ikisini kendisi toplamalı. Üstelik bunu görmek için yıkıcı görünen "Kaldır" düğmesine basması gerekiyor. Boyutlar "yaklaşık" diye etiketlenmiyor (E6). |
| 6 | Uzun süredir kullanılmayan uygulamaları gör | ❌ Yok | Kod tabanında `kMDItemLastUsedDate`/`mdls`/son kullanım yok (grep). Tek zaman bilgisi paket klasörünün mtime'ı (`modified_seconds`, apps.rs:44–50) ve o da arayüzde gösterilmiyor. `docs/feature-map.md:92`: "Kullanılmayan uygulamalar kategorisi (güvenilir son-kullanım API'si yok)" bilinçli yok sayılmış | Hangi uygulamaları 1 yıldır açmadığını MacCare'den öğrenemiyor; sıralama yalnız ada ve boyuta göre (E4). |
| 7 | Başlangıçta açılanları gör ve birini kapat | 🟡 Kısmi | `#startupScanBtn` (app.js:3894) → `scan_startup` (system.rs:188–195) → `scan_standard` 5 launchd klasörü (startup.rs:97–124) → liste yalnız `toggleable` LaunchAgent'ler; anahtar → onay (app.js:3843–3860) → `set_startup_item_enabled` (system.rs:204–217) → `launchctl disable gui/<uid>/<etiket>` (startup.rs:232–262) | Aç/kapat çalışıyor ve onay metni dürüst ("bir sonraki oturum açılışında başlamaz"). Ama Zeynep'in "açılışta açılan uygulamalar" dediği Giriş Öğeleri (Spotify, Dropbox…) listede yok; yalnız `Google Keystone` gibi etiketten türetilmiş adlar var (E12). Giriş Öğeleri için düğme Sistem Ayarları'nı açıyor (index.html:2211). |
| 8 | Apple uygulamaları/korunan öğeler için neden "Kaldır" yok | ❌ Yok | `app_roots` `/System/Applications`'ı taramaz (apps.rs:61–72); Uygulamalar ekranında Apple/korunan öğe açıklaması, rozet ya da kilit yok (index.html:2037–2128 okundu). `/Applications` içindeki `com.apple.*` uygulamalar (Pages, Keynote, Xcode…) normal "Kaldır" düğmesi alır; kalıntıları `is_matchable_bundle_id` ile sessizce yok sayılır (leftovers.rs:199–213) ve modal "Kalıntı bulunamadı" der (app.js:3508) | "Safari/Mail/Notlar neden listede yok?" sorusunun cevabı hiçbir yerde yok. Pages'i kaldırınca "kalıntı yok" der; oysa MacCare bilerek Apple kimliklerine dokunmuyor ve bunu söylemiyor (E5). |
| 9 | MAS uygulamaları, sandbox `Containers` ve `Group Containers` kalıntıları | 🟡 Kısmi | `LOCATIONS` içinde `Containers` (tam kimlik), `Group Containers` (`<önek>.<kimlik>` sonek kuralı), `Application Scripts` var (leftovers.rs:58–91, 324–339); test yalnız `Group Containers/ABCDE12345.com.vendor.FooBar` için (tests/leftovers.rs:99–136) | Ana MAS kapsayıcıları taranıyor. Ama uzantı kimlikleri (`.appex`, XPC), farklı adlı grup kapsayıcıları ve okunamayan kapsayıcılar sessizce eksik kalıyor (E2, E7). |
| 10 | Kaldırma sonucu özeti ve sonradan geri alınabilirlik | 🟡 Kısmi | Sonuç yalnız 4 sn'lik satır içi bant (`BAND_SUCCESS_MS` 4000, `BAND_ERROR_MS` 4500: app.js:306–307; bant app.js:3619–3626). Başarısızlıkta yalnız "İlk sorun" (app.js:3621). Geçmiş tablosu her satırı sabit "Başarılı" gösterir (app.js:4306), adı/biçimi/başarısızlığı yok (`HistoryItemDto` yalnız operation/category/bytes/timestamp: quick.rs:426–435). Çöp taşıması `.Trash/maccare-<pid>-<n>-<ad>` ile `rename` yapar (cleanup.rs:198–203) | Neyin silindiğini, neyin silinemediğini bir daha göremez. "Finder'dan geri alınır" diyen metne (index.html:2082) rağmen öğe `maccare-1234-5-…` adıyla Çöp'tedir ve özgün konumunu gösteren kayıt yoktur (E9, E10). |

Durum sayımı: ✅ 0 · 🟡 6 · ❌ 3 · ⚠️ 1.

### Görev zinciri notları (tabloyu tamamlar)

- **Görev 1.** Tarama yalnız "Uygulamaları Tara" tıklamasıyla başlar (AGENTS kuralına uygun; `appsScanBtn` dışında tetikleyen çağrı yok). Sonuç `installedApps` dizisine yazılır, süzgeç `all` olarak sıfırlanır, arama kutusu ve sıralama seçimi korunur (app.js:3728–3731, 3754–3757). Satır başına "Uygulamalar klasörü / Kişisel" etiketi `source` alanından gelir (app.js:3485–3490). Sıralamada ad `localeCompare(…, 'tr')` ile yapılır, doğru Türkçe sırası verir.
- **Görev 2.** Sıra: `scan_app_leftovers` (uygulama yerinde, kimlik dev/ino ile kaydedilir: apps.rs:400–410) → modalda silme biçimi menüsü (`fillDisposalSelect`, ilk seçenek Ayarlar'daki varsayılan) → onay → `uninstall_apps` (yeniden tarama + `verify_bundle` + Çöp biçiminde `FallbackAppTrash`) → `clean_app_leftovers`. Modal kapanınca odak tetikleyen düğmeye döner, Esc/zemin tıklaması iptaldir, ilk odak "Vazgeç"tedir (app.js:3540); bu kısım erişilebilirlik açısından sağlam.
- **Görev 3.** Üç katmanlı koruma vardır: tarama yalnız yerinde duran paket için durum açar; temizlik `app_still_present` ile aynı dev/ino'yu arar; okunamayan kök kapalı hata verir (apps.rs:311–325). Bu görevdeki tek eksik Zeynep'in bunu görememesidir (E16).
- **Görev 4.** Arayüzde uygulama gerektirmeyen bir kalıntı girişi yok: tek giriş "Kaldır" düğmesidir (app.js:3741–3746). Yetim kalıntı ya da elle kimlik akışı hiçbir komutta (`scan_app_leftovers`, `clean_app_leftovers`) tanımlı değil.
- **Görev 5.** `scan_app_leftovers` kalıntı baytlarını `Leftover.bytes` ile toplar (apps.rs:387); satırlar `Kategori · ~/Library/…` ve boyutla listelenir (app.js:3536). Tek bir "uygulama + Library" toplamı hesaplanmaz.
- **Görev 6.** Sıralama seçenekleri yalnız `size-desc`, `name-asc`, `name-desc`; `tests/ui_contract.rs:383–393` bu üçünü sözleşme olarak sabitliyor, yani son kullanım sıralaması eklemek sözleşme testini de güncellemeyi gerektirir.
- **Görev 7.** Zincir test edilmiş bir yoldur: `can_toggle` hem UI bayrağını hem backend denetimini besler (startup.rs:221–228; system.rs:74, 205–216); `com.apple.*`, macOS ve LaunchDaemon öğeleri `toggleable=false` ile salt okunur listeye gider. `launchctl` hatası Türkçe sarmalanıp gösterilir (startup.rs:253–261).
- **Görev 8.** Yalnız Çöp biçiminde, macOS App Management reddi için açıklama vardır: "macOS bu uygulamayı koruyor. System Settings → Privacy & Security → App Management…" (cleanup.rs:344). Bu metin İngilizce ayar adları kullanır (arayüz Türkçe) ve yalnız kaldırma başarısız olduktan sonra görünür; ön bilgi değildir.
- **Görev 9.** `Containers` ve `Application Scripts` tam kimlikle, `Group Containers` sonekle eşleşir; helper kimlikleri yalnız `LoginItems`'tan gelir. Kimlik, paketin `Info.plist`'inden okunur.
- **Görev 10.** Sonuç bandı başarıda "X ve N kalıntı (Y) Çöp Sepeti'ne taşındı" der (app.js:3623–3626); başarısızlıkta "N kalıntı taşınamadı. İlk sorun: …" der (app.js:3621). İstatistikler (`initStatistics`, `fetchStatisticsDetailed`) çağrılır (app.js:3627–3628) ve geçmiş tablosu güncellenir.

## 3. Eksiklikler (önem sırasıyla)

### Yüksek

**P07-E1 · Yüksek · Çöp'e elle atılmış ya da daha önce kaldırılmış uygulamanın kalıntılarına ulaşma yolu yok** (Görev 4)
- Kalıntı taraması yerinde duran bir `.app`'in `Info.plist`'ini ister (apps.rs:363–379, scanner/leftovers.rs:126–151). Uygulama yoksa bundle kimliği elde yoktur; kimliği elle girme, Çöp'teki `.app`'ten okuma ya da "yüklü bir uygulamaya ait olmayan kalıntılar" taraması yok. `clean_app_leftovers` de yalnız önceden taranmış durumla çalışır (apps.rs:438–446).
- Etiket: **Kapsam içi.** Çözüm AGENTS kuralını değiştirmeyi gerektirir (G7): kural kalıntı temizliğini "kullanıcı bir kaldırmayı onayladıktan sonra" ile sınırlıyor ve `~/.Trash`'i yalnız üç işlem için açmaya izin veriyor.

**P07-E2 · Yüksek · Kalıntı taramasının hataları kullanıcıya hiç gösterilmiyor; "Kalıntı bulunamadı" yanıltabilir** (Görev 2, 8, 9)
- Backend taramada `issues` üretir (`find` → leftovers.rs:238–251; DTO `issues`: apps.rs:398) ama `uninstallWithLeftovers` yalnız `stateId/items/totalBytes` okur (app.js:3572–3576); `scan.data.issues` hiçbir yerde kullanılmaz.
- Bir kapsayıcı klasör açılamazsa `open_dir` hatası sessizce `continue` olur, `issues`'a da yazılmaz (leftovers.rs:273–275). Boyut hesabı başarısız olursa `estimate(...).0` ile 0 bayt gösterilir, `complete` bilgisi atılır (leftovers.rs:280). Aynı kayıp uygulama listesinde de var: `scan_apps`'ın `issues` alanı (sembolik bağlantı, okunamayan paket; İngilizce "bundle is not a same-device directory") UI'ye taşınmıyor (app.js:3728).
- Sonuç: modal taramanın yarım kaldığı durumda bile "Kalıntı bulunamadı" ya da eksik bir toplam gösterir (app.js:3506–3508). Gerçekte hangi koşulda tetiklendiği 6. bölümde.
- Etiket: Kapsam içi.

**P07-E3 · Yüksek · Kalıntı temizliği başarısız ya da kısmi olursa yeniden deneme yolu yok** (Görev 2, 10)
- `clean_app_leftovers_with_mode` uygulama kaybolduğu doğrulandıktan sonra tarama durumunu `take()` ile tüketir; geçersiz indeks, tek tek taşıma hatası ya da `check_trash` hatası olsa bile (apps.rs:452–465). Arayüz uygulamayı listeden düşürür (app.js:3612) ve yalnız ilk sorunu gösterir (app.js:3621). Zeynep'in tekrar deneyebileceği, ya da kalan kalıntıları yeniden listeleyebileceği bir yol kalmaz; E1 nedeniyle sonradan taratamaz.
- Etiket: Kapsam içi.

**P07-E4 · Yüksek · Uygulamanın son kullanım zamanı gösterilmiyor ve süzülemiyor** (Görev 6)
- DTO'daki `lastModifiedUnixSeconds` paket klasörünün mtime'ıdır (kurulum/güncelleme zamanı; scanner/apps.rs:122–129) ve arayüzde hiç okunmuyor (`lastModified` için app.js'te eşleşme yok). Son kullanım (`kMDItemLastUsedDate`) için hiçbir kod yok.
- Etiket: **PLANLI (alt proje 6).** Not: `docs/feature-map.md` bunu "güvenilir son-kullanım API'si yok" diye bilinçli dışarıda bırakıyor; Spotlight özniteliği için G5'e bakın.

**P07-E5 · Yüksek · Apple/sistem ve korunan uygulamaların neden listelenmediği/neden "Kaldır" olmadığı anlatılmıyor** (Görev 8)
- `/System/Applications` kök listesinde yok (apps.rs:61–72); Uygulamalar ekranındaki üç "Ne taranır" kartı (index.html:2069–2084) bunu söylemiyor. Başlangıç ekranında bir "Apple öğeleri" kartı varken (index.html:2171–2175) Uygulamalar'da benzeri yok.
- `/Applications` içindeki Apple uygulamaları normal satır olarak "Kaldır" alır (apps.rs:178–278'de Apple denetimi yok), kalıntı taraması da `com.apple.*` için boş döner (leftovers.rs:199–213) ve modal bunu "Kalıntı bulunamadı" diye sunar (app.js:3508): MacCare'in bilinçli kuralı kullanıcıya "kalıntı yok" olarak yansır.
- Etiket: Kapsam içi.

### Orta

**P07-E6 · Orta · Toplam kapladığı alan tek yerde, tek rakam olarak yok; boyutlar yaklaşık ama öyle gösterilmiyor** (Görev 5)
- Library boyutu ancak "Kaldır" modalında, tek uygulama için ve ayrı rakamlar halinde çıkar (app.js:3506–3508). `AppDto.complete` kullanılmıyor; `estimate` 200 000 girdide bırakıp `complete=false` dönse de (scanner/apps.rs:159–161) liste "Paket: X"i kesin değer gibi yazıyor (app.js:3695). `docs/feature-map.md` "`.app` boyutu yaklaşık mantıksal bayt" demesine rağmen arayüzde bu ibare yok. Kalıntı boyutu da aynı sınıra tabidir (leftovers.rs:280).
- Etiket: Kapsam içi.

**P07-E7 · Orta · MAS/sandbox kalıntı eşleşmesinde boşluklar** (Görev 9)
- `read_helper_ids` yalnız `Contents/Library/LoginItems` altındaki yardımcıları okur (leftovers.rs:171–195); `Contents/PlugIns/*.appex` ve `XPCServices` uzantılarının kimlikleri (`<kimlik>.Share`, `<kimlik>.widget`) eşleşmez. `Containers`, `Application Scripts`, `Caches` tam kimlik eşitliğiyle çalışır (leftovers.rs:324–339).
- `Group Containers` yalnız `<kimlik>` ya da `….<kimlik>` sonekini yakalar (leftovers.rs:335); `group.com.vendor.shared` gibi paket kimliğiyle ilgisiz adlar eşleşmez (uygulamanın izin verilen grup listesi okunmuyor).
- Testler `Containers` dizini için kapsama sahip değil (tests/leftovers.rs yalnız `Group Containers`).
- Etiket: Kapsam içi.

**P07-E8 · Orta · Çalışan uygulama denetimi yok** (Görev 2)
- Kaldırma ve kalıntı akışında uygulamanın çalışıp çalışmadığına bakan kod yok (`grep` boş). Kalıntı doğrulaması dizinlerde mtime'ı da karşılaştırır (`move_leftover`, cleanup.rs:85–99); oysa aynı dosyadaki `move_directory` yorumu dizin mtime'ının çocuk değişince oynadığını ve bu yüzden kimliğe dahil edilmediğini belirtir (cleanup.rs:104–106). Tarama ile temizlik arasında uygulama bir çocuğu değiştirirse öğe "kalıntı taramadan sonra değişti" ile reddedilir ve E3 nedeniyle yeniden denenemez. Çalışma zamanında ne sıklıkla olduğu ölçülmedi (6. bölüm).
- Etiket: Kapsam içi.

**P07-E9 · Orta · Kaldırma sonucu kalıcı bir özet olarak saklanmıyor** (Görev 10)
- Sonuç bandı 4 sn sonra kapanır; yalnız "İlk sorun" gösterilir (app.js:3619–3626). `persistence::record_batch` her öğe için ayrı `HistoryEntry` yazar (persistence.rs:310–319); İstatistik tablosu son 15 satırı gösterir, hepsi "Uygulama Kaldırma · Uygulama · boyut · Başarılı" (app.js:4296–4308). Bir uygulama + 14 kalıntılık tek kaldırma tabloyu doldurur, ad yok, kalıntı/uygulama ayrımı yok, başarısız öğe kaydedilmez, silme biçimi (`HistoryEntry.disposal`) DTO'ya hiç taşınmaz (quick.rs:426–435).
- Etiket: Kapsam içi.

**P07-E10 · Orta · "Çöp'ten geri alınır" metinleri ile gerçek Çöp adı/konumu uyuşmuyor** (Görev 10)
- Birincil yol öğeyi `rename` ile `.Trash/maccare-<pid>-<n>-<ad>` olarak taşır (cleanup.rs:198–203); "Geri Koy" üstverisi yazan kod yok (grep: yalnız cleanup.rs:328 yorumu Finder yolunun "Put Back" çalıştığını söyler). Yani tutarsızlık var: yalnız macOS App Management reddinde Finder'a düşen uygulama paketinin "Geri Koy"u çalışır; kalıntılar ve normal kaldırılan paketler `maccare-…` adıyla kalır, özgün konum hiçbir yerde kaydedilmez. UI metinleri: index.html:2082 ("Finder'dan geri alınır"), app.js:966 (`MODE_TAIL`: "Çöp Sepeti'nden geri alınabilir").
- Finder'ın bu öğede "Geri Koy" gösterip göstermediği çalışma zamanı konusudur (6. bölüm).
- Etiket: Kapsam içi.

**P07-E11 · Orta · Kalıntılar parça parça seçilemiyor; veri içeren konumlar önbellekle aynı torbada ve varsayılan açık** (Görev 2)
- Modalda tek anahtar var ("Kalıntıları da temizle", `toggle.checked = true`; app.js:3509, index.html:2655); satırlar yalnız listelenir (app.js:3534–3537) ve istemci tüm indeksleri gönderir (app.js:3597–3601). `Destek dosyaları`, `Kapsayıcılar`, `Paylaşılan dosyalar` (belge, oyun kaydı, kütüphane içerebilir) ile `Önbellekler` ayrı ele alınmıyor; "veri içerebilir" uyarısı yok. `clean_app_leftovers` zaten `indexes` aldığından seçimi backend desteklerken UI sunmuyor. Varsayılan silme biçimi kalıcı ise kırmızı pencere uyarır (app.js:3514–3527) ama içerik ayrımı yine yok.
- Etiket: Kapsam içi.

**P07-E12 · Orta · Başlangıç listesi uygulama adı yerine etiketten türetilmiş ad gösteriyor; yalnız LaunchAgent alt kümesi** (Görev 7)
- `friendlyStartupName` etiketi sözcüklere bölüp ilk ikisini alır (app.js:3772–3776): `com.google.keystone.agent` → "Google Keystone". `StartupItemDto` `program` alanı taşımaz (system.rs:13–21) ve satırda yalnız plist yolu `title`'dadır (app.js:3784–3796), yani hangi uygulamaya ait olduğu görünmez. Uygulamalar listesindeki bir uygulamayla bağ kurulmuyor.
- Bölüm başlığı "Uygulamaların başlangıç öğeleri" (index.html:2191) kapsamlı bir envanter izlenimi verir; uyarı metni aynı ekranda ama sonuç bölgesinin altında (index.html:2209–2212). Boş durum kartı "Apple servisleri yalnız listelenir" der (index.html:2174); oysa `/System/` yolundaki öğeler gizlenir (app.js:3808) ve yalnızca "macOS'un kendi N hizmeti gizlendi" notu çıkar.
- Etiket: **PLANLI (alt proje 6)** Giriş Öğeleri envanteri için; etiket/uygulama adı eşlemesi Kapsam içi. AGENTS kuralı: tam Giriş Öğeleri envanteri iddia edilemez, bu yüzden metin düzeltmesi güvenlidir.

**P07-E13 · Orta · Uygulama taramasında iç klasörler ve atlanan paketler; sahte ilerleme, iptal yok** (Görev 1)
- `scan` yalnız kök klasörün doğrudan `.app` çocuklarını inceler (scanner/apps.rs:50–75); `/Applications/Utilities/…`, `Adobe …/Adobe ….app` gibi alt klasörler görünmez. Sembolik bağlantı paketler reddedilir (scanner/apps.rs:106–112) ve bu `issues`'ta kalır (E2). Tarama durumu zamanlayıcıyla dönen sabit metinlerdir (app.js:183–205: 900 ms'de bir `SCAN_STAGES`), gerçek ilerleme ya da iptal düğmesi yok; `scan_apps` iptal bayrağını hep `false` verir (apps.rs:77).
- Etiket: Kapsam içi.

**P07-E14 · Orta · "Kaldır"a basınca kalıntı taraması sırasında hiçbir geri bildirim yok** (Görev 2, 5)
- `uninstallWithLeftovers` ilk satırda `scan_app_leftovers`'ı bekler; düğme `setButtonBusy` yalnız onaydan sonra (app.js:3571–3581). `guarded` ikinci tıklamayı sessizce yutar (app.js:3710–3718). Kalıntı tarama büyük kapsayıcılarda saniyeler sürebilir (her dizin için ayrı yürüyüş: leftovers.rs:272–283); o sürede Zeynep düğmenin çalışmadığını düşünür.
- Etiket: Kapsam içi.

**P07-E15 · Orta · Sistem geneli kalıntılar kapsam dışı kalıyor** (Görev 2)
- Yalnız `~/Library` sabit listesi taranır (leftovers.rs:58–91); `/Library/Application Support`, `/Library/LaunchDaemons`, `/Library/PrivilegedHelperTools` ve paket makbuzları yok. Ev kullanıcısı için Office ve Adobe gibi paketle gelen uygulamalar bunları bırakır. Yardımcı yalnız `SystemCaches/SystemLogs/ExternalTrash` köklerini bilir.
- Etiket: Kapsam içi; **AGENTS kuralını değiştirmeyi gerektirir** ("fixed `~/Library` location list" ve yardımcının sabit kök listesi).

### Düşük

**P07-E16 · Düşük · Reddin nedeni UI'de görünmez; kaldırma başarısızsa "kalıntılara dokunulmadı" denmez** (Görev 3) — app.js:3583–3591, apps.rs:447–451. Etiket: Kapsam içi.

**P07-E17 · Düşük · Kalıcı biçimde kök sahipli paket için teknik ve rehbersiz ret** (Görev 2, 8) — Ön tarama pakette yazılamaz herhangi bir klasörü reddeder: "`<ad>.app: klasöre yazma izni yok; hiçbir şey silinmedi`" (eraser.rs:62–105); uygulama sonucu "`/Applications/…: …`" önekiyle yinelenir (apps.rs:264). Finder'a düşme ve App Management rehberi yalnız Çöp biçiminde vardır (cleanup.rs:344–381; apps.rs:232–252). Hangi paketlerin kök sahipli olduğu 6. bölümde. Etiket: Kapsam içi.

**P07-E18 · Düşük · Süzgeç adları ve "Kişisel" çipi** (Görev 1) — "Uygulamalar klasörü" ve "Kişisel" (index.html:2105–2106) anlam olarak "Sistem/Kullanıcı"dan ayrışır; `~/Applications` çoğu kullanıcıda boş olduğundan "Kişisel (0)" kalır (app.js:3662–3664). Etiket: Kapsam içi.

**P07-E19 · Düşük · Toplu kaldırma yok** (Görev 2) — Backend `selection: Vec<String>` alır (apps.rs:286–295) ama UI tek uygulama gönderir (app.js:3583); tek global `LEFTOVERS` yuvası aynı anda tek incelemeyi tutar (apps.rs:330). Çok uygulama deneyen kullanıcı için zahmetli. Etiket: Kapsam içi.

**P07-E20 · Düşük · Kendini kaldırma ve aynı kimlikli başka kopya** (Görev 2, 8) — MacCare kendi `.app`'i için de "Kaldır" sunar; `Application Support/MacCare` adla eşleşir ve çalışan yardımcının (`com.maccare.helper`) kaydı yetim kalır; hiçbir öz-koruma yok (apps.rs ve leftovers.rs'de `com.maccare` yok). `~/Applications` ve `/Applications`'ta aynı kimlikli iki kopya varken biri kaldırılınca paylaşılan kalıntılar silinir (başka yüklü kopya denetlenmez). Etiket: Kapsam içi.

**P07-E21 · Düşük · Küçük erişilebilirlik ve metin boşlukları** (Görev 2, 7) — `#appLeftoverList` `aria-label`'sız (index.html:2661); kalıntı taraması hata nedeni (`scan.error`) gösterilmez, yalnız "Kalıntılar taranamadı" (app.js:3506); taşınan LaunchAgent plist'i yüklü işi durdurmaz, oturum kapanana kadar çalışmaya devam eder (kalıntı yalnız dosyayı taşır: cleanup.rs:73–102). Etiket: Kapsam içi.

### Eksiklik dizini (önem · görev · etiket)

| ID | Önem | Görev | Etiket |
|---|---|---|---|
| E1 | Yüksek | 4 | Kapsam içi (AGENTS değişikliği ister) |
| E2 | Yüksek | 2, 8, 9 | Kapsam içi |
| E3 | Yüksek | 2, 10 | Kapsam içi |
| E4 | Yüksek | 6 | PLANLI (alt proje 6) |
| E5 | Yüksek | 8 | Kapsam içi |
| E6 | Orta | 5 | Kapsam içi |
| E7 | Orta | 9 | Kapsam içi |
| E8 | Orta | 2 | Kapsam içi |
| E9 | Orta | 10 | Kapsam içi |
| E10 | Orta | 10 | Kapsam içi (AGENTS metni güncellenir) |
| E11 | Orta | 2 | Kapsam içi |
| E12 | Orta | 7 | PLANLI (alt proje 6) + Kapsam içi |
| E13 | Orta | 1 | Kapsam içi |
| E14 | Orta | 2, 5 | Kapsam içi |
| E15 | Orta | 2 | Kapsam içi (AGENTS değişikliği ister) |
| E16–E21 | Düşük | 1, 2, 3, 7, 8 | Kapsam içi |

KAPSAM DIŞI (bilinçli) etiketi taşıyan bir eksiklik yok: Zeynep'in 10 görevi ağ, bulut, telemetri, Recuva ya da Speccy gerektirmiyor.

## 4. Geliştirme önerileri

| ID | Öneri | Fayda | Efor | Dokunulacak dosyalar | Güvenlik kuralı notu | İlgili eksiklik |
|---|---|---|---|---|---|---|
| P07-G1 | Kalıntı taramasını dürüst göster: `issues`, "N konum okunamadı" bandı, atlanan klasör sayısı; açılamayan dizini `issues`'a yaz, `estimate`'in `complete`ini boyuta "≥" ekiyle yansıt | Yüksek: yanıltıcı "Kalıntı bulunamadı"yı bitirir | S | `ui/app.js` (3506–3576), `src/scanner/leftovers.rs` (273–283), `src/tauri_commands/apps.rs` (DTO), `tests/leftovers.rs`, `tests/ui_contract.rs` | Çelişki yok; salt okunur | E2, E6 |
| P07-G2 | Kaldırma sonrası kalıcı özet paneli (uygulama + her kalıntı: durum, biçim, nereye gitti) ve başarısızlar için "Yeniden dene": tarama durumunu yalnız başarılı öğeler için tüket, başarısızları sakla | Yüksek: sonuç ve yeniden deneme | M | `src/tauri_commands/apps.rs` (430–492), `ui/app.js` (3571–3629), `ui/index.html`, `tests/leftovers.rs`, `tests/ui_contract.rs` | `app_still_present` ve dev/ino doğrulaması korunmalı; yeniden denemede tarama kimliği ve onay yeniden alınmalı | E3, E9 |
| P07-G3 | Kalıntı satırlarına tek tek onay kutusu, kategoriye göre gruplama; "veri içerebilir" rozeti (Destek dosyaları, Kapsayıcılar, Paylaşılan dosyalar) ve bu gruplar için varsayılan kapalı | Yüksek: kullanıcı verisini yanlışlıkla silmeyi azaltır | M | `ui/app.js` (3496–3569, 3597–3601), `ui/index.html` (2651–2670), `tests/ui_contract.rs` | AGENTS "yalnız kullanıcının seçtiği" kuralını güçlendirir; backend `indexes` zaten destekliyor | E11 |
| P07-G4 | Toplam alanı göster: modal başlığında tek "Toplam: X" satırı, satırda isteğe bağlı "Library verisini hesapla"; `complete=false` için "≥"/"yaklaşık" | Orta | S–M | `ui/app.js` (3506–3508, 3695), `src/tauri_commands/apps.rs` | Salt okunur tarama; tarama kullanıcı eylemiyle başlar | E6, E14 |
| P07-G5 | Son kullanım: `kMDItemLastUsedDate` (Spotlight, `MDItem` ya da `mdls -raw`) → `AppDto.lastUsedUnixSeconds: Option<u64>`; "Son kullanım" sıralaması ve "8 aydır açılmadı" rozeti; veri yoksa "bilinmiyor". `docs/feature-map.md`'deki "güvenilir API yok" cümlesi güncellenmeli | Yüksek: Zeynep'in 6. görevi | M | `src/scanner/apps.rs` ya da yeni salt okunur sağlayıcı, `src/tauri_commands/apps.rs`, `ui/app.js` (3673–3681), `ui/index.html` (2111–2115), `tests/ui_contract.rs`, `docs/feature-map.md` | Salt okunur, yerel; sahte sağlayıcıyla test (gerçek Spotlight'a testte dokunma) | E4 (PLANLI alt proje 6) |
| P07-G6 | Apple/korunan uygulamalar: `/System/Applications`'ı salt okunur "macOS uygulamaları" grubu olarak kilit rozetiyle listele ("macOS'a ait; kaldırılamaz"); `/Applications` içinde `com.apple.*` için "Apple uygulaması: kalıntılarına MacCare dokunmaz" metni; modalda "Kalıntı bulunamadı" yerine doğru metin | Yüksek: Görev 8 | S–M | `src/tauri_commands/apps.rs` (kökler), `ui/app.js` (3506–3508, 3659–3700), `ui/index.html` (2069–2084) | `com.apple.*` kuralı (AGENTS) aynen korunur; yeni grupta Kaldır düğmesi olmaz | E5 |
| P07-G7 | "Silinmiş uygulama kalıntıları" akışı: kullanıcı tetikli; ayrıca (a) elle paket kimliği girişi (`is_matchable_bundle_id` doğrulaması), (b) Çöp'teki `.app`'ten kimlik okuma (Tam Disk Erişimi kapısı), (c) `~/Library` sabit konumlarından yüklü uygulama kümesinde karşılığı olmayan üçüncü taraf kimlikler | Yüksek: Görev 4 | L | `src/scanner/leftovers.rs`, `src/tauri_commands/apps.rs`, `ui/index.html`, `ui/app.js`, `tests/leftovers.rs` | **AGENTS kuralını değiştirmeyi gerektirir:** kalıntı temizliği "kaldırma onayından sonra" ile ve `~/.Trash` açma üç işlemle sınırlı; "bundle yerindeyken temizleme yok" kuralı yüklü kümeyle korunmalı | E1 |
| P07-G8 | Çalışan uygulama denetimi (bundle kimliğiyle çalışan uygulamalar): modalda "Uygulama açık; önce çıkış yapın" uyarısı, çıkış yapmadan devam seçeneği | Orta: çalışan uygulamanın yeniden yazdığı dosyaları ve mtime reddini azaltır | S–M | `src/tauri_commands/apps.rs`, `ui/app.js` (3496–3569) | Salt okunur sorgu; uygulamayı MacCare kapatmaz | E8 |
| P07-G9 | Çöp adı ve geri alma: hedef önce özgün ad (`EEXIST`'te benzersiz ek, mevcut `rename_exclusive` korunur), "Çöp Sepeti'ni Finder'da göster" düğmesi; kısa vadede metni dürüstleştir ("Çöp Sepeti'nde; Finder'da 'Geri Koy' çalışmayabilir") | Orta | S (metin) / M (ad) | `ui/index.html` (2082), `ui/app.js` (966), `src/cleanup.rs` (198–203) | AGENTS'ta "`.Trash/<unique>`" ifadesi güncellenmeli; kimlik doğrulama (`lstat_identity`) ve no-clobber aynen kalır | E10 |
| P07-G10 | Başlangıç satırı başlığı olarak uygulama adı (`program` yolundan `.app` adı), DTO'ya `program`/`appName`; bölüm başlığı ve boş durum kartı metinlerini gerçeğe uydur | Orta | S | `src/tauri_commands/system.rs` (13–21, 59–80), `ui/app.js` (3772–3796), `ui/index.html` (2174, 2191) | `launchctl enable/disable` kuralı değişmez; Giriş Öğeleri iddiası yapılmaz | E12 (PLANLI alt proje 6) |
| P07-G11 | Uygulama taramasında bir seviye alt klasör (`Utilities`, `Adobe …`), atlanan paket sayısı bandı, gerçek ilerleme ve iptal | Orta | M | `src/scanner/apps.rs`, `src/tauri_commands/apps.rs`, `ui/app.js` (183–205, 3720–3731) | Yetenek-göreli, sembolik bağlantıyı izlemeyen yürüyüş korunur | E13 |
| P07-G12 | "Kaldır" tıklanınca kalıntı taraması için `aria-busy`/"Kalıntılar aranıyor…" ve ikinci tıklamayı yutmak yerine düğmeyi devre dışı bırak | Orta | S | `ui/app.js` (3571–3577, 3710–3718) | Yok | E14 |
| P07-G13 | İstatistik geçmişine silme biçimi, öğe adı ve başarısız sayısı ekle; sabit "Başarılı" etiketini kaldır; bir kaldırma işlemini tek satırda grupla (uygulama + N kalıntı) | Orta | M | `src/persistence.rs` (`HistoryEntry` serde varsayılanlarıyla), `src/tauri_commands/quick.rs` (426–435), `ui/app.js` (4296–4308) | Yerel istatistik gizlilik tercihine bağlı kalmalı; yalnız `~/Library/Application Support/MacCare` | E9 |
| P07-G14 | Kalıcı biçimde kök sahipli paket reddine rehber metin ("Bu uygulama yönetici sahipli; Çöp Sepeti biçimini deneyin") ve çift yol öneki düzeltmesi | Düşük | S | `src/tauri_commands/apps.rs` (264), `src/eraser.rs` (70–105), `ui/app.js` (3590) | `eraser.rs` ön tarama kuralları gevşetilmez | E17 |
| P07-G15 | Kendi `.app`'ine ve aynı kimlikli başka kopyası olan uygulamalara karşı uyarı/engel | Düşük | S | `src/tauri_commands/apps.rs`, `ui/app.js` | Kimlik denetimi salt okunur | E20 |

Uygulama sırası önerisi: G1 → G6 → G10 → G12 → G3 → G2 → G5 → G4 → G13 → G7. Önce yanıltan metinler ve kolay kazanımlar, sonra yapı gerektirenler.

### Kabul ölçütleri (öncelikli öneriler için, test-önce yazılabilir)

- **G1:** (a) `Library/Containers` içinde okunamayan bir dizin varsa tarama DTO'sunda `issues` doluysa modal "Kalıntı bulunamadı" demez, "N konum okunamadı" der; (b) `open_dir` başarısız olan girdi `issues`'a düşer, sessizce atlanmaz; (c) `estimate` `complete=false` döndüğünde boyut "≥" ile yazılır. Test: `tests/leftovers.rs` içinde izni kaldırılmış geçici dizin (gerçek `~/Library`'ye dokunmadan) ve `tests/ui_contract.rs` içinde `scan.data.issues` kullanımı.
- **G2:** Tek tek taşıma hatası olduğunda `clean_app_leftovers` yalnız başarısız indeksleri sakladığı yeni durum kimliğiyle döner; UI "N kalıntı taşınamadı, yeniden dene" düğmesi gösterir; ikinci denemede `app_still_present` yine denetlenir. Özet paneli, Zeynep kapatana kadar açık kalır (4 sn'lik bant yerine).
- **G3:** Varsayılan açık kategoriler: Önbellekler, Tercihler, Günlükler, Pencere durumu, Ağ önbelleği, Web verileri, Çerezler, Başlatılan hizmetler; varsayılan kapalı: Destek dosyaları, Kapsayıcılar, Paylaşılan dosyalar, Betikler. Gönderilen `indexes` yalnız işaretli satırlardır; modal özeti "Seçilen: N / Toplam: M (X)" gösterir.
- **G5:** `AppDto.lastUsedUnixSeconds` bilinmiyorsa `None`; sıralama "Son kullanım" seçildiğinde bilinmeyenler listenin sonunda ve "bilinmiyor" rozetiyle durur; sağlayıcı sahte bir `trait` ile test edilir.
- **G6:** `/System/Applications` satırlarında Kaldır düğmesi hiç render edilmez; kilit rozetinin `aria-label`'ı "macOS'a ait uygulama, kaldırılamaz" der; `com.apple.*` için modal metni "Apple uygulamalarının kalıntılarına MacCare dokunmaz" der.
- **G7:** Elle girilen kimlik `is_matchable_bundle_id` ile doğrulanır; kimliğe karşılık gelen bir `.app` yüklüyse (Uygulamalar klasörleri ve alt klasörleri) liste boş döner ve gerekçe yazar; temizlik yine ayrı onaydan ve silme biçimi seçiminden geçer.

## 5. Kod/çalışma zamanı riskleri

- **Yanıltıcı başarı:** Kalıntı taramasının hataları atılıyor (E2); boyutlar yaklaşık olduğu hâlde kesin yazılıyor (E6); geçmiş tablosu her satırı "Başarılı" gösteriyor (app.js:4306).
- **Veri kaybı (kullanıcı verisi):** Kalıntı anahtarı varsayılan açık ve hepsi ya da hiçbiri; `Destek dosyaları`, `Kapsayıcılar` ve `Paylaşılan dosyalar` belge ya da oyun kaydı içerebilir. Çöp biçiminde geri dönüş mümkün (elle, E10), kalıcı ve güvenli silmede geri dönüş yok; kırmızı pencere yalnız genel uyarı verir (E11).
- **Yetim durum:** Kalıntı kilidi ve tarama yuvası global tek yuva (`LEFTOVERS`); `Vazgeç` ile bırakılan tarama durumu bellekte kalır, bir sonraki tarama onu üzerine yazar (zararsız ama temizlenmez; apps.rs:330, 400–410).
- **İstatistik:** "Kazanılan Alan" Çöp'e taşınan baytları da sayar (apps.rs:269–276, `record_batch` biçimden bağımsız toplar; persistence.rs:310–319); Çöp biçiminde disk alanı Çöp boşaltılana kadar boşalmaz. Başka personaları da ilgilendiren genel bir konu; burada Zeynep'in "ne kadar yer açtım" beklentisini bozar.
- **Güvenlik kuralları:** Kaldır ve kalıntı akışı her çağrıda seçilen `mode`'u gönderiyor (app.js:3583, 3597–3601); kalıntı temizliği uygulama yerindeyken reddediliyor; `com.apple.*`, sembolik bağlantı ve aygıt geçişi dışlanıyor. Bu zincirde kural ihlali görmedim.

## 6. Doğrulanmadı / ölçülemedi

- Hiçbir akış gerçek pencerede çalıştırılmadı (uygulamayı açmak yasak): görsel düzen, koyu mod, dar pencere, VoiceOver ve klavye akışı ölçülmedi.
- E2'deki sessiz atlamanın gerçekte hangi koşulda tetiklendiği: macOS Sonoma ve sonrasında başka uygulamaların `Containers`/`Group Containers` içeriğine erişim izni ya da Tam Disk Erişimi olmayınca `open_dir`'in başarısız olup olmadığı bu ortamda doğrulanamadı. Kod yolu kanıtlıdır (leftovers.rs:273–275), tetikleyici değil.
- Kök sahipli (`root:wheel`) Mac App Store ve pkg paketlerinde Çöp biçiminin `rename` adımında `EACCES` verip Finder yedeğine düşüp düşmediği ve kalıcı biçimin ön tarama reddi (E17); hangi uygulamaların bu durumda olduğu.
- Finder'ın `.Trash/maccare-…` adlı öğede "Geri Koy" gösterip göstermediği (E10) ve Finder yedeğiyle taşınan paketin davranışı.
- Dizin mtime'ının çalışan bir uygulamada kalıntı doğrulamasını ne sıklıkla bozduğu (E8).
- `/Applications/Safari.app` gibi Cryptex bağlantılarının bu makinede sembolik bağlantı olup olmadığı ve listede görünüp görünmediği (gerçek `/Applications`'a dokunulmadı).
- Spotlight `kMDItemLastUsedDate` değerinin güvenilirliği (G5 için gerçek makinede ölçülmeli) ve `launchctl disable` ile Sistem Ayarları › Arka Planda İzin Ver anahtarının ilişkisi (macOS 13+).
- Büyük uygulamalarda (Xcode gibi) tarama süresi; `MAX_ENTRIES` sınırının gerçekte hangi paketlerde aşıldığı.

## 7. En önemli 3 şey

1. "Uygulamayı Çöp'e elle attım, geride ne kaldığını öğrenmek istedim; MacCare'de bunun için hiçbir yol yok ve kaldırmayı MacCare'den yapmasam kalıntılara bir daha ulaşamıyorum." → **P07-E1, P07-G7** (kalıntı akışını yetim kalıntılara ve elle kimliğe açmak, AGENTS değişikliği ister).
2. "'Kalıntı bulunamadı' dedi ama taramanın yarım kaldığını bana söylemedi; temizlik yarım kalınca da tekrar deneyemedim, uygulama listeden kayboldu." → **P07-E2, P07-E3, P07-G1, P07-G2**.
3. "Hangi uygulamayı bir yıldır açmadığımı ve bir uygulamanın tüm Library verisiyle birlikte ne kadar yer tuttuğunu tek bakışta göremiyorum; Apple uygulamalarının neden listede olmadığını da kimse söylemiyor." → **P07-E4, P07-E5, P07-E6, P07-G5, P07-G6, P07-G4**.
