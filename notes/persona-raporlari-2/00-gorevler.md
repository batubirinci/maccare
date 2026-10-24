# Persona turu 2 — 10 persona × 10 görev (2026-10-24)

11–15: UI/UX incelemeciler (ekranı açıp bakar, ölçer). 16–20: işlevsel testçiler (uygulamayı dener; sahte ev + taslak arka uç). Görev = hedef/senaryo; sonuç raporun konusu.

## 11 · Lale — `11-lale.md` · Görsel/UI tasarımcı
İkon ve arayüz tasarımcısı, 9 yıl; hiyerarşi, tipografi, renk ve boşluk ile tutarlılığa bakar.
1. Genel Bakış'ın ilk görünümü (1080×800): göz önce nereye gidiyor, birincil eylem belli mi?
2. Tipografi ölçeği: başlık/gövde/etiket boyutları, satır aralığı, 10–12 px metinlerin okunurluğu, ekranlar arası tutarlılık.
3. Renk anlamları (mercan, turkuaz, sarı, mavi, kırmızı): başarı/uyarı/tehlike ekranlar boyunca tutarlı mı, kırmızı yalnız tehlikede mi?
4. Kart ve ızgara düzeni: hizalama, iç boşluk, kart yüksekliği dengesizliği, boş alanlar (11 ekranın hepsi).
5. Simge ve illüstrasyon dili: maskot ve simgeler aynı stilde mi, anlamları net mi?
6. Düğme sistemi: birincil/ikincil/tehlike/devre dışı görünümleri tutarlı mı, tıklanabilir olduğu belli mi?
7. Disk Haritası treemap'inin görsel okunabilirliği: tür-renk eşlemesi, etiket kırpılması, seçili/korunan durum, liste ile uyum.
8. Veri görselleştirme: Sistem İzleme göstergeleri ve İstatistikler KPI/grafik kartları doğru ve anlaşılır mı?
9. Aynı ekranın üç durumu (boş/ilerleme/sonuç): görsel kalite ve geçiş tutarlılığı.
10. Marka kimliği ("Warm Flat & Karakterli"): bir bakım aracına uyuyor mu, ilk 5 saniye izlenimi, 11 ekran dil bütünlüğü.

## 12 · Tuna — `12-tuna.md` · UX araştırmacısı / bilgi mimarisi
Kullanılabilirlik uzmanı; akışları, sezgisel inceleme ve görev başarı yollarını ölçer.
1. İlk kullanım: açılıştan ilk başarılı temizliğe adım sayısı ve engeller.
2. Gezinme ve bilgi mimarisi: gruplama mantığı; Genel Bakış ile Hızlı Temizlik ayrımı anlaşılır mı?
3. Nielsen sezgisel inceleme: sistem durumu görünürlüğü, kullanıcı kontrolü (iptal/geri alma), hata önleme — ekran başına bulgular.
4. Onay ve geri alınamaz eylemler: onay penceresinin yeterliliği, varsayılanlar, yanlış tıklama önleme.
5. Hata ve boş durumlar: sonuçsuz tarama, izin yok, iptal, disk dolu — kullanıcı ne yapacağını biliyor mu?
6. İzin akışı (Tam Disk Erişimi ve arka plan onayı): pencerelerin anlaşılırlığı, vazgeç/devam yolları.
7. Seçim modeli: tek dokunuş, çift tık, ⌘A, "Tümünü seç" — ekranlar arası tutarlılık ve keşfedilebilirlik.
8. İlerleme ve bekleme: uzun taramalarda geri bildirim, iptal, belirsizlik.
9. Sonuç sonrası: temizlik bitince kullanıcıya ne söyleniyor, sonraki adım var mı, "kazanılan alan"a güven.
10. Güven ve kontrol: yerel-yalnız mesajı, "ne silinecek" şeffaflığı; görev tamamlamayı en çok engelleyen 5 UX sorununun sıralaması.

