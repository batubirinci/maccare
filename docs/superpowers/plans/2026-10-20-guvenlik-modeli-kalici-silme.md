# Güvenlik Modeli: Kalıcı Silme, Çöp'ü Boşaltma, Güvenli Silme ve Yetkili Yardımcı Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** MacCare'e kullanıcının açıkça seçtiği silme biçimini (Çöp Sepeti'ne taşı / Kalıcı sil / Güvenli sil), Çöp'ü boşaltmayı ve `/Library/Caches`, `/Library/Logs`, harici disk `.Trashes/<uid>` için root yetkili, sabit köklü bir yardımcıyı eklemek; varsayılan davranış Çöp Sepeti olarak kalır.

**Architecture:** `DisposalMode` (`src/model.rs`) her temizlik komutuna `mode: Option<DisposalMode>` olarak girer; gelmezse `preferences.toml`'daki `default_disposal` kullanılır. Mevcut doğrulanmış taşıma hattı (`SystemTrash::move_verified`) aynı kimlik doğrulamasından sonra `Trash` dışındaki biçimlerde yeni, bağımsız `src/eraser.rs` modülüne dallanır; böylece altı temizlik yolu tek noktadan biçim kazanır. Yetkili yardımcı aynı paketin ikinci ikilisidir (`src/bin/maccare-helper.rs`), `eraser.rs` ve saf protokol katmanı `src/helper_protocol.rs`'yi `#[path]` ile derler; launchd soketinden gelen her bağlantıda gönderenin denetim jetonundan kod imzasını doğrular. Uygulama tarafı istemci ve kayıt (`SMAppService`) `src/tauri_commands/helper.rs`'dedir.

**Tech Stack:** Rust 2024 (1.95), Tauri 2, cap-std 4.0.3 (yetenek-göreli dosya erişimi), libc, serde/serde_json, core-foundation-sys 0.8.7 + Security.framework FFI (imza doğrulama), objc2-service-management 0.3.2 (SMAppService), vanilla JS + statik Tailwind (`ui/`).

---

## Ön bilgi (her görevden önce okunmalı)

- Proje kuralları: `AGENTS.md`. Onaylı tasarım: `docs/superpowers/specs/2026-10-20-guvenlik-modeli-kalici-silme-design.md`.
- Paket bir **ikili crate**'tir (`src/lib.rs` yok). Entegrasyon testleri kaynak modülleri `#[path = "../src/x.rs"] mod x;` ile kendileri derler. Bu yüzden `src/cleanup.rs` yeni bir `crate::` modülüne bağlandığında o modülü içeren **her** test dosyasına aynı `#[path]` satırı eklenmelidir (Görev 3 ve Görev 8'de tek `perl` komutuyla yapılır).
- Testler yalnız `tempfile` klasörleri ve sahte arka uçlar kullanır; gerçek kullanıcı dosyasına, gerçek `/Library`'ye, gerçek SMAppService kaydına ve root işlemine dokunulmaz.
- Komutlar worktree kökünden çalışır. git'i `/usr/bin/git` ile, grep'i `/usr/bin/grep` ile çağırın. Disk dar ise `CARGO_INCREMENTAL=0`.
- Bu plandaki Rust kodu, worktree'nin bir kopyasında (`cargo test` 656+ geçen, `clippy -D warnings` temiz) denenerek yazıldı; Görev 8/9'un `objc2-service-management` parçası için bkz. Görev 8 Adım 1 notu.

## Kararlar (spec §9 açık konuları ve plan düzeyi seçimler)

| # | Konu | Karar | Gerekçe |
|---|---|---|---|
| P1 | Biçim nerede seçilir | Temizlik ana düğmesinin açtığı onay penceresinin en üstünde `<select id="modalDisposal">`; ilk seçenek Ayarlar'daki varsayılan. Uygulama kaldırma penceresinde aynı bileşen (`#appLeftoverDisposal`). | Yedi temizlik akışı zaten tek `showConfirmModal`'dan geçer; menü + kırmızı vurgu + "geri alınamaz" tek yerde ve seçimle aynı anda görünür. Spec'teki "ana düğmede menü" niyetini (seçim → onay → sonuç) karşılar; düğme başına ayrı menü 7 ayrı HTML/JS kopyası olurdu. İnceleyen isterse Görev 9 Adım 3 tek fonksiyonla düğme yanına taşınabilir. |
| P2 | Mevcut `_at` fonksiyonları | İmzaları değişmez, `DisposalMode::Trash` ile yeni `_with_mode` gövdesini çağırır (`#[allow(dead_code)]`, yalnız mevcut testler kullanır). | "Mevcut taşıma davranışı ve testleri değişmeden geçmeli." Yalnız Tauri komut imzası değişen `perform_quick_clean` çağrılarına `, None` eklenir (8 satır). |
| P3 | `CleanupReport` | Yeni alan yok. Atlanma nedenleri zaten `outcomes`'taki `Err(String)`'dedir; `eraser` Türkçe neden üretir ("başka bir diskte", "değişmiş", "dosyanın başka bağlantıları var", "içeriği silindi, dosya kaldı", "yönetici izni gerekli"). Biçimi arayüz zaten bilir. | Ölü alan eklememek. |
| P4 | İstatistik biçim alanı | `HistoryEntry.disposal` (`#[serde(default)]` → eski kayıtlar `Trash`). | Spec §5. |
| P5 | Kalıcı biçimde Çöp ön kontrolü | `check_trash` yalnız `mode == Trash` iken çalışır; kalıcı biçim Çöp'e hiç dokunmaz (Tam Disk Erişimi gerekmez). Çöp'ü boşaltma ise içeriği okuduğu için `open_trash` (FDA) kapısından geçer. | Spec §4.3, §6. |
| P6 | Uygulama kaldırmada kalıcı biçim | Finder geri dönüşüm yedeğine **düşülmez**; App Management EPERM'i olduğu gibi raporlanır. | Kalıcı silme seçen kullanıcının öğesi sessizce Çöp'e gitmemeli. |
| P7 | Güvenli silme ve sabit bağlantı | `nlink > 1` dosya güvenli silinmez, hata döner. | Başka yoldaki aynı içeriği sıfırlamak kullanıcının seçmediği veriyi yok eder. |
| P8 | Yardımcı ikilisi yeri | Aynı paketin ikinci ikilisi: `src/bin/maccare-helper.rs`; `eraser.rs` + `helper_protocol.rs` `#[path]` ile paylaşılır; `Cargo.toml`'a `default-run = "maccare"`. | Çalışma alanı (workspace) yok; ayrı crate dosya kopyası ya da yeni bir kütüphane katmanı gerektirirdi. |
| P9 | Soket ve başlatma | launchd plist'inde `Sockets.Listener` (`SockPathName=/var/run/com.maccare.helper.sock`, `SockPathMode=438` = 0666); yardımcı `launch_activate_socket("Listener")` ile alır, 30 sn boşta kalınca çıkar (talep üzerine başlatma). Soket herkese açıktır; güvenlik dosya izninde değil gönderen doğrulamasındadır (spec §5). | `man launchd.plist`: "SockPathMode … Property lists don't support octal, so please convert the value to decimal"; `launch.h`: `launch_activate_socket` macOS 10.10+. |
| P10 | Gönderen doğrulaması (ad-hoc imza) | `getsockopt(SOL_LOCAL, LOCAL_PEERTOKEN)` → denetim jetonu (32 bayt) → `audit_token_to_euid` → yönetici üyeliği (`mbr_check_membership`, gid 80; değilse SecCode'a girilmez) → `SecCodeCopyGuestWithAttributes(kSecGuestAttributeAudit)` → `SecCodeCopyStaticCode` → `SecCodeCopySigningInformation(kSecCSSigningInformation)` sözlüğünden yol = `kSecCodeInfoMainExecutable` (CFURL, tür denetimli) == `/Applications/MacCare.app/Contents/MacOS/maccare` (`SecCodeCopyPath` **kullanılmaz**: paketli kodda paket kökünü, `/Applications/MacCare.app`, döndürür — canlı denemede yardımcı gerçek MacCare'i bu yüzden reddetti) + aynı sözlükte `kSecCodeInfoIdentifier == "com.maccare.desktop"` + en son `SecCodeCheckValidity` (dinamik geçerlilik). cdhash **sabitlenmez**. `uid` istekten değil jetondan gelir. Doğrulamadan sonra **nonce el sıkışması**: yardımcı `{"nonce":"<64 hex>"}` yazar, istemci `{"nonce":…,"request":…}` gönderir, istek okunduktan sonra jeton yeniden okunup doğrulanan jetonla birebir karşılaştırılır. **İşlem başına yetki (spec K8):** her `erase` isteği `auth` = istemcinin `com.maccare.helper.erase` hakkı için aldığı `AuthorizationExternalForm` (32 bayt, 64 hex) taşır; yardımcı `AuthorizationCreateFromExternalForm` + `AuthorizationCopyRights(kAuthorizationFlagExtendRights)` (etkileşimsiz) ile doğrular, `AuthorizationFree(kAuthorizationFlagDefaults)`; geçmezse "yetki geçersiz". Kural: `class=user`, `group=admin`, `authenticate-user=true`, `timeout=300`, `shared=false`, `allow-root=false`, `session-owner=false`, `version=1`. `timeout=0` kullanılamaz: authd'de PreAuthorize parolasız başarı döner ve yardımcıdaki `now - creation > timeout` denetimi hep ret verir (authd `engine.m`). `allow-root` yetkiyi oluşturan sürecin uid'ine bakar. Başlangıç karşılaştırması authd çıktısındaki `tries`, `default-prompt`, `default-button`, `identifier`, `requirement`, zaman damgaları, sürüm ve açıklamayı yok sayar (`rule.c` `rule_copy_to_cfobject`). İstek satırından sonra bayt kalırsa (aynı okumada ya da `FIONREAD > 0`) ret. `size`/`ping` yetki taşımaz (`Ping {}` boş yapı: birim varyant fazla alanı reddetmez). | Ad-hoc imzada cdhash her derlemede değişir ve uygulama paketi yardımcıyı da mühürlediği için önceden bilinemez. Jeton PID yeniden kullanımını kapatır (PID sürümünü taşır) ama **exec yarışını kapatmaz**: XNU `LOCAL_PEERTOKEN`'ı bağlantı anında saklamaz, `getsockopt` anında soketin son kullanıcısı olan sürecin o anki görüntüsünden okur (`bsd/kern/uipc_usrreq.c`). Bir süreç bağlanıp isteği tampona yazar ve MacCare'e `execv` yaparsa doğrulama gerçek MacCare'i görür; nonce doğrulamadan önce yazılan isteği, jetonun yeniden okunması nonce'u başka bir sürecin (ör. fork'lanmış çocuk) yanıtlamasını reddeder. Kaynak: SDK `Security.framework/Headers/SecCode.h` (`SecCodeCopyGuestWithAttributes`, `kSecGuestAttributeAudit`, "kSecCodeInfoIdentifier key is always present if the code is signed"), `CSCommon.h` ("In many (but not all) calls, [SecCodeRef] can be passed to a SecStaticCodeRef" → bu yüzden açıkça `SecCodeCopyStaticCode`), `sys/un.h` (`LOCAL_PEERTOKEN 0x006`), `bsm/libbsm.h` (`audit_token_to_euid`). |
| P10-risk | Kalan risk | `/Applications/MacCare.app` sürükle-bırakla kurulduğunda kullanıcıya aittir; aynı kullanıcıyla çalışan zararlı bir süreç ikiliyi `com.maccare.desktop` kimliğiyle ad-hoc imzalı kendi ikilisiyle değiştirirse yardımcıyı kullanabilir. Etki sınırlı: yalnız sabit köklerde (sistem önbellek/günlükleri, kendi harici Çöp'ü) tek öğe silme ve boyut okuma; okuma/listeleme/kabuk yok, `com.apple.*` ve `/System` reddedilir. Developer ID geldiğinde gereksinim `anchor apple generic and certificate leaf[subject.OU] = "<TEAMID>"` olur (tek satır). **İnceleme notu (Ö2):** etkin kapı yalnız yönetici uid'idir; ad-hoc imzada imza denetimi pratik koruma sağlamaz (aynı kullanıcı paketi değiştirebilir). Yardımcı `/Library/Caches` (1777) yapışkan bit korumasını yönetici kullanıcı için kaldırır (başka kullanıcının oradaki öğesi silinebilir). Her işlemde parola (`AuthorizationRef`) ya da yalnız konsol kullanıcısı seçenekleri kullanıcı kararına bırakıldı; şimdilik kod değişikliği yok. | Belgelenir (Görev 10). |
| P11 | Harici disk kökü | `ExternalTrash(<birim klasör adı>)`; spec'teki "birim UUID" yerine ad + bağlama noktası denetimi (`/Volumes/<ad>` diski `/Volumes`'tan farklı olmalı) + silmede istekteki dev/ino. | UUID okumak `getattrlist` FFI'ı ister; dev/ino bağı silinen öğeyi zaten tam kimlikle sabitler. |
| P12 | `com.apple.*` | `SystemCaches`/`SystemLogs` altında ilk bileşeni `com.apple.` ile başlayan öğe hem uygulama listesinde gösterilmez hem yardımcıda reddedilir. Harici Çöp'te serbesttir. | AGENTS.md'deki `com.apple.*` korumasının root köklere uzantısı. |
| P13 | Yardımcı güncelleme/kaldırma | K6-A'da `BundleProgram` paket içindeki ikiliyi gösterir: uygulama güncellenince yardımcı da güncellenir; talep üzerine başlatma + 30 sn boşta çıkış eski sürecin uzun yaşamasını önler. `ping` sürüm döner; uyuşmazlıkta Ayarlar "yönetici iznini yenileyin" der. Kaldırma: Ayarlar'da "İzni kaldır" (`SMAppService.unregister`) ya da Sistem Ayarları → Giriş Öğeleri anahtarı. **K8:** yardımcı her başlangıçta yetki DB'sindeki `com.maccare.helper.erase` tanımını `AuthorizationRightGet` ile okur, beklenen kuraldan (P10: `timeout=300`, `shared=false`; authd'nin eklediği değerlendirme dışı anahtarlar yok sayılır) farklıysa (yok ya da `config.add.` ile herkesin ekleyebildiği gevşek bir tanım) `AuthorizationRightSet` ile geri yazar; yazamazsa her `erase`'i reddeder. Kaldırmada hak tanımı DB'de kalır (zararsız: yalnız bu yardımcı denetler); gerekirse `security authorizationdb remove com.maccare.helper.erase`. | Spec §9, K8. |
| P14 | Çöp'ü boşaltma ve istatistik | İstatistiğe yazılmaz. | Öğeler Çöp'e taşınırken zaten sayıldı; çift sayım olurdu. |

## Dosya yapısı

| Dosya | Durum | Sorumluluk |
|---|---|---|
| `src/model.rs` | Değişir | `DisposalMode` (Trash/Delete/SecureDelete), hoşgörülü `Deserialize` (bilinmeyen → Trash) |
| `src/persistence.rs` | Değişir | `Preferences.default_disposal`; `HistoryEntry.disposal`; `LocalStore::record_disposed_batch` |
| `src/eraser.rs` | Yeni | Kalıcı ve güvenli silme (yalnız std + cap-std + libc; yardımcıyla paylaşılır) |
| `src/cleanup.rs` | Değişir | `SystemTrash::with_mode`; `move_verified` Trash dışı biçimde `eraser::erase`'e dallanır |
| `src/tauri_commands/mod.rs` | Değişir | `resolve_mode`; `record_stats_or_issue(…, disposal, …)`; `pub mod helper` |
| `src/tauri_commands/{quick,browser,folders,apps,disk_map}.rs` | Değişir | Her temizlik komutuna `mode: Option<DisposalMode>`, `_with_mode` gövdeleri |
| `src/tauri_commands/system.rs` | Değişir | `empty_trash_at` / `empty_trash` |
| `src/tauri_commands/prefs.rs` | Değişir | `PreferencesDto.default_disposal` |
| `src/helper_protocol.rs` | Yeni | İstek/yanıt tipleri (`Challenge`, `Envelope`, `Request::Erase.auth`, `ERASE_RIGHT`), ayrıştırma/doğrulama (`decode_auth`), `PeerVerifier` (`token`/`identify`/`check_erase_right`)/`RootOpener`, `handle`, `serve_connection` (nonce + jeton yeniden okuma + erase yetkisi), gerçek `SystemRoots` |
| `src/bin/maccare-helper.rs` | Yeni | Root yardımcısı: launchd soketi, `SecPeerVerifier` (FFI: denetim jetonu, üyelik, SecCode, Authorization Services), `ensure_erase_rule` (yetki DB kuralı), bağlantı izleme süresi, boşta çıkış |
| `src/tauri_commands/helper.rs` | Yeni | `HelperTransport`/`SocketTransport` (nonce el sıkışması), işlem başına `AuthorizationCopyRights` + dış biçim, `helper_status`, `register_helper`, `unregister_helper`, `scan_system_roots`, `clean_system_root` |
| `src/main.rs` | Değişir | `mod eraser; mod helper_protocol;` ve yeni komut kayıtları |
| `macos/com.maccare.helper.plist` | Yeni | SMAppService LaunchDaemon plist'i (`BundleProgram`, `Sockets`) |
| `Cargo.toml` / `Cargo.lock` | Değişir | `default-run`, `core-foundation-sys =0.8.7`, `objc2-service-management =0.3.2`, `objc2-foundation =0.3.2` |
| `tauri.conf.json` | Değişir | `build.beforeBundleCommand` (yardımcıyı derle), `bundle.macOS.files` (ikili + plist) |
| `ui/index.html`, `ui/app.js`, `ui/diskmap.js` | Değişir | Onay penceresinde biçim menüsü + kırmızı vurgu, Çöp kartında "Boşalt", Sistem konumları kartı, Ayarlar'da varsayılan biçim + yardımcı durumu |
| `tools/ui-preview-stub.js` | Değişir | Yeni komut taklitleri |
| `tests/eraser.rs`, `tests/disposal_prefs.rs`, `tests/disposal_commands.rs`, `tests/helper_protocol.rs`, `tests/helper_client.rs` | Yeni | Görev testleri |
| `tests/ui_contract.rs` | Değişir | Arayüz sözleşmeleri |
| `tests/*.rs` (cleanup/tauri_commands içerenler) | Değişir | `#[path]` modül satırları; `perform_quick_clean(…, None)`; `HistoryEntry` literal'lerine `disposal` |
| `AGENTS.md`, `docs/feature-map.md`, `README.md`, `Info.plist` | Değişir | Kural ve belge güncellemesi |

Görev sırası: 1 (spike, karar) → 2 → 3 → 4 → 5 → 6 → 7 → 8 → 9 → 10 → 11. Görev 2–6 spike sonucundan bağımsızdır; spike sürerken başlanabilir.

---

### Task 1: Spike — `SMAppService.daemon` ad-hoc imzalı Tauri paketinde kayıt oluyor mu

Kod üretimi değil, karar görevi. Spike dosyaları geçici bir dalda/klasörde tutulur ve **commit edilmez**; çıktı, bu planın "Spike sonucu" bölümüne (görevin sonunda) yazılan bir paragraftır.

**Seçenek karşılaştırması (Rust'tan SMAppService çağrısı):**

| Seçenek | Artı | Eksi | Öneri |
|---|---|---|---|
| `objc2-service-management = "=0.3.2"` | Üretilmiş, tipli bağlar (`SMAppService::daemonServiceWithPlistName`, `registerAndReturnError`, `status`, `openSystemSettingsLoginItems`); `objc2 0.6.5` ve `objc2-foundation 0.3.2` Cargo.lock'ta zaten var (Tauri/wry) → yalnız bir küçük crate indirilir; `=` sabitleme politikasına uyar | Yeni bağımlılık (MSRV 1.71, sorun değil) | **Önerilen** |
| Ham `objc2::msg_send!` | Yeni crate yok | Seçici adları/dönüş tipleri elle; hata yakalama zahmetli, tip güvenliği yok | Hayır |
| Swift/ObjC shim (`build.rs` + `swiftc`) | Apple örnekleriyle birebir | Derlemeye Swift araç zinciri ve ikinci dil girer | Hayır |

Kaynaklar: Apple, "SMAppService.daemon(plistName:)" — "The property list name must correspond to a property list in the calling app's `Contents/Library/LaunchDaemons` directory"; "Updating helper executables from earlier versions of macOS" — `BundleProgram` anahtarı paket-göreli yol, `Contents/Library/LaunchDaemons`; `register()` — "If the service corresponds to a LaunchDaemon, the system won't bootstrap the LaunchDaemon until an admin approves the LaunchDaemon in System Preferences", onaysızsa `kSMErrorLaunchDeniedByUser`; `man launchd.plist` — "BundleProgram … only supported for plists that are installed using SMAppService". Kullanıcı raporları: `register()` ilk denemede `SMAppServiceErrorDomain` kod 1 dönerken `status` `.requiresApproval` olabilir — başarı ölçütü hata değil `status`'tur. Hiçbir birincil kaynak ad-hoc imzanın SMAppService'i engellediğini söylemiyor; bu yüzden deneme gerekli.

**Files (geçici, commit edilmez; Adım 7 geri alır):**
- Create: `src/bin/maccare-helper.rs` (spike sürümü), `macos/com.maccare.helper.plist` (spike sürümü)
- Modify: `Cargo.toml`, `Cargo.lock`, `tauri.conf.json`, `src/main.rs`

- [ ] **Step 1: Minimal yardımcı ikilisi**

`src/bin/maccare-helper.rs` (spike sürümü; Görev 7 bunu gerçek sürümle değiştirir):

```rust
fn main() {
    // Spike: launchd'nin root olarak başlattığını kanıtla.
    let uid = unsafe { libc::geteuid() };
    let _ = std::fs::write("/var/tmp/maccare-helper-spike.txt", format!("euid={uid}\n"));
    std::thread::sleep(std::time::Duration::from_secs(5));
}
```

`Cargo.toml` `[package]` altına:

```toml
default-run = "maccare"
```

- [ ] **Step 2: LaunchDaemon plist'i**

`macos/com.maccare.helper.plist` (spike sürümü; `Sockets` yok, `RunAtLoad`):

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.maccare.helper</string>
    <key>BundleProgram</key>
    <string>Contents/MacOS/maccare-helper</string>
    <key>AssociatedBundleIdentifiers</key>
    <array>
        <string>com.maccare.desktop</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
</dict>
</plist>
```

- [ ] **Step 3: Paketleme ayarı**

`tauri.conf.json` → `build` içine ve `bundle.macOS` içine:

```json
  "build": {
    "frontendDist": "ui",
    "beforeBundleCommand": "cargo build --release --bin maccare-helper"
  },
```

```json
    "macOS": {
      "signingIdentity": "-",
      "files": {
        "MacOS/maccare-helper": "target/release/maccare-helper",
        "Library/LaunchDaemons/com.maccare.helper.plist": "macos/com.maccare.helper.plist"
      }
    }
```

(`bundle.macOS.files` anahtarları `Contents`'e göreli hedef, değerleri `tauri.conf.json`'a göreli kaynaktır — `tauri-utils 2.10.1` `MacConfig.files`: "The files to include in the application relative to the Contents directory". `beforeBundleCommand` aynı sürümde `BuildConfig.before_bundle_command`.)

- [ ] **Step 4: Kayıt çağrısı**

`Cargo.toml` `[dependencies]`:

```toml
objc2-service-management = { version = "=0.3.2", default-features = false, features = ["std", "SMAppService", "objc2", "objc2-foundation"] }
objc2-foundation = { version = "=0.3.2", default-features = false, features = ["std", "NSString", "NSError"] }
```

`src/main.rs`'de `fn main()`'in ilk satırları (spike; geri alınacak):

```rust
    if std::env::args().any(|arg| arg == "--spike-register") {
        use objc2_foundation::NSString;
        use objc2_service_management::SMAppService;
        let service = unsafe {
            SMAppService::daemonServiceWithPlistName(&NSString::from_str("com.maccare.helper.plist"))
        };
        let result = unsafe { service.registerAndReturnError() };
        let status = unsafe { service.status() };
        eprintln!("register={:?} status={}", result.err().map(|e| e.to_string()), status.0);
        if status == objc2_service_management::SMAppServiceStatus::RequiresApproval {
            unsafe { SMAppService::openSystemSettingsLoginItems() };
        }
        return;
    }
```

- [ ] **Step 5: Paketle, kur, dene**

```bash
node ~/.npm/_npx/81a0b12969b730e4/node_modules/@tauri-apps/cli/tauri.js build
codesign --verify --deep --strict --verbose=2 target/release/bundle/macos/MacCare.app
codesign -dvv target/release/bundle/macos/MacCare.app/Contents/MacOS/maccare-helper
ls target/release/bundle/macos/MacCare.app/Contents/Library/LaunchDaemons/
```

Beklenen: `valid on disk`, `satisfies its Designated Requirement`; yardımcı `Signature=adhoc`; plist yerinde. Yardımcının imzası yoksa (`code object is not signed at all`) `beforeBundleCommand`'a `&& codesign --force -s - -i com.maccare.helper target/release/maccare-helper` ekleyip yeniden paketleyin.

Kullanıcı (yönetici parolasıyla) paketi `/Applications/MacCare.app` olarak kurar, sonra:

```bash
/Applications/MacCare.app/Contents/MacOS/maccare --spike-register
```

Sistem Ayarları → Genel → Giriş Öğeleri ve Uzantılar → "Arka planda izin ver" altında MacCare'i açın, ardından komutu yeniden çalıştırın.

```bash
sudo launchctl print system/com.maccare.helper | head -20
cat /var/tmp/maccare-helper-spike.txt
log show --last 5m --predicate 'subsystem == "com.apple.xpc.launchd" OR process == "smd" OR process == "backgroundtaskmanagementd"' | /usr/bin/grep -i maccare | tail -20
```

- [ ] **Step 6: Başarı/başarısızlık ölçütü**

- **Başarı (K6-A):** onaydan sonra `status=1` (Enabled), `launchctl print system/com.maccare.helper` hizmeti gösterir ve `/var/tmp/maccare-helper-spike.txt` içeriği `euid=0`. Ek olarak `codesign --verify --deep --strict` geçer.
- **Başarısızlık (→ K6-B):** onaydan sonra da `status` 1 olmaz; ya da `smd`/`backgroundtaskmanagementd` günlüğünde imza/kimlik reddi (ör. "code signature", "team identifier", "not permitted") görülür; ya da hizmet kaydolur ama launchd ikiliyi başlatmaz (spike dosyası oluşmaz).

- [ ] **Step 7: Temizlik ve kayıt**

```bash
/Applications/MacCare.app/Contents/MacOS/maccare --spike-register   # yalnız durum için
sudo launchctl bootout system/com.maccare.helper 2>/dev/null || true
sudo rm -f /var/tmp/maccare-helper-spike.txt
/usr/bin/git checkout -- Cargo.toml Cargo.lock tauri.conf.json src/main.rs
rm -rf src/bin macos
```

Sonucu bu dosyanın sonundaki **"Spike sonucu"** bölümüne yazın (status değerleri, günlük satırları, seçilen yol) ve yalnız plan dosyasını commit edin:

```bash
/usr/bin/git add docs/superpowers/plans/2026-10-20-guvenlik-modeli-kalici-silme.md
/usr/bin/git commit -m "docs(plan): record SMAppService ad-hoc spike result

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

**K6-B'ye geçiş (spike başarısızsa) — değişen görevler:**
- Görev 7: plist `BundleProgram` yerine `Program` = `/Library/PrivilegedHelperTools/com.maccare.helper` kullanır ve paketteki kopyası `Contents/Resources/com.maccare.helper.plist` olur (`Contents/Library/LaunchDaemons` değil). `helper_protocol` ve `SecPeerVerifier` değişmez.
- Görev 8: `register_helper`/`unregister_helper`/`helper_status` gövdeleri Görev 8 Adım 7'deki **K6-B varyantı** ile değişir (`osascript … with administrator privileges`). `AuthorizationExecuteWithPrivileges` macOS 10.7'den beri kullanımdan kalkmıştır, `SMJobBless` macOS 13'te kalkmıştır ve Developer ID imza gereksinimi ister; ad-hoc pakette yönetici parolası isteyen güncel ve desteklenen yol `osascript`'in `do shell script … with administrator privileges` komutudur (Authorization Services istemini kendisi gösterir). `objc2-service-management` bağımlılığı eklenmez.
- Görev 9: Ayarlar'daki durum metni "Sistem Ayarları'nda onay bekliyor" yerine yalnız "verildi / verilmedi" gösterir (K6-B'de onay adımı yoktur).
- Görev 10: README'de kurulum açıklaması "yönetici parolası istenir, yardımcı `/Library/PrivilegedHelperTools`'a kopyalanır" olur. K6-B'de yardımcı ikilisi root'a aittir ve kullanıcı tarafından değiştirilemez (P10-risk yalnız istemci tarafında kalır).

---

### Task 2: `DisposalMode` ve `default_disposal` tercihi

**Files:**
- Modify: `src/model.rs` (dosya sonu, satır 189'dan sonra)
- Modify: `src/persistence.rs:15-16` (use), `:24-36` (struct), `:38-53` (Default)
- Modify: `src/tauri_commands/prefs.rs:7` (use), `:12-24` (DTO), `:26-42` (From), `:52-71` (to_preferences)
- Test: `tests/disposal_prefs.rs` (yeni)

- [ ] **Step 1: Başarısız testi yaz**

`tests/disposal_prefs.rs`:

```rust
//! Silme biçimi tercihi: varsayılan Çöp Sepeti, eski dosyalar okunur, geçersiz
//! değer yalnız o alanda güvenli varsayılana döner. Yalnız tempdir.
#![allow(dead_code)]

#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/theme.rs"]
mod theme;

use model::DisposalMode;
use persistence::{LocalStore, Preferences};

fn store_with(text: Option<&str>) -> (tempfile::TempDir, LocalStore) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    let store = LocalStore::for_home(&home).unwrap();
    if let Some(text) = text {
        std::fs::write(
            home.join("Library/Application Support/MacCare/preferences.toml"),
            text,
        )
        .unwrap();
    }
    (guard, store)
}

#[test]
fn default_disposal_is_trash() {
    assert_eq!(Preferences::default().default_disposal, DisposalMode::Trash);
}

#[test]
fn older_preferences_without_the_key_load_as_trash() {
    let (_guard, store) = store_with(Some("quick_clean_age_days = 14\n"));

    let loaded = store.load_preferences();

    assert!(loaded.issue.is_none(), "{:?}", loaded.issue);
    assert_eq!(loaded.value.quick_clean_age_days, 14);
    assert_eq!(loaded.value.default_disposal, DisposalMode::Trash);
}

#[test]
fn unknown_disposal_value_falls_back_to_trash_only() {
    let (_guard, store) = store_with(Some(
        "quick_clean_age_days = 14\ndefault_disposal = \"Shred\"\n",
    ));

    let loaded = store.load_preferences();

    assert!(loaded.issue.is_none(), "{:?}", loaded.issue);
    assert_eq!(
        loaded.value.quick_clean_age_days, 14,
        "öteki ayarlar korunmalı"
    );
    assert_eq!(loaded.value.default_disposal, DisposalMode::Trash);
}

#[test]
fn chosen_disposal_round_trips() {
    let (_guard, store) = store_with(None);
    let preferences = Preferences {
        default_disposal: DisposalMode::SecureDelete,
        ..Preferences::default()
    };

    store.save_preferences(&preferences).unwrap();

    assert_eq!(
        store.load_preferences().value.default_disposal,
        DisposalMode::SecureDelete
    );
}

#[test]
fn ipc_value_parses_leniently() {
    let parsed: Option<DisposalMode> = serde_json::from_str("\"Delete\"").unwrap();
    assert_eq!(parsed, Some(DisposalMode::Delete));
    let missing: Option<DisposalMode> = serde_json::from_str("null").unwrap();
    assert_eq!(missing, None);
    let bogus: DisposalMode = serde_json::from_str("\"rm -rf\"").unwrap();
    assert_eq!(bogus, DisposalMode::Trash);
    assert_eq!(
        serde_json::to_string(&DisposalMode::SecureDelete).unwrap(),
        "\"SecureDelete\""
    );
}
```

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test disposal_prefs`
Expected: FAIL — `unresolved import model::DisposalMode` ve `no field default_disposal on type Preferences`.

- [ ] **Step 3: En küçük uygulama**

`src/model.rs` dosyasının sonuna ekle:

```rust

/// Onaylı öğelerin diskten nasıl ayrılacağı. Varsayılan her yerde `Trash`.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize)]
pub enum DisposalMode {
    #[default]
    Trash,
    Delete,
    SecureDelete,
}

impl DisposalMode {
    /// Bilinmeyen metin `Trash` olur: bozuk bir tercih ya da IPC değeri
    /// yalnız geri alınabilir biçime düşebilir.
    pub fn parse(text: &str) -> Self {
        match text {
            "Delete" => Self::Delete,
            "SecureDelete" => Self::SecureDelete,
            _ => Self::Trash,
        }
    }
}

impl<'de> serde::Deserialize<'de> for DisposalMode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = <String as serde::Deserialize>::deserialize(deserializer)?;
        Ok(Self::parse(&text))
    }
}
```

`src/persistence.rs` — use satırları:

```rust
use crate::model::DisposalMode;
use crate::scanner::open_verified_home;
use crate::theme::Appearance;
```

`Preferences` yapısının son alanından sonra:

```rust
    pub protected_cookie_domains: Vec<String>,
    /// Temizlik komutu biçim göndermezse kullanılan biçim; eski dosyalarda yoktur → `Trash`.
    pub default_disposal: DisposalMode,
}
```

`impl Default for Preferences` içinde:

```rust
            protected_cookie_domains: Vec::new(),
            default_disposal: DisposalMode::Trash,
        }
