//! Static contract between the Tauri frontend (ui/) and the Rust command
//! registry: every command the JS may invoke must be registered in main.rs,
//! and the design rule set referenced by the FE guidance must exist.

use std::collections::HashSet;

const APP_JS: &str = concat!(
    include_str!("../ui/app.js"),
    "\n",
    include_str!("../ui/views-browser.js"),
    "\n",
    include_str!("../ui/views-duplicates.js"),
    "\n",
    include_str!("../ui/views-photos.js"),
    "\n",
    include_str!("../ui/views-apps.js"),
    "\n",
    include_str!("../ui/views-lifecycle.js"),
    "\n",
    include_str!("../ui/views-startup.js"),
    "\n",
    include_str!("../ui/views-system.js"),
    "\n",
    include_str!("../ui/views-security.js"),
    "\n",
    include_str!("../ui/views-stats.js"),
    "\n",
    include_str!("../ui/views-settings.js"),
    "\n",
    include_str!("../ui/views-dev.js"),
    "\n",
    include_str!("../ui/views-maintenance.js"),
);
const DISKMAP_JS: &str = include_str!("../ui/diskmap.js");
const DISKMAP_LOGIC_JS: &str = include_str!("../ui/diskmap-logic.js");
const TAILWIND_CSS: &str = include_str!("../ui/assets/vendor/tailwind.css");
const MAIN_RS: &str = include_str!("../src/main.rs");
const QUICK_RS: &str = include_str!("../src/tauri_commands/quick.rs");
const INDEX_HTML: &str = include_str!("../ui/index.html");
const TAURI_CONF: &str = include_str!("../tauri.conf.json");
const INFO_PLIST: &str = include_str!("../Info.plist");

/// Command names the frontend invokes via `invokeTauri('...')` and
/// `invokeTauriDetailed('...')`.
fn frontend_invoked_commands() -> HashSet<String> {
    let mut names = HashSet::new();
    for source in [APP_JS, DISKMAP_JS] {
        for marker in [
            "invokeTauri('",
            "invokeTauriDetailed('",
            "invokeWithPermission('",
        ] {
            let mut rest = source;
            while let Some(position) = rest.find(marker) {
                rest = &rest[position + marker.len()..];
                if let Some(end) = rest.find('\'') {
                    names.insert(rest[..end].to_string());
                }
            }
        }
    }
    names
}

/// Command names registered in tauri::generate_handler![...].
fn registered_commands() -> HashSet<String> {
    let start = MAIN_RS
        .find("generate_handler![")
        .expect("main.rs registers a command handler");
    let end = find_handler_end(&MAIN_RS[start..]);
    let block = &MAIN_RS[start..start + end];
    block
        .lines()
        .map(|line| line.trim())
        .filter(|line| line.starts_with("tauri_commands::"))
        .filter_map(|line| line.split("::").last().map(|name| name.trim()))
        .map(|name| name.trim_end_matches(',').to_string())
        .collect()
}

fn find_handler_end(rest: &str) -> usize {
    rest.find("])").unwrap_or(rest.len())
}

#[test]
fn every_frontend_invoked_command_is_registered() {
    let invoked = frontend_invoked_commands();
    assert!(
        !invoked.is_empty(),
        "app.js must keep invoking at least one command"
    );
    // Ayrıştırıcı invokeTauriDetailed('...') biçimini de kapsamalı; yalnızca
    // invokeTauri('...') taramak ayrıntılı çağrıları kör eder.
    for detailed_only in [
        "start_quick_scan",
        "scan_apps",
        "clean_photos",
        "uninstall_apps",
    ] {
        assert!(
            invoked.contains(detailed_only),
            "ayrıştırıcı invokeTauriDetailed çağrısını kaçırdı: {detailed_only}"
        );
    }
    let registered = registered_commands();
    let missing: Vec<_> = invoked.difference(&registered).collect::<Vec<_>>();
    assert!(
        missing.is_empty(),
        "frontend çağırıyor ama backend kayıtlı değil: {missing:?}\nkayıtlı: {registered:?}"
    );
}

#[test]
fn parity_command_surface_is_fully_registered() {
    let registered = registered_commands();
    for expected in [
        "get_system_metrics",
        "start_quick_scan",
        "perform_quick_clean",
        "get_statistics",
        "scan_browser",
        "clean_browser",
        "scan_duplicates",
        "clean_duplicates",
        "scan_photos",
        "clean_photos",
        "pick_folder",
        "scan_orphan_leftovers",
        "preview_app_reset",
        "trash_lifecycle_selection",
        "scan_apps",
        "uninstall_apps",
        "scan_startup",
        "get_trash_size",
        "open_in_finder",
        "get_battery",
        "get_system_info",
        "get_preferences",
        "save_preferences",
        "start_disk_map_scan",
        "cancel_disk_map_scan",
        "get_disk_map_children",
        "trash_disk_map_items",
    ] {
        assert!(
            registered.contains(expected),
            "komut kayıtlı değil: {expected}"
        );
    }
}

#[test]
fn fe_guidance_documents_exist() {
    for path in [
        "notes/session-logs/2026-10-14-fe-yonlendirmeleri.md",
        "notes/session-logs/2026-10-14-fe-yonlendirmeleri-agy.md",
        "notes/session-logs/stitch-design-rules.md",
    ] {
        assert!(std::path::Path::new(path).is_file(), "eksik belge: {path}");
    }
}

// --- UX Düzeltme Paketi sözleşme testleri (plan 2026-10-15 §1 tablosu) ---
// Bu testler `ui/` dosyalarını yalnızca OKUR (A-W3 dokunmaz); her iddia §1
// Sözleşme Tablosundaki değerlere bağlıdır.

/// `view-*` pane kimliklerini belge sırasıyla toplar.
fn view_pane_ids(html: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let mut rest = html;
    while let Some(position) = rest.find("id=\"view-") {
        rest = &rest[position + "id=\"view-".len()..];
        let end = rest.find('"').expect("pane kimliği kapanmalı");
        ids.push(format!("view-{}", &rest[..end]));
    }
    ids
}

/// Bir pane'in açılış etiketi ile bir sonraki pane (veya belge sonu) arasındaki gövde.
fn pane_body<'a>(html: &'a str, pane_id: &str) -> &'a str {
    let start = html
        .find(&format!("id=\"{pane_id}\""))
        .unwrap_or_else(|| panic!("pane eksik: {pane_id}"));
    let tag_end = html[start..].find('>').expect("pane etiketi kapanmalı") + start + 1;
    let next = html[tag_end..]
        .find("id=\"view-")
        .map(|offset| tag_end + offset)
        .unwrap_or(html.len());
    &html[tag_end..next]
}

/// Kimliği barındıran ögenin açılış etiketinin tamamı (`<div id="x" ...>`).
fn opening_tag<'a>(html: &'a str, id: &str) -> &'a str {
    let id_position = html
        .find(&format!("id=\"{id}\""))
        .unwrap_or_else(|| panic!("kimlik eksik: {id}"));
    let tag_start = html[..id_position]
        .rfind('<')
        .expect("kimlik bir etiket içinde olmalı");
    let tag_end = html[id_position..].find('>').expect("etiket kapanmalı") + id_position;
    &html[tag_start..=tag_end]
}

/// Açılış etiketinden sonraki ilk alt ögenin açılış etiketi; HTML yorumları
/// (`<!-- ... -->`) ve metin atlanır.
fn first_child_tag(after: &str) -> &str {
    let mut rest = after;
    loop {
        let element_start = rest.find('<').expect("alt öge olmalı");
        if rest[element_start..].starts_with("<!--") {
            let comment_end = rest[element_start..].find("-->").expect("yorum kapanmalı");
            rest = &rest[element_start + comment_end + 3..];
            continue;
        }
        let element_end = rest[element_start..]
            .find('>')
            .expect("alt öge etiketi kapanmalı")
            + element_start;
        return &rest[element_start..=element_end];
    }
}

fn require_id(html: &str, id: &str) {
    assert!(
        html.contains(&format!("id=\"{id}\"")),
        "eksik kimlik: {id} (§1 Sözleşme Tablosu)"
    );
}

/// Bir pane'in sticky alt bar sözleşmesi: `sticky bottom-0` konumlanma ya
/// doğrudan sınıflarla ya da `.maccare-sticky-bar` CSS kuralıyla sağlanır.
fn assert_sticky_bottom(html: &str, bar_id: &str) {
    let tag = opening_tag(html, bar_id);
    let literal = tag.contains("sticky") && tag.contains("bottom-0");
    let via_css = tag.contains("maccare-sticky-bar")
        && INDEX_HTML.contains(".maccare-sticky-bar")
        && INDEX_HTML[INDEX_HTML.find(".maccare-sticky-bar").unwrap()..]
            .split_once('}')
            .map(|(rule, _)| rule.contains("position: sticky") && rule.contains("bottom: 0"))
            .unwrap_or(false);
    assert!(
        literal || via_css,
        "{bar_id} sticky bottom-0 konumlanmalı (sınıf veya .maccare-sticky-bar CSS): {tag}"
    );
}

/// L3/L5: Header pencereyi sürükler; pane başındaki ölü `h-10` şerit yok;
/// sahte kabuk metinleri ("Canlı Koruma", "v3.4", "Sistem Harika") kaldırıldı.
#[test]
fn header_is_the_drag_region_and_panes_have_no_dead_strip() {
    let header_start = INDEX_HTML.find("<header").expect("header var");
    let header_tag =
        &INDEX_HTML[header_start..header_start + INDEX_HTML[header_start..].find('>').unwrap()];
    assert!(
        header_tag.contains("data-tauri-drag-region"),
        "header sürükleme bölgesi olmalı"
    );
    assert!(
        !INDEX_HTML.contains("class=\"h-10 shrink-0\" data-tauri-drag-region"),
        "pane başındaki ölü sürükleme şeridi kaldırılmalı"
    );
    require_id(INDEX_HTML, "headerViewTitle");
    for fake in ["Canlı Koruma", "v3.4", "Sistem Harika"] {
        assert!(
            !INDEX_HTML.contains(fake),
            "sahte kabuk metni kaldırılmalı: {fake}"
        );
    }
    require_id(INDEX_HTML, "appVersionLabel");
}

#[test]
fn hero_sections_carry_drag_backdrop() {
    for pane in view_pane_ids(INDEX_HTML) {
        let body = pane_body(INDEX_HTML, &pane);
        let hero_start = body
            .find("<section")
            .unwrap_or_else(|| panic!("{pane} hero section içermeli"));
        let tag_end = body[hero_start..]
            .find('>')
            .expect("hero etiketi kapanmalı")
            + hero_start;
        let hero_tag = &body[hero_start..=tag_end];
        assert!(
            hero_tag.contains("relative"),
            "{pane} hero'su relative olmalı: {hero_tag}"
        );
        let backdrop = first_child_tag(&body[tag_end + 1..]);
        assert!(
            backdrop.contains("data-tauri-drag-region"),
            "{pane} hero zemin katmanı sürükleme bölgesi olmalı: {backdrop}"
        );
        for class in ["absolute", "inset-0", "z-0"] {
            assert!(
                backdrop.contains(class),
                "{pane} hero zemini {class} sınıfını taşımalı: {backdrop}"
            );
        }
    }
}

#[test]
fn dup_clean_button_lives_in_sticky_bar() {
    let pane = pane_body(INDEX_HTML, "view-cift-dosyalar");
    assert_sticky_bottom(pane, "dupStickyBar");
    let bar_position = pane
        .find("id=\"dupStickyBar\"")
        .expect("dupStickyBar cift-dosyalar pane'inde olmalı");
    for id in ["dupStickySummary", "dupCleanBtn"] {
        let position = pane
            .find(&format!("id=\"{id}\""))
            .unwrap_or_else(|| panic!("eksik kimlik: {id}"));
        assert!(position > bar_position, "{id} dupStickyBar içinde olmalı");
    }
    assert_eq!(
        pane.matches("id=\"dupCleanBtn\"").count(),
        1,
        "dupCleanBtn tek tanımlı olmalı (id sözleşmesi)"
    );
}

#[test]
fn duplicate_type_filter_chip_contract() {
    let pane = pane_body(INDEX_HTML, "view-cift-dosyalar");
    require_id(pane, "dupTypeFilterChips");
    for (chip, kind) in [
        ("dupTypeAll", "all"),
        ("dupTypeVideo", "video"),
        ("dupTypeImage", "image"),
        ("dupTypeArchive", "archive"),
        ("dupTypeDoc", "doc"),
    ] {
        let tag = opening_tag(pane, chip);
        assert!(
            tag.contains(&format!("data-kind=\"{kind}\"")),
            "{chip} data-kind=\"{kind}\" taşımalı: {tag}"
        );
    }
}

#[test]
fn photo_lightbox_markup_exists() {
    let tag = opening_tag(INDEX_HTML, "photoLightbox");
    assert!(
        tag.contains("role=\"dialog\""),
        "photoLightbox role=dialog olmalı: {tag}"
    );
    for class in ["fixed", "inset-0", "z-50", "hidden"] {
        assert!(
            tag.contains(class),
            "photoLightbox {class} sınıfını taşımalı: {tag}"
        );
    }
    let start = INDEX_HTML
        .find("id=\"photoLightbox\"")
        .expect("photoLightbox tanımlı olmalı");
    for id in [
        "photoLightboxImg",
        "photoLightboxName",
        "photoLightboxPath",
        "photoLightboxClose",
    ] {
        let position = INDEX_HTML
            .find(&format!("id=\"{id}\""))
            .unwrap_or_else(|| panic!("eksik kimlik: {id}"));
        assert!(position > start, "{id} lightbox içinde olmalı");
    }
}

#[test]
fn photo_filter_chip_contract() {
    let pane = pane_body(INDEX_HTML, "view-fotograflar");
    require_id(pane, "photosFilterChips");
    for (chip, filter) in [
        ("photosFilterAll", "all"),
        ("photosFilterSimilar", "similar"),
        ("photosFilterBlurry", "blurry"),
        ("photosFilterDark", "dark"),
        ("photosFilterScreenshot", "screenshot"),
        ("photosFilterUnreadable", "unreadable"),
    ] {
        let tag = opening_tag(pane, chip);
        assert!(
            tag.contains(&format!("data-filter=\"{filter}\"")),
            "{chip} data-filter=\"{filter}\" taşımalı: {tag}"
        );
        assert!(
            pane.contains(&format!("data-count-for=\"{filter}\"")),
            "{filter} için sayaç span'i eksik"
        );
    }
    // Fotoğraf sticky barı: taşınan photosCleanBtn id sözleşmesi korunur.
    assert_sticky_bottom(pane, "photosStickyBar");
    let bar_position = pane
        .find("id=\"photosStickyBar\"")
        .expect("photosStickyBar fotograflar pane'inde olmalı");
    for id in ["photosStickySummary", "photosCleanBtn"] {
        let position = pane
            .find(&format!("id=\"{id}\""))
            .unwrap_or_else(|| panic!("eksik kimlik: {id}"));
        assert!(
            position > bar_position,
            "{id} photosStickyBar içinde olmalı"
        );
    }
    assert_eq!(
        pane.matches("id=\"photosCleanBtn\"").count(),
        1,
        "photosCleanBtn tek tanımlı olmalı (id sözleşmesi)"
    );
}

/// P20-B4/B10: okunamayan görüntü ve taranmayan HEIC/HEIF dosyaları sessizce kaybolmaz. Tarama
/// sonuç sayfası `issues` satırlarını gösterir (ilk üçü ve geri kalanın sayısı), sonuç listesi
/// boş olsa da.
#[test]
fn photo_scan_notice_shows_what_was_skipped() {
    let pane = pane_body(INDEX_HTML, "view-fotograflar");
    let tag = opening_tag(pane, "photosNotice");
    for needed in ["hidden", "role=\"status\""] {
        assert!(
            tag.contains(needed),
            "photosNotice {needed} taşımalı: {tag}"
        );
    }
    let results = pane.find("data-scan-results").expect("sonuç kapsayıcısı");
    let notice = pane.find("id=\"photosNotice\"").unwrap();
    let panel = pane.find("id=\"photosReviewPanel\"").unwrap();
    assert!(
        results < notice && notice < panel,
        "photosNotice sonuç alanında, inceleme listesinden önce durmalı"
    );
    let body = js_function_body(APP_JS, "async function runPhotosScan");
    assert!(
        body.contains("photosNotice") && body.contains("data.issues"),
        "runPhotosScan taramanın issues satırlarını photosNotice'a yazmalı"
    );
    assert!(body.contains(".hidden ="), "uyarı yoksa gizlenmeli");
}

/// P20-B4: okunamayan görüntü listede nedeniyle görünür, ama toplu seçime (Tümünü seç) girmez:
/// "128 MiB sınırını aşıyor" gibi geçerli bir fotoğraf tek tıkla çöpe gitmemeli.
#[test]
fn unreadable_photos_are_listed_with_their_reason_but_never_bulk_selected() {
    let reasons = js_function_body(APP_JS, "function photoCandidateReasons");
    assert!(
        reasons.contains("p.error") && reasons.contains("Okunamadı"),
        "okunamayan görüntü 'Okunamadı' nedeniyle aday olmalı: {reasons}"
    );
    assert!(
        APP_JS.contains("unreadable: 'Okunamadı'"),
        "bulgu filtresi 'unreadable' nedeni eşlemeli"
    );
    let render = js_function_body(APP_JS, "function renderPhotosReviewPanel");
    assert!(
        render.contains("photo.error"),
        "satır, hata metnini (neden) göstermeli"
    );
    let visible = render
        .lines()
        .find(|line| line.contains("photosVisibleIndexes = "))
        .expect("photosVisibleIndexes ataması");
    assert!(
        visible.contains("Okunamadı") || visible.contains("PHOTO_UNREADABLE"),
        "Tümünü seç okunamayan satırları dışlamalı: {visible}"
    );
}

#[test]
fn apps_sort_select_contract() {
    let pane = pane_body(INDEX_HTML, "view-uygulamalar");
    let tag = opening_tag(pane, "appsSortSelect");
    assert!(
        tag.starts_with("<select"),
        "appsSortSelect bir select olmalı: {tag}"
    );
    for value in ["size-desc", "name-asc", "name-desc"] {
        assert!(
            pane.contains(&format!("value=\"{value}\"")),
            "appsSortSelect option'ı eksik: {value}"
        );
    }
    let option_position = pane
        .find("value=\"size-desc\"")
        .expect("size-desc option'ı olmalı");
    let option_start = pane[..option_position]
        .rfind('<')
        .expect("option etiketi bulunmalı");
    let option_end = pane[option_position..].find('>').expect("option kapanmalı") + option_position;
    assert!(
        pane[option_start..=option_end].contains("selected"),
        "size-desc varsayılan seçili olmalı"
    );
}

#[test]
fn startup_is_a_simple_toggle_list() {
    let pane = pane_body(INDEX_HTML, "view-baslangic");
    for id in [
        "startupSearchInput",
        "startupSearchClearBtn",
        "startupListContainer",
        "startupCountBadge",
        "startupReadonlyDetails",
        "startupOpenLoginItemsBtn",
        "startupRescanBtn",
    ] {
        require_id(pane, id);
    }
    for gone in [
        "startupFilterAll",
        "startupFilterBoot",
        "startupSummaryTotal",
    ] {
        assert!(
            !pane.contains(&format!("id=\"{gone}\"")),
            "{gone} kaldırılmalı"
        );
    }
    assert!(
        pane.contains("LaunchAgent"),
        "LaunchAgent/Daemon alt kümesi ifadesi korunmalı"
    );
    assert!(
        pane.contains("Giriş Öğeleri ve Uzantılar"),
        "tam Login Items envanteri iddia edilmemeli; Sistem Ayarları'na yönlendirilmeli"
    );
    let idle = element_with_attr(pane, "data-scan-idle");
    assert!(idle.contains("id=\"startupScanBtn\""));
    assert!(!idle.contains("<h1"), "ekran başlığı idle dışında kalmalı");
    let results = element_with_attr(pane, "data-scan-results");
    for id in [
        "startupListContainer",
        "startupReadonlyDetails",
        "startupRescanBtn",
    ] {
        assert!(
            results.contains(&format!("id=\"{id}\"")),
            "{id} data-scan-results içinde olmalı"
        );
    }
    assert!(APP_JS.contains("invokeTauriDetailed('set_startup_item_enabled'"));
    assert!(APP_JS.contains("role=\"switch\""));
    assert!(APP_JS.contains("invokeTauri('open_system_settings', { pane: 'loginItems' })"));
}

#[test]
fn browser_filter_chip_contract() {
    let pane = pane_body(INDEX_HTML, "view-tarayici-temizligi");
    require_id(pane, "browserFilterChips");
    for (chip, browser) in [
        ("browserFilterAll", "all"),
        ("browserFilterSafari", "Safari"),
        ("browserFilterChrome", "Chrome"),
        ("browserFilterFirefox", "Firefox"),
    ] {
        let tag = opening_tag(pane, chip);
        assert!(
            tag.contains(&format!("data-browser=\"{browser}\"")),
            "{chip} data-browser=\"{browser}\" taşımalı: {tag}"
        );
    }
    require_id(pane, "browserCategoryFilter");
}

#[test]
fn stats_category_filter_contract() {
    let pane = pane_body(INDEX_HTML, "view-istatistikler");
    require_id(pane, "statsCategoryFilter");
    require_id(pane, "statsCategoryScopeNote");
    require_id(pane, "statsCatAll");
    for category in [
        "Önbellek",
        "Günlük",
        "Tarayıcı",
        "Çift dosya",
        "Fotoğraf",
        "Uygulama",
        "Geliştirme",
        "Diğer",
    ] {
        assert!(
            pane.contains(&format!("data-cat=\"{category}\"")),
            "kategori çipi eksik: {category}"
        );
    }
    // Mevcut tarih aralığı sözleşmesi korunur.
    require_id(pane, "statsRangeAll");
    require_id(pane, "statsRange30");
    require_id(pane, "statsHistoryTableBody");
}

// `.btn-pulse` (sürekli CTA nabzı) P13-E4 ile kaldırıldı: bkz. `no_call_to_action_pulses_forever`.

#[test]
fn app_js_uses_convert_file_src() {
    assert!(
        APP_JS.contains("convertFileSrc"),
        "app.js lightbox için convertFileSrc kullanmalı (asset protocol)"
    );
}

#[test]
fn tauri_asset_protocol_config() {
    let conf: serde_json::Value =
        serde_json::from_str(TAURI_CONF).expect("tauri.conf.json geçerli JSON olmalı");
    let security = conf
        .pointer("/app/security")
        .expect("app.security bölümü eksik");
    let csp = security
        .pointer("/csp")
        .and_then(|value| value.as_str())
        .expect("app.security.csp eksik");
    assert!(
        csp.contains("default-src 'self'"),
        "CSP default-src 'self' ile başlamalı: {csp}"
    );
    assert!(csp.contains("img-src"), "CSP img-src içermeli: {csp}");
    assert!(
        csp.contains("asset:"),
        "CSP img-src asset: şemasına izin vermeli: {csp}"
    );
    assert!(
        csp.contains("http://asset.localhost"),
        "CSP asset.localhost kökenine izin vermeli: {csp}"
    );
    let asset = security
        .pointer("/assetProtocol")
        .expect("app.security.assetProtocol eksik");
    assert_eq!(
        asset.pointer("/enable").and_then(|value| value.as_bool()),
        Some(true),
        "assetProtocol.enable true olmalı"
    );
    let scope = asset
        .pointer("/scope")
        .and_then(|value| value.as_array())
        .expect("assetProtocol.scope dizi olmalı");
    let scope: Vec<&str> = scope.iter().filter_map(|value| value.as_str()).collect();
    assert_eq!(
        scope.len(),
        4,
        "scope tam olarak 4 bilinen kök olmalı: {scope:?}"
    );
    for directory in [
        "$HOME/Downloads/**",
        "$HOME/Pictures/**",
        "$HOME/Desktop/**",
        "$HOME/Documents/**",
    ] {
        assert!(
            scope.contains(&directory),
            "asset scope eksik: {directory} (folders.rs'in 4 bilinen kökü)"
        );
    }
    // convertFileSrc window.__TAURI__ üzerinden — withGlobalTauri korunmalı.
    assert_eq!(
        conf.pointer("/app/withGlobalTauri")
            .and_then(|value| value.as_bool()),
        Some(true),
        "withGlobalTauri true kalmalı"
    );
}

#[test]
fn info_plist_declares_app_management_usage() {
    let value = plist::Value::from_reader(std::io::Cursor::new(INFO_PLIST))
        .expect("Info.plist ayrıştırılabilir olmalı");
    let dictionary = value
        .as_dictionary()
        .expect("Info.plist kökü sözlük olmalı");
    for key in [
        "NSAppBundlesUsageDescription",
        "NSAppleEventsUsageDescription",
    ] {
        let description = dictionary
            .get(key)
            .and_then(|value| value.as_string())
            .unwrap_or_else(|| panic!("Info.plist anahtarı eksik: {key}"));
        assert!(
            !description.trim().is_empty(),
            "{key} boş olmayan Türkçe açıklama taşımalı"
        );
    }
}

const SCAN_PANES: [&str; 8] = [
    "view-genel-bakis",
    "view-hizli-temizlik",
    "view-disk-haritasi",
    "view-tarayici-temizligi",
    "view-cift-dosyalar",
    "view-fotograflar",
    "view-uygulamalar",
    "view-baslangic",
];

fn tag_with_attr<'a>(pane: &'a str, attr: &str) -> &'a str {
    let at = pane.find(attr).unwrap_or_else(|| panic!("eksik {attr}"));
    let start = pane[..at].rfind('<').unwrap();
    let end = at + pane[at..].find('>').unwrap();
    &pane[start..=end]
}

#[test]
fn scan_panes_hide_results_until_scan() {
    for pane_id in SCAN_PANES {
        let pane = pane_body(INDEX_HTML, pane_id);
        assert!(
            !tag_with_attr(pane, "data-scan-idle").contains(" hidden"),
            "{pane_id} idle görünür olmalı"
        );
        for attr in ["data-scan-progress", "data-scan-results"] {
            assert!(
                tag_with_attr(pane, attr).contains(" hidden"),
                "{pane_id} {attr} başta gizli olmalı"
            );
        }
        assert!(tag_with_attr(pane, "data-scan-progress").contains("aria-live=\"polite\""));
    }
    assert!(APP_JS.contains("function runScanFlow("));
    assert!(INDEX_HTML.contains("body.reduce-motion .animate-reveal"));
}

#[test]
fn full_disk_access_uses_the_permission_modal() {
    // K9: bant yerine uygulama içi "İzin ver" penceresi; tek yönlendirme yolu.
    assert!(!INDEX_HTML.contains("fdaBanner"));
    assert!(!INDEX_HTML.contains("fdaOpenSettingsBtn"));
    // İnceleme minör 2: rapor `issues` metninden pencere açılmaz; yalnız komut kapısı.
    for source in [APP_JS, DISKMAP_JS] {
        assert!(!source.contains("maybeShowTrashAccessHelp"));
    }
    assert!(
        APP_JS.contains("invokeTauriDetailed('open_system_settings', { pane: 'fullDiskAccess' })")
    );
}

const PERMISSION_LOGIC_JS: &str = include_str!("../ui/permission-logic.js");

