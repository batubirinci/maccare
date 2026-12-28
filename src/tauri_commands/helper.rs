//! Yetkili yardımcı istemcisi: kayıt (SMAppService), durum, sistem kökü
//! satırları ve sistem kökü temizliği. Yardımcıyla konuşma `HelperTransport`,
//! yönetici yetkisi `Authorizer` arkasındadır; testler sahte uygulamalar
//! kullanır, gerçek root işlemi ve parola istemi yoktur.
//!
//! Yetki (spec K8): her sistem temizliği işlemi kendi `AuthorizationRef`'ini
//! alır (parola/Touch ID), dış biçimini o işlemin bütün `erase` isteklerine
//! koyar ve işlem sonunda `DestroyRights` ile bırakır. Dış biçim yalnız
//! yardımcı soketine gider; günlüğe, rapora ve hata metnine yazılmaz.

use std::{
    ffi::{CString, c_char, c_void},
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::{fs::MetadataExt, io::AsRawFd as _, net::UnixStream},
    path::{Path, PathBuf},
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use objc2_foundation::NSString;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use serde::{Deserialize, Serialize};

use crate::{
    helper_protocol::{
        self, AUTH_INVALID, Challenge, ERASE_RULE_MISSING, Envelope, EraseMode, HelperRoot,
        Request, Response,
    },
    model::DisposalMode,
    persistence::{OperationKind, StatsCategory},
};

/// Paket içindeki `Contents/Library/LaunchDaemons/<ad>`.
pub(crate) const PLIST_NAME: &str = "com.maccare.helper.plist";
/// Yardımcının bağlantı izleme süresi (120 sn) önce dolsun: o zaman EOF gelir.
// ponytail: çok büyük bir klasörün güvenli silmesi bu süreyi aşabilir; yardımcı
// işi yarıda bırakır ve istemci "yanıt alınamadı" raporlar.
const REPLY_TIMEOUT: Duration = Duration::from_secs(130);
const NEEDS_ADMIN: &str = "Yönetici izni gerekli";

pub(crate) trait HelperTransport {
    fn call(&self, request: &Request) -> io::Result<Response>;
}

/// İstek gönderildikten sonra yanıt gelmedi (EOF ya da süre): yardımcı işi
/// yarıda bırakmış olabilir.
pub(crate) const REPLY_CUT: &str = "Süre sınırı aşıldı; öğe kısmen silinmiş olabilir.";
/// Bağlantı kuruldu ama Challenge gelmedi (EOF ya da süre): launchd yardımcıyı
/// başlatamıyor. Hata türü `NotConnected`.
pub(crate) const HELPER_NOT_STARTED: &str = "yardımcı başlatılamadı";
/// Challenge bekleme süresi (durum yoklaması takılmasın diye kısa).
// ponytail: tek sabit; yavaş bir soğuk başlatma bunu aşarsa durum bir kez
// "başlatılamıyor" der, yeniden sorgu düzelir.
pub(crate) const CHALLENGE_TIMEOUT: Duration = Duration::from_secs(3);

/// Yardımcı soketi üzerinden nonce el sıkışması + tek istek, tek yanıt (sıra:
/// `helper_protocol` modül belgesi). Bağlanan, okuyan ve yazan aynı süreçtir;
/// bağlantı yanıta dek açık kalır.
pub(crate) struct SocketTransport {
    pub path: PathBuf,
    /// Karşı ucun beklenen uid'i (gerçekte 0). Sahte bir sunucu yetki dış
    /// biçimini çalıp authd'de başka yönetici haklarına kullanmasın diye
    /// tek bayt okunmadan ya da yazılmadan önce `getpeereid` ile denetlenir.
    pub peer_uid: u32,
}

impl SocketTransport {
    pub(crate) fn system() -> Self {
        Self {
            path: PathBuf::from(helper_protocol::SOCKET_PATH),
            peer_uid: 0,
        }
    }
}

impl HelperTransport for SocketTransport {
    fn call(&self, request: &Request) -> io::Result<Response> {
        let stream = UnixStream::connect(&self.path)?;
        let (mut uid, mut gid) = (u32::MAX, u32::MAX);
        // SAFETY: bağlı soket ve iki yazılabilir çıktı.
        if unsafe { libc::getpeereid(stream.as_raw_fd(), &mut uid, &mut gid) } != 0 {
            return Err(io::Error::last_os_error());
        }
        if uid != self.peer_uid {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "yönetici yardımcısının bağlantısına güvenilemedi; hiçbir şey gönderilmedi",
            ));
        }
        // Karşı uç kapandıysa macOS `setsockopt` EINVAL döner; o durumda okuma
        // bloklamaz (EOF), zaman aşımı gereksizdir.
        allow_closed_peer(stream.set_write_timeout(Some(REPLY_TIMEOUT)))?;
        // Challenge yalnız doğrulamayı bekler: kısa süre. launchd soketi tutup
        // yardımcıyı başlatamıyorsa (bayat kayıt) bağlantı kurulur ama hiç gelmez.
        allow_closed_peer(stream.set_read_timeout(Some(CHALLENGE_TIMEOUT)))?;
        let mut reader = BufReader::new(Read::take(&stream, 2 * helper_protocol::MAX_LINE));
        let first = read_line(&mut reader).map_err(|error| match error.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => {
                io::Error::new(io::ErrorKind::NotConnected, HELPER_NOT_STARTED)
            }
            _ => error,
        })?;
        // Gönderen reddi `Challenge` değil, doğrudan son `Response`'tur.
        let Ok(challenge) = serde_json::from_str::<Challenge>(&first) else {
            return parse_response(&first);
        };
        // Yalnız Challenge'dan sonra: yardımcı reddedip kapattıysa macOS
        // `setsockopt` EINVAL döner (yanıt yine de okunmuştur).
        allow_closed_peer(stream.set_read_timeout(Some(REPLY_TIMEOUT)))?;
        let envelope = Envelope {
            nonce: challenge.nonce,
            request: request.clone(),
        };
        let mut line = serde_json::to_string(&envelope).map_err(io::Error::other)?;
        line.push('\n');
        (&stream).write_all(line.as_bytes())?;
        let reply = read_line(&mut reader).map_err(|error| match error.kind() {
            io::ErrorKind::UnexpectedEof | io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => {
                // Yalnız silme yarıda kalmış olabilir; ping/size salt okunur.
                let text = if matches!(request, Request::Erase { .. }) {
                    REPLY_CUT
                } else {
                    "yardımcıdan yanıt alınamadı"
                };
                io::Error::new(io::ErrorKind::TimedOut, text)
            }
            _ => error,
        })?;
        parse_response(&reply)
    }
}

