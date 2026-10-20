//! Yetkili yardımcı protokolü: bir JSON istek satırı → bir JSON yanıt satırı.
//! Ayrıştırma, doğrulama ve yürütme burada; soket ve imza denetimi gibi
//! platform parçaları `PeerVerifier`/`RootOpener` arkasındadır, böylece
//! testler root yetkisi olmadan sahte uygulamalarla çalışır. Yalnız std,
//! cap-std, serde, serde_json ve `crate::eraser` kullanır (yardımcı ikilisi
//! aynı dosyayı `#[path]` ile derler).
//!
//! Bu katman root olarak çalışan sürecin istek doğrulamasıdır: sabit kök
//! listesi dışında hiçbir yol açılamaz, göreli yol bileşen bileşen ve
//! bağlantı izlemeden yürünür, silinecek öğe istekteki dev/ino ile eşleşmelidir.

use std::{
    ffi::{OsStr, OsString},
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::UnixStream,
    path::{Component, Path, PathBuf},
    time::Duration,
};

use cap_std::{
    ambient_authority,
    fs::{Dir, Metadata, MetadataExt},
};
use serde::{Deserialize, Serialize};

pub const SOCKET_PATH: &str = "/var/run/com.maccare.helper.sock";
pub const APP_EXECUTABLE: &str = "/Applications/MacCare.app/Contents/MacOS/maccare";
pub const APP_IDENTIFIER: &str = "com.maccare.desktop";
pub const MAX_LINE: u64 = 8 * 1024;
/// İstek satırını bekleme sınırı: sessiz bir bağlantı yardımcıyı kilitlemesin.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

/// Yardımcının dokunabileceği sabit kökler; başka kök ayrıştırılamaz.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum HelperRoot {
    /// `/Library/Caches`
    SystemCaches,
    /// `/Library/Logs`
    SystemLogs,
    /// `/Volumes/<ad>/.Trashes/<gönderen uid>`
    ExternalTrash(String),
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum EraseMode {
    Delete,
    SecureDelete,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub enum Request {
    Ping,
    Size {
        root: HelperRoot,
    },
    Erase {
        root: HelperRoot,
        rel: String,
        dev: u64,
        ino: u64,
        mode: EraseMode,
    },
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct Response {
    pub ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub freed: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

impl Response {
    pub fn fail(reason: impl Into<String>) -> Self {
        Self {
            reason: Some(reason.into()),
            ..Self::default()
        }
    }
}

/// Bağlanan sürecin denetim jetonundan çıkarılan kimliği.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Peer {
    pub uid: u32,
    pub path: PathBuf,
    pub identifier: Option<String>,
    pub signature_valid: bool,
}

pub trait PeerVerifier {
    fn identify(&self, stream: &UnixStream) -> io::Result<Peer>;
}

pub trait RootOpener {
    fn open(&self, root: &HelperRoot, uid: u32) -> io::Result<Dir>;
}

/// Sabit kökün mutlak yolu; `uid` gönderenin denetim jetonundan gelir.
pub fn root_path(root: &HelperRoot, uid: u32) -> PathBuf {
    match root {
        HelperRoot::SystemCaches => PathBuf::from("/Library/Caches"),
        HelperRoot::SystemLogs => PathBuf::from("/Library/Logs"),
        HelperRoot::ExternalTrash(volume) => Path::new("/Volumes")
            .join(volume)
            .join(".Trashes")
            .join(uid.to_string()),
    }
}

/// Gönderen yalnız /Applications'daki MacCare ise ve imzası geçerliyse kabul.
pub fn authorize(peer: &Peer) -> Result<(), String> {
    if !peer.signature_valid {
        return Err("kod imzası geçersiz".to_owned());
    }
    if peer.path != Path::new(APP_EXECUTABLE) {
        return Err(format!("beklenmeyen istemci: {}", peer.path.display()));
    }
    if peer.identifier.as_deref() != Some(APP_IDENTIFIER) {
        return Err("beklenmeyen imza kimliği".to_owned());
    }
    Ok(())
}

/// Tek istek satırını ayrıştırır ve doğrular.
pub fn parse_request(line: &str) -> Result<Request, String> {
    if line.len() as u64 > MAX_LINE {
        return Err("istek çok uzun".to_owned());
    }
    let request: Request = serde_json::from_str(line.trim_end())
        .map_err(|error| format!("geçersiz istek: {error}"))?;
    match &request {
        Request::Ping => {}
        Request::Size { root } => validate_root(root)?,
        Request::Erase { root, rel, .. } => {
            validate_erase(root, rel)?;
        }
    }
    Ok(request)
}

fn validate_root(root: &HelperRoot) -> Result<(), String> {
    if let HelperRoot::ExternalTrash(volume) = root
        && (volume.is_empty()
            || volume.contains('\0')
            || volume.contains('/')
            || volume == "."
            || volume == "..")
    {
        return Err("geçersiz birim adı".to_owned());
    }
    Ok(())
}

/// Silme isteğinin kökü ve yolu; `parse_request` ve `handle` aynı kapıdan geçer.
fn validate_erase(root: &HelperRoot, rel: &str) -> Result<PathBuf, String> {
    validate_root(root)?;
    let rel = validate_rel(rel)?;
    let first = rel.components().next().map(|part| part.as_os_str());
    if is_system_root(root) && first.is_some_and(is_apple_name) {
        return Err("macOS bileşenlerine dokunulmaz".to_owned());
    }
    Ok(rel)
}

fn is_system_root(root: &HelperRoot) -> bool {
    matches!(root, HelperRoot::SystemCaches | HelperRoot::SystemLogs)
}

/// `com.apple` ya da `com.apple.*`; APFS büyük-küçük harf duyarsız olduğu için
/// karşılaştırma küçük harfle yapılır (`COM.APPLE.x` aynı klasördür).
fn is_apple_name(name: &OsStr) -> bool {
    let lower = name.to_string_lossy().to_lowercase();
    lower == "com.apple" || lower.starts_with("com.apple.")
}

/// Köke göreli yol: mutlak yol, `..`, `.`, boş bileşen ve NUL reddedilir.
pub fn validate_rel(rel: &str) -> Result<PathBuf, String> {
    if rel.is_empty()
        || rel.contains('\0')
        || rel.starts_with('/')
        || rel
            .split('/')
            .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err("geçersiz göreli yol".to_owned());
    }
    let path = PathBuf::from(rel);
    if !path
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Err("geçersiz göreli yol".to_owned());
    }
    Ok(path)
}

