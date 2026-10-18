# MacCare Warm Retro-Tech İşlem Animasyon Sistemi (Motion System)

**Tarih:** 2026-10-14  
**Tasarım Dili:** Warm Retro-Tech / Neo-Brutalist  
**Renk Paleti:** Krem Zemin (`#FFF8EC`), Mürekkep Kontur/Yazı (`#2C3442` / `#141C29`), Mercan Aksan (`#FF6B6B`), Nane Yeşili (`#4ECDC4` / `#7CF6EC`), Kehribar Sarısı (`#FFDF9B`)  
**Kontur & Gölge Sözleşmesi:** `2px solid #2C3442`, sert ofset gölgeler (`shadow-[2px_2px_0px_#2C3442]`, `shadow-[3px_3px_0px_#2C3442]`, `shadow-[4px_4px_0px_#2C3442]`)  
**Koyu Tema Kapsamı:** `html.dark` altında koyu arka plan (`#1B212C`), açık fildişi kontur/gölge (`#F2EDE3` / `rgba(242, 237, 227, 0.18)`), mercan vurgu (`#FF8A8A`)  
**Temel Prensip:** **SIFIR TOAST (No Toasts).** Tüm bildirim ve geri bildirimler kullanıcının eylemi gerçekleştirdiği bağlama doğrudan kenetlenir (satır içi uyarı bandı, buton durum dönüşümü, damga efekti, kart uçuşu).

---

## 1. Tasarım Mimarisi ve Hareket Felsefesi

Modern web ve masaüstü arayüzlerinde sıkça kullanılan yüzen toast bildirimleri, kullanıcının odaklandığı çalışma alanından kopuktur ve ekranın köşesinde dikkat dağıtıcı yüzen kutular oluşturur. MacCare'in Warm Retro-Tech neo-brutalist felsefesi ise **fiziksel, mekanik ve dokunsal (tactile)** hissettiren analog kontrol paneli estetiğine dayanır:

1. **Bağlamsal Kenetlenme (In-Situ Anchoring):** Bir işlem hata verdiğinde ekranın sağ altına toast fırlatılmaz; hatayı tetikleyen buton veya kart sarsılır ve hemen altına 2px mürekkep çerçeveli, ofset gölgeli bir **Satır İçi Uyarı Bandı (Inline Alert Strip)** kenetlenir.
2. **Mekanik Yay Fiziği (Mechanical Spring Curves):** Akıcı/kaygan iOS animasyonları yerine; daktilo, kasetçalar ve retro oyun konsolları hissi veren yaylanmalı, hafif aşmalı (`overshoot`) ve mekanik oturmalı eğriler kullanılır (`cubic-bezier(0.34, 1.56, 0.64, 1)` ve `cubic-bezier(0.16, 1, 0.3, 1)`).
3. **Erişilebilirlik ve `reduceMotion` Tam Uyumu:** Hem işletim sistemi tercihi (`prefers-reduced-motion: reduce`) hem de MacCare Ayarlar ekranındaki `preferences.reduceMotion` (`cachedReduceMotion`) bayrağı kontrol edilir. Hareket bastırıldığında tüm ölçekleme/uçma/sarsıntı efektleri anında son duruma (`instant snap`) geçer.
4. **Karanlık Tema (`maccare-dark`) Bütünlüğü:** Tüm hareketli elemanlar, damgalar, satır içi uyarı bantları ve radar çizgileri `html.dark` seçicisi altında koyu zemin ve açık mürekkep konturlarına tam uyumludur.

---

## 2. İşlem → Animasyon Eşleme Tablosu