/// macOS: karşı ucu kapanmış sokette `SO_RCVTIMEO`/`SO_SNDTIMEO` EINVAL döner.
/// Okuma o zaman hemen EOF verir, yazma EPIPE: zaman aşımı gerekmez.
fn allow_closed_peer(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.raw_os_error() == Some(libc::EINVAL) => Ok(()),
        other => other,
    }
}

fn read_line(reader: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if !line.ends_with('\n') {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "yardımcı bağlantıyı kapattı",
        ));
    }
    Ok(line)
}

fn parse_response(line: &str) -> io::Result<Response> {
    serde_json::from_str(line).map_err(|_| io::Error::other("yardımcı yanıtı okunamadı"))
}

// --- Yönetici yetkisi -------------------------------------------------------

/// İşlem başına yetki. `Grant` `as_ref()` ile dış biçimin onaltılık metnini
/// verir; düşürülünce yetkiyi bırakır (gerçekte `DestroyRights`).
pub(crate) trait Authorizer {
    type Grant: AsRef<str>;
    /// Yeni başvuru; kullanıcıya parola/Touch ID sorar. Ret ya da iptal: kullanıcıya
    /// gösterilecek neden.
    fn acquire(&self) -> Result<Self::Grant, String>;
}

/// `AuthorizationItem` (SDK `Security/Authorization.h`).
#[repr(C)]
pub(crate) struct AuthorizationItem {
    name: *const c_char,
    value_length: usize,
    value: *mut c_void,
    flags: u32,
}

/// `AuthorizationItemSet` = `AuthorizationRights`.
#[repr(C)]
pub(crate) struct AuthorizationItemSet {
    count: u32,
    items: *mut AuthorizationItem,
}

type AuthorizationRef = *const c_void;
const AUTHORIZATION_FLAG_DEFAULTS: u32 = 0;
const AUTHORIZATION_FLAG_INTERACTION_ALLOWED: u32 = 1 << 0;
const AUTHORIZATION_FLAG_EXTEND_RIGHTS: u32 = 1 << 1;
const AUTHORIZATION_FLAG_DESTROY_RIGHTS: u32 = 1 << 3;
const ERR_AUTHORIZATION_DENIED: i32 = -60005;
const ERR_AUTHORIZATION_CANCELED: i32 = -60006;
const ERR_AUTHORIZATION_INTERACTION_NOT_ALLOWED: i32 = -60007;

/// Yetki hatasının kullanıcıya gösterilen metni.
pub(crate) fn auth_failure_text(status: i32) -> String {
    match status {
        ERR_AUTHORIZATION_DENIED => {
            "Yönetici izni reddedildi (parola yanlış ya da hesap yönetici değil); \
             hiçbir öğe silinmedi."
                .to_owned()
        }
        ERR_AUTHORIZATION_CANCELED => "Yönetici izni verilmedi; hiçbir öğe silinmedi.".to_owned(),
        ERR_AUTHORIZATION_INTERACTION_NOT_ALLOWED => {
            "Yönetici izni istenemedi (parola penceresi açılamadı); hiçbir öğe silinmedi."
                .to_owned()
        }
        other => format!("Yönetici izni alınamadı (hata kodu {other}); hiçbir öğe silinmedi."),
    }
}

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn AuthorizationCreate(
        rights: *const AuthorizationItemSet,
        environment: *const AuthorizationItemSet,
        flags: u32,
        authorization: *mut AuthorizationRef,
    ) -> i32;
    fn AuthorizationCopyRights(
        authorization: AuthorizationRef,
        rights: *const AuthorizationItemSet,
        environment: *const AuthorizationItemSet,
        flags: u32,
        authorized_rights: *mut *mut AuthorizationItemSet,
    ) -> i32;
    fn AuthorizationMakeExternalForm(
        authorization: AuthorizationRef,
        external_form: *mut [u8; 32],
    ) -> i32;
    fn AuthorizationFree(authorization: AuthorizationRef, flags: u32) -> i32;
}

