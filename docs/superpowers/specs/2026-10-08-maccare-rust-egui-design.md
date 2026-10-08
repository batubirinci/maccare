# MacCare — Rust/egui Mac Bakım Uygulaması Tasarımı

**Durum:** Uygulama kapsamı  
**Tarih:** 8 Ekim 2026  
**Gözlenen ürün:** macOS için CCleaner Free uygulaması  
**Özellik kaynağı:** [CCleaner Pro Plus Türkiye sayfası](https://www.ccleaner.com/tr-tr/ccleaner/download)

## Amaç

Mac için açık kaynaklı bir bakım aracı oluştur. Uygulama yerel masaüstünde çalışır. CCleaner Mac uygulamasının bölüm düzenini ve görev akışlarını temel alır. Tüm özellikler ücretsiz olur. Satın alma, lisans anahtarı veya telemetri ekranı olmaz.

Uygulama önce tarar ve sonuçları gösterir. Dosyaları ancak kullanıcı seçip onayladıktan sonra sistem Çöp Sepeti'ne taşır. Geliştirme ve test sırasında gerçek kullanıcı dosyaları kullanılmaz.

## Bilgisayarda gözlenen yapı

Kullanıcı, macOS CCleaner uygulamasını Bilgisayar arayüzünde açmamı istedi. 8 Ekim 2026 tarihinde uygulama gezildi. Ana görünümde sol ikon menüsü, ortada CCleaner logosu, ücretsiz sürüm mesajı ve beş işlem kartı vardı: Hızlı Temizlik, yinelenen dosyalar, fotoğraf analizi, uygulama kaldırma ve başlangıç öğeleri.

Sol menü şu alanları açıyor:

1. Genel Bakış
2. Hızlı Temizlik
3. Gereksiz Dosyaları Temizleyin
4. Tarayıcıyı Temizleyin
5. Yinelenen Dosyaları Bulun
6. Fotoğrafları Analiz Edin
7. Uygulamaları Kaldırın
8. Başlangıç Uygulamalarını Yönetin
9. Sistem İzleme
10. İstatistikler
11. Ayarlar

Hızlı Temizlik akışı `giriş → tarama → sonuç inceleme` şeklindedir. Sonuçta kategori adı, açıklama, öğe sayısı, tahmini alan ve seçim kutusu gösterilir. Sonuç ekranında toplam seçili alan ve Temizle düğmesi bulunur. Çöp kutusu boşsa seçilemez. Bazı dosyalar için yönetici yetkisi gerektiği bildirilir. Bu incelemede gerçek Temizle eylemine basılmadı.

Yinelenen dosya ve fotoğraf araçları önce özellik açıklaması gösterir. Tarama, Mac'i veya seçilen diskleri inceler. Uygulama, hangi dosyanın tutulacağını kullanıcıya seçtirir. Uygulama kaldırma ekranı kullanılmayan ve büyük uygulamaları listeler. Başlangıç yöneticisi login item ve arka plan öğelerini açıklar. Sistem İzleme CPU, bellek, sensör, disk ve pil alanları sunar. Ayarlar genel, tarama, tarayıcı temizliği, çöp, uyarılar, abonelik ve gizlilik bölümlerine ayrılır.

Kullanıcı verisini korumak için dosya adları ve özel donanım değerleri bu belgeye alınmadı. Yinelenen dosya, fotoğraf, uygulama kaldırma ve tarayıcı verisi taramalarında kişisel sonuç listeleri açılmadı.

## Pro Plus kapsamını Mac'e uyarlama

Sağlanan Pro Plus web sayfası Windows ve birden fazla platforma ait özellikleri birlikte listeler. macOS uygulama ekranı ve gerçek menü yapısı bu kapsamın tamamını göstermiyor. Bu tasarımda şu eşleştirme kullanılır:

| Pro Plus yeteneği | MacCare alanı | Karar |
|---|---|---|
| Gizlilik koruması ve tarayıcı kapanınca temizleme | Tarayıcıyı Temizleyin, Ayarlar | Destekle; geçmiş ve çerezler varsayılan olarak seçili olmaz. |
| Sağlık Kontrolü ve gereksiz dosyalar | Genel Bakış, Hızlı Temizlik, Gereksiz Dosyalar | Destekle; ilk ekranda net tarama ve sonuç akışı göster. |
| Performans iyileştirme ve başlangıç öğeleri | Başlangıç Yöneticisi, Sistem İzleme | macOS'ta erişilebilen öğeleri incele; desteklenmeyen aygıt bilgilerini vaat etme. |
| Yinelenen dosyalar ve fotoğraf analizi | Yinelenen Dosyalar, Fotoğraf Analizi | Kullanıcının seçtiği klasörde tara. |
| Bulut Sürücüsü Temizleyicisi | Bulut Klasörleri | Sadece kullanıcı tarafından seçilen yerel eşitleme klasörlerini tara; hesaba bağlanma. |
| Driver Updater / Software Updater | — | Windows'a özgü akışlar; Mac arayüzüne ekleme. |
| Recuva / Speccy | — | Pro Plus'a dahil ayrı ürünler; CCleaner Mac uygulamasının içine koyma. |
| Öncelikli destek | Yardım / Belgeler | Ücretli destek kopyası yerine yerel yardım ve proje bağlantıları kullan. |

## Teknik yapı

- **Dil:** Rust 1.95 veya üstü.
- **Masaüstü arayüzü:** `eframe` ve `egui` 0.36.2.
- **Erişilebilirlik testi:** `egui_kittest` 0.36.2.
- **Dosya seçimi:** `rfd` 0.17.2.
- **Dosya erişimi ve Çöp Sepeti:** `cap-std` 4.0.3 capability directory handles.
- **Atomik, üzerine yazmayan taşıma:** macOS `renameatx_np(RENAME_EXCL)` üzerinden `libc` 0.2.190.
- **Yinelenen dosya parmak izi:** `blake3` 1.8.7.
- **Fotoğraf boyutları:** `image` 0.25.10.
- **CPU/bellek/disk ölçümü:** `sysinfo` 0.39.6.
- **Dosya testi:** `tempfile` 3.27.0.
- **Lisans:** MIT veya Apache-2.0.
- **Yerel çalıştırma:** `cargo run`.
- **Test:** `cargo test`.

Arayüz eframe `App::ui` içinde çizilir. Dosya taramaları arka plan iş parçacığında çalışır. Sonuçlar kanal üzerinden ana arayüze gelir. Arayüz tarama sürerken yanıt vermeye devam eder.

## Bilgi mimarisi

Sol ikon şeridi 11 aracı açar. Her ikonun görünen adı, klavye odağı ve ekran okuyucu etiketi olur. Dar pencerede araç adları açılır bir menüde gösterilir.

### Genel Bakış

MacCare markası, açık kaynak ve yerel çalışma bilgisi, güvenli işlem sözü ve beş hızlı araç kartı gösterir. Ücretli sürüm veya yükseltme kartı göstermez.

### Hızlı Temizlik

1. Güvenli dizinleri ve seçili kategorileri tara.
2. İlerleme, iptal ve erişim hatalarını göster.
3. Sonuçları kategori, öğe sayısı, tahmini alan ve risk açıklamasıyla listele.
4. Seçimi göster; tarayıcı geçmişi ve çerezleri başlangıçta seçme.
5. Kullanıcı Temizle düğmesine basınca kategori, dosya sayısı ve tahmini boyutu içeren onay penceresi aç.
6. Kullanıcı onaylarsa dosyaları Çöp Sepeti'ne taşı. Her öğe için başarı veya hata sonucu göster.

### Gereksiz Dosyalar ve tarayıcı verisi

Önbellek ve eski günlükleri kategori olarak göster. Tarayıcı verileri ayrı ekranda görünür. Çerezler ve geçmiş oturum açma bilgilerini veya gizliliği etkileyebilir. Bunlar varsayılan olarak seçilmez. Uyarı, sonuç incelemesinde ve onay penceresinde görünür.

### Yinelenenler, fotoğraflar ve bulut klasörleri

Kullanıcı yerel bir klasör seçer. Yinelenen aracı önce boyutu, sonra dosya içeriği parmak izini karşılaştırır. Fotoğraf aracı dosya boyutu ve çözünürlük gibi ölçüleri inceler. Bulut aracı yalnızca Google Drive/OneDrive gibi eşitlenmiş yerel klasörlerde çalışır; çevrimiçi hesap bağlantısı istemez.

Her sonuç listesi kullanıcıya tutulacak dosyayı seçtirir. Klasördeki hiçbir öğe seçilmeden taşınmaz. Kaldırma işlemi açık onay ister ve öğeyi Çöp Sepeti'ne taşır.

### Uygulamalar ve başlangıç öğeleri

Uygulama aracı kullanıcıya seçilen Uygulamalar klasöründeki `.app` paketlerini ve yaklaşık boyutlarını gösterir. Uygulama paketi dışında destek dosyalarını silmez. Seçilen uygulamayı Çöp Sepeti'ne taşıma işlemi ayrı onay ister.

Başlangıç yöneticisi LaunchAgent ve login item bilgilerini gösterir. İlk sürümde öğeleri otomatik kapatmaz. Kullanıcıya macOS Sistem Ayarları üzerinden yönetmesi için açık bir yol verir.

### Sistem İzleme, İstatistikler ve Ayarlar

Sistem İzleme yerel CPU, bellek ve disk bilgisini gösterir. Donanım sensörüne erişilemeyen değerleri boş veya “desteklenmiyor” olarak gösterir. İstatistikler yalnızca bu cihazda tutulur. Ayarlar tarama yaşı, dahil edilen klasörler ve gizlilik seçeneklerini içerir. Telemetri yoktur.

## Güvenlik ve dosya işlemleri

- Hızlı Temizlik yalnızca açıkça tanımlı kullanıcı önbellek ve günlük dizinlerini inceler.
- Yinelenen, fotoğraf, uygulama ve bulut taraması dosya seçiciyle seçilen klasörle sınırlıdır.
- Taramalar dosya içeriğini sunucuya göndermez. Uygulamada ağ istemcisi bulunmaz.
- Sembolik bağları izlemez. `.app` paketleri içinde gezinmez. Başka bir diske veya mount noktasına geçmez.
- Tarama kökleri açık directory handle olarak tutulur. Tarama ve taşıma `cap-std` ile kök handle'a göreli yollardan yapılır; uygulama her öğe için yeni bir mutlak dosya yolu çözmez.
- `FileCandidate` kök kimliğini, göreli yolu ve boyut/zaman/inode gibi tarama anı verisini taşır. Taşıma öncesi handle üzerinden yeniden doğrulanır.
- Dosyayı kalıcı silme yok. Onaylanan öğeler Çöp Sepeti'ne taşınır.
- Hızlı Temizlik öğelerini aynı disk üzerindeki `~/.Trash` dizinine capability-relative, `RENAME_EXCL` taşımasıyla taşır. Ad çakışırsa yeni ad dener; üzerine yazma yapmaz. İşlem desteklenmiyorsa veya hata verirse dosyayı olduğu yerde bırakır.
- Taşıma öncesi adayın kök, inode, boyut ve değişim zamanı tekrar doğrulanır. Taşıma sonrası hedefin kimliği de doğrulanır. Beklenmeyen öğe taşınırsa mümkünse kaynak adına geri koy; geri koyamazsa Çöp Sepeti'ndeki konumu ve hatayı kullanıcıya bildir.
- Hatalı veya erişilemeyen öğeleri atlar ve tek tek raporlar; bir hata tüm taramayı durdurmaz.
- Testler geçici klasör ve sahte Trash backend kullanır. Gerçek kullanıcı klasörlerine işlem yapmaz.
- Uygulama hiçbir zaman kendi kendine tarama veya temizlik başlatmaz.

Bu sınırlar Apple'ın [kullanıcı seçimiyle dosya erişimi](https://developer.apple.com/documentation/security/accessing-files-from-the-macos-app-sandbox) ve [dosya gezgini kullanımı](https://developer.apple.com/documentation/foundation/using-the-file-system-effectively) kılavuzlarıyla ve `cap-std`'nin [capability-relative file API](https://docs.rs/cap-std/4.0.3/cap_std/fs/struct.Dir.html) ile uyumludur. Eguis'in erişilebilirlik altyapısı destek sunar; bu tek başına VoiceOver uyumluluğunu kanıtlamaz. Uygulama VoiceOver ve Xcode Accessibility Inspector ile kontrol edilir.

## Görsel sistem

Referans uygulamanın açık mavi yan şeridi, açık çalışma alanı, büyük koyu başlığı, yuvarlatılmış kartları ve mavi eylem düğmeleri korunur. MacCare kendi markasını kullanır.

- Arka plan: açık gri-mavi
- Yan şerit: açık mavi
- Kartlar: beyaz/açık gri-mavi yüzey
- Ana eylem: koyu mavi
- Uyarı: kehribar
- Başarı: yeşil
- Tüm simgelerde araç adı görünür veya klavye/ekran okuyucu etiketi bulunur.
- Pencere daraldığında içerik kaymaz; kartlar tek sütuna iner.

## Test ve kabul ölçütleri

1. `cargo run` Mac uygulamasını açar ve ilk ekranda Genel Bakış'ı gösterir.
2. Araçlar sol menüden açılır; seçili araç hem renkle hem metinle belirtilir.
3. Hızlı Temizlik taraması yalnızca güvenli kökleri inceler ve ilerleme/iptal/sonuç durumu verir.
4. Kişisel dosya veya klasör, onay ekranı olmadan taşınamaz.
5. Taşıma öncesi kök, sembolik bağ durumu ve dosya metadata'sı tekrar doğrulanır.
6. Dosyalar kalıcı silinmez; seçilenler Çöp Sepeti'ne taşınır.
7. Yinelenen tarayıcı aynı içerikli dosyaları bulur ve farklı içerikleri yinelenen saymaz.
8. Fotoğraf analizi çözünürlük ve dosya boyutunu gösterir; kullanıcı seçimi olmadan fotoğraf taşımaz.
9. Erişim reddi, bozuk dosya, iptal ve taşınamayan öğe için anlaşılır sonuç gösterilir.
10. UI testi tüm ana ekranları, klavyeyi, dar pencereyi ve onay penceresini kapsar.
11. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` ve gerçek macOS penceresi karşılaştırması geçer.

## Belirsizlik ve sınırlar

Pro Plus sayfasında yer alan Driver Updater ve Software Updater bu Mac uygulamasının gözlenen IA'sında yoktur ve Windows'a özgü kabul edilir. Recuva ve Speccy ayrı ürünlerdir. Bu nedenle MacCare bunları CCleaner Mac menüsüne eklemez. Sistem sensörleri ve uygulama verilerinin bazıları macOS izinleri veya App Sandbox sınırları nedeniyle erişilemeyebilir; uygulama izinleri aşmaya çalışmaz.
