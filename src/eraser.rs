//! Kalıcı ve güvenli silme. Yalnız std + cap-std + libc kullanır; yetkili
//! yardımcı (`src/bin/maccare-helper.rs`) aynı dosyayı `#[path]` ile derler.
//!
//! Kapılar taşımayla aynıdır: dizin tutamacına göreli işlem, sembolik bağlantı
//! asla izlenmez (bağlantının yalnız kendisi silinir), alt klasörler açılırken
//! dev/ino doğrulanır, başka diske geçilmez.
//!
//! Kalan yarış: macOS'ta `funlinkat` yok; `unlinkat` ada göre çalışır. Son
//! `lstat` ile `unlinkat` arasında ad başka öğeyle değiştirilirse araya konan
//! öğe silinebilir (bağlantı izlenmez, kök dışına çıkılmaz). Güvenli silmede
//! sıfırlanan içerik açık tutamaçta ino ile doğrulanır.

use std::{
    ffi::{CString, OsStr, OsString},
    fs::File,
    io::{self, Write},
    os::unix::{
        ffi::OsStrExt as _,
        fs::MetadataExt as _,
        io::{AsRawFd as _, FromRawFd as _},
    },
    path::Path,
};

use cap_std::fs::{Dir, Metadata, MetadataExt};

// ponytail: tek sıfır geçişi; SSD/APFS'te çok geçiş ek güvence vermez.
const ZERO_CHUNK: usize = 1024 * 1024;

/// `verify` incelenen kimliği yeniden doğruladıktan sonra `parent` içindeki
/// `name` öğesini siler. `verify` doğruladığı `lstat` sonucunu döner; silmeden
/// hemen önceki `lstat` aynı dev/ino'yu göstermezse öğe "değişmiş" sayılır.
/// Dönen değer geri açılan alandır (`reclaimed_by`): seyrek dosyada ayrılan bloklar, sabit
/// bağlantıda son bağlantı gidince verinin boyu.
pub fn erase(
    parent: &Dir,
    name: &OsStr,
    device: u64,
    secure: bool,
    verify: impl Fn(&Dir, &OsStr) -> io::Result<Metadata>,
) -> io::Result<u64> {
    erase_with(parent, name, device, secure, false, verify)
}

/// `erase`, ama sahibi olduğumuz, okunup gezilebilen salt okunur klasörlerin yazma
/// bitini silmeden önce açar. Yalnız Çöp'ü boşaltma kullanır: kullanıcı Çöp'ün içindekileri
/// zaten atmıştır ve Finder da böyle boşaltır (Go modül önbelleği 0555 klasörlerle gelir).
pub fn erase_repairing(
    parent: &Dir,
    name: &OsStr,
    device: u64,
    secure: bool,
    verify: impl Fn(&Dir, &OsStr) -> io::Result<Metadata>,
) -> io::Result<u64> {
    erase_with(parent, name, device, secure, true, verify)
}

fn erase_with(
    parent: &Dir,
    name: &OsStr,
    device: u64,
    secure: bool,
    repair: bool,
    verify: impl Fn(&Dir, &OsStr) -> io::Result<Metadata>,
) -> io::Result<u64> {
    check_name(name)?;
    let verified = verify(parent, name)?;
    let meta = parent.symlink_metadata(name)?;
    if meta.dev() != verified.dev() || meta.ino() != verified.ino() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "doğrulamadan sonra değişmiş; silinmedi",
        ));
    }
    preflight(parent, name, &meta, device, secure, repair)?;
    remove_known(parent, name, &meta, device, secure, repair)
}

/// Salt okunur ön tarama: silme yarıda kalıp klasörü ya da paketi bozmasın
/// diye, bilinen her ret nedeni öğeye dokunmadan önce aranır. Tek uyumsuz
/// girdi "<göreli yol>: <neden>; hiçbir şey silinmedi" ile reddeder.
// ponytail: ön tarama ile silme arasında ağaç değişebilir (yeni sabit
// bağlantı, izin, bayrak, bağlama noktası); ayrıca `faccessat` yapışkan klasörde
// başkasına ait girdiyi ve macOS App Management (TCC) EPERM'ini görmez. Bu
// durumlarda silme yine yarıda kalabilir. Değişmez bayraklar (uchg) `fstatat`
// ile ayrıca aranır. Ağaç iki kez yürünür (ön tarama + silme); çok büyük
// klasörde süre ikiye katlanır.
fn preflight(
    parent: &Dir,
    name: &OsStr,
    meta: &Metadata,
    device: u64,
    secure: bool,
    repair: bool,
) -> io::Result<()> {
    let relative = Path::new(name);
    if !has_access(parent, OsStr::new("."), libc::W_OK | libc::X_OK) {
        return Err(refuse(
            relative,
            io::ErrorKind::PermissionDenied,
            "üst klasöre yazma izni yok",
        ));
    }
    preflight_entry(parent, name, meta, device, secure, repair, relative)
}