```

`src/tauri_commands/prefs.rs` — use:

```rust
use crate::{
    model::DisposalMode,
    persistence::{LocalStore, Preferences},
};
```

`PreferencesDto` son alanından sonra:

```rust
    pub protected_cookie_domains: Vec<String>,
    pub appearance: String,
    /// Eski arayüz alanı göndermezse `Trash`.
    #[serde(default)]
    pub default_disposal: DisposalMode,
}
```

`impl From<&Preferences> for PreferencesDto` içinde `appearance` satırından sonra:

```rust
            appearance: value.appearance.title().to_string(),
            default_disposal: value.default_disposal,
```

`to_preferences` içinde `reduce_motion` satırından sonra:

```rust
        reduce_motion: dto.reduce_motion,
        default_disposal: dto.default_disposal,
```

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test disposal_prefs && rtk cargo test`
Expected: 5 yeni test PASS; tüm takım PASS (tercih yapısına alan eklemek eski testleri bozmaz: literal'ler `..Default::default()` kullanır).

- [ ] **Step 5: Commit**

```bash
/usr/bin/git add src/model.rs src/persistence.rs src/tauri_commands/prefs.rs tests/disposal_prefs.rs
/usr/bin/git commit -m "feat(prefs): add DisposalMode and default_disposal preference

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 3: `src/eraser.rs` — kalıcı ve güvenli silme

**Files:**
- Create: `src/eraser.rs`
- Modify: `src/main.rs:5` (`mod cleanup;` satırından sonra `mod eraser;`)
- Test: `tests/eraser.rs` (yeni)

- [ ] **Step 1: Başarısız testi yaz**

`tests/eraser.rs`:

```rust
//! Kalıcı/güvenli silme modülü. Yalnız tempdir; gerçek kullanıcı dosyasına dokunulmaz.
#![allow(dead_code)]

#[path = "../src/eraser.rs"]
mod eraser;

use std::{
    ffi::OsStr,
    fs,
    io::{self, Read},
    os::unix::fs::MetadataExt as _,
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};

fn temp_root() -> (tempfile::TempDir, PathBuf, Dir, u64) {
    let guard = tempfile::tempdir().unwrap();
    let path = guard.path().canonicalize().unwrap();
    let dir = Dir::open_ambient_dir(&path, ambient_authority()).unwrap();
    let device = fs::metadata(&path).unwrap().dev();
    (guard, path, dir, device)
}

fn accept(_: &Dir, _: &OsStr) -> io::Result<()> {
    Ok(())
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

#[test]
fn delete_removes_folder_depth_first_and_counts_bytes() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("a/b/c.txt"), b"abc");
    write(&path.join("a/d.txt"), b"12345");

    let freed = eraser::erase(&dir, OsStr::new("a"), device, false, accept).unwrap();

    assert_eq!(freed, 8);
    assert!(!path.join("a").exists());
}

#[test]
fn symlink_is_removed_without_touching_its_target() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("outside/keep.txt"), b"keep");
    fs::create_dir(path.join("a")).unwrap();
    std::os::unix::fs::symlink(path.join("outside"), path.join("a/link")).unwrap();
    std::os::unix::fs::symlink(path.join("outside/keep.txt"), path.join("top-link")).unwrap();

    eraser::erase(&dir, OsStr::new("a"), device, false, accept).unwrap();
    eraser::erase(&dir, OsStr::new("top-link"), device, true, accept).unwrap();

    assert!(!path.join("a").exists());
    assert!(fs::symlink_metadata(path.join("top-link")).is_err());
    assert_eq!(fs::read(path.join("outside/keep.txt")).unwrap(), b"keep");
}

#[test]
fn changed_item_is_skipped_when_verify_fails() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("cache.bin"), b"old");
    let recorded = fs::metadata(path.join("cache.bin")).unwrap().len();
    write(&path.join("cache.bin"), b"changed since scan");

    let error = eraser::erase(
        &dir,
        OsStr::new("cache.bin"),
        device,
        false,
        |parent, name| {
            if parent.symlink_metadata(name)?.len() == recorded {
                Ok(())
            } else {
                Err(io::Error::new(io::ErrorKind::InvalidData, "değişmiş"))
            }
        },
    )
    .unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(path.join("cache.bin").exists());
}

#[test]
fn item_on_another_device_is_refused() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("file.bin"), b"x");

    let error = eraser::erase(&dir, OsStr::new("file.bin"), device + 1, false, accept).unwrap_err();

    assert!(error.to_string().contains("başka bir diskte"), "{error}");
    assert!(path.join("file.bin").exists());
}

#[test]
fn secure_delete_zeroes_content_then_removes_file() {
    let (_guard, path, dir, device) = temp_root();
    let content = vec![0xAB_u8; 3 * 1024 * 1024 + 17];
    write(&path.join("secret.bin"), &content);
    // Açık tutamaç düğümü yaşatır: silindikten sonra içerik okunabilir kalır.
    let mut held = fs::File::open(path.join("secret.bin")).unwrap();

    let freed = eraser::erase(&dir, OsStr::new("secret.bin"), device, true, accept).unwrap();

    assert_eq!(freed, content.len() as u64);
    assert!(!path.join("secret.bin").exists());
    let mut after = Vec::new();
    held.read_to_end(&mut after).unwrap();
    assert_eq!(after.len(), content.len());
    assert!(
        after.iter().all(|byte| *byte == 0),
        "son baytlar dahil sıfır olmalı"
    );
}

#[test]
fn secure_delete_refuses_hard_linked_file() {
    let (_guard, path, dir, device) = temp_root();
    write(&path.join("a.bin"), b"shared");
    fs::hard_link(path.join("a.bin"), path.join("b.bin")).unwrap();

    let error = eraser::erase(&dir, OsStr::new("a.bin"), device, true, accept).unwrap_err();

    assert!(error.to_string().contains("başka bağlantıları"), "{error}");
    assert_eq!(fs::read(path.join("a.bin")).unwrap(), b"shared");
    assert_eq!(fs::read(path.join("b.bin")).unwrap(), b"shared");
}
```

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test eraser`
Expected: FAIL — `couldn't read src/eraser.rs`.

- [ ] **Step 3: En küçük uygulama**

`src/eraser.rs`:

```rust
//! Kalıcı ve güvenli silme. Yalnız std + cap-std + libc kullanır; yetkili
//! yardımcı (`src/bin/maccare-helper.rs`) aynı dosyayı `#[path]` ile derler.
//!
//! Kapılar taşımayla aynıdır: dizin tutamacına göreli işlem, sembolik bağlantı
//! asla izlenmez (bağlantının yalnız kendisi silinir), alt klasörler açılırken
//! dev/ino doğrulanır, başka diske geçilmez.

use std::{
    ffi::{OsStr, OsString},
    io::{self, Write},
};

use cap_std::fs::{Dir, Metadata, MetadataExt, OpenOptions, OpenOptionsExt};

// ponytail: tek sıfır geçişi; SSD/APFS'te çok geçiş ek güvence vermez.
const ZERO_CHUNK: usize = 1024 * 1024;

/// `verify` incelenen kimliği yeniden doğruladıktan sonra `parent` içindeki
/// `name` öğesini siler. Dönen değer silinen normal dosyaların mantıksal
/// boyutudur.
pub fn erase(
    parent: &Dir,
    name: &OsStr,
    device: u64,
    secure: bool,
    verify: impl Fn(&Dir, &OsStr) -> io::Result<()>,
) -> io::Result<u64> {
    verify(parent, name)?;
    erase_entry(parent, name, device, secure)
}

/// Doğrulama olmadan tek girdiyi siler (Çöp'ü boşaltma ve klasör içi).
/// Klasörler derinlik öncelikli boşaltılır; ilk hata klasörü olduğu yerde
/// bırakır ve nedeni döner.
// ponytail: yarıda kalan klasör silmesi kalan içeriği yerinde bırakır; geri alma yok.
pub fn erase_entry(parent: &Dir, name: &OsStr, device: u64, secure: bool) -> io::Result<u64> {
    let meta = parent.symlink_metadata(name)?;
    if meta.dev() != device {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "başka bir diskte; silinmedi",
        ));
    }
    if meta.file_type().is_symlink() {
        parent.remove_file(name)?;
        return Ok(0);
    }
    if meta.is_dir() {
        let child = parent.open_dir(name)?;
        let opened = child.metadata(".")?;
        if opened.dev() != meta.dev() || opened.ino() != meta.ino() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "klasör silinirken değişti",
            ));
        }
        // Önce adları topla: silerken okumak bazı dosya sistemlerinde girdi atlatır.
        let names = child
            .entries()?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<Vec<OsString>>>()?;
        let mut freed = 0u64;
        for child_name in names {
            freed = freed.saturating_add(erase_entry(&child, &child_name, device, secure)?);
        }
        parent.remove_dir(name)?;
        return Ok(freed);
    }
    if secure {
        overwrite(parent, name, &meta)?;
        parent.remove_file(name).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("içeriği silindi, dosya kaldı: {error}"),
            )
        })?;
    } else {
        parent.remove_file(name)?;
    }
    Ok(meta.len())
}

/// Aynı dizin tutamacından `O_NOFOLLOW|O_WRONLY` açar, açılan dosyanın
/// kimliğini doğrular ve boyu kadar sıfır yazar. `sync_all` Apple
/// hedeflerinde `F_FULLFSYNC` kullanır (std).
fn overwrite(parent: &Dir, name: &OsStr, expected: &Metadata) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).custom_flags(libc::O_NOFOLLOW);
    let mut file = parent.open_with(name, &options)?;
    let opened = file.metadata()?;
    if !opened.is_file() || opened.dev() != expected.dev() || opened.ino() != expected.ino() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "dosya açılırken değişti; üzerine yazılmadı",
        ));
    }
    if opened.nlink() > 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "dosyanın başka bağlantıları var; güvenli silinmedi",
        ));
    }
    let zeros = vec![0u8; ZERO_CHUNK];
    let mut left = opened.len();
    while left > 0 {
        let step = left.min(ZERO_CHUNK as u64) as usize;
        file.write_all(&zeros[..step]).map_err(|error| {
            io::Error::new(error.kind(), format!("güvenli silme yarıda kaldı: {error}"))
        })?;
        left -= step as u64;
    }
    file.sync_all()
}
```

Not (kaynak): Rust std `File::sync_all` Apple hedeflerinde `fcntl(fd, F_FULLFSYNC)` çağırır (`library/std/src/sys/fs/unix.rs`, toolchain 1.95); sıfırlar sürücü önbelleğinde kalmaz. SSD/APFS'te kopyala-yaz ve aşınma dengelemesi yüzünden eski blokların fiziksel olarak silindiği **garanti edilmez** — arayüz bunu söyler (Görev 9).

`src/main.rs`'de `mod cleanup;` satırından sonra (Görev 4'te `cleanup.rs` kullanana kadar ana ikilide kullanılmaz; Görev 4 Adım 3 özniteliği kaldırır):

```rust
#[allow(dead_code)]
mod eraser;
```

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test eraser && rtk cargo clippy --all-targets -- -D warnings`
Expected: 6 test PASS; clippy temiz.

- [ ] **Step 5: Commit**

```bash
/usr/bin/git add src/eraser.rs src/main.rs tests/eraser.rs
/usr/bin/git commit -m "feat(eraser): add capability-relative permanent and secure delete

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 4: Temizlik yollarına silme biçimi

`SystemTrash` bir `mode` alanı kazanır; `move_verified` aynı doğrulamadan sonra `Trash` dışında `eraser::erase`'e dallanır. Böylece `move_to_trash_with_hook`, `move_leftover`, `move_directory`, `move_selected`, `move_app` (altı temizlik yolunun hepsi) tek değişiklikle biçim kazanır; `move_selected_plan`/`move_app_plan` kapıları (onay, aynı disk, kök kimliği, saklanacak kopya) aynen kalır.

**Files:**
- Modify: `src/cleanup.rs:10-17` (use), `:24-27` (struct), `:35` (impl başı), `:148` (`move_verified` başı)
- Modify: `src/main.rs` (`#[allow(dead_code)] mod eraser;` → `mod eraser;`)
- Modify: `src/persistence.rs:131-138` (`HistoryEntry`), `:245-300` (`record_*`)
- Modify: `src/tauri_commands/mod.rs:14` (use), `:26-41` (`record_stats_or_issue`, `resolve_mode`)
- Modify: `src/tauri_commands/quick.rs:13-18`, `:305-398`
- Modify: `src/tauri_commands/browser.rs:11-15`, `:103-178`, `:185-191`
- Modify: `src/tauri_commands/folders.rs:12-21`, `:222-296`, `:334-391`, `:393-420`, `:428-449`
- Modify: `src/tauri_commands/apps.rs:9-13`, `:151-241`, `:249-253`, `:376-433`, `:441-447`
- Modify: `src/tauri_commands/disk_map.rs:17-25`, `:332-417`, `:472-479`
- Modify (mekanik): `tests/*.rs` — `cleanup.rs` içeren 18 dosyaya `eraser` modülü; `tests/parity_commands.rs`, `tests/e2e_adversarial.rs` (`perform_quick_clean(…, None)`); `tests/parity_stats.rs:128-133`, `tests/ui.rs:1624-1629` (`HistoryEntry.disposal`)
- Test: `tests/disposal_commands.rs` (yeni)

- [ ] **Step 1: Başarısız testi yaz**

`tests/disposal_commands.rs`:

```rust
//! Temizlik komutlarında silme biçimi ve Çöp'ü boşaltma. Yalnız tempdir ve
//! sahte HOME; `.Trash` bilerek yok bırakılan testler kalıcı biçimin Çöp'e hiç
//! dokunmadığını kanıtlar. `LAST_SCAN` küreseli yalnız bir testte kullanılır.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/startup.rs"]
mod startup;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use model::DisposalMode;
use tauri_commands::{disk_map as disk_cmd, folders as folders_cmd, quick as quick_cmd};

fn home() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let home = guard.path().canonicalize().unwrap();
    (guard, home)
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

fn age_days(path: &Path, days: u64) {
    let modified = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 86_400);
    fs::File::options()
        .write(true)
        .open(path)
        .unwrap()
        .set_modified(modified)
        .unwrap();
}

#[test]
fn quick_clean_delete_mode_erases_without_trash_and_records_mode() {
    let (_guard, home) = home();
    write(&home.join("Library/Caches/app/old.bin"), &[1u8; 64]);
    age_days(&home.join("Library/Caches/app/old.bin"), 30);

    quick_cmd::start_quick_scan_at(&home).unwrap();
    let report =
        quick_cmd::perform_quick_clean_at(&["Caches".to_owned()], Some(DisposalMode::Delete))
            .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 64);
    assert!(!home.join("Library/Caches/app/old.bin").exists());
    assert!(!home.join(".Trash").exists(), "kalıcı biçim Çöp'e dokunmaz");
    let statistics = persistence::LocalStore::for_home(&home)
        .unwrap()
        .load_statistics()
        .value;
    assert_eq!(
        statistics.history.last().map(|entry| entry.disposal),
        Some(DisposalMode::Delete)
    );
}

#[test]
fn duplicate_secure_delete_keeps_keeper() {
    let (_guard, home) = home();
    write(&home.join("Downloads/keep.txt"), &[9u8; 1_100_000]);
    write(&home.join("Downloads/drop.txt"), &[9u8; 1_100_000]);
    let scan = folders_cmd::scan_duplicates_at(&home, &home.join("Downloads")).unwrap();
    let keep_index = scan.groups[0]
        .files
        .iter()
        .position(|file| file.path.ends_with("keep.txt"))
        .unwrap();
    let selection = vec![folders_cmd::DuplicateCleanSelection {
        group_index: 0,
        keep_index,
        remove_indexes: vec![1 - keep_index],
    }];

    let report = folders_cmd::clean_duplicates_with_mode(
        &home,
        &home,
        scan.state_id,
        &selection,
        DisposalMode::SecureDelete,
    )
    .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert!(home.join("Downloads/keep.txt").exists());
    assert!(!home.join("Downloads/drop.txt").exists());
    assert!(!home.join(".Trash").exists());
}

#[test]
fn disk_map_delete_mode_erases_whole_folder() {
    let (_guard, home) = home();
    write(&home.join("Downloads/sub/x.bin"), &[1u8; 300]);
    write(&home.join("Downloads/sub/deep/y.bin"), &[1u8; 200]);
    write(&home.join("Downloads/keep.txt"), b"keep");
    let dto = disk_cmd::scan_disk_map_at(
        &home,
        Path::new("Downloads"),
        &AtomicBool::new(false),
        |_| {},
    )
    .unwrap();

    let report = disk_cmd::trash_disk_map_items_with_mode(
        &home,
        dto.scan_id,
        &[vec!["sub".to_owned()]],
        DisposalMode::Delete,
    )
    .unwrap();

    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 500);
    assert!(!home.join("Downloads/sub").exists());
    assert!(home.join("Downloads/keep.txt").exists());
}

#[test]
fn missing_mode_uses_saved_default() {
    let (_guard, home) = home();
    assert_eq!(
        tauri_commands::resolve_mode(&home, None),
        DisposalMode::Trash
    );
    let store = persistence::LocalStore::for_home(&home).unwrap();
    store
        .save_preferences(&persistence::Preferences {
            default_disposal: DisposalMode::Delete,
            ..persistence::Preferences::default()
        })
        .unwrap();
    assert_eq!(
        tauri_commands::resolve_mode(&home, None),
        DisposalMode::Delete
    );
    assert_eq!(
        tauri_commands::resolve_mode(&home, Some(DisposalMode::Trash)),
        DisposalMode::Trash,
        "açık seçim varsayılanı ezer"
    );
}
```

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test disposal_commands`
Expected: FAIL — `cannot find function perform_quick_clean_at`, `clean_duplicates_with_mode`, `trash_disk_map_items_with_mode`, `resolve_mode`; `no field disposal on HistoryEntry`.

- [ ] **Step 3: `SystemTrash` biçimi**

`src/main.rs`: `#[allow(dead_code)]\nmod eraser;` → `mod eraser;`.

`src/cleanup.rs` use bloğu:

```rust
use crate::{
    model::{DisposalMode, ReviewState},
```

Yapı:

```rust
#[derive(Default)]
pub struct SystemTrash {
    next_name: AtomicU64,
    mode: DisposalMode,
}
```

`impl SystemTrash {` satırından hemen sonra:

```rust
    /// Aynı doğrulanmış hat; `Delete`/`SecureDelete` taşımak yerine siler.
    pub fn with_mode(mode: DisposalMode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

```

`move_verified` içinde `let (after_revalidation, before_rename) = hooks;` satırından sonra:

```rust
        if self.mode != DisposalMode::Trash {
            // Kalıcı biçim Çöp Sepeti'ne hiç dokunmaz; kimlik silmeden hemen
            // önce `verify` ile yeniden doğrulanır.
            after_revalidation();
            before_rename();
            return crate::eraser::erase(
                parent,
                name,
                source_device,
                self.mode == DisposalMode::SecureDelete,
                verify,
            )
            .map(|_| ());
        }
```

`cleanup.rs`'i içeren 18 test dosyasına `eraser` modülünü ekleyin (tek komut; `#[allow(dead_code)]` satırı araya girmiş biçimi de yakalar):

```bash
perl -0pi -e 's{(#\[path = "\.\./src/cleanup\.rs"\]\n(?:#\[allow\(dead_code\)\]\n)?mod cleanup;\n)}{$1#[allow(dead_code)]\n#[path = "../src/eraser.rs"]\nmod eraser;\n}' tests/*.rs
/usr/bin/grep -l 'src/eraser.rs' tests/*.rs | wc -l
```

Expected: `20` (18 dosya + `tests/eraser.rs` + `tests/disposal_commands.rs`).

- [ ] **Step 4: İstatistikte biçim**

`src/persistence.rs` — `HistoryEntry`:

```rust
    #[serde(default)]
    pub category: StatsCategory,
    /// Eski kayıtlarda yoktur → `Trash` (o sürümler yalnız taşırdı).
    #[serde(default)]
    pub disposal: DisposalMode,
}
```

`record_success_batch_with_category`'nin gövdesi ve devamı:

```rust
        self.record_batch(kind, Some(category), DisposalMode::Trash, sizes)
    }

    /// Record successful items with category and disposal mode in one transaction.
    pub fn record_disposed_batch(
        &self,
        kind: OperationKind,
        category: StatsCategory,
        disposal: DisposalMode,
        sizes: &[u64],
    ) -> io::Result<()> {
        self.record_batch(kind, Some(category), disposal, sizes)
    }

    /// Persist successful items in one transaction and honor the current opt-out.
    #[allow(dead_code)]
    pub fn record_success_batch(&self, kind: OperationKind, sizes: &[u64]) -> io::Result<()> {
        self.record_batch(kind, None, DisposalMode::Trash, sizes)
    }

    fn record_batch(
        &self,
        kind: OperationKind,
        category: Option<StatsCategory>,
        disposal: DisposalMode,
        sizes: &[u64],
    ) -> io::Result<()> {
```

`record_batch` içindeki `HistoryEntry { … }`:

```rust
                    category: category.unwrap_or_default(),
                    disposal,
                });
```

`tests/parity_stats.rs` (satır 128 civarı, `entry` kapanışı) ve `tests/ui.rs` (satır 1624 civarı) `HistoryEntry` literal'lerinde `category` satırından sonra:

```rust
        disposal: model::DisposalMode::Trash,
```

