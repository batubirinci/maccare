//! Disk Haritası'nın tanıdığı klasörler: ham adı hiçbir şey söylemeyen (`com.docker.docker`, `Devices`)
//! ama çok yer tutan klasörlerin adı, içeriği ve nasıl küçültüleceği.
//!
//! Yalnız bilgi verir. Hiçbir şeyi kilitlemez, hiçbir komutu çalıştırmaz; kaynaklar
//! `docs/superpowers/plans/2027-01-01-disk-haritasi-taninan-klasorler.md` içindedir.

use super::{DiskNode, DiskTree, NodeKind};
use crate::{model::CleanCategory, scanner::roots::user_roots};

#[derive(Clone, Copy, Debug)]
pub struct KnownPlace {
    pub key: &'static str,
    /// Ev klasörüne göre yol. `*` ile başlayan parça adın sonuyla eşleşir.
    pub components: &'static [&'static str],
    pub title: &'static str,
    /// Klasörde ne durur.
    pub what: &'static str,
    /// Silinirse ne gider; onay penceresinde `title` ardına eklenir. Yalnız `managed` klasörde dolu.
    pub loss: &'static str,
    /// Nasıl küçültülür.
    pub advice: &'static str,
    /// Kullanıcının Terminal'de kendisinin çalıştıracağı komut: yalnız listeleyen ya da önbellek silen
    /// komutlar (izin listesi `tests/disk_map.rs`). Veriyi aracın kendisi, adı verilen tek öğeyle siler.
    pub command: Option<&'static str>,
    /// Klasörü kendi aracı yönetir: toplu seçime girmez, tek tek seçilince onay penceresi uyarır.
    pub managed: bool,
}

const MANAGED: [KnownPlace; 10] = [
    KnownPlace {
        key: "docker",
        components: &["Library", "Containers", "com.docker.docker"],
        title: "Docker verileri",
        what: "Docker'ın imajları, kapsayıcıları, birimleri ve derleme önbelleği tek bir sanal disk dosyasında durur.",
        loss: "imajlar, kapsayıcılar ve birimler (veritabanları dahil) gider.",
        advice: "Önce derleme önbelleğini aşağıdaki komutla silin, kullanmadığınız imajları Docker Desktop'ta kaldırın. Docker'ı kaldırdıysanız klasörün kendisini de silebilirsiniz.",
        command: Some("docker builder prune"),
        managed: true,
    },
    KnownPlace {
        key: "simulators",
        components: &["Library", "Developer", "CoreSimulator", "Devices"],
        title: "Xcode simülatörleri",
        what: "Xcode'un sanal iPhone, iPad ve diğer aygıtları, içlerindeki uygulamalar ve verilerle birlikte.",
        loss: "simülatörlere kurduğunuz uygulamalar ve verileri gider.",
        advice: "Kullanmadığınız simülatörü Xcode'un aygıt penceresinden silin (sürüme göre Device Hub ya da Devices and Simulators). İndirdiğiniz eski iOS sürümleri ayrı durur; onları Xcode → Settings → Components'ten kaldırın.",
        command: None,
        managed: true,
    },
    KnownPlace {
        key: "claude_history",
        components: &[".claude", "projects"],
        title: "Claude Code geçmişi",
        what: "Claude Code oturumlarının kayıtları ve proje belleği.",
        loss: "eski oturumlar ve proje belleği gider, o oturumlara devam edilemez.",
        advice: "Claude Code ayarlarında cleanupPeriodDays değerini düşürün; masaüstü uygulamasının oturumları için desktopSessionCleanupPeriodDays değerini de girin. Eski kayıtlar sonra kendiliğinden silinir.",
        command: None,
        managed: true,
    },
    KnownPlace {
        key: "ios_backups",
        // `Backup` değil: izinsiz uygulamaya macOS üst klasörü kapatır, satır yine görünmeli.
        components: &["Library", "Application Support", "MobileSync"],
        title: "iPhone ve iPad yedekleri",
        what: "Bu Mac'e alınmış iPhone ve iPad yedekleri.",
        loss: "bu yedeklerden geri yükleme yapılamaz.",
        advice: "Aygıtı bağlayın, Finder'da seçin ve Genel sekmesindeki Yedeklemeleri Yönet'ten gereksiz olanı silin.",
        command: None,
        managed: true,
    },
    KnownPlace {
        key: "android_avd",
        components: &[".android", "avd"],
        title: "Android emülatörleri",
        what: "Android Studio'nun sanal aygıtları; her biri büyük disk dosyaları tutar.",
        loss: "emülatörlere kurduğunuz uygulamalar ve verileri gider.",
        advice: "Kullanmadığınız aygıtı Android Studio'daki Device Manager'dan silin (Delete) ya da sıfırlayın (Wipe Data).",
        command: None,
        managed: true,
    },
    KnownPlace {
        key: "xcode_archives",
        components: &["Library", "Developer", "Xcode", "Archives"],
        title: "Xcode Arşivleri",
        what: "Dağıtmak için arşivlediğiniz uygulama sürümleri ve hata ayıklama sembolleri.",
        loss: "dağıttığınız sürümlerin çökme raporları okunamaz hâle gelebilir.",
        advice: "Dağıttığınız her sürümün arşivini saklayın; yalnız hiç dağıtmadıklarınızı silin.",
        command: None,
        managed: true,
    },
    KnownPlace {
        key: "ollama",
        components: &[".ollama", "models"],
        title: "Ollama modelleri",
        what: "Bu Mac'te çalışan yapay zekâ modelleri; her biri birkaç GB olabilir.",
        loss: "modelleri yeniden indirmeniz gerekir, kendi oluşturduklarınız geri gelmez.",
        advice: "Modelleri aşağıdaki komutla listeleyin, kullanmadığınızı ollama rm <ad> ile silin.",
        command: Some("ollama ls"),
        managed: true,
    },
    KnownPlace {
        key: "rust_toolchains",
        components: &[".rustup", "toolchains"],
        title: "Rust araç zincirleri",
        what: "rustup ile kurulmuş Rust sürümleri.",
        loss: "Rust projeleri bu sürümler yeniden kurulana kadar derlenemez.",
        advice: "Sürümleri aşağıdaki komutla listeleyin, kullanmadığınızı rustup toolchain uninstall <ad> ile kaldırın.",
        command: Some("rustup toolchain list"),
        managed: true,
    },
    KnownPlace {
        key: "gradle",
        components: &[".gradle", "caches"],
        title: "Gradle Önbelleği",
        what: "Android ve Java projelerinin indirdiği kitaplıklar ve derleme önbelleği.",
        loss: "kitaplıklar yeniden indirilir, sonraki derleme uzun sürer.",
        advice: "Gradle kullanılmayanları kendiliğinden siler. Hemen yer gerekiyorsa bir parçasını değil, klasörün tamamını silin.",
        command: None,
        managed: true,
    },
    KnownPlace {
        key: "photos",
        // Dosya adı kitaplığın oluşturulduğu dilde olabilir; uzantı değişmez.
        components: &["Pictures", "*.photoslibrary"],
        title: "Fotoğraflar arşivi",
        what: "Fotoğraflar uygulamasındaki bütün fotoğraf ve videolarınız.",
        loss: "içindeki bütün fotoğraf ve videolar gider.",
        advice: "Arşivi harici bir diske taşıyın, Fotoğraflar'da yeni yerini açın ve ancak ondan sonra eski kopyayı silin.",
        command: None,
        managed: true,
    },
];

