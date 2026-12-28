//! Closed set of actions. A webview cannot supply an executable, flags, working
//! directory or privilege level. Root-only actions stay unavailable until the
//! privileged helper has its own independently verified per-action right.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Action {
    QuickLook,
    Dns,
    Snapshots,
    Icons,
}

/// Reserved, distinct purposes, not names registered in macOS Authorization
/// Services. Neither is accepted by the wire protocol or usable as erase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReservedRight {
    DnsFlush,
    OneStartupVolumeSnapshot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Restriction {
    SignedGateMissing(ReservedRight),
    NoBoundedGlobalIconOperation,
}

impl Restriction {
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Self::SignedGateMissing(ReservedRight::DnsFlush) => {
                "DNS önbelleğini temizleme kapalı. Bu işlem için ayrı yönetici onayı doğrulanmadı; hiçbir değişiklik yapılmadı."
            }
            Self::SignedGateMissing(ReservedRight::OneStartupVolumeSnapshot) => {
                "Yerel yedek azaltma kapalı. Hangi anlık görüntünün etkileneceği güvence altında değil; hiçbir yedek değiştirilmedi."
            }
            Self::NoBoundedGlobalIconOperation => {
                "Genel simge ve küçük resim önbelleği temizlenmez. Quick Look yalnızca önizleme oluşturucularının kaydını yeniler."
            }
        }
    }
}

impl Action {
    pub(crate) fn parse(id: &str) -> Option<Self> {
        match id {
            "quick-look" => Some(Self::QuickLook),
            "dns" => Some(Self::Dns),
            "snapshots" => Some(Self::Snapshots),
            "icons" => Some(Self::Icons),
            _ => None,
        }
    }

    pub(crate) fn restriction(self) -> Option<Restriction> {
        match self {
            Self::QuickLook => None,
            Self::Dns => Some(Restriction::SignedGateMissing(ReservedRight::DnsFlush)),
            Self::Snapshots => Some(Restriction::SignedGateMissing(
                ReservedRight::OneStartupVolumeSnapshot,
            )),
            Self::Icons => Some(Restriction::NoBoundedGlobalIconOperation),
        }
    }

    pub(crate) fn command(self) -> Option<(&'static str, &'static [&'static str])> {
        match self {
            Self::QuickLook => Some(("/usr/bin/qlmanage", &["-r"])),
            Self::Dns | Self::Snapshots | Self::Icons => None,
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum GateError {
    Unavailable,
    Elevated,
    Canceled,
    Failed,
}

pub(crate) fn run_fixed(
    action: Action,
    elevated: bool,
    confirm: impl FnOnce(&'static str) -> bool,
    execute: impl FnOnce(&'static str, &'static [&'static str]) -> bool,
) -> Result<(), GateError> {
    if action.restriction().is_some() {
        return Err(GateError::Unavailable);
    }
    let (program, args) = action.command().ok_or(GateError::Unavailable)?;
    if elevated {
        return Err(GateError::Elevated);
    }
    let title = "Quick Look oluşturucu önbelleği yenilensin mi?";
    if !confirm(title) {
        return Err(GateError::Canceled);
    }
    if execute(program, args) {
        Ok(())
    } else {
        Err(GateError::Failed)
    }
}
