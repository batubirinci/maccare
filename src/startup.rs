use std::{
    io,
    path::{Path, PathBuf},
};

use cap_std::fs::MetadataExt;
use plist::Value;

use crate::scanner::open_verified_home;

/// One documented launchd property-list entry. Modern Login Items are excluded.
#[derive(Clone, Debug)]
pub struct StartupEntry {
    pub source: PathBuf,
    pub category: String,
    pub label: String,
    pub program: Option<String>,
    pub run_at_load: bool,
    pub keep_alive: bool,
    /// The plist's `Disabled` key: "should the job be loaded by default" (launchd.plist(5)).
    /// A `launchctl enable|disable` override beats it, see `StartupEntry::effective_enabled`.
    pub plist_disabled: bool,
}

impl StartupEntry {
    /// Enabled as launchd sees it: an explicit override wins (`launchctl disable` → off,
    /// `launchctl enable` → on), otherwise the plist's `Disabled` key decides.
    pub fn effective_enabled(
        &self,
        disabled: &std::collections::HashSet<String>,
        enabled_overrides: &std::collections::HashSet<String>,
    ) -> bool {
        if disabled.contains(&self.label) {
            false
        } else if enabled_overrides.contains(&self.label) {
            true
        } else {
            !self.plist_disabled
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct StartupInventory {
    pub entries: Vec<StartupEntry>,
    pub issues: Vec<String>,
}

/// Read launchd plists through a retained directory capability without mutations.
pub fn scan_directory(path: &Path, category: &str) -> StartupInventory {
    let mut result = StartupInventory::default();
    let directory = match open_verified_home(path) {
        Ok(directory) => directory,
        Err(error) => {
            result.issues.push(format!("{}: {error}", path.display()));
            return result;
        }
    };
    let device = match directory.metadata(".") {
        Ok(metadata) => metadata.dev(),
        Err(error) => {
            result.issues.push(error.to_string());
            return result;
        }
    };
    let entries = match directory.read_dir(".") {
        Ok(entries) => entries,
        Err(error) => {
            result.issues.push(error.to_string());
            return result;
        }
    };
    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                result.issues.push(error.to_string());
                continue;
            }
        };
        let name = entry.file_name();
        if Path::new(&name).extension() != Some(std::ffi::OsStr::new("plist")) {
            continue;
        }
        let source = path.join(&name);
        let parsed = (|| -> io::Result<StartupEntry> {
            let before = directory.symlink_metadata(&name)?;
            if before.file_type().is_symlink()
                || !before.is_file()
                || before.dev() != device
                || before.len() > 4 * 1024 * 1024
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "not a same-device regular plist",
                ));
            }
            let file = directory.open(&name)?;
            let after = file.metadata()?;
            if after.dev() != before.dev() || after.ino() != before.ino() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "plist changed while opening",
                ));
            }
            let value = Value::from_reader(file).map_err(io::Error::other)?;
            parse_entry(value, source.clone(), category)
        })();
        match parsed {
            Ok(entry) => result.entries.push(entry),
            Err(error) => result.issues.push(format!("{}: {error}", source.display())),
        }
    }
    result
}

/// Inventory known public launchd directories when the user requests it.
pub fn scan_standard(home: &Path) -> StartupInventory {
    let paths = [
        (home.join("Library/LaunchAgents"), "Kullanıcı LaunchAgents"),
        (
            PathBuf::from("/Library/LaunchAgents"),
            "Sistem LaunchAgents",
        ),
        (
            PathBuf::from("/Library/LaunchDaemons"),
            "Sistem LaunchDaemons",
        ),
        (
            PathBuf::from("/System/Library/LaunchAgents"),
            "macOS LaunchAgents",
        ),
        (
            PathBuf::from("/System/Library/LaunchDaemons"),
            "macOS LaunchDaemons",
        ),
    ];
    let mut inventory = StartupInventory::default();
    for (path, category) in paths {
        let mut found = scan_directory(&path, category);
        inventory.entries.append(&mut found.entries);
        inventory.issues.append(&mut found.issues);
    }
    inventory
}

