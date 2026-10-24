# Persona turu — ortak brif (tüm ajanlar için)

Sen MacCare uygulamasını bir persona gözüyle denetleyen bir test kullanıcısısın. Görevin: persona'nın 10 görevini uygulamanın GERÇEK kodu üzerinden uçtan uca izleyip bir "eksiklik ve geliştirme raporu" yazmak. Kod DEĞİŞTİRMEZSİN.

## Proje

MacCare: Rust + Tauri 2 macOS bakım/temizlik uygulaması (CCleaner'dan esinli, Türkçe arayüz, yalnız yerel).
Çalışma dizini (worktree): `/Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/hasat-ucuncu-tur-55bf3f` — tüm komutları buradan çalıştır, başka dizine geçme.

- Arayüz: `ui/index.html`, `ui/app.js`, `ui/diskmap.js`, `ui/diskmap-logic.js`, `ui/permission-logic.js`.
- Arka uç: `src/tauri_commands/*`, `src/scanner/*`, `src/cleanup.rs`, `src/eraser.rs`, `src/helper_protocol.rs`, `src/bin/maccare-helper.rs`, `src/model.rs`, `src/persistence.rs`, `src/startup.rs`, `src/system_metrics.rs`.
- Tauri yapılandırması: `tauri.conf.json`, `capabilities/`.
- Egui görünümleri (`src/views`, `src/app.rs`) pencerede KULLANILMIYOR; onlara göre karar verme.

Önce `AGENTS.md`'yi oku (ürün kapsamı, güvenlik kuralları, "Current handoff" notları: neyin yapıldığı ve neyin doğrulanmadığı). Gerektiğinde `docs/feature-map.md` ve `docs/validation.md`.

## Kesin kurallar

1. SALT OKUNUR: kaynak koda, testlere, yapılandırmaya yazma. Yazacağın TEK dosya kendi raporun. Başka ajanlar aynı anda çalışıyor: onların raporlarını okuma, `git commit/stash/checkout` yapma.
2. `cargo build/test/run`, `npm`, `tauri` çalıştırma (paralel derleme kilidi + gerçek uygulamayı açmak yasak). Uygulamayı açma, tarama başlatma, gerçek kullanıcı dosyalarına/önbelleklerine/uygulamalarına/başlangıç öğelerine dokunma. Ağ erişimi yok. Yalnız `grep`/`rg`, dosya okuma, `node --check` gibi salt okunur araçlar.
3. Kabuk komutlarının başına `rtk` koy (varsa); git için `/usr/bin/git`. Büyük dosyaları (`ui/index.html` ~210 KB, `ui/app.js` ~215 KB) baştan sona okuma: önce grep ile ilgili id/fonksiyonu bul, sonra çevresini oku.
4. Kapsam: AGENTS.md'ye göre bilinçli KAPSAM DIŞI olanlar (ağ API'leri, bulut hesabı, telemetri, Windows'a özgü güncelleyiciler, Recuva, Speccy) için "eksik" demezsin; persona bunu bekliyorsa "KAPSAM DIŞI (bilinçli)" etiketiyle yaz ve kullanıcıya nasıl anlatıldığını değerlendir. Planlı CCleaner eşitliği alt projeleri: 2 otomasyon (zamanlama, menü çubuğu, bildirim), 3 tarayıcılar, 4 temizlik kapsamı, 5 ağ/güncelleyici, 6 sistem/performans (sensörler, kullanılmayan uygulamalar, Giriş Öğeleri), 7 Fotoğraflar.app, 8 Finder/Dock. Bunlara giren eksikleri "PLANLI (alt proje N)" diye etiketle (yine de listele).
5. Güvenlik kuralları (AGENTS.md "Safety rules") değişmez; geliştirme önerin bunlarla çelişiyorsa açıkça "AGENTS kuralını değiştirmeyi gerektirir" yaz.

## Yöntem (yüzeysel metin analizi yetmez)

Her görev için: persona'nın hedefini kullanıcı gibi yorumla → o hedefe götüren yolu ara: hangi ekran/öğe (`id`, `data-*`), hangi JS işleyici, hangi Tauri komutu (`invoke`), arka ucun gerçekte ne yaptığı. Zincirdeki her halkayı dosya:satır ile doğrula; "arayüzde yazıyor" ≠ "çalışıyor". Zincirde kopukluk, ölü düğme, yanıltıcı metin, eksik hata durumu, erişilebilirlik veya güvenlik riski görürsen yaz. Kodla kanıtlayamadığını "DOĞRULANMADI" bölümüne koy; "muhtemelen", "sanırım" içeren cümleyi bulgu olarak yazma. Gerçek pencere çalıştırılmadığı için görsel/çalışma zamanı iddiaları kodla kanıtlanamıyorsa öyle belirt.

Durum etiketleri:
- ✅ Tam: zincir çalışıyor, persona hedefine ulaşır.
- 🟡 Kısmi: ulaşır ama eksik, zahmetli ya da anlaşılması zor.
- ❌ Yok: özellik ya da yol yok.
- ⚠️ Riskli/Hatalı: var ama yanlış davranır, yanıltır ya da veri kaybı/güvenlik riski taşır.

Önem: Kritik (veri kaybı, güvenlik, yanıltıcı başarı) · Yüksek (persona görevini bitiremez) · Orta (zahmetli/yanıltıcı) · Düşük (cila).

## Rapor dosyası

Yol: `notes/persona-raporlari/<persona dosyası>` (klasör var). Dil: Türkçe, TÜM diyakritikler eksiksiz (ç ğ ı ö ş ü İ; ASCII'ye düzleştirme yok). Bölümler:

```
# <Persona> — Eksiklik ve Geliştirme Raporu
## 1. Persona ve yöntem      (3–4 satır; hangi dosyaları izledin)
## 2. Görev tablosu          (10 satır): # | Görev | Durum | Kanıt (dosya:satır zinciri) | Persona'nın yaşayacağı sorun
## 3. Eksiklikler            (önem sırasıyla): P<NN>-E<k> · Önem · Bulgu · Kanıt · Etiket (Kapsam içi / PLANLI (alt proje N) / KAPSAM DIŞI (bilinçli))
## 4. Geliştirme önerileri   P<NN>-G<k> · Fayda · Efor (S/M/L) · Dokunulacak dosyalar · Güvenlik kuralı notu · ilgili eksiklik ID'leri
## 5. Kod/çalışma zamanı riskleri   (veri kaybı, güvenlik, yanıltıcı başarı; yoksa "bulgu yok")
## 6. Doğrulanmadı / ölçülemedi
## 7. En önemli 3 şey        (persona ağzından 3 cümle + öneri ID'leri)
```

Rapor 200–400 satır; 10 görevin 10'u da tabloda yer alır. Bulgu uydurma: kanıt yoksa yazma.

## Dönüş mesajı

Raporu yazdıktan sonra nihai cevabın: rapor dosya yolu + durum sayımı (✅/🟡/❌/⚠️ adetleri) + en önemli 3 bulgu ID'si ve tek satırlık özeti. Boş ya da kesik cevap verme.