/// Gerçek yetkilendirici: `AuthorizationCreate` → `AuthorizationCopyRights`
/// (`InteractionAllowed | ExtendRights`, PreAuthorize yok) → dış biçim.
pub(crate) struct SecAuthorizer;

/// Canlı `AuthorizationRef`; düşürülünce `DestroyRights` ile bırakılır
/// (başarı, hata, iptal ve panik yollarında). Bilinçli olarak `Debug` yok.
pub(crate) struct SecGrant {
    reference: AuthorizationRef,
    external_form: String,
}

impl AsRef<str> for SecGrant {
    fn as_ref(&self) -> &str {
        &self.external_form
    }
}

impl Drop for SecGrant {
    fn drop(&mut self) {
        // SAFETY: `AuthorizationCreate`'in döndürdüğü başvuru, bir kez bırakılır.
        unsafe { AuthorizationFree(self.reference, AUTHORIZATION_FLAG_DESTROY_RIGHTS) };
    }
}

impl SecGrant {
    /// `AuthorizationCreate(NULL, NULL, Defaults)`: parola sormaz. Dönüşten
    /// sonra her çıkışta başvuru `Drop` ile yok edilir.
    pub(crate) fn create() -> Result<Self, String> {
        let mut reference: AuthorizationRef = std::ptr::null();
        // SAFETY: boş hak/ortam kümesi ve yazılabilir çıktı.
        let created = unsafe {
            AuthorizationCreate(
                std::ptr::null(),
                std::ptr::null(),
                AUTHORIZATION_FLAG_DEFAULTS,
                &mut reference,
            )
        };
        if created != 0 {
            return Err(auth_failure_text(created));
        }
        Ok(Self {
            reference,
            external_form: String::new(),
        })
    }

    /// `AuthorizationMakeExternalForm` → 64 küçük harf onaltılık.
    pub(crate) fn make_external_form(&mut self) -> Result<(), String> {
        let mut form = [0u8; 32];
        // SAFETY: canlı başvuru ve 32 baytlık `AuthorizationExternalForm`.
        let made = unsafe { AuthorizationMakeExternalForm(self.reference, &mut form) };
        if made != 0 {
            return Err(auth_failure_text(made));
        }
        self.external_form = form.iter().map(|byte| format!("{byte:02x}")).collect();
        Ok(())
    }
}

impl Authorizer for SecAuthorizer {
    type Grant = SecGrant;

    fn acquire(&self) -> Result<SecGrant, String> {
        let name = CString::new(helper_protocol::ERASE_RIGHT).map_err(|_| auth_failure_text(0))?;
        let mut grant = SecGrant::create()?;
        let mut item = AuthorizationItem {
            name: name.as_ptr(),
            value_length: 0,
            value: std::ptr::null_mut(),
            flags: 0,
        };
        let rights = AuthorizationItemSet {
            count: 1,
            items: &mut item,
        };
        // SAFETY: canlı başvuru, tek öğeli hak kümesi; `authorized_rights` isteğe bağlı.
        let copied = unsafe {
            AuthorizationCopyRights(
                grant.reference,
                &rights,
                std::ptr::null(),
                AUTHORIZATION_FLAG_INTERACTION_ALLOWED | AUTHORIZATION_FLAG_EXTEND_RIGHTS,
                std::ptr::null_mut(),
            )
        };
        if copied != 0 {
            return Err(auth_failure_text(copied));
        }
        grant.make_external_form()?;
        Ok(grant)
    }
}

// --- Kayıt ve durum ---------------------------------------------------------

pub(crate) const REGISTRATION_ENABLED: &str = "enabled";
pub(crate) const REGISTRATION_REQUIRES_APPROVAL: &str = "requiresApproval";
pub(crate) const REGISTRATION_NOT_REGISTERED: &str = "notRegistered";
pub(crate) const REGISTRATION_NOT_FOUND: &str = "notFound";

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HelperStatusDto {
    /// "enabled" | "requiresApproval" | "notRegistered" | "notFound"
    pub registration: String,
    pub reachable: bool,
    pub version: Option<String>,
    pub issue: Option<String>,
    /// Kayıt "enabled" ama yardımcı başlatılamıyor (uygulama paketi
    /// değiştirildikten sonra bayat SMAppService kaydı): `repair_helper` gerekir.
    pub needs_repair: bool,
}

