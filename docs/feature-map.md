# MacCare özellik haritası

Bu belge, her ekranın durumunu, güvenlik sınırını ve doğrulayan testleri listeler.
Referans, kullanıcının sağladığı CCleaner macOS uygulamasıdır; MacCare bağımsız bir
uygulamadır: arka uç Rust, arayüz Tauri 2 üzerinde HTML/CSS/JavaScript (`ui/`).

Durum işaretleri: **var** (kullanıcı akışı tamam), **bilgi** (salt bilgilendirme),
**kapsam dışı** (yok).

Ortak kurallar (her ekranda):

- Tarama yalnız kullanıcı düğmeye bastığında başlar; açılış ve gezinme tarama başlatmaz.
- Taşıma yalnız seçili öğeleri, ayrı bir onay penceresinden sonra Çöp Sepeti'ne yapar;
  Disk Haritası'nda ≥ 100 öğede ek uyarı gösterilir. Kalıcı silme yoktur.
- "Tümünü seç (N)" ve satıra dokunarak seçim yalnız güvenli öğeleri kapsar ve onayı
  atlamaz (`tests/ui_contract.rs`: `row_select_helper_is_safe_and_keyboard_accessible`,
  `select_all_*`).
- Düğmeler meşgul / başarılı / hata durumlarını tek durum makinesiyle gösterir; hareketi
  azalt ayarı ve sistem tercihi animasyonları kapatır.

