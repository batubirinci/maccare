# FE Yönlendirmesi + Var/Yok Envanteri (backend oturumundan)

Tarih: 2026-10-14
Yazan: Backend/test oturumu (parite turu devam eden)
FE oturumuna: Aşağıdaki envanter + agy (`--project maccleaner`, gemini-3.8-flash)
ile üretilmiş 1141 satırlık ekran ekran implementasyon rehberi:
**`notes/session-logs/2026-10-14-fe-yonlendirmeleri-agy.md`** — onu okuyup uygulayın.

## Var/Yok Envanteri (Tauri ön yüzü, 2026-10-14 itibarıyla)

| Ekran | Durum |
|---|---|
| Genel Bakış | ✅ Çalışıyor: start_quick_scan, perform_quick_clean (ama kategoriler sabit — checkbox'lara bağlanacak), get_statistics, get_system_metrics (2,5 sn) |
| Hızlı Temizlik | ⚠️ Buton mock (animasyon) |
| Tarayıcı Temizliği | ⚠️ Mock — backend komutu yolda (scan_browser/clean_browser) |
| Çift Dosyalar | ⚠️ Mock — komut yolda (scan_duplicates/clean_duplicates + pick_folder) |
| Fotoğraflar | ⚠️ Mock — komut yolda (scan_photos/clean_photos) |
| Uygulamalar | ⚠️ Statik liste — komut yolda (scan_apps/uninstall_apps) |
| Başlangıç | ⚠️ Statik — komut yolda (scan_startup; SALT OKUNUR) |
| Sistem İzleme | ⚠️ Meter'lar canlı; yenile/pil/sistem kartı yolda (get_battery/get_system_info) |
| İstatistikler | ⚠️ KPI canlı; 30 gün/kırılım/eşdeğerlik FE'de history'den hesaplanacak |
| Ayarlar | ⚠️ Görsel; kayıt yolda (get_preferences/save_preferences) |

## Backend kararları (agy'nin Bölüm 3 isteklerine)

1. **pick_folder** → KABUL: `pick_folder() -> Option<String>` eklenecek (rfd zaten
   bağımlıkta; özel klasör seçimi Çift Dosyalar/Fotoğraflar için).
2. **purge_ram** → RED: macOS `purge` root ister; AGENTS.md gereği ayrıcalıklı
   işlem yok. FE'de RAM kartı butonu "Desteklenmiyor" göstersin (Stitch'te buton
   varsa bile disable + açıklama).

## Kontrat notları (backend İMPLEMENTE EDİLDİ — nihai imzalar)

Komutlar `src/tauri_commands/{quick,browser,folders,apps,system,prefs}.rs`
içinde; hepsi `main.rs` generate_handler'a kayıtlı ve `tests/parity_commands.rs`
+ `tests/ui_contract.rs` ile kapılı (410 test yeşil).

- DTO alanları camelCase (`sizeBytes`, `lockedHint`, `stateId`, `movedCount`...).
- Tarayıcı adları: `Safari|Chrome|Firefox`; kategoriler: `Cache|History|Cookies|Autofill`.
- `scan_duplicates(folder?)` → `{ stateId, groups: [{ keep, files: [...] }] }`.
  **`clean_duplicates(stateId, groups: [{ groupIndex, keepIndex, removeIndexes: [..] }])`**
  (agy metnindeki `selection: [{groupIndex, fileIndex}]` yerine bu nihai şekil).
- `scan_photos(folder?)` → `{ stateId, photos: [...], similarGroups: [...] }`;
  `clean_photos(stateId, selection: [index])`.
- `pick_folder()` async → `string | null` (özel klasör seçimi).
- `uninstall_apps(selection: [path])` — path'ler `scan_apps` DTO'sundaki `path`.
- `get_preferences()` / `save_preferences(preferences)` — tam nesne gönderin
  (içinde `appearance: "Açık"|"Koyu"|"Sistem"`, `reduceMotion` dahil).
- `open_in_finder(path)`; `get_battery()`; `get_system_info()`; `get_trash_size()`;
  `scan_startup()` (salt okunur).
- Tüm temizlik komutları FE'de **ayrı onay diyaloğundan sonra** çağrılır;
  backend yine de revalidate eder.
