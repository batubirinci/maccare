# Deniz — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Deniz (33), görme engelli yazılım testçisi: VoiceOver + klavye, ışığa duyarlı (koyu mod), hareket hassasiyeti var. 10 görev, uygulamanın gerçek kodu üzerinden izlendi; kod değiştirilmedi, uygulama açılmadı, tarama başlatılmadı.
İzlenen dosyalar: `ui/index.html` (menü 783-860, modallar 2651-2760, tarama blokları, CSS 41-43, 534-575, 679-760), `ui/app.js` (tarama akışı 163-230, hareket motoru 297-890, modallar 988-1247, menü 1258-1337, ayarlar 4406-4577), `ui/diskmap.js` (tamamı), `ui/diskmap-logic.js` (`tileAria`), `ui/tw.config.js`, `tauri.conf.json`, `src/persistence.rs`, `src/scanner/disk_map.rs`, `tests/ui_contract.rs` (a11y sözleşmeleri).
Karşıtlık oranları CSS belirteçlerinden WCAG formülüyle hesaplandı (render edilmiş piksel değil). Etiket/başlık/alt/`aria-label` taramaları salt okunur `node -e` ile yapıldı.
Çalışanlar (kanıtlı):
- İkonların tamamı `aria-hidden` (üç dosyada ihlal yok); adsız düğme/bağlantı yok (statik 0); dinamik düğmeler ad taşıyor (`app.js:3700` "X uygulamasını kaldır", Disk Haritası satırları `diskmap.js:292-294`).
- Başlangıç anahtarı `role="switch"` + `aria-checked` + görünür "Açık/Kapalı" metni + odak geri verme (`app.js:3793,3838-3840`); Çift Dosyalar `radiogroup` (`app.js:2661`).
- İzin penceresi: canlı bölge, ilk odak, odak geri verme (`app.js:1044-1125`). Onay penceresi: Esc, Tab tuzağı, ilk odak "Vazgeç" (`app.js:1205,1239-1246`).
- Ekran değişiminde `h1` odağı + kaydırma sıfırlama (`app.js:1285-1291`); treemap `listbox/option` + roving tabindex + yan yana liste alternatifi; hareketi azalt çift kilidi (`index.html:534-563`).

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | Yalnız klavyeyle tüm ekranlar arasında gezinme | 🟡 Kısmi | Menü `<a href>` (`index.html:803-860`) → `click` + `preventDefault` (`app.js:1331-1337`) → `switchView` → `swapToView` h1 odağı (`1286-1291`). Denetimler yerel `button/a/input/select`. Kopukluklar: lightbox tetikleyicisi odaksız `div` (`app.js:3299,3328`), `role="tab"` deseni eksik (`index.html:1406-1410`), 8 yerde etkinleştirilen düğme `disabled` olunca odak düşüyor (E4), "içeriğe atla" yok | Her ekrana ulaşır; işlem sonrası odağı kaybeder, fotoğraf önizlemesini açamaz, sekmelerde ok tuşları çalışmaz |
| 2 | VoiceOver ile menüde ekran adı + etkin ekran; ekran değişince odak/duyuru | 🟡 Kısmi | Ad: bağlantı metni (`index.html:806-857`). Etkin ekran yalnız sınıf: `updateNav` (`app.js:1258-1264`); `aria-current` yok (grep: index.html 0, app.js 0). 3 `<nav>` + `<aside>` etiketsiz (`index.html:783,800,834,848`); grup başlıkları `<nav>` dışında `div`. Duyuru: h1 `focus()` (`app.js:1288-1291`); 7/11 ekranda h1 metni menü adından farklı | Menüden etkin ekranı duyamaz; başlık odağı duyuruyu kurtarır ama ad menüdekinden farklı gelir |
| 3 | Tarama ilerlemesi ve sonucunun ekran okuyucuya duyurulması | 🟡 Kısmi | 8 panelde `role="status" aria-live="polite"` (`index.html:948,1152,1366,1487,1761,1952,2088,2180`); `runScanFlow` (`app.js:183-207`): `hidden` kalkar + aşama metni aynı turda yazılır; aşama metni sahte 900 ms zamanlayıcı (`163,191-194`); `progressbar` yok (`.scan-orb` `aria-hidden`); sonuç: h2 odağı (`209-213`); Genel Bakış özeti `robotQuote`'ta, canlı değil (`app.js:1764-1766`, `index.html:916`); Disk Haritası sayacı her 256 girdide atomik status (`diskmap.js:598-602`, `disk_map.rs:27,329`) | Başlangıçta odak düşer (E4); ilk aşama okunmayabilir; "Sonuçlar derleniyor…" tarama bitene dek takılı kalır; toplam boyutu Genel Bakış'ta başlıktan duymaz |
| 4 | Onay penceresinde odak tuzağı, Esc, odağın geri dönmesi | 🟡 Kısmi | `showConfirmModal` (`app.js:1138-1210`): `role="dialog" aria-modal` (`index.html:2670`), ilk odak "Vazgeç" (`1205`), `trapFocus` (`988-999`), Esc `window`'da (`1242-1246`), kapanışta `modalReturnFocus.focus()` (`1222`). Eksikler: `aria-describedby` yalnız `#modalDesc` (E3); dönülecek düğme çoğu akışta hemen `disabled`/yeniden çizilir (E4); `appLeftoverModal` Esc'i pencere öğesine bağlı (`3545-3561`); lightbox'ta odak yönetimi yok (`3129-3188`) | Esc/Tab güvenilir; kalıcı silmede "geri alınamaz" okunmaz, kapanışta odak çoğu zaman gövdeye düşer |
| 5 | Disk Haritası treemap'i klavye + ekran okuyucu; liste alternatifi | 🟡 Kısmi | Karo = `<g role="option" aria-label aria-selected\|aria-disabled tabindex>` (`diskmap.js:117-157`), svg `role=listbox aria-multiselectable` (`index.html:1397`), ok/Home/End/Space/Enter (`850-867`), Backspace/⌘A/Esc (`876-889`). Liste: etiketli onay kutusu + "klasörüne gir" + "Finder'da göster" (`292-294`). Kopukluk: listeden/breadcrumb'dan girişte `innerHTML` yenilemesi odağı düşürür (`274,360,556-569,796`), girilen klasör duyurulmaz, tab deseni eksik (E21), kısmi başarıda neden kaybolur (E1) | Haritayı ok tuşlarıyla gezer, Space ile seçer; listeden her klasör girişinde odak kaybolur, işlem hatasının nedenini göremez |
| 6 | "Hareketi azalt" (sistem + uygulama içi): animasyonlar kapanıyor mu | ✅ Tam | `_cachedReduceMotion = uygulama \|\| OS` (`app.js:313-330`); CSS çift kilit `@media (prefers-reduced-motion)` + `body.reduce-motion` (`index.html:534-563`) tüm `animation/transition` süresini sıfırlar, döngüler `iteration-count:1`; JS animasyonları `_cachedReduceMotion` ile korumalı (`app.js:347,385,435,465,549,577,693,720,740,769,798,812,826`); `scan-orb`/`btn-pulse`/`dm-scan` açıkça kapalı (`index.html:571,601,659`). Küçük sapmalar E26 | Hareketler gerçekten kapanır; OS ayarı çalışırken değişirse ve ayar kaydedilmezse küçük sapmalar (E13, E26) |
| 7 | Koyu/açık mod, yüksek karşıtlık: oranlar, durumun yalnız renkle verilmemesi | 🟡 Kısmi | Koyu tema kapsamlı (`index.html:51-251`); hesaplanan metin çiftleri 6,1-13,8:1. `prefers-contrast`/`forced-colors` yok (grep). Varsayılan `Appearance::Light` (`persistence.rs:50`); tema IPC'den sonra uygulanır (`app.js:1449-1459`). Odak halkası açıkta 2,63:1 (E11). Disk çubuğu eşikte yalnız renk değiştirir (`app.js:1496-1501`) | Koyu mod çalışır; ama varsayılan/açılış açık tema, yüksek karşıtlık için ayrı stil yok, disk uyarısı yalnız renkle |
| 8 | Pencereyi çok daraltma (compact) ve yazı boyutunu büyütme | 🟡 Kısmi | Min pencere 800×600 (`tauri.conf.json` windows); menü sabit `w-60`; ızgaralar `md:`/`lg:` ile duyarlı (koşulsuz yalnız 2 satır: `index.html:1375,2336`); `dm-split` ≤940 px'te tek sütun (`index.html:675`). Yazı px sabit: etiketler 10/11 px, 104 statik düğmenin 72'si (`tw.config.js:77-86`); `zoomHotkeysEnabled` ve yazı boyutu ayarı yok; ana alan `overflow-x-clip` (`index.html:891`) taşanı kaydırmasız keser | Yazıyı büyütmenin yolu yok; taşan içerik kırpılır, kaydırma çubuğu hiç görünmez (`index.html:41-43`) |
| 9 | Odak halkası, tıklama hedefleri, devre dışı düğme nedeni | 🟡 Kısmi | Halka: 3 px mercan, `:focus-visible`, tüm denetimlerde (`index.html:679-700,730`); koyuda 7,12:1, açıkta 2,63:1 (E11). Hedefler: menü ≈32 px, çip ≈28 px, satır 44 px, anahtar 56×32; yalnız bant kapatma ≈24 px (`index.html:490-499`). Devre dışı "Seçilenleri Temizle" düğmelerinde `title`/`aria-describedby` yok (`index.html:977,1168,1426,1858,2025`) | Halka açık temada zor seçilir; boş seçimde düğmenin neden kapalı olduğunu duymaz (Tab'a da girmez) |
| 10 | Hata/başarı mesajlarının süresi, okunabilirliği, VO erişimi; Türkçe etiket tutarlılığı | ⚠️ Riskli | `showInlineAlert` (`app.js:754-808`): hata `role=alert`, başarı `role=status` içerikle birlikte eklenir; otomatik kapanma 4,0/4,5 sn (`305-307,805`), duraklatma yok; bölümün SONUNA eklenir (`795`). `aria-label`'lı 13 düğmede durum/sonuç etiketi VO'ya görünmez (E9). Disk Haritası `showToast` hata nedenini gizli bölgeye yazar (`diskmap.js:681`, `app.js:936-948`), kısmi başarıyı başarı boyar (`683`) | Mesajlar okunamadan silinir; kısmi hatanın nedeni hiç görünmez; temizlik sonucu VO'ya güvenilir iletilmez; terim tutarsızlıkları (E29) |

## 3. Eksiklikler

**P09-E1 · Yüksek · Disk Haritası temizlik raporunda hata nedeni görünmez bölgeye yazılıyor, kısmi başarı "başarı" boyanıyor.**
- Bulgu: `issues` varsa neden metni hiç görünmez/duyulmaz; en az bir öğe taşındıysa düğme mint "başarı" olur. Hiç taşınamazsa hata bandı "0 öğe Çöp Sepeti'ne taşındı · 0 B serbest" der, neden yok. AGENTS'taki "<yol>: <neden>; hiçbir şey silinmedi" iletisi bu yolla kaybolur. Genel Bakış akışı doğru (`failed>0` → hata, `app.js:1819-1823`).
- Kanıt: `diskmap.js:680-683` (`showToast(...,'error')` + `ok = movedCount > 0`) → `app.js:936-948` (çapa = etkin ekranın İLK `button`'u = ilk kapsam çipi, `index.html:1324`) → `showInlineAlert` onu `closest('section')` içine ekler (`app.js:757-765`) → o bölüm `[data-scan-idle]` içindedir ve tarama başlarken `hidden` yapılmıştır (`app.js:186`; `[hidden]{display:none!important}` `index.html:573`).
- Etiket: Kapsam içi.

**P09-E2 · Yüksek · Etkin ekran ekran okuyucuya bildirilmiyor; menü landmark'ları etiketsiz.**
- Bulgu: Menüde hangi ekranda olduğu yalnız görsel (renk, kalın, gölge). Üç adsız "navigasyon" ve adsız yan çubuk; grup başlıkları ("Temizlik/Yönetim/Sistem") `<nav>`'a bağlı değil.
- Kanıt: `updateNav` yalnız sınıf değiştirir (`app.js:1258-1264`); `aria-current` yok (yalnız Disk Haritası breadcrumb'ında, `diskmap.js:271`); `<aside>` `index.html:783`, `<nav>` `800,834,848`, başlık `div`leri `799,833,847`.
- Etiket: Kapsam içi.

**P09-E3 · Yüksek · Onay penceresindeki güvenlik uyarıları ekran okuyucuya iletilmiyor.**
- Bulgu: "Geri alınamaz" bandı, güvenli silme notu ve kişisel dosya uyarısı pencere tanımına girmiyor. Varsayılan biçim kalıcıysa bant pencere hâlâ gizliyken açıldığı için `role="alert"` tetiklenmez; ilk odak "Vazgeç"te. VO kullanıcısı "Seçili 3 grup temizlenecek." duyar; kırmızı tema ve "geri alınamaz" yalnız görsel (tek ipucu onay düğmesinin adı "Kalıcı Olarak Sil"). Biçim menüsü açıkken değişirse görünür pencerede `role=alert` çalışır.
- Kanıt: `index.html:2670` (`aria-describedby="modalDesc"` yalnız); `app.js:1175` (`irreversibleEl.hidden = !danger`) < `1202` (pencere açılır) < `1205` (`cancelBtn.focus()`); uyarı kutuları `index.html:2692-2694`.
- Etiket: Kapsam içi. AGENTS ("Permanent modes turn the dialog red and say the action cannot be undone") VO için karşılanmıyor.

**P09-E4 · Yüksek · Odak kaybı: işlem başlayınca/bitince odak gövdeye düşüyor.**
- Bulgu: Tarama düğmesi `disabled` ve boşta bölge `hidden` olunca odak kaybolur; başarısızlıkta boşta bölge geri açılır ama odak taşınmaz (başarı yolu h2'ye odaklanır). Etkinleştirilen düğmeyi `disabled` yapıp odağı geri vermeyen 8 yer var. Proje sorunu biliyor ama yalnız Başlangıç anahtarında ve izin penceresinde çözmüş.
- Kanıt: `app.js:1673-1676,186-188,202-206,213`; `disabled` yapılan yerler `1966,1989,2022,3582,3721,3897,3986,4519`; Sistem konumları satırları yeniden çizilir `2155`; temizlik sonrası `cleanBtn` yine `disabled` `1746`; proje notu `1091`; doğru örnekler `3839,3857-3880`.
- Etiket: Kapsam içi.

**P09-E5 · Yüksek · Hata/başarı bantları okunamadan kapanıyor; duyuru güvenilirliği zayıf.**
- Bulgu: Otomatik kapanma 4,0/4,5 sn (WCAG 2.2.1); Disk Haritası uyarıları 3,5 sn, bilgi 2,5 sn; hover/odakta duraklatma yok. Bant bölümün sonuna eklenir, odak taşınmaz; VO konuşması başka olayla bölünürse mesaj kalıcı kaybolur. Başarı bandı `role="status"` ve içerikle birlikte eklenir (canlı bölge önceden DOM'da değil). Uzun nedenler tek mesaja sığdırılır ("İlk sorun: …").
- Kanıt: `app.js:305-307,795,805`; `767-785` (`role/aria-live` + içerik aynı anda); `diskmap.js:451,749`.
- Etiket: Kapsam içi.

**P09-E6 · Yüksek · Disk Haritası listesinde klasöre girince odak düşüyor, girilen konum duyurulmuyor.**
- Bulgu: "klasörüne gir", breadcrumb, "daha göster/tüm öğeleri göster" liste ve breadcrumb'ı `innerHTML` ile yeniler; odak gövdeye düşer. Liste VO için güvenli alternatif olduğundan her adımda baştan gezinmek gerekir. Haritada Enter ile girişte odak ilk karoya taşınır ama "Klasöre girildi: X, N öğe" duyurusu yok. Tarama bitince odak "Klasör yolu" nav'ına gider; sonuç özeti okunmaz.
- Kanıt: `diskmap.js:274,360,556-569,796,803-812`; `renderTreemap` odağı yalnız odak harita içindeyse geri verir `168,181`; bitiş odağı `638-640`.
- Etiket: Kapsam içi.

**P09-E7 · Orta · Tarama ilerleme canlı bölgesi örüntüsü ve sahte aşama metni.**
- Bulgu: Canlı bölge `hidden` iken görünür yapılıp içerik aynı turda yazılıyor; projenin kendi notu bu örüntüyü okunmayabilir sayıyor (izin penceresi için). Aşama metni gerçek ilerleme değil: 0,9 sn "Dosyalar inceleniyor…", 1,8 sn "Sonuçlar derleniyor…" ve orada kalır; yavaş taramada yanıltıcı. `progressbar` rolü yok; gerçek sayaç yalnız Disk Haritası'nda.
- Kanıt: `app.js:163,188-194`; `index.html:630-632` (not), `948-952`.
- Etiket: Kapsam içi.

**P09-E8 · Orta · Genel Bakış tarama özeti ekran okuyucuya iletilmiyor.**
- Bulgu: Odak "Tarama Sonuçları" h2'ye gider; toplam boyut yalnız `robotQuote`'a yazılır (canlı değil). Hızlı Temizlik'te özet h2'den hemen sonra okunur; Disk Haritası'nda özet duyurulmaz.
- Kanıt: `app.js:213,1764-1766`; `index.html:916`; Hızlı Temizlik `qcScanStatusText` `index.html:1163`.
- Etiket: Kapsam içi.

**P09-E9 · Orta · `aria-label` görünen metni içermiyor (13 düğme + 1 onay kutusu); durum etiketleri VO'ya görünmez.**
- Bulgu: Ses Denetimi/uyumluluk (WCAG 2.5.3) bozuk; ayrıca `aria-label` içeriği ezdiği için `setButtonBusy`/`buttonResult` etiketleri ("Taşınıyor…", "N öğe · X ✓") VO'ya hiç ulaşmaz; tek kanal bant (E5).
- Kanıt: `cleanBtn` ("Seçilenleri Temizle" ≠ "Seçilen grupları onaydan sonra temizle…", `index.html:977`), `qcCleanBtn:1168`, `dmScanBtn:1336` ("Haritayı Çıkar" ≠ "…haritasını çıkar"), `dmTrashBtn:1426`, `browserScanBtn`, `browserCleanBtn:1504`, `dupScanBtn`, `dupCleanBtn:1858`, `photosScanBtn`, `photosCleanBtn:2025`, `startupScanBtn`, `startupOpenLoginItemsBtn:2211`, `helperApproveBtn:2638`; `dmSelectAll:1413` ("Görünen tüm öğeleri seç" ≠ "Tümünü seç (N)"); etiket yazımı `app.js:637,694`.
- Etiket: Kapsam içi.

**P09-E10 · Orta · Disk Haritası ilerleme alanı her güncellemede tamamen yeniden yazılıyor; İptal düğmesi canlı bölgenin içinde.**
- Bulgu: `#dmProgEntries/#dmProgBytes/#dmProgCurrent` her `Channel` iletisinde yeniden yazılır, sınır yok; kapsayıcı `role="status"` (örtük atomik) ve `#dmCancelBtn` içeride. Odak başlangıçta düştüğü için İptal'e hızlı ulaşım yok (E4). VO konuşma davranışı bölüm 6'da.
- Kanıt: `diskmap.js:598-602`; arka uç her 256 girdide gönderir `disk_map.rs:27,329`; `index.html:1366-1383`.
- Etiket: Kapsam içi.

**P09-E11 · Orta · Açık temada odak halkası 3:1 altında.**
- Bulgu: Halka `#FF6B6B` 3 px: krem `#FFF8EC` üzerinde 2,63:1, beyaz kartta 2,78:1, mint `#7CF6EC` üzerinde 2,15:1 (WCAG 1.4.11 için 3:1). Koyuda `#FF8A8A` 7,12:1. Ekran geçişinde h1/h2 programatik odağı halkasız: düşük görmeli klavye kullanıcısı odağın nereye gittiğini göremez.
- Kanıt: `index.html:679` (`--focus-ring`), `697-700` (kural), `629` (h1 halkasız); oranlar belirteçlerden hesaplandı.
- Etiket: Kapsam içi.

**P09-E12 · Orta · Işığa duyarlı kullanıcı için açılış açık tema.**
- Bulgu: Varsayılan tema `Light`; macOS koyu modu yalnız "Sistem" seçilirse izlenir. Tema `DOMContentLoaded` sonrası `get_preferences` IPC cevabıyla uygulanır; gövde açık krem; boyama öncesi tema betiği yok. Kayıtlı koyu temada bile ilk karelerde açık yüzey olasıdır (süre ölçülemedi, bölüm 6).
- Kanıt: `persistence.rs:49-50`; `app.js:1357,1449-1459`; `index.html:764`; CSP `script-src 'self'` (`tauri.conf.json`), erken betik dosyası yok.
- Etiket: Kapsam içi.

**P09-E13 · Orta · Tema ve "hareketi azalt" seçimi anında uygulanıyor ama "Ayarları Kaydet" olmadan kalıcı değil.**
- Bulgu: Kaydedilmemiş değişiklik göstergesi yok; Deniz kapatıp açınca açık tema ve hareketler geri gelir. `localStorage` yazımı Tauri yolunda hiç okunmaz ve AGENTS'ın "tercihler yalnız Application Support/MacCare altında" kuralıyla gerilimlidir.
- Kanıt: `app.js:4492-4500` (radyo → `applyAppearance` + `localStorage`), `4503-4507` (kutu → `setCachedReduceMotion`); açılışta yalnız `prefs` okunur `1449-1459`.
- Etiket: Kapsam içi.

**P09-E14 · Orta · Yazı boyutu büyütme yolu yok; çoğu etiket 10-11 px.**
- Bulgu: `label-sm` 10 px, `label-md` 11 px, büyük harf + harf aralığı; 104 statik düğmenin 72'si bu boyutta (`text-label-sm` 158, `text-label-md` 42 kullanım). Uygulama içi boyut ayarı yok; pencere yapılandırmasında `zoomHotkeysEnabled` yok, kodda `zoom` araması boş.
- Kanıt: `tw.config.js:77-86`; `tauri.conf.json` windows.
- Etiket: Kapsam içi.

**P09-E15 · Orta · Kırpma ve kaydırma: `overflow-x-clip`, gizli kaydırma çubuğu, odaksız iç kaydırma kutuları.**
- Bulgu: Ana alan taşan içeriği kaydırmasız keser; tüm kaydırma çubukları gizli; `#modalDetails` ve `#appLeftoverList` `overflow-y-auto` ama `tabindex`/rol yok (klavyeyle kaydırma çalışma zamanında doğrulanmadı).
- Kanıt: `index.html:41-43,889-891,2661,2695`.
- Etiket: Kapsam içi.

**P09-E16 · Orta · Disk doluluk uyarısı yalnız renkle.**
- Bulgu: Eşikte çubuk `bg-primary-container` → `bg-error` olur; metin/ikon/`aria` yok ("%87 Dolu" aynı kalır). Pil segmentleri <%20'de renk değiştirir; orada yüzde metni var.
- Kanıt: `app.js:1496-1501,1534-1538,1583-1587,3966-3970`.
- Etiket: Kapsam içi.

**P09-E17 · Orta · Devre dışı düğmelerin nedeni anlatılmıyor.**
- Bulgu: `cleanBtn`, `qcCleanBtn`, `dmTrashBtn`, `dupCleanBtn`, `photosCleanBtn` `disabled`; `title`/`aria-describedby` yok (yalnız "Tümünü seç" düğmeleri taşır). `disabled` düğme Tab'a girmez; komşu özetler ("Seçilen: 0 B") canlı değil.
- Kanıt: `index.html:977,1168,1426,1858,2025`; `describedby` olanlar `975,1501,1836`.
- Etiket: Kapsam içi.

**P09-E18 · Orta · Fotoğraf önizleme (lightbox) klavye ve ekran okuyucuyla erişilemez.**
- Bulgu: Tetikleyici `div` (rol/`tabindex`/`keydown` yok), `<label>` içinde; açılışta odak taşınmaz, Tab tuzağı yok, kapanışta odak dönmez; `alt` genel, ad yalnız `h3`. Esc `window`'da çalışır.
- Kanıt: `app.js:3299,3328-3337,3129-3188`; `index.html:2732,2750`.
- Etiket: Kapsam içi.

**P09-E19 · Orta · Başlık yapısı zayıf: 34 başlık-benzeri `<span>`; gruplar adsız.**
- Bulgu: `font-headline-sm/md` taşıyan `span`ler başlık değil (Hızlı Temizlik 6, Disk Haritası 2, Tarayıcı 3, Çift 3, Fotoğraf 3, Sistem İzleme 9, İstatistik 4, Ayarlar 4). İstatistikler, Sistem İzleme, Ayarlar, Disk Haritası'nda h2 yok → VO başlık gezintisi yalnız h1. Tema radyoları `fieldset/legend`/`radiogroup` olmadan ("Görünüm & Tema" adı yok).
- Kanıt: `index.html` pane başına sayım (node taraması); radyolar `index.html:2557-2570`.
- Etiket: Kapsam içi.

**P09-E20 · Orta · Sistem İzleme değerleri 2,5 sn'de bir yeniden yazılıyor, ekran görünmese de.**
- Bulgu: Koşulsuz `setInterval`; `sysCpuVal/sysRamVal/sysSsdVal` ve alt metinler `innerHTML/textContent` ile yenilenir; duraklatma/görünürlük denetimi yok (WCAG 2.2.2). Alanlar canlı bölge değil; VO imlecinin düğüm değişiminde konum kaybı doğrulanmadı.
- Kanıt: `app.js:1600,1513-1539`.
- Etiket: Kapsam içi.

**P09-E21 · Düşük · `role="tab"` düğmeleri tab desenini uygulamıyor.** Ok tuşları, roving tabindex, `aria-controls`/`tabpanel` yok; üç sekme de Tab durağı. Kanıt: `index.html:1406-1410`, `diskmap.js:404-414,778-785`. Etiket: Kapsam içi.

**P09-E22 · Düşük · Treemap yardım metni fare odaklı.** `aria-label` "tek tık seçer, çift tık…, sağ tık yukarı çıkar"; Space (seç), Shift+Space, Backspace (yukarı), Esc (seçimi temizle), ⌘A klavye kısayolları anlatılmıyor. Kanıt: `index.html:1397`, `diskmap.js:850-889`. Etiket: Kapsam içi.

**P09-E23 · Düşük · Seçim ve sayaç bağlamları eksik.** Hızlı Temizlik kategori onay kutuları boyut/sayıyı `aria-describedby` ile bağlamıyor (Genel Bakış'ta bağlı); "Seçilen: X" ve Başlangıç arama sayacı canlı değil. Kanıt: `index.html:1183` vs `app.js:1711`; `index.html:972`; `app.js:3816`. Etiket: Kapsam içi.

**P09-E24 · Düşük · İsimlendirme ve dekoratif gürültü.** h1 metni menü adından 7/11 ekranda farklı (Genel Bakış→"MacCare Sistem Bakımı", Fotoğraflar→"Fotoğraf Kütüphanesi", Uygulamalar→"Uygulama Yöneticisi", Başlangıç→"Başlangıç Uygulamaları", Sistem İzleme→"Canlı Sistem İzleme", İstatistikler→"Temizlik İstatistikleri", Ayarlar→"Uygulama Ayarları"); üst başlık menü adını söyler (`app.js:1292-1294`). Dekoratif maskotlar anlamlı `alt` taşıyor (`index.html:790,908,1107,1303` vb.); "Custy Robot Bildirimi:" (`915`) ve anlamsız "CANLI" rozeti (`910`) VO'da okunur. Etiket: Kapsam içi.

**P09-E25 · Düşük · `appLeftoverModal` Esc/Tab dinleyicisi pencere öğesine bağlı.** Odak gövdeye düşerse (ör. metne tıklama) Esc kapatmaz, Tab tuzağı çalışmaz; onay penceresi `window`'da dinler. Kanıt: `app.js:3545-3561` vs `1242-1246`. Etiket: Kapsam içi.

**P09-E26 · Düşük · Hareketi azalt küçük sapmalar.** OS ayarı çalışırken değişirse JS animasyonları önbellekten okur (`matchMedia` `change` dinleyicisi yok); Ayarlar kutusu yalnız uygulama tercihini gösterir, OS zorlaması anlatılmaz; tercih yüklenene dek ilk ekran geçişi ve maskot oynayabilir (CSS sonradan susturur). Kanıt: `app.js:313-330,1343-1346,1352,1452-1454`. Etiket: Kapsam içi.

**P09-E27 · Düşük · Koyu mod ve karo metni.** Disk Haritası satır sınırı `border-[#2C3442]/15` için koyu geçersiz kılma yok (yalnız /10,/20,/30) → koyuda satır ayrımı görünmez; `.dm-sz` %75 opaklıkta 11 px: kırmızı karoda 3,16:1, turkuazda 3,88:1 (bilgi liste/etikette de var). Kanıt: `index.html:112-118,645`; `diskmap.js:296,351`. Etiket: Kapsam içi.

**P09-E28 · Düşük · Sabit başlık ve yapışkan çubuk odağı örtebilir (WCAG 2.2 2.4.11).** `scroll-padding` yok (grep); sabit üst bant 48 px, yapışkan alt çubuklar. Etki ölçülemedi. Kanıt: `index.html:881,1422,1847,2014`. Etiket: Kapsam içi.

**P09-E29 · Düşük · Dil/etiket tutarsızlıkları.** Aynı Sistem Ayarları bölümü için "Oturum Açma Öğeleri bölümü" (`index.html:2211`) ve "Giriş Öğeleri bölmesi" (`2638`); "Hareketi Azalt (Reduce Motion)" İngilizce karışık (`2582`); `showInlineAlert(...,'info')` hata ikonu ve `role=alert` kullanır (`diskmap.js:749`, `app.js:768-774`); kilit rozeti rolsüz `span` üzerinde `aria-label` (`diskmap.js:291`; ligatür metni "lock" okunabilir); pil göstergesi başlangıçta değersiz `role="progressbar"` (`index.html:2317`), sonra `role="meter"` (`app.js:3974`). Etiket: Kapsam içi.

## 4. Geliştirme önerileri

**P09-G1 · Kalıcı duyuru bölgeleri.**
- Fayda: tarama başlangıcı/bitişi/özeti, temizlik sonucu ve hatalar güvenilir okunur. Efor: M.
- Dosyalar: `ui/index.html` (sayfa başında görsel gizli `aria-live="polite"` ve `role="alert"` bölgeleri), `ui/app.js` (`announce()`; `runScanFlow`, `showResultMotion`, `showInlineAlert`, `revealScanResults`), `ui/diskmap.js`.
- Güvenlik notu: yalnız arayüz metni; tarama/temizlik akışı değişmez. İlgili: E5, E7, E8, E10.

**P09-G2 · Menü semantiği.**
- Fayda: etkin ekran duyulur. Efor: S.
- Dosyalar: `ui/index.html:783-860`, `ui/app.js:1258-1295`: `aria-current="page"` (`updateNav`'da), `<nav aria-labelledby>`, `aside aria-label`, h1 adlarını menüyle hizala.
- Güvenlik notu: yok. İlgili: E2, E24.

**P09-G3 · Onay penceresi tanımı.**
- Fayda: kalıcı silmede "geri alınamaz" ve kişisel dosya uyarısı VO'ya ulaşır. Efor: S.
- Dosyalar: `ui/index.html:2670` (+ `appLeftoverModal:2651`), `ui/app.js:1161-1210`: `aria-describedby="modalDesc modalWarningBox modalIrreversible modalSecureNote"`; `tests/ui_contract.rs`'e sözleşme.
- Güvenlik notu: kuralı güçlendirir, silme akışı aynı. İlgili: E3.

**P09-G4 · Odak yönetimi yardımcısı.**
- Fayda: işlem sonrası bağlam korunur. Efor: M.
- Dosyalar: `ui/app.js` (E4 satırları, `183-230`, `1673-1682`, `3545-3569`), `ui/diskmap.js:577-584`: `withBusy(button, fn)`; başlangıçta odağı ilerleme alanına/İptal'e, bitişte sonuç başlığına/tetikleyiciye taşı; `disabled` yerine `aria-disabled` + `aria-busy`; `appLeftoverModal` dinleyicilerini `window`a al.
- Güvenlik notu: yok. İlgili: E4, E10, E25.

**P09-G5 · Bant politikası.**
- Fayda: okunamadan kaybolan mesaj biter. Efor: S.
- Dosyalar: `ui/app.js:305-308,754-821`: hata bantları yalnız kapat düğmesiyle kapansın (veya ≥ 20 sn + hover/odakta duraksasın); bant tetikleyicinin yanına; uzun nedenler için ayrıntı bölgesi.
- Güvenlik notu: yok. İlgili: E5.

**P09-G6 · Disk Haritası hata yolu ve gezinme.**
- Fayda: E1 hatasını kapatır, listede gezinme sürekli olur. Efor: M.
- Dosyalar: `ui/diskmap.js:274,360,556-569,598-602,646-694`, `ui/app.js:936-948`: `showToast` yerine `showResultMotion/showInlineAlert(button,…)`; `issues` varsa kısmi başarı (uyarı); `showToast` çapasını yalnız görünür öğelere sınırla; klasöre girişte odak breadcrumb/ilk satıra + "X klasörüne girildi, N öğe" duyurusu; ilerleme metnini ≥ 1 sn aralıkla yaz, İptal'i canlı bölge dışına al.
- Güvenlik notu: temizlik akışı ve onay aynı kalır. İlgili: E1, E6, E10, E22.

**P09-G7 · Odak halkası ve yüksek karşıtlık.**
- Fayda: ≥3:1 halka, macOS "Karşıtlığı artır". Efor: S.
- Dosyalar: `ui/index.html:629,645,679-700`, `tests/ui_contract.rs:1533-1551` sözleşmesi: çift katmanlı halka (2 px mürekkep + 2 px mercan); `@media (prefers-contrast: more)` ve `forced-colors` blokları; `.dm-sz` opaklığını kaldır; h1/h2 programatik odağına ince görünür vurgu.
- Güvenlik notu: yok. İlgili: E11, E27.

**P09-G8 · Açılışta doğru tema.**
- Fayda: parlak açılış karesi ve kaybolan tercih biter. Efor: M.
- Dosyalar: `src/persistence.rs:49-50`, pencere oluşturma (`src/`), `ui/index.html`, `ui/app.js:1449-1469,4483-4507`: ilk açılış varsayılanı "Sistem"; Rust kayıtlı tercihi sayfaya `initialization_script` ile enjekte etsin, `<head>`'de harici küçük betik `html.dark` + `body.reduce-motion`'ı boyamadan önce uygulasın; değişiklik anında kaydedilsin veya "Kaydedilmedi" göstergesi çıksın.
- Güvenlik notu: `localStorage` önbelleği AGENTS'ın "tercihler yalnız Application Support/MacCare altında" kuralını değiştirmeyi gerektirir; Rust enjeksiyonu kuralı korur ve mevcut `localStorage` yazımının kaldırılmasını sağlar. İlgili: E12, E13, E26.

**P09-G9 · Yazı boyutu ve kırpma.**
- Fayda: büyütme ve klavyeyle kaydırma. Efor: L (Tailwind yeniden derleme komutu `tw.config.js`'te).
- Dosyalar: `ui/tw.config.js`, `ui/index.html:41-43,891,2661,2695`, `tauri.conf.json`, `src/persistence.rs`: Ayarlar'a "Yazı boyutu" (rem tabanlı ölçek, tercihte saklanır), en küçük etiket 12 px, `zoomHotkeysEnabled: true`, `overflow-x-clip` yerine `overflow-x:auto`, kaydırma çubuğu gizlemeyi sınırla, iç kaydırma kutularına `tabindex="0"` + `role="region"` + ad.
- Güvenlik notu: yeni tercih alanı yine Application Support altında. İlgili: E14, E15.

**P09-G10 · Başlık ve gruplama.**
- Fayda: VO başlık/rotor gezintisi. Efor: S.
- Dosyalar: `ui/index.html` (ilgili bölümler), `ui/app.js` şablonları, `ui/diskmap.js:404-414,778-785`: `font-headline-*` `span`leri `h2/h3`; `section aria-labelledby`; tema radyoları `fieldset/legend`; `role=tab`ları kaldır (`aria-pressed` düğmeleri) ya da ok tuşlu tam desen yap.
- Güvenlik notu: yok. İlgili: E19, E21.

**P09-G11 · Lightbox erişilebilirliği.**
- Fayda: fotoğraf doğrulaması klavyeyle. Efor: M.
- Dosyalar: `ui/app.js:3129-3188,3299,3328`, `ui/index.html:2732-2760`: tetikleyiciyi gerçek `button` ("X önizle") yap; açılışta kapat düğmesine odak, `trapFocus`, kapanışta tetikleyiciye dönüş; `alt` yerine dosya adı + boyut.
- Güvenlik notu: salt okunur önizleme aynı. İlgili: E18.

**P09-G12 · Etiketler ve devre dışı nedeni.**
- Fayda: Ses Denetimi ve VO uyumu. Efor: S.
- Dosyalar: `ui/index.html` (E9 listesi), `ui/app.js:622-703,1711`: `aria-label`ları görünen metinle başlat ("Seçilenleri Temizle, onaydan sonra; biçim onay penceresinde seçilir"); busy/sonuç metnini canlı bölgeye de yaz; devre dışı temizle düğmelerine `aria-disabled` + `aria-describedby="Önce bir öğe seçin"` (odaklanabilir kalsın); Hızlı Temizlik kutularına `aria-describedby`; terimleri tekilleştir ("Giriş Öğeleri"), "Reduce Motion"ı kaldır, maskot `alt=""`.
- Güvenlik notu: yok. İlgili: E9, E17, E23, E24, E29.

**P09-G13 · Renk dışı uyarı.**
- Fayda: renk körü/VO için disk ve pil uyarısı. Efor: S.
- Dosyalar: `ui/app.js:1496-1501,3966-3970`, `ui/index.html` sistem izleme kartları: eşik aşımında ikon + "Disk dolmak üzere" metni; pil <%20 için uyarı metni.
- Güvenlik notu: yok. İlgili: E16.

**P09-G14 · Canlı ölçer ve kaydırma.**
- Fayda: VO okuma kararlılığı, odak örtülmesi önlenir. Efor: S.
- Dosyalar: `ui/app.js:1544-1601`, `ui/index.html` (CSS): polling'i yalnız ilgili pane görünürken çalıştır, değerleri tek düğümde güncelle, "Canlı güncellemeyi duraklat" anahtarı; `scroll-padding-top/bottom` tanımla.
- Güvenlik notu: yok. İlgili: E20, E28.

## 5. Kod/çalışma zamanı riskleri

- Yanıltıcı başarı (Yüksek): Disk Haritası kısmi başarıyı başarı gibi gösterir, hata nedeni gizli DOM'da kalır (E1). Veri kaybı yok; silinemeyen öğeler listeden düşmez (`diskmap.js:685` ağaç yenilenir).
- Güvenlik iletişimi (Yüksek): kalıcı/güvenli silmede "geri alınamaz" ve kişisel dosya uyarısı VO'ya iletilmiyor (E3). Silme mantığı (`src/eraser.rs`, ayrı onay şartı) etkilenmez; risk kullanıcının bilgilendirilmesi.
- Gizli kalan mesajlar: `showInlineAlert` çapası gizli bölgedeyse bant hiç görünmez (genel mekanizma, `app.js:757-765`); şimdilik tek çağıran `showToast`.
- Şablon enjeksiyonu: örneklenen a11y ile ilgili şablonlar (`rowHtml`, `tileSvg`, `startupToggleRow`, bant, onay penceresi ayrıntıları) `escapeHtml/escapeAttr` kullanıyor; bulgu yok.
- Gezinme tarama başlatmıyor (AGENTS: "Never start a scan ... when navigation changes"): `switchView` yalnız görünürlük/odak değiştirir (`app.js:1302-1328`).

## 6. Doğrulanmadı / ölçülemedi

- Gerçek VoiceOver/WKWebView davranışları: `hidden`→görünür canlı bölgenin ilk metni, içerikle eklenen `role=status`, SVG `role=listbox/option` + `tabindex` odaklanması, `aria-modal` ile arka planın gizlenmesi, sık ilerleme güncellemelerinde konuşma seli (E10), 2,5 sn'lik düğüm yenilemesinde imleç konumu (E20), gizlenen düğme sonrası Tab başlangıç noktası. AGENTS el notu da VoiceOver/compact/koyu mod yerel doğrulamasının yapılmadığını söyler (2026-10-16/17/20 maddeleri).
- Yerel pencerede 800×600'de taşma/kırpma, 40 px `font-display` sayıların dar karta sığması, ilk karede tema yanıp sönmesinin süresi, ⌘+/⌘− davranışı (yapılandırma yokluğu kanıtlı, çalışma zamanı değil), yapışkan çubuk/sabit başlığın odağı örtmesi, iç kaydırma kutularının klavyeyle kayması.
- Karşıtlık değerleri belirteçlerden hesaplandı; şeffaflık (`/90`), `backdrop-blur` ve opaklık bileşimleri piksel düzeyinde ölçülmedi.
- Ekran kaydı/yerel pencere olmadığından görsel odak halkası, koyu mod ve klavye gezintisi gözle denenmedi; Tauri varsayılan macOS menüsünün içeriği (VO menü çubuğu) incelenmedi.

## 7. En önemli 3 şey

1. "Bir işlem başlayıp bitince odağım kayboluyor, menüde hangi ekranda olduğumu duyamıyorum; Disk Haritası'nda her klasör girişinde baştan gezinmem gerekiyor." → P09-G4, P09-G2, P09-G6 (E4, E2, E6).
2. "Sonuç ve hata mesajları 4-4,5 saniyede siliniyor; Disk Haritası'nda başarısız öğenin nedeni hiç görünmüyor ve kısmi hata başarı gibi boyanıyor." → P09-G5, P09-G6, P09-G1 (E1, E5, E9).
3. "Kalıcı silme onayında 'geri alınamaz' uyarısı bana okunmuyor; üstelik yazıyı büyütemiyorum, açık temada odak halkasını göremiyorum ve koyu tema kaydedilmezse her açılışta açık başlıyor." → P09-G3, P09-G7, P09-G8, P09-G9 (E3, E11, E12, E13, E14).
