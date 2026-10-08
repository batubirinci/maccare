# MacCare — Resimli ve Canlı Ön Yüz Tasarımı

**Durum:** Onaylandı (beyin fırtınası, 8 Ekim 2026)  
**Kapsam:** Ön yüzün görsel dilini yeniden tasarlamak; agy ile üretilen katmanlı renkli SVG illüstrasyonlar ve veriye bağlı vektör grafikler.  
**Önceki tasarım:** `docs/superpowers/specs/2026-10-08-maccare-rust-egui-design.md` (işlev ve güvenlik kuralları değişmez).

## Alınan kararlar

| Konu | Karar |
|---|---|
| "Dinamik" anlamı | Hem agy ile üretilen canlı illüstrasyonlar hem veriye bağlı vektör grafikler |
| Görsel dil | C — sıcak düz illüstrasyon (krem zemin, kalın kontur, gülümseyen disk/süpürge karakterleri) |
| Düzen | A — ikon rayı + üstte kahraman sahne + altta araç kartları |
| Koyu tema | Ayrı koyu illüstrasyon seti (agy ile ikinci üretim) |
| Sahne kapsamı | 5 ortak durum sahnesi + 11 ikon-karakter, her biri açık ve koyu |
| Çizim yöntemi | `usvg` 0.48.1 ile normalize + `lyon_tessellation` 1.0.22 ile katman başına egui `Mesh` |

Beyin fırtınası sırasında agy (`gemini-3.8-flash`, `--effort high`) ile üç yön için örnek kahraman sahneleri üretildi; seçilen yönün örneği `.superpowers/brainstorm/agy/hero-C.svg` dosyasındadır (git dışı, yalnız referans).

## 1. Görsel sistem

### Paletler

- **Açık:** zemin `#FFF8EC`, yüzey `#FFFFFF`, ray `#FFE9C7`, kontur/metin `#2C3442`, mercan `#FF6B6B`, nane `#4ECDC4`, ayçiçeği `#FFC338`, şeftali `#FFA770`.
- **Koyu:** zemin koyu mürekkep (`#1E2230` civarı), yüzey bir ton açık, kontur/metin açık krem, aynı vurgular hafif düşük doygunlukta. Kesin değerler `src/theme.rs` içinde tanımlanır ve kontrast testinden geçer.

### Biçim kuralları

- Kontur 2,5–3 px (viewBox biriminde), yuvarlak birleşim/uç.
- Kartlar konturlu ve yuvarlak köşeli; ana düğme sarı hap; seçili ray çipi mercan.
- Mevcut tek renkli ray ikonları (`assets/icons/svg`, `src/vector.rs`) korunur.

## 2. Varlıklar ve üretim hattı

### Envanter

- Sahneler (`viewBox 0 0 480 300`): `assets/illustrations/{light,dark}/{overview_hero,scanning,results,cleaned,empty}.svg` → 10 dosya.
- İkon-karakterler (`viewBox 0 0 96 96`): `assets/icons/color/{light,dark}/<araç>.svg`, araç adları mevcut `assets/icons/svg` adlarıyla aynı (11 araç) → 22 dosya.

### Katman sözleşmesi

- Kök altında yalnız şu `<g id>` adları: `background`, `subject`, `actor`, `particles`, `sparkles`, `progress`. Her varlık en az `background` ve `subject` içerir; `scanning` ayrıca `actor` ve `progress` içerir.
- İzinli öğeler: `svg`, `g`, `path`, `circle`, `ellipse`, `rect`, `line`, `polyline`, `polygon`, `defs`, `linearGradient`, `radialGradient`, `stop`.
- Yasak: `text`, `image`, `use` dışı harici referans, `filter`, `style`, `animate*`, `script`, `foreignObject`. `use` yalnız belge içi `#id` için izinlidir.
- Boyut ≤ 16 KB.

### Üretim

- `tools/prompts/<tema>/<varlık>.txt`: stil, palet, katman sözleşmesi ve sahne tarifini içeren sabit promptlar.
- `tools/gen-illustrations.sh [varlık…]`: her prompt için
  `agy -p "$(cat prompt)" --model gemini-3.8-flash --effort high --disable-slash-commands`
  çalıştırır, çıktıdan ilk `<svg>…</svg>` bloğunu geçici dosyaya alır ve hızlı ön kontrol yapar (`xmllint --noout`, yasak öğe ve katman adı taraması, boyut). Geçerse hedef dosyaya yazar.
- Ön kontrol başarısızsa en çok 3 deneme; sonra önceki dosya korunur ve betik sıfır olmayan kodla çıkar.
- Nihai kapı Rust sözleşme testidir (`tests/illustration_contract.rs`, Bölüm 6); betik sonunda bu testi çalıştırır.
- agy yalnız geliştirme sırasında çalışır. SVG'ler repoya girer ve `include_str!` ile gömülür; uygulama çalışırken ağ kullanılmaz.

## 3. Çizim ve animasyon mimarisi

### Modüller

- `src/illustration/mod.rs` — genel API:
  - `enum SceneId { OverviewHero, Scanning, Results, Cleaned, Empty }`
  - `enum Illustration { Scene(SceneId), Character(ToolId) }`
  - `fn draw(ui: &mut Ui, rect: Rect, illustration: Illustration, motion: &MotionState)`; tema, mevcut `theme` modülünden okunur.
