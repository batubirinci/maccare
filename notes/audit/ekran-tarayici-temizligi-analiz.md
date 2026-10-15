# Ekran Denetimi: Tarayıcı Temizliği (`view-tarayici-temizligi`)

Tarih: 2026-10-14
Denetçi: Bağımsız ön yüz denetim ajanı (salt-okunur; kod değişikliği yok)
Kapsam: `ui/index.html` (satır 747–914), `ui/app.js` (`initBrowserControls`, satır 693–856), kontrat karşılama için `src/tauri_commands/browser.rs`, `src/tauri_commands/prefs.rs`, `src/main.rs`; gereksinim kaynağı `notes/session-logs/2026-10-14-fe-yonlendirmeleri.md` + agy rehberi Ekran 3.

---

## 1. Tıklanabilir Envanter

Bu bölmede **11 tıklanabilir öğe** var: 2 id'li buton + 9 id'li checkbox (her birine `for=` ile bağlı 9 satır etiketi dahil). **İd'siz tıklanabilir öğe: 0.** Kartlar (`browserSafariCard` vb.), gizlilik banner'ı, boyut etiketleri (`.browser-size-label`) ve KİLİTLİ rozetleri (`.browser-locked-badge`) tıklanabilir değil (handler yok, `cursor-pointer` yok). **Dinamik (JS ile üretilen) satır bu ekranda YOK** — JS yalnızca mevcut DOM düğümlerinin metnini günceller; `lastScannedBrowserEntries` yalnızca veri tutar. Dolayısıyla event delegation gereksizdir, eksikliği bug değildir.

| Öğe | id | Statik handler | Dinamik? | Beklenen yanıt | Durum |
|---|---|---|---|---|---|
| Tarayıcıları Tara | `browserScanBtn` | Var — `app.js:698` addEventListener | Hayır | Spinner → `scan_browser` IPC → 3 toplam badge + 9 boyut etiketi + KİLİTLİ rozetleri güncellenir + başarı toast'u; IPC-null → hata toast'u + shake | ÇALIŞIYOR |
| Seçilenleri Temizle | `browserCleanBtn` | Var — `app.js:768` addEventListener | Hayır | Onay modalı (çerez seçildiyse uyarı kutusu ile) → `clean_browser` IPC → başarı/hata toast'u; IPC-null → hata toast'u + shake | ÇALIŞIYOR (izlerinde P1-1/P1-3) |
| Önbellek & Çevrimdışı Veri (Safari) | `safariCheckCache` | Native (`:checked` clean anında okunur, `app.js:769-784`) | Hayır | Kutu işaretli = Clean seçimine `Safari/Cache` olarak dahil | ÇALIŞIYOR |
| İzleme Çerezleri (Safari) | `protectSafariCookies` | Native (aynı mekanizma) | Hayır | İşaretli = `Safari/Cookies` dahil; varsayılan işaretsiz | ÇALIŞIYOR (id adlandırması P2-4) |
| Tarama Geçmişi (Safari) | `safariCheckHistory` | Native (aynı mekanizma) | Hayır | İşaretli = `Safari/History` dahil | ÇALIŞIYOR |
| Medya & Sayfa Önbelleği (Chrome) | `chromeCheckCache` | Native (aynı mekanizma) | Hayır | İşaretli = `Chrome/Cache` dahil | ÇALIŞIYOR |
| Web Depolama & Çerezler (Chrome) | `protectChromeCookies` | Native (aynı mekanizma) | Hayır | İşaretli = `Chrome/Cookies` dahil | ÇALIŞIYOR (P2-4) |
| İndirme Geçmişi (Chrome) | `chromeCheckHistory` | Native (aynı mekanizma) | Hayır | İşaretli = `Chrome/History` dahil | ÇALIŞIYOR |
| Startup Cache & Scriptler (Firefox) | `firefoxCheckCache` | Native (aynı mekanizma) | Hayır | İşaretli = `Firefox/Cache` dahil | ÇALIŞIYOR |
| Site Çerezleri (Firefox) | `protectFirefoxCookies` | Native (aynı mekanizma) | Hayır | İşaretli = `Firefox/Cookies` dahil | ÇALIŞIYOR (P2-4) |
| Form & Arama Kayıtları (Firefox) | `firefoxCheckHistory` | Native (aynı mekanizma) | Hayır | İşaretli = `Firefox/History` dahil | ÇALIŞIYOR |