pub(crate) const STALE_REGISTRATION: &str =
    "Yardımcı başlatılamıyor (uygulama güncellendikten sonra kayıt yenilenmeli).";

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
            if response.rule_ready == Some(false) {
                let rule = format!(
                    "Yardımcıda {ERASE_RULE_MISSING}; sistem konumları temizlenemez. \
                     Yönetici iznini kaldırıp yeniden verin."
                );
                dto.issue = Some(match dto.issue.take() {
                    Some(version) => format!("{version} {rule}"),
                    None => rule,
                });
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
        Err(_) if registration == REGISTRATION_REQUIRES_APPROVAL => {
            dto.issue = Some(
                "Sistem Ayarları'nda onay bekliyor: Giriş Öğeleri ve Uzantılar → \
                 Arka planda izin ver altında MacCare'i açın."
                    .to_owned(),
            );
        }
        // Kayıtlı ama launchd yardımcıyı başlatamıyor (Challenge yok) ya da işi
        // yüklemedi (soket yok): kayıt yenilenmeli. Root olmayan soket onarılmaz.
        Err(error)
            if registration == REGISTRATION_ENABLED
                && matches!(
                    error.kind(),
                    io::ErrorKind::NotConnected
                        | io::ErrorKind::NotFound
                        | io::ErrorKind::ConnectionRefused
                ) =>
        {
            dto.needs_repair = true;
            dto.issue = Some(STALE_REGISTRATION.to_owned());
        }
        Err(error) if registration == REGISTRATION_ENABLED => {
            dto.issue = Some(format!("Yardımcıya bağlanılamadı: {error}"));
        }
        Err(_) => {}
    }
    dto
}

/// `SMAppService.daemon` kayıt işlemleri; testte sahte.
pub(crate) trait DaemonService {
    /// `REGISTRATION_*` adlarından biri.
    fn status(&self) -> &'static str;
    fn register(&self) -> Result<(), String>;
    fn unregister(&self) -> Result<(), String>;
    fn open_login_items(&self);
}

/// Gerçek `SMAppService.daemonServiceWithPlistName(PLIST_NAME)`.
pub(crate) struct SmDaemon;

impl DaemonService for SmDaemon {
    fn status(&self) -> &'static str {
        // SAFETY: salt okunur durum sorgusu.
        registration_name(with_daemon(|service| unsafe { service.status() }))
    }

    fn register(&self) -> Result<(), String> {
        // SAFETY: kullanıcının açık eylemiyle tek kayıt çağrısı.
        with_daemon(|service| unsafe { service.registerAndReturnError() })
            .map_err(|error| error.localizedDescription().to_string())
    }

    fn unregister(&self) -> Result<(), String> {
        // SAFETY: kullanıcının açık eylemiyle kayıt kaldırma.
        with_daemon(|service| unsafe { service.unregisterAndReturnError() })
            .map_err(|error| error.localizedDescription().to_string())
    }

    fn open_login_items(&self) {
        // SAFETY: yalnız Sistem Ayarları'nı açar.
        unsafe { SMAppService::openSystemSettingsLoginItems() };
    }
}

/// Kayıt ister. İlk kayıtta macOS onay ister (`RequiresApproval`, kayıt
/// "Operation not permitted" döner): Giriş Öğeleri ayarları açılır.
pub(crate) fn register_with(
    activity: &HelperActivity,
    daemon: &impl DaemonService,
    transport: &impl HelperTransport,
) -> Result<HelperStatusDto, String> {
    activity.refuse_if_busy()?;
    register_now(daemon, transport)
}

/// Meşguliyet denetimsiz kayıt: onarımın ikinci yarısı, `unregister`'dan sonra
/// başlayan bir ölçüm kaydı silinmiş bırakmasın diye.
fn register_now(
    daemon: &impl DaemonService,
    transport: &impl HelperTransport,
) -> Result<HelperStatusDto, String> {
    let result = daemon.register();
    let status = daemon.status();
    if status == REGISTRATION_REQUIRES_APPROVAL {
        daemon.open_login_items();
    } else if let Err(error) = result
        && status != REGISTRATION_ENABLED
    {
        return Err(format!("Yardımcı kaydedilemedi: {error}"));
    }
    Ok(status_with(status, transport))
}

/// Bayat kaydı yeniler: `unregister` → bekleme → `register` → durum.
///
/// Kaynak: SDK `ServiceManagement.framework/Headers/SMAppService.h`: "If an app
/// updates either the plist or the executable for a LaunchAgent or LaunchDaemon,
/// the SMAppService must be re-registered or it may not launch. It is
/// recommended to also call unregister before re-registering if the executable
/// has been changed." `unregister` "will not wait for the service to be
/// reaped"; Developer Forums 768592: hemen ardından `register` "Operation not
/// permitted" dönebiliyor, ~500 ms bekleme gideriyor. Yeniden kayıt onay
/// isterse Giriş Öğeleri açılır (`register_with`). Önkoşul: kayıt `enabled`
/// (yalnız bayat etkin kayıt onarılır; onay bekleyen ya da kayıtsız serviste
/// `unregister` onayı/kaydı boşuna siler).
// ponytail: sabit bekleme; gerekirse `unregisterWithCompletionHandler` (block2)
// tamamlanmasını bekleyip yeniden denemeye geçilir.
pub(crate) fn repair_with(
    activity: &HelperActivity,
    daemon: &impl DaemonService,
    transport: &impl HelperTransport,
    pause: Duration,
) -> Result<HelperStatusDto, String> {
    activity.refuse_if_busy()?;
    if daemon.status() != REGISTRATION_ENABLED {
        return Err(
            "Yardımcı kaydı onarılamaz: kayıt etkin değil; önce yönetici izni verin.".to_owned(),
        );
    }
    daemon
        .unregister()
        .map_err(|error| format!("Yardımcı kaydı yenilenemedi: {error}"))?;
    std::thread::sleep(pause);
    // Kayıt silindi: bu arada başlayan bir ölçüm olsa da yeniden kaydedilir.
    register_now(daemon, transport)
}