/// İnceleme Ö-B: izin türü hata metninden değil komuttan gelir; önekler Rust
/// sabitleriyle birebir; Çöp'e taşıyan 8 akış izin penceresinden geçmez.
#[test]
fn permission_gate_comes_from_the_command_and_rust_prefixes() {
    const TRASH_PROBE_RS: &str = include_str!("../src/scanner/trash_probe.rs");
    const HELPER_RS: &str = include_str!("../src/tauri_commands/helper.rs");
    let rust_const = |source: &str, name: &str| -> String {
        let line = source
            .lines()
            .find(|line| line.contains(&format!("const {name}: &str = \"")))
            .unwrap_or_else(|| panic!("{name} sabiti"));
        let start = line.find('"').unwrap() + 1;
        line[start..line.rfind('"').unwrap()].to_owned()
    };
    let guidance = rust_const(TRASH_PROBE_RS, "TRASH_ACCESS_GUIDANCE").replace('\'', "\\'");
    assert!(
        PERMISSION_LOGIC_JS.contains(&format!("const TRASH_ACCESS_GUIDANCE = '{guidance}';")),
        "FDA öneki trash_probe.rs ile aynı olmalı"
    );
    let admin = rust_const(HELPER_RS, "NEEDS_ADMIN");
    assert!(PERMISSION_LOGIC_JS.contains(&format!("const NEEDS_ADMIN_PREFIX = '{admin}:';")));
    assert!(PERMISSION_LOGIC_JS.contains(
        "const PERMISSION_GATE = { get_trash_size: 'fda', empty_trash: 'fda', clean_system_root: 'helper' };"
    ));
    let kind = js_function_body(PERMISSION_LOGIC_JS, "function permissionKindOf(");
    assert!(
        kind.contains("PERMISSION_GATE[command]")
            && kind.contains(".startsWith(GATE_PREFIX[kind])")
    );
    assert!(!kind.contains("includes("), "alt dize eşleşmesi yok");
    assert_eq!(APP_JS.matches("invokeWithPermission('").count(), 3);
    for call in [
        "invokeWithPermission('get_trash_size')",
        "invokeWithPermission('empty_trash', { secure: mode === 'SecureDelete' })",
        "invokeWithPermission('clean_system_root', { root: row.root, items: row.items, mode })",
    ] {
        assert!(APP_JS.contains(call), "app.js {call} içermeli");
    }
    assert!(!DISKMAP_JS.contains("invokeWithPermission"));
    // Saf modül app.js'ten önce yüklenir (CSP self, satır içi yok).
    let logic = INDEX_HTML
        .find("<script src=\"permission-logic.js\"></script>")
        .expect("permission-logic.js betiği");
    assert!(logic < INDEX_HTML.find("<script src=\"app.js\">").unwrap());
    for forbidden in ["document.", "window.__TAURI__", "setTimeout", "Date.now"] {
        assert!(
            !PERMISSION_LOGIC_JS.contains(forbidden),
            "saf modül {forbidden} kullanmamalı"
        );
    }
}

/// K9: ortak izin penceresi — erişilebilir iletişim kutusu, iki tür, yalnız durum
/// yoklaması, izin gelince aynı işlemi sürdürme, Vazgeç'te iptal.
#[test]
fn permission_modal_markup_and_kinds() {
    let tag = opening_tag(INDEX_HTML, "permissionModal");
    for attr in [
        "hidden",
        "role=\"dialog\"",
        "aria-modal=\"true\"",
        "aria-labelledby=\"permissionTitle\"",
        "aria-describedby=\"permissionReason\"",
    ] {
        assert!(tag.contains(attr), "permissionModal {attr} taşımalı");
    }
    for id in [
        "permissionTitle",
        "permissionReason",
        "permissionStatus",
        "permissionGrantBtn",
        "permissionCancelBtn",
    ] {
        require_id(INDEX_HTML, id);
    }
    let status = opening_tag(INDEX_HTML, "permissionStatus");
    assert!(status.contains("aria-live=\"polite\""));
    // İnceleme minör 3: canlı bölge hep DOM'da ve görünür (gizli→görünür + metin aynı anda okunmaz).
    assert!(!status.contains("hidden"));
    // Görev 10: boşken flex boşluğu bırakmaz, ama display:none ile ağaçtan da çıkmaz.
    assert!(INDEX_HTML.contains("#permissionStatus:empty { margin-top: -1rem; }"));
    assert!(!INDEX_HTML.contains("#permissionStatus:empty { display: none"));
    assert!(!js_function_body(APP_JS, "function requestPermission(").contains("statusEl.hidden"));
    let kinds = &APP_JS[APP_JS
        .find("const PERMISSION_KINDS")
        .expect("PERMISSION_KINDS")..];
    let kinds = &kinds[..kinds.find("\n  };").expect("PERMISSION_KINDS sonu")];
    assert!(kinds.contains("status: 'check_full_disk_access'"));
    assert!(kinds.contains("status: 'helper_status'"));
    assert!(
        kinds.contains("invokeTauriDetailed('open_system_settings', { pane: 'fullDiskAccess' })")
    );
    // Bayat kayıtta onarım, aksi halde kayıt (stale_helper_registration_… testi).
    assert!(kinds.contains("'repair_helper' : 'register_helper'"));
    assert!(kinds.contains("data?.registration === 'enabled' && !!data?.reachable"));
    assert!(PERMISSION_LOGIC_JS.contains("const POLL_MS = 2000;"));
    assert!(PERMISSION_LOGIC_JS.contains("const TIMEOUT_MS = 5 * 60 * 1000;"));
    assert!(registered_commands().contains("check_full_disk_access"));
}

/// Davranış `tests/js/permission_logic.test.mjs`'te; burada yalnız kablolama.
#[test]
fn permission_poll_only_queries_status() {
    let poll = js_function_body(PERMISSION_LOGIC_JS, "async function waitForPermission(");
    assert!(poll.contains("await invoke(statusCommand)"));
    assert!(
        poll.contains("token.cancelled"),
        "Vazgeç yoklamayı durdurur"
    );
    assert_eq!(
        poll.matches("invoke(").count(),
        1,
        "yoklamada tek komut: durum"
    );
    let request = js_function_body(APP_JS, "function requestPermission(");
    assert!(request.contains("permissionLogic().waitForPermission(spec.status, spec.granted, token, { invoke: invokeTauriDetailed, sleep: waitMs, now: Date.now })"));
    for forbidden in [
        "clean",
        "scan",
        "empty",
        "trash",
        "uninstall",
        "register",
        "open_system",
    ] {
        assert!(!poll.contains(forbidden), "yoklama {forbidden} çağırmamalı");
    }
}

#[test]
fn permission_resumes_the_confirmed_call_or_cancels_quietly() {
    let resume = js_function_body(PERMISSION_LOGIC_JS, "async function invokeWithPermission(");
    let first = resume
        .find("await invoke(command, args)")
        .expect("ilk çağrı");
    let ask = resume
        .find("await request(kind, command)")
        .expect("izin penceresi");
    let again = resume
        .rfind("invoke(command, args)")
        .expect("yeniden çağrı");
    assert!(first < ask && ask < again, "çağrı → pencere → aynı çağrı");
    assert!(
        resume.contains("if (!granted) return null;"),
        "Vazgeç: iptal, hata yok"
    );
    let bridge = js_function_body(APP_JS, "async function invokeWithPermission(");
    assert!(bridge.contains(
        "invoke: invokeTauriDetailed, request: requestPermission, messageOf: ipcErrorMessage"
    ));
    let request = js_function_body(APP_JS, "function requestPermission(");
    for needle in [
        "grantBtn.focus()",
        "'İzin bekleniyor…'",
        "İzin henüz verilmedi",
        "Gerekirse MacCare\\'i kapatıp yeniden açın.",
        "'Tekrar dene'",
        "cancelBtn.onclick = () => finish(false)",
        "token.cancelled = true",
        // İnceleme Ö-A: Esc/Tab pencere açıkken belgede dinlenir, kapanınca kalkar.
        // Görev 10: yakalama evresi + stopPropagation → açıkken genel kısayollar (⌘A) çalışmaz.
        "window.addEventListener('keydown', onKey, true)",
        "window.removeEventListener('keydown', onKey, true)",
        "event.stopPropagation();",
        "trapFocus(modal, event)",
        // Minör 1: farklı türde ikinci istek ilk pencere kapanana dek bekler.
        "permissionPending.kind === kind",
        "permissionPending.promise.then(() => requestPermission(kind, command))",
        // Minör 6: Çöp'ü boşaltma notu.
        "PERMISSION_NOTES[command]",
    ] {
        assert!(
            request.contains(needle),
            "requestPermission {needle} içermeli"
        );
    }
    // Ö-A: düğme devre dışı kalmadan ÖNCE odak Vazgeç'e taşınır (gövdeye düşmez).
    let focus = request.find("cancelBtn.focus();").expect("Vazgeç odağı");
    let disable = request
        .find("grantBtn.disabled = true;")
        .expect("devre dışı");
    assert!(focus < disable, "önce cancelBtn.focus(), sonra disabled");
    assert!(!request.contains("modal.addEventListener('keydown'"));
    assert!(
        APP_JS.contains(
            "empty_trash: 'İzin geldiğinde Çöp Sepeti\\'ndeki o anki tüm öğeler silinir.'"
        )
    );
    // Minör 4: Ayarlar "İzin ver" önce durumu sorar; hazırsa pencere açmaz.
    let helper = js_function_body(APP_JS, "function initHelperControls(");
    let status = helper
        .find("invokeTauriDetailed('helper_status')")
        .expect("önce durum");
    let open = helper.find("requestPermission('helper')").expect("pencere");
    assert!(status < open, "önce helper_status, sonra pencere");
    assert!(helper.contains("PERMISSION_KINDS.helper.granted(before.data)"));
    // İptal edilen işlem sessizce biter; null sonucu kapılı üç akışta ele alınır.
    assert!(APP_JS.matches("if (res === null)").count() >= 3);
    // Ölçümde yönetici izni eksikse pencere açılır, izin gelince ölçüm yinelenir.
    let quick = js_function_body(APP_JS, "function initQuickCleanControls(");
    assert!(quick.contains("rows.some((row) => row.needsAdmin)"));
    assert!(quick.contains("await requestPermission('helper')"));
    assert!(
        quick.contains("data-system-permission"),
        "satırda İzin ver düğmesi"
    );
    assert!(APP_JS.contains("invokeWithPermission('get_trash_size')"));
}

#[test]
fn overview_deep_analysis_and_clean_contract() {
    let pane = pane_body(INDEX_HTML, "view-genel-bakis");
    assert!(
        !pane.contains("Yakında"),
        "Genel Bakış'ta 'Yakında' kalmamalı"
    );
    assert!(!opening_tag(pane, "deepScanBtn").contains("disabled"));
    assert!(
        opening_tag(pane, "cleanBtn").contains(" disabled"),
        "boşalt tarama öncesi devre dışı"
    );
    for id in [
        "deepIncludeDownloads",
        "deepIncludeLarge",
        "overviewResultList",
        "overviewRescanBtn",
    ] {
        require_id(pane, id);
    }
    for fake in [
        "24.8 GB",
        "142 Görev",
        "%99.4",
        "%3.2 Azaldı",
        "Koruma Aktif",
        "Çok Düşük",
        "Bu Ay +6.2 GB",
    ] {
        assert!(!pane.contains(fake), "sahte KPI kaldırılmalı: {fake}");
    }
    for gone in ["targetCacheCheck", "selectAllBtn", "kpi3Badge"] {
        assert!(
            !pane.contains(&format!("id=\"{gone}\"")),
            "kaldırılan kimlik geri gelmemeli: {gone}"
        );
    }
    let results = element_with_attr(pane, "data-scan-results");
    for id in ["cleanBtn", "overviewResultList", "overviewRescanBtn"] {
        assert!(
            results.contains(&format!("id=\"{id}\"")),
            "{id} data-scan-results içinde olmalı"
        );
    }
    let idle = element_with_attr(pane, "data-scan-idle");
    assert!(
        idle.contains("id=\"quickScanBtn\""),
        "quickScanBtn idle içinde"
    );
    assert!(
        idle.contains("id=\"deepScanBtn\""),
        "deepScanBtn idle içinde"
    );
    assert!(!idle.contains("<h1"), "ekran başlığı idle dışında kalmalı");
    assert!(pane.contains("<h1"), "ekran başlığı her zaman görünür");
    assert!(APP_JS.contains("invokeTauriDetailed('start_deep_scan'"));
}

/// The whole element (opening tag through its balanced closing tag) that
/// carries `attr`, so region membership can be asserted.
fn element_with_attr<'a>(html: &'a str, attr: &str) -> &'a str {
    let open = tag_with_attr(html, attr);
    let start = open.as_ptr() as usize - html.as_ptr() as usize;
    let name: String = open[1..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric())
        .collect();
    let (open_pat, close_pat) = (format!("<{name}"), format!("</{name}>"));
    let mut depth = 0usize;
    let mut i = start;
    loop {
        let next_open = html[i..].find(&open_pat).map(|p| p + i);
        let next_close = html[i..]
            .find(&close_pat)
            .map(|p| p + i)
            .unwrap_or_else(|| panic!("{attr} öğesi kapanmıyor"));
        match next_open {
            Some(o) if o < next_close => {
                depth += 1;
                i = o + open_pat.len();
            }
            _ => {
                depth -= 1;
                i = next_close + close_pat.len();
                if depth == 0 {
                    return &html[start..i];
                }
            }
        }
    }
}

#[test]
fn duplicate_results_are_plain_language_single_renderer() {
    let pane = pane_body(INDEX_HTML, "view-cift-dosyalar");
    assert!(
        !pane.contains(">BLAKE3") && !pane.contains("BLAKE3 Doğrulamalı"),
        "teknik jargon görünmemeli"
    );
    for gone in [
        "dupCompareCard",
        "dupOrigCard",
        "dupCopiesList",
        "dupSmartHint",
        "dupSelectNoneBtn",
    ] {
        assert!(
            !pane.contains(&format!("id=\"{gone}\"")),
            "{gone} kaldırılmalı"
        );
    }
    for id in [
        "dupScanBtn",
        "dupGroupsList",
        "dupSelectRecommendedBtn",
        "dupSelectAllBtn",
        "dupIssuesNote",
        "dupRescanBtn",
    ] {
        require_id(pane, id);
    }
    let audio = opening_tag(pane, "dupTypeAudio");
    assert!(audio.contains("data-kind=\"audio\""), "{audio}");
    let idle = element_with_attr(pane, "data-scan-idle");
    assert!(idle.contains("id=\"dupScanBtn\""), "dupScanBtn idle içinde");
    assert!(!idle.contains("<h1"), "ekran başlığı idle dışında kalmalı");
    let results = element_with_attr(pane, "data-scan-results");
    for id in [
        "dupGroupsList",
        "dupStickyBar",
        "dupKpiGroups",
        "dupTypeFilterChips",
        "dupRescanBtn",
    ] {
        assert!(
            results.contains(&format!("id=\"{id}\"")),
            "{id} data-scan-results içinde olmalı"
        );
    }
    assert_eq!(
        INDEX_HTML.matches("<script").count(),
        INDEX_HTML.matches("<script src=").count(),
        "inline script kaldırılmalı"
    );
    // Backend argümanı `groups` (DuplicateCleanSelection listesi): tüm seçili gruplar tek çağrıda.
    assert!(
        APP_JS.contains("function dupSelection()") && APP_JS.contains("groups: selection"),
        "tüm seçili gruplar tek yükle gönderilmeli"
    );
    // Satır kontrolleri konumu adlandırır; saklama radyoları grup başına radiogroup içinde.
    for label in [
        "konumundaki kopyayı sakla",
        "konumundaki kopyayı temizle",
        "konumunu Finder'da göster",
        "role=\"radiogroup\"",
        "Daha fazla göster",
    ] {
        assert!(APP_JS.contains(label), "eksik: {label}");
    }
    // 0 grup sonucunda gizlenen bloklar işaretli.
    assert!(opening_tag(pane, "dupStickyBar").contains("data-dup-when-found"));
}

#[test]
fn uninstall_flow_offers_leftovers() {
    assert!(APP_JS.contains("invokeTauriDetailed('scan_app_leftovers'"));
    assert!(APP_JS.contains("invokeTauriDetailed('clean_app_leftovers'"));
    // Ayrıntı modalı pane dışında, diğer modalların yanında durur.
    for id in [
        "appLeftoverModal",
        "appLeftoverToggle",
        "appLeftoverList",
        "appLeftoverConfirm",
        "appLeftoverCancel",
    ] {
        require_id(INDEX_HTML, id);
    }
    let modal = opening_tag(INDEX_HTML, "appLeftoverModal");
    assert!(modal.contains(" hidden"), "modal başta gizli: {modal}");
    assert!(modal.contains("aria-modal=\"true\""), "{modal}");
    let pane = pane_body(INDEX_HTML, "view-uygulamalar");
    assert!(!pane.contains("id=\"appLeftoverModal\""));
    let idle = element_with_attr(pane, "data-scan-idle");
    assert!(
        idle.contains("id=\"appsScanBtn\""),
        "appsScanBtn idle içinde"
    );
    assert!(!idle.contains("<h1"), "ekran başlığı idle dışında kalmalı");
    let results = element_with_attr(pane, "data-scan-results");
    for id in ["appsListContainer", "appSearchInput", "appsRescanBtn"] {
        assert!(
            results.contains(&format!("id=\"{id}\"")),
            "{id} data-scan-results içinde olmalı"
        );
    }
    // /Applications artık "Shared" (Uygulamalar klasörü); ölü /System koruması yok.
    assert!(APP_JS.contains("'Shared'"));
    assert!(!APP_JS.contains("Sistem (Korumalı)"));
}

#[test]
fn csp_script_src_forbids_inline_scripts() {
    let conf = include_str!("../tauri.conf.json");
    let start = conf
        .find("script-src")
        .expect("CSP script-src tanımlı olmalı");
    let directive = &conf[start..start + conf[start..].find(';').unwrap()];
    assert!(
        !directive.contains("'unsafe-inline'"),
        "script-src 'unsafe-inline' içermemeli: {directive}"
    );
    // Satır içi betik ve olay işleyici özniteliği olmadan CSP sıkı kalabilir.
    // Verify actual script tags: a magic count can match even after a local module is
    // replaced with inline code or a remote URL. Every source must be a real local JS file.
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    let mut seen = std::collections::HashSet::new();
    for tag in INDEX_HTML.split("<script").skip(1) {
        let (attrs, body) = tag.split_once('>').expect("betik açılışı");
        let name = attrs
            .strip_prefix(" src=\"")
            .and_then(|s| s.strip_suffix('"'))
            .expect("yalnız src özniteliğine izin verilir");
        assert!(
            name.ends_with(".js")
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
                && ui.join(name).is_file(),
            "yerel bir UI modülü olmalı: {name}"
        );
        assert!(
            body.starts_with("</script>"),
            "satır içi betik gövdesi olamaz"
        );
        assert!(seen.insert(name), "yinelenen UI betiği: {name}");
    }
    assert!(seen.contains("views-lifecycle.js"));
    assert!(seen.contains("maintenance-logic.js"));
    assert!(INDEX_HTML.contains("<script src=\"permission-logic.js\"></script>"));
    assert!(INDEX_HTML.contains("<script src=\"band-logic.js\"></script>"));
    assert!(INDEX_HTML.contains("<script src=\"scan-logic.js\"></script>"));
    assert!(INDEX_HTML.contains("<script src=\"stats-logic.js\"></script>"));
    assert!(INDEX_HTML.contains("<script src=\"format-logic.js\"></script>"));
    assert!(INDEX_HTML.contains("<script src=\"startup-logic.js\"></script>"));
    assert!(INDEX_HTML.contains("<script src=\"settings-logic.js\"></script>"));
    assert!(INDEX_HTML.contains("<script src=\"app.js\"></script>"));
    for view_script in [
        "views-browser.js",
        "views-duplicates.js",
        "views-photos.js",
        "views-apps.js",
        "views-startup.js",
        "views-system.js",
        "views-security.js",
        "views-stats.js",
        "views-settings.js",
        "views-dev.js",
        "views-maintenance.js",
    ] {
        assert!(
            INDEX_HTML.contains(&format!("<script src=\"{view_script}\"></script>")),
            "index.html {view_script} betiğini yüklemeli"
        );
    }
    assert!(INDEX_HTML.contains("<script src=\"diskmap-logic.js\"></script>"));
    assert!(INDEX_HTML.contains("<script src=\"diskmap.js\"></script>"));
    for handler in ["onclick=", "onerror=", "onload=", "onchange=", "oninput="] {
        assert!(
            !INDEX_HTML.contains(handler),
            "index.html {handler} içermemeli"
        );
        assert!(
            !APP_JS.contains(handler),
            "app.js şablonları {handler} içermemeli"
        );
    }
}

#[test]
fn remaining_scan_screens_reveal_results_after_scan() {
    for (pane_id, scan_btn, in_results) in [
        (
            "view-hizli-temizlik",
            "qcScanBtn",
            // trashCard bilerek sonuç bölgesinin DIŞINDA (trash_is_reachable_from_every_cleaning_screen).
            ["qcCleanBtn", "qcRescanBtn", "qcCardCaches"].as_slice(),
        ),
        (
            "view-tarayici-temizligi",
            "browserScanBtn",
            [
                "browserCleanBtn",
                "browserRescanBtn",
                "browserFilterChips",
                "browserSafariCard",
            ]
            .as_slice(),
        ),
        (
            "view-fotograflar",
            "photosScanBtn",
            [
                "photosRescanBtn",
                "photosFilterChips",
                "photosReviewPanel",
                "photosStickyBar",
                "photosSimilarCount",
                "photosDarkCount",
            ]
            .as_slice(),
        ),
    ] {
        let pane = pane_body(INDEX_HTML, pane_id);
        let idle = element_with_attr(pane, "data-scan-idle");
        assert!(
            idle.contains(&format!("id=\"{scan_btn}\"")),
            "{scan_btn} idle içinde"
        );
        assert!(!idle.contains("<h1"), "{pane_id} başlığı idle dışında");
        let results = element_with_attr(pane, "data-scan-results");
        for id in in_results {
            assert!(
                results.contains(&format!("id=\"{id}\"")),
                "{id} data-scan-results içinde olmalı"
            );
        }
    }
    // İnceleme paneli sabit kapsayıcıdır ve yapışkan çubuktan önce gelir.
    let photos = pane_body(INDEX_HTML, "view-fotograflar");
    assert!(
        photos.find("id=\"photosReviewPanel\"").unwrap()
            < photos.find("id=\"photosStickyBar\"").unwrap()
    );
    assert!(!APP_JS.contains("view.appendChild(panel)"));
    assert!(
        !INDEX_HTML.contains("RAM Purge"),
        "ölü RAM Purge düğmesi silinmeli"
    );
    assert!(
        !INDEX_HTML.contains("id=\"qcProgressBar\""),
        "sahte ilerleme silinmeli"
    );
}

/// Kullanıcı hatası: uzun hata iletisi yapışkan çubuktaki düğmeden açıldığında
/// `shrink-0` flex satırına eklenip pencereyi taşırıyordu. Uyarı, çubuğun ya da
/// bölümün içine eklenmeli ve metin satır sarmalı.
#[test]
fn inline_alert_mounts_in_bar_or_section_and_wraps() {
    let start = APP_JS
        .find("function showInlineAlert(")
        .expect("showInlineAlert olmalı");
    let body = &APP_JS[start..start + 900];
    assert!(
        body.contains("closest('.maccare-sticky-bar')"),
        "yapışkan çubuk önce denenmeli"
    );
    assert!(
        !body.contains("anchorElement.parentElement"),
        "rastgele üst öğeye eklenmemeli"
    );
    assert!(INDEX_HTML.contains("overflow-wrap: anywhere"));
    assert!(INDEX_HTML.contains(".maccare-inline-alert > :first-child"));
}

/// Material ikon ligatürleri ("error", "close", "refresh") ekran okuyucuya
/// okunmamalı: her ikon `aria-hidden="true"` taşır.
#[test]
fn material_icons_are_hidden_from_screen_readers() {
    for (file, text) in [("index.html", INDEX_HTML), ("app.js", APP_JS)] {
        for tag in text.split("<span").skip(1) {
            let open = &tag[..tag.find('>').unwrap_or(tag.len())];
            if open.contains("material-symbols-outlined") {
                assert!(
                    open.contains("aria-hidden"),
                    "{file}: aria-hidden eksik: <span{open}>"
                );
            }
        }
    }
}

/// Türkçe sayı biçimi: "1,5 GB" (ondalık virgül, sonda ",0" yok), baytlar ondalıksız, Finder gibi 1000 tabanı
/// (P14-E8). Biçim tek modülde (`ui/format-logic.js`) durur; `app.js` ona devreder.
#[test]
fn byte_sizes_use_turkish_decimal_format() {
    let format = include_str!("../ui/format-logic.js");
    let start = format
        .find("function splitBytes(")
        .expect("splitBytes olmalı");
    let end = format[start..]
        .find("\n  function ")
        .map_or(format.len(), |n| start + n);
    let body = &format[start..end];
    assert!(body.contains("Math.pow(1000"), "{body}");
    assert!(
        !body.contains("1024"),
        "disk/dosya boyut biçimi 1024 tabanlı olmamalı"
    );
    let settings_conv = &format[format
        .find("const megabytesToBytes")
        .expect("megabytesToBytes olmalı")..];
    assert!(
        !settings_conv.contains("1024"),
        "ayar MB/GB dönüşümü 1024 tabanlı olmamalı"
    );
    assert!(
        format.contains("function formatMemoryBytes("),
        "bellek (RAM) 1024 tabanlı istisnası tek yardımcıda toplanmalı"
    );
    assert!(
        format.contains(".replace('.', ',')"),
        "ondalık ayracı virgül"
    );
    assert!(
        format.contains(".replace(/\\.0$/, '')"),
        "sonda ,0 yazılmaz"
    );
    assert!(
        APP_JS.contains("window.MacCareFormat"),
        "app.js biçimi modülden alır"
    );
    assert!(
        !APP_JS.contains("function formatBytes("),
        "yinelenen biçim işlevi yok"
    );
}

/// L2: Ekran geçişinde önceki ekranın kaydırma konumu taşınmaz; hedef
/// başlık odaklanır (ekran okuyucu duyurusu).
#[test]
fn switch_view_resets_scroll_and_focuses_heading() {
    let body = js_function_body(APP_JS, "function swapToView(");
    assert!(
        body.contains("window.scrollTo("),
        "swapToView kaydırmayı sıfırlamalı"
    );
    assert!(
        body.contains("querySelector('h1')"),
        "swapToView hedef başlığa odaklanmalı"
    );
}

/// L7: Sistem İzleme veri gelmeden "%0 Yük" gibi sahte sıfırlar göstermez.
#[test]
fn system_monitor_starts_with_placeholders_not_zero() {
    let pane = pane_body(INDEX_HTML, "view-sistem-izleme");
    for id in ["sysCpuVal", "sysRamVal", "sysSsdVal"] {
        let tag_start = pane.find(&format!("id=\"{id}\"")).unwrap();
        let after = &pane[tag_start..tag_start + 200];
        assert!(
            after.contains(">— <span"),
            "{id} veri gelmeden — göstermeli"
        );
    }
}

/// L1: Her tarama ekranının boş durumu "Ne taranır" bilgi ızgarası taşır;
/// başlık idle bölgesinin dışında kalır.
#[test]
fn idle_states_explain_what_is_scanned() {
    for pane_id in [
        "view-hizli-temizlik",
        "view-tarayici-temizligi",
        "view-cift-dosyalar",
        "view-fotograflar",
        "view-uygulamalar",
        "view-baslangic",
    ] {
        let idle = element_with_attr(pane_body(INDEX_HTML, pane_id), "data-scan-idle");
        assert!(
            idle.contains("aria-label=\"Ne taranır\""),
            "{pane_id} boş durumu bilgi ızgarası taşımalı"
        );
        assert!(!idle.contains("<h1"), "{pane_id} başlığı idle dışında");
    }
}

/// L9: Büyük dosya eşiği MB cinsinden girilir; dekoratif devre dışı onay
/// kutusu yerine durum rozeti vardır.
#[test]
fn settings_use_mb_and_no_fake_controls() {
    assert!(INDEX_HTML.contains("id=\"prefClutterMinimumMb\""));
    assert!(!INDEX_HTML.contains("id=\"prefClutterMinimumBytes\""));
    assert!(!INDEX_HTML.contains("checked disabled"));
    assert!(APP_JS.contains("getElementById('prefClutterMinimumMb')"));
    assert!(!APP_JS.contains("prefClutterMinimumBytes"));
}

