# Defne — UI/UX İnceleme Raporu

Persona 13 · Etkileşim ve hareket tasarımcısı · 2026-10-24/25 · çalışma dizini: worktree `sharp-khorana-887319`

## 1. Persona ve yöntem

Mikro etkileşim ve durum tasarımı gözüyle 11 ekranı Playwright (headless Chromium, taslak IPC ile) üzerinde açtım; iddiaların hepsini ölçtüm: kare kare `requestAnimationFrame` örnekleme (ekran geçişi, sayaç, treemap girişi, anahtar), `animationstart`/`transitionrun`/`Element.animate` olay günlüğü (hareketi azalt üç modda: A = hiçbiri, B = işletim sistemi `reduce`, C = uygulama ayarı), hesaplanmış stil (42 düğmede normal/hover/basılı/odak), `MutationObserver` ile 109 düğmeye tıklama sınaması, CDP `Performance.getMetrics` (boşta maliyet) ve 4× CPU kısma. Boyut 1080×800 (açık tema; durum şeridi için koyu tema da), betikler ve görüntüler `scratchpad/p13/` altında (`t1_…t11_*.cjs`, `*.png`, `*_result.json`).
Sınır: ölçümler Chromium'da; gerçek WKWebView/ProMotion ve VoiceOver ölçülmedi (bkz. bölüm 6). Önceki turda (01–10) bilinen bulguları "önceki turda biliniyordu" diye etiketledim ve yalnız yeni ölçümü ekledim.

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (görüntü/ölçüm + dosya:satır) | Bulgu özeti |
|---|---|---|---|---|
| 1 | Ekranlar arası geçiş (çıkış → takas → giriş), hızlı tıklama | ✅ | `t1_transition.cjs` → `t1_result.json`; `ui/app.js:575-593,1302-1328`; `ui/index.html:376-384` | Tıklamadan hedefin görünmesine ≈ 66 ms (çıkış 50 ms + 1 kare), giriş opaklığı +67 ms'de 1, yerleşme +234 ms, toplam ≈ 300 ms. 4 tıklama 15 ms arayla → yalnız son hedef (Ayarlar) göründü, tek görünür pane, satır içi stil kalmadı, kenar çubuğu ilk tıklamada hedefe geçti; `hashchange` geri tuşu çalışıyor. Hareketi azaltta tek karede takas. Küçük kusur: giriş sürerken (≈ 110 ms) tıklayınca önceki pane %50 opaklıkta kesilip sonraki 0'dan başlıyor (tek kare boşluk). |
| 2 | Düğme durum makinesi (normal/hover/basılı/odak/devre dışı/meşgul/sonuç) | 🟡 | `t2_buttons.json` (42 düğme), `t2b_sheet.png`, `t2c_hover.cjs`; `ui/index.html:682-731,746-761`; `ui/app.js:595-703` | Basılı (+2,+2 px, gölge yok), odak (3 px mercan halka, 2 px boşluk), devre dışı (%50), meşgul (dönen ikon + "Taşınıyor…", solmaz), sonuç (mint dolgu) açık ve koyu temada tutarlı. Hover ise ana tarama düğmelerinde üç ayrı davranış ve çıkışı asimetrik (P13-E5). |
| 3 | Tarama başlat → ilerleme → sonuç zinciri (Genel Bakış, Tarayıcı, Çift Dosyalar) | ⚠️ | `t3_scanchain.cjs` → `t3_result.json`; `gb_progress_250.png`, `t3_gb_norm_slow_3500.png`, `t3_gb_norm_slow_fail_1300.png`; `ui/app.js:163-221` | Zincir (düğme gizlenir → halka + aşama metni → bölgeler 70 ms kademeyle açılır → odak h2'ye, damga, maskot balonu) akıcı. Ama aşama metni gerçek ilerleme değil (6 sn'lik taramada 4,6 sn "Sonuçlar derleniyor…"), 1,2 sn yapay alt süre hata yolunda da bekleniyor, iptal yok, odak kaybolur (P13-E2, E3). |
| 4 | Temizlik sonrası sonuç bandı ve sayaç animasyonu | ⚠️ | `t4_clean.cjs`, `t4b_dup.cjs`, `t4c_tnum.cjs`, `t11_partial.cjs`; `t4_no-preference_c_480.png`, `t11_partial.png`; `ui/app.js:660-703,906-929`; `ui/diskmap.js:681` | Sayaç 520 ms (1→5 öğe, 1,5→8,2 GB), mint süpürme 450 ms, tutuş 2,4 sn, bant ≈ 4,2 sn; etiket rakamları sabit genişlikte (107,44 px, tüm örnekler); onay düğmesine 3 hızlı tıklama = 1 temizlik çağrısı. Kusur: Disk Haritası'nda kısmi başarıda hata bandı görünmez kapsayıcıya basılıyor, yanlış düğme sallanıyor (P13-E1). |
| 5 | "Hareketi azalt": uygulama ayarı + sistem tercihi, CSS + JS | 🟡 | `t5_reduce.cjs` → `t5_result.json`, `t5b_setting.cjs`, `t5c_runtime.cjs`, `t5b_os_reduce_settings.png`; `ui/index.html:534-564,701-707`; `ui/app.js:313-330,4436-4439` | B ve C modunda 7 akışta (geçiş, tarama+temizlik, hover/basma, hata bandı, yenile, Disk Haritası, tema) süresi > 1 ms olan 0 animasyon/geçiş/WAAPI çağrısı (A modunda 1825); boşta sonsuz animasyon yok. Eksikler: kutu işletim sistemi tercihini göstermiyor, kaydetmeden etkin oluyor, çalışma anında OS değişimini JS izlemiyor (P13-E9, E10). |
| 6 | Disk Haritası etkileşimi (tek/çift tık, Shift, ⌘A, klavye, ipucu, inme geçişi) | 🟡 | `t6_diskmap.cjs`, `t6c_many.cjs`; `t6_dm_selectall.png`, `t6_dm_keyboard_focus2.png`, `t6_dm_hover_tooltip.png`; `ui/diskmap.js:156,176,240-259,510-531,850-889`; `ui/index.html:651-652` | Tek tık geri bildirimi ilk karede, halka 150 ms + onay rozeti 280 ms (yay), Ctrl+A/Meta+A 46 ms, Shift aralığı (4 öğe), Space/Enter/Backspace/Esc, kesikli odak halkası doğru. Eksikler: klasöre her inişte kademe (60 karo = 1,09 sn), üst düzeyde görünmeyen seçim göstergesi yok, ipucu anlık/klavyesiz (P13-E7, E12, E16). |
| 7 | Onay penceresi açılış/kapanış hareketi, odak, arka plan | 🟡 | `t7_modal.cjs` → `t7_log.txt`; `t7_modal_open.png`, `t7_modal_danger.png`, `t7_perm_open.png`; `ui/app.js:1138-1247,1044-1125`; `ui/index.html:2651-2740` | Odak "Vazgeç"te, Tab tuzağı, Esc, arka plan tıklaması, kapanışta tetikleyiciye odak dönüşü, kırmızı tona 150 ms geçiş doğru. Açılış/kapanış tek karede (hareket yok), arka sayfa tekerlekle kayıyor, ana içerik `inert` değil, iş bitince odak gövdeye düşüyor (P13-E3, E8). |
| 8 | Onay kutuları, anahtarlar, çipler, `<details>`, yapışkan çubuklar | 🟡 | `t8_micro.cjs`, `t9b_double.cjs`; `t8_startup_list.png`, `t8_switch_focus.png`; `ui/app.js:3793-3880`; `ui/index.html:604-627,2201` | Onay kutuları etiketle birlikte tıklanır (Ayarlar 324×42 px etiket), odak halkası tutarlı, çipler `aria-pressed`. Başlangıç anahtarının 160 ms geçişi hiç oynamıyor (DOM yeniden çiziliyor), işlem sırasında anahtar soluk ve odaksız; `<details>` anında açılıyor; CTA nabzı mantığı bozuk (P13-E4, E6). |
| 9 | Ölü ya da gecikmeli hissettiren öğeler | ✅ | `t9_dead.cjs` → `t9_result.json` (109 düğme), `t9b_double.cjs`, `t9c.cjs` | 109 etkin düğme/özet/anahtara tıklandı: hepsinde ilk DOM değişimi ≤ 3 ms, ölü öğe ve sayfa hatası yok. Çift tetikleme korumalı (tarama düğmelerine 3 hızlı tıklama = 1 komut). Gecikme hissi yapay beklemeden (1,2 sn), anahtar IPC'sinden (≈ 450 ms) ve inme kademesinden geliyor (E2, E6, E7). |
| 10 | Performans algısı (yükleme, yoklama, 300+ satır kaydırma) | ✅ | `t10_perf.cjs`; `t10_dup400_1x.png` | Yerel yükleme DCL 35 ms / FCP 28 ms (4× CPU kısmada 117 / 140 ms), TBT 0–24 ms; boşta 12 sn'de 11 ms görev süresi (%0,09 çekirdek); 400 gruplu Çift Dosyalar listesi 100 grupla başlayıp "Daha fazla göster (300)" ile ilerliyor: 937 düğüm, kaydırmada p95 16,7 ms (4× kısmada en kötü 117 ms'lik tek kare). Kusur: yoklama başka ekranda/gizli pencerede de sürüyor (E13). |

