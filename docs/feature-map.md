# MacCare özellik haritası

Bu belge, her ekranın durumunu, güvenlik sınırını ve doğrulayan testleri listeler.
Referans, kullanıcının sağladığı CCleaner macOS uygulamasıdır; MacCare bağımsız bir
uygulamadır: arka uç Rust, arayüz Tauri 2 üzerinde HTML/CSS/JavaScript (`ui/`).

Durum işaretleri: **var** (kullanıcı akışı tamam), **bilgi** (salt bilgilendirme),
**kapsam dışı** (yok).

Ortak kurallar (her ekranda):

- Tarama yalnız kullanıcı düğmeye bastığında başlar; açılış ve gezinme tarama başlatmaz.
- Yerleşim içerik genişliğine göre kurulur, pencereye göre değil: kart ızgaraları `.maccare-cards`
  (`auto-fit` + `minmax(min(100%, var(--card-min)), 1fr)`; `-dense` 18rem, `-wide` 22rem,
  `-compact` 8rem) kullanır, `md:`/`lg:` sütun sınıfı kullanmaz. 800 px pencerede (içerik 520 px)
  kartlar 1–2 sütuna iner ve 143-160 px'e ezilmez; kart başlık satırları, satırlar ve yapışkan
  çubuk özetleri sığmayınca sarar; kırpılan ad tam hâlini `title` olarak taşır
  (`card_grids_follow_the_content_width_not_the_window` ve komşu testler). Ölçüm:
  `tools/ui-layout-audit.js` (IPC taslağından sonra yüklenir; `__MC_AUDIT.scanScreens()`).
  Etkileşimli öğeler en az 24x24 px'tir (WCAG 2.5.8; `.maccare-target`, 24 px onay kutuları;
  `small_controls_reach_the_24_px_minimum_target`). 700 px'ten kısa pencerede yapışkan alt
  çubuklar sıkılaşır ve açıklama görsel olarak gizlenir, ekran okuyucuya açık kalır:
  800x600'de 126 px yerine 62 px (`sticky_bars_shrink_on_short_windows`).
  Açılış teması: ana pencere `tauri.conf.json`'da `create: false` ile tanımlıdır ve `main.rs` içinde
  kurulur; kayıtlı görünüm seçimi (`Application Support/MacCare/preferences.toml`) web görünümü
  boyanmadan önce `window.__MACCARE_BOOT__` verisi olarak enjekte edilir, `ui/theme-boot.js`
  (`<head>`'in başında, eşzamanlı) `html.dark`ı ilk boyamadan önce ekler, pencere zemini sayfa rengiyle
  boyanır ve pencere ondan sonra gösterilir; açılıştaki tema uygulaması geçişsizdir ve `localStorage`
  yalnız web önizlemesinde kullanılır (`tests/boot_theme.rs`, `tests/js/theme_boot.test.mjs`,
  `the_window_is_built_in_code_with_the_theme_known_before_first_paint`).
  Kaydırma çubukları görünür, ince ve temalıdır (`scrollbar-width: thin`, `--scroll-thumb` zeminde
  en az 3:1): gizli çubuk içeriğin devam ettiğini söylemiyordu (`scrollbars_are_visible_thin_and_themed`).
  Ayarlar'da tema, yazı boyutu ve "hareketi azalt" hemen uygulanır ama kalıcı kayıt "Ayarları
  Kaydet"tedir; form kayıtlı tercihten ayrıldıkça `#settingsUnsavedNote` neyin kaybolacağını söyler
  (`ui/settings-logic.js`, `tests/js/settings_logic.test.mjs`, `settings_say_when_a_change_is_not_saved`).
  Renk: odak halkası zeminde en az 3:1 (açıkta #D93F45, koyuda #FF8A8A), yer tutucu metni en az
  4,5:1 (`--placeholder`), SVG metni/izi sabit hex değil temayı izler (Disk Haritası halkası);
  koyu temada `!important`lı kart zeminini yenen durum kuralları (`.dm-row` üzerine gelme ve
  seçim) aynı önemde, daha özgüldür (`focus_ring_meets_non_text_contrast_in_both_themes`,
  `search_placeholders_are_readable_in_both_themes`, `disk_map_ring_follows_the_theme`,
  `disk_map_rows_show_hover_and_selection_in_the_dark_theme`).
  Görünüm paneli en çok 72rem (1152 px) olur ve ortalanır (`.view-pane`): 1456 px'ten geniş
  pencerede içerik 1616 px'e uzamaz; uzun açıklama notları `.maccare-measure` (50ch, ~84 karakter)
  ile okunaklı satır uzunluğunda kalır (`view_panes_have_a_maximum_content_width_and_stay_centred`,
  `long_notes_keep_a_readable_line_length`).
  Yazı ölçeği: etiket-sm 11, etiket-md 12, gövde-sm 13 px; hiçbir metin 11 px'in altında değildir
  (`type_scale_keeps_text_at_or_above_11_px`); Ayarlar'daki yazı ölçeği bunun üstüne biner.
- Tarama ilerlemesi uydurulmaz: panel geçen süreyi yazar; Hızlı Temizlik, Genel Bakış,
  Çift Dosyalar, Fotoğraflar ve Uygulamalar'da arka ucun saydığı öğe sayısı da görünür ve
  "İptal" taramayı gerçekten durdurur (iptal edilen tarama sonuç döndürmez, durum saklamaz,
  önceki sonuçlar kullanılabilir kalır; hata değil bilgi bandı). Tarayıcı ve Başlangıç
  taramaları saniyelik olduğu için iptal düğmesi taşımaz. Tek seferde tek tarama çalışır:
  ikincisi hangi ekranın taradığını söyleyen iletiyle reddedilir. Sonuç yapay alt süre
  olmadan gelir, hata da gecikmeden gösterilir (`scan_control.rs`, `ui/scan-logic.js`;
  `tests/scan_control.rs`, `tests/js/scan_logic.test.mjs`,
  `scan_flow_has_no_fake_stages_and_no_artificial_floor`).
- Temizlik yalnız seçili öğeleri, ayrı bir onay penceresinden sonra yapar; silme biçimi
  aynı pencerede seçilir (Çöp Sepeti'ne taşı varsayılan; Kalıcı sil / Güvenli sil kırmızı
  pencere ve "geri alınamaz" bandıyla; güvenli silmede SSD/APFS notu). Ayarlar'daki
  varsayılan yalnız ilk seçimi belirler. Disk Haritası'nda ≥ 100 öğede ek uyarı gösterilir
  (`tests/ui_contract.rs`: `disposal_menu_lives_in_confirm_modal_with_default_first`,
  `every_clean_flow_sends_the_chosen_mode`; `tests/disposal_commands.rs`).
- Kalıcı ve güvenli silme `src/eraser.rs` üzerinden: yetenek-göreli, sembolik bağlantı
  izlenmez, disk sınırı geçilmez, silmeden önce kimlik (dev/ino) yeniden doğrulanır;
  salt okunur ön denetimde tek sorunlu girdi seçili öğenin tamamını reddeder (değişmez
  `uchg` bayrağı dahil: silme yarıda kalmaz); seyrek, sıkıştırılmış ya da birden çok
  bağlantısı olan dosya güvenli silinmez. Yalnız Çöp'ü boşaltma, sahibi olduğumuz salt
  okunur alt klasörün (Go modül önbelleği) yazma bitini açıp siler (`tests/eraser.rs`:
  `secure_delete_preflight_keeps_folder_with_hard_linked_file_intact`,
  `secure_delete_refuses_sparse_file_but_plain_delete_removes_it`,
  `symlink_is_removed_without_touching_its_target`,
  `repairing_erase_removes_an_owned_read_only_subfolder_but_plain_erase_refuses`,
  `immutable_flag_in_a_tree_is_refused_before_anything_is_deleted`). Çöp adı
  `maccare-<pid>-<n>-<ad>` 255 baytı aşarsa ad kesilir, uzantı kalır
  (`tests/qa_17_nehir.rs`: `n10e_…`, `n10g_…`).
- Tam Disk Erişimi ya da yönetici yardımcısının arka plan izni eksikse hata yerine
  uygulama içi izin penceresi açılır; yalnız durumu yoklar, izin gelince onaylı işlemi
  sürdürür, "Vazgeç" iptal eder (`permission_modal_markup_and_kinds`,
  `tests/js/permission_logic.test.mjs`).
- "Tümünü seç (N)" ve satıra dokunarak seçim yalnız güvenli öğeleri kapsar ve onayı
  atlamaz (`tests/ui_contract.rs`: `row_select_helper_is_safe_and_keyboard_accessible`,
  `select_all_*`).
- Düğmeler meşgul / başarılı / hata durumlarını tek durum makinesiyle gösterir; hareketi
  azalt ayarı ve sistem tercihi animasyonları kapatır.

| # | Ekran | Durum | Kullanıcı akışı | Güvenlik sınırı | Ana testler |
|---|---|---|---|---|---|
| 1 | Genel Bakış | var | Hızlı tarama veya Derin Analiz → kategori sonuçları ("Dosyaları gör") → seçim → onaylı taşıma | Derin Analiz'in kişisel kökleri (eski İndirilenler ≥ 30 gün, büyük dosyalar ≥ Ayarlar'daki eşik, varsayılan 500 MB) isteğe bağlıdır, nokta ile başlayan ve paket dizinlerini atlar, her aday taşımadan önce listelenir ve "Tümünü seç"e girmez | `deep_scan_adds_opt_in_downloads_and_large_files`, `quick_scan_skips_browser_cache_trees`, `select_all_quick_clean_and_overview_pick_only_safe_boxes` |
| 2 | Hızlı Temizlik | var | Tarama → üç kategori kartı (önbellek, günlük, geliştirme artıkları) → seçim → onaylı taşıma; Çöp Sepeti boyutunu ölçme / Finder'da açma / boşaltma (Kalıcı sil ya da Güvenli sil); Sistem konumları: "Sistem Konumlarını Ölç" → satırlar → onay → yönetici parolası/Touch ID → yardımcıyla temizlik | `~/Library/Caches`, `~/Library/Logs` ve geliştirme kökleri (DerivedData, iOS DeviceSupport, Simülatör önbellekleri); tarayıcı önbellek ağaçları atlanır; boş kategori seçilemez; sembolik bağ reddi. Çöp'ü boşaltma Tam Disk Erişimi ister, `.Trash` klasörü kalır. Yardımcı yalnız `/Library/Caches`, `/Library/Logs`, `/Volumes/<ad>/.Trashes/<uid>`; sistem köklerinde üst düzey klasör ve `com.apple*` silinmez; her silme işleminde parola, yalnız son ölçümdeki öğeler | `development_root_yields_development_category`, `device_support_and_simulator_caches_are_separate_roots`, `trash_probe_sums_regular_files_and_skips_symlinks`, `empty_trash_removes_contents_and_keeps_folder`, `rows_need_admin_when_helper_is_missing_and_list_vendor_contents`, `one_grant_per_operation_is_sent_with_every_erase_and_destroyed_once`, `system_roots_keep_top_level_and_shared_folders` |
| 3 | Disk Haritası | var | Kök seç → ilerlemeli tarama (iptal edilebilir) → SVG ağaç haritası + liste (Klasörler / Büyük Dosyalar / Türler) → içine inme, breadcrumb → tek tık seç, çift tık gir, ⌘A, Shift aralığı → onaylı taşıma; "Tanınan klasörler" (Docker, simülatörler, Claude Code geçmişi, iPhone yedekleri …): adı, boyutu, içeriği, nasıl küçültüleceği, kopyalanan komut, "Haritada göster" | Yetenek-göreli ağaç; hard link tek sayılır; paketler yaprak; 200'den fazla dosya tek özet satırına katlanır; korunan yollar (ev kökü, `~/Library`, nokta dosyaları), katlanmış satırlar ve salt okunur kökler asla seçilmez; koruma yol yazımına değil kimliğe (dev/ino) göredir (ev klasörünün üstündeki ya da başka yazımla ona ulaşan kök de evi korur), korunan ağacı içeren üst klasör her biçimde reddedilir, adlar harf duyarsız karşılaştırılır; klasör taşıma dev/ino doğrulamalı; kendi uygulamasının yönettiği klasör (kendisi, içi, onu içeren klasör) toplu seçime girmez ve onayda kaybıyla söylenir, MacCare gösterdiği komutu çalıştırmaz, okunamayan klasör "okunamadı" diye görünür | `tests/disk_map.rs` (`tree_aggregates_sizes_counts_hardlinks_once_and_skips_symlinks`, `protected_paths_cover_home_root_library_and_dotfiles`, `cancelled_scan_is_flagged`), `disk_map_secure_delete_refuses_hard_linked_file`, `tests/js/diskmap_logic.test.mjs` (yerleşim, seçim, tanınan klasörler), `the_table_is_complete_disjoint_and_never_suggests_a_destructive_command`, `an_unreadable_folder_is_reported_instead_of_hidden`, `tests/ui_diskmap_minor.rs` |
| 4 | Tarayıcı Temizliği | var | Tarama → Safari / Chrome / Firefox kartları (önbellek, geçmiş, çerez) → tarayıcı ve kategori filtreleri → seçim → onaylı taşıma | Keşif salt okunur; çerezler varsayılan olarak seçilmez ve "Tümünü seç"e girmez; açık tarayıcının dosyaları kilitli işaretlenir; taşımadan önce dosya yeniden doğrulanır | `scan_finds_chrome_firefox_and_safari_entries_with_categories`, `locked_files_are_flagged_and_scan_continues`, `revalidate_rejects_changed_files`, `select_all_browser_never_touches_cookies` |
| 5 | Çift Dosyalar | var | Klasör seç → BLAKE3 gruplama → tür filtresi ve sıralama → önerilen seçim (en eski kopya saklanır) → onaylı taşıma | Her grupta "Bunu sakla" kopyası asla taşınmaz; en küçük boyut ve gizli dosyaları yok say Ayarlar'dan | `protect_newest_and_oldest_keep_one_copy_and_select_rest`, `reviewed_files_rejects_selecting_the_keeper`, `select_all_duplicates_keeps_the_kept_copy_out` |
| 6 | Fotoğraflar | var | Klasör seç → benzer seri çekimler (dHash; düz ya da boş görüntüler karşılaştırılmaz; boyut sınırı yok, her çift karşılaştırılır; grupta ilk sıradaki, saklanan kopya en yüksek çözünürlüklü, eşitse en büyük dosyadır), bulanık, karanlık, ekran görüntüsü ve okunamayan adaylar → filtre → büyük önizleme → seçim → onaylı taşıma | Bozuk görsel diğer sonuçları durdurmaz ve satırda Türkçe nedeniyle görünür; "Tümünü seç" okunamayanları dışlar (geçerli ama büyük bir dosya olabilir); HEIC/HEIF çözülmez, sayısı sonuç sayfasında bildirilir; eşikler sabit ve yerel; önizlemeler yalnız İndirilenler, Resimler, Masaüstü ve Belgeler'den salt okunur okunur | `identical_and_scaled_copies_share_dhash`, `detail_free_gradient_is_flagged_blurry_but_sharp_checker_is_not`, `dark_image_is_flagged_dark`, `select_all_photos_visible_only_and_startup_has_no_selection`, `heic_and_heif_files_are_collected_instead_of_silently_skipped`, `the_kept_copy_of_a_similar_group_is_the_highest_resolution_one`, `unreadable_images_get_turkish_reasons_that_name_the_cause`, `unreadable_photos_are_listed_with_their_reason_but_never_bulk_selected` |
| 7 | Uygulamalar | var | Tarama (`/Applications`, `~/Applications`) → seçim → onaylı kaldırma → kalıntıları listeleme → ayrı onayla kalıntıları taşıma | Bütün paket taşınır; macOS'un koruduğu paketlerde Finder üzerinden Çöp Sepeti'ne düşer; kalıntılar yalnız sabit `~/Library` konumlarından paket kimliğiyle eşleşir, `com.apple.*` ve paylaşılan üretici klasörleri eşleşmez; paket yerindeyken ya da aynı paket kimlikli başka kopya kuruluyken kalıntı temizlenmez (`tests/qa_19_sibel.rs`: `s04_other_copy_of_the_same_app_still_installed`) | `tests/leftovers.rs` (`finds_and_moves_bundle_id_leftovers_only`, `common_vendor_names_never_match_by_name`), `tests/app_trash_fallback.rs` (`fallback_recycles_when_primary_eperm`, `cross_device_root_still_analysis_only`) |
| 8 | Başlangıç | var (sınırlı) | Tarama → LaunchAgent / LaunchDaemon listesi → Apple dışı LaunchAgent'lar için aç/kapat | Plist dosyaları değiştirilmez; tek değişiklik `launchctl enable|disable gui/<uid>/<label>`; LaunchDaemon'lar ve Apple öğeleri salt okunur; seçim yok | `toggles_only_known_non_apple_user_agents`, `daemons_and_macos_items_are_not_toggleable`, `label_shared_with_apple_item_is_rejected` |
| 9 | Sistem İzleme | var | Yenile → işlemci, bellek, takas alanı, disk, pil ve sistem bilgisi | Değer yoksa "—"; telemetri yok | `battery_plist_sample_parses_health_cycles_and_temperature`, `disk_recommendations_trigger_above_threshold_only` |
| 10 | İstatistikler | var | "Serbest Kalan Alan" (kalıcı/güvenli silinen + boşaltılan Çöp), altında Çöp'e taşınan alan ayrı ("yer ancak Çöp boşaltılınca açılır"), işlem sayısı, gizlilik durumu, eşdeğerlik (geri açılan alandan) ve günlük; her günlük satırı biçimi söyler (Çöp Sepeti'ne taşındı / Kalıcı silindi / Güvenli silindi / Çöp boşaltıldı) | Yalnız başarılı öğeler; kaydedilemeyen istatistik temizlik sonucunun yanında not olarak görünür, dosya hatası sayılmaz (`notes`); Çöp'ü boşaltma `TrashEmptied` satırı olarak kaydedilir ve temizlenen toplamına girmez (taşınırken sayıldı); gizlilik kapalıyken kayıt yok; defter bozuksa sıfır değil Türkçe neden gösterilir ve "Kayıtları sil" (ayrı onay) onarır (`p18_b7_*`, `p18_b3_*`) | `freed_and_trashed_bytes_are_split_by_how_the_items_left_the_folder`, `emptying_the_trash_records_the_bytes_that_came_back`, `history_rows_carry_the_disposal_and_the_kind`, `tests/js/stats_logic.test.mjs`, `equivalence_converts_bytes_to_photos_and_video_minutes`, `old_statistics_entries_decode_with_default_category` |
| 11 | Ayarlar | var | Görünüm (açık / koyu / sistem), hareketi azalt, temizlik eşikleri (gizli dosyalar, hızlı temizlik yaşı, büyük dosya eşiği MB, eski indirilenler günü, büyük uygulama eşiği GB), yerel istatistik gizliliği, varsayılan silme biçimi → Kaydet; yönetici yardımcısı: "Durumu yenile" / "İzin ver" / "İzni kaldır" | Aralık doğrulaması (alan ve aralık Türkçe söylenir); bozuk dosyada okunabilen alanlar korunur, sorun `#settingsFileIssue`'da kalır ve Kaydet bozuk dosyayı `.bozuk-<zaman>` olarak yedekler (`p18_b1_*`, `p18_b2_*`); güvenli varsayılanlar (silme biçimi Çöp Sepeti, bilinmeyen değer Çöp Sepeti'ne düşer); yardımcı durumu açılışta sorgulanmaz | `new_preferences_have_safe_defaults_and_validate`, `tests/disposal_prefs.rs`, `out_of_range_new_preferences_are_rejected`, `new_preferences_survive_toml_round_trip` |

