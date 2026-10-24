# Volkan (Persona 16, akış QA mühendisi) — İşlevsel Test Raporu

## 1. Kapsam ve yöntem

Ekranlar: Genel Bakış (Hızlı Tarama, Derin Analiz) ve Hızlı Temizlik. Zincir: tara → seç → onayla → temizle → istatistik.

**Arka uç (gerçek kod, sahte ev).** Test dosyası `tests/qa_16_volkan.rs`. Yalnız `*_at` dikişleri çağrıldı: `quick::start_quick_scan_at`, `quick::start_deep_scan_at`, `quick::perform_quick_clean_at`, `quick::get_statistics_at`. Tercih ve istatistik dosyaları `persistence::LocalStore::for_home(tempdir)` ile yazıldı/okundu. Her test kendi `tempfile::tempdir()` evinde çalışır; gerçek `HOME`, gerçek `~/.Trash`, `launchctl`, yardımcı yok. `LAST_SCAN` tek küresel durum olduğundan tara → temizle yapan testler `serial()` kilidini alır.

- Koşum: `CARGO_INCREMENTAL=0 cargo test --test qa_16_volkan` → **54 geçti** (biri `scanner` modülünden gelen yerleşik test), **8 ignore**, 0 kaldı.
- Hata testleri: `CARGO_INCREMENTAL=0 cargo test --test qa_16_volkan -- --ignored` → 8 testin 8'i kırmızı, her biri etiketlenen nedenle (günlük: `scratchpad/p16/final_ignored.log`).
- `CARGO_INCREMENTAL=0 cargo clippy --test qa_16_volkan -- -D warnings` temiz. `cargo fmt` koşulmadı (`rustfmt --check` biçim farkı gösteriyor; biçimlendirme sende).

**Arayüz (Playwright harness + taslak).** Ekranlar 1080×800 açık temada açıldı; bant ölçümü ayrıca 800×600'da yapıldı. Taslağın `perform_quick_clean` cevabı sabittir (her zaman başarı, durum tutmaz) ve `get_statistics` `null` döner; bu yüzden harness'ın üstüne `scratchpad/p16/lib.cjs` içinde bir **sarmalayıcı** koydum: `window.__TAURI__.core.invoke`'u sarar, `LAST_SCAN` anlamını (her tarama durumu değiştirir; temizlik seçilen kategoriyi tüketir; durum yoksa `Önce tarama yapılmalıdır (Aday bulunamadı)`; durumda olmayan kategori sessizce 0 taşır; kategori başına bir istatistik işlemi) taklit eder. Bu anlamların hepsini önce gerçek Rust kodunda test ettim (`s02_*`, `s03_*`, `s04_*`); sarmalayıcı yalnız onları yeniden üretir. Betikler: `inv.cjs`, `ui1.cjs`, `ui5.cjs`, `ui7.cjs`, `ui8.cjs`, `ui8b.cjs`, `ui9.cjs`, `ui10.cjs`, `band.cjs`, `band2.cjs`, `cancel.cjs` (hepsi `scratchpad/p16/`). Konsolda uygulama hatası çıkmadı (tek uyarı: izin penceresini açan `get_trash_size` taslak hatası, beklenen).

## 2. Senaryo tablosu