## 13 · Defne — `13-defne.md` · Etkileşim ve hareket tasarımcısı
Mikro etkileşim ve durum tasarımı uzmanı; hover/odak/busy/sonuç durumlarına ve animasyona bakar.
1. Ekranlar arası geçiş (çıkış → takas → giriş): hız, akıcılık, hızlı tıklamada davranış.
2. Düğme durum makinesi: normal/hover/basılı/odak/devre dışı/meşgul/sonuç — ana düğmelerde tutarlı mı?
3. Tarama başlat → ilerleme → sonuç animasyon ve geri bildirim zinciri (Genel Bakış, Tarayıcı, Çift Dosyalar).
4. Temizlik sonrası sonuç bandı ve sayaç animasyonu: süre, okunabilirlik, art arda tetiklemede çakışma.
5. "Hareketi azalt": uygulama ayarı ve sistem tercihi — hangi animasyonlar gerçekten kapanıyor (CSS + JS)?
6. Disk Haritası etkileşimi: tek/çift tık, Shift aralığı, ⌘A, klavye, ipucu, klasöre inme geçişi.
7. Onay penceresi açılış/kapanış hareketi, odak ve arka plan davranışı.
8. Onay kutuları, anahtarlar, çipler, açılır listeler (`<details>`), yapışkan çubuklar: mikro etkileşim kalitesi.
9. Ölü ya da gecikmeli hissettiren öğeler: tıklayınca geri bildirimi geç gelen/gelmeyen yerler.
10. Performans algısı: ilk yükleme, Sistem İzleme yoklaması, 300+ satırlık listede kaydırma (Playwright ile ölç).

## 14 · Barış — `14-baris.md` · Türkçe UX yazarı / mikro metin editörü
Ürün metni editörü; terminoloji, ton, imla ve güven veren uyarı dilini denetler.
1. Ekran başlıkları, alt başlıklar, düğme etiketleri: terminoloji tutarlı mı (temizle/sil/taşı/kaldır; tara/analiz/incele)?
2. Onay penceresi metinleri: net, korkutmayan ama dürüst mü; kalıcı/güvenli silme ve SSD/APFS notu.
3. Hata ve başarı mesajları: Türkçe mi, anlaşılır mı; arka uçtan sızan İngilizce hata dizileri var mı?
4. Boş durum ve yönlendirme metinleri: ne yapılacağını söylüyor mu, ton tutarlı mı?
5. İmla, noktalama, büyük/küçük harf (İ/ı), sayı ve birim biçimi (GB/MB/MiB, ondalık virgül), tarih biçimi.
6. İzin penceresi ve Ayarlar metinleri: jargon var mı, eşiklerin etkisi anlaşılıyor mu?
7. `aria-label` ve `title` metinleri: Türkçe, açıklayıcı, ekran metniyle çelişmiyor mu?
8. Marka sesi: maskot konuşma balonları, esprili/ciddi denge; yanlış güven veren iddialar ("Sistem Harika" türü).
9. Dinamik metinlerin gramer doğruluğu: "0 öğe", "1 dosya", çoğul/tekil, yüzde+boyut birleşimleri.
10. Metin uzunluğu ve kırpılma: dar pencerede uzun etiketler; en kritik 10 metin düzeltmesi (önce/sonra).

