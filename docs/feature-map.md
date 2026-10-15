# MacCare özellik haritası

Bu belge, her ekranın v1 durumunu, güvenlik sınırını ve doğrulayan testleri listeler.
Referans, kullanıcının sağladığı CCleaner macOS uygulamasıdır; MacCare bağımsız bir
Rust/egui uygulamasıdır.

Durum işaretleri: **var** (kullanıcı akışı tamam), **bilgi** (salt bilgilendirme),
**kapsam dışı** (v1'de yok).

| # | Ekran | Durum | Kullanıcı akışı | Güvenlik sınırı | Ana testler |
|---|---|---|---|---|---|
| 1 | Genel Bakış | var | Güvenli işlem kartı, beş hızlı araç kartı ve pasif disk doluluk uyarısı (%85 eşiği Ayarlar'dan) | Hiçbir tarama kendiliğinden başlamaz; uyarı yalnızca tek seferlik disk istatistiği okur | `starts_on_overview_...`, `overview_cards_have_distinct_accessible_actions` |
| 2 | Hızlı Temizlik | var | Kategori seçimi → tarama → satır satır inceleme → ayrı onay → Çöp Sepeti | `~/Library/Caches`, `~/Library/Logs` ve geliştirme kökleri (DerivedData, iOS DeviceSupport, Simülatör önbellekleri); yaş eşiği; sembolik bağ reddi; `RENAME_EXCL` + çakışmada yeni ad | `quick_clean_requires_review_before_trash`, `selected_files_need_confirmation_and_are_revalidated_before_trash`, `development_root_yields_development_category`, `trash_probe_sums_regular_files_and_skips_symlinks` |
| 3 | Gereksiz Dosyaları Temizleyin | var | Klasör seç → büyük/eski dosya taraması → inceleme → onaylı taşıma; sıralama çipi | Seçilen klasör kökü; eşikler Ayarlar'dan; başka disk analiz-only | `saved_thresholds_reach_the_scan_views`, `selected_cleanup_runs_off_ui_thread_...` |
| 4 | Tarayıcıyı Temizleyin | var | "Taramayı Başlat" → Safari/Chrome/Firefox profilleri (Önbellek/Geçmiş/Çerez/Otofill) → ön seçim (Önerilen: yalnız önbellek) → ayrı onay → Çöp'e taşıma | Keşif salt okunur; kategoriler opt-in; kilitli dosya "atlandı"; çerez uyarısı: koruma listesi v1'de taşıma sırasında uygulanamaz (tüm çerez dosyası taşınır) | `scan_finds_chrome_firefox_and_safari_entries_with_categories`, `locked_files_are_flagged_and_scan_continues`, `symlinked_profile_directories_are_skipped`, `revalidate_rejects_changed_files`, `domain_is_protected` |
| 5 | Yinelenen Dosyaları Bulun | var | Klasör seç → BLAKE3 gruplama → tür filtre cipsleri → "En yeni/eski kopyayı koru" → sıralama → onaylı taşıma | Korunan kopya asla taşınmaz; min boyut ve gizli dosya yok say Ayarlar'dan | `duplicate_review_shows_visible_group_heading_and_keeper_control`, `minimum_size_option_excludes_small_duplicates`, `ignore_hidden_option_skips_hidden_files`, `protect_newest_and_oldest_keep_one_copy_and_select_rest` |
| 6 | Fotoğrafları Analiz Edin | var | Klasör seç → çözünürlük + dHash benzerlik grupları + bulanık/karanlık işaretleri; onaylı taşıma | Bozuk görsel diğer sonuçları durdurmaz; heuristik eşikler sabit ve yerel | `photo_review_shows_size_dimensions_and_status_as_visible_labels`, `scan_reports_similarity_groups_and_quality`, `identical_and_scaled_copies_share_dhash` |
| 7 | Uygulamaları Kaldırın | var | Uygulamalar klasörünü seç → `.app` envanteri → "Büyük uygulamalar" filtresi + Ad/Boyut/Tarih sıralaması → ayrı onay → bütün paketi taşıma | Yalnız aynı disk ve doğrulanmış Çöp Sepeti; paket dışı dosyalara dokunulmaz; "kullanılmayan" kategorisi yok (güvenilir API yok) | `selection_change_clears_the_frozen_confirmation`, `app_order_filters_large_apps_and_sorts` |
| 8 | Başlangıç Uygulamalarını Yönetin | bilgi (salt okunur) | "Başlangıç öğelerini tara" → LaunchAgent/Daemon listesi | Hiçbir öğe devre dışı bırakılmaz veya taşınmaz; modern Giriş Öğeleri listelenmez, Sistem Ayarları'na yönlendirilir | `malformed_startup_plist_does_not_hide_sibling`, `startup_worker_result_reaches_the_view_without_user_input` |
| 9 | Sistem İzleme | var | Yenile → CPU/bellek/disk göstergeleri + Sistem Bilgisi (model/işlemci/RAM) + Pil kartı + koşullu öneri kartı | Değer yoksa `Desteklenmiyor`; telemetri yok; öneriler pasif | `unavailable_system_samples_stay_unavailable`, `battery_plist_sample_parses_health_cycles_and_temperature`, `disk_recommendations_trigger_above_threshold_only` |
| 10 | İstatistikler | var | KPI + "Son 30 Gün / Tüm Zamanlar" filtresi + kategori kırılımı + fotoğraf/video eşdeğerlik kartı | Yalnız başarılı öğeler; gizlilik kapalıyken kayıt yok; eski kayıtlar `Diğer` kategorisine düşer | `successful_cleanup_is_recorded_once_in_local_statistics`, `category_breakdown_aggregates_and_sorts`, `equivalence_converts_bytes_to_photos_and_video_minutes`, `thirty_day_filter_keeps_only_recent_entries` |
| 11 | Ayarlar | var | Eşikler, görünüm, hareket, gizlilik + "Tarama Kapsamı" kartı (gizli yok say, yinelenen min boyut, büyük uygulama eşiği, disk uyarı eşiği, çerez koruma listesi) | Aralık doğrulaması; erişilebilir adlar | `settings_numeric_controls_expose_names_and_ranges`, `new_preferences_have_safe_defaults_and_validate`, `new_preferences_survive_toml_round_trip` |

## Yerel durum deposu

- Konum: `~/Library/Application Support/MacCare` (kullanıcı HOME'u mutlak ve
  doğrulanmış olmalıdır; aksi halde kayıt kapalıdır ve arayüz bunu bildirir).
- Okuma: dizin yeteneği + `O_NOFOLLOW` + device/inode yeniden kontrolü.
- Yazma: aynı dizinde geçici dosya + `rename`, süreç içi mutex ve süreçler arası
  `flock` kilidi.

## İkon seti (vektörel)

- Kaynak: `assets/icons/svg` altındaki 15 çizim (11 hedef ekran + kalkan biçimli marka
  işareti + görünüm seçicisi için güneş/ay/parıltı), geliştirme zamanında `agy` CLI'ı ve
  `gemini-3.8-flash` modeliyle üretildi; ayrıntılar `docs/validation.md`.
- Çizim: `src/vector.rs` SVG ayrıştırıcısı (`path/circle/ellipse/rect/line`,
  `M L H V C S Q T A Z`, yay→kübik dönüşümü) kaynakları süreç başına bir kez
  viewBox birimlerinde geometriye çevirir; `src/icons.rs` bunları istenen dikdörtgene
  ölçekleyip hedef renge boyar. `include_str!` ile gömülür; çalışma zamanında ağdan,
  diskten veya doku yükleyicisinden görsel okunmaz.
- Keskinlik: aynı geometri 16 px kenar çubuğu ikonu ve 30 px başlık işareti için
  ölçeklenir; Retina yoğunluklarında yeniden örnekleme veya ikinci bir varlık gerekmez.
- Kenar çubuğu öğeleri 34×26 çip olarak çizilir, seçim/hover geçişi animasyonludur ve
  erişilebilir ad/seçili durum korunur.

## Tema ve hareket

- Paletler: `src/theme.rs` içinde `LIGHT_PALETTE` / `DARK_PALETTE`; her palet yüzey,
  kenarlık, metin, aksan, uyarı ve seçim renklerini birlikte tanımlar.
- Görünüm tercihi: `Appearance::{System, Light, Dark}`, Ayarlar ekranındaki erişilebilir
  "Görünüm" seçicisiyle değiştirilir ve `preferences.toml` içinde `appearance` anahtarı
  olarak saklanır (`#[serde(default)]` eski dosyaları da okur). Palet geçişi
  `PaletteTransition` ile 0,28 s'de yumuşatılır.
- Hareket: `src/motion.rs` (`approach`, `ease_out_cubic`, `lerp_color`, `arc_points`,
  `spinner`, `Gauge`) zaman tabanlı çalışır ve yalnızca çizimi etkiler; tarama, taşıma
  veya başka bir arka plan işi başlatmaz.
- Sistem izleme ekranında CPU/bellek/disk değerleri animasyonlu vektör göstergelerle
  sunulur; tarama sürerken dönen halka gösterilir, iptal/menü akışları aynen korunur.

## Kapsam dışı (v1)

- Windows'a özel sürücü/yazılım güncelleyicileri, Recuva ve Speccy ekranları.
- Ağ API'si, bulut hesabı girişi, telemetri, arka plan/otomatik tarama,
  zamanlanmış temizlik (CCleaner "Smart Cleaning" bilinçli olarak yok).
- Kalıcı silme; yalnızca Çöp Sepeti'ne taşıma. Çöp kutusu boşaltma da yoktur;
  Quick Clean'deki çöp kartı yalnızca boyut gösterir ve Finder'da açar.
- Çerez koruma listesi taşıma sırasında uygulanamaz (SQLite yeniden yazımı
  yok); çerez temizliği tüm çerez dosyasını kapsar ve UI bunu açıkça söyler.
- Başlangıç öğesi aç/kapa/kaldırma (envanter salt okunur kalır).
- `.app` paketi dışındaki uygulama artık dosyaları (prefs, containers vb.).
- "Kullanılmayan uygulamalar" kategorisi (güvenilir son-kullanım API'si yok).
- Fan hızı / GPU sıcaklığı sensörleri (güvenilir yerel API yok).
- Menü çubuğu modu (tek pencere mimarisi).
- Farklı disklerde taşıma (güvenli birim başına Çöp Sepeti uyarlayıcısı yok).
- Modern macOS Giriş Öğeleri envanteri/tam yönetimi (Apple genel API sunmuyor).

## Bilinen sınırlar

- `.app` boyutu yaklaşık mantıksal bayt tahminidir; okunamayan içerik "eksik tahmin"
  olarak işaretlenir.
- CPU yüzdesi ikinci örnekle ölçülür; desteklenmeyen makinelerde değer yerine
  "Desteklenmiyor" gösterilir.
- Startup envanteri yalnızca herkese açık launchd dizinlerini okur.
- Azaltılmış hareket (reduced motion) desteği egui 0.36'da yoktur.
- İkonlar tek renkli üretilir; koyu tema için yeni çizim değil, palet geçişi gerekir.
