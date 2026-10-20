# Alt proje 1 — Güvenlik modeli: kalıcı silme, Çöp'ü boşaltma, güvenli silme, yetkili yardımcı

Tarih: 2026-10-20 · Durum: tasarım onaylandı (Bölüm 1–3), spec kullanıcı incelemesinde.

## 1. Bağlam ve amaç

Kullanıcı, CCleaner'ın tüm paketlerindeki (Free, Professional, Professional Plus; Mac ve
Windows) özelliklerin MacCare'de eksiksiz bulunmasını istedi ve proje kurallarının
"kalıcı silme dahil" gevşetilmesine karar verdi. İş sekiz alt projeye bölündü; bu belge
diğerlerinin temeli olan **alt proje 1**'i tanımlar.

Alt projeler (sırayla, her biri ayrı spec → plan → uygulama):

1. Güvenlik modeli (bu belge)
2. Otomasyon: zamanlanmış/otomatik temizlik, arka plan ajanı, menü çubuğu, bildirimler,
   Çöp'e atılan uygulamanın kalıntı bildirimi, eşik uyarıları
3. Tarayıcılar: Chromium türevleri, korunan çerezler, geçmiş aralığı, uzantılar
4. Temizlik kapsamı: korumalı alan (sandbox) önbellek/günlükleri, kullanıcı geçici
   önbellek klasörü, Mail indirmeleri, harici disk yardımcı dosyaları, geliştirici
   önbellekleri, `.ipsw`, iOS yedekleri, Xcode Archives, uygulamaya özel kurallar, Son
   Kullanılanlar, pano, hariç tutma listesi
5. Ağ: yazılım güncelleyici, MacCare'in kendi güncellemesi
6. Sistem ve performans: sağlık kontrolü, Sistem İzleme geçmişi, sensörler (fan,
   sıcaklık, güç), ayrıntılı sistem bilgisi, kullanılmayan uygulamalar, modern Giriş
   Öğeleri, APFS anlık görüntüleri, Finder uzantıları
7. Fotoğraflar.app kitaplığı (PhotoKit)
8. Finder/Dock entegrasyonu (Finder Servisi dahil)

