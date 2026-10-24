# Persona turu 2 — ortak brif (tüm ajanlar için)

Bu tur 10 YENİ persona var (11–20). 11–15 arayüzü ve kullanıcı deneyimini doğrudan inceler (UI/UX). 16–20 uygulamayı gerçekten dener: işlevler çalışıyor mu? Önceki turun (01–10, `notes/persona-raporlari/`) birleşik raporu bağlam içindir; aynı bulguyu tekrarlama, yeni kanıt ya da çürütme getir.

## Proje

MacCare: Rust + Tauri 2 macOS bakım/temizlik uygulaması (CCleaner'dan esinli, Türkçe arayüz, yalnız yerel).
Çalışma dizini (worktree): `/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/sharp-khorana-887319` — tüm komutları buradan çalıştır, başka dizine geçme.

- Arayüz: `ui/index.html`, `ui/app.js`, `ui/diskmap.js`, `ui/diskmap-logic.js`, `ui/permission-logic.js`.
- Arka uç: `src/tauri_commands/*`, `src/scanner/*`, `src/cleanup.rs`, `src/eraser.rs`, `src/helper_protocol.rs`, `src/bin/maccare-helper.rs`, `src/model.rs`, `src/persistence.rs`, `src/startup.rs`, `src/system_metrics.rs`.
- Tauri yapılandırması: `tauri.conf.json`, `capabilities/`.
- Egui görünümleri (`src/views`, `src/app.rs`) pencerede KULLANILMIYOR; onlara göre karar verme.

Önce `AGENTS.md`'yi oku (ürün kapsamı, güvenlik kuralları, "Current handoff"). Gerektiğinde `docs/feature-map.md`, `docs/validation.md` ve önceki turun `notes/persona-raporlari/00-birlesik-rapor.md` dosyası.

Son değişiklikler (commit `afdab0b`): "Son Temizlik Günlüğü" artık en yeniden eskiye; bir temizlik = bir işlem (`record_batch`); Ayarlar'daki "Büyük dosya eşiği" Derin Analiz'e bağlı (varsayılan 500 MiB). Bunlar DÜZELTİLDİ; yeniden test edebilirsin.

## Kesin kurallar (herkes)

1. Gerçek kullanıcı dosyalarına, önbelleklerine, uygulamalarına, başlangıç öğelerine, gerçek `~/.Trash`'e ve gerçek `HOME`'a ASLA dokunma. Gerçek `launchctl`, `osascript`, `open`, yardımcı (helper) soketi, SMAppService, parola istemi, kök işlemi YOK. `open_in_finder_at`/`open_in_finder` çağırma (Finder'ı gerçekten açar).
2. Başka ajanlar aynı anda çalışıyor. `git add/commit/stash/checkout/reset` YAPMA; yalnız kendi dosyalarına yaz (aşağıda). Başka ajanların raporlarını okuma.
3. `src/`, mevcut testler, `ui/`, yapılandırma dosyalarına YAZMA.
4. Ağ erişimi yok. Sunucu BAŞLATMA: önizleme sunucusu zaten çalışıyor (aşağıda).
5. Kabuk komutlarında `grep` parantezli kalıpta bozulur → `grep -F -e '…'` kullan. Karmaşık betikleri (döngü, heredoc, değişken) Bash'e gömme: `Write` ile betik dosyası yaz, sonra `node dosya.cjs` çalıştır. `cargo` çıktısını okurken çıktıyı dosyaya yönlendir (RTK çıktıyı özetler): `(CARGO_INCREMENTAL=0 cargo test --test <hedef> > <log> 2>&1; echo "exit=$?" >> <log>)`, sonra log'u `grep` ile oku.
6. Kapsam: AGENTS.md'ye göre bilinçli KAPSAM DIŞI olanlar (ağ API'leri, bulut hesabı, telemetri, Windows'a özgü güncelleyiciler, Recuva, Speccy) için "eksik" deme; persona bekliyorsa "KAPSAM DIŞI (bilinçli)" yaz. Planlı CCleaner eşitliği alt projeleri: 2 otomasyon (zamanlama, menü çubuğu, bildirim), 3 tarayıcılar, 4 temizlik kapsamı, 5 ağ/güncelleyici, 6 sistem/performans, 7 Fotoğraflar.app, 8 Finder/Dock → "PLANLI (alt proje N)" etiketle.
7. Güvenlik kuralları (AGENTS.md "Safety rules") değişmez; önerin çelişiyorsa "AGENTS kuralını değiştirmeyi gerektirir" yaz.
8. Dil: Türkçe, TÜM diyakritikler eksiksiz (ç ğ ı ö ş ü İ; ASCII'ye düzleştirme yok). "Muhtemelen/sanırım" içeren cümle bulgu olamaz; kanıtlanamayanı "Doğrulanmadı" bölümüne yaz.

## Araçlar

**Önizleme sunucusu** (benim tarafımdan başlatıldı, salt okunur, paylaşımlı): `http://127.0.0.1:8766/ui/index.html#<ekran>`. Ekran kimlikleri: `genel-bakis`, `hizli-temizlik`, `disk-haritasi`, `tarayici-temizligi`, `cift-dosyalar`, `fotograflar`, `uygulamalar`, `baslangic`, `sistem-izleme`, `istatistikler`, `ayarlar`. IPC taslağı (`tools/ui-preview-stub.js`) arka ucu taklit eder: Disk Haritası, Hızlı Temizlik/Genel Bakış, Tarayıcı, Çift Dosyalar, Fotoğraflar, Çöp'ü boşalt, yönetici izni, sistem konumları, Ayarlar. Uygulama kaldırma ve bazı komutlar taklit EDİLMEZ; taklit edilmeyen komutta taslak hata fırlatır (arayüzün hata yolu böyle görünür). Taslak başlığını oku: `tools/ui-preview-stub.js` (ilk 25 satır) — senaryolar `full|single|empty|protected|readonly|many|deep|bulk`; çağrı kaydı `window.__MC_STUB__.calls`.

**Playwright harness'ı** (kendi headless Chromium'unu açar; taslağı uygulama betiklerinden ÖNCE yükler): `/private/tmp/claude-501/-Users-batuhan-Desktop-Projeler-ccleaner-pro-rebuild--claude-worktrees-sharp-khorana-887319/bd65d15a-356a-45cf-a254-9740be9be12d/scratchpad/ui-harness.cjs`. Kullanım örneği için aynı klasördeki `smoke.cjs`'e bak:

```js
const { open } = require('<scratchpad>/ui-harness.cjs');
const { browser, page, consoleErrors } = await open({ hash: 'disk-haritasi', width: 1080, height: 800, scenario: 'full', colorScheme: 'light' /* 'dark' */, reducedMotion: 'no-preference' /* 'reduce' */ });
await page.screenshot({ path: '<scratchpad>/p<NN>/x.png' });
```

Betiklerini ve ekran görüntülerini `<scratchpad>/p<NN>/` (NN = persona no) klasörüne yaz; görüntüleri `Read` aracıyla aç (görürsün). Kendi tarayıcını işin bitince `browser.close()` ile kapat. Başka ajanların tarayıcısına/klasörüne dokunma. Harness'ı değiştirme; farklı ihtiyaç için kendi betiğinde `chromium` kullan (aynı `executablePath`).

Scratchpad kökü: `/private/tmp/claude-501/-Users-batuhan-Desktop-Projeler-ccleaner-pro-rebuild--claude-worktrees-sharp-khorana-887319/bd65d15a-356a-45cf-a254-9740be9be12d/scratchpad`

## A grubu — UI/UX incelemeciler (11–15): yöntem

Kod OKUMAK yetmez: her görev için ilgili ekranı Playwright ile aç, ekran görüntüsünü AL ve İNCELE (açık/koyu, 1080×800 ve 800×600 gerektiğinde), gerekirse DOM/CSS ölç (`page.evaluate`: hesaplanmış stil, boyut, taşma, kontrast). Bulguyu görüntü dosyası + `ui/…:satır` ile kanıtla. Yalnız kendi rapor dosyanı yazarsın.

Durum etiketleri (görev tablosunda): ✅ İyi (hedefi karşılıyor) · 🟡 Geliştirilmeli · ❌ Yok/Kırık · ⚠️ Yanıltıcı/Riskli. Önem: Kritik (yanıltıcı başarı, veri kaybına yol açan UX, kullanılamaz ekran) · Yüksek · Orta · Düşük.

Rapor dosyası: `notes/persona-raporlari-2/<NN>-<ad>.md` (klasör var):

```
# <Persona> — UI/UX İnceleme Raporu
## 1. Persona ve yöntem            (3–4 satır; hangi ekranlar, hangi boyut/tema, hangi araçlar)
## 2. Görev tablosu                10 satır: # | Görev | Durum | Kanıt (görüntü adı + dosya:satır) | Bulgu özeti
## 3. Eksiklikler                  önem sırasıyla: P<NN>-E<k> · Önem · Bulgu · Kanıt · Etiket (Kapsam içi / PLANLI (alt proje N) / KAPSAM DIŞI)
## 4. Geliştirme önerileri         P<NN>-G<k> · Fayda · Efor (S/M/L) · Dokunulacak dosyalar · ilgili eksiklik ID'leri · (mümkünse "önce/sonra" tarifi)
## 5. İyi çalışanlar               korunması gereken 3–6 güçlü yan (kanıtla)
## 6. Doğrulanmadı / ölçülemedi
## 7. En önemli 3 şey
```

## B grubu — işlevsel testçiler (16–20): yöntem

Amaç: işlevler GERÇEKTEN çalışıyor mu? İki araç:

1. **Arka uç, gerçek kod, sahte ev**: `tests/qa_<NN>_<ad>.rs` dosyası YAZ (yalnız kendi dosyan). Başlık deseni için `tests/deep_scan.rs` ve `tests/statistics_history.rs`'ye bak (`#[path = "../src/…"] mod …;` listesi; `tauri_commands::quick` vb.). YALNIZ `*_at(home, …)` dikişlerini ve saf modülleri çağır, `home` her zaman `tempfile::tempdir()` içinde olsun (`canonicalize`). Gerçek `HOME`'u okuyan çıplak komutları (`get_verified_home()` kullananları, `start_quick_scan()` gibi `_at` olmayanları) ÇAĞIRMA. Sahte Çöp/`Launchctl`/`PeerVerifier`/`Authorizer` kullan. Dikişler: `quick::{start_quick_scan_at, start_deep_scan_at, perform_quick_clean_at, get_statistics_at}`, `browser::{scan_browser_at, clean_browser_at}`, `folders::{scan_duplicates_at, clean_duplicates_at, scan_photos_at, clean_photos_at}`, `disk_map::{scan_disk_map_at, get_disk_map_children_at, trash_disk_map_items_at}`, `apps::{uninstall_apps_at, scan_app_leftovers_at, clean_app_leftovers_at}`, `prefs::{get_preferences_at, save_preferences_at}`, `system::{scan_startup_at, trash_size_at, empty_trash_at, full_disk_access_at}`. İmzaları kaynaktan oku. Çalıştırma: `CARGO_INCREMENTAL=0 cargo test --test qa_<NN>_<ad>` (yalnız kendi hedefin; hedef dizini kilitli olduğundan diğer ajanları sıra bekleyebilirsin, "Blocking waiting for file lock" normaldir). `target/` sıcak; ilk derleme birkaç dakika sürebilir.
   - Bir hatayı gösteren testi önce `#[ignore]` OLMADAN çalıştırıp kırmızı gör, sonra `#[ignore = "BUG P<NN>-B<k>: <başlık>"]` ekle ve `cargo test --test … -- --ignored <test_adı>` ile hâlâ AYNI nedenle kırıldığını doğrula; böylece paket yeşil kalır. Geçen testler (davranışı onaylayanlar) olduğu gibi kalır.
   - `cargo fmt` KOŞMA (ben koşacağım); ama makul biçimlendir. Tests'te `unwrap()` serbest; gerçek dosya adı/`HOME` yok; kalıcı silme yalnız tempdir içinde.
2. **Arayüz, taslak arka uçla**: Playwright harness'ı ile ekranları aç, her düğme/onay kutusu/çip/bağlantıyı TIKLA, sonucu doğrula (DOM değişimi, `__MC_STUB__.calls`, konsol hataları, duruma bağlı düğme kilitleri). Ölü (tıklayınca hiçbir şey olmayan), yanıtsız, çift tetiklenen, hata fırlatan öğeleri bul. Taslağın taklit etmediği komutta arayüzün hata yolunu da gözle.

Sonuç etiketleri: ✅ Geçti (test/komut çalıştı, beklenen gözlendi) · ❌ Kaldı (çalıştı ve beklenenden farklı) · ⚠️ Engellendi/Kısmi (yapılamadı: gerçek pencere, root, izin istemi, taslak eksik; neden yaz). KOD OKUYARAK çıkarım "Kaldı" değildir: çalıştırmadan "Kaldı" yazma; "Doğrulanmadı" yaz.

Rapor dosyası: `notes/persona-raporlari-2/<NN>-<ad>.md`:

```
# <Persona> — İşlevsel Test Raporu
## 1. Kapsam ve yöntem            (hangi dikişler, hangi stub senaryoları, test dosyası yolu, komutlar)
## 2. Senaryo tablosu             10 satır: # | Senaryo | Sonuç | Kanıt (test adı / komut / görüntü / dosya:satır) | Not
## 3. Hatalar                     P<NN>-B<k> · Önem · Başlık · Yeniden üretme (tam komut ya da stub adımları) · Beklenen · Gerçek · Kanıt · Etiket (YENİ / önceki turda biliniyordu / KAPSAM)
## 4. Testle ONAYLANAN davranışlar  (kısa liste: hangi güvenlik/işlev iddiası gerçekten tutuyor)
## 5. Öneriler                    P<NN>-G<k> · Fayda · Efor · dosyalar · ilgili hata ID'leri
## 6. Engellenen / yapılamayan    (neden)
## 7. En önemli 3 şey
```

Önem: Kritik (veri kaybı, yanlış dosya silme, yanıltıcı başarı, güvenlik kuralı ihlali) · Yüksek (işlev çalışmıyor) · Orta · Düşük.

## Dönüş mesajı

Raporu yazdıktan sonra nihai cevabın: rapor dosya yolu + (UX: durum sayımı ✅/🟡/❌/⚠️; test: sonuç sayımı ✅/❌/⚠️ ve yazdığın test dosyası + kaç test geçti/ignore) + en önemli 3 bulgu kimliği ve tek satırlık özeti. Boş ya da kesik cevap verme.
