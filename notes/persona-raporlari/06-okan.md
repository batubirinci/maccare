# Okan (47, kurum BT yöneticisi, 40 Mac, MDM) — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Okan, 40 Mac'lik bir filoyu MDM ile yönetir ve güvenlik denetimi yapar. MacCare'in yetkili yardımcısını (root LaunchDaemon `com.maccare.helper`), K8/K9 akışlarını, dağıtım ve tanılama yönünü yönetici gözüyle inceler.

İzlenen zincirler (hepsi salt okunur, hiçbir şey çalıştırılmadı):
- Arayüz: `ui/index.html` (Ayarlar yardımcı bloğu 2622-2640, Sistem konumları kartı 1279-1291, `#permissionModal` 2711-2727), `ui/app.js` (izin penceresi 1009-1125, `renderHelperStatus` 1383-1395, `initHelperControls` 1397-1428, Sistem konumları 2046-2168), `ui/permission-logic.js`.
- İstemci: `src/tauri_commands/helper.rs` (kayıt/durum/onarım 331-634, satırlar 636-865, temizlik 867-1082), `src/tauri_commands/system.rs`, `src/tauri_commands/prefs.rs`, `src/persistence.rs`, `src/main.rs`.
- Yardımcı: `src/helper_protocol.rs`, `src/bin/maccare-helper.rs`, `macos/com.maccare.helper.plist`.
- Dağıtım/belge: `tauri.conf.json`, `Info.plist`, `Cargo.toml`, `tools/build-app.sh`, `README.md`, `AGENTS.md`, `docs/feature-map.md`, `docs/superpowers/plans/2026-10-20-guvenlik-modeli-kalici-silme.md` (P-satırları), `tests/helper_client.rs` (yalnız okuma).

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | Yardımcının durumunu görmek (kayıtlı/kayıtsız/onay bekliyor) | 🟡 Kısmi | `index.html:2634-2639` (`#helperStatusText` + 4 düğme) → `app.js:1397-1411` `helper_status` → `helper.rs:610` → `status_for` 529-543 → `status_with` 355-414 → `renderHelperStatus` `app.js:1383-1395`, metin tablosu 1375-1380 | `notRegistered` ile `notFound` aynı "verilmedi" (1378-1379): kayıt hiç yapılmamış mı, pakette plist mi yok, ayırt edilmez. `dto.version` döner ama ekrana yazılmaz; `rule_ready` yalnız bozukken görünür. Kart başlıksız, "Gizlilik & Depolama" altında (`index.html:2614`). Reddedilen istemci "yardımcı çalışmıyor" diye görünür (E1). |
| 2 | "Arka planda izin ver" yokken sistem konumu temizlemeyi denemek, K9 penceresi | ✅ Tam (kodla; çalışma zamanı doğrulanmadı) | Ölç `app.js:2109-2112` → satır `needsAdmin` (`helper.rs:770,782`) → `grantAndRemeasure` 2106 → `requestPermission('helper')` 1044 → `open()` 1028-1031 → `register_helper` `helper.rs:615` → `register_now` 465-479 `open_login_items` → yoklama `app.js:1101` → `finish(true)` → yeniden ölç. Temizle yolu: `app.js:2136` `invokeWithPermission` → `permission-logic.js:23,27-45`; önek eşliği `helper.rs:43,939` ↔ `permission-logic.js:20`. | Onaysızken "Temizle" düğmesi hiç çıkmaz, yerine "İzin ver" görünür; akış çalışır. Pencere yalnız `granted` değerini yoklar, gerçek nedeni (`issue`) göstermez; durum bayat kayıt ya da reddedilen istemci ise yönerge yanlış (E1, E8). |
| 3 | `/Library/Caches` ve `/Library/Logs` boyutlarını ölçüp satırları görmek | 🟡 Kısmi | Kart `index.html:1279` `data-scan-results` (1159) içinde, bölge 1292'de kapanır; `app.js:2089-2104` → `scan_system_roots` `helper.rs:1044` → `scan_system_roots_with` 758-801 (`Size` + `list_items` 808-838) → `renderSystemRoots` `app.js:2071-2088` | Kart yalnız bir kullanıcı hızlı taraması bittikten sonra görünür; boşta metin yalnız `~/Library` köklerini anlatır, sistem konumları hiç geçmez (E5). Satır yalnız "yol · N öğe · toplam bayt"; öğe adları yalnız onay penceresinde, öğe başına boyut hiçbir yerde yok (E6). Ölçüm başarısızlığı "Yönetici izni gerekli" diye görünür (E1). |
| 4 | Sistem konumundan bir öğeyi silmek: parola/Touch ID, iptal, süresi dolan yetki | 🟡 Kısmi | `app.js:2113-2168` (onay `showConfirmModal` 2125, `allowTrash:false`) → `clean_system_root` `helper.rs:1061` → `clean_system_root_with` 895-1040: `Ping` 924-943 → `acquire` 945 → `Erase` döngüsü 948-1020, yenileme 968-994; yetki `SecAuthorizer` 297-329 | Tek öğe seçilemez: `items: row.items` tüm satırı gönderir (`app.js:2136`). İptal akışı doğru ("Yönetici izni verilmedi; hiçbir öğe silinmedi.", `helper.rs:206`) ama kırmızı hata bandı olarak çıkar (`app.js:2142-2146`). İkinci süre dolumunda "yönetici izni yenilenemedi" denir (E11). |
| 5 | Güncelleme/yeniden kurulumda kaydın bayatlaması ve `repair_helper` | 🟡 Kısmi | `status_with` `helper.rs:396-407` (`enabled` + `NotConnected/NotFound/ConnectionRefused` → `needs_repair`) → `app.js:1028-1031` `needsRepair ? repair_helper` → `repair_with` `helper.rs:495-513` (unregister → 1 sn → register) | Onarım yalnız modal "İzin ver"i ile çalışır; Ayarlar metni hangi düğmeye basılacağını söylemez (`helper.rs:351`). Sürüm uyuşmazlığı `needs_repair` sayılmaz, temizlik engellenmez (E8). MDM güncellemesi sonrası her Mac'te bir kullanıcının uygulamayı açıp elle onarması gerekir; başsız yol yok (`main.rs:34-70`). |
| 6 | MDM ile dağıtım: imza/noter, paket kimliği, PPPC uyumu | ❌ Yok | `tauri.conf.json:23` `signingIdentity "-"`, `:15-17` yalnız `app`, `:8-11` ve `:25` yardımcı tek mimari; `README.md:156-158`, `docs/feature-map.md:105-107` ("Gatekeeper reddeder"); `tools/build-app.sh:41,78`; `helper_protocol.rs:49-50` sabit yol/kimlik | İmzalı/notarize paket, `.pkg`, PPPC ve Yönetilen Giriş Öğeleri yönergesi yok; kimlik `com.maccare.desktop` tutarlı ama ikinci bir derleme betiği başka kimlik üretir (E4). |
| 7 | Sorun tanılama: günlük dosyası, hata kodları, destek paketi dışa aktarma | ❌ Yok | `maccare-helper.rs:8-12` ("StandardErrorPath bilinçli olarak yok", "tanı günlüğü yok"); `helper_protocol.rs:259,369,646` yalnız `eprintln!`; `app.js:132` yalnız `console.warn`; `Cargo.toml:27` `devtools` özelliği yok | Yardımcı hiçbir şey kaydetmez; uygulamada günlük, hata kodu, "tanılama bilgisini kopyala" ya da destek paketi yok (E2). |
| 8 | Soket sınırı: standart kullanıcı denemesi ve mesajı | ⚠️ Riskli/Hatalı (sınır doğru, mesaj yanıltıcı) | `helper_protocol.rs:220-223` `authorize` → "yönetici değil"; `serve_connection` 582-583 → `Response::fail("yönetici izni geçersiz: yönetici değil")` → istemci `SocketTransport::call` `helper.rs:107-110` → `status_with` 380-386 / `scan_system_roots_with` 781 / `clean_system_root_with` 933-937 | Ayarlar: "Yönetici izni: kayıtlı ama yardımcı çalışmıyor — yönetici izni geçersiz: yönetici değil". Satırlar: "Yönetici izni gerekli" + "İzin ver" (neden gizli), `Ölç` modalı otomatik açar ve modal 5 dk boşuna yoklar. Temizlikte küçük harfli ham ret metni (E1, E7). |
| 9 | Güvenlik modelini belgeden doğrulamak (kural, `com.apple*`, ≥2 bileşen) | 🟡 Kısmi | AGENTS "Privileged helper" maddesi ile `helper_protocol.rs:220-238,314-330`, `maccare-helper.rs:60-69,168-223,404-415,637-682`, `helper.rs:895-1040,808-838` satır satır eşlendi (bkz. Bölüm 5 sonu) | Güvenlik açısından belirleyen her iddia kodla birebir. Üç ifade farkı var (`com.apple*` ve `com.apple.*`, "bilinmeyen anahtar" ve dokuz yok sayılan anahtar, `/Volumes` listeleme istisnası) ve yöneticiye dönük tek belge yok; doğrulamak için AGENTS.md ve 5000 satırlık plan okunmalı (E12). |
| 10 | Ayarları (varsayılan silme biçimi, eşikler) yönetilen tercih/profille kilitlemek | ❌ Yok | `persistence.rs:21-35,183-215` kullanıcıya ait `preferences.toml`; `prefs.rs:82-84` yalnız `.value`; `mod.rs:50-56` `resolve_mode`; depoda `CFPreferences/NSUserDefaults/managed` araması sonuçsuz | Yönetilen tercih katmanı, kilit, "kuruluşunuz yönetiyor" göstergesi yok; Kaydet MDM'in bıraktığı dosyayı ezer (E3). |

