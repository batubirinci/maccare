# UX Düzeltme Paketi — Spec (2026-10-15)

Durum: Taslak → plan'a hazır. Kapsam: Tauri UI'da 8 kullanıcı şikâyeti. Tüm kod referansları bu depoda bu oturumda doğrulandı; harici kaynaklar istekteki araştırma raporundan (sources listesi) alındı. Değişmez kurallar: AGENTS.md (kalıcı silme yok, tempfile+sahte backend testleri, otomatik tarama yok, Türkçe UI, id sözleşmeleri `dup*|photos*|apps*|startup*|qc*|sys*|pref*|theme*` korunur, `rtk` öneki).

---

## 1. Pencere sürükleme

**Amaç:** Overlay başlık çubuğunda (`tauri.conf.json:22-23` `titleBarStyle: "Overlay"` + `hiddenTitle`) pencere sürüklenebilsin.

**Görünür davranış:** Üst içerik şeridi ve hero kartlarının boş zemininden pencere tutulup taşınır; buton/arama/giriş alanları tıklamayı sürüklemeye dönüştirmez.

**Teknik karar:** Tauri 2'de `data-tauri-drag-region` yalnızca özniteliğin bulunduğu elementin kendisinde çalışır (çocuklar dahil değil) — bu yüzden öznitelik geniş, içeriği olmayan zemin katmanlarına konur:
- `ui/index.html:687` kenar çubuğu üst şeridi (mevcut, kalır).
- Her `view-*` pane'inin en üstüne `h-8`-`h-12` arasında içi boş bir `data-tauri-drag-region` şeridi eklenir (trafik ışıkları alanı, `index.html:798`'den itibaren pane yapısı).
- Hero `<section>` kartlarına (`index.html:800` deseni: `relative overflow-hidden`) mutlak konumlu, `inset-0` bir zemin `div[data-tauri-drag-region]` (`z-0`, `pointer-events` serbest, içerik `relative z-10` üstünde kalır) eklenir; böylece kartın boş alanları sürükler, butonlar çalışır.

**Kabul kriterleri:**
- `tests/ui_contract.rs`: her `view-*` pane'inin ilk çocuğunda ve hero section'larında `data-tauri-drag-region` özniteliği aranır (mevcut HTML parse deseniyle).
- Manuel (CUA, imzalı olmayan dev build dahil): üst şeritten ve hero boş alanından sürükleme pencereyi taşır; Coral buton, arama girişi, çip tıklamaları sürükleme tetiklemez.

**Güvenlik:** Yalnızca görünüm; erişim/veri değişikliği yok.

## 2. Çift Dosyalar 'Temizle' görünürlüğü

**Amaç:** Eylem çubuğu (`dupCleanBtn`, `ui/index.html:1596`) uzun liste sonrası görünür alanın altında kalıyor; her zaman erişilebilir olsun.

**Görünür davranış:** Tarama sonrası sol grup listesi (`dupGroupsList`, `index.html:1502`) ne kadar uzarsa uzasın, seçim özeti + "Seçilenleri Çöpe Taşı" butonu ekranın altında sabit (sticky) durur. Tarama öncesi bar gizli/etkisiz.

**Teknik karar:** Mevcut sağ kolon düzeneği (`index.html:1480` `lg:grid-cols-12`) korunur; temizle butonu + seçim sayacı, pane'in scroll kapsayıcısında `position: sticky; bottom: 0` bir alt bara taşınır (aynı buton id'si `dupCleanBtn` ve mevcut dinleyici `ui/app.js:1635` aynen kalır — id sözleşmesi korunur). Bar, tarama sonuç varsa görünür (boş durumda mevcut boş-ilgiçi kartı).

**Kabul kriterleri:**
- `tests/ui_contract.rs`: `dupCleanBtn` sticky bar kapsayıcısında ve `data-view="cift-dosyalar"` pane'i içinde tanımlı.
- Manuel: 30+ grup üretildiğinde (test klasörü) buton ekranın alt kenarında görünür kalır; buton `app.js:2040-2047` temizlik akışı bozulmaz.

