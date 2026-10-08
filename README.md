# MacCare

MacCare, macOS için Rust ve egui ile yazılmış açık kaynaklı bir bakım uygulamasıdır.
CCleaner macOS uygulamasındaki güvenli iş akışlarını örnek alır; ancak bağımsız, yerel
ve tamamen açık kaynaklıdır.

- Ağ bağlantısı yok, hesap girişi yok, telemetri yok, reklam yok.
- Tarama yalnızca kullanıcı başlattığında çalışır; uygulama açılırken veya ekran
  değiştirirken hiçbir tarama başlamaz.
- Silme yoktur: seçilen öğeler yalnızca onaydan sonra macOS Çöp Sepeti'ne taşınır.

## Ekranlar

| Ekran | Ne yapar |
|---|---|
| Genel Bakış | Güvenli işlem bildirimi ve hızlı araç kartları |
| Hızlı Temizlik | `~/Library/Caches` ve `~/Library/Logs` içinde yaş filtresiyle tarama, inceleme, onaylı Çöp Sepeti taşıması |
| Gereksiz Dosyaları Temizleyin | Seçilen klasörde büyük/eski dosyaları inceleme |
| Tarayıcıyı Temizleyin | Bilgilendirme ekranı; tarayıcı geçmişi ve çerezleri taranmaz |
| Yinelenen Dosyaları Bulun | Seçilen klasörde BLAKE3 ile yinelenen dosya grupları, korunan kopya seçimi |
| Fotoğrafları Analiz Edin | Seçilen klasörde görsel çözünürlük ve tür incelemesi |
| Uygulamaları Kaldırın | Uygulamalar klasöründe `.app` envanteri; yalnızca onaylı bütün paket taşıma |
| Başlangıç Uygulamalarını Yönetin | LaunchAgent/LaunchDaemon envanteri (salt okunur) |
| Sistem İzleme | CPU, bellek ve disk özeti |
| İstatistikler | Yerel başarılı işlem geçmişi |
| Ayarlar | Yaş/eşik değerleri ve yerel istatistik gizliliği |

## Güvenlik modeli

- Dosya erişimi yetenek (capability) tabanlıdır: kök dizin tutamaçları `cap-std` ile
  açılır, sembolik bağlantılar ve paket içi gezinme reddedilir, disk sınırı aşılmaz.
- `.app` paketleri yalnızca yaklaşık boyut tahmini için salt okunur gezilir; tek
  taşıma öğesi paketin tamamıdır. Paket dışındaki destek dosyalarına dokunulmaz.
- Taşıma, kaynak yol yeniden doğrulandıktan sonra aynı disk üzerindeki `.Trash`
  klasörüne `RENAME_EXCL` ile yapılır; mevcut bir Çöp Sepeti öğesi asla ezilmez.
- Başka diskteki kökler v1'de yalnızca analiz edilir; güvenli bir birim başına
  Çöp Sepeti uyarlayıcısı eklenene kadar taşıma yapılmaz.
- Başlangıç ekranı yalnızca `LaunchAgents`/`LaunchDaemons` plist envanteridir. Modern
  Giriş Öğeleri için tam liste iddiası yoktur; tam yönetim Sistem Ayarları > Genel >
  Giriş Öğeleri altındadır.

## Veri ve gizlilik

- Tercihler ve istatistikler yalnızca `~/Library/Application Support/MacCare`
  altında (`preferences.toml`, `statistics.toml`) tutulur; depoya kullanıcı verisi
  yazılmaz.
- Yazmalar aynı dizinde geçici dosya + atomik `rename` ile, `flock` kilidi altında
  yapılır. Okumalar sembolik bağlantıyı izlemeyen (`O_NOFOLLOW`) doğrulanmış dizin
  tutamacı üzerinden çalışır.
- "Yerel istatistikleri sakla" kapalıysa kayıt noktasında — kayıt anında okunan
  güncel tercihle — yeni istatistik yazılmaz.
- Bozuk veya aralık dışı ayar dosyaları kaynağı değiştirmeden güvenli varsayılanlara
  döner.

## Derleme ve çalıştırma

Gereksinimler: macOS, Rust 1.95+ (Cargo). Proje yalnızca yerel kaynak kullanır.

```sh
cargo run          # uygulamayı açar; hiçbir tarama kendiliğinden başlamaz
cargo test         # 124 test (birim + kittest + güvenlik senaryoları)
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

Kısayollar: `⌘1`…`⌘9` ilgili ekranı açar. 650 px altındaki pencere genişliklerinde
kenar çubuğu yerine "Araçlar" menüsü görünür.

## İkonlar

Kenar çubuğu, başlık ve kart ikonları `assets/icons/png` altındaki 96 px PNG'ler
olarak ikiliye gömülür (`include_bytes!`); uygulama çalışma zamanında ağdan veya
disk üzerinden görsel yüklemez. Tek renkli beyaz vuruşlar `src/icons.rs` içinde bir
kez dokuya yüklenir ve çizim anında hedef renge boyanır: varsayılan metin rengi ya da
seçili çip üzerinde beyaz.

Kaynak SVG'ler `assets/icons/svg` altında sürümlenir. PNG'ler geliştirme zamanında
`tools/build-icons.sh` ile üretilir (macOS AppKit tabanlı `tools/svgtopng.swift`).
Bir SVG düzenlendikten sonra:

```sh
tools/build-icons.sh   # assets/icons/svg/*.svg → assets/icons/png/*.png
cargo test             # gömülü varlıkların beyaz/alfa ve 96 px olduğunu doğrular
```

## Lisanslar

Uygulama kodu `MIT OR Apache-2.0` çift lisanslıdır (`LICENSE-MIT`, `LICENSE-APACHE`).

Kullanılan çalışma zamanı bağımlılıkları ve lisansları:

| Crate | Lisans |
|---|---|
| eframe / egui / epaint 0.36.2 | MIT OR Apache-2.0 |
| cap-std 4.0.3 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| blake3 1.8.7 | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception |
| image 0.25.10 | MIT OR Apache-2.0 |
| libc 0.2.190 | MIT OR Apache-2.0 |
| plist 1.10.1 | MIT |
| rfd 0.17.2 | MIT |
| serde 1.0.229 | MIT OR Apache-2.0 |
| sysinfo 0.39.6 | MIT |
| toml 1.1.6 | MIT OR Apache-2.0 |

Geliştirme bağımlılıkları: `egui_kittest` (MIT OR Apache-2.0), `tempfile`
(MIT OR Apache-2.0).

## Kapsam dışı

- Windows'a özel sürücü/yazılım güncelleyicileri ve Recuva/Speccy panelleri yoktur.
- Bulut hesabı girişi veya ağ API'si yoktur; bulut klasörleri yerel dosya olarak
  incelenir.
- Kalıcı silme, kopyalayıp silme, mevcut Çöp Sepeti öğesinin üzerine yazma yoktur.
- Tarayıcı geçmişi/çerezleri v1'de taranmaz ve varsayılan olarak kapalıdır.

Ayrıntılı ekran/özellik durumu için `docs/feature-map.md`, doğrulama adımları için
`docs/validation.md` dosyalarına bakın.
