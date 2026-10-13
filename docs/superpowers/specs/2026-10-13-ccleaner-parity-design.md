# CCleaner Parite Turu — Tasarım Belgesi

Tarih: 2026-10-13
Durum: Kullanıcı onaylı (brainstorming turu sonrası)
Girdi: Cihazdaki `/Applications/CCleaner.app` (v2.11, build 194) REA
("Reverse Engineer Anything", <https://github.com/morluto/rea>) ile analiz
edildi: bundle yapısı, 14 modül framework'ü, yerelleştirme dosyaları,
launchd servisleri ve binary string'leri.

## Amaç

CCleaner 2.11 for Mac'in tüm fonksiyonları teşhis edildi; AGENTS.md
güvenlik sınırlarıyla çakışmayan eksikler bu turda MacCare'e eklenir.
Kullanıcı, tarayıcı taraması (tam yerel), fotoğraf benzerlik+kalite ve
sistem izleme genişletmesini (pil + sistem bilgisi + öneriler) açıkça
onayladı.

## Teşhis özeti

- **Var:** 11 ekranın karşılığı mevcut (önbellek/log taraması, büyük/eski
  dosya, BLAKE3 yinelenenler, çözünürlük/tür fotoğraf incelemesi, `.app`
  taşıma, salt okunur başlangıç envanteri, CPU/RAM/disk izleme, KPI
  istatistikleri, eşik ayarları).
- **Eksik (bu turda eklenir):** tarayıcı verisi taraması, geliştirme
  artıkları, çöp kutusu göstergesi, ön seçim modları, sıralama,
  Finder'da göster, yinelenen tür filtreleri ve koru-ön seçimleri,
  fotoğraf benzerlik/kalite, büyük uygulama filtresi, pil/sistem/öneri
  kartları, istatistik kategori kırılımı + 30 gün filtresi, tarama kapsamı
  ayarları, pasif disk uyarısı.
- **Kapsam dışı (AGENTS.md gereği):** zamanlanmış/arka plan temizlik,
  otomatik çöp boşaltma (kalıcı silme), başlangıç öğesi aç/kapa/kaldırma,
  `.app` paketi dışındaki artık dosya temizliği, menü çubuğu modu,
  güncelleme/lisans/hesap/promosyon/geri bildirim/telemetri, fan/GPU
  sensörleri ("Desteklenmiyor" kalır).

## Bölüm 1 — Tarayıcı tarama motoru

Yeni: `src/scanner/browser.rs`.

- **Keşif (salt okunur envanter):**
  - Safari: `~/Library/Safari` (Geçmiş: `History.db`; Çerez:
    `Cookies.binarycookies`; Otofill: `Form Values`), önbellek:
    `~/Library/Caches/com.apple.Safari`.
  - Chrome: `~/Library/Application Support/Google/Chrome/<profil>/`
    altında `Cache/Cache_Data`, `Code Cache`, `Cookies` (çerez),
    `History` (geçmiş), `Login Data` + `Web Data` (otofill).
  - Firefox: `~/Library/Caches/Firefox/Profiles/<p>/cache2` (önbellek),
    `~/Library/Application Support/Firefox/Profiles/<p>/` altında
    `cookies.sqlite`, `places.sqlite` (geçmiş), `logins.json` +
    `key4.db` (otofill).
- **Kategoriler:** Önbellek, Geçmiş, Çerez, Otofill. Tümü varsayılan
  **kapalı**; tarayıcı başına opt-in.
- **Tarama** yalnızca dosya envanteri üretir (yol, boyut, kategori,
  tarayıcı, profil). **Temizleme** mevcut akıştan geçer: açık seçim →
  ayrı onay → aynı disk Çöp'e `RENAME_EXCL` taşıma. Kalıcı silme yok.
- **Çalışan tarayıcılar:** kilitli/okunamayan dosya satırı "atlandı"
  olarak işaretlenir; ekran bilgi kutusu tarayıcıları kapatmayı önerir.
  Süreç sonlandırma yok.
- **Çerez koruma listesi:** Ayarlar'da domain listesi (satır bazlı);
  eşleşme domain soneki ile (`ornek.com` → `x.ornek.com` dahil). v1
  sınırı: liste doluyken çerez temizliği **tüm** çerez dosyasını kapsar
  (SQLite yeniden yazımı yapılmaz); UI bunu işlem onayından önce açıkça
  belirtir.
- Sembolik bağ ve mount/device kuralları diğer tarayıcılarla aynı.

## Bölüm 2 — Hızlı Temizlik kapsamları

- **Geliştirme Artıkları** kapsam kartı: `~/Library/Developer/Xcode/
  DerivedData`, `~/Library/Developer/Xcode/iOS DeviceSupport`,
  `~/Library/Developer/CoreSimulator/Caches`. Yaş eşiği uygulanır;
  taşıma akışı mevcut.
- **Çöp Sepeti** kartı: `~/.Trash` boyut göstergesi + "Finder'da Aç".
  Boşaltma yok (kalıcı silme yasağı). Kart, tamamen bilgiseldir.

## Bölüm 3 — Ortak sonuç kontrolleri

`src/views/common.rs`'ye:

- **Ön seçim modları:** Önerilen / Tümü / Hiçbiri. Önerilen: önbellek ve
  log türleri seçili; belge ve kişisel dosya türleri seçili değil.
- **Sıralama çipi:** Ad / Boyut / Değiştirilme tarihi. Yinelenenler,
  Tarayıcı ve Gereksiz Dosyalar listelerine uygulanır.
- **Finder'da göster:** `open -R <yol>` (`std::process::Command`), yalnızca
  listelenen somut yol için; hata sessizce yok sayılır, durum metniyle
  bildirilir.

## Bölüm 4 — Yinelenenler

- Uzantı bazlı **tür filtre cipsleri**: Belge / Resim / Müzik / Video /
  Diğer.
- **Koru ön seçimi:** "En yeni kopyayı koru" / "En eski kopyayı koru" —
  mevcut korunan kopya (keeper) mekanizmasıyla; keeper asla taşınmaz.
- Ayarlar: "şundan büyük yinelenenleri ara" (min boyut, varsayılan 1 MB)
  ve "gizli dosyaları yok say" (varsayılan kapalı).

## Bölüm 5 — Fotoğraf benzerlik + kalite

`src/scanner/photos.rs` genişletmesi; yeni bağımlılık yok (`image` crate
zaten var).

- **Benzerlik:** 8×8 dHash + Hamming mesafesi ≤ 8 → "benzer" grubu.
  BLAKE3 birebir eşitlik ayrı etiket olarak korunur ("birebir aynı").
- **Kalite:** 64×64 gri küçük ölçekte Laplacian varyansı < 100,0 →
  "bulanık"; parlaklık ortalaması < 40/255 → "karanlık". Sabit
  eşikler kodda tek yerde tanımlı sabittir. İşaretler öneridir; taşıma
  yine açık seçim + ayrı onay ister.

## Bölüm 6 — Uygulamalar

- **Büyük uygulamalar** filtresi: eşik Ayarlar'dan (varsayılan 1 GB).
- Ad / Boyut sıralaması.
- "Kullanılmayan uygulamalar" eklenmez: güvenilir son-kullanım API'si
  yok (teşhis notu olarak kalır).

## Bölüm 7 — Sistem İzleme

- **Pil kartı:** `ioreg -r -c AppleSmartBattery` plist çıktısı `plist`
  crate ile parse: seviye, döngü sayısı, sağlık yüzdesi
  (MaxCapacity/DesignCapacity), sıcaklık. Okunamıyorsa "Desteklenmiyor".
- **Sistem kartı:** sysctl ile `hw.model`, `machdep.cpu.brand_string`,
  `hw.memsize` (RAM), başlangıç diski.
- **Öneri kartları:** koşullu ve pasif (örn. disk doluluk ≥ %85 →
  "Gereksiz Dosyaları Temizleyin"). Hiçbir öneri tarama başlatmaz.
- **Genel Bakış pasif uyarı çipi:** disk doluluk eşiği Ayarlar'dan
  (varsayılan %85); aşılırsa uyarı çipi gösterilir. Tarama başlatılmaz.

## Bölüm 8 — İstatistikler

- İşlem kaydına `category` alanı (serde `#[serde(default)]`; eski
  kayıtlar uyumlu). Kategoriler: önbellek, log, tarayıcı, yinelenen,
  fotoğraf, uygulama, geliştirme.
- **Kategori kırılımı kartı** ve **"Son 30 gün"** filtresi.
- **Eşdeğerlik kartı:** kazanılan alan → "≈ N fotoğraf veya M dakika
  video"; sabit oranlar 1 fotoğraf = 3,5 MB, 1 video dakikası = 100 MB.

## Bölüm 9 — Ayarlar

Mevcut kart ızgarasına **Tarama Kapsamı** kartı: gizli dosyaları yok
say, yinelenen min boyut, büyük uygulama eşiği, disk uyarı eşiği, çerez
koruma listesi (satır bazlı metin).

## Mimari ve veri akışı

- Yeni motorlar `src/scanner/` altında; UI `src/views/` mevcut
  dosyalarında genişletilir; kalıcılık `src/persistence.rs`'te geriye
  dönük uyumlu büyür. Tarama işleri mevcut arka plan iş akışını (off-UI
  thread, iptal edilebilir) kullanır.
- Tüm yeni tarama seçenekleri `Preferences` (TOML) altına `#[serde(default)]`
  ile eklenir; eski dosyalar bozulmaz.
- MacCare, REA'dan yalnızca bu analiz için yararlandı; çalışma zamanı
  bağımlılığı yoktur.

## Hata işleme

- Keşif sırasında eksik tarayıcı/profil sessizce atlanır (boş durum
  metni gösterilir).
- Kilitli dosyalar "atlandı" olarak listelenir; genel tarama durmaz.
- `ioreg`/`sysctl`/`open` çağrıları başarısızsa ilgili kart "Desteklenmiyor"
  gösterir; uygulama çökmez.

## Test stratejisi

- Tests-first: her bölüm önce RED test alır.
- Tarayıcı keşfi: fake HOME fixture'ları (geçici dizinlerde sahte profil
  ağaçları); gerçek kullanıcı profillerine dokunulmaz.
- Geliştirme artıkları ve çöp kutusu: geçici dizinler + sahte boyutlar.
- dHash/kalite: prosedürel üretilmiş test görüntüleri (benzer kopya,
  bulanık, karanlık).
- Pil kartı: gömülü örnek `ioreg` plist çıktısından parse testleri.
- İstatistikler: eski kayıt formatı uyumu + kategori toplamları.
- UI: egui_kittest ile erişilebilirlik adları, çip metinleri ve durum
  geçişleri.
- Tüm kapılar: `rtk cargo test`, `rtk cargo fmt --check`,
  `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`.

## Teslim ve koruma kuralları

- Commit edilmemiş Stitch UI çalışması korunur; yeni iş bunun **üzerine**
  eklenir, hiçbir mevcut değişiklik geri alınmaz.
- Bu spec ayrı olarak commit edilir; uygulama değişiklikleri paylaşılan
  dosyalar nedeniyle commit edilmeyip çalışma ağacında bırakılır
  (kullanıcının mevcut akışına uygun).
- Conventional Commit kullanılır; kullanıcı öncesi değişiklikler tek
  başına asla commit edilmez.