- `src/illustration/compile.rs` — `usvg::Tree` → katman başına `CompiledLayer { id, mesh: Mesh, bounds }`.
  - Dolgu `FillTessellator`, kontur `StrokeTessellator` ile üçgenlenir; düz renk köşe rengine yazılır.
  - Doğrusal gradyan: köşe konumunun gradyan eksenine izdüşümüyle köşe rengi. Radyal gradyan: durakların ortalama rengi.
  - Geometri viewBox biriminde, `(varlık, tema)` başına süreçte bir kez derlenir ve önbelleğe alınır. Çizimde yalnız afin dönüşüm uygulanır.
- `src/illustration/rig.rs` — saf fonksiyon `layer_transform(layer, t, state) -> (Affine, opacity)`:
  - `particles`: yukarı süzülme, döngü.
  - `sparkles`: faz kaydırmalı parlama/sönme.
  - `actor`: taramada sallanma, boşta nefes.
  - `progress`: gerçek ilerlemeye göre dolma (0–1'e sıkıştırılır, NaN → 0).
  - `Cleaned` sahnesinde tek seferlik pop girişi.
- `src/charts.rs` — veriye bağlı grafikler: disk doluluk halkası, temizlenebilir alan çubuğu, kategori dağılımı ve Sistem İzleme göstergeleri (mevcut `motion.rs` göstergeleri buraya taşınır). Geometri `lyon` ile üçgenlenir.

### Veri akışı

- Görünüm kendi durumunu `SceneId`'ye eşler. Örnek, Hızlı Temizlik: `Idle → OverviewHero/Empty`, `Scanning(p) → Scanning + progress p`, `Review → Results`, `Done → Cleaned`.
- Tema değişiminde (0,28 s) eski ve yeni tema mesh'leri opaklıkla çapraz geçer.
- Repaint yalnız görünür animasyon varken istenir: döngüsel hareket ~30 fps, tarama/giriş ~60 fps (`request_repaint_after`).
- **Hareketi azalt:** Ayarlar'da yeni tercih (`preferences.toml` → `reduce_motion`, `#[serde(default)]`), varsayılanı macOS "Reduce Motion" değerini izler; okunamıyorsa kapalı. Açıkken sahneler durağan, yalnız ilerleme güncellenir.
- Animasyon asla tarama, taşıma veya arka plan işi başlatmaz.

### Ekranlara etkisi

- Genel Bakış: ikon rayı aynı; üstte `OverviewHero`, altta 5 araç kartı ikon-karakterleriyle.
- Hızlı Temizlik, Yinelenenler, Fotoğraflar, Büyük/Eski dosyalar: durum sahneleri.
- Uygulamalar, Başlangıç, İstatistikler, Ayarlar: `Empty` sahnesi ve ikon-karakter başlıkları.
- Sistem İzleme ve İstatistikler: `charts` grafikleri.

## 4. Hata durumları

- Tüm gömülü SVG'ler `cargo test` içinde ayrıştırılıp üçgenlenir; geçersiz varlık testi kırar.
- Çalışma anında derleme başarısız olursa palet renginde sade yer tutucu çizilir ve hata bir kez günlüğe yazılır; uygulama çökmez.
- Üretim betiğinde başarısız çıktı yazılmaz; önceki geçerli dosya korunur.

## 5. Erişilebilirlik ve düzen

- Sahneler dekoratiftir; AccessKit'e tek açıklayıcı Türkçe ad verilir (örn. "Tarama sürüyor, yüzde 40"), odak almaz.
- Kartlar mevcut Türkçe etiketlerini korur.
- Metin/kontur kontrastı iki temada da WCAG AA (≥ 4,5:1); mevcut kontrast testi yeni paletleri kapsar.
- 320/390/1280 genişlikte sahne orantılı küçülür; 650 px altında sahne yüksekliği sınırlanır, kartlar tek sütuna düşer.

## 6. Test

Önce test: başarısız testi gör (RED), en küçük düzeltme, geç (GREEN), sonra tüm kapılar.

- `illustration::compile`: her varlık × tema için mesh boş değil, sınırlar viewBox içinde, zorunlu katmanlar mevcut.
- Sözleşme testi: yasak öğe yok, katman adları izinli, boyut ≤ 16 KB.
- `rig`: belirli zamanlarda beklenen dönüşümler; `progress` sıkıştırma; hareketi azalt kipinde sabit dönüşüm.
- `charts`: 0, %100 ve NaN girdilerinde geometri.
- `egui_kittest`: durum → sahne eşlemesi, AccessKit adları, dar/geniş düzende taşma yok.
- Kapılar: `rtk cargo test`, `rtk cargo fmt --check`, `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`.
- Görsel doğrulama: `rtk cargo run`, geçici HOME ile açık/koyu × dar/geniş ekran görüntüsü; tarama başlatılmaz.

## Kapsam dışı

Lottie veya harici animasyon formatı, çalışma anında agy çağrısı, radyal gradyanın tam doğrulukta çizimi, ray ikonlarının renklendirilmesi, yeni işlevsel özellikler.
