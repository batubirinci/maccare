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
    Ok(StartupEntry {
        source,
        category: category.to_owned(),
        label,
        program,
        run_at_load,
        keep_alive,
    })
}
