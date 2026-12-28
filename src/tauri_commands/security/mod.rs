//! Explicit, local, read-only posture snapshot. No IPC is exposed for code execution, signing or changing settings.
mod engine;
mod inventory;
mod process;
mod signature;
use engine::{Assessment, Card, Check, Listener, PostureProbe, evaluate};
use inventory::Inventory;
use serde::Serialize;
pub(crate) fn signature_worker() -> bool {
    signature::worker()
}
use std::{
    io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

struct MacProbe<'a>(&'a AtomicBool);
impl PostureProbe for MacProbe<'_> {
    fn read(&self, check: Check) -> Option<String> {
        let (path, args): (&str, &[&str]) = match check {
            Check::FileVault => ("/usr/bin/fdesetup", &["status"]),
            Check::Sip => ("/usr/bin/csrutil", &["status"]),
            Check::Gatekeeper => ("/usr/sbin/spctl", &["--status"]),
            Check::Firewall => (
                "/usr/libexec/ApplicationFirewall/socketfilterfw",
                &["--getglobalstate"],
            ),
        };
        let o = process::fixed(path, args, 4096, self.0)?;
        if !o.ok {
            return None;
        }
        String::from_utf8(o.out).ok()
    }
}
#[derive(Serialize)]
pub struct SignedListener {
    #[serde(flatten)]
    listener: Listener,
    signature: Assessment,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    checks: Vec<Card>,
    inventory: Inventory,
    listeners: Vec<SignedListener>,
    listener_note: &'static str,
    listener_skipped: usize,
    cron: Option<usize>,
    cron_skipped: usize,
    at: Option<usize>,
    disk_access: &'static str,
    helper_registration: &'static str,
    helper_running: &'static str,
    helper_rule: &'static str,
}
fn scheduler(cancel: &AtomicBool) -> (Option<usize>, usize, Option<usize>) {
    // A privileged caller must not accidentally report other users' scheduled jobs.
    if unsafe { libc::geteuid() } == 0 {
        return (None, 0, None);
    }
    let cron = process::fixed("/usr/bin/crontab", &["-l"], 128 * 1024, cancel).and_then(|o| {
        if o.ok {
            std::str::from_utf8(&o.out).ok().map(engine::cron_counts)
        } else if std::str::from_utf8(&o.err)
            .ok()?
            .trim_start()
            .starts_with("crontab: no crontab for ")
        {
            Some((0, 0))
        } else {
            None
        }
    });
    let at = process::fixed("/usr/bin/atq", &["-n"], 1024, cancel)
        .filter(|o| o.ok)
        .and_then(|o| {
            std::str::from_utf8(&o.out)
                .ok()?
                .trim()
                .parse::<usize>()
                .ok()
        });
    (cron.map(|v| v.0), cron.map_or(0, |v| v.1), at)
}
fn listener_path(pid: u32) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::ffi::OsStrExt;
        let mut buf = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        let n = unsafe {
            libc::proc_pidpath(
                i32::try_from(pid).ok()?,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
            )
        };
        if n <= 0 {
            return None;
        }
        let end = buf.iter().position(|&x| x == 0)?;
        let path = PathBuf::from(std::ffi::OsStr::from_bytes(&buf[..end]));
        engine::ordinary_absolute(&path).then_some(path)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = pid;
        None
    }
}
// Holding this lock across cancel() prevents an already finished request from cancelling another scan.
static OUR_SLOT: std::sync::Mutex<bool> = std::sync::Mutex::new(false);
struct ScopedSlot;
impl ScopedSlot {
    fn entered() -> Self {
        *OUR_SLOT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
        Self
    }
}
impl Drop for ScopedSlot {
    fn drop(&mut self) {
        *OUR_SLOT
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = false;
    }
}
#[tauri::command]
pub fn cancel_security() {
    let ours = OUR_SLOT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *ours {
        super::scan_control::cancel();
    }
}

