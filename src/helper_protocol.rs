//! Yetkili yardımcı protokolü. Bağlantı başına tek istek:
//!
//! 1. Yardımcı gönderenin denetim jetonunu okur ve doğrular. Ret: tek
//!    `Response` satırı (`{"ok":false,"reason":…}`), bağlantı kapanır.
//! 2. Kabul: yardımcı `Challenge` satırı yazar: `{"nonce":"<64 hex>"}`.
//! 3. İstemci tek `Envelope` satırı yazar: `{"nonce":"<aynı>","request":{"op":…}}`.
//! 4. Yardımcı jetonu yeniden okur; doğrulanan jetonla birebir aynı değilse
//!    ret. `erase` ise `auth` alanındaki yetki dış biçimi `ERASE_RIGHT`'ı
//!    etkileşimsiz vermeli (her sistem temizliğinde parola/Touch ID, spec
//!    K8); `size` ve `ping` yetki taşımaz. Sonra tek `Response` satırı yazar.
//!
//! Nonce neden gerekli: XNU `LOCAL_PEERTOKEN`'ı bağlantı anında saklamaz,
//! `getsockopt` anında soketin son kullanıcısı olan sürecin o anki
//! görüntüsünden okur. Bir süreç bağlanıp isteği tampona yazar ve izinli
//! ikiliye `execv` yaparsa doğrulama izinli ikiliyi görür; jeton PID
//! yeniden kullanımını kapatır ama bu yarışı kapatmaz. Doğrulamadan önce
//! tampona yazılan satır nonce'u bilemez; istekten sonraki jeton eşliği de
//! nonce'u okuyup isteği yazanın doğrulanan süreç olduğunu bağlar.
//!
//! Ayrıştırma, doğrulama ve yürütme burada; soket ve imza denetimi gibi
//! platform parçaları `PeerVerifier`/`RootOpener` arkasındadır, böylece
//! testler root yetkisi olmadan sahte uygulamalarla çalışır. Yalnız std,
//! cap-std, libc, serde, serde_json ve `crate::eraser` kullanır (yardımcı
//! ikilisi aynı dosyayı `#[path]` ile derler).
//!
//! Bu katman root olarak çalışan sürecin istek doğrulamasıdır: sabit kök
//! listesi dışında hiçbir yol açılamaz, göreli yol bileşen bileşen ve
//! bağlantı izlemeden yürünür, silinecek öğe istekteki dev/ino ile eşleşmelidir.
//! Yanıtlar sabit Türkçe nedenler taşır; işletim sistemi ayrıntısı ve yollar
//! yalnız `eprintln!` ile stderr'e yazılır (yardımcıda bilinçli olarak
//! atılır, bkz. `src/bin/maccare-helper.rs`).

use std::{
    collections::HashSet,
    ffi::{OsStr, OsString},
    io::{self, Read, Write},
    os::unix::{io::AsRawFd as _, net::UnixStream},
    path::{Component, Path, PathBuf},
    time::{Duration, Instant},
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
/// İstek satırının tamamı için toplam süre: damla damla yazan bağlantı
/// yardımcıyı kilitlemesin.
const READ_TIMEOUT: Duration = Duration::from_secs(10);
/// `size` ölçüm bütçesi; aşılınca kısmi toplam değil hata döner.
const SIZE_MAX_ENTRIES: u64 = 2_000_000;
const SIZE_TIME_LIMIT: Duration = Duration::from_secs(20);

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

#[derive(Clone, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "op", rename_all = "lowercase", deny_unknown_fields)]
pub enum Request {
    /// Boş yapı: birim varyant `deny_unknown_fields`'ı uygulamaz (`auth` vb.
    /// fazla alan sessizce kabul edilirdi).
    Ping {},
    Size {
        root: HelperRoot,
    },
    Erase {
        root: HelperRoot,
        rel: String,
        dev: u64,
        ino: u64,
        mode: EraseMode,
        /// İstemcinin işlem başına aldığı `ERASE_RIGHT` yetkisinin
        /// `AuthorizationExternalForm`'u (32 bayt), onaltılık (64 karakter).
        /// Eksikse boş kalır ve doğrulamada "yetki geçersiz" olur.
        #[serde(default)]
        auth: String,
    },
}

/// Elle: `auth` (yetki dış biçimi) hiçbir `{:?}` çıktısına girmez.
impl std::fmt::Debug for Request {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ping {} => f.write_str("Ping"),
            Self::Size { root } => f.debug_struct("Size").field("root", root).finish(),
            Self::Erase {
                root,
                rel,
                dev,
                ino,
                mode,
                ..
            } => f
                .debug_struct("Erase")
                .field("root", root)
                .field("rel", rel)
                .field("dev", dev)
                .field("ino", ino)
                .field("mode", mode)
                .field("auth", &"<redacted>")
                .finish(),
        }
    }
}

