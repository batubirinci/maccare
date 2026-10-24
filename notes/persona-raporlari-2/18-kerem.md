# Kerem — İşlevsel Test Raporu

Persona 18 · Kalıcılık, ayarlar ve istatistik testçisi · 2026-10-24

## 1. Kapsam ve yöntem

**Arka uç (gerçek kod, sahte ev).** `tests/qa_18_kerem.rs` (yalnız bu dosya yazıldı). Başlık deseni `tests/deep_scan.rs` ile aynı (`#[path]` ile `persistence`, `model`, `scanner`, `tauri_commands`, `cleanup`, `eraser`, `helper_protocol`…). Çağrılan dikişler: `prefs::{get_preferences_at, save_preferences_at}`, `quick::{get_statistics_at, start_quick_scan_at, start_deep_scan_at, perform_quick_clean_at}`, `folders::scan_duplicates_at`, `tauri_commands::{record_stats_or_issue, resolve_mode}` ve doğrudan `persistence::LocalStore`. Her test `tempfile::tempdir()` + `canonicalize()` ile sahte ev kullanır; gerçek `HOME`, gerçek `~/.Trash`, `launchctl`, yardımcı soketi yok. Bozuk dosyalar `fs::write` ile elle yazıldı; salt okunur dizin testleri `chmod 0500` kullanır ve `Drop` ile geri alır. `LAST_SCAN` küreseli için hızlı tarama kullanan testler `quick_serial()` kilidine girer. Çok süreçli test, test ikilisini `child_writer` ile yeniden çalıştırır (`QA18_CHILD_HOME` yoksa hiçbir şey yapmaz).

Komutlar:

```
CARGO_INCREMENTAL=0 cargo test --test qa_18_kerem                    # 49 geçti, 14 ignore, exit 0
CARGO_INCREMENTAL=0 cargo test --test qa_18_kerem -- --ignored       # 14/14 aynı nedenle kırmızı, exit 101
CARGO_INCREMENTAL=0 cargo test --test ui_contract every_clean_flow_sends_the_chosen_mode   # ok
```

"49 geçti" sayısına `persistence`, `motion`, `theme`, `scanner::duplicates` modüllerinin kendi 11 birim testi de girer (modüller `#[path]` ile bu hedefe derlenir); bu dosyanın kendi geçen testi 38, ignore edilen BUG testi 14. `cargo fmt` koşulmadı.

**Arayüz (taslak arka uç).** Playwright harness'ı + `scratchpad/p18/lib18.cjs`. Taslak (`tools/ui-preview-stub.js`) tercihleri yeniden yüklemede saklamıyor ve `get_statistics` için `null` döndürüyor; bu yüzden taslağın IPC'sinin üstüne bir "kalıcı taslak" sarmalayıcısı kuruldu: `save_preferences` yükünü `localStorage`'a yazar, `get_preferences` oradan geri verir (disk taklidi), `src/persistence.rs:63-77` aralık doğrulamasını aynalar, `get_statistics` için senaryo verisi/gecikme/hata sağlar. Uygulama betiklerine (`ui/*`) dokunulmadı. Sarmalayıcı yoksa taslağın varsayılanları gerçekten farklıdır (hızlı temizlik yaşı 30, büyük uygulama 100 MiB, gizli dosyaları yok say AÇIK; gerçek: 7 gün, 1 GiB, KAPALI) — sarmalayıcı `Preferences::default()` değerlerini verir.

Betikler/görüntüler: `scratchpad/p18/` — `ui_settings.cjs`, `ui_stats.cjs`, `ui_stats2.cjs`, `ui_disposal.cjs`, `trace_fields.cjs` (tercih alanı okuyucu izleyicisi), `multiproc.sh` + `ocreat_race.py` (APFS yarışı), görüntüler `s7-*.png` (Ayarlar), `s4-*.png`/`s5-*.png` (İstatistikler), `s6-modal-*.png` (onay penceresi).

## 2. Senaryo tablosu