Sayım: ✅ 1 · 🟡 5 · ❌ 3 · ⚠️ 1.

### Zincir ayrıntıları (görev 2, 4, 8)

Görev 2, K9 (onay yok, kayıt `requiresApproval`):
1. `Ölç` → `scan_system_roots`: yardımcıya bağlanılamaz (`Err(_)`) → `needs_admin` true ve `issue = "Yönetici izni gerekli"` (`helper.rs:782`).
2. `app.js:2111` `rows.some(needsAdmin)` → `requestPermission('helper')`; "İzin ver" → `helper_status` (`needsRepair` false) → `register_helper`.
3. `daemon.register()` "Operation not permitted" döner, durum `requiresApproval` → `open_login_items()` Giriş Öğeleri'ni açar (`helper.rs:471-472`).
4. Kullanıcı anahtarı açar → `helper_status` 2 sn aralıkla: kayıt `enabled` ve ping `ok` → `granted` → pencere kapanır → ölçüm yinelenir.
5. Atlanan durum: kullanıcı ölçtükten sonra izni kapatırsa "Temizle" onayından sonra `Err("Yönetici izni gerekli: yardımcı kayıtlı değil ya da çalışmıyor; ...")` döner (`helper.rs:939-941`), `permissionKindOf` önekle eşler, pencere açılır, izin gelince aynı komut aynı parametrelerle yinelenir (`permission-logic.js:38-45`).

