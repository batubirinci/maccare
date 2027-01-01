//! Arayüz metin kuralları (E4–E22, round-2 persona 14): hitap, terminoloji, yazım, sayı biçimi.
//! Her kural kaynak dosyalarındaki görünen metni tarar; açıklama satırları (`//`, `/*`, `*`) sayılmaz.

const INDEX_HTML: &str = include_str!("../ui/index.html");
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
);
const DISKMAP_JS: &str = include_str!("../ui/diskmap.js");
const SETTINGS_LOGIC_JS: &str = include_str!("../ui/settings-logic.js");
const STATS_LOGIC_JS: &str = include_str!("../ui/stats-logic.js");
const PERMISSION_LOGIC_JS: &str = include_str!("../ui/permission-logic.js");

fn sources() -> [(&'static str, &'static str); 6] {
    [
        ("index.html", INDEX_HTML),
        ("app.js", APP_JS),
        ("diskmap.js", DISKMAP_JS),
        ("settings-logic.js", SETTINGS_LOGIC_JS),
        ("stats-logic.js", STATS_LOGIC_JS),
        ("permission-logic.js", PERMISSION_LOGIC_JS),
    ]
}

/// `(dosya, satır no, satır)`: açıklama ve `<style>` kuralları dışındaki satırlar.
fn text_lines() -> Vec<(&'static str, usize, &'static str)> {
    let mut out = Vec::new();
    for (name, source) in sources() {
        let mut in_block_comment = false;
        for (index, line) in source.lines().enumerate() {
            let trimmed = line.trim_start();
            if in_block_comment {
                if trimmed.contains("*/") {
                    in_block_comment = false;
                }
                continue;
            }
            if trimmed.starts_with("/*") {
                if !trimmed.contains("*/") {
                    in_block_comment = true;
                }
                continue;
            }
            if trimmed.starts_with("//") || trimmed.starts_with('*') || trimmed.starts_with("<!--")
            {
                continue;
            }
            out.push((name, index + 1, line));
        }
    }
    out
}

/// `needle` satırda tam sözcük/ifade olarak geçer mi: ardında harf yoksa (`istediğin` ≠ `istediğiniz`).
fn has_whole(line: &str, needle: &str) -> bool {
    line.match_indices(needle).any(|(at, _)| {
        let before = line[..at].chars().next_back();
        let after = line[at + needle.len()..].chars().next();
        !before.is_some_and(char::is_alphabetic) && !after.is_some_and(char::is_alphabetic)
    })
}

fn offenders(forbidden: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (name, number, line) in text_lines() {
        for word in forbidden {
            if has_whole(line, word) {
                found.push(format!("{name}:{number}: {word:?} — {}", line.trim()));
            }
        }
    }
    found
}

