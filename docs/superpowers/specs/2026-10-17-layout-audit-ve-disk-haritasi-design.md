# Layout Denetimi ve Disk Haritası — Tasarım Belgesi

Tarih: 2026-10-17
Durum: Kullanıcı onaylı (2026-10-17): Treemap + liste; L1–L10 düzeltmelerinin tamamı uygulanacak
Kapsam: Tauri arayüzü (`ui/index.html`, `ui/app.js`) + Rust komut katmanı.
Kanıt: `ui/` statik sunucuda (IPC'siz web önizleme) 1080×800 ve 800×600
görünümlerinde 10 ekranın ekran görüntüsü + kaynak okuma. Yerel pencere
(gerçek Tauri) ekran kaydı izni olmadığı için yakalanamadı; tarama sonrası
durumlar yalnız koddan denetlendi.

## Bölüm A — Layout denetimi (önem sırasıyla)

| # | Önem | Bulgu | Kanıt | Öneri |
|---|---|---|---|---|
| L1 | Yüksek | **Boş çöl sendromu geri geldi.** Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar ve Başlangıç ekranlarının boş durumu = hero + tek cümlelik kart; 1080×800'de ekranın %60–70'i boş. | `index.html:990-1147` (ve benzeri 5 pane), ekran görüntüleri | Boş durumu bilgilendirici yap: "Ne taranır?" 3'lü mini kart + Son tarama özeti (istatistiklerden) + ilgili güvenlik notu. Disk Haritası boş durumunda gerçek disk halkası (kullanılan/boş). |
| L2 | Yüksek | **Ekran değişince kaydırma konumu taşınıyor.** `switchView` `scrollTo(0,0)` yapmıyor; Sistem İzleme'de aşağı inip Ayarlar'a geçince hero görünmüyor, sayfa ortasına inilmiş oluyor. | `app.js:915-948`; Ayarlar/İstatistikler görüntüleri hero'suz açıldı | `switchView` içinde `window.scrollTo({top:0})` + hedef pane `h1`'e `focus()` (erişilebilirlik). |
| L3 | Yüksek | **Üstte ölü alan.** Sabit header `h-12` + `main pt-12` + `p-6/8` + her pane'de `h-10` sürükleme şeridi + `gap-6` → içerik ~140 px aşağıda başlıyor. Header'ın kendisi `data-tauri-drag-region` değil; şerit onun yerine konmuş. | `index.html:750,768,782,992,…` | Header'ı sürükleme bölgesi yap, pane başındaki `h-10` şeritleri kaldır (+40 px içerik). |
| L4 | Orta | **Genel Bakış hero'su varsayılan pencere genişliğinde (1080) kırılıyor.** Maskot bloğu `max-w-xl` + CTA bloğu ~710 px içerik genişliğine sığmıyor; CTA'lar sola, altına düşüyor; sağ yarı boş nokta deseni. Butonlar `lg:flex-col` ile alt alta, onay kutuları solda sıkışık. | `index.html:789-829`, 1080 görüntüsü | 1280 altında bilinçli dikey düzen: iki buton yan yana eşit genişlikte, onay kutuları butonların sağında iki sütun; `max-w-xl` kaldır. |
| L5 | Orta | **Sahte/dekoratif kabuk öğeleri.** Üst header marka+başlığı kenar çubuğunu tekrar ediyor; "CANLI KORUMA" rozeti ve avatar butonu gerçek zamanlı koruma ve hesap ima ediyor (ikisi de yok; AGENTS.md hesap/bulut yasağı). Kenar çubuğunda "v3.4 Yardımcı" (gerçek sürüm 0.1.0) ve sabit "SİSTEM HARİKA". | `index.html:663-667,738-744,750-764` | Header = sürükleme çubuğu + aktif ekran adı. Rozet ve avatar kaldır. Sürümü Cargo'dan (`app.getVersion()`) göster. Durum tepsisi yalnız gerçek cihaz satırını göstersin. |
| L6 | Orta | **Üç farklı KPI kart dili.** Genel Bakış: ikon üstte, metin altta, `justify-between` ile uzun/boş kutu; Çift Dosyalar: yatay kompakt; Sistem İzleme: dikey + ilerleme çubuğu. | `index.html:867-909,1447-1475,1838+` | Tek KPI bileşeni (yatay: ikon sol, değer sağ, alt satır açıklama). Genel Bakış tile'ları %40 kısalır. |
| L7 | Orta | **Sistem İzleme ilk açılışta sahte sıfırlar.** "%0 Yük", "0.0 GB", "%0 Dolu" veri gelmeden görünüyor; Genel Bakış aynı durumda doğru şekilde "—" kullanıyor. "Canlı" deniyor ama yalnız elle "Yenile" var. | `index.html` sistem-izleme `sysCpuVal/sysRamVal/sysSsdVal` | Başlangıç değeri "—". "Canlı izle" anahtarı (5 sn örnekleme, pane görünürken; dosya taraması değildir). |
| L8 | Düşük | **Yalnız buton taşıyan kartlar.** Sistem İzleme ve İstatistikler'de "Yenile" tek başına tam genişlik kartta; Ayarlar aynı butonu hero'nun sağına koymuş. | `index.html` sistem-izleme/istatistikler hero altı | Butonu hero'nun sağına taşı (Ayarlar deseni), kartı kaldır. |
| L9 | Düşük | **Ayarlar'da sahte kontrol ve ham birim.** "Sıfır Ağ / Telemetri kapalı" devre dışı-işaretli onay kutusu; "Büyük dosya eşiği (bayt)" alanı `524288000` gibi ham bayt. | `index.html:2211-2231` | Onay kutusu → durum rozeti/metin. Eşik alanı MB cinsinden (dönüşüm JS'te). |
| L10 | Düşük | **800 px'de kapsam çipleri 3 satıra kırılıyor**, Finder çipi yalnız kalıyor (Çift Dosyalar, Fotoğraflar). | 800×600 görüntüleri | Çipleri 2 satıra sığdır: Finder çipini "Seçili konum" satırının sağına al. |