/// Bütün tanınan klasörler: kendi aracının yönettikleri ve Hızlı Temizlik'in temizlediği geliştirici
/// önbellekleri (adı ve açıklamasıyla `roots.rs`'den). Aynı yol iki listede ise ilki geçerlidir.
pub fn all() -> Vec<KnownPlace> {
    let mut places = MANAGED.to_vec();
    for root in user_roots() {
        let kind = root.kind;
        if kind.category() == CleanCategory::Development
            && !MANAGED.iter().any(|p| p.components == kind.components())
        {
            places.push(KnownPlace {
                key: kind.key(),
                components: kind.components(),
                title: kind.label(),
                what: kind.description(),
                loss: "",
                advice: "Hızlı Temizlik ekranındaki \"Geliştirme artıkları\" buradaki eski dosyaları temizler; kaç günden eskileri alacağını Ayarlar'daki \"Hızlı Temizlik yaşı\" belirler.",
                command: None,
                managed: false,
            });
        }
    }
    places
}

/// APFS varsayılan olarak büyük/küçük harf ayırmaz (ASCII, `is_protected` ile aynı kural).
pub fn name_matches(pattern: &str, name: &str) -> bool {
    match pattern.strip_prefix('*') {
        Some(ending) => name
            .to_ascii_lowercase()
            .ends_with(&ending.to_ascii_lowercase()),
        None => pattern.eq_ignore_ascii_case(name),
    }
}

/// Tanınan bir klasörün taranan ağaçtaki karşılığı.
#[derive(Clone, Debug)]
pub struct Found {
    /// Tarama köküne göre gerçek adlar; kök bu klasörün kendisi ya da içi ise boş.
    pub path: Vec<String>,
    pub allocated: u64,
    /// Haritada içine girilebilir (paket ve okunamayan klasör değil).
    pub folder: bool,
    /// Kendisi ya da içindeki bir klasör okunamadı: boyut en az `allocated` kadardır.
    pub incomplete: bool,
}

/// `pattern` (tarama köküne göre adlar) ile eşleşen klasörler. Açılamayan klasör ağaçta yoktur ama
/// gizlenmez: `DiskTree::unreadable` içinden boyutsuz döner.
pub fn find(tree: &DiskTree, pattern: &[String]) -> Vec<Found> {
    fn walk(node: &DiskNode, pattern: &[String], path: &mut Vec<String>, out: &mut Vec<Found>) {
        let Some((name, rest)) = pattern.split_first() else {
            out.push(Found {
                path: path.clone(),
                allocated: node.allocated,
                folder: node.kind == NodeKind::Dir,
                incomplete: false,
            });
            return;
        };
        for child in &node.children {
            if matches!(child.kind, NodeKind::Dir | NodeKind::Package)
                && name_matches(name, &child.name)
            {
                path.push(child.name.clone());
                walk(child, rest, path, out);
                path.pop();
            }
        }
    }
    let mut found = Vec::new();
    walk(&tree.root, pattern, &mut Vec::new(), &mut found);
    for path in &tree.unreadable {
        if path.len() == pattern.len()
            && pattern.iter().zip(path).all(|(p, n)| name_matches(p, n))
            && !found.iter().any(|f| f.path == *path)
        {
            found.push(Found {
                path: path.clone(),
                allocated: 0,
                folder: false,
                incomplete: true,
            });
        }
    }
    for hit in &mut found {
        hit.incomplete |= tree.unreadable.iter().any(|p| p.starts_with(&hit.path));
    }
    found
}
