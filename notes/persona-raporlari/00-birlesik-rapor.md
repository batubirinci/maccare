# Persona turu — birleşik rapor (2026-10-24)

10 persona × 10 görev = 100 görev. Her persona'yı ayrı bir ajan üstlendi; ajanlar görevleri uygulamanın gerçek kodu üzerinden (arayüz öğesi → işleyici → Tauri komutu → arka uç) izledi. Gerçek Tauri penceresi açılmadı, tarama başlatılmadı, kaynak koda dokunulmadı. Tek tek raporlar bu klasörde `01-…` ile `10-…` arasındadır; görev listesi `00-gorevler.md`, ortak brif `00-ortak-brif.md`.

## 1. Sayılar

| Ölçü | Değer |
|---|---|
| Görev | 100 (her persona 10/10, tabloda eksiksiz) |
| ✅ Tam / 🟡 Kısmi / ❌ Yok / ⚠️ Riskli | 5 / 54 / 22 / 19 |
| Eksiklik | 210 — Kritik 1 · Yüksek 66 · Orta 106 · Düşük 37 |
| Geliştirme önerisi | 149 |

Persona başına durum (✅/🟡/❌/⚠️): Ayşe 1/6/1/2 · Mert 1/5/1/3 · Selin 0/6/2/2 · Kaan 0/4/5/1 · Dr. Elif 1/4/1/4 · Okan 1/5/3/1 · Zeynep 0/6/3/1 · Burak 0/3/4/3 · Deniz 1/8/0/1 · Cem 0/7/2/1.

## 2. Orkestratör doğrulaması (kendi koşumlarım)

Ajan raporları veridir, hüküm değil; en çok tekrarlanan ve en ağır bulguların kod kanıtını ben okudum.

| # | İddia | Kanıt (okunan satırlar) | Hüküm |
|---|---|---|---|
| 1 | "Son Temizlik Günlüğü" en eski 15 kaydı gösteriyor (P01, P05, P08, P10) | `src/persistence.rs:313` kayıtları `push` ile sona ekler; `src/tauri_commands/quick.rs:426-436` sırayı olduğu gibi aktarır; `ui/app.js:4297` `categoryFiltered.slice(0, 15)`; `app.js` içinde `.reverse()` yok | DOĞRULANDI |
| 2 | Her dosya bir "işlem" sayılıyor (P10-E3, P08) | `src/persistence.rs:310-318`: `sizes` içindeki her öğe için `operations + 1` ve ayrı `history.push` | DOĞRULANDI |
| 3 | Ayarlar'daki "Büyük dosya eşiği (MB)" ölü (P02-E2, P08-E4, P10) | Kutu `prefClutterMinimumMb` ↔ `clutterMinimumBytes` (`ui/app.js:4421,4459-4461,4531-4533`); Derin Analiz sabit `LARGE_FILE_BYTES` = 500 MiB kullanır (`quick.rs:21,215`); `clutter_minimum_bytes` Tauri yolunda yalnız `prefs.rs:17,36,62` aktarımında geçer, okuyan tek yer kullanılmayan egui `src/app.rs:117` | DOĞRULANDI |
| 4 | Çift Dosyalar paketi yalnız 6 uzantıyla tanıyor (P03-E1, Kritik) | `src/scanner/selected.rs:316-327`: `app`, `bundle`, `framework`, `plugin`, `appex`, `photoslibrary`; aynı işlev `selected.rs:29,197` ve `disk_map.rs:341`'de çağrılıyor; `.fcpbundle`, `.lrlibrary`, `.pages` listede yok | KURAL DOĞRULANDI; "varsayılan seçili gelir" ve gerçek paketle sonuç KOŞULMADI |
| 5 | Tarayıcı kutu etiketleri dosyalarla uyuşmuyor (P05-E4) | Chrome "İndirme Geçmişi" = `data-category="History"` (`ui/index.html:1626`) → Chrome `History` dosyası (`src/scanner/browser.rs:214`); Firefox "Form & Arama Kayıtları" = `History` (`index.html:1669`) → `places.sqlite` (`browser.rs:246`); Safari "İzleme Çerezleri" (`index.html:1573`) → tüm `Cookies.binarycookies` (`browser.rs:182`); parola dosyaları (`Login Data`, `key4.db`, `logins.json`) `Autofill` olarak taranıyor (`browser.rs:216-217,248-249`) | ETİKET↔DOSYA DOĞRULANDI; Firefox `places.sqlite`'ın yer imlerini de taşıdığı platform bilgisidir, bu depoda KOŞULMADI |
| 6 | RAM "kullanılan" değeri Etkinlik İzleyici'den farklı (P08-E1) | `src/system_metrics.rs:53-54` toplam ve `available_memory` verir; `sysinfo-0.39.6/src/unix/apple/system.rs:193-201`: `mem_available` = aktif + etkin olmayan + boş + spekülatif − temizlenebilir sayfalar | MEKANİZMA DOĞRULANDI; fark büyüklüğü ÖLÇÜLMEDİ |

Koşulmayan (yalnız ajan kodu izlemesine dayanan) iddialar aşağıda "ajan iddiası" diye işaretlidir.

## 3. Birden çok persona'nın bulduğu ortak temalar