Doğrulanmadı: koyu mod, VoiceOver, tarama sonrası sonuç düzenleri (gerçek pencere).

## Bölüm B — Disk Haritası (yeni araç)

### Amaç
Kullanıcının "disk boyutu ağırlığını görme, silme, düzenleme" isteği: seçilen
kökten (varsayılan ev klasörü) başlayarak hangi klasör/dosyanın ne kadar yer
kapladığını anında görmek, içine inmek, büyük öğeleri seçip güvenle Çöp
Sepeti'ne taşımak. Piyasa referansları: DaisyDisk (sunburst), GrandPerspective/
WinDirStat (treemap), OmniDiskSweeper (sütun liste), CleanMyMac Space Lens.

### Yaklaşımlar
1. **Treemap + sıralı liste (önerilen).** Squarified treemap (Canvas 2D, iç
   içe 2 seviye) solda, boyuta göre sıralı çocuk listesi sağda; ikisi hover ile
   eşlenik. 800 px'de alt alta. En yüksek bilgi yoğunluğu, bağımlılık yok.
2. **Sunburst (DaisyDisk tarzı).** Görsel olarak çekici; 800×600 minimum
   pencerede etiketler okunmaz, küçük dilimler seçilemez. Aynı veri modeli ile
   sonradan eklenebilir.
3. **Yalnız liste + oran çubukları.** En ucuz; "ağırlığı görme" hissi zayıf.

Karar önerisi: 1. (2. ileride opsiyonel görünüm).

### Mimari
- `src/scanner/disk_map.rs` (yeni): `DiskNode { name, kind: Dir|File|Package|Folded, logical, allocated, files, dirs, inode, device, modified, children, truncated }`.
  `scan_tree(root: &SelectedRoot, opts, cancelled, progress)`: yinelemesiz
  (stack) yetenek-göreli gezinme; symlink atlanır, aygıt sınırı geçilmez,
  paketler (`.app/.bundle/.framework/.photoslibrary/…`) yalnız boyut için
  salt-okunur gezilir ve yaprak olur; `nlink>1` hard link'ler `(dev,ino)` ile
  bir kez sayılır; `allocated = blocks*512`. Dizin başına en büyük 200 dosya
  tek tek tutulur, kalanı "… diğer K dosya" düğümünde toplanır (bellek
  sınırı). Her 256 girdide ilerleme: `{entries, bytes, currentDir}`.
  Yardımcılar: `top_files(n)`, `kind_breakdown()` (mevcut
  `FileKindGroup::from_extension` genişletilerek: Belge, Görsel, Müzik, Video,
  Arşiv, Uygulama/Paket, Geliştirme, Diğer).
- `src/cleanup.rs`: `move_directory` (mevcut `move_verified` üstünde; doğrulama:
  symlink değil, dizin, aynı aygıt, inode eşleşir). Dosyalar mevcut
  `move_selected` yolunu kullanır.
