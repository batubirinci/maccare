# Ekran Denetimi: Ayarlar (`#view-ayarlar`)

Tarih: 2026-10-14
Rol: Bağımsız denetçi (salt-okuma)
Kapsam: `ui/index.html` (satır 1425–1520), `ui/app.js` (`initSettingsControls`, 1567–1623 + ortak altyapı), kontrat: `src/tauri_commands/prefs.rs`, gereksinimler: `notes/session-logs/2026-10-14-fe-yonlendirmeleri.md` ve `notes/audit/agy-fe3-fix-spec.md`.

## Özet

Ekranın 11 tıklanabilir öğesinden yalnızca 2'si id'li ve yalnızca 2'si gerçekten işlevsel: **`settingsSaveBtn`** (IPC'ye bağlı ama formu okumuyor) ve **`prefReduceMotion`** (tam çevrim: yükleme → cache → kaydet). Geri kalan 8 kontrol (2 tema radio'su + 6 checkbox'tan 5'i) hiçbir handler'a, id'ye veya DTO alanına bağlı değil; "Ayarları Kaydet" bunların durumunu **okumadan** sabit kodlu değerlerle kaydediyor ve buna rağmen başarı toast'ı gösteriyor. Bu, ekranın temel amacını (tercih düzenleme) bozan P0 seviye bir bulgudur.

## 1. Tıklanabilir Envanter

Dinamik satır üretimi: **YOK**. Bu ekran hiçbir şablon fonksiyonuyla JS satırı üretmiyor; tüm öğeler statik HTML. Event delegation da yok; tüm bağlar `getElementById` ile tekil kurulmuş.

| Öğe | id | Statik handler | Dinamik? | Beklenen yanıt | Durum |
|---|---|---|---|---|---|
| Ayarları Kaydet butonu | `settingsSaveBtn` | VAR (`app.js:1590` click) | Hayır | `save_preferences` IPC → başarı/hata toast'ı + buton ikon geri bildirimi | ÇALIŞIYOR (ama formu okumuyor → P0-1) |
| Radio: Retro Kağıt Teması (Açık) | YOK (`name="theme"`, `checked`) | YOK | Hayır | Tema tercihinin kaydedilip uygulanması | ÖLÜ — seçim kaydedilmiyor (P0-1) |
| Radio: Karanlık Mod | YOK (`name="theme"`) | YOK | Hayır | Tema tercihinin kaydedilip uygulanması | ÖLÜ — seçim kaydedilmiyor (P0-1) |
| Checkbox: Hareketi Azalt | `prefReduceMotion` | VAR (`app.js:1584` change) | Hayır | `cachedReduceMotion` güncellenir, kayıtta prefs'e yazılır | ÇALIŞIYOR (tam çevrim) |
| Checkbox: Robot Maskot Canlandırmaları | YOK (`checked`) | YOK | Hayır | Animasyon tercihinin kaydedilmesi | ÖLÜ — DTO'da karşılığı yok (P1-6) |
| Checkbox: Canlı Gösterge Titreşimleri | YOK (`checked`) | YOK | Hayır | Gösterge animasyon tercihinin kaydedilmesi | ÖLÜ — DTO'da karşılığı yok (P1-6) |
| Checkbox: 30 günden eski indirilenleri vurgula | YOK (`checked`) | YOK | Hayır | `quickCleanAgeDays`/`clutterMinimumAgeDays` eşiklerinin güncellenmesi | ÖLÜ — kayıt sabit `30` yazar (P0-1, P1-2) |
| Checkbox: 500 MB üzeri büyük dosyaları uyar | YOK (`checked`) | YOK | Hayır | `clutterMinimumBytes` eşiğinin güncellenmesi | ÖLÜ — kayıt sabit `524288000` yazar (P0-1, P1-2) |
| Checkbox: İstatistikleri yalnızca yerel diskte sakla | YOK (`checked`) | YOK | Hayır | `keepLocalStatistics` gizlilik tercihine yazılması | ÖLÜ — kayıt sabit `true` yazar (P1-3) |
| Checkbox: Sıfır Ağ / Telemetri kapalı | YOK (`checked`, `disabled`) | KASITLI YOK | Hayır | Bilgi amaçlı; tıklanamaz | Tasarım gereği (AGENTS.md sıfır ağ) — bug değil |
| Sol menü "Ayarlar" bağlantısı | YOK (`data-view="ayarlar"`) | VAR (`app.js:294` nav click → `switchView`) | Hayır | `#view-ayarlar` pane'ini açar, hash günceller | ÇALIŞIYOR |

Sayım: 11 tıklanabilir öğe; 2'si id'li (`settingsSaveBtn`, `prefReduceMotion`), 9'u id'siz. Dinamik üretim: 0. Event delegation: yok (gereksiz — statik ekran).

## 2. Handler / DOM / IPC Doğrulaması

### settingsSaveBtn (`app.js:1590–1622`)
- Handler var; bekleme durumunda spinner + `disabled`, dönüşte içeriği geri yükler; `showResultMotion` ile toast + ikon geri bildirimi. Yanıtsız yol yok: Tauri penceresinde başarı toast'ı, web önizlemede "Bağlantı yok" uyarı toast'ı.
- **Ancak payload formdan okunmuyor** (`app.js:1596–1609`): `appearance: 'Light'`, `quickCleanAgeDays: 30`, `clutterMinimumBytes: 524288000`, `clutterMinimumAgeDays: 30`, `keepLocalStatistics: true`, `duplicateMinimumBytes: 1048576`, `largeAppBytes: 104857600`, `diskWarningPercent: 85`, `ignoreHiddenFiles: true` — hepsi sabit. Yalnızca `reduceMotion` ve `protectedCookieDomains` (mevcut değer korunarak) gerçek duruma bağlı.
- **TAM DTO gönderimi: EVET.** `PreferencesDto` (`prefs.rs:12–24`) 11 alan tanımlar ve payload 11'in de bir değerle gönderiyor (`...(currentPrefs || {})` spread + açık atamalar). Parametre adı doğru: `preferences` (`prefs.rs:92`; `ui_contract.rs`'te kayıtlı). Sabit değerler `Preferences::validate` (`persistence.rs:58–72`) sınırları içinde; IPC reddi oluşmaz.
- Dönüş: `Result<(), String>` → başarıda `undefined` → `invokeTauri` `{ok:true}`'ye çevirir → başarı dalı çalışır. Doğru.