Çöp Sepeti'ne taşımak Tam Disk Erişimi istemez: komutlar `~/.Trash`'i okumadan
(`lstat` + `faccessat`) denetler, kalıcı biçimlerde Çöp'e hiç dokunulmaz. Yalnız Çöp
Sepeti boyutunu ölçmek ve Çöp'ü boşaltmak klasörü açtığı için bu izni ister; izin yoksa
izin penceresi açılır (`tests/trash_permission.rs`, `full_disk_access_uses_the_permission_modal`).

## Yerel durum deposu

- Konum: `~/Library/Application Support/MacCare` (kullanıcı HOME'u mutlak ve
  doğrulanmış olmalıdır; aksi halde kayıt kapalıdır ve arayüz bunu bildirir).
- Okuma: dizin yeteneği + `O_NOFOLLOW` + device/inode yeniden kontrolü.
- Yazma: aynı dizinde geçici dosya + `rename`, süreç içi mutex ve süreçler arası
  `flock` kilidi.

## Arayüz

- Dosyalar: `ui/index.html`, `ui/app.js`, `ui/diskmap.js`, saf mantık
  `ui/diskmap-logic.js` (Node ile test edilir). İkonlar ve çizimler `ui/assets/`
  altında SVG'dir.
- Stil: statik Tailwind çıktısı `ui/assets/vendor/tailwind.css`; yeni sınıf eklenince
  `ui/tw.config.js` içindeki komutla yeniden derlenir.