| # | Ekran | Durum | Kullanıcı akışı | Güvenlik sınırı | Ana testler |
|---|---|---|---|---|---|
| 1 | Genel Bakış | var | Hızlı tarama veya Derin Analiz → kategori sonuçları ("Dosyaları gör") → seçim → onaylı taşıma | Derin Analiz'in kişisel kökleri (eski İndirilenler ≥ 30 gün, büyük dosyalar ≥ 500 MiB) isteğe bağlıdır, nokta ile başlayan ve paket dizinlerini atlar, her aday taşımadan önce listelenir ve "Tümünü seç"e girmez | `deep_scan_adds_opt_in_downloads_and_large_files`, `quick_scan_skips_browser_cache_trees`, `select_all_quick_clean_and_overview_pick_only_safe_boxes` |
| 2 | Hızlı Temizlik | var | Tarama → üç kategori kartı (önbellek, günlük, geliştirme artıkları) → seçim → onaylı taşıma; Çöp Sepeti boyutunu ölçme / Finder'da açma | `~/Library/Caches`, `~/Library/Logs` ve geliştirme kökleri (DerivedData, iOS DeviceSupport, Simülatör önbellekleri); tarayıcı önbellek ağaçları atlanır; boş kategori seçilemez; sembolik bağ reddi | `development_root_yields_development_category`, `device_support_and_simulator_caches_are_separate_roots`, `trash_probe_sums_regular_files_and_skips_symlinks` |
| 3 | Disk Haritası | var | Kök seç → ilerlemeli tarama (iptal edilebilir) → SVG ağaç haritası + liste (Klasörler / Büyük Dosyalar / Türler) → içine inme, breadcrumb → tek tık seç, çift tık gir, ⌘A, Shift aralığı → onaylı taşıma | Yetenek-göreli ağaç; hard link tek sayılır; paketler yaprak; 200'den fazla dosya tek özet satırına katlanır; korunan yollar (ev kökü, `~/Library`, nokta dosyaları), katlanmış satırlar ve salt okunur kökler asla seçilmez; klasör taşıma dev/ino doğrulamalı | `tests/disk_map.rs` (`tree_aggregates_sizes_counts_hardlinks_once_and_skips_symlinks`, `protected_paths_cover_home_root_library_and_dotfiles`, `cancelled_scan_is_flagged`), `tests/js/diskmap_logic.test.mjs` (yerleşim ve seçim), `tests/ui_diskmap_minor.rs` |
| 4 | Tarayıcı Temizliği | var | Tarama → Safari / Chrome / Firefox kartları (önbellek, geçmiş, çerez) → tarayıcı ve kategori filtreleri → seçim → onaylı taşıma | Keşif salt okunur; çerezler varsayılan olarak seçilmez ve "Tümünü seç"e girmez; açık tarayıcının dosyaları kilitli işaretlenir; taşımadan önce dosya yeniden doğrulanır | `scan_finds_chrome_firefox_and_safari_entries_with_categories`, `locked_files_are_flagged_and_scan_continues`, `revalidate_rejects_changed_files`, `select_all_browser_never_touches_cookies` |
| 5 | Çift Dosyalar | var | Klasör seç → BLAKE3 gruplama → tür filtresi ve sıralama → önerilen seçim (en eski kopya saklanır) → onaylı taşıma | Her grupta "Bunu sakla" kopyası asla taşınmaz; en küçük boyut ve gizli dosyaları yok say Ayarlar'dan | `protect_newest_and_oldest_keep_one_copy_and_select_rest`, `reviewed_files_rejects_selecting_the_keeper`, `select_all_duplicates_keeps_the_kept_copy_out` |
| 6 | Fotoğraflar | var | Klasör seç → benzer seri çekimler (dHash), bulanık, karanlık ve ekran görüntüsü adayları → filtre → büyük önizleme → seçim → onaylı taşıma | Bozuk görsel diğer sonuçları durdurmaz; eşikler sabit ve yerel; önizlemeler yalnız İndirilenler, Resimler, Masaüstü ve Belgeler'den salt okunur okunur | `identical_and_scaled_copies_share_dhash`, `detail_free_gradient_is_flagged_blurry_but_sharp_checker_is_not`, `dark_image_is_flagged_dark`, `select_all_photos_visible_only_and_startup_has_no_selection` |
| 7 | Uygulamalar | var | Tarama (`/Applications`, `~/Applications`) → seçim → onaylı kaldırma → kalıntıları listeleme → ayrı onayla kalıntıları taşıma | Bütün paket taşınır; macOS'un koruduğu paketlerde Finder üzerinden Çöp Sepeti'ne düşer; kalıntılar yalnız sabit `~/Library` konumlarından paket kimliğiyle eşleşir, `com.apple.*` ve paylaşılan üretici klasörleri eşleşmez; paket yerindeyken kalıntı temizlenmez | `tests/leftovers.rs` (`finds_and_moves_bundle_id_leftovers_only`, `common_vendor_names_never_match_by_name`), `tests/app_trash_fallback.rs` (`fallback_recycles_when_primary_eperm`, `cross_device_root_still_analysis_only`) |
| 8 | Başlangıç | var (sınırlı) | Tarama → LaunchAgent / LaunchDaemon listesi → Apple dışı LaunchAgent'lar için aç/kapat | Plist dosyaları değiştirilmez; tek değişiklik `launchctl enable|disable gui/<uid>/<label>`; LaunchDaemon'lar ve Apple öğeleri salt okunur; seçim yok | `toggles_only_known_non_apple_user_agents`, `daemons_and_macos_items_are_not_toggleable`, `label_shared_with_apple_item_is_rejected` |
| 9 | Sistem İzleme | var | Yenile → işlemci, bellek, disk, pil ve sistem bilgisi | Değer yoksa "—"; telemetri yok | `battery_plist_sample_parses_health_cycles_and_temperature`, `disk_recommendations_trigger_above_threshold_only` |
| 10 | İstatistikler | var | Kazanılan alan, başarılı işlem sayısı, gizlilik durumu ve işlem geçmişi | Yalnız başarılı öğeler; gizlilik kapalıyken kayıt yok | `equivalence_converts_bytes_to_photos_and_video_minutes`, `old_statistics_entries_decode_with_default_category` |
| 11 | Ayarlar | var | Görünüm (açık / koyu / sistem), hareketi azalt, temizlik eşikleri (gizli dosyalar, hızlı temizlik yaşı, büyük dosya eşiği MB), yerel istatistik gizliliği → Kaydet | Aralık doğrulaması; güvenli varsayılanlar | `new_preferences_have_safe_defaults_and_validate`, `out_of_range_new_preferences_are_rejected`, `new_preferences_survive_toml_round_trip` |

Tam Disk Erişimi olmadan macOS `~/.Trash` klasörünü açtırmaz; taşıma gerektiren
komutlar izni önceden denetler ve arayüz Sistem Ayarları'na yönlendiren bir uyarı
gösterir (`tests/trash_permission.rs`).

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
- Kalıcı silme ve Çöp Sepeti'ni boşaltma; Hızlı Temizlik'teki Çöp Sepeti kartı yalnız
  boyut gösterir ve Finder'da açar.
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
- Disk Haritası çok kalabalık klasörlerde (2000+ öğe) tüm karoları çizer; liste
  ilk 300 satırı gösterir, gerisi "N öğe daha göster" ile yüklenir.
- Karo etiketleri ortalama karakter genişliğiyle kısaltılır; kesme noktası yaklaşıktır.
- Startup envanteri yalnız herkese açık launchd dizinlerini okur.
- Paket ad-hoc imzalıdır; Gatekeeper (`spctl`) reddeder, başka Mac'e dağıtım için
  Developer ID imzası ve noterlik gerekir. İmza kimliği değişince Tam Disk Erişimi
  yeniden verilmesi gerekebilir.
- Gerçek Tauri penceresinde VoiceOver ve koyu mod doğrulaması kullanıcıya bırakılmıştır
  (ajan oturumunda ekran kaydı izni yok); web önizlemede doğrulanmıştır.
