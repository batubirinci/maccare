//! Read-only disk accounting. The three estimates cover different populations;
//! neither snapshots nor purgeable storage should be added to the unexplained gap.
use std::collections::BTreeSet;

pub struct Capacity {
    pub total: u64,
    pub used: u64,
    pub scanned: u64,
    pub unaccounted: u64,
    pub purgeable_estimate: Option<u64>,
}
impl Capacity {
    /// statvfs blocks in f_frsize units. System-used = blocks − bfree; the NSURL
    /// important-usage estimate is compared with *user available* (bavail).
    pub fn from_blocks(
        blocks: u64,
        free: u64,
        available: u64,
        unit: u64,
        important: Option<u64>,
        scanned: u64,
    ) -> Option<Self> {
        if blocks == 0 || unit == 0 || free > blocks || available > free {
            return None;
        }
        let total = blocks.checked_mul(unit)?;
        let used = (blocks - free).checked_mul(unit)?;
        let available = available.checked_mul(unit)?;
        Some(Self {
            total,
            used,
            scanned,
            unaccounted: used.saturating_sub(scanned),
            // Shared-container and reserve accounting can otherwise exceed the disk size.
            purgeable_estimate: important.map(|v| v.min(total).saturating_sub(available).min(used)),
        })
    }
}

/// The output is local wall-clock time (tmutil provides no zone); never infer reclaimable bytes.
pub fn snapshot_dates(output: &str) -> Option<Vec<String>> {
    if output.len() > 128 * 1024 {
        return None;
    }
    let mut dates = BTreeSet::new();
    let mut recognized = false;
    for row in output.lines().map(str::trim).filter(|s| !s.is_empty()) {
        if row.starts_with("Snapshots for ") && row.ends_with(':') {
            recognized = true;
            continue;
        }
        if row.starts_with("com.apple.os.update-") {
            recognized = true;
            continue;
        }
        let ts = row.strip_prefix("com.apple.TimeMachine.")?;
        let ts = ts.strip_suffix(".local").unwrap_or(ts);
        let b = ts.as_bytes();
        if b.len() != 17
            || !b.iter().enumerate().all(|(i, c)| {
                if [4, 7, 10].contains(&i) {
                    *c == b'-'
                } else {
                    c.is_ascii_digit()
                }
            })
        {
            return None;
        }
        let y: u32 = ts[..4].parse().ok()?;
        let month: u8 = ts[5..7].parse().ok()?;
        let day: u8 = ts[8..10].parse().ok()?;
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400)) => 29,
            2 => 28,
            _ => return None,
        };
        if y == 0
            || !(1..=days).contains(&day)
            || &ts[11..13] > "23"
            || &ts[13..15] > "59"
            || &ts[15..17] > "59"
        {
            return None;
        }
        recognized = true;
        dates.insert(format!(
            "{} {}:{}:{}",
            &ts[..10],
            &ts[11..13],
            &ts[13..15],
            &ts[15..17]
        ));
    }
    recognized.then(|| dates.into_iter().rev().collect())
}

/// Mount points of the startup disk. Its system, data and swap volumes share one APFS container, so
/// the swap files take their space from here and from no other disk.
pub fn on_startup_disk(mount: &std::path::Path) -> bool {
    mount == std::path::Path::new("/") || mount == std::path::Path::new("/System/Volumes/Data")
}
