# Kaan — Eksiklik ve Geliştirme Raporu

## 1. Persona ve yöntem

Kaan, 29 yaşında backend/iOS geliştirici: Xcode, Homebrew, Docker, çok sayıda `node_modules` ve simülatör.
Hedefi geliştirme artıklarını görmek, tam yolla denetlemek ve güvenle silmek; ayrıca komut satırından kullanmak ve kural eklemek.
Yöntem: `AGENTS.md` (güvenlik kuralları, handoff), `docs/feature-map.md`; sonra her görev için arayüz öğesi → `ui/app.js`/`ui/diskmap.js` işleyicisi → `invoke` → Rust komutu → tarayıcı/temizlik çekirdeği zinciri.
İzlenen dosyalar: `ui/index.html`, `ui/app.js`, `ui/diskmap.js`, `ui/diskmap-logic.js`, `src/scanner/{mod,roots,disk_map,selected}.rs`, `src/tauri_commands/{quick,disk_map,prefs,folders,system}.rs`, `src/cleanup.rs`, `src/eraser.rs`, `src/persistence.rs`, `src/main.rs`, `Cargo.toml`, `Info.plist`, `tauri.conf.json`, `README.md`.
Salt okunur çalışıldı (yalnız okuma ve `grep`); uygulama açılmadı, hiçbir komut/tarama çalıştırılmadı. Görsel ve çalışma zamanı iddiaları kod/DOM okumasından çıkarıldı; gerçek pencerede görülmedi (bkz. bölüm 6).

## 2. Görev tablosu

| # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun |
|---|---|---|---|---|
| 1 | Xcode DerivedData, Archives, iOS DeviceSupport, simülatör verileri | 🟡 Kısmi | `index.html:1139-1143` → `app.js:2180` (`start_quick_scan`) → `quick.rs:186-195` → `scanner/mod.rs:140` → `roots.rs:112-130`: yalnız 5 kök (Caches, Logs, DerivedData, `iOS DeviceSupport`, `CoreSimulator/Caches`). Archives, `CoreSimulator/Devices`, watchOS/tvOS DeviceSupport kök değil (`grep` boş). Temizlik: `app.js:2197-2217` → `quick.rs:307-415` → dosya başına taşıma `cleanup.rs:191-202`. | DerivedData ve DeviceSupport temizlenir ama tek "Geliştirme Artıkları" toplamı olarak; Archives ve simülatör cihaz verisi hiç görünmez, yalnız Disk Haritası'nda UUID adlı klasörler olarak. `.app` paketleri ve son 7 günün dosyaları atlanır. |
| 2 | Homebrew, npm/yarn/pnpm, pip, cargo, gradle önbellekleri | 🟡 Kısmi | `roots.rs:65` `~/Library/Caches` kökü Homebrew, Yarn, pip ve pnpm üst veri önbelleğini adlandırmadan "Sistem Önbellekleri"ne katar. `~/.npm`, `~/.cargo`, `~/.gradle`, `~/.cache`, `~/Library/pnpm/store` hiçbir kökte yok. Elle yol: Disk Haritası `index.html:1324-1335` + `scanner/disk_map.rs:622-624` (noktalı üst klasör kilitli, içi seçilebilir). | Hangi aracın ne kadar tuttuğunu göremez; npm/cargo/gradle için ev klasörünü haritalayıp elle içine inmesi gerekir. |
| 3 | Docker disk imajı / kullanılmayan imajlar için yönlendirme | ❌ Yok | `grep -ri docker` (src, ui, docs, README, AGENTS, tests, tools) boş. Disk Haritası `.raw` uzantısını "Görsel" sayar (`scanner/disk_map.rs:519`); seyrek dosyada seçim özeti `allocated` (`diskmap-logic.js:144`), rapor `logical` (`commands/disk_map.rs:480`). | Hiçbir yönlendirme yok; `Docker.raw` Disk Haritası'nda "Görsel" görünür, silinirse tüm imaj/kapsayıcı/birim kaybına dair uyarı çıkmaz. |
| 4 | Eski `node_modules`/`target`/`build` dizinlerini toplu bulmak | 🟡 Kısmi | `index.html:1324-1335` (Ev, İndirilenler, … "Klasör Seç") → `commands/disk_map.rs:316-373` tüm ağaç → `diskmap.js:325-345` liste. Seçim klasörler arası kalıcı (`diskmap.js:571-575` sıfırlamaz) → `trash_disk_map_items` (`commands/disk_map.rs:407-499`; klasör `cleanup.rs:107-146`). Ad/yaş süzgeci yok; `modifiedUnixSeconds` DTO'da (`commands/disk_map.rs:52,309`) ama `diskmap.js` hiç kullanmıyor. | Bulmak için proje proje elle inmesi gerekir; "eski mi" bilgisi görünmez. Çoklu seçim + tek onay çalışır. |
| 5 | Gizli (nokta) klasörleri taratmak; atlamanın kasıtlı olup olmadığını anlamak | 🟡 Kısmi | Hızlı/Derin tarama noktalı üst klasörü hiç taramaz (kök yok). Kişisel köklerde `.` ile başlayanlar atlanır (`scanner/mod.rs:223-227`, yorum kasıtlı) ama arayüz söylemez (`index.html:939-941`); yalnız `docs/feature-map.md:38`. Disk Haritası ev klasöründe noktalıları gösterir; üst düzey noktalı klasörün yalnız kendisi korunur (`scanner/disk_map.rs:622-624`) ve mesaj "seçilemez, hiçbir biçimde silinmez" (`diskmap.js:29,291`). | Atlamanın kasıtlı olduğunu yalnız kaynak okuyarak anlar; kilit mesajı `.npm`/`.gradle` içeriğinin de silinemeyeceğini düşündürür. |
| 6 | Temizlenecek yolların tam listesini tam yolla görmek/kopyalamak; kuralları denetlemek | ❌ Yok | `quick.rs:263-281` yol listesi yalnız İndirilenler/Büyük Dosyalar; Önbellek/Günlük/Geliştirme yalnız toplam (`app.js:1924-1955`). Onay yalnız kategori başlığı (`app.js:2201-2209`, `1776-1784`). Kopyala düğmesi yok (`grep clipboard` boş); onay penceresi `select-none` (`index.html:2670`). Kurallar `roots.rs`'te sabit; arayüzde tam kök yolu/yaş eşiği yok. | Neyin silineceğini yol yol göremez, kopyalayamaz; kuralı denetlemek için kodu okumak zorunda. Yalnız Disk Haritası seçimi için kısmi liste var (E13). |
| 7 | Kalıcı silmenin onay uyarıları ve ön denetim reddi ("hiçbir şey silinmedi") | ⚠️ Riskli | Onay penceresi sağlam: kırmızı pencere, geri alınamaz bandı, SSD notu, odak Vazgeç'te (`app.js:1138-1210`, `967-968`). Ret nedeni kaybolur: `eraser.rs:56-77,167-171` → `commands/disk_map.rs:485` → `diskmap.js:680-683` `showToast` → bant ilk `button`'ın bölümüne eklenir (`app.js:936-940,757-761,795`); o düğme gizli `data-scan-idle` içinde (`index.html:1324`, CSS `[hidden]` `index.html:573`). | "hiçbir şey silinmedi" nedenini göremez; kısmi başarısızlıkta yalnız yeşil başarı bandı görür, hepsi reddedilirse "0 öğe … serbest" metni çıkar (E1). |
| 8 | Komut satırı/otomasyon (CLI, AppleScript, Kısayollar) | ❌ Yok | `main.rs:36-37` argüman okumaz; `Cargo.toml`'da `[lib]` yok (motor bin içinde `mod` olarak; `eraser.rs` başlığı: yardımcı `#[path]` ile derler); `Info.plist` ve `tauri.conf.json`'da betik sözlüğü, URL şeması, eklenti yok. | Başsız kullanamaz; betikte "önbellekleri ölç" ya da CI'da temizlik yazamaz. |
| 9 | Bir yolu/kategoriyi "asla silme" listesine eklemek | ❌ Yok | `persistence.rs:23-39` `Preferences`'ta yol dışlama alanı yok; yalnız sabit korumalar (`scanner/disk_map.rs:585-592`, `roots.rs:50-55`). `protected_cookie_domains` (`persistence.rs:37`) ne Ayarlar'da düzenlenir ne tarayıcı kodunda kullanılır. | Bir klasörü kalıcı korumaya alamaz; tek çare her seferinde seçmemek. |
| 10 | Açık kaynak katkıcısı olarak yeni temizlik kuralı; kuralların yapılandırmadan yönetimi | ❌ Yok | `roots.rs:5-25` `RootKind` enum + `components()` `const fn` + `user_roots() -> [ScanRoot; 5]` (`:112`); `FileCandidate.root: RootKind` yeniden doğrulamada kullanılır (`mod.rs:57,318-320,360-369`); test bağı `tests/ui.rs:1002`; README/docs'ta katkı rehberi yok. | Özel yol için Rust enum + testler + arayüz metni gerekir; yapılandırma dosyası yok. |

Durum sayımı: ✅ 0 · 🟡 4 · ❌ 5 · ⚠️ 1.