Yapılamayacaklar (gerekçesiyle belgelenir): Kayıt Defteri temizleyici, sürücü
güncelleyici, Sistem Geri Yükleme (Windows'a özel); "uyku modu" performans iyileştirici;
APFS/SSD'de boş alan güvenli silme ve silinen dosya kurtarma (güvenilir değil).

## 2. Kanıt özeti (kurulu CCleaner for Mac 2.11 / 194 incelemesi)

Statik inceleme (paket kaynakları, kural dosyası, launchd tanımları, Ghidra ile kısmi kod
çözme) ve kullanıcı gözetiminde çalışma zamanı denemesiyle doğrulandı:

- Varsayılan davranış kalıcı silmedir; Ayarlar'da çift dosya ve fotoğraflar için ayrı
  "Çöp Sepeti'ne taşı" seçenekleri vardır.
- Çöp Sepeti, belirli bir süreden eski öğeler için otomatik boşaltılabilir (alt proje 2).
- Temizlik kural seti `/Library/Caches`, `/Library/Logs` ve harici disk `.Trashes`
  gibi root konumlarını kapsar; bunları root yetkili bir LaunchDaemon (XPC) temizler.
- Kurulu sürümde "güvenli silme (üzerine yazma)" yoktur; MacCare bunu kullanıcı
  isteğiyle, dürüst bir sınır notuyla ekler.
- Çöp'e atılan uygulama için kalıntı uyarısı: FSEvents ile Çöp izlenir; uyarı
  uygulamanın kendi penceresidir ve lisansa bağlı görünür (alt proje 2'de MacCare'e
  gerçek macOS bildirimi olarak gelir).

Ayrıntılı ham döküm geliştirici makinesindeki oturum notlarında tutulur; depoya CCleaner
metinleri kopyalanmaz.

## 3. Kararlar

| # | Karar | Seçilen |
|---|---|---|
| K1 | Kural kapsamı | Tüm CCleaner özellikleri hedeflenir; kalıcı silme dahil |
| K2 | Kalıcı silme yetenekleri | Çöp'ü boşalt, seçilenleri kalıcı sil, güvenli sil, Ayarlar'dan varsayılan |
| K3 | Root konumları | Yetkili yardımcı servis |
| K4 | Kalıcı silme onayı | Taşımadaki gibi tek onay (kırmızı vurgu + "geri alınamaz") |
| K5 | Güvenli silme sunumu | Her diskte; SSD/APFS'te "tam yok etme garanti edilmez, FileVault önerilir" notu |
| K6 | Yardımcı kayıt yolu | A: `SMAppService` daemon; ad-hoc imzayla çalışmazsa B: `/Library/LaunchDaemons` |
| K7 | Çöp'e atılan uygulama bildirimi | Alt proje 2 |
| K9 | İzin isteme deneyimi (2026-10-20, kullanıcı kararı) | Tam Disk Erişimi ve yardımcının "Arka planda izin ver" onayı gereken her yerde hata metni yerine uygulama içi "İzin ver" penceresi: neden gerektiği tek cümle; "İzin ver" düğmesi yardımcı gerekiyorsa önce `register` çağırır, sonra Sistem Ayarları'nın doğru sayfasını açar (FDA: `x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`; arka plan: `SMAppService.openSystemSettingsLoginItems`); pencere "İzin bekleniyor…" durumunda izni birkaç saniyede bir denetler (yalnız durum sorgusu; tarama/silme başlatmaz), izin gelince kapanır ve yarım kalan işlemi kaldığı yerden sürdürür; "Vazgeç" işlemi iptal eder. macOS bu izinlerin uygulamadan verilmesine izin vermez; anahtarı kullanıcı açar. |
| K8 | Yardımcıyla silmede yetki (2026-10-20, güvenlik incelemesi sonrası) | Her sistem temizliği işleminde yönetici parolası/Touch ID: özel yetki `com.maccare.helper.erase` (kural `authenticate-admin`, `timeout 300`, paylaşımsız — kimlik bilgisi yalnız o işlemin yetki nesnesinde tutulur; `timeout 0` authd'de ön yetkilendirmeyi atlar ve her denetimi süresi dolmuş sayar, çalışmaz); istemci işlem başına yeni bir yetki nesnesiyle `AuthorizationCopyRights(InteractionAllowed|ExtendRights)` ile alır, işlem sonunda `AuthorizationFree(DestroyRights)` ile yok eder, dış biçimini (`AuthorizationMakeExternalForm`, 32 bayt) her `erase` isteğine ekler; yardımcı `AuthorizationCreateFromExternalForm` + etkileşimsiz `AuthorizationCopyRights` ile doğrular, geçmezse reddeder. `size` yetki istemez. Ek olarak: yalnız yönetici uid'i, imza/yol denetimi, nonce + istek sonrası denetim jetonu eşitliği. |

## 4. Mimari ve bileşenler

1. **Silme biçimi (`DisposalMode`)**: `Trash` (varsayılan) · `Delete` · `SecureDelete`.
   Her temizlik komutu bu alanı alır; gelmezse Ayarlar'daki
   `default_disposal` kullanılır (ilk değer `Trash`, `preferences.toml`'da
   `#[serde(default)]`).
2. **Silme modülü (`src/eraser.rs`)**: kalıcı ve güvenli silme. Bugünkü taşımanın
   kapıları aynen uygulanır: yetenek-göreli açma, `O_NOFOLLOW`, öğenin hemen önce dev/ino
   + boyut/mtime ile yeniden doğrulanması, disk sınırı geçmeme. Klasörler `unlinkat`
   ile derinlik öncelikli silinir; sembolik bağlantının yalnız kendisi silinir.
   Güvenli silme: aynı dizin tutamacından `openat(O_NOFOLLOW|O_WRONLY)`, dosya boyu kadar
   sıfır yazma + `fsync`, ardından `unlinkat`.
3. **Çöp'ü boşaltma**: `trash_probe::open_trash` FDA kapısından sonra `~/.Trash`
   içindeki her girdi silme modülünden geçer; `.Trash` klasörünün kendisi kalır.
   Harici disk `.Trashes` satırları yardımcıya gider.
4. **Yetkili yardımcı (`maccare-helper`)**: paket içinde ayrı Rust ikilisi. Sabit kök
   listesi: `SystemCaches` (`/Library/Caches`), `SystemLogs` (`/Library/Logs`),
   `ExternalTrash(<birim UUID>)` (`/Volumes/<birim>/.Trashes/<uid>`). Tarama yapmaz,
   listelemez, kabuk çalıştırmaz; yalnız tek öğe silme ve kök başına toplam boyut sorgusu.
5. **Arayüz**: temizlik ana düğmelerinde biçim menüsü ("Çöp Sepeti'ne taşı / Kalıcı
   sil / Güvenli sil"; ilk sırada Ayarlar'daki varsayılan); Hızlı Temizlik Çöp kartında
   "Boşalt"; Ayarlar'da "Varsayılan silme biçimi" ve yardımcı durumu ("Yönetici
   izni: verildi / verilmedi / Sistem Ayarları'nda onay bekliyor"); kalıcı/güvenli
   silmede onay penceresi kırmızı vurgu ve "geri alınamaz" metni; güvenli silmede
   SSD/APFS notu.
6. **Kurallar (AGENTS.md)**: "kalıcı silme yok" kuralı yerine: kullanıcı biçimi açıkça
   seçer; varsayılan Çöp Sepeti'dir; kalıcı silme de yalnız seçili öğeler ve ayrı
   onayla yapılır; yardımcı yalnız sabit kök listesine dokunur; tarama kendiliğinden
   başlamaz (otomasyon alt proje 2'de ayrıca tanımlanır).

Değişmeyenler: hiçbir tarama kendiliğinden başlamaz; kullanıcının seçmediği hiçbir şey
silinmez; korunan/katlanmış/salt okunur öğeler seçilemez; "Tümünü seç" onayı atlamaz.

## 5. Veri akışı

**Ev klasörü (yardımcısız)**: seçim → biçim → onay penceresi (tüm öğeler) → arka uç
her öğeyi yeniden doğrular (değişmiş / sembolik bağlantı / başka disk → atlanır) →
biçime göre taşı / sil / üzerine yaz + sil → sonuç bandı "N öğe · X GB silindi" →
İstatistikler (yalnız yerel kayıt açıksa; biçim alanı eklenir).

**Yardımcı protokolü**:
- Taşıma: `/var/run/com.maccare.helper.sock`; soket root'a aittir. Kullanıcı
  sürecinin bağlanabilmesi için gereken izin düzeni plan aşamasında kesinleşir;
  güvenlik, dosya izni değil, aşağıdaki gönderen doğrulamasına dayanır.
- Kimlik: her bağlantıda `LOCAL_PEERPID`/audit token ile gönderenin yolu
  `/Applications/MacCare.app/Contents/MacOS/maccare` ve kod imzası (cdhash ya da
  belirlenen tasarım gereksinimi) doğrulanır.
- İstek (JSON satırı): `{"op":"erase","root":"SystemCaches","rel":"com.example/Cache.db","dev":…,"ino":…,"mode":"Delete"}`
  ya da `{"op":"size","root":"SystemLogs"}`. Mutlak yol kabul edilmez; `..`, boş bileşen,
  NUL reddedilir.
- Yardımcı kökü kendi açar, öğeyi dev/ino ile doğrular, `/System` ve sembolik bağlantıyı
  reddeder, silme modülünü (aynı crate) kullanır. Yanıt: `{"ok":true,"freed":…}` ya da
  `{"ok":false,"reason":"…"}`.
- Uygulama root konumlarında yalnız okuyabildiği kadar tarar; okuyamadığı köklerin
  boyutunu `size` ile ister.
- Yardımcı kayıtlı değilse sistem satırları "yönetici izni gerekli" olarak işaretlenir.
- Güvenlik incelemesi eklemeleri (K8): bağlantıda yardımcı doğrulamadan sonra bir nonce gönderir, istek nonce'u taşır ve okunduktan sonra denetim jetonu yeniden okunup eşitliği aranır (`LOCAL_PEERTOKEN` bağlantı anında saklanmaz; `exec` yarışını kapatır); yönetici olmayan uid imza ayrıştırmasından önce reddedilir; her `erase` isteği işlem başına alınmış yetkinin dış biçimini taşır (her sistem temizliğinde parola/Touch ID). Sistem köklerinde üst düzey öğe ve paylaşımlı (grup/herkes yazılabilir) üst klasördeki öğe silinmez.

## 6. Hata durumları

- Kısmi başarı: kalan öğeler işlenir; sonuç "N silindi, M atlandı" + nedenler
  (değişmiş, izin yok, kullanımda, yönetici izni gerekli).
- Güvenli silme yarıda: "içeriği silindi, dosya kaldı" raporu.
- Yardımcı reddi: kayıt + arayüzde "yönetici izni geçersiz".
- FDA yok: Çöp'ü boşaltma ve taşıma işlem öncesi durur, mevcut `#fdaBanner` akışı.
- Sonuç bandı yeni durum metinleriyle mevcut düğme durum makinesini kullanır.

## 7. Test stratejisi

Önce kırmızı test; yalnız geçici klasörler ve sahte arka uçlar; gerçek kullanıcı
dosyası ve gerçek root işlemi yok.

- `eraser`: sembolik bağlantı hedefi korunur; değişmiş öğe atlanır; başka disk reddi;
  güvenli silmede son baytlar sıfır, sonra dosya yok; klasör derinlik öncelikli silinir.
- Çöp'ü boşaltma: sahte Çöp klasöründe içerik silinir, klasör kalır.
- Yardımcı protokolü (saf ayrıştırma + doğrulama katmanı): listede olmayan kök, `..`,
  mutlak yol, `/System`, dev/ino uyuşmazlığı reddi; gönderen doğrulayıcı sahte
  uygulamayla sınanır.
- Tercihler: `default_disposal` varsayılanı `Trash`, eski dosyalar okunur, geçersiz
  değer güvenli varsayılana döner.
- Arayüz sözleşme testleri: biçim menüsü, kırmızı onay, varsayılan sırası, Çöp kartında
  "Boşalt", Ayarlar seçeneği.
- Web önizleme (taslak IPC): menü → onay → sonuç akışı 1280×800 ve 800×600.
- İlk teknik deneme (spike): `SMAppService.daemon` ad-hoc imzalı pakette kayıt olup
  çalışıyor mu; sonuca göre K6-B.

## 8. Kapsam dışı (bu alt projede)

Otomatik/zamanlanmış silme, Çöp'ü yaşa göre otomatik boşaltma, kalıntı bildirimi,
menü çubuğu (alt proje 2); yeni temizlik kategorileri (alt proje 4); yardımcıyla tarama.

## 9. Açık konular (plan aşamasında kesinleşir)

- Soketin sahiplik/izin düzeni ve gönderen imza gereksiniminin ad-hoc imzada nasıl
  sabitleneceği (cdhash her derlemede değişir).
- Yardımcının güncelleme/kaldırma akışı (uygulama sürümüyle eşleşme).
