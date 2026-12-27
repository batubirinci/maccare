# MacCare Yerel macOS Yayınlama ve Doğrulama Kontrol Listesi

Bu rehber, `.github/workflows/release.yml` tarafından üretilen `.app` / `.dmg` paketini **gerçek bir macOS penceresinde** yayınlamadan önce adım adım doğrulamak için hazırlanmıştır. Otomatik CI kapıları (`Ubuntu UI-EDD & Playwright eval` + `macOS check & test`) mantık, güvenlik ve arayüz sözleşmelerini doğrular; aşağıdaki adımlar ise yalnızca gerçek macOS çekirdeği, TCC, LaunchServices ve WebKit üzerinde sınanabilen davranışları kapsar.

---

## 0. Ön Hazırlık ve Kurulum

1. İndirdiğiniz paketin bütünlüğünü doğrulayın:
   ```sh
   shasum -a 256 -c SHA256SUMS.txt
   ```
2. `.dmg` kalıbını açın ve **`MacCare.app`** paketini **`/Applications/MacCare.app`** konumuna sürükleyin.
   - **Önemli:** Yetkili yardımcı (`com.maccare.helper`) gönderen kimliği denetiminde uygulamanın tam olarak `/Applications/MacCare.app/Contents/MacOS/maccare` yolundan ve `com.maccare.desktop` imza kimliğiyle çalışmasını zorunlu kılar (`SecCodeCheckValidity`).
3. Paket yapısını ve imzasını kontrol edin:
   ```sh
   codesign --verify --deep --strict --verbose=2 /Applications/MacCare.app
   plutil -lint /Applications/MacCare.app/Contents/Library/LaunchDaemons/com.maccare.helper.plist
   ```
4. Uygulamayı başlatın ve **açılışta hiçbir taramanın otomatik başlamadığını** doğrulayın.

---

## 1. CSP + `convertFileSrc` (Fotoğraflar & Çift Dosyalar Yerel Görsel Önizlemesi)

**Amaç:** `tauri.conf.json` içindeki sıkı CSP (`img-src 'self' asset: http://asset.localhost data:`) ve `assetProtocol.scope` ayarlarının gerçek WebKit üzerinde çalıştığını, yerel görsellerin yüklendiğini ve CSP ihlali oluşmadığını doğrulamak.

1. Test için `~/Pictures/MacCare-Test` altında birkaç JPEG/PNG ve HEIC fotoğraf oluşturun.
2. **Fotoğraflar** ekranında bu klasörü seçip taratın.
3. Bir fotoğrafın küçük resmine tıklayarak **Lightbox** önizlemesini açın.
4. **Beklenen sonuç:**
   - Fotoğraf önizlemesi `convertFileSrc` üzerinden (`asset://localhost/...` veya `http://asset.localhost/...`) net biçimde yüklenir.
   - Web Inspector (geliştirici araçları açıksa) konsolunda hiçbir `Content Security Policy` veya `Refused to load` hatası görünmez.
   - `assetProtocol.scope` dışındaki bir klasördeki görsellerde uygulama çökmez; önizleme güvenli yedek duruma düşer.

---

## 2. K8 Touch ID / Parola Yetkilendirmesi (`com.maccare.helper.erase`)

**Amaç:** Her sistem temizleme işleminin taze yetkilendirme (`com.maccare.helper.erase`) istediğini, işlem bitiminde hakkın serbest bırakıldığını (`DestroyRights`) ve başarısız/iptal edilen doğrulamanın güvenli biçimde durduğunu kanıtlamak.

1. **Sistem Konumları** (`/Library/Caches` veya `/Library/Logs`) bölümünde test amaçlı, kullanıcıya ait olmayan veya yönetici erişimi gerektiren zararsız bir test alt klasörü/dosyası (Apple dışı, örn. `/Library/Caches/org.maccare.test.dummy/sample.tmp`) hazırlayın.
   - **Uyarı:** `com.apple*` önekli hiçbir dizine dokunulmamalıdır; arayüz de bunları listelememelidir.
2. **Hızlı Temizlik → Sistem Konumları** alanında "Boyutları ölç" düğmesine basın ve yalnız test satırını seçip temizleme işlemini onaylayın.
3. **Beklenen sonuç:**
   - macOS **Touch ID / Yönetici Parolası** penceresi açılır.
   - Yetkilendirme penceresini **Vazgeç** ile kapatırsanız hiçbir dosya silinmez ve kullanıcıya Türkçe iptal/yetki mesajı gösterilir.
   - Onay verdiğinizde yalnızca seçilen test öğesi silinir; işlem bitince yetki `DestroyRights` ile serbest bırakılır (bir sonraki ayrı işlem yeniden yetkilendirme ister).
   - Süresi dolmuş bir yetki yenilendiğinde en fazla 1 kez yeniden parola istenir; ikinci geçersiz yetkide işlem durdurulur.

---

