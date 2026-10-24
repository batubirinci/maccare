# Nehir (Persona 17) — İşlevsel Test Raporu

Veri güvenliği ve sınır durumu testçisi · 2026-10-25 · çalışma dizini: worktree `sharp-khorana-887319` · hata kimliği öneki `P17-B`.

## 1. Kapsam ve yöntem

**Arka uç (gerçek kod, sahte ev).** Test dosyası: `tests/qa_17_nehir.rs` (62 test: 52 geçer, 10 `#[ignore = "BUG P17-B<k>: …"]`). Her test kendi `tempfile::tempdir()` sahte evinde koşar; `root/home` ev, `root/outside` evin dışındaki "kurban" klasördür. Çağrılan dikişler: `quick::{start_quick_scan_at, start_deep_scan_at, perform_quick_clean_at, get_statistics_at}`, `folders::{scan_duplicates_at, clean_duplicates_with_mode, scan_photos_at, clean_photos_with_mode}`, `disk_map::{scan_disk_map_at, get_disk_map_children_at, trash_disk_map_items_with_mode}`, `browser::{scan_browser_at, clean_browser_with_mode}`, `apps::uninstall_apps_with_mode` (yalnız eşleşmeyen dizgilerle, Finder düşüşüne girmeden), `cleanup::SystemTrash::move_to_trash_with_hooks` (araya girme kancaları), `eraser::erase`, `scanner::disk_map::is_protected` ve `persistence::LocalStore`. Çıplak `get_verified_home()` komutları, gerçek `HOME`, gerçek Çöp, `launchctl`, `osascript`, yardımcı soketi çağrılmadı. Tüm testler tek kilit altında seri koşar (küresel `LAST_SCAN`, Disk Haritası, klasör durumu, tarayıcı önbelleği paylaşımlıdır). İzin kısıtı (`chmod 0o555/0o000`) ve `chflags uchg` yalnız tempdir içindedir; koruyucu `Drop` düzenleyicileri izinleri ve bayrağı geri alır.

**Arayüz (taslak arka uç).** Playwright harness'ı ile `scratchpad/p17/` altındaki betikler: `ui-modes2.cjs` (6 akış × 3 silme biçimi, açık ve koyu tema, taze sayfa), `ui-extras2.cjs` (klavye, çift tıklama, Ayarlar varsayılanı, Çöp'ü boşalt, sistem konumları), `ui-partial.cjs` ve `ui-diskmap-refuse.cjs` (rapor yanıtını taklit ederek kısmi sonuç), `ui-xss.cjs` (güvenilmez adların 7 yüzeyde işlenmesi). Ekran görüntüleri aynı klasördedir.

**Komutlar.**

```sh
cd /Users/batuhan/Desktop/Projeler/ccleaner-pro-rebuild/.claude/worktrees/sharp-khorana-887319
(CARGO_INCREMENTAL=0 cargo test --test qa_17_nehir > <log> 2>&1; echo exit=$? >> <log>)
# sonuç: test result: ok. 63 passed; 0 failed; 10 ignored   (63 = 52 test + dosyaya #[path] ile dahil edilen modüllerin 11 birim testi)
(CARGO_INCREMENTAL=0 cargo test --test qa_17_nehir -- --ignored --test-threads=1 > <log> 2>&1)
# sonuç: 10 failed (aşağıdaki hatalar; her biri belirtilen nedenle kırılır)
node <scratchpad>/p17/ui-modes2.cjs [dark]     # 18/18 satır
```

`<scratchpad>` = `/private/tmp/claude-501/-Users-batuhan-Desktop-Projeler-ccleaner-pro-rebuild--claude-worktrees-sharp-khorana-887319/bd65d15a-356a-45cf-a254-9740be9be12d/scratchpad`.

## 2. Senaryo tablosu