fn preflight_entry(
    parent: &Dir,
    name: &OsStr,
    meta: &Metadata,
    device: u64,
    secure: bool,
    repair: bool,
    relative: &Path,
) -> io::Result<()> {
    if meta.dev() != device {
        return Err(refuse(
            relative,
            io::ErrorKind::InvalidData,
            "başka bir diskte",
        ));
    }
    if has_blocking_flags(parent, name) {
        return Err(refuse(
            relative,
            io::ErrorKind::PermissionDenied,
            "değişmez bayrağı (uchg) var; Finder'da Bilgi Al penceresinden Kilitli işaretini kaldırın",
        ));
    }
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.is_dir() {
        let writable = has_access(parent, name, libc::W_OK | libc::X_OK)
            || (repair && is_repairable(parent, name, meta));
        if !writable {
            return Err(refuse(
                relative,
                io::ErrorKind::PermissionDenied,
                "klasöre yazma izni yok",
            ));
        }
        let fail = |error: io::Error| refuse(relative, error.kind(), &error.to_string());
        let child = parent.open_dir(name).map_err(fail)?;
        let opened = child.metadata(".").map_err(fail)?;
        if opened.dev() != meta.dev() || opened.ino() != meta.ino() {
            return Err(refuse(
                relative,
                io::ErrorKind::InvalidData,
                "klasör denetlenirken değişti",
            ));
        }
        // Adları önce topla: yineleyici açık kalırsa derinlik başına iki fd
        // tutulur (derin ağaçta EMFILE).
        let names = child
            .entries()
            .map_err(fail)?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<Vec<OsString>>>()
            .map_err(fail)?;
        for child_name in names {
            let child_relative = relative.join(&child_name);
            let child_meta = child
                .symlink_metadata(&child_name)
                .map_err(|error| refuse(&child_relative, error.kind(), &error.to_string()))?;
            preflight_entry(
                &child,
                &child_name,
                &child_meta,
                device,
                secure,
                repair,
                &child_relative,
            )?;
        }
        return Ok(());
    }
    // FIFO, soket ve aygıt yalnız unlink edilir; içerik denetimi yalnız normal dosyada.
    if secure && meta.is_file() {
        if meta.nlink() > 1 {
            return Err(refuse(
                relative,
                io::ErrorKind::InvalidData,
                "dosyanın başka bağlantıları var",
            ));
        }
        if meta.blocks().saturating_mul(512) < meta.len() {
            return Err(refuse(
                relative,
                io::ErrorKind::InvalidData,
                "seyrek ya da sıkıştırılmış dosya; üzerine yazılarak silinemez",
            ));
        }
        if !has_access(parent, name, libc::W_OK) {
            return Err(refuse(
                relative,
                io::ErrorKind::PermissionDenied,
                "dosyaya yazma izni yok",
            ));
        }
    }
    Ok(())
}

fn refuse(relative: &Path, kind: io::ErrorKind, reason: &str) -> io::Error {
    io::Error::new(
        kind,
        format!("{}: {reason}; hiçbir şey silinmedi", relative.display()),
    )
}

/// Etkin kimlikle, bağlantı izlemeden `faccessat`.
fn has_access(parent: &Dir, name: &OsStr, mode: libc::c_int) -> bool {
    let Ok(c_name) = CString::new(name.as_bytes()) else {
        return false;
    };
    // SAFETY: geçerli dizin tutamacı ve NUL ile biten ad.
    unsafe {
        libc::faccessat(
            parent.as_raw_fd(),
            c_name.as_ptr(),
            mode,
            libc::AT_EACCESS | libc::AT_SYMLINK_NOFOLLOW,
        ) == 0
    }
}