(`tests/ui.rs`'de girinti 16 boşluk.)

`src/tauri_commands/mod.rs` — `use std::path::{Path, PathBuf};` satırından sonra:

```rust

use crate::model::DisposalMode;
```

`record_stats_or_issue` ve yeni `resolve_mode`:

```rust
pub(crate) fn record_stats_or_issue(
    home: &Path,
    kind: crate::persistence::OperationKind,
    category: crate::persistence::StatsCategory,
    disposal: DisposalMode,
    sizes: &[u64],
    issues: &mut Vec<String>,
) {
    if sizes.is_empty() {
        return;
    }
    let record = crate::persistence::LocalStore::for_home(home)
        .and_then(|store| store.record_disposed_batch(kind, category, disposal, sizes));
    if let Err(error) = record {
        issues.push(format!("İstatistik kaydı yapılamadı: {error}"));
    }
}

/// Komut biçim göndermezse Ayarlar'daki varsayılan; okunamazsa `Trash`.
pub(crate) fn resolve_mode(home: &Path, mode: Option<DisposalMode>) -> DisposalMode {
    mode.unwrap_or_else(|| {
        crate::persistence::LocalStore::for_home(home)
            .map(|store| store.load_preferences().value.default_disposal)
            .unwrap_or_default()
    })
}
```

- [ ] **Step 5: Hızlı Temizlik komutu**

`src/tauri_commands/quick.rs` use: `model::CleanCategory,` → `model::{CleanCategory, DisposalMode},`.

`perform_quick_clean` başı (gövdenin geri kalanı yeni fonksiyona taşınır):

```rust
#[tauri::command]
pub async fn perform_quick_clean(
    categories: Vec<String>,
    mode: Option<DisposalMode>,
) -> Result<CleanReportDto, String> {
    perform_quick_clean_at(&categories, mode)
}

/// `perform_quick_clean` gövdesi. Biçim gelmezse varsayılan, taramanın
/// kendi ev klasörünün tercihlerinden okunur (HOME çevresine bakılmaz).
pub(crate) fn perform_quick_clean_at(
    categories: &[String],
    mode: Option<DisposalMode>,
) -> Result<CleanReportDto, String> {
    let allowed_categories: Vec<CleanCategory> = categories
```

Kilit bloğu (başı ve sonu):

```rust
    let (home_path, home_dir, candidates, mode) = {
        let mut guard = LAST_SCAN.lock().map_err(|e| format!("Kilit hatası: {e}"))?;
        let state = guard
            .as_ref()
            .ok_or_else(|| "Önce tarama yapılmalıdır (Aday bulunamadı)".to_string())?;
        let home_path = state.home_path.clone();
        let mode = super::resolve_mode(&home_path, mode);
        let home_dir = scanner::open_verified_home(&home_path)
            .map_err(|e| format!("Kullanıcı klasörü açılamadı: {e}"))?;
        // İzin hatası tarama durumunu tüketmemeli: önce Çöp Sepeti kontrolü
        // (yalnız taşımada; kalıcı biçim Çöp'e dokunmaz).
        if mode == DisposalMode::Trash {
            scanner::trash_probe::check_trash(&home_dir).map_err(|error| error.to_string())?;
        }
```

```rust
        (home_path, home_dir, selected, mode)
    };

    let mut system_trash = SystemTrash::with_mode(mode);
```

`record_stats_or_issue` çağrısında `category,` satırından sonra `mode,`.

Not: `resolve_mode` HOME çevresini değil taramanın ev klasörünü kullanır; mevcut `quick_clean_consumes_scan_state` testleri HOME ayarlamaz ve gerçek kullanıcı tercih dosyasına dokunulmamalıdır.

Komut imzası değiştiği için mevcut çağrılara `None` ekleyin:

```bash
perl -pi -e 's/perform_quick_clean\((vec!\[[^\]]*\])\)/perform_quick_clean($1, None)/g' tests/parity_commands.rs tests/e2e_adversarial.rs
/usr/bin/grep -c "perform_quick_clean(vec!\[[^]]*\], None)" tests/parity_commands.rs tests/e2e_adversarial.rs
```

Expected: `tests/parity_commands.rs:7`, `tests/e2e_adversarial.rs:1`.

- [ ] **Step 6: Tarayıcı, klasör, uygulama, Disk Haritası komutları**

Her dosyada desen aynıdır: mevcut `_at` imzası korunur, `#[allow(dead_code)]` alır ve `DisposalMode::Trash` ile yeni `_with_mode`'u çağırır; `check_trash` yalnız `Trash`'te; `SystemTrash::default()` → `SystemTrash::with_mode(mode)`; `record_stats_or_issue`'ya `mode`; Tauri komutu `mode: Option<DisposalMode>` alır ve `super::resolve_mode(&home, mode)` ile çözer. Her dosyanın use bloğuna `model::DisposalMode,` eklenir.

`src/tauri_commands/browser.rs`:

```rust
/// Move the explicitly selected browser files to Trash after revalidation.
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn clean_browser_at(
    home: &Path,
    selection: &[BrowserSelectionDto],
) -> std::io::Result<CleanReportDto> {
    clean_browser_with_mode(home, selection, DisposalMode::Trash)
}

/// Seçili tarayıcı dosyalarını doğrulayıp seçilen biçimle temizler.
pub(crate) fn clean_browser_with_mode(
    home: &Path,
    selection: &[BrowserSelectionDto],
    mode: DisposalMode,
) -> std::io::Result<CleanReportDto> {
    let cached = cached_entries().ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Önce tarayıcı taraması gerekli",
        )
    })?;
    let home_dir = crate::scanner::open_verified_home(home)?;
    if mode == DisposalMode::Trash {
        crate::scanner::trash_probe::check_trash(&home_dir)?;
    }
    let mut trash = SystemTrash::with_mode(mode);
```

(gövdenin geri kalanı aynı; `record_stats_or_issue(home, OperationKind::QuickClean, category, mode, &sizes, &mut report.issues)`)

```rust
/// FE entry point: move the confirmed browser selection to Trash.
#[tauri::command]
pub fn clean_browser(
    selection: Vec<BrowserSelectionDto>,
    mode: Option<DisposalMode>,
) -> Result<CleanReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    clean_browser_with_mode(&home, &selection, mode).map_err(|error| error.to_string())
}
```

`src/tauri_commands/folders.rs`:

```rust
/// Move the reviewed duplicate copies to Trash, keeping the chosen keeper.
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn clean_duplicates_at(
    home: &Path,
    folder: &Path,
    state_id: u64,
    selection: &[DuplicateCleanSelection],
) -> std::io::Result<FolderCleanReportDto> {
    clean_duplicates_with_mode(home, folder, state_id, selection, DisposalMode::Trash)
}

/// İncelenen kopyaları, saklanacak kopyayı koruyarak seçilen biçimle temizler.
pub(crate) fn clean_duplicates_with_mode(
    home: &Path,
    _folder: &Path,
    state_id: u64,
    selection: &[DuplicateCleanSelection],
    mode: DisposalMode,
) -> std::io::Result<FolderCleanReportDto> {
    let home_dir = scanner::open_verified_home(home)?;
    if mode == DisposalMode::Trash {
        scanner::trash_probe::check_trash(&home_dir)?;
    }
```

Gövdenin sonu:

```rust
        &mut SystemTrash::with_mode(mode),
    );
    finish_folder_report(
        home,
        outcome,
        &planned_sizes,
        StatsCategory::Duplicate,
        mode,
    )
}
```

Fotoğraflar:

```rust
/// Move the reviewed photos to Trash.
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn clean_photos_at(
    home: &Path,
    folder: &Path,
    state_id: u64,
    selection: &[usize],
) -> std::io::Result<FolderCleanReportDto> {
    clean_photos_with_mode(home, folder, state_id, selection, DisposalMode::Trash)
}

/// İncelenen fotoğrafları seçilen biçimle temizler.
pub(crate) fn clean_photos_with_mode(
    home: &Path,
    _folder: &Path,
    state_id: u64,
    selection: &[usize],
    mode: DisposalMode,
) -> std::io::Result<FolderCleanReportDto> {
    let home_dir = scanner::open_verified_home(home)?;
    if mode == DisposalMode::Trash {
        scanner::trash_probe::check_trash(&home_dir)?;
    }
```

```rust
        &mut SystemTrash::with_mode(mode),
    );
    finish_folder_report(home, outcome, &planned_sizes, StatsCategory::Photo, mode)
}

/// Convert a move outcome into a DTO and record successful sizes locally.
fn finish_folder_report(
    home: &Path,
    outcome: std::io::Result<cleanup::CleanupReport>,
    planned_sizes: &[u64],
    category: StatsCategory,
    mode: DisposalMode,
) -> std::io::Result<FolderCleanReportDto> {
```

(`finish_folder_report` içindeki `record_stats_or_issue`'ya `category,` sonrası `mode,`.)

```rust
#[tauri::command(async)]
pub fn clean_duplicates(
    state_id: u64,
    groups: Vec<DuplicateCleanSelection>,
    mode: Option<DisposalMode>,
) -> Result<FolderCleanReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    clean_duplicates_with_mode(&home, &home, state_id, &groups, mode)
        .map_err(|error| error.to_string())
}
```

```rust
#[tauri::command(async)]
pub fn clean_photos(
    state_id: u64,
    selection: Vec<usize>,
    mode: Option<DisposalMode>,
) -> Result<FolderCleanReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    clean_photos_with_mode(&home, &home, state_id, &selection, mode)
        .map_err(|error| error.to_string())
}
```

`src/tauri_commands/apps.rs` (kalıcı biçimde Finder yedeği yok — karar P6):

```rust
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn uninstall_apps_at(
    home: &Path,
    roots: &[AppScanRoot],
    selection: &[String],
) -> std::io::Result<AppCleanReportDto> {
    uninstall_apps_with_mode(home, roots, selection, DisposalMode::Trash)
}

/// `uninstall_apps_at` gövdesi; kalıcı biçimde Finder geri dönüşümüne düşülmez
/// (Çöp'e düşmek kullanıcının seçimini çiğner), hata olduğu gibi raporlanır.
pub(crate) fn uninstall_apps_with_mode(
    home: &Path,
    roots: &[AppScanRoot],
    selection: &[String],
    mode: DisposalMode,
) -> std::io::Result<AppCleanReportDto> {
```

Phase 2'deki `move_app_plan` çağrısı:

```rust
        let cancelled = AtomicBool::new(false);
        let report = if mode == DisposalMode::Trash {
            cleanup::move_app_plan(
                &home_dir,
                &root,
                &plan,
                &cancelled,
                |_| {},
                // SystemTrash rename yolu korunur; macOS App Management EPERM'inde
                // native recycle (Finder) fallback'e düşer (spec madde 6).
                &mut FallbackAppTrash::new(SystemTrash::default(), TrashRecycle),
            )?
        } else {
            cleanup::move_app_plan(
                &home_dir,
                &root,
                &plan,
                &cancelled,
                |_| {},
                &mut SystemTrash::with_mode(mode),
            )?
        };
```

```rust
#[tauri::command(async)]
pub fn uninstall_apps(
    selection: Vec<String>,
    mode: Option<DisposalMode>,
) -> Result<AppCleanReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    uninstall_apps_with_mode(&home, &app_roots(&home), &selection, mode)
        .map_err(|error| error.to_string())
}
```

Kalıntılar:

```rust
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn clean_app_leftovers_at(
    state_id: u64,
    indexes: &[usize],
) -> std::io::Result<AppCleanReportDto> {
    clean_app_leftovers_with_mode(state_id, indexes, DisposalMode::Trash)
}

/// `clean_app_leftovers_at` gövdesi; biçim kalıntı başına aynı doğrulamadan geçer.
pub(crate) fn clean_app_leftovers_with_mode(
    state_id: u64,
    indexes: &[usize],
    mode: DisposalMode,
) -> std::io::Result<AppCleanReportDto> {
```

```rust
    let home_dir = scanner::open_verified_home(&home)?;
    if mode == DisposalMode::Trash {
        scanner::trash_probe::check_trash(&home_dir)?;
    }
    let mut trash = SystemTrash::with_mode(mode);
```

```rust
#[tauri::command(async)]
pub fn clean_app_leftovers(
    state_id: u64,
    indexes: Vec<usize>,
    mode: Option<DisposalMode>,
) -> Result<AppCleanReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    clean_app_leftovers_with_mode(state_id, &indexes, mode).map_err(|error| error.to_string())
}
```

(İki `record_stats_or_issue` çağrısına `StatsCategory::Application,` sonrası `mode,`.)

`src/tauri_commands/disk_map.rs`:

```rust
// Mevcut testlerin çağırdığı Çöp Sepeti yolu; uygulama `_with_mode` kullanır.
#[allow(dead_code)]
pub(crate) fn trash_disk_map_items_at(
    home: &Path,
    scan_id: u64,
    paths: &[Vec<String>],
) -> io::Result<DiskTrashReportDto> {
    trash_disk_map_items_with_mode(home, scan_id, paths, DisposalMode::Trash)
}

/// Seçili Disk Haritası öğelerini doğrulayıp seçilen biçimle temizler.
pub(crate) fn trash_disk_map_items_with_mode(
    home: &Path,
    scan_id: u64,
    paths: &[Vec<String>],
    mode: DisposalMode,
) -> io::Result<DiskTrashReportDto> {
    let home_dir = scanner::open_verified_home(home)?;
    if mode == DisposalMode::Trash {
        scanner::trash_probe::check_trash(&home_dir)?;
    }
```

`let mut backend = SystemTrash::with_mode(mode);`; `record_stats_or_issue(… StatsCategory::Other, mode, &moved_sizes, …)`;

```rust
#[tauri::command(async)]
pub fn trash_disk_map_items(
    scan_id: u64,
    paths: Vec<Vec<String>>,
    mode: Option<DisposalMode>,
) -> Result<DiskTrashReportDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    trash_disk_map_items_with_mode(&home, scan_id, &paths, mode).map_err(|error| error.to_string())
}
```

- [ ] **Step 7: Çalıştır, geçtiğini gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test disposal_commands && rtk cargo test && rtk cargo clippy --all-targets -- -D warnings && rtk cargo fmt --check`
Expected: 4 yeni test PASS; mevcut testlerin hepsi PASS (Trash yolu değişmedi); clippy ve fmt temiz.

- [ ] **Step 8: Commit**

```bash
/usr/bin/git add src/cleanup.rs src/main.rs src/persistence.rs src/tauri_commands tests
/usr/bin/git commit -m "feat(cleanup): route every clean command through the chosen disposal mode

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 5: Çöp'ü boşaltma (`empty_trash`)

**Files:**
- Modify: `src/tauri_commands/system.rs:82-84` (`trash_size_at`'tan sonra), `:172-176` (`get_trash_size`'tan sonra)
- Modify: `src/main.rs` (`generate_handler!`: `get_trash_size` satırından sonra)
- Test: `tests/disposal_commands.rs` (ekleme)

- [ ] **Step 1: Başarısız testi yaz**

`tests/disposal_commands.rs` — importları tamamlayın:

```rust
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
};

use model::DisposalMode;
use tauri_commands::{
    disk_map as disk_cmd, folders as folders_cmd, quick as quick_cmd, system as system_cmd,
};
```

Dosya sonuna:

```rust
#[test]
fn empty_trash_removes_contents_and_keeps_folder() {
    let (_guard, home) = home();
    write(&home.join(".Trash/a.bin"), &[1u8; 10]);
    write(&home.join(".Trash/folder/b.bin"), &[1u8; 5]);
    write(&home.join("outside/keep.txt"), b"keep");
    std::os::unix::fs::symlink(home.join("outside"), home.join(".Trash/link")).unwrap();

    let report = system_cmd::empty_trash_at(&home, false).unwrap();

    assert_eq!(report.removed_count, 3, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 15);
    assert!(home.join(".Trash").is_dir(), ".Trash klasörü kalmalı");
    assert_eq!(fs::read_dir(home.join(".Trash")).unwrap().count(), 0);
    assert_eq!(fs::read(home.join("outside/keep.txt")).unwrap(), b"keep");
}

#[test]
fn empty_trash_without_full_disk_access_changes_nothing() {
    if unsafe { libc::geteuid() } == 0 {
        return; // root izin bitlerini aşar
    }
    let (_guard, home) = home();
    write(&home.join(".Trash/a.bin"), b"x");
    fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o300)).unwrap();

    let error = system_cmd::empty_trash_at(&home, false).unwrap_err();

    fs::set_permissions(home.join(".Trash"), fs::Permissions::from_mode(0o755)).unwrap();
    assert!(error.to_string().contains("Tam Disk Erişimi"), "{error}");
    assert!(home.join(".Trash/a.bin").exists());
}
```

(`0o300` = yaz+geç, okuma yok: Tam Disk Erişimi olmayan TCC davranışının mevcut taklidi, bkz. `tests/trash_permission.rs`.)

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test disposal_commands empty_trash`
Expected: FAIL — `cannot find function empty_trash_at in module system_cmd`.

- [ ] **Step 3: En küçük uygulama**

`src/tauri_commands/system.rs`, `trash_size_at`'tan sonra:

```rust
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EmptyTrashDto {
    pub removed_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
}

/// `~/.Trash` içindeki her girdiyi siler; klasörün kendisi kalır. İçeriği
/// okumak Tam Disk Erişimi ister: kapı boyut ölçümüyle aynı `open_trash`.
/// İstatistiğe yazılmaz (öğeler Çöp'e taşınırken zaten sayıldı).
pub(crate) fn empty_trash_at(home: &Path, secure: bool) -> std::io::Result<EmptyTrashDto> {
    let home_dir = scanner::open_verified_home(home)?;
    let (trash, before) = scanner::trash_probe::open_trash(&home_dir)?;
    let device = cap_std::fs::MetadataExt::dev(&before);
    let names = trash
        .entries()?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<std::io::Result<Vec<_>>>()?;
    let mut dto = EmptyTrashDto::default();
    for name in names {
        match crate::eraser::erase_entry(&trash, &name, device, secure) {
            Ok(bytes) => {
                dto.removed_count += 1;
                dto.freed_bytes = dto.freed_bytes.saturating_add(bytes);
            }
            Err(error) => dto
                .issues
                .push(format!("{}: {error}", name.to_string_lossy())),
        }
    }
    Ok(dto)
}
```

`get_trash_size`'tan sonra:

```rust
/// Çöp'ü boşalt: `secure` yalnız güvenli silme seçildiğinde true.
#[tauri::command(async)]
pub fn empty_trash(secure: bool) -> Result<EmptyTrashDto, String> {
    let home = super::get_verified_home()?;
    empty_trash_at(&home, secure).map_err(|error| error.to_string())
}
```

`src/main.rs` `generate_handler!`:

```rust
            tauri_commands::system::get_trash_size,
            tauri_commands::system::empty_trash,
```

Harici disk `.Trashes` satırları burada değil, Görev 8'deki yardımcı satırlarıyla boşaltılır (spec §4.3).

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test disposal_commands && rtk cargo clippy --all-targets -- -D warnings`
Expected: 6 test PASS; clippy temiz.

- [ ] **Step 5: Commit**

```bash
/usr/bin/git add src/tauri_commands/system.rs src/main.rs tests/disposal_commands.rs
/usr/bin/git commit -m "feat(trash): add empty_trash behind the Full Disk Access gate

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 6: Yardımcı protokolü — saf katman (`src/helper_protocol.rs`)

Ayrıştırma, doğrulama, yürütme ve tek bağlantılık sunucu döngüsü; platform parçaları iki trait arkasında: `PeerVerifier` (gönderen kimliği) ve `RootOpener` (sabit kökü açma). Testler ikisinin de sahte uygulamasını kullanır.

**Files:**
- Create: `src/helper_protocol.rs`
- Modify: `src/main.rs` (`mod eraser;` satırından sonra)
- Test: `tests/helper_protocol.rs` (yeni)

- [ ] **Step 1: Başarısız testi yaz**

`tests/helper_protocol.rs`:

```rust
//! Yardımcı protokolü: saf ayrıştırma/doğrulama ve sahte kök + sahte gönderen
//! ile yürütme. Root yetkisi ve gerçek sistem klasörü kullanılmaz.
#![allow(dead_code)]

#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;

use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    os::unix::{fs::MetadataExt as _, net::UnixStream},
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};
use helper_protocol::{
    APP_EXECUTABLE, APP_IDENTIFIER, EraseMode, HelperRoot, Peer, PeerVerifier, Request, Response,
    RootOpener,
};

/// Sabit kökleri geçici klasörlere eşleyen sahte açıcı.
struct FakeRoots(PathBuf);

impl RootOpener for FakeRoots {
    fn open(&self, root: &HelperRoot, uid: u32) -> io::Result<Dir> {
        let path = match root {
            HelperRoot::SystemCaches => self.0.join("caches"),
            HelperRoot::SystemLogs => self.0.join("logs"),
            HelperRoot::ExternalTrash(volume) => {
                self.0.join("volumes").join(volume).join(uid.to_string())
            }
        };
        Dir::open_ambient_dir(path, ambient_authority())
    }
}

struct FakeVerifier(Peer);

impl PeerVerifier for FakeVerifier {
    fn identify(&self, _stream: &UnixStream) -> io::Result<Peer> {
        Ok(self.0.clone())
    }
}

fn maccare_peer() -> Peer {
    Peer {
        uid: 501,
        path: PathBuf::from(APP_EXECUTABLE),
        identifier: Some(APP_IDENTIFIER.to_owned()),
        signature_valid: true,
    }
}

fn fake_roots() -> (tempfile::TempDir, PathBuf, FakeRoots) {
    let guard = tempfile::tempdir().unwrap();
    let base = guard.path().canonicalize().unwrap();
    for dir in ["caches", "logs", "volumes/Disk/501"] {
        fs::create_dir_all(base.join(dir)).unwrap();
    }
    (guard, base.clone(), FakeRoots(base))
}

fn erase_request(rel: &str, path: &Path) -> Request {
    let meta = fs::symlink_metadata(path).unwrap();
    Request::Erase {
        root: HelperRoot::SystemCaches,
        rel: rel.to_owned(),
        dev: meta.dev(),
        ino: meta.ino(),
        mode: EraseMode::Delete,
    }
}

#[test]
fn parses_documented_requests() {
    assert_eq!(
        helper_protocol::parse_request(r#"{"op":"size","root":"SystemLogs"}"#),
        Ok(Request::Size {
            root: HelperRoot::SystemLogs
        })
    );
    assert_eq!(
        helper_protocol::parse_request(
            r#"{"op":"erase","root":"SystemCaches","rel":"com.example/Cache.db","dev":1,"ino":2,"mode":"Delete"}"#
        ),
        Ok(Request::Erase {
            root: HelperRoot::SystemCaches,
            rel: "com.example/Cache.db".to_owned(),
            dev: 1,
            ino: 2,
            mode: EraseMode::Delete,
        })
    );
    assert_eq!(
        helper_protocol::parse_request("{\"op\":\"ping\"}\n"),
        Ok(Request::Ping)
    );
}

#[test]
fn rejects_unlisted_roots_paths_and_modes() {
    let erase = |root: &str, rel: &str, mode: &str| {
        format!(r#"{{"op":"erase","root":{root},"rel":"{rel}","dev":1,"ino":2,"mode":"{mode}"}}"#)
    };
    for line in [
        r#"{"op":"size","root":"System"}"#.to_owned(),
        r#"{"op":"size","root":{"ExternalTrash":".."}}"#.to_owned(),
        r#"{"op":"size","root":{"ExternalTrash":"a/b"}}"#.to_owned(),
        r#"{"op":"shell","cmd":"rm"}"#.to_owned(),
        erase("\"SystemCaches\"", "../etc/passwd", "Delete"),
        erase("\"SystemCaches\"", "/System/Library", "Delete"),
        erase("\"SystemCaches\"", "a//b", "Delete"),
        erase("\"SystemCaches\"", "a/./b", "Delete"),
        erase("\"SystemCaches\"", "a\\u0000b", "Delete"),
        erase("\"SystemCaches\"", "", "Delete"),
        erase("\"SystemCaches\"", "com.apple.iconservices", "Delete"),
        erase("\"SystemCaches\"", "x", "Trash"),
        format!(
            r#"{{"op":"size","root":"SystemLogs","pad":"{}"}}"#,
            "x".repeat(9000)
        ),
    ] {
        assert!(
            helper_protocol::parse_request(&line).is_err(),
            "kabul edilmemeli: {line}"
        );
    }
    // Harici Çöp'te kullanıcının kendi com.apple.* dosyası olabilir.
    assert!(
        helper_protocol::parse_request(&erase(
            r#"{"ExternalTrash":"Disk"}"#,
            "com.apple.note",
            "Delete"
        ))
        .is_ok()
    );
}

#[test]
fn root_paths_are_fixed_and_use_sender_uid() {
    assert_eq!(
        helper_protocol::root_path(&HelperRoot::SystemCaches, 501),
        Path::new("/Library/Caches")
    );
    assert_eq!(
        helper_protocol::root_path(&HelperRoot::SystemLogs, 501),
        Path::new("/Library/Logs")
    );
    assert_eq!(
        helper_protocol::root_path(&HelperRoot::ExternalTrash("Disk".to_owned()), 501),
        Path::new("/Volumes/Disk/.Trashes/501")
    );
}

#[test]
fn authorize_accepts_only_signed_maccare_at_fixed_path() {
    assert_eq!(helper_protocol::authorize(&maccare_peer()), Ok(()));
    let mut other_path = maccare_peer();
    other_path.path = PathBuf::from("/tmp/maccare");
    let mut other_identifier = maccare_peer();
    other_identifier.identifier = Some("com.evil.app".to_owned());
    let mut unsigned = maccare_peer();
    unsigned.identifier = None;
    let mut invalid = maccare_peer();
    invalid.signature_valid = false;
    for peer in [other_path, other_identifier, unsigned, invalid] {
        assert!(helper_protocol::authorize(&peer).is_err(), "{peer:?}");
    }
}

#[test]
fn erase_checks_identity_and_refuses_symlinks() {
    let (_guard, base, roots) = fake_roots();
    fs::create_dir_all(base.join("caches/com.example")).unwrap();
    fs::write(base.join("caches/com.example/Cache.db"), b"12345").unwrap();
    fs::write(base.join("outside.txt"), b"keep").unwrap();
    std::os::unix::fs::symlink(base.join("outside.txt"), base.join("caches/link")).unwrap();

    let good = erase_request(
        "com.example/Cache.db",
        &base.join("caches/com.example/Cache.db"),
    );
    let Request::Erase {
        root,
        rel,
        dev,
        ino,
        mode,
    } = good.clone()
    else {
        unreachable!()
    };
    let mismatched = Request::Erase {
        root,
        rel,
        dev,
        ino: ino + 1,
        mode,
    };
    let mismatch = helper_protocol::handle(&mismatched, 501, &roots);
    assert!(!mismatch.ok);
    assert!(base.join("caches/com.example/Cache.db").exists());

    let link = helper_protocol::handle(
        &erase_request("link", &base.join("caches/link")),
        501,
        &roots,
    );
    assert!(!link.ok, "sembolik bağlantı reddedilmeli");
    assert_eq!(fs::read(base.join("outside.txt")).unwrap(), b"keep");

    let done = helper_protocol::handle(&good, 501, &roots);
    assert_eq!(done.freed, Some(5), "{done:?}");
    assert!(!base.join("caches/com.example/Cache.db").exists());
}

#[test]
fn size_sums_regular_files_of_one_root() {
    let (_guard, base, roots) = fake_roots();
    fs::create_dir_all(base.join("logs/a")).unwrap();
    fs::write(base.join("logs/a/x.log"), b"123").unwrap();
    fs::write(base.join("logs/y.log"), b"45").unwrap();
    std::os::unix::fs::symlink(base.join("logs/y.log"), base.join("logs/z.log")).unwrap();

    let response = helper_protocol::handle(
        &Request::Size {
            root: HelperRoot::SystemLogs,
        },
        501,
        &roots,
    );

    assert_eq!(response.bytes, Some(5), "{response:?}");
}

fn round_trip(verifier: FakeVerifier, roots: FakeRoots, line: &str) -> Response {
    let (client, server) = UnixStream::pair().unwrap();
    let worker =
        std::thread::spawn(move || helper_protocol::serve_connection(&server, &verifier, &roots));
    (&client).write_all(line.as_bytes()).unwrap();
    let mut reply = String::new();
    BufReader::new(&client).read_line(&mut reply).unwrap();
    worker.join().unwrap().unwrap();
    serde_json::from_str(&reply).unwrap()
}

#[test]
fn connection_from_unknown_sender_is_refused_before_reading() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/a.bin"), b"x").unwrap();
    let mut stranger = maccare_peer();
    stranger.path = PathBuf::from("/Users/x/evil");
    let request =
        serde_json::to_string(&erase_request("a.bin", &base.join("caches/a.bin"))).unwrap();

    let response = round_trip(FakeVerifier(stranger), roots, &format!("{request}\n"));

    assert!(!response.ok);
    assert!(response.reason.unwrap().contains("yönetici izni geçersiz"));
    assert!(base.join("caches/a.bin").exists());
}

#[test]
fn connection_from_maccare_erases_and_pings() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/a.bin"), b"xyz").unwrap();
    let request =
        serde_json::to_string(&erase_request("a.bin", &base.join("caches/a.bin"))).unwrap();

    let response = round_trip(FakeVerifier(maccare_peer()), roots, &format!("{request}\n"));
    assert_eq!(response.freed, Some(3), "{response:?}");
    assert!(!base.join("caches/a.bin").exists());

    let (_guard2, _base2, roots2) = fake_roots();
    let ping = round_trip(FakeVerifier(maccare_peer()), roots2, "{\"op\":\"ping\"}\n");
    assert!(ping.ok);
    assert_eq!(ping.version.as_deref(), Some(env!("CARGO_PKG_VERSION")));
}
```

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test helper_protocol`
Expected: FAIL — `couldn't read src/helper_protocol.rs`.

- [ ] **Step 3: En küçük uygulama**

`src/helper_protocol.rs`:

```rust
//! Yetkili yardımcı protokolü: bir JSON istek satırı → bir JSON yanıt satırı.
//! Ayrıştırma, doğrulama ve yürütme burada; soket ve imza denetimi gibi
//! platform parçaları `PeerVerifier`/`RootOpener` arkasındadır, böylece
//! testler root yetkisi olmadan sahte uygulamalarla çalışır. Yalnız std,
//! cap-std, libc, serde, serde_json ve `crate::eraser` kullanır (yardımcı
//! ikilisi aynı dosyayı `#[path]` ile derler).

use std::{
    ffi::{OsStr, OsString},
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::{Component, Path, PathBuf},
};

use cap_std::{
    ambient_authority,
    fs::{Dir, MetadataExt},
};
use serde::{Deserialize, Serialize};

pub const SOCKET_PATH: &str = "/var/run/com.maccare.helper.sock";
pub const APP_EXECUTABLE: &str = "/Applications/MacCare.app/Contents/MacOS/maccare";
pub const APP_IDENTIFIER: &str = "com.maccare.desktop";
pub const MAX_LINE: u64 = 8 * 1024;

/// Yardımcının dokunabileceği sabit kökler; başka kök ayrıştırılamaz.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum HelperRoot {
    /// `/Library/Caches`
    SystemCaches,
    /// `/Library/Logs`
    SystemLogs,
    /// `/Volumes/<ad>/.Trashes/<gönderen uid>`
    ExternalTrash(String),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum EraseMode {
    Delete,
    SecureDelete,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub enum Request {
    Ping,
    Size {
        root: HelperRoot,
    },
    Erase {
        root: HelperRoot,
        rel: String,
        dev: u64,
        ino: u64,
        mode: EraseMode,
    },
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Response {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Response {
    pub fn fail(reason: impl Into<String>) -> Self {
        Self {
            reason: Some(reason.into()),
            ..Self::default()
        }
    }
}

/// Bağlanan sürecin denetim jetonundan çıkarılan kimliği.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Peer {
    pub uid: u32,
    pub path: PathBuf,
    pub identifier: Option<String>,
    pub signature_valid: bool,
}

pub trait PeerVerifier {
    fn identify(&self, stream: &UnixStream) -> io::Result<Peer>;
}

pub trait RootOpener {
    fn open(&self, root: &HelperRoot, uid: u32) -> io::Result<Dir>;
}

/// Sabit kökün mutlak yolu; `uid` gönderenin denetim jetonundan gelir.
pub fn root_path(root: &HelperRoot, uid: u32) -> PathBuf {
    match root {
        HelperRoot::SystemCaches => PathBuf::from("/Library/Caches"),
        HelperRoot::SystemLogs => PathBuf::from("/Library/Logs"),
        HelperRoot::ExternalTrash(volume) => Path::new("/Volumes")
            .join(volume)
            .join(".Trashes")
            .join(uid.to_string()),
    }
}

/// Gönderen yalnız /Applications'daki MacCare ise ve imzası geçerliyse kabul.
pub fn authorize(peer: &Peer) -> Result<(), String> {
    if !peer.signature_valid {
        return Err("kod imzası geçersiz".to_owned());
    }
    if peer.path != Path::new(APP_EXECUTABLE) {
        return Err(format!("beklenmeyen istemci: {}", peer.path.display()));
    }
    if peer.identifier.as_deref() != Some(APP_IDENTIFIER) {
        return Err("beklenmeyen imza kimliği".to_owned());
    }
    Ok(())
}

/// Tek istek satırını ayrıştırır ve doğrular.
pub fn parse_request(line: &str) -> Result<Request, String> {
    if line.len() as u64 > MAX_LINE {
        return Err("istek çok uzun".to_owned());
    }
    let request: Request = serde_json::from_str(line.trim_end())
        .map_err(|error| format!("geçersiz istek: {error}"))?;
    match &request {
        Request::Ping => {}
        Request::Size { root } => validate_root(root)?,
        Request::Erase { root, rel, .. } => {
            validate_root(root)?;
            let rel = validate_rel(rel)?;
            let first = rel.components().next().map(|part| part.as_os_str());
            if matches!(root, HelperRoot::SystemCaches | HelperRoot::SystemLogs)
                && first.is_some_and(|name| name.to_string_lossy().starts_with("com.apple."))
            {
                return Err("macOS bileşenlerine dokunulmaz".to_owned());
            }
        }
    }
    Ok(request)
}

fn validate_root(root: &HelperRoot) -> Result<(), String> {
    if let HelperRoot::ExternalTrash(volume) = root
        && (volume.is_empty()
            || volume.contains('\0')
            || volume.contains('/')
            || volume == "."
            || volume == "..")
    {
        return Err("geçersiz birim adı".to_owned());
    }
    Ok(())
}

/// Köke göreli yol: mutlak yol, `..`, `.`, boş bileşen ve NUL reddedilir.
pub fn validate_rel(rel: &str) -> Result<PathBuf, String> {
    if rel.is_empty()
        || rel.contains('\0')
        || rel.starts_with('/')
        || rel
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err("geçersiz göreli yol".to_owned());
    }
    let path = PathBuf::from(rel);
    if !path
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err("geçersiz göreli yol".to_owned());
    }
    Ok(path)
}

/// Doğrulanmış isteği yürütür.
pub fn handle(request: &Request, uid: u32, roots: &impl RootOpener) -> Response {
    match request {
        Request::Ping => Response {
            ok: true,
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            ..Response::default()
        },
        Request::Size { root } => match roots.open(root, uid).and_then(|dir| {
            let device = dir.metadata(".")?.dev();
            tree_bytes(&dir, device)
        }) {
            Ok(bytes) => Response {
                ok: true,
                bytes: Some(bytes),
                ..Response::default()
            },
            Err(error) => Response::fail(error.to_string()),
        },
        Request::Erase {
            root,
            rel,
            dev,
            ino,
            mode,
        } => match erase_item(root, rel, (*dev, *ino), *mode, uid, roots) {
            Ok(freed) => Response {
                ok: true,
                freed: Some(freed),
                ..Response::default()
            },
            Err(error) => Response::fail(error.to_string()),
        },
    }
}

fn erase_item(
    root: &HelperRoot,
    rel: &str,
    (dev, ino): (u64, u64),
    mode: EraseMode,
    uid: u32,
    roots: &impl RootOpener,
) -> io::Result<u64> {
    let rel =
        validate_rel(rel).map_err(|reason| io::Error::new(io::ErrorKind::InvalidInput, reason))?;
    let dir = roots.open(root, uid)?;
    let (parent, name) = open_parent(&dir, &rel)?;
    crate::eraser::erase(
        &parent,
        &name,
        dev,
        mode == EraseMode::SecureDelete,
        |parent, leaf| {
            let meta = parent.symlink_metadata(leaf)?;
            if meta.file_type().is_symlink() || meta.dev() != dev || meta.ino() != ino {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "öğe taramadan sonra değişti",
                ));
            }
            Ok(())
        },
    )
}

