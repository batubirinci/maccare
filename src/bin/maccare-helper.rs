//! MacCare yetkili yardımcısı (root LaunchDaemon). launchd soketi açar ve
//! bağlantı geldiğinde başlatır; yardımcı her bağlantıda gönderenin denetim
//! jetonundan yönetici üyeliğini ve kod imzasını doğrular, nonce el sıkışmasıyla
//! isteği doğrulanan sürece bağlar (bkz. `helper_protocol` modül belgesi),
//! yalnız sabit köklerde tek öğe siler ya da kök boyutu döner. Tarama,
//! listeleme ve kabuk çalıştırma yoktur.
//!
//! Günlük: plist'te `StandardErrorPath` bilinçli olarak yoktur; `eprintln!`
//! satırları atılır. Root sürecin dosyaya yazdığı günlük, 0666 sokete her
//! kullanıcının bağlanabilmesiyle diski doldurmaya açık olurdu.
// ponytail: tanı günlüğü yok; gerekirse `os_log` (sistem günlüğü, hız
// sınırlı) FFI'ı eklenir.

// Uygulamanın kullandığı `erase_entry` burada kullanılmaz.
#[allow(dead_code)]
#[path = "../eraser.rs"]
mod eraser;
// İstemci tarafı sabitleri (SOCKET_PATH) yalnız uygulamada kullanılır.
#[allow(dead_code)]
#[path = "../helper_protocol.rs"]
mod helper_protocol;

use std::{
    ffi::{CStr, OsStr, c_char, c_int, c_void},
    io,
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            ffi::OsStrExt,
            net::{UnixListener, UnixStream},
        },
    },
    path::PathBuf,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::Duration,
};

use core_foundation_sys::{
    base::{CFGetTypeID, CFIndex, CFRelease, CFTypeRef, kCFAllocatorDefault},
    data::{CFDataCreate, CFDataGetBytePtr, CFDataGetLength},
    dictionary::{
        CFDictionaryCreate, CFDictionaryGetTypeID, CFDictionaryGetValue, CFDictionaryRef,
        kCFTypeDictionaryKeyCallBacks, kCFTypeDictionaryValueCallBacks,
    },
    propertylist::{
        CFPropertyListCreateData, CFPropertyListCreateWithData, kCFPropertyListImmutable,
        kCFPropertyListXMLFormat_v1_0,
    },
    string::{
        CFStringCreateWithBytes, CFStringGetCString, CFStringGetTypeID, CFStringRef,
        kCFStringEncodingUTF8,
    },
    url::{CFURLGetFileSystemRepresentation, CFURLGetTypeID},
};
use helper_protocol::{Peer, PeerVerifier, SystemRoots, Token};
use plist::{Dictionary, Value};

/// Bağlantı yoksa bu süre sonunda çıkılır; launchd sonraki bağlantıda yeniden başlatır.
const IDLE_EXIT: Duration = Duration::from_secs(30);
/// Tek bağlantının toplam süresi. Askıdaki bir ağ/FUSE biriminde `open_child`
/// ya da `erase` sonsuza dek bekleyebilir; süre aşılınca süreç çıkar ve
/// launchd sonraki bağlantıda temiz bir süreç başlatır.
// ponytail: tek sabit süre; yavaş bir diskte çok büyük bir güvenli silme bu
// süreyi aşarsa yarıda kesilir (kısmen üzerine yazılmış, silinmemiş dosyalar
// kalır). Gerekirse `erase` ilerledikçe süreyi uzatan bir nabız eklenir.
const CONNECTION_LIMIT: Duration = Duration::from_secs(120);
/// Yerel `admin` grubu.
const ADMIN_GID: u32 = 80;
/// `ERASE_RIGHT`, C dizgisi olarak (eşliği test sınar).
const ERASE_RIGHT_C: &CStr = c"com.maccare.helper.erase";

/// `audit_token_t`; libbsm işlevleri değerle alır.
#[repr(C)]
#[derive(Clone, Copy)]
struct AuditToken {
    val: Token,
}

unsafe extern "C" {
    fn launch_activate_socket(name: *const c_char, fds: *mut *mut c_int, cnt: *mut usize) -> c_int;
    // <membership.h> (libSystem): başarıda 0 döner.
    fn mbr_uid_to_uuid(uid: u32, uu: *mut u8) -> c_int;
    fn mbr_gid_to_uuid(gid: u32, uu: *mut u8) -> c_int;
    fn mbr_check_membership(user: *const u8, group: *const u8, is_member: *mut c_int) -> c_int;
}

#[link(name = "bsm")]
unsafe extern "C" {
    fn audit_token_to_euid(token: AuditToken) -> u32;
}

/// `AuthorizationItem` (SDK `Security/Authorization.h`).
#[repr(C)]
struct AuthorizationItem {
    name: *const c_char,
    value_length: usize,
    value: *mut c_void,
    flags: u32,
}

/// `AuthorizationItemSet` = `AuthorizationRights` = `AuthorizationEnvironment`.
#[repr(C)]
struct AuthorizationItemSet {
    count: u32,
    items: *mut AuthorizationItem,
}