- Güvenlik: CSP satır içi betiklere izin vermez (`script-src 'self'`); ağ erişimi yok.
- Hareket: ekran geçişleri (çıkış → takas → giriş), düğme durumları ve sonuç yanıtı
  `notes/motion/motion-system.md` içinde belgelidir; hareketi azalt hem Ayarlar'dan
  hem sistem tercihinden uygulanır.
- Tema: açık ve koyu palet; "Sistem" seçiliyken macOS görünümü izlenir.
- Önizleme: `tools/ui-preview-server.py` + `tools/ui-preview-stub.js` arayüzü örnek
  verilerle Tauri olmadan çalıştırır.
- Eski egui arayüzü (`src/app.rs`, `src/views`, `src/vector.rs`, `src/icons.rs`,
  `src/theme.rs`, `src/motion.rs`) depoda durur ve testlenir; uygulama penceresi
  bunu kullanmaz.

## Kapsam dışı

- Windows'a özel sürücü/yazılım güncelleyicileri, Recuva ve Speccy ekranları.
- Ağ API'si, bulut hesabı girişi, telemetri, arka plan/otomatik tarama,
  zamanlanmış temizlik (CCleaner "Smart Cleaning" bilinçli olarak yok).
- Çöp Sepeti'ni yaşa göre otomatik boşaltma ve zamanlanmış silme.
- Yardımcıyla tarama ya da listeleme; yardımcı yalnız kök boyutu ölçer ve tek öğe siler
  (listeyi uygulama kendi okuyabildiği kadarıyla gösterir).