/// Ara klasörleri sembolik bağlantı izlemeden, dev/ino doğrulayarak açar.
fn open_parent(root: &Dir, rel: &Path) -> io::Result<(Dir, OsString)> {
    let device = root.metadata(".")?.dev();
    let parts = rel.components().collect::<Vec<_>>();
    let mut current = root.try_clone()?;
    for part in &parts[..parts.len() - 1] {
        current = open_child(&current, part.as_os_str())?;
        if current.metadata(".")?.dev() != device {
            return Err(invalid("ara klasör başka bir diskte"));
        }
    }
    let leaf = parts
        .last()
        .ok_or_else(|| invalid("boş yol"))?
        .as_os_str()
        .to_os_string();
    Ok((current, leaf))
}

/// Kök altındaki normal dosyaların toplamı; bağlantı izlenmez, disk geçilmez.
fn tree_bytes(dir: &Dir, device: u64) -> io::Result<u64> {
    let mut total = 0u64;
    for entry in dir.entries()? {
        let name = entry?.file_name();
        let meta = dir.symlink_metadata(&name)?;
        if meta.file_type().is_symlink() || meta.dev() != device {
            continue;
        }
        if meta.is_dir() {
            total = total.saturating_add(tree_bytes(&dir.open_dir(&name)?, device)?);
        } else if meta.is_file() {
            total = total.saturating_add(meta.len());
        }
    }
    Ok(total)
}

/// Bir bağlantıya hizmet eder: önce gönderen, sonra tek istek, tek yanıt.
pub fn serve_connection(
    stream: &UnixStream,
    verifier: &impl PeerVerifier,
    roots: &impl RootOpener,
) -> io::Result<()> {
    let peer = verifier
        .identify(stream)
        .map_err(|error| error.to_string())
        .and_then(|peer| authorize(&peer).map(|()| peer));
    let response = match peer {
        Err(reason) => Response::fail(format!("yönetici izni geçersiz: {reason}")),
        Ok(peer) => {
            let mut line = String::new();
            BufReader::new(Read::take(stream, MAX_LINE)).read_line(&mut line)?;
            match parse_request(&line) {
                Ok(request) => handle(&request, peer.uid, roots),
                Err(reason) => Response::fail(reason),
            }
        }
    };
    let mut out = serde_json::to_string(&response).map_err(io::Error::other)?;
    out.push('\n');
    let mut writer = stream;
    writer.write_all(out.as_bytes())
}

/// Gerçek kökler: `/`'dan bileşen bileşen, bağlantı izlemeden açılır. Harici
/// birim ancak `/Volumes`'tan farklı bir diskse (bağlama noktası) kabul edilir.
pub struct SystemRoots;

impl RootOpener for SystemRoots {
    fn open(&self, root: &HelperRoot, uid: u32) -> io::Result<Dir> {
        validate_root(root)
            .map_err(|reason| io::Error::new(io::ErrorKind::InvalidInput, reason))?;
        let path = root_path(root, uid);
        let mut current = Dir::open_ambient_dir("/", ambient_authority())?;
        let mut devices = Vec::new();
        for component in path.components().skip(1) {
            current = open_child(&current, component.as_os_str())?;
            devices.push(current.metadata(".")?.dev());
        }
        // `/Volumes/<ad>` bir bağlama noktası olmalı: `/Volumes`'tan farklı disk.
        if matches!(root, HelperRoot::ExternalTrash(_)) && devices[0] == devices[1] {
            return Err(invalid("birim bir bağlama noktası değil"));
        }
        Ok(current)
    }
}

/// Tek alt klasörü açar: sembolik bağlantı reddi, açılış öncesi/sonrası dev/ino eşliği.
fn open_child(parent: &Dir, name: &OsStr) -> io::Result<Dir> {
    let before = parent.symlink_metadata(name)?;
    if before.file_type().is_symlink() || !before.is_dir() {
        return Err(invalid("yol gerçek bir klasör değil"));
    }
    let opened = parent.open_dir(name)?;
    let after = opened.metadata(".")?;
    if after.dev() != before.dev() || after.ino() != before.ino() {
        return Err(invalid("klasör açılırken değişti"));
    }
    Ok(opened)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
```

`/System` hiçbir kökün altında değildir; `"/System/Library"` mutlak yol olarak, `"System"` kök adı olarak reddedilir (test `rejects_unlisted_roots_paths_and_modes`).

`src/main.rs`, `mod eraser;` satırından sonra:

```rust
// Sunucu tarafı (SystemRoots, serve_connection) yalnız yardımcı ikilisinde kullanılır.
#[allow(dead_code)]
mod helper_protocol;
```

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test helper_protocol && rtk cargo clippy --all-targets -- -D warnings`
Expected: 8 test PASS; clippy temiz.

- [ ] **Step 5: Commit**

```bash
/usr/bin/git add src/helper_protocol.rs src/main.rs tests/helper_protocol.rs
/usr/bin/git commit -m "feat(helper): add pure privileged-helper protocol with fixed roots

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 7: Yardımcı ikilisi (`src/bin/maccare-helper.rs`) ve paketleme

Karar P8 (ayrı crate değil ikinci ikili), P9 (launchd soketi), P10 (gönderen doğrulaması + nonce el sıkışması). Spike K6-A seçildi (plan sonu "Spike sonucu"). Aşağıdaki kod ilk sürümdür; inceleme düzeltmeleri bu görevin sonundaki "İnceleme düzeltmesi" maddesindedir.

**Files:**
- Create: `src/bin/maccare-helper.rs`
- Create: `macos/com.maccare.helper.plist`
- Modify: `Cargo.toml:4` (`default-run`), `:28` (`core-foundation-sys`)
- Modify: `tauri.conf.json:6-8` (`build.beforeBundleCommand`), `:18-20` (`bundle.macOS.files`)
- Test: `src/bin/maccare-helper.rs` içindeki `#[cfg(test)] mod tests`

- [ ] **Step 1: Başarısız testi yaz**

`Cargo.toml` — `[package]` altına ve `[dependencies]` sonuna:

```toml
# src/bin/maccare-helper.rs ikinci ikilidir; `cargo run` uygulamayı başlatır.
default-run = "maccare"
```

```toml
# Yetkili yardımcı: denetim jetonundan imza doğrulama (Security.framework FFI)
# için CF türleri; Cargo.lock'ta zaten var (tauri bağımlılığı).
core-foundation-sys = "=0.8.7"
```

`src/bin/maccare-helper.rs` (iskelet + test):

```rust
#[path = "../eraser.rs"]
mod eraser;
#[allow(dead_code)]
#[path = "../helper_protocol.rs"]
mod helper_protocol;

use std::{io, os::unix::net::UnixStream};

use helper_protocol::{Peer, PeerVerifier};

struct SecPeerVerifier;

impl PeerVerifier for SecPeerVerifier {
    fn identify(&self, _stream: &UnixStream) -> io::Result<Peer> {
        Err(io::Error::other("henüz yok"))
    }
}

fn main() {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Soket çiftinde karşı taraf bu test sürecidir: jeton → SecCode yolu
    /// root gerektirmeden çalışır ve kendi yürütülebilirimizi göstermelidir.
    #[test]
    fn identifies_own_process_through_audit_token() {
        let (client, server) = UnixStream::pair().unwrap();
        let peer = SecPeerVerifier.identify(&server).unwrap();
        drop(client);
        // SAFETY: salt okunur çağrı.
        assert_eq!(peer.uid, unsafe { libc::geteuid() });
        assert_eq!(
            peer.path,
            std::env::current_exe().unwrap().canonicalize().unwrap()
        );
        assert!(
            helper_protocol::authorize(&peer).is_err(),
            "test ikilisi MacCare değildir"
        );
    }
}
```

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --bin maccare-helper`
Expected: FAIL — `called Result::unwrap() on an Err value: … "henüz yok"`.

- [ ] **Step 3: Uygulama**

`src/bin/maccare-helper.rs` dosyasının tamamı:

```rust
//! MacCare yetkili yardımcısı (root LaunchDaemon). launchd soketi açar ve
//! bağlantı geldiğinde başlatır; yardımcı her bağlantıda gönderenin denetim
//! jetonundan kod imzasını doğrular, yalnız sabit köklerde tek öğe siler ya
//! da kök boyutu döner. Tarama, listeleme ve kabuk çalıştırma yoktur.

#[path = "../eraser.rs"]
mod eraser;
// İstemci tarafı sabitleri (SOCKET_PATH) yalnız uygulamada kullanılır.
#[allow(dead_code)]
#[path = "../helper_protocol.rs"]
mod helper_protocol;

use std::{
    ffi::{CStr, c_char, c_int, c_void},
    io,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::net::{UnixListener, UnixStream},
    },
    path::PathBuf,
    time::Duration,
};

use core_foundation_sys::{
    base::{CFIndex, CFRelease, CFTypeRef, kCFAllocatorDefault},
    data::CFDataCreate,
    dictionary::{
        CFDictionaryCreate, CFDictionaryGetValue, CFDictionaryRef, kCFTypeDictionaryKeyCallBacks,
        kCFTypeDictionaryValueCallBacks,
    },
    string::{CFStringGetCString, CFStringRef, kCFStringEncodingUTF8},
    url::{CFURLGetFileSystemRepresentation, CFURLRef},
};
use helper_protocol::{Peer, PeerVerifier, SystemRoots};

/// Bağlantı yoksa bu süre sonunda çıkılır; launchd sonraki bağlantıda yeniden başlatır.
const IDLE_EXIT: Duration = Duration::from_secs(30);

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AuditToken {
    val: [u32; 8],
}

unsafe extern "C" {
    fn launch_activate_socket(name: *const c_char, fds: *mut *mut c_int, cnt: *mut usize) -> c_int;
}

#[link(name = "bsm")]
unsafe extern "C" {
    fn audit_token_to_euid(token: AuditToken) -> u32;
}

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecGuestAttributeAudit: CFStringRef;
    static kSecCodeInfoIdentifier: CFStringRef;
    fn SecCodeCopyGuestWithAttributes(
        host: *const c_void,
        attributes: CFDictionaryRef,
        flags: u32,
        guest: *mut *const c_void,
    ) -> i32;
    fn SecCodeCheckValidity(code: *const c_void, flags: u32, requirement: *const c_void) -> i32;
    fn SecCodeCopyStaticCode(
        code: *const c_void,
        flags: u32,
        static_code: *mut *const c_void,
    ) -> i32;
    fn SecCodeCopyPath(static_code: *const c_void, flags: u32, path: *mut CFURLRef) -> i32;
    fn SecCodeCopySigningInformation(
        static_code: *const c_void,
        flags: u32,
        information: *mut CFDictionaryRef,
    ) -> i32;
}

/// CF nesnesini kapsam sonunda bırakır.
struct Owned(CFTypeRef);

impl Drop for Owned {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: yalnız Create/Copy ile alınmış (+1) nesneler sarılır.
            unsafe { CFRelease(self.0) }
        }
    }
}

fn status(code: i32, what: &str) -> io::Result<()> {
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::other(format!(
            "{what} başarısız (OSStatus {code})"
        )))
    }
}

/// `LOCAL_PEERTOKEN` denetim jetonu → SecCode: PID yeniden kullanımına karşı
/// jeton, PID sürümünü de taşır.
struct SecPeerVerifier;

impl PeerVerifier for SecPeerVerifier {
    fn identify(&self, stream: &UnixStream) -> io::Result<Peer> {
        let mut token = AuditToken::default();
        let mut length = size_of::<AuditToken>() as libc::socklen_t;
        // SAFETY: canlı soket, doğru boyutlu çıktı tamponu.
        let result = unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_LOCAL,
                libc::LOCAL_PEERTOKEN,
                (&raw mut token).cast(),
                &mut length,
            )
        };
        if result != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: jeton getsockopt ile dolduruldu.
        let uid = unsafe { audit_token_to_euid(token) };
        // SAFETY: CF çağrıları; her +1 nesne `Owned` ile bırakılır.
        unsafe {
            let data = Owned(
                CFDataCreate(
                    kCFAllocatorDefault,
                    (&raw const token).cast(),
                    size_of::<AuditToken>() as CFIndex,
                )
                .cast(),
            );
            let keys = [kSecGuestAttributeAudit.cast::<c_void>()];
            let values = [data.0];
            let attributes = Owned(
                CFDictionaryCreate(
                    kCFAllocatorDefault,
                    keys.as_ptr(),
                    values.as_ptr(),
                    1,
                    &kCFTypeDictionaryKeyCallBacks,
                    &kCFTypeDictionaryValueCallBacks,
                )
                .cast(),
            );
            let mut code = std::ptr::null();
            status(
                SecCodeCopyGuestWithAttributes(std::ptr::null(), attributes.0.cast(), 0, &mut code),
                "SecCodeCopyGuestWithAttributes",
            )?;
            let code = Owned(code.cast());
            let signature_valid = SecCodeCheckValidity(code.0.cast(), 0, std::ptr::null()) == 0;
            let mut static_code = std::ptr::null();
            status(
                SecCodeCopyStaticCode(code.0.cast(), 0, &mut static_code),
                "SecCodeCopyStaticCode",
            )?;
            let static_code = Owned(static_code.cast());
            let mut url = std::ptr::null();
            status(
                SecCodeCopyPath(static_code.0.cast(), 0, &mut url),
                "SecCodeCopyPath",
            )?;
            let url = Owned(url.cast());
            let mut buffer = [0u8; 4096];
            if CFURLGetFileSystemRepresentation(
                url.0.cast(),
                1,
                buffer.as_mut_ptr(),
                buffer.len() as CFIndex,
            ) == 0
            {
                return Err(io::Error::other("istemci yolu okunamadı"));
            }
            let path = PathBuf::from(
                CStr::from_ptr(buffer.as_ptr().cast())
                    .to_string_lossy()
                    .into_owned(),
            );
            let mut info = std::ptr::null();
            status(
                SecCodeCopySigningInformation(static_code.0.cast(), 0, &mut info),
                "SecCodeCopySigningInformation",
            )?;
            let info = Owned(info.cast());
            let value = CFDictionaryGetValue(info.0.cast(), kSecCodeInfoIdentifier.cast());
            let identifier = if value.is_null() {
                None
            } else {
                let mut text = [0 as c_char; 256];
                (CFStringGetCString(
                    value.cast(),
                    text.as_mut_ptr(),
                    text.len() as CFIndex,
                    kCFStringEncodingUTF8,
                ) != 0)
                    .then(|| CStr::from_ptr(text.as_ptr()).to_string_lossy().into_owned())
            };
            Ok(Peer {
                uid,
                path,
                identifier,
                signature_valid,
            })
        }
    }
}

/// launchd'nin plist `Sockets` → `Listener` için açtığı dinleyici.
fn activated_listener() -> io::Result<UnixListener> {
    let mut fds: *mut c_int = std::ptr::null_mut();
    let mut count = 0usize;
    // SAFETY: sabit NUL sonlu ad; launchd diziyi malloc ile ayırır, burada bırakılır.
    let result = unsafe { launch_activate_socket(c"Listener".as_ptr(), &mut fds, &mut count) };
    if result != 0 {
        return Err(io::Error::from_raw_os_error(result));
    }
    // SAFETY: başarıda `fds` `count` öğelik geçerli bir dizidir.
    let first = unsafe {
        let first = (count > 0).then(|| *fds);
        libc::free(fds.cast());
        first
    };
    let fd = first.ok_or_else(|| io::Error::other("launchd soket vermedi"))?;
    // SAFETY: tanımlayıcının sahibi artık bu süreçtir.
    Ok(unsafe { UnixListener::from_raw_fd(fd) })
}

