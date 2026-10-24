# Orhan (Persona 20, Disk Haritası / Çift Dosya / Fotoğraf / Çöp / izin penceresi testçisi) — İşlevsel Test Raporu

## 1. Kapsam ve yöntem

Özellik QA'cısı olarak ağır ekranları iki katmanda denedim. Gerçek `HOME`, gerçek `~/.Trash`, Finder, root, SMAppService ve parola istemi kullanılmadı; her arka uç testi `tempfile::tempdir()` içindeki sahte evde (`canonicalize`) çalıştı.

**Arka uç (gerçek kod, sahte ev).** Test dosyası `tests/qa_20_orhan.rs` (51 test). Çağrılan dikişler: `disk_map::{scan_disk_map_at, get_disk_map_children_at, trash_disk_map_items_at, trash_disk_map_items_with_mode}`, `folders::{scan_duplicates_at, clean_duplicates_at, clean_duplicates_with_mode, scan_photos_at, clean_photos_at}`, `system::{trash_size_at, empty_trash_at, full_disk_access_at}`, yardımcı olarak `prefs::{get,save}_preferences_at`, `quick::get_statistics_at` ve `scanner::duplicates::scan` (iptal için). Disk Haritası (en fazla 2 tarama) ve klasör taramaları süreç genelinde durum tuttuğundan, bu dosyadaki durum kullanan testler bir `Mutex` ile sıraya girer. Sentetik görüntüler `image` crate'iyle üretildi (PNG/JPEG; dHash bitlerini doğrudan kuran 9×8 blok desenleri; bozuk/devasa başlıklı sahte PNG).

