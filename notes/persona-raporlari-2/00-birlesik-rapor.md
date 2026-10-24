# Persona turu 2 — birleşik rapor (2026-10-25)

Bu tur 10 yeni persona 100 görev yürüttü. 11–15 arayüzü ve kullanıcı deneyimini doğrudan inceledi (açılan ekranlar, ekran görüntüleri, ölçümler). 16–20 uygulamayı denedi: arka uç, tempdir sahte ev altında gerçek koddan (`*_at` dikişleri); arayüz, Playwright ile taslak arka uca karşı. Gerçek Tauri penceresi açılmadı; gerçek `HOME`, Çöp ve sistem konumlarına dokunulmadı. Tek tek raporlar bu klasörde (`11-…` ile `20-…`); görevler `00-gorevler.md`, ortak brif `00-ortak-brif.md`.

## 1. Sayılar

| Persona | Tür | Durum (✅/🟡/❌/⚠️) | Eksiklik / hata | Öneri |
|---|---|---|---|---|
| 11 Lale (görsel tasarım) | UI/UX | 1 / 7 / 0 / 2 | 23 eksiklik | 13 |
| 12 Tuna (UX araştırma) | UI/UX | 0 / 8 / 0 / 2 | 22 eksiklik (1 Kritik) | 11 |
| 13 Defne (etkileşim, hareket) | UI/UX | 3 / 5 / 0 / 2 | 16 eksiklik | 15 |
| 14 Barış (Türkçe metin) | UI/UX | 0 / 7 / 0 / 3 | 22 eksiklik (1 Kritik) | 21 (önek yok: G0–G20) |
| 15 Ece (duyarlı, tema) | UI/UX | 1 / 8 / 1 / 0 | 22 eksiklik | 20 |
| 16 Volkan (akış QA) | İşlevsel | 7 / – / 3 / 0 | 14 hata | 9 |
| 17 Nehir (veri güvenliği) | İşlevsel | 6 / – / 4 / 0 | 11 hata | 9 |
| 18 Kerem (ayar, istatistik) | İşlevsel | 3 / – / 7 / 0 | 17 hata | 9 |
| 19 Sibel (uygulama, tarayıcı) | İşlevsel | 2 / – / 5 / 3 | 14 hata | 11 |
| 20 Orhan (disk haritası, foto) | İşlevsel | 2 / – / 7 / 1 | 20 hata (2 Yüksek) | 13 |

Toplam: 100 görev (✅ 25 · 🟡 35 · ❌ 27 · ⚠️ 13), 105 UX eksikliği, 76 işlevsel hata kimliği, 131 öneri. İşlevsel testçilerin hiçbiri Kritik (veri kaybı, yanlış dosya silme) hata bulmadı; UX tarafında iki Kritik var (yanıltıcı "kazanılan alan" dili ve tarayıcı kart etiketleri).

Yeni test dosyaları: `tests/qa_16_volkan.rs`, `tests/qa_17_nehir.rs`, `tests/qa_18_kerem.rs`, `tests/qa_19_sibel.rs`, `tests/qa_20_orhan.rs`. Her hata `#[ignore = "BUG P<NN>-B<k>: …"]` ile işaretli bir yeniden üretme testidir (54 adet); davranışı onaylayan testler yeşil çalışır.

## 2. Orkestratör doğrulaması (kendi koşumlarım)