| # | Senaryo | Sonuç | Kanıt | Not |
|---|---|---|---|---|
| 1 | Tercihleri kaydet → yeniden aç: her alanın gidiş-dönüşü, varsayılanlar | ✅ Geçti | `s01_fresh_home_returns_the_documented_defaults`, `s01_every_field_round_trips_through_save_get_and_a_reopened_store`, `s01_appearance_titles_…`, `s01_cookie_domains_…`; arayüz `ui_settings.cjs` bölüm A/C, `s7-c-reloaded-1080.png` | 12 alanın tamamı DTO → TOML → yeni tutamaç → DTO gidiş-dönüşünde birebir; tema "Koyu" dosyada `appearance = "dark"`. Gözlem: bilinmeyen tema metni ("Karanlık") hata vermeden "Açık" olur; çerez alan adları kırpılır ama büyük/küçük harf ve tekrar korunur. Arayüzde 7 alan düzenlendi, sayfa yenilendi, hepsi geri geldi (`KPI3 = Kapalı`). |
| 2 | Sınır doğrulama: eşik 0, 10 GiB üstü, disk uyarısı 10/100, NaN | ❌ Kaldı | `s02_backend_rejects_every_out_of_range_threshold_and_writes_nothing`, `s02_a_rejected_save_leaves_…`, `s02_nan_null_fractional_…`; `bug_p18_b10_…`; arayüz `ui_settings.cjs` bölüm D | **Arka uç ✅:** 13 aralık dışı değer `InvalidInput` ile reddedilir, depo klasörü bile oluşmaz; sınırlar (1, 3650, 10 GiB, 50, 99) kabul edilir; NaN/null/7.5/-1/256/"85" gibi 18 yük çözülemez. **Mesaj ❌:** "preference threshold is out of range" İngilizce, alanı söylemiyor (P18-B10). **Arayüz ❌:** geçersiz sayı reddedilmez, sessizce kelepçelenir ve "Ayarlar başarıyla kaydedildi." denir (P18-B13). Disk uyarısı yüzdesi arayüzde hiç düzenlenemez. |
| 3 | Bozuk/yarım/eski `preferences.toml` ve `statistics.toml`; sessiz varsayılan mı uyarı mı; veri kaybı; atomik yazma | ❌ Kaldı | `s03_corrupt_preferences_variants_…` (13 biçim), `s03_one_bad_field_resets_…`, `s03_corrupt_statistics_variants_…` (7 biçim), `s03_one_bad_history_row_…`, `s03_failed_write_…`, `s03_successful_writes_…`; BUG: `bug_p18_b1_*` (2), `b2`, `b3`, `b4`, `b5` | **✅ Çalışanlar:** hiçbir biçimde panik yok; yükleme kaynağı yeniden yazmaz; bozuk deftere kayıt yazılmaz (baytlar yerinde); salt okunur dizinde yazım hatası eski baytları ve geçici dosya yokluğunu korur; 20 ardışık kayıttan sonra yalnız `.state.lock`, `preferences.toml`, `statistics.toml` kalır; BOM/CRLF/4 MiB yorum/bilinmeyen anahtar sorunsuz. **❌:** bozulma kullanıcıya hiç iletilmez (B1, B3, B5), İngilizce hata + onarım yolu yok (B4), Kaydet bozuk dosyayı yedeksiz ezer (B2); tek bozuk alan tüm ayarları varsayılana sıfırlar ve tek bozuk günlük satırı 100 sağlam satırı da okunamaz yapar (kısmi kurtarma yok; gözlem). |
| 4 | İstatistik: bir temizlik = bir işlem, en yeni başta, 30 gün filtresi, kategori kırılımı, 10 bin satır | ❌ Kaldı | `s04_quick_clean_with_one_category_is_one_operation`, `s04_history_is_newest_first_…`, `s04_legacy_per_file_rows_…`, `s04_ten_thousand_row_ledger_…`, `s04_ledger_growth_…`; `bug_p18_b6_…`; arayüz `ui_stats.cjs`, `ui_stats2.cjs`, `s4-a-all-1080.png`, `s4-a-30-1080.png`, `s4-b-10k-1080.png` | **✅:** 3 dosyalı tek kategori temizlik = 1 işlem/1 satır; DTO en yeni başta, Türkçe başlıklar, toplam GB doğru; eski (kategorisiz/disposal'sız) satırlar okunur; arayüzde 30 gün sınırı doğru (29 g 23 sa dahil, 30 g 1 sa hariç), KPI/kırılım/çipler 30 günde yeniden hesaplanır; 10 000 satır (1 228 890 bayt): `get_statistics_at` 638 ms, IPC JSON 938 912 bayt, tek ekleme 625 ms (hata ayıklama derlemesi, release ölçülmedi); arayüz 21–52 ms. **❌:** tek tıkta Önbellek+Günlük+Geliştirme = 3 işlem, 3 satır (B6). Gözlemler: satır başına ≈ 121 bayt, budama yok, her ekleme tüm dosyayı yeniden yazar; sıra eklenme sırasının tersidir (saat geri alınırsa zaman damgası sırası bozulur); arayüz yalnız 15 satır gösterir, devamı yok (B15); Yenile çift tıklanınca 2 IPC çağrısı (zararsız okuma). |
| 5 | Gizlilik: `keep_local_statistics = false` iken yazım yok; tekrar açınca; silme yolu | ❌ Kaldı | `s05_opt_out_writes_no_statistics_keeps_old_data_and_resumes_on_top_of_it`, `s05_opt_out_on_a_fresh_home_never_creates_…`, `s05_quick_clean_with_opt_out_still_reports_success_…`; `bug_p18_b7_…`; arayüz `s5-e-optout-with-data-1080.png` | **✅:** kapalıyken defter baytları değişmez, yeni dosya oluşmaz, rapor temiz; mevcut veri silinmez ve ekranda görünmeye devam eder; yeniden açınca eski verinin üstüne eklenir (kapalıyken yapılan temizlikler geri gelmez). **❌:** kayıtlı geçmişi silen/sıfırlayan hiçbir komut yok (`src/main.rs:32-70` yalnız `get_statistics`) (B7); İstatistikler ekranı kayıt kapalıyken bunu belirtmez (B16). |
| 6 | `default_disposal`: kalıcı seçiliyken onay menüsü önceden seçili mi; sözleşme testi | ✅ Geçti | `s06_missing_mode_follows_the_saved_default_and_an_explicit_mode_wins`, `s06_unreadable_or_corrupt_preferences_resolve_to_the_reversible_mode`, `s06_quick_clean_without_mode_uses_a_saved_permanent_default_and_records_it`; `ui_disposal.cjs`; `s6-modal-SecureDelete-1080.png`; `ui_contract::every_clean_flow_sends_the_chosen_mode` ok | Kayıtlı varsayılan menüde ilk ve seçili gelir (Çöp/Kalıcı/Güvenli üçü de), kalıcı biçimlerde kırmızı "geri alınamaz" bandı ve biçime uygun onay etiketi; menü değiştirilince IPC'ye menüdeki biçim gider (`mode: "Delete"` vb.). Arka uç: biçim gelmezse kayıtlı varsayılan; bozuk/okunamayan/büyük-küçük harf hatalı değer ve açılamayan ev → `Trash`. Kalıcı varsayılanla `mode` olmadan çağrı gerçekten kalıcı siler, `.Trash` oluşturmaz, günlük satırı `disposal = Delete` taşır. |
| 7 | Ayarlar arayüzü: her alanı düzenle → Kaydet → yeniden yükle; Kaydet durumları; geçersiz giriş; tema/hareket azalt anında | ❌ Kaldı | `ui_settings.cjs`; `s7-a-initial-1080.png`, `s7-b-edited-dark-1080.png`, `s7-b-after-save-1080.png`, `s7-c-reloaded-1080.png`, `s7-d-invalid-1080.png`, `s7-e-save-error-1080.png`, `s7-h-load-failed-1080.png` | **✅:** tema ve hareket azalt Kaydet'ten önce anında uygulanır (`html.dark`, `body.reduce-motion`); düğme "AYARLARI KAYDET" → "KAYDEDİLİYOR…" (devre dışı, `aria-busy`) → "TAMAMLANDI ✓" + "Ayarlar başarıyla kaydedildi." bandı (~250 ms); yük 12 alanın tamamını taşır; çift tık = 1 kayıt; hata: sarsıntı + ham hata bandı, 4–5 sn sonra düğme eski hâline döner; `{ ok:false }` → "Ayarlar kaydedilemedi."; tercihler yüklenemezse Kaydet kapalı + uyarı bandı. **❌:** geçersiz giriş sessizce kelepçelenir (B13); yükleme hatasında kutular HTML varsayılanını gösterir (hızlı temizlik yaşı 30; gerçek varsayılan 7) (B17); kaydedilmemiş tema/yaş başka ekrandan dönünce formda kalır (kayıt yok, uyarı yok — gözlem). |
| 8 | Ölü/etkisiz tercih avı | ❌ Kaldı | `trace_fields.cjs` çıktısı; `s08_live_preferences_have_a_backend_reader`, `s08_quick_clean_age_preference_is_live`, `s08_duplicate_minimum_and_ignore_hidden_preferences_are_live`; `bug_p18_b8_*` (2) | **Canlı (arka uçta okunur):** `quick_clean_age_days` (`quick.rs:180`), `clutter_minimum_bytes` (`quick.rs:189`), `duplicate_minimum_bytes` (`folders.rs:184`), `ignore_hidden_files` (`folders.rs:185`), `default_disposal` (`mod.rs:53`), `keep_local_statistics` (`persistence.rs:297`); davranış testleriyle kanıtlandı (3 gün yaşlı dosya 7 günde yok, 1 günde var; 1,5 MiB çiftler 2 MiB alt sınırında elenir; gizli çift grubu bayrakla düşer). **Yalnız arayüz okur:** `reduce_motion`, `appearance`, `disk_warning_percent` (`app.js:1497`), `protected_cookie_domains` (`app.js:2453` yalnız sayı). **Ölü:** `large_app_bytes`, `clutter_minimum_age_days` — hiçbir okuyucu yok; 3650 gün değeriyle 40 günlük indirme yine önerilir (B8). `disk_warning_percent`, `large_app_bytes`, `clutter_minimum_age_days`, `protected_cookie_domains` için Ayarlar'da girdi yok (`ui/index.html` taraması). |
| 9 | Eşzamanlı yazım; sembolik bağlantılı depo reddi | ❌ Kaldı | `s09_eight_threads_with_separate_handles_lose_no_update`, `s09_three_processes_share_the_ledger_through_the_flock`, `s09_symlinked_state_entries_…`, `s09_symlinked_store_directories_…`; `bug_p18_b11_…`, `bug_p18_b12_…`; `multiproc.sh`, `ocreat_race.py` | **✅:** 8 iş parçacığı × 25 kayıt (her biri kendi `LocalStore` tutamağı) + 40 tercih yazımı: tam 200 işlem, bayt toplamı doğru, kalıntı yok; 3 süreç × 30 kayıt (kilit dosyası mevcutken): tam 91 işlem; mutlak hedefli/asılı dosya bağlantısı ve `Library`/`Application Support`/`MacCare` klasör bağlantıları reddedilir, hedefe hiçbir şey yazılmaz. **❌:** kilitsiz okuma atomik rename ile yarışınca 53 408 okumadan 20'si (başka koşuda 44 871'den 27) "state file changed while opening" ile varsayılana düşer (B11); iki süreç `.state.lock`'u ilk kez aynı anda oluşturursa biri `ENOENT` ile düşer: 3 süreçlik 8 turun 3'ünde 1–2 süreç düştü; önceki 15 turluk koşuda turların çoğunda (B12). |
| 10 | Depo konumu: ev dışına yazmama, göreli yol, salt okunur dizin, izinler | ✅ Geçti | `s10_nothing_is_written_outside_the_store_directory`, `s10_relative_dotdot_missing_and_symlinked_homes_are_refused`, `s10_read_only_store_reads_work_writes_fail_and_data_survives`, `s10_unwritable_parents_make_every_command_fail_with_an_error_not_defaults`, `s10_file_and_directory_modes_are_observed_and_never_world_writable` | Tüm işlemlerden sonra yalnız `home/Library/Application Support/MacCare/{.state.lock, preferences.toml, statistics.toml}` (+ ara klasörler) oluştu, komşu klasör dokunulmadı. Göreli, boş, `..` içeren, var olmayan ve sembolik bağlantı geçen ev yolları reddedilir (`home ancestor is not a real directory`). Salt okunur `MacCare` klasöründe okuma çalışır, yazım hata verir ve eski veri korunur; temizlik raporuna "İstatistik kaydı yapılamadı: Permission denied (os error 13)" düşer. `Application Support` yazılamazsa tüm komutlar varsayılan değil hata döner. Modlar (umask 022): klasörler 755, dosyalar 644, çalıştırılabilir/dünyaya yazılabilir yok. Not: gerçek macOS'ta `~/Library` 0700'dür (sahte evde değil); bu dizin ağacı ilk açılışta 755 ile oluşturulur. |

