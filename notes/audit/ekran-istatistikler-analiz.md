# Ekran Denetimi: İstatistikler (view-istatistikler)

Tarih: 2026-10-14
Kapsam: `ui/index.html` (1320–1420), `ui/app.js` (EKRAN 9 bloğu: 1392–1564 + ortak altyapı), `src/tauri_commands/quick.rs` (StatsDto/HistoryItemDto/get_statistics), `src/persistence.rs` (StatsCategory/record_batch).
Yöntem: Salt okuma; kod yolu takibi + id/IPC alan çapraz doğrulaması.

## 1. Tıklanabilir Envanter

| Öğe | id | Statik handler (app.js) | Dinamik? | Beklenen yanıt | Durum |
|---|---|---|---|---|---|
| Hero "Yenile" butonu | `statsRefreshBtn` | Var — `initStatisticsView` (app.js:1559–1561) → `fetchStatisticsDetailed(refreshBtn)` → `get_statistics` | Hayır | IPC başarı: KPI/eşdeğerlik/kırılım/tablo yenilenir + "İstatistikler güncellendi." toast'u; IPC-null: hata toast'u | ÇALIŞIYOR (Tauri + web önizleme doğru hata toast'u) |
| "Tüm Zamanlar" çipi | `statsRangeAll` | Var — app.js:1529–1542 | Hayır | `statsFilterRange='all'` → `updateStatisticsUI` yeniden render; çip stilleri takas; summary "Tüm geçmiş görüntüleniyor" | ÇALIŞIYOR (Tauri); veri yokken sessiz — bkz. P1-1 |
| "Son 30 Gün" çipi | `statsRange30` | Var — app.js:1544–1557 | Hayır | `statsFilterRange='30'` → 30 gün filtresi; summary "Son 30 günlük veriler filtrelendi" | ÇALIŞIYOR (Tauri); veri yokken sessiz — bkz. P1-1 |
| Kırılım kartları (kategori başına) | id'siz | Yok — gerek de yok | Evet — `updateStatisticsUI` şablonu (app.js:1470–1481) | Yalnızca görüntüleme; tıklanabilir öğe içermez | UYGUN (etkileşimli değil, listener gerekmez) |
| Günlük tablosu satırları | id'siz | Yok — gerek de yok | Evet — `updateStatisticsUI` şablonu (app.js:1489–1501), `slice(0,15)` | Yalnızca görüntüleme; satır içi mini buton yok | UYGUN (etkileşimli değil, listener gerekmez) |
| "Yerel Veri" rozeti, KPI kartları, "Gizlilik Güvencesi %100 Yerel" | `statsCleanedDisplay`, `statsTasksDisplay` (görünür metin) | Yok | Hayır | Statik metin; `%100 Yerel` kartı HTML'de sabit | UYGUN (tasarım gereği sabit) |

Özet: 3 gerçek etkileşimli öğe (3'ü de id'li), 2 dinamik satır kümesi (ikisi de salt görüntüleme, şablon içinde hiç buton/link yok), 0 id'siz tıklanabilir öğe. Dinamik satırlar buton içermediğinden event delegation gereksiz; P0 (tıklanmaz öğe) YOK.

### DOM / id doğrulaması

Handler'ların dokunduğu tüm id'ler `index.html` içinde mevcut: `statsRefreshBtn` (1335), `statsRangeAll` (1345), `statsRange30` (1348), `statsFilterSummary` (1352), `statsCleanedDisplay` (1359), `statsTasksDisplay` (1363), `statsEquivalence` (1378), `statsBreakdownTotal` (1391), `statsBreakdown` (1393), `statsHistoryTableBody` (1413), `toastRoot` (1557). Kopuk id yok.

### IPC kontrat doğrulaması

`get_statistics` → `StatsDto` (quick.rs:74–80, `#[serde(rename_all = "camelCase")]`): `cleanedGigabytes: f64`, `taskCount: u64`, `history: [{ operation, category, bytes, timestamp }]` (HistoryItemDto, quick.rs:65–72). app.js erişimleri (`cleanedGigabytes ?? cleaned_gigabytes`, `taskCount ?? task_count`, `item.timestamp` saniye → `*1000`, `item.bytes`, `item.category`, `item.operation`) DTO ile birebir uyumlu. Komut `main.rs:32`'de kayıtlı. `perform_quick_clean` / `clean_browser` / `clean_duplicates` / `uninstall_apps` sonrası bu ekran `initStatistics()` + `fetchStatisticsDetailed()` ile tazelendiği için veri akışı kapalı devre.

## 2. Bug Listesi

### P0

Yok. Üç etkileşimli öğenin de handler'ı bağlı; dinamik satırlar etkileşimli değil.

### P1

1. **IPC-null sessiz yol (çipler + ilk yükleme).** `fetchStatisticsDetailed()` triggerBtn'siz çağrıldığında (initStatisticsView:1563 ilk yükleme ve çip handler'larındaki 1536–1538 / 1551–1553 dalları) IPC null dönünce ne toast ne UI güncellemesi yapılır; web önizlemede çip vurgusu değişir ama `statsFilterSummary` ve tüm veri alanları olduğu gibi kalır, `statsBreakdown` "Kayıtlı veri aranıyor..." ve tablo "Geçmiş kayıtlar yükleniyor..." yer tutucularında sonsuza dek bekler — GÜNCELLEME 3 kuralının ("IPC-null'da asla sahte başarı/yanıtsızlık olmaz") ihlali ve kullanıcının "çipler çalışmıyor" algısının en olası nedeni. Fix: `fetchStatisticsDetailed` null dönüşünde `cachedStatsData = { cleanedGigabytes: 0, taskCount: 0, history: [] }` ile `updateStatisticsUI`'yi bir kez çağırıp yer tutucuları "Bağlantı yok: uygulama penceresinde dene" metnine çevir (çağrıya bir `silent`/`showError` bayrağı ekleyerek ilk yüklemede toast'u opsiyonel tut).