/// Sahibi olduğumuz, okunup gezilebilen ama yazılamayan klasör: yazma biti açılabilir.
fn is_repairable(parent: &Dir, name: &OsStr, meta: &Metadata) -> bool {
    // SAFETY: argümansız, yan etkisiz sistem çağrısı.
    meta.uid() == unsafe { libc::geteuid() } && has_access(parent, name, libc::R_OK | libc::X_OK)
}

/// Değişmez ya da yalnız-ekleme/silinemez bayrakları (uchg, uappnd, schg, sappnd, sunlnk):
/// `unlink` EPERM verir ama `faccessat` görmez.
#[cfg(target_os = "macos")]
fn has_blocking_flags(parent: &Dir, name: &OsStr) -> bool {
    const BLOCKING: u32 = 0x2 | 0x4 | 0x2_0000 | 0x4_0000 | 0x10_0000;
    let Ok(c_name) = CString::new(name.as_bytes()) else {
        return false;
    };
    // SAFETY: sıfırlanmış `stat` geçerli bir değerdir; geçerli dizin tutamacı ve NUL ile biten ad.
    unsafe {
        let mut stat: libc::stat = std::mem::zeroed();
        libc::fstatat(
            parent.as_raw_fd(),
            c_name.as_ptr(),
            &mut stat,
            libc::AT_SYMLINK_NOFOLLOW,
        ) == 0
            && stat.st_flags & BLOCKING != 0
    }
}

#[cfg(not(target_os = "macos"))]
fn has_blocking_flags(_parent: &Dir, _name: &OsStr) -> bool {
    false
}

/// Tek bileşenli, gerçek bir girdi adı olmalı.
fn check_name(name: &OsStr) -> io::Result<()> {
    let bytes = name.as_bytes();
    if bytes.is_empty()
        || name == "."
        || name == ".."
        || bytes.contains(&b'/')
        || bytes.contains(&0)
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "geçersiz öğe adı; silinmedi",
        ));
    }
    Ok(())
}

/// Doğrulama ve ön tarama olmadan tek girdiyi siler (klasör içi özyineleme;
/// `erase` ise ad ve kimlik doğrular, ön tarama yapar). Klasörler derinlik öncelikli boşaltılır; ilk hata klasörü olduğu yerde
/// bırakır ve nedeni döner.
// ponytail: yarıda kalan klasör silmesi kalan içeriği yerinde bırakır; geri alma yok.
// Üretim `erase`/`erase_repairing` kullanır; bu sarmalayıcıyı testler çağırır.
#[allow(dead_code)]
pub fn erase_entry(parent: &Dir, name: &OsStr, device: u64, secure: bool) -> io::Result<u64> {
    remove_entry(parent, name, device, secure, false)
}

fn remove_entry(
    parent: &Dir,
    name: &OsStr,
    device: u64,
    secure: bool,
    repair: bool,
) -> io::Result<u64> {
    check_name(name)?;
    let meta = parent.symlink_metadata(name)?;
    remove_known(parent, name, &meta, device, secure, repair)
}

/// `meta`, `name`'in silmeden hemen önce alınmış `lstat` sonucudur.
///
/// Uyarı: yalnız taze lstat ile çağrılır; dosya dalında kimlik denetimi yok —
/// üretimde `erase`/`erase_entry` kullanın.
#[allow(dead_code)]
pub(crate) fn erase_known(
    parent: &Dir,
    name: &OsStr,
    meta: &Metadata,
    device: u64,
    secure: bool,
) -> io::Result<u64> {
    remove_known(parent, name, meta, device, secure, false)
}

