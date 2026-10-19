# MacCare

MacCare, macOS için Rust ve egui ile yazılmış açık kaynaklı bir bakım uygulamasıdır.
CCleaner macOS uygulamasındaki güvenli iş akışlarını örnek alır; ancak bağımsız, yerel
ve tamamen açık kaynaklıdır.

- Ağ bağlantısı yok, hesap girişi yok, telemetri yok, reklam yok.
- Tarama yalnızca kullanıcı başlattığında çalışır; uygulama açılırken veya ekran
  değiştirirken hiçbir tarama başlamaz.
- Silme yoktur: seçilen öğeler yalnızca onaydan sonra macOS Çöp Sepeti'ne taşınır.

![MacCare Genel Bakış: tarama sonuçları ve Çöp Sepeti'ne taşıma](docs/screenshots/genel-bakis.jpg)

## Görseller

Görüntüler web önizlemesinden (örnek verili IPC taslağı) alınmıştır; gerçek dosya
listesi içermez.

| | |
|---|---|
| ![Disk Haritası: klasörlerin kapladığı alanı gösteren SVG ağaç haritası ve liste](docs/screenshots/disk-haritasi.jpg) | ![Disk Haritası koyu temada](docs/screenshots/disk-haritasi-koyu.jpg) |
| **Disk Haritası** — ağaç haritası, tek tık seç, çift tık klasöre gir | **Disk Haritası (koyu tema)** |
| ![Hızlı Temizlik: önbellek, günlük ve geliştirme artıkları kartları](docs/screenshots/hizli-temizlik.jpg) | ![Tarayıcı Temizliği: Safari, Chrome ve Firefox kartları](docs/screenshots/tarayici.jpg) |
| **Hızlı Temizlik** — boş kategori seçilmez | **Tarayıcı Temizliği** — çerezler varsayılan olarak seçilmez, açık tarayıcı kilitli |
| ![Çift Dosyalar: kopya grupları ve saklanacak kopya](docs/screenshots/cift-dosyalar.jpg) | ![Fotoğraflar: benzer, bulanık ve ekran görüntüsü adayları](docs/screenshots/fotograflar.jpg) |
| **Çift Dosyalar** — her grupta bir kopya saklanır | **Fotoğraflar** — inceleme listesi ve "Tümünü seç" |
| ![Uygulama Yöneticisi: uygulamaları kalıntılarıyla birlikte tarama](docs/screenshots/uygulamalar.jpg) | ![Ayarlar: tema, hareket, eşikler ve gizlilik](docs/screenshots/ayarlar.jpg) |
| **Uygulamalar** — kalıntılarla birlikte kaldırma | **Ayarlar** |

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
cargo run              # uygulamayı açar; hiçbir tarama kendiliğinden başlamaz
tools/build-app.sh     # target/MacCare.app paketini üretir (çift tıklanabilir)
cargo test             # 157 test (birim + kittest + güvenlik senaryoları)
cargo fmt --check
cargo clippy --all-targets -- -D warnings
```

`tools/build-app.sh [--release]` derlemeyi yapar ve `target/MacCare.app` paketini
kurar: ikili paketin içine kopyalanır, `Info.plist` sürümü `Cargo.toml`'dan gelir,
Dock ikonu `assets/icons/svg/brand_maccare.svg`'den (arayüzün kullandığı kaynağın
aynısı) üretilen `MacCare.icns`'tir. Paket `open target/MacCare.app` ile veya
Finder'dan çift tıklanarak açılır; Dock'a ya da `/Applications` klasörüne
sürüklenebilir. Uygulama ikonlarını gömülü taşıdığı için paket depodan bağımsız
çalışır; ancak ikili kopyalandığından kodu değiştirdikten sonra betiği yeniden
çalıştırmak gerekir (`target/` sürüm kontrolüne girmez, `cargo clean` paketi siler).

Kısayollar: `⌘1`…`⌘9` ilgili ekranı açar. 650 px altındaki pencere genişliklerinde
kenar çubuğu yerine "Araçlar" menüsü görünür.

## İkonlar (vektörel)

Kenar çubuğu, başlık ve kart ikonları `assets/icons/svg` altındaki SVG kaynaklarından
çizim anında üretilir: `src/vector.rs` bir alt küme SVG ayrıştırıcısıdır (`path`,
`circle`, `ellipse`, `rect`, `line`; `M L H V C S Q T A Z` komutları, yaydan kübik
dönüşümü dahil), `src/icons.rs` ise kaynakları süreç başına bir kez ayrıştırır.
`include_str!` ile gömülen kaynaklar hiçbir raster varlık, doku yüklemesi veya disk/ağ
erişimi gerektirmez; vuruşlar çizim anında hedef renge boyanır.

Bu yaklaşım ikonları her boyutta keskin tutar: 16 px kenar çubuğu çipi ile 30 px başlık
işareti aynı geometriden ölçeklenir, Retina yoğunluklarında yeniden örnekleme olmaz ve
tema değişiminde yeniden üretim gerekmez.

Kaynak SVG'ler `assets/icons/svg` altında sürümlenir. (Geliştirme zamanına ait
`tools/build-icons.sh` + `tools/svgtopng.swift` PNG üretimi, ikonların hâlâ raster
kopyalarını üretmek isteyenler için depoda durur; çalışma zamanı bunları kullanmaz.)

```sh
cargo test             # her kaynağın ayrıştığını, geometrinin viewBox içinde kaldığını
                       # ve her hedefin kendine özgü vektör şekiller ürettiğini doğrular
```

## Tema (açık / koyu / sistem)

`src/theme.rs` iki tam palet tanımlar. Koyu palet `agy` CLI'ı (`gemini-3.8-flash`) ile
önerildi ve `theme_text_contrast_meets_wcag_aa` testi iki temada da gövde, kart, soluk
metin, seçili çip ve uyarı renkleri için WCAG AA (≥ 4.5:1) eşiğini doğrular.

Görünüm Ayarlar ekranındaki "Görünüm" seçicisinden değiştirilir (Sistem / Açık / Koyu),
`preferences.toml` içinde `appearance` anahtarı olarak saklanır ve değişim 0,28 s'lik bir
palet geçişiyle animasyonlanır. "Sistem" seçiliyken macOS görünümü izlenir.

## Hareket

`src/motion.rs` zaman tabanlı, kare hızından bağımsız yardımcılar sağlar: seçili çip ve
hover geçişleri, koyu/açık palet geçişi, tarama sırasındaki dönen halka ve sistem
izleme göstergeleri. Hiçbir animasyon tarama, taşıma veya başka bir arka plan işi
başlatmaz; yalnızca çizim katmanını etkiler.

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