### prefReduceMotion (`app.js:1571–1588`)
- `get_preferences` ile dolduruluyor (`prefs.reduceMotion ?? prefs.reduce_motion`, satır 1578), `change`'de `cachedReduceMotion` güncelleniyor, kayıtta prefs'e yazılıyor. Açılışta `loadInitialPreferences` (satır 333–340) da aynı doldurmayı yapıyor. Bu kontrol tam çevrimli.

### Geri kalan 8 kontrol
- `app.js`'te `input[name="theme"]` seçimi, `applyAppearance` veya Ayarlar checkbox'larını okuyan **hiçbir kod yok** (doğrulandı: `querySelectorAll` çağrularının tümü diğer ekranlara ait). Radio'lar ve checkbox'lar yalnızca tarayıcının yerel işaret değiştirmesini gösterir; Kaydet bunları görmez.

### DOM/alan doğrulaması
- Handler'ların dokunduğu tüm id'ler (`settingsSaveBtn`, `prefReduceMotion`, `toastRoot`) `index.html`'de mevcut.
- IPC alan adları doğru: JS `reduceMotion ?? reduce_motion` ve `protectedCookieDomains` okur; DTO `#[serde(rename_all = "camelCase")]` ile camelCase döner. Eşleşme tam.

## 3. Görünür Yanıt Matrisi