// --- Disk Haritası sözleşmesi (plan 2026-10-17 Task C1) ---
#[test]
fn disk_map_pane_contract() {
    let panes = view_pane_ids(INDEX_HTML);
    assert_eq!(panes.len(), 11, "Disk Haritası ile 11 pane: {panes:?}");
    assert_eq!(
        panes[2], "view-disk-haritasi",
        "Hızlı Temizlik'ten sonra gelir"
    );
    assert!(INDEX_HTML.contains("data-view=\"disk-haritasi\""));
    let pane = pane_body(INDEX_HTML, "view-disk-haritasi");
    let idle = element_with_attr(pane, "data-scan-idle");
    for id in [
        "dmScanBtn",
        "dmScopeChips",
        "dmSelectFolderBtn",
        "dmDiskRing",
    ] {
        assert!(idle.contains(&format!("id=\"{id}\"")), "{id} idle içinde");
    }
    assert!(!idle.contains("<h1"), "başlık idle dışında");
    let progress = element_with_attr(pane, "data-scan-progress");
    for id in [
        "dmProgEntries",
        "dmProgBytes",
        "dmProgCurrent",
        "dmCancelBtn",
    ] {
        assert!(
            progress.contains(&format!("id=\"{id}\"")),
            "{id} ilerleme içinde"
        );
    }
    assert!(
        !progress.contains("data-scan-stage"),
        "sahte aşama metni yok; gerçek sayaçlar var"
    );
    let results = element_with_attr(pane, "data-scan-results");
    for id in [
        "dmBreadcrumb",
        "dmTreemap",
        "dmList",
        "dmTabs",
        "dmStickyBar",
        "dmTrashBtn",
        "dmRescanBtn",
        "dmSelectionSummary",
        "dmTooltip",
    ] {
        assert!(
            results.contains(&format!("id=\"{id}\"")),
            "{id} sonuç içinde"
        );
    }
    assert_sticky_bottom(INDEX_HTML, "dmStickyBar");
    assert!(INDEX_HTML.contains("<script src=\"diskmap.js\"></script>"));
    assert!(APP_JS.contains("window.MacCareUI = {"));
    for command in [
        "start_disk_map_scan",
        "cancel_disk_map_scan",
        "get_disk_map_children",
        "trash_disk_map_items",
    ] {
        assert!(
            DISKMAP_JS.contains(&format!("'{command}'")),
            "diskmap.js {command} çağırmalı"
        );
    }
    assert!(
        DISKMAP_JS.contains("core.Channel"),
        "ilerleme Channel ile gelir"
    );
    assert!(
        !DISKMAP_JS.contains("innerHTML = `${"),
        "ham şablon innerHTML yok; escapeHtml kullan"
    );
    let tw = include_str!("../ui/tw.config.js");
    assert!(
        tw.contains("\"ui/diskmap.js\"") || tw.contains("\"ui/*.js\""),
        "Tailwind içerik taraması diskmap.js'i kapsamalı"
    );
}

// --- Hareket, düğme durumları ve Disk Haritası görselliği (plan 2026-10-17-hareket-buton-disk-haritasi) ---

/// `signature` ile başlayan JS işlevinin gövdesi (`{` ... eşleşen `}`), parametre
/// listesindeki süslü parantezler atlanır. Dize/şablon, yorum ya da düzenli ifade içinde
/// dengesiz `{`/`}` ya da varsayılan parametre dizesinde `)` taşıyan işlevlerde kullanma.
fn js_function_body<'a>(source: &'a str, signature: &str) -> &'a str {
    let start = source
        .find(signature)
        .unwrap_or_else(|| panic!("{signature} bulunamadı"));
    let params = start
        + source[start..]
            .find('(')
            .expect("işlev parametreleri olmalı");
    let mut paren_depth = 0usize;
    let mut open = None;
    for (offset, character) in source[params..].char_indices() {
        match character {
            '(' => paren_depth += 1,
            ')' => paren_depth -= 1,
            '{' if paren_depth == 0 => {
                open = Some(params + offset);
                break;
            }
            _ => {}
        }
    }
    let open = open.unwrap_or_else(|| panic!("{signature} gövdesi bulunamadı"));
    let mut depth = 0usize;
    for (offset, character) in source[open..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &source[open..=open + offset];
                }
            }
            _ => {}
        }
    }
    panic!("{signature} gövdesi kapanmıyor");
}

/// Faz 1 incelemesi: JS ile sürülen animasyonlar `@media`'ya bakmaz. Etkin bayrak uygulama
/// tercihi YA DA işletim sistemi tercihi olmalı; kayıtlı tercih işletim sistemini ezmemeli.
#[test]
fn reduce_motion_flag_honors_os_preference() {
    let os = js_function_body(APP_JS, "function osReducesMotion(");
    assert!(
        os.contains("prefers-reduced-motion: reduce"),
        "işletim sistemi tercihi matchMedia ile okunmalı"
    );
    let setter = js_function_body(APP_JS, "function setReduceMotion(");
    assert!(
        setter.contains("osReducesMotion()"),
        "setReduceMotion işletim sistemi tercihini de içermeli"
    );
}

/// Faz 1 incelemesi: çıkış animasyonu başlatılamazsa gezinme kilitlenmez; takasın kendi adres
/// yazımının `hashchange` yankısı çıkış sürerken kullanıcının son tıklamasını ezmez.
#[test]
fn view_transition_cannot_lock_or_misroute() {
    let exit_body = js_function_body(APP_JS, "function paneExit(");
    assert!(
        exit_body.contains("try {") && exit_body.contains("catch"),
        "paneExit animate() fırlatırsa da çözülmeli"
    );
    let swap_body = js_function_body(APP_JS, "function swapToView(");
    assert!(
        swap_body.contains("shownViewId = viewId"),
        "takas gösterilen ekranı kaydetmeli"
    );
    let listener = APP_JS
        .split("window.addEventListener('hashchange'")
        .nth(1)
        .expect("hashchange dinleyicisi olmalı")
        .split("\n  });")
        .next()
        .expect("dinleyici kapanmalı");
    assert!(
        listener.contains("hash !== shownViewId"),
        "hashchange yankısı (gösterilen ekran) yok sayılmalı"
    );
}

/// Faz 1: ekran geçişi sıralı çıkış → takas → giriş; gezinme hiçbir koşulda tarama
/// başlatmaz (AGENTS.md); toplam süre bütçesi 300 ms altında kalır.
#[test]
fn view_transition_is_sequential_exit_swap_enter() {
    let switch_body = js_function_body(APP_JS, "function switchView(");
    for needle in [
        "exitingPane",
        "pendingViewId",
        "MacCareMotion.paneExit(",
        "MacCareMotion.isReduceMotionActive()",
        "immediate",
    ] {
        assert!(switch_body.contains(needle), "switchView {needle} içermeli");
    }
    assert!(
        switch_body.contains("from.classList.contains('animate-view-settle')"),
        "giriş sürerken çıkış oynatılmamalı (parlama)"
    );
    let cancel_at = switch_body
        .find("getAnimations()")
        .expect("çıkışın fill:forwards izi temizlenmeli");
    let swap_at = switch_body
        .find("swapToView(next)")
        .expect("çıkıştan sonra takas olmalı");
    assert!(
        cancel_at < swap_at,
        "iz takastan ÖNCE temizlenmeli (A→B→A girişi, fırlatan takas)"
    );
    let swap_body = js_function_body(APP_JS, "function swapToView(");
    assert!(
        swap_body.contains("MacCareMotion.motionScreenTransition("),
        "takas giriş animasyonunu başlatmalı"
    );
    let exit_body = js_function_body(APP_JS, "function paneExit(");
    assert!(
        exit_body.contains("_cachedReduceMotion"),
        "reduce-motion çıkış animasyonunu atlar"
    );
    assert!(
        exit_body.contains("setTimeout(resolve"),
        "yedek zamanlayıcı: gezinme asla kilitlenmez"
    );
    assert!(
        APP_JS.contains("switchView(initialHash, { immediate: true })"),
        "ilk yükleme çıkış beklemeden takas eder"
    );
    for signature in [
        "function updateNav(",
        "function swapToView(",
        "function switchView(",
        "function paneExit(",
    ] {
        let body = js_function_body(APP_JS, signature);
        for forbidden in ["invokeTauri", "runScanFlow", "startScan", "start_"] {
            assert!(
                !body.contains(forbidden),
                "{signature} {forbidden} çağırmamalı: gezinme tarama başlatmaz"
            );
        }
    }
    // Bütçe: 50 ms çıkış + 200 ms giriş = 250 ms (hedef <= 300 ms).
    let marker = "const PANE_EXIT_MS = ";
    let at = APP_JS.find(marker).expect("PANE_EXIT_MS tanımlı olmalı") + marker.len();
    let digits: String = APP_JS[at..]
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    let exit_ms: u32 = digits.parse().expect("PANE_EXIT_MS sayı olmalı");
    assert!(exit_ms <= 60, "çıkış süresi 60 ms'yi geçmemeli: {exit_ms}");
    assert!(
        INDEX_HTML.contains("animation: viewSlideInSettle 200ms"),
        "giriş animasyonu 200 ms"
    );
    // Hareketi azalt çift kilidi (işletim sistemi tercihi + body.reduce-motion) korunuyor.
    assert!(INDEX_HTML.contains("@media (prefers-reduced-motion: reduce) {"));
    assert!(INDEX_HTML.contains("body.reduce-motion *,"));
}

/// Faz 2: düğme durumları tek kural kümesidir (basma, klavye odağı, devre dışı,
/// çalışıyor); temizleme/taşıma düğmeleri tek durum makinesinden geçer.
#[test]
fn button_states_have_one_rule_set_and_one_state_machine() {
    for needle in [
        "(14) DÜĞME DURUMLARI",
        "--focus-ring",
        "summary, [role=\"tab\"], [tabindex]:not([tabindex=\"-1\"])):focus-visible {",
        "button:disabled {",
        "button[aria-busy=\"true\"] { cursor: progress; }",
        "transform: translate(2px, 2px);",
        "transform: scale(0.96);",
        "@media (prefers-reduced-motion: reduce) {\n      button:hover, button:active { transform: none !important; }",
        "body.reduce-motion button:hover, body.reduce-motion button:active { transform: none !important; }",
        "html.dark { --focus-ring: #FF8A8A; }",
        ":not([class*=\"hover:\"]):hover",
        "button[aria-busy=\"true\"]:disabled:not(.maccare-switch) { opacity: 1; cursor: progress; }",
        "html.dark button[class*=\"shadow-[\"]:active:not(:disabled):not([aria-busy=\"true\"]),\n    html.dark button:disabled { box-shadow: none !important; }",
        "button:disabled:hover { box-shadow: none; transform: none; }",
        "html.dark button:disabled:hover { box-shadow: none !important; }",
        "html [class*=\"focus:outline-none\"]:focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px; }",
        ":is(.flex-1, .w-full):active",
        "button:is([aria-busy=\"true\"], [data-state=\"success\"]):not(.hidden):has(> .maccare-btn-label) {",
        ".maccare-switch:focus-visible { outline: 3px solid var(--focus-ring); outline-offset: 2px; }",
    ] {
        assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
    }
    let block_start = INDEX_HTML
        .find("(14) DÜĞME DURUMLARI")
        .expect("(14) bloğu olmalı");
    let block_end = INDEX_HTML[block_start..]
        .find("</style>")
        .map_or(INDEX_HTML.len(), |offset| block_start + offset);
    assert!(
        !INDEX_HTML[block_start..block_end].contains("outline: none"),
        "düğme durum kuralları odak halkasını kapatmamalı"
    );
    for signature in [
        "function buttonCapture(",
        "function setButtonBusy(",
        "function buttonReset(",
    ] {
        assert!(APP_JS.contains(signature), "app.js {signature} tanımlamalı");
    }
    assert!(
        APP_JS.contains("paneExit,\n      setButtonBusy,\n      buttonReset,"),
        "MacCareMotion setButtonBusy ve buttonReset dışa açmalı"
    );
    // Elle yazılmış döndürücü ve geri yazma kalmadı: temizleme/taşıma akışları ile dört kısa eylem
    // (Çöp ölç/aç, Sistem İzleme yenile, Ayarlar kaydet) aynı durum makinesinden geçer.
    for leftover in [
        "cleanBtn.innerHTML = origHtml",
        "cleanBtn.innerHTML = originalHtml",
        "triggerButton.innerHTML = origBtnHtml",
        "const origHtml",
        "trashMeasureBtn.innerHTML",
        "trashOpenBtn.innerHTML",
        "triggerBtn.innerHTML",
        "saveBtn.innerHTML",
    ] {
        assert!(!APP_JS.contains(leftover), "app.js {leftover} içermemeli");
    }
    assert!(
        APP_JS.matches("MacCareMotion.setButtonBusy(").count() >= 20,
        "6 akış + 4 kısa eylem x (aç + kapat)"
    );
    for label in [
        "setButtonBusy(trashMeasureBtn, true, 'Ölçülüyor…')",
        "setButtonBusy(trashOpenBtn, true, 'Açılıyor…')",
        "setButtonBusy(triggerBtn, true, 'Güncelleniyor…')",
        "setButtonBusy(saveBtn, true, 'Kaydediliyor…')",
    ] {
        assert!(APP_JS.contains(label), "app.js {label} içermeli");
    }
    assert!(DISKMAP_JS.contains("ui().motion.setButtonBusy(button, true, ui().busyText(mode))"));
    assert!(DISKMAP_JS.contains("ui().motion.setButtonBusy(button, false)"));
    let trash = js_function_body(DISKMAP_JS, "async function trashSelected(");
    assert!(
        trash.contains("state.busy"),
        "çalışırken ikinci tıklama taşımayı yeniden başlatmaz"
    );
}

/// Faz 3: sonuç yanıtı tek durum makinesinden geçer; hata asla başarı göstermez,
/// süre sabitleri tek kaynakta, eski başarı animasyonu kaldırıldı.
#[test]
fn result_feedback_uses_the_button_state_machine() {
    for constant in [
        "const RESULT_HOLD_MS = 2400;",
        // Okuma süresi (WCAG 2.2.1): başarı bandı 8 sn ve üzerinde durunca durur, hata bandı kalır.
        "const BAND_SUCCESS_MS = 8000;",
        "const BAND_ERROR_MS = 0;",
        "const COUNT_UP_MS = 520;",
    ] {
        assert!(APP_JS.contains(constant), "app.js {constant} tanımlamalı");
    }
    let result = js_function_body(APP_JS, "function buttonResult(");
    // Başarıda düğme meşgul olmaktan çıkar, sayaç başlar ve genişlik son etiketle kilitlenir (sayaç boyunca oynamaz).
    for needle in [
        "button.removeAttribute('aria-busy')",
        "animateButtonMetrics(button, entry, metrics)",
        "getComputedStyle(button).width",
        "button.style.minWidth",
    ] {
        assert!(result.contains(needle), "buttonResult {needle} içermeli");
    }
    let count = js_function_body(APP_JS, "function animateButtonMetrics(");
    assert!(
        count.contains("Math.max(0, Math.min(1,"),
        "sayaç ilerlemesi eksiye düşmez (rAF zaman damgası start'tan önce olabilir)"
    );
    // Kart uçuşu: içteki düğmenin animasyonları kabarıp uçuşu kesmesin.
    let clean = js_function_body(APP_JS, "function motionClean(");
    assert!(clean.contains("event.target !== card"));
    assert!(
        clean.contains("}, flyMs + 60);"),
        "animationend gelmezse süre bazlı yedek"
    );
    // Hata asla başarı göstermez; başarıda ve hatada bant türü doğru (status/polite, alert/assertive).
    let show = js_function_body(APP_JS, "function showResultMotion(");
    assert!(show.contains("MacCareMotion.buttonResult(triggerButton, true, opts)"));
    assert!(show.contains("MacCareMotion.buttonResult(triggerButton, false)"));
    assert!(
        APP_JS.contains(
            "banner.setAttribute('aria-live', type === 'success' || type === 'info' ? 'polite' : 'assertive')"
        )
    );
    let failure = result.find("if (!ok) {").expect("hata dalı olmalı");
    let success = result
        .find("dataset.state = 'success'")
        .expect("başarı durumu olmalı");
    assert!(failure < success, "hata dalı başarıdan önce çıkmalı");
    assert!(
        result[failure..success].contains("buttonReset(button)"),
        "hata: düğme boşta durumuna döner, başarı gösterilmez"
    );
    assert!(result.contains("RESULT_HOLD_MS"));
    assert!(
        result.contains("_cachedReduceMotion"),
        "reduce-motion sayaç animasyonunu atlar"
    );
    let busy = js_function_body(APP_JS, "function setButtonBusy(");
    assert!(
        busy.contains("dataset.state !== 'success'"),
        "geç gelen busy=false başarıyı bozmamalı"
    );
    for needle in [
        "(15) SONUÇ YANITI",
        "button[data-state=\"success\"] {",
        "@keyframes btnFillSweep",
        ".maccare-btn-label {",
        "animation: btnLabelIn 150ms var(--ease-smooth) both; font-feature-settings: \"tnum\"; }",
        "background-image: linear-gradient(#7CF6EC, #7CF6EC);",
        "color: #141C29;\n      border-color: #2C3442;\n      animation: btnFillSweep 450ms var(--ease-smooth);",
        // Koyu temada `html.dark .text-on-surface` gibi !important metin renkleri mint dolguda okunmaz kılar
        "html.dark button[data-state=\"success\"] { border-color: #F2EDE3; color: #141C29 !important; }",
        "button[data-state=\"success\"].animate-finder-launch { animation: btnFillSweep 450ms var(--ease-smooth), finderOutwardRipple 480ms var(--ease-spring); }",
    ] {
        assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
    }
    for gone in [
        "btn-status-success",
        "buttonSuccessPop",
        "@keyframes popIn",
        "animate-pop-in",
    ] {
        assert!(!INDEX_HTML.contains(gone), "index.html {gone} içermemeli");
        assert!(!APP_JS.contains(gone), "app.js {gone} içermemeli");
    }
    // Satır içi bant kendi satırında açılır: genel `flex-wrap` kuralı yok (düğmeyi sıçratıyor, sütun kartları bozuyordu);
    // dört yatay tarama kartı sarmalı ve metin bloğu `flex-1 min-w-0` (düğmeyle aynı satırda kalır), bant `width: 100%` ile alta iner.
    assert!(!INDEX_HTML.contains("section:has(> .maccare-inline-alert)"));
    assert!(!INDEX_HTML.contains(".maccare-inline-alert { grid-column"));
    assert!(!INDEX_HTML.contains("flex-basis: 100%"));
    for label in [
        "Hızlı tarama",
        "Tarayıcı taraması",
        "Uygulama taraması",
        "Başlangıç taraması",
    ] {
        let start = INDEX_HTML
            .find(&format!("<section aria-label=\"{label}\""))
            .expect("tarama kartı olmalı");
        let tag_end = INDEX_HTML[start..].find('>').expect("açılış etiketi");
        assert!(
            INDEX_HTML[start..start + tag_end].contains("sm:flex-row flex-wrap items-center"),
            "{label} kartı sarmalı"
        );
    }
    assert_eq!(
        INDEX_HTML
            .matches("text-body-md text-on-surface flex-1 min-w-0\">")
            .count(),
        3,
        "metin bloğu düğmeyle aynı satırda kalır (Hızlı Temizlik, Tarayıcı, Başlangıç)"
    );
    assert!(INDEX_HTML.contains("<div class=\"flex items-center gap-3 flex-1 min-w-0\">"));
    // Sonuç yollarında süre sabitleri gömülü değil (tek kaynak: MacCareMotion tepesi).
    for signature in [
        "function showResultMotion(",
        "function buttonResult(",
        "function motionClean(",
    ] {
        let body = js_function_body(APP_JS, signature);
        for literal in [
            "2000", "2200", "2600", "3000", "3500", "4000", "4500", "5000", "6000",
        ] {
            assert!(
                !body.contains(literal),
                "{signature} {literal} ms sabitini gömmemeli"
            );
        }
    }
    // Bant erişilebilirliği: başarıda status, hatada alert (mevcut davranış, regresyon koruması).
    assert!(APP_JS.contains("'status' : 'alert'"));
}

/// Faz 3: temizleme akışları düğmeye "N öğe · X ✓" sayacı verir; showResultMotion
/// geriye uyumlu kalır (dördüncü parametre isteğe bağlı).
#[test]
fn clean_flows_report_item_and_byte_metrics() {
    assert!(APP_JS.contains("function showResultMotion(triggerButton, ok, message, opts = {})"));
    assert_eq!(
        APP_JS.matches("{ metrics: { items:").count(),
        9,
        "7 temizleme akışı (atıl proje dahil) + Çöp'ü boşalt + sistem konumu sayaç verir"
    );
    assert_eq!(
        APP_JS
            .matches("{ metrics: { items: moved, bytes: freed } }")
            .count(),
        7,
        "altı akış (atıl proje dahil) + sistem konumu taşınan öğe sayısını verir"
    );
    assert_eq!(
        APP_JS.matches("bytes: freed } }").count(),
        9,
        "sayaç bayt değeri serbest kalan alandır"
    );
    assert!(
        APP_JS.contains("{ metrics: { items: report.moved + extra.moved, bytes: freed } }"),
        "uygulama kaldırma: taşınan uygulama + kalıntı sayısı"
    );
    assert!(
        DISKMAP_JS.contains(
            "{ metrics: { items: report.movedCount || 0, bytes: report.freedBytes || 0 } }"
        )
    );
    let label = js_function_body(APP_JS, "function metricsLabel(");
    assert!(label.contains("toLocaleString('tr-TR')"));
    assert!(label.contains("öğe") && label.contains('✓'));
    // Ara etiketler son değerin birimini kullanır (MB → GB geçişi düğmeyi genişletiyordu); tek bağımsız değişkenli çağrılar değişmez.
    assert!(
        label.contains("formatBytes(Math.round(total * progress), total)"),
        "birim sayaç boyunca son değerinki"
    );
    assert!(
        include_str!("../ui/format-logic.js")
            .contains("function formatBytes(bytes, unitBytes = bytes)")
    );
}

/// Faz 4: Disk Haritası treemap'i erişilebilir bir SVG'dir (canvas yok): listbox + option
/// karoları, sprite ikonları, varlıklar, DOM'suz saf mantık modülü, doğru yükleme sırası.
#[test]
fn disk_map_treemap_is_an_accessible_svg() {
    let pane = pane_body(INDEX_HTML, "view-disk-haritasi");
    assert!(!pane.contains("<canvas"), "Disk Haritası canvas kullanmaz");
    assert!(!DISKMAP_JS.contains("getContext('2d')"));
    let tree = opening_tag(INDEX_HTML, "dmTreemap");
    assert!(tree.starts_with("<svg"), "treemap SVG olmalı: {tree}");
    for attr in [
        "role=\"listbox\"",
        "aria-multiselectable=\"true\"",
        "aria-label=",
    ] {
        assert!(tree.contains(attr), "treemap {attr} taşımalı: {tree}");
    }
    for needle in [
        "role=\"option\"",
        "aria-selected=",
        "tabindex=\"${focusable ? 0 : -1}\"",
        "function setRoving(",
        "performance.mark('dm-render-start')",
        "child.kind === 'folded' ? 'özet satırı'",
    ] {
        assert!(DISKMAP_JS.contains(needle), "diskmap.js {needle} içermeli");
    }
    for key in [
        "ArrowRight",
        "ArrowLeft",
        "ArrowUp",
        "ArrowDown",
        "Home",
        "End",
        "Enter",
    ] {
        assert!(DISKMAP_JS.contains(&format!("'{key}'")), "klavye: {key}");
    }
    for id in [
        "dir", "image", "video", "audio", "document", "archive", "code", "disk", "package",
        "other", "folded", "lock", "check",
    ] {
        assert!(
            INDEX_HTML.contains(&format!("<symbol id=\"dm-i-{id}\"")),
            "sprite dm-i-{id} eksik"
        );
    }
    for asset in [
        "assets/icons/disk_map.svg",
        "assets/illustrations/disk_map_empty.svg",
    ] {
        assert!(INDEX_HTML.contains(asset), "index.html {asset} kullanmalı");
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("ui")
            .join(asset);
        assert!(file.is_file(), "eksik varlık: {}", file.display());
    }
    let app = INDEX_HTML
        .find("<script src=\"app.js\">")
        .expect("app.js betiği");
    let logic = INDEX_HTML
        .find("<script src=\"diskmap-logic.js\">")
        .expect("diskmap-logic.js betiği");
    let disk = INDEX_HTML
        .find("<script src=\"diskmap.js\">")
        .expect("diskmap.js betiği");
    assert!(
        app < logic && logic < disk,
        "yükleme sırası: app.js, diskmap-logic.js, diskmap.js"
    );
    for forbidden in [
        "document.",
        "getElementById",
        "innerHTML",
        "addEventListener",
    ] {
        assert!(
            !DISKMAP_LOGIC_JS.contains(forbidden),
            "diskmap-logic.js DOM'a dokunmamalı: {forbidden}"
        );
    }
    assert!(
        DISKMAP_LOGIC_JS.contains("module.exports"),
        "Node testleri modülü yükler"
    );
    for needle in [
        ".dm-tile {",
        "#dmTreemap.enter .dm-tile",
        ".dm-tile:focus-visible .dm-tile-bg",
        "body.reduce-motion .dm-scan rect { animation: none !important; }",
    ] {
        assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
    }
}

/// Faz 4: yeni işaretlemenin kullandığı Tailwind sınıfları derlenmiş CSS'te bulunur
/// (statik derleme: ui/tw.config.js içindeki komutla yeniden derle).
#[test]
fn compiled_tailwind_covers_disk_map_markup() {
    for rule in [
        ".h-auto{height:auto}",
        ".h-6{height:1.5rem}",
        ".w-6{width:1.5rem}",
    ] {
        assert!(TAILWIND_CSS.contains(rule), "tailwind.css {rule} içermeli");
    }
}

/// Faz 5: seçim dokununca olur (tek tık seçer, çift tık klasöre girer); "tümünü seç",
/// "seçimi kaldır" ve Shift+tık aralığı var; dokunma hedefi en az 44 px.
#[test]
fn disk_map_selection_is_tap_to_select() {
    let pane = pane_body(INDEX_HTML, "view-disk-haritasi");
    let results = element_with_attr(pane, "data-scan-results");
    for id in [
        "dmListHeader",
        "dmSelectAll",
        "dmSelectAllLabel",
        "dmClearSelection",
        "dmListHint",
    ] {
        assert!(
            results.contains(&format!("id=\"{id}\"")),
            "{id} sonuç içinde"
        );
    }
    assert!(
        results.contains("Tümünü seç"),
        "başlıkta Tümünü seç etiketi olmalı"
    );
    for needle in [
        ".dm-row { min-height: 44px;",
        ".dm-row.is-selected {",
        "html.dark .dm-row.is-selected {",
    ] {
        assert!(INDEX_HTML.contains(needle), "index.html {needle} içermeli");
    }
    // Harita karosu ve liste satırı aynı işlevden geçer.
    assert!(DISKMAP_JS.contains("activateEntry(childEntries(), index, 'tile', event)"));
    assert!(
        DISKMAP_JS
            .contains("activateEntry(currentChildren(), Number(row.dataset.row), 'row', event)")
    );
    let activate = js_function_body(DISKMAP_JS, "function activateEntry(");
    assert!(
        activate.contains("event.detail >= 2"),
        "çift tık klasöre girer"
    );
    assert!(
        activate.contains("tapUndo"),
        "çift tığın ilk seçimi geri alınır"
    );
    assert!(activate.contains("rangeSelect("), "Shift+tık aralık seçer");
    // Klavye kısayolları yazı alanlarını ve onay penceresini bozmaz.
    for needle in [
        "const isEditable",
        "yalnız yüklü ${selectableEntries.length} öğe seçilir",
        "$('confirmModal')",
        "event.key.toLowerCase() === 'a'",
        "paneVisible()",
    ] {
        assert!(DISKMAP_JS.contains(needle), "diskmap.js {needle} içermeli");
    }
}

