# MacCare Veri Doğruluk Denetimi — Backend Raporu (Denetçici-1)

Tarih: 2026-10-14
Kapsam: `src/tauri_commands/` + `src/system_metrics.rs` + tarayıcı motorlarının döndürdüğü sayıların bu makinedeki gerçeklerle uyuşması.
Kalıcı test: `tests/vere-data-accuracy.rs` (22 test: 20 aktif GREEN, 2 `#[ignore]` = BULGU hedef testleri RED kanıtlı).
Yöntem: geçici dizin fixture'ları + salt-okunur makine referansları (`sysctl`, `df`, `du`, `ioreg`, `find/stat`) + bağımsız `sysinfo` örneklemesi. Hiçbir gerçek kullanıcı dosyası değiştirilmedi; `src/` altında tek satır değişiklik yapılmadı.

Makine: `Mac16,12`, Apple M4, 16 GiB RAM (`hw.memsize=17179869184`), tek 256 GB APFS kapsayıcısı (kök birimi 239.362.496 KB = 228,27 GiB), macOS TCC etkisi altında `~/.Trash`.

## Özet hüküm tablosu

| # | Kalem | Beklenen (makine gerçeği) | Ölçülen (komut/DTO) | Sapma | Hüküm |
|---|-------|---------------------------|----------------------|-------|-------|
| 1a | RAM toplam | 16,0000 GiB (`hw.memsize`) | 16,0000 GiB | %0,00 | UYUM |
| 1b | RAM kullanılan | bağımsız sysinfo zarfı [4,1540–4,1813] GiB | 4,1673 GiB | zarf içinde (<%2) | UYUM |
| 1c | CPU yüzdesi | [0, 100], iki örnekleme | 18,5584 (aralıkta) | — | UYUM (kod incelemesiyle iki örnekleme doğrulandı) |
| 1d | Disk toplam | 228,2739 GiB (`df -k /`) | 456,5736 GiB | **+228,2998 GiB (%+100,01)** | **UYUSUZLUK — BULGU-2** |
| 1e | Disk kullanılan | 212,9457 GiB (df kök: kullanılan blok) | 425,4628 GiB | +%99,80 | **UYUSUZLUK — BULGU-2 (kapsamı)** |
| 1f | Disk kullanım oranı | %93,35 | %93,19 | −0,16 puan | Tesadüfi yakın (aşağıda açıklandı) |
| 2a | Çöp bayt damgası (fixture) | 333 + 4.096 + 1.048.576 = 1.053.005 B | 1.053.005 B | 0 B | UYUM |
| 2b | Sembolik bağlantı hariçtir | 5.000.000 B'luk hedef sayılmamalı | sayılmadı | — | UYUM |
| 2c | Gerçek `~/.Trash` vs `du -sk` | karşilaştırma | test atladı (TCC) | — | ORTAMSAL ATLAYIŞ (ürün notu) |
| 3a | Pil parse (sentetik dict kök) | sağlık 94, seviye 72, 29,85 °C | 94 / 72 / 29,85 | birebir | UYUM (matematik) |
| 3b | Pil parse (gerçek `ioreg -a`) | Some(değerler) | **None** | — | **UYUSUZLUK — BULGU-1** |
| 3c | Pil sağlığı formülü | gerçek sağlık ≈ %86,0 (3983/4629) | **%2** (100×100/4629) | −84 puan | **UYUSUZLUK — BULGU-3** |
| 3d | Pil seviyesi | 3466×100/3983 = %87 | %87 (formül doğru çalışır) | birebir | UYUM (BULGU-1 düzelirse) |
| 4a | `hw.model` | Mac16,12 | Mac16,12 | birebir | UYUM |
| 4b | İşlemci | Apple M4 (`machdep.cpu.brand_string`) | Apple M4 | birebir | UYUM |
| 4c | `hw.memsize` | 17.179.869.184 B | 17.179.869.184 B | 0 B (0 tolerans) | UYUM |
| 5a | Hızlı tarama toplamı | 1.500+4.103+777+1.000.000 = 1.006.380 B | 1.006.380 B | 0 B | UYUM |
| 5b | Kategori açılımı | Caches 5.603 (2), Logs 777 (1), Development 1.000.000 (1) | aynı | 0 B | UYUM |
| 5c | 7 günlük yaş eşiği | 8/9/30/10 günlükler sayılır; 0 ve 1 günlükler sayılmaz | aynen böyle | — | UYUM |
| 6a | İstatistik gidiş-dönüş | 3 işlem; 3.758.109.241 B kayıpsız | 3 işlem; bayt birebir | 0 B | UYUM |
| 6b | GB dönüşümü | bayt/1024³ (=3,4999… GiB) | aynı ifade | <1e-9 | UYUM |
| 7 | Türkçe başlıklar JSON'da | ham UTF-8 (`"Hızlı Temizlik"`, `"Önbellek"`), `\u` kaçışı yok | aynen | — | UYUM |