| Yol | Kullanıcının gördüğü |
|---|---|
| Kaydet (Tauri penceresi) | Spinner → "Ayarlar başarıyla kaydedildi." toast'ı + yeşil check ikonu. **Ancak formdaki 8 seçimden 6'sı sessizce çöpe gider** (aldatıcı başarı). |
| Kaydet (web önizleme) | "Bağlantı yok: bu eylem uygulama penceresinde çalışır" uyarı toast'ı + shake. Sahte başarı yok — doğru. |
| Kaydet (IPC `Err`, örn. validation) | `invokeTauri` hatayı yakalayıp `null` döndürür → yanlış ileti: "Bağlantı yok..." (P2-7). |
| prefReduceMotion değişimi | Anında işaret değişimi; animasyon sistemi bir sonraki toast/ikon geri bildiriminde buna uyar. |
| Tema radio'ları / 5 checkbox | Yalnızca yerel işaret değişimi; hiçbir kalıcı ya da görsel tema/anlam etkisi yok. |

## 4. Özel Odak Soruları (kullanıcı bildirimi)

1. **`settingsSaveBtn` TAM DTO ile mi çağırıyor?** Evet — 11/11 `PreferencesDto` alanı gönderiliyor, parametre adı `preferences` doğru, değerler validation aralığında. Sorun eksik alan değil, alanların **formdan değil sabit koddan** gelmesi.
2. **`get_preferences` ile form dolduruluyor mu?** Kısmen — yalnızca `prefReduceMotion` dolduruluyor (iki kez: `loadInitialPreferences` + `initSettingsControls`). Tema radio'ları `prefs.appearance` ile eşitlenmiyor (kayıtlı `Dark` olsa bile ekran her açılışta "Açık" işaretli gösterilir); eşik/gizlilik checkbox'ları doldurulmuyor.
3. **Tema radio + tüm checkbox'lar prefs'e bağlı mı?** Hayır — `appearance` sabit `'Light'` yazılıyor; 30 gün/500 MB/istatistik checkbox'ları hiç okunmuyor; maskot/titreşim checkbox'larının `Preferences`'ta karşılık alanı bile yok. Yalnızca `prefReduceMotion` prefs'e bağlı; "Sıfır Ağ" checkbox'ı kasıtlı pasif.
4. **`reduceMotion` motion sistemine etki ediyor mu?** Kısmen — `cachedReduceMotion` (`app.js:33` başlangıçta matchMedia, sonra prefs/checkbox ile güncellenir) `showResultMotion`/`showToast` içindeki `animate-pop-in`/`animate-shake`/`animate-toast-in` sınıflarını kısıyor (satır 101–102, 127–138, 160). Ancak statik CSS animasyonları (`index.html:514, 733` `animate-pulse` dekor noktaları) ve tarama butonlarındaki `animate-spin` yükleyicileri tercihten etkilenmiyor.

## 5. Hata Listesi

### P0
- **P0-1 — Kaydet form durumunu yok sayıyor (aldatıcı başarı):** `appearance:'Light'` + sabit eşiklerle kaydediliyor; 2 tema radio'su ve 30 gün / 500 MB / istatistik / maskot / titreşim checkbox'ları okunmuyor, buna rağmen "Ayarlar başarıyla kaydedildi" gösteriliyor. Fix: `updatedPrefs` içindeki sabitleri formdan okunan değerlerle değiştir (radio'lar için `document.querySelector('input[name="theme"]:checked')`, checkbox'lar için önce id ata).

