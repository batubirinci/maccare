//! Normalize only within the identifier alphabet. Human display-name normalization is independent.
pub(super) fn normalize_bundle_id(raw: &str) -> Option<String> {
    if !raw.is_ascii()
        || raw.len() < 5
        || raw.len() > 255
        || !raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return None;
    }
    let mut segments = raw.split('.');
    if segments.next()?.is_empty()
        || segments.clone().next().is_none()
        || segments.any(|s| s.is_empty())
    {
        return None;
    }
    let normalized = raw.to_ascii_lowercase();
    if normalized == "com.apple" || normalized.starts_with("com.apple.") {
        None
    } else {
        Some(normalized)
    }
}