fn remove_known(
    parent: &Dir,
    name: &OsStr,
    meta: &Metadata,
    device: u64,
    secure: bool,
    repair: bool,
) -> io::Result<u64> {
    check_name(name)?;
    if meta.dev() != device {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "başka bir diskte; silinmedi",
        ));
    }
    if meta.file_type().is_symlink() {
        parent.remove_file(name)?;
        return Ok(0);
    }
    if meta.is_dir() {
        let child = parent.open_dir(name)?;
        let opened = child.metadata(".")?;
        if opened.dev() != meta.dev() || opened.ino() != meta.ino() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "klasör silinirken değişti",
            ));
        }
        if repair
            && !has_access(parent, name, libc::W_OK | libc::X_OK)
            && is_repairable(parent, name, meta)
        {
            // Açık tutamaçta: ada göre `chmod` araya konan öğeye uygulanabilirdi.
            // SAFETY: `child` geçerli açık dizin tutamacı.
            if unsafe {
                libc::fchmod(
                    child.as_raw_fd(),
                    ((opened.mode() & 0o7777) | 0o200) as libc::mode_t,
                )
            } != 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        // Önce adları topla: silerken okumak bazı dosya sistemlerinde girdi atlatır.
        let names = child
            .entries()?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<Vec<OsString>>>()?;
        let mut freed = 0u64;
        for child_name in names {
            let erased =
                remove_entry(&child, &child_name, device, secure, repair).map_err(|error| {
                    io::Error::new(
                        error.kind(),
                        format!("{}: {error}", child_name.to_string_lossy()),
                    )
                })?;
            freed = freed.saturating_add(erased);
        }
        parent.remove_dir(name)?;
        return Ok(freed);
    }
    // FIFO, soket ve aygıt yalnız bağlantısı kaldırılarak silinir: açmak bekletir
    // ve sıfırlanacak içerikleri yoktur.
    if secure && meta.is_file() {
        overwrite(parent, name, meta)?;
        parent.remove_file(name).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("içeriği silindi, dosya kaldı: {error}"),
            )
        })?;
    } else {
        parent.remove_file(name)?;
    }
    Ok(reclaimed_by(meta))
}

/// Space the removal of this regular file gives back: nothing while another hard link keeps the
/// data (the last link reports it all), and never more than the allocated blocks (sparse and
/// compressed files hold less than their length). Same rule as `scanner::reclaimable_bytes`,
/// repeated here because the privileged helper compiles this file without the scanner.
fn reclaimed_by(meta: &Metadata) -> u64 {
    if meta.nlink() > 1 {
        0
    } else {
        meta.len().min(meta.blocks().saturating_mul(512))
    }
}

/// Aynı dizin tutamacından `openat(O_WRONLY|O_NOFOLLOW)` ile açar, açılan
/// dosyanın kimliğini doğrular ve boyu kadar sıfır yazar. cap-std'nin
/// `custom_flags(O_NOFOLLOW)`'u bağlantıyı yine izlediği için doğrudan libc.
/// `sync_all` Apple hedeflerinde `F_FULLFSYNC` kullanır (std).
pub(crate) fn overwrite(parent: &Dir, name: &OsStr, expected: &Metadata) -> io::Result<()> {
    let c_name = CString::new(name.as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "geçersiz ad"))?;
    // SAFETY: geçerli dizin tutamacı ve NUL ile biten ad; dönen fd'nin sahibi `File` olur.
    let fd = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            c_name.as_ptr(),
            libc::O_WRONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC,
        )
    };
    if fd < 0 {
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::PermissionDenied {
            return Err(io::Error::new(
                error.kind(),
                format!("dosyaya yazma izni yok; üzerine yazılarak silinmedi: {error}"),
            ));
        }
        return Err(error);
    }
    // SAFETY: `fd` az önce açıldı ve başka sahibi yok.
    let mut file = unsafe { File::from_raw_fd(fd) };
    let opened = file.metadata()?;
    if !opened.is_file() || opened.dev() != expected.dev() || opened.ino() != expected.ino() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "dosya açılırken değişti; üzerine yazılmadı",
        ));
    }
    if opened.nlink() > 1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "dosyanın başka bağlantıları var; üzerine yazılarak silinmedi",
        ));
    }
    // Delikleri yazmak yeni blok ayırır, eski blokları sıfırlamaz; disk de dolabilir.
    if opened.blocks().saturating_mul(512) < opened.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "seyrek ya da sıkıştırılmış dosya; üzerine yazılarak silinemez",
        ));
    }
    let zeros = vec![0u8; ZERO_CHUNK];
    let mut left = opened.len();
    while left > 0 {
        let step = left.min(ZERO_CHUNK as u64) as usize;
        file.write_all(&zeros[..step]).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("üzerine yazarak silme yarıda kaldı: {error}"),
            )
        })?;
        left -= step as u64;
    }
    file.sync_all().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("üzerine yazarak silme yarıda kaldı: {error}"),
        )
    })
}