**Güvenlik:** Taşıma sözleşmesi değişmez (aynı `dup*` komutları, ayrı onay adımı korunur).

## 3. Fotoğraf önizleme (lightbox)

**Amaç:** Fotoğraflar ekranındaki bir öğeye tıklayınca büyük önizleme açılsın.

**Görünür davranış:** Mevcut modal kart stiliyle (`border-2 border-[#2C3442] rounded-2xl shadow-[...]` deseni) lightbox: büyük görsel, dosya adı + tam yol, kapat butonu; ESC ve zemin tıklaması kapatır.

**Teknik karar:** Tauri asset protocol (araştırma: resmi doküman `v2.tauri.app/security/asset-protocol` + `namespacecore`, istek sources):
- `tauri.conf.json` `app.security` bölümü eklenir (mevcut dosyada yok — doğrulandı, satır 13-26): `"csp": "default-src 'self'; img-src 'self' asset: http://asset.localhost data:"` ve `"assetProtocol": { "enable": true, "scope": ["$HOME/Downloads/**", "$HOME/Pictures/**", "$HOME/Desktop/**", "$HOME/Documents/**"] }`.
- Scope gerekçesi: fotoğraf taraması yalnızca bu 4 bilinen kökte çalışır (`src/tauri_commands/folders.rs:151-153`; varsayılan `~/Downloads` `folders.rs:140-142`); `/**` geniş desen verilmez.
- `ui/app.js`: `withGlobalTauri: true` (`tauri.conf.json:14`) sayesinde bundle'sız `window.__TAURI__.core.convertFileSrc(path)` ile `img.src` üretilir. Lightbox DOM'u tek seferlik `index.html`'e eklenir (tüm modalların yanına), aç/kapat `app.js`'te `renderPhotosReviewPanel` (`app.js:2229`) civarına bağlanır. `requireLiteralLeadingDot` varsayılan true kalır (gizli dosya önizlemesi istenmiyor).

**Kabul kriterleri:**
- Yeni test (Rust, `tests/ui_contract.rs` deseni): `tauri.conf.json` parse edilir; `assetProtocol.enable == true`, scope tam bu 4 dizin, CSP `img-src` içinde `asset:` ve `http://asset.localhost` içerir.
- `tests/ui_contract.rs`: `convertFileSrc` kullanımı `app.js` içinde aranır.
- Manuel: scope içindeki bir resim açılır; scope dışı bir yol yüklenmez (WebView reddi — doküman davranışı).

**Güvenlik:** Önizleme salt-okunur (tarama yalnızca decode eder, `src/scanner/photos.rs:234`); asset protocol yalnız okuma erişimi verir; local-only ilkesiyle uyumlu. Scope dışı görüntülenemez.

## 4. Fotoğraf filtre çipleri

**Amaç:** Bulgu rozetine/çipe tıklayınca ızgara o bulguya göre filtrelensin.

**Görünür davranış:** İnceleme panelinin üstünde çipler: `Tümü / Benzer / Bulanık / Karanlık / Ekran Görüntüsü`; her çipte sayı; seçili çip Coral vurgulu; ızgara yalnız o kategori adaylarını gösterir.

**Teknik karar:** Adaylar zaten `photoCandidateReasons` ile neden etiketli üretiliyor (`ui/app.js:2257-2260`); render öncesi aktif çip filtresi `reasons` dizisine uygulanır (saf filtre fonksiyonu, durum `renderPhotosReviewPanel` durum değişkeninin yanında tek `let photosActiveFilter`). Çip sayıları mevcut aday listesinden hesaplanır; yeni veri/tarama yok.