Durum sayımı: ✅ 3 · 🟡 5 · ⚠️ 2 · ❌ 0.

## 3. Eksiklikler

**P13-E1 · Yüksek · Disk Haritası kısmi hatasının mesajı görünmez; yanlış düğme sallanıyor.**
Bulgu: `trash_disk_map_items` `issues` döndürüp en az bir öğe taşındığında düğme mint "1 öğe · 14,0 GB ✓" olur; neden metni ("Downloads/ubuntu.iso: yazma izni yok") hiçbir yerde görünmez: bant, tarama sonrası gizlenen boşta bölümüne kenetleniyor (`getClientRects().length = 0`, `offsetParent = null`, `document.body.innerText` metni içermiyor) ve sallanan öğe taşıma düğmesi değil ilk kapsam çipi ("Ev klasörü (~)"). Aynı anda ekranda başarı bandı + Ctrl+A'dan kalan uyarı bandı var.
Kanıt: `t11_partial.cjs`, `t11_partial.png`; `ui/diskmap.js:681`; `ui/app.js:936-948` (çapa = etkin ekranın ilk `button`'u), `757-761` (`closest('section')`).
Etiket: Kapsam içi · önceki turda biliniyordu (P04-E1, P09-E1); bu tur Playwright ile doğrulandı.

**P13-E2 · Orta · Tarama ilerlemesi sahte aşamalarla, yapay alt süreyle ve iptalsiz.**
Bulgu: `SCAN_STAGES` 900 ms'lik zamanlayıcıyla döner ve son aşamada takılır: 6 sn'lik taramada 1,85 sn'den 6,45 sn'ye kadar "Sonuçlar derleniyor…" yazıyor (`t3_gb_norm_slow_3500.png`, tarama sürerken). `SCAN_MIN_MS` = 1200 ms taban süre: 400 ms'lik tarama 1251 ms'de, hatalı tarama bile 1252 ms'de bitiyor (hata mesajı 1,2 sn gecikiyor); hareketi azaltta taban 0 olduğundan panel ≈ 380 ms yanıp sönüyor ve halka dönmüyor. Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar, Başlangıç taramalarının ilerleme panelinde iptal düğmesi yok (8 panelin yalnız Disk Haritası'ndakinde `dmCancelBtn` var; `index.html` panel gövdeleri tarandı). `notes/motion/button-feedback-inventory.md:25` "gerçek sayaçlar" diyor: gerçek sayaç yalnız Disk Haritası'nda (`dmProgEntries`).
Kanıt: `t3_result.json` (gb:slow, gb:fail, reduce), `ui/app.js:163-164,183-207`; `ui/index.html:948,1152,1366,1487,1761,1952,2088,2180`.
Etiket: Kapsam içi · önceki turda biliniyordu (P01-E17, P03-E3); yeni: 1,2 sn alt sürenin hata yolundaki ve reduce'taki ölçümü.