- Koşum: `CARGO_INCREMENTAL=0 cargo test --test qa_20_orhan` → **50 geçti** (11'i `#[path]` ile derlenen modüllerin yerleşik testi; benim 39 testim), **12 ignore**, 0 kaldı. Günlük: `$S/p20/final.log`.
- Hata testleri: `CARGO_INCREMENTAL=0 cargo test --test qa_20_orhan -- --ignored --test-threads=1` → 12 testin 12'si kırmızı, her biri `#[ignore = "BUG P20-B<k>: …"]` etiketindeki nedenle. Günlük: `$S/p20/final_ignored.log`.
- `CARGO_INCREMENTAL=0 cargo clippy --test qa_20_orhan -- -D warnings` temiz. `cargo fmt` koşulmadı (`rustfmt --check` biçim farkı gösteriyor; biçimlendirme sende).
- `$S` = `/private/tmp/claude-501/-Users-batuhan-Desktop-Projeler-ccleaner-pro-rebuild--claude-worktrees-sharp-khorana-887319/bd65d15a-356a-45cf-a254-9740be9be12d/scratchpad`

**Arayüz (taslak arka uç).** Playwright harness'ı (`$S/ui-harness.cjs`) ile `http://127.0.0.1:8766/ui/index.html#<ekran>` açıldı; tüm Disk Haritası senaryoları (`full|single|empty|protected|readonly|many|deep|bulk`), Çift Dosyalar, Fotoğraflar, Sistem İzleme ve izin penceresi tıklanarak denendi. Taslağın veremediği durumlar için betiğin kendi sayfasında `window.__TAURI__.core.invoke` sarmalanarak özel veri verildi (harness ve taslak dosyası değiştirilmedi). Betikler ve görüntüler `$S/p20/` altında:

| Betik | İçerik | Çıktı |
|---|---|---|
| `a1_matrix.cjs` | 8 senaryo × tara, karo/satır/Tümünü seç/Esc, eşzamanlama | `a1.out`, `a1-<senaryo>-1080.png` |
| `a2_flows.cjs` | gezinme, sekmeler, onay penceresi, 150 öğe, çift tık, iptal, klavye | `a2.out`, `a2-*.png` |
| `a3_perm.cjs` | izin penceresi: ölç/boşalt, İzin ver, Vazgeç/Esc/zemin, yoklama, yardımcı kapısı | `a3.out`, `a3-*.png` |
| `a4_dup.cjs` | Çift Dosyalar akışı, 0/250 grup, hata | `a4.out`, `a4-dup-*.png` |
| `a5_photos.cjs` | Fotoğraflar akışı, lightbox, tam yol/hata/3000 aday | `a5.out`, `a5-photos-*.png` |
| `a6_sys.cjs` | Sistem İzleme: yenile, yoklama, değer biçimleri | `a6.out`, `a6-sys-*.png` |
| `a7_misc.cjs`, `a8_sweep.cjs` | kısmi başarısızlık, dar pencere, ölü düğme taraması | `a7.out`, `a8.out`, `a7-*.png` |

Betikler çalışırken önizleme sunucusu açıktı; oturum sıfırlanınca kapandı, koordinatör yeniden başlatınca Fotoğraflar "yeniden tara" düğmesi (`dbg3.cjs`) doğrulandı. Sunucuyu kendim başlatmadım/durdurmadım.

## 2. Senaryo tablosu

| # | Senaryo | Sonuç | Kanıt (test adı / komut / görüntü) | Not |
|---|---|---|---|---|
| 1 | Disk Haritası arka ucu: ağaç, boyutlar, 200 girdi katlama, paket yaprak, iptal, `get_disk_map_children` | ✅ Geçti (1 Düşük hata: B1) | `t1_tree_sizes_hardlink_symlink_sparse_and_package`, `t1_scanner_folds_files_beyond_200_into_one_unaddressable_node`, `t1_cancel_mid_scan_returns_interrupted_and_keeps_previous_scan`, `t1_only_two_scans_are_kept`, `t1_children_query_edge_cases`, `t1_root_spelling_rules`, `t1_unreadable_subdirectory_is_reported_and_scan_continues`; kırmızı: `t1_folded_label_counts_every_remaining_item` | Sabit bağlantı bir kez, sembolik bağlantı hiç; 50 MiB seyrek dosya ayrılmış boyutta ucuz ve listede sona düşer; `.app` yaprak; 230 dosya → 200 + 1 katlanmış düğüm (katlanana ve içindeki dosyaya ad ile ulaşılamaz); iptal ilk ilerleme çağrısından sonra `Interrupted`, önceki tarama sağlam; yalnız 2 tarama saklanır (eskisi "yeniden tarayın" der); `..`, sembolik bağlantı ve dosya kök olamaz. "… diğer N öğe" etiketi yanlış: B1 |
| 2 | Disk Haritası taşıma: Çöp'e taşı, dev/ino doğrulama, korunan öğe ve üst klasör reddi, 100+ seçim | ❌ Kaldı (B2, B3) | `t2_stale_identity_is_refused_for_dir_and_file`, `t2_protected_items_and_ancestors_are_refused_in_trash_mode`, `t2_case_variants_never_reach_a_protected_folder`, `t2_scanning_an_ancestor_of_home_protects_home_and_its_trees`, `t2_bulk_selection_150_items_nested_and_duplicate_paths`, `t2_permanent_modes_work_inside_tempdir_only_and_keep_trash_untouched`, `t2_root_outside_home_on_same_device_is_cleanable_and_unprotected`; kırmızı: `t2_sparse_file_freed_bytes_use_logical_size`, `t2_hardlink_move_does_not_free_space_but_report_says_it_did` | Güvenlik iddiaları tutuyor: aynı adla değiştirilmiş klasör ve büyümüş dosya reddedilir; 14 korunan yol (kök, `Library`, `Keychains`, `Application Support`, `.ssh`, `.cargo`, `.Trash`, dosya hâlindeki `.zshrc` …) hiçbir öğe taşınmadan "korunan konum" ile reddedilir; büyük/küçük harf varyantları ağaçta bulunamaz; evin üst klasörü taranırsa ev zinciri ve `Library` korunur; 155 öğelik istek (iç içe ve tekrarlı yollarla) 24,6 ms'de çift sayım olmadan işlendi (hata yok); bir temizlik = bir işlem. Raporlanan "serbest" bayt yanlış: B2, B3 |
| 3 | Çift Dosyalar: aynı içerik farklı ad, aynı ad farklı içerik, boş dosya, eşik altı, "saklanacak" kopya; saklanan korunuyor mu | ❌ Kaldı (B3) | `t3_duplicate_matrix_default_threshold_one_mib`, `t3_duplicate_matrix_threshold_zero_hidden_package_symlink_hardlink`, `t3_default_keeper_is_the_oldest_copy_and_ties_are_stable`, `t3_clean_keeps_the_keeper_and_rejects_replay`, `t3_keeper_cannot_be_selected_and_nothing_moves`, `t3_out_of_range_indexes_are_errors_not_silent_drops`, `t3_conflicting_selections_for_one_group_never_remove_every_copy`, `t3_changed_copy_or_changed_keeper_after_scan_is_refused`, `t3_permanent_delete_keeps_keeper_and_leaves_trash_alone`, `t3_trash_mode_without_a_trash_folder_fails_before_consuming_the_scan`, `t3_default_preferences_list_files_inside_dot_git_and_node_modules`; kırmızı: `t3_hardlinked_duplicates_are_listed_and_reported_as_freed` | Varsayılan 1 MiB eşikte yalnız 2 MiB'lik çift gruplanır; aynı ad/boyut/farklı içerik, boş ve eşik altı dosyalar dışarıda; eşik 0 iken boş dosyalar kopya sayılır; paket içi ve sembolik bağlantı dışarıda; saklanan kopya her yolda korunuyor (seçilemez, çakışan ikinci kayıt keeper yoksa durur, keeper silinmişse hiçbir şey taşınmaz, düzenlenen kopya taşınmaz); aynı `state_id` ile ikinci temizleme `NotFound`. Eşit mtime'da saklanan kopya yola göre sıralı **son** dosya (`c-mid.dat`). Aynı inode'un iki adı kopya sayılır: B3 |
| 4 | Çift Dosyalar ölçek: 1000+ küçük dosya, süre, iptal, sonuç sırası | ✅ Geçti | `t4_scale_1200_small_files_order_and_time`, `t4_cancel_clears_groups_and_stops_early` | 1400 dosya, 400 grup, `scan_duplicates_at` 45 ms (debug derleme); gruplar ilk dosya yoluna, grup içi dosyalar yola göre sıralı (arayüz sonra "kazanılacak boyuta" göre yeniden sıralar: `a4.out` `1.sort size`); iptal edilen `scanner::duplicates::scan` kısmi grup vermez (`groups` boş, `inspected < 1200`). **Ama** komut `scan_duplicates` iptal bayrağını hiç bağlamıyor: B13 |
| 5 | Fotoğraflar: benzer/aynı fotoğraf, 4000+ görselde sessiz düşüş, bozuk dosya | ❌ Kaldı (B4, B5, B6, B9, B10) | `t5_similar_exact_resized_chain_and_dimension_precondition`, `t5_broken_and_oversized_images_do_not_panic_and_are_listed_with_errors`, `t5_clean_photos_maps_indexes_to_the_right_files`; kırmızı: `t5_similarity_falls_back_to_exact_match_above_4000_images_silently`, `t5_unrelated_flat_images_are_not_similar`, `t5_different_white_background_documents_are_not_similar`, `t5_error_messages_are_turkish_for_the_user`, `t5_similar_group_keeps_the_highest_resolution_copy`, `t5_unsupported_heic_files_are_reported_to_the_user` | Birebir kopya, yeniden boyutlandırılmış ve JPEG sürümü aynı gruba girer; bozuk/boş/kesik/devasa başlıklı 6 dosya paniksiz listelenir (`error` dolu, `width = 0`; 2,5 ms) ve indeks→dosya eşlemesi doğru; yanlış durum türü reddedilir. 4004 görselde tarama 5,56 s (debug) ve yakın çift artık gruplanmaz, uyarı yok: B5. Düz renkli ve beyaz zeminli farklı görüntüler benzer sayılır: B6. Zincirleme birleşme: a↔c 12 bit (> eşik 8) yine aynı grupta (`t5_similar_exact_…` geçer, davranış karakterize edildi) |
| 6 | Çöp: `trash_size_at`, `empty_trash_at`, Tam Disk Erişimi yok durumu | ❌ Kaldı (B7; B8 Düşük) | `t6_trash_size_counts_files_skips_symlinks_and_counts_hardlinks_twice`, `t6_missing_trash_is_not_an_error_for_empty_and_access_probe`, `t6_unreadable_trash_gives_full_disk_access_guidance_and_removes_nothing`, `t6_trash_that_is_a_symlink_or_a_file_is_rejected_but_probe_says_granted`, `t6_empty_trash_never_follows_symlinks_and_keeps_the_folder`, `t6_empty_trash_hardlink_to_a_real_file_never_damages_the_original`, `t6_secure_empty_refuses_sparse_files_but_plain_empty_removes_them`, `t6_empty_trash_scale_600_entries`, `t6_unwritable_trash_reports_each_entry_and_keeps_everything`; kırmızı: `t6_read_only_folder_in_trash_blocks_emptying_that_item_only`, `t6_trash_size_of_sparse_file_is_logical` | Dış sembolik bağlantı/dosya/klasör sağlam, `.Trash` kalır, istatistiğe yazılmaz; Çöp'teki sabit bağlantı: güvenli modda "dosyanın başka bağlantıları var" ile reddedilir, düz modda yalnız Çöp'teki ad kalkar, `Documents/doc.txt` içeriği bozulmaz; 0o300 Çöp → "Tam Disk Erişimi" yönlendirmesi, `full_disk_access_at` = `false`, hiçbir şey silinmez; Çöp yoksa boşaltma ve yoklama sorunsuz ama `trash_size_at` `NotFound` döner (tutarsız); Çöp sembolik bağlantıysa hata `InvalidData` ama yoklama "izin var" (pencere açılmaz, kullanıcı ham hatayı görür); 600 öğe (20 klasör) 27 ms |
| 7 | İzin penceresi (taslak): Çöp ölç/boşalt → pencere → İzin ver → yoklama → işlem sürer; Vazgeç; çift tetikleme | ⚠️ Kısmi (taslak akışı ✅; B14; gerçek TCC/Sistem Ayarları yapılamadı) | `a3_perm.cjs`, `a3-perm-open-1080.png`, `a3-perm-waiting-1080.png`, `a3-empty-confirm-1080.png`, `a3-empty-done-1080.png`, `a3-helper-modal-1080.png` | Ölç → pencere (odak "İzin ver"de) → İzin ver (düğme "İzin bekleniyor…", Sistem Ayarları açılır, `check_full_disk_access` 2 sn aralıkla) → taslak 3 sn sonra izni verir → pencere kendiliğinden kapanır, `get_trash_size` aynı parametreyle yeniden çağrılır, "3,0 GB" yazılır; Boşalt: onayda yalnız Kalıcı/Güvenli sil, pencerede "İzin geldiğinde Çöp'teki o anki tüm öğeler silinir" notu, `empty_trash` iki kez (`{secure:false}`) çağrılır, sonuç "12 öğe · 3,0 GB kalıcı olarak silindi"; Vazgeç, Esc ve zemin tıklaması pencereyi kapatır, yoklama durur (2→2→2 çağrı), geç gelen izin işlemi sürdürmez; İzin ver'e çift tık tek `open_system_settings`; "Sistem Konumlarını Ölç" yardımcı penceresini kendiliğinden açar ve izin sonrası satırlar boyut gösterir. Odak tetikleyiciye dönmüyor: B14. Çöp kartı yalnız Hızlı Temizlik tarama sonuçlarında: B17 |
| 8 | Disk Haritası arayüzü (8 senaryo): akış matrisi, ölü düğme, konsol hatası, treemap ↔ liste seçim eşzamanı | ❌ Kaldı (B15 Yüksek; B16, B19, B20 Düşük) | `a1_matrix.cjs`, `a2_flows.cjs`, `a7_misc.cjs`, `a8_sweep.cjs`; `a1-full-after-1080.png`, `a2-parentchild-1080.png`, `a2-modal-delete-1080.png`, `a7-partial-1080.png`, `a7-800x600.png` | 8 senaryonun hepsinde tarama yalnız "Haritayı Çıkar" ile başlar (açılışta `disk_map` çağrısı yok), konsol temiz, karo↔satır↔onay kutusu eşzamanı 0 uyuşmazlık (`dmSyncCheck` = `[]`). Çift tık/Backspace/sağ tık/breadcrumb gezinmesi, sekmeler, ⌘A/Esc, Shift+Boşluk aralığı, 150 öğede uyarı ("Çok sayıda öğe seçili (150)"), onayda çift tık tek çağrı, kalıcı biçimde kırmızı pencere, iptal ve yeniden tara çalışıyor; 5 ekranda 74 öğelik ölü düğme taramasında gerçek ölü düğme yok (etkisiz görünenler ölçüt yanlış pozitifi, bölüm 6). Kısmi başarısızlık yeşil boyanıyor: B15 |
| 9 | Çift Dosyalar ve Fotoğraflar arayüzü: tara → seç → temizle, saklanacak kopya, lightbox (Esc), filtre çipleri | ❌ Kaldı (B4 arayüz yarısı, B11, B13) | `a4_dup.cjs`, `a5_photos.cjs`; `a4-dup-results-1080.png`, `a4-dup-modal-1080.png`, `a5-photos-results-1080.png`, `a5-photos-edge-1080.png`, `a5-photos-lightbox-1080.png` | Çift Dosyalar: kapsam çipi taramayı başlatmaz, taramaya çift tık tek çağrı (`{folder:"Documents"}`), saklanacak kopya değişince rozetler ve özet doğru, saklanan kopyanın "Çöpe taşı" kutusu yok, filtre/sıralama çalışıyor, 250 grupta "Daha fazla göster" ve "(150 grup listede görünmüyor, dahil)" notu, `clean_duplicates` bağımsız değişkenleri (`stateId`, `groups`, `mode:"Trash"`) doğru, Vazgeç çağrı yapmaz. Fotoğraflar: çipler/filtreler/sayaçlar tutarlı, satıra dokunma seçer, lightbox ad/yol gösterir ve Esc, zemin, ✕ ile kapanır, filtre altında seçim korunur, 3000 aday render edildi (1500 satır, ikili "Tümünü seç" 135 ms). Yanlış "Ekran Görüntüsü" etiketi, görünmeyen bozuk dosya/uyarılar ve iptalsiz tarama: B11, B4, B13 |
| 10 | Sistem İzleme arayüzü: yenile, yoklama aralığı, değer biçimleri, ekrandan çıkınca yoklama | ❌ Kaldı (B12; B18 Düşük) | `a6_sys.cjs`; `a6-sys-1080.png`, `a6-sys-nans-1080.png`, `a6-sys-zeros-1080.png` | Yenile: düğme kilitli, üç hızlı tık tek yenileme, "Donanım telemetrisi güncellendi." Yoklama 2500 ms aralıkla (`gaps` 2499/2500/2500). **Ekrandan çıkınca durmuyor**: Disk Haritası'ndayken 11 sn'de 5 çağrı, `document.hidden = true` iken 8 sn'de 3 çağrı: B12. Biçimler: 37,46 → "%37 Yük", 11,23 → "11,2 GB", >%100 değerler çubukta %100'e kelepçelenir ("%188 Yük", "%121 Dolu"); disk toplamı 0 gelirse Genel Bakış'ta "%NaN Dolu": B18 |

**Ek: Disk Haritası senaryo matrisi** (`a1.out`; 1080×800, açık tema; "seçim" = karo ya da satır tıkı sonrası özet):

| Senaryo | Karo / satır | Korunan (devre dışı karo) | Tümünü seç (N) | Özet örneği |
|---|---|---|---|---|
| full | 10 / 10 | 1 (`Library`) | 9 | "Seçili: 9 öğe · 56,3 GB" |
| single | 1 / 1 | 0 | 1 | "Seçili: 1 öğe · 12,0 GB" |
| empty | 0 / 0, boş durum çizimi | 0 | başlık gizli | "Seçili öğe yok" |
| protected | 5 / 5 | 3 | 2 | "Seçili: 2 öğe · 301,0 MB" |
| readonly | 10 / 10 | 10 (hepsi `aria-disabled`) | 0, devre dışı | "Bu disk yalnız analiz: taşıma ve silme kapalı" |
| many | 60 / 60 | 0 | 60 | "Seçili: 60 öğe · 614,8 GB" |
| deep | 12 / 12 | 0 | 12 | "Seçili: 12 öğe · 575,9 GB" |
| bulk | 61 / 61 (60 + "… diğer 90 öğe") | 1 (özet satırı) | 60; "Tüm öğeleri göster" ile 150 | "Seçili: 150 öğe · 33,2 GB" |

## 3. Hatalar

Yeniden üretme: arka uç hataları için `CARGO_INCREMENTAL=0 cargo test --test qa_20_orhan -- --ignored <test_adı>`; arayüz hataları için önizleme sunucusu açıkken `node $S/p20/<betik>.cjs`. Tümü bu çalışma ağacında (`afdab0b` sonrası) görüldü.

**P20-B1 · Düşük · Disk Haritası "… diğer N öğe" etiketi kalan öğe sayısından az**
- Yeniden üretme: `cargo test --test qa_20_orhan -- --ignored t1_folded_label_counts_every_remaining_item` (205 dosyalı klasör; boyutlar `1024 × (i+1)`).
- Beklenen: etiketteki sayı = katlanan gerçek öğe sayısı (145).
- Gerçek: "… diğer 141 öğe", oysa düğümün `files` alanı 145.
- Kanıt: `src/tauri_commands/disk_map.rs:289-296` (`rest.folded_count += 1` yapıyor; tarayıcının önceden katladığı `Folded` çocuk 1 sayılıyor, içindeki 5 dosya sayılmıyor). `src/scanner/disk_map.rs:82-112` ilk katlamayı yapar.
- Etiket: YENİ

**P20-B2 · Orta · Disk Haritası taşıma raporu seyrek dosyada mantıksal boyutu "serbest" bildiriyor**
- Yeniden üretme: `cargo test --test qa_20_orhan -- --ignored t2_sparse_file_freed_bytes_use_logical_size` (64 MiB seyrek `Docker.raw`).
- Beklenen: harita ayrılmış boyutla çalışıyor; rapor da ayrılmış boyutu (burada 0 B) bildirmeli.
- Gerçek: `freed_bytes = 67108864` ("64 MiB"), harita ayrılmış boyutu yalnız 0 B azalttı. Gerçek Mac'te `Docker.raw`, sanal makine diskleri seyrek dosyadır: haritada ~5 GB görünen öğe "64 GB serbest" diye raporlanır.
- Kanıt: `src/tauri_commands/disk_map.rs:480-483` (`n.logical`); arayüz `ui/diskmap.js:683` bu değeri "serbest" diye yazar. Taslak `tools/ui-preview-stub.js:385` ayrılmış boyutu döndürdüğü için arayüz testinde bu fark görünmez. Çöp'e taşımada "serbest" ifadesinin kendisi önceki turda biliniyordu (birleşik rapor tema 38).
- Etiket: YENİ (raporlanan değerin türü); "serbest" sözcüğü önceki turda biliniyordu

**P20-B3 · Orta · Sabit bağlantı (hard link) taşıma/temizlemede rapor tam boyutu "kazanılan alan" sayıyor**
- Yeniden üretme: `… -- --ignored t2_hardlink_move_does_not_free_space_but_report_says_it_did` ve `… -- --ignored t3_hardlinked_duplicates_are_listed_and_reported_as_freed`.
- Beklenen: öteki ad yaşıyorsa alan açılmaz; rapor 0 B ("yer açılmadı") demeli, istatistik şişmemeli.
- Gerçek: Disk Haritası `freed_bytes = 5000`, Çift Dosyalar `freed_bytes = 4096`; hayatta kalan bağlantının `nlink` değeri 2 (Çöp'teki ad aynı inode). Disk Haritası'nda ayrıca hayatta kalan ikinci ad haritada hiç görünmez (ağaç sabit bağlantıyı bir kez sayar). Çift Dosyalar aynı inode'un iki adını "kopya" olarak listeler ve "N kazanırsın" der.
- Kanıt: `src/tauri_commands/disk_map.rs:480-483`, `src/tauri_commands/folders.rs:438-449`, `src/scanner/duplicates.rs:157-185` (inode'a bakmaz); arayüz özeti `ui/app.js:2666` ("kazanırsın").
- Etiket: YENİ

**P20-B4 · Orta · Fotoğraflar: bozuk/okunamayan görüntüler ve tarama sorunları arayüzde hiç görünmüyor; hata metni ham İngilizce**
- Yeniden üretme: `… -- --ignored t5_error_messages_are_turkish_for_the_user` ve `node $S/p20/a5_photos.cjs` (bölüm 2, `2.error/issues visible anywhere?: false`).
- Beklenen: okunamayan dosya sayısı/adı ve nedeni (Türkçe) bir bantta görünür; özet "N fotoğraf" yalnız okunanları sayar.
- Gerçek: DTO `error` alanı kütüphane metnidir ("The image format could not be determined", "unexpected end of file", "Format error decoding Jpeg: I/O errors Not enough bytes, expected 5 but found 3\n", "Image size exceeds limit"); arayüz `photo.error` ve `data.issues` alanlarını hiç okumaz; bozuk dosya ne aday listesinde ne bir uyarıda çıkar, ama "5 fotoğraf · 8,6 MB" özetine dahildir. (Çift Dosyalar'da `dupIssuesNote` var, Fotoğraflar'da yok.)
- Kanıt: `src/scanner/photos.rs:191-197`, `src/tauri_commands/folders.rs:339`, `ui/app.js:3042-3071`; `a5-photos-edge-1080.png`.
- Etiket: YENİ

**P20-B5 · Orta · 4000'den fazla görselde "benzer" eşleşme sessizce birebir eşleşmeye düşüyor**
- Yeniden üretme: `… -- --ignored t5_similarity_falls_back_to_exact_match_above_4000_images_silently`.
- Beklenen: ya her boyutta aynı benzerlik eşiği ya da kullanıcıya "büyük kitaplıkta yalnız birebir eşleşme" uyarısı.
- Gerçek: 54 görselde 3 bit farklı çift (`pair-a`, `pair-b`) "benzer" gruplanır; aynı çift 4004 görselde gruplanmaz (`exact-1/exact-2` hâlâ gruplanır); `issues = []`, DTO'da uyarı alanı yok. 4004 görsel için tarama 5,56 s (debug).
- Kanıt: `src/scanner/photos.rs:122-150` (`hashed.len() <= 4000` dalı, aksi hâlde yalnız aynı dHash); `ui/app.js:3062` sayacı fark söylemez.
- Etiket: YENİ

**P20-B6 · Yüksek · Düz renkli ve beyaz zeminli, içeriği farklı görüntüler "benzer kopya" sayılıyor**
- Yeniden üretme: `… -- --ignored t5_unrelated_flat_images_are_not_similar` ve `… -- --ignored t5_different_white_background_documents_are_not_similar`.
- Beklenen: siyah/beyaz/gri üç ayrı görüntü ve üç ayrı belge sayfası benzer sayılmaz.
- Gerçek: siyah, beyaz, gri tek grupta (dHash üçü için 0); yalnız küçük koyu bloklarıyla ayrılan üç beyaz belge de tek grupta (`[["fatura-ocak.png","makbuz.png","sozlesme-sayfa-3.png"]]`). Gruplar bir birleştirme-bulma yapısıyla kurulduğundan zincir de oluşur: a↔c arası 12 bit (> eşik 8) olduğu hâlde b köprüsüyle aynı grupta (`t5_similar_exact_resized_chain_and_dimension_precondition`). Arayüz her grubun ilkini saklar, kalanları "Benzer Kopya" diye işaretler; "Tümünü seç" hepsini seçer: taranmış belge, makbuz ya da ekran görüntüsü koleksiyonunda farklı içerik silinebilir (onay penceresi yine çıkar, ama ad listesi dışında kanıt vermez).
- Kanıt: `src/scanner/photos.rs:47-60` (8×9 gri farklarla dHash; düz alanlar 0 bit), `:103` (`SIMILAR_HAMMING = 8`), `:114-133` (zincir); `ui/app.js:3244-3251`.
- Etiket: YENİ

**P20-B7 · Orta · Çöp'ü boşalt, salt okunur alt klasörlü öğeyi (ör. Go modül önbelleği) silemiyor**
- Yeniden üretme: `… -- --ignored t6_read_only_folder_in_trash_blocks_emptying_that_item_only` (`.Trash/go-mod/pkg` 0o555).
- Beklenen: Finder gibi Çöp'teki sahip olunan öğeyi boşaltmak (gerekirse izni düzeltmek) ya da en azından kullanıcıya kalan öğeyi nasıl sileceğini söylemek.
- Gerçek: `removed_count = 1`, `go-mod` Çöp'te kalır; sorun "go-mod: go-mod/pkg: klasöre yazma izni yok; hiçbir şey silinmedi". Kullanıcı MacCare ile bu öğeyi hiçbir biçimde boşaltamaz; arayüz "N öğe silinemedi. İlk sorun: …" der ve Çöp boyutunu "—" yapar.
- Kanıt: `src/eraser.rs:80-110` (`preflight_entry`: klasörde `W_OK|X_OK` yoksa tüm öğeyi reddeder), `src/tauri_commands/system.rs:99-131`; AGENTS.md "tek sorunlu girdi seçilen öğenin tamamını reddeder" kuralı kullanıcı seçimi içindir, "hepsini boşalt" için bu sonucu doğurur.
- Etiket: YENİ (tasarım kuralının yan etkisi; AGENTS kuralını daraltmayı gerektirebilir)

**P20-B8 · Düşük · Çöp boyutu seyrek dosyayı mantıksal boyutla sayıyor**
- Yeniden üretme: `… -- --ignored t6_trash_size_of_sparse_file_is_logical` (100 MiB seyrek dosya).
- Beklenen: diskte tuttuğu yer (0 B) ya da en az "yer tuttuğu" değer.
- Gerçek: `bytes = 104857600`, diskte 0 B. Çöp boşaltma raporu da mantıksal boyutu bildirir (B2'nin aynısı).
- Kanıt: `src/scanner/trash_probe.rs:111-113` (`metadata.len()`).
- Etiket: YENİ

**P20-B9 · Orta · Benzer fotoğraf grubunda "saklanacak" kopya dizin okuma sırasına bağlı**
- Yeniden üretme: `… -- --ignored t5_similar_group_keeps_the_highest_resolution_copy` (16 çift: 288×256 ve 36×32 sürümü).
- Beklenen: her grupta en yüksek çözünürlüklü (ya da en eski/en büyük) kopya saklanır.
- Gerçek: 16 grubun 8'inde saklanan (grubun ilk indeksi) düşük çözünürlüklü kopya (`p00-lo`, `p02-lo` …); yüksek çözünürlüklü kopya "Benzer Kopya" diye işaretlenir. Grup içi sıra `walk` sırasıdır (dizin okuma sırası); APFS'te sıralı değildir.
- Kanıt: `src/scanner/photos.rs:151-155`; `ui/app.js:3244-3251` (`g.slice(1)` aday sayılır). Çift Dosyalar'da buna karşılık "En eski · Saklanacak" kuralı var (`src/scanner/duplicates.rs:63`).
- Etiket: YENİ

**P20-B10 · Orta · HEIC/HEIF dosyaları Fotoğraflar taramasında sessizce yok sayılıyor**
- Yeniden üretme: `… -- --ignored t5_unsupported_heic_files_are_reported_to_the_user`; arka uç karakterizasyonu `t5_broken_and_oversized_images_do_not_panic_and_are_listed_with_errors` (`IMG_0001.HEIC` ne satır ne uyarı).
- Beklenen: iPhone'dan gelen HEIC/HEIF dosyaları taranır ya da "N dosya desteklenmiyor" notu çıkar.
- Gerçek: `supported()` yalnız `png|jpg|jpeg|gif|webp|bmp|tif|tiff` kabul eder; HEIC için satır ve uyarı yok. Taslak (`tools/ui-preview-stub.js:224-233`) 10 fotoğrafı `.heic` adıyla gösterir; gerçek arka uç bu dosyaları hiç listelemez, bu yüzden taslakla görülen ekran gerçek davranışı yansıtmaz.
- Kanıt: `src/scanner/photos.rs:221-232`.
- Etiket: Kapsam içi; PLANLI (alt proje 7, Fotoğraflar.app) ile ilişkili ama bildirimi bugün eksik

**P20-B11 · Orta · Fotoğraflar "Ekran Görüntüsü" etiketi tam dosya yoluna bakıyor**
- Yeniden üretme: `node $S/p20/a5_photos.cjs` (bölüm 2; taslak `scan_photos` sarmalandı). Ya da önizlemede `/Users/demo/Pictures/Ekran Resimleri 2019/tatil-1.jpg` ve `/Users/demo/Pictures/Screenshots-Archive/aile.jpg` döndüren bir tarama.
- Beklenen: yalnız dosya adı ekran görüntüsü kalıbına uyuyorsa etiket.
- Gerçek: iki sıradan fotoğraf da "Ekran Görüntüsü" rozeti alır, aday olur (`rows: ["tatil-1.jpg","aile.jpg"]`, `shots: "2 dosya"`); içinde "ekran" ya da "screenshot" geçen herhangi bir klasördeki tüm fotoğraflar "Tümünü seç" ile çöpe gidebilir.
- Kanıt: `ui/app.js:3073-3076` (`p.path` küçük harfli; `includes('screenshot') || includes('ekran')`); `a5-photos-edge-1080.png`.
- Etiket: YENİ

**P20-B12 · Orta · Sistem İzleme yoklaması ekrandan çıkınca ve pencere gizliyken durmuyor**
- Yeniden üretme: `node $S/p20/a6_sys.cjs` (`2.on screen`, `2.off screen`, `2.document.hidden=true`).
- Beklenen: yoklama yalnız ilgili ekran görünürken (ve belge görünürken) çalışır.
- Gerçek: `setInterval(updateMeters, 2500)` hiç temizlenmez ve `visibilitychange` dinlenmez; Sistem İzleme'de 11 sn'de 4 çağrı (aralık 2499/2500/2500 ms), Disk Haritası'ndayken 11 sn'de 5 çağrı, `document.hidden = true` iken 8 sn'de 3 çağrı. Komut her çağrıda `Disks::new_with_refreshed_list()` açar ve 200 ms uyur (`async` komutta `std::thread::sleep`).
- Kanıt: `ui/app.js:1545-1602`, `src/tauri_commands/quick.rs:135-143`. Sleep'in çalışma zamanına etkisi ölçülmedi (bölüm 6).
- Etiket: YENİ

**P20-B13 · Orta · Çift Dosyalar ve Fotoğraflar taramasında iptal ve gerçek ilerleme yok; aşama metinleri zamanlayıcıdır**
- Yeniden üretme: `node $S/p20/a4_dup.cjs` (`1.during scan … cancelButtons: 0`); `node $S/p20/a5_photos.cjs` (`1.during scan cancel buttons: 0`).
- Beklenen: Disk Haritası'ndaki gibi İptal düğmesi ve sayaç; metin gerçek aşamayı yansıtır.
- Gerçek: tarama panelinde yalnız dönen küre ve "Tarama hazırlanıyor… → Dosyalar inceleniyor… → Sonuçlar derleniyor…" döner; 900 ms'de bir ilerleyen sabit metin, tarama dakikalar sürse de "Sonuçlar derleniyor…" kalır. Komutlar `AtomicBool::new(false)` ile çağrılır; `scan` iptali desteklese de (`t4_cancel_clears_groups_and_stops_early` geçer) kullanıcıya bağlı değil. Bölge ayrıca her taramaya en az 1,2 sn bekletir.
- Kanıt: `ui/index.html:1761-1765`, `ui/index.html:1952-1956`, `ui/app.js:152-157,183-190`, `src/tauri_commands/folders.rs:187,323`.
- Etiket: YENİ

**P20-B14 · Orta · İzin penceresi kapanınca odak tetikleyici düğmeye dönmüyor, gövdeye düşüyor**
- Yeniden üretme: `node $S/p20/a3_perm.cjs` (`P1.focus returned`, `P2.cancel/esc/backdrop … focus`).
- Beklenen: pencere kapanınca odak "Boyutu Ölç" / "Boşalt" düğmesine döner.
- Gerçek: kapandıktan sonra `document.activeElement` `body` (boş kimlik); üç kapatma yolunda ve izin gelince kapanmada da aynı. Pencere açılırken tetikleyici düğme `disabled`; `previousFocus.focus()` bu sırada çağrılır ve işe yaramaz, düğme sonra yeniden etkinleşir ama odak geri verilmez.
- Kanıt: `ui/app.js:1061,1074` ve `ui/app.js:1975` (`trashMeasureBtn.disabled = true`, `await invokeWithPermission`).
- Etiket: YENİ

**P20-B15 · Yüksek · Disk Haritası: kısmi başarısızlıkta yeşil başarı bandı, hata nedeni görünmüyor**
- Yeniden üretme: `node $S/p20/a7_misc.cjs` (bölüm A: `trash_disk_map_items` 1 taşındı + 2 sorun döndürecek şekilde sarmalandı).
- Beklenen: "1 öğe taşındı, 2 öğe taşınamadı" tek görünür uyarı ve nedenler.
- Gerçek: DOM'da iki bant var; hata bandı ("2 öğe taşınamadı: Xcode.app: Operation not permitted…") görünür değil (`visible: false`); ekranda yalnız yeşil "1 öğe Çöp Sepeti'ne taşındı · 11,0 GB serbest" ve düğmede "1 ÖĞE · 11,0 GB ✓". Hatanın ham İngilizce metni de bu bantta.
- Kanıt: `ui/diskmap.js:680-683` (önce `showToast` hata, hemen ardından `showResultMotion(..., movedCount > 0, …)` yeşil); `a7-partial-1080.png`.
- Etiket: önceki turda biliniyordu (P04-E1, P09-E1, ajan iddiasıydı); şimdi ekran görüntüsü ve DOM ile doğrulandı

**P20-B16 · Düşük · Seçili öğe görünür listede işaretli değil ama sayaç "Seçili: N öğe" ve "Seçilenleri temizle" etkin**
- Yeniden üretme: `node $S/p20/a2_flows.cjs` (`3.back to folders`, `2.after child click`; `a2-parentchild-1080.png`).
- Beklenen: seçimin nerede olduğu görünür ya da sekme/klasör değişince uyarı.
- Gerçek: "Büyük Dosyalar" sekmesinde seçilen öğe Klasörler sekmesine dönünce "Seçili: 1 öğe · 8,0 GB" yazar ama `rowsSel = 0`; seçili üst klasörün içine girince de hiçbir satır işaretli değildir. Taşıma yine ayrı onaydan geçer ve onayda adlar listelenir.
- Kanıt: `ui/diskmap.js:364-375` (özet global seçimi sayar), `:404-414`.
- Etiket: YENİ

**P20-B17 · Düşük · Çöp kartı (Boyutu Ölç / Finder'da Aç / Boşalt) yalnız Hızlı Temizlik tarama sonuçlarında görünür**
- Yeniden üretme: `node $S/p20/a3_perm.cjs` (`P1.trash card visible before any scan: false`).
- Beklenen: Çöp'ü ölçmek/boşaltmak taramaya bağlı olmamalı.
- Gerçek: `#trashCard` `data-scan-results` içinde (`hidden`); Çöp'ü boşaltmak için önce Hızlı Temizlik taraması gerekir.
- Kanıt: `ui/index.html:1159` (`data-scan-results hidden`) içinde `ui/index.html:1244` (`#trashCard`).
- Etiket: önceki turda kısmen biliniyordu ("Çöp'ü boşaltma yolu her ekranda yok", Ayşe/Mert)

**P20-B18 · Düşük · Disk toplamı 0 gelirse Genel Bakış'ta "%NaN Dolu"**
- Yeniden üretme: `node $S/p20/a6_sys.cjs` (`3.zeros overview meters`, `3.diskMissing overview meters`).
- Beklenen: "—" ya da %0.
- Gerçek: Genel Bakış SSD ölçeri "%NaN Dolu" yazar (çubuk genişliği `NaN%`); Sistem İzleme ekranı aynı değerde "%0 Dolu" der (iki ekran farklı).
- Kanıt: `ui/app.js:1582-1583` (`diskUsed / diskTotal`, sıfıra bölme korumasız); arka uç kök diski bulamazsa `(0, 0)` döner (`src/tauri_commands/quick.rs:154-161`). Gerçek Mac'te kök birim hep vardır; koşul nadir.
- Etiket: YENİ

**P20-B19 · Düşük · Kullanıcının kendi iptali kırmızı hata olarak gösteriliyor**
- Yeniden üretme: `node $S/p20/a2_flows.cjs` (bölüm 6; taramada İptal).
- Beklenen: nötr "Tarama iptal edildi".
- Gerçek: `error` simgeli kırmızı bant "Tarama iptal edildi" ve konsolda `[Tauri IPC error] start_disk_map_scan` uyarısı.
- Kanıt: `ui/diskmap.js:607-609` (`showResultMotion(trigger, false, …)`).
- Etiket: YENİ

**P20-B20 · Düşük · Satır içi bant yapışkan çubuğun altında kırpılıyor**
- Yeniden üretme: `node $S/p20/a2_flows.cjs` (bölüm 2); görüntü `a2-parentchild-1080.png`. 1080×800'de yapışkan çubuk y 690–800, harita alt kenarı 712 (22 px örtüşme); 800×600'de çubuk 126 px (%21) kaplar (`a7.out` bölüm B).
- Beklenen: "seçili üst klasörün içinde olduğu için eklenmedi" bandı tam okunur.
- Gerçek: bandın son satırı çubuğun altında kalır ("eklenmedi" yarım).
- Kanıt: `a2-parentchild-1080.png`, `a7-1080x800.png`, `a7-800x600.png`; bant `ui/diskmap.js:451`.
- Etiket: YENİ

## 4. Testle ONAYLANAN davranışlar

**Disk Haritası**
- Sembolik bağlantı izlenmez, sabit bağlantı tek sayılır, `.app` yaprak kalır, okunamayan alt klasör `issues`'a yazılır ve tarama sürer.
- Korunan yollar her biçimde reddedilir: 14 yolun (kök, `Library`, `Library/Keychains` ve içi, `Library/Application Support` üst klasörü, `MacCare`, `Mobile Documents`, `.ssh`, `.gnupg`, `.cargo`, dosya hâlindeki `.zshrc`, `.Trash`) hiçbiri taşınmadı; komşu temizlenebilir klasörler taşındı. Büyük/küçük harf varyantları ağaçta bulunmadığından hiç dokunulmadı. Evin üst klasörü taranınca ev zinciri ve `Library` korunur.
- Tarama sonrası değişen klasör (aynı adla başka inode) ve büyüyen dosya "klasör taramadan sonra değişti" / "changed since scan" ile reddedilir, öteki öğeler taşınır.
- 150 öğe + iç içe + tekrarlı yol: çift sayım yok, mükerrer yol "ağaçta bulunamadı", toplam 1 işlem kaydı.
- `SecureDelete`: Çöp'e dokunmaz, çok bağlantılı dosyayı "başka bağlantıları var" ile reddeder, bağlantılar yerinde kalır.
- Karakterize: ev dışı ama aynı diskteki kök yazılabilir ve ev dışı alt klasörler korunmaz (yalnız kök korunur); `..`/sembolik bağlantı/dosya kök olamaz.

**Çift Dosyalar**
- Saklanan kopya her yolda korunur; aynı grup için çakışan iki kayıtta ikinci kayıt keeper kalmadığı için durur (en az iki kopya kalır); geçersiz grup/dosya/keeper indeksi sessizce düşürülmez, hata verir ve hiçbir şey taşınmaz.
- Aynı `state_id` ile tekrar çağrı `NotFound`; Çöp yoksa durum tüketilmeden hata döner, Çöp gelince aynı tarama sürer.
- Karakterize: reddedilen bir istek (keeper seçili) taramayı tüketir; düzeltilmiş yeniden deneme için yeniden tarama gerekir. Varsayılan tercihlerde (`ignore_hidden_files = false`, 1 MiB) `.git/objects` ve `node_modules` içindeki özdeş dosyalar da kopya grubu olur (`t3_default_preferences_list_files_inside_dot_git_and_node_modules`).

**Fotoğraflar**
- Bozuk, boş, kesik, devasa başlıklı görüntüler paniksiz; `clean_photos` indeksleri doğru dosyayı taşır; yanlış tür durum kimliği reddedilir.

**Çöp**
- Dış hedefe giden sembolik bağlantılar izlenmez; `.Trash` klasörü kalır; Çöp'teki sabit bağlantı orijinal dosyanın içeriğini bozmaz (güvenli modda reddedilir); 0o300 Çöp "Tam Disk Erişimi" yönlendirmesi verir ve hiçbir şey silinmez; yazılamayan Çöp her öğe için ayrı sorun üretir.

**Arayüz**
- Hiçbir ekranda açılışla ya da gezinmeyle tarama başlamaz; Disk Haritası seçimi ile liste/harita eşzamanlı; onay penceresi her yıkıcı akışta çıkar; Vazgeç/Esc çağrı yapmaz; çift tık tek çağrı üretir (tarama, onay, İzin ver).
- İzin penceresi: Vazgeç, Esc, zemin tıklaması yoklamayı durdurur ve sonradan gelen izin işlemi sürdürmez; izin gelirse onaylanan işlem aynı parametrelerle sürer.

## 5. Öneriler

| ID | Fayda | Efor | Dosyalar | İlgili hatalar |
|---|---|---|---|---|
| P20-G1 | Disk Haritası ve temizlik raporlarında "serbest/kazanılan" değeri için ayrılmış boyut kullan; sabit bağlantıda (nlink > 1) 0 bildir ya da "diğer bağlantılar duruyor" notu ekle | S | `src/tauri_commands/disk_map.rs`, `src/tauri_commands/folders.rs`, `src/scanner/duplicates.rs`, `src/scanner/trash_probe.rs` | B2, B3, B8 |
| P20-G2 | Fotoğraf benzerliğini sağlamlaştır: düz/düşük varyanslı görüntüleri dHash karşılaştırmasından çıkar ya da ikinci bir ölçüt ekle (ör. piksel farkı), zincirleme birleşmeyi kes (grup üyesi köke eşik içinde olsun), eşiği ve 4000 sınırını kullanıcıya belirt | M | `src/scanner/photos.rs`, `ui/app.js` (Fotoğraflar bölümü) | B5, B6 |
| P20-G3 | Benzer grupta saklanacak kopyayı tanımlı kurala bağla (en yüksek çözünürlük, eşitse en eski) ve satırda "Saklanacak" rozeti göster | S | `src/scanner/photos.rs`, `ui/app.js` | B9 |
| P20-G4 | Fotoğraflar: `photo.error` ve `data.issues` için "N dosya okunamadı/desteklenmiyor" bandı (Çift Dosyalar'daki `dupIssuesNote` gibi), hata metinlerini Türkçeleştir, HEIC/HEIF için en az uyarı | S | `ui/app.js`, `src/scanner/photos.rs`, `src/tauri_commands/folders.rs` | B4, B10 |
| P20-G5 | "Ekran Görüntüsü" ölçütünü yalnız dosya adına bağla | S | `ui/app.js` | B11 |
| P20-G6 | Disk Haritası kısmi başarısızlıkta tek, görünür, uyarı tonlu özet ("1 taşındı, 2 taşınamadı") ve nedenlerin görünür listesi; kullanıcı iptalini nötr göster | S | `ui/diskmap.js` | B15, B19 |
| P20-G7 | Sistem İzleme yoklamasını ekran görünürken ve `document.visibilityState === 'visible'` iken çalıştır; arka ucu `spawn_blocking`/asenkron uykuya taşı | S/M | `ui/app.js`, `src/tauri_commands/quick.rs` | B12 |
| P20-G8 | Çift Dosyalar ve Fotoğraflar taramasına iptal bayrağı, İptal düğmesi ve gerçek ilerleme (Disk Haritası'ndaki `Channel` deseni) ekle; zamanlayıcı aşama metnini kaldır | M | `src/tauri_commands/folders.rs`, `ui/app.js`, `ui/index.html` | B13 |
| P20-G9 | İzin penceresi kapanırken odağı tetikleyici etkinleştikten sonra iade et (ya da tetikleyiciyi `disabled` yerine `aria-disabled` yap) | S | `ui/app.js` | B14 |
| P20-G10 | Çöp kartını tarama sonuçlarının dışına al (Hızlı Temizlik'in sabit bölümü ya da ayrı kart) | S | `ui/index.html`, `ui/app.js` | B17 |
| P20-G11 | "Çöp'ü boşalt" için salt okunur klasörde izni düzeltme (`fchmodat`, yalnız Çöp içinde ve aynı aygıtta) ya da nedenle birlikte "Finder'da boşaltın" yönlendirmesi; AGENTS.md eraser kuralının "Çöp boşalt" için daraltılmasını gerektirir | M | `src/eraser.rs`, `src/tauri_commands/system.rs`, `AGENTS.md` | B7 |
| P20-G12 | Seçim özetinde "görünen listede olmayan N öğe seçili" notu; yapışkan çubuk yüksekliğini bandın altına yer açacak şekilde hesaba kat; `%NaN` korumaları | S | `ui/diskmap.js`, `ui/app.js` | B16, B18, B20 |
| P20-G13 | "Önceden seçili kopya" kuralı (Çift Dosyalar) için önizleme taslağını gerçek arka uçla aynı hâle getir (HEIC adları, `freedBytes` ayrılmış/mantıksal farkı, gerçek `kind` değerleri) | S | `tools/ui-preview-stub.js` | B2, B10 |

## 6. Engellenen / yapılamayan

- Gerçek Tauri penceresi, macOS TCC (Tam Disk Erişimi) ve Sistem Ayarları, gerçek `SMAppService` kaydı ve parola/Touch ID istemi kullanılmadı (kurallar gereği). İzin penceresi yalnız taslakla ve 3 sn'lik otomatik izin gecikmesiyle denendi; Tam Disk Erişimi'nin gerçekte nasıl döndüğü (EPERM/EACCES ayrımı) test edilemedi. Arka uç `full_disk_access_at` yalnız izin bitleriyle (0o300) taklit edildi.
- İkinci bir aygıt (bağlama noktası) olmadığı için "başka diskte" reddi (`dev` farkı) çalıştırılmadı.
- Taslak gerçekten farklı davranır ve bazı hataları gizler: `.heic` adlı fotoğraflar listeler (gerçek arka uç listelemez), Disk Haritası taşıma raporunda ayrılmış boyut döndürür (gerçek mantıksal), `clean_duplicates`/`clean_photos` `freedBytes: 0` döndürür, `get_system_metrics` yalnız disk alanlarını verir (CPU/RAM varsayılanı 0 ve 16 GB görünür). Bu yüzden arayüz bulguları özel veriyle (invoke sarmalama) desteklendi.
- `a8_sweep.cjs` ölü düğme taramasında üç "Sonuçları kapat ve yeniden tara" düğmesi "etkisiz" çıktı: ölçüt `innerHTML` uzunluğuydu ve iki `hidden` niteliği takası uzunluğu değiştirmez (yanlış pozitif). Üçü de ayrıca doğrudan doğrulandı ve çalışıyor: Disk Haritası (`a2.out` `6.rescan btn → idle`), Çift Dosyalar (`a4.out` `2.rescan → idle: true`), Fotoğraflar (`$S/p20/dbg3.cjs`: tarama sonrası `results:true` → tıklama sonrası `idle:true, results:false`). "Klasörler" sekmesi (zaten etkin), "Önerilen seçim" (zaten önerilen durumda) ve zaten işaretli "sakla" radyosu da aynı nedenle etkisiz görünür; gerçek ölü düğme bulunmadı.
- Süreler debug derlemesinde ölçüldü (1400 dosya 45 ms, 4004 görsel 5,56 s); gerçek disk, GB boyutunda dosya ve soğuk önbellek gecikmeleri ölçülmedi. Tek kısmi hash filtresi olmadığı için aynı boyutlu çok büyük dosyaların tamamının okunacağı kod okumasıdır (`src/scanner/duplicates.rs:166-180`); koşulmadı.
- `get_system_metrics` içindeki 200 ms `std::thread::sleep`'in çalışma zamanı iş parçacığını tuttuğu kod okumasıdır; etkisi (gecikme, tepki) ölçülmedi.
- Karanlık tema, 800×600 yerleşim ayrıntıları ve VoiceOver bu turda denenmedi (yalnız `a7-800x600.png` ve yapışkan çubuk ölçümü alındı).
- Eşit mtime'da saklanan kopyanın "yola göre son" olması deterministik görünse de APFS'te gerçek zaman damgası çözünürlüğü ve kopya sırası gerçek veriyle denenmedi.

## 7. En önemli 3 şey

1. **P20-B6 (Yüksek):** Düz renkli ve beyaz zeminli, içeriği farklı görüntüler (belge, makbuz, ekran görüntüsü) "Benzer Kopya" sayılıyor; zincirleme birleşme de eşiği aşıyor. "Tümünü seç" farklı içeriği çöpe gönderebilir.
2. **P20-B15 (Yüksek):** Disk Haritası temizliğinde kısmi başarısızlık yeşil başarı bandı olarak görünüyor; hata nedeni görünmüyor (önceki turdaki iddia şimdi ekranda doğrulandı).
3. **P20-B2/B3 (Orta):** Disk Haritası ve Çift Dosyalar "serbest/kazanılan" değerini mantıksal boyutla veriyor; seyrek dosyada (Docker.raw) ve sabit bağlantıda alan açılmadığı hâlde büyük bir kazanım raporlanıyor.