**Kabul kriterleri:**
- `tests/ui_contract.rs`: 5 çip id'si ve data-filter değerleri sözleşmesi.
- Manuel: her çip ızgarayı doğru alt kümeye düşürür; seçim/temizlik akışı filtreyle karışmaz (seçim yalnız görünür öğelerde).

**Güvenlik:** Yalnız istemci tarafı görünümlük; `photos*` komut sözleşmelerine dokunulmaz.

## 5. Çöpe taşı butonu UX (nabız)

**Amaç:** Fotoğraflar + Çift Dosyalar ekranlarında çöpe taşıma butonu davetkâr ve sabit görünürlükte olsun.

**Görünür davranış:** Buton (madde 2'deki sticky bar / fotoğraflar alt barı) seçim yokken hafif nabız/parlama animasyonu ("bana dokun"); seçim olduğunda animasyon durur, buton belirginleşir (dolu Coral). `reduceMotion` etkinse animasyon hiç uygulanmaz.

**Teknik karar:** CSS keyframes `ui/index.html` stil bloğuna (`:672-679` reduce-motion bloğunun yanına); sınıf `MacCareMotion.setReduceMotion` (`app.js:622`) mevcut `body.reduce-motion` gövde sınıfıyla bastırılır (`body.reduce-motion .btn-pulse { animation: none !important; }`). Animasyon sınıfı `MacCareMotion` arayüzünden (`app.js:183`) eklenir/kaldırılır — yeni bağımsız motion yolu açılmaz. `prefers-reduced-motion` ve kullanıcı tercihi (`pref*` tercihler) birlikte gözetilir.

**Kabul kriterleri:**
- `tests/ui_contract.rs`: `.btn-pulse` kuralı ve `body.reduce-motion .btn-pulse` bastırma kuralı `index.html` içinde mevcut.
- Manuel: seçim yokken nabız; seçimde durur; Ayarlar'dan hareket azaltma tercihinde animasyon yok.

**Güvenlik:** Yalnız görsel; onay akışı değişmez.

## 6. Uygulama kaldırma EPERM (native recycle fallback)

**Amaç:** `Uygulama kaldırılamadı: /Applications/Stremio.app: Operation not permitted (os error 1)` çözülsün.

**Kök neden (araştırma, statik kanıt):** macOS 13+ TCC 'App Management' (`kTCCServiceSystemPolicyAppBundles`; `NSAppBundlesUsageDescription`, macOS 13.0+) başka bir `.app` paketinin rename/taşımasını sürece engeller; CCleaner dahi Finder recycle API'sini kullanmıyor (paket genelinde `recycleURLs`/`trashItemAtURL` 0 kez; kendi `~/.Trash` taşıma mantığı + imzalı dağıtım + kullanıcı izniyle yaşıyor). Derin REA analizi yapılamadı (Ghidra/Hopper eksik, `rea doctor`: healthy:false) — salt-okunur `strings/otool/dyld_info` incelemesi kullanıldı.

**Karar (araştırmacının recommendedApproach'u KABUL — tüm kod dikişleri bu oturumda doğrulandı):**
- (A) Kullanıcı-yazılabilir köklerde mevcut `SystemTrash` rename yolu korunur (`src/cleanup.rs:182-208` `move_app`; `renameatx_np`+`RENAME_EXCL` `src/cleanup.rs:339-376`).
- (B) `.app` taşımasında `PermissionDenied`/`raw_os_error()==1` alındığında native recycle fallback: `trash` crate v5.2.9 (MIT, aktif bakım; macOS varsayılanı `DeleteMethod::Finder` → Finder kendi TCC haklarıyla taşır, kullanıcıdan tek seferlik Automation izni istenir; yalnız Çöp Sepeti'ne taşır — kalıcı silme yok; Finder çakışan adları benzersizleştirir — no-clobber korunur; `trashItemAtURL` Put Back çalışmadığı için (`rdar://41878624`) tercih edilmedi).
- Katmanlaşma: fallback, `AppTrashBackend` trait'inin (`src/cleanup.rs:178-180`) yeni bir impl'i arkasına sarılır; `verified_home_for` aynı-aygıt + `.Trash` geçerlilik kapıları (`src/tauri_commands/apps.rs:134-149`) ve `move_app_plan` onay/iptal sözleşmesi (`src/cleanup.rs:219-262`) fallback'ten ÖNCE çalışır; `uninstall_apps_at` (`apps.rs:154-239`) paket-başına sonuç raporlamayı korur; `apps*` id sözleşmeleri değişmez.
- İkinci başarısızlıkta (fallback de EPERM) Türkçe yönlendirme: "macOS bu uygulamayı koruyor. System Settings → Privacy & Security → App Management altından MacCare'e izin verin ya da uygulamayı Finder'dan Çöp Sepeti'ne elle taşıyın." Kalıcı silme önerilmez.
- `Info.plist` (tauri.conf.json yanı; Tauri otomatik birleştirir — tauri-utils config.rs:667-671): `NSAppBundlesUsageDescription` + `NSAppleEventsUsageDescription` (Finder automation) eklenir. İmzasız dev build'lerde TCC prompt çıkmayabilir → elle izin yolu yukarıdaki mesajda ve README'de belgelenir.

**Kabul kriterleri:**
- Rust birim testleri (tempfile + sahte backend, mevcut desen): (i) EPERM döndüren sahte SystemTrash + başarılı NativeRecycle → sonuç "taşındı"; (ii) ikisi de EPERM → hata mesajı Türkçe yönlendirme içerir, `failed` sayılır; (iii) onaysız plan hâlâ reddedilir; (iv) aygıt-arası kök hâlâ analysis-only. Gerçek TCC/osascript yolu CI'da test EDİLEMEZ — imzalı build ile manuel doğrulama adımı olarak raporlanır.
- `rtk cargo test` tam paket geçer.

**Güvenlik:** Kalıcı silme asla yok (trash crate Finder metodu yalnız Çöp'e taşır). Bilinen riskler: osascript alt-süreci (gecikme + Finder çalışmalı), objc2 0.5 sürüm bağımlılığı, imzasız build'de sessiz EPERM.

## 7. Liste içeren her ekrana filtre

**Amaç/Karar (ekran bazında):**
- **Çift Dosyalar:** tür filtresi çipleri (Tümü/Video/Görsel/Arşiv/Belge) — mevcut sıralama seçicinin yanına (`index.html:1492-1499` `dupSortSelect`), grup listesi dosya uzantısına göre filtrelenir.
- **Fotoğraflar:** madde 4.
- **Uygulamalar:** arama (`index.html:1756` `appSearchInput`) + kaynak zaten var; **boyut sıralaması** eklenir (`renderAppsList`, `app.js:2469` — istemci tarafı sıralama seçicisi).
- **Başlangıç:** madde 8'deki çipler (Sistem/Kullanıcı + durum + arama).
- **Tarayıcı:** tarayıcı (Safari/Chrome/Firefox) + kategori çipleri; kart vurgusu/liste filtresi.
- **İstatistikler:** tarih aralığı zaten var (`statsFilterRange` `app.js:2927` 'all'|'30' — dokunma); **kategori** filtresi eklenir (geçmiş tablosu `statsHistoryTableBody`, `app.js:3025`).
- **Filtresi anlamsız sayfalar (Genel Bakış, Sistem İzleme, Ayarlar): filtre EKLENMEZ** — bu spec'le belgelenir; zorla eklenmez.

**Kabul kriterleri:** Her filtre için `tests/ui_contract.rs` sözleşme testi (id + değerler); manuel doğrulama her ekranda filtre+arama birlikte çalışır. Tüm filtreler istemci tarafı; yeni tarama/komut tetiklemez.

**Güvenlik:** Salt görünümlük; otomatik tarama yok.

## 8. Başlangıç ekranı sadeleştirme

**Amaç:** "Çok karışık" — gruplama + sade açıklamalarla okunabilirlik.

**Görünür davranış:** Özet kartı (toplam öğe, açılışta çalışan sayısı); üç grup başlığı: **Sistem Hizmetleri / Kullanıcı Öğeleri / Oturum Öğeleri**; her satır: ad + tek satır sade Türkçe açıklama (ne işe yarar) + durum pülü (`[Açılışta Çalışır]`/`[Sürekli Aktif]` mevcut desen); yol detayı varsayılan gizli katlanır satır; madde 7 çipleri (Sistem/Kullanıcı + durum + arama).

**Teknik karar:** Yeniden düzen `ui/index.html:1772-1837` (başlangıç bölümü) + render `ui/app.js:2605` (`startupListContainer`) içinde; gruplama mevcut tarama verisinin alanlarından türetilir (LaunchAgent/Daemon vs Login). Açıklamalar bilinen hizmetler için statik Türkçe sözlük, bilinmeyenler için genel şablon ("Sistem başlangıç görevi; bilinmiyorsa dokunmayın"). **Envanter salt-okunur kalır** — yalnızca görünümlük/yeniden düzenleme; `startup*` komut sözleşmelerine ve read-only taramaya dokunulmaz.

**Kabul kriterleri:** Mevcut `tests/parity_*` startup testleri değişmeden geçer; `ui_contract.rs` grup başlıkları + çip sözleşmesi; manuel: katlanır yol detayı, çipler, özet kartı.

**Güvenlik:** Salt-okunur kimlik korunur; LaunchAgent/Daemon alt kümesi olduğu ifadesi ("tam envanter" iddiası) korunur.

---

## Plan md için görev listesi

Paylaşımlı dosyalar `ui/index.html` + `ui/app.js`: **T3–T7 sıralı yürütülmeli (önerilen: tek UI ajanı)**; Rust/config görevleri (T1, T2) paralel olabilir.

- **T1 — Tauri güvenlik + sürükleme zemini** (madde 1 + 3-config): `tauri.conf.json`, `Info.plist` (yeni), `ui/index.html` pane şeritleri/hero zeminleri, `tests/ui_contract.rs`. Sahip: config-ajan.
- **T2 — EPERM native recycle fallback** (madde 6): `Cargo.toml`, `src/cleanup.rs`, `src/tauri_commands/apps.rs`, yeni `tests/` (sahte backend), README notu. Sahip: rust-ajan.
- **T3 — Çift Dosyalar: sticky bar + tür filtresi** (madde 2, 7): `ui/index.html` (cift-dosyalar bölümü), `ui/app.js` (dup işlevleri). Sahip: ui-ajan (T1 sonrası).
- **T4 — Fotoğraflar: lightbox + çipler + nabız butonu** (madde 3-js, 4, 5, 7): `ui/index.html` (fotograflar bölümü, lightbox, `.btn-pulse` CSS), `ui/app.js` (`convertFileSrc`, filtre durumu, animasyon bağlama). Sahip: ui-ajan (T3 sonrası).
- **T5 — Uygulamalar boyut sıralaması** (madde 7): `ui/index.html` (uygulamalar bölümü), `ui/app.js` `renderAppsList`. Sahip: ui-ajan (T4 sonrası).
- **T6 — Başlangıç yeniden düzen** (madde 8, 7): `ui/index.html` (baslangic), `ui/app.js` startup render + açıklama sözlüğü. Sahip: ui-ajan (T5 sonrası).
- **T7 — Tarayıcı + İstatistik filtreleri** (madde 7): `ui/index.html` + `ui/app.js` ilgili bölümler. Sahip: ui-ajan (T6 sonrası).
- **T8 — Kapılar + manuel doğrulama**: `rtk cargo test`, `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`; CUA ile ekran ekran manuel liste (sürükleme, sticky bar, lightbox, çipler, nabız/reduceMotion, imzalı build'de TCC). Sahip: tester-ajan.
