//! Fixed, unprivileged local task. No shell, caller-chosen arguments or helper
//! fallback. A web confirmation never substitutes for this native dialog.
use super::maintenance_plan::{Action, GateError, run_fixed};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static DIALOG: Mutex<()> = Mutex::new(());

#[tauri::command(async)]
pub fn request_fixed_maintenance(window: tauri::WebviewWindow, id: String) -> Result<bool, String> {
    if window.label() != "main"
        || !window.is_visible().unwrap_or(false)
        || !window.is_focused().unwrap_or(false)
    {
        return Err("Önce MacCare ana penceresini açın.".into());
    }
    let action = Action::parse(&id).ok_or("Bilinmeyen bakım işlemi.")?;
    // Deny in the native entry point before reserving a dialog or touching any
    // executable. The pure runner separately denies unsupported capabilities.
    if let Some(restriction) = action.restriction() {
        return Err(restriction.reason().into());
    }
    let _one = DIALOG
        .try_lock()
        .map_err(|_| "Başka bir bakım isteği açık.")?;
    // SAFETY: reads the effective user ID; no arguments or memory access.
    let elevated = unsafe { libc::geteuid() } == 0;
    match run_fixed(
        action,
        elevated,
        |title| {
            // Only the explicit localized affirmative button is accepted.
            let result = rfd::MessageDialog::new().set_parent(&window)
            .set_title(title)
            .set_description("Yalnızca Quick Look önizleme oluşturucularının kaydı yenilenir. Dosyalarınız, simgeleriniz ve yedekleriniz silinmez. Yönetici izni istenmez.")
            .set_buttons(rfd::MessageButtons::OkCancelCustom("Yenile".into(), "Vazgeç".into()))
            .show();
            result == rfd::MessageDialogResult::Custom("Yenile".into())
        },
        |path, args| {
            let Ok(mut child) = Command::new(path)
                .args(args)
                .current_dir("/")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
            else {
                return false;
            };
            let end = Instant::now() + Duration::from_secs(15);
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => return status.success(),
                    Ok(None) if Instant::now() < end => {
                        std::thread::sleep(Duration::from_millis(50))
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        return false;
                    }
                }
            }
        },
    ) {
        Ok(()) => Ok(true),
        Err(GateError::Canceled) => Ok(false),
        Err(GateError::Unavailable) => {
            Err("Bu işlem etkin değil: yetkili yardımcı için ayrı doğrulama gerekiyor.".into())
        }
        Err(GateError::Elevated) => Err("MacCare'i yönetici olarak çalıştırmayın.".into()),
        Err(GateError::Failed) => {
            Err("Quick Look yenilemesi doğrulanamadı. Yeniden deneyebilirsiniz.".into())
        }
    }
}
