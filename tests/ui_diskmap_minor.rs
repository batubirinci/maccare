//! Disk Haritası ertelenen minör düzeltmeler: erişilebilir karo durumu, koyu tema
//! mürekkebi, etiket kısaltma, büyük liste sınırı ve listede boş durum.

const DISKMAP_JS: &str = include_str!("../ui/diskmap.js");
const INDEX_HTML: &str = include_str!("../ui/index.html");

#[test]
fn unselectable_tiles_use_aria_disabled() {
    assert!(
        DISKMAP_JS.contains("tileAria(child, state.writable, selected)"),
        "karo ARIA durumu saf tileAria ile üretilmeli"
    );
    assert!(
        DISKMAP_JS.contains("removeAttribute('aria-selected')"),
        "seçim senkronu seçilemeyen karoya aria-selected yazmamalı"
    );
}

#[test]
fn dark_theme_tile_ink_is_visible() {
    for needle in [
        "html.dark .dm-tile-bg {",
        "html.dark .dm-tile:focus-visible .dm-tile-bg { stroke: var(--focus-ring);",
        "html.dark .dm-bar {",
    ] {
        assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
    }
}

#[test]
fn tile_labels_are_ellipsized() {
    assert!(
        DISKMAP_JS.contains("fitLabel("),
        "karo adı fitLabel ile kısalmalı"
    );
}

#[test]
fn large_lists_are_capped_with_more_row() {
    assert!(DISKMAP_JS.contains("const LIST_PAGE = "));
    assert!(DISKMAP_JS.contains("data-list-more"));
    assert!(DISKMAP_JS.contains("öğe daha göster"));
}

#[test]
fn list_shows_illustrated_empty_state() {
    assert!(DISKMAP_JS.contains("function emptyHtml("));
    assert!(DISKMAP_JS.contains("assets/illustrations/disk_map_empty.svg"));
}