type AuthorizationRef = *const c_void;
/// `kAuthorizationFlagExtendRights`; `InteractionAllowed` (1 << 0) bilinçli
/// olarak yok: root yardımcı parola sormaz, istemcinin aldığı yetkiyi denetler.
const AUTHORIZATION_FLAG_EXTEND_RIGHTS: u32 = 1 << 1;
const AUTHORIZATION_FLAG_DEFAULTS: u32 = 0;
/// `errAuthorizationDenied`: `AuthorizationRightGet` için "tanım yok".
const ERR_AUTHORIZATION_DENIED: i32 = -60005;

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn AuthorizationCreate(
        rights: *const AuthorizationItemSet,
        environment: *const AuthorizationItemSet,
        flags: u32,
        authorization: *mut AuthorizationRef,
    ) -> i32;
    fn AuthorizationCreateFromExternalForm(
        external_form: *const [u8; 32],
        authorization: *mut AuthorizationRef,
    ) -> i32;
    fn AuthorizationCopyRights(
        authorization: AuthorizationRef,
        rights: *const AuthorizationItemSet,
        environment: *const AuthorizationItemSet,
        flags: u32,
        authorized_rights: *mut *mut AuthorizationItemSet,
    ) -> i32;
    fn AuthorizationFree(authorization: AuthorizationRef, flags: u32) -> i32;
    fn AuthorizationRightGet(right_name: *const c_char, definition: *mut CFDictionaryRef) -> i32;
    fn AuthorizationRightSet(
        authorization: AuthorizationRef,
        right_name: *const c_char,
        definition: CFTypeRef,
        description_key: CFStringRef,
        bundle: *const c_void,
        locale_table_name: CFStringRef,
    ) -> i32;
}

/// Kimlik bilgisinin geçerlilik süresi (sn). 0 olamaz: authd `timeout = 0`
/// kuralda PreAuthorize'ı parola sormadan başarılı döndürür (engine.m
/// "authorization that timeout immediately cannot be preauthorized") ve
/// yardımcıdaki denetimde `now - creation > timeout` her zaman doğrudur
/// (engine.m `_evaluate_credential_for_rule`); yetki hiç geçmezdi. İstemci
/// her işlemde yeni bir `AuthorizationRef` ile parola/Touch ID ister;
/// `shared = false` olduğundan kimlik bilgisi başka başvurulara geçmez.
const ERASE_RULE_TIMEOUT: i64 = 300;

/// `ERASE_RIGHT` kuralı: `security authorizationdb read
/// authenticate-admin-nonshared` ile aynı anahtarlar, farkla `timeout`
/// (`ERASE_RULE_TIMEOUT`). `allow-root = false`: authd bu anahtarda yetkiyi
/// OLUŞTURAN sürecin uid'ine bakar (engine.m: "Creator of authorization has
/// uid == 0, granting right"); false iken root bir sürecin oluşturduğu
/// başvuru da parola/Touch ID ile alınmış kimlik bilgisi ister.
/// Kural adı yerine sözlük: `rule = authenticate-admin` devretmek, o paylaşımlı
/// sistem kuralının değişmesine bağlı kalırdı.
/// Kaynak: SDK `Security/AuthorizationDB.h` (`AuthorizationRightSet` tanımı
/// "a CFDictionary containing keys defining one", `kAuthorizationComment`,
/// `kAuthorizationRuleClassAllow`); authd `engine.m`, `rule.c`.
fn erase_rule() -> Dictionary {
    let mut rule = Dictionary::new();
    rule.insert("class".to_owned(), Value::String("user".to_owned()));
    rule.insert("group".to_owned(), Value::String("admin".to_owned()));
    rule.insert(
        "timeout".to_owned(),
        Value::Integer(ERASE_RULE_TIMEOUT.into()),
    );
    rule.insert("shared".to_owned(), Value::Boolean(false));
    rule.insert("authenticate-user".to_owned(), Value::Boolean(true));
    rule.insert("allow-root".to_owned(), Value::Boolean(false));
    rule.insert("session-owner".to_owned(), Value::Boolean(false));
    rule.insert("version".to_owned(), Value::Integer(1.into()));
    rule.insert(
        "comment".to_owned(),
        Value::String("MacCare yardımcısı: sistem konumlarında öğe silme.".to_owned()),
    );
    rule
}

/// Güvenlik anahtarları birebir beklenen değerde mi; bilinmeyen anahtar
/// (ör. `rule` devri, `k-of-n`, `mechanisms`, `entitled`) varsa eşleşmez.
/// Yok sayılanlar authd'nin `rule_copy_to_cfobject` (rule.c) çıktısındaki
/// değerlendirmeyi etkilemeyen alanlardır: açıklama, zaman damgaları, sürüm,
/// `tries` (user sınıfında her zaman), açıklama metninden `default-prompt`,
/// `default-button`, ekleyen sürecin `identifier`/`requirement`'ı (engine.m
/// değerlendirmede kullanmaz).
fn erase_rule_matches(actual: &Dictionary) -> bool {
    const SECURITY: [&str; 7] = [
        "class",
        "group",
        "timeout",
        "shared",
        "authenticate-user",
        "allow-root",
        "session-owner",
    ];
    const IGNORED: [&str; 9] = [
        "comment",
        "created",
        "modified",
        "version",
        "tries",
        "default-prompt",
        "default-button",
        "identifier",
        "requirement",
    ];
    let expected = erase_rule();
    SECURITY
        .iter()
        .all(|key| actual.get(key).is_some() && actual.get(key) == expected.get(key))
        && actual
            .keys()
            .all(|key| SECURITY.contains(&key.as_str()) || IGNORED.contains(&key.as_str()))
}

