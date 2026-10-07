# CCleaner Pro Plus Uygulaması — Tasarım Belgesi

**Durum:** Uygulama kapsamı  
**Tarih:** 8 Ekim 2026  
**Özellik kaynağı:** [CCleaner Türkiye indirme sayfası](https://www.ccleaner.com/tr-tr/ccleaner/download)

## Amaç

CCleaner Pro Plus özelliklerini kullanan, Türkçe ve etkileşimli bir bakım uygulaması arayüzü oluştur. Bu çıktı fiyat ve plan seçme sayfası değildir. Kullanıcı uygulamanın ana bakım görevlerini menüden açıp tamamlayabilmelidir.

Uygulama tarayıcıda çalışan bir prototiptir. Tarayıcı, gerçek Windows dosyalarına, sürücülere veya kurulu programlara güvenli erişim sağlamaz. Bu nedenle tarama, güncelleme, bulut temizliği ve kurtarma akışları belirgin örnek veriler kullanır. Bu akışlar kullanıcının bilgisayarındaki verileri değiştirmez.

## Kullanıcı görevleri

1. Health Check ile gizlilik, alan, hız ve güvenlik sonuçlarını inceler.
2. Özel Temizleme ile örnek sistem ve tarayıcı kategorilerini seçer, analiz eder ve sonucu gözden geçirir.
3. Performans Optimizasyonu ekranında başlangıç uygulamalarını uykuya alır veya uyandırır.
4. Sürücü Güncelleyici ekranında sürücü durumlarını inceler, seçer ve örnek güncelleme akışını tamamlar.
5. Yazılım Güncelleyici ekranında güncel olmayan uygulamaları seçer ve örnek güncelleme sonucunu görür.
6. Bulut Sürücüsü Temizleyicisi ekranında Google Drive ve OneDrive örnek dosyalarını boyut, yaş ve kopya durumuna göre inceler.
7. Akıllı Temizlik ayarlarında tarayıcı kapanınca temizleme ve otomatik bakım seçeneklerini yönetir.
8. Pro Plus içindeki Recuva ve Speccy yardımcı uygulamalarını ayrı ekranlardan açar.
9. Yardım ve abonelik bilgisine ulaşır.

## Kaynakta doğrulanan ürün kapsamı

Türkiye sayfası Professional Plus için 3 cihaz lisansı ve PC, Mac, Android için Pro kapsamı bildirir. Özellik listesi Health Check, gizlilik koruması, PC Sağlık Kontrolü, Bulut Sürücüsü Temizleyicisi, Driver Updater, Performans Optimizasyonu, Yazılım Güncelleyici, Akıllı Temizlik, tarayıcı kapanınca geçmiş temizliği, öncelikli destek, silinen dosyaları kurtarma ve sistem bilgisini incelemeyi içerir.

Resmî yardım kaynakları şu akışları açıklar:

- Health Check: Privacy, Space, Speed ve Security kategorileri; tarama, sonuçları gözden geçirme ve optimize etme.
- Custom Clean: kategori seçimi, analiz, dosya sonuçları, temizleme ve sonuç bildirimi.
- Driver Updater: tarama, sürücü ayrıntısı, seçme ve güncelleme; gerçek sürücü değişimi yedekleme ve geri alma gerektirir.
- Software Updater: Outdated/Up-to-date listeleri, seçim, güncelleme ve uygulama başına sonuç.
- Performance Optimizer: arka plan uygulamalarını seçme, uykuya alma ve gerektiğinde uyandırma.
- Cloud Drive Cleaner: bulut dosyalarını büyük, eski ve yinelenen öğelere göre bulma.
- Smart Cleaning: eşik veya zamanlama ile bakım ve tarayıcı kapanınca temizlik.
- Recuva: dosya türü/konumu seçme, normal veya derin tarama, kurtarılabilirlik incelemesi ve farklı bir hedefe kurtarma.
- Speccy: CPU, anakart, RAM, GPU ve sıcaklık bilgileri; sistem özeti dışa aktarma.

Recuva ve Speccy, CCleaner içinde yer alan sekmeler değildir. Pro Plus ile verilen ayrı ürünlerdir. Arayüz bunları “Pro Plus uygulamaları” bölümünde ayrı modüller olarak gösterir. Yardım sayfalarının bazıları eski sürüm menülerini anlatır. Bu nedenle tasarım, yardım sayfalarındaki tam menü konumunu CCleaner 7 ekranı olarak sunmaz.

Kaynaklar:

- [CCleaner Türkiye indirme sayfası](https://www.ccleaner.com/tr-tr/ccleaner/download)
- [Health Check](https://support.ccleaner.com/articles/en_US/Master_Article/what-is-health-check)
- [Custom Clean sonuçları](https://support.ccleaner.com/articles/en_US/Master_Article/custom-clean-s-analysis-and-results-function)
- [Driver Updater](https://support.ccleaner.com/articles/en_US/Master_Article/what-is-driver-updater)
- [Software Updater](https://support.ccleaner.com/articles/en_US/Master_Article/how-does-the-software-updater-work)
- [Performance Optimizer](https://www.ccleaner.com/ccleaner/performance-optimizer)
- [Cloud Drive Cleaner](https://www.ccleaner.com/ccleaner/cloud-drive-cleaner)
- [Smart Cleaning](https://support.ccleaner.com/articles/en_US/Master_Article/what-is-the-smart-cleaning-feature)
- [Recuva sihirbazı](https://support.ccleaner.com/articles/en_US/Master_Article/using-the-recuva-wizard)
- [Recuva ile dosya kurtarma](https://support.ccleaner.com/articles/en_US/Master_Article/recovering-your-files)
- [Speccy](https://www.ccleaner.com/tr-tr/speccy)

## Sayfa yapısı

### Uygulama kabuğu

- Sol gezinme alanı ve CCleaner marka işareti
- Cihaz etiketi: “Örnek cihaz · Windows 11”
- Pro Plus lisans durumu ve 3 cihaz bilgisi
- Bildirim alanı, yardım bağlantısı ve ayarlar
- Ana içerik alanında etkin araç
- Telefonda daralan veya açılır gezinme menüsü

### Araçlar

Sol menüde şu ekranlar bulunur:

1. Sağlık Kontrolü
2. Özel Temizleme
3. Performans Optimizasyonu
4. Sürücü Güncelleyici
5. Yazılım Güncelleyici
6. Bulut Sürücüsü Temizleyicisi
7. Akıllı Temizlik
8. Recuva — dosya kurtarma
9. Speccy — sistem bilgisi
10. Ayarlar

### Sağlık Kontrolü

Özet kartı son kontrol durumunu ve dört kategori kartını gösterir: Gizlilik, Alan, Hız ve Güvenlik. “Tara” işlemi aşama ve ilerleme bildirir. Sonuçlar sayı, alan ve açıklama içerir. Kullanıcı kategori ayrıntılarını açabilir, seçimi değiştirebilir, işlemi iptal edebilir ve örnek optimize işlemini başlatabilir. Sonuç ekranı hangi örnek değişikliğin yapıldığını açıklar.

### Özel Temizleme

Tarayıcı, sistem ve uygulama grupları seçim kutularıyla listelenir. Kullanıcı önce “Analiz et” işlemini çalıştırır. Sonuç ekranı kategoriye göre öğe sayısını, alanı ve temizlenecek örnek öğeleri gösterir. “Temizlemeyi çalıştır” işleminden önce seçimler gözden geçirilebilir. Saklanacak çerezler örnek bir izin listesinde kalır.

### Diğer araçlar

- **Performans:** başlangıç ve arka plan uygulaması satırları; “Uykuya al” ve “Uyandır” durumları.
- **Sürücü:** örnek aygıt, kurulu sürüm, önerilen sürüm, ayrıntı, seçim, atlama, örnek güncelleme sonucu ve geri alma bilgisi.
- **Yazılım:** Güncel olmayan/Güncel sekmeleri, seçili uygulama güncellemesi, ilerleme, hata ve yeniden başlatma gerektiren durum.
- **Bulut:** Google Drive ve OneDrive seçimi; büyük, eski ve yinelenen örnek dosyalar; seçimi temizleme öncesi gözden geçirme.
- **Akıllı Temizlik:** tarayıcı kapanınca temizlik, boş alan eşiği ve günlük/haftalık/başlangıç zamanlaması.
- **Recuva:** dosya türü ve konum seçimi, normal/derin tarama, kurtarılabilirlik durumu ve örnek dosyayı seçilen farklı hedefe kurtarma.
- **Speccy:** sistem özeti, CPU, anakart, bellek, grafik ve sıcaklık bölümleri; örnek raporu JSON olarak dışa aktarma.
- **Ayarlar:** görünüm, dil, bildirim ve örnek cihaz bilgisi.

## Veri ve güvenlik

- Örnek cihaz ve dosya verileri uygulama içinde sabittir.
- Uygulama yerel dosya sistemini, kurulu uygulamaları veya gerçek bulut hesaplarını taramaz.
- Güncelleme, temizleme ve kurtarma işlemleri gerçek sistem değişikliği yapmaz.
- Ekranlarda “Örnek veri” durumu görünür. İşlem sonucu da prototip olduğunu açıklar.
- Üçüncü taraf analiz, reklam, hesap veya ödeme kodu eklenmez.
- Ayarlar ve son görünüm `localStorage` içinde saklanabilir. Kişisel bilgi saklanmaz.
- Dış destek bağlantısı CCleaner'ın resmî yardım alan adına gider.

## Görsel sistem

Uygulama masaüstü bakım yazılımı görünümü kullanır: sabit sol menü, açık gri çalışma alanı, beyaz kartlar, koyu metin ve CCleaner mavisi/yeşili vurgular. Tehlikeli veya geri alınamaz işlemler ana eylem rengiyle aynı gösterilmez. Başarı, bekleme ve hata durumları metin ve ikonla birlikte anlatılır.

Tasarım değişkenleri yazı tipi, boşluk, köşe yuvarlaklığı, gölge ve renkleri merkezi olarak tanımlar. Harici görsel ve yazı tipi sunucusu gerekmeyecek. Simge çizimleri yerel SVG kullanır.

## Erişilebilirlik ve küçük ekran

- Sayfa dili `tr`, tek ana başlık ve etiketli `header`, `nav`, `main` bölgeleri kullanır.
- Tüm araçlar klavyeyle açılır; seçili menü öğesi `aria-current` ile açıklanır.
- İşlem durumu metin ve canlı bildirim bölgesiyle duyurulur.
- Pencereler erişilebilir ada, klavye odağı yönetimine ve Escape ile kapanmaya sahiptir.
- Düğmelerin erişilebilir adları eylemi ve bağlamı açıklar.
- 1280 piksel masaüstünde sol menü ve çalışma alanı yan yanadır.
- 768 piksel tablette menü daralır; içerik tek sütuna uyum sağlar.
- 390 ve 320 piksel telefonda gezinme açılır düğmeye dönüşür; kartlar tek sütuna iner.
- 320 CSS pikselde yatay taşma olmaz. Türkçe uzun sözcükler ve açıklamalar kesilmez.
- `prefers-reduced-motion` etkinse gereksiz hareket devre dışı kalır.

## Test ve kabul ölçütleri

Gerçek tarayıcı testleri `pytest` ve Playwright ile çalışır. Testler örnek akışları doğrular; kullanıcı bilgisayarında işlem yapmaz.

Kabul ölçütleri:

1. Uygulama açıldığında Sağlık Kontrolü görünür.
2. Menüde bütün Pro Plus araçları bulunur; Recuva ve Speccy ayrı uygulama olarak işaretlenir.
3. Health Check taraması ilerleme ve dört kategori sonucu gösterir.
4. Özel Temizleme kategori seçimi, analiz, gözden geçirme ve tamamlandı durumlarını gösterir.
5. Performans, sürücü ve yazılım güncelleme akışları kendi durumlarını değiştirir.
6. Bulut aracı Google Drive ve OneDrive örneklerini filtreler.
7. Smart Cleaning ayarları kapanıp açıldıktan sonra korunur.
8. Recuva akışı dosya türü/konum, derin tarama ve ayrı hedefe kurtarma adımlarını gösterir.
9. Speccy sistem özetini gösterir ve örnek raporu dışa aktarır.
10. Klavye, dar ekran, uzun Türkçe metin ve hata/iptal durumları kullanılabilir.
11. Tüm işlemler örnek veriyle çalışır; gerçek dosya veya aygıt değişikliği olmaz.

## Kaynak belirsizliği

Türkiye sayfası fiyat ve özellikleri zaman içinde değişebilir. Yardım makalelerinin bazıları eski uygulama sürümlerine aittir. Bu tasarım, özellik ve görev akışlarını kullanır; eski menü yerleşimini güncel CCleaner 7 arayüzü olarak kopyalamaz. Bu tarayıcı prototipi, Windows uygulamasının gerçek işletim sistemi erişimini taklit etmez.