| # | İddia | Kanıt | Hüküm |
|---|---|---|---|
| 1 | 10 rapor eksiksiz | Betikle denetim: her raporda 7 bölüm, görev tablosunda 10 satır, geçerli UTF-8, bozuk karakter yok, tam kapanış cümlesi, "muhtemelen/sanırım" yok | DOĞRULANDI |
| 2 | 54 BUG testi gerçekten hatayı gösteriyor | `cargo test --test qa_NN -- --ignored`: 8 + 10 + 14 + 10 + 12 = 54 test, hepsi kırmızı; kırılma iletileri BUG başlıklarıyla uyumlu (ör. `left: 3 right: 1`, `Permission denied (os error 13)`) | DOĞRULANDI |
| 3 | Test paketi yeşil | `CARGO_INCREMENTAL=0 cargo test --no-fail-fast`: 45 süit, 1130 geçti, 0 başarısız, 54 ignore; `cargo fmt --check` temiz; `cargo clippy --all-targets -- -D warnings` temiz (dört `clone` çağrısını `std::slice::from_ref`'e ben çevirdim); `git diff --check` temiz | DOĞRULANDI |
| 4 | Disk Haritası hata bandı görünmez (Defne, Nehir, Orhan; önceki turda Kaan, Deniz) | Kendi Playwright betiğim: tarama sonrası `MacCareUI.showToast(…, 'error')` bandı `0×0` boyutlu, gizli bir üst öğeye (`div.flex.flex-col.gap-4`) bağlanıyor; konsol hatası yok. Neden: `showToast` bandı bölmenin ilk `button`'ına bağlıyor (`ui/app.js:936-948`), bu düğme sonuç görünürken gizli bölümde | DOĞRULANDI |
| 5 | 800×600'de "Ayarlar" erişilemez (Ece) | Kendi ölçümüm: menü öğesi `top = 602`, pencere yüksekliği 600; kenar çubuğu `overflow: visible`, içerik 717 px, kaydırılamıyor | DOĞRULANDI |
| 6 | Koyu modda birincil düğme görünmez (Lale, Ece) | Kendi ölçümüm: `#quickScanBtn` zemini `rgb(58,46,42)`, kart zemini `rgb(36,44,58)`, kontrast 1,07:1 | DOĞRULANDI |
| 7 | İkili plist'li uygulamanın kalıntıları bulunamıyor (Sibel, Yüksek) | Yeniden üretme testi kırmızı (`UnexpectedEof`, `failed to fill whole buffer`); okuma yolu `src/scanner/leftovers.rs:162` (`Read::take` + `plist::Value::from_reader`) | TEST KIRMIZI; kök neden (sarmalayıcı) tek başına doğrulanmadı |

Bu tablonun dışındaki bulgular, ilgili raporda kanıtlarıyla durur; test kırmızıysa "yeniden üretilebilir", yalnız kod/ekran okumasıysa "ajan iddiası" sayın.

## 3. Birden çok personanın bulduğu ortak temalar

| Tema | Persona | Hüküm |
|---|---|---|
| Disk Haritası temizliğinde hata nedeni görünmüyor, kısmi başarı yeşil | 13, 17, 20 (önceki turda 04, 09) | DOĞRULANDI (4) |
| Koyu mod: birincil düğme, "Başarılı" rozeti, SSD çubuğu okunmuyor | 11, 15 | DOĞRULANDI (6) |
| 800×600: Ayarlar ekran dışı; 1080'de kartlar 143–248 px'e sıkışıyor | 15, 11 | Ayarlar DOĞRULANDI (5); kart genişliği ajan ölçümü |
| Ham İngilizce işletim sistemi hatası kullanıcıya gidiyor | 14, 16, 17, 18, 20 | Beş ayrı kırmızı test (ör. `No such file or directory (os error 2)`) |
| "Serbest/kazanılan alan" yanıltıcı: Çöp'e taşıma yer açmaz; hard link ve seyrek dosyada da büyük kazanım raporlanıyor | 12, 14, 17, 20 (önceki turda 01, 02) | Hard link ve seyrek dosya için kırmızı test; Çöp mekanizması AGENTS.md ile tutarlı |
| Çoklu kategori tek tıkla = çoklu işlem sayılıyor | 16, 18 | Kırmızı test (3 kategori → 3 işlem). Bu, `afdab0b`'de benim bilinçli seçtiğim tanım; testçiler Orta hata sayıyor: karar sende |
| Genel Bakış ile Hızlı Temizlik aynı tarama durumunu paylaşıyor, biri öbürünün sonucunu bayatlatıyor | 12, 16 | Kırmızı test (16-B10) |
| Tarama ilerlemesi sahte, iptal yalnız Disk Haritası'nda | 12, 13 | Ajan ölçümü (6 sn'lik taramada 4,6 sn "Sonuçlar derleniyor…") |
| Okunamayan/bozuk veri sessizce "temiz", "0 B" ya da varsayılan gösteriliyor | 18, 19 | Kırmızı testler (bozuk ayar/istatistik, okunamayan tarayıcı kökü) |
| Benzer fotoğraf: düz renkli/beyaz zeminli farklı görüntüler "benzer kopya" | 20 (Yüksek) | Kırmızı test: siyah, beyaz, gri ve üç ayrı belge sayfası gruplandı; "Tümünü seç" farklı içeriği silebilir |
| Çift Dosyalar korunan ağaç politikasını uygulamıyor (`.ssh` kopya diye listelenir) | 17 | Kırmızı test |
| Etkileşim sonrası odak gövdeye düşüyor | 13 (önceki turda 09) | Ajan ölçümü |