/// Yetki DB'sinde `ERASE_RIGHT` beklenen kural değilse (yok, ya da biri
/// `config.add.` ile — herkes ekleyebilir — gevşek bir tanım koymuşsa)
/// beklenen kuralı yazar. Değiştirmek `config.modify.` ister: yönetici
/// parolası ya da root; yardımcı root olduğu için kendi `AuthorizationCreate`
/// başvurusu yeter.
fn ensure_erase_rule() -> io::Result<()> {
    let name = ERASE_RIGHT_C;
    let mut current: CFDictionaryRef = std::ptr::null();
    // SAFETY: NUL sonlu ad; dönen sözlük +1'dir ve `Owned` bırakır.
    let found = unsafe { AuthorizationRightGet(name.as_ptr(), &mut current) };
    let current = Owned(current.cast());
    match found {
        0 if dictionary_to_plist(current.0).is_some_and(|rule| erase_rule_matches(&rule)) => {
            return Ok(());
        }
        0 => eprintln!("maccare-helper: silme yetkisi kuralı beklenen değil; yeniden yazılıyor"),
        ERR_AUTHORIZATION_DENIED => {}
        other => status(other, "AuthorizationRightGet")?,
    }
    let definition = plist_to_cf(&Value::Dictionary(erase_rule()))?;
    let prompt = "MacCare sistem konumlarındaki seçili öğeleri silmek istiyor.";
    // SAFETY: CF/Authorization çağrıları; +1 nesneler `Owned` ile, başvuru
    // `AuthorizationFree` ile bırakılır.
    unsafe {
        let description = Owned(
            CFStringCreateWithBytes(
                kCFAllocatorDefault,
                prompt.as_ptr(),
                prompt.len() as CFIndex,
                kCFStringEncodingUTF8,
                0,
            )
            .cast(),
        );
        if description.0.is_null() {
            return Err(io::Error::other("CFStringCreateWithBytes başarısız"));
        }
        let mut authorization: AuthorizationRef = std::ptr::null();
        status(
            AuthorizationCreate(
                std::ptr::null(),
                std::ptr::null(),
                AUTHORIZATION_FLAG_DEFAULTS,
                &mut authorization,
            ),
            "AuthorizationCreate",
        )?;
        let result = AuthorizationRightSet(
            authorization,
            name.as_ptr(),
            definition.0,
            description.0.cast(),
            std::ptr::null(),
            std::ptr::null(),
        );
        AuthorizationFree(authorization, AUTHORIZATION_FLAG_DEFAULTS);
        status(result, "AuthorizationRightSet")
    }
}

/// CF sözlüğü → XML → `plist::Dictionary`; sözlük değilse `None`.
fn dictionary_to_plist(dictionary: CFTypeRef) -> Option<Dictionary> {
    // SAFETY: boş olmayan, tür denetimli CF nesnesi; dönen veri +1'dir.
    unsafe {
        if dictionary.is_null() || CFGetTypeID(dictionary) != CFDictionaryGetTypeID() {
            return None;
        }
        let data = Owned(
            CFPropertyListCreateData(
                kCFAllocatorDefault,
                dictionary,
                kCFPropertyListXMLFormat_v1_0,
                0,
                std::ptr::null_mut(),
            )
            .cast(),
        );
        if data.0.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(
            CFDataGetBytePtr(data.0.cast()),
            CFDataGetLength(data.0.cast()) as usize,
        );
        Value::from_reader(io::Cursor::new(bytes))
            .ok()?
            .into_dictionary()
    }
}

/// `plist::Value` → XML → CF özellik listesi (+1, `Owned`).
fn plist_to_cf(value: &Value) -> io::Result<Owned> {
    let mut xml = Vec::new();
    value.to_writer_xml(&mut xml).map_err(io::Error::other)?;
    // SAFETY: tampon çağrı boyunca canlı; dönen nesneler +1'dir.
    unsafe {
        let data =
            Owned(CFDataCreate(kCFAllocatorDefault, xml.as_ptr(), xml.len() as CFIndex).cast());
        if data.0.is_null() {
            return Err(io::Error::other("CFDataCreate başarısız"));
        }
        let list = CFPropertyListCreateWithData(
            kCFAllocatorDefault,
            data.0.cast(),
            kCFPropertyListImmutable,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        );
        if list.is_null() {
            return Err(io::Error::other("özellik listesi oluşturulamadı"));
        }
        Ok(Owned(list))
    }
}

/// İstemcinin dış biçimi `ERASE_RIGHT`'ı etkileşimsiz veriyor mu.
fn check_external_form(external_form: &[u8; 32]) -> Result<(), String> {
    let mut item = AuthorizationItem {
        name: ERASE_RIGHT_C.as_ptr(),
        value_length: 0,
        value: std::ptr::null_mut(),
        flags: 0,
    };
    let rights = AuthorizationItemSet {
        count: 1,
        items: &mut item,
    };
    // SAFETY: 32 baytlık dış biçim; yığındaki öğe kümesi çağrı boyunca canlı;
    // başvuru `AuthorizationFree` ile (haklar yok edilmeden) bırakılır.
    unsafe {
        let mut authorization: AuthorizationRef = std::ptr::null();
        let created = AuthorizationCreateFromExternalForm(external_form, &mut authorization);
        if created != 0 {
            return Err(format!(
                "yönetici izni belgesi okunamadı (hata kodu {created})"
            ));
        }
        let copied = AuthorizationCopyRights(
            authorization,
            &rights,
            std::ptr::null(),
            AUTHORIZATION_FLAG_EXTEND_RIGHTS,
            std::ptr::null_mut(),
        );
        AuthorizationFree(authorization, AUTHORIZATION_FLAG_DEFAULTS);
        if copied != 0 {
            return Err(format!("yönetici izni doğrulanamadı (hata kodu {copied})"));
        }
    }
    Ok(())
}

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecGuestAttributeAudit: CFStringRef;
    static kSecCodeInfoIdentifier: CFStringRef;
    static kSecCodeInfoMainExecutable: CFStringRef;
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
    fn SecCodeCopySigningInformation(
        static_code: *const c_void,
        flags: u32,
        information: *mut CFDictionaryRef,
    ) -> i32;
}

