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
};

use cap_std::fs::{Dir, Metadata, MetadataExt};

// ponytail: tek sıfır geçişi; SSD/APFS'te çok geçiş ek güvence vermez.
const ZERO_CHUNK: usize = 1024 * 1024;

/// `verify` incelenen kimliği yeniden doğruladıktan sonra `parent` içindeki
/// `name` öğesini siler. `verify` doğruladığı `lstat` sonucunu döner; silmeden
/// hemen önceki `lstat` aynı dev/ino'yu göstermezse öğe "değişmiş" sayılır.
/// Dönen değer silinen normal dosyaların mantıksal boyutudur.
pub fn erase(
    parent: &Dir,
    name: &OsStr,
    device: u64,
    secure: bool,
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
    erase_known(parent, name, &meta, device, secure)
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

/// Doğrulama olmadan tek girdiyi siler (Çöp'ü boşaltma ve klasör içi).
/// Klasörler derinlik öncelikli boşaltılır; ilk hata klasörü olduğu yerde
/// bırakır ve nedeni döner.
// ponytail: yarıda kalan klasör silmesi kalan içeriği yerinde bırakır; geri alma yok.
pub fn erase_entry(parent: &Dir, name: &OsStr, device: u64, secure: bool) -> io::Result<u64> {
    check_name(name)?;
    let meta = parent.symlink_metadata(name)?;
    erase_known(parent, name, &meta, device, secure)
}

/// `meta`, `name`'in silmeden hemen önce alınmış `lstat` sonucudur.
///
/// Uyarı: yalnız taze lstat ile çağrılır; dosya dalında kimlik denetimi yok —
/// üretimde `erase`/`erase_entry` kullanın.
pub(crate) fn erase_known(
    parent: &Dir,
    name: &OsStr,
    meta: &Metadata,
    device: u64,
    secure: bool,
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
        // Önce adları topla: silerken okumak bazı dosya sistemlerinde girdi atlatır.
        let names = child
            .entries()?
            .map(|entry| entry.map(|entry| entry.file_name()))
            .collect::<io::Result<Vec<OsString>>>()?;
        let mut freed = 0u64;
        for child_name in names {
            let erased = erase_entry(&child, &child_name, device, secure).map_err(|error| {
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
    Ok(meta.len())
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
                format!("dosyaya yazma izni yok; güvenli silinmedi: {error}"),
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
            "dosyanın başka bağlantıları var; güvenli silinmedi",
        ));
    }
    // Delikleri yazmak yeni blok ayırır, eski blokları sıfırlamaz; disk de dolabilir.
    if opened.blocks().saturating_mul(512) < opened.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "seyrek ya da sıkıştırılmış dosya; güvenli silinemez",
        ));
    }
    let zeros = vec![0u8; ZERO_CHUNK];
    let mut left = opened.len();
    while left > 0 {
        let step = left.min(ZERO_CHUNK as u64) as usize;
        file.write_all(&zeros[..step]).map_err(|error| {
            io::Error::new(error.kind(), format!("güvenli silme yarıda kaldı: {error}"))
        })?;
        left -= step as u64;
    }
    file.sync_all().map_err(|error| {
        io::Error::new(error.kind(), format!("güvenli silme yarıda kaldı: {error}"))
    })
}