- Tek tek çerez koruma (SQLite yeniden yazımı yok); çerez temizliği tüm çerez
  dosyasını kapsar ve varsayılan olarak seçilmez.
- Başlangıç öğesi kaldırma, LaunchDaemon ve Apple öğelerini değiştirme.
- "Kullanılmayan uygulamalar" kategorisi (güvenilir son-kullanım API'si yok).
- Fan hızı / GPU sıcaklığı sensörleri (güvenilir yerel API yok).
- Menü çubuğu modu (tek pencere mimarisi).
- Farklı disklerde taşıma (güvenli birim başına Çöp Sepeti uyarlayıcısı yok).
- Modern macOS Giriş Öğeleri envanteri/tam yönetimi (Apple genel API sunmuyor).

## Bilinen sınırlar

- `.app` boyutu yaklaşık mantıksal bayt tahminidir.
- Yazı boyutu (Ayarlar: %100 / %115 / %130) tüm arayüze CSS zoom ile uygulanır ve pencere
  genişliğiyle sınırlanır (zoom ≤ genişlik / 800): dar pencerede büyütme uygulanmaz, pencere
  genişleyince devreye girer. Hata bandı kapatılana dek kalır; başarı bandı 8 sn sürer ve fare ya da
  odak üzerindeyken durur. Etkin menü öğesi `aria-current`, onay penceresi uyarıları
  `aria-describedby` ile ekran okuyucuya bildirilir.
- Temizlik raporları ve istatistik "geri gelen alanı" yazar (`scanner::reclaimable_bytes`):
  başka bir sabit bağlantı (hard link) veriyi tutuyorsa 0, aksi hâlde mantıksal boyut ile ayrılmış
  blokların küçüğü (seyrek ve sıkıştırılmış dosyalar boyutlarından az yer tutar). Kalıcı/güvenli silme
  ve Çöp'ü boşaltma dönüşü de aynı kuralı izler (`eraser::reclaimed_by`): sabit bağlantılı verinin
  tamamı SON bağlantı gidince bir kez bildirilir. Hızlı Tarama toplamı aynı inode'u bir kez sayar,
  Çöp boyutu (`trash_bytes`) sabit bağlantılı veriyi yalnız tüm bağlantıları Çöp'teyse ve bir kez
  sayar, Çift Dosyalar aynı inode'un adlarını kopya saymaz (`tests/qa_17_nehir.rs`: `n07b_…`,
  `n08_…`; `tests/qa_20_orhan.rs`: `t6_trash_size_…`). Çöp'e taşıma alanı yine de Çöp boşaltılana
  kadar açmaz.
