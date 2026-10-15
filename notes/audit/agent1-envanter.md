# Agent 1 — Statik İnteraktif Öğe Envanteri (`ui/index.html`)

Tarih: 2026-10-14 · Dosya: `/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/index.html` (1277 satır) · Yöntem: salt-okunur inceleme; `role="switch"` ve `<select>/<textarea>` bulunmadı.

Kapsam: `<button>`, `<input type="checkbox|radio">` (bilgi amaçlı tek `type="text"` arama girişi dahil), `cursor-pointer` sınıflı tıklanabilir satır/çip (label/div), sol menü `<a class="nav-item">`. Checkbox saran `label`'lar ile içindeki `input`'lar ayrı satır olarak sayıldı (ilişki Not sütununda).

## Ekran Başına Öğe Sayıları

| Bölme | Satır Aralığı | Buton | Checkbox | Radio | Text Input | cursor-pointer label/div | Toplam |
|---|---|---|---|---|---|---|---|
| Sol menü (nav-item) | 173–218 | — | — | — | — | — | 10 |
| 1. Genel Bakış (`view-genel-bakis`) | 260–542 | 4 | 3 | 0 | 0 | 3 | 10 |
| 2. Hızlı Temizlik (`view-hizli-temizlik`) | 547–648 | 2 | 3 | 0 | 0 | 0 | 5 |
| 3. Tarayıcı Temizliği (`view-tarayici-temizligi`) | 653–766 | 2 | 0 | 0 | 0 | 9 | 11 |
| 4. Çift Dosyalar (`view-cift-dosyalar`) | 771–851 | 5 | 0 | 0 | 0 | 2 | 7 |
| 5. Fotoğraflar (`view-fotograflar`) | 856–901 | 1 | 0 | 0 | 0 | 0 | 1 |
| 6. Uygulamalar (`view-uygulamalar`) | 906–960 | 6 | 0 | 0 | 1 | 0 | 7 |
| 7. Başlangıç (`view-baslangic`) | 965–1019 | 0 | 0 | 0 | 0 | 0 | 0 |
| 8. Sistem İzleme (`view-sistem-izleme`) | 1024–1107 | 1 | 0 | 0 | 0 | 0 | 1 |
| 9. İstatistikler (`view-istatistikler`) | 1112–1173 | 0 | 0 | 0 | 0 | 0 | 0 |
| 10. Ayarlar (`view-ayarlar`) | 1178–1269 | 1 | 6 | 2 | 0 | 8 | 17 |
| **Ara toplam (10 bölme)** | | **22** | **12** | **2** | **1** | **22** | **59** |
| **Sol menü** | | | | | | | **10** |

## Sol Menü Nav Öğeleri (ayrı bölüm)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| 173 | a.nav-item | - | Genel Bakış | Hayır | **id yok**; `data-view="genel-bakis"`; aktif stil (`bg-primary-container`) |
| 178 | a.nav-item | - | Hızlı Temizlik | Hayır | **id yok**; `data-view="hizli-temizlik"` |
| 183 | a.nav-item | - | Tarayıcı Temizliği | Hayır | **id yok**; `data-view="tarayici-temizligi"` |
| 188 | a.nav-item | - | Çift Dosyalar | Hayır | **id yok**; `data-view="cift-dosyalar"` |
| 193 | a.nav-item | - | Fotoğraflar | Hayır | **id yok**; `data-view="fotograflar"` |
| 198 | a.nav-item | - | Uygulamalar | Hayır | **id yok**; `data-view="uygulamalar"` |
| 203 | a.nav-item | - | Başlangıç | Hayır | **id yok**; `data-view="baslangic"` |
| 208 | a.nav-item | - | Sistem İzleme | Hayır | **id yok**; `data-view="sistem-izleme"` |
| 213 | a.nav-item | - | İstatistikler | Hayır | **id yok**; `data-view="istatistikler"` |
| 218 | a.nav-item | - | Ayarlar | Hayır | **id yok**; `data-view="ayarlar"` |

