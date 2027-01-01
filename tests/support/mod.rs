//! Testlerin ortak yardımcıları.

use std::{fs, path::Path};

/// Geçici evin `~/Applications` klasörüne sahte bir uygulama kurar. `name` alt klasör içerebilir.
pub fn install_app(home: &Path, name: &str, bundle_id: &str) {
    let contents = home.join(format!("Applications/{name}.app/Contents"));
    let title = Path::new(name).file_name().unwrap().to_string_lossy();
    fs::create_dir_all(&contents).unwrap();
    fs::write(
        contents.join("Info.plist"),
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{bundle_id}</string>
<key>CFBundleName</key><string>{title}</string>
</dict></plist>"#
        ),
    )
    .unwrap();
}

/// `file` bir önbellek klasöründeyse o klasörün sahibini kurar: aynı adda sahte bir uygulama.
/// Sahipsiz klasör dosya dosya temizlenmez, ancak bütün olarak ve tek tek seçilerek gider.
pub fn own_cache_of(file: &Path) {
    let in_caches = |path: &&Path| {
        path.parent()
            .is_some_and(|parent| parent.ends_with("Library/Caches"))
    };
    let Some(folder) = file.ancestors().skip(1).find(in_caches) else {
        return;
    };
    let name = folder.file_name().unwrap().to_str().unwrap();
    assert!(
        name.chars().count() >= 4,
        "kısa ad hiçbir uygulamayla eşleşmez: {name}"
    );
    install_app(folder.ancestors().nth(3).unwrap(), name, "com.ornek.sahip");
}
