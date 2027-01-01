# Tanınan klasörler, takas alanı ve dürüst geri alma metni

**Amaç:** Bir geliştirici Mac'inde yeri en çok Docker'ın sanal diski, simülatörler, araçların kendi
klasörleri ve takas alanı doldurur. MacCare bunları bugün ham klasör adıyla gösteriyor
(`com.docker.docker`, `Devices`, `projects`), `Docker.raw` dosyasına "Görsel" diyor, takas alanını hiç
göstermiyor. Bu iş üçünü de adıyla gösterir ve nasıl küçültüleceğini söyler. Silme kuralları değişmez.

Dayanak: `notes/persona-raporlari/04-kaan.md` P04-G6 (araç yönetimli depolar için bilgi ve uyarı).

## Kapsam

| # | İş | Dosyalar |
|---|---|---|
| T1 | Disk Haritası tanınan klasörleri bulur, adını, içeriğini, silinince ne gideceğini ve nasıl küçültüleceğini gösterir | `src/scanner/disk_map.rs`, `src/scanner/disk_map/known_places.rs`, `src/tauri_commands/disk_map.rs`, `ui/diskmap-logic.js`, `ui/diskmap.js`, `ui/index.html` |
| T2 | "Sanal disk" türü (`Docker.raw`, `qcow2`, `vmdk` …) | aynı dosyalar |
| T3 | Takas alanı: Sistem İzleme, disk dolu uyarısı, Disk Haritası alan özeti | `src/tauri_commands/{quick,volumes}.rs`, `src/scanner/apfs_space.rs`, `ui/format-logic.js`, `ui/app.js`, `ui/views-system.js`, `ui/diskmap.js` |
| T4 | Geri alma metni gerçeği söyler | `ui/app.js`, `ui/index.html`, `ui/views-lifecycle.js`, `README.md` |
| T5 | "Seçimi temizle" → "Seçimi kaldır" | `ui/app.js`, `ui/index.html`, testler |