2. **Kategori eşleme tablosu ölü kod — anahtarlar hiç eşleşmiyor.** Backend `HistoryItemDto.category` alanına `StatsCategory::title()` ÇIKTISINI yazar (quick.rs:280), yani değerler zaten Türkçe: "Önbellek", "Günlük", "Tarayıcı", "Yinelenen", "Fotoğraf", "Uygulama", "Geliştirme", "Diğer" (persistence.rs:114–128); buna karşın app.js:1461–1469'taki `categoryNames` map'i İngilizce anahtarlar ('Cache', 'Log', 'Development', 'Browser', 'Duplicate', 'Photo', 'Application') bekliyor → eşleşme asla tutmaz, fallback ham başlığı gösterir: tasarlanan başlıkların hiçbiri ("Sistem Günlükleri", "Çift Dosyalar", "Fotoğraflar", "Uygulamalar") görünmez, "Diğer" için karşılık hiç yok, günlük tablosunun "Kategori" kolonu da aynı ham kısa başlıkları ("Yinelenen" vb.) gösterir. Fix: map anahtarlarını backend'in gönderdiği Türkçe başlıklara çevir (`{ 'Önbellek': 'Önbellek', 'Günlük': 'Sistem Günlükleri', 'Yinelenen': 'Çift Dosyalar', 'Fotoğraf': 'Fotoğraflar', 'Uygulama': 'Uygulamalar', 'Diğer': 'Diğer', ... }`) veya backend DTO'da enum varyant adını gönderip çeviriyi tek tarafta tut.

### P2

3. **Yenile spin'i butonun tamamına uygulanıyor.** `fetchStatisticsDetailed` (app.js:1508/1511) `animate-spin`'i `statsRefreshBtn`'in kendisine ekler; "Yenile" metni de birlikte döner ve `cachedReduceMotion` tercihine bakılmaz (diğer ekranlardaki desen: yalnızca ikon span'ini değiştir + reduce-motion'da atl). Fix: spin'i `triggerBtn.querySelector('.material-symbols-outlined')` üzerine uygula ve `cachedReduceMotion` iken atla.