**P13-E3 · Orta · Odak, işlem akışlarında gövdeye düşüyor (dört yer) ve temizlik sonrası sayfa zıplıyor.**
Bulgu: (a) tarama başlayınca düğme gizlenir → `focus=BODY` (82 ms); başarıda h2'ye taşınır, hatada boşta bölge geri gelse de BODY'de kalır (`t3_result.json` gb:fail 1252 ms); (b) temizleme onayından sonra tetikleyici düğme gizlenir → 107 ms'de BODY (`t7_log.txt`); (c) izin penceresi kapanınca BODY (`previousFocus` açılışta zaten BODY); (d) Başlangıç anahtarı işlem sırasında `disabled` → 98 ms'de BODY, 531 ms'de geri. Ayrıca: Çift Dosyalar/Fotoğraflar temizliğinde sayfa 1192 → 800 px çöküp `scrollY` 392 → 0'a zıplıyor (geri bildirim görünür kalıyor, ama konum kaybı var).
Kanıt: `t3_result.json`, `t7_log.txt`, `t8_micro.cjs`, `t4b_dup.cjs`; `ui/app.js:202-206` (`finally` odak taşımıyor), `1061-1075`, `3868-3880`.
Etiket: Kapsam içi · kısmen önceki turda biliniyordu (P09-E4); yeni: izin penceresi, anahtar ve hata yolu ölçümleri.

**P13-E4 · Orta · CTA nabzı mantığı tersine ve bir yerde ölü.**
Bulgu: `syncCtaPulse` belgesi "seçim yokken nabız" der (`app.js:285-291`). Çift Dosyalar'da tarama biter bitmez önerilen 4 kopya otomatik işaretli (özet "3 grup · 4 kopya") ve "Seçilenleri Temizle" `btnPulseGlow` ile sürekli nabız atıyor (`transform` + `box-shadow`, 2,2 sn, sonsuz); "Hiçbirini seçme" nabzı durduruyor. Fotoğraflar'da koşul "seçim yok ∧ düğme etkin" ama seçim yokken düğme devre dışı: nabız hiçbir koşulda çalışmıyor (ölü kod). Genel Bakış, Hızlı Temizlik, Tarayıcı'da nabız yok. Playwright düğmeyi "element is not stable" bulup tıklayamadı: hedef sürekli ölçekleniyor (×1,03).
Kanıt: `t9b_double.cjs`, `t9c.cjs`, `t4b_dup.cjs` (anim: `btnPulseGlow`); `ui/app.js:292-295,2700,3209`; `ui/index.html:593-601`.
Etiket: Kapsam içi · yeni.