| Tema | Persona | Etiket / hüküm |
|---|---|---|
| Günlük en eski 15 kaydı gösterir; "oturum" = dosya sayısı | Ayşe, Dr. Elif, Burak, Cem | Kapsam içi · DOĞRULANDI (1, 2) |
| Ölü "büyük dosya eşiği" ayarı; diğer eşikler açıklamasız | Mert, Burak, Cem | Kapsam içi · DOĞRULANDI (3) |
| Disk Haritası temizliğinde hata nedeni görünmeyen bölüme yazılıyor, kısmi başarı yeşil | Kaan, Deniz | Kapsam içi · ajan iddiası (iki bağımsız ajan, DOM/CSS okuması; ekranda görülmedi) |
| Çöp'e taşıma yer açmaz ama arayüz "Kazanılan Alan/serbest" der; Çöp'ü boşaltma yolu her ekranda yok | Ayşe, Mert | Kapsam içi · mekanizma AGENTS.md ile tutarlı; ajan iddiası |
| Yazı boyutunu büyütme yolu yok, metin küçük | Ayşe, Deniz | Kapsam içi · ajan iddiası |
| Dışlama ("asla silme") listesi yok; olmayan bir "koruma listesi"ne atıf var | Kaan, Cem | Kapsam içi · ajan iddiası |
| Dışa aktarma/raporlama yok | Selin, Dr. Elif, Cem | Kapsam içi · ajan iddiası |
| Kategoriler için "ne silinecek" dökümü/yol listesi yok, onay yalnız kategori adını sayar | Kaan, Cem, Mert | Kapsam içi · ajan iddiası |
| Zamanlama, menü çubuğu, bildirim yok | Burak, Cem | PLANLI (alt proje 2) |
| SSD sağlığı, sıcaklık, fan, kullanılmayan uygulama | Burak, Zeynep | PLANLI (alt proje 6) |
| CLI, AppleScript, Kısayollar | Kaan | Hiçbir alt projede yok |
| Harici diskte tarama çalışır, temizlik reddedilir; ret geç ve İngilizce gelir | Mert, Selin | Ret bilinçli (AGENTS.md); mesaj ve zamanlama kapsam içi · ajan iddiası |

## 4. Önerilen sıra

| Sıra | İş | Efor | Neden |
|---|---|---|---|
| 1 | Günlük: yeniden eskiye sırala; temizlik başına tek işlem kaydı (P10-E3, P01-E6) | S | Doğrulandı, dört persona gördü, istatistik güvenini bozuyor |
| 2 | Ölü eşik ayarını Derin Analiz'e bağla ya da kaldır (P02-E2, P08-E4) | S | Doğrulandı; kullanıcı yaptığı ayarın işe yaradığını sanıyor |
| 3 | Tarayıcı kartlarını dosyalarla hizala; Firefox `places.sqlite` ve Autofill dosyaları için geçici profille doğrulama yap (P05-E4, E5) | M | Olası veri kaybı (yer imi, parola); önce doğrula, sonra etiketle veya kapsamı daralt |
| 4 | Paket tanımını uzantı listesinden "uzantılı dizin" kuralına genişlet (P03-E1) | S/M | Kritik; Final Cut/Lightroom/iWork paketlerinin içine inme riski. Önce gerçek paketle testte doğrula |
| 5 | Disk Haritası hata/ret bandını görünür yere taşı; kısmi başarıyı başarı gibi boyama (P04-E1, P09-E1) | S | İki ajan bağımsız buldu; "hiçbir şey silinmedi" nedeni kayboluyor |
| 6 | Çöp: "yer açmaz" açıklaması ve her ekrandan Çöp'ü boşaltma yolu (P01-E1/E2, P02-E3) | M | Kullanıcı "kazandım" sanıp disk dolu kalıyor |
| 7 | RAM ölçüsünü Etkinlik İzleyici ile uyumlu hale getir (P08-E1) | S | Mekanizma doğrulandı; önce farkı ölç |
| 8 | Erişilebilirlik paketi: `aria-current`, modal açıklaması, odak iadesi, bant süresi, yazı ölçeği (P09-E2…E6, P01-E5) | M | Deniz ve Ayşe aynı kökü gördü |
| 9 | Kalıntı taraması hatalarını göster, kısmi temizlikte yeniden deneme; yardımcı ret nedenini ayır (P07-E2/E3, P06-E1) | M | Yanıltıcı "Kalıntı bulunamadı" ve "Yönetici izni gerekli" |
| 10 | Alt proje 2 (zamanlama, menü çubuğu, bildirim) zaten sırada; CLI/Kısayollar ve dışlama listesi için karar ver | L | Üç persona bekliyor |

## 5. AGENTS.md kuralını değiştirmeyi gerektiren öneriler

- P07-G7: Çöp'e elle atılmış uygulamanın kalıntıları için paket kimliğini başka yoldan bulmak (kalıntı tarama kuralı).
- P04-G9: Onaysız komut satırı/otomasyon temizliği ("ayrı onay" kuralı).
- P09-G8: Temayı `localStorage` ile önbelleğe almak ("tercihler yalnız Application Support/MacCare altında" kuralı); ajan Rust tarafından enjeksiyonu öneriyor, bu kuralı korur.

Bunlar yalnız ajan bulgusudur; karar kullanıcıya aittir.

## 6. Sınırlar

- Hiçbir bulgu gerçek pencerede, VoiceOver ile ya da gerçek verili bir Mac'te görülmedi. Her ajan kendi "Doğrulanmadı" bölümünü (bölüm 6) yazdı; özellikle Finder "Geri Koy", izin istemleri, Firefox yer imi davranışı, 24 saatlik kaynak kullanımı ölçülmedi.
- Doğrulanan altı bulgu dışındaki tüm bulgular ajan kod izlemesidir; iki bağımsız ajanın aynı sonuca varması kanıt sayılmadı, yalnız güven artırıcı not edildi.
- 10 ajan paralel koşturuldu; boş ya da kesik yanıt gelmedi (10 rapor da 10/10 görev, 7 bölüm, tam kapanış cümlesi, bozuk karakter yok).
- Dosyalar commit edilmedi.
