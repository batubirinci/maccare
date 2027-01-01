# MacCare

MacCare, macOS için açık kaynaklı, tamamen yerel çalışan bir bakım uygulamasıdır.
Arka uç Rust, arayüz [Tauri 2](https://tauri.app) üzerinde HTML/CSS/JavaScript'tir.
CCleaner'ın macOS sürümündeki güvenli iş akışlarını örnek alır; ancak bağımsızdır.

- Ağ bağlantısı yok, hesap girişi yok, telemetri yok, reklam yok.
- Tarama yalnızca kullanıcı başlattığında çalışır; uygulama açılırken veya ekran
  değiştirirken hiçbir tarama başlamaz.
- Varsayılan Çöp Sepeti'dir: seçilen öğeler ayrı bir onaydan sonra macOS Çöp Sepeti'ne
  `maccare-` ile başlayan adlarla taşınır. Geri almak için öğeyi Çöp Sepeti'nden elle eski
  yerine taşırsınız; Finder'ın "Yerine Koy" komutu eski yeri bilmez. Kalıcı ve güvenli
  silme yalnız onay penceresinde açıkça seçildiğinde yapılır.

![MacCare Genel Bakış: tarama sonuçları ve Çöp Sepeti'ne taşıma](docs/screenshots/genel-bakis.jpg)

[Rehberli bakım, Quick Look, isteğe bağlı menü çubuğu ve Cask yayını](docs/phase-6b-maintenance.md).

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
| Genel Bakış | Hızlı tarama veya Derin Analiz; sonuçları kategori kategori seçip Çöp Sepeti'ne taşıma. Derin Analiz isteğe bağlı olarak eski İndirilenler'i (≥ 30 gün) ve büyük dosyaları (≥ 500 MiB; Masaüstü, Belgeler, Filmler) da listeler |
| Hızlı Temizlik | `~/Library` önbellekleri, günlükler ve geliştirme artıkları (ör. Xcode DerivedData); Çöp Sepeti boyutunu ölçme ve boşaltma; Sistem konumları (`/Library/Caches`, `/Library/Logs`, harici disk Çöp Sepetleri) yetkili yardımcıyla |
| Disk Haritası | Seçilen klasörün SVG ağaç haritası ve listesi; içine inme, büyük dosyalar ve türler sekmeleri, tek tık seç / çift tık gir, ⌘A, Shift ile aralık seçimi; Docker, simülatörler ve benzeri araç klasörlerini adıyla tanır, ne tuttuklarını ve nasıl küçültüleceklerini söyler |
| Tarayıcı Temizliği | Safari, Chrome ve Firefox önbellek, geçmiş ve çerez dosyaları; çerezler varsayılan olarak seçilmez, açık tarayıcının dosyaları kilitlenir |
| Çift Dosyalar | Seçilen klasörde BLAKE3 ile içerik eşleşmesi; her grupta bir kopya ("Bunu sakla") her zaman kalır |
| Fotoğraflar | Seçilen klasörde benzer seri çekimler (dHash), bulanık, karanlık ve ekran görüntüsü adayları |
| Uygulamalar | `/Applications` ve `~/Applications` envanteri; onaylı kaldırma ve ardından `~/Library` altındaki kalıntıların listelenip taşınması |
| Başlangıç | LaunchAgent/LaunchDaemon envanteri; Apple dışı LaunchAgent'lar için aç/kapat |
| Sistem İzleme | İşlemci, bellek, takas alanı, disk, pil ve sistem bilgisi (yenile ile güncellenir) |
| İstatistikler | Yerel başarılı işlem geçmişi ve kazanılan alan |
| Ayarlar | Tema (açık / koyu / sistem), hareketi azalt, temizlik eşikleri, yerel istatistik gizliliği, varsayılan silme biçimi, yönetici yardımcısının durumu (izin ver / kaldır) |

Disk Haritası, Hızlı Temizlik, Genel Bakış, Tarayıcı, Çift Dosyalar ve Fotoğraflar'da
satıra dokunarak seçim ve "Tümünü seç (N)" vardır. Toplu seçim yalnız güvenli öğeleri
kapsar (korunan konumlar, kendi uygulamasının yönettiği klasörler, boş kategoriler,
çerezler, kilitli tarayıcı dosyaları ve "saklanacak" kopya dışarıda kalır) ve hiçbir
zaman onay penceresini atlamaz.

## Güvenlik modeli

- Dosya erişimi yetenek (capability) tabanlıdır: kök dizin tutamaçları `cap-std` ile
  açılır; sembolik bağlantılar, paket içi gezinme (salt okunur `.app` boyut tahmini
  hariç) ve disk sınırı geçişleri reddedilir.
- Taşıma, aynı disk üzerindeki `~/.Trash` klasörüne çakışmaya izin vermeyen bir
  `rename` ile yapılır; mevcut bir Çöp Sepeti öğesi asla ezilmez. Taşınan öğenin
  aygıt/inode bilgisi kaynakla eşleşmezse geri alınır.
- macOS'un korumaya aldığı `.app` paketlerinde (App Management) taşıma, Finder
  üzerinden Çöp Sepeti'ne düşer; bu yol yalnız Çöp Sepeti biçiminde kullanılır.
- Silme biçimini kullanıcı her temizlikte onay penceresinde seçer: Çöp Sepeti'ne taşı
  (varsayılan), Kalıcı sil, Güvenli sil. Ayarlar'daki varsayılan yalnız menünün ilk
  seçimini belirler. Kalıcı biçimlerde pencere kırmızıdır ve "geri alınamaz" der.
- Kalıcı ve güvenli silme yalnız seçili öğelere uygulanır: öğe silinmeden hemen önce
  taşımadaki kimlik denetiminden geçer, sembolik bağlantının yalnız kendisi silinir,
  disk sınırı geçilmez. Önce bütün öğe salt okunur olarak denetlenir; tek bir sorunlu
  girdi (başka disk, değişmiş öğe, yazma izni yok) seçili öğenin tamamını reddeder,
  hiçbir şey silinmez.
- Güvenli silme dosyanın üzerine sıfır yazar, diske zorla yazdırır (`F_FULLFSYNC`) ve
  sonra siler. SSD ve APFS'te eski blokların yok edildiği garanti edilmez; FileVault
  önerilir. Seyrek, sıkıştırılmış ya da birden çok sabit bağlantısı olan dosya güvenli
  silinmez.
- Çöp'ü boşaltma yalnız "Boşalt" düğmesi ve onayla çalışır; `~/.Trash` içeriğini siler,
  klasörü bırakır.
- Disk Haritası'nda ev klasörü ve korunan ağaçlar (`~/Library`, anahtar zincirleri,
  `.ssh` vb.) yol yazımına değil kimliğe (aygıt/inode) göre korunur; korunan bir ağacı
  içeren üst klasör hiçbir biçimde seçilemez.
- Sistem önbellekleri (`/Library/Caches`), sistem günlükleri (`/Library/Logs`) ve harici
  disklerdeki Çöp Sepetleri (`/Volumes/<ad>/.Trashes/<uid>`) root yetkili bir
  yardımcıyla (`com.maccare.helper`, SMAppService LaunchDaemon) temizlenir. Yardımcı
  yalnız bu sabit kökleri tanır; hiçbir öğe adı döndürmez (boyut isteği yalnız toplam
  bayt döner) ve kabuk çalıştırmaz; sistem
  köklerinde üst düzey (paylaşılan) klasörleri ve `com.apple*` öğelerini silmez. Her
  bağlantıda gönderenin yönetici olduğunu, yolunu ve kod imzasını doğrular.
- Yardımcıyla her silme işleminde yönetici parolası ya da Touch ID istenir; izin yalnız
  o işlem için geçerlidir ve işlem bitince bırakılır. Boyut ölçmek parola istemez.
- Uygulama ad-hoc imzalı olduğundan imza kimliği sabitlenemez: aynı kullanıcıyla
  çalışan bir süreç `/Applications/MacCare.app` içeriğini değiştirirse yardımcıyı
  kullanabilir; yine de yalnız bu sabit köklerde tek öğe silme (her seferinde parola
  ile) ve boyut okuma yapabilir.
- Uygulama kalıntıları yalnız sabit bir `~/Library` konum listesinden, paket
  kimliğiyle birebir eşleşerek bulunur; `com.apple.*`, ev klasörü dışı ve paylaşılan
  üretici klasörleri hiçbir zaman eşleşmez. Uygulama paketi yerindeyken kalıntı
  temizlenmez.
- Başka diskteki kökler yalnız analiz edilir; taşıma kapalıdır.
- Başlangıç ekranı plist dosyalarını değiştirmez; tek değişiklik, Apple dışı
  LaunchAgent'lar için `launchctl enable|disable gui/<uid>/<label>` çağrısıdır.

## İzinler

- **Tam Disk Erişimi:** Çöp Sepeti'ne taşımak bu izni gerektirmez. macOS `~/.Trash`
  klasörünün içeriğini bu izin olmadan okutmadığı için yalnız Çöp Sepeti boyutunu
  ölçmek ve Çöp'ü boşaltmak ister. İzin verildikten sonra macOS uygulamanın yeniden
  açılmasını isteyebilir.
- **Arka planda izin ver (yönetici yardımcısı):** Sistem konumlarını temizlemek için
  Sistem Ayarları → Genel → Giriş Öğeleri ve Uzantılar'da MacCare'in arka planda
  çalışmasına izin verilmelidir. Ayarlar'dan durum görülür, izin istenir ya da kaldırılır.
- **İzin penceresi:** Bu iki izinden biri eksikse hata yerine uygulama içi bir pencere
  açılır: neden gerektiğini söyler, "İzin ver" Sistem Ayarları'nın doğru sayfasını açar
  (yardımcı gerekiyorsa önce kaydeder), izin gelene dek yalnız durumu denetler ve izin
  gelince onaylanmış işlemi kaldığı yerden sürdürür; "Vazgeç" işlemi iptal eder. İzni
  macOS'ta anahtarı açarak kullanıcı verir.
- **Uygulama Yönetimi (App Management):** bazı uygulamaları kaldırmak için gerekebilir;
  izin yoksa uygulama Finder'dan elle taşımayı önerir.

## Veri ve gizlilik

- Tercihler ve istatistikler yalnız `~/Library/Application Support/MacCare` altında
  tutulur; depoya kullanıcı verisi yazılmaz.
- Yazmalar geçici dosya + atomik `rename` ile, `flock` kilidi altında yapılır.
- "İstatistikleri yalnızca yerel diskte sakla" kapalıysa yeni istatistik yazılmaz.
- Arayüzün içerik güvenlik politikası (CSP) satır içi betiklere izin vermez; fotoğraf
  önizlemeleri yalnız İndirilenler, Resimler, Masaüstü ve Belgeler'den salt okunur
  okunur.

## Proje yapısı

| Yol | İçerik |
|---|---|
| `ui/` | Arayüz: `index.html`, `app.js`, `diskmap.js`, `diskmap-logic.js`, statik Tailwind çıktısı (`ui/assets/vendor/tailwind.css`) |
| `src/tauri_commands/` | Arayüzün çağırdığı Tauri komutları |
| `src/scanner/` | Tarayıcılar: hızlı/derin tarama kökleri, disk haritası, tarayıcı, çift dosya, fotoğraf, uygulama ve kalıntı |
| `src/cleanup.rs` | Onaylı temizlik: Çöp Sepeti taşıması ya da seçilen biçime göre `src/eraser.rs` |
| `src/eraser.rs` | Kalıcı ve güvenli silme (yardımcıyla paylaşılır) |
| `src/helper_protocol.rs`, `src/bin/maccare-helper.rs`, `macos/com.maccare.helper.plist` | Yetkili yardımcı: protokol, root ikilisi, LaunchDaemon tanımı |
| `tests/` | Rust testleri, arayüz sözleşme testleri ve `tests/js/` altında Node testleri |
| `tools/` | Web önizleme sunucusu ve IPC taslağı (`ui-preview-server.py`, `ui-preview-stub.js`) |

`src/views`, `src/app.rs` ve ilgili modüller önceki egui arayüzünden kalmadır; hâlâ
derlenir ve testlenir, ancak uygulama penceresi Tauri arayüzünü kullanır.

## Derleme ve çalıştırma

Gereksinimler: macOS, Rust 1.95+ (Cargo) ve Node.js (Node testleri ve Tauri CLI için).

```sh
cargo run                                   # uygulamayı geliştirme modunda açar
cargo test                                  # 765 test (38 suite), Node testleri dahil
cargo fmt --check
cargo clippy --all-targets -- -D warnings
npx @tauri-apps/cli@2 build                 # target/release/bundle/macos/MacCare.app
```

Paket ad-hoc imzalıdır (`tauri.conf.json` → `bundle.macOS.signingIdentity: "-"`);
kendi Mac'inizde çalışır, başka bir Mac'e dağıtmak için Developer ID imzası ve
noterlik gerekir. Paketi `/Applications` klasörüne kopyalayarak kurabilirsiniz.

Arayüzü Tauri olmadan, örnek verilerle tarayıcıda görmek için:

```sh
python3 -B tools/ui-preview-server.py 8767
```

Ardından `http://127.0.0.1:8767/ui/index.html` adresini açıp sayfaya
`tools/ui-preview-stub.js` betiğini yükleyin (senaryolar: `full`, `single`, `empty`,
`protected`, `readonly`, `many`, `deep`, `bulk`).

Tailwind sınıfı eklerseniz statik CSS'i `ui/tw.config.js` içindeki komutla yeniden
derleyin.

## Lisanslar

Uygulama kodu `MIT OR Apache-2.0` çift lisanslıdır (`LICENSE-MIT`, `LICENSE-APACHE`).

Başlıca çalışma zamanı bağımlılıkları:

| Crate | Lisans |
|---|---|
| tauri 2 | MIT OR Apache-2.0 |
| cap-std 4.0.3 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT |
| blake3 1.8.7 | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception |
| image 0.25.10 | MIT OR Apache-2.0 |
| trash 5.2.9 | MIT |
| libc 0.2.190 | MIT OR Apache-2.0 |
| plist 1.10.1 | MIT |
| serde 1.0.229 / serde_json 1 | MIT OR Apache-2.0 |
| sysinfo 0.39.6 | MIT |
| toml 1.1.6 | MIT OR Apache-2.0 |

Tam liste `Cargo.toml` ve `Cargo.lock` içindedir.

## Kapsam dışı

- Windows'a özel sürücü/yazılım güncelleyicileri, Recuva ve Speccy yoktur.
- Bulut hesabı girişi veya ağ API'si yoktur.
- Kopyalayıp silme veya mevcut Çöp Sepeti öğesinin üzerine yazma yoktur; kullanıcının
  seçmediği hiçbir şey silinmez.
- Başlangıç ekranı tam bir Giriş Öğeleri listesi değildir; yalnız LaunchAgent ve
  LaunchDaemon'ları gösterir.

Ayrıntılı ekran/özellik durumu için `docs/feature-map.md`, doğrulama adımları için
`docs/validation.md` dosyalarına bakın.