**P13-E5 · Orta · Ana düğmelerde üç ayrı hover modeli; çıkış geçişi asimetrik.**
Bulgu: aynı roldeki tarama düğmeleri hover'da: (a) batar +2,+2 px ve gölge 3 → 1 px (`quickScanBtn`, `deepScanBtn`, `dupScanBtn`; basılı durumdan ayırt etmek zor: basılıda gölge yok); (b) +1,+1 px, gölge sabit (`qcScanBtn`, `dmScanBtn`, `startupScanBtn`); (c) −1,−1 px kalkar (10 düğme: `browserScanBtn`, `photosScanBtn`, `appsScanBtn`, `sysMonitorRefreshBtn`, `settingsSaveBtn`…); (d) yalnız renk (11 çip/ön ayar). Nedeni (14) bloğu yalnız `hover:` sınıfı taşımayan düğmeleri kapsıyor, Tailwind `hover:translate-*` taşıyanlar ayrı davranıyor. (c) grubunda hover girişi ≈ 110 ms yumuşak (`--dur-press`), çıkışı tek karede (12→46 ms) snap: taban durumda `transition` yok; (a) grubunda iki yön de 150 ms (`transition-all`). `transition-all` taşıyan düğmelerde odak halkası da 150 ms geçişle oluşuyor.
Kanıt: `t2_buttons.json`, `t2c_hover.cjs` (kare dizileri); `ui/index.html:682-690` (kural kapsamı), `929,933,1123,1336,1458,1735,2155` (düğme sınıfları).
Etiket: Kapsam içi · yeni.

**P13-E6 · Orta · Başlangıç anahtarı: kayma animasyonu ölü, işlem sırasında soluk ve odaksız.**
Bulgu: `.maccare-switch-knob` 160 ms `transform` geçişi tanımlı ama `renderStartupList()` listeyi `innerHTML` ile yeniden çizdiği için yeni düğme son durumda doğuyor: knob `none` → `translateX(24px)` tek karede (531 ms). İyimser güncelleme yok: IPC süresince (stub 450 ms) anahtar `disabled`, opaklık 0,60, imleç `progress`, durum eski; odak BODY'ye düşüyor, sonuçta geri veriliyor. Kapatırken onay penceresi çıkıyor (iyi), açarken yok.
Kanıt: `t8_micro.cjs` (kare dizisi `[anahtar aç]`), `t8_startup_list.png`; `ui/app.js:3821-3822,3875-3880`; `ui/index.html:604-627`.
Etiket: Kapsam içi · yeni.

**P13-E7 · Orta · Disk Haritası her klasör inişinde 1,1 sn'lik kademeli kurulum.**
Bulgu: `renderAll()` her inişte `renderTreemap(true)` çağırır; karo gecikmesi `min(sıra,30) × 30 ms` + 400 ms. `many` senaryosunda 40 çocuklu bir klasöre inince +400 ms'de 8/40 karo görünür (27'si hâlâ 0 opaklıkta), hepsi 1092 ms'de; 61 karoluk kökte (`bulk`) 968 ms. Eski karolar anında silinir (çapraz geçiş yok); yeni karolar kendi gecikmesi dolana dek 0 opaklıkta (boş yüzey). 4 karoluk klasörde 293 ms (sorun yok); süre karo sayısıyla büyüyor ve her geri/ileri gezinmede tekrar ediyor.
Kanıt: `t6c_many.cjs`, `t6_diskmap.cjs`, `t6c_many_drilled_300.png`; `ui/diskmap.js:156,176,416-420`; `ui/index.html:651-652`.
Etiket: Kapsam içi · yeni.

**P13-E8 · Düşük · Pencereler hareketsiz; kaydırma kilidi ve `inert` yok.**
Bulgu: `confirmModal`/`permissionModal` `hidden → flex` ile tek karede açılıyor (opaklık 1,00, `backdrop-filter: blur(4px)` anında) ve tek karede kapanıyor; sistemin öteki yüzeyleri (ekran, bant, rozet) yaylı hareket kullanıyor. Pencere açıkken tekerlek arka sayfayı kaydırıyor (`scrollY` 0 → 400; `body overflow: visible`); `aria-modal="true"` olsa da `main`/`aside` `inert` değil (Tab tuzağı klavyeyi tutuyor).
Kanıt: `t7_log.txt`, `t7_modal_open.png`; `ui/app.js:1202-1223`; `ui/index.html:2670,2711`.
Etiket: Kapsam içi · yeni.