/// `IDLE_EXIT` içinde bağlantı gelirse true.
fn wait_readable(listener: &UnixListener) -> bool {
    let mut poll = libc::pollfd {
        fd: listener.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: tek öğelik geçerli pollfd dizisi.
    unsafe { libc::poll(&mut poll, 1, IDLE_EXIT.as_millis() as c_int) > 0 }
}

fn main() {
    let listener = match activated_listener() {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("maccare-helper: soket alınamadı: {error}");
            std::process::exit(1);
        }
    };
    while wait_readable(&listener) {
        let Ok((stream, _)) = listener.accept() else {
            continue;
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
        if let Err(error) =
            helper_protocol::serve_connection(&stream, &SecPeerVerifier, &SystemRoots)
        {
            eprintln!("maccare-helper: bağlantı hatası: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Soket çiftinde karşı taraf bu test sürecidir: jeton → SecCode yolu
    /// root gerektirmeden çalışır ve kendi yürütülebilirimizi göstermelidir.
    #[test]
    fn identifies_own_process_through_audit_token() {
        let (client, server) = UnixStream::pair().unwrap();
        let peer = SecPeerVerifier.identify(&server).unwrap();
        drop(client);
        // SAFETY: salt okunur çağrı.
        assert_eq!(peer.uid, unsafe { libc::geteuid() });
        assert_eq!(
            peer.path,
            std::env::current_exe().unwrap().canonicalize().unwrap()
        );
        assert!(
            helper_protocol::authorize(&peer).is_err(),
            "test ikilisi MacCare değildir"
        );
    }
}
```

`launch_activate_socket` sözleşmesi (SDK `launch.h`): "Retrieves the file descriptors for sockets specified in the process' launchd.plist(5)"; başarıda 0, hatada errno döner; dizi çağıranın `free` etmesi içindir.

`macos/com.maccare.helper.plist` (K6-A):

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.maccare.helper</string>
    <key>BundleProgram</key>
    <string>Contents/MacOS/maccare-helper</string>
    <key>AssociatedBundleIdentifiers</key>
    <array>
        <string>com.maccare.desktop</string>
    </array>
    <key>Sockets</key>
    <dict>
        <key>Listener</key>
        <dict>
            <key>SockPathName</key>
            <string>/var/run/com.maccare.helper.sock</string>
            <!-- 438 = 0666: her kullanıcı bağlanır; yetki gönderen doğrulamasındadır. -->
            <key>SockPathMode</key>
            <integer>438</integer>
        </dict>
    </dict>
</dict>
</plist>
```

`tauri.conf.json`:

```json
  "build": {
    "frontendDist": "ui",
    "beforeBundleCommand": {
      "script": "CARGO_TARGET_DIR=target cargo build --release --bin maccare-helper",
      "cwd": "."
    }
  },
```

(Spike: düz metin komut `tauri.conf.json`'ın üst klasöründe çalışır; nesne biçimi `cwd: "."` ister. `CARGO_TARGET_DIR=target`, ortamda başka bir hedef klasörü ayarlı olsa da yardımcıyı `files`'ın sabit kaynağı `target/release/maccare-helper`'a yazar; yoksa paket eski bir ikiliyi alabilir.)

```json
    "macOS": {
      "signingIdentity": "-",
      "files": {
        "MacOS/maccare-helper": "target/release/maccare-helper",
        "Library/LaunchDaemons/com.maccare.helper.plist": "macos/com.maccare.helper.plist"
      }
    }
```

(Spike K6-A: Tauri yardımcıyı ad-hoc yeniden imzalar; ayrı `codesign` adımı gerekmez.)

**İnceleme düzeltmesi (K1, Ö1, M2–M6; commit `fix(helper): …`).** Yukarıdaki kod ilk sürümdür; uygulanan sürüm `src/bin/maccare-helper.rs` ve `src/helper_protocol.rs`'dedir:
- `PeerVerifier` iki adımdır: `token(stream) -> Token` (`[u32; 8]`, `len == 32` denetimi) ve `identify(&Token) -> Peer`. `identify` önce `audit_token_to_euid` + `is_admin` (`mbr_check_membership`, gid 80); yönetici değilse SecCode çağrılmaz. Sonra yol (imza bilgisindeki `kSecCodeInfoMainExecutable`, `OsStr::from_bytes`; `SecCodeCopyPath` paket kökünü verdiği için kaldırıldı), imza kimliği (`CFGetTypeID == CFStringGetTypeID`), en son `SecCodeCheckValidity`. `authorize` sırası: yönetici, yol, kimlik, imza.
- El sıkışma (P10): doğrulamadan sonra yardımcı `{"nonce":"<64 hex, getentropy 32 bayt>"}` yazar; istemci `{"nonce":"…","request":{"op":…}}` gönderir (`Envelope`, `deny_unknown_fields`); nonce eşleşmezse ret; istek okunduktan sonra jeton yeniden okunur ve doğrulanan jetonla birebir eşit değilse ret (`gönderen değişti`). `serve_connection` gönderdiği `Response`'u döner.
- Ana döngü: `accept` hatasında çık (EMFILE döngüsü yok), `set_nonblocking(false)`, bağlantı başına thread + 120 sn izleme süresi (aşılırsa `exit(2)`).
- Günlük: plist'te `StandardErrorPath` bilinçli olarak yok (0666 soket + root dosya günlüğü = disk doldurma); `eprintln!` atılır, gerekirse `os_log` eklenir.
- Gerçek regresyon testi `request_buffered_before_exec_into_allowed_binary_is_refused`: çocuk bağlanır, ping yazar, `/bin/sleep`'e `execv` yapar; doğrulayıcı `/bin/sleep`'i izinli sayar; yanıt yine ret. Düzeltmeden önce `{"ok":true}` dönüyordu.

- [ ] **Step 4: Çalıştır, geçtiğini gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --bin maccare-helper && rtk cargo test && rtk cargo clippy --all-targets -- -D warnings && plutil -lint macos/com.maccare.helper.plist`
Expected: `identifies_own_process_through_audit_token` PASS (test ikilisi bağlayıcı imzalıdır; yol `current_exe`'ye eşit, `authorize` reddeder); tüm takım PASS; clippy temiz; `plutil`: `OK`.

- [ ] **Step 5: Commit**

```bash
/usr/bin/git add src/bin/maccare-helper.rs macos/com.maccare.helper.plist Cargo.toml Cargo.lock tauri.conf.json
/usr/bin/git commit -m "feat(helper): add launchd-activated root helper with audit-token signature check

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 8: Uygulama tarafı istemci, kayıt ve sistem kökü satırları

> **K8 notu (işlem başına yetki; yardımcı tarafı Görev 7'de):** her sistem temizliği işleminde (onaydan sonra, ilk `erase`'ten önce) bir kez **yeni** bir başvuru: `AuthorizationCreate(NULL, NULL, kAuthorizationFlagDefaults)` → `AuthorizationCopyRights({com.maccare.helper.erase}, kAuthorizationFlagInteractionAllowed | kAuthorizationFlagExtendRights)` (**PreAuthorize YOK**; parola/Touch ID burada; iptal → işlem yapılmaz) → `AuthorizationMakeExternalForm` → 32 bayt onaltılık olarak o işlemin **tüm** `erase` isteklerinin `auth` alanına; işlem bitince (başarı, hata ya da iptal) `AuthorizationFree(ref, kAuthorizationFlagDestroyRights)`. Kural `timeout=300`: işlem 300 sn'den uzun sürer ve yardımcı "yetki geçersiz" dönerse istemci eski başvuruyu `DestroyRights` ile bırakır, yeni başvuruyla bir kez daha sorar (parola/Touch ID) ve aynı öğeyi yeniden dener; yine "yetki geçersiz" ya da iptal → işlem durur, kalanlar "atlandı". `size`/`ping` `auth` taşımaz. Dış biçim yalnız yardımcı soketine gider, günlüğe/arayüze yazılmaz.

Yardımcıyla konuşma `HelperTransport` arkasındadır (`SocketTransport` gerçek, testte sahte), yetki `Authorizer` arkasındadır (`SecAuthorizer` gerçek, testte sahte). Sistem köklerinde (`/Library/Caches`, `/Library/Logs`) yardımcı üst düzey öğeyi ve paylaşımlı (grup/herkes yazılabilir) üst klasördeki öğeyi silmez; bu yüzden uygulama yalnız **okuyabildiği satıcı klasörlerinin içeriğini** listeler (`rel` = `<satıcı>/<öğe>`, en az iki bileşen): üst düzey dosyalar, `com.apple*` (büyük-küçük harf duyarsız), paylaşımlı klasörler, başka diskler ve bağlantılar listelenmez; okunamayan satıcı klasörleri `unlistedFolders` ile sayılır (içerikleri seçilemez ama `size` toplamına dahildir). Harici Çöp'te (`.Trashes` ve `<uid>` bağlantı olmayan gerçek klasör) üst düzey girdiler listelenir. Kök başına en çok 5000 öğe; fazlası `truncatedCount`. Boyut her kök için yardımcıdan `size` ile istenir; yardımcı yoksa satır `needsAdmin: true` ("Yönetici izni gerekli") olur ve temizlenemez. Son tarama saklanır; temizlik yalnız o taramanın aynı kökündeki öğeleri (rel+dev+ino) kabul eder, diğerleri "taramada olmayan öğe" ile atlanır. İstemci soketin karşı ucunun root olduğunu `getpeereid` ile tek bayt alışverişinden önce denetler. Silme isteği öğenin `rel`'ini ve tarama anındaki dev/ino'sunu taşır; yardımcı ikisini yeniden doğrular. Sistem köklerinde Çöp Sepeti biçimi yoktur (root'a ait öğe kullanıcının Çöp'üne taşınamaz).

> **Uygulama notu (083b23c, 5973d7f):** Aşağıdaki Adım 2 ve Adım 4 kod blokları ilk taslaktır; güncel kod ve testler `src/tauri_commands/helper.rs` ve `tests/helper_client.rs`'dedir. Görev 9 için sözleşme: `SystemItemDto {rel, dev, ino}`; `SystemRootDto {root, title, path, bytes, needsAdmin, items, unlistedFolders, truncatedCount, issue}`; `SystemCleanDto {movedCount, failedCount, skippedCount, freedBytes, issues, attempted}` (`attempted`: yardımcıya gönderilip sonuç alan öğeler; son taramadan ve arayüz satırından yalnız bunlar düşer); `ping` yanıtı `rule_ready` taşır: kural hazır değilse `clean_system_root` parola sormadan "yetki kuralı kurulamadı" hatasıyla durur ve `helper_status` bunu `issue` olarak gösterir; `erase` yanıtı "yetki kuralı kurulamadı" ise istemci ikinci parola sormadan durur; `erase` yanıtı istekten sonra kesilirse öğe sorunu "Süre sınırı aşıldı; öğe kısmen silinmiş olabilir." olur (ping/size için "yardımcıdan yanıt alınamadı").

> **Bayat kayıt ve onarım (canlı deneme, f8a9d17 paketi):** `/Applications/MacCare.app` değiştirildikten sonra (eski paket Çöp'e, yenisi `ditto`) `SMAppService.status` `Enabled` kaldı ama launchd yardımcıyı başlatamadı (`launchctl print system/com.maccare.helper`: `spawn scheduled`, `last exit code = 78: EX_CONFIG`; günlük: "Could not find and/or execute program specified by service … Contents/MacOS/maccare-helper"). launchd soketi tuttuğu için bağlantı kurulur, Challenge hiç gelmez.
> - **Kaynak:** SDK `ServiceManagement.framework/Headers/SMAppService.h` (sınıf belgesi): "If an app updates either the plist or the executable for a LaunchAgent or LaunchDaemon, the SMAppService must be re-registered or it may not launch. It is recommended to also call unregister before re-registering if the executable has been changed." `unregisterAndReturnError`: "The unregister call will not wait for the service to be reaped." `registerAndReturnError`: zaten kayıtlıysa `kSMErrorAlreadyRegistered` (yani yalnız `register` bayat kaydı yenilemez). Developer Forums [768592](https://developer.apple.com/forums/thread/768592): `unregister`'dan hemen sonra `register` "Operation not permitted" dönebiliyor; ~500 ms bekleme gideriyor (tamamlama işleyicili sürüm de yetmemiş). Onayın yeniden gerekip gerekmediğini hiçbir kaynak garanti etmiyor.
> - **Seçilen yol:** `repair_helper` = `unregister` → 1 sn bekleme → `register` → durum; durum `requiresApproval` olursa Giriş Öğeleri açılır ve izin penceresi onayı bekler. Yalnız kullanıcı eylemiyle: izin penceresindeki "İzin ver" önce `helper_status` sorar, `needsRepair` ise `repair_helper`, değilse `register_helper` çağırır (Ayarlar'daki "İzin ver" aynı pencereyi açar). Açılışta, gezinmede ya da taramada onarım yok.
> - **Algılama:** istemci Challenge'ı 3 sn bekler (`CHALLENGE_TIMEOUT`); EOF ya da süre → `NotConnected` "yardımcı başlatılamadı". Kayıt `enabled` iken bu (ya da soket yok/ret) `helper_status`'ta `reachable=false`, `needsRepair=true`, `issue` "Yardımcı başlatılamıyor (uygulama güncellendikten sonra kayıt yenilenmeli)." olur; Ayarlar "verildi" yerine "kayıtlı ama yardımcı çalışmıyor" yazar. Sistem temizliği ya da sistem konumu ölçümü sürerken (yardımcı bağlantıları sırayla işler; `HelperActivity` sayacı, iç içe/eşzamanlı işlemler için) `helper_status` yoklama yapmaz, `register_helper`/`repair_helper`/`unregister_helper` reddedilir (çalışan yardımcı öldürülmesin). `repair_helper` yalnız kayıt `enabled` iken çalışır. Challenge'sız (`NotConnected`) erase isteği hiç gönderilmediği için öğe `attempted`'e girmez, taramada kalır.

**Files:**
- Create: `src/tauri_commands/helper.rs`
- Modify: `src/tauri_commands/mod.rs:9` (`pub mod helper;`)
- Modify: `src/main.rs` (`generate_handler!`: `trash_disk_map_items` satırından sonra 5 komut)
- Modify: `Cargo.toml` (`[dependencies]`: `objc2-service-management`, `objc2-foundation`)
- Modify (mekanik): `tauri_commands/mod.rs`'i içeren test dosyalarına `helper_protocol` modülü
- Test: `tests/helper_client.rs` (yeni)

- [ ] **Step 1: Bağımlılık**

`Cargo.toml` `[dependencies]` sonuna (Görev 1'deki karşılaştırma; K6-B seçildiyse bu adımı ve Adım 4'teki SMAppService parçalarını atlayın, Adım 7'yi uygulayın):

```toml
# Yardımcı kaydı (SMAppService.daemon). objc2 0.6 / objc2-foundation 0.3
# Cargo.lock'ta zaten var; bu yalnız ServiceManagement bağlarını ekler.
objc2-service-management = { version = "=0.3.2", default-features = false, features = ["std", "SMAppService", "objc2", "objc2-foundation"] }
objc2-foundation = { version = "=0.3.2", default-features = false, features = ["std", "NSString", "NSError"] }
```

Run: `rtk cargo fetch`
Expected: `Downloaded objc2-service-management v0.3.2` (ilk kez ağ gerekir; `--offline` ile `objc2-security` çözülemez hatası alınır — isteğe bağlı bağımlılık dizinden okunur).

API kaynağı: `objc2-service-management-0.3.2/src/generated/SMAppService.rs` — `daemonServiceWithPlistName(&NSString) -> Retained<Self>`, `registerAndReturnError(&self) -> Result<(), Retained<NSError>>`, `unregisterAndReturnError`, `status(&self) -> SMAppServiceStatus` (`NotRegistered=0`, `Enabled=1`, `RequiresApproval=2`, `NotFound=3`; `#[derive(PartialEq, Eq)]`), `openSystemSettingsLoginItems()`; hepsi `unsafe fn`.

- [ ] **Step 2: Başarısız testi yaz**

Önce `tauri_commands/mod.rs`'i içeren test dosyalarına `helper_protocol` modülünü ekleyin (Görev 4'te eklenen `eraser` bloğunun ardına):

```bash
perl -0pi -e 's{(#\[path = "\.\./src/eraser\.rs"\]\nmod eraser;\n)}{$1#[allow(dead_code)]\n#[path = "../src/helper_protocol.rs"]\nmod helper_protocol;\n}' tests/deep_scan.rs tests/disk_map.rs tests/e2e_adversarial.rs tests/e2e_stress.rs tests/leftovers.rs tests/parity_commands.rs tests/vere-data-accuracy.rs tests/disposal_commands.rs
/usr/bin/grep -c 'src/helper_protocol.rs' tests/deep_scan.rs tests/disk_map.rs tests/e2e_adversarial.rs tests/e2e_stress.rs tests/leftovers.rs tests/parity_commands.rs tests/vere-data-accuracy.rs tests/disposal_commands.rs
```

Expected: her dosya için `1`. (Liste `/usr/bin/grep -l 'src/tauri_commands/mod.rs' tests/*.rs` çıktısıdır.)

`tests/helper_client.rs`:

```rust
//! Uygulama tarafı yardımcı istemcisi: sahte taşıyıcı + geçici klasörler.
//! Gerçek soket, gerçek SMAppService kaydı ve root işlemi kullanılmaz.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/startup.rs"]
mod startup;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use std::{cell::RefCell, fs, io, os::unix::fs::MetadataExt as _, path::PathBuf};

use helper_protocol::{EraseMode, HelperRoot, Request, Response};
use model::DisposalMode;
use tauri_commands::helper::{self, HelperTransport, SystemItemDto};

/// İstekleri kaydeder; yanıtı verilen işlevle üretir.
struct FakeTransport<F: Fn(&Request) -> io::Result<Response>> {
    seen: RefCell<Vec<Request>>,
    reply: F,
}

impl<F: Fn(&Request) -> io::Result<Response>> HelperTransport for FakeTransport<F> {
    fn call(&self, request: &Request) -> io::Result<Response> {
        self.seen.borrow_mut().push(request.clone());
        (self.reply)(request)
    }
}

fn fake<F: Fn(&Request) -> io::Result<Response>>(reply: F) -> FakeTransport<F> {
    FakeTransport {
        seen: RefCell::new(Vec::new()),
        reply,
    }
}

fn unreachable_helper(_: &Request) -> io::Result<Response> {
    Err(io::Error::from(io::ErrorKind::NotFound))
}

fn ok_with(response: Response) -> impl Fn(&Request) -> io::Result<Response> {
    move |_| {
        Ok(Response {
            ok: true,
            ..response.clone()
        })
    }
}

fn temp() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let path = guard.path().canonicalize().unwrap();
    (guard, path)
}

#[test]
fn rows_need_admin_when_helper_is_missing_and_list_readable_items() {
    let (_guard, base) = temp();
    let caches = base.join("caches");
    fs::create_dir_all(caches.join("com.example.app")).unwrap();
    fs::create_dir_all(caches.join("com.apple.iconservices")).unwrap();
    fs::write(caches.join("stale.db"), b"x").unwrap();
    std::os::unix::fs::symlink(base.join("elsewhere"), caches.join("link")).unwrap();

    let rows = helper::scan_system_roots_with(
        &[(HelperRoot::SystemCaches, caches)],
        &fake(unreachable_helper),
    );

    assert_eq!(rows.len(), 1);
    assert!(rows[0].needs_admin);
    assert_eq!(rows[0].bytes, None);
    assert_eq!(rows[0].issue.as_deref(), Some("Yönetici izni gerekli"));
    let names: Vec<_> = rows[0]
        .items
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    assert_eq!(
        names,
        ["com.example.app", "stale.db"],
        "com.apple.* ve bağlantı listelenmez"
    );
}

#[test]
fn rows_take_size_from_helper() {
    let (_guard, base) = temp();
    fs::create_dir_all(base.join("logs")).unwrap();
    let transport = fake(ok_with(Response {
        bytes: Some(4096),
        ..Response::default()
    }));

    let rows =
        helper::scan_system_roots_with(&[(HelperRoot::SystemLogs, base.join("logs"))], &transport);

    assert!(!rows[0].needs_admin);
    assert_eq!(rows[0].bytes, Some(4096));
    assert_eq!(
        transport.seen.borrow().as_slice(),
        [Request::Size {
            root: HelperRoot::SystemLogs
        }]
    );
}

#[test]
fn system_clean_refuses_trash_and_sends_identity_bound_erases() {
    let (_guard, home) = temp();
    let items = vec![
        SystemItemDto {
            name: "a.log".to_owned(),
            dev: 7,
            ino: 70,
        },
        SystemItemDto {
            name: "b.log".to_owned(),
            dev: 7,
            ino: 71,
        },
    ];
    let transport = fake(|request: &Request| match request {
        Request::Erase { rel, .. } if rel == "b.log" => {
            Ok(Response::fail("öğe taramadan sonra değişti"))
        }
        _ => Ok(Response {
            ok: true,
            freed: Some(10),
            ..Response::default()
        }),
    });

    assert!(
        helper::clean_system_root_with(
            &home,
            &HelperRoot::SystemLogs,
            &items,
            DisposalMode::Trash,
            &transport
        )
        .is_err()
    );
    assert!(
        transport.seen.borrow().is_empty(),
        "Trash biçiminde istek gitmez"
    );

    let report = helper::clean_system_root_with(
        &home,
        &HelperRoot::SystemLogs,
        &items,
        DisposalMode::SecureDelete,
        &transport,
    )
    .unwrap();

    assert_eq!(report.moved_count, 1);
    assert_eq!(report.failed_count, 1);
    assert_eq!(report.freed_bytes, 10);
    assert!(report.issues[0].contains("b.log"), "{:?}", report.issues);
    assert_eq!(
        transport.seen.borrow()[0],
        Request::Erase {
            root: HelperRoot::SystemLogs,
            rel: "a.log".to_owned(),
            dev: 7,
            ino: 70,
            mode: EraseMode::SecureDelete,
        }
    );
}

#[test]
fn status_reports_reachability_version_and_rejection() {
    let same = helper::status_with(
        "enabled",
        &fake(ok_with(Response {
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            ..Response::default()
        })),
    );
    assert!(same.reachable);
    assert_eq!(same.issue, None);

    let stale = helper::status_with(
        "enabled",
        &fake(ok_with(Response {
            version: Some("0.0.1".to_owned()),
            ..Response::default()
        })),
    );
    assert!(stale.issue.unwrap().contains("sürümü"));

    let rejected = helper::status_with(
        "enabled",
        &fake(|_: &Request| {
            Ok(Response::fail(
                "yönetici izni geçersiz: beklenmeyen istemci",
            ))
        }),
    );
    assert!(!rejected.reachable);
    assert!(rejected.issue.unwrap().contains("yönetici izni geçersiz"));

    let missing = helper::status_with("notRegistered", &fake(unreachable_helper));
    assert!(!missing.reachable);
    assert_eq!(
        missing.issue, None,
        "kayıtsızken bağlantı hatası sorun sayılmaz"
    );
}

#[test]
fn volume_on_same_device_is_not_an_external_trash() {
    let (_guard, base) = temp();
    let volumes = base.join("Volumes");
    fs::create_dir_all(volumes.join("Fake/.Trashes/501")).unwrap();
    std::os::unix::fs::symlink("/", volumes.join("Macintosh HD")).unwrap();
    assert_eq!(
        fs::metadata(&volumes).unwrap().dev(),
        fs::metadata(volumes.join("Fake")).unwrap().dev()
    );

    let roots = helper::system_root_paths(&volumes, 501);

    assert_eq!(
        roots
            .iter()
            .map(|(root, _)| root.clone())
            .collect::<Vec<_>>(),
        [HelperRoot::SystemCaches, HelperRoot::SystemLogs]
    );
}
```

- [ ] **Step 3: Çalıştır, başarısız olduğunu gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test helper_client`
Expected: FAIL — `could not find helper in tauri_commands`.

- [ ] **Step 4: Uygulama**

`src/tauri_commands/mod.rs`: `pub mod folders;` satırından sonra `pub mod helper;`.

`src/tauri_commands/helper.rs`:

```rust
//! Yetkili yardımcı istemcisi: kayıt (SMAppService), durum, sistem kökü
//! satırları ve sistem kökü temizliği. Yardımcıyla konuşma `HelperTransport`
//! arkasındadır; testler sahte taşıyıcı kullanır, gerçek root işlemi yoktur.

use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::{fs::MetadataExt, net::UnixStream},
    path::{Path, PathBuf},
    time::Duration,
};

use objc2_foundation::NSString;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use serde::{Deserialize, Serialize};

use crate::{
    helper_protocol::{self, EraseMode, HelperRoot, Request, Response},
    model::DisposalMode,
    persistence::{OperationKind, StatsCategory},
};

/// Paket içindeki `Contents/Library/LaunchDaemons/<ad>`.
pub(crate) const PLIST_NAME: &str = "com.maccare.helper.plist";

pub(crate) trait HelperTransport {
    fn call(&self, request: &Request) -> io::Result<Response>;
}

/// `/var/run/com.maccare.helper.sock` üzerinden nonce el sıkışması + tek
/// istek, tek yanıt (sıra: `helper_protocol` modül belgesi). İstek, bağlanan
/// ve doğrulanan aynı süreçten, bağlantı yanıta dek açık kalarak yazılmalı.
pub(crate) struct SocketTransport;

impl HelperTransport for SocketTransport {
    fn call(&self, request: &Request) -> io::Result<Response> {
        let stream = UnixStream::connect(helper_protocol::SOCKET_PATH)?;
        // Yardımcının bağlantı izleme süresi (120 sn) önce dolsun: o zaman EOF gelir.
        // ponytail: çok büyük bir klasörün güvenli silmesi bu süreyi aşabilir.
        stream.set_read_timeout(Some(Duration::from_secs(130)))?;
        let mut reader = BufReader::new(Read::take(&stream, 2 * helper_protocol::MAX_LINE));
        let mut first = String::new();
        reader.read_line(&mut first)?;
        // Gönderen reddi `Challenge` değil, doğrudan son `Response`'tur.
        let Ok(challenge) = serde_json::from_str::<helper_protocol::Challenge>(&first) else {
            return serde_json::from_str(&first).map_err(io::Error::other);
        };
        let envelope = helper_protocol::Envelope {
            nonce: challenge.nonce,
            request: request.clone(),
        };
        let mut line = serde_json::to_string(&envelope).map_err(io::Error::other)?;
        line.push('\n');
        (&stream).write_all(line.as_bytes())?;
        let mut reply = String::new();
        reader.read_line(&mut reply)?;
        serde_json::from_str(&reply).map_err(io::Error::other)
    }
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperStatusDto {
    /// "enabled" | "requiresApproval" | "notRegistered" | "notFound"
    pub registration: String,
    pub reachable: bool,
    pub version: Option<String>,
    pub issue: Option<String>,
}

/// Kayıt durumunu yardımcıya `ping` ile birleştirir.
pub(crate) fn status_with(registration: &str, transport: &impl HelperTransport) -> HelperStatusDto {
    let mut dto = HelperStatusDto {
        registration: registration.to_owned(),
        ..HelperStatusDto::default()
    };
    match transport.call(&Request::Ping {}) {
        Ok(response) if response.ok => {
            dto.reachable = true;
            if response.version.as_deref() != Some(env!("CARGO_PKG_VERSION")) {
                dto.issue = Some(
                    "Yardımcı sürümü uygulamayla eşleşmiyor; yönetici iznini yenileyin.".to_owned(),
                );
            }
            dto.version = response.version;
        }
        Ok(response) => {
            dto.issue = Some(
                response
                    .reason
                    .unwrap_or_else(|| "yönetici izni geçersiz".to_owned()),
            );
        }
        Err(error) if registration == "enabled" => {
            dto.issue = Some(format!("Yardımcıya bağlanılamadı: {error}"));
        }
        Err(_) => {}
    }
    dto
}

fn registration_name(status: SMAppServiceStatus) -> &'static str {
    if status == SMAppServiceStatus::Enabled {
        "enabled"
    } else if status == SMAppServiceStatus::RequiresApproval {
        "requiresApproval"
    } else if status == SMAppServiceStatus::NotRegistered {
        "notRegistered"
    } else {
        "notFound"
    }
}

fn with_daemon<T>(action: impl FnOnce(&SMAppService) -> T) -> T {
    // SAFETY: sabit plist adıyla yalnız nesne oluşturma; paket dışında
    // (cargo run) durum `notFound` olur, çökme olmaz.
    let service =
        unsafe { SMAppService::daemonServiceWithPlistName(&NSString::from_str(PLIST_NAME)) };
    action(&service)
}

#[tauri::command(async)]
pub fn helper_status() -> HelperStatusDto {
    // SAFETY: salt okunur durum sorgusu.
    let status = with_daemon(|service| unsafe { service.status() });
    status_with(registration_name(status), &SocketTransport)
}

/// Kayıt ister; macOS onay isterse Giriş Öğeleri ayarlarını açar.
#[tauri::command(async)]
pub fn register_helper() -> Result<HelperStatusDto, String> {
    let (result, status) = with_daemon(|service| {
        // SAFETY: kullanıcının açık eylemiyle tek kayıt çağrısı.
        let result = unsafe { service.registerAndReturnError() };
        // SAFETY: salt okunur durum sorgusu.
        (result, unsafe { service.status() })
    });
    if status == SMAppServiceStatus::RequiresApproval {
        // SAFETY: yalnız Sistem Ayarları'nı açar.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    } else if let Err(error) = result
        && status != SMAppServiceStatus::Enabled
    {
        return Err(format!(
            "Yardımcı kaydedilemedi: {}",
            error.localizedDescription()
        ));
    }
    Ok(status_with(registration_name(status), &SocketTransport))
}

#[tauri::command(async)]
pub fn unregister_helper() -> Result<HelperStatusDto, String> {
    // SAFETY: kullanıcının açık eylemiyle kayıt kaldırma.
    with_daemon(|service| unsafe { service.unregisterAndReturnError() })
        .map_err(|error| format!("Yardımcı kaldırılamadı: {}", error.localizedDescription()))?;
    Ok(helper_status())
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemItemDto {
    pub name: String,
    pub dev: u64,
    pub ino: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemRootDto {
    pub root: HelperRoot,
    pub title: String,
    pub path: String,
    /// Yardımcının ölçtüğü toplam; yardımcı yoksa `None`.
    pub bytes: Option<u64>,
    /// Yardımcı yok ya da izin geçersiz: satır temizlenemez, "yönetici izni gerekli".
    pub needs_admin: bool,
    /// Uygulamanın okuyabildiği üst düzey girdiler; onay penceresinde listelenir.
    pub items: Vec<SystemItemDto>,
    pub issue: Option<String>,
}

fn root_title(root: &HelperRoot) -> String {
    match root {
        HelperRoot::SystemCaches => "Sistem önbellekleri".to_owned(),
        HelperRoot::SystemLogs => "Sistem günlükleri".to_owned(),
        HelperRoot::ExternalTrash(volume) => format!("{volume} · Çöp Sepeti"),
    }
}

/// Sabit sistem kökleri ve bağlı harici birimlerdeki kullanıcının `.Trashes/<uid>`
/// klasörleri. `/Volumes` ile aynı diskteki girdiler (ör. açılış diski
/// bağlantısı) ve sembolik bağlantılar atlanır.
pub(crate) fn system_root_paths(volumes: &Path, uid: u32) -> Vec<(HelperRoot, PathBuf)> {
    let mut roots = vec![
        (HelperRoot::SystemCaches, PathBuf::from("/Library/Caches")),
        (HelperRoot::SystemLogs, PathBuf::from("/Library/Logs")),
    ];
    let Ok(volumes_meta) = fs::symlink_metadata(volumes) else {
        return roots;
    };
    let Ok(entries) = fs::read_dir(volumes) else {
        return roots;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_dir() || meta.dev() == volumes_meta.dev() {
            continue;
        }
        let trash = path.join(".Trashes").join(uid.to_string());
        if fs::symlink_metadata(&trash).is_ok_and(|meta| meta.is_dir()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            roots.push((HelperRoot::ExternalTrash(name), trash));
        }
    }
    roots
}

/// Her kök için yardımcıdan boyut ister ve okunabilen üst düzey girdileri listeler.
pub(crate) fn scan_system_roots_with(
    roots: &[(HelperRoot, PathBuf)],
    transport: &impl HelperTransport,
) -> Vec<SystemRootDto> {
    roots
        .iter()
        .map(|(root, path)| {
            let mut dto = SystemRootDto {
                root: root.clone(),
                title: root_title(root),
                path: path.display().to_string(),
                bytes: None,
                needs_admin: true,
                items: Vec::new(),
                issue: None,
            };
            match transport.call(&Request::Size { root: root.clone() }) {
                Ok(response) if response.ok => {
                    dto.bytes = response.bytes;
                    dto.needs_admin = false;
                }
                Ok(response) => dto.issue = response.reason,
                Err(_) => dto.issue = Some("Yönetici izni gerekli".to_owned()),
            }
            match list_items(root, path) {
                Ok(items) => dto.items = items,
                Err(error) => {
                    dto.issue
                        .get_or_insert_with(|| format!("İçerik listelenemedi: {error}"));
                }
            }
            dto
        })
        .collect()
}

fn list_items(root: &HelperRoot, path: &Path) -> io::Result<Vec<SystemItemDto>> {
    let system = matches!(root, HelperRoot::SystemCaches | HelperRoot::SystemLogs);
    let mut items = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let meta = fs::symlink_metadata(entry.path())?;
        if meta.file_type().is_symlink() || (system && name.starts_with("com.apple.")) {
            continue;
        }
        items.push(SystemItemDto {
            name,
            dev: meta.dev(),
            ino: meta.ino(),
        });
    }
    items.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(items)
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemCleanDto {
    pub moved_count: usize,
    pub failed_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
}

/// Onaylanan girdileri yardımcıya tek tek sildirir. Çöp Sepeti biçimi
/// desteklenmez: root'a ait öğeler kullanıcının Çöp'üne taşınamaz.
pub(crate) fn clean_system_root_with(
    home: &Path,
    root: &HelperRoot,
    items: &[SystemItemDto],
    mode: DisposalMode,
    transport: &impl HelperTransport,
) -> Result<SystemCleanDto, String> {
    let mode = match mode {
        DisposalMode::Trash => {
            return Err(
                "Sistem konumları Çöp Sepeti'ne taşınamaz; Kalıcı sil ya da Güvenli sil seçin."
                    .to_owned(),
            );
        }
        DisposalMode::Delete => EraseMode::Delete,
        DisposalMode::SecureDelete => EraseMode::SecureDelete,
    };
    let mut dto = SystemCleanDto::default();
    let mut sizes = Vec::new();
    for item in items {
        let request = Request::Erase {
            root: root.clone(),
            rel: item.name.clone(),
            dev: item.dev,
            ino: item.ino,
            mode,
        };
        match transport.call(&request) {
            Ok(response) if response.ok => {
                let freed = response.freed.unwrap_or(0);
                dto.moved_count += 1;
                dto.freed_bytes = dto.freed_bytes.saturating_add(freed);
                sizes.push(freed);
            }
            Ok(response) => {
                dto.failed_count += 1;
                dto.issues.push(format!(
                    "{}: {}",
                    item.name,
                    response.reason.unwrap_or_else(|| "reddedildi".to_owned())
                ));
            }
            Err(error) => {
                dto.failed_count += 1;
                dto.issues
                    .push(format!("{}: yönetici izni gerekli ({error})", item.name));
            }
        }
    }
    let category = match root {
        HelperRoot::SystemCaches => StatsCategory::Cache,
        HelperRoot::SystemLogs => StatsCategory::Log,
        HelperRoot::ExternalTrash(_) => StatsCategory::Other,
    };
    let disposal = match mode {
        EraseMode::Delete => DisposalMode::Delete,
        EraseMode::SecureDelete => DisposalMode::SecureDelete,
    };
    super::record_stats_or_issue(
        home,
        OperationKind::QuickClean,
        category,
        disposal,
        &sizes,
        &mut dto.issues,
    );
    Ok(dto)
}

#[tauri::command(async)]
pub fn scan_system_roots() -> Vec<SystemRootDto> {
    // SAFETY: salt okunur kimlik sorgusu.
    let uid = unsafe { libc::getuid() };
    scan_system_roots_with(
        &system_root_paths(Path::new("/Volumes"), uid),
        &SocketTransport,
    )
}

#[tauri::command(async)]
pub fn clean_system_root(
    root: HelperRoot,
    items: Vec<SystemItemDto>,
    mode: Option<DisposalMode>,
) -> Result<SystemCleanDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    clean_system_root_with(&home, &root, &items, mode, &SocketTransport)
}
```

`src/main.rs` `generate_handler!`:

```rust
            tauri_commands::disk_map::trash_disk_map_items,
            tauri_commands::helper::helper_status,
            tauri_commands::helper::register_helper,
            tauri_commands::helper::unregister_helper,
            tauri_commands::helper::scan_system_roots,
            tauri_commands::helper::clean_system_root,
```

Not: Hiçbir komut uygulama açılışında ya da gezinmede kendiliğinden çağrılmaz (AGENTS.md); `scan_system_roots` yalnız Hızlı Temizlik'teki "Sistem konumlarını ölç" düğmesiyle, `helper_status` yalnız Ayarlar'daki "Durumu yenile" düğmesiyle çağrılır (Görev 9). `HelperRoot` JSON'da `"SystemCaches"` ya da `{"ExternalTrash":"<ad>"}` olarak gider/gelir; arayüz `scan_system_roots`'tan aldığı değeri olduğu gibi geri yollar.

- [ ] **Step 5: Çalıştır, geçtiğini gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test helper_client && rtk cargo test && rtk cargo clippy --all-targets -- -D warnings && rtk cargo fmt --check`
Expected: 5 test PASS; tüm takım PASS (worktree kopyasında 670 test, 37 takım); clippy ve fmt temiz.

- [ ] **Step 6: Commit**

```bash
/usr/bin/git add Cargo.toml Cargo.lock src/main.rs src/tauri_commands tests
/usr/bin/git commit -m "feat(helper): add client, SMAppService registration and system root rows

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

- [ ] **Step 7: (Yalnız spike K6-B dediyse) Yönetici parolasıyla kurulum varyantı**

Bu adım yalnız Görev 1 başarısızsa uygulanır; Adım 1'deki SMAppService bağımlılıkları eklenmez. Bu kod spike sonrası ilk kez çalıştırılacağından, uygulayıcı önce elle `osascript` istemini görüp onaylamalıdır (gerçek root işlemi; test ortamında çalıştırılmaz).

`macos/com.maccare.helper.plist`'te `BundleProgram` anahtarı ve değeri şununla değişir:

```xml
    <key>Program</key>
    <string>/Library/PrivilegedHelperTools/com.maccare.helper</string>
```

`tauri.conf.json` `bundle.macOS.files` içinde plist hedefi `"Resources/com.maccare.helper.plist"` olur.

`src/tauri_commands/helper.rs`'de `objc2_*` importları, `PLIST_NAME`, `registration_name`, `with_daemon`, `helper_status`, `register_helper`, `unregister_helper` şunlarla değişir:

```rust
const LEGACY_PLIST: &str = "/Library/LaunchDaemons/com.maccare.helper.plist";
const LEGACY_BINARY: &str = "/Library/PrivilegedHelperTools/com.maccare.helper";
const BUNDLE: &str = "/Applications/MacCare.app";

/// Sabit yollarla tek yönetici istemi; kullanıcı girdisi betiğe girmez.
fn run_as_admin(script: &str) -> Result<(), String> {
    let status = std::process::Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(format!(
            "do shell script \"{script}\" with administrator privileges"
        ))
        .status()
        .map_err(|error| format!("Yönetici istemi açılamadı: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err("Yönetici izni verilmedi.".to_owned())
    }
}

#[tauri::command(async)]
pub fn helper_status() -> HelperStatusDto {
    let registration = if Path::new(LEGACY_PLIST).exists() {
        "enabled"
    } else {
        "notRegistered"
    };
    status_with(registration, &SocketTransport)
}

#[tauri::command(async)]
pub fn register_helper() -> Result<HelperStatusDto, String> {
    if std::env::current_exe().ok().as_deref() != Some(Path::new(helper_protocol::APP_EXECUTABLE))
    {
        return Err("Önce MacCare'i Uygulamalar klasörüne taşıyın.".to_owned());
    }
    run_as_admin(&format!(
        "/bin/launchctl bootout system/com.maccare.helper 2>/dev/null; \
         /bin/mkdir -p /Library/PrivilegedHelperTools && \
         /usr/bin/install -o root -g wheel -m 755 {BUNDLE}/Contents/MacOS/maccare-helper {LEGACY_BINARY} && \
         /usr/bin/install -o root -g wheel -m 644 {BUNDLE}/Contents/Resources/com.maccare.helper.plist {LEGACY_PLIST} && \
         /bin/launchctl bootstrap system {LEGACY_PLIST}"
    ))?;
    Ok(helper_status())
}

#[tauri::command(async)]
pub fn unregister_helper() -> Result<HelperStatusDto, String> {
    run_as_admin(&format!(
        "/bin/launchctl bootout system/com.maccare.helper 2>/dev/null; /bin/rm -f {LEGACY_PLIST} {LEGACY_BINARY}"
    ))?;
    Ok(helper_status())
}
```

K6-B'de uygulama güncellendiğinde yardımcı kopyası eski kalır: `ping` sürüm uyuşmazlığı Ayarlar'da "yönetici iznini yenileyin" gösterir; "İzin ver" düğmesi aynı betikle yeniden kurar. Yardımcı ikilisi root'a ait olduğu için kullanıcı tarafından değiştirilemez.

Run: `rtk cargo test && rtk cargo clippy --all-targets -- -D warnings`
Expected: PASS (testler `status_with`/`scan_*`/`clean_*`'i kullanır; değişen üç komut testte çağrılmaz).

```bash
/usr/bin/git add src/tauri_commands/helper.rs macos/com.maccare.helper.plist tauri.conf.json
/usr/bin/git commit -m "feat(helper): install helper via administrator prompt when SMAppService is unavailable

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 9: Arayüz — biçim menüsü, kırmızı onay, Çöp'ü boşalt, sistem konumları, Ayarlar

Karar P1: biçim menüsü onay penceresindedir. Her değişiklik aşağıda "Bul → Değiştir" çiftiyle verilir; "Bul" metni dosyada tektir. Yeni öğeler `hidden` özniteliğiyle gizlenir (`index.html` satır ~569: `[hidden] { display: none !important; }`). Kullanılan tüm Tailwind sınıfları (`bg-error`, `text-on-primary`, `border-error`, `p-3.5`, `bg-tertiary-fixed`, …) statik `ui/assets/vendor/tailwind.css`'te zaten vardır; yine de Adım 9'da derleme denetlenir.

**Files:**
- Modify: `ui/index.html` (onay penceresi ~2627-2655; uygulama kaldırma penceresi ~2610-2625; Çöp kartı ~1240-1270; Ayarlar "Gizlilik & Depolama" kartı ~2600-2620)
- Modify: `ui/app.js` (`showConfirmModal`/`initConfirmModal` ~965-1040; 7 temizlik akışı; `showLeftoverModal`/`uninstallWithLeftovers` ~3066-3180; `initQuickCleanControls` ~1697; `loadInitialPreferences` ~1190; Ayarlar ~3978-4120; `window.MacCareUI` ~4149)
- Modify: `ui/diskmap.js` (`trashSelected` ~644-690)
- Modify: `tools/ui-preview-stub.js` (handlers)
- Test: `tests/ui_contract.rs` (yeni testler + iki mevcut sayaç sözleşmesinin güncellenmesi)

- [ ] **Step 1: Başarısız sözleşme testlerini yaz**

`tests/ui_contract.rs` sonuna:

```rust

/// Güvenlik modeli: biçim menüsü onay penceresindedir, ilk seçenek Ayarlar'daki
/// varsayılandır; kalıcı biçimde pencere kırmızıya döner ve "geri alınamaz" der.
#[test]
fn disposal_menu_lives_in_confirm_modal_with_default_first() {
    for id in [
        "id=\"modalDisposal\"",
        "id=\"modalDisposalRow\" hidden",
        "id=\"modalIrreversible\" hidden",
        "id=\"modalSecureNote\" hidden",
        "id=\"appLeftoverDisposal\"",
        "id=\"appLeftoverIrreversible\" hidden",
    ] {
        assert!(INDEX_HTML.contains(id), "index.html {id} içermeli");
    }
    assert!(INDEX_HTML.contains("Bu işlem geri alınamaz."));
    let fill = js_function_body(APP_JS, "function fillDisposalSelect(");
    assert!(
        fill.contains("[defaultDisposal, ..."),
        "ilk seçenek varsayılan olmalı"
    );
    assert!(fill.contains("allowTrash || mode !== 'Trash'"));
    for label in ["'Çöp Sepeti\\'ne taşı'", "'Kalıcı sil'", "'Güvenli sil'"] {
        assert!(APP_JS.contains(label), "app.js {label} içermeli");
    }
    let modal = js_function_body(APP_JS, "function showConfirmModal(");
    for needle in [
        "confirmBtn.classList.toggle('bg-error', danger)",
        "card?.classList.toggle('border-error', danger)",
        "irreversibleEl.hidden = !danger",
        "secureNoteEl.hidden = mode !== 'SecureDelete'",
    ] {
        assert!(modal.contains(needle), "showConfirmModal {needle} içermeli");
    }
}

#[test]
fn secure_delete_note_is_honest_about_ssd_and_apfs() {
    let note = APP_JS
        .lines()
        .find(|line| line.contains("const SECURE_DELETE_NOTE"))
        .expect("SECURE_DELETE_NOTE tanımlı olmalı");
    for needle in ["SSD", "APFS", "garanti edilmez", "FileVault"] {
        assert!(
            note.contains(needle),
            "güvenli silme notu {needle} içermeli"
        );
    }
}

/// Her temizlik akışı onay penceresinden seçilen biçimi komuta iletir.
#[test]
fn every_clean_flow_sends_the_chosen_mode() {
    assert!(
        APP_JS.matches("disposal: true").count() >= 7,
        "Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift, Fotoğraf, Çöp'ü boşalt, sistem konumu"
    );
    assert!(DISKMAP_JS.contains("disposal: true"));
    for call in [
        "invokeTauriDetailed('perform_quick_clean', { categories, mode })",
        "invokeTauriDetailed('perform_quick_clean', { categories: selected, mode })",
        "invokeTauriDetailed('clean_browser', { selection, mode })",
        "invokeTauriDetailed('clean_duplicates', { stateId, groups: selection, mode })",
        "invokeTauriDetailed('uninstall_apps', { selection: [app.path], mode })",
        "invokeTauriDetailed('clean_system_root', { root: row.root, items: row.items, mode })",
    ] {
        assert!(APP_JS.contains(call), "app.js {call} içermeli");
    }
    let photos = &APP_JS[APP_JS.find("invokeTauriDetailed('clean_photos'").unwrap()..];
    assert!(
        photos[..200].contains("mode"),
        "fotoğraf temizliği biçimi iletmeli"
    );
    let leftovers = &APP_JS[APP_JS
        .find("invokeTauriDetailed('clean_app_leftovers'")
        .unwrap()..];
    assert!(
        leftovers[..200].contains("mode,"),
        "kalıntı temizliği biçimi iletmeli"
    );
    assert!(DISKMAP_JS.contains("entries.map((entry) => entry.segments), mode }"));
}

#[test]
fn trash_card_offers_empty_and_system_roots_mark_admin_rows() {
    assert!(INDEX_HTML.contains("id=\"trashEmptyBtn\""));
    assert!(!INDEX_HTML.contains("MacCare kalıcı silme yapmaz"));
    assert!(
        APP_JS.contains("invokeTauriDetailed('empty_trash', { secure: mode === 'SecureDelete' })")
    );
    assert!(INDEX_HTML.contains("id=\"systemRootsScanBtn\""));
    assert!(INDEX_HTML.contains("id=\"systemRootsList\""));
    assert!(APP_JS.contains("invokeTauriDetailed('scan_system_roots')"));
    assert!(APP_JS.contains("Yönetici izni gerekli"));
    // Görev 8 sözleşmesi: öğe `rel`'i, tüm öğeler onayda, atlanan/kesilen sayıları.
    for needle in [
        "row.items.map((item) => item.rel)",
        "row.unlistedFolders",
        "row.truncatedCount",
        "report.skippedCount",
        "report.attempted",
        "setSystemBusy(true)",
        "setSystemBusy(false)",
    ] {
        assert!(APP_JS.contains(needle), "app.js {needle} içermeli");
    }
    assert!(!APP_JS.contains("item.name"), "sistem öğesi adı `rel`'dir");
    assert!(
        APP_JS.matches("allowTrash: false").count() >= 2,
        "Çöp'ü boşaltma ve sistem konumunda Çöp Sepeti seçeneği olmaz"
    );
}

/// Ayarlar varsayılan biçimi kaydeder; yönetici izni yalnız düğmeyle sorgulanır.
#[test]
fn settings_store_default_disposal_and_show_helper_status() {
    for id in [
        "id=\"prefDefaultDisposal\"",
        "id=\"helperStatusText\"",
        "id=\"helperRefreshBtn\"",
        "id=\"helperRegisterBtn\"",
        "id=\"helperUnregisterBtn\"",
    ] {
        assert!(INDEX_HTML.contains(id), "index.html {id} içermeli");
    }
    assert!(APP_JS.contains("defaultDisposal: document.getElementById('prefDefaultDisposal')"));
    for text in [
        "Yönetici izni: verildi",
        "Yönetici izni: verilmedi",
        "Sistem Ayarları\\'nda onay bekliyor",
    ] {
        assert!(APP_JS.contains(text), "app.js {text} içermeli");
    }
    let init = js_function_body(APP_JS, "function initHelperControls(");
    assert!(
        init.contains("addEventListener('click'"),
        "durum yalnız tıklamayla sorgulanır"
    );
    for command in [
        "helper_status",
        "register_helper",
        "unregister_helper",
        "scan_system_roots",
        "clean_system_root",
        "empty_trash",
    ] {
        assert!(
            registered_commands().contains(command),
            "{command} kayıtlı olmalı"
        );
    }
}
```

Mevcut iki sözleşme bu görevle bilerek değişir (yeni iki sonuç akışı sayaç verir; Disk Haritası meşgul etiketi biçime bağlanır). `tests/ui_contract.rs`:

Bul (`clean_flows_report_item_and_byte_metrics`):

```rust
        APP_JS.matches("{ metrics: { items:").count(),
        6,
        "6 temizleme akışı sayaç verir"
```

Değiştir:

```rust
        APP_JS.matches("{ metrics: { items:").count(),
        8,
        "6 temizleme akışı + Çöp'ü boşalt + sistem konumu sayaç verir"
```

Bul:

```rust
        5,
        "beş akış taşınan öğe sayısını verir"
```

Değiştir:

```rust
        6,
        "beş akış + sistem konumu taşınan öğe sayısını verir"
```

Bul:

```rust
        APP_JS.matches("bytes: freed } }").count(),
        6,
```

Değiştir:

```rust
        APP_JS.matches("bytes: freed } }").count(),
        8,
```

Bul (`button_states_have_one_rule_set_and_one_state_machine`):

```rust
    assert!(DISKMAP_JS.contains("ui().motion.setButtonBusy(button, true, 'Taşınıyor…')"));
```

Değiştir:

```rust
    assert!(DISKMAP_JS.contains("ui().motion.setButtonBusy(button, true, ui().busyText(mode))"));
```

- [ ] **Step 2: Çalıştır, başarısız olduğunu gör**

Run: `CARGO_INCREMENTAL=0 rtk cargo test --test ui_contract`
Expected: FAIL — 5 yeni test ve 2 güncellenen sözleşme (`index.html id="modalDisposal" içermeli`, `function fillDisposalSelect( bulunamadı`, sayaç 6≠8 …).

- [ ] **Step 3: Onay penceresi (index.html + app.js)**

`ui/index.html` — Bul:

```html
    <div class="relative w-full max-w-lg bg-[#FFF8EC] border-2 border-[#2C3442] rounded-2xl p-6 shadow-[6px_6px_0px_#2C3442] flex flex-col gap-4">
      <!-- Modal Başlık Çubuğu -->
```

Değiştir (yalnız `id="modalCard"` eklenir):

```html
    <div id="modalCard" class="relative w-full max-w-lg bg-[#FFF8EC] border-2 border-[#2C3442] rounded-2xl p-6 shadow-[6px_6px_0px_#2C3442] flex flex-col gap-4">
      <!-- Modal Başlık Çubuğu -->
```

Bul:

```html
      <div id="modalContent" class="flex flex-col gap-3 font-body-md text-body-md text-on-surface">
        <p id="modalDesc" class="leading-relaxed"></p>
```

Değiştir:

```html
      <div id="modalContent" class="flex flex-col gap-3 font-body-md text-body-md text-on-surface">
        <!-- Silme biçimi (app.js fillDisposalSelect): ilk seçenek Ayarlar'daki varsayılan -->
        <div id="modalDisposalRow" hidden>
          <label for="modalDisposal" class="flex items-center justify-between gap-3 p-3 rounded-xl bg-surface-container-lowest border border-[#2C3442]/20">
            <span class="font-label-md text-label-md uppercase font-bold">Silme biçimi</span>
            <select id="modalDisposal" class="bg-[#FFF8EC] border-2 border-[#2C3442] rounded-lg py-1.5 pl-2.5 pr-7 font-label-sm text-label-sm uppercase text-on-surface focus:outline-none cursor-pointer"></select>
          </label>
        </div>
        <p id="modalDesc" class="leading-relaxed"></p>
        <p id="modalIrreversible" hidden role="alert" class="p-3.5 rounded-xl bg-error text-on-primary text-body-sm leading-relaxed font-bold">Bu işlem geri alınamaz. Seçilen öğeler Çöp Sepeti'ne gitmeden silinir.</p>
        <p id="modalSecureNote" hidden class="p-3 rounded-xl bg-surface-container-lowest border border-[#2C3442]/20 text-body-sm text-on-surface-variant leading-relaxed"></p>
```

`ui/app.js` — Bul:

```js
  let modalResolveCallback = null;

  function showConfirmModal({ title, description, warningText = null, details = [], confirmText = 'Onayla ve Çöpe Taşı', cancelText = 'Vazgeç' }) {
    const modal = document.getElementById('confirmModal');
    const titleEl = document.getElementById('modalTitle');
    const descEl = document.getElementById('modalDesc');
    const warnEl = document.getElementById('modalWarningBox');
    const detailsEl = document.getElementById('modalDetails');
    const confirmBtn = document.getElementById('modalConfirmBtn');
    const cancelBtn = document.getElementById('modalCancelBtn');

    if (!modal) return Promise.resolve(true);

    if (titleEl) titleEl.textContent = title;
    if (descEl) descEl.textContent = description;
    if (confirmBtn) confirmBtn.textContent = confirmText;
    if (cancelBtn) cancelBtn.textContent = cancelText;
```

Değiştir:

```js
  let modalResolveCallback = null;
  let modalDisposalActive = false;

  /* Silme biçimi: seçim onay penceresinde yapılır, ilk seçenek Ayarlar'daki
   * varsayılandır. Kalıcı biçimlerde pencere kırmızıya döner ve "geri alınamaz" der. */
  const DISPOSAL_LABELS = { Trash: 'Çöp Sepeti\'ne taşı', Delete: 'Kalıcı sil', SecureDelete: 'Güvenli sil' };
  const DISPOSAL_CONFIRM = { Trash: 'Onayla ve Çöpe Taşı', Delete: 'Kalıcı Olarak Sil', SecureDelete: 'Güvenli Sil' };
  const DISPOSAL_DONE = { Trash: 'Çöp Sepeti\'ne taşındı', Delete: 'kalıcı olarak silindi', SecureDelete: 'güvenli silindi' };
  const DISPOSAL_BUSY = { Trash: 'Taşınıyor…', Delete: 'Siliniyor…', SecureDelete: 'Güvenli siliniyor…' };
  const SECURE_DELETE_NOTE = 'Güvenli silme dosya içeriğinin üzerine sıfır yazar. SSD ve APFS disklerde tam yok etme garanti edilmez: disk eski blokları başka yerde tutabilir. Hassas veriler için FileVault önerilir.';
  let defaultDisposal = 'Trash';

  function setDefaultDisposal(mode) {
    defaultDisposal = DISPOSAL_LABELS[mode] ? mode : 'Trash';
  }

  /** Seçenekleri doldurur: ilk seçenek varsayılan; `allowTrash` false ise Çöp Sepeti yok. */
  function fillDisposalSelect(select, allowTrash = true) {
    const order = [defaultDisposal, ...Object.keys(DISPOSAL_LABELS).filter((mode) => mode !== defaultDisposal)]
      .filter((mode) => allowTrash || mode !== 'Trash');
    select.innerHTML = order.map((mode) => `<option value="${mode}">${DISPOSAL_LABELS[mode]}</option>`).join('');
    select.value = order[0];
  }

  const doneText = (mode) => DISPOSAL_DONE[mode] || DISPOSAL_DONE.Trash;
  const busyText = (mode) => DISPOSAL_BUSY[mode] || DISPOSAL_BUSY.Trash;

  /**
   * `disposal: true` → pencere biçim menüsünü gösterir ve onayda seçilen biçimi
   * ('Trash' | 'Delete' | 'SecureDelete') döndürür; vazgeçte false.
   */
  function showConfirmModal({ title, description, warningText = null, details = [], confirmText = 'Onayla ve Çöpe Taşı', cancelText = 'Vazgeç', disposal = false, allowTrash = true }) {
    const modal = document.getElementById('confirmModal');
    const titleEl = document.getElementById('modalTitle');
    const descEl = document.getElementById('modalDesc');
    const warnEl = document.getElementById('modalWarningBox');
    const detailsEl = document.getElementById('modalDetails');
    const confirmBtn = document.getElementById('modalConfirmBtn');
    const cancelBtn = document.getElementById('modalCancelBtn');
    const disposalRow = document.getElementById('modalDisposalRow');
    const disposalSelect = document.getElementById('modalDisposal');
    const irreversibleEl = document.getElementById('modalIrreversible');
    const secureNoteEl = document.getElementById('modalSecureNote');
    const card = document.getElementById('modalCard');

    if (!modal) return Promise.resolve(disposal ? defaultDisposal : true);

    modalDisposalActive = disposal && !!disposalSelect;
    if (titleEl) titleEl.textContent = title;
    if (cancelBtn) cancelBtn.textContent = cancelText;
    if (disposalRow) disposalRow.hidden = !modalDisposalActive;
    if (secureNoteEl) secureNoteEl.textContent = SECURE_DELETE_NOTE;
    const applyTone = () => {
      const mode = modalDisposalActive ? disposalSelect.value : 'Trash';
      const danger = mode !== 'Trash';
      if (descEl) descEl.textContent = danger ? 'Seçilen öğeler Çöp Sepeti\'ne gitmeden silinecek.' : description;
      if (confirmBtn) {
        confirmBtn.textContent = modalDisposalActive ? DISPOSAL_CONFIRM[mode] : confirmText;
        confirmBtn.classList.toggle('bg-error', danger);
        confirmBtn.classList.toggle('text-on-primary', danger);
        confirmBtn.classList.toggle('bg-primary-container', !danger);
        confirmBtn.classList.toggle('text-on-surface', !danger);
      }
      card?.classList.toggle('border-error', danger);
      card?.classList.toggle('border-[#2C3442]', !danger);
      if (irreversibleEl) irreversibleEl.hidden = !danger;
      if (secureNoteEl) secureNoteEl.hidden = mode !== 'SecureDelete';
    };
    if (modalDisposalActive) {
      fillDisposalSelect(disposalSelect, allowTrash);
      disposalSelect.onchange = applyTone;
    }
    applyTone();
```

(Fonksiyonun geri kalanı — uyarı kutusu, ayrıntılar, açılış, odak — değişmez.)

Bul (`initConfirmModal` → `closeModal`):

```js
      if (modalResolveCallback) {
        modalResolveCallback(result);
        modalResolveCallback = null;
      }
```

Değiştir:

```js
      if (modalResolveCallback) {
        // Biçim menüsü açıksa onay seçilen biçimi döndürür (truthy dize).
        const select = document.getElementById('modalDisposal');
        modalResolveCallback(result && modalDisposalActive && select ? select.value : result);
        modalResolveCallback = null;
      }
```

Bul (`window.MacCareUI`):

```js
    maybeShowTrashAccessHelp,
    motion: MacCareMotion,
  };
```

Değiştir:

```js
    maybeShowTrashAccessHelp,
    doneText,
    busyText,
    motion: MacCareMotion,
  };
```

- [ ] **Step 4: Altı temizlik akışı biçimi iletir**

Her akışta desen aynı: `showConfirmModal({ … })` çağrısına `disposal: true` eklenir, onaydan sonra `const mode = confirmed;`, meşgul etiketi `busyText(mode)`, komuta `mode`, başarı metninde "Çöp Sepeti'ne taşındı" yerine `${doneText(mode)}`.

Genel Bakış (`runOverviewClean`) — Bul:

```js
      details: categories.map((c) => (CATEGORY_INFO[c] ? CATEGORY_INFO[c].title : c)),
      confirmText: 'Onayla ve Çöpe Taşı',
      cancelText: 'Vazgeç'
    });
    if (!confirmed) return;

    MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
    setOverviewBusy(true);
    let res;
    try {
      res = await invokeTauriDetailed('perform_quick_clean', { categories });
```

Değiştir:

```js
      details: categories.map((c) => (CATEGORY_INFO[c] ? CATEGORY_INFO[c].title : c)),
      confirmText: 'Onayla ve Çöpe Taşı',
      cancelText: 'Vazgeç',
      disposal: true
    });
    if (!confirmed) return;
    const mode = confirmed;

    MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
    setOverviewBusy(true);
    let res;
    try {
      res = await invokeTauriDetailed('perform_quick_clean', { categories, mode });
```

Bul:

```js
      if (quoteEl) quoteEl.textContent = `"Harika! ${formatBytes(freed)} alan Çöp Sepeti'ne taşındı."`;
      const heroTitle = document.querySelector('#view-genel-bakis h1');
      if (heroTitle) MacCareMotion.applyStampEffect(heroTitle, 'TEMİZLENDİ');
      showResultMotion(feedbackBtn, true, `Temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
```

Değiştir:

```js
      if (quoteEl) quoteEl.textContent = `"Harika! ${formatBytes(freed)} alan ${doneText(mode)}."`;
      const heroTitle = document.querySelector('#view-genel-bakis h1');
      if (heroTitle) MacCareMotion.applyStampEffect(heroTitle, 'TEMİZLENDİ');
      showResultMotion(feedbackBtn, true, `Temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) ${doneText(mode)}.`, { metrics: { items: moved, bytes: freed } });
```

Hızlı Temizlik (`initQuickCleanControls` → `cleanBtn`) — Bul:

```js
        details: titles,
        confirmText: 'Onayla ve Çöpe Taşı',
        cancelText: 'Vazgeç'
      });
      if (!confirmed) return;

      MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
      setQcBusy(true);
      let res;
      try {
        res = await invokeTauriDetailed('perform_quick_clean', { categories: selected });
```

Değiştir:

```js
        details: titles,
        confirmText: 'Onayla ve Çöpe Taşı',
        cancelText: 'Vazgeç',
        disposal: true
      });
      if (!confirmed) return;
      const mode = confirmed;

      MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
      setQcBusy(true);
      let res;
      try {
        res = await invokeTauriDetailed('perform_quick_clean', { categories: selected, mode });
```

Bul:

```js
        showResultMotion(feedbackBtn, true, `Hızlı temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
```

Değiştir:

```js
        showResultMotion(feedbackBtn, true, `Hızlı temizlik tamamlandı: ${moved} öğe (${formatBytes(freed)}) ${doneText(mode)}.`, { metrics: { items: moved, bytes: freed } });
```

Tarayıcı — Bul:

```js
        }, {})).map((g) => `${g.key}: ${g.count} dosya (${formatBytes(g.bytes)})`),
        confirmText: 'Onayla ve Çöpe Taşı',
        cancelText: 'Vazgeç'
      });
      if (!confirmed) return;

      MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
      setBrowserBusy(true);
      let res;
      try {
        res = await invokeTauriDetailed('clean_browser', { selection });
```

Değiştir:

```js
        }, {})).map((g) => `${g.key}: ${g.count} dosya (${formatBytes(g.bytes)})`),
        confirmText: 'Onayla ve Çöpe Taşı',
        cancelText: 'Vazgeç',
        disposal: true
      });
      if (!confirmed) return;
      const mode = confirmed;

      MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
      setBrowserBusy(true);
      let res;
      try {
        res = await invokeTauriDetailed('clean_browser', { selection, mode });
```

Bul:

```js
        showResultMotion(cleanBtn, true, `Tarayıcı temizliği tamamlandı: ${moved} öğe (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
```

Değiştir:

```js
        showResultMotion(cleanBtn, true, `Tarayıcı temizliği tamamlandı: ${moved} öğe (${formatBytes(freed)}) ${doneText(mode)}.`, { metrics: { items: moved, bytes: freed } });
```

Çift Dosyalar — Bul:

```js
      details,
      confirmText: 'Onayla ve Çöpe Taşı',
      cancelText: 'Vazgeç'
    });
    if (!confirmed) return;

    MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
    setDupBusy(true);
    let res;
    try {
      res = await invokeTauriDetailed('clean_duplicates', { stateId, groups: selection });
```

Değiştir:

```js
      details,
      confirmText: 'Onayla ve Çöpe Taşı',
      cancelText: 'Vazgeç',
      disposal: true
    });
    if (!confirmed) return;
    const mode = confirmed;

    MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
    setDupBusy(true);
    let res;
    try {
      res = await invokeTauriDetailed('clean_duplicates', { stateId, groups: selection, mode });
```

Bul:

```js
      showResultMotion(scanBtn, true, `Kopyalar temizlendi: ${moved} dosya (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
```

Değiştir:

```js
      showResultMotion(scanBtn, true, `Kopyalar temizlendi: ${moved} dosya (${formatBytes(freed)}) ${doneText(mode)}.`, { metrics: { items: moved, bytes: freed } });
```

Fotoğraflar — Bul:

```js
          details: details,
          confirmText: 'Onayla ve Çöpe Taşı',
          cancelText: 'Vazgeç'
        });

        if (!confirmed) return;

        syncCtaPulse(cleanBtn, false);
        MacCareMotion.setButtonBusy(cleanBtn, true, 'Taşınıyor…');
        setPhotosBusy(true);
        let res;
        try {
          res = await invokeTauriDetailed('clean_photos', {
            stateId: currentPhotoStateId,
            selection: selectedIndexes
          });
```

Değiştir:

```js
          details: details,
          confirmText: 'Onayla ve Çöpe Taşı',
          cancelText: 'Vazgeç',
          disposal: true
        });

        if (!confirmed) return;
        const mode = confirmed;

        syncCtaPulse(cleanBtn, false);
        MacCareMotion.setButtonBusy(cleanBtn, true, busyText(mode));
        setPhotosBusy(true);
        let res;
        try {
          res = await invokeTauriDetailed('clean_photos', {
            stateId: currentPhotoStateId,
            selection: selectedIndexes,
            mode
          });
```

Bul:

```js
          showResultMotion(scanBtn, true, `${moved} fotoğraf (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: moved, bytes: freed } });
```

Değiştir:

```js
          showResultMotion(scanBtn, true, `${moved} fotoğraf (${formatBytes(freed)}) ${doneText(mode)}.`, { metrics: { items: moved, bytes: freed } });
```

Disk Haritası (`ui/diskmap.js`, `trashSelected`) — Bul:

```js
      details,
      confirmText: 'Onayla ve Çöpe Taşı',
    });
    if (!confirmed) return;
    ui().motion.setButtonBusy(button, true, 'Taşınıyor…');
    setBusy(true);
    try {
      const res = await ui().invokeTauriDetailed('trash_disk_map_items', { scanId: state.scanId, paths: entries.map((entry) => entry.segments) });
```

Değiştir:

```js
      details,
      confirmText: 'Onayla ve Çöpe Taşı',
      disposal: true,
    });
    if (!confirmed) return;
    const mode = confirmed;
    ui().motion.setButtonBusy(button, true, ui().busyText(mode));
    setBusy(true);
    try {
      const res = await ui().invokeTauriDetailed('trash_disk_map_items', { scanId: state.scanId, paths: entries.map((entry) => entry.segments), mode });
```

Bul:

```js
      ui().showResultMotion(button, (report.movedCount || 0) > 0, `${report.movedCount || 0} öğe Çöp Sepeti'ne taşındı · ${bytes(report.freedBytes)} serbest`,
```

Değiştir:

```js
      ui().showResultMotion(button, (report.movedCount || 0) > 0, `${report.movedCount || 0} öğe ${ui().doneText(mode)} · ${bytes(report.freedBytes)} serbest`,
```

Başarısızlık metinleri ("… taşınamadı") bilerek değişmez: başarısız öğe her biçimde yerinde kalır ve neden `issues[0]`'da görünür.

- [ ] **Step 5: Uygulama kaldırma penceresi**

`ui/index.html` — Bul:

```html
<input id="appLeftoverToggle" type="checkbox" checked class="w-5 h-5 accent-[#4ECDC4] cursor-pointer"> Kalıntıları da Çöp Sepeti'ne taşı</label>
```

Değiştir:

```html
<input id="appLeftoverToggle" type="checkbox" checked class="w-5 h-5 accent-[#4ECDC4] cursor-pointer"> Kalıntıları da temizle</label>
      <label for="appLeftoverDisposal" class="flex items-center justify-between gap-3 font-label-md text-label-md uppercase font-bold text-on-surface">
        <span>Silme biçimi</span>
        <select id="appLeftoverDisposal" class="bg-[#FFF8EC] border-2 border-[#2C3442] rounded-lg py-1.5 pl-2.5 pr-7 font-label-sm text-label-sm uppercase text-on-surface focus:outline-none cursor-pointer"></select>
      </label>
      <p id="appLeftoverIrreversible" hidden role="alert" class="p-3.5 rounded-xl bg-error text-on-primary text-body-sm leading-relaxed font-bold">Bu işlem geri alınamaz. Uygulama ve seçilen kalıntılar Çöp Sepeti'ne gitmeden silinir.</p>
```

`ui/app.js` (`showLeftoverModal`) — Bul:

```js
    toggle.checked = true;
    document.getElementById('appLeftoverToggleRow').hidden = leftovers.items.length === 0;
```

Değiştir:

```js
    toggle.checked = true;
    const disposalSelect = document.getElementById('appLeftoverDisposal');
    const irreversible = document.getElementById('appLeftoverIrreversible');
    const applyTone = () => {
      const danger = !!disposalSelect && disposalSelect.value !== 'Trash';
      if (irreversible) irreversible.hidden = !danger;
      confirmBtn.classList.toggle('bg-error', danger);
      confirmBtn.classList.toggle('text-on-primary', danger);
      confirmBtn.classList.toggle('bg-primary-container', !danger);
    };
    if (disposalSelect) {
      fillDisposalSelect(disposalSelect);
      disposalSelect.onchange = applyTone;
    }
    applyTone();
    document.getElementById('appLeftoverToggleRow').hidden = leftovers.items.length === 0;
```

Bul:

```js
          const focusables = [...modal.querySelectorAll('input, button')].filter((el) => !el.closest('[hidden]'));
```

Değiştir:

```js
          const focusables = [...modal.querySelectorAll('input, select, button')].filter((el) => !el.closest('[hidden]'));
```

Bul:

```js
      confirmBtn.onclick = () => done({ withLeftovers: toggle.checked && leftovers.items.length > 0 });
```

Değiştir:

```js
      confirmBtn.onclick = () => done({
        withLeftovers: toggle.checked && leftovers.items.length > 0,
        mode: disposalSelect ? disposalSelect.value : 'Trash',
      });
```

`uninstallWithLeftovers` — Bul:

```js
    MacCareMotion.setButtonBusy(triggerButton, true, 'Kaldırılıyor…');
    triggerButton.disabled = true;
    const removed = await invokeTauriDetailed('uninstall_apps', { selection: [app.path] });
```

Değiştir:

```js
    const { mode } = confirmed;
    MacCareMotion.setButtonBusy(triggerButton, true, 'Kaldırılıyor…');
    triggerButton.disabled = true;
    const removed = await invokeTauriDetailed('uninstall_apps', { selection: [app.path], mode });
```

Bul:

```js
        indexes: leftovers.items.map((item) => item.index),
      });
```

Değiştir:

```js
        indexes: leftovers.items.map((item) => item.index),
        mode,
      });
```

Bul:

```js
      showResultMotion(anchor, true, extra.moved
        ? `${app.name} ve ${extra.moved} kalıntı (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`
        : `${app.name} (${formatBytes(freed)}) Çöp Sepeti'ne taşındı.`, { metrics: { items: report.moved + extra.moved, bytes: freed } });
```

Değiştir:

```js
      showResultMotion(anchor, true, extra.moved
        ? `${app.name} ve ${extra.moved} kalıntı (${formatBytes(freed)}) ${doneText(mode)}.`
        : `${app.name} (${formatBytes(freed)}) ${doneText(mode)}.`, { metrics: { items: report.moved + extra.moved, bytes: freed } });
```

- [ ] **Step 6: Çöp kartında "Boşalt" ve Sistem konumları kartı**

`ui/index.html` — Bul:

```html
                <span class="font-bold text-on-surface">Not:</span> macOS güvenlik politikası gereği Çöp Sepeti boşaltma işlemi yalnızca Finder üzerinden güvenle yapılabilir. MacCare kalıcı silme yapmaz.
              </div>
```

Değiştir:

```html
                <span class="font-bold text-on-surface">Not:</span> Boşaltma geri alınamaz ve Tam Disk Erişimi ister. Çöp Sepeti klasörünün kendisi kalır.
              </div>
```

Bul (Çöp kartının sonu):

```html
                  <span>Finder'da Aç</span>
                </button>
              </div>
            </div>
          </section>
```

Değiştir:

```html
                  <span>Finder'da Aç</span>
                </button>
                <button id="trashEmptyBtn" type="button" aria-label="Çöp Sepeti'ni onaydan sonra boşalt" class="flex items-center gap-1.5 px-4 py-2.5 rounded-xl bg-error text-on-primary font-label-md uppercase font-bold border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] hover:translate-x-[1px] hover:translate-y-[1px] cursor-pointer">
                  <span class="material-symbols-outlined text-[18px]" aria-hidden="true">delete_forever</span>
                  <span>Boşalt</span>
                </button>
              </div>
            </div>
          </section>

          <!-- Sistem Konumları (yetkili yardımcı): yalnız düğmeyle ölçülür, kendiliğinden taranmaz -->
          <section id="systemRootsCard" class="bg-surface-container-lowest border-2 border-[#2C3442] rounded-2xl p-6 shadow-[3px_3px_0px_#2C3442] flex flex-col gap-4">
            <div class="flex items-center justify-between flex-wrap gap-3 border-b-2 border-[#2C3442]/10 pb-3">
              <div>
                <span class="font-headline-sm text-headline-sm text-on-surface">Sistem konumları</span>
                <span class="font-body-sm text-body-sm text-on-surface-variant block">Sistem önbellekleri, sistem günlükleri ve harici disklerdeki Çöp Sepetleri. Her temizlik yönetici parolası ya da Touch ID ister; yalnız uygulama klasörlerinin içi silinir, macOS bileşenlerine dokunulmaz.</span>
              </div>
              <button id="systemRootsScanBtn" type="button" class="flex items-center gap-1.5 px-4 py-2.5 rounded-xl bg-surface-container-lowest text-on-surface font-label-md uppercase border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] hover:bg-[#FFF8EC] cursor-pointer">
                <span class="material-symbols-outlined text-[18px]" aria-hidden="true">straighten</span>
                <span>Sistem Konumlarını Ölç</span>
              </button>
            </div>
            <ul id="systemRootsList" class="flex flex-col gap-3" aria-live="polite"></ul>
          </section>
```

`ui/app.js` (`initQuickCleanControls`) — Bul:

```js
    QC_CARDS.forEach((c) => {
      document.getElementById(c.check)?.addEventListener('change', updateQcSelection);
```

Değiştir (önüne iki işleyici eklenir; `trashDisplay` aynı fonksiyonun başında tanımlıdır):

```js
    const trashEmptyBtn = document.getElementById('trashEmptyBtn');
    trashEmptyBtn?.addEventListener('click', async () => {
      const confirmed = await showConfirmModal({
        title: 'Çöp Sepeti\'ni Boşalt',
        description: 'Çöp Sepeti\'ndeki tüm öğeler silinecek.',
        disposal: true,
        allowTrash: false,
      });
      if (!confirmed) return;
      const mode = confirmed;
      MacCareMotion.setButtonBusy(trashEmptyBtn, true, busyText(mode));
      const res = await invokeTauriDetailed('empty_trash', { secure: mode === 'SecureDelete' });
      MacCareMotion.setButtonBusy(trashEmptyBtn, false);
      if (!res.ok) {
        maybeShowTrashAccessHelp(ipcErrorMessage(res.error));
        showInvokeError(trashEmptyBtn, res);
        return;
      }
      const report = res.data || {};
      const issues = Array.isArray(report.issues) ? report.issues : [];
      const removed = report.removedCount ?? 0;
      const freed = report.freedBytes ?? 0;
      if (issues.length) {
        showResultMotion(trashEmptyBtn, false, `${removed} öğe ${doneText(mode)}, ${issues.length} öğe silinemedi. İlk sorun: ${issues[0]}`);
      } else {
        if (trashDisplay) trashDisplay.innerHTML = `${formatBytes(0)}`;
        showResultMotion(trashEmptyBtn, true, `Çöp Sepeti boşaltıldı: ${removed} öğe · ${formatBytes(freed)} ${doneText(mode)}.`, { metrics: { items: removed, bytes: freed } });
      }
    });

    // Sistem konumları (Görev 8 sözleşmesi): öğe `{rel, dev, ino}`; `rel` sistem
    // köklerinde `<satıcı>/<öğe>`. `unlistedFolders`: uygulamanın okuyamadığı
    // satıcı klasörleri (seçilemez, ama `bytes` toplamına dahil). `truncatedCount`:
    // 5000 öğe sınırından sonra listelenmeyenler. Temizlik yalnız son taramadaki
    // öğeleri kabul eder; raporun `attempted` öğeleri taramadan düşer.
    let systemRoots = [];
    const systemList = document.getElementById('systemRootsList');
    const systemScanBtn = document.getElementById('systemRootsScanBtn');
    // İşlem sürerken (parola istemi + öğe başına yardımcı çağrısı) ölçme ve diğer
    // "Temizle" düğmeleri kapalı: aynı anda iki yetki/işlem açılmaz.
    const setSystemBusy = (busy) => {
      if (systemScanBtn) systemScanBtn.disabled = busy;
      systemList?.querySelectorAll('[data-system-root-index]').forEach((btn) => {
        const row = systemRoots[Number(btn.dataset.systemRootIndex)];
        btn.disabled = busy || !row || row.needsAdmin || !row.items.length;
      });
    };
    const systemRowNote = (row) => {
      const notes = [];
      if (row.truncatedCount) notes.push(`+${row.truncatedCount} öğe daha listelenmedi`);
      if (row.unlistedFolders) notes.push(`${row.unlistedFolders} klasör okunamadı; içerikleri seçilemez ama toplam boyuta dahildir`);
      if (row.issue) notes.push(row.issue);
      return notes.map((note) => ` · ${escapeHtml(note)}`).join('');
    };
    const renderSystemRoots = () => {
      if (!systemList) return;
      systemList.innerHTML = systemRoots.map((row, index) => {
        const size = row.needsAdmin
          ? '<span class="px-2 py-0.5 rounded-full bg-tertiary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">Yönetici izni gerekli</span>'
          : `<span class="font-bold">${escapeHtml(formatBytes(row.bytes ?? 0))}</span>`;
        const disabled = row.needsAdmin || !row.items.length ? ' disabled' : '';
        return `<li class="flex items-center justify-between gap-3 p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20">
          <div class="min-w-0"><span class="font-bold text-on-surface">${escapeHtml(row.title)}</span>
          <span class="block text-body-sm text-on-surface-variant">${escapeHtml(row.path)} · ${row.items.length} öğe${systemRowNote(row)}</span></div>
          <div class="flex items-center gap-3 shrink-0">${size}
          <button type="button" data-system-root-index="${index}"${disabled} aria-label="${escapeAttr(row.title)} konumunu onaydan sonra temizle" class="maccare-disableable px-4 py-2 rounded-xl bg-error text-on-primary font-label-md uppercase font-bold border-2 border-[#2C3442] shadow-[2px_2px_0px_#2C3442] cursor-pointer">Temizle</button></div>
        </li>`;
      }).join('');
    };
    systemScanBtn?.addEventListener('click', async (event) => {
      const button = event.currentTarget;
      MacCareMotion.setButtonBusy(button, true, 'Ölçülüyor…');
      const res = await invokeTauriDetailed('scan_system_roots');
      MacCareMotion.setButtonBusy(button, false);
      if (!res.ok) {
        showInvokeError(button, res);
        return;
      }
      systemRoots = Array.isArray(res.data) ? res.data : [];
      renderSystemRoots();
    });
    systemList?.addEventListener('click', async (event) => {
      const button = event.target.closest('[data-system-root-index]');
      const row = button && systemRoots[Number(button.dataset.systemRootIndex)];
      if (!row || button.disabled) return;
      // Onay penceresinde TÜM öğeler (#modalDetails kaydırılabilir: max-h-40 overflow-y-auto).
      const details = row.items.map((item) => item.rel);
      if (row.truncatedCount) details.push(`+${row.truncatedCount} öğe daha listelenmedi ve silinmeyecek`);
      const confirmed = await showConfirmModal({
        title: `${row.title} temizlensin mi?`,
        description: `${row.items.length} öğe yönetici yardımcısıyla silinecek. Parola ya da Touch ID istenir; işlem 5 dakikayı aşarsa bir kez daha istenebilir. Güvenli silmede öğe başına 2 dakika sınırı vardır; aşılırsa öğe kısmen silinmiş kalabilir.`,
        details,
        disposal: true,
        allowTrash: false,
      });
      if (!confirmed) return;
      const mode = confirmed;
      setSystemBusy(true);
      MacCareMotion.setButtonBusy(button, true, busyText(mode));
      const res = await invokeTauriDetailed('clean_system_root', { root: row.root, items: row.items, mode });
      MacCareMotion.setButtonBusy(button, false);
      if (!res.ok) {
        setSystemBusy(false);
        showInvokeError(button, res);
        return;
      }
      // Yalnız yardımcıya gönderilip sonuç alan öğeler (`attempted`) sunucu
      // taramasından düştü; durma/iptal yüzünden gönderilmeyenler satırda kalır.
      const report = res.data || {};
      const attempted = Array.isArray(report.attempted) ? report.attempted : [];
      const sameItem = (a, b) => a.rel === b.rel && a.dev === b.dev && a.ino === b.ino;
      row.items = row.items.filter((item) => !attempted.some((done) => sameItem(done, item)));
      renderSystemRoots();
      setSystemBusy(false);
      const skipped = report.skippedCount ?? 0;
      const { moved, freed, failed, issues } = readCleanReport(report);
      if (failed > 0 || skipped > 0 || moved === 0) {
        showResultMotion(button, false, `${moved} öğe ${doneText(mode)}, ${failed} öğe silinemedi, ${skipped} öğe atlandı. İlk sorun: ${issues[0] || 'bilinmiyor'}`);
      } else {
        showResultMotion(button, true, `${moved} öğe · ${formatBytes(freed)} ${doneText(mode)}.`, { metrics: { items: moved, bytes: freed } });
      }
    });

    QC_CARDS.forEach((c) => {
      document.getElementById(c.check)?.addEventListener('change', updateQcSelection);
```

- [ ] **Step 7: Ayarlar — varsayılan biçim ve yardımcı durumu**

`ui/index.html` ("Gizlilik & Depolama" kartı) — Bul:

```html
                <span>Ağ erişimi / telemetri</span>
                <span class="px-2 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">Yok</span>
              </div>
```

Değiştir:

```html
                <span>Ağ erişimi / telemetri</span>
                <span class="px-2 py-0.5 rounded-full bg-secondary-fixed text-on-surface font-label-sm text-label-sm uppercase border border-[#2C3442]">Yok</span>
              </div>
              <label for="prefDefaultDisposal" class="flex items-center justify-between p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20 cursor-pointer gap-3">
                <span>Varsayılan silme biçimi</span>
                <select id="prefDefaultDisposal" class="bg-[#FFF8EC] border-2 border-[#2C3442] rounded-lg py-1.5 pl-2.5 pr-7 font-label-sm text-label-sm uppercase text-on-surface focus:outline-none cursor-pointer">
                  <option value="Trash">Çöp Sepeti'ne taşı</option>
                  <option value="Delete">Kalıcı sil</option>
                  <option value="SecureDelete">Güvenli sil</option>
                </select>
              </label>
              <div class="flex flex-col gap-2 p-3 rounded-xl bg-[#FFF8EC] border border-[#2C3442]/20">
                <span id="helperStatusText" aria-live="polite">Yönetici izni: bilinmiyor</span>
                <div class="flex items-center gap-2 flex-wrap">
                  <button id="helperRefreshBtn" type="button" class="px-3 py-1.5 rounded-lg bg-surface-container-lowest text-on-surface font-label-sm text-label-sm uppercase border-2 border-[#2C3442] cursor-pointer">Durumu yenile</button>
                  <button id="helperRegisterBtn" type="button" class="px-3 py-1.5 rounded-lg bg-primary-container text-on-surface font-label-sm text-label-sm uppercase font-bold border-2 border-[#2C3442] cursor-pointer">İzin ver</button>
                  <button id="helperUnregisterBtn" type="button" class="px-3 py-1.5 rounded-lg bg-surface-container-lowest text-on-surface font-label-sm text-label-sm uppercase border-2 border-[#2C3442] cursor-pointer">İzni kaldır</button>
                </div>
              </div>
```

`ui/app.js` — Bul (DOMContentLoaded başlatma listesinin sonu):

```js
    initSettingsControls();
  });
```

Değiştir:

```js
    initSettingsControls();
    initHelperControls();
  });

  /** Ayarlar → yönetici izni: yalnız düğmelerle sorgulanır/değiştirilir (açılışta istek yok). */
  const HELPER_STATUS_TEXT = {
    enabled: 'Yönetici izni: verildi',
    requiresApproval: 'Yönetici izni: Sistem Ayarları\'nda onay bekliyor',
    notRegistered: 'Yönetici izni: verilmedi',
    notFound: 'Yönetici izni: verilmedi',
  };

  function renderHelperStatus(status) {
    const el = document.getElementById('helperStatusText');
    if (!el || !status) return;
    const base = HELPER_STATUS_TEXT[status.registration] || HELPER_STATUS_TEXT.notRegistered;
    el.textContent = status.issue ? `${base} — ${status.issue}` : base;
  }

  function initHelperControls() {
    [['helperRefreshBtn', 'helper_status', 'Sorgulanıyor…'],
      ['helperRegisterBtn', 'register_helper', 'İsteniyor…'],
      ['helperUnregisterBtn', 'unregister_helper', 'Kaldırılıyor…']].forEach(([id, command, busy]) => {
      const button = document.getElementById(id);
      button?.addEventListener('click', async () => {
        MacCareMotion.setButtonBusy(button, true, busy);
        const res = await invokeTauriDetailed(command);
        MacCareMotion.setButtonBusy(button, false);
        if (!res.ok) {
          showInvokeError(button, res);
          return;
        }
        renderHelperStatus(res.data);
      });
    });
  }
```

Bul (`loadInitialPreferences`):

```js
      renderLocalStatsKpi(prefs);
      // Temayı boot'ta uygula (Ayarlar ekranındaki radyo işaretlemesinden bağımsız)
```

Değiştir:

```js
      renderLocalStatsKpi(prefs);
      setDefaultDisposal(prefs.defaultDisposal);
      // Temayı boot'ta uygula (Ayarlar ekranındaki radyo işaretlemesinden bağımsız)
```

Bul (Ayarlar yükleme):

```js
      if (ignoreHiddenCb) {
        ignoreHiddenCb.checked = !!(currentPrefs.ignoreHiddenFiles ?? currentPrefs.ignore_hidden_files);
      }
```

Değiştir:

```js
      if (ignoreHiddenCb) {
        ignoreHiddenCb.checked = !!(currentPrefs.ignoreHiddenFiles ?? currentPrefs.ignore_hidden_files);
      }
      setDefaultDisposal(currentPrefs.defaultDisposal);
      const disposalPref = document.getElementById('prefDefaultDisposal');
      if (disposalPref) disposalPref.value = defaultDisposal;
```

Bul (Ayarlar kaydetme):

```js
          protectedCookieDomains: currentPrefs?.protectedCookieDomains ?? currentPrefs?.protected_cookie_domains ?? []
        };
```

Değiştir:

```js
          protectedCookieDomains: currentPrefs?.protectedCookieDomains ?? currentPrefs?.protected_cookie_domains ?? [],
          defaultDisposal: document.getElementById('prefDefaultDisposal')?.value || defaultDisposal
        };
```

Bul:

```js
          currentPrefs = updatedPrefs;
          renderLocalStatsKpi(updatedPrefs);
```

Değiştir:

```js
          currentPrefs = updatedPrefs;
          setDefaultDisposal(updatedPrefs.defaultDisposal);
          renderLocalStatsKpi(updatedPrefs);
```

- [ ] **Step 8: Önizleme taslağı**

`tools/ui-preview-stub.js` — Bul:

```js
    async clean_photos({ selection }) { await delay(400); return { movedCount: (selection || []).length, freedBytes: 0, issues: [] }; },
```

Değiştir:

```js
    async clean_photos({ selection }) { await delay(400); return { movedCount: (selection || []).length, freedBytes: 0, issues: [] }; },
    // Güvenlik modeli: biçim (`mode`) taklitte yalnız yankılanır; gerçek silme yok.
    async empty_trash() { await delay(400); return { removedCount: 12, freedBytes: 3 * GB, issues: [] }; },
    helper_status: () => ({ registration: 'notRegistered', reachable: false, version: null, issue: null }),
    async register_helper() { await delay(300); return { registration: 'requiresApproval', reachable: false, version: null, issue: null }; },
    async unregister_helper() { await delay(300); return { registration: 'notRegistered', reachable: false, version: null, issue: null }; },
    async scan_system_roots() {
      await delay(400);
      return [
        { root: 'SystemCaches', title: 'Sistem önbellekleri', path: '/Library/Caches', bytes: null, needsAdmin: true, items: [{ rel: 'com.example.app/Cache.db', dev: 1, ino: 2 }], unlistedFolders: 0, truncatedCount: 0, issue: 'Yönetici izni gerekli' },
        { root: 'SystemLogs', title: 'Sistem günlükleri', path: '/Library/Logs', bytes: 640 * MB, needsAdmin: false, items: [{ rel: 'DiagnosticReports/a.ips', dev: 1, ino: 3 }, { rel: 'Vendor/install.log', dev: 1, ino: 4 }], unlistedFolders: 2, truncatedCount: 0, issue: null },
      ];
    },
    async clean_system_root({ items }) { await delay(400); return { movedCount: (items || []).length, failedCount: 0, skippedCount: 0, freedBytes: 640 * MB, issues: [], attempted: items || [] }; },
```

Taslağın başlık yorumundaki komut listesine "Çöp'ü boşalt, yönetici izni ve sistem konumları" ekleyin. (Uygulama kaldırma komutları taslakta yoktur; o akış yalnız yerel pencerede doğrulanır.)

- [ ] **Step 9: Çalıştır, geçtiğini gör**

```bash
node --check ui/app.js && node --check ui/diskmap.js && node --check tools/ui-preview-stub.js
CARGO_INCREMENTAL=0 rtk cargo test --test ui_contract
rtk cargo test
npx tailwindcss@3.4.17 -c ui/tw.config.js -i ui/tw-input.css -o ui/assets/vendor/tailwind.css --minify
/usr/bin/git diff --stat ui/assets/vendor/tailwind.css
```

Expected: `node --check` sessiz; `ui_contract` dahil tüm takım PASS (worktree kopyasında 675 test); Tailwind yeniden derlemesi yalnız yeni bir sınıf eklendiyse fark üretir (bu görevdeki sınıfların hepsi mevcuttur; fark çıkarsa CSS'e de commit edin — CSS yorumlarına `shadow-[…]` gibi yardımcı benzeri belirteç yazmayın). `npx` ağ isterse ve yoksa son iki komutu atlayın: sınıflar mevcut olduğundan derleme gerekmez.

- [ ] **Step 10: Commit**

```bash
/usr/bin/git add ui/index.html ui/app.js ui/diskmap.js tools/ui-preview-stub.js tests/ui_contract.rs
/usr/bin/git commit -m "feat(ui): choose disposal mode in the confirm dialog, empty Trash, system locations and helper status

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

### Task 10: Kurallar ve belgeler

**Files:**
- Modify: `AGENTS.md:18` ("Move only items …" maddesi), `:20` ("Selected roots …" maddesinden sonra yeni madde)
- Modify: `README.md:52-68` ("Güvenlik modeli"), `:156` ("Kapsam dışı")
- Modify: `docs/feature-map.md:13-14` (ortak kural), `:70-71` ("Kapsam dışı")
- Modify: `Info.plist:8` (`NSAppBundlesUsageDescription` metni)

- [ ] **Step 1: Eski kuralın hâlâ yazılı olduğunu gör (kırmızı)**

Run: `/usr/bin/grep -n "Never permanently delete\|Kalıcı silme yoktur\|Kalıcı silme ve Çöp Sepeti'ni boşaltma\|Hiçbir şey kalıcı olarak silinmez" AGENTS.md README.md docs/feature-map.md Info.plist`
Expected: 4–5 eşleşme (güncellenecek satırlar).

- [ ] **Step 2: AGENTS.md**

Bul:

```markdown
- Move only items the user selected after a separate confirmation. Use the same-device macOS Trash path with exclusive/no-clobber rename.
```

Değiştir (satırın geri kalanı — Trash istisnası, `fstatat`/`faccessat`, dev/ino — aynen kalır; yalnız son cümle değişir):

```markdown
- Clean only items the user selected after a separate confirmation. The user picks the disposal mode explicitly per operation (Trash / permanent delete / secure delete); the default is Trash and the Settings default (`default_disposal`) only preselects the first option. Trash mode uses the same-device macOS Trash path with exclusive/no-clobber rename.
```

Aynı maddenin son cümlesi Bul:

```markdown
Only the Trash size probe may open `~/.Trash`. Never permanently delete, copy-delete, overwrite an existing Trash item.
```

Değiştir:

```markdown
Only the Trash size probe, "Empty Trash" and the K9 status poll `check_full_disk_access` (opens the folder, never lists it) may open `~/.Trash` (all behind the Full Disk Access gate `trash_probe::open_trash`). Never copy-delete or overwrite an existing Trash item. Permanent and secure delete go through `src/eraser.rs` only, after the same identity revalidation as the move (dev/ino + size/mtime), never follow symlinks (a symlink is unlinked itself), never cross devices, and never secure-overwrite a file with more than one hard link. Secure delete must say it cannot guarantee destruction on SSD/APFS.
```

"Selected roots on another device …" maddesinden sonra yeni madde:

```markdown
- Privileged helper (`src/bin/maccare-helper.rs`): touches only the fixed root list in `src/helper_protocol.rs` (`/Library/Caches`, `/Library/Logs`, `/Volumes/<name>/.Trashes/<sender uid>`), never `/System` or `com.apple.*` under the system roots; no scanning, listing or shell; one item per request bound to dev/ino; every connection is authorized from the peer audit token (path `/Applications/MacCare.app/Contents/MacOS/maccare`, valid signature, identifier `com.maccare.desktop`). Tests use fake `PeerVerifier`/`RootOpener`/`HelperTransport`; never run real root operations in tests. Helper status and system-location sizes are queried only by explicit buttons.
```

`## Current handoff` sonuna:

```markdown
- **2026-10-20 — Alt proje 1: güvenlik modeli** (spec: `docs/superpowers/specs/2026-10-20-guvenlik-modeli-kalici-silme-design.md`, plan: `docs/superpowers/plans/2026-10-20-guvenlik-modeli-kalici-silme.md`). `DisposalMode` + `default_disposal`, `src/eraser.rs`, `empty_trash`, `src/helper_protocol.rs`, `src/bin/maccare-helper.rs`, `src/tauri_commands/helper.rs`; biçim menüsü onay penceresinde. Yardımcı kaydı: spike sonucuna göre SMAppService (K6-A) ya da yönetici parolası (K6-B).
```

- [ ] **Step 3: README.md**

"Güvenlik modeli" bölümünde Bul:

```markdown
- macOS'un korumaya aldığı `.app` paketlerinde (App Management) taşıma, Finder
  üzerinden Çöp Sepeti'ne düşer; bu yol da yalnız taşır, kalıcı silmez.
```

Değiştir:

```markdown
- macOS'un korumaya aldığı `.app` paketlerinde (App Management) taşıma, Finder
  üzerinden Çöp Sepeti'ne düşer; bu yol yalnız Çöp Sepeti biçiminde kullanılır.
- Silme biçimini kullanıcı her temizlikte onay penceresinde seçer: Çöp Sepeti'ne taşı
  (varsayılan), Kalıcı sil, Güvenli sil. Kalıcı biçimlerde pencere kırmızıdır ve
  "geri alınamaz" der; öğe silinmeden hemen önce taşımadaki kimlik denetiminden geçer,
  sembolik bağlantının yalnız kendisi silinir, disk sınırı geçilmez.
- Güvenli silme dosyanın üzerine sıfır yazar, diske zorla yazdırır (`F_FULLFSYNC`) ve
  sonra siler. SSD ve APFS'te eski blokların yok edildiği garanti edilmez; FileVault
  önerilir. Birden çok sabit bağlantısı olan dosya güvenli silinmez.
- Çöp'ü boşaltma `~/.Trash` içeriğini siler, klasörü bırakır; Tam Disk Erişimi ister.
- Sistem önbellekleri, sistem günlükleri ve harici disk Çöp Sepetleri root yetkili bir
  yardımcıyla temizlenir. Yardımcı yalnız bu sabit kökleri tanır, tarama/listeleme/kabuk
  çalıştırma yapmaz, her bağlantıda gönderenin kod imzasını ve yolunu doğrular.
  Uygulama ad-hoc imzalı olduğundan imza kimliği sabitlenemez; aynı kullanıcıyla
  çalışan bir sürecin `/Applications/MacCare.app` içeriğini değiştirmesi durumunda
  yardımcı yalnız bu sabit köklerde tek öğe silme ve boyut okuma yapabilir.
```

"Kapsam dışı" bölümünde Bul:

```markdown
- Kalıcı silme, kopyalayıp silme veya mevcut Çöp Sepeti öğesinin üzerine yazma yoktur.
```

Değiştir:

```markdown
- Kopyalayıp silme veya mevcut Çöp Sepeti öğesinin üzerine yazma yoktur; kullanıcının
  seçmediği hiçbir şey silinmez.
```

`README.md` giriş maddesi (satır 10-11) Bul:

```markdown
- Kalıcı silme yoktur: seçilen öğeler ayrı bir onaydan sonra macOS Çöp Sepeti'ne
  taşınır ve Finder'dan geri alınabilir.
```

Değiştir:

```markdown
- Varsayılan Çöp Sepeti'dir: seçilen öğeler ayrı bir onaydan sonra macOS Çöp Sepeti'ne
  taşınır ve Finder'dan geri alınabilir. Kalıcı ve güvenli silme yalnız onay
  penceresinde açıkça seçildiğinde yapılır.
```

- [ ] **Step 4: docs/feature-map.md**

Bul:

```markdown
- Taşıma yalnız seçili öğeleri, ayrı bir onay penceresinden sonra Çöp Sepeti'ne yapar;
  Disk Haritası'nda ≥ 100 öğede ek uyarı gösterilir. Kalıcı silme yoktur.
```

Değiştir:

```markdown
- Temizlik yalnız seçili öğeleri, ayrı bir onay penceresinden sonra yapar; biçim aynı
  pencerede seçilir (Çöp Sepeti varsayılan; Kalıcı sil / Güvenli sil kırmızı onay ve
  "geri alınamaz" ile). Disk Haritası'nda ≥ 100 öğede ek uyarı gösterilir
  (`tests/ui_contract.rs`: `disposal_menu_lives_in_confirm_modal_with_default_first`,
  `every_clean_flow_sends_the_chosen_mode`; `tests/disposal_commands.rs`).
```

Bul:

```markdown
- Kalıcı silme ve Çöp Sepeti'ni boşaltma; Hızlı Temizlik'teki Çöp Sepeti kartı yalnız
  boyut gösterir ve Finder'da açar.
```

Değiştir:

```markdown
- Çöp Sepeti'ni yaşa göre otomatik boşaltma ve zamanlanmış silme (alt proje 2).
- Yardımcıyla tarama; yardımcı yalnız boyut ve tek öğe silme yapar.
```

Hızlı Temizlik satırının (tablo satır 2) "Çöp Sepeti boyutunu ölçme / Finder'da açma" kısmını "Çöp Sepeti boyutunu ölçme / Finder'da açma / boşaltma; Sistem konumları (yardımcı)" yapın ve test sütununa `empty_trash_removes_contents_and_keeps_folder`, `rows_need_admin_when_helper_is_missing_and_list_readable_items` ekleyin.

- [ ] **Step 5: Info.plist**

Bul:

```xml
    <string>MacCare, seçtiğiniz uygulamaları yalnızca Çöp Sepeti'ne taşımak için bu izne ihtiyaç duyar. Hiçbir şey kalıcı olarak silinmez.</string>
```

Değiştir:

```xml
    <string>MacCare, seçtiğiniz uygulamaları onayınızdan sonra seçtiğiniz biçimde (Çöp Sepeti'ne taşıma ya da silme) kaldırmak için bu izne ihtiyaç duyar.</string>
```

- [ ] **Step 6: Doğrula**

Run: `/usr/bin/grep -n "Never permanently delete\|Kalıcı silme yoktur\|Hiçbir şey kalıcı olarak silinmez" AGENTS.md README.md docs/feature-map.md Info.plist; CARGO_INCREMENTAL=0 rtk cargo test --test ui_contract && rtk git diff --check`
Expected: grep çıktısı boş; `ui_contract` PASS (`info_plist_declares_app_management_usage` dahil); `diff --check` temiz.

- [ ] **Step 7: Commit**

```bash
/usr/bin/git add AGENTS.md README.md docs/feature-map.md Info.plist
/usr/bin/git commit -m "docs: document disposal modes, empty Trash and the privileged helper rules

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

### Task 11: Kapanış — kapılar ve görsel doğrulama

**Files:** yok (yalnız doğrulama; bulgu çıkarsa ilgili görevin dosyası düzeltilir ve ayrı commit atılır).

- [ ] **Step 1: Tüm kapılar**

```bash
CARGO_INCREMENTAL=0 rtk cargo test
rtk cargo fmt --check
rtk cargo clippy --all-targets -- -D warnings
rtk git diff --check
node --check ui/app.js && node --check ui/diskmap.js && node --check tools/ui-preview-stub.js
```

Expected: tüm testler PASS (bu planın kopyada ölçülen değeri 675 test / 37 takım; worktree'de başlangıçtaki sayıya +81 civarı); fmt, clippy, diff --check temiz; node sessiz.

- [ ] **Step 2: Web önizleme (taslak IPC) — 1280×800**

Önizleme sunucusu: `.claude/launch.json` "ui-preview-worktree" (`tools/ui-preview-server.py`), adres `http://127.0.0.1:8766/ui/index.html`. Sayfa açılınca taslağı yükleyin:

```js
const s = document.createElement('script'); s.src = '/tools/ui-preview-stub.js'; document.head.appendChild(s);
```

Kontrol listesi (her madde ekran görüntüsüyle):
1. `#hizli-temizlik`: "Taramayı Başlat" → kategori seç → "Temizle": onay penceresinin üstünde "Silme biçimi" menüsü, ilk seçenek "Çöp Sepeti'ne taşı", pencere kenarı koyu (normal). "Kalıcı sil" seçince kenar ve onay düğmesi kırmızı, "Bu işlem geri alınamaz." bandı görünür, açıklama "Seçilen öğeler Çöp Sepeti'ne gitmeden silinecek." olur. "Güvenli sil" seçince SSD/APFS/FileVault notu da görünür. Onay → düğme "Siliniyor…" → sonuç bandı "… kalıcı olarak silindi." Vazgeç/Esc hiçbir komut çağırmaz (`read_network_requests`/konsol: `perform_quick_clean` yok).
2. Çöp kartı: "Boşalt" → menüde yalnız "Kalıcı sil" ve "Güvenli sil" (Çöp yok) → onay → "Çöp Sepeti boşaltıldı: 12 öğe · 3 GB kalıcı olarak silindi." ve boyut "0 B".
3. "Sistem Konumlarını Ölç": iki satır; "Sistem önbellekleri" satırında "Yönetici izni gerekli" rozeti ve devre dışı "Temizle"; "Sistem günlükleri" 640 MB ve etkin "Temizle" → onayda iki girdi listelenir → sonuç "2 öğe · 640 MB …".
4. `#ayarlar`: "Varsayılan silme biçimi" menüsü; "Durumu yenile" → "Yönetici izni: verilmedi"; "İzin ver" → "Yönetici izni: Sistem Ayarları'nda onay bekliyor". Açılışta hiçbir yardımcı komutu çağrılmaz (ağ isteği/konsol yok).
5. `#disk-haritasi`: `window.__MC_STUB__.setScenario('full')` → harita → öğe seç → "Çöp Sepeti'ne taşı" düğmesi → menüde "Kalıcı sil" → sonuç "… kalıcı olarak silindi · … serbest".
6. Karanlık mod (`html.dark`): kırmızı bant ve kırmızı düğme okunur kontrastta.

Önizleme taslağı `get_preferences` için `null` döndüğünden varsayılan her zaman "Çöp Sepeti'ne taşı"dır; varsayılan sırası `fillDisposalSelect` sözleşme testiyle korunur.

- [ ] **Step 3: Web önizleme — 800×600**

`resize_window(800, 600)` ile 1–4. maddeleri tekrarlayın: onay penceresi taşmadan kaydırılabilir, "Silme biçimi" satırı ve kırmızı bant tek sütunda okunur, Çöp kartındaki üç düğme sarılarak sığar, Sistem konumları satırında yol kırpılır (`truncate`), düğme görünür kalır. Bitince `preset: "desktop"`.

- [ ] **Step 4: Yerel pencere (AGENTS.md: yerel arayüz değişikliği)**

```bash
node ~/.npm/_npx/81a0b12969b730e4/node_modules/@tauri-apps/cli/tauri.js build
codesign --verify --deep --strict --verbose=2 target/release/bundle/macos/MacCare.app
```

Paketi `/Applications/MacCare.app` olarak kurun (kullanıcı onayıyla), uygulamayı açın; ekran kaydı izni varsa CUA ile, yoksa kullanıcıdan ekran görüntüsü isteyerek: (a) geçici bir test klasöründe Çift Dosyalar → "Kalıcı sil" akışı, (b) Ayarlar → "İzin ver" → Sistem Ayarları → Giriş Öğeleri'nde MacCare onayı → "Durumu yenile" → "verildi", (c) Hızlı Temizlik → "Sistem Konumlarını Ölç" boyutların geldiğini gösterir. Gerçek `/Library` öğesi silme denemesi **yapılmaz**; yardımcıyla silme yalnız kullanıcı açıkça isterse ve onun seçtiği bir öğeyle yapılır. Gözlenemeyen her madde "doğrulanmadı" diye rapora yazılır (AGENTS.md: egui/web testinden görsel eşlik iddia edilmez).

- [ ] **Step 5: Kapanış notu**

`AGENTS.md` "Current handoff" maddesine kapı sonuçlarını (test sayısı), görsel doğrulamanın hangi maddelerinin yapıldığını ve spike yolunu ekleyin; commit:

```bash
/usr/bin/git add AGENTS.md
/usr/bin/git commit -m "docs(agents): record security-model verification results

Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>"
```

---

## Spec kapsaması (öz inceleme)

| Spec | Görev |
|---|---|
| §3 K1–K2 kalıcı silme yetenekleri (Çöp'ü boşalt, seçilenleri kalıcı sil, güvenli sil, varsayılan) | 2, 3, 4, 5, 9 |
| §3 K3 root konumları → yardımcı | 6, 7, 8 |
| §3 K4 tek onay + kırmızı + "geri alınamaz" | 9 (Adım 3) |
| §3 K5 her diskte güvenli silme + SSD/APFS notu | 3, 9 (`SECURE_DELETE_NOTE`) |
| §3 K6 SMAppService, olmazsa LaunchDaemons | 1, 8 (Adım 7) |
| §4.1 `DisposalMode`, `mode` alanı, `default_disposal` `#[serde(default)]` | 2, 4 |
| §4.2 eraser kapıları (yetenek-göreli, O_NOFOLLOW, dev/ino+boyut/mtime, disk sınırı, unlinkat derinlik öncelikli, sembolik bağlantı yalnız kendisi, sıfır+fsync+unlink) | 3, 4 (`verify` kapanışları mevcut boyut/mtime denetimidir) |
| §4.3 Çöp'ü boşaltma, FDA kapısı, `.Trash` kalır; harici `.Trashes` yardımcıya | 5, 8 |
| §4.4 sabit kök listesi, tarama/listeleme/kabuk yok, tek öğe silme + kök boyutu | 6, 7 |
| §4.5 arayüz (menü, Boşalt, Ayarlar varsayılan + yardımcı durumu, kırmızı onay, SSD notu) | 9 |
| §4.6 AGENTS.md kuralları | 10 |
| §5 veri akışı, sonuç bandı, istatistikte biçim alanı | 4 (P4), 9 |
| §5 protokol (soket, gönderen doğrulama, JSON, `..`/mutlak/NUL reddi, /System reddi, dev/ino, yanıt biçimi, "yönetici izni gerekli") | 6, 7, 8 |
| §6 kısmi başarı + nedenler, güvenli silme yarıda, yardımcı reddi, FDA yok | 3 (hata metinleri), 5, 6 (`yönetici izni geçersiz`), 8, 9 |
| §7 testler (eraser, Çöp'ü boşaltma, protokol + sahte gönderen, tercihler, arayüz sözleşmeleri, web önizleme, spike) | 1, 2, 3, 5, 6, 8, 9, 11 |
| §9 açık konular (soket izni, ad-hoc imza gereksinimi, güncelleme/kaldırma) | Kararlar P9, P10, P13 |

## Açık riskler

- **P10-risk** (ad-hoc imza): kimlik yol + imza tanımlayıcısı + dinamik geçerliliğe dayanır; aynı kullanıcı yetkisindeki bir süreç kullanıcıya ait `/Applications/MacCare.app`'i değiştirirse yardımcıyı sabit köklerde kullanabilir. Developer ID ile tek satırla kapanır.
- **Yarıda kalan klasör silmesi**: `eraser` ilk hatada durur; kalan içerik yerinde kalır (geri alma yok). Özellikle kalıcı biçimde uygulama paketi, root'a ait iç dosyalar yüzünden yarım silinmiş kalabilir; hata metni nedeni gösterir. Gerekirse sonraki adım: klasörü önce aynı üst dizinde gizli bir ada `RENAME_EXCL` ile taşıyıp sonra silmek.
- **Uzun güvenli silme**: istemci okuma zaman aşımı 120 sn; çok büyük bir sistem klasörünün güvenli silmesi aşabilir (yardımcı işi bitirir, arayüz hata gösterir).
- **Spike belirsizliği**: hiçbir birincil kaynak ad-hoc imzalı SMAppService daemon'ını ne yasaklıyor ne garanti ediyor; Görev 8 Adım 7 (K6-B) kodu yerel olarak derlenip testlerle denenmedi, ilk çalıştırma elle onaylanmalı.
- **Tailwind**: yeni sınıf eklenmedi; ileride eklenirse `npx tailwindcss@3.4.17` ağ isteyebilir.

## Spike sonucu

**Seçilen yol: K6-A (`SMAppService.daemon`, ad-hoc imza ile çalışıyor).** 2026-10-20, macOS 26.5, arm64.

- Paket: spike kopyası (5583dfd + Görev 1 Adım 1–4), `tauri build`; `codesign --verify --deep --strict` → valid; ana ikili `com.maccare.desktop` `flags=0x10002(adhoc,runtime)`, yardımcı ad-hoc (Tauri yeniden imzaladı, kimlik bağlayıcı üretimi `maccare-helper-<hash>`), `Contents/Library/LaunchDaemons/com.maccare.helper.plist` `plutil -lint` OK.
- İlk `--spike-register`: `register=Err("Operation not permitted")`, `status=2` (RequiresApproval) — beklenen.
- Kullanıcı Sistem Ayarları → Giriş Öğeleri ve Uzantılar → "Arka planda izin ver" altında MacCare'i açtı; ikinci `--spike-register`: `register=None`, `status=1` (Enabled).
- `launchctl print system/com.maccare.helper`: `managed_by = com.apple.xpc.ServiceManagement`, `program identifier = Contents/MacOS/maccare-helper (mode: 2)`, `parent bundle identifier = com.maccare.desktop`, `runs = 1`, `last exit code = 0`.
- `/var/tmp/maccare-helper-spike.txt` → `euid=0` (launchd yardımcıyı root olarak başlattı).
- Görev 7 için düzeltme: `beforeBundleCommand` düz metin verilince `tauri.conf.json`'ın üst klasöründe çalışıyor; çalışan biçim `{"script": "cargo build --release --bin maccare-helper", "cwd": "."}`. Yardımcıya sabit kimlik için `codesign --force -s - -i com.maccare.helper` eki isteğe bağlı (Tauri yeniden imzalıyor; denenmedi).
- Sonuç: K6-B varyantlarına gerek yok; Görev 7–10 K6-A metniyle uygulanır.

## SDD kayıt defteri

Dal `worktree-alt-proje-1-guvenlik-modeli`. Görev başına commit'ler (eski → yeni):

| Görev | Commit'ler |
|---|---|
| Spec + plan | `7d1c4ac`, `9fffd7c` |
| 1 Spike (K6-A) | `4780736` |
| 2 `DisposalMode` + `default_disposal` | `520e1b5` |
| 3 `src/eraser.rs` | `e3e6e48`, `db438a6`, `4779690`, `baef35f` |
| 4 Temizlik yollarına biçim | `ea2238b`, `d0a106e`, `e270c9e`, `cebe551`, `14814d9` |
| 5 Çöp'ü boşalt | `ec0a365`, `da330fe` |
| 6 Yardımcı protokolü | `ce3d1cd`, `8b02605`, `5583dfd` |
| 7 Yardımcı ikilisi | `8e8ead9`, `c158231` (spec K8), `9024076`, `2d2af7b`, `c0e1350` (spec K8 timeout), `72b89f9` |
| 8 İstemci, kayıt, sistem kökü satırları | `083b23c`, `5973d7f`, `a5f7a94`, `b871324`, `13bee0f` |
| 9 Arayüz + K9 izin penceresi | `3569867`, `99d644d`, `9b7e324` (spec K9), `a4fbabb`, `80c517d` |
| 10 Kurallar ve belgeler | `63296f4`, `b48a020`, `8907069`; belge incelemesi: `9f0e0e4` (test: -60008'de Authorization kısmı atlanır), ardından `docs:` düzeltme commit'i |

Bilinçli sapmalar (inceleme kararlarıyla kabul edildi):

- **Eraser imzası:** `erase(…, verify: impl Fn(&Dir, &OsStr) -> io::Result<Metadata>)`; plandaki `-> io::Result<()>` yerine doğrulanan `lstat` döner ve silmeden hemen önceki `lstat` aynı dev/ino'yu göstermezse "değişmiş" reddi verilir (`4779690`). Ayrıca salt okunur ön denetim (`d0a106e`): tek sorunlu girdi seçili öğenin tamamını reddeder; güvenli silmede seyrek/sıkıştırılmış ve `nlink > 1` dosyalar reddedilir; üzerine yazma `openat(O_NOFOLLOW)` ile (`db438a6`).
- **Ö2 — korunan ağacın üst klasörü:** Disk Haritası'nda korunan bir ağacı içeren üst klasör (ör. `Library/Application Support`) artık her biçimde, Çöp Sepeti dahil, reddedilir (`e270c9e`). Bu, P2'nin "mevcut taşıma davranışı değişmez" ilkesinden bilinçli sapmadır: üst klasörü seçmek korunan ağacı (ör. MacCare deposu, anahtar zinciri) da kapsar; kalıcı biçimde geri alınamaz, Çöp biçiminde de korunan veriyi yerinden taşırdı. Koruma kimlik tabanlı (`cebe551`) ve harf duyarsızdır (`14814d9`).
- **Sistem köklerinde ≥ 2 bileşen:** P12'deki `com.apple*` ilk bileşen reddine ek olarak `SystemCaches`/`SystemLogs` altında üst düzey öğe silinmez (`8b02605`): root'a ait satıcı klasörü silinirse herhangi bir kullanıcı aynı adı yeniden oluşturup bağlantı koyabilir. Uygulama listesi de yalnız satıcı klasörlerinin içini gösterir, grup/herkes yazılabilir klasörleri atlar.
- **K8 (işlem başına parola):** İnceleme sonrası spec'e eklendi (`c158231`): her sistem temizliği işlemi `com.maccare.helper.erase` hakkı için yeni bir `AuthorizationRef` alır, işlem sonunda `DestroyRights`. Kural `timeout 300`, `shared false`; plan/spec'teki ilk `timeout 0` authd'de ön yetkilendirmeyi atlayıp yardımcıda her denetimi süresi dolmuş saydığı için değiştirildi (`c0e1350`). Nonce el sıkışması + istek sonrası denetim jetonu eşitliği (`9024076`); istemci `getpeereid` ile root sunucuyu doğrular (`5973d7f`).
- **K9 (uygulama içi izin penceresi):** Kullanıcı kararıyla spec'e eklendi (`9b7e324`); `#fdaBanner` kaldırıldı, `#permissionModal` + `ui/permission-logic.js` yalnız durum yoklar ve onaylı işlemi sürdürür.
- **P1 — biçim menüsü onay penceresinde:** Spec'teki "ana düğmede menü" yerine tek `showConfirmModal` içinde `#modalDisposal` (uygulama kaldırmada `#appLeftoverDisposal`).
- **Ana düğme etiketleri biçimden bağımsız** (`99d644d`): seçim pencerede yapıldığı için düğme metinleri "Çöp'e taşı" demez; onay metinleri biçime göre kuyruk ekler; yıkıcı pencerede ilk odak "Vazgeç"tedir.
- **Görev 10 arayüz düzeltmeleri** (`63296f4`): izin penceresi klavyeyi `window` yakalama evresinde dinleyip `stopPropagation` yapar (belgedeki Disk Haritası ⌘A dinleyicisi önce kaydedildiği için kabarcık evresinde durdurmak yetmezdi). Boş `#permissionStatus` için `display: none` yerine `margin-top: -1rem`: gizli canlı bölge metinle aynı anda görünür olunca ekran okuyucu okumayabilir (Görev 9 inceleme minör 3).
- **Zaman sınırları:** yardımcı bağlantı başına 120 sn, istemci yanıt bekleme 130 sn; aşımda arayüz olası kısmi silmeyi bildirir.

Doğrulanmadı (Görev 11'e kalır): yerel pencerede parola/Touch ID akışı, gerçek SMAppService kaydı + yardımcıyla uçtan uca sistem konumu temizliği, Tam Disk Erişimi sonrası yeniden açma gereksinimi, kırmızı onay penceresinin yerel compact/wide ve koyu mod görünümü.
