# Ekran Denetimi: Fotoğraflar (`view-fotograflar`)

Tarih: 2026-10-14
Denetçi: Bağımsız ön yüz denetim ajanı (salt okunur)
Denetlenen dosyalar: `ui/index.html` (satır 1004–1049), `ui/app.js` (`initPhotosControls`, satır 1044–1078), `src/tauri_commands/folders.rs` + `src/scanner/{photos,selected}.rs` (kontrat), `notes/session-logs/2026-10-14-fe-yonlendirmeleri.md` ve `-agy.md` (gereksinim)
Kullanıcı bildirimi: Bu ekranda hata bildirildi — özel odağın (folder parametresi, rozetler, temizle aksiyonu) doğrulama sonucu bölüm 3'te.

---

## 1. Tıklanabilir Öğe Envanteri

Bu bölme ön yüzün en sade ekranı: bölme içinde toplam **1 tıklanabilir öğe** var (1 `<button>`); checkbox/radio/label ve dinamik üretilen satır **yok**. Ekrana girişi sağlayan kenar çubuğu navlink'i ayrıca not edilmiştir.

| # | Öğe | id | Statik handler | Dinamik? | Beklenen yanıt | Durum |
|---|---|---|---|---|---|---|
| 1 | Kenar çubuğu navlink'i "Fotoğraflar" | **YOK** (`data-view="fotograflar"`, index.html:242) | VAR (app.js:294–300, genel `navItems` bağlaması → `switchView`) | Hayır | `view-fotograflar` bölmesi açılır, hash güncellenir | **ÇALIŞIYOR** |
| 2 | `photosScanBtn` — "Kütüphaneyi Tara" (hero) | `photosScanBtn` (index.html:1019) | VAR (app.js:1044–1078 → `invokeTauri('scan_photos', { folder: null })`) | Hayır | Uygulamada: spinner → IPC → 3 kategori kartının sayaçları güncellenir + "N fotoğraf (X) incelendi." başarı toast'ı. Web önizlemede: "Bağlantı yok" hata toast'ı + shake | **ÇALIŞIYOR** (tek canlı öğe; ancak tarama kapsamı sözleşmeye aykırı, bkz. P1-1) |
| 3 | Kategori kartı "Benzer Seri Çekimler" | **YOK** | **YOK** | Hayır (statik `<p>`) | — (bilgi kartı) | TIKLANABİLİR DEĞİL (kasıtlı; `cursor-pointer` de yok. İçindeki "14 Grup • 34 Fotoğraf • 180 MB" uydurma mock veri, bkz. P1-4) |
| 4 | Kategori kartı "Ekran Görüntüleri" | **YOK** | **YOK** | Hayır (statik `<p>`) | — (bilgi kartı) | TIKLANABİLİR DEĞİL (mock: "52 Dosya • 240 MB", bkz. P1-4) |
| 5 | Kategori kartı "Bulanık Görseller" | **YOK** | **YOK** | Hayır (statik `<p>`) | — (bilgi kartı) | TIKLANABİLİR DEĞİL (mock: "8 Fotoğraf • 35 MB", bkz. P1-4) |
| + | `modalConfirmBtn` / `modalCancelBtn` (paylaşılan onay modalı) | VAR | VAR (app.js:240–241) | Hayır | Onay/vazgeç | ÇALIŞIYOR — ama bu ekran onu **hiç kullanmıyor** (temizleme aksiyonu yok, bkz. P1-2) |