**P13-E9 · Düşük · "Hareketi Azalt" kutusu sistem tercihiyle uyumsuz gösteriyor ve kaydetmeden etkin.**
Bulgu: İşletim sistemi `reduce` iken hareket kapalı ama Ayarlar kutusu işaretsiz ve açıklama yok; kutuyu işaretleyip kaldırınca da hareket kapalı kalıyor (sistem kazanıyor). Kutuyu işaretlemek `Kaydet`e basılmadan anında etkin oluyor (ekran değiştirip dönünce hâlâ işaretli) ve kayıtlı sanılabilir. Etiket "Hareketi Azalt (Reduce Motion)".
Kanıt: `t5b_setting.cjs`, `t5b_os_reduce_settings.png`; `ui/app.js:4436-4439,4512-4516`; `ui/index.html:2583`.
Etiket: Kapsam içi · İngilizce etiket önceki turda biliniyordu (P01, P09-E29); yeni: sistem uyumsuzluğu ve kaydetmeden etki.

**P13-E10 · Düşük · Uygulama açıkken sistem "hareketi azalt" değişirse JS tarafı izlemiyor.**
Bulgu: Çalışırken `emulateMedia({ reducedMotion: 'reduce' })` sonrası CSS `@media` eşleşiyor ama `body.reduce-motion` kurulmuyor, `paneExit` WAAPI çıkışı hâlâ çağrılıyor (`Element.animate` = 1), tarama 1317 ms'lik yapay bekleme ile sürüyor. `_cachedReduceMotion` yalnız yüklemede okunuyor, `matchMedia` `change` dinleyicisi yok (önceki turun "✅ Tam" sonucu yalnız yükleme anını kapsıyor).
Kanıt: `t5c_runtime.cjs`; `ui/app.js:313-330`.
Etiket: Kapsam içi · yeni.

**P13-E11 · Düşük · "Tarama tamam" rozeti hero alt başlığını örtüyor.**
Bulgu: Genel Bakış'ta −6° döndürülmüş rozet [441,198,586,243] alt başlık kutusunu [442,236,787,256] ≈ 7 px kesiyor ("Mac'iniz" harflerinin üstü örtülür); 4,5 sn sürüyor. Başlangıç ekranında rozet başlığın yanında, çakışmıyor. Çift Dosyalar tarama sonunda rozet göstermiyor (zincir tutarsız).
Kanıt: `t2c_stamp_zoom.png`, `t2c_hover.cjs` çıktısı (`stamp çakışması`), `gb_results.png`; `ui/app.js:426-447`; `ui/index.html:297-324`.
Etiket: Kapsam içi · yeni.

**P13-E12 · Düşük · Üst düzeyde görünmeyen seçim işaretlenmiyor.**
Bulgu: Downloads'a inip bir dosyayı Space ile seçip Backspace ile köke dönünce özet "Seçili: 1 öğe · 8,0 GB", ama kökte işaretli satır/karo sıfır; klasör karosunda "içinde seçili var" göstergesi yok. Onay penceresi yolu listeliyor (`~/Downloads/Xcode.xip.app`), yani korunuyor; eksik olan seçim görünürlüğü.
Kanıt: `t6c_many.cjs`, `t6c_hidden_selection.png`, `t6c_hidden_selection_modal.png`; `ui/diskmap.js:220-238`.
Etiket: Kapsam içi · yeni.

**P13-E13 · Düşük · Sistem metrik yoklaması her ekranda ve gizli pencerede sürüyor.**
Bulgu: 12 sn'de 5 `get_system_metrics`; Ayarlar ekranında 6 sn'de 3; `document.hidden = true` iken 6 sn'de 2 çağrı (`visibilitychange` dinleyicisi yok). JS tarafı maliyeti ihmal edilebilir (11 ms/12 sn); Rust tarafı ölçülemedi: P08-E9'daki "ağır" niteliği JS için doğrulanmadı.
Kanıt: `t10_perf.cjs`; `ui/app.js:1601`.
Etiket: Kapsam içi · önceki turda biliniyordu (P08-E9).

**P13-E14 · Düşük · Hareketi azaltta ilerleme göstergesi donmuş görünüyor.**
Bulgu: `body.reduce-motion .scan-orb { animation: none }` ve busy ikonu 0,001 ms: halka statik, tek canlılık sinyali 900 ms'lik metin değişimi; taban süre 0 olduğu için hızlı taramada panel ≈ 380 ms görünüp kayboluyor (`t3_result.json` reduce).
Kanıt: `t3_result.json`; `ui/index.html:569-571`; `ui/app.js:197`.
Etiket: Kapsam içi · yeni.