pub(crate) fn unregister_with(
    activity: &HelperActivity,
    daemon: &impl DaemonService,
    transport: &impl HelperTransport,
) -> Result<HelperStatusDto, String> {
    activity.refuse_if_busy()?;
    daemon
        .unregister()
        .map_err(|error| format!("Yardımcı kaldırılamadı: {error}"))?;
    Ok(status_for(activity, daemon, transport))
}

/// Meşgulken yoklama yapılmaz (yardımcı bağlantıları sırayla işler; Challenge
/// gecikir ve kayıt yanlışlıkla bayat sayılırdı).
pub(crate) fn status_for(
    activity: &HelperActivity,
    daemon: &impl DaemonService,
    transport: &impl HelperTransport,
) -> HelperStatusDto {
    let registration = daemon.status();
    if activity.busy() {
        return HelperStatusDto {
            registration: registration.to_owned(),
            issue: Some(CLEAN_BUSY.to_owned()),
            ..HelperStatusDto::default()
        };
    }
    status_with(registration, transport)
}

const REPAIR_PAUSE: Duration = Duration::from_millis(1000);

/// Yardımcıyı meşgul eden süren işlem sayısı (sistem temizliği, sistem konumu
/// ölçümü; iç içe ya da eşzamanlı olabilir). Meşgulken durum yoklaması
/// yapılmaz, kayıt değiştirilmez (unregister çalışan yardımcıyı öldürür).
pub(crate) struct HelperActivity(AtomicUsize);

impl HelperActivity {
    pub(crate) const fn new() -> Self {
        Self(AtomicUsize::new(0))
    }

    pub(crate) fn begin(&self) -> ActivityGuard<'_> {
        self.0.fetch_add(1, Ordering::SeqCst);
        ActivityGuard(self)
    }

    pub(crate) fn busy(&self) -> bool {
        self.0.load(Ordering::SeqCst) > 0
    }

    fn refuse_if_busy(&self) -> Result<(), String> {
        if self.busy() {
            return Err(CLEAN_BUSY.to_owned());
        }
        Ok(())
    }
}

/// Düşürülünce (panik dahil) sayaç bir azalır.
pub(crate) struct ActivityGuard<'a>(&'a HelperActivity);

impl Drop for ActivityGuard<'_> {
    fn drop(&mut self) {
        self.0.0.fetch_sub(1, Ordering::SeqCst);
    }
}

static ACTIVITY: HelperActivity = HelperActivity::new();

pub(crate) const CLEAN_BUSY: &str =
    "Sistem temizliği ya da ölçümü sürüyor; yardımcı durumu işlem bitince sorgulanabilir.";

fn registration_name(status: SMAppServiceStatus) -> &'static str {
    if status == SMAppServiceStatus::Enabled {
        REGISTRATION_ENABLED
    } else if status == SMAppServiceStatus::RequiresApproval {
        REGISTRATION_REQUIRES_APPROVAL
    } else if status == SMAppServiceStatus::NotRegistered {
        REGISTRATION_NOT_REGISTERED
    } else {
        REGISTRATION_NOT_FOUND
    }
}

fn with_daemon<T>(action: impl FnOnce(&SMAppService) -> T) -> T {
    // SAFETY: sabit plist adıyla yalnız nesne oluşturma; paket dışında
    // (cargo run) durum `notFound` olur, çökme olmaz.
    let service =
        unsafe { SMAppService::daemonServiceWithPlistName(&NSString::from_str(PLIST_NAME)) };
    action(&service)
}

/// Salt okunur kayıt durumu. Soketi açmaz, hizmeti uyandırmaz ve yetki kuralını değiştirmez.
pub(crate) fn registration_observation() -> &'static str {
    match SmDaemon.status() {
        REGISTRATION_ENABLED => "Etkin olarak kayıtlı.",
        REGISTRATION_REQUIRES_APPROVAL => "Kullanıcı onayı bekleniyor.",
        REGISTRATION_NOT_REGISTERED => "Kayıtlı değil.",
        _ => "Kayıt bulunamadı veya doğrulanamadı.",
    }
}

/// Ayarlar'daki düğmeler ve izin penceresi çağırır; açılışta çağrılmaz.
#[tauri::command(async)]
pub fn helper_status() -> HelperStatusDto {
    status_for(&ACTIVITY, &SmDaemon, &SocketTransport::system())
}

#[tauri::command(async)]
pub fn register_helper() -> Result<HelperStatusDto, String> {
    register_with(&ACTIVITY, &SmDaemon, &SocketTransport::system())
}