RED gözlemi: uygulama zaten mevcut olduğundan aktif testler ilk çalıştırmada GREEN oldu; BULGU testleri `--ignored` ile çalıştırıldığında bilinçli RED kanıtı üretiyor:
`battery_parser_should_accept_real_ioreg_array_root` → "gerçek çıktı çözülmeli" (None);
`system_metrics_disk_total_matches_root_volume` → "ölçülen 456.5736, beklenen 228.2739, sapma 228.2998 > sınır 11.4137 ( %5 )".

## Bulguler

### BULGU-1 — `get_battery` gerçek makinede hiç veri döndürmüyor (Kritik)

- **Kaynak:** `src/system_metrics.rs:111-147` (`parse_battery_plist` → `value.as_dictionary()?`), komut: `src/tauri_commands/system.rs:129-132`.
- **Gözlem:** `ioreg -r -c AppleSmartBattery -a` çıktısının kökü `<plist><array><dict>…</dict></array>` biçimindedir (bu makinede 1 elemanlı dizi; python `plistlib` ile doğrulandı). `parse_battery_plist` yalnız dict kökü kabul ettiğinden `read_battery()` her zaman `None` döner; `get_battery` boş DTO gönderir, ekran "Desteklenmiyor" gösterir.
- **Neden mevcut testler yakalayamadı:** `tests/parity_system.rs:8-26` ve `tests/task4.rs` fixture'ları sentetik **dict köklü** plist kullanıyor; gerçek çıktı hiçbir testte beslenmemiş.
- **Düzeltme önerisi:** kök değer dizi ise ilk dict'e in (`value.as_array()?.first()?.as_dictionary()?` — boş pil dizisi → None korunmalı).
- **Test kilitleri:** `battery_parser_currently_rejects_real_array_root_documented_finding` (gözlem kiliti), `battery_parser_should_accept_real_ioreg_array_root` (`#[ignore]` hedef test).

### BULGU-2 — `get_system_metrics` disk toplamı/kullanılanı APFS birimlerini çokluyor (Kritik)

- **Kaynak:** `src/tauri_commands/quick.rs:109-120` (`Disks::new_with_refreshed_list` üzerinde `total_space`/`available_space` toplamı). Aynı mantık egui tarafında da var: `src/system_metrics.rs:69-80` (`metrics_from_samples` disk katlaması).
- **Gözlem:** sysinfo'nun disk listesi bu makinede aynı APFS kapsayıcısını paylaşan iki birimi ayrı satır olarak veriyor (`/` ve `/System/Volumes/Data`; her biri 239.362.496 KB "total"; artı küçük dış birim ~27 MB). Komut hepsini topluyor: 456,5736 GiB. Fiziksel gerçek (`df -k /`): 228,2739 GiB → **+%100,01 (2,0 kat)**. Kullanılan taraf da aynı oranda şişkin (425,46 vs 212,95 GiB, +%99,80); boş alan 31,11 vs 15,19 GiB (+%104,9).
- **Yanıltıcı tesadüf:** kullanım *oranı* (425,46/456,57 = %93,19) gerçek orana (%93,35) çok yakın çıkar, çünkü çoklanan birimler aynı boş alanı paylaşır. Yani yüzdesel gösterge sağlam görünürken mutlak GB değerleri iki katıdır.
- **Düzeltme önerisi:** toplam yerine tek bir birim seç (macOS'ta `/` ile `statfs`/`f_bsize×f_blocks` ya da sysinfo listesinde mount point'i `/` veya `/System/Volumes/Data` olan tek girdi; diğerlerini atla). Eggu yolundaki `metrics_from_samples` de aynı çoklamayı içeriyor; düzeltme iki çağrı yoluna da inmelidir.
- **Test kilidi:** `system_metrics_disk_total_matches_root_volume` (`#[ignore]` hedef; df kök birimiyle %5).
- **Not:** Görev tanımındaki "%1 toleranslı disk karşılaştırması" komutun kendi mantığıyla (tüm birimlerin toplamı) bağımsız örneklemeye karşı yürütüldü ve UYUM çıktı (0,00 sapma) — sorun tutarlılık değil, toplama mantığının kendisi.

### BULGU-3 — Pil sağlığı formülü bu donanımda yanlış ölçek kullanıyor (Yüksek)