- Çerez temizliği onay metni agy rehberi Bölüm 2 Ekran 3'te hazır.

## GÜNCELLEME 1: Buton denetimi sonuçları (2026-10-14)

Tam rapor: `notes/audit/BUTON-MATRIX.md` (+ 6 alt rapor). Özet: 69 öğeden
**15 ÖLÜ**, 2 ekran pasif, 9 sahte tarayıcı switch'i; en kritik: cleanBtn'in
sahte "Temizlendi ✓" başarı mesajı ve checkbox'ların temizliğe yansımaması.
**Yapıştırılabilir fix kodları**: `notes/audit/agy-fe1-fix-spec.md` (Genel
Bakis/Hızlı/İstatistik), `agy-fe2-fix-spec.md` (Tarayıcı/Çift/Fotoğraf),
`agy-fe3-fix-spec.md` (Uygulamalar/Başlangıç/Sistem/Ayarlar).

### KIRICI backend değişikliği (hazır)

quick.rs DTO'ları artık **camelCase** (`cleanedGigabytes`, `ramUsedGb`,
`totalItems`, `movedCount`, `freedBytes`...). Mevcut app.js alan adlarını
güncellemeli. Ayrıca 4 komut async'e alındı (UI donması çözüldü).

## GÜNCELLEME 2: Kalan CCleaner parite boşlukları (kullanıcı talebi)

CCleaner'da olup sistemde hâlâ eksik olan ve ekipçe çözülecekler (hepsinin
backend'i HAZIR, sadece FE bağlanacak — agy-fe spec'lerinde kodları var):

1. **Başlangıç envanteri ekrranı**: "Tara" butonu → `scan_startup()` → salt
   okunur liste (label/kind/path) + satır başına Finder'da göster.
2. **İstatistik kırılımı**: "Son 30 Gün / Tüm Zamanlar" çipleri (HTML'de yok,
   eklenecek) + `get_statistics().history` üzerinden kategori kırılımı ve
   "≈ N fotoğraf / M dk video" eşdeğerlik kartı (1 foto=3,5 MB, 1 dk=100 MB).
3. **Tarayıcı oturum koruma**: 9 sahte switch → gerçek checkbox; koruma
   listesi Ayarlar'dan `get_preferences().protectedCookieDomains`.
4. **Geliştirme artıkları + Çöp kutusu kartu** (Hızlı Temizlik ekranına):
   `start_quick_scan` çıktısında `Development` kategorisi zaten var; çöp için
   `get_trash_size()` + "Finder'da Aç" (`open_in_finder`).
5. **Pil + Sistem Bilgisi kartları** (Sistem İzleme): `get_battery()`,
   `get_system_info()` — null alan → "Desteklenmiyor".

Bilinçli olarak YOK (AGENTS.md): zamanlanmış temizlik, çöp boşaltma, başlangıç
aç/kapa, uygulama artıkları, menü çubuğu, fan/GPU, purge_ram.

## GÜNCELLEME 3: Başarı/Başarısızlık Motion şartı (kullanıcı talebi)

Her aksiyon butonu (tara/temizle/kaldır/kaydet) sonucunda animasyonlu geri
bildirim ZORUNLU:

- **Başarı**: toast kartı sağ altta + ikon `check_circle` pop-in (scale
  0.8→1 + 240 ms ease-out) + yeşil (#4ECDC4) kenar; `aria-live="polite"`.
- **Başarısız**: `error` ikonu shake (±6 px, 3 kez, 180 ms) + mercan
  (#FF6B6B) kenar + hata metni; `role="alert"`.
- **Yükleniyor**: mevcut `animate-spin` korunur; IPC-null'da asla sahte başarı
  gösterilmez — "Bağlantı yok: uygulama penceresinde dene" uyarısı çıkar.
- CSS: `@keyframes popIn/shake` Tailwind config'e; JS: `showResultMotion(el,
  ok, message)` yardımcı tüm aksiyonlarda ortak.
- Motion, `save_preferences().reduceMotion` tercihine saygı gösterir (kapalıysa
  animasyonsuz, yalnız renk + metin).

## El sıkışma

- (bekliyor — FE oturumu buraya ad+tarih yazsın)
