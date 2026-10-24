# 10 persona × 10 görev (2026-10-24)

Her görev bir KULLANICI HEDEFİDİR; uygulamada karşılığı olup olmadığı raporun konusudur. Rapor dosyası: `NN-ad.md`.

## 01 · Ayşe Hanım — `01-ayse.md`
64 yaşında emekli öğretmen, 2019 MacBook Air, 128 GB disk dolu, teknolojiyle arası zayıf, "yanlış bir şey silerim" korkusu var, büyük yazı ister, İngilizce bilmez.
1. Uygulamayı ilk kez açıp ne işe yaradığını ve neye dokunmayacağını anlamak (ilk açılış metinleri; kendiliğinden tarama başlamaması).
2. "Bilgisayarım yavaş, ne yapayım?" — tek bir ana eylemle güvenli bir tarama başlatmak.
3. Tarama sonucunda hangi dosyaların silineceğini sade dille anlamak (kategori açıklamaları, boyut gösterimi).
4. Yalnız bir kategoriyi seçip öbürlerini korumak.
5. Temizlik onay penceresini okuyup Çöp'e taşıma ile kalıcı silme arasındaki farkı anlamak; yanlışlıkla kalıcı silme seçmemek.
6. Yanlışlıkla temizlediği bir dosyayı geri getirmek (Çöp'ten geri alma yönlendirmesi).
7. Temizlikten sonra ne kadar yer kazandığını görmek ve sonuca güvenmek (sonuç bandı, istatistik doğruluğu).
8. Yazıyı/ekranı büyütmek, pencereyi küçültünce de okunur kalması (Ayarlar, yakınlaştırma, compact genişlik).
9. İzin penceresi (Tam Disk Erişimi) çıktığında ne yapacağını anlamak; "Vazgeç" deyince uygulamanın bozulmaması.
10. Uygulamayı kapatıp açınca tercihlerinin korunduğunu ve arka planda hiçbir şeyin kendiliğinden silinmediğini doğrulamak.

## 02 · Mert — `02-mert.md`
21 yaşında bilgisayar mühendisliği öğrencisi, 256 GB MacBook Pro, disk %95 dolu, İndirilenler çöplük, çok film/oyun dosyası var.
1. "Disk neden dolu?" — en büyük 10 klasör/dosyayı görsel olarak bulmak (Disk Haritası).
2. Disk Haritası'nda bir klasöre inip içindeki en büyük dosyayı bulmak ve yol çubuğuyla geri dönmek.
3. 30 günden eski İndirilenler dosyalarını listeleyip seçerek temizlemek (Derin Analiz).
4. Desktop/Documents/Movies'te 500 MB'tan büyük dosyaları bulmak; eşiği değiştirebilmek.
5. Çöp'ün boyutunu ölçmek ve boşaltmak (Tam Disk Erişimi akışı dahil).
6. Harici SSD'deki (başka cihaz) büyük dosyaları analiz etmek ve silmeyi denemek (analiz-yalnız davranışı anlaşılır mı).
7. 100+ öğeyi toplu seçip taşımak (Disk Haritası toplu seçim, ⌘A, ek uyarı).
8. Silmeden önce bir dosyayı Finder'da göstermek ya da Hızlı Bakış ile açmak.
9. Sonuç listelerini boyuta/tarihe/ada göre sıralamak, filtrelemek, aramak.
10. Temizlikten sonra disk doluluk yüzdesinin gerçekten düştüğünü doğrulamak (Genel Bakış göstergesi; Çöp/APFS anlık görüntü gecikmesinin açıklanması).

## 03 · Selin — `03-selin.md`
34 yaşında serbest video editörü/fotoğrafçı, 2 TB Mac Studio + harici SSD'ler, Final Cut/Premiere/Lightroom, büyük Fotoğraflar kitaplığı.
1. Seçtiği proje klasöründe çift dosyaları bulmak (Çift Dosyalar).
2. Hangi kopyanın saklanacağını kontrol etmek/değiştirmek (varsayılan "saklanacak" mantığı ve kullanıcı seçimi).
3. Çift dosyaları silmeden önce önizleyip karşılaştırmak (küçük resim, boyut, tarih, tam yol).
4. Benzer ama aynı olmayan fotoğrafları (RAW+JPG, seri çekim) bulmak — tam çift ile benzer ayrımı (Fotoğraflar).
5. Fotoğraflar.app kitaplığını (.photoslibrary paketi) bozmadan analiz etmek ya da ona dokunulmayacağını anlamak.
6. Final Cut/Premiere/Lightroom/DaVinci önbellek ve render dosyalarını bulup temizlemek.
7. Harici diskteki klasörü Finder seçiciyle seçip analiz etmek; hard link/alias davranışı.
8. 100 binden fazla dosyalı bir klasörde taramanın ilerlemesini görmek, iptal etmek; uygulamanın donmaması.
9. Birden çok klasörü aynı anda taramak (çoklu kök) ve sonuçları birleştirmek.
10. Sonuç listesini müşteriye/kendine rapor olarak dışa aktarmak (CSV/metin/yazdır).

## 04 · Kaan — `04-kaan.md`
29 yaşında backend/iOS geliştirici; Xcode, Homebrew, Docker, node_modules, çok sayıda simülatör.
1. Xcode DerivedData, Archives, iOS DeviceSupport ve simülatör verilerini bulup temizlemek.
2. Homebrew, npm/yarn/pnpm, pip, cargo, gradle önbelleklerini görüp temizlemek.
3. Docker Desktop disk imajı/kullanılmayan imajlar için yönlendirme almak.
4. Proje klasörlerinde eski `node_modules`/`target`/`build` dizinlerini toplu bulmak.
5. Gizli (nokta) klasörleri (`~/.cache`, `~/.npm`, `~/.gradle`) taratmak — kişisel köklerde noktalı girdiler atlanıyor: bu kasıtlı mı, geliştirici bunu nasıl anlar.
6. Temizlenecek yolların tam listesini tam yolla görmek ve kopyalamak; kuralları denetlemek.
7. Kalıcı silmeyi seçip onaydaki uyarıları ve ön denetim reddini ("hiçbir şey silinmedi") anlamak.
8. Komut satırından/otomasyondan çağırmak (CLI, AppleScript, Kısayollar) — başsız kullanım.
9. Bir yolu/kategoriyi "asla silme" listesine (hariç tutma) eklemek.
10. Açık kaynak katkıcısı olarak yeni bir temizlik kuralı (özel yol) eklemek; kuralların bir yapılandırmadan yönetilebilmesi.

## 05 · Dr. Elif — `05-elif.md`
41 yaşında aile hekimi, hasta verisi var, gizliliğe duyarlı, klinikte ortak kullanılan Mac.
1. Tarayıcı geçmişi, çerez ve önbelleği (Safari, Chrome, Firefox) temizlemek; kaç öğe/boyut olduğunu anlamak.
2. Oturum çerezlerini (giriş yapılı kalması gereken siteler) korumak — çerez koruması ne yapıyor, site bazında istisna var mı.
3. Tarayıcı açıkken temizlemeyi denemek — kilitli tarayıcı davranışı ve mesajın anlaşılırlığı.
4. Hassas bir belgeyi güvenli silmek (SecureDelete) — SSD/APFS uyarısı, FileVault önerisi, anlaşılırlık.
5. Uygulamanın hiçbir veriyi ağa göndermediğini doğrulamak (CSP, ağ API'si yok, telemetri yok, gizlilik metni).
6. Yerel istatistik kaydını kapatmak/silmek ve verinin nerede saklandığını görmek.
7. Son kullanılan dosyalar, Finder/Spotlight/Hızlı Bakış önbelleği gibi iz kayıtlarını temizlemek.
8. Çöp'ü güvenli boşaltmak ve geri alınamayacağını anlamak.
9. Tarayıcı indirme geçmişi, form doldurma ve parola kayıtlarına DOKUNULMADIĞINI doğrulamak.
10. Temizlik sonrası "ne zaman ne silindi" kaydı (denetim günlüğü) — olması ile gizlilikle çelişkisi.

## 06 · Okan — `06-okan.md`
47 yaşında kurum BT yöneticisi, 40 Mac, MDM, güvenlik denetimi yapıyor.
1. Yetkili yardımcının durumunu görmek: kayıtlı/kayıtsız/onay bekliyor.
2. "Arka planda izin ver" onayı yokken sistem konumu temizlemeyi denemek — izin penceresi akışı (K9).
3. `/Library/Caches` ve `/Library/Logs` altı boyutlarını ölçmek ve satırları görmek (Sistem konumları).
4. Sistem konumundan bir öğeyi silmek — parola/Touch ID isteği (K8), iptal ve süresi dolan yetki durumu.
5. Uygulama güncellenince/yeniden kurulunca yardımcı kaydının bayatlaması ve onarımı (`repair_helper`).
6. MDM ile dağıtım: imzalama/noter onayı, paket kimliği, izin ön tanımı (PPPC) uyumu.
7. Sorun tanılama: günlük dosyası, hata kodları, destek paketi dışa aktarma.
8. Yardımcı soket sınırı: yalnız yönetici kullanıcı; standart kullanıcı denemesinde ne olur, mesajı ne.
9. Güvenlik modelini belgeden doğrulamak: AGENTS.md/docs ile kodun birebir uyumu (yetki kuralı, `com.apple*` reddi, ≥2 bileşen kuralı).
10. Toplu/uzaktan yönetim: ayarları (varsayılan silme biçimi, eşikler) yönetilen tercih/yapılandırma profiliyle kilitlemek.

## 07 · Zeynep — `07-zeynep.md`
38 yaşında öğretmen, ev kullanıcısı; çok uygulama deniyor ve kaldırıyor, Mac'i 6 yıldır kullanıyor.
1. Kurulu uygulamaları boyuta göre sıralı listelemek ve süzmek (Tümü/Kullanıcı/Sistem).
2. Bir uygulamayı seçip kaldırmak (onay) ve ardından artık dosyaları (kalıntılar) görüp temizlemek.
3. Uygulama hâlâ yerindeyken kalıntı temizliğinin reddedilmesi ve nedeninin anlatılması.
4. Elle Çöp'e attığı bir uygulamanın kalıntılarını bulmak (paket kimliği artık elde yok).
5. Kaldırmadan önce uygulamanın toplam kapladığı alanı (uygulama + Library verisi) görmek.
6. Hangi uygulamaların uzun süredir kullanılmadığını görmek.
7. Başlangıçta açılan uygulamaları görmek ve birini kapatmak (Başlangıç, `launchctl`).
8. Apple uygulamaları/korunan öğeler için neden "Kaldır" olmadığını anlamak.
9. Mac App Store uygulamaları, sandbox `Containers` ve `Group Containers` kalıntıları.
10. Kaldırma sonucunu (başarılı/hatalı öğeler) bir özetle görmek ve sonradan geri alınabilirliği (Çöp).

## 08 · Burak — `08-burak.md`
26 yaşında oyuncu/performans meraklısı, 16 GB RAM, sürekli kasma yaşıyor, menü çubuğu araçlarını sever.
1. Sistem İzleme ile anlık CPU/RAM/SSD durumunu görmek; yenilemenin otomatik mi elle mi olduğunu anlamak.
2. CPU/RAM'i en çok tüketen süreçleri adıyla görmek ve kapatmak.
3. SSD sağlığı, sıcaklık, fan ve pil bilgilerine ulaşmak (SMC sensörleri).
4. Açılışta çalışan LaunchAgent/Daemon'ları listelemek, gereksizi kapatmak; ne olduklarını anlamak (Apple/üçüncü taraf ayrımı).
5. Bir başlangıç öğesini kapatıp geri açmak; değişikliğin ne zaman etkili olduğunu bilmek.
6. Haftalık otomatik temizlik zamanlamak — AGENTS "kullanıcı başlatır" ilkesiyle uyum.
7. Menü çubuğu simgesinden hızlı durum görmek/tarama başlatmak.
8. Disk eşiği aşılınca bildirim almak (Ayarlar'daki eşikler ne işe yarıyor).
9. Uygulamayı 24 saat açık bırakınca Sistem İzleme'nin CPU/bellek maliyeti; arka planda yoklama davranışı.
10. İstatistikler ekranında zaman içinde kazanılan alanı ve geçmiş temizlikleri incelemek.

## 09 · Deniz — `09-deniz.md`
33 yaşında görme engelli yazılım testçisi; VoiceOver + klavye kullanıyor, ışığa duyarlı (koyu mod), hareket hassasiyeti var.
1. Yalnız klavyeyle (Tab/Shift-Tab/Enter/Boşluk/Esc) tüm ekranlar arasında gezinmek.
2. VoiceOver ile sol menüde ekran adını ve aktif ekranı duymak; ekran değişince odak ve duyuru (h1 odağı, `aria-live`).
3. Tarama ilerlemesinin ve sonucunun ekran okuyucuya duyurulması (`progressbar`, `aria-live`).
4. Onay penceresinde odak tuzağı, Esc ile kapatma, açılış/kapanışta odağın doğru geri dönmesi.
5. Disk Haritası treemap'inin (SVG) klavye ve ekran okuyucuyla kullanımı (`listbox`, roving tabindex; liste alternatifi).
6. "Hareketi azalt" sistem tercihi ve uygulama içi ayar: animasyonlar gerçekten kapanıyor mu.
7. Koyu/açık mod ve yüksek karşıtlık: renk karşıtlık oranları, durumun yalnız renkle verilmemesi.
8. Pencereyi çok daraltmak (compact) ve yazı boyutunu büyütmek: taşma, kırpılma, yatay kaydırma.
9. Odak halkasının görünürlüğü, tıklama hedef boyutları, devre dışı düğmelerin nedeninin anlatılması.
10. Hata/başarı mesajlarının (bant, toast) süresi, okunabilirliği ve ekran okuyucu erişimi; Türkçe etiketlerin tutarlılığı (eksik `aria-label`, yalnız ikonlu düğmeler).

## 10 · Cem — `10-cem.md`
36 yaşında eski Windows/CCleaner Pro kullanıcısı, 8 yıllık alışkanlık, ilk Mac'i.
1. CCleaner'daki "Özel Temizlik" gibi kategori/alt kategori seçimi yapmak.
2. "Sağlık Kontrolü" benzeri tek tıkla genel kontrol — Genel Bakış ile karşılaştırmak.
3. Temizlik zamanlaması ("Planla"), otomatik çalıştırma, menü çubuğu.
4. Kayıt Defteri temizleyicisinin macOS karşılığı (plist/uygulama kalıntıları) anlaşılır mı; kapsam dışı olanların açık anlatımı.
5. Sürücü silici / boş alan silme muadili.
6. Yazılım Güncelleyici, Sürücü Güncelleyici, ağ araçları beklentisi (AGENTS'te kapsam dışı) — kullanıcıya nasıl anlatılıyor.
7. Ayarlar: dil seçimi (Türkçe/İngilizce), hariç tutma listesi, özel klasör ekleme.
8. Lisans/sürüm/yardım/destek/hakkında sayfası ve güncelleme denetimi (MacCare açık kaynak, lisanssız).
9. Raporlama: tarama sonuçlarını dışa aktarma; İstatistikler'in CCleaner "Temizlik geçmişi" ile karşılaştırması.
10. "Analiz Et → Temizle" iş akışı ile Mac'teki Tara → Seç → Onayla → Temizle akışının tutarlılığı; klavye kısayolları (⌘R, ⌘,) ve menü çubuğu öğeleri (Dosya/Düzen/Görünüm).