| # | İşlem (Operation) | Tetikleyici / UI Kaynağı | Hedef Element / ID Sözleşmesi | Animasyon & Görsel Karakter | CSS Sınıfları & Keyframe | JS Çağrısı (`applyOperationMotion`) | Hareketi Azaltma (`reduceMotion`) | Karanlık Tema (`html.dark`) |
|---|---|---|---|---|---|---|---|---|
| **1** | **Tarama Başlama** | `qcScanBtn`, `dupScanBtn`, `photosScanBtn`, `browserScanBtn`, `appsScanBtn`, `startupScanBtn`, `quickScanBtn` | `#qcProgressBar`, `#qcScanStatusText`, ilgili terminal kartı | İlerleme çubuğu rayı üzerinde süzülen parlak neon radar lazeri + durum rozetinde mekanik titreşim. | `animate-radar-sweep`, `radarSweep`, `radarBeam` | `applyOperationMotion('scan_start', triggerBtn, { trackId: 'qcProgressBar' })` | Çubuk statik %45 doluma geçer, radar çizgisi gizlenir. | Radar huzmesi `#7CF6EC` ve `#FF6B6B` parlak neon tonlarında kalır. |
| **2** | **Tarama Tamamlanma** | Tarama IPC yanıtının gelmesi | `#kpi1_val`, `#qcCacheSize`, `#qcLogsSize`, `#trashSizeDisplay`, sonuç kartları | Sayısal sayaç yukarı sayar (0'dan hedefe), ardından -6° açılı neo-brutalist onay damgası (`[HAZIR]`) kart üzerine mekanik olarak iner. | `animate-kpi-count`, `animate-stamp-slam`, `stampSlam` | `applyOperationMotion('scan_complete', kpiContainer, { countFrom: 0, countTo: bytes, stampText: 'TEMİZLİĞE HAZIR' })` | Sayaç doğrudan nihai metne geçer; damga ani belirir (ölçeksiz). | Damga zemini koyu kiremit (`#3A2E2A`), konturu açık fildişi (`#F2EDE3`). |
| **3** | **Temizlik** | `qcCleanBtn`, `dupCleanBtn`, `photosCleanBtn`, `browserCleanBtn` onayından sonra | Temizlenen liste kartları ve Çöp Kutusu ikonu (`#trashCard`, `#trashOpenBtn`) | Seçili dosya/kategori kartları küçülerek ve dönerek çöp kutusu ikonuna doğru kavisli uçar; çöp kutusu hafifçe yutma refleksi yapar; temizlik butonu yeşil/turkuaz "Temizlendi ✓" rozetine dönüşür. | `animate-card-fly`, `animate-trash-swallow`, `animate-btn-success`, `cardFlyToTrash` | `applyOperationMotion('clean', cleanBtn, { cardSelector: '.selected-clean-card', trashTarget: '#trashCard' })` | Kartlar uçar yerine anında DOM'dan kaybolur; buton anında "Temizlendi ✓" olur. | Buton başarı durumu `#7CF6EC` zemin ve `#141C29` yazı ile yüksek kontrast verir. |
| **4** | **Klasör Seçme** | `dupSelectFolderBtn`, klasör önayar çipleri (`dupPresetDownloads`, `dupPresetDocuments` vb.) | Tıklanan çip veya Finder buton container | Neo-brutalist basma ve yaylanma (`micro-press`), kart kenarında 2px mürekkep halka atımı ve köşede `[SEÇİLDİ]` pulunun belirmesi. | `animate-chip-select`, `animate-pul-pop`, `chipSelectSpring` | `applyOperationMotion('select_folder', clickedChip, { label: '~/Downloads' })` | Anında aktif sınıfı eklenir, yaylanma/ölçekleme yapılmaz. | Çip aktif zemini `#FF8A8A` / `#3A2E2A` ve beyaz/fildişi kontur. |
| **5** | **Tema Değişimi** | `themeLight`, `themeDark`, `themeSystem` radyo seçimleri | `document.documentElement` (`html.dark`) | Ekran genelinde tüm renklerin, arka planların ve ofset gölgelerin 320ms akıcı morfolojik yumuşak geçişi (`theme-transitioning`). | `.theme-transitioning`, `themeSmoothTransition` | `applyOperationMotion('theme_change', document.documentElement, { mode: 'Koyu' })` | Anında koyu/açık sınıfları değişir; geçiş süresi 0ms. | Renk değişkenleri anında dark token'lara kilitlenir. |
| **6** | **Ekran Geçişi** | Kenar çubuğu nav bağlantıları (`[data-view]`) | `#view-${viewId}` (`.view-pane`) | Önce eski ekran 50 ms içinde solar (`paneExit`: opacity 1→0, translateY 0→-4px), ardından yeni ekran aşağıdan 18px yukarı kayarak ve hafifçe yaylanarak 200 ms'de yerine oturur (`Slide & Settle`). Sıralı çıkış → takas → giriş; hızlı tıklamada son hedef kazanır; toplam ≤ 300 ms. | `animate-view-settle`, `viewSlideInSettle` | `switchView(viewId)` → `paneExit(eskiPane)` → `swapToView` → `motionScreenTransition(targetPane)`; `direction` seçeneği uygulanmadı (yön-farkındalığı kapsam dışı) | Çıkış ve giriş animasyonu atlanır: ekran anında görünür (`hidden` sınıfı kalkar, kayma yok). | Koyu zemin `#1B212C` üzerinde yırtılma veya titreme olmadan oturur. |
| **7** | **Yenile (Gauge)** | `sysMonitorRefreshBtn`, istatistik yenile butonu | `#sysCpuBar`, `#sysRamBar`, `#sysSsdBar`, `#thermalBar`, sayaçlar | Yenile ikonu mekanik 360° döner; ibre ve bar göstergeleri 0'dan hedefe yaylanarak dolar; bar üzerinde neon parlama çizgisi kayar. | `animate-gauge-fill`, `animate-gauge-shimmer`, `gaugeFillElastic` | `applyOperationMotion('refresh_gauge', refreshBtn, { gauges: ['sysCpuBar', 'sysRamBar', 'sysSsdBar'] })` | Barlar doğrudan hedef yüzdesine uzanır; parıltı ve döngü kalkar. | Bar arka planı `#232B39`, dolguları parlak neon korall/turkuaz. |
| **8** | **Finder'da Aç** | `trashOpenBtn`, `dupShowInFinder` butonları | Tıklanan buton veya dosya satırı | Buton merkezinden dışa doğru genişleyen çift retro mürekkep halkası (finder radar ping); buton "Açıldı ✓" durumuna sıçrar. | `animate-finder-launch`, `finderRingExpand` | `applyOperationMotion('open_in_finder', openBtn, { path: '~/.Trash' })` | Buton metni doğrudan güncellenir; halka dalgası oluşmaz. | Dalga halkası `rgba(242, 237, 227, 0.35)` ile görünür kalır. |
| **9** | **Hata (Sarsıntı)** | IPC hatası, yetkisiz erişim, boş seçim uyarısı | Hatalı buton ve hemen altına açılan satır içi uyarı bandı | Buton şiddetli mekanik sarsıntı yapar (`animate-shake`); altına 2px mürekkep konturlu ve ofset gölgeli **Satır İçi Uyarı Bandı** akordeon gibi açılır (Toast YOK). | `animate-shake`, `animate-inline-alert`, `inlineAlertDrop` | `applyOperationMotion('error', triggerBtn, { message: 'Önce bir hedef seçin', autoDismissMs: 4000 })` | Sarsıntı iptal; uyarı bandı animasyonsuz anında açılır. | Uyarı bandı zemin `#5C2A2A`, yazı `#FFB4AB`, kontur `#FFB4AB`. |
| **10** | **Boş Durum** | `#dupEmptyState`, `#appsEmptyState`, boştaki maskotlar | Maskot görselleri (`.mascot-character`, hero logoları) | Boş durum maskotu ve robot konuşma balonu sakin nefes alma ve hafif salınım (`gentle bobbing & breathing`) yapar. | `animate-mascot-bob`, `mascotGentleBob` | `applyOperationMotion('empty_idle', mascotElement, { active: true })` | Maskot tamamen statik durur (`transform: none`). | Maskot koyu zemin üzerinde konturlarıyla net seçilir. |
| **11** | **Düğme Durumları** (basma, klavye odağı, devre dışı, çalışıyor) | Tüm `<button>` öğeleri (global kural; işaretleme değişmez) | `button`, `button[aria-busy="true"]`, `button:disabled` | Gölgeli düğme basılınca 2 px çöker ve gölgesi kalkar; gölgesiz küçük düğme (ikon, çip, sekme) 0.96 ölçeklenir (geniş olanlar yalnız koyulaşır); klavye odağında 3 px mercan halka; devre dışı düğme %50 soluk ve `not-allowed`; çalışan düğme `progress` imleci, dönen ikon ve kısa etiket ("Taşınıyor…") gösterir, genişliği küçülmez (`min-width` kilidi). | `--focus-ring`, `--dur-press`, `.maccare-btn-label` | `MacCareMotion.setButtonBusy(btn, true, 'Taşınıyor…')` / `setButtonBusy(btn, false)` / `buttonReset(btn)` | Basma ve hover yer değiştirmez (`transform: none`); gölge anında kalkar, gölgesiz düğme `brightness(0.92)` (geniş olanlar `0.94`) olur. | Odak halkası `#FF8A8A`; basma ve devre dışı gölgesi, koyu gölge kuralları (`!important`) geçilerek kalkar. |
| **12** | **Sonuç Yanıtı** (buton sonrası geri dönüş) | `showResultMotion(btn, ok, message, opts)` çağıran temizleme/taşıma akışları | Tetikleyici düğme + hemen altındaki satır içi bant | Başarıda düğme `data-state="success"` olur: mint dolgu soldan süpürür (450 ms), etiket "N öğe · X ✓"e sayaçla (520 ms) döner ve 2,4 sn sonra özgün içeriğine birebir geri yazılır; hatada düğme başarı göstermez, sarsılır ve altına uyarı bandı açılır. | `button[data-state="success"]`, `btnFillSweep`, `btnLabelIn`, `.maccare-btn-label` | `MacCareMotion.buttonResult(btn, ok, { label, metrics: { items, bytes } })`; `showResultMotion(btn, ok, message, { metrics })` | Sayaç yok: etiket anında son değerde; dolgu süpürmesi anında biter. | Başarı dolgusu `#7CF6EC`, yazı `#141C29` (`!important`: `html.dark .text-on-surface` gibi koyu tema yardımcıları mint dolguda yazıyı okunmaz kılıyordu), kontur `#F2EDE3`. |
| **13** | **Disk Haritası: Görsellik ve Seçim** (karo girişi, tarama birleşimi, dokununca seçme) | Disk Haritası → "Haritayı Çıkar"; karo/satır dokunuşu | `#dmTreemap` (SVG), `[data-scan-progress] .dm-scan`, `#dmList .dm-row` | Tarama sürerken 6 renkli karo yukarıdan düşüp birleşir (2,8 sn döngü); sonuçta karolar 30 ms aralıkla yaylanarak belirir; hover'da karo 1–2 px yükselir; boş klasörde maskot çizimi görünür. Dokununca karoda mercan halka + onay rozeti `pulPop` ile belirir, satır arka planı 150 ms'de nane tonuna geçer; korunan öğeye dokunmak karoyu/satırı sallar ve satır içi uyarı bandı açar. | `dmTileIn`, `dmAssemble`, `.dm-tile.is-selected`, `.dm-row.is-selected`, `animate-shake` | `renderTreemap(true)`, `activateEntry(...)` (`ui/diskmap.js`) | Giriş kademesi, tarama döngüsü ve sallanma yok; seçim durumu anında görünür. | Karo renkleri aynı; seçili satır `#17403D` zemin, `#F2EDE3` kontur. |

---

## 3. Hazır CSS Bloğu (`maccare-motion.css`)

Bu stil bloğu, `ui/index.html` içerisindeki `<style id="maccare-motion">` içerisine eklenmeye veya `ui/` içine derleme zamanında aktarılmaya hazırdır.

```css
/* ==========================================================================
   MACCARE WARM RETRO-TECH MOTION SYSTEM (NEO-BRUTALIST)
   Tasarım: 2px Solid Ink, Ofset Gölgeler, Mekanik Yay Eğrileri
   Kısıt: Sıfır Toast, Bağlamsal Satır İçi Geri Bildirim
   ========================================================================== */

:root {
  --motion-ink: #2C3442;
  --motion-cream: #FFF8EC;
  --motion-coral: #FF6B6B;
  --motion-teal: #4ECDC4;
  --motion-amber: #FFDF9B;
  --motion-shadow: 3px 3px 0px #2C3442;
  --motion-shadow-sm: 2px 2px 0px #2C3442;
  --motion-shadow-lg: 4px 4px 0px #2C3442;
  --ease-spring: cubic-bezier(0.34, 1.56, 0.64, 1);
  --ease-mechanical: cubic-bezier(0.2, 0.8, 0.2, 1);
  --ease-smooth: cubic-bezier(0.16, 1, 0.3, 1);
}

html.dark {
  --motion-ink: #F2EDE3;
  --motion-cream: #1B212C;
  --motion-coral: #FF8A8A;
  --motion-teal: #7CF6EC;
  --motion-amber: #E8C766;
  --motion-shadow: 3px 3px 0px rgba(242, 237, 227, 0.18);
  --motion-shadow-sm: 2px 2px 0px rgba(242, 237, 227, 0.18);
  --motion-shadow-lg: 4px 4px 0px rgba(242, 237, 227, 0.18);
}

/* --------------------------------------------------------------------------
   (1) TARAMA BAŞLAMA: Radar Süzülmesi ve Lazer Taraması
   -------------------------------------------------------------------------- */
@keyframes radarSweep {
  0% {
    left: -30%;
    opacity: 0;
  }
  20% {
    opacity: 1;
  }
  80% {
    opacity: 1;
  }
  100% {
    left: 110%;
    opacity: 0;
  }
}

.radar-sweep-track {
  position: relative;
  overflow: hidden;
}

.radar-sweep-beam {
  position: absolute;
  top: 0;
  bottom: 0;
  width: 28%;
  background: linear-gradient(
    90deg,
    transparent 0%,
    rgba(78, 205, 196, 0.4) 50%,
    #4ECDC4 85%,
    #FFF8EC 100%
  );
  filter: drop-shadow(0 0 6px #4ECDC4);
  pointer-events: none;
  animation: radarSweep 1.8s ease-in-out infinite;
}

html.dark .radar-sweep-beam {
  background: linear-gradient(
    90deg,
    transparent 0%,
    rgba(124, 246, 236, 0.3) 50%,
    #7CF6EC 85%,
    #FFFFFF 100%
  );
  filter: drop-shadow(0 0 8px #7CF6EC);
}

/* --------------------------------------------------------------------------
   (2) TARAMA TAMAMLANMA: Damga Vurma & KPI Sayacı Titreşimi
   -------------------------------------------------------------------------- */
@keyframes stampSlam {
  0% {
    opacity: 0;
    transform: scale(2.2) rotate(-16deg);
  }
  70% {
    opacity: 1;
    transform: scale(0.92) rotate(-5deg);
  }
  85% {
    transform: scale(1.06) rotate(-7deg);
  }
  100% {
    opacity: 1;
    transform: scale(1) rotate(-6deg);
  }
}

@keyframes kpiRebound {
  0% { transform: scale(1); }
  50% { transform: scale(1.08); color: #FF6B6B; }
  100% { transform: scale(1); }
}

.animate-stamp-slam {
  display: inline-block;
  transform-origin: center center;
  animation: stampSlam 420ms var(--ease-spring) forwards;
  will-change: transform, opacity;
}

.animate-kpi-rebound {
  animation: kpiRebound 360ms var(--ease-spring);
}

.maccare-stamp-badge {
  display: inline-flex;
  align-items: center;
  gap: 0.25rem;
  padding: 0.2rem 0.65rem;
  border: 2px solid var(--motion-ink);
  background-color: var(--motion-coral);
  color: #141C29;
  font-family: 'Space Grotesk', ui-sans-serif, system-ui;
  font-weight: 800;
  font-size: 11px;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  border-radius: 0.5rem;
  box-shadow: var(--motion-shadow-sm);
}

html.dark .maccare-stamp-badge {
  background-color: #FF8A8A;
  color: #141C29;
  border-color: #F2EDE3;
}

/* --------------------------------------------------------------------------
   (3) TEMİZLİK: Kartların Çöp Kutusuna Uçuşu & Buton Başarı Dönüşümü
   -------------------------------------------------------------------------- */
@keyframes cardFlyToTrash {
  0% {
    opacity: 1;
    transform: translate(0, 0) scale(1) rotate(0deg);
  }
  40% {
    opacity: 0.9;
    transform: translate(calc(var(--target-x, 150px) * 0.3), -40px) scale(0.75) rotate(6deg);
  }
  85% {
    opacity: 0.3;
    transform: translate(var(--target-x, 250px), var(--target-y, 180px)) scale(0.2) rotate(16deg);
  }
  100% {
    opacity: 0;
    transform: translate(var(--target-x, 250px), var(--target-y, 180px)) scale(0.05) rotate(24deg);
  }
}

@keyframes trashSwallow {
  0% { transform: scale(1); }
  35% { transform: scale(1.18) rotate(-4deg); }
  70% { transform: scale(0.92) rotate(2deg); }
  100% { transform: scale(1) rotate(0deg); }
}

.animate-card-fly {
  pointer-events: none;
  animation: cardFlyToTrash 620ms cubic-bezier(0.4, 0, 0.2, 1) forwards;
  will-change: transform, opacity;
}

.animate-trash-swallow {
  animation: trashSwallow 450ms var(--ease-spring);
}

/* --------------------------------------------------------------------------
   (4) KLASÖR SEÇME: Çip Yaylanması & Seçim Pulu Belirmesi
   -------------------------------------------------------------------------- */
@keyframes chipSelectSpring {
  0% { transform: scale(1); }
  40% { transform: scale(0.93) translateY(2px); }
  75% { transform: scale(1.04) translateY(-1px); }
  100% { transform: scale(1) translateY(0); }
}

@keyframes pulPop {
  0% {
    opacity: 0;
    transform: scale(0.4);
  }
  70% {
    transform: scale(1.2);
  }
  100% {
    opacity: 1;
    transform: scale(1);
  }
}

.animate-chip-select {
  animation: chipSelectSpring 320ms var(--ease-spring);
}

.animate-pul-pop {
  animation: pulPop 280ms var(--ease-spring) forwards;
}

/* --------------------------------------------------------------------------
   (5) TEMA DEĞİŞİMİ: Yumuşak Morfolojik Geçiş
   -------------------------------------------------------------------------- */
.theme-transitioning,
.theme-transitioning *,
.theme-transitioning *:before,
.theme-transitioning *:after {
  transition: background-color 320ms var(--ease-smooth),
              border-color 320ms var(--ease-smooth),
              color 320ms var(--ease-smooth),
              box-shadow 320ms var(--ease-smooth),
              fill 320ms var(--ease-smooth),
              stroke 320ms var(--ease-smooth) !important;
  transition-delay: 0s !important;
}

/* --------------------------------------------------------------------------
   (6) EKRAN GEÇİŞİ: Kaydır + Otur (Slide & Settle)
   -------------------------------------------------------------------------- */
@keyframes viewSlideInSettle {
  0% {
    opacity: 0;
    transform: translateY(18px) scale(0.995);
  }
  65% {
    opacity: 1;
    transform: translateY(-2px) scale(1.002);
  }
  100% {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}

.animate-view-settle {
  animation: viewSlideInSettle 200ms var(--ease-spring) forwards;
  will-change: transform, opacity;
}

/* --------------------------------------------------------------------------
   (7) YENİLE: Gauge / Sayaç Dolumu ve Parlama
   -------------------------------------------------------------------------- */
@keyframes gaugeSpinMechanical {
  0% { transform: rotate(0deg); }
  80% { transform: rotate(380deg); }
  100% { transform: rotate(360deg); }
}

@keyframes gaugeShimmer {
  0% { transform: translateX(-100%); }
  100% { transform: translateX(200%); }
}

.animate-gauge-spin {
  animation: gaugeSpinMechanical 650ms var(--ease-mechanical);
}

.gauge-track-wrapper {
  position: relative;
  overflow: hidden;
}

.gauge-shimmer-bar:after {
  content: '';
  position: absolute;
  top: 0;
  left: 0;
  width: 40%;
  height: 100%;
  background: linear-gradient(
    90deg,
    transparent 0%,
    rgba(255, 255, 255, 0.45) 50%,
    transparent 100%
  );
  animation: gaugeShimmer 950ms ease-out forwards;
}

/* --------------------------------------------------------------------------
   (8) FINDER'DA AÇ: Dışa Doğru Radar Halka Yayılması
   -------------------------------------------------------------------------- */
@keyframes finderOutwardRipple {
  0% {
    transform: scale(0.9);
    opacity: 0.8;
    box-shadow: 0 0 0 0 rgba(78, 205, 196, 0.7);
  }
  70% {
    transform: scale(1.04);
    box-shadow: 0 0 0 8px rgba(78, 205, 196, 0);
  }
  100% {
    transform: scale(1);
    opacity: 1;
    box-shadow: 0 0 0 0 rgba(78, 205, 196, 0);
  }
}

.animate-finder-launch {
  animation: finderOutwardRipple 480ms var(--ease-spring);
}

/* --------------------------------------------------------------------------
   (9) HATA: Mekanik Sarsıntı ve SATIR İÇİ Uyarı Bandı (Toast Değil!)
   -------------------------------------------------------------------------- */
@keyframes neoBrutalistShake {
  0%, 100% { transform: translateX(0); }
  15% { transform: translateX(-7px) rotate(-1deg); }
  30% { transform: translateX(6px) rotate(1deg); }
  45% { transform: translateX(-5px); }
  60% { transform: translateX(4px); }
  75% { transform: translateX(-2px); }
  90% { transform: translateX(1px); }
}

@keyframes inlineAlertDrop {
  0% {
    opacity: 0;
    max-height: 0;
    transform: translateY(-8px) scale(0.96);
    margin-top: 0;
  }
  60% {
    opacity: 1;
    max-height: 140px;
    transform: translateY(2px) scale(1.01);
  }
  100% {
    opacity: 1;
    max-height: 140px;
    transform: translateY(0) scale(1);
    margin-top: 0.75rem;
  }
}

.animate-shake {
  animation: neoBrutalistShake 520ms cubic-bezier(0.36, 0.07, 0.19, 0.97) both;
}

.animate-inline-alert {
  animation: inlineAlertDrop 320ms var(--ease-spring) forwards;
  will-change: transform, opacity, max-height;
}

/* Satır İçi Neo-Brutalist Uyarı Bandı Bileşeni */
.maccare-inline-alert {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 0.75rem;
  padding: 0.75rem 1rem;
  border-radius: 0.875rem;
  border: 2px solid #2C3442;
  background-color: #FFDAD6;
  color: #93000A;
  box-shadow: var(--motion-shadow);
  font-family: 'Plus Jakarta Sans', ui-sans-serif, system-ui;
  font-size: 13px;
  font-weight: 700;
  position: relative;
  overflow: hidden;
  box-sizing: border-box;
}

html.dark .maccare-inline-alert {
  background-color: #5C2A2A;
  color: #FFB4AB;
  border-color: #FFB4AB;
  box-shadow: 3px 3px 0px rgba(255, 180, 171, 0.25);
}

.maccare-inline-alert.alert-warning {
  background-color: #FFDF9B;
  color: #433000;
  border-color: #2C3442;
}

html.dark .maccare-inline-alert.alert-warning {
  background-color: #433000;
  color: #FFDF9B;
  border-color: #E8C766;
}

.maccare-inline-alert-dismiss {
  cursor: pointer;
  padding: 0.2rem;
  border-radius: 0.375rem;
  display: flex;
  align-items: center;
  justify-content: center;
  border: 1px solid currentColor;
  transition: transform 120ms ease;
}

.maccare-inline-alert-dismiss:hover {
  transform: scale(1.1);
}

.maccare-inline-alert-dismiss:active {
  transform: scale(0.9);
}

/* Bandın altındaki otomatik sönme zaman çubuğu */
.maccare-inline-alert-timer {
  position: absolute;
  bottom: 0;
  left: 0;
  height: 3px;
  background-color: currentColor;
  opacity: 0.45;
  width: 100%;
  transform-origin: left;
}

/* --------------------------------------------------------------------------
   (10) BOŞ DURUM: Maskotun Hafif Salınımı (Gentle Bobbing & Breathing)
   -------------------------------------------------------------------------- */
@keyframes mascotGentleBob {
  0%, 100% {
    transform: translateY(0px) rotate(0deg);
  }
  33% {
    transform: translateY(-5px) rotate(1.2deg);
  }
  66% {
    transform: translateY(-2px) rotate(-1deg);
  }
}

@keyframes bubbleFloat {
  0%, 100% {
    transform: translateY(0px);
  }
  50% {
    transform: translateY(-3px);
  }
}

.animate-mascot-bob {
  animation: mascotGentleBob 3.6s ease-in-out infinite;
  transform-origin: center bottom;
}

.animate-bubble-float {
  animation: bubbleFloat 2.8s ease-in-out infinite;
}

/* --------------------------------------------------------------------------
   ERİŞİLEBİLİRLİK: REDUCED MOTION (Hareketi Azalt Tercihi)
   -------------------------------------------------------------------------- */
@media (prefers-reduced-motion: reduce) {
  *,
  *::before,
  *::after {
    animation-duration: 0.001ms !important;
    animation-iteration-count: 1 !important;
    transition-duration: 0.001ms !important;
    scroll-behavior: auto !important;
  }

  .radar-sweep-beam {
    display: none !important;
  }

  .animate-mascot-bob,
  .animate-bubble-float {
    animation: none !important;
    transform: none !important;
  }
}

/* JS tarafından reduceMotion tercihi kilitlendiğinde eklenen sınıf */
body.reduce-motion *,
body.reduce-motion *::before,
body.reduce-motion *::after {
  animation-duration: 0.001ms !important;
  animation-iteration-count: 1 !important;
  transition-duration: 0.001ms !important;
}
body.reduce-motion .radar-sweep-beam {
  display: none !important;
}
body.reduce-motion .animate-mascot-bob,
body.reduce-motion .animate-bubble-float {
  animation: none !important;
  transform: none !important;
}
```

---

## 4. JS Uygulama Katmanı (`MacCareMotion` Modülü)

Bu modül; `applyOperationMotion(op, element, options)` API'sini, sayı sayıcıyı, uçan kart fiziğini, satır içi uyarı bandı yönetimini ve `cachedReduceMotion` entegrasyonunu sağlar.

```javascript
/**
 * MacCare Warm Retro-Tech Motion & Inline Feedback Engine
 * Repo: maccleaner (Rust/Tauri)
 * Prensip: Sıfır Toast; 10 İşlem Animasyonu; Satır İçi Uyarı Bantları.
 */

export const MacCareMotion = (function () {
  'use strict';

  // 1. reduceMotion Durum Takibi
  let _cachedReduceMotion =
    typeof window !== 'undefined' &&
    window.matchMedia &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches;

  /**
   * Dışarıdan veya app.js preferences yüklemesinden reduceMotion bayrağını günceller
   * (GÜNCEL: etkin bayrak `!!enabled || osReducesMotion()`; bkz. §7.1)
   */
  function setReduceMotion(enabled) {
    _cachedReduceMotion = !!enabled;
    if (typeof document !== 'undefined' && document.body) {
      document.body.classList.toggle('reduce-motion', _cachedReduceMotion);
    }
  }

  function isReduceMotionActive() {
    return _cachedReduceMotion;
  }

  /**
   * Yardımcı: HTML güvenli dize kaçışı
   */
  function escapeHtml(str) {
    if (!str) return '';
    return String(str)
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  // --------------------------------------------------------------------------
  // (1) TARAMA BAŞLAMA: Radar Çizgisi
  // --------------------------------------------------------------------------
  function motionScanStart(triggerElement, options = {}) {
    if (triggerElement) {
      const icon = triggerElement.querySelector('.material-symbols-outlined');
      if (icon && !_cachedReduceMotion) {
        icon.classList.add('animate-spin');
      }
    }

    const trackId = options.trackId || 'qcProgressBar';
    const track = document.getElementById(trackId);
    if (!track) return;

    const parent = track.parentElement;
    if (parent) {
      parent.classList.add('radar-sweep-track');
      let beam = parent.querySelector('.radar-sweep-beam');
      if (!beam && !_cachedReduceMotion) {
        beam = document.createElement('div');
        beam.className = 'radar-sweep-beam';
        parent.appendChild(beam);
      }
    }
  }

  // --------------------------------------------------------------------------
  // (2) TARAMA TAMAMLANMA: KPI Sayacı + Damga Efekti
  // --------------------------------------------------------------------------
  function motionScanComplete(containerElement, options = {}) {
    // A) Radar huzmesini kaldır
    const trackId = options.trackId || 'qcProgressBar';
    const track = document.getElementById(trackId);
    if (track && track.parentElement) {
      const beam = track.parentElement.querySelector('.radar-sweep-beam');
      if (beam) beam.remove();
    }

    // B) KPI Sayacını Yukarı Saydır
    const valEl =
      typeof options.valElement === 'string'
        ? document.getElementById(options.valElement)
        : options.valElement || (containerElement ? containerElement.querySelector('.font-display') : null);

    if (valEl && options.countTo !== undefined && !_cachedReduceMotion) {
      animateNumberCount(valEl, options.countFrom || 0, options.countTo, {
        duration: options.duration || 600,
        suffix: options.suffix || '',
        formatFn: options.formatFn
      });
    }

    // C) Neo-Brutalist Damga Efekti
    const stampTarget = containerElement || valEl;
    if (stampTarget && options.stampText) {
      applyStampEffect(stampTarget, options.stampText);
    }
  }

  function animateNumberCount(element, start, end, { duration = 600, suffix = '', formatFn = null }) {
    if (_cachedReduceMotion) {
      element.innerHTML = formatFn ? formatFn(end) : `${end} ${suffix}`;
      return;
    }

    const startTime = performance.now();
    const isFloating = String(end).includes('.') || String(start).includes('.');

    function update(now) {
      const elapsed = now - startTime;
      const progress = Math.min(1, elapsed / duration);
      // easeOutExpo
      const ease = progress === 1 ? 1 : 1 - Math.pow(2, -10 * progress);
      const current = start + (end - start) * ease;

      if (formatFn) {
        element.innerHTML = formatFn(current);
      } else {
        const displayed = isFloating ? current.toFixed(1) : Math.round(current);
        element.innerHTML = `${displayed} <span class="font-headline-sm text-headline-sm text-on-surface-variant">${suffix}</span>`;
      }

      if (progress < 1) {
        requestAnimationFrame(update);
      } else {
        element.classList.add('animate-kpi-rebound');
        setTimeout(() => element.classList.remove('animate-kpi-rebound'), 360);
      }
    }

    requestAnimationFrame(update);
  }

  function applyStampEffect(targetElement, stampText) {
    const existing = targetElement.parentElement
      ? targetElement.parentElement.querySelector('.maccare-stamp-badge')
      : null;
    if (existing) existing.remove();

    const stamp = document.createElement('span');
    stamp.className = 'maccare-stamp-badge animate-stamp-slam';
    stamp.innerHTML = `<span class="material-symbols-outlined text-[14px]">verified</span> ${escapeHtml(stampText)}`;

    if (_cachedReduceMotion) {
      stamp.classList.remove('animate-stamp-slam');
    }

    if (targetElement.insertAdjacentElement) {
      targetElement.insertAdjacentElement('afterend', stamp);
    } else {
      targetElement.appendChild(stamp);
    }

    // 4.5 sn sonra yumuşakça kaldır
    setTimeout(() => {
      stamp.style.transition = 'opacity 240ms ease, transform 240ms ease';
      stamp.style.opacity = '0';
      stamp.style.transform = 'scale(0.8) rotate(-6deg)';
      setTimeout(() => stamp.remove(), 250);
    }, 4500);
  }

  // --------------------------------------------------------------------------
  // (3) TEMİZLİK: Kartların Çöpe Uçuşu & Buton Başarı Dönüşümü
  // --------------------------------------------------------------------------
  function motionClean(cleanButton, options = {}) {
    const cardSelector = options.cardSelector || '.cleanable-card-item';
    const cards = Array.from(document.querySelectorAll(cardSelector));
    const trashTarget =
      typeof options.trashTarget === 'string'
        ? document.querySelector(options.trashTarget)
        : options.trashTarget || document.getElementById('trashOpenBtn') || document.getElementById('trashCard');

    if (!_cachedReduceMotion && cards.length > 0 && trashTarget) {
      const trashRect = trashTarget.getBoundingClientRect();
      const trashCenterX = trashRect.left + trashRect.width / 2;
      const trashCenterY = trashRect.top + trashRect.height / 2;

      cards.forEach((card, index) => {
        const cardRect = card.getBoundingClientRect();
        const cardCenterX = cardRect.left + cardRect.width / 2;
        const cardCenterY = cardRect.top + cardRect.height / 2;

        const deltaX = trashCenterX - cardCenterX;
        const deltaY = trashCenterY - cardCenterY;

        card.style.setProperty('--target-x', `${deltaX}px`);
        card.style.setProperty('--target-y', `${deltaY}px`);

        // Kartlar kademeli uçsun (stagger)
        setTimeout(() => {
          card.classList.add('animate-card-fly');
          card.addEventListener(
            'animationend',
            () => {
              card.remove();
            },
            { once: true }
          );
        }, index * 40);
      });

      // Çöp kutusu yutma refleksi
      setTimeout(() => {
        trashTarget.classList.add('animate-trash-swallow');
        setTimeout(() => trashTarget.classList.remove('animate-trash-swallow'), 450);
      }, cards.length * 40 + 200);
    } else {
      cards.forEach((card) => card.remove());
    }

    // Buton Başarıya Dönüşür: tek durum makinesi (buttonResult, bkz. §7.3)
    if (cleanButton) buttonResult(cleanButton, true, { label: options.successLabel || 'Temizlendi ✓' });
  }

  // --------------------------------------------------------------------------
  // (4) KLASÖR SEÇME: Çip Yaylanması & Pul
  // --------------------------------------------------------------------------
  function motionSelectFolder(chipElement, options = {}) {
    if (!chipElement) return;

    if (!_cachedReduceMotion) {
      chipElement.classList.add('animate-chip-select');
      setTimeout(() => chipElement.classList.remove('animate-chip-select'), 340);
    }

    // Çip içine veya yanına mini pul ekleme
    const pulId = 'folderSelectPul';
    const existing = chipElement.querySelector(`#${pulId}`);
    if (existing) existing.remove();

    const pul = document.createElement('span');
    pul.id = pulId;
    pul.className =
      'px-1.5 py-0.2 rounded-md bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442] shadow-[1px_1px_0px_#2C3442] ml-1.5' +
      (_cachedReduceMotion ? '' : ' animate-pul-pop');
    pul.textContent = options.label || 'SEÇİLDİ';
    chipElement.appendChild(pul);

    setTimeout(() => {
      if (pul.parentElement) {
        pul.remove();
      }
    }, 2800);
  }

  // --------------------------------------------------------------------------
  // (5) TEMA DEĞİŞİMİ: Yumuşak Morfolojik Geçiş
  // --------------------------------------------------------------------------
  function motionThemeChange(rootElement, options = {}) {
    const root = rootElement || document.documentElement;
    if (_cachedReduceMotion) {
      if (options.mode === 'Koyu' || options.mode === 'Dark') {
        root.classList.add('dark');
      } else {
        root.classList.remove('dark');
      }
      return;
    }

    root.classList.add('theme-transitioning');
    if (options.mode === 'Koyu' || options.mode === 'Dark') {
      root.classList.add('dark');
    } else {
      root.classList.remove('dark');
    }

    setTimeout(() => {
      root.classList.remove('theme-transitioning');
    }, 350);
  }

  // --------------------------------------------------------------------------
  // (6) EKRAN GEÇİŞİ: Kaydır + Otur (Slide & Settle)
  // --------------------------------------------------------------------------
  function motionScreenTransition(targetPane) {
    if (!targetPane) return;
    if (_cachedReduceMotion) {
      targetPane.classList.remove('hidden');
      targetPane.classList.add('flex');
      return;
    }

    targetPane.classList.remove('hidden');
    targetPane.classList.add('flex', 'animate-view-settle');

    targetPane.addEventListener(
      'animationend',
      () => {
        targetPane.classList.remove('animate-view-settle');
      },
      { once: true }
    );
  }

  // --------------------------------------------------------------------------
  // (7) YENİLE: Gauge & Barların Dolumu
  // --------------------------------------------------------------------------
  function motionRefreshGauge(triggerButton, options = {}) {
    if (triggerButton && !_cachedReduceMotion) {
      const icon = triggerButton.querySelector('.material-symbols-outlined');
      if (icon) {
        icon.classList.add('animate-gauge-spin');
        setTimeout(() => icon.classList.remove('animate-gauge-spin'), 660);
      }
    }

    const gaugeIds = options.gauges || ['sysCpuBar', 'sysRamBar', 'sysSsdBar', 'thermalBar'];
    gaugeIds.forEach((id) => {
      const bar = document.getElementById(id);
      if (!bar) return;

      const track = bar.parentElement;
      if (track) {
        track.classList.add('gauge-track-wrapper', 'gauge-shimmer-bar');
        setTimeout(() => track.classList.remove('gauge-track-wrapper', 'gauge-shimmer-bar'), 960);
      }
    });
  }

  // --------------------------------------------------------------------------
  // (8) FINDER'DA AÇ: Dışa Doğru Radar Halka Yayılması
  // --------------------------------------------------------------------------
  function motionOpenInFinder(openButton, options = {}) {
    if (!openButton) return;

    if (!_cachedReduceMotion) {
      openButton.classList.add('animate-finder-launch');
      setTimeout(() => openButton.classList.remove('animate-finder-launch'), 500);
    }

    const icon = openButton.querySelector('.material-symbols-outlined');
    if (icon) {
      const orig = icon.textContent;
      icon.textContent = 'folder_open';
      setTimeout(() => {
        icon.textContent = orig;
      }, 1600);
    }
  }

  // --------------------------------------------------------------------------
  // (9) HATA: Sarsıntı + SATIR İÇİ UYARI BANDI (TOAST YOK!)
  // --------------------------------------------------------------------------
  function motionError(triggerElement, options = {}) {
    const message = options.message || 'İşlem gerçekleştirilemedi';
    const alertType = options.type || 'error'; // 'error' | 'warning'

    // 1. Tetikleyici eleman sarsıntısı
    if (triggerElement && !_cachedReduceMotion) {
      triggerElement.classList.add('animate-shake');
      setTimeout(() => triggerElement.classList.remove('animate-shake'), 530);
    }

    // 2. Satır İçi Uyarı Bandı Kenetleme (In-Situ Insertion)
    showInlineAlert(triggerElement, message, alertType, options.autoDismissMs || 4200);
  }

  /**
   * Tamamen toast-free Satır İçi Uyarı Bandı yerleştirir.
   * Tetikleyicinin bulunduğu kartın / formun altına veya doğrudan tetikleyicinin ardına eklenir.
   */
  function showInlineAlert(anchorElement, message, type = 'error', autoDismissMs = 4200) {
    // Varsa mevcut satır içi uyarı bandını kaldır
    const container = anchorElement ? anchorElement.closest('section, div.bg-surface-container-lowest, form') || anchorElement.parentElement : document.body;
    const existing = container.querySelector('.maccare-inline-alert');
    if (existing) existing.remove();

    const banner = document.createElement('div');
    const typeClass = type === 'warning' ? 'alert-warning' : '';
    const animClass = _cachedReduceMotion ? '' : 'animate-inline-alert';
    const iconName = type === 'warning' ? 'warning' : 'error';

    banner.className = `maccare-inline-alert ${typeClass} ${animClass}`;
    banner.setAttribute('role', 'alert');
    banner.setAttribute('aria-live', 'assertive');

    banner.innerHTML = `
      <div class="flex items-center gap-2.5 min-w-0">
        <span class="material-symbols-outlined text-[20px] shrink-0">${iconName}</span>
        <span class="font-bold break-words">${escapeHtml(message)}</span>
      </div>
      <button type="button" class="maccare-inline-alert-dismiss" aria-label="Uyarıyı Kapat">
        <span class="material-symbols-outlined text-[16px]">close</span>
      </button>
      <div class="maccare-inline-alert-timer"></div>
    `;

    // Kapatma butonu
    const closeBtn = banner.querySelector('.maccare-inline-alert-dismiss');
    if (closeBtn) {
      closeBtn.addEventListener('click', (e) => {
        e.stopPropagation();
        dismissInlineAlert(banner);
      });
    }

    // Anchor ardına veya container içine ekle
    if (anchorElement && anchorElement.parentElement) {
      anchorElement.parentElement.appendChild(banner);
    } else {
      container.appendChild(banner);
    }

    // Zaman çubuğu animasyonu
    const timerBar = banner.querySelector('.maccare-inline-alert-timer');
    if (timerBar && !_cachedReduceMotion && autoDismissMs > 0) {
      timerBar.style.transition = `transform ${autoDismissMs}ms linear`;
      requestAnimationFrame(() => {
        timerBar.style.transform = 'scaleX(0)';
      });
    }

    // Otomatik kapanma
    if (autoDismissMs > 0) {
      setTimeout(() => {
        dismissInlineAlert(banner);
      }, autoDismissMs);
    }
  }

  function dismissInlineAlert(banner) {
    if (!banner || !banner.parentElement) return;
    if (_cachedReduceMotion) {
      banner.remove();
      return;
    }
    banner.style.transition = 'opacity 180ms ease, max-height 200ms ease, transform 180ms ease';
    banner.style.opacity = '0';
    banner.style.transform = 'translateY(-6px)';
    banner.style.maxHeight = '0';
    setTimeout(() => banner.remove(), 210);
  }

  // --------------------------------------------------------------------------
  // (10) BOŞ DURUM: Maskot Hafif Salınımı (Gentle Bobbing & Breathing)
  // --------------------------------------------------------------------------
  function motionEmptyIdle(mascotElement, options = {}) {
    if (!mascotElement) return;

    if (_cachedReduceMotion || options.active === false) {
      mascotElement.classList.remove('animate-mascot-bob');
      return;
    }

    mascotElement.classList.add('animate-mascot-bob');
  }

  // --------------------------------------------------------------------------
  // MERKEZİ EŞLEME MOTORU: applyOperationMotion
  // --------------------------------------------------------------------------
  /**
   * Tüm 10 işlemi tek bir sözleşme üzerinden çalıştıran ana fonksiyon
   * @param {'scan_start'|'scan_complete'|'clean'|'select_folder'|'theme_change'|'screen_transition'|'refresh_gauge'|'open_in_finder'|'error'|'empty_idle'} op
   * @param {HTMLElement|null} element
   * @param {Object} options
   */
  function applyOperationMotion(op, element, options = {}) {
    switch (op) {
      case 'scan_start':
        return motionScanStart(element, options);
      case 'scan_complete':
        return motionScanComplete(element, options);
      case 'clean':
        return motionClean(element, options);
      case 'select_folder':
        return motionSelectFolder(element, options);
      case 'theme_change':
        return motionThemeChange(element, options);
      case 'screen_transition':
        return motionScreenTransition(element, options);
      case 'refresh_gauge':
        return motionRefreshGauge(element, options);
      case 'open_in_finder':
        return motionOpenInFinder(element, options);
      case 'error':
        return motionError(element, options);
      case 'empty_idle':
        return motionEmptyIdle(element, options);
      default:
        console.warn(`[MacCareMotion] Bilinmeyen işlem: ${op}`);
    }
  }

  return {
    applyOperationMotion,
    setReduceMotion,
    isReduceMotionActive,
    showInlineAlert,
    dismissInlineAlert,
    motionScanStart,
    motionScanComplete,
    motionClean,
    motionSelectFolder,
    motionThemeChange,
    motionScreenTransition,
    motionRefreshGauge,
    motionOpenInFinder,
    motionError,
    motionEmptyIdle
  };
})();
```

---

## 5. Mevcut `ui/app.js` Akışlarına Birebir Entegrasyon Rehberi

> [!IMPORTANT]
> Kullanıcı talimatı gereği `ui/` dizinindeki dosyalar **bu adımda değiştirilmemiştir**. Aşağıdaki kod blokları, entegrasyon sırası geldiğinde `ui/app.js` içindeki `showResultMotion` ve `showToast` fonksiyonlarının **toast üreten kısımlarını doğrudan değiştirmek** için hazır birebir diff parçalarıdır.

### 5.1. `showResultMotion` Toast Üreten Dalın Satır İçi Uyarılara Dönüşümü

> **GÜNCEL (Faz 3):** Aşağıdaki başarı dalı (ikon değişimi, `animate-pop-in`, `border-[#4ECDC4]`, 2200 ms) tarihseldir ve kodda yoktur: güncel `showResultMotion` tetikleyici düğmeyi `buttonResult` ile dönüştürür ve bilgi metnini satır içi başarı bandına kenetler (bkz. §7.3).

Mevcut `ui/app.js` içerisindeki satır 185–245 aralığı:
```javascript
// --- ESKİ DURUM (ui/app.js) ---
function showResultMotion(triggerButton, ok, message) {
  // 1. Toast Feedback (id="toastRoot" içine div ekliyordu)
  // 2. Trigger Button Feedback
}
```

**Birebir Yeni Toast-Free Implementasyon:**
```javascript
/**
 * Yeni Toast-Free showResultMotion
 * Başarı durumunda buton başarı moduna girer veya damga belirir;
 * Hata durumunda tetikleyici altına Satır İçi Uyarı Bandı kenetlenir (Toast YOK!).
 */
function showResultMotion(triggerButton, ok, message) {
  const hasTauri = typeof window !== 'undefined' && !!window.__TAURI__;
  if (!hasTauri) {
    ok = false;
    message = 'Bağlantı yok: bu eylem uygulama penceresinde çalışır';
  }

  if (ok) {
    // Başarı Durumu: Tetikleyici butonu başarı rozetine dönüştür
    if (triggerButton) {
      const iconEl = triggerButton.querySelector('.material-symbols-outlined');
      if (iconEl) {
        const origIcon = iconEl.textContent;
        iconEl.textContent = 'check_circle';
        iconEl.classList.remove('animate-spin');
        if (!cachedReduceMotion) {
          iconEl.classList.add('animate-pop-in');
        }
        setTimeout(() => {
          iconEl.textContent = origIcon;
          if (!cachedReduceMotion) {
            iconEl.classList.remove('animate-pop-in');
          }
        }, 2200);
      }
      triggerButton.classList.add('border-[#4ECDC4]');
      setTimeout(() => triggerButton.classList.remove('border-[#4ECDC4]'), 2200);
    }
  } else {
    // Hata Durumu: Butonu sars ve SATIR İÇİ uyarı bandı aç (Toast YOK!)
    MacCareMotion.applyOperationMotion('error', triggerButton, {
      message: message || 'İşlem başarısız oldu',
      type: 'error',
      autoDismissMs: 4500
    });
  }
}
```

### 5.2. `showToast` Fonksiyonunun Satır İçi Uyarıya Eşlenmesi

```javascript
/**
 * Yeni Toast-Free showToast
 * Asla toastContainer veya toastRoot içerisine yüzen eleman basmaz.
 * Aktif görünümdeki ana eylem kartına satır içi bandı kenetler.
 */
function showToast(message, type = 'info') {
  // Aktif görünümü bul
  const activePane = document.querySelector('.view-pane:not(.hidden)');
  const anchor = activePane ? activePane.querySelector('button, .font-headline-sm') : null;

  if (type === 'error') {
    MacCareMotion.applyOperationMotion('error', anchor, { message, type: 'error' });
  } else if (type === 'success') {
    showResultMotion(anchor, true, message);
  } else {
    // Bilgi / Nötr durum: uyarı bandı sarı/amber (warning/info) tonunda açılır
    MacCareMotion.showInlineAlert(anchor, message, 'warning', 3800);
  }
}
```

---

## 6. Doğrulama ve Entegrasyon Kontrol Listesi (Checklist)

- [x] **Neo-Brutalist Sözleşme:** 2px solid konturlar, krem zemin (`#FFF8EC`), ink metin (`#2C3442`), mercan vurgular (`#FF6B6B`), sert ofset gölgeler korunmuştur.
- [x] **Toast Yasaklaması:** Yüzen `#toastRoot` / `#toastContainer` elemanları kaldırılmış; hata durumları için doğrudan bağlama kenetlenen akordeon satır içi uyarı bandı tasarlanmıştır.
- [x] **10 İşlemin Tam Kapsamı:** Tarama başlama (radar), tarama tamamlanma (KPI sayacı + damga), temizlik (kart uçuşu + buton başarı), klasör seçme (çip yaylanması + pul), tema değişimi (morfolojik geçiş), ekran geçişi (slide & settle), yenile (gauge dolumu), Finder'da aç (dalga atımı), hata (sarsıntı + satır içi band), boş durum (maskot salınımı).
- [x] **Erişilebilirlik & Reduced Motion:** `cachedReduceMotion` ve `@media (prefers-reduced-motion: reduce)` altında animasyonlar anında son kareye geçer, sonsuz döngüler durdurulur.
- [x] **Dark Mod (`maccare-dark`):** `#1B212C` koyu zemin ve `#F2EDE3` açık mürekkep konturları ile tüm elemanlar eksiksiz görsel kontrasta sahiptir.
- [x] **Dokunulmazlık:** `ui/` dizinindeki hiçbir dosya düzenlenmemiş, repo temizliği ve branch kuralları muhafaza edilmiştir.

---

## 7. 2026-10-17 Eklentileri: Ekran Çıkışı, Düğme Durumları, Sonuç Yanıtı, Disk Haritası

Bu bölüm, yukarıdaki §2–§4 kod kopyalarının ardından eklenen davranışların **gerçek kaynağını** (`ui/index.html` içindeki adlandırılmış CSS blokları ve `ui/app.js` / `ui/diskmap.js` işlevleri) özetler; kod kopyası tutmaz. Tasarım belgesi: `docs/superpowers/specs/2026-10-17-hareket-buton-disk-haritasi-design.md`.

### 7.1 Ekran geçişi (§2 #6)

- Sıra: `updateNav` (kenar çubuğu ANINDA son hedefi gösterir) → `MacCareMotion.paneExit(eskiPane)` (50 ms, WAAPI) → `swapToView` (hidden/flex ve giriş animasyonu `motionScreenTransition`, 200 ms `viewSlideInSettle`; adres, kaydırma 0, h1 odağı, header başlığı).
- Çıkış sürerken eski pane hâlâ **tek** görünür pane'dir (`.view-pane:not(.hidden)` sinyaline güvenen yerler yanılmaz); takas tek hamlede olur. Hızlı tıklamada son hedef kazanır (`exitingPane`, `pendingViewId`); aynı ekrana tıklama animasyonu yeniden oynatmaz; ilk yükleme `{ immediate: true }` ile çıkışsızdır.
- Giriş sürerken (`animate-view-settle`: ≈ 200 ms, `animationend` gelmezse en çok 400 ms) ayrılınca çıkış oynatılmaz, doğrudan takas olur: WAAPI çıkışı CSS girişinin üstüne binip bir kare tam opaklığa parlatırdı. Çıkışın `fill: forwards` izi takastan ÖNCE temizlenir: A→B→A'da A'nın girişi oynar, takas fırlatsa da iz kalmaz.
- Hareketi azalt: çıkış ve giriş animasyonu atlanır (`isReduceMotionActive`). Etkin bayrak uygulama tercihi YA DA işletim sistemi tercihidir (`osReducesMotion`): JS ile sürülen animasyonlar CSS `@media`'ya bakmaz ve kayıtlı uygulama tercihi işletim sistemini ezmez. Gezinme hiçbir IPC/tarama çağırmaz (`tests/ui_contract.rs` doğrular).
- Sağlamlık: `paneExit` `animate()` fırlatsa da çözülür (gezinme kilitlenmez); `swapToView`'in kendi adres yazımının `hashchange` yankısı (`shownViewId`) çıkış sürerken son tıklamayı ezmez. Davranışı, plan belgesindeki (`docs/superpowers/plans/2026-10-17-hareket-buton-disk-haritasi.md`) `v1`, `v1b` ve `v1c` tarayıcı betikleri sınar.
- `direction` seçeneği **uygulanmadı**: yön-farkındalığı kapsam dışıdır; §2 #6 satırındaki JS çağrısı seçeneği artık geçmez.
- Ölçüm (Chromium, 1280×800): takas ≈ 65–90 ms, toplam ≈ 265–300 ms (CPU yüklüyken bütçeye dayanır; bütçe ≤ 300 ms, `v1` 320 ms'ye kadar tolerans verir).

### 7.2 Düğme durumları (§2 #11)

`ui/index.html` içinde tek blok: **(14) DÜĞME DURUMLARI**. İşaretlemeye dokunmaz; odak kuralı `:where(…)` içindedir ama `:focus-visible` (0,1,0) özgüllük taşır: tek sınıflı yardımcıları (`outline-none`) kaynak sırasıyla geçer, `focus:outline-none` (0,2,0) ise ezer; ikincisi için aşağıdaki ek kural vardır.

| Durum | Kural |
|---|---|
| Basma (gölgeli) | `button[class*="shadow-["]:active` → `translate(2px, 2px)` ve `box-shadow: none`; hover davranışı olmayan gölgeli düğmeler hover'da 1 px yükselir |
| Basma (gölgesiz küçük) | ikon, çip, sekme, chevron → `scale(0.96)`; geniş olanlar (`.flex-1`, `.w-full`: grup başlığı gibi) ölçeklenmez, yalnız `brightness(0.94)` olur |
| Klavye odağı | `:focus-visible` → 3 px `var(--focus-ring)` halka, 2 px boşluk (`#FF6B6B`; `html.dark` `#FF8A8A`); `focus:outline-none` yardımcı sınıfı halkayı kapatamaz (`html [class*="focus:outline-none"]:focus-visible`) |
| Devre dışı | `button:disabled` → `opacity: .5`, `not-allowed`, gölge ve dönüşüm yok; hover'da da basılmaz, gölge geri gelmez (`button:disabled:hover`; koyu temada `html.dark button:disabled` ve `html.dark button:disabled:hover`) |
| Çalışıyor | `button[aria-busy="true"]` → `cursor: progress`, soluklaşmaz. Akışlar `aria-busy` ile birlikte `disabled` da verir: `button[aria-busy="true"]:disabled` imleci `.maccare-disableable:disabled` kuralının üstüne çıkarır. Etiketli içerik (`:has(> .maccare-btn-label)`) `inline-flex` ve 8 px aralıkla hizalanır; başarı içeriği (`[data-state="success"]`) aynı kuralı kullanır (`button:is([aria-busy="true"], [data-state="success"])`), yoksa düz (`display: block`) düğmelerde ikon ile etiket hizasız kalıp düğme 5 px uzardı |
| Hareketi azalt | `prefers-reduced-motion` ve `body.reduce-motion`: hover/basma `transform: none`; gölgesiz düğme `brightness(0.92)` (geniş olanlar `0.94`) |
| Koyu tema | koyu gölge kuralları (`html.dark .shadow-[…]`) `!important` olduğundan basılan gölgeli düğmenin ve devre dışı düğmenin gölgesi `html.dark button… { box-shadow: none !important; }` ile kalkar |
| CTA nabzı | `button.btn-pulse:active` → `animation: none`: nabız basma dönüşümünü ezmez |

JS: `MacCareMotion.setButtonBusy(button, busy, label)` — `busy=true` özgün içeriği bir kez saklar (`WeakMap`), genişliğini küçülmeyecek biçimde kilitler (`min-width`; etiket daha genişse düğme büyür), `aria-busy="true"` verir ve etiket verilirse dönen `refresh` ikonu + etiket yazar; `busy=false` (ya da `buttonReset`) özgün içeriği ve genişliği birebir geri yazar. Temizleme/taşıma akışlarının (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar kaldırma, Disk Haritası taşıma) ve dört kısa eylemin (Çöp Sepeti ölçme/açma, Sistem İzleme yenileme, Ayarlar kaydetme; F3b) hepsi bu tek durum makinesinden geçer: elle `innerHTML` yedeği ve geri yazması kalmadı (sonuç gösterilirken yeniden basılınca iki yedek birbirinin geçici içeriğini yakalayıp etiketi kalıcı bozuyordu).

### 7.3 Sonuç yanıtı (§2 #12)

- `MacCareMotion.buttonResult(button, ok, { label, metrics })`: başarıda `data-state="success"` verilir, `aria-busy` kalkar; mint dolgu soldan süpürür (`btnFillSweep`, 450 ms), etiket `btnLabelIn` (150 ms) ile değişir. `metrics = { items, bytes }` varsa etiket `N öğe · X ✓` olur ve sayaç `COUNT_UP_MS` (520 ms, easeOutExpo) boyunca yukarı sayar; yoksa `label` (varsayılan "Tamamlandı ✓"). Sayaç başlamadan düğme son etiketle ölçülüp `min-width`'e kilitlenir (sayaç boyunca genişlik oynamaz) ve ilerleme `Math.max(0, …)` ile eksiye düşmez (rAF zaman damgası sayacın başlangıcından önce gelebilir). Ara etiketler son değerin birimini kullanır (`formatBytes(bytes, unitBytes)`: "1.012,7 MB" → "1,1 GB" geçişi düğmeyi 11–33 px genişletiyordu) ve etiket rakamları eşit genişliktedir (`font-feature-settings: "tnum"`; Space Grotesk'te "1111" ≈ 21 px, "8888" ≈ 35 px idi); böylece hiçbir ara etiket kilitli genişliği aşmaz. `RESULT_HOLD_MS` (2400 ms) sonra düğme özgün içeriğine birebir döner. Hatada başarı **gösterilmez**: düğme boşta durumuna döner; sarsıntı ve uyarı bandı `applyOperationMotion('error', …)` ile gelir.
- Sonuç gösterilirken gelen geç bir `setButtonBusy(btn, false)` sonucu bozmaz (`data-state="success"` korunur).
- `showResultMotion(triggerButton, ok, message, opts = {})`: dördüncü parametre isteğe bağlıdır ve geriye dönük uyumludur; metrik taşıyan temizleme akışları (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Uygulamalar, Disk Haritası) `{ metrics: { items, bytes } }` geçer. Bant `role` değeri başarıda `status`, hatada `alert`'tir (mevcut davranış).
- Süre sabitleri `MacCareMotion` tepesinde tek yerde: `RESULT_HOLD_MS`, `BAND_SUCCESS_MS` (4000), `BAND_ERROR_MS` (4500), `COUNT_UP_MS`.
- Eski `btn-status-success` / `buttonSuccessPop` kaldırıldı; `motionClean` düğme kısmını `buttonResult`'a devreder; kart uçuşu 620 ms sürer: `animationend` yalnız kartın kendisinden (`event.target === card`) kabul edilir, içteki düğmenin başarı animasyonları kabarıp uçuşu kesmez (Uygulamalar satırı gibi düğmeyi içeren kartlarda uçuş ≈ 150 ms'de bitiyordu).
- Envanter: `notes/motion/button-feedback-inventory.md` — tüm tıklama işleyicileri için süre sınıfı ve geri bildirim kararı. Elle yazılmış döndürücü kalmadı: Çöp Sepeti ölçme/açma, Sistem İzleme yenileme ve Ayarlar kaydetme de `setButtonBusy` + `buttonResult` üzerinden geçer (F3b); İstatistik yenileme düğmenin kendisini döndürür (`animate-spin`, önceden vardı); sonuçta `buttonResult` etiketi "Tamamlandı ✓" yapar. Sonuç (sayaç + bant) tıklanan düğme yeniden çizilir/kaybolursa kalıcı bir komşu düğmede gösterilir; hangisi olduğu envanterin son sütunundadır.
- Satır içi bant, yatay (flex satırı) kartta bile kendi satırında açılır: dört yatay tarama kartı (Hızlı Temizlik, Tarayıcı, Uygulama, Başlangıç) `flex-wrap` taşır ve metin bloğu `flex-1 min-w-0` alır; metin ile düğme aynı satırda kalır, bant (`width: 100%`) alt satıra iner. Genel bir `flex-wrap` kuralı yoktur: tetikleyici düğmeyi yerinden sıçratıyor ve `max-height` taşıyan sütun kartını (Disk Haritası liste bölümü) iki sütuna bölüyordu; bandın `flex-basis: 100%` bildirimi de kalktı (sütun kartlarında yükseklik sayılıp bandı uzatıyordu: animasyonlu bantta 140 px (`inlineAlertDrop`'un `max-height` sınırı), hareketi azaltta 350 px). (Önceden vardı: Hızlı Temizlik kartında 800 px genişlikte bant 108 × 140 px dikey şeride sıkışıyor, mesaj harf harfe bölünüyordu; Faz 3 görsel kontrolünde bulundu, düzeltme F3b'de tamamlandı. `v3b` 20 bağlama noktasında 4 pencere genişliğinde bant açılınca öğelerin yerinden oynamadığını ölçer.)
- Koyu tema: `html.dark .text-on-surface`, `.text-primary` gibi yardımcılar `!important` metin rengi verir; başarı yazısı mint dolguda okunsun diye `html.dark button[data-state="success"]` kuralı `color: #141C29 !important` taşır (`v3b` her düğmede kontrastı ölçer, ≥ 4,5:1).
- Finder'da aç düğmesi başarı da gösterirse (`button[data-state="success"].animate-finder-launch`) dolgu süpürmesi ve halka yayılımı birlikte çalışır.

### 7.4 Disk Haritası görselliği (§2 #13)

- Treemap `<svg id="dmTreemap" role="listbox" aria-multiselectable="true">`; her karo `<g class="dm-tile" role="option" aria-selected aria-label="ad, boyut, yüzde N, tür[, korunan konum]">`. Harita **tek Tab durağıdır** (roving tabindex): ok tuşları karolar arasında gezer, Home/End uçlara gider, Enter klasöre girer, Backspace üst klasöre çıkar.
- Yerleşim saf modülde (`ui/diskmap-logic.js`: `squarify`, `layoutCells`; Node testleri `tests/js/diskmap_logic.test.mjs`). İç hücreler yalnız `w > 90 ∧ h > 60` dizinlerde ve en çok 24 çocuk için üretilir; iç etiketler iç içe `<svg>` ile kırpılır. Çizim bütçesi < 16 ms (`performance.measure('dm-render')`; ölçülen 0,2–2,5 ms).
- Animasyonlar: karo girişi `dmTileIn` (400 ms, `--i` × 30 ms kademe, `#dmTreemap.enter`), tarama birleşimi `dmAssemble` (2,8 sn döngü, yalnız Disk Haritası ilerleme panelinde), karo hover'ı 160 ms yay eğrisi. Hareketi azalt: `body.reduce-motion .dm-scan rect { animation: none }`; giriş kademesi küresel 0,001 ms kuralıyla anında biter.
- Varlıklar: `ui/assets/icons/disk_map.svg` (hero), `ui/assets/illustrations/disk_map_empty.svg` (boş klasör); tür ikonları tek SVG sprite'tan (`#dm-i-*`, 12 sembol, `currentColor`).

### 7.5 Seçim (§2 #13)

- **Tek dokunuş seçer** (karo ya da satırın her yeri; onay kutusu, chevron ve "Finder'da göster" kendi işlevini görür); **çift tık** klasöre girer ve ilk tıkın seçimini geri alır; Enter girer; Space seçer/bırakır; Shift+tık ya da Shift+Space aralık seçer; ⌘A görünen listeyi seçer (yazı alanında ve onay penceresi açıkken devre dışı); Esc temizler.
- Mantık `ui/diskmap-logic.js` içindedir: `isSelectable` (yazılabilir kök ∧ korumasız ∧ `folded` değil), `normalizeSelection` (seçili atanın altındaki aday **engellenir**, aday seçili torunları kapsıyorsa torunlar **emilir**), `selectAll`, `rangeSelect`, `selectionTotals`. "Tümünü seç" korunan, `folded` ve salt-okunur kök öğeleri hiçbir koşulda seçmez ve onay adımını atlamaz.
- Liste başlığı: üç durumlu `#dmSelectAll` + "Tümünü seç (N)" + "Seçimi temizle". N yüklü seçilebilir öğe sayısıdır; liste kırpılmışsa ipucu "Tüm öğeleri göster"i anar. "Türler" sekmesinde başlık gizlidir.
- Geri bildirim (Sıfır Toast): engellenen, emilen ve atlanan seçimler ile korunan, özet (`folded`) ve salt-okunur dokunuşlar satır içi **uyarı** bandı gösterir; seçilemeyen öğe ayrıca sallanır (hareketi azalt kapalıysa). Arka uç 60'tan fazla çocuğu olan her klasörde bir "… diğer N öğe" özet satırı üretir: bu satıra dokununca korunan konum değil "tek tek seçilemez" mesajı çıkar; "Tümünü seç" onu atlar ve "korunan veya özet satırı atlandı" diye bildirir. Seçili karo/satırda mercan halka + `pulPop` onay rozeti; satır arka planı 150 ms geçer (koyu temada ayrı renk).
- Taşıma `trashSelected`'in ayrı onay penceresinden geçer; seçili öğe ≥ 100 ise ek uyarı (`BULK_WARN_COUNT`), ilk 20 yol ve "… ve N öğe daha" satırı gösterilir.