Ekran giriş noktası olarak gezinme öğesi `data-view="tarayici-temizligi"` (`index.html:232`) genel `navItems` döngüsüne bağlı (`app.js:294-300`); hash yönlendirmesi de çalışıyor. Navigasyonda otomatik tarama **başlamıyor** (AGENTS.md güvenlik kuralına uygun).

## 2. Handler / DOM / IPC Doğrulaması

- **Handler'lar:** İki buton da `DOMContentLoaded` içinde `initBrowserControls()` (`app.js:311`) ile tek sefer bağlanıyor. Checkbox'lar için JS listener gerekmiyor: native input davranışı + `label for=` satır geneli tıklama + clean anında `querySelectorAll('#view-tarayici-temizligi input[type="checkbox"]:checked')` okuması.
- **DOM id'leri:** Handler'ların dokunduğı tüm id'ler index.html'de mevcut: `safariTotalBadge`/`chromeTotalBadge`/`firefoxTotalBadge` (792/835/878), `.browser-size-label` ×9, `.browser-locked-badge` ×9, `confirmModal` + `modalTitle`/`modalDesc`/`modalWarningBox`/`modalDetails`/`modalConfirmBtn`/`modalCancelBtn` (1526–1549), `toastRoot` (1557). Animasyon sınıfları (`animate-shake`/`animate-pop-in`/`animate-toast-in`) `<style>` bloğunda keyframe olarak tanımlı (45–93) — Tailwind config'e gerek kalmadan çalışıyor.
- **IPC alan eşleşmesi (birebir):**
  - `scan_browser()` → `BrowserScanDto { entries: [{ browser, profile, category, path, sizeBytes, lockedHint }], issues, inspected }` — serde `rename_all="camelCase"`; FE'nin okuduğu `e.sizeBytes ?? e.size_bytes`, `e.lockedHint ?? e.locked_hint` dönüşümleri zararsız fazlalık.
  - `clean_browser(selection)` → argüman adı `selection` ve `{ browser, profile, category, path }` anahtarları `BrowserSelectionDto` ile birebir; FE taramadan gelen `path`'i aynen geri gönderdiği için backend'in `relative_display` eşleşmesi tutarlı.
  - Rapor `CleanReportDto { movedCount, failedCount, freedBytes, issues }` — FE yalnızca `movedCount`/`freedBytes` okuyor (bkz. P1-3).
  - `get_preferences()` → `protectedCookieDomains` (camelCase) mevcut.
  - `scan_browser`/`clean_browser` `main.rs:33-34`'te `generate_handler`'a kayıtlı.
- **Sıralama güvenliği:** Clean, backend CACHE'i boşsa (sayfa yenilendiyse) otomatik yeniden tarayıp dolduruyor (`app.js:810-815` + `browser.rs:108-113` "Önce tarayıcı taraması gerekli" guard'ı) — tutarlı.

## 3. Görünür Yanıt Analizi (web önizleme / IPC-null)

- `browserScanBtn`: buton disabled + spinner → `invokeTauri` null → hata toast'u ("Bağlantı yok…") + shake. **Yanıt var.**
- `browserCleanBtn` (kullanıcı bildirimi): işaretli kutu varsa önce onay modalı açılır; onay sonrası otomatik `scan_browser` null döner, seçim boş kalır ve hata toast'u + shake gelir. **Statik analizde tamamen yanıtsız bir yol YOK.** Ancak "yanıt vermiyor" algısını açıklayan üç kusur var: (a) `showResultMotion` web önizlemede **tüm** mesajları koşulsuz "Bağlantı yok…" olarak ezdiği için doğrulama hataları bile anlamsızlaşır (P1-1); (b) toast 3,5 sn'de kendiliğinden kaybolur ve kartlardaki değerler `0 B` kalır; (c) yanıt ancak modalda "Onayla" denildikten sonra gelir. IPC-null dalında sahte başarı gösterilmiyor — bu ilke ihlali yok.