Kaan için çalışanlar (kayıt için): DerivedData ve iOS DeviceSupport Hızlı Temizlik'te temizlenir (`roots.rs:67-73`, `tests/parity_development.rs:44`); Disk Haritası'nda klasörler arası çoklu seçim, tek onay ve Çöp'e klasör taşıma çalışır (`cleanup.rs:107-146`); onay penceresi odağı Vazgeç'e verir ve kalıcı biçimde kırmızıya döner (`app.js:1161-1176,1205`).

## 3. Eksiklikler (önem sırasıyla)

**P04-E1 · Yüksek · Disk Haritası temizliğinde ret/hata nedeni görünmez bölüme basılıyor.**
- Bulgu: Temizlik sonrası `report.issues` varsa yalnız `issues[0]` ile `showToast(..., 'error')` çağrılır. `showToast` bandı etkin bölmenin ilk `button`'ına kenetler; Disk Haritası bölmesindeki ilk düğme kapsam çipidir, `[data-scan-idle]` içinde ve sonuç görünürken `hidden`. Band en yakın `section`'a eklendiği için gizli bölüme gider. Hemen ardından `showResultMotion(button, movedCount>0, ...)` çalışır: kısmi başarıda yeşil "N öğe … serbest", tam başarısızlıkta kırmızı ama sebepsiz "0 öğe … 0 B serbest". Güvenli silme notu "nedeni sonuçta gösterilir" der; söz tutulmuyor.
- Kanıt: `diskmap.js:680-683`; `app.js:936-940,757-761,795,186-188`; `index.html:1317,1324,573`; `app.js:968`. DOM/CSS okumasıyla kesin, gerçek pencerede görülmedi.
- Etiket: Kapsam içi.

**P04-E2 · Yüksek · Önbellek/Günlük/Geliştirme için yol listesi, kopyalama ve kural özeti yok.**
- Bulgu: Tarama yalnız kategori toplamı döner; ayrıntı satırları yalnız İndirilenler/Büyük Dosyalar için. Onay penceresi "Seçili N kategori temizlenecek" + başlık gösterir; adet, bayt, yol yok. Kopyala/dışa aktar yok. "Ne taranır" kartları tam kök yolunu, yaş eşiğini (varsayılan 7 gün) ve atlananları (sembolik bağ, başka disk, `.app` paketi) söylemez.
- Kanıt: `quick.rs:240-260,263-281`; `app.js:2201-2209,1776-1784`; `index.html:1128-1144,2670`; `persistence.rs:45`; `scanner/mod.rs:236,249-255`.
- Etiket: Kapsam içi.

**P04-E3 · Yüksek · Geliştirici kapsamı dar.**
- Bulgu: Hızlı/Derin taramaya girenler yalnız 5 kök. Girmeyenler: Xcode Archives, `CoreSimulator/Devices`, watchOS/tvOS/visionOS DeviceSupport, `~/.npm`, `~/.cargo`, `~/.gradle`, `~/.cache`, pnpm deposu, `/Library/Developer/CoreSimulator` çalışma zamanı imajları (yardımcı yalnız `/Library/Caches` ve `/Library/Logs`, `AGENTS.md`). Kart metni "Xcode DerivedData, simülatör ve derleme önbellekleri" olup DeviceSupport'u anmaz.
- Kanıt: `roots.rs:5-25,63-88,112-130`; `index.html:1142`; `grep` (Archives, CoreSimulator/Devices, watchOS) kaynakta boş.
- Etiket: PLANLI (alt proje 4: temizlik kapsamı) olabilir; planda geliştirici kökleri açıkça adlanmıyor, yine de listelendi. Sistem düzeyi kökler için AGENTS kuralını değiştirmeyi gerektirir.

**P04-E4 · Yüksek · Docker için tespit/yönlendirme yok; araç yönetimli depolar uyarısız silinebilir.**
- Bulgu: Kaynakta "docker" geçmez. Disk Haritası `Docker.raw` gibi `.raw` dosyayı "Görsel" türü ve görsel simgesiyle gösterir. Bu dosyayı (ya da `CoreSimulator`, `.rustup/toolchains`) seçince onay penceresi genel kalır ("Klasörler tüm içerikleriyle birlikte temizlenir"); korunanlar yalnız anahtar zinciri, `.ssh`, `.gnupg`, `.Trash`, iCloud, MacCare klasörü ile `Library` kökü ve noktalı üst düzey girdilerin kendisidir. Seyrek dosyada seçim "allocated", sonuç raporu ve istatistik "logical" bayt sayar.
- Kanıt: `scanner/disk_map.rs:519,585-592,610,624`; `diskmap.js:653`; `diskmap-logic.js:144`; `commands/disk_map.rs:480`.
- Etiket: Kapsam içi.