/// Doğrulanmış isteği yürütür.
pub fn handle(request: &Request, uid: u32, roots: &impl RootOpener) -> Response {
    match request {
        Request::Ping => Response {
            ok: true,
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            ..Response::default()
        },
        Request::Size { root } => match root_bytes(root, uid, roots) {
            Ok(bytes) => Response {
                ok: true,
                bytes: Some(bytes),
                ..Response::default()
            },
            Err(error) => Response::fail(error.to_string()),
        },
        Request::Erase {
            root,
            rel,
            dev,
            ino,
            mode,
        } => match erase_item(root, rel, (*dev, *ino), *mode, uid, roots) {
            Ok(freed) => Response {
                ok: true,
                freed: Some(freed),
                ..Response::default()
            },
            Err(error) => Response::fail(error.to_string()),
        },
    }
}

/// Kökteki silinebilir normal dosyaların toplamı: sistem köklerinde
/// `com.apple.*` (yardımcının silmeyeceği) klasörler sayılmaz.
fn root_bytes(root: &HelperRoot, uid: u32, roots: &impl RootOpener) -> io::Result<u64> {
    validate_root(root).map_err(|reason| io::Error::new(io::ErrorKind::InvalidInput, reason))?;
    let dir = roots.open(root, uid)?;
    let device = dir.metadata(".")?.dev();
    let skip_apple = is_system_root(root);
    let mut total = 0u64;
    for entry in dir.entries()? {
        let name = entry?.file_name();
        if !(skip_apple && is_apple_name(&name)) {
            total = total.saturating_add(entry_bytes(&dir, &name, device));
        }
    }
    Ok(total)
}

fn erase_item(
    root: &HelperRoot,
    rel: &str,
    (dev, ino): (u64, u64),
    mode: EraseMode,
    uid: u32,
    roots: &impl RootOpener,
) -> io::Result<u64> {
    let rel = validate_erase(root, rel)
        .map_err(|reason| io::Error::new(io::ErrorKind::InvalidInput, reason))?;
    let dir = roots.open(root, uid)?;
    let device = dir.metadata(".")?.dev();
    let (parent, name) = open_parent(&dir, &rel, device)?;
    // `erase` adı denetler, dönen kimliği silmeden hemen önce yeniden
    // karşılaştırır ve ağacı ön taramadan geçirir; kök diskinden çıkılmaz.
    crate::eraser::erase(
        &parent,
        &name,
        device,
        mode == EraseMode::SecureDelete,
        |parent, leaf| -> io::Result<Metadata> {
            let meta = parent.symlink_metadata(leaf)?;
            if meta.file_type().is_symlink() {
                return Err(invalid("sembolik bağlantı silinmez"));
            }
            if meta.dev() != dev || meta.ino() != ino {
                return Err(invalid("öğe taramadan sonra değişti"));
            }
            Ok(meta)
        },
    )
}