## 4. Önerilen sıra

| Sıra | İş | Efor | Neden |
|---|---|---|---|
| 1 | Hata/sonuç bandını görünür yere taşı; kısmi başarıyı başarı gibi boyama (P13-E1, P17-B8, P20-B15) | S | Beş ajan, iki tur, benim ölçümüm |
| 2 | Koyu modda `bg-primary-container`, rozet ve SSD çubuğu belirteçlerini düzelt (P11-E1…E3, P15-E4) | S/M | 1,07:1 ölçüldü; ana düğme görünmüyor |
| 3 | 800×600'de kenar çubuğunu kaydırılabilir yap ya da sıkıştır (P15-E1) | S | Ayarlar'a fareyle ulaşılamıyor |
| 4 | Benzer fotoğrafta düz/düşük bilgili görüntüleri ele ve önseçimi kaldır (P20-B6) | M | Yüksek; yanlış dosya silme riski |
| 5 | İkili `Info.plist` ve LaunchAgent plist okuması (P19-B1) | S/M | Kalıntı taraması sessizce başarısız |
| 6 | Çift Dosyalar'da korunan ağaçları uygula (P17-B6) | M | `.ssh` anahtarları kopya diye sunulur |
| 7 | "Serbest/kazanılan" değerini gerçek tahsis ve hard link'e göre hesapla, Çöp'ü anlat (P17-B3, P20-B2/B3, P12-E1) | M | Yanıltıcı başarı |
| 8 | Arka uç hatalarını Türkçe, eyleme yönelik iletiye çeviren tek katman (P14-E4, P16-B3/B4, P17-n30) | M | Beş persona |
| 9 | Tarama durumunu ekranlara ayır ya da birbirini geçersiz kılmasın (P12-E3, P16-B10) | M | Bayat satırla "Hiçbir öğe taşınamadı" |
| 10 | Önceki turdan açık: tarayıcı kart etiketleri ve Firefox `places.sqlite` (P14-E1, önceki P05-E4) | M | Olası yer imi kaybı; önce geçici profille doğrula |

## 5. Karar gerektirenler

- İşlem sayımı: tek tıkla birden çok kategori temizlenince N işlem mi, tek işlem mi (P16-B1, P18-B6)? Şu an komut × kategori başına bir işlem.
- Tema: ilk boyamadan önce temayı vermek için `localStorage` kullanmak AGENTS.md "tercihler yalnız Application Support/MacCare altında" kuralıyla çelişir; Ece Rust tarafından `initialization_script` ile enjeksiyonu öneriyor (P15-G6), bu kuralı korur.
- Chrome önbellek yolu: depo `Library/Caches/Google/Chrome`'u Hızlı Temizlik'ten dışlıyor ama tarayıcı taraması orada aramıyor (P19-B5). Chrome'un gerçek yolu bu makinede doğrulanmadı.

## 6. Sınırlar

- Gerçek Tauri penceresi, VoiceOver, gerçek TCC/Sistem Ayarları akışı ve gerçek WKWebView denenmedi; arayüz ölçümleri headless Chromium'da yapıldı. Taslak arka uç `get_statistics` için `null` döndürüyor ve Uygulamalar/Başlangıç komutlarını taklit etmiyor; ilgili arayüz sonuçları ajanların sayfa içi sarmalayıcılarına dayanır.
- 54 yeniden üretme testi ve altı ölçümüm dışındaki bulgular ajan kanıtıdır.
- Limit nedeniyle beş ajan (13, 14, 15, 17, 20) kesildi; yeni ajan açmadan kaldıkları yerden devam ettirildi. Barış'ın raporu kesilmeden yazılmıştı, doğrulandı.
- Dosyalar bu rapordan sonra commit edilir; push/PR/merge yapılmadı.
