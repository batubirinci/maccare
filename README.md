# MacCare

MacCare, macOS için açık kaynaklı, tamamen yerel çalışan bir bakım uygulamasıdır.
Arka uç Rust, arayüz [Tauri 2](https://tauri.app) üzerinde HTML/CSS/JavaScript'tir.
CCleaner'ın macOS sürümündeki güvenli iş akışlarını örnek alır; ancak bağımsızdır.

- Ağ bağlantısı yok, hesap girişi yok, telemetri yok, reklam yok.
- Tarama yalnızca kullanıcı başlattığında çalışır; uygulama açılırken veya ekran
  değiştirirken hiçbir tarama başlamaz.
- Kalıcı silme yoktur: seçilen öğeler ayrı bir onaydan sonra macOS Çöp Sepeti'ne
  taşınır ve Finder'dan geri alınabilir.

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
| Genel Bakış | Hızlı tarama veya Derin Analiz; sonuçları kategori kategori seçip Çöp Sepeti'ne taşıma. Derin Analiz isteğe bağlı olarak eski İndirilenler'i (≥ 30 gün) ve büyük dosyaları (≥ 500 MiB; Masaüstü, Belgeler, Filmler) da listeler |
| Hızlı Temizlik | Sistem önbellekleri, günlükler ve geliştirme artıkları (ör. Xcode DerivedData); Çöp Sepeti boyutunu ölçme |
| Disk Haritası | Seçilen klasörün SVG ağaç haritası ve listesi; içine inme, büyük dosyalar ve türler sekmeleri, tek tık seç / çift tık gir, ⌘A, Shift ile aralık seçimi |
| Tarayıcı Temizliği | Safari, Chrome ve Firefox önbellek, geçmiş ve çerez dosyaları; çerezler varsayılan olarak seçilmez, açık tarayıcının dosyaları kilitlenir |
| Çift Dosyalar | Seçilen klasörde BLAKE3 ile içerik eşleşmesi; her grupta bir kopya ("Bunu sakla") her zaman kalır |
| Fotoğraflar | Seçilen klasörde benzer seri çekimler (dHash), bulanık, karanlık ve ekran görüntüsü adayları |
| Uygulamalar | `/Applications` ve `~/Applications` envanteri; onaylı kaldırma ve ardından `~/Library` altındaki kalıntıların listelenip taşınması |
| Başlangıç | LaunchAgent/LaunchDaemon envanteri; Apple dışı LaunchAgent'lar için aç/kapat |
| Sistem İzleme | İşlemci, bellek, disk, pil ve sistem bilgisi (yenile ile güncellenir) |
| İstatistikler | Yerel başarılı işlem geçmişi ve kazanılan alan |
| Ayarlar | Tema (açık / koyu / sistem), hareketi azalt, temizlik eşikleri, yerel istatistik gizliliği |

Disk Haritası, Hızlı Temizlik, Genel Bakış, Tarayıcı, Çift Dosyalar ve Fotoğraflar'da
satıra dokunarak seçim ve "Tümünü seç (N)" vardır. Toplu seçim yalnız güvenli öğeleri
kapsar (korunan konumlar, boş kategoriler, çerezler, kilitli tarayıcı dosyaları ve
"saklanacak" kopya dışarıda kalır) ve hiçbir zaman taşıma onayını atlamaz.

## Güvenlik modeli

- Dosya erişimi yetenek (capability) tabanlıdır: kök dizin tutamaçları `cap-std` ile
  açılır; sembolik bağlantılar, paket içi gezinme (salt okunur `.app` boyut tahmini
  hariç) ve disk sınırı geçişleri reddedilir.
- Taşıma, aynı disk üzerindeki `~/.Trash` klasörüne çakışmaya izin vermeyen bir
  `rename` ile yapılır; mevcut bir Çöp Sepeti öğesi asla ezilmez. Taşınan öğenin
  aygıt/inode bilgisi kaynakla eşleşmezse geri alınır.
- macOS'un korumaya aldığı `.app` paketlerinde (App Management) taşıma, Finder
  üzerinden Çöp Sepeti'ne düşer; bu yol da yalnız taşır, kalıcı silmez.
- Uygulama kalıntıları yalnız sabit bir `~/Library` konum listesinden, paket
  kimliğiyle birebir eşleşerek bulunur; `com.apple.*`, ev klasörü dışı ve paylaşılan
  üretici klasörleri hiçbir zaman eşleşmez. Uygulama paketi yerindeyken kalıntı
  temizlenmez.
- Başka diskteki kökler yalnız analiz edilir; taşıma kapalıdır.
- Başlangıç ekranı plist dosyalarını değiştirmez; tek değişiklik, Apple dışı
  LaunchAgent'lar için `launchctl enable|disable gui/<uid>/<label>` çağrısıdır.

## İzinler

- **Tam Disk Erişimi:** macOS, `~/.Trash` klasörünü bu izin olmadan açtırmaz. Taşıma
  gerektiren işlemler izni önceden denetler; izin yoksa uygulama Sistem Ayarları'na
  yönlendiren bir uyarı gösterir.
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
| `src/cleanup.rs` | Onaylı Çöp Sepeti taşıması |
| `tests/` | Rust testleri, arayüz sözleşme testleri ve `tests/js/` altında Node testleri |
| `tools/` | Web önizleme sunucusu ve IPC taslağı (`ui-preview-server.py`, `ui-preview-stub.js`) |

`src/views`, `src/app.rs` ve ilgili modüller önceki egui arayüzünden kalmadır; hâlâ
derlenir ve testlenir, ancak uygulama penceresi Tauri arayüzünü kullanır.

## Derleme ve çalıştırma

Gereksinimler: macOS, Rust 1.95+ (Cargo) ve Node.js (Node testleri ve Tauri CLI için).

```sh
cargo run                                   # uygulamayı geliştirme modunda açar
cargo test                                  # 615 test (31 suite), Node testleri dahil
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
- Kalıcı silme, kopyalayıp silme veya mevcut Çöp Sepeti öğesinin üzerine yazma yoktur.
- Başlangıç ekranı tam bir Giriş Öğeleri listesi değildir; yalnız LaunchAgent ve
  LaunchDaemon'ları gösterir.

Ayrıntılı ekran/özellik durumu için `docs/feature-map.md`, doğrulama adımları için
`docs/validation.md` dosyalarına bakın.
