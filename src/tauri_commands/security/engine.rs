//! Pure interpretation only. Missing or unfamiliar evidence is never presented as safe.
use serde::Serialize;
use std::{
    collections::BTreeSet,
    net::IpAddr,
    path::{Component, Path},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    FileVault,
    Sip,
    Gatekeeper,
    Firewall,
}
pub trait PostureProbe {
    fn read(&self, check: Check) -> Option<String>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum State {
    On,
    Off,
    Unknown,
}
#[derive(Clone, Debug, Serialize)]
pub struct Card {
    pub name: &'static str,
    pub state: State,
    pub note: &'static str,
}

pub fn parse_check(check: Check, text: &str) -> State {
    // Full output equality is deliberate. Custom SIP / encryption-in-progress is not fully enabled.
    let text = text.trim().to_ascii_lowercase();
    match (check, text.as_str()) {
        (Check::FileVault, "filevault is on.")
        | (Check::Sip, "system integrity protection status: enabled.")
        | (Check::Gatekeeper, "assessments enabled")
        | (Check::Firewall, "firewall is enabled. (state = 1)")
        | (
            Check::Firewall,
            "firewall is set to block all non-essential incoming connections. (state = 2)",
        ) => State::On,
        (Check::FileVault, "filevault is off.")
        | (Check::Sip, "system integrity protection status: disabled.")
        | (Check::Gatekeeper, "assessments disabled")
        | (Check::Firewall, "firewall is disabled. (state = 0)") => State::Off,
        _ => State::Unknown,
    }
}
pub fn posture(probe: &impl PostureProbe) -> Vec<Card> {
    [
        (
            Check::FileVault,
            "FileVault",
            "Disk şifrelemesi, Mac kapalıyken verilerin okunmasını zorlaştırır.",
        ),
        (
            Check::Sip,
            "Sistem bütünlüğü",
            "SIP kapalıysa korunan sistem alanları değiştirilebilir.",
        ),
        (
            Check::Gatekeeper,
            "Gatekeeper",
            "İndirilen uygulamalar için macOS açılış denetiminin durumudur.",
        ),
        (
            Check::Firewall,
            "Uygulama güvenlik duvarı",
            "Gelen bağlantıları uygulamaya göre sınırlar.",
        ),
    ]
    .map(|(key, name, note)| Card {
        name,
        note,
        state: probe
            .read(key)
            .map_or(State::Unknown, |s| parse_check(key, &s)),
    })
    .into()
}
pub fn short_label(s: &str) -> String {
    s.chars().filter(|c| !c.is_control() && !matches!(*c,'\u{061c}'|'\u{200b}'..='\u{200f}'|'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')).take(160).collect()
}
pub fn ordinary_absolute(p: &Path) -> bool {
    p.is_absolute()
        && p.components()
            .all(|s| matches!(s, Component::RootDir | Component::Normal(_)))
        && p.file_name().is_some()
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Signature {
    Apple,
    Developer(String),
    AdHoc,
    Unsigned,
    Broken,
    Unknown,
}
pub trait SignatureVerifier {
    fn verify(&mut self, path: &Path) -> Signature;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    Apple,
    Verified,
    Review,
    Attention,
    Unknown,
    Info,
}
#[derive(Clone, Debug, Serialize)]
pub struct Assessment {
    pub risk: Risk,
    pub note: String,
}
pub fn evaluate(v: &mut impl SignatureVerifier, p: Option<&Path>, home: &Path) -> Assessment {
    let Some(p) = p.filter(|p| ordinary_absolute(p)) else {
        return Assessment {
            risk: Risk::Unknown,
            note: "Yürütülebilir hedef doğrulanamadı.".into(),
        };
    };
    let location = ["/tmp", "/private/tmp", "/var/tmp", "/private/var/tmp"]
        .iter()
        .any(|a| p.starts_with(a))
        || p.starts_with(home.join("Downloads"));
    let (risk, note) = match v.verify(p) {
        Signature::Apple => (Risk::Apple, "Apple imzası yerel olarak doğrulandı.".into()),
        Signature::Developer(id) => (
            Risk::Verified,
            format!("Geliştirici imzası doğrulandı · {id}"),
        ),
        Signature::AdHoc => (
            Risk::Review,
            "Özel imza (ad hoc); geliştirici kimliği doğrulanmadı.".into(),
        ),
        Signature::Unsigned => (
            Risk::Review,
            "İmza bulunamadı; bu tek başına zararlı olduğu anlamına gelmez.".into(),
        ),
        Signature::Broken => (
            Risk::Attention,
            "Yerel imza bütünlüğü denetimi başarısız.".into(),
        ),
        Signature::Unknown => (Risk::Unknown, "İmza doğrulanamadı.".into()),
    };
    if location {
        Assessment {
            risk: Risk::Attention,
            note: format!("Geçici bir klasörden veya İndirilenler klasöründen çalışıyor. {note}"),
        }
    } else {
        Assessment { risk, note }
    }
}
#[derive(Debug, Clone, Copy, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Scope {
    Loopback,
    Wildcard,
    Interface,
}
#[derive(Debug, Clone, Serialize)]
pub struct Listener {
    pub pid: u32,
    pub name: String,
    pub port: u16,
    pub scope: Scope,
}
/// lsof -Fpcn with -nP and TCP LISTEN. Do not return hostnames, interface IPs or remote endpoints.
pub fn listeners(text: &str) -> (Vec<Listener>, usize) {
    let mut rows = Vec::new();
    let mut seen = BTreeSet::new();
    let mut skipped = 0;
    let mut pid = None;
    let mut cmd = String::new();
    for line in text.lines() {
        if let Some(p) = line.strip_prefix('p') {
            pid = p.parse::<u32>().ok().filter(|x| *x > 0);
            cmd.clear();
        } else if let Some(n) = line.strip_prefix('c') {
            cmd = short_label(n);
        } else if let Some(endpoint) = line.strip_prefix('n') {
            let row = (|| {
                let pid = pid?;
                let (addr, port) = endpoint.rsplit_once(':')?;
                let port = port.parse::<u16>().ok().filter(|p| *p > 0)?;
                let scope = if addr == "*" {
                    Scope::Wildcard
                } else {
                    let addr = addr
                        .strip_prefix('[')
                        .and_then(|x| x.strip_suffix(']'))
                        .unwrap_or(addr);
                    let ip = addr.split('%').next()?.parse::<IpAddr>().ok()?;
                    if ip.is_loopback() {
                        Scope::Loopback
                    } else if ip.is_unspecified() {
                        Scope::Wildcard
                    } else {
                        Scope::Interface
                    }
                };
                Some((pid, port, scope))
            })();
            if let Some((pid, port, scope)) = row {
                if !seen.insert((pid, port, scope)) {
                    continue;
                }
                if rows.len() >= 512 {
                    skipped += 1;
                    continue;
                }
                rows.push(Listener {
                    pid,
                    name: if cmd.is_empty() {
                        "Adı okunamadı".into()
                    } else {
                        cmd.clone()
                    },
                    port,
                    scope,
                });
            } else {
                skipped += 1
            }
        }
    }
    (rows, skipped)
}
/// Number of schedules only. Command, environment and account fields never leave this function.
pub fn cron_counts(text: &str) -> (usize, usize) {
    let mut count = 0;
    let mut unknown = 0;
    for line in text
        .lines()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
    {
        if let Some((name, _)) = line.split_once('=')
            && !name.trim().is_empty()
            && name
                .trim()
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(first) = parts.next() else { continue };
        let macro_ok = matches!(
            first,
            "@reboot"
                | "@yearly"
                | "@annually"
                | "@monthly"
                | "@weekly"
                | "@daily"
                | "@midnight"
                | "@hourly"
        ) && parts.clone().next().is_some();
        let columns = line.split_whitespace().take(6).collect::<Vec<_>>();
        let fields_ok = columns.len() == 6
            && columns[..5].iter().all(|s| {
                s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"*/,?-".contains(&b))
            })
            && columns[0].bytes().any(|b| b.is_ascii_digit() || b == b'*');
        if macro_ok || fields_ok {
            count += 1
        } else {
            unknown += 1
        }
    }
    (count, unknown)
}

pub fn rule_summary(data: &[u8]) -> &'static str {
    let Some(d) = plist::Value::from_reader(std::io::Cursor::new(data))
        .ok()
        .and_then(|v| v.into_dictionary())
    else {
        return "Okunamadı.";
    };
    // Only fixed, observed fields, never impersonate the helper's complete authorization check.
    if d.get("class").and_then(plist::Value::as_string) == Some("user")
        && d.get("group").and_then(plist::Value::as_string) == Some("admin")
        && d.get("shared").and_then(plist::Value::as_boolean) == Some(false)
        && d.get("authenticate-user")
            .and_then(plist::Value::as_boolean)
            == Some(true)
    {
        "Yönetici kimliği, kullanıcı doğrulaması ve paylaşılmayan onay koşulları kayıtlı. Tüm kuralın geçerliliği sınanmadı."
    } else {
        "Beklenen temel koşulların tümü görülemedi. Kural değiştirilmedi."
    }
}
