# Hareket, Buton ve Disk Haritası — Tasarım Belgesi

Tarih: 2026-10-17
Durum: Kullanıcı onaylı (2026-10-17, "onay"): 8 fazlı plan sayfası ve karar varsayılanları K1-A, K2-A, K3-A, K4-A
(tarayıcıda yalnız "Onaylıyorum" tıklandı, karar kartlarına dokunulmadı). Bu belge onaydan sonra yazıldı; spec incelemesi bekliyor.
Taban: `feature/tauri-migration` @ 968aedf (layout düzeltmeleri + Disk Haritası dahil). Çalışma dalı
`claude/hareket-buton-disk-haritasi`, worktree `.claude/worktrees/hareket-buton-disk-haritasi`.
Kapsam: Tauri arayüzü — `ui/index.html`, `ui/app.js`, `ui/diskmap.js`, yeni `ui/diskmap-logic.js`, `ui/assets/**` — ve
sözleşme/mantık testleri. Rust komut katmanı değişmez.
Kanıt: kodda ölçüm (§2) ve onaylanan etkileşimli plan sayfası (geçici; kararlar bu belgededir).

## 1. İstek ve kapsam

Kullanıcının isteği (özet): ekranların geçişi; buton aktivasyonları; buton sonrası geri dönüş/cevap animasyonları; disk
haritası görselliğine SVG eklenmesi; "hepsini seç" ve sol tık yerine doğrudan üstüne dokununca seçme. "Her şeyi bir faza ayır."

| İstek | Faz |
|---|---|
| Ekran geçişleri | 1 |
| Buton aktivasyonları (durumlar) | 2 |
| Buton sonrası geri dönüş / cevap animasyonları | 3 |
| Disk haritası SVG görselliği | 4 |
| Hepsini seç + dokununca seç (disk haritası) | 5 |
| Aynı davranışın diğer ekranlara yayılması | 6 (isteğe bağlı) |
| Zemin / kapanış | 0 / 7 |

İki bağımsız hat: **Hareket** (1 → 2 → 3) ve **Disk haritası** (4 → 5 → 6). Faz 0 ikisinin zemini, Faz 7 kapanışı.

Kapsam dışı (YAGNI):
- Yön-farkında geçiş (K4-B) ve çapraz solma (K4-C); View Transitions API (WebKit desteği garantisiz, düz WAAPI yeter).
- Canvas'ı koruyup yalnız çevreye SVG koymak (K2-B): yalnız Faz 4 performans bütçesi aşılırsa kullanıcıya dönüş seçeneği.
- Treemap'te içine girişte yakınlaşma (FLIP) animasyonu.
- Yeni çalışma zamanı bağımlılığı, ağ erişimi, telemetri; Rust komut katmanında değişiklik.
- Kalıcı silme; taşıma akışının onay adımını değiştirmek.
- Faz 6'nın uygulaması: şimdilik yalnız semantik tablosu (K3-A: G3'te ayrıca onay).

## 2. Mevcut durum (968aedf, kodda ölçüldü)

| Alan | Bulgu |
|---|---|
| Ekran geçişi | `switchView` (`app.js:915`) → `MacCareMotion.motionScreenTransition` (`app.js:562`): yalnız giriş (`viewSlideInSettle`, 290 ms, `index.html:401`); eski pane `hidden` ile anında kapanır. `notes/motion/motion-system.md` §2 #6'daki `direction` seçeneği uygulanmamış. Kenar çubuğu öğeleri zaten `transition-all` kullanıyor (11/11). |
| Buton durumları | `index.html`'de 93 `<button>` satırı (54'ü `shadow-[…]` gölgeli) + JS şablonlarında 11 (`app.js` 7, `diskmap.js` 4). `hover:` 99, `active:` ≈19, `focus-visible:` 0 kez geçiyor; global `:active` yok; `:disabled` stili yalnız `.maccare-disableable` (14 yer); `:focus-visible` kuralı yalnız `.maccare-switch`'te (3 px `#FF6B6B`). |
| Buton sonrası yanıt | `showResultMotion` (`app.js:770`): `app.js`'de 33, `diskmap.js`'de 3 çağrı. Başarı: ikon 2000 ms `check_circle`, kontur 2200 ms. `motionClean` (yalnız Uygulamalar akışı, `app.js:2869`) düğme içeriğini `innerHTML` ile "Taşındı ✓"ye çevirip 2600 ms sonra geri yazar (`app.js:507-518`). Hata: `animate-shake` + satır içi bant. Bant `role`'ü başarıda `status`, aksi `alert` (`aria-live` ile; mevcut davranış). Çalışırken yalnız `disabled` (soluklaşır): `setOverviewBusy` (1195), `setQcBusy` (1418), `setBrowserBusy` (1683), `setDupBusy` (2019), `setPhotosBusy` (2325), `diskmap.setBusy` (465). |
| Disk haritası görselliği | Treemap `<canvas id="dmCanvas">` (Canvas 2D: `draw`, `hitTest`); hero görseli `assets/icons/system_monitor.svg` (ödünç); tek SVG disk halkası (`#dmDiskRing`); tür ikonları Material Symbols fontu; boş durum metni canvas'a çiziliyor. |
| Seçim | Yalnız 16 px onay kutusu (`data-select`). Canvas tıklaması: klasör → içine gir, dosya/paket → seç; sağ tık → yukarı; Backspace/Esc. Hiçbir ekranda "Tümünü seç" yok. `selectable(node)` = yazılabilir kök ∧ korumasız ∧ `folded` değil. Arka uç çakışan (üst+alt) yolu "ağaçta bulunamadı" diye raporlar (veri kaybı yok) ama arayüz yanıltıcı hata bandı gösterir. |
| Etkin-pane sinyali | `.view-pane:not(.hidden)` kullananlar: `activePaneAnchor` (`app.js:329`), `showToast` (`app.js:818`), `diskmap.paneVisible` (`diskmap.js:603`). |
| Altyapı | CSP `script-src 'self'` (satır içi betik yok), `style-src 'self' 'unsafe-inline'`; `frontendDist: "ui"`. Tailwind statik derleme (`ui/assets/vendor/tailwind.css`; `content`: `index.html`, `app.js`, `diskmap.js`). `window.MacCareUI` köprüsü: `invokeTauri`, `invokeTauriDetailed`, `showInvokeError`, `showResultMotion`, `showToast`, `showConfirmModal`, `runScanFlow`, `resetScanFlow`, `formatBytes`, `escapeHtml`, `syncChipGroupActive`, `maybeShowTrashAccessHelp`, `motion`. Arka uç: `MAX_CHILDREN = 60`, `TOP_FILES = 50` (iç içe çocuklar da 60 ile sınırlı). |
| Testler | `tests/ui_contract.rs` yalnız `include_str!` ile statik sözleşme: `<script` sayısı 2 (satır 862–869), kimlik listesinde `dmCanvas` (satır 1097). Repoda Node ile çalışan test yok; `node --check` elle kullanılıyor. |