Sayım: ✅ 3 · ❌ 7 · ⚠️ 0. ❌ satırlarında alt maddelerin çoğu geçti; hangilerinin geçtiği hücrede yazılı.

## 3. Hatalar

Önem: Kritik hata bulunmadı (veri kaybı, yanlış dosya silme yok). Hata kimlikleri: B1–B12 arka uçta `tests/qa_18_kerem.rs` içinde `bug_p18_b<k>_…` (hepsi `#[ignore = "BUG …"]`, `-- --ignored` ile aynı nedenle kırmızı doğrulandı); B13–B17 arayüzde betikle görüldü (taslak + sarmalayıcı).

### P18-B1 · Orta · Bozuk/aralık dışı `preferences.toml` Ayarlar'a sessizce varsayılan olarak yansır; sonraki Kaydet gizlilik opt-out'unu geri alır
- **Yeniden üretme:** `cargo test --test qa_18_kerem -- --ignored bug_p18_b1` (iki test). Adımlar: `preferences.toml` = `quick_clean_age_days = 0` + `keep_local_statistics = false`; `prefs::get_preferences_at` → `Ok` ve `keepLocalStatistics = true`; arayüzün yaptığı gibi bir eşiği değiştirip `save_preferences_at` → dosya geçerli varsayılanlarla yazılır; sonraki temizlik istatistik kaydeder.
- **Beklenen:** bozulma kullanıcıya bildirilir (hata ya da DTO'da sorun alanı); opt-out kaydedilmiş seçim olarak korunur.
- **Gerçek:** `load_preferences` sorunu üretir ama `get_preferences_at` yalnız `.value` döndürür (`src/tauri_commands/prefs.rs:83`), `PreferencesDto`'da sorun alanı yok (`prefs.rs:14-30`). Ayarlar varsayılanları gösterir; Kaydet `...currentPrefs` ile hepsini yazar; `keep_local_statistics` sessizce `true` olur. (`persistence.rs:297` kayıt yazımını sorun varken durdurur — "fail closed" — ama Kaydet'ten sonra sorun biter ve kayıt yeniden başlar.)
- **Tetik koşulu:** elle düzenleme ya da başka sürümün yazdığı değer; uygulama atomik yazdığı için kendi başına bozuk dosya üretmez. Bu yüzden Orta.
- **Etiket:** YENİ.

