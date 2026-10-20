//! MacCare yetkili yardımcısı (root LaunchDaemon). launchd soketi açar ve
//! bağlantı geldiğinde başlatır; yardımcı her bağlantıda gönderenin denetim
//! jetonundan kod imzasını ve yönetici üyeliğini doğrular, yalnız sabit
//! köklerde tek öğe siler ya da kök boyutu döner. Tarama, listeleme ve kabuk
//! çalıştırma yoktur.

// Uygulamanın kullandığı `erase_entry` burada kullanılmaz.
#[allow(dead_code)]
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
    sync::mpsc::{self, RecvTimeoutError},
    thread,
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
/// Tek bağlantının toplam süresi. Askıdaki bir ağ/FUSE biriminde `open_child`
/// ya da `erase` sonsuza dek bekleyebilir; süre aşılınca süreç çıkar ve
/// launchd sonraki bağlantıda temiz bir süreç başlatır.
// ponytail: tek sabit süre; yavaş bir diskte çok büyük bir güvenli silme bu
// süreyi aşarsa yarıda kesilir (kısmen üzerine yazılmış, silinmemiş dosyalar
// kalır). Gerekirse `erase` ilerledikçe süreyi uzatan bir nabız eklenir.
const CONNECTION_LIMIT: Duration = Duration::from_secs(120);
/// Yerel `admin` grubu.
const ADMIN_GID: u32 = 80;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct AuditToken {
    val: [u32; 8],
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
            "{what} başarısız (OSStatus {code})"
        )))
    }
}

/// `LOCAL_PEERTOKEN` denetim jetonu → SecCode: PID yeniden kullanımına karşı
/// jeton, PID sürümünü de taşır. `uid` ve `admin` istekten değil jetondan gelir.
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
        // SAFETY: jeton getsockopt ile dolduruldu; değerle geçirilir.
        let uid = unsafe { audit_token_to_euid(token) };
        let admin = is_admin(uid);
        // SAFETY: CF/Security çağrıları; her +1 nesne `Owned` ile bırakılır,
        // tamponlar sabit boyutlu ve uzunlukları çağrıya verilir.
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
                admin,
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
    // Bağlantılar sırayla işlenir; her biri izleme süresi için ayrı thread'dedir.
    while wait_readable(&listener) {
        let Ok((stream, _)) = listener.accept() else {
            continue;
        };
        let (done, finished) = mpsc::channel();
        thread::spawn(move || {
            if let Err(error) =
                helper_protocol::serve_connection(&stream, &SecPeerVerifier, &SystemRoots)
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

    /// Soket çiftinde karşı taraf bu test sürecidir: jeton → SecCode yolu
    /// root gerektirmeden çalışır ve kendi yürütülebilirimizi göstermelidir.
    #[test]
    fn identifies_own_process_through_audit_token() {
        let (client, server) = UnixStream::pair().unwrap();
        let peer = SecPeerVerifier.identify(&server).unwrap();
        drop(client);
        // SAFETY: salt okunur çağrı.
        let euid = unsafe { libc::geteuid() };
        assert_eq!(peer.uid, euid);
        assert_eq!(peer.admin, is_admin(euid));
        assert_eq!(
            peer.path,
            std::env::current_exe().unwrap().canonicalize().unwrap()
        );
        assert!(
            helper_protocol::authorize(&peer).is_err(),
            "test ikilisi MacCare değildir"
        );
    }

    /// Salt okunur dizin hizmeti sorgusu: root admin grubundadır, `nobody` değildir.
    #[test]
    fn admin_membership_follows_directory_service() {
        assert!(is_admin(0), "root admin grubundadır");
        assert!(!is_admin(u32::MAX - 1), "nobody (-2) yönetici değildir");
    }
}