**P04-E5 · Yüksek · Proje artıklarını bulma yolu yok (ad/yaş keşfi).**
- Bulgu: Disk Haritası klasör bazlıdır: `node_modules`/`target`/`build` ancak proje proje inilerek bulunur. "Büyük Dosyalar" sekmesi ilk 50 dosyadır, klasör değildir. Yaş verisi DTO'da var ama satır ve ipucu göstermez. Listede 60 çocuk sonrası "Tüm öğeleri göster" gerekir. Başka birimdeki (harici SSD) proje klasörü yalnız analizdir (AGENTS kuralı).
- Kanıt: `commands/disk_map.rs:32,52,309,358,428-433`; `diskmap.js:14,240-258,281-307`.
- Etiket: Kapsam içi.

**P04-E6 · Yüksek · "Asla silme" (dışlama) listesi yok.**
- Bulgu: Kullanıcı tanımlı yol koruması yok. Hızlı Temizlik'te granülerlik kategoridir; belirli bir alt klasörü (ör. `~/Library/Caches/JetBrains`) dışarıda tutmanın yolu yok. Tek "koruma listesi" tercihi `protected_cookie_domains`: Ayarlar'da düzenleyici yok ve tarayıcı kodu kullanmıyor; çerez uyarısı bu yüzden "uygulanamaz" der.
- Kanıt: `persistence.rs:23-39`; `scanner/mod.rs:239-246` (yalnız sabit `excluded_dirs`); `app.js:1895-1897,2444,2446,4555`.
- Etiket: Kapsam içi.

**P04-E7 · Yüksek · Özel kural/yapılandırma ve katkı rehberi yok.**
- Bulgu: Kök listesi derleme zamanı sabiti. Yeni kök = `RootKind` varyantı + `category()` + `components()` + `label()` + dizi boyutu + `tests/ui.rs:1002` + `app.js`/`index.html` metni (+ gerekirse Tailwind yeniden derleme). Veri güdümlü kural dosyası yok; `README.md`/`docs/` içinde "yeni kök ekleme" bölümü yok.
- Kanıt: `roots.rs:63-88,112`; `mod.rs:318-320,360-369`; `grep` (CONTRIBUTING, "yeni kural") boş.
- Etiket: Kapsam içi.

**P04-E8 · Yüksek · CLI, AppleScript, Kısayollar yok; motor kütüphane değil.**
- Bulgu: `main()` yalnız Tauri başlatır; `Cargo.toml`'da `[lib]` yok, çekirdek bin içinde `mod` ve test/yardımcıya `#[path]` ile paylaşılıyor; `Info.plist`'te `OSAScriptingDefinition`/`NSAppleScriptEnabled`/`CFBundleURLTypes` yok; `tauri.conf.json`'da derin bağlantı yok. Komşu: `docs/feature-map.md` zamanlanmış/otomatik işlemi kapsam dışı yazar, oysa alt proje 2 planlı.
- Kanıt: `main.rs:36-37`; `Cargo.toml`; `Info.plist`; `docs/feature-map.md:84-86`; `grep` (AppleScript, App Intent, clap, env::args) boş.
- Etiket: PLANLI (alt proje 2) yalnız zamanlama/menü çubuğu/bildirim; CLI/AppleScript/Kısayollar planda yok (Kapsam içi). Temizlik komutu onay penceresini atlayacağı için AGENTS kuralını değiştirmeyi gerektirir.

**P04-E9 · Orta · Kilit mesajı ve ayar etiketi noktalı klasörlerde yanıltıcı.**
- Bulgu: Üst düzey noktalı girdinin yalnız kendisi korunur, içeriği seçilebilir (kodda "gizli önbellekler klasik alan canavarı"). Satırdaki ipucu "hiçbir biçimde silinmez", tıklanınca mesaj "seçilemez, hiçbir biçimde silinmez"; içeri girip alt klasörü seçmeyi söylemez. Ayarlar "Gizli dosyaları yok say" yalnız Çift Dosyalar'da uygulanır. Disk Haritası "Ne yapmaz" metni `.ssh`/`.gnupg`'yi saymaz.
- Kanıt: `scanner/disk_map.rs:622-624`; `diskmap.js:29,291`; `index.html:1360,2597`; `folders.rs:185`.
- Etiket: Kapsam içi.

**P04-E10 · Orta · Ayarlar'daki "Büyük dosya eşiği (MB)" etkisiz.**
- Bulgu: `clutter_minimum_bytes`/`clutter_minimum_age_days` kaydedilir ama hiçbir tarayıcı okumaz; Derin Analiz sabit 500 MiB ve 30 gün kullanır. Kullanıcı eşiği değiştirdiğini sanır.
- Kanıt: `grep` yalnız `prefs.rs`'te; `quick.rs:20-21,208-215`; `index.html:2604-2607`.
- Etiket: Kapsam içi.

