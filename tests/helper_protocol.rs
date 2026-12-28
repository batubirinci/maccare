//! Yardımcı protokolü: saf ayrıştırma/doğrulama ve sahte kök + sahte gönderen
//! ile yürütme. Root yetkisi ve gerçek sistem klasörü kullanılmaz.
#![allow(dead_code)]

#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;

use std::{
    fs,
    io::{self, BufRead, BufReader, Write},
    os::unix::{
        fs::{MetadataExt as _, PermissionsExt as _},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

use cap_std::{ambient_authority, fs::Dir};
use helper_protocol::{
    APP_EXECUTABLE, APP_IDENTIFIER, Budget, Challenge, EraseMode, HelperRoot, Peer, PeerVerifier,
    Request, Response, RootOpener, Token,
};

/// Sabit kökleri geçici klasörlere eşleyen sahte açıcı.
struct FakeRoots(PathBuf);

impl RootOpener for FakeRoots {
    fn open(&self, root: &HelperRoot, uid: u32) -> io::Result<Dir> {
        let path = match root {
            HelperRoot::SystemCaches => self.0.join("caches"),
            HelperRoot::SystemLogs => self.0.join("logs"),
            HelperRoot::ExternalTrash(volume) => {
                self.0.join("volumes").join(volume).join(uid.to_string())
            }
        };
        Dir::open_ambient_dir(path, ambient_authority())
    }
}

struct FakeVerifier(Peer);

impl PeerVerifier for FakeVerifier {
    fn token(&self, _stream: &UnixStream) -> io::Result<Token> {
        Ok([7; 8])
    }

    fn identify(&self, _token: &Token) -> io::Result<Peer> {
        Ok(self.0.clone())
    }

    fn check_erase_right(&self, external_form: &[u8; 32]) -> Result<(), String> {
        fake_erase_right(external_form)
    }

    fn erase_rule_ready(&self) -> bool {
        true
    }
}

/// Yalnız 32 × 0xab dış biçimini kabul eder (onaltılık çözümü de sınanır).
fn fake_erase_right(external_form: &[u8; 32]) -> Result<(), String> {
    if external_form == &[0xab; 32] {
        Ok(())
    } else {
        Err("/private/secret: errAuthorizationDenied".to_owned())
    }
}

/// Her jeton okumasında farklı jeton: istek yazıldıktan sonra gönderen değişti.
struct ShiftingVerifier(AtomicU32);

impl PeerVerifier for ShiftingVerifier {
    fn token(&self, _stream: &UnixStream) -> io::Result<Token> {
        Ok([self.0.fetch_add(1, Ordering::SeqCst); 8])
    }

    fn identify(&self, _token: &Token) -> io::Result<Peer> {
        Ok(maccare_peer())
    }

    fn check_erase_right(&self, external_form: &[u8; 32]) -> Result<(), String> {
        fake_erase_right(external_form)
    }

    fn erase_rule_ready(&self) -> bool {
        true
    }
}

struct FailingVerifier;

impl PeerVerifier for FailingVerifier {
    fn token(&self, _stream: &UnixStream) -> io::Result<Token> {
        Err(io::Error::other("/private/secret: audit token unavailable"))
    }

    fn identify(&self, _token: &Token) -> io::Result<Peer> {
        unreachable!("jeton yoksa kimlik sorulmaz")
    }

    fn check_erase_right(&self, _external_form: &[u8; 32]) -> Result<(), String> {
        unreachable!("jeton yoksa yetki sorulmaz")
    }

    fn erase_rule_ready(&self) -> bool {
        unreachable!("jeton yoksa kural sorulmaz")
    }
}

/// Yetki denetimini sayar ve her yetkiyi reddeder.
struct RefusingAuth(std::sync::Arc<AtomicU32>);

impl PeerVerifier for RefusingAuth {
    fn token(&self, _stream: &UnixStream) -> io::Result<Token> {
        Ok([7; 8])
    }

    fn identify(&self, _token: &Token) -> io::Result<Peer> {
        Ok(maccare_peer())
    }

    fn check_erase_right(&self, _external_form: &[u8; 32]) -> Result<(), String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err("errAuthorizationDenied".to_owned())
    }

    fn erase_rule_ready(&self) -> bool {
        true
    }
}

fn maccare_peer() -> Peer {
    Peer {
        uid: 501,
        admin: true,
        path: PathBuf::from(APP_EXECUTABLE),
        identifier: Some(APP_IDENTIFIER.to_owned()),
        signature_valid: true,
    }
}

fn fake_roots() -> (tempfile::TempDir, PathBuf, FakeRoots) {
    let guard = tempfile::tempdir().unwrap();
    let base = guard.path().canonicalize().unwrap();
    for dir in ["caches/vendor", "logs", "volumes/Disk/501"] {
        fs::create_dir_all(base.join(dir)).unwrap();
    }
    (guard, base.clone(), FakeRoots(base))
}

/// Sahte doğrulayıcının kabul ettiği yetki dış biçimi (32 × 0xab), onaltılık.
fn auth_hex() -> String {
    "ab".repeat(32)
}

fn erase_in(root: HelperRoot, rel: &str, path: &Path) -> Request {
    let meta = fs::symlink_metadata(path).unwrap();
    Request::Erase {
        root,
        rel: rel.to_owned(),
        dev: meta.dev(),
        ino: meta.ino(),
        mode: EraseMode::Delete,
        auth: auth_hex(),
    }
}

fn erase_request(rel: &str, path: &Path) -> Request {
    erase_in(HelperRoot::SystemCaches, rel, path)
}

#[test]
fn parses_documented_requests() {
    assert_eq!(
        helper_protocol::parse_request(r#"{"op":"size","root":"SystemLogs"}"#),
        Ok(Request::Size {
            root: HelperRoot::SystemLogs
        })
    );
    assert_eq!(
        helper_protocol::parse_request(&format!(
            r#"{{"op":"erase","root":"SystemCaches","rel":"com.example/Cache.db","dev":1,"ino":2,"mode":"Delete","auth":"{}"}}"#,
            auth_hex()
        )),
        Ok(Request::Erase {
            root: HelperRoot::SystemCaches,
            rel: "com.example/Cache.db".to_owned(),
            dev: 1,
            ino: 2,
            mode: EraseMode::Delete,
            auth: auth_hex(),
        })
    );
    assert_eq!(
        helper_protocol::parse_request("{\"op\":\"ping\"}\n"),
        Ok(Request::Ping {})
    );
}

#[test]
fn rejects_unlisted_roots_paths_and_modes() {
    let auth = auth_hex();
    let erase = |root: &str, rel: &str, mode: &str| {
        format!(
            r#"{{"op":"erase","root":{root},"rel":"{rel}","dev":1,"ino":2,"mode":"{mode}","auth":"{auth}"}}"#
        )
    };
    for line in [
        r#"{"op":"size","root":"System"}"#.to_owned(),
        r#"{"op":"size","root":{"ExternalTrash":".."}}"#.to_owned(),
        r#"{"op":"size","root":{"ExternalTrash":"."}}"#.to_owned(),
        r#"{"op":"size","root":{"ExternalTrash":"a\u0000b"}}"#.to_owned(),
        r#"{"op":"size","root":{"ExternalTrash":"a/b"}}"#.to_owned(),
        r#"{"op":"size","root":{"ExternalTrash":""}}"#.to_owned(),
        r#"{"op":"size","root":"SystemLogs","uid":0}"#.to_owned(),
        r#"{"op":"shell","cmd":"rm"}"#.to_owned(),
        erase("\"SystemCaches\"", "../etc/passwd", "Delete"),
        erase("\"SystemCaches\"", "/System/Library", "Delete"),
        erase("\"SystemCaches\"", "a//b", "Delete"),
        erase("\"SystemCaches\"", "a/./b", "Delete"),
        erase("\"SystemCaches\"", "a/", "Delete"),
        erase("\"SystemCaches\"", "a\\u0000b", "Delete"),
        erase("\"SystemCaches\"", "", "Delete"),
        // Sistem kökünde üst düzey klasör silinmez (paylaşımlı kökte ad kapılır).
        erase("\"SystemCaches\"", "vendor", "Delete"),
        erase("\"SystemLogs\"", "app.log", "Delete"),
        erase("\"SystemCaches\"", "com.apple.iconservices/x", "Delete"),
        // APFS büyük-küçük harf duyarsız: aynı klasörün farklı yazımı.
        erase("\"SystemCaches\"", "COM.APPLE.iconservices/x", "Delete"),
        erase("\"SystemLogs\"", "Com.Apple.xpc/log.txt", "Delete"),
        erase("\"SystemLogs\"", "com.apple/x", "Delete"),
        erase("\"SystemCaches\"", "x/y", "Trash"),
        format!(
            r#"{{"op":"size","root":"SystemLogs","pad":"{}"}}"#,
            "x".repeat(9000)
        ),
        // `size` ve `ping` yetki taşımaz.
        format!(r#"{{"op":"size","root":"SystemLogs","auth":"{auth}"}}"#),
        format!(r#"{{"op":"ping","auth":"{auth}"}}"#),
    ] {
        assert!(
            helper_protocol::parse_request(&line).is_err(),
            "kabul edilmemeli: {line}"
        );
    }
    // Harici Çöp'te kullanıcının kendi com.apple.* dosyası ve üst düzey öğesi olabilir.
    assert!(
        helper_protocol::parse_request(&erase(
            r#"{"ExternalTrash":"Disk"}"#,
            "com.apple.note",
            "Delete"
        ))
        .is_ok()
    );
    // Yalnız ilk bileşen korunur; "com.applesoft" bir Apple klasörü değildir.
    assert!(
        helper_protocol::parse_request(&erase("\"SystemCaches\"", "com.applesoft/x", "Delete"))
            .is_ok()
    );
}

#[test]
fn erase_without_a_well_formed_authorization_is_refused() {
    let line = |auth: Option<&str>| {
        let auth = auth.map_or(String::new(), |auth| format!(r#","auth":"{auth}""#));
        format!(
            r#"{{"op":"erase","root":"SystemCaches","rel":"vendor/a","dev":1,"ino":2,"mode":"Delete"{auth}}}"#
        )
    };
    let short = "ab".repeat(31);
    let long = "ab".repeat(33);
    let not_hex = "zz".repeat(32);
    for auth in [None, Some(""), Some(&*short), Some(&*long), Some(&*not_hex)] {
        assert_eq!(
            helper_protocol::parse_request(&line(auth)),
            Err("yetki geçersiz".to_owned()),
            "{auth:?}"
        );
    }
    assert_eq!(
        helper_protocol::decode_auth(&"0aFf".repeat(16)),
        Ok([0x0a, 0xff].repeat(16).try_into().unwrap())
    );
}

#[test]
fn parse_errors_do_not_echo_serde_details() {
    let reason = helper_protocol::parse_request(r#"{"op":"size","root":"/etc/x"}"#).unwrap_err();
    assert_eq!(reason, "geçersiz istek");
}

#[test]
fn root_paths_are_fixed_and_use_sender_uid() {
    assert_eq!(
        helper_protocol::root_path(&HelperRoot::SystemCaches, 501),
        Path::new("/Library/Caches")
    );
    assert_eq!(
        helper_protocol::root_path(&HelperRoot::SystemLogs, 501),
        Path::new("/Library/Logs")
    );
    assert_eq!(
        helper_protocol::root_path(&HelperRoot::ExternalTrash("Disk".to_owned()), 501),
        Path::new("/Volumes/Disk/.Trashes/501")
    );
}

#[test]
fn authorize_accepts_only_signed_admin_maccare_at_fixed_path() {
    assert_eq!(helper_protocol::authorize(&maccare_peer()), Ok(()));
    let mut other_path = maccare_peer();
    other_path.path = PathBuf::from("/tmp/maccare");
    let mut other_identifier = maccare_peer();
    other_identifier.identifier = Some("com.evil.app".to_owned());
    let mut unsigned = maccare_peer();
    unsigned.identifier = None;
    let mut invalid = maccare_peer();
    invalid.signature_valid = false;
    for peer in [other_path, other_identifier, unsigned, invalid] {
        assert!(helper_protocol::authorize(&peer).is_err(), "{peer:?}");
    }
    let mut standard_user = maccare_peer();
    standard_user.admin = false;
    assert_eq!(
        helper_protocol::authorize(&standard_user),
        Err("yönetici değil".to_owned())
    );
}

#[test]
fn erase_checks_identity_and_refuses_symlinks() {
    let (_guard, base, roots) = fake_roots();
    fs::create_dir_all(base.join("caches/com.example")).unwrap();
    fs::write(base.join("caches/com.example/Cache.db"), b"12345").unwrap();
    fs::write(base.join("outside.txt"), b"keep").unwrap();
    std::os::unix::fs::symlink(base.join("outside.txt"), base.join("caches/vendor/link")).unwrap();

    let good = erase_request(
        "com.example/Cache.db",
        &base.join("caches/com.example/Cache.db"),
    );
    let Request::Erase {
        root,
        rel,
        dev,
        ino,
        mode,
        auth,
    } = good.clone()
    else {
        unreachable!()
    };
    let mismatched = Request::Erase {
        root,
        rel,
        dev,
        ino: ino + 1,
        mode,
        auth,
    };
    let mismatch = helper_protocol::handle(&mismatched, 501, &roots);
    assert!(!mismatch.ok);
    assert!(base.join("caches/com.example/Cache.db").exists());

    let link = helper_protocol::handle(
        &erase_request("vendor/link", &base.join("caches/vendor/link")),
        501,
        &roots,
    );
    assert!(!link.ok, "sembolik bağlantı reddedilmeli");
    assert_eq!(fs::read(base.join("outside.txt")).unwrap(), b"keep");

    let done = helper_protocol::handle(&good, 501, &roots);
    assert_eq!(done.freed, Some(5), "{done:?}");
    assert!(!base.join("caches/com.example/Cache.db").exists());
    assert!(
        base.join("caches/com.example").is_dir(),
        "satıcı klasörü kalır"
    );
}

#[test]
fn system_roots_keep_top_level_and_shared_folders() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/vendor/a"), b"x").unwrap();
    fs::create_dir_all(base.join("caches/shared")).unwrap();
    fs::write(base.join("caches/shared/f"), b"x").unwrap();
    fs::set_permissions(
        base.join("caches/shared"),
        fs::Permissions::from_mode(0o1777),
    )
    .unwrap();

    let top = helper_protocol::handle(
        &erase_request("vendor", &base.join("caches/vendor")),
        501,
        &roots,
    );
    assert!(!top.ok);
    assert!(base.join("caches/vendor/a").exists());

    let shared = helper_protocol::handle(
        &erase_request("shared/f", &base.join("caches/shared/f")),
        501,
        &roots,
    );
    assert_eq!(
        shared.reason.as_deref(),
        Some("üst klasör paylaşımlı; silinmez")
    );
    assert!(base.join("caches/shared/f").exists());

    let normal = helper_protocol::handle(
        &erase_request("vendor/a", &base.join("caches/vendor/a")),
        501,
        &roots,
    );
    assert_eq!(normal.freed, Some(1), "{normal:?}");
    assert!(!base.join("caches/vendor/a").exists());
}

#[test]
fn erase_refuses_symlinked_parent_and_apple_items_even_unparsed() {
    let (_guard, base, roots) = fake_roots();
    fs::create_dir_all(base.join("elsewhere")).unwrap();
    fs::write(base.join("elsewhere/data.bin"), b"keep").unwrap();
    std::os::unix::fs::symlink(base.join("elsewhere"), base.join("caches/hop")).unwrap();
    fs::create_dir_all(base.join("caches/COM.APPLE.x")).unwrap();
    fs::write(base.join("caches/COM.APPLE.x/a"), b"keep").unwrap();

    let hop = erase_request("hop/data.bin", &base.join("elsewhere/data.bin"));
    assert!(!helper_protocol::handle(&hop, 501, &roots).ok);
    assert!(base.join("elsewhere/data.bin").exists());

    // `handle` doğrudan çağrılsa da (ayrıştırma atlansa da) Apple klasörü korunur.
    let apple = erase_request("COM.APPLE.x/a", &base.join("caches/COM.APPLE.x/a"));
    assert!(!helper_protocol::handle(&apple, 501, &roots).ok);
    assert!(base.join("caches/COM.APPLE.x/a").exists());
}

#[test]
fn os_errors_reach_the_client_as_fixed_text() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/vendor/gone"), b"x").unwrap();
    let request = erase_request("vendor/gone", &base.join("caches/vendor/gone"));
    fs::remove_file(base.join("caches/vendor/gone")).unwrap();

    let response = helper_protocol::handle(&request, 501, &roots);

    assert_eq!(response.reason.as_deref(), Some("öğe bulunamadı"));
}

#[test]
fn secure_erase_zeroes_through_the_helper() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/vendor/s.bin"), b"secret").unwrap();
    let mut request = erase_request("vendor/s.bin", &base.join("caches/vendor/s.bin"));
    if let Request::Erase { mode, .. } = &mut request {
        *mode = EraseMode::SecureDelete;
    }
    let response = helper_protocol::handle(&request, 501, &roots);
    assert_eq!(response.freed, Some(6), "{response:?}");
    assert!(!base.join("caches/vendor/s.bin").exists());
}

#[test]
fn erase_refusal_does_not_echo_inner_names() {
    let (_guard, base, roots) = fake_roots();
    fs::create_dir_all(base.join("caches/vendor/d")).unwrap();
    fs::write(base.join("caches/vendor/d/inner-secret-name"), b"x").unwrap();
    fs::hard_link(
        base.join("caches/vendor/d/inner-secret-name"),
        base.join("caches/vendor/other"),
    )
    .unwrap();
    let mut request = erase_request("vendor/d", &base.join("caches/vendor/d"));
    if let Request::Erase { mode, .. } = &mut request {
        *mode = EraseMode::SecureDelete;
    }

    let response = helper_protocol::handle(&request, 501, &roots);

    let reason = response.reason.unwrap();
    assert!(!reason.contains("inner-secret-name"), "{reason}");
    assert_eq!(
        reason,
        "dosyanın başka bağlantıları var; hiçbir şey silinmedi"
    );
    assert!(base.join("caches/vendor/d/inner-secret-name").exists());
}

#[test]
fn size_counts_only_erasable_bytes_of_one_root() {
    let (_guard, base, roots) = fake_roots();
    fs::create_dir_all(base.join("logs/a")).unwrap();
    fs::write(base.join("logs/a/x.log"), b"123").unwrap();
    // İki adlı sabit bağlantı bir kez sayılır.
    fs::write(base.join("logs/a/h1"), b"4444").unwrap();
    fs::hard_link(base.join("logs/a/h1"), base.join("logs/a/h2")).unwrap();
    // Üst düzey dosya silinemez (en az iki bileşen gerekir).
    fs::write(base.join("logs/y.log"), b"45").unwrap();
    std::os::unix::fs::symlink(base.join("logs/a/x.log"), base.join("logs/z.log")).unwrap();
    // Paylaşımlı klasörün içeriği silinemez.
    fs::create_dir_all(base.join("logs/shared")).unwrap();
    fs::write(base.join("logs/shared/f"), b"7777777").unwrap();
    fs::set_permissions(base.join("logs/shared"), fs::Permissions::from_mode(0o1777)).unwrap();
    // Silinemeyen Apple klasörü toplamı şişirmez.
    fs::create_dir_all(base.join("logs/Com.Apple.xpc")).unwrap();
    fs::write(base.join("logs/Com.Apple.xpc/big.log"), b"0123456789").unwrap();

    let response = helper_protocol::handle(
        &Request::Size {
            root: HelperRoot::SystemLogs,
        },
        501,
        &roots,
    );

    assert_eq!(response.bytes, Some(7), "{response:?}");
}

#[test]
fn size_fails_instead_of_reporting_a_partial_total() {
    let guard = tempfile::tempdir().unwrap();
    fs::create_dir_all(guard.path().join("a")).unwrap();
    for name in ["a/1", "a/2", "b"] {
        fs::write(guard.path().join(name), b"xy").unwrap();
    }
    let dir = Dir::open_ambient_dir(guard.path(), ambient_authority()).unwrap();
    let later = Instant::now() + Duration::from_secs(60);

    let enough = Budget {
        entries: 10,
        deadline: later,
    };
    assert_eq!(helper_protocol::measure(&dir, false, enough).unwrap(), 6);

    let few = Budget {
        entries: 2,
        deadline: later,
    };
    let error = helper_protocol::measure(&dir, false, few).unwrap_err();
    assert_eq!(error.to_string(), "ölçüm sınırı aşıldı");

    let late = Budget {
        entries: 10,
        deadline: Instant::now(),
    };
    assert!(helper_protocol::measure(&dir, false, late).is_err());
}

#[test]
fn fixed_roots_open_without_following_links_and_require_a_mounted_volume() {
    let guard = tempfile::tempdir().unwrap();
    let base = guard.path().canonicalize().unwrap();
    fs::create_dir_all(base.join("Library/Caches")).unwrap();
    fs::write(base.join("Library/Caches/a"), b"x").unwrap();
    fs::create_dir_all(base.join("Volumes/Disk/.Trashes/501")).unwrap();
    fs::create_dir_all(base.join("real/Logs")).unwrap();
    std::os::unix::fs::symlink(base.join("real/Logs"), base.join("Library/Logs")).unwrap();
    let top = Dir::open_ambient_dir(&base, ambient_authority()).unwrap();

    let caches = helper_protocol::open_fixed_root(&top, &HelperRoot::SystemCaches, 501).unwrap();
    assert!(caches.exists("a"));
    assert!(helper_protocol::open_fixed_root(&top, &HelperRoot::SystemLogs, 501).is_err());
    // Geçici klasör `Volumes` ile aynı diskte: bağlama noktası değil.
    let volume = HelperRoot::ExternalTrash("Disk".to_owned());
    assert!(helper_protocol::open_fixed_root(&top, &volume, 501).is_err());
    // Yerel disk denetimi gerçek bir yerel klasörü tanır.
    assert!(helper_protocol::is_local_volume(&top).unwrap());
}

/// İstemci el sıkışması: ilk satır `Challenge` ise `reply(nonce)` gönderilir
/// ve ikinci satır yanıttır; değilse (gönderen reddi) ilk satır yanıttır.
fn exchange(
    verifier: impl PeerVerifier + Send + 'static,
    roots: FakeRoots,
    reply: impl FnOnce(&str) -> Vec<u8>,
) -> Response {
    let (client, server) = UnixStream::pair().unwrap();
    let worker =
        std::thread::spawn(move || helper_protocol::serve_connection(&server, &verifier, &roots));
    let mut reader = BufReader::new(&client);
    let mut first = String::new();
    reader.read_line(&mut first).unwrap();
    let response: Response = match serde_json::from_str::<Challenge>(&first) {
        Ok(challenge) => {
            (&client).write_all(&reply(&challenge.nonce)).unwrap();
            let mut last = String::new();
            reader.read_line(&mut last).unwrap();
            serde_json::from_str(&last).unwrap()
        }
        Err(_) => serde_json::from_str(&first).unwrap(),
    };
    assert_eq!(worker.join().unwrap().unwrap(), response);
    response
}

/// İstemcinin göndereceği satır: `{"nonce":…,"request":<istek>}`.
fn envelope(nonce: &str, body: &str) -> Vec<u8> {
    format!("{{\"nonce\":\"{nonce}\",\"request\":{body}}}\n").into_bytes()
}

fn round_trip(
    verifier: impl PeerVerifier + Send + 'static,
    roots: FakeRoots,
    line: &str,
) -> Response {
    exchange(verifier, roots, |nonce| envelope(nonce, line.trim_end()))
}

fn erase_body(base: &Path) -> String {
    fs::write(base.join("caches/vendor/a.bin"), b"x").unwrap();
    serde_json::to_string(&erase_request(
        "vendor/a.bin",
        &base.join("caches/vendor/a.bin"),
    ))
    .unwrap()
}

#[test]
fn request_without_the_challenge_nonce_is_refused() {
    let (_guard, base, _roots) = fake_roots();
    let body = erase_body(&base);
    let send = |reply: &dyn Fn(&str) -> Vec<u8>| {
        exchange(FakeVerifier(maccare_peer()), FakeRoots(base.clone()), reply)
    };

    let wrong = send(&|_| envelope(&"0".repeat(64), &body));
    let bare = send(&|_| format!("{body}\n").into_bytes());
    let missing = send(&|_| format!("{{\"request\":{body}}}\n").into_bytes());
    let extra = send(&|nonce| {
        format!("{{\"nonce\":\"{nonce}\",\"uid\":0,\"request\":{body}}}\n").into_bytes()
    });

    for response in [wrong, bare, missing, extra] {
        assert!(!response.ok, "{response:?}");
    }
    assert!(base.join("caches/vendor/a.bin").exists());
}

/// Doğrulamadan önce tampona yazılan satır nonce'u bilemez; sonradan gelen
/// doğru satır da işlenmez (bağlantı başına tek istek).
#[test]
fn request_buffered_before_the_challenge_is_refused() {
    let (_guard, base, roots) = fake_roots();
    let body = erase_body(&base);
    let (client, server) = UnixStream::pair().unwrap();
    (&client)
        .write_all(&envelope(&"0".repeat(64), &body))
        .unwrap();
    let verifier = FakeVerifier(maccare_peer());
    let worker =
        std::thread::spawn(move || helper_protocol::serve_connection(&server, &verifier, &roots));
    let mut reader = BufReader::new(&client);
    let mut first = String::new();
    reader.read_line(&mut first).unwrap();
    let challenge: Challenge = serde_json::from_str(&first).unwrap();
    let _ = (&client).write_all(&envelope(&challenge.nonce, &body));

    let response = worker.join().unwrap().unwrap();

    assert!(!response.ok, "{response:?}");
    assert!(base.join("caches/vendor/a.bin").exists());
}

#[test]
fn sender_whose_token_changes_after_the_request_is_refused() {
    let (_guard, base, roots) = fake_roots();
    let body = erase_body(&base);

    let response = exchange(ShiftingVerifier(AtomicU32::new(1)), roots, |nonce| {
        envelope(nonce, &body)
    });

    assert!(!response.ok);
    assert!(response.reason.unwrap().contains("gönderen değişti"));
    assert!(base.join("caches/vendor/a.bin").exists());
}

#[test]
fn erase_runs_only_when_the_authorization_is_accepted() {
    let (_guard, base, _roots) = fake_roots();
    let body = erase_body(&base);
    let checks = std::sync::Arc::new(AtomicU32::new(0));

    let refused = exchange(
        RefusingAuth(checks.clone()),
        FakeRoots(base.clone()),
        |nonce| envelope(nonce, &body),
    );
    // Biçimi doğru ama doğrulayıcının kabul etmediği başka bir yetki.
    let other = body.replace(&auth_hex(), &"cd".repeat(32));
    let foreign = exchange(
        FakeVerifier(maccare_peer()),
        FakeRoots(base.clone()),
        |nonce| envelope(nonce, &other),
    );

    for response in [&refused, &foreign] {
        assert!(!response.ok);
        assert_eq!(response.reason.as_deref(), Some("yetki geçersiz"));
    }
    assert_eq!(checks.load(Ordering::SeqCst), 1);
    assert!(base.join("caches/vendor/a.bin").exists());

    // `size` ve `ping` yetki sormaz.
    for body in [r#"{"op":"size","root":"SystemLogs"}"#, r#"{"op":"ping"}"#] {
        let response = exchange(
            RefusingAuth(checks.clone()),
            FakeRoots(base.clone()),
            |nonce| envelope(nonce, body),
        );
        assert!(response.ok, "{response:?}");
    }
    assert_eq!(checks.load(Ordering::SeqCst), 1);

    let accepted = exchange(
        FakeVerifier(maccare_peer()),
        FakeRoots(base.clone()),
        |nonce| envelope(nonce, &body),
    );
    assert_eq!(accepted.freed, Some(1), "{accepted:?}");
    assert!(!base.join("caches/vendor/a.bin").exists());
}

/// Tam 512 bayt (yardımcının okuma parçası) ile biten geçerli ping zarfı.
fn padded_ping(nonce: &str) -> Vec<u8> {
    let mut line = envelope(nonce, r#"{"op":"ping"}"#);
    line.truncate(line.len() - 2);
    line.resize(510, b' ');
    line.extend_from_slice(b"}\n");
    line
}

#[test]
fn bytes_after_the_request_line_are_refused() {
    const EXTRA: &str = "istekten sonra fazla veri";
    // Aynı okumada gelen ikinci satır.
    let (_guard, _base, roots) = fake_roots();
    let same_read = exchange(FakeVerifier(maccare_peer()), roots, |nonce| {
        let mut bytes = envelope(nonce, r#"{"op":"ping"}"#);
        bytes.extend_from_slice(b"{\"op\":\"ping\"}\n");
        bytes
    });
    assert_eq!(same_read.reason.as_deref(), Some(EXTRA), "{same_read:?}");

    // Satır okuma parçasının sonunda biter; fazla bayt sokette kalır (FIONREAD).
    let (_guard, _base, roots) = fake_roots();
    let exact = exchange(FakeVerifier(maccare_peer()), roots, padded_ping);
    assert!(exact.ok, "dolgulu satır tek başına geçerli: {exact:?}");
    let (_guard, _base, roots) = fake_roots();
    let left_in_socket = exchange(FakeVerifier(maccare_peer()), roots, |nonce| {
        let mut bytes = padded_ping(nonce);
        bytes.push(b'x');
        bytes
    });
    assert_eq!(
        left_in_socket.reason.as_deref(),
        Some(EXTRA),
        "{left_in_socket:?}"
    );
}

#[test]
fn each_connection_gets_a_fresh_random_nonce() {
    let nonces = std::sync::Mutex::new(Vec::new());
    for _ in 0..2 {
        let (_guard, _base, roots) = fake_roots();
        let response = exchange(FakeVerifier(maccare_peer()), roots, |nonce| {
            nonces.lock().unwrap().push(nonce.to_owned());
            envelope(nonce, r#"{"op":"ping"}"#)
        });
        assert!(response.ok, "{response:?}");
    }
    let nonces = nonces.into_inner().unwrap();
    for nonce in &nonces {
        assert_eq!(nonce.len(), 64);
        assert!(nonce.bytes().all(|byte| byte.is_ascii_hexdigit()));
    }
    assert_ne!(nonces[0], nonces[1]);
}

#[test]
fn connection_from_unknown_sender_is_refused_before_reading() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/vendor/a.bin"), b"x").unwrap();
    let mut stranger = maccare_peer();
    stranger.path = PathBuf::from("/Users/x/evil");
    let request = serde_json::to_string(&erase_request(
        "vendor/a.bin",
        &base.join("caches/vendor/a.bin"),
    ))
    .unwrap();

    let response = round_trip(FakeVerifier(stranger), roots, &format!("{request}\n"));

    let reason = response.reason.unwrap();
    assert!(!response.ok);
    assert!(reason.contains("yönetici izni geçersiz"));
    assert!(!reason.contains("/Users/x/evil"), "iç yol yanıta sızmamalı");
    assert!(base.join("caches/vendor/a.bin").exists());
}

#[test]
fn connection_whose_sender_cannot_be_identified_is_refused() {
    let (_guard, _base, roots) = fake_roots();
    let response = round_trip(FailingVerifier, roots, "{\"op\":\"ping\"}\n");
    let reason = response.reason.unwrap();
    assert!(!response.ok);
    assert!(reason.contains("yönetici izni geçersiz"));
    assert!(!reason.contains("/private/secret"));
}

#[test]
fn connection_from_maccare_erases_and_pings() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/vendor/a.bin"), b"xyz").unwrap();
    let request = serde_json::to_string(&erase_request(
        "vendor/a.bin",
        &base.join("caches/vendor/a.bin"),
    ))
    .unwrap();

    let response = round_trip(FakeVerifier(maccare_peer()), roots, &format!("{request}\n"));
    assert_eq!(response.freed, Some(3), "{response:?}");
    assert!(!base.join("caches/vendor/a.bin").exists());

    let (_guard2, _base2, roots2) = fake_roots();
    let ping = round_trip(FakeVerifier(maccare_peer()), roots2, "{\"op\":\"ping\"}\n");
    assert!(ping.ok);
    assert_eq!(ping.version.as_deref(), Some(env!("CARGO_PKG_VERSION")));
}

#[test]
fn external_trash_is_scoped_to_the_sender_uid() {
    let (guard, base, _roots) = fake_roots();
    fs::create_dir_all(base.join("volumes/Disk/502")).unwrap();
    fs::write(base.join("volumes/Disk/501/f"), b"other").unwrap();
    fs::write(base.join("volumes/Disk/502/f"), b"mine").unwrap();
    let disk = || HelperRoot::ExternalTrash("Disk".to_owned());
    let mut sender = maccare_peer();
    sender.uid = 502;
    let send = |line: String| {
        round_trip(
            FakeVerifier(sender.clone()),
            FakeRoots(base.clone()),
            &format!("{line}\n"),
        )
    };

    // 501'in dosyasının kimliğiyle bile 502'nin klasörü dışına çıkılamaz.
    let other = erase_in(disk(), "f", &base.join("volumes/Disk/501/f"));
    assert!(!send(serde_json::to_string(&other).unwrap()).ok);
    // İstekte uid alanı kabul edilmez; uid yalnız gönderen kimliğinden gelir.
    let forged = serde_json::to_string(&other)
        .unwrap()
        .replacen('{', r#"{"uid":501,"#, 1);
    assert!(!send(forged).ok);
    assert_eq!(fs::read(base.join("volumes/Disk/501/f")).unwrap(), b"other");

    let mine = erase_in(disk(), "f", &base.join("volumes/Disk/502/f"));
    let done = send(serde_json::to_string(&mine).unwrap());
    assert_eq!(done.freed, Some(4), "{done:?}");
    assert!(!base.join("volumes/Disk/502/f").exists());
    assert!(base.join("volumes/Disk/501/f").exists());
    drop(guard);
}

#[test]
fn malformed_bytes_get_a_refusal_reply() {
    let (_guard, _base, roots) = fake_roots();
    let response = round_trip(FakeVerifier(maccare_peer()), roots, "\u{fffd}\n");
    assert!(!response.ok);
    let (_guard2, _base2, roots2) = fake_roots();
    let response = exchange(FakeVerifier(maccare_peer()), roots2, |_| {
        b"\xff\xfe\n".to_vec()
    });
    assert!(!response.ok);
}

#[test]
fn slow_senders_hit_one_total_deadline() {
    let (client, server) = UnixStream::pair().unwrap();
    let dripper = std::thread::spawn(move || {
        for _ in 0..20 {
            if (&client).write_all(b" ").is_err() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    });
    let started = Instant::now();

    let result = helper_protocol::read_request(&server, Duration::from_millis(200), "n");

    assert_eq!(result, Err("istek zaman aşımına uğradı".to_owned()));
    assert!(started.elapsed() < Duration::from_millis(600));
    dripper.join().unwrap();
}

/// Kural kurulamamış yardımcı: yetki hiç denetlenmez, her yetkiyi kabul ederdi.
struct NoEraseRule(std::sync::Arc<AtomicU32>);

impl PeerVerifier for NoEraseRule {
    fn token(&self, _stream: &UnixStream) -> io::Result<Token> {
        Ok([7; 8])
    }

    fn identify(&self, _token: &Token) -> io::Result<Peer> {
        Ok(maccare_peer())
    }

    fn check_erase_right(&self, _external_form: &[u8; 32]) -> Result<(), String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn erase_rule_ready(&self) -> bool {
        false
    }
}

#[test]
fn erase_without_the_rule_is_refused_with_its_own_reason() {
    let (_guard, base, roots) = fake_roots();
    let body = erase_body(&base);
    let checks = std::sync::Arc::new(AtomicU32::new(0));

    let response = round_trip(NoEraseRule(checks.clone()), roots, &body);

    assert_eq!(
        response.reason.as_deref(),
        Some(helper_protocol::ERASE_RULE_MISSING)
    );
    assert_ne!(
        helper_protocol::ERASE_RULE_MISSING,
        helper_protocol::AUTH_INVALID
    );
    assert_eq!(checks.load(Ordering::SeqCst), 0);
    assert!(base.join("caches/vendor/a.bin").exists());
}

/// `ping` kuralın hazır olup olmadığını bildirir; istemci parola sormadan durabilir.
#[test]
fn ping_reports_whether_the_erase_rule_is_ready() {
    let (_guard, _base, roots) = fake_roots();
    let missing = round_trip(
        NoEraseRule(std::sync::Arc::new(AtomicU32::new(0))),
        roots,
        r#"{"op":"ping"}"#,
    );
    let (_guard, _base, roots) = fake_roots();
    let ready = round_trip(FakeVerifier(maccare_peer()), roots, r#"{"op":"ping"}"#);

    assert!(missing.ok && ready.ok);
    assert_eq!(missing.rule_ready, Some(false));
    assert_eq!(ready.rule_ready, Some(true));
    // Alanı tanımayan eski yanıt da ayrıştırılır.
    let old: Response = serde_json::from_str(r#"{"ok":true,"version":"0.1.0"}"#).unwrap();
    assert_eq!(old.rule_ready, None);
}

#[test]
fn erase_debug_output_hides_the_external_form() {
    let request = erase_request("vendor/a.bin", Path::new("/"));
    let Request::Erase { auth, .. } = &request else {
        unreachable!()
    };

    let text = format!("{request:?} {request:#?}");

    assert!(!auth.is_empty());
    assert!(!text.contains(auth.as_str()), "{text}");
    assert!(text.contains("<redacted>"));
}

#[test]
fn reserved_maintenance_is_not_an_executable_helper_request() {
    // No socket, identity, helper process or Authorization Services in this test.
    for op in [
        "dns",
        "dns-flush",
        "snapshots",
        "thin",
        "icons",
        "maintenance",
    ] {
        let payload = serde_json::json!({"op": op});
        assert!(serde_json::from_value::<Request>(payload).is_err());
    }
    for key in ["action", "maintenance", "program", "snapshot"] {
        let mut payload = serde_json::json!({"op": "ping"});
        payload[key] = serde_json::json!("dns");
        assert!(serde_json::from_value::<Request>(payload).is_err());
    }
}
