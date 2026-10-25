//! Açılışta tema: pencere ilk boyanmadan önce kayıtlı görünüm seçimi sayfaya verilir. Eskiden tema
//! `DOMContentLoaded` sonrası `get_preferences` yanıtıyla uygulanıyordu ve koyu kullanıcı önce krem
//! kareler görüyordu (P15-E5). Seçim yine yalnız `~/Library/Application Support/MacCare` altındaki
//! tercih dosyasında durur; sayfaya sadece o anki değer veri olarak geçer.
use std::path::Path;

use crate::{persistence::LocalStore, theme::Appearance};

/// (kırmızı, yeşil, mavi, saydamlık)
pub(crate) type Rgba = (u8, u8, u8, u8);

/// Sayfanın koyu zemini (`html.dark body` in ui/index.html).
const DARK_PAGE: Rgba = (0x1B, 0x21, 0x2C, 0xFF);
/// Sayfanın açık zemini (ana alanın kremi, `bg-[#FFF8EC]`).
const LIGHT_PAGE: Rgba = (0xFF, 0xF8, 0xEC, 0xFF);

/// Kayıtlı görünüm seçimi; tercih yoksa ya da okunamıyorsa varsayılan (Açık).
pub(crate) fn appearance_for(home: &Path) -> Appearance {
    LocalStore::for_home(home)
        .map(|store| store.load_preferences().value.appearance)
        .unwrap_or_default()
}

/// `ui/theme-boot.js` bu veriyi okur. Yalnız bilinen üç değerden birinin Türkçe adı geçer
/// (`Appearance::title`): kullanıcı metni betiğe karışmaz.
pub(crate) fn data_script(appearance: Appearance) -> String {
    format!(
        r#"window.__MACCARE_BOOT__ = {{"appearance":"{}"}};"#,
        appearance.title()
    )
}

/// Koyu sayfa mı açılacak: `Koyu`, ya da `Sistem` ve işletim sistemi koyuysa.
pub(crate) fn is_dark(appearance: Appearance, system_is_dark: bool) -> bool {
    matches!(appearance, Appearance::Dark)
        || (matches!(appearance, Appearance::System) && system_is_dark)
}

/// Pencerenin web görünümü boyanmadan önceki zemini: sayfanın kendi zemin rengi.
pub(crate) fn window_color(dark: bool) -> Rgba {
    if dark { DARK_PAGE } else { LIGHT_PAGE }
}
