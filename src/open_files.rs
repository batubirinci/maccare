//! Açık dosya sınırı. launchd uygulamaları 256 yumuşak sınırla başlatır (`launchctl limit
//! maxfiles`; çalışan uygulamada `getrlimit` ile ölçüldü). Taramalar yalnız üst klasörleri açık
//! tutar ama derin bir ağaç, web görünümü ve yardımcı bağlantısıyla birlikte o sınırı doldurabilir.

/// `<sys/syslimits.h>` `OPEN_MAX`: macOS yumuşak sınırda en çok bunu kabul eder (`man setrlimit`).
pub const OPEN_MAX: libc::rlim_t = 10_240;

/// Yumuşak sınırı `OPEN_MAX`e (sert sınır daha düşükse ona) yükseltir; hiç düşürmez.
pub fn raise_limit() -> std::io::Result<()> {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `limit` bu çağrı boyunca geçerli, yazılabilir bir `rlimit`tir.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &raw mut limit) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let wanted = OPEN_MAX.min(limit.rlim_max);
    if limit.rlim_cur >= wanted {
        return Ok(());
    }
    limit.rlim_cur = wanted;
    // SAFETY: `limit` yukarıda doldurulan geçerli bir `rlimit`tir; sert sınır aynı kalır.
    if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raw const limit) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}