- `src/tauri_commands/disk_map.rs` (yeni):
  - `start_disk_map_scan(folder: Option<String>, on_progress: Channel<DiskMapProgressDto>) -> DiskMapScanDto`
    (`scanId`, kök düğüm + 1 seviye çocuk, toplamlar, tür kırılımı, en büyük
    50 dosya, atlananlar, süre). Ağaç `static DISK_TREES` içinde tutulur.
  - `cancel_disk_map_scan()` (tek seferde tek tarama; global iptal bayrağı).
  - `get_disk_map_children(scanId, path: Vec<String>) -> Vec<DiskNodeDto>`
    (2 seviye derin, boyut sıralı, 60 çocuk üstü katlanır).
  - `trash_disk_map_items(scanId, paths: Vec<Vec<String>>) -> CleanReportDto`:
    `open_trash` ön kontrolü (FDA bandı), kök kimlik yeniden doğrulama, her öğe
    için ebeveyn zinciri açılır, taşıma, ağaç bellekte güncellenir, istatistik
    `StatsCategory::Other`.
  - Korunan yollar (işaretlenemez, kilit rozeti): `Library` kökü,
    `Library/Keychains`, `Library/Application Support/MacCare`,
    `Library/Mobile Documents`, `.Trash`, `.ssh`, `.gnupg`, ev kökündeki
    nokta öğeler.
- `src/main.rs`: 4 komut kaydı. `tauri.conf.json` değişmez (asset scope gerekmez).

### Arayüz
- Nav: "Disk Haritası" (Temizlik grubu, Hızlı Temizlik'ten sonra), pane
  `#view-disk-haritasi`, `data-scan-idle/progress/results` sözleşmesi.
- Boş durum: kapsam çipleri (Ev klasörü ★, İndirilenler, Belgeler, Masaüstü,
  Filmler, Resimler, Finder…), "Haritayı Çıkar" birincil buton, gerçek disk
  halkası (kullanılan/boş, `get_system_metrics`), "Ne yapar / ne yapmaz" notu.
- İlerleme: gerçek sayaçlar (öğe, boyut, şu anki klasör) + İptal. Sahte aşama
  metni yok.
- Sonuç: breadcrumb (`~ › Library › Caches`), toplam, "Yeniden Tara",
  "Finder'da Göster". Sol treemap (tıkla: içine gir; Backspace/⌫ ve breadcrumb:
  yukarı; hover: ad/boyut/%; renk: tür), sağ liste (oran çubuğu, % ebeveyn,
  tür ikonu, onay kutusu, › gir, Finder). Sekmeler: Klasörler · En Büyük
  Dosyalar · Türe Göre. Yapışkan alt çubuk: "Seçili: N öğe · X GB" +
  "Seçilenleri Çöp Sepeti'ne Taşı" → mevcut `showConfirmModal` (ilk 20 yol
  listelenir) → rapor + ağaç yerinde güncellenir.
- Dosyalar: `ui/diskmap.js` (ayrı dosya; CSP `script-src 'self'` korunur),
  `index.html`'e pane + `<script src="diskmap.js">`. Yeni Tailwind sınıfları
  için statik CSS yeniden derlenir (`npx tailwindcss@3.4.17` önbellekte mevcut).
- Hareketi azalt: zoom animasyonu kapalı; `aria-label`/`role="tree"` liste.

### Hata işleme
- FDA yoksa taşıma öncesi tek ileti + `#fdaBanner` (mevcut yol).
- Okunamayan dizinler `issues` listesine; tarama durmaz.
- İptal: kısmi ağaç gösterilmez (mevcut `walk` davranışı), boş duruma dönülür.
- Taşıma sonrası kimlik uyuşmazlığı: öğe atlanır ve raporda görünür.

### Test stratejisi
- `tests/disk_map.rs` (tempdir): boyut toplamı, hard link tek sayım, symlink
  atlama, paket yaprak, 200 dosya katlama, iptal, korunan yol reddi, sahte
  backend ile taşıma + ağaç güncelleme, başka aygıt → analiz-only.
- `tests/ui_contract.rs`: yeni komutlar kayıtlı, pane ve `data-scan-*`
  bölgeleri var, `diskmap.js` inline script içermiyor, CSP değişmedi.
- Kapılar: `rtk cargo test`, `fmt --check`, `clippy -D warnings`,
  `git diff --check`, `node --check ui/diskmap.js`; `tauri build` + yerel pencere
  denetimi (800×600 ve 1080×800).

### Kapsam dışı (v1)
Tüm disk `/` taraması (sistem bölümü ayrı mount, TCC), başka kullanıcılar,
kalıcı silme, otomatik tarama, sunburst görünümü.