/// Yalnız izin penceresindeki "İzin ver" (durum `needsRepair` iken) çağırır;
/// açılışta ya da taramada kendiliğinden onarım yapılmaz.
#[tauri::command(async)]
pub fn repair_helper() -> Result<HelperStatusDto, String> {
    repair_with(
        &ACTIVITY,
        &SmDaemon,
        &SocketTransport::system(),
        REPAIR_PAUSE,
    )
}

#[tauri::command(async)]
pub fn unregister_helper() -> Result<HelperStatusDto, String> {
    unregister_with(&ACTIVITY, &SmDaemon, &SocketTransport::system())
}

// --- Sistem kökü satırları --------------------------------------------------

/// Silinecek öğe: köke göreli yol ve tarama anındaki kimliği.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemItemDto {
    /// Sistem köklerinde `<satıcı klasörü>/<öğe>`, harici Çöp'te `<öğe>`.
    pub rel: String,
    pub dev: u64,
    pub ino: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemRootDto {
    pub root: HelperRoot,
    pub title: String,
    pub path: String,
    /// Yardımcının ölçtüğü silinebilir toplam; yardımcı yoksa `None`.
    pub bytes: Option<u64>,
    /// Yardımcı yok ya da izin geçersiz: satır temizlenemez.
    pub needs_admin: bool,
    /// Uygulamanın okuyabildiği silinebilir öğeler; onay penceresinde listelenir.
    pub items: Vec<SystemItemDto>,
    /// Uygulamanın okuyamadığı satıcı klasörleri: içerikleri listelenmez
    /// (seçilemez) ama `bytes` toplamına dahildir.
    pub unlisted_folders: usize,
    /// `MAX_ROOT_ITEMS`'tan sonra listelenmeyen öğe sayısı ("+N öğe daha").
    pub truncated_count: usize,
    pub issue: Option<String>,
}

/// Kök başına listelenen en çok öğe (onay penceresi ve IPC boyutu).
pub(crate) const MAX_ROOT_ITEMS: usize = 5000;

/// Son sistem taraması: kök başına kullanıcıya gösterilen öğeler. Temizlik
/// yalnız bunların alt kümesini kabul eder.
static LAST_SYSTEM_SCAN: Mutex<Vec<(HelperRoot, Vec<SystemItemDto>)>> = Mutex::new(Vec::new());

pub(crate) fn remember_system_scan(rows: &[SystemRootDto]) {
    *LAST_SYSTEM_SCAN
        .lock()
        .unwrap_or_else(PoisonError::into_inner) = rows
        .iter()
        .map(|row| (row.root.clone(), row.items.clone()))
        .collect();
}

pub(crate) fn scanned_items(root: &HelperRoot) -> Vec<SystemItemDto> {
    LAST_SYSTEM_SCAN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .find(|(scanned, _)| scanned == root)
        .map(|(_, items)| items.clone())
        .unwrap_or_default()
}

/// Temizlik denenen öğeler taramadan düşer (aynı öğe ikinci kez gönderilmez).
pub(crate) fn forget_scanned(root: &HelperRoot, done: &[SystemItemDto]) {
    for (scanned, items) in LAST_SYSTEM_SCAN
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .iter_mut()
    {
        if scanned == root {
            items.retain(|item| !done.contains(item));
        }
    }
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
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if let Some(trash) = user_trash(&path, uid) {
            roots.push((HelperRoot::ExternalTrash(name), trash));
        }
    }
    roots
}

/// Birimdeki `.Trashes/<uid>`: iki bileşen de bağlantı olmayan gerçek klasör.
pub(crate) fn user_trash(volume: &Path, uid: u32) -> Option<PathBuf> {
    let real_dir = |path: &Path| {
        fs::symlink_metadata(path).is_ok_and(|meta| meta.is_dir() && !meta.file_type().is_symlink())
    };
    let trashes = volume.join(".Trashes");
    let trash = trashes.join(uid.to_string());
    (real_dir(&trashes) && real_dir(&trash)).then_some(trash)
}

/// Her kök için yardımcıdan boyut ister ve okunabilen silinebilir öğeleri listeler.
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
                unlisted_folders: 0,
                truncated_count: 0,
                issue: None,
            };
            match transport.call(&Request::Size { root: root.clone() }) {
                Ok(response) if response.ok => {
                    dto.bytes = response.bytes;
                    dto.needs_admin = false;
                }
                Ok(response) => dto.issue = response.reason,
                Err(_) => dto.issue = Some(NEEDS_ADMIN.to_owned()),
            }
            match list_items(root, path) {
                Ok((mut items, unlisted)) => {
                    // ponytail: tüm adlar sıralanmak için bellekte toplanır
                    // (yalnız iki düzey); çok büyük klasörde akışlı seçim gerekir.
                    dto.truncated_count = items.len().saturating_sub(MAX_ROOT_ITEMS);
                    items.truncate(MAX_ROOT_ITEMS);
                    dto.items = items;
                    dto.unlisted_folders = unlisted;
                }
                Err(error) => {
                    dto.issue.get_or_insert_with(|| {
                        format!("İçerik listelenemedi: {}", super::describe_error(&error))
                    });
                }
            }
            dto
        })
        .collect()
}