/// Ara klasörleri sembolik bağlantı izlemeden, dev/ino doğrulayarak açar.
fn open_parent(root: &Dir, rel: &Path, device: u64) -> io::Result<(Dir, OsString)> {
    let parts = rel.components().collect::<Vec<_>>();
    let (leaf, middle) = parts.split_last().ok_or_else(|| invalid("boş yol"))?;
    let mut current = root.try_clone()?;
    for part in middle {
        current = open_child(&current, part.as_os_str())?;
        if current.metadata(".")?.dev() != device {
            return Err(invalid("ara klasör başka bir diskte"));
        }
    }
    Ok((current, leaf.as_os_str().to_os_string()))
}

/// Tek girdinin normal dosya toplamı; bağlantı izlenmez, disk geçilmez.
/// Okunamayan girdi 0 sayılır: tek erişilemeyen dosya toplamı düşürmesin.
// ponytail: boyut bir tahmindir; okunamayan alt ağaç eksik sayılır.
fn entry_bytes(dir: &Dir, name: &OsStr, device: u64) -> u64 {
    let Ok(meta) = dir.symlink_metadata(name) else {
        return 0;
    };
    if meta.file_type().is_symlink() || meta.dev() != device {
        return 0;
    }
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let Ok(child) = open_child(dir, name) else {
        return 0;
    };
    let Ok(entries) = child.entries() else {
        return 0;
    };
    entries.flatten().fold(0u64, |total, entry| {
        total.saturating_add(entry_bytes(&child, &entry.file_name(), device))
    })
}

/// Bir bağlantıya hizmet eder: önce gönderen, sonra tek istek, tek yanıt.
pub fn serve_connection(
    stream: &UnixStream,
    verifier: &impl PeerVerifier,
    roots: &impl RootOpener,
) -> io::Result<()> {
    let peer = verifier
        .identify(stream)
        .map_err(|error| error.to_string())
        .and_then(|peer| authorize(&peer).map(|()| peer));
    let response = match peer {
        Err(reason) => Response::fail(format!("yönetici izni geçersiz: {reason}")),
        Ok(peer) => match read_request(stream) {
            Ok(request) => handle(&request, peer.uid, roots),
            Err(reason) => Response::fail(reason),
        },
    };
    let mut out = serde_json::to_string(&response).map_err(io::Error::other)?;
    out.push('\n');
    let mut writer = stream;
    writer.write_all(out.as_bytes())
}

fn read_request(stream: &UnixStream) -> Result<Request, String> {
    stream
        .set_read_timeout(Some(READ_TIMEOUT))
        .map_err(|error| error.to_string())?;
    let mut line = String::new();
    BufReader::new(Read::take(stream, MAX_LINE))
        .read_line(&mut line)
        .map_err(|error| format!("geçersiz istek: {error}"))?;
    parse_request(&line)
}

/// Gerçek kökler: `/`'dan bileşen bileşen, bağlantı izlemeden açılır.
pub struct SystemRoots;

impl RootOpener for SystemRoots {
    fn open(&self, root: &HelperRoot, uid: u32) -> io::Result<Dir> {
        let top = Dir::open_ambient_dir("/", ambient_authority())?;
        open_fixed_root(&top, root, uid)
    }
}

/// `root_path`'i `top` (üretimde `/`) altından açar. Harici birim ancak
/// `/Volumes/<ad>` `/Volumes`'tan farklı bir diskse (bağlama noktası) ve
/// `.Trashes/<uid>` aynı birimdeyse kabul edilir.
// ponytail: birim kimliği ad + bağlama noktası + silmede dev/ino ile sabitlenir;
// UUID (getattrlist FFI) gerekirse burada eklenir (plan P11).
pub fn open_fixed_root(top: &Dir, root: &HelperRoot, uid: u32) -> io::Result<Dir> {
    validate_root(root).map_err(|reason| io::Error::new(io::ErrorKind::InvalidInput, reason))?;
    let path = root_path(root, uid);
    let mut current = top.try_clone()?;
    let mut devices = Vec::new();
    for component in path.components() {
        let Component::Normal(name) = component else {
            continue;
        };
        current = open_child(&current, name)?;
        devices.push(current.metadata(".")?.dev());
    }
    if matches!(root, HelperRoot::ExternalTrash(_))
        && (devices[1] == devices[0] || devices[2..].iter().any(|dev| *dev != devices[1]))
    {
        return Err(invalid("birim bir bağlama noktası değil"));
    }
    Ok(current)
}

/// Tek alt klasörü açar: sembolik bağlantı reddi, açılış öncesi/sonrası dev/ino eşliği.
fn open_child(parent: &Dir, name: &OsStr) -> io::Result<Dir> {
    let before = parent.symlink_metadata(name)?;
    if before.file_type().is_symlink() || !before.is_dir() {
        return Err(invalid("yol gerçek bir klasör değil"));
    }
    let opened = parent.open_dir(name)?;
    let after = opened.metadata(".")?;
    if after.dev() != before.dev() || after.ino() != before.ino() {
        return Err(invalid("klasör açılırken değişti"));
    }
    Ok(opened)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