## 15 · Ece — `15-ece.md` · Duyarlı tasarım ve tema denetçisi
Tasarım sistemi mühendisi; pencere boyutları, koyu mod ve belirteç tutarlılığını ölçer.
1. 1080×800 referansı: 11 ekranda taşma/kırpılma taraması (script ile: `scrollWidth > clientWidth`, yapışkan çubuğun içeriği örtmesi).
2. 800×600 compact (`tauri.conf.json` minimum boyutu ile birlikte): her ekranda kullanılabilirlik.
3. Geniş ekran (1440×900, 1920×1080): içerik genişliği, boş alan, sütun davranışı.
4. Koyu mod (işletim sistemi + uygulama içi "Koyu"): kontrast, koyulaşmayan sabit renkli öğeler, okunmayan metinler.
5. "Sistem" teması: işletim sistemi değişimine canlı uyum; ilk açılışta açık→koyu yanıp sönme.
6. Tasarım belirteçleri: renk/boşluk CSS değişkeni mi sabit mi (`index.html`'de sabit hex), koyu modda sorun çıkaranlar.
7. Dokunma/tıklama hedef boyutları ve odak halkası: farklı boyut ve temalarda yeterli mi?
8. Uzun içerik: uzun dosya adı/yol, 150+ öğe, 1000 satır — kırpma, ipucu, kaydırma kapsayıcıları.
9. Yazı ölçeği (tarayıcı yakınlaştırma %125/%150/%200 taklidi): düzen bozuluyor mu?
10. Ekran görüntüsü matrisi: 11 ekran × açık/koyu × 1080/800 — en bozuk 5 kombinasyon ve düzeltme önerileri.

## 16 · Volkan — `16-volkan.md` · Akış QA mühendisi (Genel Bakış, Hızlı Temizlik, Derin Analiz)
Test mühendisi; tara → seç → onayla → temizle akışını uçtan uca dener. Dikişler: `quick::*`.
1. Boş sahte evde hızlı tarama: "0 öğe", hata yok; arayüzde boş durum.
2. Önbellek/günlük/geliştirme dosyalı sahte evde tara → seçili kategoriyi temizle (Çöp modu, sahte ev `.Trash`): dosyalar taşındı mı, rapor sayıları, istatistik (1 işlem).
3. Kategori seçimi: seçilmeyen kategori korunur ve sonra temizlenebilir (iki aşamalı temizlik).
4. Tarama sonrası dosya değişti/silindi: kısmi başarı raporu doğru mu, diğer dosyalar taşınıyor mu?
5. Derin Analiz sınır değerleri: eşiğin tam üstü/altı (yeni bağlanan Ayarlar eşiği), 29/30 günlük İndirilenler, noktalı ve paket dışlamaları.
6. Kalıcı silme (Delete) ve güvenli silme (SecureDelete) sahte evde: ön denetim reddi mesajı, Çöp'e hiçbir şey gitmez.
7. `mode` göndermeyen temizleme çağrısı kayıtlı `default_disposal`'a düşer mi (kayıtlı biçim Delete iken)?
8. Arayüz (taslak): Genel Bakış'ta Hızlı Tarama, Derin Analiz, Tümünü seç, kategori kutuları, temizle akışı, sonuç bandı — tüm düğmeleri tıkla; ölü/yanıtsız olanı ve konsol hatalarını bul.
9. Arayüz: tarama sürerken düğmeler kilitleniyor mu, çift tıklama iki tarama başlatıyor mu (taslak çağrı sayısı), gezinme tarama başlatıyor mu (başlatmamalı)?
10. Arayüz: Hızlı Temizlik ekranında aynı akışlar; Genel Bakış ile paylaşılan tarama durumu tutarlı mı?

## 17 · Nehir — `17-nehir.md` · Veri güvenliği ve sınır durumu testçisi
Güvenlik QA'cısı; sembolik bağlantı, hard link, Unicode, yarış durumu ve korunan yolları zorlar. Dikişler: `quick`, `folders`, `disk_map`, `cleanup`/`eraser`.
1. Sembolik bağlantılı ağaç: symlink izlenmez/reddedilir, hedefe dokunulmaz (Hızlı tarama, Çift Dosyalar, Disk Haritası).
2. Hard link: Disk Haritası tek sayım; Çift Dosyalar hard link'i çift saymaz; güvenli silmede `nlink > 1` reddi.
3. Unicode (NFC/NFD Türkçe harfler, emoji), boşluklu, 255 baytlık ve satır sonu içeren dosya adları: tarama, temizleme, DTO doğru mu?
4. Tarama ile temizlik arasında dosya değişimi/yer değiştirme (TOCTOU): kimlik doğrulama, yanlış dosya silinmemesi.
5. Eraser ön denetimi: dizinde tek sorunlu girdi (yazma izni yok) tüm öğeyi reddeder mi ("hiçbir şey silinmedi")?
6. Korunan ağaçlar (Disk Haritası): `~/Library`, nokta girdiler, üst klasör reddi, büyük/küçük harf, home'u içeren kök seçimi.
7. Kötü niyetli girdi: göreli yol `..`, mutlak yol, boş ad, NUL içeren seçim kimlikleriyle temizleme komutlarını zorla — reddedilmeli.
8. Aynı tarama durumuyla ikinci temizleme (tekrar oynatma) ve eski/yanlış `stateId`: çift işlem ya da çift istatistik yazılmamalı.
9. Yarım kalan temizlik (izin hatası): rapor hataları yansıtıyor mu, Çöp geri alma (geri adlandırma) yolları.
10. Arayüz (taslak): onay penceresinde tehlikeli biçim seçilince kırmızı mod, "geri alınamaz" bandı; `mode` her temizleme çağrısında gidiyor mu (çağrı kaydı)?

## 18 · Kerem — `18-kerem.md` · Kalıcılık, ayarlar ve istatistik testçisi
Veri/yapılandırma QA'cısı; tercih ve istatistik dosyalarını bozar, sınırlarını dener. Dikişler: `prefs`, `quick::get_statistics_at`, `persistence`.
1. Tercihleri kaydet → yeniden aç: her alanın gidiş-dönüşü, varsayılanlar.
2. Sınır doğrulama: aralık dışı değerler (eşik 0, 10 GiB üstü, disk uyarı yüzdesi 10/100, NaN) arka uçta ve arayüzde reddediliyor mu, mesaj ne?
3. Bozuk/yarım/eski biçimli `preferences.toml` ve `statistics.toml`: sessiz varsayılana düşme mi uyarı mı; veri kaybı; atomik yazma.
4. İstatistik: bir temizlik = bir işlem, en yeni başta, 30 gün filtresi, kategori kırılımı; 10 bin satırlık geçmişte süre/dosya boyutu.
5. Gizlilik: `keep_local_statistics = false` iken hiçbir yazım olmuyor; tekrar açınca ne oluyor; mevcut veriyi silme yolu var mı?
6. `default_disposal`: kalıcı seçiliyken onay menüsü önceden seçili mi; sözleşme testiyle çapraz kontrol.
7. Ayarlar arayüzü (taslak): her alanı düzenle → Kaydet → yeniden yükle; Kaydet düğmesi durumları; geçersiz girişte davranış; tema/hareket azalt anında uygulanıyor mu?
8. Ölü/etkisiz tercih avı: `Preferences` alanlarının (`clutter_minimum_age_days`, `large_app_bytes`, `duplicate_minimum_bytes`, `ignore_hidden_files`, `protected_cookie_domains`, `disk_warning_percent`, `quick_clean_age_days`) Tauri yolunda okunduğu yer var mı — kodda izle, ölü olanı kanıtla.
9. Eşzamanlı yazım: iki `LocalStore` tutamacı/iş parçacığı ile istatistik ve tercih yazımı; sembolik bağlantılı depo dosyası reddi.
10. Depo konumu: ev dışına yazmama, göreli yol reddi, salt okunur dizinde davranış, dosya izinleri.

## 19 · Sibel — `19-sibel.md` · Uygulamalar, kalıntılar, başlangıç ve tarayıcı testçisi
Sistem yönetimi QA'cısı; uygulama kaldırma/kalıntı kurallarını, başlangıç öğelerini ve tarayıcı temizliğini sınar. Dikişler: `apps`, `browser`, `system::scan_startup_at`.
1. Sahte evde `.app` paketleri (Info.plist, paket kimliği) ile uygulama listesi: boyut, bozuk plist, adsız, iç içe paket.
2. Uygulama kaldır (sahte Çöp): sistem uygulaması ve `com.apple*` reddi, sonuç raporu, kısmi hata.
3. Kalıntı tarama kuralları (AGENTS.md): tam paket kimliği eşleşmesi (Preferences, LaunchAgents `.*`, Group Containers önek, yalnız Application Support/Logs'ta ad eşleşmesi ≥4 karakter, yasak liste) — olumlu ve olumsuz örnekler.
4. Uygulama yerindeyken kalıntı temizliği reddedilir; yerinden kalkınca bulunur; bozuk paket kimliği (kısa, ASCII dışı) reddi.
5. Kalıntı temizleme: kalıcı/güvenli biçimler, sembolik bağlantılı kalıntı, `com.apple*` dokunulmaz, ev dışı yol reddi.
6. Başlangıç öğeleri: sahte LaunchAgents plist'leri, Apple/üçüncü taraf ayrımı, bozuk plist, `can_toggle`; sahte `Launchctl` ile doğru etiket ve `gui/<uid>`.
7. Tarayıcı tara: Safari/Chrome/Firefox sahte profil yapıları (çoklu Chrome profili, Firefox profil klasörleri), boyutlar; kategori → dosya eşlemesi (parola dosyaları `Autofill` olarak taranıyor mu).
8. Tarayıcı temizle: seçilen kategori yalnız o dosyaları taşıyor mu; parola dosyaları seçilmeden dokunulmuyor mu; çerez koruma etkisi.
9. Kilitli tarayıcı (okuma izni yok taklidi): rozet, mesaj, temizlikte davranış.
10. Arayüz (taslak): Uygulamalar, Başlangıç, Tarayıcı ekranlarının düğmeleri; taslağın karşılamadığı komutta arayüzün hata yolu (ölü/yanıtsız düğme, konsol hataları).

## 20 · Orhan — `20-orhan.md` · Disk Haritası, Çift Dosya, Fotoğraf, Çöp ve izin penceresi testçisi
Özellik QA'cısı; ağır ekranları hem arka uçta (sahte ev) hem arayüzde (taslak) dener. Dikişler: `disk_map`, `folders`, `system`.
1. Disk Haritası arka ucu: sahte evde ağaç, boyutlar, 200 girdi katlama, paket yaprak, iptal, `get_disk_map_children`.
2. Disk Haritası taşıma: klasör/dosyayı Çöp'e taşı (dev/ino doğrulama), korunan öğe ve üst klasör reddi, 100+ seçim.
3. Çift Dosyalar: aynı içerik farklı ad, aynı ad farklı içerik, boş dosya, eşik altı, "saklanacak" kopya; temizlemede saklanan korunuyor mu?
4. Çift Dosyalar ölçek: 1000+ küçük dosya, süre, iptal, sonuç sırası.
5. Fotoğraflar: benzer/aynı fotoğraf (sentetik PNG/JPEG üret), 4000+ görselde "benzer"den birebir eşleşmeye sessiz düşüş (doğrula), bozuk görüntü dosyası.
6. Çöp: `trash_size_at`, `empty_trash_at` (sahte `.Trash` içeriği; güvenli/güvensiz), Tam Disk Erişimi yok durumu (`full_disk_access_at`).
7. İzin penceresi (taslak): Çöp ölç/boşalt → pencere → "İzin ver" → yoklama → işlem sürer; "Vazgeç"; çift tetikleme.
8. Disk Haritası arayüzü (taslak, tüm senaryolar: full, single, empty, protected, readonly, many, deep, bulk): akış matrisi, ölü düğme, konsol hatası, treemap ↔ liste seçim eşzamanı.
9. Çift Dosyalar ve Fotoğraflar arayüzü (taslak): tara → seç → temizle, saklanacak kopyayı değiştirme, lightbox aç/kapa (Esc), filtre çipleri.
10. Sistem İzleme arayüzü (taslak): yenile düğmesi, yoklama aralığı, değer biçimleri; ekrandan çıkınca yoklama duruyor mu (zamanlayıcı sızıntısı)?
