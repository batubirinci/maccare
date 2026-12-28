//! Local static code verification, separately from the UI process for time limits. No invocation of inspected code.
use super::{
    engine::{Signature, SignatureVerifier, ordinary_absolute},
    process,
};
use std::{
    collections::HashMap,
    ffi::OsStr,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};
const WORKER: &str = "--maccare-read-local-signature-v1";

pub struct LocalSignatures<'a> {
    home: PathBuf,
    cancel: &'a AtomicBool,
    scope: &'a dyn super::inventory::Allowed,
    cache: HashMap<PathBuf, Signature>,
    start: Instant,
}
impl<'a> LocalSignatures<'a> {
    pub fn new(
        home: &Path,
        cancel: &'a AtomicBool,
        scope: &'a dyn super::inventory::Allowed,
    ) -> Self {
        Self {
            home: home.into(),
            cancel,
            scope,
            cache: HashMap::new(),
            start: Instant::now(),
        }
    }
}
impl SignatureVerifier for LocalSignatures<'_> {
    fn verify(&mut self, path: &Path) -> Signature {
        if let Some(s) = self.cache.get(path) {
            return s.clone();
        }
        // An exhausted budget is unknown, never unsigned. Keep the UI responsive.
        let allowed = [
            "/Applications",
            "/System/Library",
            "/Library",
            "/usr",
            "/bin",
            "/sbin",
            "/opt/homebrew",
            "/private/tmp",
            "/tmp",
            "/var/tmp",
            "/private/var/tmp",
        ]
        .iter()
        .any(|a| path.starts_with(a))
            || ["Library", "Applications", "Downloads"]
                .iter()
                .any(|r| path.starts_with(self.home.join(r)));
        if !self.scope.allowed(path)
            || !allowed
            || !ordinary_absolute(path)
            || path.starts_with("/System/Library/Templates")
            || self.cache.len() >= 128
            || self.start.elapsed() > Duration::from_secs(16)
        {
            return Signature::Unknown;
        }
        let result = (|| {
            let exe = std::env::current_exe().ok()?;
            let output = process::run(
                &exe,
                &[OsStr::new(WORKER), path.as_os_str()],
                Duration::from_millis(1200),
                128,
                self.cancel,
            )?;
            if !output.ok {
                return None;
            }
            let line = std::str::from_utf8(&output.out).ok()?.trim();
            Some(match line {
                "apple" => Signature::Apple,
                "adhoc" => Signature::AdHoc,
                "unsigned" => Signature::Unsigned,
                "broken" => Signature::Broken,
                s if s.strip_prefix("team:").is_some_and(valid_team) => {
                    Signature::Developer(s[5..].into())
                }
                _ => Signature::Unknown,
            })
        })()
        .unwrap_or(Signature::Unknown);
        self.cache.insert(path.into(), result.clone());
        result
    }
}
fn valid_team(s: &str) -> bool {
    s.len() == 10
        && s.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}