| # | Senaryo | Sonuç | Kanıt | Not |
|---|---|---|---|---|
| 1 | Boş sahte evde hızlı tarama: "0 öğe", hata yok; arayüzde boş durum | ✅ Geçti | `s01_empty_home_quick_scan_reports_zero_without_issues`, `s01_deep_scan_of_empty_home_with_both_options_is_also_zero`, `s01_clean_after_empty_scan_then_clean_again_asks_for_a_scan`; arayüz `ui1.cjs`, `gb-empty.png`, `qc-empty.png` | Genel Bakış: "Temizlenecek bir şey bulunamadı. Mac'in tertemiz."; Hızlı Temizlik: "0 öğe · 0 B", üç kart "Temizlenecek öğe yok", kutular kilitli. Yan bulgular: B8, B11, B13 |
| 2 | Önbellek/günlük/geliştirme dosyalı evde tara → seçili kategoriyi temizle (Çöp, sahte `.Trash`): taşındı mı, rapor, istatistik (1 işlem) | ❌ Kaldı | `s02_trash_mode_moves_selected_category_and_records_one_operation` (geçti); `s02_one_click_with_three_categories_counts_one_operation` (BUG B1, kırmızı); arayüz `ui10.cjs` 10c | Tek kategoride her şey doğru: 3 dosya taşındı, içerik ve adlar Çöp'te korunmuş (`maccare-<pid>-<n>-<ad>`), 600 bayt, 1 işlem. Varsayılan seçimle (3 kategori işaretli) tek tıklama **3 işlem** yazıyor (B1) |
| 3 | Kategori seçimi: seçilmeyen korunur, sonra temizlenebilir | ✅ Geçti | `s03_unselected_categories_survive_and_clean_in_a_second_stage`, `s03_empty_unknown_or_foreign_selection_consumes_nothing`, `s03_category_names_accept_turkish_and_any_case`, `s03_a_new_scan_replaces_the_previous_scan_state`, `s03_recleaning_a_done_category_while_others_remain_is_a_silent_zero` | İki aşamalı temizlik (Önbellek → Günlük → Geliştirme) çalışıyor. Boş/bilinmeyen/tarayıcı kategorisi seçimi hiçbir şeyi tüketmiyor. Tamamı tüketilmiş durumda ikinci temizlik `Önce tarama yapılmalıdır`, bir kısmı kalmışsa sessiz 0 başarı (B10'un kökü) |
| 4 | Tarama sonrası dosya değişti/silindi: kısmi başarı raporu, diğer dosyalar | ✅ Geçti | `s04_partial_failure_reports_each_cause_and_moves_the_rest`, `s04_permanent_modes_refuse_files_changed_after_scan`, `s04_swapped_scan_root_moves_nothing_from_either_tree`, `s04_swapped_parent_directory_or_leaf_type_is_refused_in_every_mode`, `s04_everything_gone_after_scan_is_all_failed_and_not_recorded`, `s04_failed_candidates_are_consumed_a_retry_needs_a_fresh_scan` | Silinen/büyüyen/bağlantıyla değişen dosya reddedildi, öbürleri taşındı (2 taşındı, 3 başarısız, 200 bayt, 1 işlem); `decoy.txt` dokunulmadı; kalıcı/güvenli biçimde de aynı. Sayılar doğru; **metinler** değil: B3, B4 |
| 5 | Derin Analiz sınır değerleri: eşiğin tam üstü/altı, 29/30 gün, noktalı ve paket dışlamaları | ✅ Geçti | `s05_large_file_threshold_is_inclusive`, `s05_saved_threshold_outside_the_valid_range_falls_back_to_500_mib`, `s05_downloads_age_boundary_is_30_days`, `s05_personal_roots_skip_hidden_dotted_and_package_entries`, `s05_large_file_scan_skips_packages_git_trees_and_downloads`, `s05_quick_scan_age_boundary_follows_the_saved_day_count`, `s05_deep_scan_two_stage_clean_only_touches_the_selected_personal_category`; arayüz `ui5.cjs` | Eşik dahil (`>=`): eşik−1 yok, eşik ve eşik+1 var. 30 gün dahil (30 gün −60 sn yok, 30 gün +60 sn var). Gizli girdiler, `.photoslibrary`, `.app`, `.git`, sembolik bağlantı dışarıda. Ayarlar'a 1200 yazınca Genel Bakış etiketi ve ipucu "1200 MB" oluyor. Paket dışlama kuralı Hızlı Tarama'da yanlış çalışıyor: B7; noktalı klasör (`proje.v2`) sessizce atlanıyor (tasarım, bkz. §3 not) |
| 6 | Kalıcı ve güvenli silme: ön denetim reddi mesajı, Çöp'e hiçbir şey gitmez | ✅ Geçti | `s06_secure_delete_preflight_refusals_leave_files_and_trash_untouched`, `s06_secure_delete_zeroes_content_and_never_uses_trash`, `s06_delete_mode_leaves_trash_untouched_even_when_it_exists`, `s06_delete_mode_refuses_unwritable_parent_and_trash_mode_fails_too` | Güvenli silmede sabit bağlantılı, seyrek ve salt okunur dosya reddedildi ("başka bağlantıları var", "seyrek", "yazma izni yok" + "hiçbir şey silinmedi"); sabit bağlantının öbür adı sıfırlanmadı; `.Trash` yalnız bırakılan nöbetçi dosya kaldı. Açık tutamaçla silme sonrası okuma: içerik sıfır. Ret mesajında dosya adı iki kez geçiyor: B5 |
| 7 | `mode` göndermeyen çağrı kayıtlı `default_disposal`'a düşer mi | ✅ Geçti | `s07_missing_mode_uses_saved_delete_default_and_never_touches_trash`, `s07_missing_mode_uses_saved_secure_delete_default`, `s07_explicit_mode_overrides_the_saved_default_in_both_directions`, `s07_corrupt_or_out_of_range_preferences_fall_back_to_trash`, `s07_unrecognised_mode_text_from_ipc_means_trash`; arayüz `ui7.cjs` | Kayıtlı Delete/SecureDelete iken `None` o biçimde siler, `.Trash`'e dokunmaz, istatistikte biçim kaydı doğru. Açık `mode` her iki yönde varsayılanı eziyor. Bozuk ya da sınır dışı tercih dosyası ve tanınmayan IPC metni `Trash`'e düşüyor (güvenli yön). Arayüz her çağrıda `mode` gönderiyor (`Trash`, `Delete`, `SecureDelete` üçü de görüldü) |
| 8 | Arayüz: Genel Bakış'ta tüm düğmeler, Tümünü seç, kutular, temizle akışı, sonuç bandı | ❌ Kaldı | `ui8.cjs`, `ui8b.cjs`, `band.cjs`; `gb-results.png`, `gb-results-open.png`, `gb-after-clean.png`, `gb-partial.png`, `gb-err-trash.png`, `band-genel-bakis-1080.png` | Ölü düğme yok; Hızlı Tarama, Derin Analiz (iki seçenekli), Tümünü seç/kaldır, satıra/etikete/Enter/Space ile seçme, Dosyaları gör, Yeniden Tara, Tarayıcı Temizliği'ne Git, onay penceresi (Esc, Vazgeç, Onayla) çalışıyor; Vazgeç ve Esc `perform_quick_clean` çağırmıyor. Kaldığı yer: temizlik hata verip sonuçlar yerinde kaldığında bant 1080×800'de ekranın altında (B9); kısmi başarıda başlık metni bayat (B11) |
| 9 | Arayüz: tarama sürerken kilit, çift tıklama, gezinme tarama başlatır mı | ✅ Geçti | `ui9.cjs` | Tarama sürerken Hızlı Tarama, Derin Analiz, iki seçenek kutusu, Yeniden Tara, Tümünü seç, kategori kutuları devre dışı (Hızlı Temizlik'te de). Aynı tikte 3 `click()`, `dblclick`, Enter×2: her biri **1** `start_quick_scan`; Hızlı Tarama + Derin Analiz aynı tikte: 1 + 0. Temizle düğmesine çift `click()` tek pencere, çift onay tek `perform_quick_clean`. 11 ekranı tek tek gezme + ⌘1…⌘9 tuşları: tarama/temizlik çağrısı farkı 0, gezinmede yalnız `get_system_metrics` |
| 10 | Arayüz: Hızlı Temizlik'te aynı akışlar; Genel Bakış ile paylaşılan durum tutarlı mı | ❌ Kaldı | `ui10.cjs`, `qc-results.png`, `qc-after-first.png`, `qc-after-second.png`, `gb-stale.png`, `gb-stale-clean.png`, `qc-stale-clean.png` | Hızlı Temizlik akışı (boş kategori kilitli, seç/kaldır, kısmi temizlik, ikinci temizlik, biçim seçimi, sıfırlama) çalışıyor. Paylaşılan durumda tutarsızlık: iki ekran aynı küresel `LAST_SCAN`'ı değiştiriyor ama birbirinin sonuçlarını geçersiz kılmıyor (B10); Hızlı Temizlik'te "5 öğe · 8,2 GB" başlığı kısmi temizlikten sonra güncellenmiyor (B12) |

Sayım: ✅ 7 · ❌ 3 · ⚠️ 0.

## 3. Hatalar

Veri kaybı, yanlış dosya silme ya da güvenlik kuralı ihlali bulunmadı (bkz. §4). Aşağıdaki hataların hiçbiri Kritik ya da Yüksek değil.

**P16-B1 · Orta · Tek "Temizle" tıklaması seçili kategori sayısı kadar işlem sayıyor**
- Yeniden üretme: `CARGO_INCREMENTAL=0 cargo test --test qa_16_volkan -- --ignored s02_one_click_with_three_categories_counts_one_operation`. Arayüz: Genel Bakış → Hızlı Tarama → (Önbellek + Geliştirme varsayılan işaretli) → Seçilenleri Temizle → Onayla; KPI "BAŞARILI İŞLEM" `2 Görev` (`ui10.cjs` 10c, `gb-kpi-onecick.png`).
- Beklenen: bir temizleme = bir işlem (`afdab0b` commit mesajı, görev tanımı).
- Gerçek: `["Caches","Logs","Development"]` tek çağrıda `operations = 3`, 3 geçmiş satırı (`s02_one_click_with_three_categories_writes_one_row_per_category_today` bugünkü davranışı kilitliyor).
- Kanıt: `src/tauri_commands/quick.rs:406-415` her `StatsCategory` için ayrı `record_stats_or_issue`; `src/persistence.rs:316` her toplu çağrıda `operations + 1`. Varsayılan seçim üç kategoriyi birden işaretlediği için ana akışın kendisi etkileniyor; "İstatistikler" ve Genel Bakış'taki işlem sayısı şişiyor.
- Etiket: YENİ (önceki turun "dosya başına işlem" bulgusu `afdab0b` ile düzeltildi; kalıntı kategori başınadır).

**P16-B3 · Orta · Taşıma/silme hataları kullanıcıya ham İngilizce işletim sistemi ya da iç mesajla gidiyor**
- Yeniden üretme: `-- --ignored s04_failure_messages_are_turkish`. Arayüz: sarmalayıcıda `injectFail` ile `gb-partial.png` ("4 öğe Çöp Sepeti'ne taşındı, 1 öğe taşınamadı. İlk sorun: com.spotify.client/Data/f.bin: No such file or directory (os error 2)").
- Beklenen: Türkçe arayüzde Türkçe neden.
- Gerçek (testlerde `--nocapture` ile görülen metinler): `app/vanish.bin: No such file or directory (os error 2)`, `app/grow.bin: candidate changed since scan`, `app/swap.bin: candidate changed to a non-regular file`, `scan root changed since scan`, `app/sub/b.bin: a path led outside of the filesystem` (ara klasör bağlantıyla değişince), Çöp modunda yazılamayan klasör için `locked/f.bin: Permission denied (os error 13)`; tarama `issues` içinde `locked: Permission denied (os error 13)` ve `Önbellekler: scan ancestor is not a real directory`. Arayüz `issues[0]`'ı "İlk sorun:" ile aynen basıyor (`ui/app.js:1831`, `2261`).
- Etiket: YENİ (önceki turdaki "harici disk reddi İngilizce" aynı kök; Hızlı Temizlik örnekleri yeni).

**P16-B4 · Orta · Taramadan sonra kendiliğinden silinen dosya "taşınamadı" (başarısız) sayılıyor**
- Yeniden üretme: `-- --ignored s04_file_that_vanished_by_itself_is_not_counted_as_a_failure`.
- Beklenen: hedef zaten yok; amaç (dosyanın yerinde olmaması) sağlandı; başarısız sayılmaz ya da ayrı "zaten silinmişti" notu.
- Gerçek: `failed_count = 1`, `issues = ["app/gone.bin: No such file or directory (os error 2)"]`. Arayüzde sonuç bandı kırmızı ve düğme sarsılıyor (`ui/app.js:1828-1832`). Önbellek ve günlük dosyalarını uygulamalar kendileri sildiği için bu durum tarama ile temizleme arası dakikalarda sık yaşanır.
- Etiket: YENİ.

**P16-B9 · Orta · Genel Bakış'ta temizlik hatası bandı varsayılan pencerede ekran dışında**
- Yeniden üretme: `node scratchpad/p16/band.cjs` (sarmalayıcıda `cleanError: "Çöp Sepeti doğrulanmış bir klasör değil ya da başka bir diskte"`): Genel Bakış → Hızlı Tarama → Seçilenleri Temizle → Onayla.
- Beklenen: hata ya da kısmi başarı mesajı görünür bölgede (ya da kaydırılarak getirilmiş).
- Gerçek: 1080×800'de iki kategorili sonuç listesiyle bant `top = 792`, `bottom = 812`, `innerHeight = 800` (`band-genel-bakis-1080.png`: yalnız kırmızı üst kenar görünüyor). Uygulama bandı kaydırmıyor. Aynı akış 800×600'de `top = 365` (görünür), Hızlı Temizlik'te 1080×800 `top = 230` (görünür). Hata durumunda sonuçlar yerinde kaldığı için liste uzun ve bant listenin altına ekleniyor; kullanıcı yalnız düğmenin kısa sarsıntısını görüyor.
- Kanıt: `ui/app.js:1816` `showInvokeError(cleanBtn, res)` bandı düğmenin satırına ekler; kaydırma çağrısı yok.
- Etiket: YENİ (önceki turda aynı desen yalnız Disk Haritası için raporlanmıştı: P04-E1, P09-E1).

**P16-B10 · Orta · Genel Bakış ve Hızlı Temizlik aynı küresel tarama durumunu paylaşıyor, birbirinin sonuçlarını geçersiz kılmıyor**
- Yeniden üretme (`ui10.cjs` 10d, 10f; sarmalayıcı `LAST_SCAN` anlamıyla; anlamın kendisi `s03_a_new_scan_replaces_the_previous_scan_state`, `s03_recleaning_a_done_category_while_others_remain_is_a_silent_zero` ile Rust'ta doğrulandı):
  1. Genel Bakış → iki Derin Analiz kutusunu işaretle → Derin Analiz (satırlar: Önbellekler, Geliştirici artıkları, Eski indirilenler, Büyük dosyalar).
  2. Hızlı Temizlik → Taramayı Başlat (arka uç durumu yalnız Önbellek + Geliştirme olur).
  3. Genel Bakış'a dön: dört satır duruyor, "Tarama bitti! 16,0 GB temizlenebilir dosya hazır." yazıyor.
  4. Yalnız Eski indirilenler + Büyük dosyaları seç → Onayla.
- Beklenen: sonuçların geçersiz olduğu belli olur ya da işlem reddedilir.
- Gerçek: `perform_quick_clean({categories:["Downloads","LargeFiles"]})` hata vermeden **0 öğe** döndürüyor; arayüz iki satırı kaldırıyor ve "Hiçbir öğe taşınamadı." gösteriyor (`gb-stale-clean.png`). Dosyalar yerinde ama satırların kalkması işlemin bittiğini düşündürüyor. Eşzamanlı sürümü (10f): Genel Bakış Derin Analiz'i sürerken Hızlı Temizlik taraması başlatılırsa durum sonra bitenin olur; Genel Bakış üç kategoriyi (Eski indirilenler dahil) temizleyince bant "Temizlik tamamlandı: 5 öğe (8,2 GB)" diyor ve seçilen Eski indirilenler hiç işlenmediği hâlde satırı kalkıyor. Durum tamamen tüketilmişse akış doğru (10e): `Önce tarama yapılmalıdır (Aday bulunamadı)` bandı + boş duruma dönüş.
- Etiket: YENİ.

**P16-B13 · Orta · Tarama `issues` listesi arayüzde hiç gösterilmiyor**
- Yeniden üretme: arka uç `s05_unreadable_cache_folder_is_reported_in_scan_issues` (kilitli klasör için `["locked: Permission denied (os error 13)"]`, kalan dosya sayıldı); arayüz `ui1.cjs`: `issues` dolu boş-sonuçlu taramada sayfa metninde "Permission denied" yok; Genel Bakış "Temizlenecek bir şey bulunamadı. Mac'in tertemiz." diyor.
- Beklenen: okunamayan klasörler kullanıcıya bildirilir.
- Gerçek: `renderOverviewResults` (`ui/app.js:1697-1735`) ve `renderQcResults` (`ui/app.js:1933-1964`) `scan.issues`'u okumuyor. Okunamayan ya da bağlantı olan kök sessizce "0 B / tertemiz" olarak görünüyor.
- Etiket: YENİ (önceki turda kalıntı taraması için benzeri: P07-E2).

**P16-B2 · Düşük · `.Trash` yoksa Çöp modu ham işletim sistemi hatası veriyor**
- Yeniden üretme: `-- --ignored s02_missing_trash_folder_error_is_a_turkish_actionable_message`.
- Beklenen: Türkçe, yönlendirici mesaj. Gerçek: `No such file or directory (os error 2)` (`src/scanner/trash_probe.rs:28`, `?` ile ham hata). Tarama durumu doğru biçimde korunuyor (`s02_missing_trash_folder_keeps_scan_state_and_a_retry_can_still_clean` geçti): Delete ile yeniden deneme çalışıyor.
- Etiket: YENİ.

**P16-B5 · Düşük · Kalıcı/güvenli silme ret mesajında dosya adı iki kez**
- Yeniden üretme: `-- --ignored s06_refusal_message_names_the_file_once`.
- Gerçek: `app/linked.bin: linked.bin: dosyanın başka bağlantıları var; hiçbir şey silinmedi`. `quick.rs:401` göreli yolu ekliyor, `eraser.rs:167-172` `refuse` yine adı ekliyor.
- Etiket: YENİ.

**P16-B6 · Düşük · 240 bayt ve üstü dosya adı Çöp modunda taşınamıyor**
- Yeniden üretme: `-- --ignored s08_long_leaf_name_still_moves_to_trash`. Sınır ölçüldü: 5 haneli pid ile 239 bayt geçiyor, 240 bayt `File name too long (os error 63)` ile kalıyor (Çöp adı `maccare-<pid>-<n>-` öneki 16 bayt).
- Beklenen: 255 baytlık geçerli ad taşınır. Gerçek: dosya yerinde kalıyor, `failed_count = 1`. `s08_long_leaf_name_is_deleted_by_permanent_mode_and_the_failure_is_loud` hatanın sessiz olmadığını, dosyanın yerinde kaldığını doğruluyor. Kaynak `src/cleanup.rs:198-201`.
- Etiket: YENİ.

**P16-B7 · Düşük · Adı `.app` ile biten önbellek klasörü paket sanılıp taranmıyor**
- Yeniden üretme: `-- --ignored s05_cache_folder_whose_name_ends_in_dot_app_is_scanned`.
- Beklenen: `Library/Caches/com.vendor.app/a.bin` ve `com.vendor.tool/a.bin` ikisi de aday (2). Gerçek: 1. `s05_real_app_bundle_inside_caches_is_never_descended` gerçek paketin (`Updater.app/Contents/...`) içine girilmediğini doğruluyor: kural doğru amaca hizmet ediyor ama her derinlikteki her klasöre uygulanıyor.
- Kanıt: `src/scanner/mod.rs:249-254`, `is_package` için `extension == "app"`; paket kimliği biçimli klasör adı (`com.firma.uygulama.app`) paketle karışıyor. Sessiz eksik sayım; Genel Bakış'ta o klasörün önbelleği hiç görünmüyor.
- Etiket: YENİ.

**P16-B8 · Düşük · Salt okunur tarama ev klasöründe klasör oluşturuyor**
- Yeniden üretme: `-- --ignored s01_scan_only_reads_the_home_it_creates_nothing`.
- Gerçek: taramadan sonra ev klasöründe `Library/Application Support/MacCare` var. Kaynak: `quick.rs:178-183` `quick_clean_age` → `LocalStore::for_home` → `open_or_create_child` (`persistence.rs:173-182`). AGENTS.md tercihlerin bu klasörde tutulmasına izin veriyor; yine de tarama yalnız okuma yapmıyor. Gerçek kullanıcıda klasör zaten vardır; ilk açılışta oluşur.
- Etiket: YENİ.

**P16-B11 · Düşük · Başarısız/kısmi temizlikten sonra Genel Bakış başlığı bayat**
- Yeniden üretme: `ui8b.cjs` "Kısmi başarısızlık bandı": konuşma balonu "Tarama bitti! 8,2 GB temizlenebilir dosya hazır." ve "TEMİZLİĞE HAZIR" damgası tüm sonuçlar tüketildikten sonra da kalıyor (`gb-partial.png`, `gb-err-noscan.png`). Başarıda güncelleniyor ("Harika! …", "TEMİZLENDİ"; `ui/app.js:1835-1837`); hata ve kısmi dalında güncellenmiyor (`ui/app.js:1828-1832`). Boş taramada balon "Tarama bitti! 0 B temizlenebilir dosya hazır." diyor, altındaki "Mac'in tertemiz." ile çelişiyor (`gb-empty.png`).
- Etiket: YENİ.

**P16-B12 · Düşük · Hızlı Temizlik "Tarama sonuçları" özeti kısmi temizlikten sonra güncellenmiyor**
- Yeniden üretme: `ui10.cjs` 10a. Önbellek temizlendikten sonra başlık "5 öğe · 8,2 GB" kalıyor, geriye 2 öğe · 4,3 GB kaldı (`qc-after-first.png`). `ui/app.js:1962` yalnız tarama sonunda yazıyor; temizlik işleyicisi (`ui/app.js:2229-2270`) yenilemiyor.
- Etiket: YENİ.

**P16-B14 · Düşük · Tarama iptal edilemiyor**
- Genel Bakış ve Hızlı Temizlik ilerleme alanında düğme yok (`cancel.cjs`: iki alanda da `[]`). Arka uçta `AtomicBool::new(false)` hiç set edilmiyor (`src/tauri_commands/quick.rs:196`, `209`). İlerleme aşamaları gerçek ilerleme değil, 900 ms'lik zamanlayıcı (`SCAN_STAGES`, `ui/app.js:163`, `191`); her tarama en az 1200 ms bekliyor (`SCAN_MIN_MS`, `ui/app.js:164`). Disk Haritası'nda iptal var.
- Etiket: YENİ.

**Bilerek hata saymadığım gözlemler**
- Kişisel köklerde (İndirilenler, Masaüstü, Belgeler, Filmler) noktalı her klasör paket sayılıp atlanıyor (`proje.v2/old3.dmg` aday değil; `s05_personal_roots_skip_hidden_dotted_and_package_entries`). Kod yorumunda amaç belirtilmiş (`scanner/mod.rs:247-248`); kullanıcıya "şu klasörler atlandı" bilgisi gösterilmiyor.
- "Yeniden Tara" düğmesi taramayı başlatmaz, başlangıç durumuna döner (AGENTS.md kuralıyla uyumlu); etiket ek bir tıklama gerektiğini söylemiyor.
- Genel Bakış KPI'sı "Görev", İstatistikler ekranı "İşlem" diyor (`ui/app.js:1487` ve `4227`).
- Onay penceresinde dosya sayısı/bayt yok; açıklama yalnız "Seçili N grup temizlenecek." Kalıcı biçimde "Klasör seçiliyse…" cümlesi dosya temizliğinde de görünüyor (`IRREVERSIBLE_TEXT`, `ui/app.js:1189`).
- Temizlik sürerken "Tümünü seç" etiketi kısa süre "(0)" gösteriyor (kutular devre dışıyken sayım 0).
- Boş üst klasörler yerinde kalır (`s02_trash_mode_moves_...`).
- Kazanılan alan mantıksal boyuttur (`freed_bytes` = dosya uzunluğu): seyrek ve sabit bağlantılı dosyalarda gerçek boşalan alandan büyük olabilir (kodda `logical_bytes` olarak adlandırılmış; ölçülmedi).

## 4. Testle ONAYLANAN davranışlar

- Seçilmeyen kategoriye ve tarama dışı dosyaya dokunulmaz; boş, bilinmeyen ya da tarayıcı kategorisi seçimi tarama durumunu tüketmez (`s03_empty_unknown_or_foreign_selection_consumes_nothing`).
- Taramadan sonra değişen dosya (boyut, mtime, ino, normal dosyadan bağlantıya/klasöre) üç biçimde de (Çöp, Delete, SecureDelete) reddedilir; bağlantı hedefi (`decoy.txt`) ve başka dosya dokunulmadan kalır (`s04_partial_failure_*`, `s04_permanent_modes_refuse_files_changed_after_scan`, `s04_swapped_parent_directory_or_leaf_type_is_refused_in_every_mode`).
- Tarama kökü değiştirilirse (`Caches` yeniden adlandırılıp yenisi konursa) hiçbir şey taşınmaz, hiçbir istatistik yazılmaz (`s04_swapped_scan_root_moves_nothing_from_either_tree`).
- `.Trash` yok ya da sembolik bağlantıysa Çöp modu işlem yapmadan reddeder, tarama durumunu tüketmez, bağlantının hedefine yazmaz (`s02_missing_trash_folder_keeps_scan_state_*`, `s02_symlinked_trash_is_refused_*`).
- Kalıcı biçimler `.Trash`'e hiç dokunmaz (nöbetçi dosya sağlam); güvenli silme içeriği sıfırlar (açık tutamaçla kanıtlandı) ve sabit bağlantılı, seyrek, salt okunur dosyayı hiçbir şey yapmadan reddeder; ret edilen dosyalar Çöp'e gitmez.
- `default_disposal` kaydı `mode` göndermeyen çağrıya uygulanır; bozuk/sınır dışı tercih ve tanınmayan IPC metni `Trash`'e düşer; açık `mode` varsayılanı her iki yönde ezer.
- Aynı yaprak adı iki temizlikte çakışmaz (`maccare-<pid>-<n>-<ad>` yeniden dener), 300 aynı adlı dosya tek temizlikte taşınır; Türkçe karakterli ve boşluklu adlar korunur.
- Derin Analiz sınırları: eşik `>=`, 30 gün `>=`; kayıtlı eşik geçersizse 500 MiB'a düşer; gizli girdiler, paketler, `.git`, sembolik bağlantılar kişisel köklerde dışarıda.
- İstatistik: tek kategori = 1 işlem ve toplam bayt doğru; geçmiş en yeniden eskiye; hiç başarı yoksa kayıt yazılmaz.
- Arayüz: tarama yalnız tıklamayla başlar; çift tıklama/çift Enter tek tarama; gezinme tarama ve temizlik çağrısı üretmez; onay penceresi Esc ve Vazgeç ile çağrı yapmaz; her temizlik çağrısı seçilen `mode`'u taşır; Ayarlar'daki büyük dosya eşiği Genel Bakış etiketine ve ipucuna yansır.

## 5. Öneriler

- **P16-G1** · Fayda: yüksek (KPI doğruluğu) · Efor: S · `src/tauri_commands/quick.rs` (kategori döngüsü yerine tüm kategorilerin boyutlarını tek `record_disposed_batch` çağrısında topla; geçmiş satırı kategori kırılımını koruyacaksa `persistence.rs`'e "tek işlem, çok satır" kaydı) · ilgili: B1. Önce: `quick.rs:406-415` kategori başına `record_stats_or_issue`. Sonra: bir `perform_quick_clean` = bir işlem; `s02_one_click_with_three_categories_counts_one_operation` yeşile döner.
- **P16-G2** · Fayda: yüksek · Efor: S/M · `src/tauri_commands/quick.rs`, `src/scanner/mod.rs`, `src/cleanup.rs`, `src/eraser.rs`, `src/scanner/trash_probe.rs` · ilgili: B2, B3, B4, B5. Rapora giren `io::Error`'ları tek bir Türkçe çeviri fonksiyonundan geçir (`NotFound` → "dosya zaten yok", `InvalidData` iç mesajları → "taramadan sonra değişti", `PermissionDenied`, `ENAMETOOLONG`); `NotFound`'u başarısız değil "zaten silinmiş" say; `eraser::refuse`'un yol önekini kaldır ya da `quick.rs`'in ekleyeceği yolu atla.
- **P16-G3** · Fayda: orta · Efor: S · `ui/app.js` (`showInvokeError` ve kısmi/hata dalı) · ilgili: B9, B11. Hata ve kısmi başarı bandını `scrollIntoView({block:'nearest'})` ile görünür kıl, hata dalında `robotQuote`/damgayı sıfırla ("Temizlik bitmedi: N öğe taşınamadı"). `showInlineAlert` içinde yapılırsa bütün ekranların bantları düzelir.
- **P16-G4** · Fayda: orta · Efor: M · `src/tauri_commands/quick.rs` (`ScanState`'e tarama kimliği: `start_*_scan` `scanId` döndürür, `perform_quick_clean` ona bağlanır), `ui/app.js` · ilgili: B10. Kimlik uyuşmazsa `Tarama değişti; yeniden tara` hatası ver; ya da başka ekran taradığında ötekinin sonuçlarını boş duruma çevir.
- **P16-G5** · Fayda: orta · Efor: S · `ui/app.js` (`renderOverviewResults`, `renderQcResults`) · ilgili: B13. `scan.issues` doluysa sonuç alanında "N klasör okunamadı" notu ve ilk nedeni göster; "Mac'in tertemiz" yalnız `issues` boşken.
- **P16-G6** · Fayda: düşük · Efor: S · `src/scanner/mod.rs:249-254` · ilgili: B7. Paketi ad yerine içerik ile tanı (`Contents/Info.plist` var mı) ya da yalnız kökün doğrudan çocuğu olmayan `.app`'leri atla.
- **P16-G7** · Fayda: düşük · Efor: S · `src/cleanup.rs:198-201` · ilgili: B6. Çöp adında yaprak adını 200 bayta kırp (UTF-8 sınırında), ya da öneki kısalt.
- **P16-G8** · Fayda: düşük · Efor: S · `src/tauri_commands/quick.rs:178-183`, `191` · ilgili: B8. `quick_clean_age`/`large_file_threshold` için klasör oluşturmayan salt okunur bir `LocalStore::open_existing` kullan.
- **P16-G9** · Fayda: düşük · Efor: S · `ui/app.js:1962`, `2229-2270`; `quick.rs:196` · ilgili: B12, B14. Temizlik sonrası özet satırını kalan kategorilerden yeniden hesapla; taramaya iptal bayrağı ve "Vazgeç" düğmesi ekle (arka uç `AtomicBool` bağla).

## 6. Engellenen / yapılamayan

- Gerçek Tauri penceresi, gerçek `~/.Trash`, Finder "Geri Koy", TCC izin istemleri ve Tam Disk Erişimi ile Çöp taşıma: kurallar gereği çalıştırılmadı. Çöp taşıma sahte ev içindeki `.Trash` klasörüyle doğrulandı (aynı aygıt, `renameatx_np`).
- Gerçek bir macOS `~/Library/Caches` ağacında TCC'nin okunamayan alt klasörleri (B13'ün gerçek yaygınlığı): ölçülmedi. Yalnız `chmod 000` ile benzetildi.
- Arayüz testlerinde arka uç gerçek değildi. `perform_quick_clean`, `start_*_scan` ve `get_statistics` yanıtları sarmalayıcıdan geldi; sarmalayıcının anlamı Rust testleriyle doğrulananlara bağlı. Gerçek pencerede uçtan uca (tarama → temizlik → KPI) görülmedi.
- Büyük taramada (yüz binlerce dosya) süre, bellek ve `LAST_SCAN` boyutu ölçülmedi; paralel iki `perform_quick_clean` çağrısı denenmedi (arayüz çift çağrıyı engelliyor).
- Genel Bakış KPI'sının gerçek istatistikle güncellenmesi yalnız sarmalayıcının `get_statistics` yanıtıyla görüldü (`gb-kpi-after-qc.png`: `8,2 GB`, `2 Görev`).
- ⌘1…⌘9 kısayollarının ekranı gerçekten değiştirdiği doğrulanmadı; yalnız tuş basımının tarama/temizlik çağrısı üretmediği görüldü.
- Koyu tema hiç denenmedi; 800×600'da yalnız bant konumu ölçüldü (`band.cjs`); diğer akışlar 1080×800 açık temada izlendi.

## 7. En önemli 3 şey

1. **P16-B1** (Orta): varsayılan seçimle tek "Temizle" tıklaması kategori sayısı kadar işlem yazıyor (3 işaretli kutu = "3 işlem"); `afdab0b`'nin "bir temizlik = bir işlem" düzeltmesi yalnız tek kategoride tutuyor.
2. **P16-B3 + P16-B4** (Orta): temizlik sonuç bandı ham İngilizce hata gösteriyor (`No such file or directory (os error 2)`, `candidate changed since scan`) ve uygulamanın kendiliğinden sildiği önbellek dosyası "taşınamadı" sayılıp bandı kırmızıya çeviriyor.
3. **P16-B9 + P16-B10** (Orta): temizlik hata verince bant varsayılan 1080×800 pencerede ekranın altında kalıyor; Genel Bakış ile Hızlı Temizlik aynı tarama durumunu paylaşıp birbirini geçersiz kılıyor ve bayat satırlar "Hiçbir öğe taşınamadı"/yanıltıcı başarıyla sonuçlanıyor.

Güvenlik tarafı temiz çıktı: değişen dosya, bağlantıya çevrilen dosya/klasör, taşınan tarama kökü, sabit bağlantılı/seyrek/salt okunur dosya üç biçimde de reddedildi; kalıcı biçimler `.Trash`'e dokunmadı.
