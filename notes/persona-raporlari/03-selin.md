# Selin — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Selin, 34 yaşında serbest video editörü ve fotoğrafçı: 2 TB Mac Studio, harici SSD'ler, Final Cut / Premiere / Lightroom / DaVinci ve büyük bir Fotoğraflar kitaplığı. Odağı: çift dosya, benzer fotoğraf, düzenleme önbelleği, harici disk, büyük klasör ve dışa aktarma.

Yöntem: `AGENTS.md` ve ortak brif okundu. Her görev için UI `id` → `ui/app.js` işleyicisi → `invoke` → `src/tauri_commands/{folders,quick,disk_map}.rs` → `src/scanner/{selected,duplicates,photos,disk_map,mod,roots}.rs` → `src/cleanup.rs` zinciri dosya:satır düzeyinde izlendi. Karşılaştırma ölçütü olarak Disk Haritası (gerçek ilerleme, iptal, salt-analiz bayrağı) kullanıldı.

Hiçbir komut çalıştırılmadı, uygulama açılmadı; yalnız `grep` ve dosya okuma kullanıldı. Çalışma zamanı/görsel iddialar kodla kanıtlanamıyorsa §6'ya yazıldı.

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | Proje klasöründe çift dosya bulmak | 🟡 Kısmi | `index.html:1713-1735` (`dupSelectFolderBtn`, `dupScanBtn`) → `app.js:2824` `pick_folder` (`folders.rs:500`) → `app.js:2719` `scan_duplicates` → `folders.rs:177-221` → `duplicates.rs:135-211` (boyuta göre grupla, yalnız aynı boyutlular BLAKE3 ile özetlenir) | Seçili tek klasörde birebir kopyayı bulur. Ama ilerleme/iptal yok (E3); `.fcpbundle` gibi paketlerin içine iner, arayüz ise "Paketler atlanır" der (E1); sabit bağlantılar kopya sayılır (E10); tek kök (E7). |
| 2 | Hangi kopyanın saklanacağını kontrol/değiştirme | 🟡 Kısmi | Varsayılan `protect_oldest` (`folders.rs:190`, `duplicates.rs:67-84`) → `dupInitGroups` `app.js:2551-2556` (tüm gruplar dahil, saklanan dışındaki hepsi seçili) → satır başına radyo `data-keep` `app.js:2644` + değişim `app.js:2930-2935` → arka uçta "tutulacak kopya seçilemez" `folders.rs:269-274` | Keeper'ı grup grup elle değiştirebilir; saklanan asla gitmez. Ama tek kural "en eski"; "en yeni" ve "şu klasörde sakla" yok (`protect_newest` yalnız egui'de, `selected_folder.rs:401`); eşit mtime'da son yol kazanır, rozet yine "En eski" der (E11); varsayılan her şey seçili. |
| 3 | Silmeden önce önizleme/karşılaştırma | 🟡 Kısmi | Satır: klasör + tarih (günlük) + boyut `app.js:2645`; küçük resim yalnız `DUP_THUMB_SCOPE` (4 klasör) `app.js:2531,2571` + `tauri.conf.json` asset kapsamı; "Finder'da göster" `app.js:2911-2922` → `system.rs:133-150` (`open -R`); onay penceresi yalnız grup adı + kopya sayısı `app.js:2746-2757` | Video için hiç kare yok; Movies/harici diskteki görsellerde yalnız simge; yan yana karşılaştırma yok. Fotoğraf lightbox'ı kapsam dışı yolda bozuk görsel gösterir (`app.js:3149`, E12). Çare: Finder'da gösterip Quick Look. |
| 4 | Benzer fotoğraf (RAW+JPG, seri çekim); tam çift ile benzer ayrımı | ⚠️ Riskli | `scan_photos` `folders.rs:320-355` → `photos.rs:159-219` (dHash 8x8, Hamming ≤ 8) → `similar_groups` `photos.rs:105-156` → UI grubun ilk üyesi dışındakileri "Benzer Kopya" aday yapar `app.js:3235-3241`; uzantılar `photos.rs:221-232`, `Cargo.toml:15` | RAW hiç çözülmez, RAW+JPG eşleşmez (E6). 4000'den fazla görselde benzerlik sessizce "birebir aynı dHash"e düşer (E4). Grup, tutulan kare, çözünürlük görünmez (E5); zincirleme birleşme (E8). Tam çift (Çift Dosyalar) ile benzer ayrımı yalnız iki ayrı ekrandır; Fotoğraflar'da "birebir" etiketi yok. |
| 5 | Fotoğraflar.app kitaplığını bozmadan analiz / dokunulmadığını anlamak | 🟡 Kısmi | `photoslibrary` `is_package` listesinde `selected.rs:324`; `walk` paketi atlar `selected.rs:196-199`; kök seçilirse reddedilir `selected.rs:28-33` ("selected folder is inside a package"); Disk Haritası tek yaprak paket + salt-okunur boyut `disk_map.rs:195-258,341-351`; UI'da `photoslibrary`/`Photos.app` ifadesi yok (grep) | Kitaplık gerçekten korunur ama kullanıcıya söylenmez; ekran adı "Fotoğraf Kütüphanesi / Kütüphaneyi Tara" (`index.html:1881,1928`) Photos.app'i çağrıştırır; `~/Pictures` taranınca kitaplık sessizce atlanır (E18). PLANLI (alt proje 7). |
| 6 | FCP/Premiere/Lightroom/DaVinci önbellek ve render temizliği | 🟡 Kısmi | Kodda bu uygulamalara ait ad/yol yok (grep: `final cut`, `premiere`, `lightroom`, `davinci`, `.fcpbundle` yalnız `mod.rs:248` yorumu). Hızlı Temizlik kökleri `roots.rs:63-88` (`~/Library/Caches` tek kategori, tarayıcılar hariç `roots.rs:52`); derin analiz Desktop/Documents/Movies ≥ 500 MiB, paketler atlanır `quick.rs:215-224`, `mod.rs:247-254`; tek yol Disk Haritası (Ev klasörü/Filmler çipleri `index.html:1318-1340`, içe inme, taşıma) | "Bu Premiere önbelleği, güvenle silinir" diyen bir şey yok (E15). Boyuttan kendi bulup Disk Haritası'ndan Çöp'e taşıyabilir; harici SSD'deki scratch/önbellek yalnız analiz (E2). Ayarlar'daki "Büyük dosya eşiği" ölü (E16). PLANLI (alt proje 4). |
| 7 | Harici diskte Finder seçici ile analiz; hard link/alias | 🟡 Kısmi | `pick_folder` → `SelectedRoot::open` `selected.rs:27-42`; `walk` aygıt kontrolü kökün aygıtına göre `selected.rs:193`; Disk Haritası: `writable` bayrağı `disk_map.rs:358`, UI mesajı `diskmap.js:371,476`; Çift/Fotoğraflar temizliği `cleanup.rs:452-458` ("selected folder is on another device; analysis only") | Analiz çalışır; ama Çift/Fotoğraflar'da uyarı yok: saatler süren taramadan sonra İngilizce hata gelir, durum tüketilmiştir (E2). Hard link kopya sayılır (E10); Finder takma adı (alias) sıradan küçük dosyadır, ayrı ele alınmaz; symlink sessizce atlanır `selected.rs:193`. Disk Haritası hard link'i bir kez sayar. |
| 8 | 100 binden fazla dosyada ilerleme, iptal, donmama | ⚠️ Riskli | Komutlar `#[tauri::command(async)]` (`folders.rs:461,480`) → pencere donmaz. İlerleme/iptal: `&AtomicBool::new(false), \|_\| {}` `folders.rs:187-188,323`; UI sahte aşama metni `app.js:163,191-194` (900 ms'de bir ilerler, 1,8 sn sonra sonsuza dek "Sonuçlar derleniyor…"); ilerleme bloğunda sayaç/iptal yok `index.html:1761-1764,1952-1955`. Karşıt örnek: Disk Haritası `start_disk_map_scan` + `Channel` + `cancel_disk_map_scan` `disk_map.rs:501-542`, `diskmap.js:755` | Donmaz ama kaç dosya işlendiğini göremez, iptal edemez; saatler süren hash/çözme sırasında ekran "Sonuçlar derleniyor…" der (E3). Fotoğraf listesi sayfasız (E19). |
| 9 | Birden çok klasörü aynı anda taramak (çoklu kök) | ❌ Yok | `scan_duplicates(folder: Option<String>)` `folders.rs:462`, `scan_photos` `folders.rs:481`, `dupView.folder` tek değer `app.js:2523`, `photosScanFolder` tek değer `app.js:2961`; `FolderState` tek `SelectedRoot` `folders.rs:86-95`; Disk Haritası da tek kök | Kökler arası kopya (proje A ile harici SSD) bulunamaz. Tek çare ortak üst klasör; o da aynı aygıtta olmalı ve korunan-ağaç denetimi yok (E9). |
| 10 | Sonuç listesini rapor olarak dışa aktarmak (CSV/metin/yazdır) | ❌ Yok | `grep` `export\|csv\|dışa aktar\|print\|clipboard` UI ve komutlarda yok; kayıtlı istatistik yalnız boyut/zaman/kategori (`persistence.rs:137-146`, `quick.rs:419-441`); `capabilities/default.json` yalnız pencere sürükleme ve sürüm | Liste temizlik sonrası siliniyor (`app.js:2787-2790`); hangi dosyaların taşındığı hiçbir yerde tutulmaz. Müşteriye/kendine rapor için yalnız ekrandan elle metin seçip kopyalayabilir (E17). |

Durum sayımı: ✅ 0 · 🟡 6 · ❌ 2 · ⚠️ 2.

## 3. Eksiklikler (önem sırasıyla)

**P03-E1 · Kritik · Çift Dosyalar tarayıcısı paket sınırını yalnız 6 uzantıyla çiziyor; Final Cut / Lightroom / iWork paketlerinin içine iniyor**
- Bulgu: `.fcpbundle`, `.lrlibrary`, `.imovielibrary`, `.pages`/`.numbers`/`.key`, `.logicx` içindeki dosyalar normal dosya gibi listelenir, kopya sayılır, varsayılan seçili gelir ve onaydan sonra Çöp'e ya da kalıcı silmeye gidebilir; kütüphane sessizce "medya çevrimdışı" kalır. Arayüz ise "Paketler atlanır" der. Hızlı Temizlik kişisel köklerde her noktalı klasörü paket sayar: iki tarayıcı tutarsız. AGENTS "package traversal" kuralının ruhuyla çelişir.
- Kanıt: `is_package` yalnız `app`, `bundle`, `framework`, `plugin`, `appex`, `photoslibrary` tanır (`selected.rs:316-327`); `walk` yalnız bunları atlar (`selected.rs:196-199`); metin `index.html:1755`; Hızlı Temizlik kuralı `mod.rs:247-254` (yorumda `.fcpbundle` anılıyor); test yalnız `Hidden.app` dener (`tests/selected.rs:203-209`), `.fcpbundle` testi yok.
- Etiket: Kapsam içi.

**P03-E2 · Yüksek · Harici diskte Çift Dosyalar/Fotoğraflar taraması çalışır, temizlik her zaman reddedilir; hata geç, İngilizce ve tarama durumu tüketilmiş gelir**
- Bulgu: Selin harici SSD'yi tarar, seçer, onaylar; en sonda ham İngilizce hata alır ve sonuçlar kaybolur. Disk Haritası bunu baştan bilir ve söyler.
- Kanıt: `clean_duplicates_with_mode` önce `take_state` ile durumu siler (`folders.rs:247`), sonra `move_selected_plan` aygıt farkında `"selected folder is on another device; analysis only"` döner (`cleanup.rs:452-458`). UI metni olduğu gibi gösterir (`app.js:2782`, `ipcErrorMessage` `app.js:140-157`); sonraki tıkta "Tarama durumu bulunamadı" ile sıfırlanır (`app.js:2775-2782`). Disk Haritası: `writable` `disk_map.rs:358`, `diskmap.js:371`. Çift/Fotoğraflar DTO'larında bayrak yok (`folders.rs:41-47,77-84`).
- Etiket: Kapsam içi (AGENTS: güvenli birim başı adaptör gelene dek salt analiz; kural değişmez, ama kullanıcıya erken söylenmeli).

**P03-E3 · Yüksek · Çift/Fotoğraf taramasında gerçek ilerleme ve iptal yok; ilerleme metni yanıltıcı**
- Bulgu: Tarama fonksiyonları ilerleme geri çağrısı ve iptal bayrağı alıyor, komutlar bunları boş geçiyor. Ekranda sayaç ve "İptal" düğmesi yok; aşama metni zamanlayıcıyla değişir ve 1,8 sn sonra "Sonuçlar derleniyor…" olarak sabitlenir.
- Kanıt: `folders.rs:187-188,323`; `app.js:163,191-194`; hash döngüsü `duplicates.rs:162-185` (ilerleme yalnız her 64 dosyada ve dinleyen yok); `index.html:1761-1764,1952-1955`.
- Etiket: Kapsam içi.

**P03-E4 · Yüksek · 4000'den fazla görselde "benzer" tespiti sessizce "dHash birebir eşit"e düşer**
- Bulgu: Büyük kitaplıkta seri çekim gruplanmaz, arayüz bunu söylemez ("0 grup" görünür).
- Kanıt: `similar_groups` yalnız `hashed.len() <= 4000` iken Hamming ≤ 8 ikili karşılaştırma yapar; fazlasında yalnız aynı 64 bitlik hash'leri eşler (`photos.rs:122-150`). Metin değişmez (`index.html:1936`).
- Etiket: Kapsam içi.

**P03-E5 · Yüksek · Benzer fotoğraf incelemesi grup yapısını, tutulan kareyi, çözünürlüğü ve tarihi göstermiyor; backend'de grup koruması yok**
- Bulgu: Tutulan kare ölçütsüzdür (okuma sırasındaki ilk üye; en net/en büyük değil) ve hiçbir yerde gösterilmez. `clean_photos` keeper'sız çağrılır: tüm grup üyeleri seçilirse hepsi gider (ilk üye de bulanık/karanlık/"ekran" işaretliyse aday olur). Ölçekli kopya aynı hash'i paylaşır: 2000 px'lik dışa aktarım, orijinalin yerine "saklanan" olabilir.
- Kanıt: grup üyeleri `images` sırasıyla, sıralamasız (`photos.rs:151-155`); UI ilk üyeyi aday yapmaz, kalanını "Benzer Kopya" yapar (`app.js:3235-3241`); `PhotoDto` `width/height` taşır (`folders.rs:67-75`) ama satırda yalnız ad ve boyut (`app.js:3288-3306`); `keeper: None` (`folders.rs:407-413`); ölçekli kopya testi `tests/parity_photos.rs:65`.
- Etiket: Kapsam içi.

**P03-E6 · Yüksek · RAW, HEIC ve DNG çözülmüyor; RAW+JPG eşleştirmesi yok**
- Bulgu: Yalnız RAW içeren klasör "0 fotoğraf" döner; aynı ada sahip RAW+JPG çifti tanınmaz. Çift Dosyalar'da RAW "Diğer" sınıfına düşer ve "Diğer" çipi olmadığından yalnız "Tümü"nde görünür.
- Kanıt: `supported()` yalnız png/jpg/jpeg/gif/webp/bmp/tif/tiff (`photos.rs:221-232`); `image` bu biçimlerle derleniyor (`Cargo.toml:15`); `duplicates.rs:21-31`; çipler `index.html:1813-1820`; Disk Haritası yalnız `raw`/`dng` tanır (`disk_map.rs:519`).
- Etiket: Kapsam içi (alt proje 7 ile komşu; orada kapsanmıyor).

**P03-E7 · Yüksek · Çoklu kök yok**
- Bulgu: Kökler arası kopya (proje klasörü ile harici SSD) bulunamaz.
- Kanıt: tek `folder` parametresi (`folders.rs:462,481`), `FolderState` tek kök (`folders.rs:86-95`), tek kapsam değişkeni (`app.js:2523`, `app.js:2961`).
- Etiket: Kapsam içi.

**P03-E8 · Orta · Benzerlik grupları zincirleme (tek bağlantı) birleşiyor**
- Bulgu: A~B ve B~C ise A, B, C aynı grup olur; A ile C birbirine uzak olabilir. Yavaş değişen kare dizilerinde tek dev grup ve çok sayıda aday doğabilir (kod kanıtlı; gerçek dizide denenmedi, §6).
- Kanıt: union-find `photos.rs:114-133`.
- Etiket: Kapsam içi.

**P03-E9 · Orta · Çift/Fotoğraf taramalarında korunan-ağaç denetimi yok (Disk Haritası'nda var)**
- Bulgu: Çoklu kök yokluğunun doğal çaresi olan `~` kökü seçilirse `~/Library`, `~/Library/Mobile Documents` (iCloud Drive), `.ssh` ve diğer noktalı klasörler taranır ve kopyalar varsayılan seçili gelir; "gizli dosyaları yok say" varsayılanı kapalı.
- Kanıt: `resolve_folder` + `SelectedRoot::open` yalnız paket/aygıt denetler (`folders.rs:158-168,177-180`); `ignore_hidden_files: false` (`persistence.rs:51`); Disk Haritası kimlikle korur (`disk_map.rs:585-625`, `Scope`).
- Etiket: Kapsam içi.

**P03-E10 · Orta · Sabit bağlantılar (hard link) kopya sayılıyor; "kazanılabilir alan" şişiyor**
- Bulgu: Aynı inode'a giden iki ad aynı özetle grup olur. Çöp'e taşımak 0 bayt boşaltır ama "kazanırsın", KPI, `freedBytes` ve İstatistikler şişer. Güvenli silmede `nlink > 1` bütün öğeyi reddeder (AGENTS), yani bu gruplar o modda hata verir. APFS klonları ayrıca ele alınmıyor.
- Kanıt: (dev, ino) tekilleştirmesi yok (`duplicates.rs:141-185`; `FileIdentity.inode` var ama kullanılmıyor); `app.js:2657,2678`; `folders.rs:443`; Disk Haritası doğru davranır (`disk_map.rs:248,404`); test yok.
- Etiket: Kapsam içi.

**P03-E11 · Orta · Keeper politikası tek (en eski) ve eşitlikte yanıltıcı; varsayılan seçim her şeyi içerir**
- Bulgu: `keep_newest=false` iken `newer == false` koşulu eşit mtime'da keeper'ı sonraki girdiye kaydırır; eşitlikte yol sırasıyla SON dosya saklanır, ilki gider (`protect_newest` eşitlikte ilkini tutar: asimetri). Finder kopyası/`cp -p` mtime'ı korur, eşitlik olağandır. Rozet yine "En eski" der, tarih gün düzeyinde gösterilir. "En yeni", klasör önceliği, yol kuralı yok. Varsayılan tüm gruplar dahil, alt çubuk toplamı baştan dolu.
- Kanıt: `duplicates.rs:73-79`; `app.js:2638`, `app.js:2558-2561`, `app.js:2554`, `app.js:2679-2684`.
- Etiket: Kapsam içi.

**P03-E12 · Orta · Önizleme ve karşılaştırma kapsamı dar**
- Bulgu: Video için kare yok; Movies/harici/özel klasörde görsel önizleme yok; fotoğraf lightbox'ı kapsam kontrolü yapmadan görsel atar, `onerror` yok: boş/bozuk kalır ve neden anlatılmaz. Fotoğraf satırlarında küçük resim yok; lightbox ad + yol gösterir, boyut/tarih/çözünürlük yok. Yan yana karşılaştırma yok.
- Kanıt: asset protokolü yalnız `$HOME/Downloads|Pictures|Desktop|Documents` (`tauri.conf.json`); `app.js:2531,2563-2571`; lightbox `app.js:3129-3153`; `index.html:2732-2758`.
- Etiket: Kapsam içi (asset kapsamı AGENTS/feature-map kuralıdır; genişletmek kuralı değiştirir).

**P03-E13 · Orta · "Geri alınabilir" vaadi pratikte zayıf: öğeler yeniden adlanıyor, özgün yol hiçbir yerde tutulmuyor**
- Bulgu: Taşıma yalnız `rename`dir; hedef ad `.Trash/maccare-<pid>-<n>-<ad>` olur ve Finder "Geri Koy" bilgisi yazan adım yoktur (Finder davranışı denenmedi, §6). 2000 dosyalık temizlikten sonra hangi dosya nereden gitti bilinemez. Ayrıca "Kazanılan alan"/"kazanırsın" Çöp boşaltılana dek gerçek alan değildir.
- Kanıt: `cleanup.rs:196-206`; geçmiş yalnız bayt/zaman/kategori (`persistence.rs:137-146`); metinler `index.html:1853`, `app.js:966`.
- Etiket: Kapsam içi.

**P03-E14 · Orta · Temizlik tarama durumunu tümden tüketir; kısmi temizlik sonrası yeniden tarama gerekir**
- Bulgu: Önce yalnız Görsel, sonra Video temizlemek ya da başarısız grupları sürdürmek için tüm klasör yeniden özetlenir (büyük videoda saatler). Hızlı Temizlik kategori başına tüketir; burada öyle değil.
- Kanıt: `take_state` `folders.rs:116-121,247`; `app.js:2786-2790`, fotoğraflarda `app.js:3446-3451`.
- Etiket: Kapsam içi.

**P03-E15 · Orta · Düzenleme uygulamalarının önbellek/render konumları tanınmıyor**
- Bulgu: FCP/Premiere/Lightroom/DaVinci için yol ya da etiket yok. "Önbellekler" tek onay kutusu ve yalnız toplam bayt/öğe sayısıdır; Selin hangi uygulamanın önbelleğinin büyük olduğunu göremez, seçemez. Render dosyaları genelde paket içinde olduğundan kişisel köklerde paket atlandığı için görünmez.
- Kanıt: `roots.rs:1-25,63-88`; özet `quick.rs:235-262`, kart `app.js:1880`; paket atlama `mod.rs:247-254`.
- Etiket: PLANLI (alt proje 4).

**P03-E16 · Orta · Ayarlar'daki "Büyük dosya eşiği (MB)" ölü ayar**
- Bulgu: Değer kaydedilir ama hiçbir tarama komutu okumaz; derin analiz sabit 500 MiB kullanır, onay kutusu metni de "500 MB" sabittir. Selin eşiği 5 GB yaptığında davranış değişmez.
- Kanıt: kayıt `app.js:4531-4550`, `prefs.rs:36,62`; sabit `quick.rs:21,215`; metin `index.html:941`; `scan_clutter` yalnız egui yolunda (`selected.rs:251`).
- Etiket: Kapsam içi.

**P03-E17 · Orta · Sonuç/işlem raporu dışa aktarma yok**
- Bulgu: CSV, metin, panoya kopyala, yazdır yok; temizlik sonrası liste silinir, geçmişte dosya adı yok. Müşteri teslimi/arşiv raporu üretilemez.
- Kanıt: grep boş; `capabilities/default.json` yalnız pencere sürükleme/sürüm; `app.js:2787-2790`.
- Etiket: Kapsam içi. Not: AGENTS "Persist … only under Application Support" kuralı kullanıcı seçimli dosyaya yazmayı kapsamıyor; açık istisna gerekir.

**P03-E18 · Orta · Fotoğraflar ekranı Photos.app kitaplığı hakkında konuşmuyor; paket atlama sessiz**
- Bulgu: Başlık "Fotoğraf Kütüphanesi", düğme "Kütüphaneyi Tara", ön ayar `~/Pictures` (kitaplığın bulunduğu klasör). Paket atlanır ama "N paket atlandı" sayacı ya da açıklama yok; sonuç "0 fotoğraf" ya da "Ayıklanacak fotoğraf bulunamadı". Kitaplık kök seçilirse İngilizce hata. Disk Haritası'nda `.photoslibrary` sıradan seçilebilir "paket" satırı; onay metni yalnız "Klasörler tüm içerikleriyle…" der.
- Kanıt: `index.html:1881,1900,1928`; `selected.rs:32,197`; `app.js:3056,3271`; `diskmap.js:652-654`.
- Etiket: PLANLI (alt proje 7).

**P03-E19 · Orta · Fotoğraf tarama sorunları kullanıcıya gösterilmiyor; liste sayfasız**
- Bulgu: `PhotoDto.error`, `PhotoScanDto.issues`, `width/height` UI'da kullanılmaz. 128 MiB üstü dosya ve 67,1 MP'den büyük görüntü reddedilir ve listede hiç görünmez (100 MP orta format dosyaları sessizce düşer). Çift Dosyalar yalnız "N dosya okunamadı" sayısı verir. Fotoğraf listesi sayfalamasızdır, Çift Dosyalar ise 100'lük sayfa kullanır; çalışma zamanı etkisi ölçülmedi (§6).
- Kanıt: akış `app.js:3035-3060` (grep `.error`/`.issues` yok); `photos.rs:12-15,235-258`; `app.js:2729-2733`; `app.js:3288-3306`, `app.js:2577`.
- Etiket: Kapsam içi.

**P03-E20 · Orta · Tam özet öncesi kısmi özet aşaması yok**
- Bulgu: Aynı boyutlu büyük dosyaların tamamı baştan sona okunur; harici SSD'de gereksiz okuma doğabilir (aynı boyutlu dosyaların sıklığı kodla kanıtlanamaz, yalnız mekanizma eksikliği kanıtlı).
- Kanıt: `duplicates.rs:162-185`.
- Etiket: Kapsam içi.

**P03-E21 · Düşük · Bulanık/karanlık/ekran görüntüsü sezgileri sabit ve kaba**
- Bulgu: 64×64 gri ölçekte Laplace varyansı < 100 → bulanık, ortalama < 40/255 → karanlık; sığ alan derinliği ve düşük anahtarlı sanatsal çekimler işaretlenebilir. Ekran görüntüsü, yolun TAMAMINDA "screenshot" veya "ekran" geçmesine bakar: "Ekran Reklamı" gibi bir müşteri klasöründeki her fotoğraf "Ekran Görüntüsü" olur.
- Kanıt: `photos.rs:66-98`; `app.js:3064-3067`.
- Etiket: Kapsam içi.

**P03-E22 · Düşük · Tür sınıflaması dar; "Diğer" çipi yok**
- Bulgu: Video'da `mxf`, `braw`, `r3d`, `mts`, `ts`; ses'te `aif/aiff` yok. Çip listesi Tümü/Video/Görsel/Müzik/Arşiv/Belge.
- Kanıt: `duplicates.rs:21-31` (Disk Haritası `mts`/`aiff` biliyor, `disk_map.rs:520-521`); `index.html:1813-1820`.
- Etiket: Kapsam içi.

**P03-E23 · Düşük · Metin ve kısayol cilası**
- Bulgu: "Dosyalar bayt bayt karşılaştırılır": gerçekte boyut + BLAKE3 özeti (sonuç eşdeğer, ifade değil). Çift Dosyalar ve Fotoğraflar'da "Filmler" ön ayarı yok (Disk Haritası'nda var). Disk Haritası'nda `.fcpbundle` paket sayılmaz: içine inilir, alt klasörler seçilip taşınabilir; `.photoslibrary` ise tek yaprak: tutarsız.
- Kanıt: `index.html:1697,1745`, `duplicates.rs:134-185`; `index.html:1713-1722,1900-1914` ve `index.html:1328`; `selected.rs:316-327`.
- Etiket: Kapsam içi.

## 4. Geliştirme önerileri

**P03-G1 · Paket tanımını tek yerde sıkılaştır**
- Fayda: Çok yüksek (kütüphane bozulmasını önler) · Efor: S
- Dosyalar: `src/scanner/selected.rs` (`is_package`, `walk`), `src/scanner/disk_map.rs`, `tests/selected.rs`. Kişisel köklerdeki "noktalı klasör = paket" kuralını (`mod.rs:247-254`) `walk`a da uygula; `.fcpbundle`, `.lrlibrary`, `.pages` için test.
- Güvenlik kuralı notu: AGENTS "package traversal" kuralını güçlendirir, çelişmez.
- İlgili: E1, E23.

**P03-G2 · Harici/salt-analiz kapsamını baştan bildir, durumu koru**
- Fayda: Yüksek · Efor: S
- Dosyalar: `src/tauri_commands/folders.rs` (DTO'ya `writable`; `take_state`i aygıt denetiminden sonraya al), `ui/app.js`, `ui/index.html`, `src/cleanup.rs` (Türkçe hata). Disk Haritası'ndaki `writable` + "yalnız analiz" bandı deseni.
- Güvenlik kuralı notu: AGENTS "başka aygıt = salt analiz" kuralı aynen korunur.
- İlgili: E2.

**P03-G3 · Gerçek ilerleme ve iptal**
- Fayda: Yüksek · Efor: M
- Dosyalar: `folders.rs`, `duplicates.rs` (bayt sayacı), `photos.rs`, `src/main.rs`, `ui/app.js` (`runScanFlow` sahte aşamalar yerine sayaç), `ui/index.html` ("İptal" düğmesi). `start_disk_map_scan` + `Channel` + `CANCEL` deseni birebir kopyalanabilir.
- Güvenlik kuralı notu: salt okunur; kural değişmez.
- İlgili: E3, E19.

**P03-G4 · Çoklu kök (kökler arası kopya)**
- Fayda: Yüksek · Efor: L
- Dosyalar: `folders.rs` (`FolderState` kök listesi, dosya başına kök indeksi), `duplicates.rs`, `cleanup.rs` (plan kök başına), `ui/app.js`, `ui/index.html`.
- Güvenlik kuralı notu: her kök kendi `SelectedRoot` yeteneğiyle açılır; temizlik yine yalnız ev aygıtında.
- İlgili: E7, E9.

**P03-G5 · Keeper stratejileri ve güvenli varsayılan**
- Fayda: Yüksek · Efor: S–M
- Dosyalar: `duplicates.rs` (eşitlikte ada göre ilk; `protect_newest`, yol önceliği), `folders.rs`, `ui/app.js`, `ui/index.html`. Rozet "En eski" yalnız tarihler farklıysa; varsayılan "hiçbiri seçili değil" ya da onaylanan "Önerilen seçim".
- Güvenlik kuralı notu: "Saklanacak"a dokunulmaz kuralı korunur.
- İlgili: E11.

**P03-G6 · Hard link/klon eleme**
- Fayda: Orta · Efor: S (hard link), M (APFS klon, `getattrlist`)
- Dosyalar: `duplicates.rs`, `tests/selected.rs`. (dev, ino) tekilleştir; gerçekte boşalacak alanı ayrı göster.
- Güvenlik kuralı notu: salt okunur; kural değişmez.
- İlgili: E10.

**P03-G7 · Benzer fotoğraf için grup görünümü**
- Fayda: Yüksek · Efor: L
- Dosyalar: `photos.rs` (grup içi sıralama: çözünürlük/boyut/netlik; zincir yerine tam bağlantı doğrulaması; >4000 için çok indeksli arama ya da en azından uyarı bandı), `folders.rs` (DTO: gruplar, tarih, çözünürlük, `keep`; `clean_photos` için grup başına keeper zorunluluğu), `ui/app.js` (`renderPhotosReviewPanel` grup kartı + yan yana lightbox), `ui/index.html`, `tests/parity_photos.rs`.
- Güvenlik kuralı notu: yeni silme yolu yok; mevcut onay akışı.
- İlgili: E4, E5, E8, E12.

**P03-G8 · RAW/HEIC ve RAW+JPG eşleştirme**
- Fayda: Yüksek · Efor: M
- Dosyalar: `photos.rs`, `duplicates.rs` (RAW listesi + "Diğer" çipi), `Cargo.toml` (çözücü eklemek yerine önce ad kökü + dizin eşleştirmesi, görüntü çözmeden).
- Güvenlik kuralı notu: eşleştirme salt okunur; silme yine ayrı onay.
- İlgili: E6, E22.

**P03-G9 · Düzenleme uygulaması önbellek listesi**
- Fayda: Yüksek (Selin için) · Efor: L
- Dosyalar: `src/scanner/roots.rs`, `src/scanner/mod.rs`, `src/model.rs`, `src/tauri_commands/quick.rs`, `ui/index.html`, `ui/app.js`. Uygulama başına kart ve boyut (Adobe medya/önizleme önbelleği, After Effects disk önbelleği, Lightroom/Camera Raw önbelleği, DaVinci önbellek klasörü); yolların sürümden sürüme doğrulanması gerekir (§6).
- Güvenlik kuralı notu: sabit `~/Library` konum listesi mevcut desenle uyumlu; `.fcpbundle` içindeki `Render Files`/`Transcoded Media` için paket içi işlem AGENTS "package traversal" kuralını değiştirmeyi gerektirir.
- Etiket: PLANLI (alt proje 4).
- İlgili: E15.

**P03-G10 · Ölü ayarı bağla**
- Fayda: Orta · Efor: S
- Dosyalar: `src/tauri_commands/quick.rs:21,215` (tercihten oku), `ui/index.html:941` (dinamik metin).
- Güvenlik kuralı notu: yok.
- İlgili: E16.

**P03-G11 · Dışa aktarma (CSV + panoya kopyala)**
- Fayda: Yüksek (Selin için) · Efor: M
- Dosyalar: yeni komut `folders.rs` (+ `disk_map.rs`), `src/main.rs`, `ui/app.js`, `ui/index.html`. `rfd::AsyncFileDialog::save_file` ile yol seçtir, Rust yazsın (UTF-8; sütunlar: grup, rol, tam yol, boyut, tarih, biçim, durum); işlem sonrası "taşınan/hata" raporu. Yazdırma önerilmez (WKWebView desteği doğrulanmadı).
- Güvenlik kuralı notu: AGENTS "Persist … only under Application Support" kuralına kullanıcı seçimli kaydetme için açık istisna eklenmeli; ağ yok.
- İlgili: E17, E13.

**P03-G12 · Önizlemeyi kapsam dışı klasörlere güvenle aç**
- Fayda: Orta · Efor: S (lightbox'ta kapsam kontrolü + açıklayıcı yedek metin; "Quick Look'ta aç" düğmesi), M (çalışma zamanında yalnız seçilen kök için salt-okunur asset kapsamı)
- Dosyalar: `ui/app.js`, `tauri.conf.json`, `src/tauri_commands/folders.rs`.
- Güvenlik kuralı notu: kapsamı genişletmek AGENTS/feature-map "yalnız 4 klasör" kuralını değiştirmeyi gerektirir.
- İlgili: E12.

**P03-G13 · Taşıma günlüğü ve Geri Al**
- Fayda: Orta–Yüksek · Efor: M
- Dosyalar: `cleanup.rs`, `persistence.rs`, `folders.rs`, `ui/app.js`. Özgün yol → Çöp adı eşlemesini yalnız yerel ve gizlilik tercihine bağlı tut; "Geri Al" düğmesi.
- Güvenlik kuralı notu: AGENTS "Persist … only under Application Support / Respect the privacy choice" kuralına yeni kayıt türü eklemek gerekir.
- İlgili: E13, E17.

**P03-G14 · Temizlik sonrası durumu koru**
- Fayda: Orta · Efor: M
- Dosyalar: `folders.rs` (yalnız işlenen grupları düş, kalanı sakla), `ui/app.js`.
- Güvenlik kuralı notu: yok (her taşıma yine `verify_leaf` ile doğrulanır).
- İlgili: E14.

**P03-G15 · Fotoğraf sorunlarını ve paket atlamayı göster**
- Fayda: Orta · Efor: S
- Dosyalar: `ui/app.js`, `ui/index.html`, `folders.rs`. "Photos kitaplıkları (`.photoslibrary`) taranmaz, dokunulmaz" bandı, "N paket atlandı" sayacı, hata/atlanan dosya listesi, ekran adı "Fotoğraf Klasörü", İngilizce hata çevirisi, listeye sayfalama.
- Güvenlik kuralı notu: yok. PLANLI (alt proje 7) ile birlikte.
- İlgili: E18, E19.

**P03-G16 · Kısmi özet ön filtresi**
- Fayda: Orta · Efor: S–M
- Dosyalar: `duplicates.rs`. İlk/son 1 MiB özeti eşleşenleri tam özete al.
- Güvenlik kuralı notu: salt okunur.
- İlgili: E20.

**P03-G17 · Korunan ağaç denetimini kopya/fotoğraf taramalarına taşı**
- Fayda: Orta · Efor: M
- Dosyalar: `folders.rs`, `scanner/disk_map.rs` (`is_protected`/`Scope` yeniden kullanımı).
- Güvenlik kuralı notu: Disk Haritası kurallarıyla aynı.
- İlgili: E9.

**P03-G18 · Sezgileri ve sınıflamayı toparla**
- Fayda: Düşük · Efor: S
- Dosyalar: `photos.rs`, `duplicates.rs`, `ui/app.js` (ekran görüntüsü yalnız dosya adına bak), `ui/index.html` ("Diğer" çipi, "Filmler" ön ayarı, metin düzeltmesi).
- Güvenlik kuralı notu: yok.
- İlgili: E21, E22, E23.

## 5. Kod/çalışma zamanı riskleri

1. **Kütüphane/belge paketlerinin bozulması (E1):** `.fcpbundle`/`.lrlibrary`/`.pages` içindeki dosyalar, "Paketler atlanır" metnine rağmen kopya olarak listelenir ve varsayılan seçili gelir. Onay penceresi yalnız grup adı ve kopya sayısı gösterir (`app.js:2746-2757`), kopyanın hangi klasörden gittiğini göstermez. Veri kaybı riski (sessiz medya çevrimdışı).
2. **Yanıltıcı başarı/ilerleme:** "Sonuçlar derleniyor…" taramanın başında 1,8 sn sonra sabitlenir (E3); "kazanırsın", KPI ve `freedBytes` hard link ve Çöp'te bekleyen öğeler için gerçek alanı yansıtmaz (E10, E13); "geri alınabilir" ifadesi yeniden adlandırma ve özgün yol kaydının olmaması yüzünden zayıf (E13).
3. **Geç ve İngilizce hata + tüketilmiş durum (E2):** harici diskte saatlik tarama sonrası temizlenemediğini öğrenmek ve sonuçların kaybolması.
4. **Fotoğraf grubunun tamamını silme olasılığı (E5):** backend'de keeper yok, UI'da tutulan kare gösterilmiyor; ilk üye de bulanık/karanlık/"ekran" işaretliyse bütün grup seçilebilir.
5. **Korunan ağaç denetimi eksik (E9):** `~` kökünde iCloud Drive, `.ssh`, `~/Library` altı kopya listesine girer.
6. Sızıntı/kilit/yarış bulgusu yok: durum haritası 8 girdiyle sınırlı (`folders.rs:99-114`); her taşıma `verify_leaf` ile dev/ino/boyut/mtime yeniden doğrular (`selected.rs:291-314`); keeper çakışması iki katmanda reddedilir (`folders.rs:269-274`, `cleanup.rs:462-472`).

## 6. Doğrulanmadı / ölçülemedi

- Gerçek Tauri penceresi çalıştırılmadı: lightbox'ta kapsam dışı yolun gerçekten bozuk görsel göstermesi (kod `src` atıyor, `onerror` yok; reddi çalışma zamanında görülmedi), harici disk için macOS "Removable Volumes" izin akışı, okunamayan dosyaların "N dosya okunamadı" sayacına yansıması.
- `rfd` klasör seçicinin `.photoslibrary`/`.fcpbundle` paketlerini klasör olarak seçtirip seçtirmediği.
- Finder "Geri Koy" davranışı: kod yalnız `rename` yapıyor; macOS'un bu öğelerde "Geri Koy" gösterip göstermediği denenmedi.
- 100 binden fazla dosyada süre, bellek, IPC yük boyutu ve fotoğraf listesinin DOM maliyeti ölçülmedi (yalnız mekanizma okundu).
- Zincirleme gruplaşmanın gerçek bir time-lapse dizisinde dev grup üretmesi ve dHash eşiğinin (≤ 8) gerçek seri çekimlerde isabeti denenmedi.
- APFS klon paylaşımı (Finder "Çoğalt", `cp -c`): uygulamanın bunları kopya sayması durumunda gerçekte ne kadar alan boşaldığı ölçülmedi.
- FCP/Premiere/Lightroom/DaVinci önbellek yolları uygulama sürümüne göre değişir; raporda yalnız "uygulama bu konumları tanımıyor" kodla kanıtlıdır, yolların kendisi doğrulanmadı.
- `window.print()` ve `navigator.clipboard` WKWebView/Tauri'de çalışıp çalışmadığı doğrulanmadı (G11 bu yüzden CSV + kaydet iletişim kutusu önerir).
- Gerçek bir `.fcpbundle` ile E1 senaryosu uçtan uca denenmedi; kanıt `walk`ın paket olarak yalnız 6 uzantıyı atladığı koddur.
- Photos.app / iCloud Fotoğraflar eşzamanlamasıyla etkileşim bu raporun dışındadır.

## 7. En önemli 3 şey

1. "Final Cut kütüphanemin içindeki medyayı 'kopya' diye önüme koyup üstüne varsayılan olarak seçili getiriyorsa, hem de ekranda 'Paketler atlanır' yazarken, projelerimi bu araca emanet edemem." → P03-E1, P03-E11; öneri P03-G1, P03-G5.
2. "Harici SSD'mde saatlerce taratıp sonunda İngilizce 'analysis only' hatasıyla sonuçlarımı kaybediyorsam ve taramanın ne kadar ilerlediğini ya da nasıl iptal edeceğimi göremiyorsam bu uygulama iş akışıma uymaz." → P03-E2, P03-E3, P03-E7; öneri P03-G2, P03-G3, P03-G4.
3. "RAW+JPG'lerimi ve seri çekimlerimi gruplar halinde, hangi karenin kalacağını ve çözünürlüğünü görerek karşılaştıramıyor, sonucu da müşteriye CSV olarak veremiyorum." → P03-E4, P03-E5, P03-E6, P03-E17; öneri P03-G7, P03-G8, P03-G11.