/// P14-E6: arayüz "siz" kipindedir (çoğunluk ve saygılı kip); "sen" kipi ekran içinde karışmaz.
#[test]
fn the_interface_addresses_the_user_in_one_register_siz() {
    let found = offenders(&[
        "Hazırım, taramayı başlat.",
        "istediğin",
        "Kullanmadığın",
        "kapatman",
        "kazanırsın",
        "seçersin",
        "açabilirsin",
        "basmazsan",
        "uygulama penceresinde dene",
        "aç ya da kapat.",
        "kapattığın",
        "haritada gör, içine in",
        "birlikte kaldır.",
    ]);
    assert!(
        found.is_empty(),
        "{} sen kipi:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// P14-E12: bir kategori ya da bölüm başlığı tek adla anılır; "Sistem" kelimesi yalnız gerçek sistem
/// klasörleri (`/Library`) için kalır (kullanıcı klasörü `~/Library/Caches` "Uygulama önbellekleri"dir).
#[test]
fn each_category_and_screen_title_has_one_name() {
    let found = offenders(&[
        "Sistem Önbellekleri",
        "Sistem Günlükleri",
        "Geliştirici artıkları",
        "Geliştirme Artıkları",
        "Geliştirme Kalıntıları",
        "Yinelenen",
        "yinelenen kopyaları",
        "ekran alıntıları",
        "Tarama Sonuçları",
        "Donanım Bilgisi Bekleniyor",
    ]);
    assert!(
        found.is_empty(),
        "{} eski ad:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// P14-E21: yazım ve noktalama tek biçimde: "…" (üç nokta değil), "ve" (& değil), "salt okunur" (TDK),
/// madde ayracı "·", yol ayracı "→", arayüzde olmayan "Custy". İşaretleri kaldıran düğmenin tek adı "Seçimi kaldır"dır:
/// bu uygulamada "temizle" silmek demektir ve "Seçilenleri Temizle" düğmesi aynı ekranda durur.
#[test]
fn spelling_and_punctuation_follow_one_style() {
    let mut found = offenders(&[
        "salt-okunur",
        "Salt-okunur",
        "•",
        "›",
        "Custy",
        "Seçimi temizle",
        "Seçimi Temizle",
        "Hiçbirini seçme",
    ]);
    for (name, number, line) in text_lines() {
        let chars: Vec<char> = line.chars().collect();
        let dots = chars
            .windows(4)
            .any(|w| w[0].is_alphabetic() && w[1] == '.' && w[2] == '.' && w[3] == '.');
        if dots {
            found.push(format!(
                "{name}:{number}: üç nokta yerine … — {}",
                line.trim()
            ));
        }
        if (line.contains(" &amp; ") || (line.contains(" & ") && !line.contains(" && ")))
            && !line.contains("href")
        {
            found.push(format!("{name}:{number}: & yerine ve — {}", line.trim()));
        }
    }
    assert!(
        found.is_empty(),
        "{} biçim:\n{}",
        found.len(),
        found.join("\n")
    );
}

// ---------------------------------------------------------------------------------------------
// P14-E7: CSS `uppercase` + `lang="tr"` yabancı marka adlarını ve yolları bozar (`Finder` →
// "FİNDER", `~/Pictures` → "~/PİCTURES"). Marka adı `lang="en"` kapsayıcıda ("FINDER"), yol
// `normal-case` kapsayıcıda durur.
// ---------------------------------------------------------------------------------------------

/// `html[open_end..]` içinde `name` etiketinin dengeli kapanışının başlangıcı.
fn balanced_close(html: &str, open_end: usize, name: &str) -> Option<usize> {
    let mut depth = 1;
    let mut at = open_end;
    while let Some(found) = html[at..].find('<') {
        let tag_start = at + found;
        let rest = &html[tag_start + 1..];
        let closing = rest.starts_with('/');
        let tag_name: String = rest[usize::from(closing)..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let tag_end = tag_start + html[tag_start..].find('>')? + 1;
        if tag_name == name {
            if closing {
                depth -= 1;
                if depth == 0 {
                    return Some(tag_start);
                }
            } else if !html[tag_start..tag_end].ends_with("/>") {
                depth += 1;
            }
        }
        at = tag_end;
    }
    None
}

fn tag_exempt(tag: &str) -> bool {
    tag.contains("lang=\"en\"")
        || tag
            .split(|c: char| c.is_whitespace() || c == '"')
            .any(|t| t == "normal-case")
}

/// `inner` içindeki `lang="en"` / `normal-case` torunlarını (içlerindeki metinle) çıkarır.
fn strip_exempt(inner: &str) -> String {
    let mut text = inner.to_owned();
    loop {
        let mut cut = None;
        let mut at = 0;
        while let Some(found) = text[at..].find('<') {
            let start = at + found;
            let Some(end_rel) = text[start..].find('>') else {
                break;
            };
            let end = start + end_rel + 1;
            let tag = &text[start..end];
            if !tag.starts_with("</") && tag_exempt(tag) {
                let name: String = tag[1..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                let close = balanced_close(&text, end, &name).unwrap_or(text.len());
                let close_end = text[close..]
                    .find('>')
                    .map_or(text.len(), |n| close + n + 1);
                cut = Some((start, close_end));
                break;
            }
            at = end;
        }
        match cut {
            Some((from, to)) => text.replace_range(from..to, " "),
            None => return text,
        }
    }
}

fn plain_text(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn brand_names_and_paths_survive_uppercase_in_turkish() {
    let brands = [
        "Finder",
        "Safari",
        "Firefox",
        "Macintosh",
        "Pictures",
        "iCloud",
        "~/",
    ];
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(found_at) = INDEX_HTML[from..].find('<') {
        let start = from + found_at;
        let Some(end_rel) = INDEX_HTML[start..].find('>') else {
            break;
        };
        let end = start + end_rel + 1;
        let tag = &INDEX_HTML[start..end];
        from = end;
        if tag.starts_with("</") || tag_exempt(tag) {
            continue;
        }
        let has_upper = tag
            .find("class=\"")
            .map(|at| &tag[at + 7..])
            .and_then(|rest| rest.split('"').next())
            .is_some_and(|classes| classes.split_whitespace().any(|c| c == "uppercase"));
        if !has_upper {
            continue;
        }
        let name: String = tag[1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect();
        let Some(close) = balanced_close(INDEX_HTML, end, &name) else {
            continue;
        };
        let text = plain_text(&strip_exempt(&INDEX_HTML[end..close]));
        if let Some(brand) = brands.iter().find(|brand| text.contains(**brand)) {
            let line = INDEX_HTML[..start].matches('\n').count() + 1;
            found.push(format!(
                "index.html:{line}: {brand} büyük harfe çevrilirken bozulur — {text}"
            ));
        }
    }
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
}

fn scanned_lines(files: &[&str]) -> Vec<(&'static str, usize, &'static str)> {
    text_lines()
        .into_iter()
        .filter(|(name, _, _)| files.contains(name))
        .collect()
}

/// P14-E8: boyut ve yüzde metni tek modülden (`ui/format-logic.js`) gelir: disk/dosya 1000 tabanlı (Finder),
/// virgüllü, sonda ",0" yok. Elle 1024 bölmesi, sabit "GB" birimi ve noktalı yüzde kalmaz.
#[test]
fn byte_and_percent_text_comes_from_the_one_format_module() {
    let format_at = INDEX_HTML
        .find("src=\"format-logic.js\"")
        .expect("index.html format-logic.js yüklemeli");
    for script in ["settings-logic.js", "app.js", "diskmap.js"] {
        let at = INDEX_HTML
            .find(&format!("src=\"{script}\""))
            .unwrap_or_else(|| panic!("index.html {script} yüklemeli"));
        assert!(
            format_at < at,
            "format-logic.js, {script} dosyasından önce yüklenmeli"
        );
    }

    let mut found = Vec::new();
    for (name, number, line) in scanned_lines(&["app.js", "diskmap.js", "settings-logic.js"]) {
        let trimmed = line.trim();
        // Bellek istisnadır: macOS onu 1024 tabanlı gösterir ("16 GB Bellek" = 16 GiB).
        if line.contains("1024") && !line.contains("Bellek") {
            found.push(format!("{name}:{number}: 1024 tabanlı hesap — {trimmed}"));
        }
        // Bellek göstergesi her zaman GB düzeyindedir (kaynağı arka ucun GiB değeri).
        if line.contains(">GB</span>") && !line.contains("ramVal") {
            found.push(format!("{name}:{number}: sabit GB birimi — {trimmed}"));
        }
        if line.contains("%${") && line.contains("toFixed") && !line.contains("width:") {
            found.push(format!("{name}:{number}: noktalı yüzde — {trimmed}"));
        }
        if line.contains("(%${percent})") {
            found.push(format!("{name}:{number}: biçimlenmemiş yüzde — {trimmed}"));
        }
    }
    assert!(
        INDEX_HTML.contains("id=\"trashSizeDisplay\"") && !INDEX_HTML.contains("-- <span"),
        "Çöp boyutu yer tutucusu \"-- B\" değil \"—\" olmalı"
    );
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// P14-E14: İstatistik dilinde tek birim ("işlem"), tek kategori adı ve varsayımı söyleyen eşdeğerlik.
#[test]
fn statistics_texts_count_operations_name_categories_once_and_state_assumptions() {
    let found = offenders(&["Adet Temizlendi", "Görev"]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );

    // Kırılım kartı ve günlük tablosu aynı kategori adını kullanır (ham "Önbellek" yerine).
    assert!(
        APP_JS.contains("function statsCategoryName("),
        "tek kategori adı işlevi olmalı"
    );
    let uses = APP_JS.matches("statsCategoryName(").count();
    assert!(
        uses >= 3,
        "kırılım kartı ve günlük tablosu da kullanmalı: {uses}"
    );
    assert!(
        !APP_JS.contains("escapeHtml(item.category || 'Genel')"),
        "günlük tablosu ham kategori yazmamalı"
    );

    // Eşdeğerlik sabitlerini söyler: varsayımsız "≈ 714 fotoğraf" olmaz.
    let at = INDEX_HTML
        .find("id=\"statsEquivalence\"")
        .expect("statsEquivalence olmalı");
    let card = &INDEX_HTML[at..at + 700];
    assert!(
        card.contains("3,5 MB") && card.contains("100 MB"),
        "eşdeğerlik varsayımı kartta yazmalı: {card}"
    );
}

/// P14-E15: izin penceresinin ana düğmesi izni vermez, Sistem Ayarları'nı açar (izni macOS'ta kullanıcı verir);
/// aynı Sistem Ayarları sayfasına tek ad ve tek ok ("→") ile gönderilir; yönetici yardımcısı Ayarlar'da açıklanır.
#[test]
fn permission_texts_say_what_the_buttons_do_with_one_name_and_one_arrow() {
    assert!(
        APP_JS.contains("grantBtn.textContent = 'Sistem Ayarları\\'nı aç';"),
        "izin penceresi ana düğmesi Sistem Ayarları'nı aç demeli"
    );
    assert!(
        !APP_JS.contains("grantBtn.textContent = 'İzin ver'")
            && !INDEX_HTML.contains(">İzin ver<")
            && !APP_JS.contains(">İzin ver<"),
        "izni uygulama vermez: düğme adı \"İzin ver\" olmamalı"
    );
    assert!(
        INDEX_HTML.contains("id=\"permissionGrantBtn\"")
            && INDEX_HTML.contains("Sistem Ayarları'nı aç</button>"),
        "pencere düğmesinin ilk metni de eylemi söylemeli"
    );

    let found = offenders(&[
        "Oturum Açma Öğeleri",
        "Oturum açma öğelerinin",
        "Giriş Öğeleri bölümünü",
        "yönetici yardımcısının arka planda çalışmasına izin verilmeli",
    ]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );

    let at = INDEX_HTML
        .find("id=\"helperStatusText\"")
        .expect("helperStatusText olmalı");
    let block = &INDEX_HTML[at - 700..at];
    assert!(
        block.contains("Yönetici yardımcısı"),
        "Ayarlar yönetici yardımcısını adlandırıp açıklamalı: {block}"
    );
}

/// P14-E11 + E10 (etiket): macOS'un Türkçe adı "Çöp Sepeti"dir, ekranda "Çöpe/Çöp'e/Çöp'" kısaltması yok; satır etiketleri
/// silme biçimi seçilmeden önce "çöpe gidecek" demez (onayda "Kalıcı sil" seçilebilir); "saklan-" tek fiildir; biçim menüsü
/// "Temizleme biçimi"dir (varsayılan "Çöp Sepeti'ne taşı" bir silme değildir).
#[test]
fn the_trash_has_one_name_and_row_labels_do_not_presume_the_disposal_mode() {
    let found = offenders(&[
        "Çöpe",
        "çöpe",
        "Çöp'e",
        "Çöp'te",
        "Çöp'teki",
        "Çöp'ü",
        "Çöp'ten",
        "Çöp boşaltıldı",
        "Çöp güvenle boşaltıldı",
        "Çöp boşaltılınca",
        "Silme biçimi",
        "SİLME BİÇİMİ",
        "En eski korunur",
        "tutulacak",
    ]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// P14-E13: Ayarlar'daki her satır neyi etkilediğini söyler (`data-pref-help`), İngilizce/jargon adlar kalmaz ve
/// başka ekranlardaki notlar var olmayan ayara göndermez.
#[test]
fn every_settings_row_says_what_it_changes() {
    for id in [
        "prefReduceMotion",
        "prefIgnoreHidden",
        "prefQuickCleanAgeDays",
        "prefClutterMinimumMb",
        "prefClutterAgeDays",
        "prefLargeAppGb",
        "prefKeepStats",
        "prefDefaultDisposal",
    ] {
        let at = INDEX_HTML
            .find(&format!("id=\"{id}\""))
            .unwrap_or_else(|| panic!("{id} olmalı"));
        let open = INDEX_HTML[..at].rfind("<label").expect("satır etiketi");
        let close = at + INDEX_HTML[at..].find("</label>").expect("satır kapanışı");
        assert!(
            INDEX_HTML[open..close].contains("data-pref-help"),
            "{id} satırı neyi etkilediğini söylemeli"
        );
    }
    let found = offenders(&[
        "Reduce Motion",
        "Retro Kağıt Teması",
        "Ağ erişimi / telemetri",
        "en küçük boyut Ayarlar",
    ]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// P14-E16: rozet "kilitli" demez ve açıklamasız kalmaz: arka uç dosyayı herhangi bir nedenle açamadıysa (kilit, izin)
/// çıkar; "tarayıcı açık" demek değildir. Her rozet nedenini `title` ile söyler.
#[test]
fn the_browser_unopened_badge_explains_itself() {
    let badges: Vec<&str> = INDEX_HTML
        .split("<span class=\"browser-locked-badge")
        .skip(1)
        .map(|piece| &piece[..piece.find("</span>").expect("rozet kapanışı")])
        .collect();
    assert!(badges.len() >= 9, "rozetler bulunamadı: {}", badges.len());
    for badge in badges {
        assert!(badge.contains("title=\""), "rozet açıklamasız: {badge}");
        assert!(
            badge.ends_with(">Açılamadı"),
            "rozet metni \"Açılamadı\" olmalı: {badge}"
        );
    }
    let found = offenders(&["KİLİTLİ", "Kilitli"]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// P14-E17: Fotoğraflar ekranı bir klasör tarar, Fotoğraflar.app kitaplığı değil: "Kütüphane" demez, jargonsuzdur ve
/// kapsamı hero cümlesinde söyler.
#[test]
fn the_photos_screen_names_what_it_scans() {
    let found = offenders(&[
        "Fotoğraf Kütüphanesi",
        "Kütüphaneyi Tara",
        "Görsel parmak izi",
        "ekran alıntılarını",
    ]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
    assert!(
        INDEX_HTML.contains("Fotoğraflar uygulamasının kitaplığı değil"),
        "hero kapsamı söylemeli"
    );
    assert!(INDEX_HTML.contains("<span>Fotoğrafları Tara</span>"));
}

/// P14-E18: Sistem İzleme ekranı olmayanı vaat etmez (SSD sağlığı, gerçek zamanlı) ve olmayan düğmeye göndermez;
/// tek manuel okumadan sonra "canlı" denmez; eksik veri "Desteklenmiyor" değil "Bilgi yok" der.
#[test]
fn the_system_monitor_screen_promises_only_what_it_reads() {
    let found = offenders(&[
        "Canlı Sistem İzleme",
        "NVMe SSD sağlığı",
        "gerçek zamanlı takip",
        "Veri Yenile ile Güncellenir",
        "Canlı Yük İzleniyor",
        "Desteklenmiyor",
    ]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
    assert!(
        !APP_JS.contains("batteryBadge.textContent = 'Canlı'"),
        "tek okumadan sonra rozet \"Canlı\" olmaz"
    );
}

/// P14-E22: süs görselleri (ekran başlığının yanındaki maskotlar) boş `alt` taşır, başlık zaten ekranı adlandırır;
/// yalnız simge olan rozetin açıklaması fare gerektiren `title`'a değil okunur metne bağlıdır; "bağlantı yok" demez.
#[test]
fn decorative_mascots_are_silent_and_local_badge_text_is_readable() {
    let mut loud = Vec::new();
    for piece in INDEX_HTML.split("<img ").skip(1) {
        let tag = &piece[..piece.find('>').expect("img kapanışı")];
        let is_mascot =
            tag.contains("w-full h-full object-contain") && tag.contains("assets/icons/");
        if is_mascot && !tag.starts_with("alt=\"\"") {
            loud.push(tag.chars().take(70).collect::<String>());
        }
    }
    assert!(
        loud.is_empty(),
        "süs maskotlar boş alt taşımalı:\n{}",
        loud.join("\n")
    );

    let at = INDEX_HTML.find(">Yalnız Yerel<").expect("rozet");
    let badge = &INDEX_HTML[at - 700..at + 300];
    assert!(
        !badge.contains("title=\"MacCare ağa bağlanmaz"),
        "pointer-events-none içindeki title hiç görünmez"
    );
    assert!(
        badge.contains("sr-only") && badge.contains("MacCare ağa bağlanmaz"),
        "açıklama ekran okuyucuya metin olarak verilmeli: {badge}"
    );

    let found = offenders(&["Bağlantı yok"]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
}

/// P14-E20: 800×600'de Uygulamalar satırında yol kırpılırken boyut kaybolmaz (ayrı, küçülmeyen alan); yapışkan çubuk ve
/// "Yeniden tara" düğmeleri iki satıra sarılmaz.
#[test]
fn narrow_windows_keep_sizes_visible_and_buttons_on_one_line() {
    let at = APP_JS
        .find("Paket: ${size}")
        .expect("uygulama satırı boyutu");
    let before: String = APP_JS[..at]
        .chars()
        .rev()
        .take(90)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    assert!(
        before.contains("shrink-0"),
        "boyut yolla aynı kırpılan kapta: {before}"
    );
    let rule_at = INDEX_HTML
        .find(".maccare-sticky-bar button")
        .expect("yapışkan çubuk düğme kuralı olmalı");
    let rule = &INDEX_HTML[rule_at..rule_at + 200];
    assert!(rule.contains("white-space: nowrap"), "{rule}");
    assert!(
        INDEX_HTML.contains("[id$=\"RescanBtn\"]"),
        "Yeniden tara düğmeleri de tek satır kalmalı"
    );
}

/// P14-E10: onay pencereleri tek kalıpta (soru başlığı), yıkıcı eylemde "Güvenli İşlem" demeden, bağlama özgü "geri alınamaz"
/// metniyle ve jargonsuz güvenli silme notuyla açılır.
#[test]
fn confirmation_dialogs_share_one_pattern_and_say_only_what_applies() {
    let found = offenders(&[
        "Temizliği Onaylayın",
        "Hızlı Temizliği Onaylayın",
        "Tarayıcı Temizliğini Onaylayın",
        "Kopyaları Temizle",
        "Fotoğrafları Temizle",
        "Çöp Sepeti\\'ni Boşalt",
        "Güvenli İşlem Doğrulaması",
        "Yardımcıda öğe başına",
    ]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
    assert!(
        !DISKMAP_JS.contains("title: 'Seçilenleri temizle'"),
        "Disk Haritası onayı da soru başlığı taşımalı"
    );

    // Genel "geri alınamaz" cümlesi klasöre özgü uyarıyı taşımaz; yalnız klasör silen akış ekler.
    let generic = APP_JS
        .lines()
        .find(|line| line.contains("const IRREVERSIBLE_TEXT"))
        .expect("IRREVERSIBLE_TEXT tanımlı olmalı");
    assert!(!generic.contains("Klasör seçiliyse"), "{generic}");
    assert!(
        DISKMAP_JS.contains("irreversibleText:") && DISKMAP_JS.contains("klasöre eklenen dosyalar"),
        "klasör silen Disk Haritası kendi uyarısını eklemeli"
    );

    // Güvenli silme notu kısa ve jargonsuz; AGENTS.md'nin SSD/APFS + FileVault zorunluluğu korunur.
    let note = APP_JS
        .lines()
        .find(|line| line.contains("const SECURE_DELETE_NOTE"))
        .expect("SECURE_DELETE_NOTE tanımlı olmalı");
    let words = note.split_whitespace().count();
    assert!(words <= 60, "güvenli silme notu {words} sözcük");
    for jargon in ["blok", "klon", "Seyrek", "seyrek"] {
        assert!(!note.contains(jargon), "jargon: {jargon}");
    }
}

fn element_after<'a>(source: &'a str, marker: &str, width: usize) -> &'a str {
    let at = source
        .find(marker)
        .unwrap_or_else(|| panic!("{marker} olmalı"));
    let end = (at + width).min(source.len());
    // Karakter sınırına yasla.
    let mut end = end;
    while !source.is_char_boundary(end) {
        end -= 1;
    }
    &source[at..end]
}

/// P12-E10/E11/E12/E15/E16/E17/E20/E22 + P14-E5: durumlar ve notlar ne yaptığını/yapmayacağını açık söyler.
#[test]
fn states_notes_and_hints_say_plainly_what_they_do() {
    let found = offenders(&[
        "Seçimin kişisel",
        "Sistem önbelleklerini seç",
        "Sistem günlüklerini seç",
        "İşaretliyse temizlenir",
        "İsteğe Bağlı Seçim",
        "Çerezler varsayılan seçilmez; açık oturumlar kapanmaz.",
    ]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );

    // Pil rozeti ilk okumadan önce "Canlı" demez.
    assert!(
        element_after(INDEX_HTML, "id=\"batteryStatusBadge\"", 400).contains(">Okunmadı<"),
        "pil rozeti okunmadan önce \"Okunmadı\" demeli"
    );
    // Genel Bakış açılışında üç adım tek satırda.
    assert!(
        element_after(INDEX_HTML, "data-scan-idle", 4000).contains("Gözden geçir"),
        "Genel Bakış açılış alanı üç adımı söylemeli"
    );
    // Derin Analiz kutuları hangi düğmeyle çalıştığını söyler.
    assert!(
        element_after(INDEX_HTML, "Derin Analiz'e ekle", 200)
            .contains("yalnız Derin Analiz düğmesiyle"),
        "kutuların hangi düğmeyle taranacağı yazmalı"
    );
    // Toplu seçim açıklamaları görünür (gizli `span` değil).
    for id in [
        "overviewSelectAllHint",
        "browserSelectAllHint",
        "dupSelectAllHint",
    ] {
        let tag = element_after(INDEX_HTML, &format!("id=\"{id}\""), 120);
        let tag = &tag[..tag.find('>').unwrap()];
        assert!(!tag.contains("hidden"), "{id} gizli kalmamalı: {tag}");
    }
    // Gizlilik: verinin nerede durduğu Ayarlar'da yazılı.
    let settings = &INDEX_HTML[INDEX_HTML.find("id=\"view-ayarlar\"").expect("Ayarlar")..];
    assert!(
        settings.contains("Application Support/MacCare"),
        "Ayarlar verinin yerini söylemeli"
    );
    // Tarayıcı: not geçmişin seçili geldiğini söyler; rozetler erişilebilir ad taşır.
    assert!(INDEX_HTML.contains("Önbellek ve geçmiş seçili gelir; çerezler seçilmez."));
    for piece in INDEX_HTML
        .split("<span class=\"browser-locked-badge")
        .skip(1)
    {
        let tag = &piece[..piece.find('>').unwrap()];
        assert!(
            tag.contains("aria-label=\""),
            "rozet aria-label taşımalı: {tag}"
        );
    }
    // Boş durumlar sonraki adımı söyler.
    assert!(APP_JS.contains("Temizlenecek tarayıcı verisi bulunamadı"));
    assert!(APP_JS.contains("Seçili konumda fotoğraf bulunamadı"));
    // İzin penceresi: kapsam cümlesi ve yeniden başlatma ipucu baştan.
    // Tam Disk Erişimi klasör bazında verilmez: açıkken Disk Haritası da daha çok klasör okur, metin bunu saklamaz.
    assert!(APP_JS.contains("Disk Haritası da"));
    assert!(!APP_JS.contains("yalnız Çöp Sepeti için kullanır"));
    assert!(APP_JS.contains("yeniden açmanız gerekebilir"));
}

/// P14-E5: "Güvenli sil" garanti ima eder ama SSD/APFS'de yok etme garanti edilmez (notun kendisi söyler): biçim ne
/// yaptığıyla adlandırılır, "Üzerine yazarak sil".
#[test]
fn the_overwrite_mode_is_named_for_what_it_does() {
    let found = offenders(&[
        "Güvenli sil",
        "Güvenli Sil",
        "Güvenli silindi",
        "güvenli silindi",
        "Güvenli siliniyor…",
        "güvenli silinemedi",
        "güvenli silmeyle",
    ]);
    assert!(
        found.is_empty(),
        "{} yer:\n{}",
        found.len(),
        found.join("\n")
    );
    assert!(APP_JS.contains("SecureDelete: 'Üzerine yazarak sil'"));
    assert!(INDEX_HTML.contains("<option value=\"SecureDelete\">Üzerine yazarak sil</option>"));
}

/// Çöp Sepeti'ne taşınan öğe "maccare-…" adıyla durur, eski yeri kaydedilmez: Finder'ın "Yerine Koy" komutu çalışmaz.
/// Metinler yalnız elle geri taşımayı vaat eder.
#[test]
fn undo_texts_promise_only_what_a_trash_move_keeps() {
    const README: &str = include_str!("../README.md");
    let claims = [
        "Finder'dan geri al",
        "Finder’dan geri al",
        "Sepeti'nden geri alınabilir",
        "Sepeti\\'nden geri alınabilir",
        "taşınanlar geri alınabilir",
        "dilediğiniz an geri alınabilir",
        ">Geri alınabilir<",
    ];
    let mut found = Vec::new();
    for (name, number, line) in text_lines() {
        for claim in claims {
            if line.contains(claim) {
                found.push(format!("{name}:{number}: {claim}"));
            }
        }
    }
    for claim in claims {
        if README.contains(claim) {
            found.push(format!("README.md: {claim}"));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
    assert!(APP_JS.contains("elle geri taşıyabilirsiniz"));
}