#[tauri::command(async)]
pub fn inspect_security() -> Result<Snapshot, String> {
    let home = super::get_verified_home()?;
    super::scan_control::run(|cancel, report| {
        let _our_slot = ScopedSlot::entered();
        fn cancelled(c: &AtomicBool) -> io::Result<()> {
            if c.load(Ordering::Relaxed) {
                Err(super::scan_control::cancelled_error())
            } else {
                Ok(())
            }
        }
        let checks = engine::posture(&MacProbe(cancel));
        cancelled(cancel)?;
        let home_dir = crate::scanner::open_verified_home(&home)?;
        // Phase 4B centralizes Unicode/firmlink-aware matching and rejects unreadable preferences.
        let rules = crate::persistence::LocalStore::exclusion_rules(&home);
        if rules.integrity_issue().is_some() {
            return Err(io::Error::other(
                "Dışarıda bırakılan klasörler doğrulanamadı; dosya denetimi başlatılmadı.",
            ));
        }
        let allowed = |p: &Path| !rules.excludes(p);
        let may_attest = |p: &Path| !rules.protects_selection(p);
        let disk_access = if !allowed(&home.join(".Trash")) {
            "Örnek klasör kapsam dışında."
        } else {
            match crate::scanner::trash_probe::open_trash(&home_dir) {
                Ok(_) => {
                    "Çöp Sepeti klasörüne erişilebildi. Bu, tüm diske erişildiğini kanıtlamaz."
                }
                Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                    "Çöp Sepeti klasörüne erişim reddedildi. Tam Disk Erişimi ayarını kontrol edebilirsiniz."
                }
                Err(_) => "Örnek klasör açılamadı. Tam Disk Erişimi durumu doğrulanamadı.",
            }
        };
        let helper_registration = super::helper::registration_observation();
        // 'print' observes launchd's current record; opening the socket could start the helper
        // and its initial authorization-rule maintenance. Never ping it from a passive audit.
        let helper_running = process::fixed(
            "/bin/launchctl",
            &["print", "system/com.maccare.helper"],
            96 * 1024,
            cancel,
        )
        .filter(|o| o.ok)
        .and_then(|o| String::from_utf8(o.out).ok())
        .and_then(|s| {
            s.lines().find_map(|l| {
                l.strip_prefix('\t')
                    .and_then(|x| x.strip_prefix("state = "))
                    .map(str::to_owned)
            })
        })
        .map_or(
            "Çalışma durumu doğrulanamadı; yardımcıya bağlantı denenmedi.",
            |s| {
                if s == "running" {
                    "Süreç çalışıyor; bağlantı denenmedi."
                } else {
                    "Kayıt görüldü; çalıştığı doğrulanmadı. Bağlantı denenmedi."
                }
            },
        );
        let helper_rule = process::fixed(
            "/usr/bin/security",
            &["authorizationdb", "read", "com.maccare.helper.erase"],
            64 * 1024,
            cancel,
        )
        .filter(|o| o.ok)
        .map_or("Okunamadı.", |o| engine::rule_summary(&o.out));
        let (cron, cron_skipped, at) = scheduler(cancel);
        cancelled(cancel)?;
        let mut signatures = signature::LocalSignatures::new(&home, cancel, &may_attest);
        // -n/-P/-l disable name/service/user lookups, -Di ignores the device cache. No connection attempt.
        let listener_data = process::fixed(
            "/usr/sbin/lsof",
            &["-nP", "-l", "-Di", "-a", "-iTCP", "-sTCP:LISTEN", "-Fpcn"],
            256 * 1024,
            cancel,
        )
        .filter(|o| o.ok)
        .and_then(|o| Some((String::from_utf8(o.out).ok()?, !o.err.is_empty())));
        let listener_note = if listener_data.as_ref().is_some_and(|(_, warn)| *warn) {
            "Süreç aracı kısmi görünürlük bildirdi. İmza, işlem sırasında gözlenen dosyaya aittir; dışarıdan erişim sınanmadı."
        } else if listener_data.is_some() {
            "Yalnızca bu kullanıcıya görünen TCP soketleri. Bir arayüze bağlanmış olmak internetten erişilebildiğini göstermez."
        } else {
            "Dinleyen süreçler okunamadı; bağlantı olmadığı anlamına gelmez."
        };
        let (plain, listener_skipped) = listener_data
            .as_ref()
            .map_or_else(|| (Vec::new(), 0), |(s, _)| engine::listeners(s));
        let mut listeners = Vec::new();
        for listener in plain {
            cancelled(cancel)?;
            let first = listener_path(listener.pid);
            let mut signature = evaluate(&mut signatures, first.as_deref(), &home);
            if first.is_some() && listener_path(listener.pid) != first {
                signature = Assessment {
                    risk: engine::Risk::Unknown,
                    note: "Süreç bilgisi okuma sırasında değişti.".into(),
                }
            }
            listeners.push(SignedListener {
                listener,
                signature,
            });
        }
        let lib = allowed(Path::new("/Library"))
            .then(|| crate::scanner::open_verified_home(Path::new("/Library")).ok())
            .flatten();
        let system = allowed(Path::new("/System/Library"))
            .then(|| crate::scanner::open_verified_home(Path::new("/System/Library")).ok())
            .flatten();
        let inventory = inventory::inventory(
            &inventory::Roots {
                home: &home,
                home_dir: &home_dir,
                lib: lib.as_ref(),
                systemlib: system.as_ref(),
                scope: &allowed,
            },
            &mut signatures,
            &mut |n| {
                if n.is_multiple_of(64) {
                    report(n)
                }
                !cancel.load(Ordering::Relaxed)
            },
        );
        cancelled(cancel)?;
        report(inventory.inspected);
        Ok(Snapshot {
            checks,
            inventory,
            listeners,
            listener_note,
            listener_skipped,
            cron,
            cron_skipped,
            at,
            disk_access,
            helper_registration,
            helper_running,
            helper_rule,
        })
    })
}