## 4. Özel Odak Soruları

1. **`browserCleanBtn` web önizlemede toast/modal gösteriyor mu?** Evet: onay modalı (`confirmModal` mevcut) ve ardından `toastRoot`'a hata toast'u + buton shake'i. Sorun yanıtsızlık değil, mesajın ezilmesi ve bayat kart verisi (P1-1, P1-2).
2. **9 koruma switch'i gerçek checkbox mı, değerleri clean'e dahil oluyor mu?** Evet — 9'u da gerçek `<input type="checkbox">` (eski "9 sahte switch" durumu giderilmiş); `data-browser`/`data-category` değerleri backend adlarıyla birebir (`Safari|Chrome|Firefox` × `Cache|Cookies|History`) ve işaretliler `clean_browser` seçimine dahil ediliyor. Çerez kutuları varsayılan işaretsiz (banner iddiasıyla uyumlu). Ek not: bunlar "koruma" switch'i değil temizlik seçimi; `protect*` id'leri yanıltıcı (P2-4) ve koruma listesi (`protectedCookieDomains`) dosya bazlı temizlikte backend'de hiç uygulanmıyor — uyarı metni bunu söylemeli (P1-4).
3. **Çerez uyarı metni onayda tam olarak var mı?** Kısmen: metin bir uyarı kutusunda çıkıyor ve korumalı alan adı sayısını `get_preferences`'ten alıyor, ancak agy spec'indeki (agy:339) nihai metinden sapmış ve grameri bozuk: mevcut "…koruma listeniz N etki alanı **varsa** bu işlemde uygulanamaz" koşullu okunuyor; gerçekte koruma listedeki sayıdan bağımsız olarak **hiçbir zaman** uygulanmıyor (bkz. P1-4).

## 5. Hata Listesi

### P0 (tıklanmaz / yanıtsız)
- **Bulunmadı.** Tüm tıklanabilir öğeler bağlı, tüm DOM id'leri mevcut, tüm IPC alanları kontratla eşleşiyor, her tıklama yolu toast veya modal ile sonuçlanıyor.

### P1
1. **Web önizlemede tüm geri bildirim mesajları eziliyor** (`app.js:87-91`): `window.__TAURI__` yokken `showResultMotion` ok/message'i koşulsuz "Bağlantı yok…" yapıyor; "en az bir kategori seçin" gibi doğrulama hataları da aynı mesaja dönüşüyor ve kullanıcının "buton yanıt vermiyor" algısının birincil kaynağı bu. → Fix: override'ı yalnızca `invokeTauri`'nin gerçekten null döndürdüğü çağrılara uygula (ör. `invokeTauri` null + `err.kind === 'no-ipc'` ayrıştır) ya da doğrulama hatalarını `showToast` ile gönder.
2. **Temizlik sonrası kart değerleri güncellenmiyor** (`app.js:848-851`): clean başarılı olsa da post-scan yalnızca `lastScannedBrowserEntries` verisini yeniliyor; badge/boyut/KİLİTLİ DOM güncellemesi yalnızca scan handler'ında (`app.js:737-760`) — ekran bayat değerleri gösteriyor. → Fix: DOM güncelleme bloğunu `applyBrowserScan(entries)` fonksiyonuna çıkar ve clean sonrası da çağır.
3. **`failedCount`/`issues` yutuluyor → sahte başarı** (`app.js:844-846`): `clean_browser` raporundaki `failedCount` ve `issues` okunmuyor; `movedCount=0` olsa bile "Tarayıcı temizliği tamamlandı: 0 öğe (0 B)" başarı toast'u çıkıyor. → Fix: `failedCount > 0` ise mercun kenarlıklı hata/kısmı-başarı toast'u göster ve `issues[0]`'ı mesaja ekle.
4. **Çerez uyarı metni spec'ten sapmış ve yanıltıcı** (`app.js:794`): agy:339'daki nihai metin ("⚠️ DİKKAT: Çerez temizliğinde koruma listesi (N alan adı) bu işlemde uygulanamaz; TÜM çerez veritabanı dosyası macOS Çöp Sepeti'ne taşınır. Açık web oturumlarınız sonlanabilir.") yerine grameri bozuk, koşullu-okunan bir parafraz kullanılıyor; onay-consent metni olduğu için doğruluk kritik. → Fix: agy metnini birebir uygula (sadece `count` değişkeni bağlanacak).

