//! Tek seferde tek tarama: iptal bayrağı ve gerçek ilerleme sayacı. Zamanlayıcıyla uydurulmuş
//! aşama yoktur; arayüz `scan_progress` ile tarayıcının saydığı öğe sayısını okur ve
//! `cancel_scan` ile çalışan taramayı durdurur. İptal edilen tarama sonuç döndürmez ve
//! durum saklamaz; önceki sonuçlar kullanılabilir kalır.
use std::{
    io,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::Instant,
};

use serde::Serialize;

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgressDto {
    pub active: bool,
    pub inspected: usize,
    pub elapsed_ms: u64,
}

struct Slot {
    id: u64,
    cancel: Arc<AtomicBool>,
    inspected: Arc<AtomicUsize>,
    started: Instant,
}

static ACTIVE: Mutex<Option<Slot>> = Mutex::new(None);
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Çalışan taramanın tutamacı; düşünce yuva boşalır.
pub(crate) struct ScanGuard {
    id: u64,
    cancel: Arc<AtomicBool>,
    inspected: Arc<AtomicUsize>,
}

/// Yeni tarama başlatır; başka bir tarama sürüyorsa reddeder.
pub(crate) fn begin() -> io::Result<ScanGuard> {
    let mut active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
    if active.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "Başka bir tarama sürüyor; bitmesini bekleyin ya da iptal edin",
        ));
    }
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let cancel = Arc::new(AtomicBool::new(false));
    let inspected = Arc::new(AtomicUsize::new(0));
    *active = Some(Slot {
        id,
        cancel: Arc::clone(&cancel),
        inspected: Arc::clone(&inspected),
        started: Instant::now(),
    });
    Ok(ScanGuard {
        id,
        cancel,
        inspected,
    })
}

impl ScanGuard {
    pub(crate) fn cancelled(&self) -> &AtomicBool {
        &self.cancel
    }

    pub(crate) fn report(&self, inspected: usize) {
        self.inspected.store(inspected, Ordering::Relaxed);
    }
}

impl Drop for ScanGuard {
    fn drop(&mut self) {
        let mut active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
        if active.as_ref().is_some_and(|slot| slot.id == self.id) {
            *active = None;
        }
    }
}

/// Çalışan taramaya iptal ister; tarama yoksa bir şey yapmaz.
pub(crate) fn cancel() {
    let active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(slot) = active.as_ref() {
        slot.cancel.store(true, Ordering::Relaxed);
    }
}

pub(crate) fn progress() -> ScanProgressDto {
    let active = ACTIVE.lock().unwrap_or_else(PoisonError::into_inner);
    active
        .as_ref()
        .map_or_else(ScanProgressDto::default, |slot| ScanProgressDto {
            active: true,
            inspected: slot.inspected.load(Ordering::Relaxed),
            elapsed_ms: u64::try_from(slot.started.elapsed().as_millis()).unwrap_or(u64::MAX),
        })
}

/// İptal edilen taramanın hatası; arayüz "iptal" sözcüğünden tanır.
pub(crate) fn cancelled_error() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "Tarama iptal edildi")
}

/// `scan`'i tek etkin tarama olarak koşturur; iptal bayrağını ve sayaç bildirimini verir.
pub(crate) fn run<T>(
    scan: impl FnOnce(&AtomicBool, &dyn Fn(usize)) -> io::Result<T>,
) -> Result<T, String> {
    let guard = begin().map_err(|error| super::describe_error(&error))?;
    let report = |inspected| guard.report(inspected);
    scan(guard.cancelled(), &report).map_err(|error| super::describe_error(&error))
}

#[tauri::command]
pub fn cancel_scan() {
    cancel();
}

#[tauri::command]
pub fn scan_progress() -> ScanProgressDto {
    progress()
}