Görev 4, K8 (parola/Touch ID):
1. Onay: `showConfirmModal({disposal:true, allowTrash:false})`; menü Kalıcı sil/Güvenli sil (`app.js:2125-2131`); Çöp biçimi `helper.rs:904-910` ile reddedilir.
2. `ping` (`ok` ve `rule_ready != false`) → `authorizer.acquire()`: `AuthorizationCopyRights(InteractionAllowed|ExtendRights)` (`helper.rs:314-322`); iptal `-60006`, ret `-60005` metinleri `helper.rs:199-213`.
3. Her öğe için tek `Erase` bağlantısı; yardımcı `check_right` → `AuthorizationCopyRights` etkileşimsiz (`maccare-helper.rs:341-375`). 300 sn dolunca `-60007` → "yetki geçersiz" → bir kez yeni parola (`helper.rs:968-994`), ikinci doluma işlem durur.
4. Sonuç: `attempted` satırdan düşer, iptal/durmada kalan öğeler satırda kalır (`app.js:2147-2168`, `helper.rs:1080`).

Görev 8, standart kullanıcı:
1. Soket 0666 (`plist:19-20`); `getpeereid` root → bağlantı kurulur.
2. `verified_peer` → `authorize` ilk koşulda reddeder (`helper_protocol.rs:221-223`), yardımcı tek `Response` satırı yazar; imzaya hiç bakılmaz (`maccare-helper.rs:493-496`).
3. İstemci ilk satırı `Challenge` diye çözemeyince `Response` olarak okur (`helper.rs:108-110`); `status_with` metni `issue`'ya, `scan_system_roots_with` satır `issue`'suna (gizli), `clean_system_root_with` doğrudan `Err`'e koyar.

## 3. Eksiklikler

**P06-E1 · Yüksek · `needsAdmin` "izin yok" ile "yardımcı bu isteği reddetti/ölçemedi" durumunu birleştirir; neden gizlenir, ölçümden sonra çözülemeyen izin penceresi açılır.**
- `scan_system_roots_with`: `needs_admin` varsayılan `true`; yalnız başarılı `Size` yanıtı onu `false` yapar. `Ok(response)` ret yanıtı sadece `issue` yazar (`helper.rs:770,776-783`). Standart kullanıcıda ("yönetici izni geçersiz: yönetici değil"), kod imzası/yol reddinde ("beklenmeyen istemci"), ölçüm bütçesi aşımında ("ölçüm sınırı aşıldı", `helper_protocol.rs:56-57,498-504`) ya da harici Çöp'ün sahiplik/yerellik reddinde bu satır "Yönetici izni gerekli" olur.
- `systemRowNote` `needsAdmin` iken `issue`'yu göstermez (`app.js:2068`); `renderSystemRoots` aynı satırda "Yönetici izni gerekli" rozeti ve "İzin ver" düğmesi çizer (2075-2080).
- `Ölç` düğmesi `rows.some(needsAdmin)` ise izin penceresini kendiliğinden açar (`app.js:2111`). Pencere `granted = registration==='enabled' && reachable` bekler (`app.js:1033`); ret durumunda `reachable` hiç true olmaz, `waitForPermission` 2 sn aralıkla 5 dk yoklar (`permission-logic.js:15-16,51-60`), ardından genel metin gösterir (`app.js:1104`). Gerçek neden yalnız Ayarlar satırında, o da yanlış cümleyle görünür: `renderHelperStatus` "enabled ama erişilemiyor" için "kayıtlı ama yardımcı çalışmıyor" der (`app.js:1388-1389`); oysa ret yanıtı yardımcının çalıştığını kanıtlar.
- Test yalnız ulaşılamayan yardımcıyı kapsar (`tests/helper_client.rs:222,227`, `unreachable_helper`); ret yanıtının satıra etkisi sınanmıyor. `status_with` ret metnini `issue`'ya yazıyor (`tests/helper_client.rs:550-559`), satır tarafı yazmıyor.
- Etiket: Kapsam içi.

**P06-E2 · Yüksek · Tanılama yok: günlük, hata kodu, destek paketi, kök silme denetim izi.**
- Yardımcı: plist'te `StandardErrorPath` yok, tüm ret ayrıntıları `eprintln!` ile atılır (`maccare-helper.rs:8-12`; `helper_protocol.rs:225-228,259,369,646`). Root sürecin sildiği şey için iz yoktur; `record_stats_or_issue` yalnız tür/kategori/bayt/zaman yazar (`helper.rs:1031-1038`, `persistence.rs:135-146`).
- Yetki hatası ayrıntısı atılır: `check_right` her başarısızlığı tek "yetki geçersiz" yapar (`helper_protocol.rs:645-648`); süre dolumu (-60007) ile kural/kimlik sorunu ayırt edilemez.
- Uygulama: hata biçimi serbest Türkçe `String` (`helper.rs:615-634`); K9 kapısı mesaj önekiyle çalışır (`permission-logic.js:27-31`), yani kod yerine metin protokoldür. Yalnız bilinmeyen yetki hatasında `OSStatus` yazılır (`helper.rs:211`).
- WebView konsolu: `console.warn` (`app.js:132`) ve `Cargo.toml:27`'de `devtools` özelliği yok; yönetici konsola erişemez (release'te erişim ölçülmedi, bkz. Bölüm 6).
- Arayüzde "dışa aktar", "tanılama", "kopyala" ya da `os_log` yok (`rg` sonucu boş; yalnız `maccare-helper.rs:11` yorumu).
- Etiket: Kapsam içi.

