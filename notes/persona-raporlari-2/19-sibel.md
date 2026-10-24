# Sibel — İşlevsel Test Raporu

Persona 19 · Sistem yönetimi QA'cısı (uygulama kaldırma, kalıntılar, başlangıç öğeleri, tarayıcı temizliği) · 2026-10-24 · commit `be654ff` üzerinde, çalışma ağacı `sharp-khorana-887319`.

## 1. Kapsam ve yöntem

**Arka uç (gerçek kod, sahte ev).** `tests/qa_19_sibel.rs` — 43 senaryo testi; her biri `tempfile::tempdir()` içinde (`canonicalize` edilmiş) sahte evde çalışır. Çağrılan dikişler: `apps::{scan_apps_roots, uninstall_apps_with_mode, scan_app_leftovers_at, clean_app_leftovers_with_mode}`, `browser::{scan_browser_at, clean_browser_with_mode}`, `system::scan_startup_at`, `startup::{scan_directory, set_agent_enabled, can_toggle, parse_disabled}` (sahte `Launchctl`), `prefs::{get,save}_preferences_at`, `quick::{start_quick_scan_at, get_statistics_at}`. Uygulama kökleri `app_roots()` yerine kendi `AppScanRoot` çiftimdir (`<ev>/Applications` ve `<ev>/SharedApps`); gerçek `/Applications` hiç açılmadı. `scan_startup_at` yalnız `/Library` ve `/System/Library` LaunchAgents/LaunchDaemons klasörlerini SALT OKUNUR listeler; testte yalnız sahte evdeki satırlar süzülüp doğrulandı, sistem satırları ne yazdırıldı ne kaydedildi. Gerçek `launchctl`, Finder, `osascript`, gerçek Çöp, yardımcı soketi, parola istemi yok. Trash modunda izin reddi (`FallbackAppTrash` → `TrashRecycle` Finder'ı çağırır) senaryosunu bilerek denemedim.

**Arayüz (taslak arka uç).** Playwright harness'ı ile `uygulamalar`, `baslangic`, `tarayici-temizligi` ekranları 1080×800 ve 800×600 (açık/koyu) açıldı. Taslak Uygulamalar ve Başlangıç komutlarını taklit etmez (U1: hata yolu bu sayede görüldü). Düğme akışlarını görmek için harness'ın taslağına dokunmadan, kendi sayfa-içi sarmalayıcımla (`p19/fakes.cjs`) `invoke`u sardım ve `scan_apps`, `scan_app_leftovers`, `uninstall_apps`, `clean_app_leftovers`, `scan_startup`, `set_startup_item_enabled` ile Tarayıcı ekranı için `scan_browser`/`clean_browser` komutlarını kaynaktaki gerçek DTO biçimiyle taklit ettim (alan adları `src/tauri_commands/*.rs`'ten). Bu yüzden arayüz bulguları "arayüz kodu + gerçek DTO şekli" kanıtıdır, uçtan uca (gerçek pencere) değildir.

**Komutlar.**
- Paket: `CARGO_INCREMENTAL=0 cargo test --test qa_19_sibel -- --test-threads=1` → 44 geçti, 10 ignore (44 = benim 33 testim + dahil edilen modüllerin 11 birim testi). Benim 43 testim: 33 geçti, 10 `#[ignore = "BUG P19-B…"]`.
- Hatalar: `CARGO_INCREMENTAL=0 cargo test --test qa_19_sibel -- --ignored --test-threads=1` → 10/10 beklenen nedenle KIRMIZI (aynı nedenle; ignore'dan önce de kırmızı görüldü). Not: `s01_bundle_with_more_than_200k_entries_reports_its_full_size` 202 bin dosya yarattığı için tek başına ~30 sn sürer.
- Arayüz: `node <scratchpad>/p19/ui_apps.cjs`, `ui_startup.cjs`, `ui_browser.cjs`, `ui_browser2.cjs`, `ui_narrow.cjs` (scratchpad kökü: `/private/tmp/claude-501/-Users-batuhan-Desktop-Projeler-ccleaner-pro-rebuild--claude-worktrees-sharp-khorana-887319/bd65d15a-356a-45cf-a254-9740be9be12d/scratchpad/p19/`; günlükler `*.log`, görüntüler `*.png`).

Önceki turun (01–10) bulgularını tekrar etmedim; çalıştırarak doğrulananlar §3'te "önceki turda biliniyordu — şimdi testle doğrulandı" diye etiketli.

## 2. Senaryo tablosu

| # | Senaryo | Sonuç | Kanıt | Not |
|---|---|---|---|---|
| 1 | Sahte evde `.app` listesi: boyut, bozuk plist, adsız, iç içe paket | ❌ Kaldı (kısmi) | `s01_app_inventory_names_sizes_and_flags`, `s01_missing_roots`, `s01_dot_app_and_odd_names_are_not_listed` ✅; `s01_bundle_with_more_than_200k_entries_reports_its_full_size` ❌ | 6 satır doğru (iki kökte aynı ad ayrı satır, Türkçe ad, `Foo.bar`, iç içe `Inner.app` ayrı satır DEĞİL ve boyutu dış pakete dahil); `Info.plist` hiç okunmadığı için bozuk plist'li paket sorunsuz listelenir; dosya/symlink `.app` → `issues`'a yazılır; `.app` (adsız) ve `UPPER.APP` sessizce listelenmez. Yalnız 200 bin girdiden büyük paket kesiliyor → P19-B9 |
| 2 | Uygulama kaldır: Apple/sistem reddi, sonuç raporu, kısmi hata | ✅ Geçti (not: Apple reddi YOK) | `s02_uninstall_to_trash_moves_only_the_selected_bundle`, `s02_selection_validation`, `s02_partial_failure_is_reported_per_bundle`, `s02_trash_mode_requires_a_real_same_device_trash`, `s02_symlinks_and_hard_links_inside_a_bundle_never_reach_outside`, `s02_apple_bundle_has_no_backend_refusal` | Yalnız seçilen paket, bütün olarak `.Trash/maccare-<pid>-<n>-<ad>.app`'e; `..`, iç dosya yolu, göreli yol, boş seçim reddedildi; kısmi hata paket başına raporlanır ve reddedilen paket dokunulmadan kalır. `com.apple.Safari` paketi arka uçta reddedilmedi (P19-B11) |
| 3 | Kalıntı kural matrisi (AGENTS.md) | ✅ Geçti | `s03_rule_matrix` (17 olumlu, 16 olumsuz), `s03_name_match_rules` (9 durum) | Tam kimlik eşleşmesi, `.beta.plist`/`WidgetPro`/`Widget2` dışarıda; LaunchAgents `<id>.*.plist` içeride; Group Containers `<önek>.<id>` ve `group.<id>` içeride, `<id>.shared` dışarıda; ad eşleşmesi yalnız Application Support/Logs, ≥4 karakter, yasak liste (Mail/Steam/Zoom/Notes) dışarıda, `Bear ` (sondaki boşluk) dışarıda |
| 4 | Uygulama yerindeyken ret; kalkınca bulunur; bozuk kimlik | ❌ Kaldı (kısmi) | `s04_present_then_gone`, `s04_bad_or_hostile_identities` ✅; `s04_binary_info_plist_is_read_for_leftovers`, `s04_binary_launch_agent_running_from_the_app_is_matched`, `s04_other_copy_of_the_same_app_still_installed` ❌ | Yerindeyken "hâlâ yerinde" reddi ve durumun korunması çalışıyor; kısa/ASCII dışı/Apple/boş kimlikler boş döner; plist symlink'i ve dışarıya giden `Contents` symlink'i okunmaz. İkili (bplist) plist okunamıyor (P19-B1); aynı kimlikli öteki kopya kuruluyken kalıntı siliniyor (P19-B2) |
| 5 | Kalıntı temizleme: kalıcı/güvenli, symlink, `com.apple*`, ev dışı | ❌ Kaldı (kısmi) | `s05_trash_mode_unique_names_and_no_clobber`, `s05_delete_and_secure_modes`, `s05_entry_swapped_for_symlink_after_scan_is_refused`, `s05_symlink_inside_a_leftover_is_never_followed`, `s05_library_symlink_escape_finds_nothing_outside_home`, `s05_state_is_single_use_and_single_slot`, `s05_missing_mode_uses_the_saved_default` ✅; `s05_leftover_directory_that_gets_a_new_child_after_scan`, `s05_uninstall_plus_leftovers_counts_as_one_operation` ❌ | Güvenlik iddiaları tutuyor (§4). Kalıntı klasörüne yeni dosya düşünce taşıma reddediliyor (P19-B3); Kaldır + kalıntı iki işlem sayılıyor (P19-B4) |
| 6 | Başlangıç: Apple/üçüncü taraf ayrımı, bozuk plist, `can_toggle`, sahte `Launchctl` | ❌ Kaldı (kısmi, Düşük) | `s06_startup_inventory_parsing`, `s06_scan_startup_at_reports_enabled_and_toggleable_for_user_agents`, `s06_toggle_uses_the_content_label_and_the_gui_domain`, `s06_inventory_refuses_a_symlinked_directory`, `s06_parse_disabled_formats` ✅; `s06_disabled_key_in_the_plist_is_reflected_in_enabled` ❌ | 13 plist'ten 7'si envantere girdi, 6'sı `issues`'a (etiketsiz, boş etiket, bozuk, dizi kökü, symlink, 4 MiB üstü); doğru `gui/<uid>/<etiket>` ve `enable/disable`; Apple, boşluklu, `\n` içeren, `../x`, bilinmeyen etiket launchctl'e ulaşmadı; LaunchDaemons reddedildi. `Disabled=true` plist'i "AÇIK" görünür (P19-B8) |
| 7 | Tarayıcı tara: çoklu Chrome profili, Firefox profilleri, boyutlar, kategori → dosya | ❌ Kaldı (kısmi) | `s07_browser_scan_matrix` ✅; `s07_chrome_cache_under_library_caches_is_covered_by_quick_or_browser_scan`, `s07_chrome_cookies_under_network_folder_are_scanned`, `s07_unreadable_browser_roots_say_nothing` ❌ | 21 giriş birebir doğru (profiller, boyutlar, kategoriler; `Guest Profile`, `System Profile`, gizli, symlink, dosya profiller dışarıda; Safari `Bookmarks.plist` hiç taranmaz). Parola dosyaları `Autofill` olarak taranıyor: Chrome `Login Data`+`Web Data`, Firefox `logins.json`+`key4.db`, Safari `Form Values`. Üç boşluk: P19-B5, B6, B7 |
| 8 | Tarayıcı temizle: yalnız seçilen kategori, parola dosyaları, çerez koruması | ⚠️ Kısmi | `s08_cache_selection_moves_only_cache_files`, `s08_backend_trusts_the_selection_even_for_password_files`, `s08_protected_cookie_domains_do_not_change_the_clean`, `s08_revalidation_mismatch_and_duplicates`, `s08_delete_secure_and_trash_requirements` ✅ | Önbellek seçimi 3 dosyayı taşıdı; kontrol edilen 11 dosya (parolalar, geçmiş, çerez, Safari yer imleri, başka tarayıcıların dosyaları) yerinde kaldı. AMA arka uç seçime güvenir: `Autofill` seçimi 5 parola dosyasını taşıdı; `protectedCookieDomains` iki alan adı kayıtlıyken çerez dosyaları tümden taşındı (koruma etkisiz; arayüz bunu uyarıyla söylüyor) |
| 9 | Kilitli tarayıcı (okuma izni yok taklidi): rozet, mesaj, temizlikte davranış | ⚠️ Kısmi | `s09_locked_file_is_flagged_and_still_cleanable`, `s09_running_browser_holds_a_flock_but_is_not_detected` ✅; `s07_unreadable_browser_roots_say_nothing` ❌ | Mod `000` dosya `lockedHint=true` olur, tarama durmaz; güvenli silme reddeder ("dosyaya yazma izni yok; hiçbir şey silinmedi"), Çöp modu aynı dosyayı taşır. `flock(LOCK_EX)` tutulan dosya KİLİTLİ sayılmaz ve taşınır; okunamayan kök/profil klasörü ise hiçbir uyarı üretmez |
| 10 | Arayüz (taslak): Uygulamalar, Başlangıç, Tarayıcı düğmeleri ve hata yolu | ⚠️ Kısmi | `p19/ui_apps.log`, `ui_startup.log`, `ui_browser.log`, `ui_browser2.log`; `u1-apps-stub-error.png`, `u2-apps-results.png`, `u2-apps-modal-delete.png`, `s1-startup-results.png`, `b1-browser-results.png`, `b3-browser-confirm.png`, `n1-apps-modal-800-dark.png` | Ölü/yanıtsız/çift tetiklenen düğme YOK: tüm tarama, süzgeç, arama, sıralama, Kaldır, aç/kapa, çipler, "Tümünü seç", Esc, yeniden tara çalıştı; taklit edilmeyen komutta bant + boşta durum geri geldi; yalnız konsola IPC uyarısı düştü. İki gösterim sorunu: toplam rozetleri Autofill dosyalarını sayıyor (P19-B10), Uygulamalar `issues`'u göstermiyor (P19-B12) |

**Sayım:** ✅ 2 · ❌ 5 · ⚠️ 3 (10 senaryo). Alt düzeyde: 43 test, 33 ✅, 10 ❌ (ignore'lu).

## 3. Hatalar

### P19-B1 · Yüksek · İkili (bplist) `Info.plist` ve LaunchAgent plist'i kalıntı taramasında okunamıyor
- **Yeniden üretme:** `CARGO_INCREMENTAL=0 cargo test --test qa_19_sibel -- --ignored s04_binary` (iki test).
- **Beklenen:** `Contents/Info.plist` ikili biçimde de olsa paket kimliği okunur; programı uygulama içinde olan ikili LaunchAgent plist'i kalıntı sayılır.
- **Gerçek:** `scan_app_leftovers_at` `Err(InvalidData "Io(Error { kind: UnexpectedEof, message: \"failed to fill whole buffer\" }) (offset 1048544)")` döner; aynı dosya `plist::Value::from_file` ile sorunsuz açılır (testte iki okuma yan yana). İkili LaunchAgent için `launch_agent_runs_from` sessizce `false` döner, sonuç boş (`[s04e] ikili LaunchAgent: []`). Başlangıç envanteri (`startup::scan_directory`, `File` verir) aynı ikili plist'i okur: yalnız kalıntı yolu bozuk.
- **Kanıt:** `src/scanner/leftovers.rs:162-163` (`io::Read::take(file, MAX_INFO_PLIST_BYTES)` + `plist::Value::from_reader`, ikinci okuma yeri `:301-304`). Hata konumu 1048544 = `MAX_INFO_PLIST_BYTES − 32`; ikili plist'in 32 baytlık sonluğu aranırken `Take`'in 1 MiB sınırı dosya sonu sayılıyor (hata konumu ve boyut aritmetiği bununla tutarlı). Arayüzde sonuç: "Kalıntılar taranamadı; yalnız uygulama paketi temizlenir." (`u2…` günlüğü `[U2] kalıntı taraması başarısız penceresi`), neden gösterilmez.
- **Etiket:** YENİ. Gerçek uygulamalarda ikili `Info.plist` oranı ÖLÇÜLMEDİ (§6).

### P19-B2 · Orta · Aynı paket kimlikli öteki kopya kuruluyken kalıntı kullanıcı verisini siler
- **Yeniden üretme:** `… -- --ignored s04_other_copy`.
- **Beklenen:** `~/Applications/Widget.app` kaldırıldıktan sonra `/Applications/Widget.app` (aynı `com.acme.Widget`) hâlâ kuruluysa kalıntı temizliği reddedilir ya da uyarır.
- **Gerçek:** Kalıntı temizliği `moved=1` ile geçer; öteki kopya yerinde dururken `Application Support/com.acme.Widget/user-data` kalıcı silindi (Delete biçimi; Çöp biçiminde taşınır). "Yerinde mi" denetimi yalnız taranan paketin yolu + dev/ino'sudur (`apps.rs:311-325`); aynı kimlikli başka paket aranmaz.
- **Etiket:** Önceki turda biliniyordu (P07-E20, Düşük olarak) — şimdi çalıştırıldı, veri kaybı sonucu doğrulandı; önem Orta'ya yükseltildi.

### P19-B3 · Orta · Kalıntı klasörünün değişiklik zamanı değişince taşıma reddediliyor
- **Yeniden üretme:** `… -- --ignored s05_leftover_directory_that_gets_a_new_child`.
- **Beklenen:** Taramadan sonra klasöre yeni dosya düşmesi (uygulama kapanırken önbelleğe yazar) klasörün kimliğini (dev/ino) bozmaz; kullanıcının onayladığı kalıntı taşınır.
- **Gerçek:** 20 ms sonra klasöre dosya eklenince `moved=0 failed=1`, `issues=["~/Library/Caches/com.acme.Widget: kalıntı taramadan sonra değişti"]`. Durum tek kullanımlık olduğundan yeniden deneme yolu da yok (`apps.rs:452`).
- **Kanıt:** `src/cleanup.rs:91` (`meta.modified()? != item.modified`, klasörlere de uygulanıyor); aynı dosyada `move_directory` açıklaması (`:104-106`) "bir klasörün mtime'ı çocuk değişince değişir, kimliğe katılamaz" der. Tarama ile onay arasında kullanıcı pencereyi okur (saniyeler); çalışan uygulamanın `Caches`/`Logs` klasörleri bu sürede değişir (gerçek akışta yarış ölçülmedi, §6).
- **Etiket:** YENİ.

### P19-B4 · Düşük · "Kaldır" + kalıntı temizliği iki işlem ve iki Uygulama Kaldırma satırı yazıyor
- **Yeniden üretme:** `… -- --ignored s05_uninstall_plus_leftovers`.
- **Beklenen:** Kullanıcının tek "Kaldır" eylemi `taskCount=1`.
- **Gerçek:** `[s05g] işlem sayısı=2 kayıtlar=[("Uygulama Kaldırma","Uygulama"), ("Uygulama Kaldırma","Uygulama")]`. `uninstall_apps_with_mode` (`apps.rs:269-276`) ve `clean_app_leftovers_with_mode` (`apps.rs:483-490`) ayrı `record_stats_or_issue` çağırır; `afdab0b` "bir temizlik = bir işlem" düzeltmesi bu akışı kapsamamış.
- **Etiket:** YENİ.

### P19-B5 · Yüksek · `Library/Caches/Google/Chrome` ne Hızlı Temizlik'te ne Tarayıcı taramasında
- **Yeniden üretme:** `… -- --ignored s07_chrome_cache_under_library_caches`.
- **Beklenen:** Hızlı Temizlik Chrome önbelleğini "tarayıcı ekranına ait" diye dışarıda bırakıyorsa (`src/scanner/roots.rs:52`, `excluded_dirs`: `Google/Chrome`), Tarayıcı ekranı o yolu taramalı.
- **Gerçek:** `Library/Caches/Google/Chrome/Default/Cache/Cache_Data/f` (4096 B, 30 gün eski) hiçbir taramada yok: `[s07c] Hızlı Temizlik Caches=2048 B (kontrol dosyası 2048); Tarayıcı Cache=0 B`. Tarayıcı taraması Chrome önbelleğini yalnız `Application Support/Google/Chrome/<profil>/Cache/Cache_Data` ve `Code Cache` altında arar (`roots.rs:76-78`, `browser.rs:229-237`).
- **Not:** Depo kendi dışlama listesiyle Chrome önbelleğinin `Library/Caches/Google/Chrome` altında olduğunu varsayıyor; çelişki depo içinde kanıtlı. Gerçek Chrome'un yazdığı yer bu makinede doğrulanmadı (gerçek HOME'a dokunulmadı).
- **Etiket:** YENİ (önceki tur P05-E3 yolları "doğrulanmamış" dedi; şimdi iç çelişki testle gösterildi).

### P19-B6 · Orta · Chrome `Network/Cookies` taranmıyor
- **Yeniden üretme:** `… -- --ignored s07_chrome_cookies_under_network`.
- **Beklenen:** `<profil>/Network/Cookies` `Cookies` kategorisi olarak görünür.
- **Gerçek:** Yalnız `<profil>/Cookies` aranır (`browser.rs:215`); `[s07b] Network/Cookies bulundu mu: false`. Chrome'un 96'dan beri çerezleri `Network/` altında tuttuğu platform bilgisidir; bu makinede doğrulanmadı.
- **Etiket:** YENİ (yol varsayımı doğrulanmadı).

### P19-B7 · Yüksek · Okunamayan tarayıcı kökü ya da profil klasörü hiçbir uyarı üretmiyor
- **Yeniden üretme:** `… -- --ignored s07_unreadable_browser_roots`.
- **Beklenen:** `Library/Safari` (mod `000`) ve `Chrome/Default` (mod `000`) okunamıyorsa `issues`'ta bir satır (ya da K9 izin yolu).
- **Gerçek:** `entries=0 issues=[]`; arayüz "0 B" gösterir. `open_root_ctx` her hatada `None` döner (`browser.rs:150-176`), `profile_dirs`/`add_leaf` da hata yutar (`:283-351`); `scan()` yalnız ev açılamazsa sorun yazar (`:117-120`). Tam Disk Erişimi olmayan bir Mac'te Safari verisi aynı yolu izler (gerçek Mac'te doğrulanmadı).
- **Etiket:** Önceki turda biliniyordu (P05-E2) — şimdi sahte `000` izniyle çalıştırıldı.

### P19-B8 · Düşük · plist'teki `Disabled=true` yok sayılıyor; öğe "AÇIK" görünüyor
- **Yeniden üretme:** `… -- --ignored s06_disabled_key`.
- **Beklenen:** `<key>Disabled</key><true/>` olan LaunchAgent "Kapalı".
- **Gerçek:** `scan_startup_at` `enabled=true` döner: `parse_entry` (`startup.rs:126-163`) `Disabled` anahtarını okumaz, `enabled` yalnız `launchctl print-disabled` kümesine bakar (`system.rs:75`). launchd.plist(5) bu anahtarı "enable edilmedikçe yüklenmesin" ipucu diye tanımlar; gerçek launchd davranışı çalıştırılmadı (§6).
- **Etiket:** YENİ.

### P19-B9 · Orta · 200 bin girdiden büyük paketin boyutu sessizce kesiliyor
- **Yeniden üretme:** `… -- --ignored s01_bundle_with_more_than_200k` (≈30 sn).
- **Beklenen:** `sizeBytes` = dosya boyutlarının toplamı.
- **Gerçek:** 202 000 B'lık pakette `bildirilen=199898 B, complete=false`. `estimate` `MAX_ENTRIES=200_000` aşılınca eksik toplamı döner (`scanner/apps.rs:13,159-161`); arayüz `complete`i hiç göstermez (`ui/app.js:3695-3716` satır şablonu). Pakette sembolik bağlantı varsa da `complete=false` olur (`s01_app_inventory…`: `Alpha.app` `complete=false`), yani bayrak çoğu gerçek pakette zaten "eksik" demek; arayüzün yok sayması bu yüzden anlaşılır ama kesilen boyut "Paket: X GB" diye kesin sunulur ve `freedBytes`e yansır.
- **Etiket:** YENİ. Gerçek büyük uygulamada (ör. Xcode) ölçülmedi.

### P19-B10 · Orta · Tarayıcı toplam rozetleri ve özeti, listelenmeyen parola dosyalarını sayıyor
- **Yeniden üretme:** `node <scratchpad>/p19/ui_browser.cjs` (taklit `scan_browser`; gerçek arka uç aynı biçimde `Autofill` girişleri döner: `s07_browser_scan_matrix`).
- **Beklenen:** Karttaki toplam, kartta görünen satırların toplamıdır (ya da parola dosyaları ayrı, "temizlenmez" satırı olur).
- **Gerçek:** Chrome kartı rozeti `2,9 MB (8 dosya)` iken satırlar `2,1 KB (3)`, `50 B (1)`, `110 B (2)`; fark `Login Data` (3 MB) ve `Web Data`. Üst özet "18 dosya · 2,9 MB". Safari rozeti `5,0 KB (5 dosya)`, satırlar 4,9 KB. `renderBrowserResults` toplamı tüm girişlerden alır (`ui/app.js:2371-2386`, `:2403-2405`), arayüzde `Autofill` satırı/kutusu yoktur.
- **Kanıt:** `b1-browser-results.png` (Chrome rozeti ile satırlar yan yana).
- **Etiket:** YENİ (önceki tur P05-E5 parola dosyalarının taranmasını söyledi; toplamlara sızması ilk kez gösteriliyor).

### P19-B11 · Düşük · Apple paketi ayrımı yok: "Kaldır" sunuluyor, arka uç reddetmiyor
- **Yeniden üretme:** `… s02_apple_bundle_has_no_backend_refusal` (geçer; davranışı sabitler) ve `ui_apps.cjs` (Safari satırında `.app-uninstall-btn` sayısı 1).
- **Gerçek:** `com.apple.Safari` kimlikli paket listelenir, `uninstall_apps_with_mode` taşır (`moved=1`); kalıntı taraması boş döner (kural: Apple kalıntıları yok). Kaldırma yolu `Info.plist` okumaz (`apps.rs:178-278`). SIP korumalı gerçek uygulamada sonuç çalıştırılmadı.
- **Etiket:** Önceki turda biliniyordu (P07-E5, "neden Kaldır yok anlatılmıyor") — burada tersi: ayrım hiç yok. Karar tasarım sorusu; AGENTS.md uygulama kaldırmada Apple reddi istemez.

### P19-B12 · Düşük · Uygulamalar ekranı tarama sorunlarını hiç göstermiyor
- **Gerçek:** `scan_apps` `issues` döner (örn. `Broken.app: bundle is not a same-device directory`, `Link.app: …`), arayüz yalnız `res.data.apps` kullanır (`ui/app.js:3737`); `[U2] sorunlar arayüzde görünüyor mu: false`. Başlangıç ekranı aynı durumu gösterir (`startupIssues` bandı `s1-startup-results.png`), tutarsız.
- **Etiket:** Önceki turda biliniyordu (P07-E13) — şimdi çalıştırıldı.

### P19-B13 · Düşük · Türkçe arayüzde İngilizce ham hata metinleri
- Ölçülen metinler: `bundle is not a same-device directory`, `not a same-device regular plist` (4 MiB üstü plist için de aynı, yanıltıcı), `missing Label`, `scan ancestor is not a real directory` (12 satır, `s05e`), `No such file or directory (os error 2)` (Info.plist yok; `.Trash` yok), `candidate changed since scan`, `Operation not permitted (os error 1)`. Başlangıç ekranı mutlak yolla birlikte ham gösterir (`[S1] 1 öğe okunamadı: /Users/x/Library/LaunchAgents/bad.plist: missing Label`).
- **Etiket:** Önceki turda biliniyordu (P05-E17) — 7 mesaj çalıştırılarak toplandı.

### P19-B14 · Düşük · Tarayıcı ekranı temizliği İstatistik'te "Hızlı Temizlik" yazıyor
- **Gerçek:** `s08_cache_selection_moves_only_cache_files`: `kayıt=[("Hızlı Temizlik","Tarayıcı")]` (`tauri_commands/browser.rs:167-174` `OperationKind::QuickClean`). Geçmiş satırı kullanıcıya Hızlı Temizlik yapmadığını söyletir. Test davranışı sabitler (geçer).
- **Etiket:** YENİ.

## 4. Testle ONAYLANAN davranışlar

- **Kaldırma:** yalnız taranmış, listede olan `.app` yolları (tam yol eşitliği); `..`, iç dosya yolu, `/` sonlu yol, göreli ve ev dışı yol reddedildi; aynı seçimle ikinci çağrı reddedildi; kaldırılan paket bütün olarak `.Trash/maccare-<pid>-<n>-<ad>.app`'e gitti ve `Contents/Info.plist` sağlam; kayıt `Uygulama Kaldırma` olarak yazıldı.
- **Kaldırma güvenliği:** kalıcı biçim `.Trash`'e dokunmaz (oluşturmaz); Çöp modu `.Trash` yoksa ya da symlink ise paketi taşımadan hata verir, symlink'in gösterdiği dizin boş kaldı; paket içindeki dizin/dosya symlink'i ve dış dosyaya sabit bağlantı izlenmedi, dış dosya sağlam; yazılamayan alt klasörlü paket "hiçbir şey silinmedi" ile tümden reddedildi ve dokunulmadan kaldı, öteki paket silindi.
- **Kalıntı kuralları (17 olumlu, 16 olumsuz, 9 ad durumu):** tam kimlik (büyük/küçük harf duyarsız), `Preferences` yalnız `<id>.plist`, LaunchAgents `<id>.*.plist`, Group Containers `<önek>.<id>`/`group.<id>`/`<id>`, `Saved Application State`, `Cookies/<id>.binarycookies`, `Logs`; ad eşleşmesi yalnız Application Support/Logs'ta ≥4 karakter ve yasak listede değilse; `com.apple.*` her kuralda dışarıda; ByHost, `HTTPStorages/<id>.binarycookies`, `Group Containers/<id>.shared` eşleşmez (sabit liste sınırı).
- **Kalıntı güvenliği:** uygulama yerindeyken ret ve durumun korunması; taramadan sonra klasör symlink ile değiştirilince taşıma reddedildi ve dış dizin sağlam; kalıntı içindeki symlink'ler izlenmedi; `Library` ya da `Library/Caches` symlink'i dışarıdaki kalıntıları göstermedi (12 sorun satırıyla); güvenli silme `nlink>1` dosyalı kalıntıyı tümden reddetti, öteki kalıntıyı sildi; Çöp'te var olan aynı adlı öğe ezilmedi, aynı yaprak adlı iki kalıntı farklı adlarla taşındı; durum tek kullanımlık ve tek yuvalı; `mode` gelmezse kayıtlı `default_disposal` (kalıcı) uygulandı.
- **Başlangıç:** bozuk/etiketsiz/boş etiketli/dizi kökü/symlink/4 MiB üstü plist'ler `issues`'a düştü; Apple ve boşluk/denetim karakteri içeren etiketler `toggleable=false`; launchctl'e yalnız `gui/<uid>/<plist içindeki Label>` ve `enable|disable` gitti; Sistem LaunchAgents açılıp kapanır, LaunchDaemons reddedilir; symlink klasör okunmaz; `parse_disabled` `disabled`/`true`'yu alır, `enabled`/`false`'u almaz.
- **Tarayıcı:** 21 girişlik profil/kategori/boyut matrisi birebir; symlink, gizli, `Guest`/`System Profile` profilleri ve yan dosyalar (Safari `Bookmarks.plist`, Firefox `formhistory.sqlite`) taranmaz; yalnız seçilen kategori taşındı, kontrol edilen 11 dosya yerinde kaldı; tarama sonrası değişen dosya taşınmadı; eşleşmeyen ve yinelenen seçim `failedCount`a yazıldı; başka evin taramasıyla temizlik hiçbir şey taşımadı; Delete ve SecureDelete `.Trash` olmadan çalıştı; Trash modu `.Trash` yoksa hata verip hiçbir şey taşımadı.
- **Arayüz:** her `clean_*` çağrısı seçilen `mode`u gönderdi (`uninstall_apps`, `clean_app_leftovers`, `clean_browser`: `Trash`/`Delete`); Esc ve Vazgeç iptal (çift tıkta ikinci tıklama zemine düşüp pencereyi kapattı: güvenli yönde); Kaldır penceresi odağı "Vazgeç"e verir, kapanınca tetikleyiciye döner; çift tık tek `scan_app_leftovers`/tek `set_startup_item_enabled`/tek `scan_browser` çağrısı üretti; kalıcı biçim kırmızı ton + "Kalıcı Olarak Kaldır" + geri alınamaz bandı gösterdi; Uygulamalar (1,5 GB'lık çok uzun adlı satırla) ve Başlangıç (çok uzun etiketle) 800×600'de yatay taşmadı.

## 5. Öneriler

| ID | Fayda | Efor | Dosyalar | İlgili hata |
|---|---|---|---|---|
| P19-G1 | İkili plist'li uygulamalarda kalıntı taraması ve LaunchAgent eşleşmesi çalışır. `.take()` kaldır: boyut zaten `symlink_metadata().len()` ile sınırlı (`≤1 MiB`), dosyayı belleğe `Vec` olarak oku ve `Value::from_reader(Cursor::new(bytes))`; `s04_binary_*` testlerinin `ignore`'unu kaldır. | S | `src/scanner/leftovers.rs:153-167` | B1 |
| P19-G2 | Kalıntı temizliğinden önce iki kökte aynı `CFBundleIdentifier`li başka paket aranır; varsa kalıntı listesi uyarıyla "öteki kopya kurulu" der ya da reddeder. | M | `src/tauri_commands/apps.rs` (`app_still_present` yanına `other_copy_present`) | B2 |
| P19-G3 | Klasör kalıntılarında kimlik doğrulaması `dev/ino` + `is_dir` olsun (mtime yalnız dosyalarda); `move_directory` ile aynı kural. | S | `src/cleanup.rs:85-92` | B3 |
| P19-G4 | Kaldır + kalıntı tek istatistik kaydı: ikinci çağrı mevcut kaydı genişletir ya da `uninstall` kalıntı boyutunu da alıp tek `record_disposed_batch` yazar. | S/M | `src/tauri_commands/apps.rs:269-276,483-490`, `src/persistence.rs` | B4, B14 |
| P19-G5 | Chrome önbelleği için `Library/Caches/Google/Chrome/<profil>/{Cache/Cache_Data,Code Cache}` ve çerez için `<profil>/Network/Cookies` ekle; ÖNCE gerçek bir kurulumda yolları doğrula (bu rapor doğrulamadı). Hızlı Temizlik dışlamasıyla birlikte tek test (`s07_chrome_*`). | M | `src/scanner/roots.rs`, `src/scanner/browser.rs`, `tests/` | B5, B6 |
| P19-G6 | `open_root_ctx`/`profile_dirs`/`add_leaf` `PermissionDenied`'ı `issues`'a yazsın; Safari için K9 izin penceresi (Tam Disk Erişimi) tetiklensin; arayüz Tarayıcı taramasının `issues`'unu bant olarak göstersin. | M | `src/scanner/browser.rs`, `ui/app.js` (`renderBrowserResults` çevresi), `ui/permission-logic.js` | B7 |
| P19-G7 | `StartupEntry.disabled_in_plist` ekle; `enabled = !print-disabled kümesinde && !(plist Disabled && override yok)`. launchd davranışını gerçek makinede ayrıca doğrula. | S | `src/startup.rs`, `src/tauri_commands/system.rs:75` | B8 |
| P19-G8 | `complete=false` ve `≥200 bin girdi` durumunu boyutun önünde "≥" ile göster; en azından `MAX_ENTRIES` aşılınca `issues`'a yaz. | S | `ui/app.js:3695-3716`, `src/scanner/apps.rs:159-161` | B9 |
| P19-G9 | Tarayıcı toplamları yalnız temizlenebilir satırları saysın ya da kartta "Parola ve form verileri — MacCare temizlemez (N dosya, X)" gri satırı olsun. | S | `ui/app.js:2371-2406`, `ui/index.html` kartları | B10 |
| P19-G10 | Uygulamalar ekranında `issues` bandı; Apple/SIP paketleri için "Korumalı olabilir" ipucu ya da Kaldır'ı gizleme (AGENTS.md'yi değiştirmez). | S/M | `ui/app.js:3729-3746`, `src/tauri_commands/apps.rs` | B11, B12 |
| P19-G11 | Ham `io::Error` metinlerini kullanıcıya gösterilen yerlerde Türkçe karşılığa eşle (en azından yedi ölçülen metin); 4 MiB üstü plist için ayrı mesaj. | S | `src/startup.rs`, `src/scanner/apps.rs`, `src/scanner/leftovers.rs`, `src/scanner/browser.rs` | B13 |

## 6. Engellenen / yapılamayan

- **Gerçek pencere ve gerçek sistem:** Tauri penceresi, CSP, VoiceOver, gerçek `launchctl print-disabled`/`enable`/`disable`, Finder geri dönüşümü, App Management/SIP davranışı, parola istemi, yardımcı — kurallar gereği çalıştırılmadı.
- **Doğrulanmadı (gerçek Mac gerektirir):** (a) Chrome'un önbelleği ve çerezlerini gerçekte yazdığı yollar (B5, B6); (b) gerçek uygulamalardaki ikili `Info.plist` oranı (B1'in kapsamı); (c) `Library/Safari`'nin Tam Disk Erişimi olmadan gerçekte `open` hatası verip vermediği (B7 mod `000` ile taklit edildi); (d) `Disabled=true` plist'li işin gerçek launchd'de yüklenip yüklenmediği (B8); (e) Xcode gibi gerçek büyük paketin bildirilen boyutu (B9); (f) SIP korumalı `/Applications/Safari.app` kaldırma denemesinin kullanıcıya göstereceği mesaj; (g) B3'ün gerçek akışta ne sıklıkla oluştuğu (tarama ile onay arası değişen klasör oranı); (h) B1 kök nedeni: `Take`'in `Seek` davranışı hata konumu aritmetiğinden çıkarıldı, `plist`/std kaynağı satır satır okunmadı.
- **Koyu tema:** Harness'ın `colorScheme: 'dark'` seçeneği uygulamanın temasını değiştirmedi (`n1-apps-modal-800-dark.png` açık temalı; tema tercihten geliyor); koyu tema bu raporda DOĞRULANMADI.
- **Taklit sınırı:** Uygulamalar ve Başlangıç komutları taslakta yok; kendi `invoke` sarmalayıcımın DTO'ları kaynaktan okundu, uçtan uca (gerçek arka uç + gerçek pencere) birleşim görülmedi. Flock senaryosu `libc::flock` ile taklittir; gerçek Chrome çalıştırılmadı (B-listesine eklenmedi, "KİLİTLİ rozeti çalışan tarayıcıyı yakalamıyor" P05-E1 olarak zaten biliniyordu).
- **Kapsam dışı/planlı:** Edge, Brave, Opera, Arc, Vivaldi tarayıcıları: PLANLI (alt proje 3). Uygulama başına kullanım süresi ve "kullanılmayan uygulama": PLANLI (alt proje 6).
- **Gözlem (hata değil):** Çöp modunda önbellek dosyaları klasör yapısı olmadan tek tek ve düz adla (`maccare-<pid>-<sıra>-<yaprak>`, örn. `maccare-66890-0-f1`) Çöp'e gider; sahte evde 3 dosya = 3 Çöp öğesiydi, gerçek Chrome önbelleğinde ölçek ölçülmedi.

## 7. En önemli 3 şey

1. **P19-B1 (Yüksek):** İkili (bplist) `Info.plist` ya da LaunchAgent plist'i olan uygulamanın kalıntıları hiç bulunmuyor ("Kalıntılar taranamadı", nedensiz); düzeltme tek satır (`.take()` kaldırmak). Testler hazır (`s04_binary_*`).
2. **P19-B5 / B7 (Yüksek):** Tarayıcı temizliği körlüğü — depo kendi dışlamasında Chrome önbelleğini `Library/Caches/Google/Chrome`'a koyuyor ama tarayıcı taraması orada aramıyor; okunamayan tarayıcı klasörü de sessizce "0 B" veriyor. Bu iki boşluk "Tarayıcı Temizliği temiz" yanılsaması yaratır.
3. **P19-B2 / B3 (Orta):** Kalıntı temizliğinde iki yönlü güven sorunu — aynı kimlikli öteki kopya kuruluyken kullanıcının verisi siliniyor; tersine, çalışan uygulamanın klasöre tek dosya yazması meşru kalıntı temizliğini reddettiriyor ve yeniden deneme yok.