**P04-E11 · Orta · Hızlı taramanın `issues` listesi arayüzde yok.**
- Bulgu: Kök açılamazsa (ör. `~/Library/Developer` sembolik bağ) `issues`'a yazılır ama sonuç çizimi `scan.issues` okumaz. DerivedData'sını harici diske taşıyıp sembolik bağla bağlayan geliştirici "Temizlenecek öğe yok" görür, nedeni görmez.
- Kanıt: `scanner/mod.rs:182-189,333-335`; `app.js:1924-1955,1688-1726`.
- Etiket: Kapsam içi.

**P04-E12 · Orta · Dosya düzeyi aday modeli geliştirici dizinlerinde zayıf.**
- Bulgu: Her dosya ayrı `~/.Trash/maccare-<pid>-<n>-<ad>` olarak düz taşınır: klasör yapısı kaybolur; "Öğeler Çöp Sepeti'nden geri alınabilir" yüzbinlerce dosyada pratik değildir. Boş klasör iskeleti kalır: `remove_dir` yalnız `eraser.rs:263` klasör silmesinde var, Hızlı Temizlik yalnız dosya adaylarını taşır/siler. `.app` paketleri aday olmaz: `DerivedData/Build/Products/*.app` yerinde kalır, beklenenden az alan boşalır. Yaş süzgeci dosya bazlıdır: aynı derlemenin eski dosyaları gider, yenileri kalır. İlerleme/iptal yok.
- Kanıt: `cleanup.rs:191-202`; `app.js:966`; `scanner/mod.rs:249-255,280-285`; `quick.rs:178-183,379-396`.
- Etiket: Kapsam içi.

**P04-E13 · Orta · Onay penceresi yol satırları kesilir, kopyalanamaz.**
- Bulgu: Ayrıntı satırları `truncate` (tek satır, `title` yok) ve pencere `select-none`; `max-w-lg`. Uzun yolun sonu (klasör adı) elips olur. Disk Haritası yalnız ilk 20 öğeyi listeler.
- Kanıt: `app.js:1195`; `index.html:2670,2695`; `diskmap.js:655-656`.
- Etiket: Kapsam içi.

**P04-E14 · Orta · Güvenli silme ret nedeni teknik, çıkış yolu önerilmiyor.**
- Bulgu: Ön denetim bir sabit bağlantılı (`nlink > 1`) ya da seyrek/sıkıştırılmış dosyada tüm klasörü reddeder; ileti "<yol>: <neden>; hiçbir şey silinmedi", Disk Haritası başa "<seçim>: " ekler ve yol tekrarlanır. "Kalıcı sil ile dene" yönlendirmesi yok. Güvenli silme her dosyada `F_FULLFSYNC` yapar: süre uyarısı yok; derleme artıkları için güvenli silmenin anlamsızlığı söylenmez.
- Kanıt: `eraser.rs:142,153,167-171,285,338`; `commands/disk_map.rs:485`.
- Etiket: Kapsam içi.

**P04-E15 · Orta · "Serbest" dili ve istatistik Çöp modunda yanıltıcı.**
- Bulgu: Çöp'e taşıma alan açmaz; Disk Haritası "· X serbest" der. İstatistikler her biçimin (Çöp dahil) `logical_bytes`'ını "kazanılan alan"a ekler. Raporlanan bayt `logical`, ekrandaki seçim `allocated` (E4).
- Kanıt: `diskmap.js:683`; `persistence.rs:267-275,308-312`.
- Etiket: Kapsam içi.

**P04-E16 · Orta · Geliştirme kartı metinleri eksik/çelişkili.**
- Bulgu: Kart "İsteğe Bağlı Seçim" yazar ama dolu kategori varsayılan işaretlidir; Genel Bakış'ta `preselect: true`. Gömülü metin "Gradle, Cargo" der (çalışma zamanında üzerine yazılır, kaynak yanıltıcı). DeviceSupport silmenin sonucu (cihaz bağlanınca sembollerin yeniden kopyalanması) anlatılmaz. Yaş eşiği Hızlı Temizlik ekranında görünmez.
- Kanıt: `index.html:1224,1239`; `app.js:1937,1950,1661`.
- Etiket: Kapsam içi.

**P04-E17 · Düşük · Başka birimdeki proje klasörleri yalnız analiz.**
- Bulgu: Harici SSD'deki proje klasörü Disk Haritası'nda yalnız analizdir; AGENTS kuralıyla uyumlu, ama geliştirici bunu ancak seçim denediğinde öğrenir.
- Kanıt: `commands/disk_map.rs:358,428-433`; `diskmap.js:26`.
- Etiket: Kapsam içi (AGENTS: birim başına adaptör yok).

## 4. Geliştirme önerileri