**P06-E3 · Yüksek · Yönetilen tercih/yapılandırma profili desteği yok; bozuk ya da dışarıdan bırakılan ayar sessizce ezilir.**
- Tercihler `~/Library/Application Support/MacCare/preferences.toml` içinde, kullanıcıya ait ve Ayarlar'dan serbestçe değişir (`persistence.rs:183-215`; `app.js:4556-4559`). `CFPreferences`/`NSUserDefaults`/`/Library/Managed Preferences` okuması yok; kilitli alan, `allowed_disposal_modes`, "kuruluşunuz yönetiyor" rozeti yok.
- `get_preferences_at` yalnız `.value` döner; `issue` ("Kaydedilmiş ayar sınır dışında; güvenli varsayılanlar kullanılıyor", `persistence.rs:190-196`) arayüze ulaşmaz (`prefs.rs:82-84`). Bozuk/aralık dışı dosyada Ayarlar varsayılanları gösterir (`default_disposal` = Çöp), "Kaydet" dosyanın üstüne yazar; `persistence.rs:295` yüzünden bu durumda istatistik de yazılmaz.
- `resolve_mode` okunamayan tercihte sessizce `Trash`'e düşer (`mod.rs:50-56`).
- Etiket: Kapsam içi (planlı alt projelerde yok).