## 1. Genel Bakış (`#view-genel-bakis`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| 290 | button | quickScanBtn | Hızlı Taramayı Başlat | Hayır | Birincil hero CTA; `cursor-pointer` |
| 294 | button | deepScanBtn | Derin Analiz (Deep Scan) | Hayır | İkincil hero CTA |
| 374 | button | selectAllBtn | Tümünü Seç | Hayır | Metin-link stili ("Tümünü Seç" toggle) |
| 380 | label | targetCache | Sistem & Uygulama Önbelleği — 8.4 GB | Hayır | `cursor-pointer` satır; içindeki checkbox L382 |
| 382 | input[checkbox] | - | - | Hayır | **id yok**; `checked`; `targetCache` satırına gömülü |
| 401 | label | targetBrowser | Tarayıcı Geçmişi & Çerezler — 2.1 GB | Hayır | `cursor-pointer` satır; içindeki checkbox L403 |
| 403 | input[checkbox] | - | - | Hayır | **id yok**; `checked` |
| 422 | label | targetDownloads | İndirilen Eski Dosyalar — 14.3 GB | Hayır | `cursor-pointer` satır; içindeki checkbox L424 |
| 424 | input[checkbox] | - | - | Hayır | **id yok**; `checked` |
| 449 | button | cleanBtn | Hemen Boşalt | Hayır | Eylem tepsi butonu |

## 2. Hızlı Temizlik (`#view-hizli-temizlik`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| 563 | button | qcScanBtn | Taramayı Başlat | Hayır | Hero CTA |
| 567 | button | qcCleanBtn | Temizle | Hayır | Hero ikincil buton |
| 582 | input[checkbox] | - | Sistem Önbellekleri | Hayır | **id yok**; `checked`; kart üstünde serbest |
| 599 | input[checkbox] | - | Sistem Günlükleri | Hayır | **id yok**; `checked` |
| 616 | input[checkbox] | - | Geliştirme Artıkları | Hayır | **id yok**; `checked` |

## 3. Tarayıcı Temizliği (`#view-tarayici-temizligi`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| 669 | button | browserScanBtn | Tarayıcıları Tara | Hayır | Hero CTA |
| 673 | button | browserCleanBtn | Seçilenleri Temizle | Hayır | Hero ikincil buton |
| 701 | label | - | Önbellek & Çevrimdışı Veri — 420 MB | Hayır | **id yok**; `cursor-pointer`; **içinde input yok** (Safari) — sahte toggle |
| 705 | label | - | İzleme Çerezleri — 2,100 Adet | Hayır | **id yok**; `cursor-pointer`; input yok (Safari) |
| 709 | label | - | Tarama Geçmişi — 850 Kayıt | Hayır | **id yok**; `cursor-pointer`; input yok (Safari) |
| 726 | label | - | Medya & Sayfa Önbelleği — 1.2 GB | Hayır | **id yok**; `cursor-pointer`; input yok (Chrome) |
| 730 | label | - | Web Depolama & Çerezler — 5,400 Adet | Hayır | **id yok**; `cursor-pointer`; input yok (Chrome) |
| 734 | label | - | İndirme Geçmişi — 3,200 Kayıt | Hayır | **id yok**; `cursor-pointer`; input yok (Chrome) |
| 751 | label | - | Startup Cache & Scriptler — 210 MB | Hayır | **id yok**; `cursor-pointer`; input yok (Firefox) |
| 755 | label | - | Site Çerezleri — 980 Adet | Hayır | **id yok**; `cursor-pointer`; input yok (Firefox) |
| 759 | label | - | Form & Arama Kayıtları — 410 Kayıt | Hayır | **id yok**; `cursor-pointer`; input yok (Firefox) |