### P18-B2 · Düşük · Kaydet, bozuk `preferences.toml` dosyasını yedeksiz ezer
- **Yeniden üretme:** `-- --ignored bug_p18_b2`. Bozuk dosya (`default_disposal = "Delete"`, `protected_cookie_domains = ["banka.com"]` içerir) → `get` → `save`.
- **Beklenen:** özgün baytlar kurtarılabilir bir yerde kalır (istatistik dosyası için bu koruma var: `e2e_durability.rs` "kurtarılabilir veri yok edilmez").
- **Gerçek:** `atomic_write` yalnız `symlink_metadata().is_file()` bakar (`persistence.rs:377-386`); dizin listesi `[.state.lock, preferences.toml]`, özgün baytlar hiçbir yerde yok.
- **Etiket:** YENİ (istatistik/ayar tutarsızlığı).

### P18-B3 · Orta · Bozuk `statistics.toml` iken `get_statistics` `Ok(0 işlem)` döner
- **Yeniden üretme:** `-- --ignored bug_p18_b3`. Dosya `operations = 40 … [[history]]` (kesik).
- **Beklenen:** hata ya da sorun bilgisi ("İstatistik dosyası okunamadı"); kaynak yorumu (`quick.rs:425`) "Fails loudly when the local statistics store cannot be opened instead of reporting silent zeros" der.
- **Gerçek:** `get_statistics_at` `store.load_statistics().value` kullanır (`quick.rs:430`), `issue` atılır: `Ok(task_count=0, history=0)`. Ekran "Kayıtlı işlem bulunmuyor." der; kullanıcı geçmişinin silindiğini sanır.
- **Etiket:** YENİ (kaynak yorumuyla çelişir).