/// `uid` yerel `admin` grubunun (gid 80) üyesi mi; iç içe gruplar dahil
/// (`mbr_check_membership` dizin hizmetini sorar). Herhangi bir çağrı
/// başarısızsa yönetici sayılmaz.
fn is_admin(uid: u32) -> bool {
    let mut user = [0u8; 16];
    let mut group = [0u8; 16];
    let mut member: c_int = 0;
    // SAFETY: 16 baytlık `uuid_t` tamponları ve geçerli çıktı işaretçisi.
    let ok = unsafe {
        mbr_uid_to_uuid(uid, user.as_mut_ptr()) == 0
            && mbr_gid_to_uuid(ADMIN_GID, group.as_mut_ptr()) == 0
            && mbr_check_membership(user.as_ptr(), group.as_ptr(), &mut member) == 0
    };
    ok && member == 1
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
            "{what} başarısız (hata kodu {code})"
        )))
    }
}

/// `LOCAL_PEERTOKEN` denetim jetonu → yönetici üyeliği → SecCode. Jeton PID
/// yeniden kullanımını kapatır; `getsockopt` anındaki süreci gösterdiği için
/// exec yarışını `serve_connection`'daki nonce + yeniden okuma kapatır.
#[derive(Clone, Copy)]
struct SecPeerVerifier {
    /// `ensure_erase_rule` başarılı oldu mu; değilse her `erase` reddedilir
    /// (gevşek ya da eksik kuralla yetki denetimi anlamsızdır).
    erase_rule_ready: bool,
}

impl PeerVerifier for SecPeerVerifier {
    fn check_erase_right(&self, external_form: &[u8; 32]) -> Result<(), String> {
        if !self.erase_rule_ready {
            return Err("silme yetkisi kuralı kurulamadı".to_owned());
        }
        check_external_form(external_form)
    }

    fn erase_rule_ready(&self) -> bool {
        self.erase_rule_ready
    }

    fn token(&self, stream: &UnixStream) -> io::Result<Token> {
        let mut token = [0u32; 8];
        let mut length = size_of::<Token>() as libc::socklen_t;
        // SAFETY: canlı soket, doğru boyutlu çıktı tamponu.
        let result = unsafe {
            libc::getsockopt(
                stream.as_raw_fd(),
                libc::SOL_LOCAL,
                libc::LOCAL_PEERTOKEN,
                token.as_mut_ptr().cast(),
                &mut length,
            )
        };
        if result != 0 {
            return Err(io::Error::last_os_error());
        }
        if length as usize != size_of::<Token>() {
            return Err(io::Error::other("denetim jetonu eksik"));
        }
        Ok(token)
    }

    fn identify(&self, token: &Token) -> io::Result<Peer> {
        // SAFETY: tam boyutlu jeton değerle geçirilir.
        let uid = unsafe { audit_token_to_euid(AuditToken { val: *token }) };
        let mut peer = Peer {
            uid,
            admin: is_admin(uid),
            path: PathBuf::new(),
            identifier: None,
            signature_valid: false,
        };
        // Yönetici olmayanın imzasına hiç bakılmaz; `authorize` reddeder.
        if !peer.admin {
            return Ok(peer);
        }
        // SAFETY: CF/Security çağrıları; her +1 nesne `Owned` ile bırakılır,
        // tamponlar sabit boyutlu ve uzunlukları çağrıya verilir.
        unsafe {
            let data = Owned(
                CFDataCreate(
                    kCFAllocatorDefault,
                    token.as_ptr().cast(),
                    size_of::<Token>() as CFIndex,
                )
                .cast(),
            );
            if data.0.is_null() {
                return Err(io::Error::other("CFDataCreate başarısız"));
            }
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
            if attributes.0.is_null() {
                return Err(io::Error::other("CFDictionaryCreate başarısız"));
            }
            let mut code = std::ptr::null();
            status(
                SecCodeCopyGuestWithAttributes(std::ptr::null(), attributes.0.cast(), 0, &mut code),
                "SecCodeCopyGuestWithAttributes",
            )?;
            let code = Owned(code.cast());
            let mut static_code = std::ptr::null();
            status(
                SecCodeCopyStaticCode(code.0.cast(), 0, &mut static_code),
                "SecCodeCopyStaticCode",
            )?;
            let static_code = Owned(static_code.cast());
            (peer.path, peer.identifier) = signing_identity(static_code.0)?;
            // En pahalı denetim en sonda: çalışan kodun dinamik geçerliliği.
            peer.signature_valid = SecCodeCheckValidity(code.0.cast(), 0, std::ptr::null()) == 0;
        }
        Ok(peer)
    }
}