**P06-E4 · Yüksek · Kurumsal dağıtıma hazır paket ve belge yok.**
- Ad-hoc imza (`tauri.conf.json:23`), noter/Developer ID yok; belgeler "Gatekeeper reddeder" der (`feature-map.md:105-107`, `README.md:156-158`). Hedef yalnız `app` (`tauri.conf.json:15-17`); `.pkg`/`.dmg` yok.
- Yardımcı tek mimariyle paketlenir: `beforeBundleCommand` `--target` vermez, dosya eşlemesi sabit `target/release/maccare-helper` (`tauri.conf.json:8-11,25`). Karma Intel/Apple silikon filoda evrensel paket yönergesi yok.
- `tools/build-app.sh` ikinci bir paket üretir: `CFBundleIdentifier` `org.maccare.OpenSource` (satır 41), yardımcı ikilisi ve LaunchDaemon plist'i kopyalanmaz, imza hataları `|| true` ile yutulur (satır 78). Bu pakette yardımcı ve plist olmadığı için kayıt `notFound` olur; kimlik de `com.maccare.desktop` olmadığından yardımcı o uygulamayı ayrıca "beklenmeyen imza kimliği" ile reddeder (`helper_protocol.rs:231-233`). `AGENTS.md:70` hâlâ bu betiği "release paketi" olarak anar.
- PPPC için gereken TCC hizmetleri hiçbir belgede yok; yalnız `Info.plist:5-12` yorumlarında App Management ve Finder AppleEvents geçer; Tam Disk Erişimi `README.md:103-106`'da. Yardımcı yolu `/Applications/MacCare.app/...` sabit (`helper_protocol.rs:49`); başka konuma kurulum için ayar yok.
- Asgari macOS sürümü ne `tauri.conf.json`'da ne `Info.plist`'te beyan edilmiş.
- Etiket: Kapsam içi (Developer ID geldiğinde `authorize` gereksinimi plan P10-risk'e göre değişir).

**P06-E5 · Orta · "Sistem konumları" kartı hızlı tarama sonuçlarının içinde saklı ve keşfedilemez.**
- Kart `data-scan-results hidden` bölgesinin (`index.html:1159`) içinde (1279-1291); bölge yalnız `start_quick_scan` bittiğinde açılır (`app.js:209-219`). Tüm kategoriler temizlenince `resetScanFlow` bölgeyi yeniden gizler (`app.js:2245`), ölçülmüş satırlar görünmez olur.
- Boş durum metni yalnız kullanıcı köklerini (`~/Library/Caches`, `~/Library/Logs`, geliştirme artıkları) anlatır (`index.html:1128-1150`); sistem konumlarından söz etmez. Hero'daki "geçici sistem günlükleri" (`index.html:1114`) aslında `~/Library/Logs`'tur ve `/Library/Logs` ile karışır. Okan sistem boyutlarını görmek için önce kullanıcı önbelleğini taramak zorundadır.
- Etiket: Kapsam içi.

**P06-E6 · Orta · Sistem konumunda satır tek parça: tek öğe/satıcı seçilemez, öğe boyutu yok.**
- `renderSystemRoots` satır başına tek düğme çizer (`app.js:2078-2080`); onay penceresi tüm öğeleri listeler ve hepsini gönderir (2123-2136). 5000 öğeye kadar liste tek karardır.
- Yardımcı boyutu yalnız kök toplamı olarak döner (`helper_protocol.rs:423-431`, AGENTS: "returns no names"); satıcı klasörü başına boyut istemek protokolü genişletir (AGENTS güncellemesi gerekir). Denetçi "hangi satıcı yer kaplıyor" sorusunu yanıtlayamaz.
- Etiket: Kapsam içi.

**P06-E7 · Orta · Standart kullanıcı kısıtı hem tasarım sınırı hem de açıklanmamış.**
- Kapı "yönetici uid"dir: standart kullanıcı yönetici parolasını bilse bile yardımcı ona hizmet etmez (`helper_protocol.rs:220-223`, `maccare-helper.rs:404-415`). Standart kullanıcılı bir MDM filosunda Sistem konumları özelliği hiç kullanılamaz; belgede ve arayüzde bu sınır "yönetici hesabı gerekir, yöneticinize başvurun" diye anlatılmaz (`README.md:80-86`; `index.html:1283` yalnız "yönetici parolası ya da Touch ID" der).
- Standart kullanıcıya gösterilen cümleler E1'dedir.
- Etiket: Kapsam içi. Yönetici kimliği olmadan yetkiye izin vermek AGENTS kuralını değiştirmeyi gerektirir.

**P06-E8 · Orta · Bayat/uyuşmaz yardımcı için tek tık onarım ve yönlendirme eksik; MDM güncellemesi her Mac'te elle iş çıkarır.**
- Sürüm uyuşmazlığı yalnız `issue` olur (`helper.rs:363-367`); `needs_repair` sadece bağlantı hatasında kurulur (396-407). `granted` true kaldığı için "İzin ver" yalnız durumu yeniden çizer (`app.js:1419-1422`), temizlik eski yardımcıyla sürer (`clean_system_root_with` yalnız `ok` ve `rule_ready` bakar, 926-932). Metin "yönetici iznini yenileyin" iki adım ister (İzni kaldır, İzin ver).
- `STALE_REGISTRATION` metni hangi düğmeye basılacağını söylemez (`helper.rs:351-352`); modal bayat kayıtta da genel "Arka planda izin ver altında açın" yönergesini gösterir (`app.js:1021-1034`), oysa anahtar zaten açıktır.
- AGENTS "durum yalnız açık düğmelerle sorgulanır" kuralı sürece başsız onarım (ör. paket kurulum sonrası betik) konmasını engellemez ama böyle bir giriş yok (`main.rs:34-70`); onarım için bir kullanıcı oturumunda uygulama açılmalıdır.
- Etiket: Kapsam içi (güncelleme yolu PLANLI alt proje 5 ağ/güncelleyici ile ilişkili; onarım ihtiyacı ondan bağımsız).

**P06-E9 · Orta · Kurumsal güvenlik/yönetim aracı günlükleri ve önbellekleri `/Library` altında korumasız listelenir ve silinebilir.**
- Sistem kökünde yalnız `com.apple`/`com.apple.*`, üst düzey dosya, paylaşımlı klasör, başka disk ve bağlantı dışarıda kalır (`helper.rs:821-826`; `helper_protocol.rs:314-341`). Kullanıcı seviyesindeki kalıntı temizliğinde bulunan satıcı denylist'i (`src/scanner/leftovers.rs`, AGENTS) burada yok; EDR/MDM aracı klasörleri için uyarı yok. Gerçek bir filoda hangi satıcı klasörlerinin bulunduğu ölçülmedi.
- Etiket: Kapsam içi.

**P06-E10 · Orta · Durum satırı ham: sürüm, kural, yol ve `notFound` ayrımı yok.**
- Kanıt: görev 1 satırı (`app.js:1375-1395`; `HelperStatusDto` `helper.rs:338-349` alanları gösterilmiyor). Yardımcı sürümü, `rule_ready`, kayıt kaynağı Okan'ın filo envanteri için tek bakışta okunamaz.
- Etiket: Kapsam içi.

**P06-E11 · Düşük · Yetki iptali hata gibi, ikinci süre dolumu yanlış nedenle raporlanır.**
- Kullanıcı parola penceresini iptal edince `Err` döner ve `showInvokeError` kırmızı bant çizer (`helper.rs:945`, `app.js:2142-2146`); kullanıcı kararı hata değildir.
- Yenileme bayrağı işlem başına bir kez (`renewed`, `helper.rs:946,978`); ~10 dakikayı aşan bir toplu silmede ikinci süre dolumu "yönetici izni yenilenemedi" diye yazılır (`helper.rs:979`) ve kalan öğeler atlanır. Kullanıcı doğru parola verdiği halde ikinci doluma kadar işlem sürdüğü için yenileme sayısı tükenmiştir; mesaj bunu söylemez. Onay metni "5 dakikayı aşarsa parola yeniden istenebilir" der (`app.js:2127`), "en çok iki kez" sınırını anmaz.
- Etiket: Kapsam içi.

**P06-E12 · Düşük · Belge-kod ifade farkları; yöneticiye dönük belge yok.**
- AGENTS, README ve `feature-map.md:39` "`com.apple*`" der; kod `com.apple` ve `com.apple.*`'dır, `com.applesoft` bilerek Apple sayılmaz (`helper_protocol.rs:338-341`, `tests/helper_protocol.rs:259-261`).
- AGENTS "`erase_rule_matches` rejects any unknown key" der; kod dokuz güvenlik dışı anahtarı yok sayar (`maccare-helper.rs:205-215`).
- AGENTS yol-tabanlı listeleme istisnasını `list_items/push_children` ile sınırlar; `system_root_paths`/`user_trash` da `/Volumes`'ü yol tabanlı okur (`helper.rs:718-755`).
- README "her silme işleminde parola" der (`README.md:87`); gerçekte işlem başına tek yetki, süresi 300 sn, en çok iki istem.
- Yöneticiye dönük güvenlik/dağıtım/kaldırma belgesi yok; ayrıntı AGENTS.md ve plan P-satırlarında.
- Etiket: Kapsam içi.

**P06-E13 · Düşük · Yardımcıyı kaldırma yarım: onaysız düğme, yetki hakkı kalıntısı, paket kaldırma yönergesi yok.**
- "İzni kaldır" onay istemez (`app.js:1398-1410`); `unregister` çalışan yardımcıyı sonlandırır (`helper.rs:547-549`). Hak tanımı `com.maccare.helper.erase` yetki veritabanında kalır; plan P13 bunu zararsız sayar ve elle `security authorizationdb remove` önerir, arayüzde/README'de yok.
- Etiket: Kapsam içi.

## 4. Geliştirme önerileri

- **P06-G1** · Fayda: Yüksek · Efor: S
  - Ne: `SystemRootDto`'ya ret/ölçüm nedenini ayrı alan olarak taşı (`needs_admin` yalnız bağlantı yok/izin yok); satırda nedeni göster, modalı yalnız gerçek izin eksiğinde aç; durum cümlesinde "çalışıyor ama reddetti" ayrımı.
  - Dokunulacak dosyalar: `src/tauri_commands/helper.rs`, `ui/app.js`, `tests/helper_client.rs`, `tests/ui_contract.rs`.
  - Güvenlik kuralı notu: yalnız mesaj; kural değişmez.
  - İlgili eksiklikler: E1, E7, E10.
- **P06-G2** · Fayda: Yüksek · Efor: M
  - Ne: Yardımcıya `os_log` (ad ve yol içermeyen olay kodu + sayı), `Response`'a sabit hata kodu alanı, Ayarlar'a "Tanılama bilgisini kaydet/kopyala" (uygulama+macOS sürümü, kayıt durumu, ping sürümü, `rule_ready`, son kodlar; `rfd` ile kullanıcı seçer).
  - Dokunulacak dosyalar: `src/bin/maccare-helper.rs`, `src/helper_protocol.rs`, `src/tauri_commands/helper.rs`, `ui/app.js`, `ui/index.html`.
  - Güvenlik kuralı notu: AGENTS "helper returns no names" ve "no telemetry" ile uyumlu olması için günlük yerel, adsız ve kullanıcı tetiklidir; `StandardErrorPath` dosyası 0666 soket yüzünden yasak kalır (`maccare-helper.rs:8-10`); AGENTS'e günlük kuralı eklenmeli.
  - İlgili eksiklikler: E2.
- **P06-G3** · Fayda: Yüksek · Efor: L
  - Ne: Yönetilen tercih katmanı: `com.maccare.desktop` yönetilen anahtarlarını (varsayılan silme biçimi, eşikler, izinli biçim listesi) salt okunur oku; kilitli alanı devre dışı bırakıp "Kuruluşunuz tarafından yönetiliyor" göster; `get_preferences`'ta `issue` göster; Kaydet yönetilen alanı yazmasın.
  - Dokunulacak dosyalar: `src/persistence.rs`, `src/tauri_commands/prefs.rs`, `src/tauri_commands/mod.rs`, `ui/app.js`, `ui/index.html`.
  - Güvenlik kuralı notu: AGENTS "preferences only under Application Support" ve "kullanıcı biçimi her işlemde seçer" kurallarını değiştirmeyi gerektirir (yalnız okuma kaynağı eklenir, biçim seçeneklerini daraltır; yazma yeri aynı kalır).
  - İlgili eksiklikler: E3.
- **P06-G4** · Fayda: Yüksek · Efor: L
  - Ne: Dağıtım paketi: Developer ID imzası + noter betiği, `.pkg` hedefi, evrensel (`--target`) yardımcı, `minimumSystemVersion`, `docs/yonetici-rehberi.md` (PPPC: Tam Disk Erişimi, App Management, Finder AppleEvents; yardımcı Giriş Öğeleri onayı; `/Applications` zorunluluğu; kaldırma), `tools/build-app.sh` silinir ya da uyarılır, `AGENTS.md:70` düzeltilir.
  - Dokunulacak dosyalar: `tauri.conf.json`, `Info.plist`, `tools/`, `README.md`, `docs/`.
  - Güvenlik kuralı notu: Developer ID ile `authorize` gereksinimi plan P10-risk'teki tek satırlık gereksinime çevrilir (kod değişikliği, AGENTS "ad-hoc" ifadeleri güncellenir).
  - İlgili eksiklikler: E4, E12.
- **P06-G5** · Fayda: Orta · Efor: S
  - Ne: "Sistem konumları" kartını `data-scan-results` dışına al (Hızlı Temizlik boş durumunda görünür) ve boş durum metnine bir cümle ekle.
  - Dokunulacak dosyalar: `ui/index.html`, `ui/app.js`.
  - Güvenlik kuralı notu: ölçüm yine yalnız düğmeyle başlar (AGENTS: gezinme tarama başlatmaz).
  - İlgili eksiklikler: E5.
- **P06-G6** · Fayda: Orta · Efor: M
  - Ne: Satıcı/öğe bazında seçim (onay penceresinde ya da satır içinde onay kutusu); gerekirse `Size`'a `rel` ekleyip satıcı başına bayt göster.
  - Dokunulacak dosyalar: `ui/app.js`, `src/tauri_commands/helper.rs`, `src/helper_protocol.rs`.
  - Güvenlik kuralı notu: `Size`'a `rel` eklemek AGENTS "size returns only a byte total" maddesini genişletir (hâlâ yalnız bayt toplamı; dokümanda güncellenmeli).
  - İlgili eksiklikler: E6.
- **P06-G7** · Fayda: Orta · Efor: S
  - Ne: Standart kullanıcı için net metin ("Bu işlem bu Mac'te yönetici hesabı ister; yöneticinize başvurun") ve izin penceresinde bu durumda "İzin ver" yerine yalnız açıklama.
  - Dokunulacak dosyalar: `src/helper_protocol.rs` (ret metni), `src/tauri_commands/helper.rs`, `ui/app.js`.
  - Güvenlik kuralı notu: yönetici kapısı değişmez; standart kullanıcıya yetki vermek AGENTS kuralını değiştirir.
  - İlgili eksiklikler: E1, E7.
- **P06-G8** · Fayda: Orta · Efor: M
  - Ne: `needs_repair`'i sürüm uyuşmazlığına genişlet, Ayarlar'a "Onar" düğmesi (`repair_helper`) ve bayat kayıt metnine eylem ekle, temizlikte sürüm uyuşmazlığında uyar; modalda bayat kayıt için ayrı başlık. İsteğe bağlı: kurulum sonrası başsız onarım girişi.
  - Dokunulacak dosyalar: `src/tauri_commands/helper.rs`, `ui/app.js`, `ui/index.html`, `tests/helper_client.rs`.
  - Güvenlik kuralı notu: başsız giriş eklenirse AGENTS "yalnız açık düğmeler" kuralı gözden geçirilmeli (kayıt değişikliği root davranışını etkiler).
  - İlgili eksiklikler: E8, E10.
- **P06-G9** · Fayda: Orta · Efor: S
  - Ne: Sistem satırlarında EDR/MDM/yedekleme aracı klasörleri için denylist ya da "güvenlik/yönetim aracı olabilir" uyarısı ve varsayılan seçimsizlik.
  - Dokunulacak dosyalar: `src/tauri_commands/helper.rs` (`list_items`), `src/helper_protocol.rs` (`validate_erase`), `ui/app.js`.
  - Güvenlik kuralı notu: yalnız kısıtlar; AGENTS ile çelişmez.
  - İlgili eksiklikler: E9.
- **P06-G10** · Fayda: Düşük · Efor: S
  - Ne: Durumda `notFound`'u ayır ("paket yardımcı içermiyor"), sürüm, kural durumu ve kayıt kaynağını göster.
  - Dokunulacak dosyalar: `ui/app.js`, `ui/index.html`.
  - Güvenlik kuralı notu: yok.
  - İlgili eksiklikler: E10.
- **P06-G11** · Fayda: Düşük · Efor: S
  - Ne: İptali nötr bilgi olarak göster; ikinci süre dolumu mesajını düzelt ("yetki ikinci kez doldu; kalanı yeniden başlatın") ya da toplu silmede yetkiyi öğe sayısına göre yeniden iste.
  - Dokunulacak dosyalar: `src/tauri_commands/helper.rs`, `ui/app.js`.
  - Güvenlik kuralı notu: "en çok iki parola" kuralını değiştirmek AGENTS güncellemesi ister.
  - İlgili eksiklikler: E11.
- **P06-G12** · Fayda: Düşük · Efor: S
  - Ne: AGENTS/README/feature-map'te `com.apple`/`com.apple.*`, yok sayılan anahtarlar, `/Volumes` listeleme istisnası ve "işlem başına yetki" ifadelerini koda eşitle; yönetici rehberine bağla.
  - Dokunulacak dosyalar: `AGENTS.md`, `README.md`, `docs/feature-map.md`.
  - Güvenlik kuralı notu: yalnız belge.
  - İlgili eksiklikler: E12.
- **P06-G13** · Fayda: Düşük · Efor: S
  - Ne: "İzni kaldır" için onay ve kaldırma yönergesi (yetki hakkı, paket silme sırası).
  - Dokunulacak dosyalar: `ui/app.js`, `ui/index.html`, `README.md`.
  - Güvenlik kuralı notu: yok.
  - İlgili eksiklikler: E13.

## 5. Kod/çalışma zamanı riskleri

- **Yanıltıcı durum (E1):** ret/ölçüm hataları "Yönetici izni gerekli" ve "yardımcı çalışmıyor" diye görünür; kullanıcı gereksiz izin akışına sokulur. Veri kaybı yok.
- **Kök silmenin denetim izi yok (E2):** yardımcı kayıt tutmaz; istatistik yalnız sayı/bayt/zaman/biçim saklar. Güvenlik denetimi "ne zaman hangi satıcı klasörünün içeriği silindi" sorusunu yanıtlayamaz. Kullanıcı bağlamındaki Çöp akışında da öğe adı kaydı yok (`persistence.rs:135-146`).
- **Sistem listesinde koruma yalnız `com.apple*` (E9):** yönetim/güvenlik aracı günlükleri yönetici onayıyla silinebilir; her silme yine onay ve parola ister.
- **Eski yardımcıyla silme (E8):** sürüm uyuşmazlığında temizlik engellenmez (`helper.rs:926-933`); `issue` yalnız Ayarlar satırında görünür.
- **Bilinen, belgelenmiş kalan riskler (yeni bulgu değil):** ad-hoc imzada yönetici kullanıcının `/Applications/MacCare.app`'i değiştirebilmesi ve `/Library/Caches` yapışkan bit korumasının yönetici için kalkması (`plan P10-risk`, `feature-map.md:114-117`).
- **Tercih dosyası bozulursa sessiz varsayılan + istatistik kaybı (E3):** `persistence.rs:190-196,295`.

### Belge-kod eşleme (görev 9)

| Belge iddiası (AGENTS.md "Privileged helper" / README / plan) | Koddaki karşılığı | Sonuç |
|---|---|---|
| Soket `/var/run/com.maccare.helper.sock`, `BundleProgram`, launchd talep üzerine başlatır | `macos/com.maccare.helper.plist:7-19` | Uyumlu |
| 30 sn boşta çıkış, bağlantı başına en çok 120 sn | `maccare-helper.rs:60,67,637-682` | Uyumlu |
| Gönderen sırası: yönetici uid → yol → imza kimliği → `SecCodeCheckValidity` | `helper_protocol.rs:220-238`; `maccare-helper.rs:483-544` | Uyumlu |
| Nonce el sıkışması + istekten sonra jeton eşliği | `helper_protocol.rs:577-613,666-674` | Uyumlu |
| İstemci göndermeden önce `getpeereid` ile root denetler | `helper.rs:80-93` | Uyumlu |
| Yalnız `SystemCaches`, `SystemLogs`, `ExternalTrash(<ad>)`; ad dönmez, kabuk yok | `helper_protocol.rs:59-68,397-404` | Uyumlu |
| Sistem kökünde ≥2 bileşen, ilk bileşen `com.apple*` reddi | `helper_protocol.rs:314-330,338-341` | Uyumlu; ifade farkı: kod `com.apple` ve `com.apple.*` (E12) |
| Yetki kuralı: `class user`, `authenticate-user`, `group admin`, `timeout 300`, `shared`/`allow-root`/`session-owner` false | `maccare-helper.rs:168-186` | Uyumlu |
| `erase_rule_matches` bilinmeyen anahtarı reddeder; kural başlangıçta yeniden yazılır, yazılamazsa `erase` reddedilir | `maccare-helper.rs:195-223,230-283`; `helper_protocol.rs:637-649` | Uyumlu; dokuz güvenlik dışı anahtar yok sayılır (E12) |
| İstemci satırları yol tabanlı `read_dir` ile listeler (`list_items`/`push_children`) | `helper.rs:808-865` | Uyumlu; `/Volumes` listeleme (`718-755`) istisna cümlesinde yok (E12) |
| İşlem başına yetki, en çok iki parola, iş bitince `DestroyRights` | `helper.rs:254-259,946-994,1021` | Uyumlu; README "her silme işleminde" ifadesi belirsiz (E12) |
| Çöp Sepeti biçimi sistem köklerinde yok | `helper.rs:904-910` | Uyumlu |
| Yardımcı durumu ve sistem boyutları yalnız açık düğmeyle sorgulanır | `app.js:1397-1428,2109-2117` (izin penceresi yoklaması açık eylemden sonra) | Uyumlu |

## 6. Doğrulanmadı / ölçülemedi

- Gerçek `SMAppService` kaydı, `AuthorizationCopyRights` parola/Touch ID penceresi ve yardımcıyla uçtan uca sistem temizliği (AGENTS "Doğrulanmadı" maddeleri); görev 2, 4 ve 5 zincirleri yalnız kodla izlendi.
- Yönetilen Giriş Öğeleri (`com.apple.servicemanagement`) ve PPPC yüklerinin ad-hoc imzalı paketle eşleşip eşleşmeyeceği, kuralda hangi anahtarın (paket kimliği, ekip kimliği, etiket) kullanılabileceği: depoda yok, dış bilgi; ölçülmedi.
- PPPC için TCC hizmet adları depoda yalnız `Info.plist:5-12` yorumundan ve README'den çıkarıldı; profilin bu kimlikle eşleşmesi ölçülmedi.
- Asgari macOS sürümü: `tauri.conf.json`/`Info.plist`'te beyan yok; `SMAppService` daemon API'sinin macOS 13 öncesinde davranışı ölçülmedi.
- Tauri paketinin sertleştirilmiş çalışma zamanı/yetkilendirme (entitlements) varsayılanları ve evrensel derlemede yardımcının mimarisi ölçülmedi.
- Release derlemesinde WebView konsolunun açılıp açılmadığı ölçülmedi (`Cargo.toml:27`'de `devtools` özelliği yok).
- Standart kullanıcının `unregister_helper` çağrısının başarılı olup olmadığı (SMAppService yönetici ister mi) ölçülmedi.
- İki oturumlu (hızlı kullanıcı geçişi) durumda: `ACTIVITY` yalnız süreç içidir (`helper.rs:583`); bir oturumun `repair` ile diğerinin çalışan silmesini kesmesi kodla tasarım gereği engellenmiyor, ölçülmedi.
- Büyük `/Library/Caches`'te 2 milyon girdi/20 sn ölçüm sınırının pratikte aşılıp aşılmadığı (`helper_protocol.rs:56-57`) ölçülmedi.
- `rule_ready = false` iken "izni kaldır, yeniden ver" yönergesinin kuralı onarıp onarmadığı (`helper.rs:368-377`) ölçülmedi.
- Dış disk Çöp'ünün "sahipliği yok say" açık birimlerde reddi (`helper_protocol.rs:752-753` yorumu) gerçek diskte ölçülmedi.

## 7. En önemli 3 şey

1. "Yardımcı beni reddedince ya da ölçüm başarısız olunca bana 'Yönetici izni gerekli' ve 'yardımcı çalışmıyor' deniyor; bu yüzden standart kullanıcıyı da bayat kaydı da ayırt edemiyorum." (P06-E1, P06-E7, P06-G1, P06-G7)
2. "Bir şey ters gittiğinde bakacağım günlük, hata kodu ya da destek paketi yok ve root sürecin ne sildiğine dair hiçbir iz tutulmuyor." (P06-E2, P06-G2)
3. "40 Mac'e imzalı paket, PPPC/Yönetilen Giriş Öğeleri rehberi ve kilitli tercihlerle dağıtamıyorum; paket ad-hoc imzalı, ayarlar kullanıcıya ait." (P06-E3, P06-E4, P06-G3, P06-G4)
