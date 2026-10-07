# CCleaner Pro Türkçe Sayfası — Tasarım Belgesi

**Durum:** Taslak, kullanıcı incelemesi bekliyor  
**Tarih:** 8 Ekim 2026  
**Kaynak sayfa:** [CCleaner Türkçe indirme sayfası](https://www.ccleaner.com/tr-tr/ccleaner/download)

## 1. Amaç

CCleaner'ın Türkçe indirme ve plan seçimi sayfasını yerelde çalışan bir web sayfası olarak yeniden kur. Sayfanın ana düzenini ve görevlerini koru. Plan karşılaştırmasını, klavye kullanımını, ekran okuyucu desteğini ve küçük ekran görünümünü iyileştir.

Bu çalışma bir ürün arayüzü prototipidir. Gerçek indirme, ödeme, hesap açma veya kişisel veri toplama işlemi yapmaz.

## 2. Kullanıcı görevleri

Kullanıcı şu işleri tamamlayabilmelidir:

1. Ücretsiz, Professional ve Professional Plus planlarını bulur.
2. Cihaz sayısını, süreyi, fiyatı ve plan özelliklerini karşılaştırır.
3. Ücretsiz indirme veya Pro satın alma bağlantısının nereye gittiğini anlar.
4. Para iade koşulunu, sistem gereksinimlerini ve sürüm bilgisini bulur.
5. Müşteri yorumları arasında gezinir.
6. Dil menüsünü ve gizlilik tercihleri penceresini klavye ile kullanır.

## 3. Referansta gözlenen yapı

Referans sayfa 8 Ekim 2026 tarihinde tarayıcıda incelendi. Masaüstü sayfa şu sırayı kullanıyor:

1. Üst gezinme alanı ve dil düğmesi
2. Ürün tanıtım alanı, dört kısa fayda ve ücretsiz/Pro düğmeleri
3. Mavi istatistik şeridi
4. Üç planlı fiyat ve özellik karşılaştırması
5. 30 günlük para iade mesajı
6. Üç yorumlu kaydırıcı
7. Yayın ve kullanıcı puanları
8. Sistem gereksinimleri, sürüm bilgisi ve sürüm geçmişi
9. Bağlantı grupları, yasal bilgiler ve çerez ayarları

Referans sayfanın erişilebilirlik ağacında üç ana başlık ve yerel tablo öğesi bulunmadı. Özellik durumları görsel işaretlerle gösterildi. Yeni sayfa tek bir ana başlık ve anlamlı tablo başlıkları kullanacak. Özellik durumları metinle de açıklanacak.

## 4. Kapsam

### Dahil

- Türkçe, tek sayfalı indirme ve plan seçimi arayüzü
- Referansın bölüm sırasını ve ana görsel dilini koruma
- Üç plan için fiyat ve özellik karşılaştırması
- Üst gezinme ve dil menüsü
- Yorum kaydırıcısı
- Gizlilik tercihi penceresi
- Sistem gereksinimleri ve sürüm bilgisi
- Mobil, tablet ve masaüstü düzenleri
- Çalıştırma ve test yönergeleri

### Hariç

- CCleaner yazılımını indirme veya kurma
- Ödeme, abonelik, hesap veya lisans işlemleri
- Gerçek çerez, analiz veya reklam hizmetleri
- CCleaner'ın diğer dillerdeki sayfalarının yerel kopyaları
- Yayına alma veya alan adı yapılandırması

Ücretsiz indirme ve ücretli plan düğmeleri CCleaner'ın resmi hedeflerine gider. Yerel testler bu düğmelere tıklamaz. Testler yalnızca hedef adresleri doğrular.

## 5. Teknik yapı

Çalışma alanında mevcut bir uygulama veya Git deposu yok. Bu nedenle bağımsız, statik bir web sayfası oluşturulacak.

- **HTML:** Anlamlı sayfa yapısı ve içerik.
- **CSS:** Görsel kurallar, renkler, düzen ve küçük ekran davranışı.
- **JavaScript:** Dil menüsü, plan içeriği, yorum kaydırıcısı ve gizlilik penceresi.
- **Yerel çalışma:** Python'ın standart `http.server` aracı.
- **Çalışma bağımlılıkları:** Ek paket yok.
- **Test:** `pytest` ve mevcut tarayıcı otomasyonu ile sayfa görevleri.

Plan fiyatları, özellikleri, sürüm bilgisi ve dış bağlantılar tek bir veri dosyasında tutulacak. Bu veriler 8 Ekim 2026 tarihli sayfa gözlemine dayanır. Fiyatlar ve sürüm bilgisi güncel olmayabilir. Bu nedenle içerik dosyasında gözlem tarihi bulunacak.

## 6. Sayfa bölümleri ve içerik

### Üst alan

CCleaner marka işareti, Ev için, İş için, İndirmek, Destek ve Hakkımızda bağlantıları yer alır. Sağda Türkçe dil düğmesi bulunur. Küçük ekranda gezinme menüsü açılıp kapanabilir.

### Ürün tanıtımı

Tek bir ana başlık, dört fayda, ücretsiz indirme düğmesi ve Pro düğmesi yer alır. 30 günlük para iade mesajı ve Mac, Android, iOS bağlantıları da görünür. Arka plan şekilleri CSS ile yapılır. Bu tasarım harici görsel sunucusuna bağlı olmaz.

### İstatistikler

Referansta görülen dört sayı bir renk şeridinde yer alır. Sayı ve iddialar içerik dosyasında tutulur. Bunlar ürün garantisi gibi sunulmaz.

### Planlar ve özellikler

Masaüstünde karşılaştırma için gerçek bir HTML tablosu kullanılır. Tablo bir açıklama, sütun başlıkları ve satır başlıkları içerir. Küçük ekranda aynı veri plan kartları olarak gösterilir. Kartlar her özellik için “Dahil” veya “Dahil değil” metnini gösterir.

8 Ekim 2026 tarihinde gözlenen fiyatlar:

| Plan | Cihaz | Süre | Gözlenen fiyat | Önceki fiyat |
|---|---:|---:|---:|---:|
| Ücretsiz | 1 bilgisayar | — | Ücretsiz | — |
| Professional | 1 bilgisayar | 1 yıl | 29,95 € | 44,95 € |
| Professional Plus | 3 cihaz | 1 yıl | 39,95 € | 64,95 € |

Professional için %33, Professional Plus için %38 indirim mesajı gözlendi. Professional Plus planı “En Hesaplı” etiketi taşır. Bu fiyatlar değişebilir. Uygulama kodu fiyatları güncel gerçekler olarak kabul etmez.

Gözlenen özellik matrisi:

| Özellik | Ücretsiz | Professional | Professional Plus |
|---|:---:|:---:|:---:|
| Gizlilik koruması | Evet | Evet | Evet |
| PC Sağlık Kontrolü | Evet | Evet | Evet |
| Bulut Sürücüsü Temizleyicisi | — | Evet | Evet |
| Driver Updater | — | Evet | Evet |
| Performans Optimizasyon Aracı | — | Evet | Evet |
| Yazılım Güncelleyici | — | Evet | Evet |
| Akıllı Temizlik | — | Evet | Evet |
| Tarayıcı geçmişini otomatik temizleme | — | Evet | Evet |
| Öncelikli müşteri desteği | — | Evet | Evet |
| PC, Mac ve Android için Pro | — | — | Evet |
| Silinmiş dosyaları geri alma | — | — | Evet |
| Sistem bilgisini inceleme ve izleme | — | — | Evet |

“Evet” ve “—” işaretleri renk veya ikon ile tek başına anlatılmaz. Her hücrenin erişilebilir adı plan ve özellik durumunu açıklar.

### Güvence, yorumlar ve puanlar

Para iade mesajı fiyat tablosunun ardından yer alır. Yorum kaydırıcısı üç gözlenen yorumu gösterir. Kullanıcı önceki, sonraki ve belirli yorum düğmelerini kullanabilir. Kaydırıcı otomatik dönmez. İnceleme puanları değişebilir. Bu puanlar da içerik dosyasında ve gözlem tarihiyle tutulur.

### Gereksinimler ve alt alan

Sistem gereksinimi, sürüm, yayın duyurusu ve sürüm geçmişi bağlantıları yer alır. Alt alan, referanstaki bağlantı gruplarını ve yasal bağlantıları içerir. Sayfa sonunda çerez ayarları düğmesi bulunur.

## 7. Etkileşimler

### Dil menüsü

Dil düğmesi menüyü açar ve kapatır. Menüde Türkçe seçili görünür. Diğer dil bağlantıları CCleaner'ın resmi yerelleştirilmiş sayfalarına gider. Menü klavye odağına uygundur. Escape menüyü kapatır ve odağı düğmeye döndürür.

### Yorum kaydırıcısı

Önceki, sonraki ve doğrudan seçim düğmeleri etkin yorumu değiştirir. Düğmeler erişilebilir ad taşır. Etkin konum ekran okuyucuya bildirilir. Otomatik hareket yoktur.

### Gizlilik tercihleri penceresi

Pencere gerekli, tercih, performans ve pazarlama seçeneklerini gösterir. Gerekli çerezler açık ve değiştirilemez görünür. Diğer seçimler yalnızca yerel tarayıcıda saklanır. Bu prototip çerez veya izleme hizmeti başlatmaz.

Pencere açıldığında odak pencereye geçer. Klavye odağı pencere içinde kalır. Escape veya Kapat düğmesi pencereyi kapatır ve odağı açan düğmeye döndürür. Seçim yerel olarak saklanır.

### Plan düğmeleri

Ücretsiz düğmesi gözlenen resmi indirme adresine gider. Professional ve Professional Plus düğmeleri resmi CCleaner satın alma sayfasına gider. Dış bağlantılar açıkça belirtilir ve güvenli bağlantı özellikleri kullanır.

## 8. Görsel sistem

Referansın açık arka planı, koyu metni, mavi vurgusu ve Pro düğmesindeki sarı-turuncu renk geçişi korunur. Görsel kurallar CSS değişkenleriyle tanımlanır.

- **Ana mavi:** yaklaşık `#3D6FE8`
- **Ana metin:** yaklaşık `#333333`
- **Açık yüzey:** `#F5F7FC`
- **Pro düğmesi:** sarıdan turuncuya geçiş
- **Yazı tipi:** Roboto varsa Roboto; yoksa sistem sans-serif yazı tipi
- **Odak:** tüm etkileşimli öğelerde görünür, yüksek kontrastlı çerçeve
- **Hareket:** gereksiz animasyon yok; sistemin hareket azaltma ayarı dikkate alınır

Renk değerleri ilk görsel denemede ekran görüntüsü ile karşılaştırılır. Son değerler kodda merkezi değişkenlerde tutulur.

## 9. Küçük ekran ve uzun içerik

- 1280 piksel geniş masaüstünde üç planlı karşılaştırma tablosu gösterilir.
- 768 piksel geniş tablette sütunlar okunabilir kalır; gerekirse tablo kendi alanında kayar.
- 390 ve 320 piksel geniş telefonda plan kartları tek sütuna iner.
- Sayfa yatay taşma üretmez. Tablo dışındaki içerik 320 CSS pikselde sarılır.
- Türkçe uzun sözcükler ve büyütülmüş metin kesilmez.
- Düğmeler dokunma ve klavye ile kullanılabilir boyutta olur.
- Dar ekranda görsel süsler metnin önüne geçmez.

## 10. Erişilebilirlik

- Belge dili `tr` olur.
- Sayfada tek bir `h1` kullanılır; alt başlıklar sırayı korur.
- Atla bağlantısı, üst alan, gezinme, ana içerik ve alt alan bulunur.
- Plan tablosunda sütun ve satır başlıkları doğru işaretlenir.
- Durumlar yalnızca renkle veya ikonla açıklanmaz.
- Klavye odağı açıkça görünür.
- Dil menüsü, mobil menü, yorum kaydırıcısı ve gizlilik penceresi klavye ile çalışır.
- Görseller bilgi taşımıyorsa ekran okuyucudan gizlenir. Bilgi taşıyan görseller açıklama alır.
- Hareket azaltma tercihi dikkate alınır.

Bu kararlar W3C'nin [tablo yönergesi](https://www.w3.org/WAI/tutorials/tables/), [sayfa bölgeleri yönergesi](https://www.w3.org/WAI/ARIA/apg/practices/landmark-regions/), [kaydırıcı örüntüsü](https://www.w3.org/WAI/ARIA/apg/patterns/carousel/) ve [320 CSS pikselde yeniden akış kılavuzu](https://www.w3.org/WAI/WCAG21/Understanding/reflow) ile uyumludur.

## 11. Güvenlik ve veri

- Prototip ödeme veya kişisel bilgi istemez.
- Yerel çerez ayarları dışında veri saklanmaz.
- Üçüncü taraf analiz veya reklam kodu eklenmez.
- Harici düğmeler resmi CCleaner alan adlarını kullanır.
- Harici bağlantılar uygun `rel` güvenlik değerlerini taşır.
- İçerik ve sayfa çalışması harici font veya görsel hizmetine bağlı olmaz.

## 12. Test ve kabul ölçütleri

### Otomatik testler

`pytest` ve gerçek tarayıcı ile şu durumlar kontrol edilir:

1. Sayfa Türkçe belge dili ve anlamlı sayfa başlığı taşır.
2. Bir ana başlık ve gerekli sayfa bölgeleri bulunur.
3. Üç plan, gözlenen fiyatlar ve özellikler görünür.
4. Ücretsiz ve ücretli düğmeler doğru resmi hedeflere sahiptir.
5. Plan karşılaştırma başlıkları ekran okuyucuya açıktır.
6. Dil menüsü açılır, kapanır ve klavyeyle kullanılabilir.
7. Yorum düğmeleri doğru yorumu gösterir.
8. Gizlilik penceresi açılır, seçimi saklar ve odağı geri verir.
9. 1280, 390 ve 320 piksel genişliklerde sayfa yatay taşma üretmez.
10. Uzun Türkçe metinler kesilmez veya üst üste binmez.

### Tarayıcı karşılaştırması

Yerel sayfa ve referans aynı masaüstü boyutunda gözle karşılaştırılır. Hero, fiyat alanı, yorumlar ve alt alan ayrı ayrı incelenir. Sonra aynı görevler 390 ve 320 piksel genişlikte denenir.

Görev kontrolü şu sorulara yanıt verir:

- Kullanıcı 1 bilgisayar için yıllık Pro fiyatını bulur mu?
- Kullanıcı 3 cihaz planını ve fiyatını ayırt eder mi?
- Kullanıcı ücretsiz indirme düğmesini bulur mu?
- Kullanıcı para iade bilgisini bulur mu?
- Kullanıcı gizlilik penceresini klavyeyle açıp kapatır mı?
- Kullanıcı yorumlar arasında klavyeyle geçiş yapar mı?

“Daha iyi kullanılabilirlik” iddiası, kullanıcı çalışması yapılmadan kanıtlanmış sayılmaz. Bu çalışma sayfa yapısı, görev testi, klavye erişimi ve dar ekran davranışında doğrulanabilir iyileştirmeleri ölçer.

### Görsel kabul

- Üst alan ve hero, referansın sırasını ve ana renklerini korur.
- Ücretsiz ve Pro eylemleri görsel olarak ayrılır.
- En Hesaplı plan açıkça görünür.
- 320 piksel genişlikte yatay kaydırma gerekmeyen bir sayfa elde edilir.
- Odak, metin ve düğme kontrastı görünür ve okunur kalır.

## 13. Belirsizlik ve riskler

- Fiyat, indirim, ürün sürümü, puan ve ürün iddiaları değişebilir. Bunlar gözlem tarihiyle birlikte tek içerik dosyasında tutulur.
- Resmi sayfanın mobil görünümü bu incelemede doğrudan ölçülmedi. Mobil tasarım, WCAG yeniden akış gereksinimine ve plan karşılaştırma görevine göre hazırlanır.
- Bazı görsel marka öğeleri yerel CSS ile yeniden oluşturulur. Bu öğeler referansla tam piksel eşleşmesi sağlamayabilir.
- Harici satın alma sayfası yerel testin parçası değildir.

## 14. Sonraki aşama

Kullanıcı bu tasarım belgesini inceler. Onaydan sonra ayrı bir uygulama planı yazılır ve incelenir. Kodlama ancak bu incelemeler tamamlandıktan sonra başlar.