/// Yardımcının `erase` kurallarıyla silinebilecek öğeler. Sistem köklerinde
/// üst düzey öğe silinmez: yalnız satıcı klasörlerinin içi listelenir;
/// üst düzey dosyalar, `com.apple*` (büyük-küçük harf duyarsız), grup/herkes
/// yazılabilir klasörler, başka diskler ve bağlantılar atlanır. Okunamayan
/// satıcı klasörleri sayılır. Harici Çöp'te üst düzey girdiler listelenir.
fn list_items(root: &HelperRoot, path: &Path) -> io::Result<(Vec<SystemItemDto>, usize)> {
    let device = fs::symlink_metadata(path)?.dev();
    let mut items = Vec::new();
    let mut unlisted = 0;
    if !matches!(root, HelperRoot::SystemCaches | HelperRoot::SystemLogs) {
        push_children(path, "", device, &mut items)?;
    } else {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let name = entry.file_name();
            let Ok(meta) = fs::symlink_metadata(entry.path()) else {
                continue;
            };
            if !meta.is_dir()
                || meta.dev() != device
                || meta.mode() & 0o022 != 0
                || helper_protocol::is_apple_name(&name)
            {
                continue;
            }
            let Some(name) = name.to_str() else {
                continue;
            };
            if push_children(&entry.path(), &format!("{name}/"), device, &mut items).is_err() {
                unlisted += 1;
            }
        }
    }
    items.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok((items, unlisted))
}

fn push_children(
    dir: &Path,
    prefix: &str,
    device: u64,
    items: &mut Vec<SystemItemDto>,
) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let Ok(meta) = fs::symlink_metadata(entry.path()) else {
            continue;
        };
        // UTF-8 olmayan ad yardımcıya gönderilemez.
        let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if meta.file_type().is_symlink() || meta.dev() != device {
            continue;
        }
        items.push(SystemItemDto {
            rel: format!("{prefix}{name}"),
            dev: meta.dev(),
            ino: meta.ino(),
        });
    }
    Ok(())
}

// --- Sistem kökü temizliği --------------------------------------------------

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemCleanDto {
    pub moved_count: usize,
    pub failed_count: usize,
    /// Hiç denenmeyen öğeler: son taramada olmayanlar ve yetki yenilenemediği
    /// ya da yetki kuralı kurulamadığı için işlem durduktan sonrakiler.
    pub skipped_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
    /// Dosya hatası olmayan bildirimler (ör. istatistik kaydedilemedi); `issues` yalnız dosya hatalarıdır.
    pub notes: Vec<String>,
    /// Yardımcıya gönderilip sonuç alan öğeler (taşınan + başarısız); son
    /// taramadan yalnız bunlar düşer. Arayüz de satırdan yalnız bunları çıkarır.
    pub attempted: Vec<SystemItemDto>,
}