### P1
- **P1-1 — Sabit değerler mevcut tercihleri eziyor ve tarama davranışını sessizce değiştiriyor:** Kaydet, Rust varsayılanlarından farklı değerler (`quickCleanAgeDays` 30 vs 7, `clutterMinimumBytes` 500 MB vs 100 MB, `clutterMinimumAgeDays` 30 vs 90, `ignoreHiddenFiles` true vs false, `largeAppBytes` 100 MB vs 1 GB) yazar; `scan_duplicates` bu prefs'leri canlı tüketiyor (`folders.rs:145–162`). Fix: sabitleri `currentPrefs` üzerinden koru veya forma gerçek girdiler bağla.
- **P1-2 — Gizlilik tercihi UI'dan kapatılamaz:** `keepLocalStatistics: true` sabit; "İstatistikleri yalnızca yerel diskte sakla" işareti kaldırılsa bile kayıt `true` yazar (AGENTS.md gizlilik kuralıyla çelişir; backend kapalıyken geçmiş yazmayı durdurur, `persistence.rs:274–277`). Fix: değeri checkbox'tan oku.
- **P1-3 — Form `get_preferences` ile doldurulmuyor:** Tema radio'ları `prefs.appearance` ile, işaretli checkbox'lar prefs değerleriyle açılışta eşitlenmiyor → kayıtlı tercihlerle gösterilen durum çelişir. Fix: `initSettingsControls` içinde radio/checkbox'ları prefs'tan doldur.
- **P1-4 — Tema uygulaması hiç yok:** `applyAppearance` implement edilmemiş, ön yüzde karanlık tema CSS'i/sınıfı yok (`dark:` varyantı bulunamadı) ve radio grubunda spec'teki "Sistem" seçeneği eksik (agy-fe3-fix-spec: Açık/Koyu/Sistem). Fix: `prefs.appearance`'ı okuyup `<html>`'e tema sınıfı uygulayan `applyAppearance` + "Sistem" radio'su ekle.
- **P1-5 — Maskot canlandırma / gösterge titreşim checkbox'ları sahte kontrol:** DTO'da karşılık alan yok, handler yok; kullanıcı animasyonları kapattığını sanır. Fix: ya bu iki kontrolü `reduceMotion` altında topla (tek "Hareketi Azalt") ya da backend'e alan ekleyene kadar disabled+bilgi rozetine çevir.

### P2
- **P2-1 — IPC hatası yanlış mesajlanıyor:** `save_preferences` `Err` dönerse (validation vb.) `invokeTauri` sebebini yutup `null` döndürür; kullanıcı Tauri penceresindeyken bile "Bağlantı yok" görür. Fix: `invokeTauri` hatayı ayırt edip gerçek hata metnini toast'a taşı.
- **P2-2 — Web önizlemede checkbox OS tercihiyle tutarsız:** `cachedReduceMotion` matchMedia'dan başlatılıyor ama prefs null olduğunda `prefReduceMotion` işaretlenmiyor → işaret görünümü ile fiili hareket davranışı ayrışır. Fix: prefs yoksa checkbox'ı `cachedReduceMotion` ile eşitle.
- **P2-3 — Gereksiz çift IPC:** Açılışta `get_preferences` iki kez çağrılıyor (`loadInitialPreferences` + `initSettingsControls`). Fix: `loadInitialPreferences`'ı tek çağrıya indirip sonucu paylaş.
- **P2-4 — reduceMotion kapsamı kısmi:** `animate-pulse` dekorları ve `animate-spin` yükleyicileri tercihe uymuyor. Fix: bu sınıfları da `cachedReduceMotion` koşullu uygulayan yardımcıdan geçir.
- **P2-5 — Kayıt sonrası `currentPrefs` bayat:** Başarılı kayıtta `currentPrefs` güncellenmiyor (zararsız; payload zaten tüm alanları açıkça veriyor). Fix: başarıda `currentPrefs = updatedPrefs`.

## 6. Genel Hüküm

Ayarlar ekranı **işlevsel görünümüne rağmen büyük ölçüde dekoratif**: tek gerçek tercihlendirme kanalı `prefReduceMotion`; kaydet butonu IPC sözleşmesini (tam DTO, doğru parametre adı, doğru dönüş işlemesi, sahte başarı olmadan web önizleme davranışı) teknik olarak doğru kullansa da **gönderdiği içerik formdan değil sabit koddan geliyor** ve başarı mesajı bu yüzden aldatıcı. Ayrıca tek bir kaydet tıklaması, egui uygulamasıyla paylaşılan `LocalStore`'daki mevcut eşikleri sessizce ezerek çift-dosya tarama davranışını ve yerel istatistik gizlilik seçimini değiştirebiliyor. `agy-fe3-fix-spec.md`'de hazır verilen fix (form doldurma + `applyAppearance` + tam DTO okuma) yalnızca yarı uygulanmış durumda; P0-1 ve P1-1..P1-5 kapatılmadan ekran "çalışıyor" sayılmamalı.