**P13-E15 · Düşük · Tema değişimi `*` üzerinde ≈ 1700 eşzamanlı geçiş başlatıyor.**
Bulgu: açık→koyu değişiminde 1687 `transitionrun` (320 ms). Chromium'da sorun gözlenmedi; yüzlerce SVG karosu olan Disk Haritası ekranında WKWebView maliyeti ölçülemedi.
Kanıt: `t5_result.json` (A / theme-dark); `ui/index.html:361-373`; `ui/app.js:547-556`.
Etiket: Kapsam içi · yeni (ölçülmemiş risk).

**P13-E16 · Düşük · Treemap ipucu anlık, klavyeye kapalı, rolsüz.**
Bulgu: ipucu `mousemove`'da 0 ms'de belirir, geçişsiz, `role="tooltip"` yok, klavye odağında gösterilmez (bilgi yalnız `aria-label`'da); klavyeyle gezerken fare altındaki eski ipucu (Downloads) odaktaki karo (Library) ile çelişerek kalıyor.
Kanıt: `t6_diskmap.cjs`, `t6_dm_keyboard_focus2.png`; `ui/diskmap.js:240-259,825-830`.
Etiket: Kapsam içi · yeni.

## 4. Geliştirme önerileri

**P13-G1 · Fayda: Yüksek · Efor: S** — `showToast`'u kaldır; kısmi hatayı taşıma düğmesinin sticky çubuğuna kenetle. Dosyalar: `ui/diskmap.js:681`, `ui/app.js:936-948`. İlgili: E1.
Önce: `ui().showToast(..., 'error')` → ilk kapsam çipi sallanır, bant gizli bölümde. Sonra: `ui().motion.showInlineAlert(button, \`${n} öğe ${failText(mode)}: ${issues[0]}\`, 'warning', 0)` (kapanmayan, `dmStickyBar` içinde) ve düğme etiketi "1 öğe · 14,0 GB ✓ (1 hata)"; `issues` kısmi başarıyı mint yerine uyarı tonunda göstersin.

**P13-G2 · Fayda: Yüksek · Efor: S + L** — Aşama metnini dürüst yap, yapay alt süreyi kısalt, iptal ekle. S: `SCAN_STAGES` yerine "Taranıyor… 7 sn" (geçen süre), `SCAN_MIN_MS` 1200 → 350 ve yalnız başarıda uygula (hata anında hemen göster; reduce'ta flaş için de 350). L: Hızlı Temizlik/Tarayıcı/Çift/Foto komutlarına iptal bayrağı (Disk Haritası'ndaki `cancel_disk_map_scan` deseni). Dosyalar: `ui/app.js:163-221`, `src/tauri_commands/{quick,browser,folders}.rs`, `src/main.rs`. İlgili: E2, E14. AGENTS kuralı değişmez (tarama yine yalnız tıklamayla başlar).

**P13-G3 · Fayda: Orta · Efor: S** — Odak yönetimi: `runScanFlow` hata yolunda `parts.idle.querySelector('button:not([disabled])')?.focus()`; temizlik başarı/hata sonrası odağı sonuç düğmesine ya da bölüm başlığına ver; `requestPermission` `previousFocus` BODY ise tetikleyici düğmeyi önceden kaydet; anahtarda `disabled` yerine `aria-disabled` + `aria-busy` (odak kalır). Dosyalar: `ui/app.js:183-207,1061-1075,3852-3880`. İlgili: E3, E6.

**P13-G4 · Fayda: Orta · Efor: S** — Nabzı kaldır ya da tek anlama indir: yalnız "sonuç var, seçim yok" için yanıp sönen halka (düğme değil, `outline`), hiçbir ekranda ön seçili yıkıcı CTA'yı nabızlandırma. Dosyalar: `ui/app.js:292-295,2700,3209`, `ui/index.html:593-601`. İlgili: E4.

**P13-G5 · Fayda: Orta · Efor: M** — Tek hover modeli: (14) bloğunu `hover:`'lı düğmelere de uygula, Tailwind `hover:translate-*`/`hover:shadow-*` sınıflarını ~40 düğmeden sil; taban kurala `transition: transform var(--dur-press) var(--ease-smooth), box-shadow var(--dur-press) var(--ease-smooth)` ekle (çıkış da yumuşar, odak halkası geçişi biter). Önce: üç hover, çıkışta snap. Sonra: hepsi −1,−1 yükselir, basılıda +2,+2. Dosyalar: `ui/index.html:682-690` + düğme sınıfları (`929,933,1123…`), Tailwind yeniden derleme (`ui/tw.config.js`). İlgili: E5.

**P13-G6 · Fayda: Orta · Efor: S** — Anahtarı yerinde güncelle: tıklamada `is-on` + `aria-checked` hemen çevrilsin (iyimser), `renderStartupList()` yerine yalnız satır metnini güncelle; hata olursa geri çevir ve bant göster. Dosyalar: `ui/app.js:3852-3880`, `ui/index.html:604-627`. İlgili: E3, E6.

**P13-G7 · Fayda: Orta · Efor: S** — Kademeyi sınırla: `--i` tavanı 30 → 10, adım 30 → 15 ms (en çok ≈ 550 ms) ve iniş/çıkışta yalnız 120 ms çapraz geçiş; ilk taramada tam kademe kalsın (`renderTreemap(animate)` ikinci parametre: drill'de `false`). Dosyalar: `ui/diskmap.js:156,176,416-420`, `ui/index.html:651-652`. İlgili: E7.

**P13-G8 · Fayda: Düşük · Efor: S–M** — Pencereler: 140 ms (giriş) / 90 ms (çıkış) opaklık + 0,98→1 ölçek, reduce'ta yok; `html.modal-open { overflow: hidden }` ya da `overscroll-behavior: contain` ve açıkken `main`/`aside` `inert`. Dosyalar: `ui/app.js:1202-1223,1121`, `ui/index.html:2651-2740`. İlgili: E8.

**P13-G9 · Fayda: Düşük · Efor: S** — Ayarlar: işletim sistemi `reduce` ise kutuyu işaretli + not "Sistem ayarınız hareketi zaten azaltıyor"; etiket "Hareketi azalt"; "Kaydedilmedi" ipucu ya da kutuyu kaydetmeden etkinleştirme; `matchMedia(...).addEventListener('change', () => MacCareMotion.setReduceMotion(cachedReduceMotion))`. Dosyalar: `ui/app.js:313-330,4436-4439,4512-4516`, `ui/index.html:2583`. İlgili: E9, E10.

**P13-G10 · Fayda: Düşük · Efor: S** — Rozeti başlığın sağına al (Başlangıç'taki gibi) ya da hero'da alt başlığa `margin-top` aç; Çift Dosyalar'a da ekle ya da damgayı tüm ekranlardan kaldır. Dosyalar: `ui/app.js:426-447`, Çift Dosyalar tarama dönüşü (`app.js:2700` çevresi). İlgili: E11.

**P13-G11 · Fayda: Düşük · Efor: S** — Klasör karosu/satırında "içinde N seçili" noktası; özet çubuğuna "bu klasörün dışında N" metni. Dosyalar: `ui/diskmap.js:220-238`. İlgili: E12.

**P13-G12 · Fayda: Düşük · Efor: S** — Yoklamayı `document.visibilityState === 'hidden'` iken ve Genel Bakış/Sistem İzleme dışında durdur, `visibilitychange`'de sürdür (P08-G ile aynı). Dosya: `ui/app.js:1545-1601`. İlgili: E13.

**P13-G13 · Fayda: Düşük · Efor: S** — Reduce'ta ilerleme: statik halka yerine "Taranıyor…" + üç noktalı metin ve en az 350 ms gösterim. `ui/app.js:183-207`, `ui/index.html:569-571`. İlgili: E14.

**P13-G14 · Fayda: Düşük · Efor: S** — Tema geçişini `body`, `aside` ve kart yüzeyleriyle sınırla (`*` yerine), ya da hiç geçiş verme. `ui/index.html:361-373`. İlgili: E15.

**P13-G15 · Fayda: Düşük · Efor: S** — İpucuna `role="tooltip"` + 120 ms gecikme/fade; odaktaki karo için aynı metni göster, fare ipucunu klavye gezintisinde gizle. `ui/diskmap.js:240-259,850-867`. İlgili: E16.

## 5. İyi çalışanlar

- **Ekran geçişi sağlam:** 50 ms çıkış + 200 ms giriş, son hedef kazanır, A→B→A ve giriş-sürerken tıklama durumları takılmıyor, hareketi azaltta tek karede takas (`t1_result.json`; `ui/app.js:1254-1328`).
- **Sonuç yanıtı iyi tasarlanmış:** mint süpürme + 520 ms sayaç, düğme genişliği kilitli ve rakamlar eşit genişlikte (4 basamak = 34,33 px, aynı birimli 5 örnek etiket 107,44 px; ilk ölçümdeki ±14 px "oynama" `btnFillSweep`'in `scale(1,04)` dönüşümüydü, yerleşim değişmiyor); tutuş 2,4 sn ve bant ayrı süreyle kapanıyor (`t4_clean.cjs`, `t4c_tnum.cjs`; `ui/app.js:660-703`).
- **Hareketi azalt çift kilidi gerçekten kapatıyor:** B ve C modunda 7 akışta süresi > 1 ms olan sıfır animasyon/geçiş/WAAPI; boşta sonsuz animasyon yok; JS sayaç ve rozet sınıfları da atlanıyor (`t5_result.json`).
- **Çift tetikleme koruması:** 3 hızlı tıklama tüm tarama düğmelerinde 1 komut, onay düğmesinde 1 temizlik komutu; 109 düğmede ölü öğe yok, ilk geri bildirim ≤ 3 ms (`t9_result.json`, `t9b_double.cjs`).
- **Onay penceresi davranışı güvenli:** ilk odak "Vazgeç", Tab tuzağı, Esc, arka plan tıklaması, kapanışta tetikleyiciye odak, Enter = Vazgeç (temizlik çağrısı 0), kırmızı tona 150 ms geçiş (`t7_log.txt`).
- **Disk Haritası seçimi hızlı ve keşfedilebilir:** tek tık geri bildirimi 1 kare, Ctrl+A/Meta+A 46 ms, Shift aralığı, roving tabindex, kesikli 3,5 px odak halkası, karo ile satır arası çapraz vurgu (`t6_diskmap.cjs`).
- **Performans yeterli:** yerel yükleme 35 ms DCL, 400 gruplu liste 100'lük sayfalarla 937 düğümde tutuluyor, kaydırma 16,7 ms (`t10_perf.cjs`).

## 6. Doğrulanmadı / ölçülemedi

- Gerçek Tauri/WKWebView penceresi (ekran kaydı izni yok): tüm süre ve kare ölçümleri Chromium'da; ProMotion 120 Hz, WebKit'in `backdrop-filter`/`transition: all` maliyeti ve tema geçişinin (E15) Disk Haritası'ndaki yükü ölçülemedi.
- VoiceOver duyuruları (bant `role="status"`, odak düşmesi etkisi), kaydırma kilidinin WKWebView'deki davranışı.
- Uygulamalar ekranı: kaldırma, kalıntı penceresi ve `motionClean` kart uçuşu / "Taşındı ✓" satır uçuşu (taslak taklit etmiyor; `scan_apps` benzeri komutlar hata yoluna düşüyor); Başlangıç taraması ve anahtar sınaması kendi sarmalayıcımla (`t8_micro.cjs`) yapıldı, gerçek `launchctl` yok.
- 800×600 (compact) boyutunda hareket/durum davranışı ve koyu temada ekran geçişi/modal/Disk Haritası hareketi (koyu yalnız düğme durum şeridinde görüldü: `t2b_sheet.png`).
- Temizlik sonucu tutulurken (2,4 sn) yeniden tarama + yeniden temizleme çakışması: betik (`t4d_overlap.cjs`) hazır ama önizleme sunucusu (8766) oturum sıfırlandıktan sonra kapalıydı ve kurala göre sunucu başlatmadım; kod okumasında `buttonResult` zamanlayıcıyı temizliyor (`app.js:688`) ama bu ölçülmedi.
- Sistem İzleme "Yenile"ye 3 hızlı tıklama 2 `get_system_info` çağrısı üretti (yeniden-giriş koruması yarım, salt okunur, zararsız): tek koşu, tekrarlanmadı.
- Yoklamanın Rust tarafı maliyeti (CPU örneklemesi) ve pencere gizliyken WKWebView'in `setInterval`'ı kısıp kısmadığı (E13 yalnız JS çağrılarını sayar).
- Playwright'ın `page.click` gecikmesi (≈ 70 ms) ölçümlerden çıkarıldı (zaman çizelgeleri sayfa içi olaylara dayanır); gerçek fare/dokunma gecikmesi ölçülmedi.

## 7. En önemli 3 şey

1. **P13-E1 (Yüksek):** Disk Haritası'nda kısmi başarıda hata mesajı görünmez bölüme basılıyor, yanlış çip sallanıyor, düğme mint "başarı" gösteriyor (`diskmap.js:681`, `app.js:936-948`; önceki turda da bulunmuştu, bu tur ölçümle doğrulandı, hâlâ açık).
2. **P13-E2 + E3 (Orta):** Tarama ilerlemesi gerçek değil (zamanlayıcı aşamaları, 1,2 sn yapay taban hata yolunda bile, iptal yok) ve her akışta odak gövdeye düşüyor; "ne oluyor" ve "nerede kaldım" sorularının ikisi de cevapsız.
3. **P13-E4 + E5 + E6 (Orta):** Mikro etkileşim dili tutarsız: ön seçili yıkıcı CTA'da sonsuz nabız (Fotoğraflar'da ölü kod), ana tarama düğmelerinde üç hover modeli ve snap çıkış, Başlangıç anahtarının kayma animasyonu hiç oynamıyor. Üçü de küçük CSS/JS düzeltmeleriyle (G4–G6) kapanır.