## 3. SMAppService LaunchDaemon (`com.maccare.helper`) Uçtan Uca Sistem Temizliği

**Amaç:** `SMAppService.daemon` kaydı, K9 izin diyaloğu (`#permissionModal`), soket bağlantısı (`/var/run/com.maccare.helper.sock`) ve 30 saniyelik boşta kapanma davranışını uçtan uca doğrulamak.

1. İlk kurulumda **Ayarlar → Yönetici izni** bölümünden durumu sorgulayın (**"Durumu kontrol et"** — açılışta otomatik sorgulanmaz).
2. Yardımcı henüz onaylanmamışken bir Sistem Konumu temizliği başlatıp onaylayın.
3. **Beklenen sonuç:**
   - Hata kutusu yerine uygulama içi **`#permissionModal`** açılır ve "Arka Planda İzin Ver" (Login Items / Allow in the Background) yönlendirmesini gösterir.
   - **"Sistem Ayarları'nı aç"** düğmesine basın; Sistem Ayarları ilgili bölmeye açılır ve `com.maccare.helper` kaydı görünür.
   - Anahtarı açtığınızda `#permissionModal` durum yoklamasıyla izni otomatik algılar ve kullanıcının önceden onayladığı temizleme işlemini kaldığı yerden sürdürür.
   - Yardımcı işlem bittikten ~30 saniye sonra otomatik kapanır (`ps aux | grep maccare-helper`).
   - `com.apple*` altındaki hiçbir öğe listelenmez ve silinemez.

---

## 4. Tam Disk Erişimi (Full Disk Access) Sonrası Davranış

**Amaç:** Tam Disk Erişimi yokken normal Çöp Sepeti'ne taşıma (`DisposalMode::Trash`) akışının sorunsuz çalışmasını, buna karşın Çöp Sepeti boyutu ölçümü (`get_trash_size`) ve Çöp Sepeti boşaltma (`empty_trash`) için K9 `#permissionModal` akışının pürüzsüz işlemesini doğrulamak.

1. **Tam Disk Erişimi kapalıyken:**
   - Hızlı Temizlik veya Çift Dosyalar'dan geçici bir test dosyasını **Çöp Sepeti'ne taşı** biçiminde temizleyin → Tam Disk Erişimi istemeden başarıyla `~/.Trash` içine taşınmalıdır.
   - Ardından Çöp Sepeti kartında **"Boyutu ölç"** veya **"Boşalt"** düğmesine basın → **`#permissionModal`** açılmalı ve **"Sistem Ayarları'nı aç"** ile Gizlilik ve Güvenlik → Tam Disk Erişimi bölmesini açmalıdır.
2. **Tam Disk Erişimi verildikten sonra:**
   - Sistem Ayarları'nda MacCare için Tam Disk Erişimi anahtarını açın (macOS uygulamayı yeniden başlatmayı isteyebilir).
   - Yeniden açıldığında **"Boyutu ölç"** gerçek Çöp Sepeti boyutunu döndürür.
   - **"Boşalt"** işlemi kırmızı onay penceresi (yalnız Kalıcı sil / Üzerine yazarak sil) sonrasında `~/.Trash` içindeki öğeleri siler, **`~/.Trash` klasörünün kendisini korur** ve İstatistikler ekranında **"Serbest Kalan Alan"** değerini günceller.

---

## 5. Kırmızı Onay Penceresi (Kalıcı Sil / Üzerine Yazarak Sil)

**Amaç:** Yıkıcı modların görsel ve metinsel uyarılarının gerçek macOS penceresinde hem Açık hem Koyu temada ve %125/%150 UI ölçeğinde eksiksiz çalıştığını doğrulamak.

1. Herhangi bir temizleme akışında (Genel Bakış, Hızlı Temizlik, Çift Dosyalar, Fotoğraflar, Disk Haritası, Uygulama Kaldırma artıkları) onay penceresini açın.
2. **Beklenen sonuç:**
   - Ana ekran düğmeleri biçim-nötr metin taşır ("Seçilenleri temizle", vb.).
   - Onay penceresinde **Temizleme biçimi** varsayılan olarak **Çöp Sepeti'ne taşı** seçilidir (Ayarlar'da değiştirilmediyse).
   - **Kalıcı olarak sil** veya **Üzerine yazarak sil** seçildiğinde onay penceresi **kırmızı onay** durumuna geçer ve işlemin geri alınamayacağını açıkça belirtir.
   - **Üzerine yazarak sil** seçiliyken (Uygulama Kaldırma artıkları diyaloğundaki `#appLeftoverSecureNote` dahil) SSD/APFS üzerinde veri yok etmenin garanti edilemediği ve **FileVault** önerildiği metni görünür; diğer iki biçimde gizlenir.
   - Onay penceresinde kaç öğenin ve toplam kaç MB/GB verinin etkileneceği açıkça yazar; **Vazgeç** ile hiçbir dosya değişmez.

---