Not: `for` özniteliği de yok; klavye/ekran okuyucu erişimi yok. Kart kapsayıcıları `browserSafariCard` (L692), `browserChromeCard` (L717), `browserFirefoxCard` (L742) id'li.

## 4. Çift Dosyalar (`#view-cift-dosyalar`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| 786 | button | dupSelectFolderBtn | Klasör Seç & Tara | Hayır | Hero CTA |
| 795 | button | - | ~/Downloads (İndirilenler) | Hayır | **id yok**; hızlı konum çipi; `cursor-pointer` |
| 796 | button | - | ~/Documents (Belgeler) | Hayır | **id yok**; hızlı konum çipi |
| 797 | button | - | ~/Desktop (Masaüstü) | Hayır | **id yok**; hızlı konum çipi |
| 809 | div | - | Final_Sunum_2026.pdf — 2 Kopya • 142 MB | Hayır | **id yok**; `cursor-pointer` çift-grup satırı (seçilebilir görünüm, gerçek kontrol yok) |
| 816 | div | - | Xcode_Simulator_Image.dmg — 3 Kopya • 2.4 … | Hayır | **id yok**; `cursor-pointer` çift-grup satırı |
| 846 | button | dupCleanBtn | Kopyayı Güvenle Çöp Sepeti'ne Taşı | Hayır | Karşılaştırma vitrini eylem butonu |

## 5. Fotoğraflar (`#view-fotograflar`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| 871 | button | photosScanBtn | Kütüphaneyi Tara | Hayır | Hero CTA; ekrandaki tek interaktif öğe |

## 6. Uygulamalar (`#view-uygulamalar`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| 921 | button | appsScanBtn | Uygulamaları Tara | Hayır | Hero CTA |
| 930 | button | - | Tümü (34) | Hayır | **id yok**; filtre çipi (aktif stil); `cursor-pointer` sınıfı yok |
| 931 | button | - | Kullanıcı (22) | Hayır | **id yok**; filtre çipi |
| 932 | button | - | Sistem (12) | Hayır | **id yok**; filtre çipi |
| 934 | input[text] | appSearchInput | (placeholder: Uygulama ara...) | Hayır | Arama girişi; kapsam dışı tür ama tek text input olarak işaretlendi |
| 947 | button | - | Kaldır (Slack.app satırı) | Hayır | **id yok**; satır içi kaldırma butonu; `cursor-pointer` |
| 957 | button | - | Kaldır (Docker Desktop.app satırı) | Hayır | **id yok**; satır içi kaldırma butonu |

Not: Liste kapsayıcısı `appsListContainer` (L938) id'li; dinamik satır şablonu.

## 7. Başlangıç (`#view-baslangic`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| — | — | — | — | — | **İnteraktif öğe yok.** Hero'da buton, kartlarda kontrol bulunmuyor; tüm satırlar (Dropbox, Spotify, com.docker.helper) statik div. Salt-okunur denetim ekranı olarak tasarlanmış. |

## 8. Sistem İzleme (`#view-sistem-izleme`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| 1039 | button | sysMonitorRefreshBtn | Yenile | Hayır | Hero CTA; ekrandaki tek interaktif öğe |

## 9. İstatistikler (`#view-istatistikler`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| — | — | — | — | — | **İnteraktif öğe yok.** Yenile butonu ve tarih aralığı filtresi yok (egui sürümündeki yenile butonu bu HTML'de karşılıksız). Tablo: `statsHistoryTable` (L1148). |

## 10. Ayarlar (`#view-ayarlar`)

