### MacCare Tauri Ön Yüzü — Beklenen Davranış Matrisi

| Ekran | Öğe id | Görünür metin | Beklenen davranış (tek cümle) | Backend komutu (veya YOK) |
|---|---|---|---|---|
| **sol-menu** | (id yok) | Genel Bakış | Genel Bakış ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **sol-menu** | (id yok) | Hızlı Temizlik | Hızlı Temizlik ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **sol-menu** | (id yok) | Tarayıcı Temizliği | Tarayıcı Temizliği ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **sol-menu** | (id yok) | Çift Dosyalar | Çift Dosyalar ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **sol-menu** | (id yok) | Fotoğraflar | Fotoğraf Kütüphanesi ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **sol-menu** | (id yok) | Uygulamalar | Uygulama Yöneticisi ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **sol-menu** | (id yok) | Başlangıç | Başlangıç Uygulamaları ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **sol-menu** | (id yok) | Sistem İzleme | Canlı Sistem İzleme ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **sol-menu** | (id yok) | İstatistikler | Temizlik İstatistikleri ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **sol-menu** | (id yok) | Ayarlar | Uygulama Ayarları ekranına geçiş yapar ve ilgili görünüm panelini aktif kılar. | YOK |
| **genel-bakis** | `quickScanBtn` | Hızlı Taramayı Başlat | Sistem önbellekleri, loglar ve tarayıcı kalıntılarını hızlıca tarayarak temizlenebilir dosya ve boyut özetini hesaplar. | `start_quick_scan` |
| **genel-bakis** | `deepScanBtn` | Derin Analiz (Deep Scan) | Bu sürümde desteklenmediğini belirten bilgilendirme rozeti veya uyarısı gösterir. | YOK |
| **genel-bakis** | `selectAllBtn` | Tümünü Seç | Genel Bakış listesindeki temizlik hedefi onay kutularının tamamını topluca seçer veya kaldırır. | YOK |
| **genel-bakis** | `targetCache` | Sistem & Uygulama Önbelleği | Sistem ve uygulama önbelleklerinin temizlik kapsamına dahil edilmesini açar/kapatır. | YOK |
| **genel-bakis** | `targetBrowser` | Tarayıcı Geçmişi & Çerezler | Tarayıcı çevrimdışı verisi ve çerezlerin temizlik kapsamına dahil edilmesini açar/kapatır. | YOK |
| **genel-bakis** | `targetDownloads` | İndirilen Eski Dosyalar | 30 günden eski indirilen arşiv ve DMG dosyalarının temizlik kapsamına dahil edilmesini açar/kapatır. | YOK |
| **genel-bakis** | `cleanBtn` | Hemen Boşalt | Seçili kategorilerdeki gereksiz dosyaları kullanıcıya onay penceresi gösterdikten sonra macOS Çöp Sepeti'ne taşır (onaylı). | `perform_quick_clean` |
| **hizli-temizlik** | `qcScanBtn` | Taramayı Başlat | Önbellek, günlük ve geliştirme artıklarını tarayarak taranan öğe sayısını ve kategori boyutlarını günceller. | `start_quick_scan` |
| **hizli-temizlik** | `qcCleanBtn` | Temizle | Seçilen kategorilerdeki dosyaları bağımsız onay penceresi onayı sonrasında Çöp Sepeti'ne taşır (onaylı). | `perform_quick_clean` |
| **hizli-temizlik** | (id yok) | Sistem Önbellekleri | Sistem önbellekleri kategorisinin temizleme işlemine dahil edilmesini seçer veya kaldırır. | YOK |
| **hizli-temizlik** | (id yok) | Sistem Günlükleri | Sistem günlükleri kategorisinin temizleme işlemine dahil edilmesini seçer veya kaldırır. | YOK |
| **hizli-temizlik** | (id yok) | Geliştirme Artıkları | Geliştirme artıkları kategorisinin temizleme işlemine dahil edilmesini seçer veya kaldırır. | YOK |
| **tarayici-temizligi** | `browserScanBtn` | Tarayıcıları Tara | Safari, Chrome ve Firefox profillerindeki önbellek, çerez ve geçmiş dosyalarını analiz eder. | `scan_browser` |
| **tarayici-temizligi** | `browserCleanBtn` | Seçilenleri Temizle | Seçilen tarayıcı verilerini, çerez seçildiyse oturum sonlanma uyarısını onaylattıktan sonra Çöp Sepeti'ne taşır (onaylı). | `clean_browser` |
| **tarayici-temizligi** | (id yok) | Önbellek & Çevrimdışı Veri | Safari önbellek verisinin temizlik seçimine dahil edilmesini ayarlar. | YOK |
| **tarayici-temizligi** | (id yok) | İzleme Çerezleri | Safari çerez verisinin temizlik seçimine dahil edilmesini ayarlar. | YOK |
| **tarayici-temizligi** | (id yok) | Tarama Geçmişi | Safari geçmiş kayıtlarının temizlik seçimine dahil edilmesini ayarlar. | YOK |
| **tarayici-temizligi** | (id yok) | Medya & Sayfa Önbelleği | Google Chrome önbellek verisinin temizlik seçimine dahil edilmesini ayarlar. | YOK |
| **tarayici-temizligi** | (id yok) | Web Depolama & Çerezler | Google Chrome depolama ve çerez verisinin temizlik seçimine dahil edilmesini ayarlar. | YOK |
| **tarayici-temizligi** | (id yok) | İndirme Geçmişi | Google Chrome indirme geçmişinin temizlik seçimine dahil edilmesini ayarlar. | YOK |
| **tarayici-temizligi** | (id yok) | Startup Cache & Scriptler | Mozilla Firefox başlangıç önbelleğinin temizlik seçimine dahil edilmesini ayarlar. | YOK |
| **tarayici-temizligi** | (id yok) | Site Çerezleri | Mozilla Firefox çerez verisinin temizlik seçimine dahil edilmesini ayarlar. | YOK |
| **tarayici-temizligi** | (id yok) | Form & Arama Kayıtları | Mozilla Firefox form ve arama geçmişinin temizlik seçimine dahil edilmesini ayarlar. | YOK |
| **cift-dosyalar** | `dupSelectFolderBtn` | Klasör Seç & Tara | Sistem klasör seçici penceresini açarak seçilen dizinde SHA-256 çift dosya taraması başlatır. | `pick_folder` |
| **cift-dosyalar** | (id yok) | ~/Downloads (İndirilenler) | İndirilenler klasöründeki çift dosyaları doğrudan tarar. | `scan_duplicates` |
| **cift-dosyalar** | (id yok) | ~/Documents (Belgeler) | Belgeler klasöründeki çift dosyaları doğrudan tarar. | `scan_duplicates` |
| **cift-dosyalar** | (id yok) | ~/Desktop (Masaüstü) | Masaüstü klasöründeki çift dosyaları doğrudan tarar. | `scan_duplicates` |
| **cift-dosyalar** | (id yok) | [Çift Grup Kartları] | Seçilen çift dosya grubunun detaylarını sağdaki ikili karşılaştırma vitrinine yükler. | YOK |
| **cift-dosyalar** | `dupCleanBtn` | Kopyayı Güvenle Çöp Sepeti'ne Taşı | Karşılaştırma vitrininde seçilen gereksiz kopyayı orijinali koruyarak onay ardından Çöp Sepeti'ne taşır (onaylı). | `clean_duplicates` |
| **fotograflar** | `photosScanBtn` | Kütüphaneyi Tara | Resimler kütüphanesini (`~/Pictures`) tarayarak benzer serileri, ekran alıntılarını ve bulanık çekimleri gruplar. | `scan_photos` |
| **uygulamalar** | `appsScanBtn` | Uygulamaları Tara | Sistem ve kullanıcı uygulamaları dizinlerini tarayarak paket boyutlarıyla listeler. | `scan_apps` |
| **uygulamalar** | (id yok) | Tümü (34) | Uygulama listesini filtrelemeksizin tüm kurulu uygulamaları gösterir. | YOK |
| **uygulamalar** | (id yok) | Kullanıcı (22) | Yalnızca kaldırılabilir kullanıcı uygulamalarını (`/Applications`) filtreler. | YOK |
| **uygulamalar** | (id yok) | Sistem (12) | Yalnızca korumalı ve kaldırılamayan sistem uygulamalarını (`/System/Applications`) filtreler. | YOK |
| **uygulamalar** | `appSearchInput` | [Uygulama ara... input] | Uygulama listesini girilen arama terimine göre anlık olarak filtreler. | YOK |
| **uygulamalar** | (id yok) | Kaldır | Seçilen kullanıcı uygulamasını onay penceresi sonrasında Çöp Sepeti'ne taşır; sistem uygulamalarında devre dışıdır (onaylı). | `uninstall_apps` |
| **baslangic** | (id yok) | [Salt-okunur servis listesi] | Ekran salt-okunurdur; başlangıç servisleri yalnızca bilgi amaçlı listelenir (sahte eylem veya aç/kapa switch'i yoktur). | `scan_startup` |
| **sistem-izleme** | `sysMonitorRefreshBtn` | Yenile | CPU yükü, RAM kullanımı, SSD sağlığı ve batarya/güç telemetri verilerini anlık olarak günceller. | `get_system_metrics` |
| **sistem-izleme** | (id yok) | [RAM Temizliği / Safe Purge] | Desteklenmiyor göstersin; macOS bellek yönetimi güvenliği nedeniyle RAM purge işlemi yürütülmez. | YOK |
| **istatistikler** | (id yok) | [Salt-okunur geçmiş günlüğü] | Ekran salt-okunurdur; yerel diskte biriken temizlik günlüğü ve kazanılan alan geçmişi listelenir (sahte silme/boşaltma eylemi yoktur). | `get_statistics` |
| **ayarlar** | `settingsSaveBtn` | Ayarları Kaydet | Seçilen tema, görsel efektler, temizlik eşikleri ve yerel gizlilik tercihlerini diske kalıcı olarak kaydeder. | `save_preferences` |
| **ayarlar** | (id yok) | Retro Kağıt Teması (Açık) | Uygulama temasını anında açık retro-tech moduna geçirir. | YOK |
| **ayarlar** | (id yok) | Karanlık Mod | Uygulama temasını anında koyu moda geçirir. | YOK |
| **ayarlar** | (id yok) | Robot Maskot Canlandırmaları | Robot maskotun arayüzdeki canlandırma animasyonlarını açar veya kapatır. | YOK |
| **ayarlar** | (id yok) | Canlı Gösterge Titreşimleri | Donanım sayaçlarındaki dinamik nabız efektlerini açar veya kapatır. | YOK |
| **ayarlar** | (id yok) | 30 günden eski indirilenleri vurgula | İndirilenler klasöründe 30 günü aşan dosyaların öncelikli taranması tercihini belirler. | YOK |
| **ayarlar** | (id yok) | 500 MB üzeri büyük dosyaları uyar | 500 MB üzerindeki dosyalar için eşik uyarısı verilmesi tercihini belirler. | YOK |
| **ayarlar** | (id yok) | İstatistikleri yalnızca yerel diskte sakla | İstatistiklerin yalnızca yerel cihaz deposunda tutulması tercihini belirler. | YOK |
| **ayarlar** | (id yok) | Sıfır Ağ / Telemetri kapalı | Ağ ve telemetrinin kalıcı olarak devre dışı olduğunu salt okunur gösterir (değiştirilemez/kilitli). | YOK |

---

### Kısa Notlar

1. **ID Doğrulaması:** Yalnızca [`ui/index.html`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/ui/index.html) üzerinde gerçekten tanımlanmış ID'ler kullanılmıştır. Henüz ID atanmamış buton ve girdi öğeleri için sahte ID uydurulmamış, `(id yok)` olarak işaretlenmiştir.
2. **Onay Mekanizması:** macOS Çöp Sepeti'ne taşıma yapan yıkıcı eylemlerin tamamına (`cleanBtn`, `qcCleanBtn`, `browserCleanBtn`, `dupCleanBtn`, `uninstall_apps`) bağımsız neo-brutalist onay diyaloğu şartı getirilerek `(onaylı)` etiketi eklenmiştir.
3. **RAM Purge Güvenliği:** Stitch referansında bulunan RAM Temizliği / Safe Purge isteği, macOS sanal bellek mimarisi ve AGENTS.md yerel güvenlik ilkeleri gereği `YOK` ("Desteklenmiyor göstersin") olarak işaretlenmiştir.
4. **Salt-Okunur Alanlar:** `baslangic` (LaunchAgents/Daemons) ve `istatistikler` (Temizlik geçmişi) ekranlarında kullanıcıyı yanıltacak sahte silme/durdurma kontrolleri tanımlanmamış, salt-okunur bilgi sunumu korunmuştur.
5. **Denetim Dosyası:** Bu matris ayrıca orkestratörün denetim akışında kullanılmak üzere [`notes/audit/agy-beklenen-matrix.md`](file:///Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/notes/audit/agy-beklenen-matrix.md) dosyasına kalıcı olarak kaydedilmiştir.