- Disk Haritası çok kalabalık klasörlerde (2000+ öğe) tüm karoları çizer; liste
  ilk 300 satırı gösterir, gerisi "N öğe daha göster" ile yüklenir.
- Karo etiketleri ortalama karakter genişliğiyle kısaltılır; kesme noktası yaklaşıktır.
- Startup envanteri yalnız herkese açık launchd dizinlerini okur.
- Paket ad-hoc imzalıdır; Gatekeeper (`spctl`) reddeder, başka Mac'e dağıtım için
  Developer ID imzası ve noterlik gerekir. İmza kimliği değişince Tam Disk Erişimi
  yeniden verilmesi gerekebilir.
- Güvenli silme SSD ve APFS'te tam yok etmeyi garanti etmez (disk eski blokları başka
  yerde tutabilir, APFS klonlarında diğer kopyanın blokları kalır); FileVault önerilir.
- Yardımcı bir bağlantıya (tek öğe) en çok 120 sn ayırır; çok büyük bir klasörün güvenli
  silmesi bunu aşabilir ve arayüz hata gösterir. Bilinen her ret nedeni silmeden önce
  aranır, ama ön denetimden sonra değişen ağaç (ör. değişmez bayrak, yeni bağlantı)
  klasörü yarım silinmiş bırakabilir; geri alma yoktur.