/// Her `erase` için istemcinin aldığı yetki hakkı (spec K8).
pub const ERASE_RIGHT: &str = "com.maccare.helper.erase";
/// Yetki dış biçimi eksik, bozuk ya da `ERASE_RIGHT`'ı vermiyor; istemci bu
/// yanıtta yetkiyi bir kez yeniler.
pub const AUTH_INVALID: &str = "yetki geçersiz";
/// Yardımcı `ERASE_RIGHT` kuralını kuramadı: yeni parola işe yaramaz,
/// istemci yenilemeden durur.
pub const ERASE_RULE_MISSING: &str = "yetki kuralı kurulamadı";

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
    /// Yalnız `ping`: `ERASE_RIGHT` kuralı kurulu mu. Alanı göndermeyen eski
    /// yardımcıda `None` (yanıtta `deny_unknown_fields` yok; geriye uyumlu).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_ready: Option<bool>,
}

impl Response {
    pub fn fail(reason: impl Into<String>) -> Self {
        Self {
            reason: Some(reason.into()),
            ..Self::default()
        }
    }
}

/// Doğrulamadan sonra yardımcının ilk satırı.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub nonce: String,
}

/// İstemcinin tek istek satırı; `nonce` son `Challenge`'dakiyle aynı olmalı.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    pub nonce: String,
    pub request: Request,
}

/// Ham denetim jetonu (`audit_token_t`, 32 bayt; pid ve pid sürümü dahil).
pub type Token = [u32; 8];

/// Bağlanan sürecin denetim jetonundan çıkarılan kimliği.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Peer {
    pub uid: u32,
    /// `uid` yerel `admin` grubunun (gid 80) üyesi mi.
    pub admin: bool,
    pub path: PathBuf,
    pub identifier: Option<String>,
    pub signature_valid: bool,
}

