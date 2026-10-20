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
    os::unix::{fs::MetadataExt, net::UnixStream},
    path::{Path, PathBuf},
    time::Duration,
};

use objc2_foundation::NSString;
use objc2_service_management::{SMAppService, SMAppServiceStatus};
use serde::{Deserialize, Serialize};

use crate::{
    helper_protocol::{
        self, AUTH_INVALID, Challenge, Envelope, EraseMode, HelperRoot, Request, Response,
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

/// Yardımcı soketi üzerinden nonce el sıkışması + tek istek, tek yanıt (sıra:
/// `helper_protocol` modül belgesi). Bağlanan, okuyan ve yazan aynı süreçtir;
/// bağlantı yanıta dek açık kalır.
pub(crate) struct SocketTransport(pub PathBuf);

impl SocketTransport {
    pub(crate) fn system() -> Self {
        Self(PathBuf::from(helper_protocol::SOCKET_PATH))
    }
}

impl HelperTransport for SocketTransport {
    fn call(&self, request: &Request) -> io::Result<Response> {
        let stream = UnixStream::connect(&self.0)?;
        stream.set_read_timeout(Some(REPLY_TIMEOUT))?;
        stream.set_write_timeout(Some(REPLY_TIMEOUT))?;
        let mut reader = BufReader::new(Read::take(&stream, 2 * helper_protocol::MAX_LINE));
        let first = read_line(&mut reader)?;
        // Gönderen reddi `Challenge` değil, doğrudan son `Response`'tur.
        let Ok(challenge) = serde_json::from_str::<Challenge>(&first) else {
            return parse_response(&first);
        };
        let envelope = Envelope {
            nonce: challenge.nonce,
            request: request.clone(),
        };
        let mut line = serde_json::to_string(&envelope).map_err(io::Error::other)?;
        line.push('\n');
        (&stream).write_all(line.as_bytes())?;
        parse_response(&read_line(&mut reader)?)
    }
}

fn read_line(reader: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if !line.ends_with('\n') {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "yardımcı yanıtı yarım kaldı",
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
struct AuthorizationItem {
    name: *const c_char,
    value_length: usize,
    value: *mut c_void,
    flags: u32,
}

/// `AuthorizationItemSet` = `AuthorizationRights`.
#[repr(C)]
struct AuthorizationItemSet {
    count: u32,
    items: *mut AuthorizationItem,
}

type AuthorizationRef = *const c_void;
const AUTHORIZATION_FLAG_DEFAULTS: u32 = 0;
const AUTHORIZATION_FLAG_INTERACTION_ALLOWED: u32 = 1 << 0;
const AUTHORIZATION_FLAG_EXTEND_RIGHTS: u32 = 1 << 1;
const AUTHORIZATION_FLAG_DESTROY_RIGHTS: u32 = 1 << 3;
const ERR_AUTHORIZATION_CANCELED: i32 = -60006;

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

impl Authorizer for SecAuthorizer {
    type Grant = SecGrant;

    fn acquire(&self) -> Result<SecGrant, String> {
        let failed = |status: i32| match status {
            ERR_AUTHORIZATION_CANCELED => {
                "Yönetici izni verilmedi; hiçbir öğe silinmedi.".to_owned()
            }
            other => format!("Yönetici izni alınamadı (OSStatus {other}); hiçbir öğe silinmedi."),
        };
        let name = CString::new(helper_protocol::ERASE_RIGHT).map_err(|_| failed(0))?;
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
            return Err(failed(created));
        }
        // Buradan sonra her çıkışta başvuru `Drop` ile yok edilir.
        let mut grant = SecGrant {
            reference,
            external_form: String::new(),
        };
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
            return Err(failed(copied));
        }
        let mut form = [0u8; 32];
        // SAFETY: canlı başvuru ve 32 baytlık `AuthorizationExternalForm`.
        let made = unsafe { AuthorizationMakeExternalForm(grant.reference, &mut form) };
        if made != 0 {
            return Err(failed(made));
        }
        grant.external_form = form.iter().map(|byte| format!("{byte:02x}")).collect();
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
        Err(_) if registration == REGISTRATION_REQUIRES_APPROVAL => {
            dto.issue = Some(
                "Sistem Ayarları'nda onay bekliyor: Giriş Öğeleri ve Uzantılar → \
                 Arka planda izin ver altında MacCare'i açın."
                    .to_owned(),
            );
        }
        Err(error) if registration == REGISTRATION_ENABLED => {
            dto.issue = Some(format!("Yardımcıya bağlanılamadı: {error}"));
        }
        Err(_) => {}
    }
    dto
}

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

/// Yalnız Ayarlar'daki "Durumu yenile" ile çağrılır; açılışta çağrılmaz.
#[tauri::command(async)]
pub fn helper_status() -> HelperStatusDto {
    // SAFETY: salt okunur durum sorgusu.
    let status = with_daemon(|service| unsafe { service.status() });
    status_with(registration_name(status), &SocketTransport::system())
}

/// Kayıt ister. İlk kayıtta macOS onay ister (`RequiresApproval`, kayıt
/// "Operation not permitted" döner): Giriş Öğeleri ayarları açılır.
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
    Ok(status_with(
        registration_name(status),
        &SocketTransport::system(),
    ))
}

#[tauri::command(async)]
pub fn unregister_helper() -> Result<HelperStatusDto, String> {
    // SAFETY: kullanıcının açık eylemiyle kayıt kaldırma.
    with_daemon(|service| unsafe { service.unregisterAndReturnError() })
        .map_err(|error| format!("Yardımcı kaldırılamadı: {}", error.localizedDescription()))?;
    Ok(helper_status())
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
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let trash = path.join(".Trashes").join(uid.to_string());
        if fs::symlink_metadata(&trash).is_ok_and(|meta| meta.is_dir()) {
            roots.push((HelperRoot::ExternalTrash(name), trash));
        }
    }
    roots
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
                Ok((items, unlisted)) => {
                    dto.items = items;
                    dto.unlisted_folders = unlisted;
                }
                Err(error) => {
                    dto.issue
                        .get_or_insert_with(|| format!("İçerik listelenemedi: {error}"));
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
    /// Yetki yenilenemediği için hiç denenmeyen (ya da yeniden denenemeyen) öğeler.
    pub skipped_count: usize,
    pub freed_bytes: u64,
    pub issues: Vec<String>,
}

/// Onaylanan öğeleri yardımcıya tek tek sildirir (spec K8). Çöp Sepeti biçimi
/// desteklenmez: root'a ait öğeler kullanıcının Çöp'üne taşınamaz.
///
/// Sıra: `ping` (yardımcı yoksa parola sorulmaz; yardımcı başlarken
/// `ERASE_RIGHT` kuralını kurar, böylece istem tanımlı kurala karşı açılır) →
/// tek yetki → her öğe için `erase`. "yetki geçersiz" yanıtında (kural
/// `timeout=300`) eski yetki bırakılır, işlem başına bir kez yenisi istenir ve
/// aynı öğe yeniden denenir; yine geçersizse ya da kullanıcı iptal ederse işlem
/// durur, kalanlar atlanır.
pub(crate) fn clean_system_root_with<A: Authorizer>(
    home: &Path,
    root: &HelperRoot,
    items: &[SystemItemDto],
    mode: DisposalMode,
    transport: &impl HelperTransport,
    authorizer: &A,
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
    if items.is_empty() {
        return Ok(dto);
    }
    match transport.call(&Request::Ping {}) {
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
                Ok(response) if response.reason.as_deref() == Some(AUTH_INVALID) => {
                    // Eski başvuru yenisi istenmeden önce yok edilir.
                    grant = None;
                    let stop = if renewed {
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
                    dto.skipped_count = items.len() - index;
                    dto.issues
                        .push(format!("{} öğe atlandı: {stop}", dto.skipped_count));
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
                Err(error) => {
                    dto.failed_count += 1;
                    dto.issues.push(format!(
                        "{}: yardımcıdan yanıt alınamadı ({error})",
                        item.rel
                    ));
                }
            }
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
        OperationKind::QuickClean,
        category,
        disposal,
        &sizes,
        &mut dto.issues,
    );
    Ok(dto)
}

/// Yalnız Hızlı Temizlik'teki "Sistem konumlarını ölç" ile çağrılır.
#[tauri::command(async)]
pub fn scan_system_roots() -> Vec<SystemRootDto> {
    // SAFETY: salt okunur kimlik sorgusu.
    let uid = unsafe { libc::getuid() };
    scan_system_roots_with(
        &system_root_paths(Path::new("/Volumes"), uid),
        &SocketTransport::system(),
    )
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
    clean_system_root_with(
        &home,
        &root,
        &items,
        mode,
        &SocketTransport::system(),
        &SecAuthorizer,
    )
}