/// Faz 5 güvenlik: seçim işlevleri yalnız seçimi değiştirir; taşıma tek yoldan ve ayrı
/// onaydan sonra çalışır; korunan/folded öğeler tek karar noktasında elenir.
#[test]
fn disk_map_selection_never_skips_confirmation() {
    for signature in [
        "function activateEntry(",
        "function toggleEntry(",
        "function applySelection(",
        "function selectAllVisible(",
        "function deselectVisible(",
        "function clearSelection(",
    ] {
        let body = js_function_body(DISKMAP_JS, signature);
        for forbidden in ["invokeTauri", "trashSelected(", "showConfirmModal("] {
            assert!(
                !body.contains(forbidden),
                "{signature} {forbidden} çağırmamalı"
            );
        }
    }
    assert_eq!(DISKMAP_JS.matches("'trash_disk_map_items'").count(), 1);
    let trash = js_function_body(DISKMAP_JS, "async function trashSelected(");
    let confirm = trash
        .find("showConfirmModal(")
        .expect("onay penceresi olmalı");
    let invoke = trash
        .find("'trash_disk_map_items'")
        .expect("taşıma çağrısı olmalı");
    assert!(confirm < invoke, "onay, taşıma çağrısından önce gelmeli");
    assert!(trash.contains("BULK_WARN_COUNT"), "çok sayıda öğe uyarısı");
    assert!(DISKMAP_JS.contains("const READONLY_MESSAGE"));
    assert!(
        DISKMAP_JS.contains("const FOLDED_MESSAGE"),
        "özet satırı (… diğer N öğe) için ayrı mesaj olmalı"
    );
    assert!(
        DISKMAP_LOGIC_JS.contains("!node.protected && node.kind !== 'folded'"),
        "korunan/folded öğeler tek karar noktasında elenir"
    );
}

/// Faz 6: "satıra dokununca seç" ortak yardımcısı iç kontrolleri çift saymaz, devre dışı
/// kutuyu seçmez, Enter ile de çalışır; seçim yardımcıları onay/tarama çağırmaz.
#[test]
fn row_select_helper_is_safe_and_keyboard_accessible() {
    let row = js_function_body(APP_JS, "function bindRowSelect(");
    assert!(
        row.contains("closest('input, button, a, label, summary, details, select, textarea')"),
        "iç kontrol/düğme/bağlantı tıklaması yerel davranışa bırakılmalı"
    );
    assert!(row.contains("!box.disabled"), "devre dışı kutu seçilmemeli");
    assert!(
        row.contains("event.key !== 'Enter'"),
        "Enter ile çevrilmeli"
    );
    let all = js_function_body(APP_JS, "function bindSelectAll(");
    assert!(all.contains("new Event('change', { bubbles: true })"));
    for signature in [
        "function bindRowSelect(",
        "function bindSelectAll(",
        "function qcSelectableBoxes(",
        "function overviewSelectableBoxes(",
        "function browserSelectableBoxes(",
        "function dupIncludeAll(",
        "function photosToggleVisible(",
    ] {
        let body = js_function_body(APP_JS, signature);
        for forbidden in ["invokeTauri", "showConfirmModal(", "runScanFlow("] {
            assert!(
                !body.contains(forbidden),
                "{signature} {forbidden} çağırmamalı"
            );
        }
    }
    for id in [
        "id=\"qcSelectAllBtn\"",
        "id=\"overviewSelectAllBtn\"",
        "id=\"browserSelectAllBtn\"",
        "id=\"dupSelectAllBtn\"",
    ] {
        assert!(INDEX_HTML.contains(id), "index.html {id} içermeli");
    }
    assert!(APP_JS.contains("id=\"photosSelectAllBtn\""));
    assert!(APP_JS.contains("`${all ? 'Seçimi kaldır' : 'Tümünü seç'} (${count})`"));
}

/// Faz 6 Hızlı Temizlik / Genel Bakış: boş, devre dışı ve kişisel kategoriler toplu seçilmez.
#[test]
fn select_all_quick_clean_and_overview_pick_only_safe_boxes() {
    let qc = js_function_body(APP_JS, "function qcSelectableBoxes(");
    assert!(qc.contains("qcLiveCards()"), "yalnız dolu, görünür kartlar");
    assert!(qc.contains("!box.disabled"));
    let ov = js_function_body(APP_JS, "function overviewSelectableBoxes(");
    assert!(
        ov.contains("!PERSONAL_CATEGORIES.includes("),
        "kişisel kategoriler dışarıda"
    );
    assert!(ov.contains("!box.disabled"));
}

/// Faz 6 Tarayıcı: yalnız önbellek ve geçmiş; çerez kutusu ve kilitli/boş satırlar asla.
#[test]
fn select_all_browser_never_touches_cookies() {
    let body = js_function_body(APP_JS, "function browserSelectableBoxes(");
    assert!(body.contains("['Cache', 'History'].includes("));
    assert!(
        !body.contains("Cookies"),
        "çerez kutusu toplu seçime girmemeli"
    );
    assert!(
        body.contains("dataset.locked !== '1'"),
        "kilitli (açık tarayıcı) satır seçilmez"
    );
    assert!(body.contains("!cb.disabled"));
}

/// Faz 6 Çift Dosyalar: tüm gruplar dahil edilir, "saklanacak" kopya hep dışarıda kalır.
#[test]
fn select_all_duplicates_keeps_the_kept_copy_out() {
    let body = js_function_body(APP_JS, "function dupIncludeAll(");
    assert!(body.contains("g.included = true"));
    assert!(!body.contains(".keep ="), "saklanacak kopya değişmemeli");
    assert!(
        body.contains("i !== g.keep"),
        "saklanacak kopya silinecekler kümesine girmez"
    );
}

/// Faz 6 Fotoğraflar: yalnız görünen (filtreye uyan) adaylar; Başlangıç'ta seçim yok.
#[test]
fn select_all_photos_visible_only_and_startup_has_no_selection() {
    let body = js_function_body(APP_JS, "function photosToggleVisible(");
    assert!(body.contains("photosVisibleIndexes"));
    assert!(body.contains("photoSelection"));
    let startup = js_function_body(APP_JS, "function initStartupControls(");
    for needle in ["bindRowSelect(", "bindSelectAll(", "SelectAll"] {
        assert!(
            !startup.contains(needle),
            "Başlangıç salt okunur: {needle} olmamalı"
        );
    }
    assert!(!INDEX_HTML.contains("startupSelectAll"));
}

/// Güvenlik modeli: biçim menüsü onay penceresindedir, ilk seçenek Ayarlar'daki
/// varsayılandır; kalıcı biçimde pencere kırmızıya döner ve "geri alınamaz" der.
#[test]
fn disposal_menu_lives_in_confirm_modal_with_default_first() {
    for id in [
        "id=\"modalDisposal\"",
        "id=\"modalDisposalRow\" hidden",
        "id=\"modalIrreversible\" hidden",
        "id=\"modalSecureNote\" hidden",
        "id=\"appLeftoverDisposal\"",
        "id=\"appLeftoverIrreversible\" hidden",
    ] {
        assert!(INDEX_HTML.contains(id), "index.html {id} içermeli");
    }
    assert!(INDEX_HTML.contains("Bu işlem geri alınamaz."));
    let fill = js_function_body(APP_JS, "function fillDisposalSelect(");
    assert!(
        fill.contains("[defaultDisposal, ..."),
        "ilk seçenek varsayılan olmalı"
    );
    assert!(fill.contains("allowTrash || mode !== 'Trash'"));
    for label in [
        "'Çöp Sepeti\\'ne taşı'",
        "'Kalıcı sil'",
        "'Üzerine yazarak sil'",
    ] {
        assert!(APP_JS.contains(label), "app.js {label} içermeli");
    }
    let modal = js_function_body(APP_JS, "function showConfirmModal(");
    for needle in [
        "confirmBtn.classList.toggle('bg-error', danger)",
        "card?.classList.toggle('border-error', danger)",
        "irreversibleEl.hidden = !danger",
        "secureNoteEl.hidden = mode !== 'SecureDelete'",
    ] {
        assert!(modal.contains(needle), "showConfirmModal {needle} içermeli");
    }
    // Trash biçiminde pencere eski görünümünde kalır: kırmızı yalnız kalıcı biçimde.
    assert!(modal.contains("const danger = mode !== 'Trash'"));
}

/// Kalıcı biçimde klasör silmesi taramadan sonra eklenenleri de götürür; iki
/// onay penceresi bunu "geri alınamaz" bandında söyler.
#[test]
fn irreversible_band_warns_about_files_added_after_the_scan() {
    for id in ["modalIrreversible", "appLeftoverIrreversible"] {
        let band = opening_tag(INDEX_HTML, id);
        let start = INDEX_HTML.find(band).unwrap();
        let text = &INDEX_HTML[start..start + INDEX_HTML[start..].find("</p>").unwrap()];
        assert!(text.contains("geri alınamaz"), "{id} geri alınamaz demeli");
        assert!(
            text.contains("taramadan sonra klasöre eklenen dosyalar da silinir"),
            "{id} klasör uyarısı içermeli"
        );
    }
}

/// Görev 11 web önizlemesi: `bg-error` koyu temada da koyu kırmızı kalır; `text-on-primary`
/// iki temada da beyaz (`#ffffff`) kalır ve koyu temada ezilmez.
#[test]
fn red_band_and_buttons_stay_readable_in_dark_mode() {
    let config = include_str!("../ui/tw.config.js");
    assert!(config.contains("\"on-primary\": \"#ffffff\""));
    assert!(
        !dark_block().contains("html.dark .text-on-primary"),
        "koyu tema text-on-primary'yi koyulaştırmamalı"
    );
}

/// Görev 11 (800×600): güvenli silme notu + öğe listesiyle onay penceresi ekrandan
/// taşıyordu (başlık ve onay düğmesi kırpılıyordu); kart ekrana sığar ve kendi kayar.
#[test]
fn confirm_modals_scroll_instead_of_overflowing_the_window() {
    assert!(
        INDEX_HTML.contains("#modalCard, #appLeftoverCard { max-height: 100%; overflow-y: auto; }")
    );
}

/// Belge incelemesi Minör 11: izin penceresi açıkken ⌘A WebView'in "tümünü seç"ini
/// çalıştırıp arka plandaki metni seçmesin (pencerede odaklı metin alanı yoksa).
#[test]
fn permission_modal_blocks_select_all_behind_it() {
    assert!(APP_JS.contains(
        "if ((event.metaKey || event.ctrlKey) && event.key.toLowerCase() === 'a' && !event.target.matches?.('input, textarea')) event.preventDefault();"
    ));
}

/// Görev 11: Vazgeç/Esc sonrası klavye odağı pencereyi açan düğmeye döner (gövdeye düşmez).
#[test]
fn confirm_modal_returns_focus_to_its_trigger() {
    assert!(APP_JS.contains("modalReturnFocus = document.activeElement;"));
    assert!(APP_JS.contains("modalReturnFocus?.focus?.();"));
}

/// Görev 11: sistem konumu temizliğinden sonra satır boyutu bayat kalıyordu (0 öğe · 640 MB).
#[test]
fn system_root_row_size_drops_by_the_freed_bytes() {
    assert!(APP_JS.contains("row.bytes = Math.max(0, (row.bytes ?? 0) - freed);"));
}

#[test]
fn secure_delete_note_is_honest_about_ssd_and_apfs() {
    let note = APP_JS
        .lines()
        .find(|line| line.contains("const SECURE_DELETE_NOTE"))
        .expect("SECURE_DELETE_NOTE tanımlı olmalı");
    for needle in [
        "SSD",
        "APFS",
        "garanti edilmez",
        "FileVault",
        // Jargonsuz kısa not (P14-E10): üzerine yazılamayan dosya, öğeye hiç dokunulmaması, nedenin sonuçta yazılması.
        "üzerine yazarak",
        "sıkıştırılmış ya da başka bağlantısı olan",
        "içeren öğeye hiç dokunulmaz",
        "nedeni sonuçta yazılır",
    ] {
        assert!(
            note.contains(needle),
            "güvenli silme notu {needle} içermeli"
        );
    }
    assert!(
        !note.contains("atlanır"),
        "eraser ön taramada tüm öğeyi reddeder"
    );
}

/// İnceleme K1: yıkıcı pencereler açılışta Vazgeç'e odaklanır (tek Enter silmez);
/// Minör 6: iki pencere de aynı Tab tuzağını kullanır.
#[test]
fn destructive_dialogs_focus_cancel_and_trap_tab() {
    for signature in ["function showConfirmModal(", "function showLeftoverModal("] {
        let body = js_function_body(APP_JS, signature);
        assert!(
            body.contains("cancelBtn.focus()"),
            "{signature} açılışta Vazgeç'e odaklanmalı"
        );
        assert!(
            !body.contains("confirmBtn.focus()"),
            "{signature} onay düğmesine odaklanmamalı"
        );
    }
    assert!(APP_JS.contains("function trapFocus(modal, event)"));
    assert!(js_function_body(APP_JS, "function initConfirmModal(").contains("trapFocus(modal, e)"));
    assert!(
        js_function_body(APP_JS, "function showLeftoverModal(").contains("trapFocus(modal, event)")
    );
}

/// İnceleme Ö1/Ö2/Ö4: metinler biçimden bağımsızdır; biçime özel kuyruk
/// `MODE_TAIL`, kısmi sonuçlar `failText(mode)` ile kurulur.
#[test]
fn texts_are_mode_neutral_with_mode_specific_tails() {
    let tail = APP_JS
        .lines()
        .find(|line| line.contains("const MODE_TAIL"))
        .expect("MODE_TAIL tanımlı olmalı");
    assert!(tail.contains(
        "Trash: 'Öğeler Çöp Sepeti\\'nde durur, oradan elle geri taşıyabilirsiniz; alan Çöp Sepeti boşaltılınca açılır.'"
    ));
    assert!(tail.contains("Delete: ''") && tail.contains("SecureDelete: ''"));
    let modal = js_function_body(APP_JS, "function showConfirmModal(");
    assert!(modal.contains("MODE_TAIL[mode]"));
    assert!(
        !modal.contains("gitmeden silinecek"),
        "akış açıklaması kalıcı biçimde değiştirilmez"
    );
    for source in [APP_JS, DISKMAP_JS] {
        for line in source
            .lines()
            .filter(|line| line.trim_start().starts_with("description:"))
        {
            for forbidden in [
                "taşınacak",
                "Kalıcı olarak silinmez",
                "kalıcı silme yap",
                "Kalıcı silme yap",
            ] {
                assert!(
                    !line.contains(forbidden),
                    "açıklama biçimden bağımsız olmalı: {line}"
                );
            }
        }
    }
    assert!(
        APP_JS.contains("\"Saklanacak\" dosyaya dokunulmaz"),
        "güvenceler kalır"
    );
    let fail = APP_JS
        .lines()
        .find(|line| line.contains("const DISPOSAL_FAIL"))
        .expect("DISPOSAL_FAIL tanımlı olmalı");
    for text in [
        "'taşınamadı'",
        "'silinemedi'",
        "'üzerine yazılarak silinemedi'",
    ] {
        assert!(fail.contains(text), "DISPOSAL_FAIL {text} içermeli");
    }
    for forbidden in [
        "öğe taşınamadı",
        "dosya taşınamadı",
        "fotoğraf taşınamadı",
        "kalıntı taşınamadı",
        "kalıntılar taşınamadı",
        "Hiçbir öğe Çöp Sepeti",
        "Hiçbir kopya Çöp Sepeti",
        "Hiçbir fotoğraf Çöp Sepeti",
    ] {
        assert!(
            !APP_JS.contains(forbidden),
            "app.js kısmi metni biçime bağlı olmalı: {forbidden}"
        );
        assert!(!DISKMAP_JS.contains(forbidden), "diskmap.js: {forbidden}");
    }
    assert!(DISKMAP_JS.contains("ui().failText(mode)"));
    assert!(
        APP_JS.contains("failText,"),
        "MacCareUI köprüsü failText verir"
    );
    // Ana düğmeler ve altlıklar biçimden bağımsız.
    for id in [
        "cleanBtn",
        "qcCleanBtn",
        "dmTrashBtn",
        "browserCleanBtn",
        "dupCleanBtn",
        "photosCleanBtn",
    ] {
        let tag = opening_tag(INDEX_HTML, id);
        assert!(
            tag.contains("onaydan sonra temizler; biçim onay penceresinde seçilir"),
            "{id} aria-label biçimden bağımsız olmalı"
        );
    }
    for forbidden in [
        "Seçilenleri Çöp Sepeti'ne Taşı",
        "Seçili Kopyaları Çöp Sepeti'ne Taşı",
        "İşaretliyse Çöp Sepeti'ne Taşınır",
        "<span>Çöpe Taşı</span>",
        "Kalıcı silme yok",
        "Kalıcı silme yapılmaz",
        "kalıcı silinmeden",
    ] {
        assert!(!INDEX_HTML.contains(forbidden), "index.html: {forbidden}");
    }
    // Üç kart rozeti üç ayrı, doğru anlam taşır (P14-E5): "işaretliyse temizlenir" totolojisi yok.
    for badge in [
        "Kendiliğinden yeniden oluşur",
        "Eski tanılama kayıtları",
        "Derlemede yeniden oluşur",
    ] {
        assert!(INDEX_HTML.contains(badge), "rozet: {badge}");
    }
    assert!(INDEX_HTML.matches(">Seçilenleri Temizle<").count() >= 4);
}

/// İnceleme minörleri: Çöp'ü boşalt bandı, kaldırma penceresinin kalıcı görünümü,
/// kısmi boşaltmada boyut, sistem listesi canlı bölge değil.
#[test]
fn review_minor_fixes_hold() {
    assert!(
        APP_JS
            .contains("irreversibleText: 'Bu işlem geri alınamaz. Öğeler kalıcı olarak silinir.'")
    );
    assert!(js_function_body(APP_JS, "function showConfirmModal(").contains("irreversibleText"));
    require_id(INDEX_HTML, "appLeftoverCard");
    let leftover = js_function_body(APP_JS, "function showLeftoverModal(");
    assert!(leftover.contains("card?.classList.toggle('border-error', danger)"));
    assert!(leftover.contains("'Kalıcı Olarak Kaldır'"));
    assert!(APP_JS.contains("if (trashDisplay) trashDisplay.textContent = '—';"));
    assert!(APP_JS.contains("if (trashDisplay) trashDisplay.textContent = formatBytes(0);"));
    assert!(!opening_tag(INDEX_HTML, "systemRootsList").contains("aria-live"));
}

/// Her temizlik akışı onay penceresinden seçilen biçimi komuta iletir.
#[test]
fn every_clean_flow_sends_the_chosen_mode() {
    assert!(
        APP_JS.matches("disposal: true").count() >= 7,
        "Genel Bakış, Hızlı Temizlik, Tarayıcı, Çift, Fotoğraf, Çöp'ü boşalt, sistem konumu"
    );
    assert!(DISKMAP_JS.contains("disposal: true"));
    for call in [
        // Çöp'e taşıma FDA istemez: bu akışlar izin penceresinden geçmez (K9 kapısı yalnız 3 komut).
        "invokeTauriDetailed('perform_quick_clean', { categories, mode, stateId: overviewScanStateId })",
        "invokeTauriDetailed('perform_quick_clean', { categories: selected, mode, stateId: qcScanStateId })",
        "invokeTauriDetailed('clean_browser', { selection, mode })",
        "invokeTauriDetailed('clean_duplicates', { stateId, groups: selection, mode })",
        "invokeTauriDetailed('uninstall_apps', { selection: [app.path], mode })",
        "invokeWithPermission('clean_system_root', { root: row.root, items: row.items, mode })",
        "invokeTauriDetailed('clean_photos'",
        "invokeTauriDetailed('clean_app_leftovers'",
    ] {
        assert!(APP_JS.contains(call), "app.js {call} içermeli");
    }
    assert!(DISKMAP_JS.contains("ui().invokeTauriDetailed('trash_disk_map_items'"));
    // Karakter sınırında kesilir: Türkçe çok baytlı harfte bayt dilimi panikler.
    let after = |needle: &str| -> String {
        APP_JS[APP_JS
            .find(needle)
            .unwrap_or_else(|| panic!("{needle} yok"))..]
            .chars()
            .take(200)
            .collect()
    };
    assert!(
        after("('clean_photos'").contains("mode"),
        "fotoğraf temizliği biçimi iletmeli"
    );
    assert!(
        after("('clean_app_leftovers'").contains("mode,"),
        "kalıntı temizliği biçimi iletmeli"
    );
    assert!(
        after("('clean_dev_projects'").contains("mode"),
        "atıl proje temizliği biçimi iletmeli"
    );
    assert!(DISKMAP_JS.contains("entries.map((entry) => entry.segments), mode }"));
}

#[test]
fn trash_card_offers_empty_and_system_roots_mark_admin_rows() {
    assert!(INDEX_HTML.contains("id=\"trashEmptyBtn\""));
    assert!(!INDEX_HTML.contains("MacCare kalıcı silme yapmaz"));
    assert!(
        APP_JS.contains("invokeWithPermission('empty_trash', { secure: mode === 'SecureDelete' })")
    );
    assert!(INDEX_HTML.contains("id=\"systemRootsScanBtn\""));
    assert!(INDEX_HTML.contains("id=\"systemRootsList\""));
    assert!(APP_JS.contains("invokeTauriDetailed('scan_system_roots')"));
    assert!(APP_JS.contains("Yönetici izni gerekli"));
    // Görev 8 sözleşmesi: öğe `rel`'i, tüm öğeler onayda, atlanan/kesilen sayıları.
    for needle in [
        "row.items.map((item) => item.rel)",
        "row.unlistedFolders",
        "row.truncatedCount",
        "report.skippedCount",
        "report.attempted",
        "setSystemBusy(true)",
        "setSystemBusy(false)",
        "kısmen silinmiş kalabilir",
        "Uzun süren işlemde parola yeniden istenebilir",
    ] {
        assert!(APP_JS.contains(needle), "app.js {needle} içermeli");
    }
    // Sistem konumu bloğunun tamamında öğe adı yalnız `rel`: `.name` hiç geçmez.
    let block_start = APP_JS.find("let systemRoots = [];").expect("sistem bloğu");
    let block_end = block_start
        + APP_JS[block_start..]
            .find("QC_CARDS.forEach")
            .expect("sistem bloğu sonu");
    let block = &APP_JS[block_start..block_end];
    assert!(!block.contains(".name"), "sistem öğesi adı `rel`'dir");
    assert!(block.contains("item.rel"));
    assert!(
        APP_JS.matches("allowTrash: false").count() >= 2,
        "Çöp'ü boşaltma ve sistem konumunda Çöp Sepeti seçeneği olmaz"
    );
    // Sistem konumu ölçümü açılışta değil, yalnız düğmeyle.
    // Ölçüm tek yardımcıdadır; o yardımcı ve izin sonrası yeniden ölçüm yalnız tıklama
    // işleyicilerinden (ölç düğmesi, satırdaki İzin ver) çağrılır.
    let quick = js_function_body(APP_JS, "function initQuickCleanControls(");
    assert_eq!(quick.matches("'scan_system_roots'").count(), 1);
    let click = quick
        .find("systemScanBtn?.addEventListener('click'")
        .expect("ölç düğmesi işleyicisi");
    let grant = quick
        .find("const grantAndRemeasure")
        .expect("izin sonrası ölçüm");
    for (offset, _) in quick.match_indices("await measureSystemRoots()") {
        assert!(offset > grant, "ölçüm yalnız işleyicilerden çağrılır");
    }
    for (offset, _) in quick.match_indices("await grantAndRemeasure()") {
        assert!(offset > click, "izin sonrası ölçüm yalnız tıklamayla");
    }
}

/// Ayarlar varsayılan biçimi kaydeder; yönetici izni yalnız düğmeyle sorgulanır.
#[test]
fn settings_store_default_disposal_and_show_helper_status() {
    for id in [
        "id=\"prefDefaultDisposal\"",
        "id=\"helperStatusText\"",
        "id=\"helperRefreshBtn\"",
        "id=\"helperRegisterBtn\"",
        "id=\"helperUnregisterBtn\"",
        "id=\"helperApproveBtn\" hidden",
    ] {
        assert!(INDEX_HTML.contains(id), "index.html {id} içermeli");
    }
    assert!(INDEX_HTML.contains(">İzni kaldır<"));
    assert!(APP_JS.contains("defaultDisposal: document.getElementById('prefDefaultDisposal')"));
    for text in [
        "Yönetici izni: verildi",
        "Yönetici izni: verilmedi",
        "Sistem Ayarları\\'nda onay bekliyor",
    ] {
        assert!(APP_JS.contains(text), "app.js {text} içermeli");
    }
    let render = js_function_body(APP_JS, "function renderHelperStatus(");
    assert!(
        render.contains("approveBtn.hidden = status.registration !== 'requiresApproval'"),
        "onay bekliyorsa Sistem Ayarları düğmesi görünür"
    );
    assert!(
        render.contains("status.issue"),
        "kural/sürüm sorunu gösterilir"
    );
    let init = js_function_body(APP_JS, "function initHelperControls(");
    assert!(
        init.contains("addEventListener('click'"),
        "durum yalnız tıklamayla sorgulanır"
    );
    // K9: "İzin ver" ve "Sistem Ayarları'nı aç" aynı izin penceresini açar.
    assert!(init.contains("requestPermission('helper')"));
    assert!(
        !init.contains("'register_helper'"),
        "kayıt yalnız izin penceresinden"
    );
    for command in [
        "helper_status",
        "register_helper",
        "unregister_helper",
        "scan_system_roots",
        "clean_system_root",
        "empty_trash",
    ] {
        assert!(
            registered_commands().contains(command),
            "{command} kayıtlı olmalı"
        );
    }
}

/// Disk Haritası: korunan ağacın üst klasörü de her biçimde reddedilir; bant
/// ve rozet "taşınamaz" değil "hiçbir biçimde silinmez" der.
#[test]
fn disk_map_protected_band_covers_every_disposal_mode() {
    let message = DISKMAP_JS
        .lines()
        .find(|line| line.contains("const PROTECTED_MESSAGE"))
        .expect("PROTECTED_MESSAGE tanımlı olmalı");
    assert!(message.contains("korunan bir klasörü içerir"));
    assert!(message.contains("hiçbir biçimde silinmez"));
    assert!(
        DISKMAP_JS
            .contains("notify(entry.node.kind === 'folded' ? FOLDED_MESSAGE : PROTECTED_MESSAGE)")
    );
    assert!(
        !DISKMAP_JS.contains("taşınamaz"),
        "korunan konum yalnız taşımayla sınırlı değil"
    );
}

/// Önizleme taslağı yeni komutları taklit eder ve biçimi kaydeder.
#[test]
fn preview_stub_mimics_security_model_commands() {
    const STUB: &str = include_str!("../tools/ui-preview-stub.js");
    for command in [
        "helper_status",
        "register_helper",
        "unregister_helper",
        "scan_system_roots",
        "clean_system_root",
        "empty_trash",
        "open_system_settings",
        "get_preferences",
        "save_preferences",
        "check_full_disk_access",
        "get_trash_size",
        "setFullDiskAccess",
        "autoGrantMs",
        "repair_helper",
        "needsRepair",
        "cancel_scan",
        "scan_progress",
    ] {
        assert!(STUB.contains(command), "taslak {command} taklit etmeli");
    }
    assert!(
        STUB.contains("calls.push({ command, args })"),
        "biçim parametreleri kaydedilir"
    );
}