**P04-G1 · Disk Haritası hata görünürlüğü**
- Fayda: Yüksek · Efor: S
- Ne: `showToast` çıpasını görünür öğeye al (ör. `dmStickyBar`) ya da gizli atalı öğeleri çıpa olarak atla; `issues`'ın tamamını açılır "Sorunlar (N)" listesinde ver (kopyalanabilir); başarı bandına "N öğe reddedildi" ekle.
- Dokunulacak dosyalar: `ui/app.js` (`showToast`), `ui/diskmap.js`, `tests/ui_contract.rs`.
- Güvenlik kuralı notu: yok.
- İlgili: E1, E14.

**P04-G2 · "Neler gidecek" listesi + kural özeti**
- Fayda: Yüksek · Efor: M
- Ne: Hızlı/Genel Bakış sonucunda kök/alt klasör bazlı gruplu liste (ad, boyut, dosya sayısı, en eski/en yeni yaş), "Yolları kopyala" (`navigator.clipboard.writeText`), "Finder'da göster", onay penceresinde adet+bayt, "Ne taranır" kartında tam kök yolu + yaş eşiği + atlananlar, `issues` bandı.
- Dokunulacak dosyalar: `src/tauri_commands/quick.rs` (DTO `groups`), `src/scanner/mod.rs`, `ui/app.js`, `ui/index.html`.
- Güvenlik kuralı notu: salt okunur listeleme; AGENTS ("Show every leftover" ruhuyla) ile uyumlu.
- İlgili: E2, E11, E16.

**P04-G3 · Geliştirici kökleri (isteğe bağlı, Derin Analiz gibi)**
- Fayda: Yüksek · Efor: M
- Ne: Sabit alt yol listesi: Xcode Archives (varsayılan seçili değil, dSYM uyarısı), watchOS/tvOS/visionOS DeviceSupport, `CoreSimulator/Devices` ("`xcrun simctl` önerilir" notu), `~/.npm/_cacache`, `~/.gradle/caches`, `~/.cargo/registry`+`git` (`bin` hariç), `~/.cache`, `~/Library/pnpm/store`; araç adıyla gruplu.
- Dokunulacak dosyalar: `roots.rs`, `scanner/mod.rs`, `quick.rs`, `app.js`, `index.html`, testler.
- Güvenlik kuralı notu: yetenek-göreli (`open_components`) ve ev altı kalır; noktalı bileşen yalnız kişisel köklerde atlandığı için sorun çıkmaz. `/Library/Developer/CoreSimulator` için yardımcı sabit kökleri genişletmek AGENTS kuralını değiştirmeyi gerektirir.
- İlgili: E3, E16.

**P04-G4 · Disk Haritası "Geliştirici artıkları" sekmesi**
- Fayda: Yüksek · Efor: M
- Ne: Mevcut bellek içi ağaçta ad kalıplarıyla (`node_modules`, `target`+`Cargo.toml` kardeşi, `build`/`dist`+`package.json`/Gradle, `Pods`, `.build`, `venv`/`.venv`, `.next`) klasörleri bulup boyut + son değişiklik yaşıyla listele; "30 günden eski" süzgeci; seçim ve onay mevcut hattan. Yeni tarama gerekmez.
- Dokunulacak dosyalar: `ui/diskmap.js`, `ui/diskmap-logic.js` (+`tests/js`), `ui/index.html`.
- Güvenlik kuralı notu: yeni silme yolu yok.
- İlgili: E5.

**P04-G5 · Onay penceresinde okunur yol**
- Fayda: Orta · Efor: S
- Ne: Ayrıntı satırlarını sar ya da `title` ekle, ayrıntı kutusunda `select-none` kaldır, "Yolları kopyala" düğmesi; Disk Haritası satırında yaş + "Yolu kopyala".
- Dokunulacak dosyalar: `ui/app.js`, `ui/index.html`, `ui/diskmap.js`.
- Güvenlik kuralı notu: yok.
- İlgili: E5, E13, E2.

**P04-G6 · Araç yönetimli depolar için bilgi ve uyarı**
- Fayda: Yüksek · Efor: S/M
- Ne: `.raw`/`.qcow2`/`.vmdk` için "Sanal disk" türü; `Containers/com.docker.docker`, `.docker`, `CoreSimulator`, `.rustup/toolchains` seçilince araca özel uyarı + kopyalanabilir komut metni (`docker system prune`, `xcrun simctl delete unavailable`, `brew cleanup -s`, `npm cache clean --force`, `pnpm store prune`); Hızlı Temizlik'te "Geliştirici ipuçları" kartı.
- Dokunulacak dosyalar: `src/scanner/disk_map.rs` (`DiskKind`), `ui/diskmap.js`, `ui/app.js`, `ui/index.html`.
- Güvenlik kuralı notu: yalnız metin gösterilir; komut çalıştırma eklenirse AGENTS ("yardımcı kabuk çalıştırmaz", yetkili kapı) kuralını değiştirmeyi gerektirir.
- İlgili: E4.