| # | Senaryo | Sonuç | Kanıt | Not |
|---|---|---|---|---|
| 1 | Sembolik bağlantılı ağaç: symlink izlenmez, hedefe dokunulmaz (Hızlı tarama, Çift Dosyalar, Disk Haritası) | ✅ Geçti | `n01`, `n02`, `n03`, `n04`, `n05` | Dosya, klasör, göreli, asılı ve kök symlink'i: aday olmaz, kök reddedilir, `Library` ve `Library/Caches` symlink'i issue ile reddedilir. Taramadan sonra klasörün/dosyanın symlink'le değişmesi (sandbox içi ve dışına kaçan) Trash/Delete/SecureDelete'te reddedilir; dış dosyalar bayt bayt aynı. |
| 2 | Hard link: Disk Haritası tek sayım; Çift Dosyalar çift saymaz; güvenli silmede `nlink>1` reddi | ❌ Kaldı | `n06` ✅, `n08b` ✅, `n09` ✅; `n07`, `n08`, `n09b` ❌ (BUG) | Güvenli silme hard link'li dosyayı sıfırlamaz (belge `HARD-LINKED-USER-DOCUMENT` sağlam), Disk Haritası tek sayar. Ama Hızlı Tarama aynı inode'u iki kez sayar (B1), Çift Dosyalar iki bağlantıyı "kopya" yapar (B2), serbest bayt tam boyut yazılır (B3). |
| 3 | Unicode (NFC/NFD Türkçe, emoji), boşluklu, 255 baytlık, satır sonlu adlar | ❌ Kaldı | `n10`, `n10b`, `n10c`, `n10d` ✅; `n10e` (davranış), `n10f` ❌ (BUG) | 12 hileli ad (NFC, NFD, emoji+bayrak, baş/son boşluk, `\n`, `\t`, `...`, `-rf`, kabuk metakarakterleri, `%2e%2e%2f`, `\`, RTL geçersiz kılma) tarama, Çöp'e taşıma, Disk Haritası ve JSON gidiş-dönüşte birebir korunur. APFS NFD adı korur ve NFC ile erişilebilir kılar; geçersiz UTF-8 ad `EILSEQ` ile hiç oluşmaz. 255 baytlık ad Çöp'e taşınamaz (B4). |
| 4 | Tarama–temizlik arası değişim / yer değiştirme (TOCTOU): kimlik doğrulama | ✅ Geçti | `n11`, `n11b`, `n12`, `n12b`, `n12c`, `n12d`, `n12e`, `n13`, `n14`, `n14b` | Aynı boyut + aynı mtime + farklı inode'lu "ikiz" dosya reddedilir. Kancayla `lstat` ile `rename` arasına girilen dosya/symlink Çöp'ten kaynağına geri alınır ("moved item identity mismatch; restored to source"); `.Trash`'in symlink'le değişmesi "Trash changed during move; restored to source" ile geri alınır, dosya evin dışına sızmaz. Disk Haritası klasörü yeniden yaratılırsa tüm biçimlerde reddedilir. `n14b`: taramadan sonra eklenen dosya Delete'te klasörle gider (belgelenmiş sınır; onay penceresi bunu söyler, `ui/app.js:967`). |
| 5 | Eraser ön denetimi: tek sorunlu girdi tüm öğeyi reddeder mi ("hiçbir şey silinmedi")? | ❌ Kaldı | `n15`, `n15b`, `n15c`, `n15e`, `n15f` ✅; `n15d` ❌ (BUG) | Yazma izni olmayan alt klasör (0o555 ve 0o000), salt okunur dosya (güvenli silme), yazılamaz üst klasör: öğeye hiç dokunulmaz, ileti "…; hiçbir şey silinmedi", yanındaki sağlam öğe silinir. Değişmez bayraklı (`uchg`) dosya yalnız düz Delete ön denetiminde görünmez: klasör yarıda kalır (B5). Güvenli silme `uchg`'yi görür (`n15f`). |
| 6 | Korunan ağaçlar: `~/Library`, nokta girdiler, üst klasör, büyük/küçük harf, ev'i içeren kök | ✅ Geçti | `n16`, `n16b`, `n16c`, `n16d` | 22 korunan + 10 serbest yol tablosu, ev kökünde 15 korunan hedef × 3 biçim = hepsi reddedilir ve hiçbir dosya kıpırdamaz; `.ssh`, `Keychains`, `MacCare` içine kök seçilince ve evin üstündeki kökte de korunur, kardeş klasör serbest kalır. Çift Dosyalar bu politikayı uygulamaz (B6); `Library` altında sabit liste dışı ağaçlar silinebilir (B11, tasarım kaydı). |
| 7 | Kötü niyetli girdi: `..`, mutlak yol, boş ad, NUL içeren seçim kimlikleri | ✅ Geçti | `n15e`, `n18`, `n18b`, `n19`, `n20`, `n20b`, `n21`; `ui-xss.cjs` | 16 kötü kategori adı, `usize::MAX` indeksleri, 17 kötü Disk Haritası yolu (×3 biçim), `..`/NUL/5000 karakterlik klasör girdileri, sahte tarayıcı ve uygulama seçimleri, eraser'a verilen `""`, `.`, `..`, `a/b`, `/etc/hosts`, NUL: hepsi reddedilir; kardeş ve dış kurban dosyalar sağlam. Güvenilmez adlar 7 arayüz yüzeyinde (Çift Dosyalar, Fotoğraflar, Tarayıcı, Derin Analiz, Disk Haritası, Uygulamalar, Başlangıç) işlendi: 0 HTML/öznitelik enjeksiyonu. |
| 8 | Tekrar oynatma ve eski/yanlış `stateId`: çift işlem ya da çift istatistik yok | ✅ Geçti | `n22`, `n22b`, `n22c`, `n22d`, `n23`, `n24`, `n25` | İkinci hızlı temizlik 0/0 döner, istatistik 1→2 yalnız gerçek işlemlerde; iki canlı Disk Haritası/kopya taramasından eski olan "dosya zaten yok" hatası verir, `freed=0`; aynı adla yeniden yaratılan farklı dosya eski kimlikle taşınamaz; `KEEP_STATES=2` en eski taramayı düşürür; tarayıcı önbelleği tüketilmez ama tekrar `revalidate`'te reddedilir. Çöp adları tükenince (128 çakışma) kaynak korunur. |
| 9 | Yarım kalan temizlik: rapor hataları yansıtıyor mu, Çöp geri alma yolları | ❌ Kaldı | Arka uç `n26`, `n26b`, `n26c`, `n12b/c/d` ✅; arayüz `ui-diskmap-refuse.cjs`, `ui-partial.cjs` ❌; `n27` (BUG) | Arka uç: yalnız başarılar istatistiğe ve `freed_bytes`'a yazılır, ağaç yalnız taşınanlar için düşer. Arayüz: Disk Haritası'nda ret nedeni görünmez bir bölüme yazılır (B8); istatistik uyarısı "dosya taşınamadı" sayılır (B7); `.Trash` yokken ham İngilizce ileti (B10). |
| 10 | Arayüz (taslak): tehlikeli biçimde kırmızı mod, "geri alınamaz" bandı, `mode` her çağrıda | ✅ Geçti | `ui-modes2.cjs`, `ui-modes2.json`, `ui-modes2-dark.json`, `modal-genel-bakis-SecureDelete.png`, `modal-disk-haritasi-Delete.png` | 6 akış (Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift Dosyalar, Fotoğraflar, Disk Haritası) × 3 biçim × 2 tema = 36 satır: varsayılan Çöp, Delete/SecureDelete'te kart kenarı `rgb(186,26,26)`, "geri alınamaz" bandı, SecureDelete'te SSD/APFS notu, onay düğmesi etiketi biçime uyar, çağrı kaydında `mode` birebir seçilen biçimdir, çağrı sayısı 1. Ek: Esc, arka plan tıklaması ve Vazgeç'te odak iken Enter çağrı yapmaz; Tab 6 kez modal içinde kalır; onay düğmesine çift tıklama 1 çağrı; Ayarlar varsayılanı Delete ise modal baştan kırmızı; Çöp'ü boşalt biçimleri yalnız Delete/SecureDelete, `{secure:false}`/`{secure:true}`; Tam Disk Erişimi yokken izin penceresi, Vazgeç çağrıyı tekrarlamaz; sistem konumları çağrısı `mode: 'Delete'` taşır. |

Sonuç sayımı: **✅ 6 · ❌ 4 · ⚠️ 0** (10 senaryo). Test paketi: 52 geçen test, 10 `#[ignore]` hata testi.

## 3. Hatalar

Önem ölçeği ortak brifteki gibidir. "Yeniden üretme" komutları worktree'den çalıştırılır: `CARGO_INCREMENTAL=0 cargo test --test qa_17_nehir -- --ignored <test_adı>`.

**P17-B8 · Yüksek · Disk Haritası temizliğinde hata nedeni ekranda görünmez, kısmi başarı yeşil kalır**
- Yeniden üretme: `node <scratchpad>/p17/ui-diskmap-refuse.cjs` (Disk Haritası → tara → "Tümünü seç" → Seçilenleri temizle → Kalıcı sil → onay; `trash_disk_map_items` yanıtı `issues:["proj: proj/sub/locked: klasöre yazma izni yok; hiçbir şey silinmedi"]` taşır).
- Beklenen: ret nedeni görünür bantta okunur.
- Gerçek: `showToast` bantı, etkin görünümdeki ilk düğmenin en yakın `section`'ına bağlar (`ui/app.js:936-948`, `ui/app.js:754-761`); Disk Haritası sonuç görünümünde o bölüm gizlidir (`getBoundingClientRect` 0×0, gizli üst öğe `flex flex-col gap-4`). Görünen tek bant `0 öğe kalıcı olarak silindi · 0 B serbest` (kırmızı) ya da 2 öğe silindiğinde yeşil `2 öğe kalıcı olarak silindi · 56,0 GB serbest`; "klasöre yazma izni yok; hiçbir şey silinmedi" metni yalnız `0×0` öğede durur (`body.innerText` içermez).
- Kanıt: `diskmap-refuse-moved0.png`, `diskmap-refuse-moved2.png`, `ui/diskmap.js:681-683`.
- Etiket: önceki turda biliniyordu (ajan iddiası, Kaan/Deniz, birleşik rapor §3); bu turda DOM ölçümüyle doğrulandı.

**P17-B6 · Orta · Çift Dosyalar korunan ağaç politikasını uygulamıyor**
- Yeniden üretme: `cargo test --test qa_17_nehir -- --ignored n17_duplicates_never_offer_files_from_protected_home_trees` (kırmızı); mevcut davranış: `cargo test --test qa_17_nehir n17b_` (yeşil).
- Beklenen: `.ssh`, `Library/Keychains`, `Library/Application Support/MacCare` içindeki dosyalar kopya olarak sunulmaz (AGENTS.md Disk Haritası koruması).
- Gerçek: klasör olarak ev seçilince (`scan_duplicates_at(home, home)`) bu ağaçlardaki özdeş dosyalar listelenir; `n17b` `.ssh/key_b`'nin Delete ile silindiğini gösterir. Koruma yalnız `scanner::disk_map::is_protected` içindedir; `src/tauri_commands/folders.rs:177-189` onu çağırmaz. Fotoğraflar aynı `SelectedRoot` yolunu kullanır, ayrıca koşulmadı.
- Not: klasörü kullanıcı seçer ve dosyalar onaydan önce listelenir; kural Disk Haritası'na özgüdür. Düzeltme AGENTS kuralını değiştirmez, genişletir.
- Etiket: YENİ.

**P17-B5 · Orta · Değişmez bayraklı (`uchg`) dosya ön denetimde görünmez; Delete klasör silmesi yarıda kalır, ağaç bayat kalır**
- Yeniden üretme: `cargo test --test qa_17_nehir -- --ignored n15d_immutable_flag_in_tree_rejects_the_whole_item_before_deleting`.
- Beklenen: tek sorunlu girdi tüm öğeyi reddeder, hiçbir dosya silinmez ("hiçbir şey silinmedi", AGENTS.md eraser kuralı).
- Gerçek: 24 dosyalı klasörde bir dosya `uchg`; Delete sonrası 7 dosya kalır (17 silindi); rapor `moved_count:0`, `issues:["proj: f12.txt: Operation not permitted (os error 1)"]`; `report.root` hâlâ `proj`'u 24 dosya/96 B ile listeler (silinenler ağaçtan düşmedi). Güvenli silme aynı durumu ön denetimde yakalar (`n15f` ✅), yalnız düz Delete'in dosya dalı bayrak/izin bakmaz (`src/eraser.rs:141-163`, yorum `eraser.rs:57-61`).
- Etiket: kod yorumunda belgelenmiş sınır (`ponytail`); davranış ve rapor/ağaç tutarsızlığı bu turda koşuldu → YENİ.

**P17-B7 · Orta · İstatistik kaydı uyarısı arayüzde "dosya taşınamadı" olarak görünür**
- Yeniden üretme: `cargo test --test qa_17_nehir -- --ignored n27_statistics_write_failure_is_not_counted_as_a_failed_file` (arka uç sözleşmesi); arayüz: `node <scratchpad>/p17/ui-partial.cjs` (`dup-stats-issue`).
- Beklenen: tüm dosyalar taşındıysa başarı bandı.
- Gerçek: `FolderCleanReportDto` ve `DiskTrashReportDto`'da `failed_count` yok; `record_stats_or_issue` (`src/tauri_commands/mod.rs:29-45`) bozuk `statistics.toml`'da `issues`'a "İstatistik kaydı yapılamadı…" ekler; `readCleanReport` `failed = issues.length` varsayar (`ui/app.js:1876-1882`). Sonuç, 4 dosya taşınmışken: `4 dosya Çöp Sepeti'ne taşındı, 1 dosya taşınamadı. İlk sorun: İstatistik kaydı yapılamadı: existing statistics are corrupt` (kırmızı). Temizlik gerçekten tamamlanır, bozuk dosya üzerine yazılmaz (`n27b` ✅).
- Kanıt: `partial-dup-stats-issue.png`. Aynı DTO biçimi Fotoğraflar ve Disk Haritası'nda var; arayüzde yalnız Çift Dosyalar koşuldu.
- Etiket: YENİ.

**P17-B2 · Orta · Çift Dosyalar aynı inode'un iki sabit bağlantısını "kopya" sayar**
- Yeniden üretme: `cargo test --test qa_17_nehir -- --ignored n08_duplicates_do_not_report_hard_links_of_one_inode_as_duplicates`.
- Beklenen: aynı (dev, ino) tek dosyadır, grup oluşmaz (silmek yer açmaz).
- Gerçek: `orig.bin` + `link.bin` (1.100.000 bayt) 1 grup olarak sunulur; bayt ve "kazanılabilir alan" yanlış. Veri kaybı yok: saklanan kopya kalır, güvenli silme `nlink>1` ile reddeder (`n08b` ✅). Neden: `src/scanner/duplicates.rs:157-176` yalnız (boyut, hash) gruplar.
- Etiket: YENİ.

**P17-B4 · Orta · 240+ baytlık adlı dosya Çöp'e taşınamaz**
- Yeniden üretme: `cargo test --test qa_17_nehir -- --ignored n10f_long_file_names_up_to_255_bytes_move_to_trash`; davranış kaydı `n10e` (255 bayt).
- Beklenen: dosya sistemi 255 baytlık adı kabul ettiği sürece Çöp'e taşınır.
- Gerçek: Çöp adı `.Trash/maccare-<pid>-<n>-<ad>` (`src/cleanup.rs:197-202`) 255 baytı aşar; 255 baytlık ve 245 baytlık adlar `File name too long (os error 63)` ile başarısız olur, ham İngilizce ileti. Güvenli başarısızlık: dosya yerinde kalır, Çöp'e yarım girdi kalmaz; Delete bu adları siler. Disk Haritası/Çift Dosyalar için aynı kod yolu (`move_verified`) ayrıca koşulmadı.
- Etiket: YENİ.

**P17-B10 · Düşük · Çöp hatalarında ham İngilizce işletim sistemi iletisi**
- Yeniden üretme: `cargo test --test qa_17_nehir -- --ignored n30_missing_trash_folder_gives_turkish_guidance n30b_trash_mode_permission_failure_is_reported_in_turkish`; arayüz: `ui-partial.cjs` (`overview-trash-missing`).
- Beklenen: Çöp Sepeti sorunlarında Türkçe yönlendirme (izin hatasında `TRASH_WRITE_DENIED` ve `TRASH_ACCESS_GUIDANCE` zaten var).
- Gerçek: `~/.Trash` yokken tüm akışlar (Hızlı Temizlik, Çift Dosyalar, Disk Haritası) `No such file or directory (os error 2)` döner (`src/scanner/trash_probe.rs:27-28`'de `symlink_metadata(".Trash")?` NotFound'u çevirmez); Trash modunda yazılamayan klasör `ro/x.bin: Permission denied (os error 13)`; Delete biçimi aynı durumda Türkçe "üst klasöre yazma izni yok; hiçbir şey silinmedi" der. Eraser iletilerinde yol iki kez geçer (`ro/x.bin: x.bin: …`, `proj: proj/sub/locked: …`).
- Kanıt: `partial-overview-trash-missing.png`.
- Etiket: YENİ.

**P17-B1 · Düşük · Hızlı Tarama aynı dosyanın iki sabit bağlantısını iki aday sayar**
- Yeniden üretme: `cargo test --test qa_17_nehir -- --ignored n07_quick_scan_counts_a_hard_linked_file_once`.
- Beklenen: toplam 4096 bayt (Disk Haritası aynı dosyayı tek sayar, `n09`).
- Gerçek: `total_items:2, total_bytes:8192` (`src/scanner/mod.rs:286-299` inode'a bakmaz).
- Etiket: YENİ.

**P17-B3 · Düşük · Öteki sabit bağlantı sürerken "serbest bırakılan bayt" tam boyut yazılır**
- Yeniden üretme: `cargo test --test qa_17_nehir -- --ignored n09b_freed_bytes_do_not_claim_space_that_a_surviving_hard_link_still_holds`.
- Beklenen: veri ikinci bağlantıda durduğundan 0.
- Gerçek: `freed_bytes:4096` (`src/tauri_commands/disk_map.rs:480-483`; Hızlı Temizlik `quick.rs:393` aynı).
- Etiket: YENİ.

**P17-B9 · Düşük · Hızlı Tarama paket tanımı büyük/küçük harfe duyarlı**
- Yeniden üretme: `cargo test --test qa_17_nehir -- --ignored n28_quick_scan_treats_an_upper_case_app_bundle_as_a_package`; karşılaştırma `n28b` (küçük harf `.app` atlanır, yeşil).
- Beklenen: `Upper.APP` da paket sayılır, içindeki dosyalar aday olmaz (`scanner::selected::is_package` küçük harfe çevirir).
- Gerçek: `src/scanner/mod.rs:249-254` `extension == "app"` ile karşılaştırır; `Library/Caches/x/Upper.APP/Contents/b.bin` aday olur (`total_items:1`). Finder'ın `.APP`'yi paket sayması bu turda doğrulanmadı; tutarsızlık kodda ve testte doğrulandı.
- Etiket: YENİ.

**P17-B11 · Orta · `Library` altında sabit liste dışı kullanıcı verisi ağaçları Disk Haritası'nda kalıcı silinebilir (tasarım kaydı)**
- Yeniden üretme: `cargo test --test qa_17_nehir n16d_library_subtrees_outside_the_fixed_list_are_deletable_by_design` (yeşil: davranışı kaydeder).
- Gerçek: `Library/Messages`, `Mail`, `CloudStorage`, `Safari`, `Containers`, `Group Containers`, `Preferences`, `Photos`, `Calendars` korunmaz (`src/scanner/disk_map.rs:585-592` yalnız 6 ağaç); Delete/SecureDelete'te `Library/Messages/chat.db` ve bir bulut klasörü silindi (tempdir). AGENTS.md "`Library` yalnız bütün olarak korunur, `Library/Caches` temizlenebilir kalır" der, yani bu bilinçli bir seçimdir; risk: Çöp varsayılandır ve kırmızı onay gerekir, kalıcı biçimde geri dönüş yoktur.
- Etiket: kapsam içi, tasarım kararı (sabit listenin genişletilmesi `HOME_PROTECTED_TREES` sabitini değiştirir, AGENTS kuralıyla çelişmez).

## 4. Testle ONAYLANAN davranışlar

- Symlink: Hızlı Tarama, Çift Dosyalar ve Disk Haritası symlink'i (dosya, klasör, asılı, göreli) ne aday yapar ne izler; kök veya ara bileşen symlink'i reddedilir; taramadan sonra symlink'le değişim üç biçimde de reddedilir ve dış dosyalar bayt bayt aynı kalır (`n01`–`n05`).
- Kimlik doğrulama: aynı boyut ve mtime'lı farklı inode, düzenlenen/dokunulan dosya, yeniden yaratılan klasör, düzenlenen saklanacak kopya reddedilir; Çöp taşımasında `lstat`–`rename` arası değişim ve `.Trash`'in symlink'e çevrilmesi kaynağına geri alınır, hiçbir şey evin dışına sızmaz (`n11`–`n14`).
- Güvenli silme hard link'li dosyayı (belge kopyası) sıfırlamaz; salt okunur dosya ve `uchg` içeren klasörün tamamı reddedilir; yazma izni olmayan alt klasör içeren klasör "hiçbir şey silinmedi" ile reddedilir ve kardeş öğe yine silinir (`n06`, `n15`, `n15b`, `n15c`, `n15f`).
- Korunan ağaçlar kimlik ve harf duyarsız karşılaştırmayla her biçimde (Trash, Delete, SecureDelete) reddedilir; ev kökü, `.ssh`/`Keychains`/`MacCare` içi kök ve evin üstündeki kök dahil (`n16`–`n16c`).
- Hostile girdi: kötü kategori adı, indeks, yol bileşeni, NUL, seçim dizgisi ve eraser adı hiçbir dosyaya ulaşmaz; geçersiz seçim isteği kardeş ve dış dosyalara dokunmaz (`n15e`, `n18`–`n21`).
- Tekrar oynatma: ikinci çağrı ve eski/ikinci kimlik çift işlem veya çift istatistik üretmez; Çöp ön kontrol hatası tarama durumunu tüketmez, tekrar denenebilir; Çöp adı çakışmasında hiçbir öğe ezilmez ve 128 çakışma kaynağı korur (`n22`–`n25`).
- Rapor arka ucu: yalnız başarılar `freed_bytes`'e ve istatistiğe yazılır; gizlilik kapalıyken istatistik yazılmaz; bozuk `statistics.toml` temizliği engellemez ve üzerine yazılmaz (`n26`, `n26b`, `n26c`, `n27b`).
- Güvenilmez adlar 7 arayüz yüzeyinde HTML olarak yorumlanmaz (0 enjeksiyon); 18/18 (açık) + 18/18 (koyu) akış satırı `mode`'u doğru taşır.
- Ayrıca gözlenen ve sorun olmayan: kategorisiz hızlı temizlik hata değil `0/0` yanıtıdır (arayüz `categories.length===0` ise çağırmaz); geçersiz seçim isteği ve yanlış türdeki `stateId` o tarama durumunu tüketir (`n19`, `n23`; kullanıcı arayüzünden erişilmez); taramadan sonra klasöre eklenen dosya Delete'te silinir ve onay penceresi bunu söyler (`ui/app.js:967`, `n14b`).

## 5. Öneriler

| ID | Fayda | Efor | Dosyalar | İlgili hatalar |
|---|---|---|---|---|
| P17-G1 | Disk Haritası ret nedenini görünür kıl: `showToast` bantını gizli (`offsetParent === null`) bir düğmenin bölümüne bağlama; `activePaneAnchor`/`#dmStickyBar` kullan ya da nedeni aynı sonuç bandına yaz. Önce: `0 öğe kalıcı olarak silindi · 0 B serbest`. Sonra: `Hiçbir öğe silinemedi: proj/sub/locked: klasöre yazma izni yok; hiçbir şey silinmedi`. | S | `ui/app.js:936-948`, `ui/app.js:754-761`, `ui/diskmap.js:681-683` | B8 |
| P17-G2 | Çift Dosyalar ve Fotoğraflar tarama kökünü ve yürüyüşü korunan ağaç politikasından geçir (kökü reddet ya da korunan ağaçları atla); politikayı `scanner::disk_map::is_protected`'tan paylaşılan bir işleve taşı. | M | `src/scanner/selected.rs`, `src/tauri_commands/folders.rs`, `src/scanner/disk_map.rs` | B6 |
| P17-G3 | Eraser ön denetimine `st_flags` (UF_IMMUTABLE, SF_IMMUTABLE, UF_APPEND) ekle: tek bayraklı girdi tüm öğeyi "…; hiçbir şey silinmedi" ile reddetsin; kısmi silmede rapora silinen sayısını ve Disk Haritası ağacının güncellenmesini ekle. | S | `src/eraser.rs:141-163`, `src/tauri_commands/disk_map.rs:478-486` | B5 |
| P17-G4 | Raporlara ayrı `failed_count` (ve uyarılar için `warnings`) alanı ekle; istatistik hatasını `issues`'tan çıkar; `readCleanReport` `failedCount`'u okusun. | S | `src/tauri_commands/folders.rs`, `src/tauri_commands/disk_map.rs`, `src/tauri_commands/mod.rs`, `ui/app.js:1876-1882`, `ui/diskmap.js` | B7 |
| P17-G5 | Sabit bağlantıları (dev, ino) ile tekille: Hızlı Tarama özetinde, kopya gruplarında (tek inode'lu grup düşer), "kazanılan bayt"ta yalnız `nlink==1` olan boyutu say (kimliğe `nlink` ekle). | M | `src/scanner/mod.rs`, `src/scanner/duplicates.rs`, `src/tauri_commands/quick.rs`, `src/tauri_commands/folders.rs`, `src/tauri_commands/disk_map.rs` | B1, B2, B3 |
| P17-G6 | Çöp hedef adını 255 bayta sığdır: öneki sabit tut, adı uzantıyı koruyarak kısalt. | S | `src/cleanup.rs:197-202` | B4 |
| P17-G7 | `.Trash` yokken ve Trash modunda izin hatasında Türkçe ileti ver (`NotFound` ve `EACCES` için `TRASH_*` benzeri sabitler); eraser iletisinde yolu tekrarlama. | S | `src/scanner/trash_probe.rs`, `src/cleanup.rs:207-213`, `src/eraser.rs` | B10 |
| P17-G8 | Hızlı Tarama paket denetimini `selected::is_package` ile birleştir (küçük harfe çevirerek). | S | `src/scanner/mod.rs:249-254` | B9 |
| P17-G9 | `HOME_PROTECTED_TREES` listesini `Library/Messages`, `Mail`, `CloudStorage`, `Safari`, `Photos` ile genişletmeyi değerlendir (ürün kararı). | M | `src/scanner/disk_map.rs:585-592` | B11 |

## 6. Engellenen / yapılamayan

- Son `lstat` ile `unlinkat` arasındaki yarış penceresi (`src/eraser.rs:8-11`'de belgelenmiş artık yarış): kanca yok, deterministik tetiklenemedi; "Doğrulanmadı". Çöp taşımasındaki ve ön doğrulamadaki yarışlar kancalarla koşuldu.
- Gerçek bağlama noktası (aygıt sınırı geçişi): yetkisiz kullanıcıyla tempdir içinde bağlama yapılmadı; aygıt reddi mevcut testlerde (`e2e_adversarial`, `eraser`) var, bu turda yeniden koşulmadı.
- Gerçek Tauri penceresi, WebView CSP'si ve `.APP` uzantısının Finder'da paket sayılması: Playwright harness'ı Tauri CSP'sini uygulamaz; enjeksiyon testi yalnız yapısal (öğe oluşuyor mu) ve 0 çıktı; satır içi işleyicinin çalışması test edilemez, CSP `script-src 'self'` bunu gerçek pencerede engeller (`tauri.conf.json:33`, koşulmadı).
- Uygulama kaldırma Çöp yolu (Finder düşüşü `osascript`), yardımcı, parola istemi, `launchctl`: kurallar gereği çağrılmadı; `uninstall_apps` yalnız hiçbir paketle eşleşmeyen kötü dizgilerle (yalnız `Err`) koşuldu.
- APFS klonları (ayrı inode, ortak blok), ACL "silme yasağı", macOS App Management (TCC) EPERM'i, geçersiz UTF-8 ad (APFS `EILSEQ` ile oluşmaz): koşulamadı ya da oluşturulamadı.
- Taslak arka uç gerçek DTO'ları taklit eder: Uygulamalar ve Başlangıç ekranları için taslağın komutu yok (`scan_apps taklit edilmiyor` hata yolu görüldü, `partial-apps-unstubbed.png`); XSS testinde bu iki yüzey için `invoke` yanıtı betikte üretildi.
- `cargo fmt` koşulmadı (brif gereği).

## 7. En önemli 3 şey

1. **P17-B8 (Yüksek):** Disk Haritası temizliğinde ret nedeni gizli bir bölüme yazılıyor; kullanıcı yalnız "0 öğe silindi" ya da yeşil "2 öğe silindi" görüyor, "hiçbir şey silinmedi" nedeni DOM'da var ama ekranda yok (`ui/app.js:754-761,936-948`).
2. **P17-B6 (Orta):** Çift Dosyalar korunan ağaç politikasını (`.ssh`, `Keychains`, MacCare deposu) uygulamıyor; ev seçilince bu dosyalar kopya olarak sunuluyor ve Delete ile silinebiliyor (`n17`/`n17b`).
3. **P17-B5 (Orta):** `uchg` bayraklı tek dosya düz Delete ön denetimini geçiyor; 24 dosyadan 17'si silinip klasör yarıda kalıyor, rapor ve Disk Haritası ağacı bunu yansıtmıyor (`n15d`). Güvenlik çekirdeği (symlink, kimlik doğrulama, Çöp geri alma, `nlink>1`, kötü girdi) ise 52 testin hepsinde tuttu.