/// `kSecCSSigningInformation` (SDK `SecCode.h`, `1 << 1`).
const SEC_CS_SIGNING_INFORMATION: u32 = 1 << 1;

/// Statik kodun ana yürütülebilir yolu ve imza kimliği, ikisi de aynı imza
/// bilgisi sözlüğünden. `SecCodeCopyPath` paketli kodda paket kökünü
/// döndürür (canlı denemede `/Applications/MacCare.app`);
/// `kSecCodeInfoMainExecutable` ise SDK `SecCode.h`'a göre "For bundles, it
/// is the main executable as identified by its Info.plist".
///
/// # Safety
/// `static_code` geçerli bir `SecStaticCodeRef` olmalı.
unsafe fn signing_identity(static_code: CFTypeRef) -> io::Result<(PathBuf, Option<String>)> {
    // SAFETY: çağıranın sözleşmesi; +1 nesneler `Owned` ile bırakılır;
    // sözlük değerleri tür denetiminden sonra kullanılır.
    unsafe {
        let mut info = std::ptr::null();
        status(
            SecCodeCopySigningInformation(static_code, SEC_CS_SIGNING_INFORMATION, &mut info),
            "SecCodeCopySigningInformation",
        )?;
        let info = Owned(info.cast());
        if info.0.is_null() {
            return Err(io::Error::other("imza bilgisi yok"));
        }
        let url = CFDictionaryGetValue(info.0.cast(), kSecCodeInfoMainExecutable.cast());
        if url.is_null() || CFGetTypeID(url) != CFURLGetTypeID() {
            return Err(io::Error::other("istemci ana yürütülebilir yolu yok"));
        }
        let mut buffer = [0u8; 4096];
        if CFURLGetFileSystemRepresentation(
            url.cast(),
            1,
            buffer.as_mut_ptr(),
            buffer.len() as CFIndex,
        ) == 0
        {
            return Err(io::Error::other("istemci yolu okunamadı"));
        }
        let path = PathBuf::from(OsStr::from_bytes(
            CStr::from_ptr(buffer.as_ptr().cast()).to_bytes(),
        ));
        let mut identifier = None;
        let value = CFDictionaryGetValue(info.0.cast(), kSecCodeInfoIdentifier.cast());
        if !value.is_null() && CFGetTypeID(value) == CFStringGetTypeID() {
            let mut text = [0 as c_char; 256];
            if CFStringGetCString(
                value.cast(),
                text.as_mut_ptr(),
                text.len() as CFIndex,
                kCFStringEncodingUTF8,
            ) != 0
            {
                identifier = Some(CStr::from_ptr(text.as_ptr()).to_string_lossy().into_owned());
            }
        }
        Ok((path, identifier))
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
    // Her başlangıçta (talep üzerine, en çok 30 sn ömür) kural denetlenir.
    let verifier = SecPeerVerifier {
        erase_rule_ready: ensure_erase_rule()
            .inspect_err(|error| eprintln!("maccare-helper: silme yetkisi kuralı: {error}"))
            .is_ok(),
    };
    // Bağlantılar sırayla işlenir; her biri izleme süresi için ayrı thread'dedir.
    while wait_readable(&listener) {
        // Kalıcı accept hatası (EMFILE vb.) döngüde CPU yakmasın: çık, launchd
        // sonraki bağlantıda yeniden başlatır.
        let stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(error) => {
                eprintln!("maccare-helper: bağlantı kabul edilemedi: {error}");
                std::process::exit(1);
            }
        };
        // launchd dinleyiciyi engellemesiz verebilir; kabul edilen soket
        // bayrağı devralır, okuma zaman aşımları engelleyen soket ister.
        if let Err(error) = stream.set_nonblocking(false) {
            eprintln!("maccare-helper: soket ayarlanamadı: {error}");
            continue;
        }
        let (done, finished) = mpsc::channel();
        thread::spawn(move || {
            if let Err(error) = helper_protocol::serve_connection(&stream, &verifier, &SystemRoots)
            {
                eprintln!("maccare-helper: bağlantı hatası: {error}");
            }
            let _ = done.send(());
        });
        // Thread panikle biterse kanal kopar (Disconnected): sıradakine geçilir.
        if finished.recv_timeout(CONNECTION_LIMIT) == Err(RecvTimeoutError::Timeout) {
            eprintln!("maccare-helper: bağlantı izleme süresini aştı; çıkılıyor");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Testlerde yetki DB'sine dokunulmaz: kural "kurulamadı" durumunda.
    const VERIFIER: SecPeerVerifier = SecPeerVerifier {
        erase_rule_ready: false,
    };

    fn current_euid() -> u32 {
        // SAFETY: salt okunur çağrı.
        unsafe { libc::geteuid() }
    }

    #[test]
    fn erase_is_refused_when_the_rule_could_not_be_installed() {
        assert_eq!(ERASE_RIGHT_C.to_str(), Ok(helper_protocol::ERASE_RIGHT));
        assert!(VERIFIER.check_erase_right(&[0; 32]).is_err());
    }

    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecStaticCodeCreateWithPath(
            path: core_foundation_sys::url::CFURLRef,
            flags: u32,
            static_code: *mut *const c_void,
        ) -> i32;
    }

    /// Paketli istemcide yol, paket kökü değil Info.plist'teki ana
    /// yürütülebilir olmalı (`authorize` `APP_EXECUTABLE`'ı bekler). Canlı
    /// denemede `SecCodeCopyPath` `/Applications/MacCare.app` döndürdü.
    #[test]
    fn bundled_client_path_is_the_main_executable() {
        let dir = tempfile::tempdir().unwrap();
        let bundle = dir.path().canonicalize().unwrap().join("Foo.app");
        let macos = bundle.join("Contents/MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::copy("/bin/sleep", macos.join("foo")).unwrap();
        std::fs::write(
            bundle.join("Contents/Info.plist"),
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleIdentifier</key><string>com.maccare.test</string>
	<key>CFBundleExecutable</key><string>foo</string>
	<key>CFBundlePackageType</key><string>APPL</string>
</dict>
</plist>
"#,
        )
        .unwrap();
        let signed = std::process::Command::new("codesign")
            .args(["--force", "-s", "-"])
            .arg(&bundle)
            .output();
        match signed {
            Ok(output) if output.status.success() => {}
            other => {
                eprintln!("atlandı: codesign kullanılamadı: {other:?}");
                return;
            }
        }
        let bytes = bundle.as_os_str().as_bytes();
        // SAFETY: CF çağrıları; +1 nesneler `Owned` ile bırakılır.
        let (path, identifier) = unsafe {
            let url = Owned(
                core_foundation_sys::url::CFURLCreateFromFileSystemRepresentation(
                    kCFAllocatorDefault,
                    bytes.as_ptr(),
                    bytes.len() as CFIndex,
                    1,
                )
                .cast(),
            );
            assert!(!url.0.is_null());
            let mut static_code = std::ptr::null();
            assert_eq!(
                SecStaticCodeCreateWithPath(url.0.cast(), 0, &mut static_code),
                0
            );
            let static_code = Owned(static_code.cast());
            signing_identity(static_code.0).unwrap()
        };
        assert_eq!(path, macos.join("foo"));
        assert_eq!(identifier.as_deref(), Some("com.maccare.test"));
    }

    /// Soket çiftinde karşı taraf bu test sürecidir: jeton → SecCode yolu
    /// root gerektirmeden çalışır ve kendi yürütülebilirimizi göstermelidir.
    #[test]
    fn identifies_own_process_through_audit_token() {
        let (client, server) = UnixStream::pair().unwrap();
        let token = VERIFIER.token(&server).unwrap();
        let peer = VERIFIER.identify(&token).unwrap();
        drop(client);
        assert_eq!(peer.uid, current_euid());
        assert_eq!(peer.admin, is_admin(current_euid()));
        if peer.admin {
            assert_eq!(
                peer.path,
                std::env::current_exe().unwrap().canonicalize().unwrap()
            );
            assert!(peer.signature_valid, "test ikilisi bağlayıcı imzalıdır");
        } else {
            assert_eq!(
                peer.path,
                PathBuf::new(),
                "yönetici değilse imzaya bakılmaz"
            );
        }
        assert!(
            helper_protocol::authorize(&peer).is_err(),
            "test ikilisi MacCare değildir"
        );
    }

    /// Test için izin listesi: `/bin/sleep` MacCare yerine geçer.
    struct SleepIsMacCare;

    impl PeerVerifier for SleepIsMacCare {
        fn token(&self, stream: &UnixStream) -> io::Result<Token> {
            VERIFIER.token(stream)
        }

        fn check_erase_right(&self, external_form: &[u8; 32]) -> Result<(), String> {
            VERIFIER.check_erase_right(external_form)
        }

        fn erase_rule_ready(&self) -> bool {
            VERIFIER.erase_rule_ready()
        }

        fn identify(&self, token: &Token) -> io::Result<Peer> {
            let mut peer = VERIFIER.identify(token)?;
            if peer.path == std::path::Path::new("/bin/sleep") {
                peer.path = PathBuf::from(helper_protocol::APP_EXECUTABLE);
                peer.identifier = Some(helper_protocol::APP_IDENTIFIER.to_owned());
            }
            Ok(peer)
        }
    }

    /// Kısa geçici klasörde (sockaddr_un 104 bayt sınırı) dinleyen soket ve
    /// çocuğun `connect` için kullanacağı hazır adres: fork sonrası çocukta
    /// yalnız async-signal-safe çağrılar kalsın diye her şey önceden hazırlanır.
    fn listening_socket() -> (tempfile::TempDir, UnixListener, libc::sockaddr_un) {
        let dir = tempfile::Builder::new().tempdir_in("/tmp").unwrap();
        let socket_path = dir.path().join("s");
        let listener = UnixListener::bind(&socket_path).unwrap();
        // SAFETY: sıfırlanmış sockaddr_un geçerli bir başlangıç değeridir.
        let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
        address.sun_family = libc::AF_UNIX as libc::sa_family_t;
        for (slot, byte) in address
            .sun_path
            .iter_mut()
            .zip(socket_path.as_os_str().as_bytes())
        {
            *slot = *byte as c_char;
        }
        (dir, listener, address)
    }

    /// Doğrulanan her süreci MacCare sayar ve ilk doğrulamada kardeşe işaret
    /// verir (yalnız test).
    struct AnyPeerIsMacCare {
        verified: c_int,
    }

    impl PeerVerifier for AnyPeerIsMacCare {
        fn token(&self, stream: &UnixStream) -> io::Result<Token> {
            VERIFIER.token(stream)
        }

        fn identify(&self, token: &Token) -> io::Result<Peer> {
            let mut peer = VERIFIER.identify(token)?;
            peer.path = PathBuf::from(helper_protocol::APP_EXECUTABLE);
            peer.identifier = Some(helper_protocol::APP_IDENTIFIER.to_owned());
            peer.signature_valid = true;
            // SAFETY: borunun yazma ucu; tek bayt.
            unsafe { libc::write(self.verified, b"g".as_ptr().cast(), 1) };
            Ok(peer)
        }

        fn check_erase_right(&self, _external_form: &[u8; 32]) -> Result<(), String> {
            Err("test".to_owned())
        }

        fn erase_rule_ready(&self) -> bool {
            true
        }
    }

    /// A bağlanır ve doğrulanır; aynı soketin kopyasını tutan kardeş B nonce'u
    /// okuyup isteği yazar. İstekten sonraki jeton B'yi gösterir: ret.
    #[test]
    fn sibling_that_answers_the_nonce_is_refused() {
        if !is_admin(current_euid()) {
            eprintln!("atlandı: test kullanıcısı yönetici değil");
            return;
        }
        let (_dir, listener, address) = listening_socket();
        let mut go = [0 as c_int; 2];
        // SAFETY: iki öğelik dizi; boru ve soket tanımlayıcıları fork'tan önce açılır.
        let client = unsafe {
            assert_eq!(libc::pipe(go.as_mut_ptr()), 0);
            libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0)
        };
        assert!(client >= 0);
        // `{"nonce":"` 10 bayt + 64 hex + `"}\n` = 77 bayt; şablonda nonce 10..74.
        let mut request =
            br#"{"nonce":"0000000000000000000000000000000000000000000000000000000000000000","request":{"op":"ping"}}"#
                .to_vec();
        request.push(b'\n');
        let size = size_of::<libc::sockaddr_un>() as libc::socklen_t;
        // SAFETY: A yalnız connect/pause/_exit çağırır.
        let a = unsafe { libc::fork() };
        if a == 0 {
            // SAFETY: fork sonrası çocuk; hazır adres.
            unsafe {
                if libc::connect(client, (&raw const address).cast(), size) != 0 {
                    libc::_exit(1);
                }
                loop {
                    libc::pause();
                }
            }
        }
        assert!(a > 0);
        // SAFETY: B yalnız read/write/pause/_exit ve yığın kopyası kullanır.
        let b = unsafe { libc::fork() };
        if b == 0 {
            // SAFETY: fork sonrası çocuk; tamponlar önceden ayrıldı.
            unsafe {
                let mut signal = 0u8;
                if libc::read(go[0], (&raw mut signal).cast(), 1) != 1 {
                    libc::_exit(2);
                }
                let mut challenge = [0u8; 77];
                let mut got = 0usize;
                while got < challenge.len() {
                    let read = libc::read(
                        client,
                        challenge.as_mut_ptr().add(got).cast(),
                        challenge.len() - got,
                    );
                    if read <= 0 {
                        libc::_exit(3);
                    }
                    got += read as usize;
                }
                std::ptr::copy_nonoverlapping(
                    challenge.as_ptr().add(10),
                    request.as_mut_ptr().add(10),
                    64,
                );
                libc::write(client, request.as_ptr().cast(), request.len());
                loop {
                    libc::pause();
                }
            }
        }
        assert!(b > 0);
        let (server, _) = listener.accept().unwrap();

        let served = helper_protocol::serve_connection(
            &server,
            &AnyPeerIsMacCare { verified: go[1] },
            &SystemRoots,
        );

        // SAFETY: kendi çocuklarımız ve tanımlayıcılarımız.
        unsafe {
            for child in [a, b] {
                libc::kill(child, libc::SIGKILL);
                libc::waitpid(child, std::ptr::null_mut(), 0);
            }
            libc::close(client);
            libc::close(go[0]);
            libc::close(go[1]);
        }
        assert_eq!(
            served.unwrap().reason.as_deref(),
            Some("yönetici izni geçersiz: gönderen değişti")
        );
    }

    /// Saldırı: süreç bağlanır, isteği tampona yazar ve izinli ikiliye
    /// `execv` yapar. Doğrulama izinli ikiliyi görür; tampondaki istek yine
    /// de işlenmemelidir.
    #[test]
    fn request_buffered_before_exec_into_allowed_binary_is_refused() {
        use std::io::{BufRead, BufReader};
        if !is_admin(current_euid()) {
            eprintln!("atlandı: test kullanıcısı yönetici değil");
            return;
        }
        let (_dir, listener, address) = listening_socket();
        let request = b"{\"op\":\"ping\"}\n";
        let program = c"/bin/sleep";
        let argv = [program.as_ptr(), c"30".as_ptr(), std::ptr::null()];
        // SAFETY: yeni AF_UNIX soket tanımlayıcısı.
        let client = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
        assert!(client >= 0);
        // SAFETY: çocuk yalnız connect/write/execv/_exit çağırır.
        let child = unsafe { libc::fork() };
        if child == 0 {
            // SAFETY: fork sonrası çocuk; hazırlanmış tamponlar.
            unsafe {
                let size = size_of::<libc::sockaddr_un>() as libc::socklen_t;
                if libc::connect(client, (&raw const address).cast(), size) != 0
                    || libc::write(client, request.as_ptr().cast(), request.len()) < 0
                {
                    libc::_exit(1);
                }
                libc::execv(program.as_ptr(), argv.as_ptr());
                libc::_exit(127);
            }
        }
        assert!(child > 0);
        let (server, _) = listener.accept().unwrap();
        // Doğrulama exec'ten sonra olsun: jeton `/bin/sleep`'i gösterene dek bekle.
        let started = std::time::Instant::now();
        while VERIFIER
            .token(&server)
            .and_then(|token| VERIFIER.identify(&token))
            .map(|peer| peer.path != std::path::Path::new("/bin/sleep"))
            .unwrap_or(true)
        {
            assert!(started.elapsed() < Duration::from_secs(5), "exec görülmedi");
            thread::sleep(Duration::from_millis(10));
        }

        let served = helper_protocol::serve_connection(&server, &SleepIsMacCare, &SystemRoots);

        drop(server);
        // SAFETY: tanımlayıcının sahibi bu süreçtir; okuma sonunda kapanır.
        let replies = BufReader::new(unsafe { UnixStream::from_raw_fd(client) })
            .lines()
            .collect::<Result<Vec<_>, _>>()
            .unwrap();
        // SAFETY: kendi çocuğumuz.
        unsafe {
            libc::kill(child, libc::SIGKILL);
            libc::waitpid(child, std::ptr::null_mut(), 0);
        }
        let response = served.unwrap();
        assert!(!response.ok, "tampondaki istek işlendi: {replies:?}");
        // Doğrulama izinli ikiliyi kabul etti: ret el sıkışmadan geldi.
        let challenge: helper_protocol::Challenge = serde_json::from_str(&replies[0]).unwrap();
        assert_eq!(challenge.nonce.len(), 64);
        assert_eq!(
            serde_json::from_str::<helper_protocol::Response>(replies.last().unwrap()).unwrap(),
            response
        );
    }

    /// Yetki DB'sindeki tanım yalnız beklenen kuralla aynıysa kabul edilir;
    /// gevşetilmiş ya da başka kurala devreden tanım yeniden yazılır.
    #[test]
    fn erase_rule_must_match_the_expected_definition() {
        use plist::{Dictionary, Value};
        assert!(erase_rule_matches(&erase_rule()));
        assert_eq!(
            erase_rule().get("timeout"),
            Some(&Value::Integer(300.into())),
            "timeout 0 PreAuthorize'ı parolasız geçirir, yardımcıda hep reddeder"
        );
        // `AuthorizationRightGet` çıktısının biçimi: `security authorizationdb
        // read authenticate-admin-nonshared` + rule.c `rule_copy_to_cfobject`
        // (tries her zaman; açıklama verildiği için default-prompt; ekleyen
        // sürecin identifier/requirement'ı).
        let stored = Value::from_reader_xml(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>allow-root</key><false/>
	<key>authenticate-user</key><true/>
	<key>class</key><string>user</string>
	<key>comment</key><string>MacCare yardımcısı: sistem konumlarında öğe silme.</string>
	<key>created</key><real>779086251.96544194</real>
	<key>default-prompt</key>
	<dict><key></key><string>MacCare sistem konumlarındaki seçili öğeleri silmek istiyor.</string></dict>
	<key>group</key><string>admin</string>
	<key>identifier</key><string>maccare-helper-555549441a35abcd</string>
	<key>modified</key><real>779086251.96544194</real>
	<key>requirement</key><string>cdhash H"555549441a35abcd133f3d9682c356e95297d07d"</string>
	<key>session-owner</key><false/>
	<key>shared</key><false/>
	<key>timeout</key><integer>300</integer>
	<key>tries</key><integer>10000</integer>
	<key>version</key><integer>1</integer>
</dict>
</plist>"#
                .as_bytes(),
        )
        .unwrap()
        .into_dictionary()
        .unwrap();
        assert!(
            erase_rule_matches(&stored),
            "authd çıktısı yeniden yazılmamalı"
        );
        let mut with_button = stored.clone();
        with_button.insert(
            "default-button".to_owned(),
            Value::Dictionary(Dictionary::new()),
        );
        assert!(erase_rule_matches(&with_button));

        let changed = |key: &str, value: Value| {
            let mut rule = stored.clone();
            rule.insert(key.to_owned(), value);
            rule
        };
        let mut missing = stored.clone();
        missing.remove("authenticate-user");
        for loosened in [
            changed("class", Value::String("allow".to_owned())),
            changed("group", Value::String("staff".to_owned())),
            changed("allow-root", Value::Boolean(true)),
            changed("shared", Value::Boolean(true)),
            changed("timeout", Value::Integer(0.into())),
            changed("timeout", Value::Integer(86_400.into())),
            changed("entitled", Value::Boolean(true)),
            changed("mechanisms", Value::Array(Vec::new())),
            changed("authenticate-user", Value::Boolean(false)),
            changed("session-owner", Value::Boolean(true)),
            changed(
                "rule",
                Value::Array(vec![Value::String("allow".to_owned())]),
            ),
            changed("timeout", Value::String("0".to_owned())),
            missing,
            Dictionary::new(),
        ] {
            assert!(!erase_rule_matches(&loosened), "{loosened:?}");
        }
    }

    /// Salt okunur dizin hizmeti sorgusu: root admin grubundadır, `nobody` değildir.
    #[test]
    fn admin_membership_follows_directory_service() {
        assert!(is_admin(0), "root admin grubundadır");
        assert!(!is_admin(u32::MAX - 1), "nobody (-2) yönetici değildir");
    }
}