- **Kaynak:** `src/system_metrics.rs:117-120`: `health = MaxCapacity × 100 / DesignCapacity`.
- **Gözlem:** Bu makinede (M4, macOS) `MaxCapacity = 100` (yüzde ölçekli gelir), `DesignCapacity = 4629` (mAh), `AppleRawMaxCapacity = 3983` (mAh), `NominalChargeCapacity = 4110`. Formül %2 üretir; gerçek sağlık `AppleRawMaxCapacity/DesignCapacity = %86,0` (alternatif `NominalChargeCapacity` bazlı %88,8). BULGU-1 düzeltilirse ekran %2 gösterecek — körlüğü BULGU-1 şimdilik maskeliyor.
- **Düzeltme önerisi:** `MaxCapacity > 100` iken mevcut formül; `MaxCapacity <= 100` iken `AppleRawMaxCapacity/DesignCapacity` (ya da doğrudan `AppleRawMaxCapacity`'yi maksimum kapasite olarak kullan).
- **Test kilidi:** `battery_parser_math_cross_checked_with_real_ioreg_values` her iki değeri de yazdırır ve formülün birebir uygulandığını doğrular (davranış kilitliği).

### Ortamsal not — `~/.Trash` TCC korumalı (Bilgi)

- Bu makinede `~/.Trash` mevcut (`drwx------`) ama terminal/aplikasyon Tam Disk Erişimi olmadan okunamıyor: `du -sk ~/.Trash` → "Operation not permitted". `get_trash_size` bu makinede `Err(".Trash açılamadı")` döndürür. Kod hatası değil; ancak ürün açısından FDA izni olmayan makinelerde Çöp kartı hata gösterir — FRONTEND'in bu hatayı nazikçe sunması gerektiği not edilmeli. Test, `PermissionDenied` geldiğinde bilinçli atlar (`trash_size_matches_real_machine_references`). Bu nedenle gerçek-`du` karşılaştırması bu makinede çalışmadı; bayt damgası doğruluğu fixture testleriyle (2a/2b) kanıtlandı. `du` yöntemi, izinli makinede %1 tolerans + dosya başına 4 KiB blok yuvarlaması payıyla testte hazır bekliyor.

### Gözlem — Quick Scan kategori anahtarları İngilizce (Bilgi, hüküm yok)

- `QuickScanResultDto.categories[].category` makine anahtarı gönderir: `"Caches"`, `"Logs"`, `"Development"` (`quick.rs:149-155`). Türkçe başlıklar istatistik/operasyon tarafında (`persistence.rs:89-128`) eksiksiz. Ön uç Türkçe etiketi kendi eşlemesinden alıyorsa sorun yok; DTO'nun sabit anahtar sözleşmesi testle kilitlendi (`quick_scan_dto_uses_camel_case_field_names`).

## Kalem detayları ve kod kaynak referansları

1. **get_system_metrics** — `src/tauri_commands/quick.rs:92-131`.
   - İki örnekleme: `refresh_cpu_all()` (satır 95) → `sleep(200ms)` (satır 96; `system_metrics.rs:40`'taki egui yolu `MINIMUM_CPU_UPDATE_INTERVAL.max(200ms)` kullanır) → `refresh_cpu_all()` (satır 97). sysinfo 0.39'da CPU kullanımı ancak ikinci örneklemeden sonra anlamlıdır; düzen doğru.
   - RAM kullanılan = toplam − kullanılabilir (satır 103); GB sabiti 1024³ (satır 105) — istatistik komutuyla tutarlı.
   - Ölçüm: cpu 18,5584; ram_toplam 16,0000 (= `hw.memsize`, %0 sapma); ram_kullanılan 4,1673 GiB, bağımsız zarf [4,1540; 4,1813] GiB. Not: macOS kullanılabilir belleği dinamiktir; ilk denemede 250 ms'lik iki örnek arasında 0,58 GiB oynadığı görüldü — test bu yüzden komut öncesi/sonrası örneklem zarfı +%2/−%2 ile karşılaştırır.
2. **get_trash_size / trash_probe** — `src/tauri_commands/system.rs:70-72,119-122`; `src/scanner/trash_probe.rs:10-50`.
   - Fixture: 333 + 4.096 + 1.048.576 B (iç içe dizin dahil) = 1.053.005 B birebir; 5.000.000 B'luk sembolik bağlantı sayılmadı (`symlink_metadata` + `is_symlink` atlaması, satır 40); boş Çöp 0 B; eksik Çöp `NotFound` (".Trash yok"). Parity'deki mevcut test (`tests/parity_commands.rs:248-254`, tek dosya 333 B) gözden geçirildi; kapsam eksik görüldü ve bu dosyada iç içe+symlink senaryolarıyla genişletildi.
3. **get_battery** — yukarıdaki BULGU-1/3. Sentetik fixture matematik: sağlık 4890×100/5154=94, seviye 3612×100/4980=72, sıcaklık 3030 → 29,85 °C (Kelvin×10 dönüşümü, `system_metrics.rs:128-130`). Gerçek çıktı değerleri: cycle=292, design=4629, max=100, raw_current=3466, raw_max=3983, temp=3047 (31,55 °C).
4. **get_system_info** — `src/system_metrics.rs:157-164` (`sysctlbyname` üzerinden). Üç alan da `sysctl -n` çıktısıyla birebir (model Mac16,12; işlemci Apple M4 — `machdep.cpu.brand_string`; bellek 17.179.869.184 B, 0 tolerans). Bu makinede `hw.perflevel0.description` OID'i yok ("unknown oid"); fallback dalı dallanma testiyle korunuyor.
5. **start_quick_scan** — `src/tauri_commands/quick.rs:134-187`; eşik sabiti satır 139 (`7 × 24 × 60 × 60` sn), motor: `src/scanner/mod.rs:105-255` (yaş filtresi satır 220-224: `now − modified ≥ minimum_age`). Geçici HOME'da 4 eski dosya (8/9/30/10 gün) tam baytıyla sayıldı; 0 ve 1 günlük dosyalar sayılmadı; `categories[].total_bytes` toplamı `total_bytes`'a eşit.
6. **get_statistics** — `src/tauri_commands/quick.rs:268-291`; kayıt yolu `src/persistence.rs:248-303` (`record_batch`: flock + atomik yazma), yükleme `persistence.rs:210-228`. Üç kayıt (3 GiB+512, 512 MiB, 12.345 B; kategoriler Önbellek/Fotoğraf/Uygulama) kayıpsız geri geldi; `cleaned_gigabytes = logical_bytes / 1024³` birebir; işlem/kategori başlıkları sabit Türkçe sözlükle eşleşti.
7. **Türkçe başlıklar serde JSON** — `quick.rs:67-80` (DTO), `persistence.rs:89-128` (başlıklar). `serde_json::to_string` çıktısı `"Hızlı Temizlik"` / `"Önbellek"` ham UTF-8 içerir, `\u` kaçışı yok; gidiş-dönüş kayıpsız.

## Kapı sonuçları (2026-10-14)

| Kapı | Sonuç | Not |
|------|-------|------|
| `rtk cargo test --test vere-data-accuracy` | GREEN | 20 geçti + 2 `#[ignore]` (bilinçli BULGU hedefleri) |
| `rtk cargo test` (tam set) | GREEN | 430 geçti, 2 ignore, 20 suite |
| `rustfmt --check` (yalnız bu dosyanın testi) | CLEAN | `tests/vere-data-accuracy.rs` biçim temiz |
| `rtk cargo fmt --check` (repo) | RED (önceden var) | Diff'ler `src/tauri_commands/folders.rs`:149 ve :415'te — diğer ajanların işlenmemiş çalışması, denetim kapsamı dışında (`src/` dokunulmadı) |
| `rtk cargo clippy --all-targets -- -D warnings` (bu dosya) | CLEAN | `vere-data-accuracy.rs` için sıfır bulgu |
| `rtk cargo clippy --all-targets -- -D warnings` (repo) | RED (önceden var) | Bulgular `src/tauri_commands/folders.rs` (`unnecessary_mut_passed`), `src/tauri_commands/apps.rs:154`, `src/tauri_commands/browser.rs:151`, `tests/parity_photos.rs:35` — hepsi işlenmemiş diğer çalışmalardan |
| `rtk git diff --check` | CLEAN | Boşluk hatası yok |

## Test envanteri (`tests/vere-data-accuracy.rs`)

Aktif (20): `system_metrics_match_independent_sysinfo_samples`, `trash_size_counts_regular_files_only_and_exact_bytes`, `trash_size_handles_empty_and_missing_trash`, `trash_size_matches_real_machine_references` (TCC'de atlar), `battery_plist_math_is_exact_on_synthetic_fixture`, `battery_parser_math_cross_checked_with_real_ioreg_values`, `battery_parser_currently_rejects_real_array_root_documented_finding`, `system_info_matches_real_sysctl_values`, `quick_scan_reports_exact_totals_and_applies_seven_day_age_threshold`, `statistics_record_load_round_trip_is_lossless`, `turkish_titles_survive_serde_json_round_trip`, `quick_scan_dto_uses_camel_case_field_names`.
İgnored/RED (2): BULGU-1 ve BULGU-2 hedef testleri — düzeltmeler gelince `#[ignore]` kaldırılmalı ve gözlem-kilit testleri ters çevrilmelidir.

Güvenlik notu: testler yalnızca geçici dizinlere yazar; gerçek makine sorguları salt okunur komutlardır; HOME değişimi kilit altında ve panikte geri yüklenen guard ile yapılır; `src/` değiştirilmedi.