## 3. Onaylanan kararlar

| Karar | Seçim | Neden |
|---|---|---|
| K1 — tek tık | **A:** tek tık seç, çift tık gir | Finder alışkanlığı; satırın/karonun tamamı hedef. Elenenler: B (mevcut: klasör gir, dosya seç), C (seçim modu anahtarı). |
| K2 — treemap | **A:** SVG treemap + SVG varlıklar | Karo başına odak/aria/hover/seçim animasyonu; ikonlar tek sprite'tan. |
| K3 — Faz 6 | **A:** planda kalır, G3'te ayrıca sorulur | Disk haritası çekirdeği görülünce karar. |
| K4 — geçiş stili | **A:** Slide & Settle + çıkış solması | Mevcut dilin devamı, en küçük değişiklik. |

Plan sayfasından bilerek ayrılan noktalar (kodda doğrulandı):

1. **Yön-farkındalığı yok.** Sayfadaki "Yön" maddesi yalnız K4-B içindi; K4-A'da yapılmaz. `motion-system.md` §2 #6'daki `direction` ibaresi "uygulanmadı" diye işaretlenir.
2. **Kenar çubuğu için ek iş yok.** Öğeler zaten `transition-all`; sayfadaki "160 ms yumuşak geçiş" maddesi düşer.
3. **Karo gezinmesi roving tabindex.** Sayfadaki "Tab ile karolar arasında gezinilir", 60 Tab durağı erişilebilirlik regresyonu olurdu: harita tek Tab durağıdır, ok tuşlarıyla karolar gezilir (`role="listbox"` + `aria-multiselectable`).
4. **`showResultMotion` imzası geriye dönük uyumlu genişler** (4. isteğe bağlı parametre `{label, metrics}`). Sayfadaki "dokunulmadan" ifadesi: yalnız metrik taşıyan temizlik akışları (≈7 çağrı noktası; kesin liste Faz 3 envanterinde) seçenek geçer, kalan çağrılar aynen kalır. Çağrı sayısı tanım hariç 36'dır (sayfada 34 + 3: tanım satırı sayılmıştı).
5. **Bant `role=status/alert` zaten var** (`app.js:643-644`): Faz 3'te yeni iş değil, regresyon testidir.
6. **`.claude/launch.json`:** `ui-preview-worktree` girdisi silinen `ui-audit-disk-size-ff5329` yolunu gösteriyor; Faz 0'da yeni worktree'ye yönlendirilir.
7. **Saf mantık `ui/diskmap-logic.js`'e çıkarılır** (Node ile test edilebilmesi için); plan sayfasında yoktu. Karar §9'da.

## 4. Değişmezler (her faz)

1. **Tarama yalnız kullanıcı tıklamasıyla başlar.** `switchView`, geçiş ve yeni yardımcılar IPC/tarama çağırmaz (sözleşme testi).
2. **Taşıma:** yalnız kullanıcının seçtikleri, ayrı onaydan sonra, aynı aygıt Çöp Sepeti'ne; `trash_probe::open_trash` tek kapı. "Tümünü seç" onay adımını atlamaz; korunan, `folded` ve salt-okunur kök öğeler asla seçilmez.
3. **Sıfır Toast:** geri bildirim tetikleyicinin yanında (düğme durumu + satır içi bant); yüzen bildirim yok.
4. **Hareketi azalt çift kilidi:** `prefers-reduced-motion` ve `body.reduce-motion`. Her yeni animasyon anında son duruma geçer, sonsuz döngüler durur. WAAPI çağrıları `cachedReduceMotion`'ı kendisi denetler (CSS WAAPI'yi susturmaz).
5. **CSP:** satır içi betik ve olay işleyici özniteliği (`onclick=` vb.) yok; satır içi SVG ve `<use href="#…">` serbest.
6. **Koyu tema:** yeni her renk/gölge `html.dark` karşılığıyla gelir (ör. odak halkası `#FF6B6B` → `#FF8A8A`).
7. **Dil ve yerellik:** Türkçe metin, açıklayıcı aria etiketleri; ağ ve telemetri yok.
8. **Tailwind statik derleme:** yeni yardımcı sınıf eklenirse `ui/tw.config.js` başlığındaki komutla yeniden derlenir ve `tailwind.css` commit'lenir.
9. **Motion dili:** 2 px mürekkep konturu, sert ofset gölge, `--ease-spring|mechanical|smooth` token'ları; yeni keyframe adları mevcutlarla çakışmaz.

## 5. Faz tasarımları

### Faz 0 — Zemin ve taban çizgisi (S) · ◆ G1