**P04-G7 · Dışlama listesi**
- Fayda: Yüksek · Efor: M
- Ne: `Preferences.excluded_paths` (ev göreli), Ayarlar'da "Klasör seç + liste + kaldır", Disk Haritası satırında "Asla silme"; Hızlı/Derin/Disk Haritası/Çift Dosyalar/Fotoğraflar'da atlanır; Disk Haritası'nda kimlik (dev/ino) ile korunur ve "Hariç tutuldu" rozeti.
- Dokunulacak dosyalar: `persistence.rs`, `tauri_commands/prefs.rs`, `scanner/mod.rs`, `tauri_commands/disk_map.rs` (`Scope`), `ui/app.js`, `ui/index.html`, testler.
- Güvenlik kuralı notu: yalnız ek koruma; `~/Library/Application Support/MacCare` altında kalır; AGENTS ile çelişmez.
- İlgili: E6.

**P04-G8 · Kural yapılandırması ve katkı rehberi**
- Fayda: Orta · Efor: S (belge) + L (veri güdümlü kural)
- Ne: Önce salt okunur "Kurallar" paneli ve `docs/` altında "Yeni kök ekleme" adımları; sonra `rules.toml` (ad, ev göreli yol, kategori, asgari yaş, hariç alt yollar) ve `RootKind` yerine veri güdümlü kök tanımı (aday kökün bileşenlerini taşımalı).
- Dokunulacak dosyalar: `roots.rs`, `scanner/mod.rs`, `persistence.rs`, `quick.rs`, `docs/`.
- Güvenlik kuralı notu: kullanıcı yolu ev göreli, `..` yok, korunan ağaç ve `com.apple*` reddi, varsayılan seçili değil, ilk taramada her kural gösterilir; AGENTS ile uyumlu. Aynı kullanıcı süreci dosyaya yazabileceğinden kural listesi her taramada ekranda gösterilmeli.
- İlgili: E7, E3.

**P04-G9 · Başsız kullanım**
- Fayda: Orta · Efor: L
- Ne: Önce salt okunur: motoru kütüphaneye çıkar, `maccare-cli scan --json` / `size`; AppleScript sözlüğü (`scan`, `measure`) ve App Intents yalnız ölçüm. Temizlik için "plan dosyası üret → uygulamada onayla" akışı.
- Dokunulacak dosyalar: `Cargo.toml`, `src/main.rs`, yeni `src/lib.rs`, `Info.plist`, `tauri_commands/*` içindeki `_at` iç işlevleri.
- Güvenlik kuralı notu: onaysız `clean --yes` AGENTS "ayrı onay + her işlemde biçim seçimi" kuralını değiştirmeyi gerektirir. Alt proje 2 altyapısıyla paylaşılabilir.
- İlgili: E8.

**P04-G10 · Ayar ve kilit metni dürüstlüğü**
- Fayda: Orta · Efor: S
- Ne: Kilit ipucu "Klasörün kendisi korunur; içindekiler seçilebilir"; "Gizli dosyaları yok say" → "Çift Dosyalar'da gizli dosyaları yok say"; etkisiz "Büyük dosya eşiği"ni Derin Analiz'e bağla ya da kaldır; kişisel köklerde noktalıların atlandığını Derin Analiz altında yaz.
- Dokunulacak dosyalar: `ui/diskmap.js`, `ui/index.html`, `quick.rs`.
- Güvenlik kuralı notu: yok.
- İlgili: E9, E10.

**P04-G11 · Klasör düzeyinde taşıma ve ilerleme**
- Fayda: Orta · Efor: L
- Ne: Geliştirme/Önbellek kökleri için alt proje klasörünü tek `rename` ile taşı (yapı korunur), ilerleme + iptal, isteğe bağlı boş klasör iskeleti temizliği.
- Dokunulacak dosyalar: `scanner/mod.rs`, `cleanup.rs` (`move_directory`), `quick.rs`, `app.js`.
- Güvenlik kuralı notu: boş klasör silme AGENTS'ta tarif edilmemiş, eklemek kuralı genişletir; yaş süzgeci anlamı değişir.
- İlgili: E12.

**P04-G12 · Çöp modunda dürüst dil**
- Fayda: Orta · Efor: S
- Ne: "Çöp Sepeti'ne taşındı; alan Çöp boşaltılınca açılır" + "Çöp'ü boşalt" bağlantısı; sonuçta `allocated` tutarlılığı; İstatistik'te "taşınan" ile "boşaltılan" ayrımı.
- Dokunulacak dosyalar: `ui/diskmap.js`, `ui/app.js`, `persistence.rs`.
- Güvenlik kuralı notu: yok.
- İlgili: E15, E4.