/// Uygulama değiştirildikten sonra bayat kalan SMAppService kaydı: durum
/// "verildi" demez, onarım yalnız izin penceresindeki "İzin ver" ile çalışır.
#[test]
fn stale_helper_registration_is_repaired_only_from_the_permission_dialog() {
    let kinds = &APP_JS[APP_JS
        .find("const PERMISSION_KINDS")
        .expect("PERMISSION_KINDS")..];
    let kinds = &kinds[..kinds.find("\n  };").expect("PERMISSION_KINDS sonu")];
    assert!(kinds.contains("before.data?.needsRepair ? 'repair_helper' : 'register_helper'"));
    assert!(kinds.contains("kayıt yenilenir"), "ipucu onarımı anlatır");
    assert_eq!(
        APP_JS.matches("repair_helper").count(),
        1,
        "onarım tek yerde: izin penceresinin açma eylemi (açılışta/taramada yok)"
    );
    let render = js_function_body(APP_JS, "function renderHelperStatus(");
    assert!(
        render.contains("status.registration === 'enabled' && !status.reachable"),
        "ulaşılamayan yardımcı için 'verildi' yazılmaz"
    );
    assert!(APP_JS.contains("Yönetici izni: kayıtlı ama yardımcı çalışmıyor"));
    assert!(registered_commands().contains("repair_helper"));
}