### P18-B4 · Orta · Bozuk defter her temizlikte İngilizce "existing statistics are corrupt" notu üretir; onarım yolu yok
- **Yeniden üretme:** `-- --ignored bug_p18_b4`. `record_stats_or_issue` → `issues = ["İstatistik kaydı yapılamadı: existing statistics are corrupt"]`.
- **Beklenen:** Türkçe, ne olduğunu ve ne yapılacağını söyleyen metin (dosya yolu, "Geçmişi sıfırla"); çözüm eylemi.
- **Gerçek:** karışık dil; her temizlikte yinelenir; B7 yüzünden kullanıcının uygulamadan düzeltme yolu yok (dosyayı Finder'da gizli klasörde elle silmek gerekir). Her kategori için ayrıca bir satır eklenir.
- **Etiket:** genel "mesajlar İngilizce" teması önceki turda biliniyordu; bu mesaj ve onarımsızlık YENİ.

### P18-B5 · Orta · Bozuk/aralık dışı `preferences.toml` iken temizlik başarılı görünür, istatistik sessizce yazılmaz, rapor boş
- **Yeniden üretme:** `-- --ignored bug_p18_b5`. `preferences.toml` = `quick_clean_age_days = ` (kesik) → `record_stats_or_issue` → `issues` boş, `statistics.toml` yok.
- **Beklenen:** rapora "İstatistik kaydedilemedi: ayar dosyası okunamıyor" notu.
- **Gerçek:** `record_batch` `preferences.issue.is_some()` iken `Ok(())` döner (`persistence.rs:297-299`); kayıt (fail-closed, `e2e_durability.rs:189` ile uyumlu) düşer ama kullanıcı haber almaz. Defter sonradan eksik kalır.
- **Etiket:** YENİ (fail-closed bilinçli; sessizliği yeni).

### P18-B6 · Orta · Tek Hızlı Temizlik tıklaması seçili her kategori için ayrı "işlem" sayar
- **Yeniden üretme:** `-- --ignored bug_p18_b6`. Önbellek + Günlük + Geliştirme dosyaları; `perform_quick_clean_at(["Caches","Logs","Development"], Trash)` → `task_count = 3`, 3 günlük satırı aynı saniyede (`[("Geliştirme", t), ("Günlük", t), ("Önbellek", t)]`).
- **Beklenen:** "bir temizlik = bir işlem" (`afdab0b`'nin amacı; görev 4).
- **Gerçek:** `quick.rs:406-415` her `StatsCategory` için ayrı `record_stats_or_issue` çağırır; her çağrı `operations += 1`. Dosya başına sayım düzeldi, kategori başına kaldı. Arayüzün varsayılan seçimi (Önbellek+Günlük+Geliştirme) her tıkta 3 işlem yazar; "Tamamlanan işlem" KPI'sı ve günlük şişer. Tek kategorili temizlik (`s04_quick_clean_with_one_category_is_one_operation`) doğru: 1 işlem.
- **Etiket:** YENİ (önceki düzeltmenin kalanı). Doğrulanmadı: aynı mantık Tarayıcı temizliğinde tek `StatsCategory::Browser` yazdığı için orada tek işlem çıkar (`browser.rs:154-175` kod okuması; çalıştırılmadı).

### P18-B7 · Orta · Kayıtlı istatistikleri silme/sıfırlama yolu yok
- **Yeniden üretme:** `-- --ignored bug_p18_b7` (`src/main.rs:32-70` komut listesinde `get_statistics` dışında istatistik komutu yok); arayüzde de düğme yok.
- **Beklenen:** gizlilik tercihi kapatıldığında ya da kullanıcı isterse geçmişi silebilmek (AGENTS: "Respect the current local-statistics privacy choice").
- **Gerçek:** opt-out yalnız yeni kaydı durdurur; mevcut defter diskte kalır ve ekranda görünür (`s05_opt_out_writes_no_statistics_keeps_old_data_…`). B4/B3'te bozuk defteri onarmanın tek yolu elle dosya silmektir.
- **Etiket:** YENİ · Kapsam içi.

### P18-B8 · Düşük · `large_app_bytes` ve `clutter_minimum_age_days` kaydediliyor ama hiçbir yerde okunmuyor
- **Yeniden üretme:** `-- --ignored bug_p18_b8`. (a) `src/` taraması (egui `views/`, `app.rs`, `persistence.rs`, `prefs.rs` hariç): iki alan için okuyucu yok. (b) `clutter_minimum_age_days = 3650` iken Derin Analiz 40 günlük `~/Downloads/old.dmg`'yi önerir; indirme eşiği sabit `DOWNLOADS_MIN_AGE` = 30 gün (`quick.rs:20,216`).
- **Beklenen:** ya tercih etkili ya da alan kaldırılmış.
- **Gerçek:** Ayarlar'da girdileri olmadığı için kullanıcı yanılmaz (hidden); dosyada ve DTO'da gereksiz yük taşır. `clutter_minimum_bytes` (önceki turun ölü eşiği) artık canlı (`tests/deep_scan.rs`).
- **Etiket:** YENİ.

### P18-B9 · Düşük · Günlük satırı silme biçimini taşımıyor
- **Yeniden üretme:** `-- --ignored bug_p18_b9`. Defterde `disposal = "SecureDelete"` saklanır; `StatsDto.history` JSON'unda `disposal` yok (`HistoryItemDto`: operation, category, bytes, timestamp).
- **Beklenen:** kalıcı silme Çöp'e taşımadan günlükte ayırt edilebilir; her satır "BAŞARILI" yazar.
- **Etiket:** YENİ.

### P18-B10 · Düşük · Aralık dışı kayıt hatası İngilizce ve alanı adlandırmıyor
- **Yeniden üretme:** `-- --ignored bug_p18_b10`; `disk_warning_percent = 10` → `"preference threshold is out of range"` (`persistence.rs:73`).
- **Gerçek:** arayüz kelepçelediği için yalnız doğrudan IPC ile görülür. Tauri'nin yük çözme hatası (`invalid args …`) taklit edilmedi, Doğrulanmadı.
- **Etiket:** genel İngilizce mesaj teması önceki turda biliniyordu; bu örnek YENİ.

### P18-B11 · Düşük · Kilitsiz okuma, atomik rename ile yarışınca geçici hatayla varsayılana düşer
- **Yeniden üretme:** `-- --ignored bug_p18_b11` (olasılıklı; 3 koşuda da kırmızı). Bir iş parçacığı 300 kez `save_preferences_at`, öteki sıkı döngüde `load_preferences`: "53408 okuma, 20 başarısız" ve "44871 okuma, 27 başarısız", örnek `Ayar dosyası açılamadı: state file changed while opening`.
- **Beklenen:** geçerli iki dosya arasında hiçbir okuma hata/varsayılan görmez (yeniden dene).
- **Gerçek:** `read_text` `symlink_metadata` ile `open` arasında dev/ino değişirse hata döner (`persistence.rs:349-368`); `load_preferences`/`load_statistics` kilitsiz. Etkisi: aynı anda iki IPC komutu varsa `get_statistics` sıfır, `get_preferences` varsayılan, `resolve_mode` `Trash`, `quick_clean_age` 7 gün görebilir. `record_batch` okumaları kilit içinde olduğu için etkilenmez. Uygulamada tetikleyici nadir (tek kullanıcı, ardışık komutlar).
- **Etiket:** YENİ.

### P18-B12 · Düşük · İki süreç `.state.lock`'u ilk kez aynı anda oluşturursa biri `ENOENT` ile düşer
- **Yeniden üretme:** `-- --ignored bug_p18_b12`; ya da `scratchpad/p18/multiproc.sh` (PRE=none/dirs: turların çoğunda 3 sürecin 1–2'si "tur 0: NotFound", son koşuda 8 turun 3'ü; PRE=lock/stats: 8/8 turda 0 hata). Saf işletim sistemi kanıtı `ocreat_race.py`: 3 süreç aynı yeni adı `openat(O_CREAT)` ile açınca 600 denemenin 325'i `ENOENT` (APFS).
- **Beklenen:** ilk yazımda yarış olsa da bir tur yeniden deneme; kilit dosyası `for_home`'da oluşturulsun.
- **Gerçek:** `with_transaction` `.state.lock`'u `O_CREAT` ile açar (`persistence.rs:335`), hata `?` ile yayılır; temizlik raporuna "İstatistik kaydı yapılamadı: No such file or directory" düşer. Aynı süreçteki iş parçacıkları `STATISTICS_LOCK` ile sıralandığı için etkilenmez; yalnız aynı anda iki MacCare örneği ilk kez yazarsa görülür (Tauri tek örnek zorlaması `Cargo.toml`'da yok).
- **Etiket:** YENİ.

### P18-B13 · Orta · Ayarlar: geçersiz sayı sessizce kelepçelenir, "başarıyla kaydedildi" denir, kutu eski değeri göstermeye devam eder
- **Yeniden üretme (taslak + sarmalayıcı):** `node scratchpad/p18/ui_settings.cjs`; Ayarlar → "Hızlı Temizlik yaşı" kutusuna değer yaz → "Ayarları Kaydet". Sonuçlar:

| Girilen | Gönderilen | Kutu sonra | Bant |
|---|---|---|---|
| `0` | 1 | `0` | Ayarlar başarıyla kaydedildi. |
| `-5` | 1 | `-5` | aynı |
| `3651` / `99999` | 3650 | `3651` / `99999` | aynı |
| boş | 7 (önceki kayıtlı) | boş | aynı |
| `1e3` | **1** | `1e3` | aynı |
| `2.9` | 2 | `2.9` | aynı |
| büyük dosya MB `0` | 1 MiB | `0` | aynı |
| büyük dosya MB `10241` / `99999` | 10 GiB | `10241` / `99999` | aynı |
| büyük dosya MB `1e3` | **1 MiB** | `1e3` | aynı |

- **Beklenen:** aralık dışı değer reddedilir (alan altında "1–3650 gün arası girin"); kaydedilen değer kutuda görünür.
- **Gerçek:** `parseBoundedInt` kelepçeler ve `parseInt` kullanır (`ui/app.js:4538-4546, 4593-4597`); `1e3` → 1 gün (en agresif eşik) olarak kaydedilir; kutu güncellenmez (`app.js:4572-4579`). Arka uç doğrulaması hiç devreye girmez. `input min/max` öznitelikleri var ama kutular `<form>` içinde olmadığı için tarayıcı doğrulaması çalışmaz.
- **Görüntü:** `s7-d-invalid-1080.png` (son durum: başarı bandı, kutu değeri).
- **Etiket:** YENİ.

### P18-B14 · Orta · İstatistikler: açılışta arka uç hatası "yükleniyor…" durumunda takılı bırakır
- **Yeniden üretme:** `node scratchpad/p18/ui_stats2.cjs` bölüm D (sarmalayıcı `get_statistics` hata fırlatır). İstatistikler ekranı: "0,0 GB", "0 İşlem", kırılım "Kayıtlı veri aranıyor…", günlük "Geçmiş kayıtlar yükleniyor…"; Genel Bakış KPI'sı "—". Hata hiçbir yerde gösterilmez; yalnız Yenile'ye basılırsa ham "İstatistik deposu açılamadı: Permission denied (os error 13)" bandı çıkar.
- **Beklenen:** hata durumunda ekranda "Yüklenemedi: …" ve Tekrar dene.
- **Gerçek:** `fetchStatisticsDetailed` yalnız `triggerBtn` varsa hatayı bildirir (`ui/app.js:4352-4354`); başlangıç işaretlemesi (`ui/index.html:2499, 2519`) kalıcı "yükleniyor" olur. Görüntü: `s4-d-error-boot-1080.png`.
- **Etiket:** YENİ.

### P18-B15 · Düşük · Günlük 15 satırla sınırlı; daha eski kayıtlara erişim yok
- **Kanıt:** 10 000 satırlık defterde tablo 15 satır (`ui/app.js:4306`), sayfalama/"daha fazla"/dışa aktarma yok (`ui_stats2.cjs` B). Kategori/tarih çipleri de yalnız ilk 15 eşleşmeyi gösterir. `s4-b-10k-1080.png`.
- **Etiket:** YENİ (önceki tur "dışa aktarma yok" demişti: kısmen bilinen).

### P18-B16 · Düşük · İstatistikler ekranı, kayıt kapalıyken bunu söylemez
- **Kanıt:** `keepLocalStatistics = false` ile İstatistikler ekran metni ("Tamamlanan işlem 5"…) hiçbir "yeni temizlikler kaydedilmiyor" notu içermez; yalnız Genel Bakış KPI3 "Kapalı" der (`ui/app.js:1443-1447`). `s5-e-optout-with-data-1080.png`.
- **Etiket:** YENİ.

### P18-B17 · Düşük · Tercihler yüklenemezse Ayarlar kutuları gerçek varsayılanı değil HTML varsayılanını gösterir
- **Kanıt:** `ui_settings.cjs` bölüm H: "Hızlı Temizlik yaşı" `30` (`ui/index.html:2602`), gerçek varsayılan 7 (`persistence.rs:45`) ve arka uç depo açılamazsa `quick_clean_age` 7 kullanır (`quick.rs:181`). Kaydet kapalı ve uyarı bandı doğru; yalnız görünen sayı yanlış. `s7-h-load-failed-1080.png`.
- **Etiket:** YENİ.

## 4. Testle ONAYLANAN davranışlar

- Tüm 12 tercih alanı gidiş-dönüşte birebir; eski dosya (iki anahtarlı), BOM, CRLF, bilinmeyen anahtar, boş dosya sorunsuz okunur (`s01_*`, `s03_corrupt_preferences_variants_…`).
- Aralık sınırları arka uçta kesin: 1/3650 gün, 1 bayt–10 GiB, 0–1 GiB, 0–512 GiB, 50–99; reddedilen kayıt dosyayı ve depo klasörünü değiştirmez (`s02_*`).
- Bozuk ayar dosyası → istatistik yazımı kapalı (fail-closed); bozuk defter üzerine yazılmaz; hiçbir bozuk biçimde panik yok (`s03_*`).
- Atomik yazma: başarısız yazım eski baytları korur, geçici dosya bırakmaz; 20 ardışık yazımdan sonra kalıntı yok (`s03_failed_write_…`, `s03_successful_writes_…`).
- Gizlilik: opt-out iken defter baytı değişmez, dosya oluşmaz, temizlik raporu hatasız (`s05_*`).
- Silme biçimi: kayıtlı varsayılan yalnız `mode` gelmezse uygulanır, açık biçim kazanır, bozuk/bilinmeyen değer geri alınabilir `Trash`'a düşer; arayüz menüde varsayılanı seçili sunar ve menüdeki biçimi gönderir (`s06_*`, `ui_disposal.cjs`).
- Eşzamanlılık: 8 iş parçacığı + tercih yazımı kayıpsız; kilit dosyası varken 3 süreç kayıpsız (flock çalışır) (`s09_eight_threads_…`, `s09_three_processes_…`).
- Depo güvenliği: sembolik bağlantılı dosya/klasör reddi (mutlak ve asılı bağlantı dahil), göreli/`..`/sembolik ev reddi, ev dışına yazmama (`s09_symlinked_*`, `s10_*`).
- Arayüz: 30 gün sınırı, kategori çipleri ve kırılım doğru; 10 000 satırda ekran 21–52 ms; Kaydet düğmesi durum makinesi ve çift tık koruması çalışır; tercihler yüklenemezse Kaydet kapalı (üzerine yazma koruması).

## 5. Öneriler

| ID | Fayda | Efor | Dosyalar | İlgili hatalar |
|---|---|---|---|---|
| P18-G1 | `get_preferences`/`get_statistics` bozulmayı iletsin (`issue: Option<String>` alanı ya da `Err`); Ayarlar/İstatistikler'de uyarı bandı; Kaydet öncesi bozuk dosyayı `preferences.toml.bozuk-<tarih>` olarak yedekle; bozuk ayar varken `record_stats_or_issue` rapora Türkçe not düşsün | M | `src/persistence.rs`, `src/tauri_commands/prefs.rs`, `src/tauri_commands/quick.rs`, `src/tauri_commands/mod.rs`, `ui/app.js` | B1, B2, B3, B5 |
| P18-G2 | Çok kategorili temizlikte tek işlem: `record_disposed_batches(kind, disposal, &[(StatsCategory, &[u64])])` tek `with_transaction` ve `operations += 1` | S | `src/persistence.rs`, `src/tauri_commands/quick.rs` | B6 |
| P18-G3 | `clear_statistics` komutu (onaylı, yalnız yerel) + Ayarlar'da "Geçmişi sil"; bozuk defter için "Sıfırla" eylemi; İstatistikler'de kayıt kapalıyken bilgi notu | M | `src/main.rs`, `src/tauri_commands/quick.rs`, `ui/index.html`, `ui/app.js` | B7, B4, B16 |
| P18-G4 | Ayarlar sayı alanları: kelepçeleme yerine reddet ("1–3650 arası bir gün sayısı girin"), `Number()` ile bilimsel/ondalık girişi yakala, kaydedilen değeri kutuya geri yaz | S | `ui/app.js`, `ui/index.html` | B13 |
| P18-G5 | İstatistikler'de açılış hatası için "Yüklenemedi: …" + Tekrar dene; "yükleniyor" durumunu hata/başarıda temizle | S | `ui/app.js` | B14 |
| P18-G6 | Ölü alanları kaldır ya da bağla (`large_app_bytes` → Uygulamalar'da "büyük uygulama" etiketi; `clutter_minimum_age_days` → indirme eşiği) ve Ayarlar'a girdi ekle; ya da `Preferences`/DTO'dan çıkar | S | `src/persistence.rs`, `src/tauri_commands/prefs.rs`, `src/tauri_commands/quick.rs` | B8 |
| P18-G7 | `read_text`: dev/ino farkında bir kez yeniden dene; `.state.lock` oluşturmada `ENOENT` için yeniden dene (ya da `for_home`'da oluştur) | S | `src/persistence.rs` | B11, B12 |
| P18-G8 | `HistoryItemDto`'ya `disposal` ekle ve satırda "Kalıcı silindi"/"Çöp'e taşındı" göster; günlükte "daha fazla göster" ya da CSV dışa aktarma | M | `src/tauri_commands/quick.rs`, `ui/app.js` | B9, B15 |
| P18-G9 | Kayıt/doğrulama hataları için tek bir Türkçe hata sözlüğü (`preference threshold…`, `existing statistics are corrupt`, OS hataları) | S | `src/persistence.rs`, `src/tauri_commands/mod.rs` | B4, B10 |

Hiçbir öneri AGENTS.md güvenlik kuralını değiştirmeyi gerektirmez (G3'ün silme komutu yalnız `Application Support/MacCare` içindeki kendi dosyasına dokunur).

## 6. Engellenen / yapılamayan

- Gerçek Tauri penceresi: yok. Arayüz sonuçları taslak + sarmalayıcı IPC ile; Tauri'nin `invalid args` hata biçimi, gerçek `localStorage` yerine WKWebView depolaması ve gerçek `~/Library` (0700) ölçülmedi.
- Süreler hata ayıklama derlemesinde ölçüldü (10 000 satır: 638 ms okuma, 625 ms ekleme); release süreleri ölçülmedi (derleme `target/` kilidini uzun süre tutacaktı). Göreli karşılaştırma için sayılar kullanılmalı, mutlak olarak değil.
- Güç kesintisi/çökme anında dizin `fsync`: kodda yalnız dosya `sync_all` var, dizin yok (`persistence.rs:392-394`); sınanamadı, Doğrulanmadı.
- Farklı aygıt (bağlama noktası) üzerindeki depo: tempdir tek aygıt; `before.dev() != device` dalı sınanamadı.
- Stale `.statistics.toml.<pid>-<n>` geçici adı çakışması (PID yeniden kullanımı): ad tahmini için süreç sayacı gerekir; yalnız yetim dosyanın hiçbir şeyi bozmadığı ve süpürülmediği gözlendi.
- Tarayıcı temizliği/Disk Haritası/yardımcı yolundaki istatistik kaydı bu persona kapsamında çalıştırılmadı (yalnız Hızlı Temizlik yolu `perform_quick_clean_at` ile).
- Uygulama kaldırma ve diğer taklit edilmeyen komutlara dokunulmadı.

## 7. En önemli 3 şey

1. **P18-B6 / P18-B3 / P18-B5 (istatistik güvenilirliği):** tek Hızlı Temizlik tıklaması 3 "işlem" yazıyor; bozuk defter ekranda "0 kayıt" gibi, bozuk ayar dosyası ise temizlik raporunda hiç belirtilmeden kayıt düşmesi olarak görünüyor — kullanıcı sayılara güvenemez.
2. **P18-B1 + P18-B7 (gizlilik):** bozuk/aralık dışı ayar dosyası Ayarlar'da varsayılan gösteriliyor ve sonraki Kaydet kayıtlı opt-out'u sessizce geri alıyor; kayıtlı geçmişi silen hiçbir yol yok.
3. **P18-B13 + P18-B14 (Ayarlar/İstatistikler arayüzü):** geçersiz sayı ("0", "99999", "1e3" → 1 gün) sessizce kelepçelenip "başarıyla kaydedildi" deniyor ve kutu eski değeri gösteriyor; istatistik yüklenemezse ekran sonsuza dek "yükleniyor…" kalıyor.
