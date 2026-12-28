use icu_casemap::CaseMapper;
use icu_normalizer::DecomposingNormalizer;
use std::{
    ffi::OsStr,
    path::{Component, Path, PathBuf},
};

/// Parse, validate and normalize a user-supplied absolute or home-relative path.
/// Components are joined individually: a repeated slash after "~/" cannot change its root.
pub fn validate_excluded_path(raw: &str) -> Result<String, &'static str> {
    let value = raw;
    if value.is_empty() {
        return Err("Hariç tutulan yol boş olamaz.");
    }
    if value.contains('\0') {
        return Err("Hariç tutulan yol geçersiz karakter içeriyor.");
    }
    let relative = value.strip_prefix("~/");
    if relative.is_none() && !value.starts_with('/') {
        return Err("Hariç tutulan yol `/` veya `~/` ile başlamalıdır.");
    }
    let mut parts = Vec::new();
    for part in relative.unwrap_or(value).split('/') {
        match part {
            "" | "." => {}
            ".." => return Err("Hariç tutulan yol `..` üst dizin bileşeni içeremez."),
            normal => parts.push(normal),
        }
    }
    if relative.is_some() && parts.is_empty() {
        return Err("Ev klasörünün tamamı yerine alt bir klasör seçin.");
    }
    Ok(format!(
        "{}{}",
        if relative.is_some() { "~/" } else { "/" },
        parts.join("/")
    ))
}

#[derive(Clone, Default)]
pub(crate) struct ExclusionRules {
    roots: Vec<PathBuf>,
    unreadable: bool,
}

impl ExclusionRules {
    pub(crate) fn new(home: &Path, rules: &[String]) -> Self {
        let mut roots = Vec::new();
        for clean in rules
            .iter()
            .filter_map(|raw| validate_excluded_path(raw).ok())
        {
            let path = clean
                .strip_prefix("~/")
                .map_or_else(|| PathBuf::from(&clean), |rest| home.join(rest));
            // Read-only APFS system volume and writable data volume expose the same home and shared Applications trees
            // at these two locations. Conservatively protect both whenever either is named.
            // No symlink lookup or new access to the user's filesystem is needed.
            if let Some(alias) = data_volume_alias(&path) {
                roots.push(alias);
            }
            roots.push(path);
        }
        Self {
            roots,
            unreadable: false,
        }
    }

    pub(crate) fn unavailable() -> Self {
        Self {
            roots: Vec::new(),
            unreadable: true,
        }
    }

    pub(crate) fn integrity_issue(&self) -> Option<&'static str> {
        self.unreadable.then_some(
            "Hariç tutma listesi okunamadı. Temizlik durduruldu; Ayarlar'ı kontrol edin.",
        )
    }

    pub(crate) fn is_empty(&self) -> bool {
        !self.unreadable && self.roots.is_empty()
    }

    pub(crate) fn require_app(&self, app: &Path) -> std::io::Result<()> {
        if let Some(issue) = self.integrity_issue() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                issue,
            ));
        }
        if self.protects_selection(app) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::PermissionDenied,
                "Bu uygulama hariç tutuluyor.",
            ));
        }
        Ok(())
    }

    /// An ordinary container above an exclusion is still traversable.
    pub(crate) fn excludes(&self, target: &Path) -> bool {
        self.unreadable || self.roots.iter().any(|rule| within(target, rule))
    }

    /// An operation on a whole directory also operates on everything below it.
    pub(crate) fn protects_selection(&self, target: &Path) -> bool {
        self.unreadable
            || self
                .roots
                .iter()
                .any(|rule| within(target, rule) || within(rule, target))
    }
}

fn data_volume_alias(path: &Path) -> Option<PathBuf> {
    for (from, to) in [
        ("/Users", "/System/Volumes/Data/Users"),
        ("/System/Volumes/Data/Users", "/Users"),
        ("/Applications", "/System/Volumes/Data/Applications"),
        ("/System/Volumes/Data/Applications", "/Applications"),
    ] {
        if !within(path, Path::new(from)) {
            continue;
        }
        let mut out = PathBuf::from(to);
        for part in path.components().skip(Path::new(from).components().count()) {
            out.push(part.as_os_str());
        }
        return Some(out);
    }
    None
}