/// A private *read-only* command-line mode, before Tauri starts. Never accepts an action to execute.
pub fn worker() -> bool {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new(WORKER)) {
        return false;
    }
    let sig = if let Some(p) = args.next()
        && args.next().is_none()
    {
        native(Path::new(&p))
    } else {
        Signature::Unknown
    };
    println!(
        "{}",
        match sig {
            Signature::Apple => "apple".into(),
            Signature::Developer(id) => format!("team:{id}"),
            Signature::AdHoc => "adhoc".into(),
            Signature::Unsigned => "unsigned".into(),
            Signature::Broken => "broken".into(),
            Signature::Unknown => "unknown".into(),
        }
    );
    true
}
#[cfg(target_os = "macos")]
fn native(p: &Path) -> Signature {
    use core_foundation_sys::{
        base::{CFGetTypeID, CFRelease, CFTypeRef},
        dictionary::{CFDictionaryGetValue, CFDictionaryRef},
        number::{CFNumberGetTypeID, CFNumberGetValue, kCFNumberSInt32Type},
        string::{
            CFStringCreateWithCString, CFStringGetCString, CFStringGetTypeID, CFStringRef,
            kCFStringEncodingUTF8,
        },
        url::CFURLCreateFromFileSystemRepresentation,
    };
    use std::{
        ffi::{CStr, CString, c_void},
        os::unix::{
            ffi::OsStrExt,
            fs::{MetadataExt, PermissionsExt},
        },
        ptr::null,
    };
    type Ref = *const c_void;
    #[link(name = "Security", kind = "framework")]
    unsafe extern "C" {
        fn SecStaticCodeCreateWithPath(url: Ref, flags: u32, result: *mut Ref) -> i32;
        fn SecStaticCodeCheckValidity(code: Ref, flags: u32, requirement: Ref) -> i32;
        fn SecRequirementCreateWithString(
            text: CFStringRef,
            flags: u32,
            requirement: *mut Ref,
        ) -> i32;
        fn SecCodeCopySigningInformation(code: Ref, flags: u32, info: *mut CFDictionaryRef) -> i32;
        static kSecCodeInfoTeamIdentifier: CFStringRef;
        static kSecCodeInfoFlags: CFStringRef;
    }
    struct Owned(CFTypeRef);
    impl Drop for Owned {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { CFRelease(self.0) }
            }
        }
    }
    // Never follow symlinks or visit removable/network mounts. Fail closed on unavailable information.
    if !ordinary_absolute(p)
        || p.starts_with("/Volumes")
        || p.starts_with("/Network")
        || p.starts_with("/net")
        || p.starts_with("/home")
    {
        return Signature::Unknown;
    }
    for ancestor in p.ancestors().collect::<Vec<_>>().into_iter().rev() {
        let Ok(meta) = std::fs::symlink_metadata(ancestor) else {
            return Signature::Unknown;
        };
        if meta.is_symlink() {
            return Signature::Unknown;
        }
        let Ok(c) = CString::new(ancestor.as_os_str().as_bytes()) else {
            return Signature::Unknown;
        };
        // SAFETY: statfs fills the supplied, correctly sized native structure on success.
        let mut st = std::mem::MaybeUninit::<libc::statfs>::uninit();
        if unsafe { libc::statfs(c.as_ptr(), st.as_mut_ptr()) } != 0
            || unsafe { st.assume_init().f_flags } & libc::MNT_LOCAL as u32 == 0
        {
            return Signature::Unknown;
        }
    }
    let Ok(before) = std::fs::symlink_metadata(p) else {
        return Signature::Unknown;
    };
    if !(before.is_dir()
        || (before.is_file()
            && before.permissions().mode() & 0o111 != 0
            && before.len() <= 256 * 1024 * 1024))
    {
        return Signature::Unknown;
    }
    let b = p.as_os_str().as_bytes();
    // SAFETY: all Create/Copy results are released by Owned. Unretained dictionary values live
    // under the retained dictionary and are type-checked before decoding. No authorization or signing operation.
    let result = unsafe {
        let url = Owned(
            CFURLCreateFromFileSystemRepresentation(
                null(),
                b.as_ptr(),
                b.len() as isize,
                before.is_dir() as u8,
            )
            .cast(),
        );
        if url.0.is_null() {
            return Signature::Unknown;
        }
        let mut raw = null();
        if SecStaticCodeCreateWithPath(url.0, 0, &mut raw) != 0 || raw.is_null() {
            return Signature::Unknown;
        }
        let code = Owned(raw);
        const ALL_ARCH_STRICT_OFFLINE: u32 = 1 | 16 | (1 << 29);
        let check = |req: Ref| SecStaticCodeCheckValidity(code.0, ALL_ARCH_STRICT_OFFLINE, req);
        let meets = |expression: &CStr| {
            let text = Owned(
                CFStringCreateWithCString(null(), expression.as_ptr(), kCFStringEncodingUTF8)
                    .cast(),
            );
            if text.0.is_null() {
                return false;
            }
            let mut raw = null();
            if SecRequirementCreateWithString(text.0.cast(), 0, &mut raw) != 0 || raw.is_null() {
                return false;
            }
            let req = Owned(raw);
            check(req.0) == 0
        };
        match check(null()) {
            -67062 => Signature::Unsigned,
            -67061 | -67055 | -67054 | -67045 => Signature::Broken,
            0 if meets(c"anchor apple") => Signature::Apple,
            0 => {
                let mut d = null();
                if SecCodeCopySigningInformation(code.0, 2, &mut d) != 0 || d.is_null() {
                    return Signature::Unknown;
                }
                let info = Owned(d.cast());
                let flags = CFDictionaryGetValue(info.0.cast(), kSecCodeInfoFlags.cast());
                let mut mode = 0i32;
                if !flags.is_null()&&CFGetTypeID(flags)==CFNumberGetTypeID()&&CFNumberGetValue(flags.cast(),kCFNumberSInt32Type,(&mut mode as *mut i32).cast()) && mode&2!=0 {Signature::AdHoc}
                else if meets(c"anchor apple generic and (certificate leaf[field.1.2.840.113635.100.6.1.13] exists or certificate leaf[field.1.2.840.113635.100.6.1.9] exists)"){
                    let team=CFDictionaryGetValue(info.0.cast(),kSecCodeInfoTeamIdentifier.cast());let mut buf=[0i8;32];
                    if team.is_null()||CFGetTypeID(team)!=CFStringGetTypeID()||CFStringGetCString(team.cast(),buf.as_mut_ptr(),buf.len() as isize,kCFStringEncodingUTF8)==0{return Signature::Unknown}
                    let Ok(team)=CStr::from_ptr(buf.as_ptr()).to_str()else{return Signature::Unknown};if valid_team(team){Signature::Developer(team.into())}else{Signature::Unknown}
                }else{Signature::Unknown}
            }
            _ => Signature::Unknown,
        }
    };
    if std::fs::symlink_metadata(p).ok().is_none_or(|a| {
        a.dev() != before.dev()
            || a.ino() != before.ino()
            || a.mtime() != before.mtime()
            || a.mtime_nsec() != before.mtime_nsec()
    }) {
        return Signature::Unknown;
    }
    result
}
#[cfg(not(target_os = "macos"))]
fn native(_: &Path) -> Signature {
    Signature::Unknown
}