## 6. HEIC / HEIF Salt Okunur Fotoğraf Taraması (`ImageIO`)

**Amaç:** Faz 3B-1 ile eklenen macOS `ImageIO` / `CGImageSource` köprüsünün gerçek iPhone/macOS `.heic`/`.heif` fotoğraflarını salt okunur biçimde çözümlediğini doğrulamak.

1. Geçici bir test klasörüne gerçek `.heic` / `.heif` fotoğraflar (ör. birbirine çok benzeyen iki kare, bir karanlık kare, bir bozuk `.heic` dosyası ve bir symlink) yerleştirin.
2. **Fotoğraflar** ekranında bu klasörü taratın.
3. **Beklenen sonuç:**
   - Geçerli `.heic`/`.heif` dosyaları çözünürlük/boyut bilgisiyle listelenir, benzer/karanlık gruplarına doğru girer ve kaynak dosyaların değiştirme zamanı/içeriği değişmez.
   - Bozuk `.heic` dosyası Türkçe gerekçeyle okunamayanlar listesine düşer ve toplu seçime dahil edilmez.
   - Symlink ve 128 MiB üzeri dosyalar güvenlik sınırları gereği atlanır/reddedilir.

---

## 7. Harici Disk Birim-Başına Çöp Sepeti (`/Volumes/<ad>/.Trashes/<uid>`)

**Amaç:** Faz 3B-2 ile eklenen doğrulanmış harici birim Çöp Sepeti uyarlayıcısını gerçek bir harici USB/APFS disk görüntüsü (`.dmg` okunur-yazılır veya harici disk) üzerinde doğrulamak.

1. Geçici bir harici disk görüntüsü oluşturup bağlayın:
   ```sh
   hdiutil create -size 50m -fs APFS -volname "MacCareTestVol" /tmp/maccare-test.dmg
   hdiutil attach /tmp/maccare-test.dmg
   mkdir -p /Volumes/MacCareTestVol/deneme
   echo "test" > /Volumes/MacCareTestVol/deneme/a.txt
   echo "test" > /Volumes/MacCareTestVol/deneme/b.txt
   ```
2. **Disk Haritası** veya **Çift Dosyalar** ekranında `/Volumes/MacCareTestVol/deneme` klasörünü seçip taratın.
3. **Beklenen sonuç:**
   - **Çöp Sepeti'ne taşı** modunda seçilen dosya `~/.Trash`'e kopyalanmadan doğrudan `/Volumes/MacCareTestVol/.Trashes/$(id -u)/` içine aynı inode ile (`stat -f "%d:%i"`) taşınır; Finder'daki Çöp Sepeti'nde görünür.
   - **Kalıcı olarak sil** / **Üzerine yazarak sil** seçilirse veya `.Trashes/<uid>` bulunmayan/doğrulanmayan bir harici birimde sistem güvenlik kuralı gereği analiz-only davranışını korur ve kopyala-sil yapmaz.
4. Test sonrası görüntüyü ayırıp temizleyin:
   ```sh
   hdiutil detach /Volumes/MacCareTestVol
   rm -f /tmp/maccare-test.dmg
   ```

---

## 8. İlk Açılış Teması, UI Ölçeği (%125 / %150), Klavye ve VoiceOver

1. **Koyu tema açılışı:** Ayarlar'da **Koyu** seçip kaydedin, uygulamayı kapatıp yeniden açın → ilk karede açık/krem parlama (flash) olmamalıdır (`window.__MACCARE_BOOT__` + pencere arka plan rengi).
2. **UI ölçeği:** Ayarlar'da **%125** ve **%150** seçip tüm 11 ekranda ve 800×600 minimum pencere boyutunda yatay taşma, kesilen düğme veya üst üste binen yapışkan çubuk olmadığını kontrol edin.
3. **Erişilebilirlik (VoiceOver & Klavye):** `⌘F5` ile VoiceOver'ı açıp kenar çubuğu (`aria-current="page"`), tarama bildirim bantları (`role="status"`), onay diyaloğu odak tuzağı ve `Esc` ile kapatma davranışını doğrulayın.

---

## 9. Yayınlama Adımları (`v*` Etiketi)

1. `Cargo.toml` ve `tauri.conf.json` içindeki `version` alanlarının yeni sürümle eşleştiğinden emin olun.
2. Etiketi oluşturup gönderin:
   ```sh
   git tag -a v0.1.0 -m "MacCare v0.1.0"
   git push origin v0.1.0
   ```
3. GitHub Actions'taki **`Release (macOS .app & .dmg)`** iş akışının yeşil tamamlanmasını bekleyin; iş akışı `.dmg`, `.app.zip` ve `SHA256SUMS.txt` dosyalarıyla bir **taslak (draft) GitHub Release** oluşturacaktır.
4. Yukarıdaki 1–8 adımlarını gerçek macOS üzerinde tamamlayıp imzalayın, ardından taslak sürümü yayınlayın.
