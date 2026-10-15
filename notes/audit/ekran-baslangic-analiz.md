# Ekran Denetimi: Başlangıç (view-baslangic)

Tarih: 2026-10-14
Rol: Bağımsız ön yüz denetçisi (salt-okunur analiz; kod değişikliği yok)
Kapsam: `ui/index.html` (1113–1160. satırlar arası bölme), `ui/app.js` (1194–1270. satırlar arası `initStartupControls` + ortak yardımcılar), kontrat kaynağı olarak `src/tauri_commands/system.rs`, gereksinim kaynağı olarak `notes/session-logs/2026-10-14-fe-yonlendirmeleri.md` (GÜNCELLEME 2 madde 1 ve GÜNCELLEME 3).

## 1. Tıklanabilir Öğe Envanteri

| Öğe | id | Statik handler | Dinamik? | Beklenen yanıt | Durum |
|---|---|---|---|---|---|
| "Başlangıç Öğelerini Tara" butonu | `startupScanBtn` (index.html:1129) | EVET — `addEventListener('click')` app.js:1204 | Hayır | Buton "Taranıyor..." spinner → IPC `scan_startup` → badge "N Öğe Bulundu" + satır listesi + başarı toast | ÇALIŞIYOR |
| "Finder'da Göster" satır butonu | YOK (id'siz; `.startup-reveal-btn` sınıfı + `data-path`) | Kısmen — listener'lar render SONRASI `querySelectorAll().forEach` ile satır başına ekleniyor (app.js:1250–1266) | EVET — her tarama sonucu satırı template ile üretiliyor (app.js:1234–1248) | "Açılıyor..." spinner → IPC `open_in_finder({path})` → "Finder'da gösterildi: X" / "Dosya açılamadı" / "Bağlantı yok" toast | ÇALIŞIYOR |
| Nav linki "Başlangıç" (bölme dışı, ekran girişi) | YOK (`data-view="baslangic"`, index.html:252) | EVET — navItems forEach klik + `hashchange` (app.js:294–300, 323–328) | Hayır | `#baslangic` hash'i açılır, bölme görünür olur | ÇALIŞIYOR |
| "Salt-Okunur Denetim" çipi (index.html:1123) ve "Salt-Okunur Güvenli Denetim" bilgi kutusu (1137–1143) | YOK | Hayır | Hayır | Tıklanamaz; bilgilendirme amaçlı (bilinçli tasarım) | N/A |

**Sayım:** Bölme içinde 2 tıklanabilir öğe tipi; 1'i id'li (`startupScanBtn`), 1'i id'siz (dinamik `.startup-reveal-btn` — satır sayısı kadar üretilir). Checkbox/radio/label/switch yok (ekran tasarımı gereği; GÜNCELLEME 2 "başlangıç aç/kapa bilinçli olarak YOK").

## 2. Handler Doğrulaması

- `startupScanBtn`: gerçek `addEventListener` var (app.js:1204). `initStartupControls()` DOMContentLoaded üzerinde çağrılıyor (app.js:315); script body sonunda yüklendiğinden (index.html:1560) DOM hazır. Taranırken `disabled = true` ile çift tarama korumalı; `invokeTauri` hata fırlatsa bile içerde yakalanıp `null` döndüğünden buton her koşulda eski haline döner.
- Dinamik satırlar: event **delegation yok**; ancak listener'lar `container.innerHTML` atamasından hemen sonra aynı fonksiyon içinde satır satır ekleniyor (app.js:1250). Bu desen çalışır — "TIKLANMAZ (P0)" kriteri (render edilirken listener eklenmemesi) gerçekleşmiyor. Yeniden taramada eski DOM çöpe gider, yeni butonlara yeniden bağlanır; sızıntı yok.
- `escapeHtml`/`escapeAttr` label, kind ve path üzerinde kullanılıyor (app.js:1238–1243); `data-path` özniteliği `getAttribute` ile okunduğunda tarayıcı çözümlediği için path doğru şekilde geri döner. XSS yüzeyi yok.

## 3. DOM / Alan Doğrulaması

| JS tarafında erişilen id/alan | HTML/DTO karşılığı | Sonuç |
|---|---| VAR |
| `startupScanBtn`, `startupListContainer`, `startupCountBadge` | index.html:1129, 1154, 1152 — hepsi tekil | VAR |
| `toastRoot` (showResultMotion) | index.html:1557 | VAR |
| `res.items[].label/path/kind` | `StartupItemDto` (system.rs:12–16, serde camelCase; alanlar tek kelime) | EŞLEŞİYOR |
| `res.issues` | `StartupScanDto.issues` (system.rs:22) — DTO'da VAR ama FE hiç okumuyor | EŞLEŞMİYOR (bkz. P1-1) |
| `revealRes.ok` | `FinderOpenDto.ok` (system.rs:34) | EŞLEŞİYOR |
| `invokeTauri('open_in_finder', { path })` | `pub fn open_in_finder(path: String)` (system.rs:116) — arg adı birebir | EŞLEŞİYOR |

Komut kaydı: `scan_startup` ve `open_in_finder` `main.rs` `generate_handler` listesinde (main.rs:42, 44); `tests/ui_contract.rs:75,77` kaydı testle kapılı. `scan_startup` yalnızca okuma yapar (`startup::scan_standard` → cap-std yetenekli dizin açışı, symlink red — system.rs:104–107, startup.rs:97–124).

## 4. Görünür Yanıt Yolları

- **Tarama, IPC başarı:** badge güncellenir + satırlar render edilir + `showResultMotion(scanBtn, true, ...)` başarı toast (GÜNCELLEME 3 şartına uygun: check_circle pop-in, yeşil kenar, aria-live polite, reduceMotion saygılı).
- **Tarama, IPC-null (web önizleme / pencere yok):** toast "Bağlantı yok: bu eylem uygulama penceresinde çalışır" + container'da hata kartı — sahte başarı YOK, requirement ile uyumlu.
- **Tarama, IPC throw:** `invokeTauri` içinde yakalanır → `null` → aynı "Bağlantı yok" yolu.
- **Finder, başarı / ok:false / null:** üç yol da toast ile yanıt verir. Yanıtsız yol YOK.

## 5. Özel Odak (bildirilen hata)

1. **`startupScanBtn` → `scan_startup` çağırıyor mu?** EVET — app.js:1209; komut backend'de kayıtlı ve testle kapılı.
2. **Liste satırları + Finder butonları dinamik render ediliyor mu?** EVET — app.js:1234–1248 (template) ve 1250–1266 (listener bağlama).
3. **Salt-okunur uyarı korunuyor mu?** EVET — hero çip "Salt-Okunur Denetim" (index.html:1123) + bilgi kutusu Sistem Ayarları > Genel > Giriş Öğeleri yönlendirmesi içeriyor (1141); ekranda aç/kapa/sil eylemi yok; backend de yalnızca okur. AGENTS.md "startup inventory read-only" kuralına uyumlu.

## 6. Bug Listesi

### P0
Yok. Bildirilen semptomun (buton ölü / liste gelmiyor) mevcut çalışma ağacındaki kodda karşılığı yok: buton bağlı, komut kayıtlı, satırlar ve listener'lar üretiliyor. En olası açıklamalar: bayat bir derlemede bakılmış olması ya da tarayıcıda web önizlemede açılmış olması — bu durumda "Bağlantı yok" hata kartı bilinçli ve doğru davranıştır, sahte başarı değildir.

### P1
1. **Tarama sorunları (`res.issues`) kullanıcıya hiç gösterilmiyor; tamamen başarısız tarama bile başarı gibi sunuluyor.** `scan_startup`, dizin açılamadığında sorunları `issues` alanına yazar (ör. HOME doğrulanamazsa `unwrap_or_default()` ile boş yol → kullanıcı LaunchAgents'i için issue; system.rs:105, startup.rs:74–80), ancak FE yalnız `items`'a bakar: items=0 iken "Kayırlı başlangıç öğesi bulunamadı" mesajı ve BAŞARI toast gösterilir. Fix: `res.issues.length > 0` iken sorunları container'da uyarı kartı olarak listeleyip `showResultMotion(scanBtn, false, ...)` kullan; items=0 AND issues>0 durumunda "bulunamadı" yerine "okunamadı" mesajı ver.

### P2
1. **`startupCountBadge` aria-live bölgesinin dışında** (index.html:1152; live region `startupListContainer`, 1154) — ekran okuyucu "N Öğe Bulundu" güncellemesini duyuramaz. Fix: badge'e `role="status"` ekle veya live container içine taşı.
2. **`runAtLoad`/`keepAlive` bilgisi DTO'da yok** — backend `StartupEntry`'de mevcut (startup.rs:18–20) ama `StartupItemDto`'ya konmuyor; egui paritesindeki "[Açılışta Çalışır] / [Sürekli Aktif]" çipleri kayıp (agy sözleşmesi bilinçli olarak label/kind/path daralması diyor — istenirse parite geri alınabilir). Fix: DTO'ya iki bool alan ekleyip satır çipi render et (backend + FE birlikte).
3. **`.startup-reveal-btn` spinner sırasında `disabled` edilmiyor** — çift tıklama paralel `open -R` çağrısı üretir (idempotent, zararsız; yalnızca UX titremesi). Fix: spinner başında `btn.disabled = true`, yanıt sonunda geri aç.

## 7. Genel Hüküm

Başlangıç ekranı **kontrata tam bağlı ve işlevsel**: tek statik aksiyon butonu gerçek IPC'ye (`scan_startup`) bağlı, dinamik liste satırları ve satır içi Finder butonları render sonrası listener'larla çalışıyor, her tıklama yolu (başarı / IPC-null / hata / boş sonuç) kullanıcıya görünür bir yanıt üretiyor ve salt-okunur güvenlik taahhüdü hem kopyada hem backend davranışında korunuyor. P0 bulunamadı; tek P1, tarama sorunlarının sessizce yutulup kandırmacı "boş liste + başarı" sunulabilmesi. Bildirilen hatanın mevcut kodda yeniden üretilemediği, bayat derleme veya web önizleme kaynaklı olması gerektiği değerlendirilmektedir.