Kapsam dışı: gerçek geri alma (Finder'ın `.DS_Store` kaydı ya da kendi günlüğümüz; ayrı tasarım ister),
yeni derlenmiş proje çıktıları (`dev_projects.rs` başka bir dalda yeniden yazıldı), simülatör aygıt adları
(`device.plist` okumak ister).

## Kararlar

| # | Karar | Gerekçe |
|---|---|---|
| K1 | Tanınan klasör **kilitlenmez**: toplu seçime ("Tümünü seç", ⌘A, Shift) girmez, tek tıkla seçilir, onay penceresi onu adıyla ve kaybıyla söyler | Docker, kaldırıldıktan sonra `~/Library/Containers/com.docker.docker` klasörünün elle silinebileceğini yazıyor; kilit, kaldırılmış aracın artığını silmeyi engellerdi |
| K2 | Uyarı, klasörü **içeren** üst klasör (`Library/Containers`) seçilince de çıkar. **İçindeki** bir öğe seçilince ayrı yazılır: bir parçası silinen klasör kullanılamaz hâle gelebilir. Sanal disk dosyası (`Docker.raw`) bütün veridir, tamamı gibi anlatılır | Üst klasör seçimi bugün hiçbir şey söylemeden hepsini götürüyor; parçayı "tamamı seçili" diye anlatmak asıl riski gizler |
| K3 | Konum `Scope` ile bulunur: ev klasörüne göre, kimlikle; ad karşılaştırması büyük/küçük harfe duyarsız | Mevcut koruma kuralıyla aynı (`AGENTS.md`, Disk Map protection) |
| K4 | Metin ve konum tek Rust tablosunda; arayüz yalnız çizer. Hızlı Temizlik'in geliştirici kökleri tabloya `roots.rs` etiket ve açıklamasıyla kendiliğinden girer | Tek kaynak, iki ekranda aynı ad |
| K5 | Komut yalnız metindir, kopyalanır; MacCare çalıştırmaz. Yalnız listeleyen ya da önbellek silen komut konur (izin listesi `tests/disk_map.rs`); veriyi aracın kendisi, adı verilen tek öğeyle siler | `AGENTS.md`: kabuk yok; yanlış komut veritabanı siler. `xcrun simctl` ayrıca yalnız Command Line Tools seçiliyken çalışmaz |
| K6 | Okunamayan tanınan klasör gizlenmez: "okunamadı" ya da "en az X" diye yazar | macOS başka uygulamanın klasörünü izinsiz okutmayabilir; sessiz eksik ölçüm yanıltır |
| K7 | Takas, `vm.swapusage` **toplamıdır** (dosyaların diskteki yeri) ve Finder birimiyle (1000 tabanlı) gösterilir | Soru "diskimde ne var"; kullanılan takas değil, dosyaların kapladığı yer |
| K8 | "Seçimi kaldır" tek ad olur, `tests/ui_copy.rs` yasağı ters çevrilir | P14-E21 tek ad istemişti, hangi ad olacağını gerekçelendirmemişti. Bu uygulamada "temizle" silmek demektir: "Seçimi temizle" ile "Seçilenleri Temizle" yan yana duruyor |

## Tanınan klasörler ve kaynakları

| Anahtar | Ev klasörüne göre yol | Dayanak |
|---|---|---|
| `docker` | `Library/Containers/com.docker.docker` | Docker Desktop Mac FAQ ("a single, large disk image file", dosyayı Finder'da taşımayın); `docker builder prune` = "Remove build cache" |
| `simulators` | `Library/Developer/CoreSimulator/Devices` | Apple "Managing your simulated and physical devices in Device Hub" (Remove), "Adding additional simulators" (Window → Devices and Simulators → Delete), "Downloading and installing additional Xcode components" (Settings → Components) |
| `claude_history` | `.claude/projects` | Claude Code ayar başvurusu (`cleanupPeriodDays`, `desktopSessionCleanupPeriodDays`), bellek klasörü `<proje>/memory/` |
| `ios_backups` | `Library/Application Support/MobileSync` | support.apple.com/tr-tr/108809 (Yedeklemeleri Yönet → Sil; silinen yedekleme kurtarılamaz); macOS izinsiz uygulamaya `Backup`ı değil `MobileSync`i kapatır (discussions.apple.com/thread/256039347) |
| `android_avd` | `.android/avd` | developer.android.com/tools/variables ("very large disk images"), Device Manager → Delete |
| `xcode_archives` | `Library/Developer/Xcode/Archives` | Apple: dağıtılan her sürümün arşivini saklayın, yoksa çökme raporu çözülemeyebilir |
| `ollama` | `.ollama/models` | docs.ollama.com/faq, `ollama ls`, `ollama rm` |
| `rust_toolchains` | `.rustup/toolchains` | rustup kitabı (`RUSTUP_HOME`), `rustup toolchain list` / `uninstall` |
| `gradle` | `.gradle/caches` | Gradle directory layout (kullanılmayan indirilenler 30 gün sonra silinir); parça silme 8.14 ve 9.2'de derlemeyi durdurur |
| `photos` | `Pictures/*.photoslibrary` | support.apple.com/tr-tr/108345 (varsayılan yer; taşındıktan sonra eski kopya silinebilir) |
| geliştirici kökleri | `roots.rs` `user_roots()` içindeki `Development` kökleri | Hızlı Temizlik zaten temizliyor |

Türkçe menü adları Apple'ın Türkçe sayfalarından: "Yerine Koy" (Put Back), "Yedeklemeleri Yönet",
"Fotoğraflar Arşivi", "Takas".

## Geri alma metninin gerçeği

`SystemTrash` öğeyi `.Trash/maccare-<pid>-<n>-<ad>` adına `rename` ile taşır. Eski yer hiçbir yere
yazılmaz; Finder'ın "Yerine Koy" komutu kendi kaydına dayanır, bu taşımayı bilmez. Kullanıcı öğeyi Çöp
Sepeti'nden elle dışarı sürükleyebilir. Metinler bunu söyler, "Finder'dan geri alınabilir" demez.

## Sınama

- Rust (`tests/disk_map.rs`): konum kimlikle bulunur (ev, evin üstü, `Library`'nin kendisi, yerin içi, ev
  dışı), harf duyarsız, bağlantı izlenmez, okunamayan yer bildirilir, temizlikten sonra liste güncellenir;
  tablo metinleri dolu ve komutlar K5'e uyar; tür eşlemesi `ui/diskmap-logic.js` ile aynı.
- Node (`tests/js/diskmap_logic.test.mjs`, `format_logic.test.mjs`): ilişki, toplu seçim, uyarı, özet, takas satırı ve cümlesi.
- `tests/ui_contract.rs`, `tests/ui_copy.rs`: bölüm, kimlikler, metin kuralları.
- Web önizlemesi (`tools/ui-preview-stub.js`, senaryo `tools`): 800×600, 1080×800, 1440×900, açık ve koyu tema.

## Ekranda görülüp aynı işte düzeltilenler

- Liste satırı ve uyarı bandı yüksekliği sınırlı sütunda sıkışıp metnini kesiyordu (bant 24 px, metin 60 px;
  bant kusuru eskiydi). İkisi de artık küçülmez, liste kayar.
- "Alan özetini göster" koyu temada okunmuyordu: `bg-secondary-fixed` düğmesi `text-on-surface` taşımıyordu.
- Kopyalama uyarısı bölümün en altına düşüyordu; satır kendi `section`'ı oldu, uyarı düğmenin altında çıkar.
- "Haritada göster" yol çubuğunu sabit başlığın altında bırakıyordu (`scroll-margin-top`).

## Bağımsız incelemede bulunup düzeltilenler

- Onay penceresi, klasörün tek bir parçası seçilince de "tamamı seçili" diyordu; kullanıcıyı ekranda olmayan
  bölüme yolluyor ve "vazgeçin" diyerek bölümün kendi önerisiyle çelişiyordu.
- iPhone yedekleri, izin yokken hiç görünmüyordu (yukarıdaki tablo).
- Ölçülemeyen klasörün "Haritada göster" düğmesi boşa gidiyordu: haritada yeri yoktur, düğme konmaz.
- "Haritada göster" sekmeyi değiştirip listeyi eski bırakıyordu; o arada tıklanan satır başka öğeyi seçiyordu.
- Hızlı Temizlik önerisi yaş eşiğini söylemiyordu: bu hafta oluşan dosyalar orada listelenmez.
- Takas satırı, fark takastan küçükken de "bu farkın içinde" diyordu.
- Uygulamalar ekranında "Geri alınabilir" başlığı kalmıştı.

Yerel pencerede doğrulanmadı: `navigator.clipboard` izni, Tam Disk Erişimi açıkken okunamayan klasörlerin ölçülmesi.