/// Canonical caseless matching for Unicode filenames. ASCII and identical OS byte
/// spellings take the fast path. Byte strings that are not valid text are never reduced
/// to a lossy replacement character. Conservative on case-sensitive volumes by design.
fn same_component(a: &OsStr, b: &OsStr) -> bool {
    if a.eq_ignore_ascii_case(b) {
        return true;
    }
    if a.as_encoded_bytes().is_ascii() && b.as_encoded_bytes().is_ascii() {
        return false;
    }
    let (Some(a), Some(b)) = (a.to_str(), b.to_str()) else {
        return false;
    };
    fn comparison_key(s: &str) -> String {
        let normalizer = DecomposingNormalizer::new_nfd();
        let nfd = normalizer.normalize(s);
        let folded = CaseMapper::new().fold_string(&nfd);
        normalizer.normalize(&folded).into_owned()
    }
    comparison_key(a) == comparison_key(b)
}

/// Compare absolute path components; a sibling with a common string prefix is not a match.
fn within(candidate: &Path, ancestor: &Path) -> bool {
    if !(candidate.is_absolute() && ancestor.is_absolute()) {
        return false;
    }
    let mut child = candidate.components();
    ancestor.components().all(|a| match (a, child.next()) {
        (Component::RootDir, Some(Component::RootDir)) => true,
        (Component::Normal(x), Some(Component::Normal(y))) => same_component(x, y),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_app_bundle_and_data_alias_protect_the_same_selection_in_both_directions() {
        for (a, b) in [
            ("/Applications", "/System/Volumes/Data/Applications"),
            ("/System/Volumes/Data/Applications", "/Applications"),
        ] {
            let rules = ExclusionRules::new(
                Path::new("/Users/fixture"),
                &[format!("{a}/Fixture.app/Contents")],
            );
            assert!(
                rules
                    .require_app(&Path::new(b).join("Fixture.app"))
                    .is_err()
            );
            assert!(rules.require_app(&Path::new(b).join("Other.app")).is_ok());
            assert!(
                rules
                    .require_app(Path::new("/ApplicationsOther/Fixture.app"))
                    .is_ok()
            );
        }
    }

    #[test]
    fn unavailable_preferences_never_enable_a_cleanup() {
        let rules = ExclusionRules::unavailable();
        assert!(rules.integrity_issue().is_some());
        assert!(!rules.is_empty());
        assert!(rules.protects_selection(Path::new("/fixture/safe")));
        assert!(rules.excludes(Path::new("/fixture/safe")));
    }

    #[test]
    fn casefold_and_canonical_decomposition_preserve_non_ascii_filenames() {
        let home = Path::new("/Users/Example");
        let rules = ExclusionRules::new(home, &["~/Café/Önemli/keep".to_owned()]);
        assert!(rules.excludes(&home.join("Cafe\u{301}/önemli/keep/file")));
        assert!(rules.protects_selection(&home.join("CAFÉ/o\u{308}nemli")));
        assert!(!rules.protects_selection(&home.join("Café/önemsiz")));
    }

    #[test]
    fn both_spellings_of_a_home_tree_remain_protected() {
        let home = Path::new("/Users/Example");
        let direct = ExclusionRules::new(home, &["~/workspace/keep".to_owned()]);
        assert!(!direct.is_empty());
        assert!(
            direct.protects_selection(Path::new("/System/Volumes/Data/Users/Example/workspace"))
        );
        assert!(direct.excludes(Path::new(
            "/System/Volumes/Data/Users/Example/workspace/keep/a"
        )));
        let data = ExclusionRules::new(
            home,
            &["/system/volumes/DATA/users/Example/workspace/keep".to_owned()],
        );
        assert!(data.excludes(Path::new("/Users/Example/workspace/keep/a")));
        assert!(!data.protects_selection(Path::new("/Users/Example/workspace/keeper")));
    }

    #[test]
    fn protect_whole_subtrees_without_hiding_safe_siblings() {
        let home = Path::new("/fixture/home");
        let root = home.join("work");
        let rules = ExclusionRules::new(home, &["~//work/keep/./inner/".to_owned()]);
        assert!(!rules.excludes(&root));
        assert!(rules.protects_selection(&root));
        assert!(rules.excludes(&root.join("KEEP/inner/file")));
        assert!(!rules.protects_selection(&root.join("keep/other")));
        assert!(!rules.protects_selection(&root.join("keeper")));
        assert!(ExclusionRules::new(home, &["/".to_owned()]).excludes(&root));
        assert!(validate_excluded_path("~///.").is_err());
        assert!(
            ExclusionRules::new(home, &["~/archive ".to_owned()]).excludes(&home.join("archive "))
        );
        assert!(
            !ExclusionRules::new(home, &["~/archive ".to_owned()]).excludes(&home.join("archive"))
        );
    }
}