fn parse_entry(value: Value, source: PathBuf, category: &str) -> io::Result<StartupEntry> {
    let dictionary = value.as_dictionary().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "plist root is not a dictionary")
    })?;
    let label = dictionary
        .get("Label")
        .and_then(Value::as_string)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing Label"))?
        .to_owned();
    let program = dictionary
        .get("Program")
        .and_then(Value::as_string)
        .map(str::to_owned)
        .or_else(|| {
            dictionary
                .get("ProgramArguments")
                .and_then(Value::as_array)
                .and_then(|args| args.first())
                .and_then(Value::as_string)
                .map(str::to_owned)
        });
    let run_at_load = dictionary
        .get("RunAtLoad")
        .and_then(Value::as_boolean)
        .unwrap_or(false);
    let keep_alive = dictionary
        .get("KeepAlive")
        .is_some_and(|value| value.as_boolean().unwrap_or(true));
    let plist_disabled = dictionary
        .get("Disabled")
        .and_then(Value::as_boolean)
        .unwrap_or(false);
    Ok(StartupEntry {
        source,
        category: category.to_owned(),
        label,
        program,
        run_at_load,
        keep_alive,
        plist_disabled,
    })
}

/// Runs `/bin/launchctl`; a trait so tests never touch real launchd state.
pub trait Launchctl {
    fn run(&mut self, args: &[&str]) -> io::Result<String>;
}

pub struct SystemLaunchctl;

impl Launchctl for SystemLaunchctl {
    fn run(&mut self, args: &[&str]) -> io::Result<String> {
        let output = std::process::Command::new("/bin/launchctl")
            .args(args)
            .output()?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(io::Error::other(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ))
        }
    }
}

/// Labels marked disabled in `launchctl print-disabled gui/<uid>` output
/// (`=> disabled` on macOS 13+, `=> true` on older releases).
pub fn parse_disabled(output: &str) -> std::collections::HashSet<String> {
    output
        .lines()
        .filter_map(|line| {
            let (label, state) = line.trim().split_once("=>")?;
            matches!(state.trim(), "disabled" | "true")
                .then(|| label.trim().trim_matches('"').to_owned())
        })
        .collect()
}

/// Labels that `launchctl print-disabled` lists as `=> enabled`: an explicit override that wins
/// over the plist's own `Disabled` key (`=> false` on older releases).
pub fn parse_enabled_overrides(output: &str) -> std::collections::HashSet<String> {
    output
        .lines()
        .filter_map(|line| {
            let (label, state) = line.trim().split_once("=>")?;
            matches!(state.trim(), "enabled" | "false")
                .then(|| label.trim().trim_matches('"').to_owned())
        })
        .collect()
}

/// Non-Apple LaunchAgents load into `gui/<uid>`; only they may be toggled.
pub fn is_toggleable(entry: &StartupEntry) -> bool {
    entry.category.ends_with("LaunchAgents")
        && !entry.category.starts_with("macOS")
        && !entry.label.starts_with("com.apple.")
}

/// launchctl targets are passed as one argv element (no shell), so only
/// structurally unsafe labels are refused: empty, leading '-', '/', whitespace
/// or control characters.
fn label_is_valid(label: &str) -> bool {
    !label.is_empty()
        && !label.starts_with('-')
        && !label
            .chars()
            .any(|c| c == '/' || c.is_whitespace() || c.is_control())
}

/// Single predicate shared by the UI flag and the backend check: the entry is
/// a non-Apple LaunchAgent, its label is well formed, and no non-toggleable
/// entry (e.g. a macOS item) in the inventory carries the same label.
pub fn can_toggle(inventory: &StartupInventory, entry: &StartupEntry) -> bool {
    is_toggleable(entry)
        && label_is_valid(&entry.label)
        && !inventory
            .entries
            .iter()
            .any(|other| other.label == entry.label && !is_toggleable(other))
}

/// Enable/disable a LaunchAgent for this user only. The label must come
/// from `inventory` and pass `can_toggle`; plists are never touched.
pub fn set_agent_enabled(
    inventory: &StartupInventory,
    uid: u32,
    label: &str,
    enabled: bool,
    launchctl: &mut impl Launchctl,
) -> io::Result<()> {
    let allowed = inventory
        .entries
        .iter()
        .any(|entry| entry.label == label && can_toggle(inventory, entry));
    if !allowed {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "bu öğe MacCare'den açılıp kapatılamaz",
        ));
    }
    let target = format!("gui/{uid}/{label}");
    launchctl
        .run(&[if enabled { "enable" } else { "disable" }, &target])
        .map(|_| ())
        .map_err(|error| {
            let detail = error.to_string();
            let detail = detail.trim();
            io::Error::other(if detail.is_empty() {
                "launchctl komutu başarısız oldu".to_owned()
            } else {
                format!("launchctl komutu başarısız oldu: {detail}")
            })
        })
}