4. **Çifte ilk-yükleme IPC çağrısı.** DOMContentLoaded'da hem `initStatistics()` (app.js:317 → 345–359, genel bakış KPI'ları için) hem `initStatisticsView()` (318 → 1563) `get_statistics`'i ayrı ayrı çağırır; ek olarak genel bakış temizlikleri de iki fonksiyonu birden çağırır (örn. 505–506). Fix: tek `fetchStatisticsDetailed()` akışından `kpi1_val`/`kpi2_val` güncellemesini de yap.

5. **Çip erişilebilirliği ve tablo kırpma şeffaflığı.** Çiplerde `aria-pressed` yok (seçili durum yalnızca renkle belirtiliyor — AGENTS.md erişilebilirlik beklentisiyle zayıf uyum); tablo `slice(0, 15)` ile kırpılıyor ama "İlk 15 kayıt gösteriliyor" gibi bir bilgi yok. Fix: çiplere `aria-pressed` + `role="group"` ekle; tablo başlığının yanına kayıt sayacı/toplam bilgisini koy.

6. **Küçük ölçek notları.** `formatBytes` 1 PB üzeri değerlerde `units[i]` taşmasıyla "undefined" basar (app.js:54–59; teorik), "Durum" kolonu backend yalnızca başarı kaydettiği için her satırda sabit "Başarılı" (doğru ama değişken değil), `history` backend'de tavansız büyür (record_batch bir kırpma uygulamaz — uzun vadeda dosya şişer). Fix: sırasıyla `i = Math.min(i, units.length - 1)`; durum etiketini veriyle değil sabit bilgi olarak bırak; backend'de history'yi makul bir tavanla (örn. son 500 kayıt) sınırla.

### Özel odak sorularının yanıtları

- **statsRangeAll/statsRange30 filtrelemeyi değiştiriyor mu?** Evet — Tauri penceresinde `statsFilterRange` modül değişkeni güncellenir, `updateStatisticsUI` history'yi `timestamp >= now-30gün` koşuluyla filtreler, KPI/eşdeğerlik/kırılım/tablo/summary tamamen yeniden çizilir (app.js:1398–1504). Web önizlemede veri hiç yüklenemediyse çip tıKI yanıt üretmez (P1-1).
- **Kategori kırılımı + eşdeğerlik hesapları doğru mu?** Matematik doğru: fotoğraf eşdeğeri `totalBytes / (3.5 * 1024 * 1024)` (1 foto = 3,5 MB), video dakikası `totalBytes / (100 * 1024 * 1024)` (1 dk = 100 MB) — gereksinimle birebir (2026-10-14-fe-yonlendirmeleri.md GÜNCELLEME 2/2); "all" modunda `cleanedGigabytes * 1024^3` geri dönüşümü kayıpsız, `statsBreakdownTotal` ile KPI aynı `totalBytes`'ı paylaştığı için tutarlı, history toplamı backend'de `logical_bytes` ile aynı transaction'da paralel arttığından kırılım toplamı da örtüşür. Tek kusur başlık eşlemesi (P1-2). 
- **statsRefreshBtn yeniliyor mu?** Evet — `get_statistics` çağrısı, `cachedStatsData` güncellemesi ve tam UI re-render; başarı/hata toast'u da bağlı (tek kusur spin hedefi, P2-3).

## 3. Genel Hüküm

Ekran structurally sağlıklı: üç etkileşimli öğenin üçü de id'li ve handler'lı, tüm hedef id'ler HTML'de mevcut, IPC alan adları camelCase DTO'larla birebir uyumlu, dinamik satırlar salt görüntüleme olduğundan delegation açığı yok ve eşdeğerlik/filtre matematiği gereksinimle doğru. P0 yok. Ancak iki P1 gerçek kusur: (1) veri yokluğunda/IPC-null'da çipler ve ilk yükleme sessiz kalıp sonsuz "yükleniyor" yer tutucuları bırakıyor — kullanıcının bildirdiği "çipler çalışmıyor" şikayetinin en olası kaynağı bu; (2) kategori başlık eşlemesi backend'in Türkçe başlık değerleriyle hiç eşleşmeyen İngilizce anahtarlar kullandığından ölü kod ve tasarlanan kırılım başlıkları hiç görünmüyor. Bu ikisi küçük, yalıtılmış fix'lerle (boş-durum render + anahtar düzeltme) giderilebilir; kalanlar P2 ciladır.
