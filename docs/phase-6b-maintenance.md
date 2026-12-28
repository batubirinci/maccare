# Yerel bakım: ne değişir?

| Ekran | Tıklayınca | Değişiklik |
|---|---|---|
| Genel Bakış → Rehberli bakım | Hızlı Temizlik, tarayıcı, sizin seçtiğiniz proje klasörü ve sahipsiz uygulama kalıntıları sırayla taranır. | **Yok.** Sonuçları tek tek açın. Seçim yapıp o kategorideki ayrı temizlik onayını vermeden dosya taşınmaz. Klasör seçmek istemezseniz geliştirici adımı atlanır. |
| Turu durdur | Yalnızca bu turun çalışan taramasına iptal bildirir; sonraki adımlar başlamaz. Klasör seçicisi açıksa Vazgeç'i seçin. | Tamamlanan sonuçlar kalır; başka bir ekrandaki taramaya dokunulmaz. Bir sonuç güncelliğini yitirdiyse ilgili ekrandan yeniden tarayın. |
| Tek bir bakım işlemi → Quick Look | Ne yapılacağını gösterir. Ana uygulama penceresinde çıkan yerel onayı kabul ederseniz yalnızca `/usr/bin/qlmanage -r` çalışır. | Quick Look oluşturucu kaydı yenilenir; genel simge/thumbnail önbelleği veya kullanıcı dosyaları silinmez. Komut zaman aşımında başarı bildirilmez. |
| Ayarlar → Menü çubuğunda MacCare | Başlangıçta kapalı. Açıp **Ayarları Kaydet**'e basınca MacCare uygulaması açıkken menü çubuğuna bir öğe eklenir. | “Özeti yenile” son CPU, kullanılan RAM ve disk yüzdelerini bir defa ölçer. Periyodik tarama, sonuç depolama, bildirim, oturum açılış öğesi veya ağ bağlantısı yoktur. “MacCare'i Aç” ana pencereyi öne getirir. |

**DNS ve Time Machine neden etkin değil?** Mevcut ayrıcalıklı yardımcı yalnız `com.maccare.helper.erase` hakkını denetliyor. Bu hakkı başka bir amaç için kullanmıyoruz. DNS yenileme veya geri alınamayan yerel yedek azaltma, imzalı macOS üzerinde ayrı amaçla alınan K8 onayını doğrulamadan açılmamalıdır. Bu sürümde bu eylemlere ait yürütme yolu yoktur. Özellikle hedeflenen boş alanın *azami* alan olduğu veya hangi anlık görüntünün silineceği varsayılmaz.

## Cask yayın akışı

1. Sürüm etiketi `Cargo.toml` ve `tauri.conf.json` ile birebir eşleşmelidir. Workflow o çalıştırıcının mimarisi için tek DMG oluşturur.
2. İsteğe bağlı imzalama/noterleme ve stapling **tamamlandıktan sonra** son DMG'nin SHA-256 değeri alınır. Şablonda sabit yayımlanmamış sürüm ya da `:no_check` yoktur.
3. `python3 tools/render_cask.py --dist dist --tag v0.1.0 --arch arm64` örnektir; gerçek etiketi ve gerçek mimariyi kullanın. Betik doğru adlı DMG'nin içeriğini `SHA256SUMS.txt` ile karşılaştırır. Kayıp/çift checksum, değişmiş dosya veya desteklenmeyen mimari çıktıyı reddeder.
4. CI çıktısı `dist/maccare.rb`, DMG ile aynı taslak yayına konur. macOS yayım kontrol listesini tamamlayınca tap'te `Casks/maccare.rb` olarak kullanılabilir. Bu iş akışı tap'e otomatik yazmaz; Homebrew kurulumu çalıştırmaz. İkinci mimariyi yalnız o mimariye ait bir paket gerçekten üretildiğinde ekleyin.

## Doğrulama

- Yerel EDD: Node saf durum makinesi; Rust izin/iptal testleri; yalnız yapay dosyalı SHA-256 testi; gerçek Chromium'da sahte IPC ile dört adım ve kategori devri.
- macOS kabul: İmzalı uygulamada Quick Look yerel penceresinin Vazgeç/Escape ile değişiklik yapmadığını ve onayla yalnız bir sabit işlem çalıştığını; menü çubuğunun aç/kapa, odak ve ölçüm davranışını; gerçek notarized DMG üzerinde son Cask doğrulamasını ölçün. Linux tarayıcı/sahte yürütücü testleri bunların yerine geçmez.
- Kaynaklar: [Apple Quick Look tanılama](https://developer.apple.com/library/archive/documentation/UserExperience/Conceptual/Quicklook_Programming_Guide/Articles/QLDebugTest.html), [Tauri system tray](https://v2.tauri.app/learn/system-tray/), [Homebrew Cask Cookbook](https://docs.brew.sh/Cask-Cookbook), [Homebrew checksum](https://docs.brew.sh/Checksum-Requirements).

## K8 için kapalı sınır (bu sürüm)

Uygulama üç eylemi ayırt eder ama **hiçbirini çalıştırmaz**:

| Eylem | Kapsam ve neden |
|---|---|
| DNS temizleme | Yalnız sistem çözümleyici önbelleği tasarlandı. Dosya silme hakkı geçmez. DNS için ayrı ve taze yerel yetkilendirme imzalı Mac'te doğrulanmadı. |
| Time Machine | Üretimde inceltme veya silme yoktur. Sentetik örnekte yalnız eşleşen birim ve tek anlık görüntü kimliği incelenir; GiB hedefi, tarih veya dosya yolu o kimliğin yerine geçmez. Gerçek adayın aynı kaldığı ve işlemin onu aşmayacağı doğrulanmadı. |
| Genel simgeler / küçük resimler | Belirli ve desteklenen bir hedef doğrulanamadı; kullanıcı kitaplığında dosya aranmaz, sistem simgeleri veya küçük resimler temizlenmez. Quick Look oluşturucu kaydı bu işten ayrıdır. |

Yerel giriş bu istekleri onay penceresinden önce reddeder. Alt katmanın sabit komut listesinde de yer almazlar. Yardımcıya yeni işlem kodu veya genel komut yeteneği eklenmedi. Ayrı DNS ve tek yedek için ayrılan Rust türleri gerçek macOS yetkisi değildir. Testteki onaylar yalnız bellekte yaşar: yanlış amaç, farklı birim/aday, vazgeçme, eski veya tekrar kullanılan karar hiçbir sahte etki bile üretmez. Olumlu deneme bile yalnızca beklenen işlemin türünü listeye ekler.

İmzalı dağıtım kapısı: bu bağımsız haklar gerçek yardımcıda kurulup işlem başına yeniden doğrulanmadan; ret, iptal ve kapsam değişikliği gerçek kullanıcı dosyaları içermeyen macOS test ortamında sınanmadan özellikler açılmaz. [Apple, yerel anlık görüntüler](https://support.apple.com/en-us/102154) ve [Disk İzlencesi'nde birim/anlık görüntü seçimi](https://support.apple.com/guide/disk-utility/view-apfs-snapshots-dskuf82354dc/mac): yerel yedeklerden geri yükleme yapılabilir; otomatik yönetilirler. Disk İzlencesi'nin seçilen bir görüntüyle çalışması, MacCare'in aynı güvencede çalıştığının kanıtı değildir.