| Satır | Tag | id | Metin | disabled | Not |
|---|---|---|---|---|---|
| 1193 | button | settingsSaveBtn | Ayarları Kaydet | Hayır | Hero CTA |
| 1207 | label | - | Retro Kağıt Teması (Açık) | Hayır | **id yok**; `cursor-pointer`; radio L1209'u sarar |
| 1209 | input[radio] | - | - | Hayır | **id yok**; `checked`; `name="theme"` |
| 1211 | label | - | Karanlık Mod | Hayır | **id yok**; `cursor-pointer`; radio L1213'ü sarar |
| 1213 | input[radio] | - | - | Hayır | **id yok**; `name="theme"` |
| 1224 | label | - | Robot Maskot Canlandırmaları | Hayır | **id yok**; `cursor-pointer`; checkbox L1226'yı sarar |
| 1226 | input[checkbox] | - | - | Hayır | **id yok**; `checked` |
| 1228 | label | - | Canlı Gösterge Titreşimleri | Hayır | **id yok**; `cursor-pointer`; checkbox L1230'u sarar |
| 1230 | input[checkbox] | - | - | Hayır | **id yok**; `checked` |
| 1241 | label | - | 30 günden eski indirilenleri vurgula | Hayır | **id yok**; `cursor-pointer`; checkbox L1243'ü sarar |
| 1243 | input[checkbox] | - | - | Hayır | **id yok**; `checked` |
| 1245 | label | - | 500 MB üzeri büyük dosyaları uyar | Hayır | **id yok**; `cursor-pointer`; checkbox L1247'yi sarar |
| 1247 | input[checkbox] | - | - | Hayır | **id yok**; `checked` |
| 1258 | label | - | İstatistikleri yalnızca yerel diskte sakla | Hayır | **id yok**; `cursor-pointer`; checkbox L1260'ı sarar |
| 1260 | input[checkbox] | - | - | Hayır | **id yok**; `checked` (yerel istatistik tercihi) |
| 1262 | label | - | Sıfır Ağ / Telemetri kapalı | Hayır | **id yok**; `cursor-pointer`; checkbox L1264'ü sarar |
| 1264 | input[checkbox] | - | - | **Evet** | **id yok**; `checked` + `disabled` — dosyadaki tek disabled öğe |

## "id yok" Öğeleri — FE Fix Adayları (bölme içi 41 adet + nav 10 adet)

1. **Tarayıcı Temizliği (9 adet, en kritik):** L701, L705, L709, L726, L730, L734, L751, L755, L759 — `cursor-pointer` label'ların **hiçbirinde iç içe input veya `for` yok**; tıklansa da durum değişmez. Gerçek checkbox/toggle ve kimlik eklenmeli.
2. **Çift Dosyalar (5 adet):** L795–797 hızlı konum çipleri (button, id yok); L809, L816 `cursor-pointer` div satırları (button'a dönüştürülüp id verilmeli).
3. **Uygulamalar (5 adet):** L930–932 filtre çipleri, L947/L957 satır içi "Kaldır" butonları — seçicilerle (data-* / id) bağlanmalı.
4. **Genel Bakış (3 adet):** L382, L403, L424 — saran label'ın id'si var (`targetCache` vb.) ama input'un kendi id/name'i yok; `for`+id eşleştirmesi eksik.
5. **Hızlı Temizlik (3 adet):** L582, L599, L616 — kart checkbox'ları tamamen serbest, ne id ne saran label var.
6. **Ayarlar (16 adet):** L1207–L1264 arası 8 label + 8 input — hiçbirinin id'si yok; radio'lar yalnızca `name="theme"` ile gruplu.
7. **Sol menü (10 adet):** Tüm nav-item'lar id'siz; yönlendirme `data-view` ile (tutarlı, işlevsel — düşük risk).

## Toplamlar

- 10 görünüm bölmesi içi interaktif öğe: **59**
- Sol menü nav-item: **10**
- **TOPLAM interaktif öğe: 69** (bölme içi 59 + sol menü 10)
- id'siz öğe: **51** (bölme içi 41 fix adayı + 10 nav-item; nav-item'lar `data-view` ile işlevsel olduğu için düşük risk)
- Disabled öğe: **1** (L1264, Ayarlar — "Sıfır Ağ / Telemetri kapalı", `checked` + `disabled`)