**P04-G13 · Güvenli silme yönlendirmesi**
- Fayda: Orta · Efor: S
- Ne: Ret iletisini sadeleştir ("<klasör>: sabit bağlantılı dosya var; hiçbir şey silinmedi"), süre uyarısı, "Kalıcı sil ile yeniden dene" kısayolu (yine ayrı onayla).
- Dokunulacak dosyalar: `ui/app.js`, `ui/diskmap.js`, `eraser.rs` (ileti).
- Güvenlik kuralı notu: kısayol onayı atlamamalı.
- İlgili: E14.

## 5. Kod/çalışma zamanı riskleri

- Araç yönetimli depolar (Docker.raw, `CoreSimulator`, `.rustup/toolchains`, `.cargo/bin` altı) Disk Haritası'nda uyarısız seçilebilir; kalıcı silmede geri dönüş yok (kullanıcı eylemi + genel onay; E4).
- Disk Haritası temizliğinde ret nedenleri görünmez; kısmi başarısızlık yalnız başarı bandıyla sunulur (E1). Yanıltıcı başarı değil, yanıltıcı eksik bilgi.
- Hızlı Temizlik'te çalışan araç denetimi yok (Xcode, Gradle daemon, JetBrains önbellekleri); "kilitli" işareti yalnız tarayıcı ekranında (`docs/feature-map.md:41`). Etkisi ölçülmedi.
- Kalıcı/güvenli silme sırasında `STATES` kilidi tutulur (`commands/disk_map.rs:418-423` yorumu): büyük `node_modules` silmesi sürerken diğer Disk Haritası komutları bekler; ilerleme/iptal yok.
- Güvenli silme dosya başına `F_FULLFSYNC`: yüzbinlerce dosyalı klasörde süre uyarısız (`eraser.rs:285,338`).
- Çöp modunda yüzbinlerce düz dosya ve kaybolan klasör yapısı (E12); `.Trash` büyük ve karışık kalır.
- Uyarı bantları 4,5 sn sonra kendiliğinden kapanır ve beklemez (`app.js:306-307,805-806`): uzun ret iletisini okumak/kopyalamak zor.

## 6. Doğrulanmadı / ölçülemedi

- Hiçbir akış gerçek pencerede çalıştırılmadı; E1 (görünmez bant) DOM/CSS okumasından çıkarım, ekranda gözlenmedi.
- Milyonlarca dosyalı proje klasöründe Disk Haritası bellek/süre davranışı (ağaç önce tüm düğümleri kurar, sonra katlar: `scanner/disk_map.rs:82-112`).
- Çöp'e `rename` ile taşınan öğelerde Finder "Geri Koy" davranışı.
- Cargo `target` ve paket yöneticisi çıktılarında sabit bağlantı oranı (Güvenli sil reddinin sıklığı).
- `CoreSimulator/Devices` altındaki cihaz klasörünü elle taşımanın `simctl`/CoreSimulatorService üzerindeki etkisi; Xcode açıkken DerivedData temizliğinin etkisi.
- TCC: `~/Library/Containers` içeriğinin Disk Haritası'nda okunabilirliği (Docker.raw görünürlüğü) ve `Docker.raw` yolunun Docker sürümüne göre değişimi.
- Tauri WKWebView'de ⌘C ve `navigator.clipboard.writeText`'ın davranışı; Tauri varsayılan menüsünde Düzen menüsü.
- Statik Tailwind çıktısının yeni sınıflar için yeniden derlenmesi gereken yerler (öneriler uygulanırken).

## 7. En önemli 3 şey

1. "Neyin silineceğini yol yol göremiyorum, kopyalayamıyorum ve kuralları kodu okumadan denetleyemiyorum; Hızlı Temizlik bana yalnız bir toplam ve üç kutu veriyor" (P04-G2, P04-G5, P04-G8; E2, E6, E7).
2. "Geliştirici kapsamı ve proje artıkları eksik: Archives, simülatör cihazları, `~/.npm`/`~/.cargo`/`~/.gradle`, Docker hiç yok; `node_modules`'u bulmak için proje proje gezmem gerekiyor ve yaşları görmüyorum" (P04-G3, P04-G4, P04-G6; E3, E4, E5).
3. "Kalıcı silmeyi seçince reddedilen şeyin nedeni (hiçbir şey silinmedi) ekranda görünmüyor, 'asla silme' listem de yok; ayrıca CLI/Kısayollar olmadan otomasyon yazamıyorum" (P04-G1, P04-G7, P04-G9; E1, E6, E8).