### P2
1. **`browserProtectedDomainsCount` span'i eksik** (agy:298 gereği gizlilik banner'ında kalıcı korumalı alan adı sayısı gösterilmeli; HTML'de id yok, JS doldurmuyor). → Fix: banner'a `<span id="browserProtectedDomainsCount">0</span>` ekle, `loadInitialPreferences` içinde doldur.
2. **`Autofill` kategorisi UI'da yok ama toplama dahil** (`browser.rs:68`): backend Autofill girdisi döndürebiliyor; HTML'de satır olmadığı için bu girdiler toplam badge'i şişiriyor (badge ≠ görünen satır toplamı) ve UI üzerinden asla temizlenemiyor. → Fix: Autofill satırını ekle veya toplamı Cache/Cookies/History ile sınırla.
3. **Kilitli kategorilerde checkbox devre dışı değil**: KİLİTLİ rozeti gösteriliyor ama kutu seçilebilir kalıyor; seçilirse backend revalidate hatası verip `issues`'a düşüyor ve FE bunu göstermiyor (P1-3 ile birleşik sessiz başarısızlık). → Fix: `lockedHint` true olan kategoride checkbox'u `disabled` yap.
4. **`protect*` id adlandırması yanıltıcı**: `protectSafariCookies` vb. "koru" izlenimi verirken işlevi "çerezleri temizle"; bakım sırasında ters mantık hatası riski. → Fix: `safariCheckCookies` biçiminde yeniden adlandır (label `for` ile birlikte).
5. **`scan_browser`'un `issues` alanı görüntülenmiyor**: tarama kısmi başarısızlık (izin vb.) bildirse bile FE her zaman başarı toast'u gösteriyor. → Fix: `res.issues.length > 0` ise toast'ta uyarı olarak belirt.

## 6. Genel Hüküm

Ekran, eski "mock/sahte switch" durumundan kalıcı olarak çıkmış: iki aksiyon butonu gerçek IPC'ye bağlı, 9 checkbox gerçek seçim kontrolü olarak clean seçimine akıyor, onay modalı + motion'lı toast altyapısı eksiksiz mevcut ve alan adları backend DTO'larıyla birebir eşleşiyor. **P0 yok.** Kullanıcının bildirdiği "browserCleanBtn web önizlemede yanıt vermiyor" şikayeti statik analizde tam yanıtsızlık olarak tekrarlanamıyor: buton modal açıyor ve IPC-null dalında hata toast'u + shake üretiyor; algıyı yaratan, mesajların web önizlemede tek kalıba ezilmesi (P1-1), 3,5 sn'lik geçici toast, temizlik sonrası güncellenmeyen kart değerleri (P1-2) ve `moved=0` durumunda bile verilen sahte başarı mesajı (P1-3). Çerez güvenlik metni de onay diyaloğunda yerini alıyor fakat agy'deki nihai ifadeden saptığı ve koşullu okunduğu için bir güven-onay metni olarak düzeltilmelidir (P1-4). Ekranın "çalışıyor ama kendini kötü ifade ediyor" özetiyle değerlendiriyorum: dört P1'in tamamı düşük riskli, lokal düzeltmelerdir.
