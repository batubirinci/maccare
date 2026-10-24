# Tuna (UX araştırmacısı / bilgi mimarisi) — UI/UX İnceleme Raporu

## 1. Persona ve yöntem

Tuna, kullanılabilirlik uzmanı: akışları, sezgisel incelemeyi (Nielsen) ve görev başarı yollarını ölçer. 11 ekranın hepsini ve onay/izin pencerelerini Playwright harness'ı ile açtım, her akışı tıklayarak yürüttüm (tarama → seçim → onay → sonuç; boş, hata, iptal, izin, uzun bekleme). Boyut 1080×800 (uzun sonuç listeleri için 1080×1300–1500; bir kez 800×600), ağırlıkla açık tema; kırmızı onay penceresi açık ve koyu temada. Taslak arka uç (`tools/ui-preview-stub.js`) taklit etmediği yerde (Uygulamalar, Başlangıç, istatistik güncellemesi, boş sonuçlar, uzun bekleme, disk dolu) betik içinde `window.__TAURI__.core.invoke` sarmalayıcısıyla yerel taslak ekledim; DTO şekilleri kaynaktan alındı, harness'a ve `src/`, `ui/` dosyalarına dokunmadım. Gerçek dosya/ev/Çöp/helper kullanılmadı. Betikler ve görüntüler: `/private/tmp/claude-501/-Users-batuhan-Desktop-Projeler-ccleaner-pro-rebuild--claude-worktrees-sharp-khorana-887319/bd65d15a-356a-45cf-a254-9740be9be12d/scratchpad/p12/` (aşağıda yalnız dosya adı: `a1-tour.cjs` … `a23-danger.cjs`, `fr-*.png`, `q-*.png` …). Önceki tur bulgularını (günlük sırası, ölü eşik, tarayıcı etiketleri vb.) tekrar etmedim; çakışanları "önceki turda biliniyordu" diye işaretledim.

## 2. Görev tablosu

| # | Görev | Durum | Kanıt | Bulgu özeti |
|---|---|---|---|---|
| 1 | İlk kullanım: açılıştan ilk başarılı temizliğe adım ve engeller | 🟡 | `a2-firstrun.cjs`, `fr-1-progress-early.png`, `fr-2-results.png`, `fr-3-confirm.png`, `fr-5-after.png`; `ui/index.html:929`, `ui/app.js:1758-1778,1780-1844` | Yol kısa: 3 tık (Hızlı Tarama → Seçilenleri Temizle → Onayla ve Çöpe Taşı), tarama açılışta/gezinmede başlamıyor (açılış çağrı kaydında yalnız metrik/tercih komutları). Engeller: ilk açılışta yardım/3 adım yok (E20), onay boyut göstermiyor (E6), "başarı" disk boş alanını değiştirmiyor ve bunu söyleyen yok (E1). |
| 2 | Gezinme ve bilgi mimarisi; Genel Bakış ile Hızlı Temizlik ayrımı | 🟡 | `tour-*.png`, `a1-tour.cjs`, `a3-quick.cjs`, `a17-stale.cjs`, `st-stale-result.png`; `ui/app.js:1765,2189`; `src/tauri_commands/quick.rs:24,290-296,346-377` | 3 grup (Temizlik/Yönetim/Sistem) okunur ama Genel Bakış ile Hızlı Temizlik aynı `start_quick_scan`'i çalıştırıp aynı sonucu farklı adlarla ve ayrı arayüz durumuyla gösteriyor; arka uç tek tarama durumu paylaşıyor (E3). Çöp Sepeti'nin gezinmede yeri yok (E2). Gruplama sorunları E18. |
| 3 | Nielsen sezgisel inceleme (ekran başına) | 🟡 | Bölüm 2.1 tablosu; E3–E5, E8–E10, E14–E17 | 11 ekranın hepsinde en az bir bulgu; en sık ihlal: #1 sistem durumu görünürlüğü (sahte ilerleme, statik güvence), #3 kullanıcı kontrolü (iptal yok, iptal=hata), #5 hata önleme (sessiz kırpma, bayat sonuç). |
| 4 | Onay ve geri alınamaz eylemler | 🟡 | `fr-3-confirm.png`, `q-3-confirm.png`, `q-4-confirm-secure.png`, `danger-light.png`, `danger-dark.png`, `a23-danger.cjs`, `dm-5-confirm.png`; `ui/app.js:1138-1210,1785-1793,2211-2218` | İskelet güçlü: odak Vazgeç'te, Enter varsayılan odakta iptal eder (0 temizlik çağrısı), Esc/dış tık iptal, kalıcı modda kırmızı pencere + "geri alınamaz" bandı + etiket "KALICI OLARAK SİL". Eksik: iki ana akışın onayında boyut/adet/yol yok (E6); Disk Haritası ⌘A kişisel klasörleri de alır (E7); genel "Klasör seçiliyse…" cümlesi ilgisiz akışlarda (E22). |
| 5 | Hata ve boş durumlar | 🟡 | `em-ov.png`, `em-qc.png`, `em-br.png`, `em-ph.png`, `em-dup.png`, `em-dm.png`, `e-2-startup-error.png`, `dmc-1-after-cancel.png`, `full-1-genel.png`; `ui/app.js:306-307`, `ui/diskmap.js:608` | Hata/ret ekranda kalıyor ve boşta düğme geri geliyor; ama boş durumlar tutarsız ve çıkışsız (E10), kullanıcının kendi iptali kırmızı hata (E9), disk dolu durumunda yalnız çubuk kırmızılaşıyor, metin/yönlendirme yok (E4), hata bandı 4,5 sn'de kayboluyor (E8). |
| 6 | İzin akışı (Tam Disk Erişimi, arka plan onayı) | 🟡 | `a8-perm.cjs`, `perm-1-fda.png`, `perm-2-waiting.png`, `perm-3-after.png`, `perm-5-empty-fda.png`, `perm-6-after-cancel.png`, `perm-7-sysroots.png`; `ui/app.js:1009-1132`, `ui/permission-logic.js` | En iyi tasarlanmış akış: tek amaçlı pencere, durum yoklaması, izin gelince işlem kendiliğinden sürer (Çöp boyutu "3,0 GB" geldi), Vazgeç/Esc/dış tık, "Tekrar dene". Eksik: izin kapsamı cümlesi yok, iptal sonrası "yapılmadı" bildirimi yok, yeniden başlatma ipucu 5 dk sonra (E19). |
| 7 | Seçim modeli (tek dokunuş, çift tık, ⌘A, "Tümünü seç") | 🟡 | `a11-select.cjs`, `sel-1-deep.png`, `a18-rowclick.cjs`, `dm-4-cmdA.png`, `a6-diskmap.cjs`; `ui/app.js:1611-1653,1742-1745`, `ui/index.html:974,1837` | Dokununca-seç tutarlı: Hızlı Temizlik kartı, Tarayıcı satırı, Fotoğraf satırı, Genel Bakış satırı satır gövdesine tıkla değişiyor; Disk Haritası tek tık seçer/çift tık girer, ipucu satırı var. Tutarsız: "Tümünü seç" etiketi ve kapsamı ekrandan ekrana değişiyor, açıklaması gizli `hidden` span'da, "Seçimi kaldır" elle seçilmiş kişisel satırı bırakıyor (E12), varsayılan seçim politikası dört farklı (E12). |
| 8 | İlerleme ve bekleme | ⚠️ | `a9-progress.cjs`, `pg-500.png`, `pg-2500.png`, `pg-12000.png`, `dm-1-progress.png`; `ui/app.js:163-207`; `ui/index.html:1382` | Hızlı/Derin/Tarayıcı/Çift/Fotoğraf/Uygulamalar/Başlangıç taramalarında ilerleme sahte: 3 sabit metin, 1,8 sn'den sonra "Sonuçlar derleniyor…" 12 sn+ takılı kalıyor (14 sn'lik yapay gecikme); iptal yok; gezinme açık ve eşzamanlı ikinci tarama başlatılabiliyor. Yalnız Disk Haritası gerçek sayaç + İptal gösteriyor (E5). |
| 9 | Sonuç sonrası: ne söyleniyor, sonraki adım, "kazanılan alan"a güven | ⚠️ | `a10-after.cjs`, `af-1-1500ms.png`, `af-2-7500ms.png`, `af-3-stats.png`; `ui/app.js:962,1835-1838,4236-4238`; `ui/index.html:984-989,2445-2447,2481` | "Harika! 8,2 GB alan Çöp Sepeti'ne taşındı", KPI "Kazanılan Alan 8,2 GB", "Geri kazanım eşdeğeri ≈ 2.400 fotoğraf": Çöp'e taşınan bayt kazanım sayılıyor; diskin boşalması için Çöp'ü boşaltmak gerektiğini söyleyen ve oraya götüren hiçbir şey yok (E1, E2). Sonuç bandı 4 sn'de siliniyor (E8). |
| 10 | Güven ve kontrol: yerel-yalnız mesajı, "ne silinecek" şeffaflığı; ilk 5 engel | 🟡 | `a16-misc.cjs`, `a22-qcdetail.cjs`, `a15-settings.cjs`, `sel-3-files.png`, `ap-2-modal.png`; `ui/index.html:883-886`, `ui/app.js:1933-1966`, `tauri.conf.json:33` | Yerel-yalnız vaadi her ekranda üstte; ama açıklayan ipucu erişilemiyor (E15); "ne silinecek" Genel Bakış'ta açılır listeyle var, aynı veriyi alan Hızlı Temizlik'te hiç yok (E6); kalıntı penceresi tüm kalıntıları gösteriyor (iyi). İlk 5 engelin sıralaması Bölüm 2.2. |