#[test]
fn deep_scan_large_file_label_follows_the_saved_threshold() {
    assert!(
        INDEX_HTML.contains(r#"id="deepLargeThresholdMb""#),
        "Derin Analiz kutusu eşiği gösteren bir öğe taşır"
    );
    assert!(
        !APP_JS.contains("hint: '500 MB üstü"),
        "kategori ipucu eşiği sabit yazmaz"
    );
    let setter = js_function_body(APP_JS, "function setLargeFileThreshold(");
    assert!(setter.contains("deepLargeThresholdMb"));
    assert!(setter.contains("CATEGORY_INFO.LargeFiles.hint"));
    let startup = js_function_body(APP_JS, "async function loadInitialPreferences(");
    assert!(
        startup.contains("setLargeFileThreshold("),
        "açılışta kayıtlı eşik okunur"
    );
    assert!(
        APP_JS.matches("setLargeFileThreshold(").count() >= 3,
        "tanım + açılış + Ayarlar kaydı"
    );
}

#[test]
fn statistics_task_count_is_labelled_as_operations() {
    assert!(
        !APP_JS.contains(r#"text-on-surface-variant">Oturum</span>"#),
        "sayı temizlik işlemidir, oturum değil"
    );
    assert!(!INDEX_HTML.contains(r#"text-on-surface-variant">Oturum</span>"#));
}

/// P12-E5/P13-E2: tarama ilerlemesi zamanlayıcıyla uydurulmaz. Sahte aşama metni ve 1,2 sn yapay
/// alt süre yoktur; panel geçen süreyi ve arka ucun gerçek sayacını gösterir.
#[test]
fn scan_flow_has_no_fake_stages_and_no_artificial_floor() {
    for banned in [
        "SCAN_STAGES",
        "SCAN_MIN_MS",
        "Sonuçlar derleniyor",
        "Dosyalar inceleniyor",
    ] {
        assert!(!APP_JS.contains(banned), "app.js {banned} içermemeli");
        assert!(
            !INDEX_HTML.contains(banned),
            "index.html {banned} içermemeli"
        );
    }
    let flow = js_function_body(APP_JS, "async function runScanFlow");
    assert!(
        !flow.contains("waitMs("),
        "başarısız tarama bile bekletilmemeli: {flow}"
    );
    assert!(
        !flow.contains("Promise.all"),
        "taramayı süre tabanına bağlayan Promise.all yok"
    );
}

/// Yedi ilerleme panelinin hepsi geçen süreyi yazar (ekran okuyucuya her yarım saniyede
/// okunmaz: `aria-live="off"`); iptal düğmesi yalnız gerçekten iptal edilebilen beş taramada var.
#[test]
fn scan_panels_show_elapsed_time_and_cancellable_ones_have_a_cancel_button() {
    let progress_of = |pane_id: &str| -> String {
        let pane = pane_body(INDEX_HTML, pane_id);
        let start = pane.find("data-scan-progress").expect("ilerleme paneli");
        let end = pane[start..]
            .find("data-scan-results")
            .expect("sonuç alanı")
            + start;
        pane[start..end].to_owned()
    };
    for (pane, cancellable) in [
        ("view-genel-bakis", true),
        ("view-hizli-temizlik", true),
        ("view-tarayici-temizligi", true),
        ("view-cift-dosyalar", true),
        ("view-fotograflar", true),
        ("view-uygulamalar", true),
        ("view-baslangic", false),
    ] {
        let progress = progress_of(pane);
        let detail = progress
            .find("data-scan-detail")
            .unwrap_or_else(|| panic!("{pane}: data-scan-detail yok"));
        let tag_end = progress[detail..].find('>').unwrap() + detail;
        assert!(
            progress[detail..tag_end].contains("aria-live=\"off\""),
            "{pane}: süre satırı aria-live=off olmalı"
        );
        assert_eq!(
            progress.contains("data-scan-cancel"),
            cancellable,
            "{pane}: iptal düğmesi {cancellable} olmalı"
        );
    }
    assert!(
        progress_of("view-disk-haritasi").contains("dmCancelBtn"),
        "Disk Haritası kendi iptal düğmesini korur"
    );
}

/// `runScanFlow`: geçen süre + `scan_progress` yoklaması, `cancel_scan`, tek seferde tek tarama,
/// iptalin hata gibi gösterilmemesi.
#[test]
fn run_scan_flow_polls_real_progress_cancels_and_allows_one_scan() {
    let scan_logic = INDEX_HTML.find(r#"src="scan-logic.js""#);
    let app = INDEX_HTML.find(r#"src="app.js""#);
    assert!(
        scan_logic.is_some() && scan_logic < app,
        "scan-logic.js app.js'den önce yüklenir"
    );
    let flow = js_function_body(APP_JS, "async function runScanFlow");
    for needed in [
        "scan_progress",
        "cancel_scan",
        "scanSlot.tryStart(",
        "scanSlot.finish(",
        "progressText(",
        "clearInterval(",
    ] {
        assert!(flow.contains(needed), "runScanFlow {needed} içermeli");
    }
    assert!(
        flow.contains("busyMessage("),
        "ikinci tarama açıklayıcı iletiyle reddedilir"
    );
    let parts = js_function_body(APP_JS, "function scanParts(");
    for selector in ["data-scan-detail", "data-scan-cancel"] {
        assert!(parts.contains(selector), "scanParts {selector} bulmalı");
    }
    let error = js_function_body(APP_JS, "function showInvokeError(");
    assert!(
        error.contains("isCancelledResult(") && error.contains("showInlineAlert("),
        "iptal hata değil bilgi bandıdır: {error}"
    );
}

/// Bir kimliğin içinde bulunduğu en yakın `<tag ...>` açılış etiketi (üst öge).
fn enclosing_tag<'a>(html: &'a str, id: &str, tag: &str) -> &'a str {
    let id_position = html
        .find(&format!("id=\"{id}\""))
        .unwrap_or_else(|| panic!("kimlik eksik: {id}"));
    let start = html[..id_position]
        .rfind(&format!("<{tag}"))
        .unwrap_or_else(|| panic!("{id}: üstte <{tag}> yok"));
    let end = html[start..].find('>').unwrap() + start;
    &html[start..=end]
}

/// P11-E5/P15-E2: kart ızgaraları pencerenin genişliğine (`md:`/`lg:`) değil, 240 px'lik kenar
/// çubuğu çıkarılmış içerik genişliğine bakar. `md:grid-cols-3` 800 px pencerede (içerik 520 px)
/// üç sütun açıp kartı 143-160 px'e eziyordu: başlık hapı eziyor, "KİLİTLİ" kart dışına taşıyordu.
#[test]
fn card_grids_follow_the_content_width_not_the_window() {
    for banned in ["md:grid-cols-", "lg:grid-cols-"] {
        assert!(
            !INDEX_HTML.contains(banned),
            "{banned} içerik kartlarını pencereye bağlar: .maccare-cards kullan"
        );
    }
    let rule_start = INDEX_HTML
        .find(".maccare-cards {")
        .expect(".maccare-cards kuralı olmalı");
    let rule = &INDEX_HTML[rule_start..rule_start + INDEX_HTML[rule_start..].find('}').unwrap()];
    for needed in ["display: grid", "auto-fit", "minmax(min(100%", "--card-min"] {
        assert!(
            rule.contains(needed),
            ".maccare-cards {needed} içermeli: {rule}"
        );
    }
    for modifier in [
        ".maccare-cards-dense",
        ".maccare-cards-wide",
        ".maccare-cards-compact",
    ] {
        assert!(
            INDEX_HTML.contains(&format!("{modifier} {{")),
            "{modifier} tanımlı olmalı"
        );
    }
    assert!(
        INDEX_HTML.matches("grid maccare-cards").count() >= 17,
        "on yedi kart ızgarasının hepsi .maccare-cards olmalı"
    );
    let browser = pane_body(INDEX_HTML, "view-tarayici-temizligi");
    assert!(
        browser.contains("maccare-cards-dense"),
        "tarayıcı kartları (başlık + hap + satırlar) en az 18rem ister"
    );
}

/// Kart başlık satırları dar kartta sarar; hap tek satır kalır; onay kutusu ezilmez; satırda ad
/// ile boyut/hap yan yana sığmazsa boyut alt satıra iner (üst üste binmez).
#[test]
fn card_headers_and_rows_wrap_instead_of_colliding() {
    let old_header = "flex items-center justify-between border-b-2 border-ink/10 pb-3";
    assert_eq!(
        INDEX_HTML.matches(old_header).count(),
        0,
        "kart başlık satırları sarmalı (flex-wrap)"
    );
    assert_eq!(
        INDEX_HTML
            .matches(
                "flex flex-wrap items-center justify-between gap-2 border-b-2 border-ink/10 pb-3"
            )
            .count(),
        12,
        "8 kart + Faz 4B'nin dört modern tarayıcı kartı (Arc, Brave, Edge, Vivaldi)"
    );
    for id in [
        "safariTotalBadge",
        "chromeTotalBadge",
        "firefoxTotalBadge",
        "arcTotalBadge",
        "braveTotalBadge",
        "edgeTotalBadge",
        "vivaldiTotalBadge",
        "batteryStatusBadge",
    ] {
        assert!(
            opening_tag(INDEX_HTML, id).contains("whitespace-nowrap"),
            "{id} tek satır kalmalı"
        );
    }
    let browser = pane_body(INDEX_HTML, "view-tarayici-temizligi");
    let mut labels = 0;
    for tag in browser.split('<').filter(|tag| tag.starts_with("label ")) {
        if tag.contains("justify-between") {
            labels += 1;
            assert!(tag.contains("flex-wrap"), "satır sarmalı: {tag}");
        }
    }
    assert!(labels >= 9, "tarayıcı satırları bulundu: {labels}");
    for tag in browser
        .split('<')
        .filter(|tag| tag.starts_with("input type=\"checkbox\""))
    {
        assert!(
            tag.contains("shrink-0"),
            "onay kutusu 13 px'e ezilmemeli: {tag}"
        );
    }
    assert!(
        browser.matches("ml-auto").count() >= 9,
        "boyut/hap grubu alt satıra inince sağa yaslanır"
    );
}

/// P15-E3: yapışkan çubuğun özeti sarar; uzun özet düğmeyi pencere dışına itmez.
#[test]
fn sticky_bar_summaries_wrap_instead_of_pushing_the_button_out() {
    for id in ["dupStickySummary", "photosStickySummary"] {
        assert!(
            !opening_tag(INDEX_HTML, id).contains("whitespace-nowrap"),
            "{id} sarmalı"
        );
    }
    let group = enclosing_tag(INDEX_HTML, "dupStickySummary", "div");
    assert!(
        group.contains("min-w-0") && group.contains("max-w-full") && !group.contains("shrink-0"),
        "özet + düğme grubu çubuğa sığacak biçimde küçülür: {group}"
    );
}

/// P15-E8: Ayarlar'daki seçici kartın dışına taşmaz.
#[test]
fn settings_select_stays_inside_its_card() {
    let select = opening_tag(INDEX_HTML, "prefDefaultDisposal");
    assert!(
        select.contains("min-w-0") && select.contains("max-w-full"),
        "seçici küçülebilmeli: {select}"
    );
    let row = enclosing_tag(INDEX_HTML, "prefDefaultDisposal", "label");
    assert!(
        row.contains("flex-wrap"),
        "etiket + seçici sığmazsa sarmalı: {row}"
    );
}

/// P15-E11: `…` ile kısaltılan ad, tam hâlini ipucu olarak taşır. Aynı adlı dosyaları (farklı
/// klasör) ayırt etmek silme akışında önemlidir; kırpılan ad tek ipucu olmamalı.
#[test]
fn truncated_names_carry_their_full_text_as_a_tooltip() {
    let modal = js_function_body(APP_JS, "function showConfirmModal(");
    let detail = modal
        .find("<div class=\"truncate text-on-surface-variant\"")
        .expect("onay penceresi ayrıntı satırı");
    let detail_tag = &modal[detail..detail + modal[detail..].find('>').unwrap()];
    assert!(
        detail_tag.contains("title="),
        "onay penceresi ayrıntı satırı: {detail_tag}"
    );
    for (signature, label) in [
        ("function renderDupResults(", "Çift Dosyalar"),
        ("function renderAppsList(", "Uygulamalar"),
    ] {
        let body = js_function_body(APP_JS, signature);
        let mut checked = 0;
        for piece in body.split("<span ").skip(1) {
            let tag = &piece[..piece.find('>').unwrap()];
            if tag.contains("truncate") {
                checked += 1;
                assert!(
                    tag.contains("title="),
                    "{label}: kırpılan ad ipucusuz: {tag}"
                );
            }
        }
        assert!(checked >= 2, "{label}: kırpılan ad bulundu: {checked}");
    }
}

/// Etiketsiz tek bir `<tag ...>` açılış etiketi: `needle`ı içeren ilk etiketin tamamı.
fn tag_containing<'a>(source: &'a str, tag: &str, needle: &str) -> &'a str {
    let mut from = 0;
    while let Some(found) = source[from..].find(&format!("<{tag}")) {
        let start = from + found;
        let end = start + source[start..].find('>').expect("etiket kapanmalı");
        if source[start..=end].contains(needle) {
            return &source[start..=end];
        }
        from = end;
    }
    panic!("<{tag} ... {needle}> bulunamadı");
}

/// P15-E17: etkileşimli hedefler en az 24x24 px (WCAG 2.5.8). "Finder'da göster" 101x12,
/// "Tarayıcı Temizliği'ne Git" 163x16, "Dosyaları gör" özeti 688x14 ve 16-20 px'lik onay kutuları
/// ölçüm aracında (`tools/ui-layout-audit.js` `targets`) 24 px'in altında kalıyordu.
#[test]
fn small_controls_reach_the_24_px_minimum_target() {
    let rule_start = INDEX_HTML
        .find(".maccare-target {")
        .expect(".maccare-target kuralı olmalı");
    let rule = &INDEX_HTML[rule_start..rule_start + INDEX_HTML[rule_start..].find('}').unwrap()];
    for needed in ["min-height: 1.5rem", "min-width: 1.5rem"] {
        assert!(
            rule.contains(needed),
            ".maccare-target {needed} içermeli: {rule}"
        );
    }
    let go_browser = opening_tag(INDEX_HTML, "goBrowserCleanBtn");
    assert!(go_browser.contains("maccare-target"), "{go_browser}");
    let trash_buttons: Vec<&str> = INDEX_HTML
        .split("<button")
        .filter(|piece| {
            piece.starts_with(' ') && piece[..piece.find('>').unwrap()].contains("data-goto-trash")
        })
        .map(|piece| &piece[..piece.find('>').unwrap()])
        .collect();
    assert!(
        trash_buttons.len() >= 2,
        "Çöp'e götüren düğmeler: {}",
        trash_buttons.len()
    );
    for tag in trash_buttons {
        assert!(
            tag.contains("maccare-target"),
            "Çöp'ü göster düğmesi: {tag}"
        );
    }
    assert!(
        INDEX_HTML.contains("<summary class=\"maccare-target cursor-pointer"),
        "Başlangıç özeti 18 px'ti"
    );
    assert!(
        APP_JS.contains("<summary class=\"maccare-target cursor-pointer"),
        "Genel Bakış 'Dosyaları gör' özeti 14 px'ti"
    );
    let reveal = tag_containing(APP_JS, "button", "data-reveal=");
    assert!(
        reveal.contains("maccare-target"),
        "Finder'da göster 12 px'ti: {reveal}"
    );

    // Onay ve radyo kutuları 24 px; etiketli satırlar 24 px'ten alçak kalmaz.
    for id in ["qcCheckCaches", "qcCheckLogs", "qcCheckDev", "dmSelectAll"] {
        let tag = opening_tag(INDEX_HTML, id);
        assert!(
            tag.contains("w-6 h-6") && !tag.contains("w-5 h-5") && !tag.contains("w-4 h-4"),
            "{id}: {tag}"
        );
    }
    assert!(
        tag_containing(DISKMAP_JS, "input", "data-select=").contains("w-6 h-6"),
        "Disk Haritası satır kutusu 16 px'ti"
    );
    let dup = js_function_body(APP_JS, "function renderDupResults(");
    assert!(
        tag_containing(dup, "input", "data-include=").contains("w-6 h-6"),
        "grup kutusu 20 px'ti"
    );
    let labels: Vec<&str> = dup
        .split("<label ")
        .skip(1)
        .map(|piece| &piece[..piece.find('>').unwrap()])
        .collect();
    assert!(
        labels.len() >= 2,
        "Çift Dosyalar etiketleri: {}",
        labels.len()
    );
    for label in labels {
        assert!(
            label.contains("maccare-target"),
            "Saklanacak/Çöpe taşı etiketi 20 px'ti: {label}"
        );
    }
}

/// P15-E16: kısa pencerede (800x600) yapışkan alt çubuklar görünür alanın beşte birini alıyordu.
/// 700 px'ten kısa pencerede açıklama paragrafı görsel olarak gizlenir (ekran okuyucuya açık
/// kalır) ve çubuk sıkılaşır; onay penceresi aynı bilgiyi zaten söyler.
#[test]
fn sticky_bars_shrink_on_short_windows() {
    let media = INDEX_HTML
        .find("@media (max-height: 700px)")
        .expect("kısa pencere kuralı olmalı");
    let block_end = media
        + INDEX_HTML[media..]
            .find("\n    }\n")
            .expect("kural kapanmalı");
    let block = &INDEX_HTML[media..block_end];
    for needed in [
        ".maccare-sticky-note",
        "clip:",
        "footer.maccare-sticky-bar",
        "padding:",
    ] {
        assert!(
            block.contains(needed),
            "kısa pencere kuralı {needed} içermeli: {block}"
        );
    }
    assert!(
        !block.contains("display: none"),
        "not ekran okuyucuya açık kalmalı (clip, display:none değil)"
    );
    for id in ["dmStickyBar", "dupStickyBar", "photosStickyBar"] {
        let start = INDEX_HTML
            .find(&format!("id=\"{id}\""))
            .unwrap_or_else(|| panic!("{id}"));
        let end = start + INDEX_HTML[start..].find("</footer>").unwrap();
        assert!(
            INDEX_HTML[start..end].contains("maccare-sticky-note"),
            "{id}: açıklama paragrafı maccare-sticky-note taşımalı"
        );
    }
}

/// P15-E18: metnin çoğu 10-12 px'ti (kenar çubuğu ve etiketler dahil, görünen metin öğelerinin
/// %31'i 10 px). Ölçek: etiket-sm 11, etiket-md 12, gövde-sm 13; hiçbir metin 11 px'in altında kalmaz.
#[test]
fn type_scale_keeps_text_at_or_above_11_px() {
    const TW_CONFIG: &str = include_str!("../ui/tw.config.js");
    let size_of = |source: &str, token: &str| -> u32 {
        // `fontFamily` aynı anahtar adlarını taşır: yalnız `fontSize` bloğuna bak.
        let block = &source[source.find("fontSize: {").expect("fontSize bloğu")..];
        let at = block
            .find(&format!("\"{token}\": [\""))
            .unwrap_or_else(|| panic!("{token} tanımlı olmalı"));
        let rest = &block[at + token.len() + 6..];
        let digits = &rest[..rest.find("px").unwrap()];
        digits
            .parse()
            .unwrap_or_else(|_| panic!("{token}: boyut okunamadı: {digits:?}"))
    };
    for (token, minimum) in [
        ("label-sm", 11),
        ("label-md", 12),
        ("body-sm", 13),
        ("label-lg", 13),
    ] {
        let size = size_of(TW_CONFIG, token);
        assert!(size >= minimum, "{token} en az {minimum} px olmalı: {size}");
    }
    // Derlenmiş CSS yapılandırmayı izler (yeniden derlemeyi unutmak sessiz kalmasın).
    for (class, size) in [
        (".text-label-sm{", 11),
        (".text-label-md{", 12),
        (".text-body-sm{", 13),
    ] {
        let at = TAILWIND_CSS
            .find(class)
            .unwrap_or_else(|| panic!("{class} derlenmeli"));
        assert!(
            TAILWIND_CSS[at..].starts_with(&format!("{class}font-size:{size}px")),
            "tailwind.css {class} {size} px olmalı: {}",
            &TAILWIND_CSS[at..at + 60]
        );
    }
    // Sabit yazılmış küçük boyutlar: `text-[Npx]` ve CSS `font-size: Npx` (simge boyutları ≥ 14).
    for (name, source) in [
        ("index.html", INDEX_HTML),
        ("app.js", APP_JS),
        ("diskmap.js", DISKMAP_JS),
    ] {
        for marker in ["text-[", "font-size:"] {
            for (position, _) in source.match_indices(marker) {
                let after = source[position + marker.len()..].trim_start();
                let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
                if digits.is_empty() || !after[digits.len()..].starts_with("px") {
                    continue;
                }
                let size: u32 = digits.parse().unwrap();
                assert!(
                    size >= 11,
                    "{name}: {marker}{size}px 11 px'in altında: ...{}",
                    &source[position.saturating_sub(40)..position + 30]
                );
            }
        }
    }
}

/// P15-E12: `main` içeriğinde `max-width` yoktu: 1440 px'te 1136, 1920 px'te 1616 px; en uzun satır
/// 126-218 karakter, içerik altı yarıya yakın boş kalıyordu. Her görünüm paneli en çok 72rem
/// (1152 px) olur ve ortalanır; 1456 px'ten dar pencerelerde panel zaten bundan dardır, değişmez.
#[test]
fn view_panes_have_a_maximum_content_width_and_stay_centred() {
    let start = INDEX_HTML
        .find(".view-pane {")
        .expect(".view-pane kuralı olmalı");
    let rule = &INDEX_HTML[start..start + INDEX_HTML[start..].find('}').unwrap()];
    for needed in [
        "max-width: 72rem",
        "margin-left: auto",
        "margin-right: auto",
    ] {
        assert!(
            rule.contains(needed),
            ".view-pane {needed} içermeli: {rule}"
        );
    }
    // Panelleri saran `main` sınır koymaz: yapışkan alt çubuklar paneli izler, pencereyi değil.
    let main_start = INDEX_HTML.find("<main").expect("main");
    let main_tag =
        &INDEX_HTML[main_start..main_start + INDEX_HTML[main_start..].find('>').unwrap()];
    assert!(
        !main_tag.contains("max-w-"),
        "sınır panelde, main'de değil: {main_tag}"
    );
}

/// P15-E12 (okuma ölçüsü): 1152 px'lik panelde bile dört açıklama paragrafı satır başına 100-177 karaktere
/// uzuyordu (okunaklı aralık 45-90). `.maccare-measure` bunları 50ch'de tutar: `ch` rakam genişliğidir,
/// bu yazı tipinde ortalama harfin ~1,7 katı; ölçümde 80ch ~102, 65ch ~109 karakter/satır verdi, 50ch ~84.
#[test]
fn long_notes_keep_a_readable_line_length() {
    let start = INDEX_HTML
        .find(".maccare-measure {")
        .expect(".maccare-measure kuralı olmalı");
    let rule = &INDEX_HTML[start..start + INDEX_HTML[start..].find('}').unwrap()];
    assert!(rule.contains("max-width: 50ch"), "{rule}");
    assert!(
        opening_tag(INDEX_HTML, "qcDevDescText").contains("maccare-measure"),
        "Hızlı Temizlik geliştirme açıklaması"
    );
    for snippet in [
        "Tarayıcı çerezleri silindiğinde",
        "Bu liste arka plan hizmetlerinin (LaunchAgent ve LaunchDaemon) yalnız bir bölümünü gösterir",
    ] {
        let at = INDEX_HTML
            .find(snippet)
            .unwrap_or_else(|| panic!("{snippet}"));
        let tag_start = INDEX_HTML[..at].rfind("<p ").unwrap();
        assert!(
            INDEX_HTML[tag_start..at].contains("maccare-measure"),
            "{snippet}: paragraf maccare-measure taşımalı"
        );
    }
    let lock = INDEX_HTML
        .find("Parolalar, otomatik doldurma ve kredi kartı")
        .unwrap();
    let lock_tag = INDEX_HTML[..lock].rfind("<p ").unwrap();
    assert!(
        INDEX_HTML[lock_tag..lock].contains("maccare-measure"),
        "tarayıcı güvence notu"
    );
}

/// `needle`dan hemen sonra gelen `#RRGGBB` (ör. `:root { --focus-ring: ` ardından değer).
fn hex_after(needle: &str) -> String {
    let at = INDEX_HTML
        .find(needle)
        .unwrap_or_else(|| panic!("{needle} bulunamadı"));
    INDEX_HTML[at + needle.len()..][..7].to_string()
}

/// P15-E14: odak halkası açık temada krem üzerinde 2,63:1'ti (WCAG 1.4.11: en az 3:1).
#[test]
fn focus_ring_meets_non_text_contrast_in_both_themes() {
    let light = hex_after(":root { --focus-ring: ");
    for ground in ["#FFF8EC", "#FFFFFF"] {
        assert!(
            contrast(&light, ground) >= 3.0,
            "açık tema odak halkası {light} {ground} üzerinde {:.2}:1",
            contrast(&light, ground)
        );
    }
    let dark = hex_after("html.dark { --focus-ring: ");
    for ground in ["#1B212C", "#242C3A"] {
        assert!(
            contrast(&dark, ground) >= 3.0,
            "koyu tema odak halkası {dark} {ground} üzerinde {:.2}:1",
            contrast(&dark, ground)
        );
    }
}

/// P15-E20: arama kutusu yer tutucusu krem üzerinde 2,4:1'ti (UA varsayılanı #9CA3AF).
#[test]
fn search_placeholders_are_readable_in_both_themes() {
    let light = hex_after(":root { --placeholder: ");
    assert!(
        contrast(&light, "#FFF8EC") >= 4.5,
        "açık tema yer tutucu {light}: {:.2}:1",
        contrast(&light, "#FFF8EC")
    );
    let dark = hex_after("html.dark { --placeholder: ");
    assert!(
        contrast(&dark, "#1B212C") >= 4.5,
        "koyu tema yer tutucu {dark}: {:.2}:1",
        contrast(&dark, "#1B212C")
    );
    assert!(
        INDEX_HTML.contains("::placeholder { color: var(--placeholder)"),
        "yer tutucu rengi değişkenden gelir"
    );
}

/// P15-E13: Disk Haritası halkasındaki "%83" koyu kartta 1,12:1'ti (sabit `fill="#2C3442"`), iz de
/// koyuda parlaktı. Metin temanın mürekkebini, iz kendi koyu rengini kullanır.
#[test]
fn disk_map_ring_follows_the_theme() {
    let text = opening_tag(INDEX_HTML, "dmDiskRingText");
    assert!(
        text.contains("fill=\"currentColor\"") && text.contains("text-on-surface"),
        "halka metni temanın mürekkebini izlemeli: {text}"
    );
    assert!(
        !text.contains("#2C3442"),
        "sabit mürekkep rengi kalmamalı: {text}"
    );
    let ring = &INDEX_HTML[INDEX_HTML.find("id=\"dmDiskRing\"").unwrap()..];
    let track_end = ring.find("<circle id=\"dmDiskRingFill\"").unwrap();
    let track = &ring[..track_end];
    assert!(
        track.contains("dm-ring-track") && !track.contains("stroke=\"#FFE9C7\""),
        "iz sabit renk değil sınıf taşımalı: {track}"
    );
    // `.text-on-surface` ve `:hover` karşılığı aynı kuralı paylaşır; yardımcı son seçiciyi arar.
    let ink = dark_token("on-surface");
    let card = dark_token("surface-lowest");
    assert!(
        contrast(&ink, &card) >= 4.5,
        "koyu kartta halka metni: {:.2}:1",
        contrast(&ink, &card)
    );
    let dark_track = css_hex("html.dark .dm-ring-track", "stroke");
    assert_ne!(
        dark_track.to_uppercase(),
        "#FFE9C7",
        "koyu iz açık tondaki iz olmamalı"
    );
    assert!(
        contrast(&dark_track, "#FF6B6B") >= 3.0,
        "dolu yay izden ayırt edilmeli: {:.2}:1",
        contrast(&dark_track, "#FF6B6B")
    );
}

/// P15-E19: koyu temada Disk Haritası satırı ne üzerine gelince ne de seçilince dolgu değiştiriyordu:
/// `html.dark .bg-surface-container-lowest { ... !important }` her ikisini eziyordu.
#[test]
fn disk_map_rows_show_hover_and_selection_in_the_dark_theme() {
    let card = dark_token("surface-lowest");
    for selector in [
        "html.dark .dm-row.is-hover",
        "html.dark .dm-row.is-selected",
    ] {
        let start = INDEX_HTML
            .find(&format!("{selector} {{"))
            .unwrap_or_else(|| panic!("{selector} kuralı yok"));
        let rule = &INDEX_HTML[start..start + INDEX_HTML[start..].find('}').unwrap()];
        assert!(
            rule.contains("!important"),
            "{selector} `!important`lı kart zeminini yenmeli: {rule}"
        );
        let fill = css_hex(selector, "background-color");
        assert_ne!(
            fill.to_uppercase(),
            card.to_uppercase(),
            "{selector} dolgusu kart zeminiyle aynı"
        );
    }
}

/// P15-E15: `::-webkit-scrollbar { display: none }` tüm kaydırma çubuklarını gizliyordu; içeriğin
/// devam ettiği (silinecekler listesi, Disk Haritası listesi, onay penceresi) görünmüyordu.
/// İnce, temalı ve görünür çubuk: `scrollbar-width: thin` + `--scroll-thumb` (zeminde en az 3:1).
#[test]
fn scrollbars_are_visible_thin_and_themed() {
    for (position, _) in INDEX_HTML.match_indices("::-webkit-scrollbar {") {
        let rule = &INDEX_HTML[position..position + INDEX_HTML[position..].find('}').unwrap()];
        assert!(
            !rule.contains("display: none"),
            "kaydırma çubuğu gizlenmemeli: {rule}"
        );
    }
    assert!(INDEX_HTML.contains("scrollbar-width: thin"), "ince çubuk");
    assert!(
        INDEX_HTML.contains("scrollbar-color: var(--scroll-thumb)"),
        "çubuk rengi temadan gelir"
    );
    let light = hex_after(":root { --scroll-thumb: ");
    for ground in ["#FFF8EC", "#FFFFFF"] {
        assert!(
            contrast(&light, ground) >= 3.0,
            "açık tema çubuk {light} {ground} üzerinde {:.2}:1",
            contrast(&light, ground)
        );
    }
    let dark = hex_after("html.dark { --scroll-thumb: ");
    for ground in ["#1B212C", "#242C3A"] {
        assert!(
            contrast(&dark, ground) >= 3.0,
            "koyu tema çubuk {dark} {ground} üzerinde {:.2}:1",
            contrast(&dark, ground)
        );
    }
}

/// P15-E22: tema, yazı boyutu ve "hareketi azalt" seçilince hemen uygulanır ama kalıcı kayıt
/// "Ayarları Kaydet" ile olur; kaydetmeden çıkınca eski ayar döner ve forma bakan bunu bilmezdi.
/// Form, kayıtlı tercihten ayrıldığı sürece `#settingsUnsavedNote` ne kaybolacağını söyler.
#[test]
fn settings_say_when_a_change_is_not_saved() {
    let pane = pane_body(INDEX_HTML, "view-ayarlar");
    let note = opening_tag(pane, "settingsUnsavedNote");
    for needed in ["hidden", "role=\"status\""] {
        assert!(
            note.contains(needed),
            "settingsUnsavedNote {needed} taşımalı: {note}"
        );
    }
    assert!(
        pane.find("id=\"settingsUnsavedNote\"").unwrap()
            > pane.find("id=\"settingsSaveBtn\"").unwrap(),
        "not Kaydet düğmesinin hemen altında durur"
    );
    let settings_logic = INDEX_HTML.find(r#"src="settings-logic.js""#);
    let app = INDEX_HTML.find(r#"src="app.js""#);
    assert!(
        settings_logic.is_some() && settings_logic < app,
        "settings-logic.js app.js'den önce yüklenir"
    );
    let init = js_function_body(APP_JS, "async function initSettingsControls(");
    for needed in ["changedFields(", "unsavedNote(", "settingsUnsavedNote"] {
        assert!(
            init.contains(needed),
            "initSettingsControls {needed} kullanmalı"
        );
    }
    assert!(
        init.matches("refreshUnsavedNote()").count() >= 4,
        "tanım, form olayı, ilk yükleme ve başarılı kayıttan sonra çağrılır: {}",
        init.matches("refreshUnsavedNote()").count()
    );
}

/// P15-E5: tema yalnız `DOMContentLoaded` sonrası `get_preferences` yanıtıyla uygulanıyordu; koyu
/// kullanıcı önce 3-7 krem kare görüyordu (ilk boyama 32-60 ms, `html.dark` 43-137 ms). Pencere artık
/// kodda kurulur: Rust kayıtlı seçimi okuyup sayfaya veri olarak verir ve pencere zeminini boyar.
#[test]
fn the_window_is_built_in_code_with_the_theme_known_before_first_paint() {
    let conf: serde_json::Value = serde_json::from_str(TAURI_CONF).unwrap();
    let window = &conf["app"]["windows"][0];
    assert_eq!(
        window["create"],
        serde_json::json!(false),
        "pencere kodda kurulur"
    );
    assert!(
        window["label"].is_null() || window["label"] == "main",
        "yetki dosyası (capabilities) `main` penceresini bekler: {}",
        window["label"]
    );
    for needed in [
        "WebviewWindowBuilder::from_config",
        "initialization_script(",
        "boot::data_script(",
        ".visible(false)",
        "set_background_color(",
        ".show()",
    ] {
        assert!(MAIN_RS.contains(needed), "main.rs {needed} içermeli");
    }
    let hidden = MAIN_RS.find(".visible(false)").unwrap();
    let background = MAIN_RS.find("set_background_color(").unwrap();
    let show = MAIN_RS.find(".show()").unwrap();
    assert!(
        hidden < background && background < show,
        "pencere gizli kurulur, zemini boyanır, sonra gösterilir"
    );
}

/// `theme-boot.js` ilk boyamadan önce çalışır: `<head>`'in en başında, stil dosyalarından önce ve eşzamanlı.
#[test]
fn theme_boot_script_runs_first_in_the_head() {
    let tag = "<script src=\"theme-boot.js\"></script>";
    let boot = INDEX_HTML.find(tag).expect("theme-boot.js yüklenmeli");
    let head_end = INDEX_HTML.find("</head>").unwrap();
    assert!(boot < head_end, "<head> içinde olmalı");
    let first_link = INDEX_HTML.find("<link ").unwrap();
    let first_style = INDEX_HTML.find("<style").unwrap();
    assert!(
        boot < first_link && boot < first_style,
        "stil dosyalarından ve stil bloklarından önce gelmeli"
    );
    assert!(
        !tag.contains("defer") && !tag.contains("async"),
        "eşzamanlı olmalı"
    );
}

/// İlk yükleme anında uygulanır (geçişsiz) ve uygulamada `localStorage`a yazılmaz: tercihler yalnız
/// `~/Library/Application Support/MacCare` altında durur (AGENTS.md); `localStorage` yalnız web önizlemesi içindir.
#[test]
fn first_appearance_is_applied_without_a_transition_and_never_stored_in_the_app() {
    let apply = js_function_body(APP_JS, "function applyAppearance(");
    assert!(
        apply.contains("immediate"),
        "ilk uygulama geçişsiz olabilmeli"
    );
    let init = js_function_body(APP_JS, "async function initSettingsControls(");
    assert!(
        init.contains("applyAppearance(appearance, { immediate: true })"),
        "açılışta tema geçişsiz uygulanır"
    );
    // Asıl açılış yolu: tercih IPC'den gelince (ve web önizlemede localStorage'dan) tema uygulanır.
    let boot = js_function_body(APP_JS, "async function loadInitialPreferences(");
    for needed in [
        "applyAppearance(prefs.appearance || 'Açık', { immediate: true })",
        "applyAppearance(storedAppearance || 'Açık', { immediate: true })",
    ] {
        assert!(
            boot.contains(needed),
            "loadInitialPreferences {needed} kullanmalı"
        );
    }
    let store = APP_JS
        .find("localStorage.setItem(APPEARANCE_STORAGE_KEY")
        .expect("web önizleme yazımı");
    assert!(
        APP_JS[store.saturating_sub(160)..store].contains("!window.__TAURI__"),
        "uygulamada tercih localStorage'a yazılmaz"
    );
}

/// P15-E7: pil kartının 2x2 ölçüm kutuları dar kartta tek sütuna iner; "Bilgi yok" kırpılmaz.
#[test]
fn battery_measure_boxes_do_not_clip_their_values() {
    let card_start = INDEX_HTML.find("id=\"batteryCard\"").expect("pil kartı");
    let card = &INDEX_HTML[card_start..card_start + 4000];
    assert!(
        card.contains("grid maccare-cards maccare-cards-compact"),
        "ölçüm kutuları sabit iki sütun değil, içeriğe göre dizilir"
    );
    assert!(
        !card.contains("grid grid-cols-2 gap-3"),
        "sabit iki sütun 91 px'lik kutu üretiyordu"
    );
}

/// Çöp'e taşınan bayt yer açmaz. İstatistikler "Serbest Kalan Alan" olarak yalnız kalıcı/güvenli
/// silinen ve boşaltılan Çöp'ü sayar; Çöp'e taşınan alan ayrı, boşaltılınca açılacağı söylenerek yazılır.
#[test]
fn statistics_separate_space_that_came_back_from_space_moved_to_the_trash() {
    let stats = pane_body(INDEX_HTML, "view-istatistikler");
    assert!(stats.contains("Serbest Kalan Alan"), "KPI etiketi");
    assert!(
        !stats.contains("Seçili aralıkta Çöp Sepeti'ne taşınan alan."),
        "KPI notu Çöp'e taşınanı toplamda gösteriyordu"
    );
    require_id(stats, "statsTrashedNote");
    let overview = pane_body(INDEX_HTML, "view-genel-bakis");
    assert!(
        overview.contains("Serbest Kalan Alan"),
        "Genel Bakış KPI etiketi"
    );
    assert!(
        !overview.contains(">Temizlenen Alan<"),
        "eski etiket kalmamalı"
    );
    require_id(overview, "kpi1_note");

    let init = js_function_body(APP_JS, "async function initStatistics(");
    for needed in [
        "freedBytes",
        "trashedBytes",
        "kpi1_note",
        "trashedNoteText(",
    ] {
        assert!(init.contains(needed), "initStatistics {needed} kullanmalı");
    }
    assert!(
        !init.contains("cleanedGigabytes"),
        "Genel Bakış KPI'ı taşınan + silinen toplamı değil, geri açılan alanı gösterir"
    );

    let update = js_function_body(APP_JS, "function updateStatisticsUI(");
    for needed in ["splitByDisposal(", "statsTrashedNote", "trashedNoteText("] {
        assert!(
            update.contains(needed),
            "updateStatisticsUI {needed} kullanmalı"
        );
    }
    let equivalence = update
        .lines()
        .find(|line| line.contains("photoCount"))
        .expect("eşdeğerlik hesabı");
    assert!(
        equivalence.contains("split.freed"),
        "eşdeğerlik geri açılan alandan hesaplanır: {equivalence}"
    );
    assert!(
        update.contains("item.kind === 'TrashEmptied'"),
        "kategori kırılımı boşaltılan Çöp'ü ikinci kez saymaz"
    );
}

/// P18-B9: her günlük satırı silme biçimini söyler; satır hep "Başarılı" yazmaz.
#[test]
fn statistics_rows_say_how_each_item_left_the_folder() {
    let update = js_function_body(APP_JS, "function updateStatisticsUI(");
    assert!(
        update.contains("disposalLabel("),
        "satır hapı biçimi söyler"
    );
    assert!(
        !update.contains(">Başarılı</span>"),
        "her satır 'Başarılı' yazmamalı"
    );
    let scan_order = INDEX_HTML.find(r#"src="stats-logic.js""#);
    let app = INDEX_HTML.find(r#"src="app.js""#);
    assert!(
        scan_order.is_some() && scan_order < app,
        "stats-logic.js app.js'den önce yüklenir"
    );
}

#[test]
fn inline_bands_never_mount_inside_hidden_sections() {
    let logic = INDEX_HTML.find(r#"src="band-logic.js""#);
    let app = INDEX_HTML.find(r#"src="app.js""#);
    assert!(
        logic.is_some() && logic < app,
        "band-logic.js app.js'den önce yüklenir"
    );
    let toast = js_function_body(APP_JS, "function showToast(");
    assert!(
        toast.contains("MacCareBandLogic.firstVisible("),
        "bant çapası görünür ilk düğmedir"
    );
    let alert = js_function_body(APP_JS, "function showInlineAlert(");
    assert!(
        alert.contains("MacCareBandLogic.firstVisible("),
        "gizli bir bölüme kenetlenen bant görünmez"
    );
}

#[test]
fn disk_map_partial_clean_reports_through_one_band() {
    // Tek bant ilkesi: aynı karta ikinci bant önceki bandı siler. Eskiden hata bandı
    // ardından gelen başarı bandı tarafından eziliyor, ret nedeni hiç görünmüyordu.
    assert!(
        !DISKMAP_JS.contains("ui().showToast("),
        "kısmi sonuç ayrı bir hata bandı açmaz; sonraki başarı bandı onu ezer"
    );
    assert!(
        DISKMAP_JS.contains("İlk sorun:"),
        "ret nedeni sonuç bandında yazar (diğer ekranlarla aynı kalıp)"
    );
    assert!(
        DISKMAP_JS.contains("ui().showResultMotion(button, false,"),
        "kısmi ya da boş sonuç hata durumunda bildirilir; düğme mint 'başarılı' olmaz"
    );
}

/// WCAG göreli parlaklık (sRGB `#RRGGBB`).
fn luminance(hex: &str) -> f64 {
    let channel = |range: std::ops::Range<usize>| {
        let value = f64::from(u8::from_str_radix(&hex[range], 16).expect("onaltılık renk")) / 255.0;
        if value <= 0.03928 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * channel(1..3) + 0.7152 * channel(3..5) + 0.0722 * channel(5..7)
}

fn contrast(first: &str, second: &str) -> f64 {
    let (a, b) = (luminance(first), luminance(second));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `selector {` kuralındaki `property: #RRGGBB` değeri.
fn css_hex(selector: &str, property: &str) -> String {
    let start = INDEX_HTML
        .find(&format!("{selector} {{"))
        .unwrap_or_else(|| panic!("{selector} kuralı yok"));
    let rule = &INDEX_HTML[start..start + INDEX_HTML[start..].find('}').expect("kural kapanır")];
    let body = &rule[rule.find('{').expect("kural gövdesi") + 1..];
    let value = body
        .split(';')
        .find_map(|declaration| declaration.trim().strip_prefix(&format!("{property}:")))
        .unwrap_or_else(|| panic!("{selector} {property} vermiyor"))
        .trim_start();
    value[..7].to_string()
}

/// Koyu temadaki `--c-<ad>: R G B;` belirtecinin `#RRGGBB` karşılığı.
fn dark_token(name: &str) -> String {
    let block = dark_block();
    let start = block.find("html.dark {").expect("html.dark belirteç bloğu");
    let block = &block[start..start + block[start..].find('}').unwrap()];
    let marker = format!("--c-{name}:");
    let at = block
        .find(&marker)
        .unwrap_or_else(|| panic!("{marker} tanımlı olmalı"));
    let triplet: Vec<u8> = block[at + marker.len()..]
        .split(';')
        .next()
        .unwrap()
        .split_whitespace()
        .map(|v| v.parse().unwrap())
        .collect();
    format!("#{:02X}{:02X}{:02X}", triplet[0], triplet[1], triplet[2])
}

#[test]
fn dark_theme_primary_container_is_visible_and_readable() {
    // Koyu kart yüzeyi: `--c-surface-lowest` belirteci (index.html `html.dark` bloğu).
    let card = dark_token("surface-lowest");
    let card = card.as_str();
    assert_eq!(card, "#242C3A");
    let fill = dark_token("primary-container");
    assert!(
        contrast(&fill, card) >= 3.0,
        "birincil düğme/çip/çubuk kartta seçilmeli (WCAG 1.4.11): {fill} {:.2}:1",
        contrast(&fill, card)
    );
    let ink = dark_token("on-accent");
    assert!(
        dark_block().contains("html.dark .bg-primary-container")
            && dark_block().contains("color: rgb(var(--c-on-accent));"),
        "birincil düğme koyu mürekkep belirteci taşımalı"
    );
    assert!(
        contrast(&ink, &fill) >= 4.5,
        "düğme yazısı okunmalı (WCAG 1.4.3): {ink} üstünde {fill} {:.2}:1",
        contrast(&ink, &fill)
    );
}

#[test]
fn dark_theme_success_pill_text_is_readable() {
    let pill = dark_token("secondary-fixed");
    let ink = dark_token("on-accent");
    assert!(
        dark_block().contains("html.dark .bg-secondary-fixed.text-on-surface")
            && dark_block().contains("color: rgb(var(--c-on-accent));"),
        "başarı hapı koyu mürekkep belirteci taşımalı"
    );
    assert!(contrast(&ink, &pill) >= 4.5);
    let pill_line = APP_JS
        .lines()
        .find(|line| line.contains("bg-secondary-fixed") && line.contains("disposalLabel("))
        .expect("İstatistikler günlük satırı hapı");
    assert!(
        pill_line.contains("text-on-surface"),
        "hap text-on-surface taşımazsa koyu temada krem yazı teal zeminde 1,1:1: {pill_line}"
    );
}

#[test]
fn sidebar_scrolls_when_the_window_is_short() {
    let start = INDEX_HTML.find("<aside").expect("kenar çubuğu");
    let tag = &INDEX_HTML[start..start + INDEX_HTML[start..].find('>').unwrap()];
    assert!(
        tag.contains("overflow-y-auto"),
        "800×600'de 'Ayarlar' ve 'Bu Mac' erişilebilir kalmalı: {tag}"
    );
    assert!(TAILWIND_CSS.contains(".overflow-y-auto{"));
}

/// `<input … id="{id}" …>` etiketi ve hemen ardından gelen `<span>` metni.
fn browser_row(id: &str) -> (String, String) {
    let at = INDEX_HTML
        .find(&format!("id=\"{id}\""))
        .unwrap_or_else(|| panic!("{id} satırı yok"));
    let tag_start = INDEX_HTML[..at].rfind('<').unwrap();
    let tag_end = at + INDEX_HTML[at..].find('>').unwrap();
    let rest = &INDEX_HTML[tag_end..];
    let label_start = rest.find("<span>").unwrap() + "<span>".len();
    let label_end = rest[label_start..].find("</span>").unwrap();
    (
        INDEX_HTML[tag_start..=tag_end].to_owned(),
        rest[label_start..label_start + label_end].to_owned(),
    )
}

#[test]
fn browser_rows_are_labelled_by_the_file_they_move() {
    // Firefox "Geçmiş" satırı `places.sqlite` dosyasının tamamıdır: Mozilla orada yer imlerini
    // de tutar. Etiket bunu söyler ve satır varsayılan olarak işaretli gelmez.
    let (tag, label) = browser_row("firefoxCheckHistory");
    assert!(label.contains("Yer İmleri"), "{label}");
    assert!(
        !tag.split_whitespace().any(|word| word == "checked"),
        "yer imlerini de götüren satır varsayılan işaretli olmamalı: {tag}"
    );
    // Chrome `History` dosyası gezinti ve indirme kayıtlarının ikisini birden tutar.
    let (_, label) = browser_row("chromeCheckHistory");
    assert!(
        label.contains("Gezinti") && label.contains("İndirme"),
        "{label}"
    );
    // Safari çerez dosyası tüm siteleri kapsar; "izleme çerezi" ayrımı yoktur.
    let (_, label) = browser_row("protectSafariCookies");
    assert!(
        label.contains("Tüm Çerezler") && !label.contains("İzleme"),
        "{label}"
    );
    // Hiçbir satır "form kaydı" silmez.
    for id in [
        "safariCheckCache",
        "protectSafariCookies",
        "safariCheckHistory",
        "chromeCheckCache",
        "protectChromeCookies",
        "chromeCheckHistory",
        "firefoxCheckCache",
        "protectFirefoxCookies",
        "firefoxCheckHistory",
    ] {
        let (_, label) = browser_row(id);
        assert!(!label.contains("Form"), "{id}: {label}");
    }
    // Güvence görünür: parola ve otomatik doldurma kayıtlarına dokunulmaz.
    let pane = pane_body(INDEX_HTML, "view-tarayici-temizligi");
    assert!(
        pane.contains("Parolalar") && pane.contains("silinmez"),
        "ekran parola/otomatik doldurma güvencesini yazmalı"
    );
}

#[test]
fn browser_confirmation_names_each_row_like_the_card() {
    // Onay penceresi "Önbellek / Çerezler / Geçmiş" gibi genel adlar yerine kartlardaki satır
    // etiketini kullanır; kullanıcı kartta okuduğunu onayda da görür.
    assert!(
        !APP_JS.contains("{ Cache: 'Önbellek', Cookies: 'Çerezler', History: 'Geçmiş' }"),
        "genel kategori adları onayda kalmamalı"
    );
    assert!(APP_JS.contains("function browserRowLabel("));
}

#[test]
fn trash_is_reachable_from_every_cleaning_screen() {
    // Çöp kartı tarama sonuçlarının DIŞINDA yaşar: her şey temizlenip sonuçlar gizlense de
    // kullanıcı Çöp'ü ölçüp boşaltabilir; Genel Bakış ve Disk Haritası ona götürür.
    let pane = pane_body(INDEX_HTML, "view-hizli-temizlik");
    assert!(pane.contains("id=\"trashCard\""));
    let results = element_with_attr(pane, "data-scan-results");
    assert!(
        !results.contains("id=\"trashCard\""),
        "Çöp kartı sonuç bölgesinde: resetScanFlow onu gizler"
    );
    for view in ["view-genel-bakis", "view-disk-haritasi"] {
        assert!(
            pane_body(INDEX_HTML, view).contains("data-goto-trash"),
            "{view} Çöp'e götüren bir düğme taşımalı"
        );
    }
    let shortcuts = js_function_body(APP_JS, "function initTrashShortcuts(");
    assert!(shortcuts.contains("[data-goto-trash]"));
    assert!(shortcuts.contains("switchView('hizli-temizlik'"));
    assert!(shortcuts.contains("trashCard"));
}

#[test]
fn moving_to_the_trash_is_not_described_as_freed_space() {
    // Çöp'e taşıma alan açmaz: yer, Çöp Sepeti boşaltılınca açılır.
    assert!(!INDEX_HTML.contains("Kazanılan Alan"));
    assert!(!INDEX_HTML.contains("Kazanılan Hacim"));
    assert!(INDEX_HTML.contains("Serbest Kalan Alan"));
    assert!(INDEX_HTML.contains("Temizlenen Hacim"));
    let tail = APP_JS
        .lines()
        .find(|line| line.contains("const MODE_TAIL"))
        .expect("MODE_TAIL");
    assert!(tail.contains("boşaltılınca"), "onay penceresi: {tail}");
    let note = js_function_body(APP_JS, "function trashSpaceNote(");
    assert!(note.contains("boşaltılınca") && note.contains("'Trash'"));
    assert!(
        APP_JS.matches("trashSpaceNote(mode)").count() >= 3,
        "Genel Bakış balonu ve bandı, Hızlı Temizlik bandı"
    );
    assert!(
        DISKMAP_JS.contains("ui().trashSpaceNote(mode)"),
        "Disk Haritası sonucu"
    );
    assert!(
        !DISKMAP_JS.contains("serbest`"),
        "Çöp modunda 'serbest' yazılmaz"
    );
}

#[test]
fn sidebar_exposes_the_current_screen_and_named_landmarks() {
    let start = INDEX_HTML.find("<aside").expect("kenar çubuğu");
    let end = start + INDEX_HTML[start..].find("</aside>").unwrap();
    let sidebar = &INDEX_HTML[start..end];
    let aside_tag = &sidebar[..sidebar.find('>').unwrap()];
    assert!(aside_tag.contains("aria-label="), "{aside_tag}");
    let navs: Vec<&str> = sidebar
        .match_indices("<nav")
        .map(|(at, _)| &sidebar[at..at + sidebar[at..].find('>').unwrap()])
        .collect();
    assert_eq!(navs.len(), 3, "Temizlik, Yönetim, Sistem");
    for nav in navs {
        assert!(nav.contains("aria-label="), "adsız navigasyon: {nav}");
    }
    assert!(
        sidebar.contains("aria-current=\"page\""),
        "başlangıçtaki etkin ekran bildirilmeli"
    );
    let update = js_function_body(APP_JS, "function updateNav(");
    assert!(
        update.contains("aria-current"),
        "etkin ekran ekran okuyucuya bildirilir"
    );
}

#[test]
fn confirm_dialog_description_includes_the_visible_warnings() {
    // "Geri alınamaz", güvenli silme notu ve kişisel dosya uyarısı pencerenin tanımına girer;
    // yalnız görünür olanlar (gizli uyarı okunmaz).
    let modal = js_function_body(APP_JS, "function showConfirmModal(");
    assert!(modal.contains("setAttribute('aria-describedby'"));
    for id in [
        "modalDesc",
        "modalIrreversible",
        "modalSecureNote",
        "modalWarningBox",
    ] {
        assert!(modal.contains(id), "{id} tanıma girmeli");
    }
}

#[test]
fn focus_is_rescued_after_busy_states_and_scan_flows() {
    let rescue = js_function_body(APP_JS, "function rescueFocus(");
    assert!(rescue.contains("document.activeElement") && rescue.contains("h1"));
    for signature in [
        "async function runScanFlow(",
        "function showInvokeError(",
        "function showResultMotion(",
    ] {
        assert!(
            js_function_body(APP_JS, signature).contains("rescueFocus("),
            "{signature} odağı kurtarmalı"
        );
    }
    let run = js_function_body(APP_JS, "async function runScanFlow(");
    assert!(
        run.contains("parts.progress") && run.contains(".focus("),
        "tarama başlayınca odak ilerleme bölgesine taşınır"
    );
}

#[test]
fn inline_bands_give_time_to_read_and_announce_reliably() {
    // WCAG 2.2.1: hata bandı kullanıcı kapatana dek kalır, başarı bandı uzun sürer ve
    // fare/odak üzerindeyken durur; canlı bölge boşken eklenip metin sonra yazılır.
    assert!(APP_JS.contains("const BAND_ERROR_MS = 0;"));
    let success = APP_JS
        .split("const BAND_SUCCESS_MS = ")
        .nth(1)
        .and_then(|rest| rest.split(';').next())
        .and_then(|value| value.trim().parse::<u32>().ok())
        .expect("BAND_SUCCESS_MS");
    assert!(success >= 8000, "başarı bandı {success} ms");
    let alert = js_function_body(APP_JS, "function showInlineAlert(");
    for needle in ["mouseenter", "focusin", "data-alert-text"] {
        assert!(alert.contains(needle), "showInlineAlert {needle} içermeli");
    }
    assert!(
        !APP_JS.contains("'warning', 3800") && !DISKMAP_JS.contains("'warning', 3500"),
        "bilgi/uyarı bantları 4 saniyenin altında kapanmaz"
    );
}

#[test]
fn disk_map_announces_navigation_and_keeps_focus() {
    assert!(INDEX_HTML.contains("id=\"dmAnnouncer\""));
    assert!(INDEX_HTML.contains(".maccare-sr-only"));
    assert!(DISKMAP_JS.contains("function announce("));
    let drill = js_function_body(DISKMAP_JS, "async function drill(");
    assert!(
        drill.contains("announce(") && drill.contains("focusList("),
        "klasöre girince konum duyurulur ve odak liste bölgesinde kalır"
    );
}

#[test]
fn ui_scale_setting_is_applied_and_saved() {
    assert!(INDEX_HTML.contains("id=\"prefUiScale\""));
    let at = INDEX_HTML.find("id=\"prefUiScale\"").unwrap();
    let select = &INDEX_HTML[at..at + INDEX_HTML[at..].find("</select>").unwrap()];
    for value in ["100", "115", "125", "130", "150"] {
        assert!(
            select.contains(&format!("<option value=\"{value}\"")),
            "%{value} seçeneği"
        );
    }
    let apply = js_function_body(APP_JS, "function applyUiScale(");
    assert!(apply.contains("style.zoom"));
    // Düzen en az 800 CSS piksel genişlik ister: zoom pencere genişliğiyle sınırlanır ve pencere
    // yeniden boyutlanınca güncellenir (800 px'te %115 hero'yu tek sözcüklük sütuna sıkıştırıyordu).
    assert!(
        apply.contains("innerWidth"),
        "ölçek pencere genişliğiyle sınırlanmalı"
    );
    assert!(
        APP_JS.contains("addEventListener('resize', () => applyUiScale(")
            || APP_JS.contains("addEventListener('resize', renderUiScale"),
        "pencere boyutu değişince ölçek yeniden hesaplanır"
    );
    let startup = js_function_body(APP_JS, "async function loadInitialPreferences(");
    assert!(
        startup.contains("applyUiScale("),
        "açılışta kayıtlı boyut uygulanır"
    );
    assert!(
        APP_JS.contains("uiScalePercent:"),
        "Ayarlar kaydı boyutu gönderir"
    );
}

#[test]
fn static_text_makes_no_claims_the_app_cannot_measure() {
    // Uygulama güvenliği ya da optimizasyonu ölçmez; hiçbir şey "canlı" değildir (tarama
    // düğmeyle başlar); "güvenle" cümleleri ek garanti ima eder; boş tarama "tertemiz" demez.
    for claim in [
        "Mac'iniz güvende",
        "optimize edilmiş",
        ">CANLI<",
        "Canlı Tarama",
        "Güvenle Temizlenebilir",
        "güvenle temizleyin",
        "güvenle yönetin",
    ] {
        assert!(
            !INDEX_HTML.contains(claim),
            "index.html '{claim}' iddiası taşımamalı"
        );
    }
    assert!(!APP_JS.contains("tertemiz"), "boş sonuç 'tertemiz' demez");
}

#[test]
fn overview_hero_text_follows_the_real_state() {
    // Robot cümlesi ve alt başlık sabit değildir: tarama sürerken, sonuç varken ve sonuç
    // yokken farklı, doğru bir şey söyler.
    assert!(INDEX_HTML.contains("id=\"heroSubtitle\""));
    let setter = js_function_body(APP_JS, "function setOverviewHero(");
    assert!(setter.contains("robotQuote") && setter.contains("heroSubtitle"));
    let scan = js_function_body(APP_JS, "async function runOverviewScan(");
    assert!(
        scan.contains("Taranıyor"),
        "tarama sürerken robot 'Hazırım' demez"
    );
    assert!(
        scan.contains("totalBytes > 0"),
        "sonuç yokken 'temizlenebilir dosya hazır' denmez"
    );
    assert!(
        scan.contains("OVERVIEW_IDLE_HERO"),
        "başarısız taramada ilk metne dönülür"
    );
}

#[test]
fn a_full_disk_gets_written_advice_not_only_a_red_bar() {
    assert!(INDEX_HTML.contains("id=\"diskFullNotice\""));
    let at = INDEX_HTML.find("id=\"diskFullNotice\"").unwrap();
    let notice = &INDEX_HTML[at..at + INDEX_HTML[at..].find("</div>").unwrap()];
    assert!(
        notice.contains("data-goto-diskmap"),
        "Disk Haritası'na giden düğme"
    );
    let update = js_function_body(APP_JS, "function updateDiskFullNotice(");
    assert!(update.contains("cachedDiskWarningPercent"));
    assert!(update.contains("Yer açmak için"));
    assert!(
        APP_JS.matches("updateDiskFullNotice(").count() >= 2,
        "tanım + ölçüm yenilenince çağrı"
    );
    let shortcut = js_function_body(APP_JS, "function initDiskMapShortcut(");
    assert!(
        shortcut.contains("[data-goto-diskmap]") && shortcut.contains("switchView('disk-haritasi'")
    );
}

#[test]
fn quick_clean_sends_its_scan_id_and_handles_a_replaced_scan() {
    // Genel Bakış ile Hızlı Temizlik tek küresel tarama durumunu paylaşır; her ekran kendi
    // taramasının kimliğini gönderir, arka uç başka ekran yeniden taradıysa reddeder.
    let invocations: Vec<&str> = APP_JS
        .lines()
        .filter(|line| line.contains("'perform_quick_clean'"))
        .collect();
    assert_eq!(invocations.len(), 2, "Genel Bakış ve Hızlı Temizlik");
    for line in invocations {
        assert!(line.contains("stateId"), "kimlik gönderilmeli: {line}");
    }
    assert!(APP_JS.contains("overviewScanStateId = scan.stateId"));
    assert!(APP_JS.contains("qcScanStateId = scan.stateId"));

    // Rust sabiti ile arayüz öneki aynı metin.
    let prefix = "Tarama sonuçları güncel değil";
    assert!(
        APP_JS.contains(&format!("const STALE_SCAN_PREFIX = '{prefix}'")),
        "arayüz öneki tanımlı"
    );
    assert!(
        QUICK_RS.contains("pub const STALE_SCAN: &str")
            && QUICK_RS.contains(&format!("\"{prefix}: ")),
        "Rust sabiti aynı önekle başlar"
    );
    assert_eq!(
        APP_JS.matches("if (isScanGone(res))").count(),
        2,
        "iki ekran da kaybolan taramada boş duruma döner"
    );
    let helper = js_function_body(APP_JS, "function isScanGone(");
    assert!(helper.contains("STALE_SCAN_PREFIX"));
    assert!(helper.contains("Önce tarama yapılmalıdır"));
}

/// P19-B2: aynı paket kimlikli başka kopya kuruluysa kalıntılar silinmez; tarama bunu
/// `issues` içinde söyler ve kaldırma penceresi onaydan önce gösterir (silinmeden sonra değil).
#[test]
fn leftover_modal_shows_the_scan_issues_before_the_confirmation() {
    let flow = js_function_body(APP_JS, "async function uninstallWithLeftovers(");
    assert!(
        flow.contains("issues: scan.data.issues"),
        "tarama sorunları pencereye geçmeli"
    );
    let modal = js_function_body(APP_JS, "function showLeftoverModal(");
    assert!(
        modal.contains("leftovers.issues"),
        "pencere tarama sorunlarını özetin yanında göstermeli"
    );
}

/// P18-B1: bozuk ya da aralık dışı ayar dosyası Ayarlar'a sessizce varsayılan olarak yansımaz;
/// ekran nedeni gösterir (Kaydet bozuk dosyayı yedekler).
#[test]
fn settings_screen_shows_the_preferences_file_issue() {
    let body = js_function_body(APP_JS, "async function initSettingsControls(");
    let at = body
        .find("currentPrefs.issue")
        .expect("ayar dosyası sorunu okunmalı");
    assert!(
        body[at..].contains("settingsFileIssue"),
        "sorun Ayarlar ekranındaki kalıcı bantta gösterilmeli (başka ekrana kenetlenen satır içi uyarıda değil)"
    );
    let band = opening_tag(INDEX_HTML, "settingsFileIssue");
    assert!(
        band.contains("role=\"alert\"") && band.contains("hidden"),
        "{band}"
    );
    assert!(
        pane_body(INDEX_HTML, "view-ayarlar").contains("id=\"settingsFileIssue\""),
        "bant Ayarlar bölmesinde olmalı"
    );
    assert!(
        body.contains("fileIssue.hidden = true"),
        "başarılı kayıttan sonra (dosya onarıldı) bant kapanmalı"
    );
}

/// P18-B7: İstatistikler ekranı kayıtları silebilir; silme ayrı onaydan geçer ve geri alınamaz
/// uyarısını taşır (defter bozuksa tek onarım yolu da budur).
#[test]
fn statistics_screen_erases_the_records_only_after_a_confirmation() {
    let pane = pane_body(INDEX_HTML, "view-istatistikler");
    let button = opening_tag(pane, "statsResetBtn");
    assert!(button.contains("type=\"button\""), "{button}");
    let after = &pane[pane.find("id=\"statsResetBtn\"").unwrap()..];
    assert!(
        after[..after.find("</button>").unwrap()].contains("Kayıtları sil"),
        "düğme adı Rust iletilerindeki ad olmalı"
    );
    let flow = js_function_body(APP_JS, "async function resetStatistics(");
    let confirm = flow.find("showConfirmModal(").expect("onay penceresi şart");
    let invoke = flow.find("'reset_statistics'").expect("komut çağrılmalı");
    assert!(confirm < invoke, "silme onaydan sonra çalışmalı");
    assert!(flow.contains("geri alınamaz"), "uyarı metni şart");
    assert!(
        js_function_body(APP_JS, "function initStatisticsView(").contains("statsResetBtn"),
        "düğme bağlanmalı"
    );
}

/// P18-B3: defter okunamıyorsa İstatistikler ekranı sıfır göstermek yerine nedeni söyler.
#[test]
fn statistics_screen_says_why_the_ledger_cannot_be_read() {
    let pane = pane_body(INDEX_HTML, "view-istatistikler");
    let band = opening_tag(pane, "statsLoadError");
    assert!(
        band.contains("role=\"alert\"") && band.contains("hidden"),
        "{band}"
    );
    let fetch = js_function_body(APP_JS, "async function fetchStatisticsDetailed(");
    assert!(
        fetch.contains("getElementById('statsLoadError')"),
        "hata bandı bu işlevde yönetilmeli"
    );
    assert!(
        fetch.contains(".hidden = res.ok ||") && fetch.contains("ipcErrorMessage(res.error)"),
        "başarıda gizlenmeli, arka uç hatasında nedeni göstermeli"
    );
}

/// P18-B8: eski indirilenler günü ve büyük uygulama eşiği Ayarlar'dan düzenlenir; Derin Analiz
/// metni ve Uygulamalar listesi bu değerleri kullanır (sabit "30 gün" metni yok).
#[test]
fn age_and_large_app_thresholds_are_editable_and_shown() {
    let settings = pane_body(INDEX_HTML, "view-ayarlar");
    for (id, max) in [("prefClutterAgeDays", "3650"), ("prefLargeAppGb", "512")] {
        let tag = opening_tag(settings, id);
        assert!(
            tag.contains("type=\"number\"") && tag.contains("min=\"1\""),
            "{tag}"
        );
        assert!(tag.contains(&format!("max=\"{max}\"")), "{tag}");
    }
    let from = INDEX_HTML
        .find("id=\"deepIncludeDownloads\"")
        .expect("Derin Analiz kutusu");
    let deep = &INDEX_HTML[from..from + INDEX_HTML[from..].find("</label>").unwrap()];
    assert!(!deep.contains("30 günden"), "{deep}");
    assert!(deep.contains("deepDownloadsAgeDays"), "{deep}");
    assert!(INDEX_HTML.contains("id=\"deepDownloadsAgeDays\""));
    let setter = js_function_body(APP_JS, "function setDownloadsAge(");
    assert!(
        setter.contains("deepDownloadsAgeDays") && setter.contains("CATEGORY_INFO.Downloads.hint")
    );
    assert!(
        APP_JS.matches("setDownloadsAge(").count() >= 3,
        "tanım + açılış + kayıt sonrası"
    );
    let apps = js_function_body(APP_JS, "function renderAppsList(");
    assert!(
        apps.contains("app.large") && apps.contains("Büyük"),
        "liste büyük uygulamayı etiketler"
    );
    assert!(
        APP_JS.contains("prefLargeAppGb") && !APP_JS.contains("104857600"),
        "büyük uygulama eşiği formdan okunur, sabit 100 MB geçişi kalmaz"
    );
}

/// P16-B1/P18-B6: bir tıklama birden çok kategori satırı yazar ama tek işlemdir; "Son 30 gün"
/// işlem sayısı satır sayısı değil, ayrık işlem numarası sayısıdır (tüm zamanlarla tutarlı).
#[test]
fn statistics_count_operations_not_rows_in_the_30_day_range() {
    let body = js_function_body(APP_JS, "function updateStatisticsUI(");
    assert!(
        body.contains("countOperations(filtered)"),
        "30 günlük işlem sayısı ayrık işlem numaralarından hesaplanmalı"
    );
    assert!(
        !body.contains("statsFilterRange === '30' ? filtered.length"),
        "satır sayısı işlem sayısı değildir"
    );
    assert!(APP_JS.contains("countOperations") && APP_JS.contains("MacCareStatsLogic"));
}

/// P17-B7: dosya hatası olmayan bildirim (istatistik kaydedilemedi) `notes`ta gelir; arayüz onu
/// "N öğe taşınamadı" diye saymaz ama her temizlik sonucunun yanında gösterir.
#[test]
fn clean_results_show_the_report_notes_without_counting_them_as_failures() {
    let reader = js_function_body(APP_JS, "function readCleanReport(");
    assert!(reader.contains("report.notes"), "notes okunmalı");
    assert!(
        reader.contains("issues.length")
            && reader.contains("return { moved, freed, failed, issues, notes }"),
        "failed hâlâ yalnız dosya sorunlarından türer"
    );
    let helper = js_function_body(APP_JS, "function withNotes(");
    assert!(helper.contains("notes.join"), "{helper}");
    // Her temizlik akışının sonuç cümlesi notları taşır.
    for anchor in [
        "Temizlik tamamlandı: ${moved} öğe",
        "Hızlı temizlik tamamlandı:",
        "Tarayıcı temizliği tamamlandı:",
        "Kopyalar temizlendi:",
        "fotoğraf (${formatBytes(freed)})",
        "Çöp Sepeti boşaltıldı:",
        "${app.name} (${formatBytes(freed)})",
    ] {
        let at = APP_JS
            .find(anchor)
            .unwrap_or_else(|| panic!("{anchor} bulunamadı"));
        let skip = APP_JS[..at].chars().count().saturating_sub(260);
        let before: String = APP_JS[..at].chars().skip(skip).collect();
        assert!(before.contains("withNotes("), "{anchor}: not eklenmemiş");
    }
    assert!(
        DISKMAP_JS.contains("ui().withNotes("),
        "Disk Haritası da notları gösterir"
    );
    assert!(APP_JS.contains("withNotes,"), "köprüye açılmalı");
}

/// P16-B13 / P19-B7 / P19-B12: tarama `issues` listesi arayüzde görünür: okunamayan kök, profil ya da
/// klasör "0 B / tertemiz" diye kaybolmaz. Tek ortak işlev (`renderScanNotice`), Fotoğraflar'daki
/// `#photosNotice` kalıbı: ilk üç satır yazılır, kalanı sayılır.
#[test]
fn scan_issues_are_shown_on_every_scan_screen() {
    for (pane, id) in [
        ("view-genel-bakis", "overviewNotice"),
        ("view-hizli-temizlik", "qcNotice"),
        ("view-tarayici-temizligi", "browserNotice"),
        ("view-uygulamalar", "appsNotice"),
    ] {
        let body = pane_body(INDEX_HTML, pane);
        let band = opening_tag(body, id);
        assert!(
            band.contains("role=\"status\"") && band.contains("hidden"),
            "{id}: {band}"
        );
    }
    let render = js_function_body(APP_JS, "function renderScanNotice(");
    assert!(
        render.contains("hidden") && render.contains("slice(0, 3)"),
        "{render}"
    );
    for call in [
        "renderScanNotice('overviewNotice', scan.issues)",
        "renderScanNotice('qcNotice', scan.issues)",
        "renderScanNotice('appsNotice',",
    ] {
        assert!(APP_JS.contains(call), "{call} yok");
    }
    assert!(
        APP_JS.matches("renderScanNotice('browserNotice'").count() >= 2,
        "tarama + temizlik sonrası yenileme"
    );
}

/// Görünen metin, erişilebilir adın içinde geçer (WCAG 2.5.3 Label in Name; Sesli Denetim
/// "Seçilenleri Temizle" dediğinde düğme bulunur). `aria-hidden` simge yazıları görünen metin değil.
fn visible_text_of_buttons(html: &str) -> Vec<(String, String, String)> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(start) = html[from..].find("<button") {
        let start = from + start;
        let Some(open_end) = html[start..].find('>') else {
            break;
        };
        let open = &html[start..start + open_end + 1];
        let Some(close) = html[start..].find("</button>") else {
            break;
        };
        let inner = &html[start + open_end + 1..start + close];
        from = start + close + "</button>".len();
        let Some(label_at) = open.find("aria-label=\"") else {
            continue;
        };
        let label_rest = &open[label_at + "aria-label=\"".len()..];
        let label = &label_rest[..label_rest.find('"').unwrap_or(label_rest.len())];
        // aria-hidden öğeleri ve etiketleri çıkar.
        let mut text = String::new();
        let mut rest = inner;
        while let Some(tag) = rest.find('<') {
            text.push_str(&rest[..tag]);
            let tag_end = rest[tag..]
                .find('>')
                .map_or(rest.len(), |end| tag + end + 1);
            let tag_text = &rest[tag..tag_end];
            if tag_text.contains("aria-hidden=\"true\"") && !tag_text.ends_with("/>") {
                let name_end = tag_text[1..]
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .map_or(tag_text.len(), |n| n + 1);
                let name = &tag_text[1..name_end];
                let closing = format!("</{name}>");
                rest = &rest[rest[tag_end..]
                    .find(&closing)
                    .map_or(rest.len(), |at| tag_end + at + closing.len())..];
            } else {
                rest = &rest[tag_end..];
            }
        }
        text.push_str(rest);
        let visible = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let id = open
            .find("id=\"")
            .map(|at| {
                let r = &open[at + 4..];
                r[..r.find('"').unwrap_or(r.len())].to_owned()
            })
            .unwrap_or_default();
        if !visible.is_empty() {
            found.push((id, visible, label.to_owned()));
        }
    }
    found
}

#[test]
fn every_button_accessible_name_contains_its_visible_text() {
    let lower = |text: &str| text.to_lowercase().replace('İ', "i").replace('I', "ı");
    let offenders: Vec<String> = visible_text_of_buttons(INDEX_HTML)
        .into_iter()
        .filter(|(_, visible, label)| !lower(label).contains(&lower(visible)))
        .map(|(id, visible, label)| format!("#{id}: görünen {visible:?} ↔ ad {label:?}"))
        .collect();
    assert!(
        offenders.is_empty(),
        "{} düğme:\n{}",
        offenders.len(),
        offenders.join("\n")
    );
}

/// P14-E3: AGENTS.md "güvenli silmede SSD/APFS notu ve FileVault önerisi zorunludur": uygulama
/// kaldırma penceresi de ana onay penceresi gibi notu yalnız "Üzerine yazarak sil" seçiliyken gösterir ve
/// ekran okuyucuya tanımının parçası olarak bildirir.
#[test]
fn uninstall_dialog_shows_the_secure_delete_note_only_for_secure_delete() {
    let note = opening_tag(INDEX_HTML, "appLeftoverSecureNote");
    assert!(note.contains("hidden"), "{note}");
    let modal = js_function_body(APP_JS, "function showLeftoverModal(");
    assert!(
        modal.contains("appLeftoverSecureNote") && modal.contains("SECURE_DELETE_NOTE"),
        "not metni ana penceredekiyle aynı sabitten gelmeli"
    );
    assert!(
        modal.contains("secureNote.hidden = mode !== 'SecureDelete'"),
        "yalnız Üzerine yazarak sil seçiliyken görünmeli"
    );
    assert!(
        modal.contains("aria-describedby"),
        "görünen uyarılar pencerenin tanımına eklenmeli"
    );
    assert!(
        SECURE_NOTE_HAS_FILEVAULT
            .iter()
            .all(|word| APP_JS.contains(word)),
        "FileVault önerisi notta geçmeli"
    );
}

const SECURE_NOTE_HAS_FILEVAULT: [&str; 2] = ["SSD ve APFS", "FileVault"];

/// P18-B13: Ayarlar geçersiz sayıyı sessizce kelepçeleyip "başarıyla kaydedildi" demez: kaydetmeden
/// önce `validateForm` denetler, alan adı ve aralıkla söyler, kutuyu `aria-invalid` işaretler.
#[test]
fn settings_save_rejects_an_invalid_number_instead_of_clamping_it() {
    let init = js_function_body(APP_JS, "async function initSettingsControls(");
    let validate = init
        .find("validateForm(")
        .expect("kaydetmeden önce denetlenmeli");
    let save = init.find("'save_preferences'").expect("kaydetme çağrısı");
    assert!(validate < save, "denetim kaydetmeden önce olmalı");
    assert!(init.contains("aria-invalid"), "geçersiz kutu işaretlenmeli");
    assert!(
        !APP_JS.contains("parseBoundedInt("),
        "sessiz kelepçeleme (parseBoundedInt) kalmamalı"
    );
}

/// P18-B14: arka uç hatasında İstatistikler ekranı "yükleniyor…" yer tutucularında takılı kalmaz:
/// toplamlar "—", kırılım ve günlük "okunamadı" der (neden `#statsLoadError` bandında, tekrar
/// deneme "Yenile" düğmesinde).
#[test]
fn statistics_placeholders_do_not_claim_to_be_loading_after_a_backend_error() {
    let fetch = js_function_body(APP_JS, "async function fetchStatisticsDetailed(");
    assert!(
        fetch.contains("showStatisticsUnavailable("),
        "hata dalı yer tutucuları değiştirmeli"
    );
    let unavailable = js_function_body(APP_JS, "function showStatisticsUnavailable(");
    for needle in [
        "statsCleanedDisplay",
        "statsTasksDisplay",
        "statsBreakdown",
        "okunamadı",
    ] {
        assert!(unavailable.contains(needle), "{needle} yok: {unavailable}");
    }
}

/// P12-E6: "ne silinecek" şeffaflığı akışlar arasında eşit: Genel Bakış, Hızlı Temizlik ve Çöp'ü
/// boşalt onayları da boyut ve adet söyler (Tarayıcı, Çift Dosyalar, Fotoğraflar zaten söylüyordu).
#[test]
fn every_clean_confirmation_says_how_much_will_go() {
    let overview = js_function_body(APP_JS, "async function runOverviewClean(");
    let confirm = &overview[overview.find("showConfirmModal(").expect("onay")..];
    let confirm = &confirm[..confirm.find("});").unwrap()];
    assert!(
        confirm.contains("formatBytes("),
        "Genel Bakış onayı boyut söylemeli: {confirm}"
    );
    assert!(
        confirm.contains("öğe"),
        "Genel Bakış onayı adet söylemeli: {confirm}"
    );

    let at = APP_JS
        .find("title: 'Seçilen kategoriler temizlensin mi?'")
        .expect("Hızlı Temizlik onayı");
    let qc = &APP_JS[at..at + 700];
    assert!(
        qc.contains("formatBytes("),
        "Hızlı Temizlik onayı boyut söylemeli: {qc}"
    );

    let at = APP_JS
        .find("title: 'Çöp Sepeti boşaltılsın mı?'")
        .expect("Çöp'ü boşalt onayı");
    let trash = &APP_JS[at..at + 700];
    assert!(
        trash.contains("trashKnownBytes"),
        "ölçülmüşse Çöp boyutu onayda yazmalı: {trash}"
    );
}

/// P12-E7: ⌘A / "Tümünü seç" kişisel ev klasörlerini atlar ve bunu söyler.
#[test]
fn select_all_skips_personal_folders_and_says_so() {
    assert!(
        DISKMAP_LOGIC_JS.contains("skippedPersonal"),
        "mantık atlananı saymalı"
    );
    let describe = js_function_body(DISKMAP_JS, "function describeSelection(");
    assert!(
        describe.contains("skippedPersonal") && describe.contains("tek tek"),
        "kişisel klasörlerin atlandığı ve tek tek seçilebileceği söylenmeli: {describe}"
    );
}

/// P14-E1 / places.sqlite: Firefox'ta geçmiş ve yer imleri aynı dosyadadır (`places.sqlite`). "Tümünü seç" onu
/// toplu seçime katmaz (yer imi kaybı elle ve bilerek seçilir) ve onay penceresi bunu açıkça söyler.
#[test]
fn firefox_history_shares_a_file_with_bookmarks_and_is_never_bulk_selected() {
    assert!(
        opening_tag(INDEX_HTML, "firefoxCheckHistory").contains("data-bookmarks=\"1\""),
        "Firefox geçmiş kutusu yer imi dosyasını işaretlemeli"
    );
    let bulk = js_function_body(APP_JS, "function browserSelectableBoxes(");
    assert!(
        bulk.contains("dataset.bookmarks"),
        "toplu seçim yer imi dosyasını atlamalı: {bulk}"
    );
    assert!(
        APP_JS.contains("yer imleriniz de"),
        "onay penceresi yer imlerinin de gideceğini söylemeli"
    );
}

/// P12-E9 / E19: kullanıcının kendi iptali ve Vazgeç kırmızı hata değildir. `info` bandının kendi biçimi vardır
/// (açık ve koyu), Disk Haritası iptali ortak yoldan gider, izin verilmedi sessiz kalmaz.
#[test]
fn cancel_and_declined_permission_show_an_info_band_not_an_error() {
    assert!(INDEX_HTML.contains(".maccare-inline-alert.alert-info"));
    assert!(INDEX_HTML.contains("html.dark .maccare-inline-alert.alert-info"));
    let alert = js_function_body(include_str!("../ui/app.js"), "function showInlineAlert(");
    assert!(
        alert.contains("alert-info"),
        "info türü kendi sınıfını almalı"
    );
    assert!(
        alert.contains("'info'"),
        "info türü kendi simgesini/rolünü almalı"
    );
    assert!(
        !DISKMAP_JS.contains("showResultMotion(trigger, false, 'Tarama iptal edildi')"),
        "Disk Haritası iptali kırmızı hata olarak gösterilmemeli"
    );
    assert!(APP_JS.contains("function showPermissionDeclined("));
    assert!(
        APP_JS.matches("showPermissionDeclined(").count() >= 4,
        "üç izin kapılı akış Vazgeç'te bilgi bandı göstermeli"
    );
    // İzin penceresi kapanınca odak gövdeye düşerse başlığa kurtarılır.
    let request = js_function_body(APP_JS, "function requestPermission(");
    assert!(request.contains("rescueFocus("), "{request}");
}

/// P12-E12: "Seçimi kaldır" yalnız güvenli kutuları değil ekrandaki tüm seçimi kaldırır; Genel Bakış kişisel
/// kategorilerin işaretini de kaldırır.
#[test]
fn clearing_a_bulk_selection_clears_every_checked_box() {
    let bind = js_function_body(APP_JS, "function bindSelectAll(");
    assert!(
        bind.contains("clearBoxes"),
        "temizleme kümesi ayrı verilebilmeli: {bind}"
    );
    assert!(
        APP_JS.contains(
            "bindSelectAll('overviewSelectAllBtn', overviewSelectableBoxes, overviewAllBoxes)"
        ),
        "Genel Bakış kişisel seçimi de temizlemeli"
    );
}

/// P12-E6: Hızlı Temizlik sonucu da Genel Bakış gibi her kategorinin dosyalarını "Dosyaları gör" ile listeler;
/// onaydan önce neyin gideceği görülebilir.
#[test]
fn quick_clean_cards_list_their_files() {
    let render = js_function_body(APP_JS, "function renderQcResults(");
    assert!(render.contains("scan.items"), "{render}");
    assert!(render.contains("bindQuickFiles("), "{render}");
    assert!(js_function_body(APP_JS, "function bindQuickFiles(").contains("overviewItemListHtml("));
    assert!(render.contains("data-qc-files"), "{render}");
}

fn css_block<'a>(source: &'a str, selector: &str) -> &'a str {
    let start = source
        .find(selector)
        .unwrap_or_else(|| panic!("{selector} kuralı olmalı"));
    let end = source[start..].find('}').expect("kural kapanışı");
    &source[start..start + end]
}

/// P13-E4: sürekli nabız yok (yıkıcı CTA'yı sürekli oynatıyordu, Fotoğraflar çağrısı ölüydü).
#[test]
fn no_call_to_action_pulses_forever() {
    assert!(!APP_JS.contains("syncCtaPulse"), "nabız işlevi kalmamalı");
    assert!(
        !INDEX_HTML.contains(".btn-pulse"),
        ".btn-pulse kuralı kalmamalı"
    );
    assert!(!INDEX_HTML.contains("btnPulseGlow"));
}

/// P13-E5: gölgeli düğmenin dönüş geçişi çıkışta da vardır (yalnız :hover içinde olursa geri dönüş anında atlar).
#[test]
fn shadowed_buttons_animate_back_on_hover_exit() {
    let base = css_block(
        INDEX_HTML,
        "button[class*=\"shadow-[\"]:not([class*=\"hover:\"]) {",
    );
    assert!(base.contains("transition: transform"), "{base}");
}

/// P13-E6: Başlangıç anahtarı işlem sırasında soluklaşıp odağı yitirmez; knob kayar (yerinde güncellenir, liste
/// yeniden kurulmaz).
#[test]
fn startup_switch_updates_in_place_and_keeps_focus() {
    let toggle = js_function_body(APP_JS, "async function toggleStartupItem(");
    assert!(!toggle.contains("button.disabled = true"), "{toggle}");
    assert!(toggle.contains("paintStartupSwitch("), "{toggle}");
    assert!(!toggle.contains("renderStartupList()"), "{toggle}");
    assert!(INDEX_HTML.contains(".maccare-switch[aria-busy=\"true\"]"));
}

/// P13-E7: Disk Haritası yalnız ilk yüklemede kademeli kurulur; klasöre inişte anında çizilir.
#[test]
fn disk_map_staggers_only_on_the_first_load() {
    assert!(DISKMAP_JS.contains("function renderAll(animate = false)"));
    assert!(DISKMAP_JS.contains("renderTreemap(animate)"));
    assert!(DISKMAP_JS.contains("loadNode([], CHILD_LIMIT, true)"));
}

/// P13-E8: pencere açıkken arka plan kapalıdır (`inert`) ve sayfa kaymaz; kapanışta odak geri verilmeden önce açılır.
#[test]
fn open_dialogs_lock_the_page_behind_them() {
    assert!(APP_JS.contains("function lockBackground("));
    assert!(INDEX_HTML.contains("html.modal-open"));
    let close = js_function_body(APP_JS, "function closeModal(");
    let unlock = close
        .find("lockBackground(false)")
        .expect("kapanışta açılmalı");
    let refocus = close.find(".focus").expect("odak geri verilmeli");
    assert!(
        unlock < refocus,
        "inert, odak geri verilmeden önce kalkmalı"
    );
    let show = js_function_body(APP_JS, "function showConfirmModal(");
    assert!(show.contains("lockBackground(true)"));
    assert!(js_function_body(APP_JS, "function requestPermission(").contains("lockBackground("));
}

/// P13-E9/E10: sistem "hareketi azalt" açıkken Ayarlar bunu söyler; uygulama açıkken sistem ayarı değişirse izlenir.
#[test]
fn the_os_reduce_motion_setting_is_shown_and_followed() {
    assert!(APP_JS.contains("Sistem ayarınız hareketi zaten azaltıyor"));
    assert!(
        APP_JS.contains("matchMedia('(prefers-reduced-motion: reduce)').addEventListener('change'"),
        "ortam sorgusu değişimi dinlenmeli"
    );
}

/// P13-E12: Disk Haritası seçim özeti, açık klasörün dışında kalan seçili öğeleri de söyler.
#[test]
fn disk_map_selection_summary_counts_items_outside_the_open_folder() {
    let render = js_function_body(DISKMAP_JS, "function renderSelection(");
    assert!(render.contains("selectionOutside("), "{render}");
    assert!(render.contains("bu klasörün dışında"), "{render}");
}

/// P13-E13: sistem ölçümü gizli pencerede yoklanmaz.
#[test]
fn live_system_metrics_pause_while_the_window_is_hidden() {
    let live = js_function_body(APP_JS, "function initLiveSystemMetrics(");
    assert!(live.contains("visibilityState"), "{live}");
}

/// P13-E15: tema geçişi tüm öğelere (≈1700) değil yüzeylere uygulanır.
#[test]
fn theme_transition_is_scoped_to_surfaces() {
    assert!(!INDEX_HTML.contains(".theme-transitioning *"));
    assert!(INDEX_HTML.contains(".theme-transitioning .bg-surface-container-lowest"));
}

/// P13-E16: treemap ipucu rol taşır ve klavye odağında da görünür.
#[test]
fn disk_map_tooltip_has_a_role_and_follows_keyboard_focus() {
    assert!(opening_tag(INDEX_HTML, "dmTooltip").contains("role=\"tooltip\""));
    let at = DISKMAP_JS
        .find("addEventListener('focusin'")
        .expect("focusin dinleyicisi");
    let handler = &DISKMAP_JS[at..at + DISKMAP_JS[at..].find("});").unwrap()];
    assert!(handler.contains("showTooltip("), "{handler}");
}

/// P13-E11 / P11-E17: onay damgası alt başlığa binmez (kendi dikey boşluğu vardır) ve Çift Dosyalar taraması da damga alır.
#[test]
fn the_stamp_has_its_own_room_and_duplicates_get_one() {
    assert!(css_block(INDEX_HTML, ".maccare-stamp-badge {").contains("margin"));
    let scan = js_function_body(APP_JS, "async function runDuplicateScan(");
    assert!(scan.contains("applyStampEffect"), "{scan}");
}

/// P11-E4: kırmızı yalnız tehlikededir; dekoratif simgelerde, nötr değerlerde ve "Açılamadı" rozetinde kullanılmaz.
#[test]
fn red_is_reserved_for_danger_not_decoration_or_neutral_values() {
    assert!(
        !INDEX_HTML.contains("material-symbols-outlined text-primary"),
        "dekoratif simgeler kırmızı olmamalı"
    );
    for id in ["overviewCleanableTotal", "statsBreakdownTotal"] {
        assert!(
            !opening_tag(INDEX_HTML, id).contains("text-primary"),
            "{id} nötr değer, kırmızı olmamalı"
        );
    }
    for piece in INDEX_HTML.split("<span class=\"browser-size-label").skip(1) {
        let tag = &piece[..piece.find('>').unwrap()];
        assert!(
            !tag.contains("text-primary"),
            "boyut etiketi kırmızı: {tag}"
        );
    }
    for piece in INDEX_HTML
        .split("<span class=\"browser-locked-badge")
        .skip(1)
    {
        let tag = &piece[..piece.find('>').unwrap()];
        assert!(
            !tag.contains("text-error") && !tag.contains("bg-error-container"),
            "açılamayan dosya rozeti hata kırmızısı değil: {tag}"
        );
    }
    let history_row = APP_JS
        .lines()
        .find(|line| line.contains("formatBytes(item.bytes)"))
        .expect("günlük satırı");
    assert!(!history_row.contains("text-primary"), "{history_row}");
}

/// P11-E6/E7/E8/E9/E10/E18: Disk Haritası renk dili tek anlamlı, okunur ve seçim her yerde aynı.
#[test]
fn disk_map_colours_text_and_tabs_are_consistent() {
    // Mercan "tamamlandı" damgası ve seçim işareti değil; seçim işareti listedeki gibi teal.
    assert!(!css_block(INDEX_HTML, ".maccare-stamp-badge {").contains("--motion-coral"));
    assert!(
        !DISKMAP_JS.contains("<circle cx=\"9\" cy=\"9\" r=\"9\" fill=\"#FF6B6B\""),
        "seçim işareti mercan olmamalı"
    );
    // Hover tür rengini silmez.
    assert!(
        !css_block(
            INDEX_HTML,
            ".dm-tile:hover .dm-tile-bg, .dm-tile.is-hover .dm-tile-bg {"
        )
        .contains("fill:")
    );
    // Paketlenmemiş yazı tipi ve soluk boyut yazısı yok.
    let name = css_block(INDEX_HTML, ".dm-nm {");
    let size = css_block(INDEX_HTML, ".dm-sz {");
    assert!(
        !name.contains("Inter") && !size.contains("Inter"),
        "{name} {size}"
    );
    assert!(!size.contains("opacity"), "{size}");
    // Korunan karo kesikli çerçeve alır.
    assert!(INDEX_HTML.contains(".dm-tile.is-protected .dm-tile-bg"));
    // Sekme seçilince hover/soluk kenarlık sınıfları da çevrilir.
    let tabs = js_function_body(DISKMAP_JS, "function renderTabs(");
    assert!(
        tabs.contains("hover:bg-canvas-soft") && tabs.contains("border-ink/30"),
        "{tabs}"
    );
    // Çıplak "~" yerine okunur kök adı.
    let crumb = js_function_body(DISKMAP_JS, "function renderBreadcrumb(");
    assert!(crumb.contains("Ev klasörü"), "{crumb}");
}

/// P11-E12/E14/E21/E22: ikincil düğme ikincil görünür, çubuklar sahte dolgu taşımaz, menü 2 px kaymaz, pencere
/// konumu sabit ve ayrıntılar monospace değildir.
#[test]
fn small_visual_inconsistencies_are_gone() {
    assert!(!opening_tag(INDEX_HTML, "trashOpenBtn").contains("bg-primary-container"));
    assert!(
        !APP_JS.contains("Math.max(5,"),
        "çubuklar %5'e yükseltilmemeli"
    );
    let tone = js_function_body(APP_JS, "function applyDiskFillTone(");
    assert!(
        !tone.contains("bg-primary-container"),
        "normal doluluk mercan olmamalı: {tone}"
    );
    for id in ["ssdBarFill", "sysSsdBar"] {
        assert!(
            !opening_tag(INDEX_HTML, id).contains("bg-primary-container"),
            "{id}"
        );
    }
    let nav = APP_JS
        .find("const INACTIVE_NAV_CLASSES")
        .expect("pasif nav sınıfları");
    let inactive = APP_JS[nav..].split(']').next().unwrap();
    assert!(
        !inactive.contains("'border',") && !inactive.contains("'border-2'"),
        "kenarlık kalınlığı işaretlemede sabittir (etkin/pasif aynı): {inactive}"
    );
    assert!(!INDEX_HTML.contains("border border-transparent"));
    assert!(opening_tag(INDEX_HTML, "confirmModal").contains("items-start"));
    assert!(opening_tag(INDEX_HTML, "appLeftoverModal").contains("items-start"));
    assert!(!opening_tag(INDEX_HTML, "modalDetails").contains("font-mono"));
    // Kırılım kartları büyükten küçüğe ve payıyla.
    let stats = js_function_body(APP_JS, "function updateStatisticsUI(");
    assert!(stats.contains(".sort("), "kırılım sıralı olmalı");
    assert!(
        stats.contains("formatPercent("),
        "kırılım payı yüzdeyle yazılmalı"
    );
}

/// P15-E10: onay penceresinin düğme satırı kısa pencerede de görünür (yapışkan alt şerit).
#[test]
fn dialog_buttons_stay_reachable_in_short_windows() {
    let block = css_block(INDEX_HTML, "#modalCard > .maccare-modal-actions");
    assert!(
        block.contains("position: sticky") && block.contains("bottom: 0"),
        "{block}"
    );
    let cancel_at = INDEX_HTML.find("id=\"modalCancelBtn\"").unwrap();
    let row = &INDEX_HTML[..cancel_at];
    let row = &row[row.rfind("<div").unwrap()..];
    assert!(row.contains("maccare-modal-actions"), "{row}");
    let leftover_at = INDEX_HTML.find("id=\"appLeftoverCancel\"").unwrap();
    let row = &INDEX_HTML[..leftover_at];
    let row = &row[row.rfind("<div").unwrap()..];
    assert!(row.contains("maccare-modal-actions"), "{row}");
}

/// `<style id="maccare-dark">` bloğunun içeriği.
fn dark_block() -> &'static str {
    let start = INDEX_HTML
        .find("<style id=\"maccare-dark\">")
        .expect("koyu tema bloğu");
    let end = INDEX_HTML[start..].find("</style>").unwrap();
    &INDEX_HTML[start..start + end]
}

/// `html.dark .<sınıf>` seçicilerinden Tailwind yardımcı sınıfı adları (kaçışlar çözülmüş).
fn dark_utility_classes() -> Vec<String> {
    let mut found = Vec::new();
    // CSS açıklamalarını ayıkla: kuralın önündeki açıklama seçiciyi gizlemesin.
    let mut css = String::new();
    let mut rest = dark_block();
    while let Some(start) = rest.find("/*") {
        css.push_str(&rest[..start]);
        rest = &rest[rest[start..]
            .find("*/")
            .map_or(rest.len(), |e| start + e + 2)..];
    }
    css.push_str(rest);
    for rule in css.split('}') {
        let selectors = rule.split('{').next().unwrap_or("");
        for selector in selectors.split(',') {
            let Some(rest) = selector.trim().strip_prefix("html.dark .") else {
                continue;
            };
            let mut name = String::new();
            let mut chars = rest.chars();
            while let Some(c) = chars.next() {
                match c {
                    '\\' => name.extend(chars.next()),
                    ' ' | '.' | '>' | '~' | '{' => break,
                    ':' => {
                        // `:hover` sözde sınıfı ad dışıdır; `hover\:bg-…` ise adın parçasıdır (kaçışlı).
                        break;
                    }
                    c => name.push(c),
                }
            }
            if ["hover:", "bg-", "text-", "border-", "divide-", "shadow-"]
                .iter()
                .any(|p| name.starts_with(p))
            {
                found.push(name);
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

/// P15-E9: koyu temada hiçbir yamanın hedefi olmayan (kullanılmayan) sınıf kuralı yoktur.
#[test]
fn dark_theme_has_no_patches_for_classes_that_never_appear() {
    // Biçim bloklarını (CSS açıklamaları sınıf adı anabilir) ayıkla: yalnız işaretleme ve betikler sayılır.
    let mut markup = String::new();
    let mut rest = INDEX_HTML;
    while let Some(start) = rest.find("<style") {
        markup.push_str(&rest[..start]);
        let end = rest[start..]
            .find("</style>")
            .map_or(rest.len(), |e| start + e + 8);
        rest = &rest[end..];
    }
    markup.push_str(rest);
    let usage = format!("{markup}\n{APP_JS}\n{DISKMAP_JS}");
    let dead: Vec<String> = dark_utility_classes()
        .into_iter()
        .filter(|class| {
            !usage.match_indices(class.as_str()).any(|(at, _)| {
                let before = usage[..at].chars().next_back();
                let after = usage[at + class.len()..].chars().next();
                !before.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == ':')
                    && !after.is_some_and(|c| c.is_alphanumeric() || c == '-' || c == '/')
            })
        })
        .collect();
    assert!(dead.is_empty(), "kullanılmayan koyu yamalar: {dead:?}");
}

/// P15-E9/G5: yüzey, zemin, mürekkep ve durum renkleri belirteçtir (`--c-*`); koyu tema değişken takasıdır.
#[test]
fn surface_and_text_colours_are_tokens_swapped_by_the_dark_theme() {
    let config = include_str!("../ui/tw.config.js");
    for (key, token) in [
        ("canvas", "canvas"),
        ("canvas-soft", "canvas-soft"),
        ("canvas-hover", "canvas-hover"),
        ("canvas-bar", "canvas-bar"),
        ("backdrop", "backdrop"),
        ("ink", "ink"),
        ("surface-container-lowest", "surface-lowest"),
        ("surface-container-high", "surface-high"),
        ("surface-container-low", "surface-low"),
        ("surface-container", "surface"),
        ("on-surface", "on-surface"),
        ("on-surface-variant", "on-surface-variant"),
        ("secondary", "secondary"),
        ("primary", "primary"),
        ("tertiary-container", "tertiary-container"),
        ("primary-container", "primary-container"),
        ("secondary-fixed", "secondary-fixed"),
        ("secondary-container", "secondary-container"),
        ("tertiary-fixed", "tertiary-fixed"),
        ("tertiary-tint", "tertiary-tint"),
        ("error-container", "error-container"),
    ] {
        assert!(
            config.contains(&format!(
                "\"{key}\": \"rgb(var(--c-{token}) / <alpha-value>)\""
            )),
            "tw.config.js {key} belirteç olmalı"
        );
    }
    // Belirteçle sürülen sınıflar için ayrı koyu yama kuralı kalmaz.
    let classes = dark_utility_classes();
    for gone in [
        "bg-[#FFF8EC]",
        "bg-[#FFF8EC]/90",
        "hover:bg-[#FFF8EC]",
        "hover:bg-[#FFF4DC]",
        "bg-[#141c29]/60",
        "border-[#2C3442]",
        "hover:border-[#2C3442]",
        "border-[#2C3442]/10",
        "border-[#2C3442]/20",
        "border-[#2C3442]/30",
        "divide-[#2C3442]/10",
        "shadow-[1px_1px_0px_#2C3442]",
        "shadow-[2px_2px_0px_#2C3442]",
        "shadow-[3px_3px_0px_#2C3442]",
        "shadow-[4px_4px_0px_#2C3442]",
        "shadow-[6px_6px_0px_#2C3442]",
        "hover:shadow-[1px_1px_0px_#2C3442]",
        "bg-surface-container-lowest",
        "bg-surface-container-high",
        "bg-surface-container-low",
        "bg-surface-container",
        "hover:bg-surface-container-high",
        "hover:bg-surface-container-low",
        "text-on-surface",
        "hover:text-on-surface",
        "text-on-surface-variant",
        "text-secondary",
        "text-primary",
        "text-tertiary-container",
        "bg-error-container/40",
        "hover:bg-error-container",
        "bg-secondary-container/40",
        "bg-primary-container/30",
    ] {
        assert!(
            !classes.contains(&gone.to_string()),
            "{gone} için koyu yama kalmamalı"
        );
    }
}

/// P15-E9: koyu yamaların sayısı gerilemez (kademeli düşürme; aşağı çekmek serbest).
#[test]
fn dark_theme_patch_count_does_not_grow() {
    let block = dark_block();
    let rules = block.matches("html.dark").count();
    let important = block.matches("!important").count();
    assert!(rules <= 6, "html.dark kuralı sayısı arttı: {rules}");
    assert_eq!(important, 0, "koyu !important sayısı arttı: {important}");
}

/// Belirteçli metin renkleri aynı öğede çakışmaz (kaynak sırası belirsizdi: koyu yama `!important` ile çözüyordu).
#[test]
fn no_element_carries_two_token_text_colours() {
    const TEXT: [&str; 5] = [
        "text-on-surface",
        "text-on-surface-variant",
        "text-secondary",
        "text-primary",
        "text-tertiary-container",
    ];
    let sources = [
        ("index.html", INDEX_HTML),
        ("app.js", APP_JS),
        ("diskmap.js", DISKMAP_JS),
    ];
    let mut clashes = Vec::new();
    for (name, source) in sources {
        for piece in source.split("class=\"").skip(1) {
            let classes = &piece[..piece.find('"').unwrap_or(0)];
            let hits: Vec<&&str> = TEXT
                .iter()
                .filter(|t| classes.split_whitespace().any(|c| c == **t))
                .collect();
            if hits.len() > 1 {
                clashes.push(format!("{name}: {hits:?} — {classes}"));
            }
        }
    }
    assert!(
        clashes.is_empty(),
        "{} çakışma:\n{}",
        clashes.len(),
        clashes.join("\n")
    );
}

/// AGENTS.md / WCAG 2.5.8: her onay kutusu ve radyo düğmesi en az 24×24 px (`w-6 h-6`).
#[test]
fn every_checkbox_and_radio_is_at_least_24_px() {
    let mut small = Vec::new();
    for (name, source) in [
        ("index.html", INDEX_HTML),
        ("app.js", APP_JS),
        ("diskmap.js", DISKMAP_JS),
    ] {
        for piece in source.split("<input").skip(1) {
            let tag = &piece[..piece.find('>').unwrap_or(0)];
            let is_toggle = tag.contains("type=\"checkbox\"") || tag.contains("type=\"radio\"");
            if is_toggle && !tag.contains("w-6 h-6") {
                small.push(format!("{name}: <input{tag}"));
            }
        }
    }
    assert!(
        small.is_empty(),
        "{} küçük hedef:\n{}",
        small.len(),
        small.join("\n")
    );
}

/// Plan 2027-01-01: tanınan klasörler birim özetinden sonra, haritadan önce, kapalı bir bölümde durur. Komut yalnız
/// kopyalanır; toplu seçim, sayısı ve onay uyarısı aynı listeyi kullanır; temizlikten sonra liste tazelenir.
#[test]
fn disk_map_names_known_folders_without_running_their_tools() {
    let pane = pane_body(INDEX_HTML, "view-disk-haritasi");
    let results = element_with_attr(pane, "data-scan-results");
    let panel = opening_tag(INDEX_HTML, "dmKnownPanel");
    assert!(
        panel.starts_with("<details") && panel.contains(" hidden") && !panel.contains(" open"),
        "{panel}"
    );
    let at = |id: &str| {
        results
            .find(&format!("id=\"{id}\""))
            .unwrap_or_else(|| panic!("{id} sonuç içinde"))
    };
    assert!(at("dmSpacePanel") < at("dmKnownPanel") && at("dmKnownPanel") < at("dmBreadcrumb"));
    assert!(results.contains("MacCare bu komutları çalıştırmaz"));

    let copy = js_function_body(DISKMAP_JS, "async function copyCommand(");
    assert!(!copy.contains("invokeTauri"), "komut yalnız panoya gider");
    assert!(copy.contains("navigator.clipboard.writeText"));
    assert!(copy.contains("Kopyalanamadı"), "başarısızlık söylenir");
    assert!(
        js_function_body(DISKMAP_JS, "function placeHtml(").contains("'<li><section "),
        "uyarı bandı en yakın section'a konur: satırın içinde, düğmenin altında görünür"
    );

    let header = js_function_body(DISKMAP_JS, "function updateSelectAllUi(");
    assert!(
        header.contains("bulkSelectable("),
        "düğmedeki sayı ile seçilen öğeler aynı kuraldan gelir"
    );
    for call in [
        "selectAll(entries, state.writable, state.selection, state.places)",
        "rangeSelect(entries, anchor, index, state.writable, state.selection, state.places)",
        "selectionWarnings(entries, state.places)",
    ] {
        assert!(DISKMAP_JS.contains(call), "diskmap.js {call} içermeli");
    }
    // Liste üç yerde yenilenir: tarama, temizlik ve sıfırlama. Biri unutulursa bölüm, toplu seçim kuralı ve
    // onay uyarısı birlikte susar ya da eski taramayı anlatır.
    for (function, source) in [
        (
            "async function startScan(",
            "state.places = data.knownPlaces || [];",
        ),
        (
            "async function trashSelected(",
            "state.places = report.knownPlaces;",
        ),
        ("function resetResults(", "state.places = [];"),
    ] {
        let body = js_function_body(DISKMAP_JS, function);
        let set = body
            .find(source)
            .unwrap_or_else(|| panic!("{function} {source} içermeli"));
        assert!(body[set..].contains("renderPlaces();"), "{function}");
    }
    assert!(
        js_function_body(DISKMAP_JS, "function placeHtml(").contains("placeMeasured(place)"),
        "ölçülemeyen klasör haritada yoktur: gösterme düğmesi konmaz"
    );
    let show = js_function_body(DISKMAP_JS, "async function showPlace(");
    let redraw = show.find("showTab('folders')").expect("sekme çizilir");
    assert!(
        redraw < show.find("await drill(").unwrap(),
        "liste, sekmeyle birlikte yenilenir; yoksa tıklanan satır başka öğeyi seçer"
    );
}

/// Takas alanı diskte yer tutar ama hiçbir klasör taramasında görünmez: bellek kartı, disk dolu uyarısı ve Disk
/// Haritası'nın alan özeti onu adıyla söyler.
#[test]
fn swap_space_is_named_where_the_disk_is_explained() {
    assert!(element_with_attr(INDEX_HTML, "id=\"sysRamCard\"").contains("id=\"sysSwapSub\""));
    let meters = js_function_body(APP_JS, "function updateSysMonitorMeters(");
    assert!(meters.contains("sysSwapSub") && meters.contains("swapSentence("));
    assert!(js_function_body(APP_JS, "function updateDiskFullNotice(").contains("swapSentence("));
    assert_eq!(
        APP_JS.matches("swapDiskGb ?? ").count(),
        2,
        "canlı yoklama ve Yenile aynı değeri verir"
    );
    let space = js_function_body(DISKMAP_JS, "async function showSpace(");
    assert!(space.contains("swapLabel(r.swap, r.unaccounted)"));
}

/// Koyu temada parlak teal/sarı dolgunun üstündeki metni koyu mürekkebe sabitleyen kural yalnız `text-on-surface`
/// taşıyan öğede çalışır; rengi miras alan düğme ("Alan özetini göster") krem yazıyla okunmaz kalıyordu.
#[test]
fn bright_filled_buttons_name_their_text_colour() {
    for (start, _) in INDEX_HTML.match_indices("<button") {
        let tag = &INDEX_HTML[start..start + INDEX_HTML[start..].find('>').unwrap()];
        let Some((_, rest)) = tag.split_once("class=\"") else {
            continue;
        };
        let classes: Vec<&str> = rest[..rest.find('"').unwrap()].split_whitespace().collect();
        for fill in ["bg-secondary-fixed", "bg-tertiary-fixed"] {
            assert!(
                !classes.contains(&fill) || classes.contains(&"text-on-surface"),
                "{tag}"
            );
        }
    }
}

/// Yüksekliği sınırlı liste sütununda satır ve uyarı bandı sıkışıp metnini kesiyordu (bant 24 px, metin 60 px):
/// ikisi de küçülmez, liste kayar.
#[test]
fn disk_map_rows_and_notices_do_not_shrink_under_their_text() {
    let row = js_function_body(DISKMAP_JS, "function rowHtml(");
    assert!(row.contains("flex shrink-0 items-center"), "satır küçülmez");
    assert!(INDEX_HTML.contains(".dm-list-panel > .maccare-inline-alert { flex-shrink: 0; }"));
}
