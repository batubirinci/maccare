# MacCare özellik haritası

Bu belge, her ekranın v1 durumunu, güvenlik sınırını ve doğrulayan testleri listeler.
Referans, kullanıcının sağladığı CCleaner macOS uygulamasıdır; MacCare bağımsız bir
Rust/egui uygulamasıdır.

Durum işaretleri: **var** (kullanıcı akışı tamam), **bilgi** (salt bilgilendirme),
**kapsam dışı** (v1'de yok).

| # | Ekran | Durum | Kullanıcı akışı | Güvenlik sınırı | Ana testler |
|---|---|---|---|---|---|
| 1 | Genel Bakış | var | Güvenli işlem kartı ve beş hızlı araç kartı | Hiçbir tarama kendiliğinden başlamaz | `starts_on_overview_...`, `overview_cards_have_distinct_accessible_actions` |
| 2 | Hızlı Temizlik | var | Kategori seçimi → tarama → satır satır inceleme → ayrı onay → Çöp Sepeti | Yalnız `~/Library/Caches` ve `~/Library/Logs`; yaş eşiği; sembolik bağ reddi; `.app` içine inilmez; `RENAME_EXCL` + çakışmada yeni ad | `quick_clean_requires_review_before_trash`, `selected_files_need_confirmation_and_are_revalidated_before_trash`, `production_trash_move_preserves_collision_...` |
| 3 | Gereksiz Dosyaları Temizleyin | var | Klasör seç → büyük/eski dosya taraması → inceleme → onaylı taşıma | Seçilen klasör kökü; eşikler Ayarlar'dan; başka disk analiz-only | `saved_thresholds_reach_the_scan_views`, `selected_cleanup_runs_off_ui_thread_...` |
| 4 | Tarayıcıyı Temizleyin | bilgi | Oturum/çerez uyarısı; tarama yok | Geçmiş ve çerezler v1'de taranmaz, varsayılan kapalı | `quick_clean_starts_idle_and_warns_about_browser_data`, `category_selection_updates_all_local_candidates_and_browser_categories_stay_off` |
| 5 | Yinelenen Dosyaları Bulun | var | Klasör seç → BLAKE3 gruplama → korunan kopya seçimi → onaylı taşıma | Aynı-sınıf/different-hash ayrımı; korunan kopya asla taşınmaz; iptal edilebilir hash | `duplicate_review_shows_visible_group_heading_and_keeper_control`, `large_duplicate_review_keeps_fixed_rows_...` |
| 6 | Fotoğrafları Analiz Edin | var | Klasör seç → çözünürlük/tür incelemesi; isteğe bağlı onaylı taşıma | Bozuk görsel diğer sonuçları durdurmaz; boyut/derinlik sınırı | `photo_review_shows_size_dimensions_and_status_as_visible_labels` |
| 7 | Uygulamaları Kaldırın | var | Uygulamalar klasörünü seç → `.app` envanteri → seçim → ayrı onay → bütün paketi taşıma | Yalnız aynı disk ve doğrulanmış Çöp Sepeti; farklı disk analiz-only; paket dışı dosyalara dokunulmaz; onay değişince geçersiz | `selection_change_clears_the_frozen_confirmation`, `missing_verified_trash_keeps_apps_analysis_only`, `app_cleanup_outcomes_keep_full_text_and_recovery_location` |
| 8 | Başlangıç Uygulamalarını Yönetin | bilgi (salt okunur) | "Başlangıç öğelerini tara" → LaunchAgent/Daemon listesi | Hiçbir öğe devre dışı bırakılmaz veya taşınmaz; modern Giriş Öğeleri listelenmez, Sistem Ayarları'na yönlendirilir | `malformed_startup_plist_does_not_hide_sibling`, `startup_worker_result_reaches_the_view_without_user_input` |
| 9 | Sistem İzleme | var | "Sistem bilgilerini yenile" → CPU/bellek/disk özeti | Değer yoksa `Desteklenmiyor`; telemetri yok | `unavailable_system_samples_stay_unavailable`, `system_monitor_reports_unavailable_metrics_as_unsupported` |
| 10 | İstatistikler | var | Yerel başarılı işlem geçmişi; Türkçe işlem adı ve okunabilir yerel saat | Yalnız başarılı öğeler; gizlilik kapalıyken kayıt yok | `successful_cleanup_is_recorded_once_in_local_statistics`, `statistics_history_uses_turkish_names_and_readable_time` |
| 11 | Ayarlar | var | Yaş/eşik değerleri, yerel istatistik anahtarı, kaydet | Aralık doğrulaması; bozuk dosya kaynağı değiştirilmez; erişilebilir adlar | `settings_numeric_controls_expose_names_and_ranges`, `out_of_range_preferences_fall_back_without_overwrite` |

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
- Ağ API'si, bulut hesabı girişi, telemetri, arka plan/otomatik tarama.
- Kalıcı silme; yalnızca Çöp Sepeti'ne taşıma.
- Tarayıcı geçmişi/çerez taraması (kategoriler kapalı ve devre dışıdır).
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