- Dal/worktree oluşturuldu (968aedf'ten; ilk commit bu spec). Ana checkout'a doğrudan yazılmaz.
- `.claude/launch.json`: `ui-preview-worktree` → bu worktree'nin `ui/` dizini (port 8766 korunur).
- Taban kapıları: `rtk cargo test` (devir notunda 594 test / 30 suite), `rtk cargo fmt --check`,
  `rtk cargo clippy --all-targets -- -D warnings`, `rtk git diff --check`, her `ui/*.js` için ayrı `node --check` (bkz. §6 notu).
  Sayılar yeniden ölçülüp plana yazılır. Disk darsa `CARGO_INCREMENTAL=0`.
- Başlangıç görüntüleri: 11 ekran × {compact 800×600, wide 1280×800}; önizleme sunucusu + `window.__TAURI__` (IPC) taslağı.
  Yalnız kıyas içindir, commit edilmez (968aedf'ten yeniden üretilebilir).
- **Kabul:** dal ucu 968aedf'e dayanıyor; dört kapı yeşil, sayılar kayıtlı; 22 görüntü alındı.

### Faz 1 — Ekran geçişleri (M) · K4-A

Tasarım — sıralı çıkış → takas → giriş; `.hidden` anlamı bozulmaz:

```
switchView(viewId):
  updateNav(viewId)                       // kenar çubuğu etkin sınıfı ANINDA (tıklama hissi)
  if aynı ekran → dön (animasyon yeniden oynamaz)
  if exiting → pendingView = viewId; dön  // son hedef kazanır
  if reduce-motion veya aktif pane yok → swapTo(viewId) + giriş (şimdiki davranış)
  else exiting = true
       paneExit(from)  → .then:           // WAAPI: opacity 1→0, translateY 0→-4px, 70 ms, ease-in, fill forwards
         exiting = false; hedef = pendingView ?? viewId; pendingView = null
         swapTo(hedef)                    // mevcut gövde: hidden/flex, hash, scroll 0, h1 odağı, header başlığı
         exit animasyonunu cancel()       // yeni pane'e sızmasın
         motionScreenTransition(yeniPane) // mevcut giriş; viewSlideInSettle 290 → 230 ms
```

- Toplam ≤ 300 ms (çıkış 70 + giriş 230; ölçümle ayarlanır). `updateNav` her tıklamada çağrıldığı için kenar çubuğu her zaman son hedefi gösterir.
- Çıkış sürerken eski pane hâlâ **tek** görünür pane'dir; takas tek hamlede olur. Bu yüzden `.view-pane:not(.hidden)`'a dayanan üç yer (`activePaneAnchor`, `showToast`, `paneVisible`) yanılmaz.
- İlk yükleme/hash: çıkış yok; doğrudan takas + giriş.
- `switchView` gövdesi ve yeni yardımcılar `invoke`/tarama çağırmaz.
- **Dosyalar:** `ui/app.js` (`switchView`, `MacCareMotion.paneExit`), `ui/index.html` (süre), `notes/motion/motion-system.md` (§2 #6), `tests/ui_contract.rs`.
- **Testler (önce kırmızı):** statik sözleşme — `switchView` gövdesinde `invoke`/`scan` yok; `paneExit` ve `pendingView` var; `body.reduce-motion` kuralları korunuyor; giriş süresi 230 ms.
  Tarayıcı — 20 ardışık hızlı geçiş sonunda `.view-pane:not(.hidden)` sayısı = 1; ölçülen geçiş ≤ 300 ms.
- **Kabul:** yukarıdakilerin tümü; reduce-motion açıkken animasyon sınıfı eklenmez; başlık odağı ve sıfırlanan kaydırma korunur.

### Faz 2 — Buton aktivasyon durumları (M)

Tasarım — tek global CSS bloğu (`index.html` `<style>` içinde "(11) DÜĞME DURUMLARI"), işaretlemeyi yeniden yazmadan:

| Durum | Kural |
|---|---|
| Basma | Gölgeli düğmeler (`button[class*="shadow-["]`): `transform: translate(2px, 2px); box-shadow: none` (gölge 2–4 px arası değişir; 2 px ofset ölçülüp ayarlanır). Gölgesiz küçük düğmeler (ikon, çip, sekme, chevron): `transform: scale(.96)`. `:disabled` ve `[aria-busy=true]` iken yok. Geçiş `110ms var(--ease-smooth)`. |
| Hover | Mevcut `hover:` yardımcıları korunur. Global kural yalnız hover davranışı olmayan gölgeli düğmelere (`:not([class*="hover:"])`) 1 px yükselme ekler. |
| Klavye odağı | `:where(button, a, input, select, textarea, summary, [role="tab"], [tabindex]:not([tabindex="-1"])):focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px }`; `--focus-ring: #FF6B6B` (`html.dark`: `#FF8A8A`); `.maccare-switch` ile aynı renk. `h1[tabindex="-1"]` (programatik odak) halka almaz. `:where` sıfır özgüllük: yardımcı sınıflar ezebilir. |
| Devre dışı | `button:disabled { opacity: .5; cursor: not-allowed; box-shadow: none; transform: none }` — `.maccare-disableable:disabled` ile birebir; sınıf kaldırılmaz (geriye uyum). |
| Çalışıyor | `button[aria-busy="true"] { cursor: progress }`, `button[aria-busy="true"]:disabled { opacity: 1 }` (soluklaşmayı geçersiz kılar); `.material-symbols-outlined` gizlenir, yerine `::before` halka (14 px, `currentColor`, kendi `@keyframes btnBusySpin`, 700 ms). |

- JS kancası: `MacCareMotion.setButtonBusy(button, busy)` yalnız `aria-busy`'yi yönetir. `setOverviewBusy`, `setQcBusy`, `setBrowserBusy`, `setDupBusy`, `setPhotosBusy` ve `diskmap.setBusy` isteğe bağlı ikinci parametre `trigger` alır; verilirse tetikleyici düğmeye halka gelir, verilmezse eski davranış (yalnız soluklaşma). Hangi akışın tetikleyici geçeceği Faz 3 envanterinde belirlenir.
- Çalışırken ikinci tıklama: `disabled` zaten engeller; `disabled` kullanmayan akışlar için `aria-busy` koruması (`if busy → return`).
- **Dosyalar:** `ui/index.html`, `ui/app.js`, `ui/diskmap.js` (`setBusy`), `tests/ui_contract.rs`, `notes/motion/motion-system.md` (§3 CSS bloğu, §2 #11).
- **Testler (önce kırmızı):** sözleşme — `:active`, `:focus-visible`, `:disabled`, `[aria-busy="true"]` kuralları ve `--focus-ring` (açık+koyu) var; kural dosyada `outline: none` eklemiyor; gölgeli/gölgesiz iki kademe ayrı.
  Tarayıcı — Tab turunda her etkileşimli öğede halka (görüntü); basılı tutarak `:active` hesaplanmış stili; Tailwind `hover:translate-*` ile çakışma (titreme yok).
- **Kabul:** 93 + 11 düğme için tek kural kümesi; klavye halkası görünür; çalışırken ikinci tıklama IPC üretmez; reduce-motion'da basma yer değiştirmesiz (anında renk/gölge).

### Faz 3 — Buton sonrası yanıt animasyonları (M) · ◆ G2

Tasarım — düğme başına durum makinesi `idle → busy → success | error → idle` (`WeakMap<HTMLElement, {state, timer, orig}>`):

- `MacCareMotion.buttonBusy(btn, label?)`: `aria-busy="true"`, `data-state="busy"`; özgün etiket ve ikon saklanır; `label` verilirse etiket kısa metne döner ("Taşınıyor…").
- `MacCareMotion.buttonResult(btn, ok, {label, metrics})`:
  - Başarı: `data-state="success"`; mint dolgu süpürmesi (`background-size 0→100%`, 450 ms); etiket dönüşümü (90 ms çık / 150 ms gir); `metrics = {items, bytes}` varsa sayaç (520 ms, easeOutExpo) ve etiket `N öğe · X GB ✓`, yoksa `label` (varsayılan "Tamamlandı ✓").
  - Hata: `animate-shake`; etiket değişmez.
  - İkisi de `RESULT_HOLD_MS` sonra `idle`'a döner (etiket/ikon geri yüklenir).
- `MacCareMotion.buttonReset(btn)`: erken sıfırlama; yeni eylem başlarken önceki zamanlayıcı iptal edilir (tek zamanlayıcı).
- Etiket düğümü: düğmenin metin taşıyan son `<span>`'ı (yoksa düğme metni); ikon: ilk `.material-symbols-outlined`.
- `showResultMotion(triggerButton, ok, message, opts)`: `opts` isteğe bağlı `{label, metrics}`; gövde `buttonResult` + mevcut satır içi bant (`showInlineAlert`: `role`/`aria-live` davranışı aynen). `triggerButton` null ise yalnız bant. `motionClean` kart uçuşunu korur, düğme kısmını `buttonResult`'a devreder (iki paralel sistem kalmaz; `innerHTML` yedekleme/geri yazma kalkar).
- Sabitler tek yerde (`MacCareMotion` tepesi): `RESULT_HOLD_MS = 2400` (bugünkü 2000/2200/2600 yerine), `BAND_SUCCESS_MS = 4000`, `BAND_ERROR_MS = 4500` (mevcut değerler adlandırılır), `LABEL_OUT_MS = 90`, `LABEL_IN_MS = 150`.
- Düğme etiketi `aria-live` almaz: bant duyurur (çift duyuru olmaz).
- **Envanter (Faz 3'ün ilk görevi):** tüm `addEventListener('click', …)` işleyicileri taranır; `notes/motion/button-feedback-inventory.md` (yeni): düğme kimliği, süre sınıfı (anlık/uzun), geri bildirim (var / eklenecek / gerekmez + gerekçe). Bilinen adaylar (envanterde doğrulanır): disk haritası "İptal", seçimi temizle (anlık → gerekmez).
- **Dosyalar:** `ui/app.js` (`showResultMotion`, `MacCareMotion`), `ui/index.html`, `ui/diskmap.js` (3 çağrı), `notes/motion/motion-system.md` (§2 #12), `notes/motion/button-feedback-inventory.md`, `tests/ui_contract.rs`.
- **Testler (önce kırmızı):** sözleşme — `RESULT_HOLD_MS` kullanılıyor ve sonuç yollarında sabit `2000/2200/2600` kalmadı; `showResultMotion` `opts` alıyor; metrik taşıyan çağrılar `metrics` geçiyor; bant `role=status/alert` regresyonu; reduce-motion kuralları.
  Tarayıcı — başarı/hata sonrası düğme etiketi ve ikonu `RESULT_HOLD_MS` sonra özgün hâline döner (DOM eşitliği); art arda iki eylemde zamanlayıcı sızıntısı yok.
- **Kabul:** yukarıdakilerin tümü; envanterdeki her eylem için ya geri bildirim var ya gerekçeli "gerekmez" kaydı; reduce-motion'da yalnız renk + metin değişir.

### Faz 4 — Disk haritası SVG görselliği (L) · K2-A

Saf mantık — yeni `ui/diskmap-logic.js` (DOM'suz; tarayıcıda `window.MacCareDiskMapLogic`, Node'da `module.exports`):
`squarify` (mevcut kod aynen taşınır), `layoutCells(children, rect, opts)` (dış + iç hücre yerleşimi; iç hücre yalnız `w > 90 ∧ h > 60` dizinlerde, karo başına en çok `INNER_MAX = 24`), `keyOf`. `index.html` script sırası: `app.js`, `diskmap-logic.js`, `diskmap.js`.

Varlıklar:
- `ui/assets/icons/disk_map.svg` — hero (bugün `system_monitor.svg` ödünç); `#view-disk-haritasi` hero `<img>`'i bunu kullanır.
- `ui/assets/illustrations/disk_map_empty.svg` — "Bu klasörde yer kaplayan öğe yok" (treemap ve liste boşken).
- Tarama animasyonu: yalnız Disk Haritası `[data-scan-progress]` içinde `.scan-orb` yerine satır içi SVG ("karoların toplanması", 6 karo, 2.8 s döngü); diğer bölmelerin orb'u değişmez.
- Tür ikonu sprite'ı: `index.html` içinde gizli `<svg>`; 12 `<symbol id="dm-i-…">` (`dir`, `image`, `video`, `audio`, `document`, `archive`, `code`, `package`, `other`, `folded`, `lock`, `check`); stroke tabanlı, `currentColor`. Liste satırı, "Türler" sekmesi ve karolar tek kaynaktan kullanır; `diskmap.js`'teki Material Symbols `KIND_ICONS` kalkar.

Treemap (`<canvas id="dmCanvas">` → `<svg id="dmTreemap" role="listbox" aria-multiselectable="true" aria-label="Klasör ağırlık haritası">`):
- Karo: `<g class="dm-tile" role="option" aria-selected data-index tabindex="-1|0" aria-label="ad, boyut, yüzde[, korunan konum]">` — `rect.bg` (tür rengi; dizinler `#FFE9C7`), `clipPath` + etiket (eşikler bugünküyle aynı: ad için 56×20, boyut satırı için 62×46), tür ikonu, korunanlarda kilit rozeti, seçilide halka + onay rozeti. İç hücreler yalnız `rect`, `aria-hidden`.
- Odak: roving tabindex (tek Tab durağı); ok tuşları boyut sırasında gezer; Home/End; Enter girer; Backspace üst klasör; Esc seçimi temizler (mevcut). Space ile seçim Faz 5'te.
- Hover: CSS `:hover`; liste ile eşleme `is-hover` (mevcut); tooltip `#dmTooltip` fare konumunda (mevcut mantık).
- Giriş: `.dm-map.enter .dm-tile { animation: dmTileIn 400ms var(--ease-spring) backwards; animation-delay: calc(min(var(--i), 30) * 30ms) }`; reduce-motion'da kapalı.
- Yeniden çizim: `ResizeObserver` → `layoutCells` yeni boyutla + render; seçim ve odak korunur.
- Canvas kodu (`draw`, `drawCell`, `hitTest`, `truncateLabel`) kaldırılır.
- Performans bütçesi: 60 üst düzey + iç hücrelerle çizim < 16 ms (`performance.now()` ölçümü). Aşılırsa `INNER_MAX` düşürülür; yetmezse K2-B'ye dönüş kullanıcıya sorulur.
- **Dosyalar:** `ui/diskmap.js`, `ui/diskmap-logic.js` (yeni), `ui/index.html` (`#dmCanvas` → `#dmTreemap`, hero, sprite, script), `ui/assets/icons/disk_map.svg` + `ui/assets/illustrations/disk_map_empty.svg` (yeni), `tests/ui_contract.rs` (script sayısı 2 → 3 ve sırası; kimlik listesinde `dmCanvas` → `dmTreemap`), `tests/js/diskmap_logic.test.mjs` + `tests/ui_logic.rs` (yeni).
- **Testler (önce kırmızı):** Node — `squarify`: boş girdi → boş; tek öğe → tüm alan; alan toplamı dikdörtgen alanına ±ε eşit; sıfır boyutlu öğe atlanır; sabit girdide sabit çıktı. `layoutCells`: iç hücre eşikleri ve `INNER_MAX`. Sözleşme — sprite 12 sembol; `dmTreemap`/hero varlığı; `getContext('2d')` kalmadı.
- **Kabul:** yukarıdakilerin tümü; çizim < 16 ms; Tab ile haritaya girilip ok tuşlarıyla karolar gezilir, her `aria-label` ad + boyut + yüzde (+ "korunan konum"); dolu / tek öğe / boş klasör / korumalı durumlarında compact + wide görsel doğrulama; reduce-motion'da giriş kademesi ve tarama döngüsü yok.

### Faz 5 — Seçim: tümünü seç + dokununca seç (M) · K1-A · ◆ G3

Saf mantık (`ui/diskmap-logic.js`, Node ile test edilir):
- `isSelectable(node, writable)` = `writable ∧ !node.protected ∧ node.kind !== 'folded'` (mevcut `selectable`).
- `normalizeSelection(selection, candidates)` → `{selection, absorbed, blocked}`: aday, seçili bir atasının altındaysa **engellenir**; aday seçili torunları kapsıyorsa torunlar **emilir** (çıkarılır) ve aday eklenir.
- `selectAll(entries, writable, selection)` → `{selection, added, skippedProtected, absorbed}` (yalnız `isSelectable` olanlar; `normalizeSelection` üzerinden).
- `rangeSelect(entries, anchor, index, writable, selection)` — Shift+tık aralığı (seçilemeyenler atlanır).
- `selectionTotals(selection)` → `{count, bytes}` (normalize küme; çift sayım yok).

Arayüz davranışı:
- Satır/karo **tek dokunuş** (`event.detail === 1`) = seç/bırak; **çift tık** (`detail >= 2`) = klasöre gir (dosya ve pakette yok); Enter = gir; Space = seç/bırak; Shift+tık = aralık; ⌘A = tümünü seç (disk haritası görünürken ve odak girdi alanında değilken); Esc = temizle (mevcut).
- Hedef: satırın tamamı (≥ 44 px), karonun tamamı; `touch-action: manipulation`. Satırdaki onay kutusu, chevron ve "Finder'da göster" düğmeleri kendi işlevini görür ve olayı durdurur. Chevron her zaman görünür (çift tık bulmak zorunda değil).
- Liste başlığı: `#dmSelectAll` üç durumlu onay kutusu + "Tümünü seç (N)" + "Seçimi temizle"; N = yüklü seçilebilir öğe sayısı. Liste kırpılmışsa (`childCount` > yüklü) not: "Yalnız yüklü N öğe seçilir; tümü için 'Tüm öğeleri göster'". "Türler" sekmesinde başlık gizli; "Büyük Dosyalar" sekmesinde üst dosyalar listesine uygulanır. İpucu metni: "Çift tık: içine gir".
- Özet: `#dmSelectionSummary` (`aria-live="polite"`) normalize kümeden: `Seçili: N öğe · X`.
- Geri bildirim (Sıfır Toast, `showInlineAlert` tipi `warning`): engellenen seçim ("'Movies' zaten seçili; alt öğe ayrıca seçilemez"), emilme ("2 alt öğe üst klasöre katıldı"), korunan öğe ("Korunan konum: seçilemez, taşınamaz") + karo/satır sarsıntısı (reduce-motion yoksa).
- Seçim animasyonu: halka + onay rozeti `pulPop` (mevcut keyframe), satır arka planı 150 ms geçiş; reduce-motion'da anında.
- **Güvenlik:** taşıma `trashSelected`'in ayrı onay penceresinden geçer (ilk 20 yol + toplam boyut — mevcut); seçili öğe ≥ 100 ise `warningText`: "Çok sayıda öğe seçili (N). Listeyi gözden geçirdiğinizden emin olun." Arka uç `trash_disk_map_items` değişmez; normalizasyon yanıltıcı "ağaçta bulunamadı" bandını önler.
- **Dosyalar:** `ui/diskmap.js`, `ui/diskmap-logic.js`, `ui/index.html` (liste başlığı), `tests/ui_contract.rs` (`dmSelectAll`), `tests/js/diskmap_logic.test.mjs`, `notes/motion/motion-system.md` (§2 #13).
- **Testler (önce kırmızı):** Node — `selectAll` korumalı/`folded`/salt-okunur kökte hiçbir öğe seçmez; engelle/emil; aralık seçimi; `selectionTotals` çift saymaz; üst klasör emilince toplam bayt üstünkini sayar. Sözleşme — `dmSelectAll` kimliği ve "Tümünü seç" etiketi; satır içi olay işleyici yok.
  Tarayıcı — tek tık seçer, çift tık girer; seçimden sonra onay penceresi yine açılır; Tab/Space/⌘A/Esc/ok tuşları; seçim yokken taşı düğmesi devre dışı.
- **Kabul:** yukarıdakilerin tümü; "Tümünü seç" hiçbir koşulda korunan/`folded`/salt-okunur öğeyi seçmez; onay adımı atlanmaz.

### Faz 6 — Diğer ekranlara yayma (S–M, isteğe bağlı) · K3-A: G3'te ayrıca sorulur

Faz 5'in "satıra dokununca seç" deseni küçük bir yardımcıya çıkarılır; her ekran kendi anlamıyla (koddan doğrulandı):

| Ekran | "Tümünü seç" ne yapar | Not |
|---|---|---|
| Hızlı Temizlik | 3 kategori kutusunu seçer | Boş kategori devre dışı kalır |
| Genel Bakış | Sonuç listesindeki kategorileri seçer | `data-category` girişleri |
| Fotoğraflar | Görünen fotoğrafları seçer (`photoSelection`) | Taşıma yine ayrı onayla |
| Tarayıcı | Yalnız temizleme kutuları (önbellek, geçmiş) | "Çerezleri koru" anahtarlarına dokunmaz |
| Çift Dosyalar | Tüm grupları dahil eder (`data-include`) | Her grupta "saklanacak" kopya (radyo) hep dışarıda kalır |
| Uygulamalar (artık dosyalar) | Zaten toplu anahtar (`appLeftoverToggle`) | Yeniden yazma yok; yalnız satır dokunuşu |
| Başlangıç | — | Salt okunur envanter; seçim yok |

Kabul: ekran başına kısa semantik testi (yalnız güvenli kutular seçilir); yeni davranış hiçbir ekranda taşıma onayını atlamaz; ekran başına compact/wide görüntü. Ayrıntılı tasarım G3'te onaylanırsa ayrıca yazılır.

### Faz 7 — Kapanış (S) · ◆ G4

- Dört kapı + `node --check`; Faz 0'daki başlangıç görüntüleriyle karşılaştırmalı son tur (11 ekran × compact/wide). "Sonra" görüntüleri `docs/validation/2026-10-17-hareket-buton-disk-haritasi/` altına JPG olarak commit'lenir (Disk Haritası doğrulamasıyla aynı düzen).
- Tailwind yeniden derlenip `git diff --quiet ui/assets/vendor/tailwind.css` ile güncelliği kanıtlanır.
- Doküman: `notes/motion/motion-system.md` (§2: #6 çıkış eklendi, `direction` işareti; yeni #11 Buton durumları, #12 Sonuç yanıtı, #13 Seçim; §3 CSS bloğu ve §4 JS API güncel), `AGENTS.md` "Current handoff" ve `notes/session-logs/2026-10-08-maccare-handoff.md`; `.claude/launch.json` temiz.
- Yerel pencere: ekran kaydı izni yoksa ajan doğrulayamaz; kullanıcıya kısa kontrol listesi verilir (compact/wide, koyu mod, VoiceOver, ⌘A, çift tık, Tab halkası). Hedef WebKit yeni (macOS 26); yine de gerçek pencere doğrulaması kullanıcıdadır.
- Paket (`tauri build` → `/Applications/MacCare.app`) yalnız kullanıcı isterse; makineye kurduğu için ayrıca sorulur.

## 6. Test ve doğrulama stratejisi

1. **Rust sözleşme testleri** (`tests/ui_contract.rs`, `include_str!`): her fazda önce kırmızı, sonra yeşil.
2. **Node saf-mantık testleri** (`tests/js/diskmap_logic.test.mjs`, `node --test`): `squarify`, `layoutCells`, seçim fonksiyonları. Rust tarafında `tests/ui_logic.rs` bunu çalıştırır; böylece `cargo test` tek kapı kalır. Node yoksa test **kırmızı** olur (sessiz atlama yok). → karar §9.
3. **Tarayıcı doğrulaması:** `.claude/launch.json` `ui-preview*` + IPC taslağı; Browser bölmesi/Playwright. Her faz sonunda compact (800×600) ve wide (1280×800) görüntü; hareket için hızlı tıklama ve durum geçişi senaryoları; kanıt = görüntü + ölçüm notu.
4. **Yerel pencere:** kullanıcıya bırakılır (ekran kaydı izni olursa CUA).

Kapılar (her faz sonunda, AGENTS.md): `rtk cargo test` · `rtk cargo fmt --check` · `rtk cargo clippy --all-targets -- -D warnings` · `rtk git diff --check` · her `ui/*.js` için ayrı `node --check`.

`node --check` yalnız ilk dosyayı denetler: ikinci argümanı betik argümanı sayar ve geçersiz ikinci dosyada bile 0 döner (2026-10-17'de doğrulandı). Bu yüzden döngüyle dosya başına çağrılır: `for f in ui/*.js; do node --check "$f" || exit 1; done`.

## 7. Çalışma düzeni ve onay durakları

- AGENTS.md: keşif → araştırma → plan → kodlayıcı → test → inceleme. Dosya sahipliği açık; `app.js`, `index.html`, `diskmap.js` paylaşılan dosyalardır: aynı anda tek ajan düzenler.
- Uygulama planı tek dosyada, faz bölümleri halinde yazılır (`docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`; önceki planların düzeni); Faz 6 yalnız G3'te onaylanırsa eklenir.
- Her faz ayrı Conventional Commit'lerle (`feat(ui): …`, `test: …`, `docs: …`); ilgisiz değişiklik commit'lenmez. İnceleme bulguları zorunlu iştir (nonblocking karar SDD defterinde).
- Onay durakları: **G1** Faz 0 sonu · **G2** Faz 3 sonu · **G3** Faz 5 sonu (+ Faz 6 kararı) · **G4** Faz 7 sonu. Durakta kısa rapor + görüntüler; kullanıcı "devam" demeden sonraki faza geçilmez.
- Çalışma `claude/hareket-buton-disk-haritasi` worktree'sinde yapılır; ana checkout'a yazılmaz. Worktree oturum ortasında silinebildiği için (2026-10-17'de yaşandı) her faz commit'lenerek ilerler.

## 8. Riskler

| Risk | Önlem |
|---|---|
| Global düğme CSS'i 93 + 11 düğmeyi etkiler (görsel regresyon) | 22 görüntülük başlangıç karşılaştırması; `:where` ile düşük özgüllük; gölgeli/gölgesiz iki kademe; özgüllük testi |
| SVG DOM maliyeti | < 16 ms bütçesi; `INNER_MAX`; aşılırsa K2-B'ye dönüş kullanıcıya sorulur |
| Tek tık anlamı değişiyor (klasör: gir → seç) | K1-A kullanıcı kararı; chevron hep görünür; liste başlığında "Çift tık: içine gir" ipucu |
| Çıkış animasyonunda hızlı gezinme | `exiting` + `pendingView` (son hedef kazanır); `.hidden` anlamı korunur; 20 geçiş testi |
| Etiket dönüşümü DOM sızıntısı | WeakMap'te özgün etiket/ikon; tek zamanlayıcı; erken reset; DOM eşitliği testi |
| `:active` global kuralı Tailwind `hover:translate-*` ile titreşir | `:active` yalnız `:disabled`/`[aria-busy]` dışında; gerçek tarayıcıda basılı tutma testi |
| Node test altyapısı yeni | §9 kararı; Node yoksa kırmızı |
| Yerel pencere doğrulanamaz | Faz 7 kullanıcı kontrol listesi |

## 9. İncelemede onayınızı bekleyen karar

**Node saf-mantık testleri.** Seçim mantığı (taşıma akışını besler) ve `squarify` için gerçek birim testi istiyorum; repoda bugüne kadar yalnız `include_str!` sözleşme testleri var ve Node ile çalışan test yok. Öneri: `ui/diskmap-logic.js` + `tests/js/diskmap_logic.test.mjs` (`node --test`), `tests/ui_logic.rs` ile `cargo test` içinden çağrılır; Node yoksa kırmızı. Node zaten elle kullanılıyor (`node --check`, npx önbelleğindeki Tailwind/Tauri CLI). Reddederseniz: seçim mantığı yalnız sözleşme testi + tarayıcı doğrulamasıyla kanıtlanır (daha zayıf kanıt).

**Karar (2026-10-17):** Kullanıcı Node saf-mantık testlerini onayladı ("Node testleri olsun").

## 10. Düzeltmeler (plan provasında bulundu, 2026-10-17)

Planın her yaması bir prova kopyasında uygulanıp tarayıcıda ölçüldü; aşağıdaki sapmalar bu belgenin ilgili bölümlerinin **yerine geçer**. Kararlar K1–K4 ve §4 değişmezleri aynen geçerlidir.

| # | Bölüm | Spec'te | Uygulanan | Neden |
|---|---|---|---|---|
| 1 | Faz 0 | `ui-preview-worktree` worktree'nin `ui/` dizinini sunar; IPC taslağı commit edilmez | `ui-preview-worktree` bu worktree'nin **kökünü** önbelleksiz `tools/ui-preview-server.py` ile sunar; IPC taslağı `tools/ui-preview-stub.js` **commit edilir** (görüntüler edilmez) | taslak aynı kökten `/tools/ui-preview-stub.js` olarak yüklenir; önbelleksiz yanıt düzenlenen betiğin her yüklemede yeniden okunmasını garanti eder |
| 2 | Faz 0 | 594 test / 30 suite | 594 test / **29 suite** (`rtk cargo test` özeti) | AGENTS.md'deki sayım farklı ölçüyordu; plan RTK özetini esas alır |
| 3 | Faz 1 | Çıkış 70 ms, giriş 230 ms | Çıkış **50 ms**, giriş **200 ms** | Ölçülen toplam 266–292 ms ≤ 300 ms; 70/230 ile ölçüm ≈ 330 ms'ye çıkıyordu |
| 4 | Faz 2 | CSS bloğu "(11) DÜĞME DURUMLARI" | "**(14)** DÜĞME DURUMLARI" | (11)–(13) numaraları dosyada dolu |
| 5 | Faz 2 | "Çalışıyor": `::before` halka + `btnBusySpin`; `setXBusy(…, trigger)` parametresi | `MacCareMotion.setButtonBusy(button, busy, label)`: özgün HTML `WeakMap`'te saklanır, genişlik kilitlenir, dönen `refresh` ikonu + `.maccare-btn-label` yazılır; `busy=false` birebir geri yazar. `setXBusy` imzaları değişmez | 5 yinelenen elle `innerHTML` değişimi + Uygulamalar akışı + Disk Haritası tek yardımcıya indi; ayrı CSS halkaya gerek kalmadı |
| 6 | Faz 2 | Hareketi azalt: "basma yer değiştirmesiz" (kuralı tanımlanmamıştı) | `prefers-reduced-motion` ve `body.reduce-motion`: hover/basma `transform: none`, gölgesiz düğmede `brightness(0.92)` | kabul ölçütü açıkça istiyor; küresel 0,001 ms kuralı yer değiştirmeyi kaldırmıyor, yalnız hızlandırıyor |
| 7 | Faz 3 | `buttonBusy`, `data-state="busy"`, `LABEL_OUT_MS` 90 ms / `LABEL_IN_MS` 150 ms | `setButtonBusy` (yalnız `aria-busy`), `data-state` yalnız `success`; etiket çıkışı yok, yalnız `btnLabelIn` 150 ms; sabitler `RESULT_HOLD_MS`, `BAND_SUCCESS_MS`, `BAND_ERROR_MS`, `COUNT_UP_MS` | tek durum makinesi; tek yönlü giriş yeterince yumuşak, DOM zamanlaması sadeleşti |
| 8 | Faz 3 | — | `setButtonBusy(btn, false)` sonuç (`success`) gösterilirken etkisizdir; hata sonucunda düğme boşta durumuna döner (başarı hiçbir yolda gösterilmez) | savunmacı: çağrı sırası değişirse sonuç silinmesin |
| 9 | Faz 4 | Karo eşikleri ad 56×20, boyut satırı 62×46; iç hücreler yalnız `rect`; `.dm-map.enter`; tarama orb'unun yerine SVG | Ad 56×20; boyut satırı `h ≥ 36` ve iç hücre yoksa; iç hücreler iç içe `<svg>` (kırpılmış etiketli); `#dmTreemap.enter`; tarama SVG'si `.dm-scan` | iç hücre adları (canvas'ta vardı) kaybolmasın; eşikler gerçek karolarda ölçüldü |
| 10 | Faz 4 | — | Tailwind yeniden derlendi: eklenen `.h-6 .h-auto .w-6 .ease-in`, düşen `.h-3.5 .w-3.5 .border-[#4ECDC4]` | yeni yardımcı sınıflar (§4 madde 8) |
| 11 | Faz 5 | Çift tık klasöre girer | Çift tığın ilk tıkı klasörü seçmişti: girmeden **geri alınır** (`tapUndo`) | aksi hâlde içeride seçilen dosya "seçili üst klasörün içinde" diye reddediliyordu |
| 12 | Faz 5 | İpucu "Çift tık: içine gir"; bant metinleri örnek | İpucu "Tek tık seçer · çift tık klasöre girer"; salt-okunur kökte ayrı mesaj "Bu disk yalnız analiz için açık: taşıma kapalı" | salt-okunurda "korunan" demek yanıltırdı |
| 13 | Faz 3 | `notes/motion/button-feedback-inventory.md`: düğme başına satır | Gruplanmış envanter (68 işleyici: 9 tarama + 7 taşıma + kalan gruplar); 4 düğme Faz 6 adayıydı (F3b'de durum makinesine alındı, #21 ile değişti) | düğme başına 100+ satır bakım yükü |
| 14 | Plan | Belgeler Faz 7'de | Her faz kendi doküman commit'ini taşır (`motion-system.md` §7 alt bölümleri); Faz 7 yalnız devir notları ve görüntüler | commit'ler yeşil ve küçük kalır |
| 15 | Faz 1 | Sözde kodda "aynı ekran → dön" denetimi `exiting` denetiminden ÖNCE; `cancel`, ardından giriş | "Aynı ekran" denetimi `exitingPane` denetiminden SONRA; giriş `swapToView` içinde başlar, `cancel` takastan sonra gelir (#18 ile değişti: takastan önce) | Spec sırasıyla A→B çıkışı sürerken A'ya tıklamak B'ye giderdi (kenar çubuğu A gösterirken). A→B→A'da A'nın girişi önce `cancel` ile atlanıyordu; #18 ile düzeltildi (Faz 1 incelemesi) |
| 16 | Faz 1 | §4 madde 4: "WAAPI çağrıları `cachedReduceMotion`'ı kendisi denetler" (bayrağın işletim sistemi tercihini de içerdiği varsayılmıştı) | `MacCareMotion.setReduceMotion` etkin bayrağı **uygulama tercihi YA DA işletim sistemi tercihi** olarak kurar (`osReducesMotion`); kayıtlı `reduceMotion: false` artık işletim sistemini ezmez. JS ile sürülen tüm animasyonlar (Faz 3 sayacı ve sarsıntı dahil) bu bayrağı kullanır | JS ile sürülen animasyonlar CSS `@media`'ya bakmaz; `get_preferences` varsayılanı `false` olduğundan yükleme sonrası bayrak işletim sistemi ayarını eziyordu (Faz 1 incelemesi; `v1b` ile sınanır) |
| 17 | Faz 1 | — | `paneExit` `animate()` fırlatsa da çözülür (try/catch); `swapToView` `shownViewId` tutar ve `hashchange` dinleyicisi kendi adres yazımının yankısını yok sayar | çıkış sürerken gelen bayat yankı son tıklamayı eziyordu; `animate()` fırlatırsa gezinme kalıcı kilitleniyordu (Faz 1 incelemesi; `v1b` ile sınanır) |
| 18 | Faz 1 | Sözde kodda çıkış her zaman oynar; `cancel`, takastan sonra | Giriş sürerken (`animate-view-settle`: ≈ 200 ms, `animationend` gelmezse en çok 400 ms) ayrılınca çıkış oynatılmaz, doğrudan takas olur; çıkışın `fill: forwards` izi takastan ÖNCE temizlenir | WAAPI çıkışı CSS girişinin üstüne binip bir kare tam opaklığa parlatıyordu; A→B→A'da A'nın yeni girişi `cancel` ile iptal oluyordu; takas fırlatırsa iz kalıcı opaklık 0 bırakırdı (Faz 1 kalite incelemesi; `v1c` ile sınanır) |
| 19 | Faz 2 | Düğme durum kuralları (14) tek başına yeter; koyu temada "diğer kurallar aynı" | Koyu temada basılan/devre dışı düğmenin gölgesi `html.dark button… { box-shadow: none !important; }` ile kalkar; devre dışı düğme hover'da da basılmaz ve gölgesi geri gelmez (`button:disabled:hover`, koyuda `html.dark button:disabled:hover`); "çalışıyor" imleci `disabled` ile birlikte de `progress` (`button[aria-busy="true"]:disabled`); `focus:outline-none` yardımcı sınıfı klavye halkasını kapatamaz; `.btn-pulse` basma dönüşümünü ezmez; geniş gölgesiz düğmeler (`.flex-1`, `.w-full`) ölçeklenmez; etiketli "çalışıyor" içeriği `inline-flex` ve 8 px aralıklı; anahtar halkası `--focus-ring` | Koyu gölge kuralları `!important`, `.maccare-disableable:disabled` özgüllüğü, Tailwind `hover:*` ve `focus:outline-none` yardımcıları ve CTA nabzı animasyonu (14)'ün kurallarını eziyordu; odak kuralı `:where(…)` içinde olsa da `:focus-visible` (0,1,0) özgüllük taşır: tek sınıflı yardımcıları kaynak sırasıyla geçer, `focus:outline-none` (0,2,0) ezer (Faz 2 spec ve kalite incelemeleri; `v2b` ile sınanır). Düzeltme yalnız CSS |
| 20 | Faz 3 | Sonuç yanıtı düğmede (mint dolgu + sayaç) ve satır içi bantta; bant yerleşimi mevcut sistemden gelir | Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır (`section:has(> .maccare-inline-alert)` → `flex-wrap: wrap`, bant `grid-column: 1 / -1`; #21 ile değişti: genel kural kaldırıldı, dört tarama kartı işaretlemede sarmalı) | Önceden vardı (968aedf'te de): Hızlı Temizlik kartında 800 px genişlikte bant 108 × 140 px dikey şeride sıkışıp mesajı harf harfe bölüyordu; Faz 3 görsel kontrolünde bulundu, `v3` `bandOwnRowCompact` ile sınanır |
| 21 | Faz 3 | Sonuç yanıtı: koyu temada okunur yazı (§4.6); "kart uçuşu aynen kalır"; elle yazılmış dört düğmeye dokunulmaz (#13); bant yerleşimi genel `flex-wrap` kuralıyla (#20) | Koyu temada `html.dark button[data-state="success"]` yazıyı `!important` verir; `motionClean` `animationend`'i yalnız kartın kendisinden kabul eder (uçuş 620 ms); `trashMeasureBtn`, `trashOpenBtn`, `sysMonitorRefreshBtn` ve `settingsSaveBtn` `setButtonBusy`/`buttonResult` kullanır (Faz 6 adayı kalmadı); genel `flex-wrap` ve `grid-column` kuralları ile bandın `flex-basis: 100%` bildirimi kalktı, dört yatay tarama kartı (Hızlı Temizlik, Tarayıcı, Uygulama, Başlangıç) `flex-wrap`, metin bloğu `flex-1 min-w-0` alır; sayaç düğme genişliğini son etiketle kilitler, ara etiketlerde birimi son değerinki tutar (`formatBytes(bytes, unitBytes)`), rakamlar eşit genişliktedir (`font-feature-settings: "tnum"`) ve ilerleme eksiye düşmez (F3c); başarı içeriği "çalışıyor" içeriğiyle aynı yerleşim kuralını kullanır; Finder halkası ve dolgu birlikte çalışır | Koyu tema yardımcı sınıfları `!important` renk veriyordu (kontrast 1,11:1); içteki düğmenin animasyonları kabarıp uçuşu 620 ms yerine ≈ 145 ms'de kesiyordu; elle yazılmış düğmelerde bekletme sürerken yeniden basılınca iki yedek birbirinin geçici içeriğini yakalayıp etiketi kalıcı bozuyordu; genel `flex-wrap` tetikleyici düğmeyi 1080 px'te −524/+36 px sıçratıyor ve Disk Haritası liste bölümünü ikinci sütuna bölüyordu (Faz 3 spec uyum ve kalite incelemeleri; `v3b` ile sınanır) |