**Sayısal özet:** Bölme içi tıklanabilir: **1** (id'li). id'siz tıklanabilir: **0**. Dinamik satır/mini buton: **0**. AGY spec'inde öngörülen `photosList` ızgarası, `photo-cb` checkbox'ları, `photosCleanBtn` ve `renderPhotosView` **hiç eklenmedi** (`ui/` altında grep: `clean_photos|photosList|photosCleanBtn|renderPhotosView` →  sonuç yok).

### Dinamik üretim özeti

- Bu ekranda JS ile DOM üreten tek nokta, kart sayaçlarının `textContent` güncellemesidir (app.js:1069–1074). Delegation konusu bu yüzden doğmaz: bağlanacak dinamik satır yok.

---

## 2. Handler / DOM / IPC Doğrulaması

**Bağlama doğrulaması:** `initPhotosControls` `DOMContentLoaded` üzerinde bir kez çağrılıyor (app.js:313); tek `addEventListener` (app.js:1048), çift bağlama yok. Tarama sırasında buton `disabled` + spinner (spec GÜNCELLEME 3'e uygun); süreç `invokeTauri` hiç fırlatmayacağı için `finally` ihtiyacı doğmuyor.

**DOM id doğrulaması:** `photosScanBtn` (index.html:1019) ve `toastRoot` (index.html:1557) mevcut. Kart güncellemesi id yerine CSS selector ile yapılıyor: `querySelectorAll('#view-fotograflar .grid.grid-cols-1.md\\:grid-cols-3 > div p')` (app.js:1069) — bugün tam 3 `<p>` eşleştiriyor ve DOM sırası (Benzer → Ekran → Bulanık) indekslerle uyumlu; ancak AGY'nin öngördüğü `photoSimilarCount` / `photoScreenshotCount` / `photoBlurryCount` id'leri yok, selector kırılgandır (bkz. P2-2).

**IPC dönüş alanları (backend ile birebir):** `PhotoScanDto` / `PhotoDto` `#[serde(rename_all = "camelCase")]` ile serileşiyor (folders.rs:63–82). FE'nin okuduğu `res.photos`, `res.similarGroups`, `p.sizeBytes`, `p.blurry`, `p.path` tümü mevcut ve doğru isimde — `sizeBytes ?? size_bytes` savunmacı dönüşümü de doğru. **Alan adı hatası yok.** FE'nin okumadığı alanlar: `res.stateId` (atılıyor — temizleme için gerekli), `res.issues`, `p.dark`, `p.error`, `p.width/height`.

**Görünür yanıt matrisi:**
- Uygulama penceresi, IPC başarı: spinner → kart sayaçları güncellenir + yeşil kenarlı başarı toast'ı. ✓
- Web önizleme (`window.__TAURI__` yok): IPC-null → "Bağlantı yok: bu eylem uygulama penceresinde çalışır" + shake; sahte başarı gösterilmiyor. ✓ (spec GÜNCELLEME 3'e uygun)
- Uygulama penceresi, IPC **hata**: `invokeTauri` (app.js:38–52) `Err`'i `catch` ile yutup `null` döndürüyor → aynı "Bağlantı yok" toast'ı; gerçek hata yalnızca `console.warn`'de. Yanıt var ama **yanlış etiketli** (bkz. P2-1).

---

## 3. Kullanıcı Bildiriminin Kök Analizi (özel odağın üç sorusu)

### 3.1 `photosScanBtn` hangi klasörü tarıyor?

**Tüm ev dizini.** Zincir: app.js:1053 `invokeTauri('scan_photos', { folder: null })` → folders.rs:411–420'de `folder.unwrap_or_default()` boş string olur → `if folder.is_empty() { home.clone() }` → `scan_photos_at(&home, &home)` → `SelectedRoot::open(home)`. Üçlü çelişki:

1. **AGY sözleşmesi** (fe-yonlendirmeleri-agy.md:544): "`folder null = ~/Pictures`" — olması gereken bu.
2. **folders.rs doc comment** (satır 267) ve `default_folder` (satır 140–142): "`~/Downloads` when unset" — komut sarmalayıcısı boş klasör yerine `home` geçtiği için bu dal **ölü kod**, hiç tetiklenmiyor.
3. **Gerçek davranış:** tüm `~` taranıyor.

Sonuçlar: `walk` (selected.rs:139–248) gizli dizin filtresi uygulamıyor; `~/Library` (önbellekler, uygulama varlıkları), `~/Desktop`, `~/Documents`… aynı cihazdaki her şey dolaşılıyor ve destekli uzantılı her görüntü **iki kez açılıyor** (başlık + tam decode, photos.rs:234–272; dHash + kalite için). Büyük bir ev dizininde tarama dakikalar sürebilir; iptal butonu ve ilerleme göstergesi yok (yalnızca spinner). Öte yandan `.photoslibrary` paket olarak atlanıyor (selected.rs:311–322) — yani butonun adı "Kütüphaneyi Tara" ve başlık "Fotoğraf Kütüphanesi" iken **gerçek macOS Fotoğraf Kütüphanesi hiç taranmıyor**; etiket davranışla çelişiyor (AGENTS.md dürüstlük ilkesi).

### 3.2 Benzer gruplar ve bulanık/karanlık rozetleri render ediliyor mu?

**Rozet olarak hayır; yalnızca kart sayaçları.** `similarGroups` yalnızca 1. kartta "N Grup • M Fotoğraf" toplamı olarak kullanılıyor (app.js:1064–1065, 1071); `blurry` yalnızca 3. kartta sayaç (app.js:1066, 1073). `dark` alanı DTO'da mevcut (folders.rs:71) ama FE **hiç okumuyor** — "[Karanlık]" rozeti hiçbir yerde render edilmiyor. AGY spec'indeki satır bazlı `[Seri #X]`, `[Bulanık]`, `[Karanlık]` rozetleri ve fotoğraf listesi ızgarası (`photosList`, agy.md:631–646) uygulanmamış. Ayrıca ekran görüntüsü sayacı yol-isme dayalı sezgisel: `'screenshot' || 'ekran'` (app.js:1067) — Türkçe "Ekran Resmi..." yakalanıyor, İngilizce macOS varsayılanı "Screen Shot ..." (boşluklu) **kaçırılıyor** (bkz. P2-3).

### 3.3 Temizle aksiyonu var mı, onaylı mı?

**Yok.** `clean_photos` backend'de kayıtlı ve hazır (main.rs:38; folders.rs:310–353, `state_id` + `selection` ile Çöp Sepeti'ne taşıma, revalidate dahil); ancak FE'de ne `photosCleanBtn` ne seçim checkbox'ı ne onay modalı akışı var — üstelik FE `res.stateId`'yi hiç yakalamadığı için çağırabileceği bir durum referansı da elinde tutmuyor. Gereksinim açık: "Tüm temizlik komutları FE'de **ayrı onay diyaloğundan sonra** çağrılır" (fe-yonlendirmeleri.md:51–52). Ekran hero metninde "ayıkyın" vaat ederken kullanıcıya sunulan tek şey üç sayacı güncelleyen bir tarama. (Güvenlik açısından: hiçbir şey taşınamadığı için trash/onay ihlali **yok**; eksiklik işlevsel.)

---

## 4. Bug Listesi

### P0

**Yok.** Ekranın tek tıklanabilir öğesi bağlı ve her yol (IPC başarı / IPC-null / IPC hata) görünür bir yanıt üretiyor; ölü veya yanıtsız bırakılmış tıklama hedefi bulunmadı. Kartlar tıklanabilir olarak da sunulmuyor.

### P1

- **P1-1 — Tarama kapsamı sözleşme ihlali:** `folder: null` → backend tüm ev dizinini (~/Library dahil) tarıyor; sözleşme `~/Pictures` diyor, doc comment `~/Downloads` diyor (ölü kod); "Kütüphaneyi Tara" etiketi gerçek Fotoğraf Kütüphanesi taranmadığı için yanıltıcı ve tarama dakikalar sürebiliyor. **Fix:** `scan_photos` sarmalayıcısında boş folder'da `home` yerine boş bırak ve `default_folder`'ı `home.join("Pictures")` yap; buton/hero metnini gerçek kapsamla hizala.
- **P1-2 — Temizleme akışı tamamen eksik:** `photosList`/seçim checkbox'ları/`photosCleanBtn`/`showConfirmModal` onayı/`clean_photos(stateId, selection)` zinciri hiç uygulanmadı; backend hazır bekliyor. **Fix:** AGY Bölüm 5.4'teki HTML+JS'yi (agy.md:547–648) uygula, `res.stateId`'yi `currentPhotosStateId` olarak sakla ve onay sonrası `clean_photos` çağır.
- **P1-3 — Rozetler render edilmiyor:** `[Karanlık]` hiçbir yerde yok (`p.dark` okunmuyor), `[Bulanık]` ve benzer-seri vurgusu satır bazında yok; yalnızca üç toplam sayacı var. **Fix:** fotoğraf listesi satırlarında kalite (`blurry`/`dark`) ve `similarGroups` üyeliğinden `[Seri #X]` rozetlerini bas.
- **P1-4 — Mock başlangıç sayaçları:** kartlar tarama yapılmadan "14 Grup • 34 Fotoğraf • 180 MB" gibi uydurma değerler gösteriyor. **Fix:** `<p>` başlangıç metinlerini "Henüz tarama yapılmadı" yap (ve P2-2'deki id'leri ver).

### P2

- **P2-1 — IPC hatası yanlış etiketleniyor:** backend `Err`'i `invokeTauri` yutuyor; uygulama penceresindeki gerçek hata da "Bağlantı yok" toast'ına dönüşüyor. **Fix:** `invokeTauri` hatayı ayırt etsin (örn. `{ __error: message }` döndürsün) ve hata toast'ında gerçek mesaj gösterilsin.
- **P2-2 — Kırılgan kart selector'ü:** güncelleme id'siz CSS selector'e dayanıyor (app.js:1069); sınıf değişirse sessizce bozulur. **Fix:** üç `<p>`'ye `photoSimilarCount` / `photoScreenshotCount` / `photoBlurryCount` id'lerini verip `getElementById` ile güncelle.
- **P2-3 — Ekran görüntüsü sezgisi eksik:** `'screenshot' || 'ekran'` kalıbı İngilizce "Screen Shot ..." dosyalarını kaçırıyor. **Fix:** `'screen shot'` ve `'screen_shot'` kalıplarını da ekle.
- **P2-4 — `issues` / `p.error` görünmez:** taramadaki izin/decode hataları hiçbir şekilde kullanıcıya ulaşmıyor. **Fix:** `res.issues` boş değilse başarı toast'ında kısaca özetle.
- **P2-5 — Kartlar boyut bilgisini düşürüyor:** `totalBytes` hesaplanıyor ama tarama sonrası kart metinlerinde MB gösterilmiyor. **Fix:** sayaç metinlerine `formatBytes` ile kazanç/boyut ekle.
- **P2-6 — İptal/ilerleme yok:** uzun taramada spinner dışında geri bildirim ve iptal yolu yok (P1-1 ile bağlantılı). **Fix:** tarama sırasında iptal butonu; mümkünse progress callback'i IPC'ye taşı.
- **P2-7 — state sızıntısı:** FE `stateId`'yi atıyor; her tarama backend `STATES` haritasına (8 girişle sınırlı) kullanılmayacak bir snapshot ekliyor. **Fix:** P1-2 ile birlikte `stateId`'yi sakla, yeni taramada eskisini kullan/at.

**Test kapsamı notu:** `tests/ui_contract.rs:70–71` yalnızca komutların kayıtlı olduğunu doğruluyor; bu ekranın DOM'unu/handler'ını kaplayan ön yüz testi yok.

---

## 5. Genel Hüküm

Fotoğraflar ekranı ön yüzün **en sağlam ama en boş** ekranı: tek butonu (`photosScanBtn`) gerçekten bağlı, IPC alan adları backend DTO'larıyla kusursuz eşleşiyor ve her sonuç yolunda görünür geri bildirim var — bu yüzden P0 yok. Ancak ekran vaat ettiği işin çekirdeğini yerine getirmiyor: AGY sözleşmesinde öngörülen fotoğraf listesi, seçim, rozetler ve onaylı temizleme akışının **tamamı uygulanmamış**; `clean_photos` backend'de atıl bekliyor. Kullanıcının bildirdiği sorunların kökü net: (1) tarama kapsamı sözleşmedeki `~/Pictures` yerine tüm ev dizini (ölü `default_folder` kodu + yanıltıcı "Kütüphaneyi Tara" etiketi), (2) rozetlerin hiç render edilmemesi (`dark` alanı hiç okunmuyor), (3) temizle aksiyonunun ve onay akışının tamamen yokluğu. Öncelik sırası: P1-1 (klasör kapsamı) → P1-2 (temizleme + stateId) → P1-3/P1-4 (rozetler ve mock veri).