/// Onaylanan öğeleri yardımcıya tek tek sildirir (spec K8). Çöp Sepeti biçimi
/// desteklenmez: root'a ait öğeler kullanıcının Çöp'üne taşınamaz.
///
/// Sıra: `ping` (yardımcı yoksa parola sorulmaz; yardımcı başlarken
/// `ERASE_RIGHT` kuralını kurar, böylece istem tanımlı kurala karşı açılır) →
/// tek yetki → her öğe için `erase`. "yetki geçersiz" yanıtında (kural
/// `timeout=300`) eski yetki bırakılır, işlem başına bir kez yenisi istenir ve
/// aynı öğe yeniden denenir; yine geçersizse ya da kullanıcı iptal ederse işlem
/// durur, kalanlar atlanır. "yetki kuralı kurulamadı" yanıtında yenileme
/// yapılmadan durulur (yeni parola işe yaramaz). `scanned` (son taramada
/// gösterilen öğeler) dışındaki öğeler (rel+dev+ino) hiç gönderilmez.
pub(crate) fn clean_system_root_with<A: Authorizer>(
    home: &Path,
    root: &HelperRoot,
    items: &[SystemItemDto],
    scanned: &[SystemItemDto],
    mode: DisposalMode,
    transport: &impl HelperTransport,
    authorizer: &A,
) -> Result<SystemCleanDto, String> {
    let mode = match mode {
        DisposalMode::Trash => {
            return Err(
                "Sistem konumları Çöp Sepeti'ne taşınamaz; Kalıcı sil ya da Üzerine yazarak sil seçin."
                    .to_owned(),
            );
        }
        DisposalMode::Delete => EraseMode::Delete,
        DisposalMode::SecureDelete => EraseMode::SecureDelete,
    };
    let mut dto = SystemCleanDto::default();
    let (items, unknown): (Vec<_>, Vec<_>) = items.iter().partition(|item| scanned.contains(item));
    for item in unknown {
        dto.skipped_count += 1;
        dto.issues
            .push(format!("{}: taramada olmayan öğe", item.rel));
    }
    if items.is_empty() {
        return Ok(dto);
    }
    match transport.call(&Request::Ping {}) {
        // Kural yoksa her `erase` reddedilir: parola boşuna sorulmaz.
        Ok(response) if response.ok && response.rule_ready == Some(false) => {
            return Err(format!(
                "Yardımcıda {ERASE_RULE_MISSING}; izni kaldırıp yeniden verin. \
                 Hiçbir öğe silinmedi."
            ));
        }
        Ok(response) if response.ok => {}
        Ok(response) => {
            return Err(response
                .reason
                .unwrap_or_else(|| "yönetici izni geçersiz".to_owned()));
        }
        Err(_) => {
            return Err(format!(
                "{NEEDS_ADMIN}: yardımcı kayıtlı değil ya da çalışmıyor; hiçbir öğe silinmedi."
            ));
        }
    }
    // İptal: hiçbir `erase` gönderilmez.
    let mut grant: Option<A::Grant> = Some(authorizer.acquire()?);
    let mut renewed = false;
    let mut sizes = Vec::new();
    'items: for (index, item) in items.iter().enumerate() {
        loop {
            let Some(current) = grant.as_ref() else {
                break 'items;
            };
            let request = Request::Erase {
                root: root.clone(),
                rel: item.rel.clone(),
                dev: item.dev,
                ino: item.ino,
                mode,
                auth: current.as_ref().to_owned(),
            };
            match transport.call(&request) {
                Ok(response) if response.ok => {
                    let freed = response.freed.unwrap_or(0);
                    dto.moved_count += 1;
                    dto.freed_bytes = dto.freed_bytes.saturating_add(freed);
                    sizes.push(freed);
                }
                Ok(response)
                    if matches!(
                        response.reason.as_deref(),
                        Some(AUTH_INVALID | ERASE_RULE_MISSING)
                    ) =>
                {
                    // Eski başvuru yenisi istenmeden önce yok edilir.
                    grant = None;
                    let stop = if response.reason.as_deref() == Some(ERASE_RULE_MISSING) {
                        format!("yardımcıda {ERASE_RULE_MISSING}; izni kaldırıp yeniden verin")
                    } else if renewed {
                        "yönetici izni yenilenemedi".to_owned()
                    } else {
                        renewed = true;
                        match authorizer.acquire() {
                            Ok(fresh) => {
                                grant = Some(fresh);
                                continue;
                            }
                            Err(reason) => reason,
                        }
                    };
                    let left = items.len() - index;
                    dto.skipped_count += left;
                    dto.issues.push(format!("{left} öğe atlandı: {stop}"));
                    break 'items;
                }
                Ok(response) => {
                    dto.failed_count += 1;
                    dto.issues.push(format!(
                        "{}: {}",
                        item.rel,
                        response.reason.unwrap_or_else(|| "reddedildi".to_owned())
                    ));
                }
                // Challenge gelmedi: istek hiç gönderilmedi. Yardımcı başlamıyor;
                // her öğede 3 sn beklenmez, bu ve kalanlar atlanır (taramada kalır).
                Err(error) if error.kind() == io::ErrorKind::NotConnected => {
                    let left = items.len() - index;
                    dto.skipped_count += left;
                    dto.issues
                        .push(format!("{left} öğe atlandı: {HELPER_NOT_STARTED}"));
                    break 'items;
                }
                Err(error) => {
                    dto.failed_count += 1;
                    dto.issues
                        .push(format!("{}: {}", item.rel, super::describe_error(&error)));
                }
            }
            dto.attempted.push((*item).clone());
            break;
        }
    }
    drop(grant);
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
        OperationKind::SystemLocations,
        category,
        disposal,
        &sizes,
        &mut dto.notes,
    );
    Ok(dto)
}

/// Yalnız Hızlı Temizlik'teki "Sistem konumlarını ölç" ile çağrılır.
#[tauri::command(async)]
pub fn scan_system_roots() -> Vec<SystemRootDto> {
    // SAFETY: salt okunur kimlik sorgusu.
    let uid = unsafe { libc::getuid() };
    // Kök başına `size` (20 sn'ye dek) sıralı yardımcıyı meşgul eder.
    let _busy = ACTIVITY.begin();
    let rows = scan_system_roots_with(
        &system_root_paths(Path::new("/Volumes"), uid),
        &SocketTransport::system(),
    );
    remember_system_scan(&rows);
    rows
}

/// `root` `scan_system_roots`'tan geldiği gibi döner; `items` kullanıcının
/// onayladığı öğelerdir. Biçim gelmezse Ayarlar'daki varsayılan kullanılır
/// (varsayılan Çöp Sepeti ise ret).
#[tauri::command(async)]
pub fn clean_system_root(
    root: HelperRoot,
    items: Vec<SystemItemDto>,
    mode: Option<DisposalMode>,
) -> Result<SystemCleanDto, String> {
    let home = super::get_verified_home()?;
    let mode = super::resolve_mode(&home, mode);
    let _busy = ACTIVITY.begin();
    let report = clean_system_root_with(
        &home,
        &root,
        &items,
        &scanned_items(&root),
        mode,
        &SocketTransport::system(),
        &SecAuthorizer,
    )?;
    // Yalnız yardımcıya gönderilip sonuç alan öğeler düşer; ret/iptal (Err) ya da
    // durma yüzünden gönderilmeyenler taramada kalır ve yeniden denenebilir.
    forget_scanned(&root, &report.attempted);
    Ok(report)
}