pub trait PeerVerifier {
    /// Soketin karşı tarafının şu anki denetim jetonu.
    fn token(&self, stream: &UnixStream) -> io::Result<Token>;
    /// Jetondaki sürecin kimliği.
    fn identify(&self, token: &Token) -> io::Result<Peer>;
    /// Yetki dış biçimi `ERASE_RIGHT`'ı etkileşimsiz olarak veriyor mu.
    /// Hata metni yalnız günlüğe gider.
    fn check_erase_right(&self, external_form: &[u8; 32]) -> Result<(), String>;
    /// `ERASE_RIGHT` kuralı kurulu mu; değilse `erase` `ERASE_RULE_MISSING` ile
    /// reddedilir ve `ping` bunu `rule_ready` ile bildirir.
    fn erase_rule_ready(&self) -> bool;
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

/// Gönderen yalnız /Applications'daki imzalı MacCare ise ve kullanıcı
/// yöneticiyse kabul. Ret nedeni sabittir; gönderen yolu günlüğe yazılır.
pub fn authorize(peer: &Peer) -> Result<(), String> {
    if !peer.admin {
        return Err("yönetici değil".to_owned());
    }
    if peer.path != Path::new(APP_EXECUTABLE) {
        eprintln!(
            "maccare-helper: beklenmeyen istemci {}",
            peer.path.display()
        );
        return Err("beklenmeyen istemci".to_owned());
    }
    if peer.identifier.as_deref() != Some(APP_IDENTIFIER) {
        return Err("beklenmeyen imza kimliği".to_owned());
    }
    if !peer.signature_valid {
        return Err("kod imzası geçersiz".to_owned());
    }
    Ok(())
}

/// Tek istek satırını (zarfsız `Request`) ayrıştırır ve doğrular.
pub fn parse_request(line: &str) -> Result<Request, String> {
    validate_request(parse_json(line)?)
}

/// İstemcinin zarf satırını ayrıştırır; nonce eşleşmezse ret.
pub fn parse_envelope(line: &str, nonce: &str) -> Result<Request, String> {
    let envelope: Envelope = parse_json(line)?;
    if envelope.nonce != nonce {
        return Err("yardımcıyla doğrulama başarısız".to_owned());
    }
    validate_request(envelope.request)
}

fn parse_json<T: serde::de::DeserializeOwned>(line: &str) -> Result<T, String> {
    if line.len() as u64 > MAX_LINE {
        return Err("istek çok uzun".to_owned());
    }
    serde_json::from_str(line.trim_end()).map_err(|error| {
        eprintln!("maccare-helper: geçersiz istek: {error}");
        "geçersiz istek".to_owned()
    })
}

fn validate_request(request: Request) -> Result<Request, String> {
    match &request {
        Request::Ping {} => {}
        Request::Size { root } => validate_root(root)?,
        Request::Erase {
            root, rel, auth, ..
        } => {
            validate_erase(root, rel)?;
            decode_auth(auth)?;
        }
    }
    Ok(request)
}

/// 64 onaltılık karakter → 32 baytlık `AuthorizationExternalForm`.
pub fn decode_auth(hex: &str) -> Result<[u8; 32], String> {
    const INVALID: &str = AUTH_INVALID;
    let bytes = hex.as_bytes();
    // `from_str_radix` baştaki `+`'yı da kabul eder: önce yalnız onaltılık rakam.
    if bytes.len() != 64 || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return Err(INVALID.to_owned());
    }
    let mut form = [0u8; 32];
    let (pairs, _) = bytes.as_chunks::<2>();
    for (byte, pair) in form.iter_mut().zip(pairs) {
        let text = std::str::from_utf8(pair).map_err(|_| INVALID.to_owned())?;
        *byte = u8::from_str_radix(text, 16).map_err(|_| INVALID.to_owned())?;
    }
    Ok(form)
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
///
/// Sistem köklerinde (`/Library/Caches` herkese yazılabilir ve yapışkandır)
/// üst düzey girdi silinmez: root'a ait bir satıcı klasörü silinirse aynı adı
/// herhangi bir kullanıcı yeniden oluşturup root süreçlerinin yazdığı yere
/// bağlantı koyabilir. Bu kural `com.apple.*` klasörlerinin kendisini de
/// korur; ilk bileşen denetimi (P12) içeriklerini korur.
fn validate_erase(root: &HelperRoot, rel: &str) -> Result<PathBuf, String> {
    validate_root(root)?;
    let rel = validate_rel(rel)?;
    if is_system_root(root) {
        if rel.components().count() < 2 {
            return Err("üst düzey öğe silinmez; içeriğini seçin".to_owned());
        }
        if rel
            .components()
            .next()
            .is_some_and(|first| is_apple_name(first.as_os_str()))
        {
            return Err("macOS bileşenlerine dokunulmaz".to_owned());
        }
    }
    Ok(rel)
}

fn is_system_root(root: &HelperRoot) -> bool {
    matches!(root, HelperRoot::SystemCaches | HelperRoot::SystemLogs)
}

/// `com.apple` ya da `com.apple.*`; APFS büyük-küçük harf duyarsız olduğu için
/// karşılaştırma küçük harfle yapılır (`COM.APPLE.x` aynı klasördür).
pub fn is_apple_name(name: &OsStr) -> bool {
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

/// Yanıta giden neden; tam metin yalnız günlüğe. Özel hatalardan yalnız son
/// neden kalır: eraser'ın "<iç yol>: <neden>; hiçbir şey silinmedi" ve
/// "<ad>: <hata>" sarmalarındaki iç adlar atılır (nedenlerimiz `: ` içermez).
/// İşletim sistemi metni taşıyan neden ve OS hatası sabit metne çevrilir.
fn public_reason(error: &io::Error) -> String {
    eprintln!("maccare-helper: {error}");
    if error.raw_os_error().is_none() {
        let text = error.to_string();
        let last = text
            .rsplit_once(": ")
            .map_or(text.as_str(), |(_, last)| last);
        if !last.contains("os error") {
            return last.to_owned();
        }
    }
    match error.kind() {
        io::ErrorKind::NotFound => "öğe bulunamadı",
        io::ErrorKind::PermissionDenied => "izin yok",
        io::ErrorKind::DirectoryNotEmpty => "klasör boş değil",
        _ => "işlem başarısız",
    }
    .to_owned()
}

/// Doğrulanmış isteği yürütür. `erase` yetkisini denetlemez: tek üretim
/// girişi olan `serve_connection` bunu `check_erase_right` ile önce yapar.
pub fn handle(request: &Request, uid: u32, roots: &impl RootOpener) -> Response {
    match request {
        Request::Ping {} => Response {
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
            Err(error) => Response::fail(public_reason(&error)),
        },
        Request::Erase {
            root,
            rel,
            dev,
            ino,
            mode,
            ..
        } => match erase_item(root, rel, (*dev, *ino), *mode, uid, roots) {
            Ok(freed) => Response {
                ok: true,
                freed: Some(freed),
                ..Response::default()
            },
            Err(error) => Response::fail(public_reason(&error)),
        },
    }
}

fn root_bytes(root: &HelperRoot, uid: u32, roots: &impl RootOpener) -> io::Result<u64> {
    validate_root(root).map_err(|reason| io::Error::new(io::ErrorKind::InvalidInput, reason))?;
    let dir = roots.open(root, uid)?;
    let budget = Budget {
        entries: SIZE_MAX_ENTRIES,
        deadline: Instant::now() + SIZE_TIME_LIMIT,
    };
    measure(&dir, is_system_root(root), budget)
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
    // Paylaşımlı (grup/herkes yazılabilir) üst klasörde silinen ad başkası
    // tarafından yeniden oluşturulabilir; sistem kökünde yalnız korunan
    // klasörlerin içi silinir.
    // ponytail: yalnız mod bitleri; ACL ile yazma izni verilmiş klasörü görmez.
    // Gerekirse `acl_get_fd` ile ACL'li üst klasör de reddedilir.
    if is_system_root(root) && parent.metadata(".")?.mode() & 0o022 != 0 {
        return Err(invalid("üst klasör paylaşımlı; silinmez"));
    }
    // `erase` adı denetler, dönen kimliği silmeden hemen önce yeniden
    // karşılaştırır ve ağacı ön taramadan geçirir; kök diskinden çıkılmaz.
    // ponytail: ön taramanın göremediği bir nedenle (TCC, uchg, yarış) klasör
    // silmesi yarıda kalırsa iç alt klasörler kısmen boşalmış kalır; geri alma yok.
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

/// `size` ölçümünün girdi ve süre sınırı.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub entries: u64,
    pub deadline: Instant,
}

impl Budget {
    fn spend(&mut self) -> io::Result<()> {
        if self.entries == 0 || Instant::now() >= self.deadline {
            return Err(io::Error::other("ölçüm sınırı aşıldı"));
        }
        self.entries -= 1;
        Ok(())
    }
}

/// Bir `size` ölçümünün durumu.
struct Walk {
    budget: Budget,
    device: u64,
    /// Sistem kökü: `erase_item` kurallarıyla silinemeyen baytlar sayılmaz.
    system: bool,
    /// Sabit bağlantılı dosyalar (dev, ino) ile bir kez sayılır.
    seen: HashSet<(u64, u64)>,
}

/// Klasördeki silinebilir normal dosyaların toplamı; bağlantı izlenmez, disk
/// geçilmez. `system` iken `erase_item` ile tutarlı olarak sayılmaz: üst
/// düzey dosyalar, üst düzey `com.apple*` klasörleri ve grup/herkes
/// yazılabilir klasörler (içerikleriyle). Bütçe aşılırsa kısmi toplam
/// yerine hata döner.
pub fn measure(dir: &Dir, system: bool, budget: Budget) -> io::Result<u64> {
    let mut walk = Walk {
        budget,
        device: dir.metadata(".")?.dev(),
        system,
        seen: HashSet::new(),
    };
    let mut total = 0u64;
    for name in entry_names(dir)? {
        if !(system && is_apple_name(&name)) {
            total = total.saturating_add(entry_bytes(dir, &name, true, &mut walk)?);
        }
    }
    Ok(total)
}

/// Adlar önce toplanır: yineleyici açık kalırsa derinlik başına iki fd tutulur.
fn entry_names(dir: &Dir) -> io::Result<Vec<OsString>> {
    dir.entries()?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect()
}

/// Okunamayan girdi 0 sayılır; yalnız bütçe aşımı hata döner.
// ponytail: boyut bir tahmindir; okunamayan alt ağaç eksik sayılır.
fn entry_bytes(dir: &Dir, name: &OsStr, top: bool, walk: &mut Walk) -> io::Result<u64> {
    walk.budget.spend()?;
    let Ok(meta) = dir.symlink_metadata(name) else {
        return Ok(0);
    };
    if meta.file_type().is_symlink() || meta.dev() != walk.device {
        return Ok(0);
    }
    if meta.is_file() {
        let erasable = !(top && walk.system)
            && (meta.nlink() <= 1 || walk.seen.insert((meta.dev(), meta.ino())));
        return Ok(if erasable { meta.len() } else { 0 });
    }
    if !meta.is_dir() || (walk.system && meta.mode() & 0o022 != 0) {
        return Ok(0);
    }
    let Ok(child) = open_child(dir, name) else {
        return Ok(0);
    };
    let Ok(names) = entry_names(&child) else {
        return Ok(0);
    };
    let mut total = 0u64;
    for child_name in names {
        total = total.saturating_add(entry_bytes(&child, &child_name, false, walk)?);
    }
    Ok(total)
}

/// Bir bağlantıya hizmet eder (sıra modül belgesinde); gönderilen son yanıtı döner.
pub fn serve_connection(
    stream: &UnixStream,
    verifier: &impl PeerVerifier,
    roots: &impl RootOpener,
) -> io::Result<Response> {
    let response = match verified_peer(stream, verifier) {
        Err(reason) => Response::fail(format!("yönetici izni geçersiz: {reason}")),
        Ok((peer, token)) => {
            let nonce = new_nonce()?;
            write_line(
                stream,
                &Challenge {
                    nonce: nonce.clone(),
                },
            )?;
            match read_request(stream, READ_TIMEOUT, &nonce) {
                Err(reason) => Response::fail(reason),
                // İsteği yazan, doğrulanan süreç görüntüsü olmalı.
                Ok(request) => match verifier.token(stream) {
                    Ok(again) if again == token => {
                        match pending_bytes(stream).and_then(|_| check_right(&request, verifier)) {
                            Ok(()) => Response {
                                rule_ready: matches!(request, Request::Ping {})
                                    .then(|| verifier.erase_rule_ready()),
                                ..handle(&request, peer.uid, roots)
                            },
                            Err(reason) => Response::fail(reason),
                        }
                    }
                    _ => Response::fail("yönetici izni geçersiz: gönderen değişti"),
                },
            }
        }
    };
    write_line(stream, &response)?;
    Ok(response)
}

const TRAILING: &str = "istekten sonra fazla veri";

/// İstek satırından sonra sokette okunmamış bayt varsa ret (`FIONREAD`):
/// okuma parçasının tam sonunda biten satırın ardındaki veri `read_request`'e
/// hiç gelmez.
fn pending_bytes(stream: &UnixStream) -> Result<(), String> {
    let mut pending: libc::c_int = 0;
    // SAFETY: canlı soket ve `int` çıktı arabelleği.
    if unsafe { libc::ioctl(stream.as_raw_fd(), libc::FIONREAD, &mut pending) } != 0 {
        eprintln!(
            "maccare-helper: FIONREAD başarısız: {}",
            io::Error::last_os_error()
        );
        return Err("geçersiz istek".to_owned());
    }
    if pending > 0 {
        return Err(TRAILING.to_owned());
    }
    Ok(())
}

/// `erase` her istekte yetki dış biçimini taşır (spec K8); diğerleri sormaz.
fn check_right(request: &Request, verifier: &impl PeerVerifier) -> Result<(), String> {
    let Request::Erase { auth, .. } = request else {
        return Ok(());
    };
    if !verifier.erase_rule_ready() {
        return Err(ERASE_RULE_MISSING.to_owned());
    }
    let form = decode_auth(auth)?;
    verifier.check_erase_right(&form).map_err(|error| {
        eprintln!("maccare-helper: yetki reddedildi: {error}");
        AUTH_INVALID.to_owned()
    })
}

fn verified_peer(
    stream: &UnixStream,
    verifier: &impl PeerVerifier,
) -> Result<(Peer, Token), String> {
    let (peer, token) = verifier
        .token(stream)
        .and_then(|token| Ok((verifier.identify(&token)?, token)))
        .map_err(|error| {
            eprintln!("maccare-helper: gönderen doğrulanamadı: {error}");
            "gönderen doğrulanamadı".to_owned()
        })?;
    authorize(&peer)?;
    Ok((peer, token))
}

/// 32 baytlık rastgele nonce, onaltılık.
fn new_nonce() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    // SAFETY: 32 baytlık yazılabilir tampon (getentropy en çok 256 bayt alır).
    if unsafe { libc::getentropy(bytes.as_mut_ptr().cast(), bytes.len()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn write_line(stream: &UnixStream, value: &impl Serialize) -> io::Result<()> {
    let mut out = serde_json::to_string(value).map_err(io::Error::other)?;
    out.push('\n');
    let mut writer = stream;
    writer.write_all(out.as_bytes())
}

/// Tek zarf satırını `timeout` toplam süre içinde okur, ayrıştırır ve
/// `nonce`'u denetler.
pub fn read_request(
    stream: &UnixStream,
    timeout: Duration,
    nonce: &str,
) -> Result<Request, String> {
    const TIMED_OUT: &str = "istek zaman aşımına uğradı";
    let deadline = Instant::now() + timeout;
    let mut line = Vec::new();
    let mut chunk = [0u8; 512];
    while !line.contains(&b'\n') && line.len() as u64 <= MAX_LINE {
        let left = deadline
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
            .ok_or_else(|| TIMED_OUT.to_owned())?;
        stream
            .set_read_timeout(Some(left))
            .map_err(|_| "geçersiz istek".to_owned())?;
        match (&*stream).read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => line.extend_from_slice(&chunk[..read]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error)
                if matches!(
                    error.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                return Err(TIMED_OUT.to_owned());
            }
            Err(error) => {
                eprintln!("maccare-helper: istek okunamadı: {error}");
                return Err("geçersiz istek".to_owned());
            }
        }
    }
    // Bağlantı başına tek satır: ardından gelen bayt sessizce atılmaz.
    if let Some(end) = line.iter().position(|byte| *byte == b'\n')
        && line.len() > end + 1
    {
        return Err(TRAILING.to_owned());
    }
    let line = String::from_utf8(line).map_err(|_| "geçersiz istek".to_owned())?;
    parse_envelope(&line, nonce)
}

/// Gerçek kökler: `/`'dan bileşen bileşen, bağlantı izlemeden açılır.
pub struct SystemRoots;

impl RootOpener for SystemRoots {
    fn open(&self, root: &HelperRoot, uid: u32) -> io::Result<Dir> {
        let top = Dir::open_ambient_dir("/", ambient_authority())?;
        open_fixed_root(&top, root, uid)
    }
}

/// `root_path`'i `top` (üretimde `/`) altından açar.
///
/// Harici Çöp (`Volumes`, `<ad>`, `.Trashes`, `<uid>`): `<ad>` `Volumes`'tan
/// farklı bir diskte (bağlama noktası) ve yerel (`MNT_LOCAL`; ağ/FUSE birimi
/// yardımcıyı askıda bırakmasın) olmalı; `.Trashes` ve `<uid>` (`devices[2..]`)
/// aynı birimde kalmalı, içine başka bir disk bağlanmış olmamalı; `<uid>`
/// klasörü gönderene ait olmalı (savunma derinliği).
// ponytail: birim kimliği ad + bağlama noktası + silmede dev/ino ile sabitlenir;
// UUID (getattrlist FFI) gerekirse burada eklenir (plan P11).
// ponytail: MNT_LOCAL birim açıldıktan sonra denetlenir; askıdaki bir ağ
// biriminde `open_child`'ın kendisi bekleyebilir; yardımcıdaki bağlantı
// izleme süresi (`CONNECTION_LIMIT`) bu durumda süreci sonlandırır.
// ponytail: "sahipliği yok say" açık birimlerde `st_uid` çağıranın kimliğine
// göre raporlanabilir; meşru Çöp reddedilirse bu şart gözden geçirilir.
pub fn open_fixed_root(top: &Dir, root: &HelperRoot, uid: u32) -> io::Result<Dir> {
    validate_root(root).map_err(|reason| io::Error::new(io::ErrorKind::InvalidInput, reason))?;
    let external = matches!(root, HelperRoot::ExternalTrash(_));
    let path = root_path(root, uid);
    let mut current = top.try_clone()?;
    let mut devices = Vec::new();
    for component in path.components() {
        let Component::Normal(name) = component else {
            continue;
        };
        current = open_child(&current, name)?;
        let meta = current.metadata(".")?;
        let device = meta.dev();
        if external {
            let refused = match devices.len() {
                0 => false,
                1 => device == devices[0] || !is_local_volume(&current)?,
                _ => device != devices[1],
            };
            if refused {
                return Err(invalid("birim yerel bir bağlama noktası değil"));
            }
            if devices.len() == 3 && meta.uid() != uid {
                return Err(invalid("Çöp klasörü bu kullanıcıya ait değil"));
            }
        }
        devices.push(device);
    }
    Ok(current)
}

/// Klasörün bulunduğu dosya sistemi yerel mi (`fstatfs` → `MNT_LOCAL`).
pub fn is_local_volume(dir: &Dir) -> io::Result<bool> {
    let mut stats = std::mem::MaybeUninit::<libc::statfs>::uninit();
    // SAFETY: geçerli dizin tutamacı ve yazılabilir `statfs` arabelleği.
    if unsafe { libc::fstatfs(dir.as_raw_fd(), stats.as_mut_ptr()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `fstatfs` başarıyla döndü; yapı dolduruldu.
    let stats = unsafe { stats.assume_init() };
    Ok(stats.f_flags & libc::MNT_LOCAL as u32 != 0)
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