- Ad-hoc imza riski (plan P10-risk): imza kimliği sabitlenemediği için yardımcının etkin
  kapısı yönetici uid'i ve her silme işlemindeki parolayla sınırlıdır; aynı kullanıcıyla
  çalışan bir süreç `/Applications/MacCare.app`'i değiştirirse yardımcıyı sabit köklerde
  kullanabilir. Developer ID imzasıyla gereksinim tek satırla sabitlenir.
- Tam Disk Erişimi verildikten sonra macOS izni uygulamanın yeniden açılmasından sonra
  uygulayabilir (doğrulanmadı); izin 5 dakika içinde algılanmazsa pencere yeniden açmayı
  önerir.
- Gerçek Tauri penceresinde VoiceOver ve koyu mod doğrulaması kullanıcıya bırakılmıştır
  (ajan oturumunda ekran kaydı izni yok); web önizlemede doğrulanmıştır.

### Disk Haritası: Dün ne büyüdü?

Kullanıcı ev dizinindeki sıradan bir alt klasörü seçer; ilk ölçümü açıkça alır ve daha sonra aynı klasörde ikinci ölçümü başlatır. Doğrudan alt klasörlerin **mantıksal bayt farkı** gösterilir. Kökün doğrudan dosyaları, gizli alanlar, paketler, bağlar, başka aygıtlar ve koruma listesinde olan veya dışlanan bir yol barındıran alt klasörler kapsam dışıdır. Sistem ve harici birimler bu sürümde desteklenmez. Bir klasörün içeriği okunamadığında sonuç belirsizdir; görünmeyen klasör silinmiş sayılmaz. Dosya içerikleri okunmaz. Kapsam değiştiğinde yeni referans gerekir. Değişen dosya sisteminde ölçüm atomik bir APFS anlık görüntüsü değildir.

İlk ölçüm elle alındığında Application Support/MacCare altında bir yerel kayıt tutulur (klasör adları yerine özetleri, kimlikler ve ölçüler). Yerel istatistik kaydı kapalıyken ilk ölçüm yalnız oturum belleğinde kalır. **İlk ölçümü unut** yalnızca MacCare’in bu kaydını unutur; kullanıcı dosyaları olduğu gibi kalır. Rutin veya arka plan taraması ve temizleme düğmesi yoktur.