### 2.1 Nielsen sezgisel inceleme — ekran başına

| Ekran | Güçlü | Bulgu (Nielsen #) → ID |
|---|---|---|
| Genel Bakış | Tarama yalnız tıklamayla; tek birincil düğme; sonuçta "Dosyaları gör (N)" | #1: hero "Mac'iniz güvende, optimize edilmiş…" ve robot "Hazırım, taramayı başlat." tarama sürerken, 8,2 GB bulunmuşken ve disk %99 dolu iken de değişmiyor (`full-1-genel.png`, `pg-12000.png`) → E4. #4: Hızlı Temizlik ile aynı işlev → E3. #5: Derin Analiz kutuları Hızlı Tarama'da sessizce yok sayılıyor → E11. |
| Hızlı Temizlik | Kart gövdesine tıklayınca seçilir; boş kategori seçilemez | #1/#6: sonuçta dosya listesi yok, `scan.items` kullanılmıyor (`ui/app.js:1933-1966`) → E6. #2: "Sistem Önbellekleri" kartı ile aynı sayfadaki "Sistem önbellekleri" satırı farklı yerler → E17. Çöp kartı yalnız tarama sonrası → E2. Statik alt etiketler ("Güvenle temizlenebilir", "İşaretliyse temizlenir") veriye bağlı değil → E10. |
| Disk Haritası | Sayılı ilerleme + İptal; korunan karoya tıklayınca açıklama; ⌘A sonrası "8 öğe seçildi · 1 korunan atlandı" | #3: iptal kırmızı hata bandı (`dmc-1-after-cancel.png`) → E9. #5: ⌘A kişisel klasörleri de seçer → E7. #6: seçili konum "~" (kısaltma açıklamasız; çipte "Ev klasörü (~)" var). |
| Tarayıcı Temizliği | Çerez varsayılan seçili değil, oturum uyarısı görünür | #2: "KİLİTLİ" 10 px rozet, açıklamasız → E16. #1: `inspected` (kaç tarayıcı bulundu) arayüzde kullanılmıyor, "kurulu değil" ile "boş" ayrılamıyor → E10. #5: Safari "Tarama Geçmişi" varsayılan seçili → E16. |
| Çift Dosyalar | "Bunu sakla" radyosu + "En eski · saklanacak"; saklanana hiçbir biçimde dokunulmaz notu | #5: önerilen seçim hazır işaretli, "Seçilenleri temizle" ilk görünümde etkin ve nabız atıyor → E12. #2: "en küçük boyut Ayarlar'dan" ama Ayarlar'da yok → E13. |
| Fotoğraflar | Hiçbir şey ön seçili değil; düğme "0 fotoğraf seçildi" ile kapalı | #1: boş sonuçta üç sıfır kart + beş sıfır çip, cümle altta → E10. |
| Uygulamalar | Kalıntıların hepsi onaydan önce listelenir; odak Vazgeç'te | #1: kaldırdıktan sonra yalnız geçici bant; ayrı onay bileşeni (ortak modal değil) → E8. Tarama hatası ham taslak mesajıyla görünür (`e-1-apps-error.png`; gerçek uygulamada ham arka uç mesajı). |
| Başlangıç | Kapatma onaylı, açma onaysız (asimetri doğru); "Sistem Ayarları'nı aç" bağlantısı; "tüm Oturum Açma Öğeleri değil" dürüst notu | #3: kapatma sonrası bant yok, yalnız anahtar durumu değişir (kabul edilebilir). |
| Sistem İzleme | Yenile düğmesi; "Desteklenmiyor" dürüst | İncelenen kısım taslak verisiyle sınırlı (bkz. Bölüm 6). |
| İstatistikler | Altmetin "Çöp Sepeti'ne taşınan alan" dürüst | #2: "Geri kazanım eşdeğeri ≈ N fotoğraf" Çöp'e taşınan baytı kazanım sayıyor → E1. Geçmişi silme/dışa aktarma yok → E15. KPI birimi Genel Bakış'ta "Görev", burada "İşlem" → E17. |
| Ayarlar | Kaydet ile açık kayıt, yönetici izni durumu ve "İzni kaldır" | #5: 0 gün / 999999 MB girilince "Ayarlar başarıyla kaydedildi" ve alan eski değeri gösteriyor (`a20-prefs-clamp.cjs`) → E14. Kaydet düğmesi sabit değil, kaydedilmemiş değişiklik göstergesi yok → E14. |
| Onay + izin pencereleri | Bkz. görev 4 ve 6 | E19, E22. |

### 2.2 Görev tamamlamayı en çok engelleyen 5 UX sorunu (sıra)

1. **E1 + E2** — Kullanıcının asıl hedefi (disk boşaltmak) Çöp'e taşımayla gerçekleşmez; arayüz "kazanıldı" der, Çöp'ü boşaltma yolu taramaya bağlı bir kartın içinde saklı. Disk dolu kullanıcı başarılı görünen bir akıştan boş elle çıkar.
2. **E3** — İki ekran, tek tarama durumu: nereden başlanacağı, sonucun hangi ekranda yaşadığı ve bayat satırın neden "Hiçbir öğe taşınamadı" ürettiği anlaşılmaz.
3. **E5** — Beklemede gerçek geri bildirim ve iptal yok; takılan etiket ("Sonuçlar derleniyor…") kullanıcıyı uygulamanın donduğunu düşünmeye iter.
4. **E6** — "Ne silinecek" yanıtı en çok kullanılan iki akışta yok (onayda boyut/yol yok, Hızlı Temizlik'te liste yok): ya körü körüne onay ya vazgeçme.
5. **E4** — Durumla çelişen sabit güvence ("Mac'iniz güvende…") doğru sonraki adımı gizler; disk %99 iken de değişmez.

## 3. Eksiklikler

### Kritik

**P12-E1 · Kritik · Çöp'e taşınan bayt "kazanılan alan" ve "geri kazanım eşdeğeri" olarak sayılıyor; gerçek boşalma ve sonraki adım hiçbir yerde söylenmiyor.**
Bulgu: Temizlik sonrası robot "Harika! 8,2 GB alan Çöp Sepeti'ne taşındı." diyor, Genel Bakış KPI'sı "KAZANILAN ALAN 8,2 GB", İstatistikler "Geri Kazanım Eşdeğeri ≈ 2.400 fotoğraf veya 84 dk video" gösteriyor (sabit 3,5 MB/foto ve 100 MB/dk varsayımı açıklanmıyor). Çöp'e taşıma (varsayılan mod) diski boşaltmaz; üstelik Çöp'ten geri konan öğe de "kazanılan" sayılmaya devam eder. Doğru bilgi yalnız KPI altmetninde ("Çöp Sepeti'ne taşınan toplam alan") ve istatistik altmetninde; "alan henüz boşalmadı, Çöp'ü boşaltınca açılır" cümlesi hiçbir sonuç mesajında yok. Mod (Trash/Delete) arka uçta zaten kaydediliyor (`quick.rs:406-414`), yani arayüz Çöp'e taşıma ile kalıcı silmeyi ayırabilir.
Kanıt: `fr-5-after.png`, `af-1-1500ms.png`, `af-3-stats.png`; `ui/app.js:962,1835-1838,4236-4238`; `ui/index.html:984-989,2445-2447,2481-2482`.
Etiket: Kapsam içi.

### Yüksek

**P12-E2 · Yüksek · Çöp'ü boşaltma yolu keşfedilemez.** "macOS Çöp Sepeti" kartı (Boyutu ölç / Finder'da aç / Boşalt) ve "Sistem konumları" kartı `data-scan-results` bölgesinin içinde (`ui/index.html:1159,1244,1279`): Hızlı Temizlik'te tarama bitmeden görünmüyor (`a3-quick.cjs`: tarama öncesi `trashVisible:false`, sonrası `true`). Kenar çubuğunda Çöp girişi yok; Genel Bakış'ta, temizlik sonucu bandında, İstatistikler'de "boşalt" kelimesi hiç geçmiyor (`grep` yalnız `index.html:1259,1270` ve `app.js` izin/onay metinleri). Çöp'ü boşaltmak isteyen kullanıcının önce alakasız bir tarama yapması gerekiyor.
Kanıt: `q-1-results.png`, `a3-quick.cjs`; `ui/index.html:1159,1244,1259,1270`.
Etiket: Kapsam içi.

**P12-E3 · Yüksek · Genel Bakış ile Hızlı Temizlik aynı taramayı iki ekranda ayrı durumla sunuyor; arka uçta tek paylaşılan tarama durumu bayat sonuç üretiyor.** İkisi de `start_quick_scan` çağırır (`app.js:1765`, `2189`), sonuçları farklı adlarla (E17) ve farklı bileşenlerle çizer; birinin sonucu diğerinde görünmez (Genel Bakış'ta tara, Hızlı Temizlik boş açılır). Arka uç tek `LAST_SCAN` tutar; her tarama onu değiştirir, temizlik seçilen kategorileri tüketir (`quick.rs:24,290-296,346-377`). Yürütme: Genel Bakış'ta Derin Analiz (İndirilenler dahil) → Hızlı Temizlik'te yeni tarama → Genel Bakış'a dön: ekran hâlâ "Eski indirilenler" satırını gösteriyor; seçip temizleyince onay "Seçili 1 grup temizlenecek" der, sonuç kırmızı "Hiçbir öğe taşınamadı." olur ve satır yine de ekrandan silinir (`app.js:1821,1828-1832`). Not: arka uç anlamını `quick.rs:325-377`'ye göre taslakta modelledim (`a17-stale.cjs`); gerçek `perform_quick_clean_at` davranışı B grubu testidir. Güvenlik bozulmuyor (yanlış dosya silinmiyor), ama hata nedeni yanlış anlatılıyor. Ayrıca Derin Analiz kutusuz Hızlı Tarama ile aynı sonucu verir (E11).
Kanıt: `st-stale-result.png`, `a17-stale.cjs`, `a16-misc.cjs`; `ui/app.js:1765,1821,1828-1832,2189`; `src/tauri_commands/quick.rs:24,290-296,346-377`.
Etiket: Kapsam içi.

**P12-E4 · Yüksek · Statik güvence ve robot metni durumla çelişiyor; disk dolu durumunda yalnız çubuk renk değiştiriyor.** Hero alt başlığı "Mac'iniz güvende, optimize edilmiş ve hafif tutuluyor." (`ui/index.html:922`) hiçbir zaman değişmez: 8,2 GB temizlenebilir bulunup "TEMİZLİĞE HAZIR" damgası çıkarken de, disk "%99 Dolu" iken de (`full-1-genel.png`) aynı. Robot "Hazırım, taramayı başlat." (`index.html:916`) tarama sürerken de kalır (`pg-12000.png`). Disk eşiği aşılınca (`app.js:1499`) yalnız çubuk kırmızı olur; metin, öneri ya da bağlantı yok (sayfa metninde "yetersiz/alan aç/öner" geçen ifade yok).
Kanıt: `full-1-genel.png`, `pg-12000.png`, `fr-2-results.png`, `a19-diskfull.cjs`; `ui/index.html:916,922`; `ui/app.js:1497-1535`.
Etiket: Kapsam içi.

**P12-E5 · Yüksek · Tarama ilerlemesi sahte, iptal edilemez ve eşzamanlı taramaya izin verir.** `runScanFlow` üç sabit metni 900 ms aralıkla döndürür ve sonuncuda kalır (`app.js:163,191-194`); 14 sn'lik yapay gecikmeyle 2,5 sn'den 12 sn'ye kadar "Sonuçlar derleniyor…" görünür, sayaç/yüzde/geçen süre yok (`a9-progress.cjs`). Yedi ekranın ilerleme bölgesinde düğme yok (`ui/index.html` `data-scan-progress` ×7); iptal yalnız Disk Haritası'nda (`index.html:1382`). Gezinme açık: Genel Bakış taranırken Hızlı Temizlik'in "Taramayı Başlat"ı etkin (`qcScanBtn disabled=false`), geri dönüşte Genel Bakış hâlâ ilerlemede.
Kanıt: `pg-500.png`, `pg-2500.png`, `pg-12000.png`, `a9-progress.cjs` çıktısı; `ui/app.js:163-207`.
Etiket: Kapsam içi (geçen süre/dürüst metin arayüz işi; gerçek iptal arka uç gerektirir).

**P12-E6 · Yüksek · "Ne silinecek" şeffaflığı akışlar arasında eşit değil; en çok kullanılan iki akışın onayı boyut ve yol göstermiyor.** Genel Bakış onayı: "Seçili 2 grup temizlenecek." + kategori adları (boyut, adet, yol yok); Hızlı Temizlik onayı: "Seçili 2 kategori temizlenecek." + adlar (`app.js:1785-1793,2211-2218`; `fr-3-confirm.png`, `q-3-confirm.png`). Kalıcı/güvenli modda da aynı metin (`q-4-confirm-secure.png`: kırmızı bant var, ama 8,2 GB hiçbir yerde yok). Karşılaştırma: Tarayıcı "Safari · Önbellek: 1 dosya (420,0 MB)", Çift "3 gruptan 4 kopya (2,4 GB)", Fotoğraf "N fotoğraf (X)", Disk Haritası yol + toplam (`app.js:2462-2475,2758,3414`, `diskmap.js:657-664`). Çöp'ü boşalt onayında adet/boyut yok (`app.js:2022-2028`). Hızlı Temizlik sonuçlarında dosya listesi hiç yok: arka uç `items` gönderiyor ama `renderQcResults` kullanmıyor (`app.js:1933-1966`; `a22-qcdetail.cjs`: `details:0`), oysa Genel Bakış aynı veriyi "Dosyaları gör (N)" ile açıyor.
Kanıt: yukarıdaki görüntüler, `a22-qcdetail.cjs`, `sel-3-files.png`.
Etiket: Kapsam içi.

**P12-E7 · Yüksek · Disk Haritası ⌘A ve "Tümünü seç (N)" kişisel üst klasörleri de seçer; kalıcı modda tek onayla gider.** `full` senaryosunda ⌘A 9 öğe seçti: `~/Downloads`, `~/Movies`, `~/Projeler`, `Xcode.app` dahil (`dm-4-cmdA.png`); onay penceresi yolları ve toplamı (56,3 GB) gösteriyor ama öğe başına boyut yok ve "Klasörler tüm içerikleriyle birlikte temizlenir" genel uyarısı tek satır. Korunan ağaç listesi `Library/Keychains`, `Library/Application Support/MacCare`, `Library/Mobile Documents`, `.Trash`, `.ssh`, `.gnupg` + `Library` kökü + üst düzey nokta girdileridir (`src/scanner/disk_map.rs:585-625`); `Documents`, `Desktop`, `Pictures` listede yok, yani gerçek bir ev klasöründe ⌘A bunları da seçer. Genel Bakış'taki "kişisel kategoriler yalnız tek tek seçilir" ilkesi (`app.js:1666,1742-1745`) burada uygulanmıyor. İyi yan: seçilemeyen karo anlaşılır uyarı veriyor, varsayılan mod Çöp.
Kanıt: `dm-4-cmdA.png`, `dm-5-confirm.png`, `a6-diskmap.cjs`; `ui/diskmap.js:657-664`; `src/scanner/disk_map.rs:585-625`.
Etiket: Kapsam içi (AGENTS kuralıyla çelişmez: yalnız arayüz seçim politikası ve onay sürtünmesi).

### Orta

**P12-E8 · Orta · Sonuç ve hata bantları 4–4,5 sn'de kendiliğinden siliniyor; sonuç raporu ve geri alma yolu kalıcı değil.** `BAND_SUCCESS_MS=4000`, `BAND_ERROR_MS=4500` (`app.js:306-307`); `af-2-7500ms.png`: 7,5 sn sonra bant yok, ekranda yalnız robot cümlesi. Kısmi başarıdaki "İlk sorun: …" ayrıntısı (`app.js:1831`) aynı sürede kaybolur; ne taşındığına dair kalıcı özet yalnız İstatistikler günlüğünde. Mesajlarda "Çöp Sepeti'nden nasıl geri alınır" ya da "Çöp'ü göster" yok.
Kanıt: `af-1-1500ms.png`, `af-2-7500ms.png`; `ui/app.js:306-307,754-808,1827-1839`.
Etiket: Kapsam içi.

**P12-E9 · Orta · Kullanıcının kendi iptali kırmızı hata bandı olarak gösteriliyor.** Disk Haritası'nda İptal sonrası "Tarama iptal edildi" hata ikonu ve kırmızı zeminle çıkar (`dmc-1-after-cancel.png`); kaynak `showResultMotion(trigger, false, …)` (`diskmap.js:608`).
Kanıt: `dmc-1-after-cancel.png`, `a14-dmcancel.cjs`; `ui/diskmap.js:605-608`.
Etiket: Kapsam içi.

**P12-E10 · Orta · Boş durumlar tutarsız ve çıkışsız; aşırı iddialı.** Genel Bakış: "Temizlenecek bir şey bulunamadı. Mac'in tertemiz." (yalnız önbellek/günlük/geliştirici taranmıştı; büyük dosya ve indirilenler taranmadı) + "Tümünü seç (0)", "Seçilenleri temizle" düğmeleri duruyor. Hızlı Temizlik: üç "0 B / Temizlenecek öğe yok" kartı ve veriye bağlı olmayan "Güvenle temizlenebilir / İşaretliyse temizlenir / İsteğe bağlı seçim" etiketleri, cümle yok. Tarayıcı: sıfırlarla dolu tablo, hiç cümle yok; `inspected` (kaç tarayıcı bulundu) arka uçtan geliyor (`src/tauri_commands/browser.rs:34,100`) ama arayüzde kullanılmıyor (`grep inspected ui/app.js` boş), bu yüzden "kurulu değil" ile "boş" ayrılamıyor. Fotoğraflar: üç sıfır kart + beş sıfır çip, cümle en altta. Yalnız Çift Dosyalar ("Kopya bulunamadı. Bu konumda aynı içerikli dosya yok.") ve Disk Haritası ("Bu klasörde yer kaplayan öğe yok") cümleli; hiçbirinde sonraki adım (Derin Analiz, Disk Haritası) önerilmiyor.
Kanıt: `em-ov.png`, `em-qc.png`, `em-br.png`, `em-ph.png`, `a13-empty.cjs` çıktısı; `ui/app.js:1707`; `src/tauri_commands/browser.rs:34`.
Etiket: Kapsam içi.

**P12-E11 · Orta · Derin Analiz seçenekleri düğmeyle bağlantısı belirsiz.** "Derin Analiz'e ekle" kutuları Hızlı Tarama düğmesinin hemen altında ve etkin; İndirilenler kutusu işaretliyken Hızlı Tarama'ya basınca çağrı `start_quick_scan{}` olur, seçenek sessizce yok sayılır; kutusuz Derin Analiz de Hızlı Tarama ile birebir aynı sonucu verir (`start_deep_scan{downloads:false,largeFiles:false}`; `a16-misc.cjs`).
Kanıt: `a16-misc.cjs` çıktısı; `ui/app.js:1758-1765`; `ui/index.html:929-941`.
Etiket: Kapsam içi.

**P12-E12 · Orta · Seçim modeli: etiket, kapsam ve varsayılan politika ekrandan ekrana değişiyor; açıklama gizli.** (a) Genel Bakış "Seçimi kaldır (2)" 4 satır varken yalnız güvenli 2 satırı yönetir; elle seçilmiş kişisel satır işaretli kalır ve etiket "Tümünü seç (2)"ye döner (`a11-select.cjs`: `Caches:_ Development:_ Downloads:X`). Bunu açıklayan cümle `hidden` bir span'da (`index.html:974`, `1837`), görsel kullanıcıya hiç görünmez. (b) Çift Dosyalar'da üç ayrı düğme ("Önerilen seçim", "Seçimi kaldır (3)", "Hiçbirini seçme"), Fotoğraflar'da tek "Tümünü seç (8)". (c) Varsayılan seçim: Genel Bakış/Hızlı Temizlik önbellek+geliştirici işaretli; Tarayıcı önbellek + Safari geçmişi işaretli; Çift Dosyalar tüm önerilen kopyalar işaretli ve "Seçilenleri temizle" ilk görünümde etkin (`btnPulseGlow` 2,2 sn sonsuz animasyonuyla nabız atıyor; `a24-pulse.cjs`: `disabled:false`, `anim:'btnPulseGlow'`; Fotoğraflar'daki kapalı düğmede `anim:'none'`); Fotoğraflar hiçbir şey işaretli değil. Kişisel dosya silme kararında dört farklı güvenlik varsayılanı var. (d) Disk Haritası ⌘A/Shift ipuçları yalnız SVG `aria-label`'ında, görünür ipucu yalnız "Tek tık seçer · çift tık klasöre girer".
Kanıt: `a11-select.cjs`, `sel-1-deep.png`, `d-1-results.png`, `p-1-results.png`, `b-1-results.png`; `ui/app.js:1632-1653,1742-1745`; `ui/index.html:974,1836-1837`.
Etiket: Kapsam içi.

**P12-E13 · Orta · Çift Dosyalar kartı olmayan bir ayara yönlendiriyor.** "Kapsam: Paketler atlanır; gizli dosya ve en küçük boyut Ayarlar'dan." (`ui/index.html:1755`). Ayarlar'da yalnız "Gizli dosyaları yok say", "Hızlı Temizlik yaşı", "Büyük dosya eşiği" var (`a15-settings.cjs` alan listesi); çift dosya en küçük boyutu (`duplicateMinimumBytes`, 1 MiB) arayüzde düzenlenemez, yalnız kaydedilirken aktarılır (`app.js:4561`).
Kanıt: `a15-settings.cjs` çıktısı, `tour-cift-dosyalar-1080.png`; `ui/index.html:1755`; `ui/app.js:4561`.
Etiket: Kapsam içi.

**P12-E14 · Orta · Ayarlar: geçersiz değer sessizce kırpılıyor ve "başarıyla kaydedildi" deniyor; kaydedilmemiş değişiklik görünmüyor.** 0 gün ve 999999 MB girilip Kaydet'e basıldığında bant "Ayarlar başarıyla kaydedildi.", kaydedilen değerler 1 gün ve 10240 MB, alanlar "0" ve "999999" göstermeye devam eder (`a20-prefs-clamp.cjs`; `app.js:4538-4545,4579`, `parseBoundedInt` `app.js:4593`). Tema seçimi anında uygulanır, kayıtsız kalırsa yeniden açılışta kayıtlı temaya döner; ekranlar arası gidip gelince değişmiş ama kaydedilmemiş alanlar yerinde durur ve "kaydedilmedi" göstergesi yoktur (`a15-settings.cjs`: `save calls so far: 0`). Kaydet düğmesi sayfa başında, sabit değil (`position` zincirinde sticky yok).
Kanıt: `a20-prefs-clamp.cjs`, `a15-settings.cjs`, `set-1-full.png`; `ui/app.js:4500-4545,4579,4593`.
Etiket: Kapsam içi.

**P12-E15 · Orta · "Yalnız Yerel" ipucu erişilemez; gizlilik vaadini destekleyen kanıt ve geçmişi silme yolu yok.** Üst çubuktaki rozet `title="MacCare ağa bağlanmaz; her şey bu Mac'te kalır"` taşıyor ama `pointer-events-none` ve odaklanamaz (`index.html:883-886`); `elementFromPoint` rozet merkezinde `HEADER` döndürüyor (`a16-misc.cjs`), yani ipucu fare ve klavyeyle hiç görünmez. Ayarlar'daki "Ağ erişimi / telemetri: YOK" statik etiket; teknik dayanak (`tauri.conf.json:33` `connect-src 'self' ipc:`) kullanıcıya gösterilmiyor. İstatistik geçmişini silme/dışa aktarma düğmesi yok (`a15-settings.cjs`: sil/dışa/sıfırla içeren düğme yok); "yerel istatistiği kapat" var ama mevcut geçmişi temizlemez.
Kanıt: `a16-misc.cjs`, `a15-settings.cjs`; `ui/index.html:883-886`; `tauri.conf.json:33`.
Etiket: Kapsam içi.

**P12-E16 · Orta · "KİLİTLİ" rozeti açıklamasız; geçmiş kutusu varsayılan seçili.** Rozet 10 px, `title`/`aria-label` yok, yanında "tarayıcıyı kapat" metni yok (`index.html:1567`); onayda "Tarayıcıyı kapatman önerilir" ancak sonra görünür. Kilitli kutu seçilebilir kalır. Ekran "Çerezler varsayılan seçilmez" diye güvence verir ama Safari "Tarama Geçmişi" varsayılan işaretli (`b-1-results.png`, `a4-browser.cjs`), kullanıcı geçmişin de silineceğini onay metninde ("Safari · Geçmiş: 1 dosya") öğrenir.
Kanıt: `b-1-results.png`, `b-2-confirm.png`; `ui/index.html:1567`; `ui/app.js:2381,2415-2418`.
Etiket: Kapsam içi.

**P12-E17 · Orta · Aynı kategori üç farklı adla; aynı sayfada iki farklı şeye aynı ad.** Genel Bakış "Uygulama önbellekleri / Günlük dosyaları / Geliştirici artıkları" (`app.js:1660-1662`), Hızlı Temizlik "Sistem Önbellekleri / Sistem Günlükleri / Geliştirme Artıkları" (`app.js:1889-1891`), İstatistikler "Sistem Önbellekleri / Sistem Günlükleri / Geliştirme Kalıntıları" (`app.js:4260-4278`). Hızlı Temizlik sonuç sayfasında "Sistem Önbellekleri" kartı `~/Library/Caches`, hemen altındaki "Sistem önbellekleri" satırı ise `/Library/Caches` (yönetici yardımcısı) anlamına geliyor (`q-2-results-bottom.png`, `perm-7-sysroots.png`). KPI birimi Genel Bakış'ta "Görev", İstatistikler'de "İşlem" (`app.js:1487`, `4227`).
Kanıt: `fr-2-results.png`, `q-1-results.png`, `af-3-stats.png`, `perm-7-sysroots.png`; yukarıdaki satırlar.
Etiket: Kapsam içi.

**P12-E18 · Orta · Gruplama ve çakışan yollar.** Genel Bakış (özet) "Temizlik" grubunda, Disk Haritası (çözümleme aracı) "Temizlik"te, İstatistikler (temizlik geçmişi) "Sistem"de; Çöp Sepeti hiçbir grupta yok (E2). Üç ayrı yol büyük/eski dosyaya götürüyor: Derin Analiz "500 MB üstü büyük dosyalar / 30 günden eski İndirilenler", Disk Haritası "Büyük dosyalar" sekmesi ve `~/Downloads` önceden seçili ön ayarı; hangisinin ne zaman kullanılacağı ekranlarda anlatılmıyor. Birincil eylem etiketleri de tek kalıba bağlı değil (Hızlı Tarama, Taramayı Başlat, Tarayıcıları Tara, Kopyaları Bul, Kütüphaneyi Tara, Haritayı Çıkar, Uygulamaları Tara, Öğeleri Tara; her biri kendi içinde anlaşılır, ama Genel Bakış "Hızlı Tarama" ile "Hızlı Temizlik" ekran adı çakışır).
Kanıt: `tour-*.png`, `a16-misc.cjs` (`nav` çıktısı); `ui/index.html:802-860`.
Etiket: Kapsam içi.

### Düşük

**P12-E19 · Düşük · İzin penceresi: kapsam cümlesi yok, iptal sessiz, yeniden başlatma ipucu geç.** FDA penceresi "Çöp Sepeti'nin içeriğini ölçmek ve boşaltmak için…" der ama "MacCare bu izni yalnız Çöp Sepeti için kullanır" demez; "Boyutu ölç" gibi zararsız bir eylem geniş bir izne bağlanır. Boşaltma onaylandıktan sonra izin penceresi Vazgeç ile kapanınca hiçbir bildirim çıkmaz (`perm-6-after-cancel.png`: bantta yalnız önceki "Çöp Sepeti hacmi: 3,0 GB"). "Gerekirse MacCare'i kapatıp yeniden açın" yalnız 5 dk zaman aşımından sonra görünür (`app.js:1104`, `permission-logic.js:16`). "Sistem Konumlarını Ölç" doğrudan yönetici izni penceresini açar (`app.js:2116-2121`).
Kanıt: `perm-1-fda.png`, `perm-6-after-cancel.png`, `perm-7-sysroots.png`.
Etiket: Kapsam içi.

**P12-E20 · Düşük · İlk açılışta yardım ya da üç adımlık yönlendirme yok; "CANLI" rozetleri statik.** Arayüzde yardım/rehber metni yok (arama: yardım, ilk açılış, nasıl çalışır yok). "CANLI" (robot) ve "CANLI TARAMA" (Hızlı Temizlik, boşta; `index.html:1112`) rozetleri canlılık göstermiyor, süs.
Kanıt: `tour-genel-bakis-1080.png`, `tour-hizli-temizlik-1080.png`.
Etiket: Kapsam içi.

**P12-E21 · Düşük · Gezinmede `aria-current` yok.** Etkin öğe yalnız görsel (`a16-misc.cjs`: on bir `.nav-item` için `aria-current` boş). Önceki turda biliniyordu (erişilebilirlik grubu).
Etiket: Kapsam içi.

**P12-E22 · Düşük · Onay metni ilgisiz cümle taşıyor.** `IRREVERSIBLE_TEXT` ("Klasör seçiliyse taramadan sonra klasöre eklenen dosyalar da silinir.", `app.js:967`) Genel Bakış/Hızlı Temizlik gibi klasör seçmeyen akışlarda da çıkıyor (`danger-dark.png`); ayrıca "Seçimin kişisel dosyalar içeriyor." (`app.js:1788`) tamlayan eki bozuk.
Kanıt: `danger-dark.png`, `sel-2-personal-confirm.png`; `ui/app.js:967,1788`.
Etiket: Kapsam içi.

## 4. Geliştirme önerileri

**P12-G1 · Fayda: çok yüksek · Efor: M · Dosyalar: `ui/app.js` (DISPOSAL_DONE 962, 1835-1838, readCleanReport 1876, updateStatisticsUI 4197-4239), `ui/index.html` (KPI 984-989, 2445-2482, trashCard 1244-1276) · E1, E2, E8**
Önce: "Harika! 8,2 GB alan Çöp Sepeti'ne taşındı." + KPI "Kazanılan Alan 8,2 GB". Sonra: "8,2 GB Çöp Sepeti'ne taşındı. Disk alanı Çöp'ü boşaltınca açılır. [Çöp Sepeti'ni göster] [Çöp'ü boşalt]" (sonuç bandı kalıcı, bkz. G7); KPI ikiye: "Çöp'e taşınan" ve "Gerçekten boşalan (kalıcı/güvenli silme + Çöp'ü boşalt)"; "Geri kazanım eşdeğeri" yalnız gerçekten boşalan bayttan hesaplansın ya da kalksın. Çöp Sepeti kartı `data-scan-results` dışına (ekranın kendi gövdesine, taramadan bağımsız) ya da kenar çubuğuna "Çöp Sepeti" girişi. "Çöp'ü boşalt" bağlantısı mevcut onay + FDA kapısını açsın (AGENTS: yalnız kullanıcının "Boşalt" eylemi ve aynı onay; doğrudan çalıştırmaz).

**P12-G2 · Fayda: yüksek · Efor: M · Dosyalar: `ui/app.js` (1758-1778, 1933-1966, 2185-2200), `ui/index.html` (921-980, 1100-1160) · E3, E11, E17, E18**
Tek tarama sonucu bileşeni ve tek `CATEGORY_TITLES` tablosu: Genel Bakış'ın "Hızlı Tarama"sı Hızlı Temizlik'in aynı sonuç görünümünü kullansın (ya da Genel Bakış taramayı Hızlı Temizlik ekranına devretsin); Hızlı Temizlik de "Dosyaları gör"ü alsın. "Sistem önbellekleri" adı yalnız `/Library/Caches` için, `~/Library/Caches` için "Kullanıcı önbellekleri". Arka ucun tek `LAST_SCAN`ı için kısa vadeli önlem: arayüz her tarama sonucuna `scanId` iliştirip başka ekranın taraması sonrası eski sonucu "Yeniden tara" uyarısıyla pasifleştirsin.

**P12-G3 · Fayda: yüksek · Efor: S · Dosyalar: `ui/index.html:916,922`, `ui/app.js` (runOverviewScan 1775, runOverviewClean 1835, updateSystemMonitorMeters 1497-1535) · E4**
Hero metni durumdan türesin: boşta "Hazırım. Taramayı sen başlatırsın."; tarama sürerken "Taranıyor…"; disk eşik üstünde "Disk %99 dolu. Önce Çöp Sepeti'ni boşaltmayı ve büyük dosyalara bakmayı dene." + iki bağlantı (Çöp'ü boşalt, Disk Haritası); sonuçta "8,2 GB bulundu". "Mac'iniz güvende, optimize edilmiş" cümlesi kaldırılsın.

**P12-G4 · Fayda: yüksek · Efor: S (dürüst metin) + L (gerçek iptal) · Dosyalar: `ui/app.js:163-207`, yedi `data-scan-progress` bölgesi, `src/tauri_commands/{quick,browser,folders}.rs` (iptal bayrağı, Disk Haritası'ndaki gibi) · E5**
Önce: "Sonuçlar derleniyor…" takılı. Sonra: "Taranıyor… 14 sn" (geçen süre), 10 sn sonra "Büyük klasörlerde birkaç dakika sürebilir"; sahte aşama metinleri kalksın. Uzun vadede Disk Haritası'ndaki sayaç + İptal kalıbı diğer taramalara. Tarama sürerken öteki tarama düğmeleri ve Derin Analiz kutuları da kilitlensin (global `scanBusy`).

**P12-G5 · Fayda: yüksek · Efor: S–M · Dosyalar: `ui/app.js` (1785-1793, 2211-2218, 2022-2028, renderQcResults 1933) · E6, E22**
Onay metni: "Seçili 2 grup · 5 öğe · 8,2 GB temizlenecek." + Disk Haritası'ndaki gibi ilk 5 yol ve "…ve N öğe daha"; kalıcı modda toplam boyut kırmızı bantta da yazsın. Hızlı Temizlik kartlarına Genel Bakış'ınki gibi "Dosyaları gör" (veri `scan.items` içinde hazır). Çöp'ü boşalt onayı: mümkünse son ölçülen boyutu ("≈3,0 GB") göstersin, ölçülmediyse "boyut ölçülmedi". `IRREVERSIBLE_TEXT`'in klasör cümlesi yalnız klasör seçen akışlarda.

**P12-G6 · Fayda: yüksek · Efor: S · Dosyalar: `ui/diskmap.js` (selectAll, ⌘A işleyicisi), onay `trashSelected` 647-690 · E7**
⌘A / "Tümünü seç" ev klasörü kökünde `Documents, Desktop, Pictures, Movies, Music, Downloads` gibi kişisel üst klasörleri atlasın ("tek tek seçilir", Genel Bakış ilkesi) ve etiket "Güvenli olanları seç (N)" desin; kalıcı/güvenli modda ve kişisel klasör içeren seçimde onayda ek sürtünme (ör. onay düğmesi 3 sn geri sayımla etkinleşsin). AGENTS kuralıyla çelişmez; seçim politikası arayüzdedir.

**P12-G7 · Fayda: orta · Efor: S–M · Dosyalar: `ui/app.js:306-307,754-808,906-948`, `ui/diskmap.js:608`, boş durum bölgeleri · E8, E9, E10**
Sonuç/hata bandı otomatik kapanmasın, kapat düğmesiyle kapansın (ya da "Son işlem" şeridi bir sonraki işleme kadar kalsın); "İlk sorun" ayrıntıları genişletilebilir listeyle. İptal nötr tonda ("Tarama iptal edildi", bilgi bandı). Tek boş durum bileşeni: ikon + tek cümle + sonraki adım düğmesi ("Derin Analiz'i dene", "Disk Haritası'nı aç"); `inspected` kullanılarak "3 tarayıcı bulundu; temizlenecek veri yok" / "Tarayıcı bulunamadı"; "Mac'in tertemiz" yerine "Önbellek, günlük ve geliştirici artıklarında temizlenecek bir şey bulunamadı."

**P12-G8 · Fayda: orta · Efor: S · Dosyalar: `ui/app.js:1632-1653,1742-1765`, `ui/index.html:929-941,974` · E11, E12**
Derin Analiz kutuları yalnız Derin Analiz'e basılınca anlam kazanıyor: kutuları düğmenin yanına "Derin Analiz seçenekleri" açılır bölmesi olarak taşı ya da Hızlı Tarama'ya basılınca işaretliyse "Seçenekler yalnız Derin Analiz'de" notu; hiçbir kutu işaretli değilken Derin Analiz düğmesi kapalı. `overviewSelectAllHint` görünür satıra ("2 kişisel kategori elle seçilir"); "Seçimi kaldır" tüm işaretleri temizlesin. Varsayılan seçim politikası tek tabloya (kişisel dosya → boş, önbellek → dolu) bağlansın; Çift Dosyalar'da "Seçilenleri temizle" ilk görünümde seçim özeti okunana dek nabız atmasın.

**P12-G9 · Fayda: orta · Efor: S · Dosyalar: `ui/index.html:883-886,1567`, `ui/app.js:1009-1035,1098-1107` · E15, E16, E19**
"Yalnız Yerel" rozetini odaklanabilir düğme yap, tıklayınca kısa açıklama (ağ yok, telemetri yok, veriler `~/Library/Application Support/MacCare` altında) + "İstatistik geçmişini sil" (Ayarlar'a, onaylı). "KİLİTLİ" rozetine `title`/görünür satır altı "Chrome açık; kapatınca seçilebilir". FDA penceresine "MacCare bu izni yalnız Çöp Sepeti için kullanır" ve "İzin verince uygulamayı yeniden açmanız gerekebilir" satırları; iptalde "Çöp Sepeti boşaltılmadı" bandı.

**P12-G10 · Fayda: orta · Efor: S · Dosyalar: `ui/index.html:1755`, `ui/app.js:4500-4579` · E13, E14**
Çift Dosyalar kartında ölü atıfı kaldır ya da Ayarlar'a "Çift dosya en küçük boyutu (MB)" alanı ekle. Kaydet sonrası kırpılan değerleri alana geri yaz ve "0 geçersiz; 1 gün olarak kaydedildi" uyarısı ver; `min`/`max` ile satır içi hata; kaydedilmemiş değişiklikte Kaydet düğmesi vurgulansın ve sayfa başında sabit (sticky) kalsın.

**P12-G11 · Fayda: orta · Efor: S · Dosyalar: `ui/index.html:802-860`, `ui/app.js` · E18, E20, E21**
Genel Bakış'ın altına tek satır "1 Tara · 2 Gözden geçir · 3 Onayla (varsayılan: Çöp Sepeti'ne taşır, geri alınabilir)" ve ilk kullanımda kapanabilir. İstatistikler'i "Sistem"den "Yönetim"e ya da Temizlik'in altına taşıyıp Çöp Sepeti'ni de bir ekran olarak ekle; `aria-current="page"` ekle.

## 5. İyi çalışanlar

1. **Onay penceresi iskeleti.** Odak Vazgeç'te, Enter varsayılan odakta iptal eder (`a23-danger.cjs`: açık/koyu temada 0 temizlik çağrısı), Esc ve dış tık iptal, mod menüsü her işlemde, kalıcı modda kırmızı kenar + "geri alınamaz" bandı + "KALICI OLARAK SİL" etiketi, güvenli silme notu (`danger-light.png`, `danger-dark.png`). Korunmalı.
2. **Tarama kendiliğinden başlamıyor.** Genel Bakış açılışında çağrı kaydında yalnız metrik/tercih komutları var; tarama düğme tıklamasıyla başlıyor (`a2-firstrun.cjs`, `calls:`), gezinme taramayı başlatmıyor.
3. **Disk Haritası geri bildirimi.** Sayılı ilerleme (taranan öğe, toplanan bayt, geçerli yol) + İptal (`dm-1-progress.png`), korunan karoya tıklayınca "Korunan konum… seçilemez, hiçbir biçimde silinmez" uyarısı, ⌘A sonrası "8 öğe seçildi · 1 korunan veya özet satırı atlandı" (`dm-4-cmdA.png`), görünür ipucu "Tek tık seçer · çift tık klasöre girer".
4. **Kişisel medya için ihtiyatlı varsayılan ve netlik.** Fotoğraflar'da hiçbir şey ön seçili değil, düğme "0 fotoğraf seçildi" ile kapalı; Çift Dosyalar'da "Bunu sakla" radyosu, "En eski · saklanacak" etiketi ve "Saklanacak dosyaya hiçbir biçimde dokunulmaz" notu (`p-1-results.png`, `d-1-results.png`).
5. **İzin penceresi akışı.** Tek amaç, durum yoklaması, izin gelince onaylanmış işlemin kendiliğinden sürmesi (Çöp boyutu "3,0 GB" geldi, `perm-3-after.png`), Vazgeç/Esc/dış tık, "Tekrar dene" (`perm-1-fda.png`, `perm-2-waiting.png`).
6. **Kalıntı penceresi şeffaflığı.** Uygulama + tüm kalıntılar yol ve boyutla onaydan önce listelenir, odak Vazgeç'te, mod menüsü içinde (`ap-2-modal.png`).
7. **Dokununca-seç tutarlılığı.** Hızlı Temizlik kartı, Tarayıcı satırı, Fotoğraf satırı ve Genel Bakış satırı satır gövdesine tıklanınca değişiyor (`a18-rowclick.cjs`), klavye Enter'ı da çalışıyor (`bindRowSelect`).

## 6. Doğrulanmadı / ölçülemedi

- **Gerçek Tauri/WKWebView penceresi.** Her şey headless Chromium + taslak arka uçla görüldü; yerel `select`, odak halkası, animasyon süreleri, `title` ipucu davranışı WebKit'te ölçülmedi. E15'in "ipucu görünmez" sonucu hesaplanmış stil (`pointer-events:none`) ve `elementFromPoint` ile gösterildi, WebKit'te ayrıca denenmedi.
- **Çöp'e taşımanın boş alanı değiştirmemesi** gerçek diskte ölçülmedi (kurallar gereği gerçek Çöp'e dokunulmadı); E1 mekanizması AGENTS.md'deki aynı-birim `.Trash` yeniden adlandırma tarifine ve macOS Çöp'ünün davranışına dayanır. Finder'da "Geri Koy"un bu yöntemle çalışıp çalışmadığı doğrulanmadı (önceki turda da açıktı); "Çöp Sepeti'nden geri alınabilir" ifadesinin kapsamı buna bağlıdır.
- **Tam Disk Erişimi verildikten sonra uygulamanın yeniden açılması gerekip gerekmediği**; gerekiyorsa izin penceresi 5 dk yoklar ve ancak sonra yeniden başlatma ipucunu verir (E19). Gerçek pencerede denenmedi.
- **Uzun tarama süreleri.** 14 sn'lik gecikme benim yapay değerim; gerçek bir ev klasöründe Hızlı/Derin/Çift/Fotoğraf taramasının kaç sn sürdüğü ölçülmedi, E5'in etkisi buna göre artar ya da azalır.
- **Uygulamalar, Başlangıç, istatistik güncellemesi** taslak tarafından taklit edilmediği için `a12-apps-startup.cjs`, `a10-after.cjs` içinde yerel taslakla gösterildi (DTO şekilleri `ui/app.js` okuyuşlarından). Gerçek arka uç yanıtları doğrulanmadı.
- **E3 bayat sonuç senaryosu.** Arayüz tarafı gerçek, arka ucun `LAST_SCAN` anlamı `quick.rs:325-377` okunarak taslakta modellendi (`a17-stale.cjs`). Gerçek komutla doğrulama B grubunun işidir.
- **Sistem İzleme** ve **Genel Bakış canlı sistem kartı**: taslak yalnız disk metriği verdiği için RAM/CPU/pil değerleri ve "Donanım bilgisi bekleniyor" satırı değerlendirilemedi.
- **VoiceOver, koyu tema genelinde ekranlar ve 800×600 düzeni**: yalnız kırmızı onay penceresi koyu temada, Genel Bakış 800×600'de (birincil düğme ilk ekranda, `mi-1-800x600.png`) bakıldı; geri kalanı Defne/Ece/Lale kapsamındadır.
- **Gerçek hata metinleri.** Kısmi temizlikte "İlk sorun: <yol>: <hata>" satırının dili (Türkçe/İngilizce) gerçek arka uçla görülmedi (önceki tur "İngilizce ret" bulmuştu); bu raporda doğrulanmadı.

## 7. En önemli 3 şey

1. **P12-E1 + E2 (Kritik/Yüksek):** Çöp'e taşınan bayt "Kazanılan alan" ve "geri kazanım eşdeğeri" olarak sunuluyor; disk boşalmıyor, Çöp'ü boşaltma yolu taramaya bağlı bir kartın içinde saklı ve hiçbir sonuç mesajında anılmıyor. Disk dolu kullanıcı "Harika!" mesajıyla hedefine ulaşmadan ayrılır.
2. **P12-E3 (Yüksek):** Genel Bakış ve Hızlı Temizlik aynı `start_quick_scan`'i farklı adlarla ve ayrı durumla sunuyor; arka uç tek tarama durumunu paylaştığı için bir ekranın taraması diğerinin satırını bayatlatıyor ve temizlik "Hiçbir öğe taşınamadı." ile yanlış nedenle bitiyor.
3. **P12-E5 + E6 (Yüksek):** Beklemede sahte aşama metni (1,8 sn'den sonra "Sonuçlar derleniyor…" takılı), iptal yok; en çok kullanılan iki akışın onayı (ve Hızlı Temizlik'in sonuç listesi) boyut/yol göstermiyor — kullanıcı ne beklediğini ve ne sileceğini bilemiyor.
