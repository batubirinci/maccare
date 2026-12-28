//! The current guided tour owns only its scans. One id per explicit tour,
//! never an authority for cleanup. A late click cannot cancel another view.
pub(crate) struct GuideOwner {
    id: u64,
    stopped: bool,
}

impl GuideOwner {
    pub(crate) const fn new() -> Self {
        Self {
            id: 0,
            stopped: true,
        }
    }
    pub(crate) fn issue(&mut self) -> Option<u64> {
        let next = self.id.checked_add(1)?;
        // The bridge serializes numbers as IEEE-754 doubles.
        if next > 9_007_199_254_740_991 {
            return None;
        }
        self.id = next;
        self.stopped = false;
        Some(next)
    }
    pub(crate) fn permits(&self, id: Option<u64>) -> bool {
        id.is_none_or(|n| n != 0 && n == self.id && !self.stopped)
    }
    pub(crate) fn stop(&mut self, id: u64, active: Option<u64>) -> bool {
        if id == 0 || id != self.id {
            return false;
        }
        self.stopped = true;
        active == Some(id)
    }
}
