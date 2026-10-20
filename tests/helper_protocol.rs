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
    os::unix::{fs::MetadataExt as _, net::UnixStream},
    path::{Path, PathBuf},
};

use cap_std::{ambient_authority, fs::Dir};
use helper_protocol::{
    APP_EXECUTABLE, APP_IDENTIFIER, EraseMode, HelperRoot, Peer, PeerVerifier, Request, Response,
    RootOpener,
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
    fn identify(&self, _stream: &UnixStream) -> io::Result<Peer> {
        Ok(self.0.clone())
    }
}

fn maccare_peer() -> Peer {
    Peer {
        uid: 501,
        path: PathBuf::from(APP_EXECUTABLE),
        identifier: Some(APP_IDENTIFIER.to_owned()),
        signature_valid: true,
    }
}

fn fake_roots() -> (tempfile::TempDir, PathBuf, FakeRoots) {
    let guard = tempfile::tempdir().unwrap();
    let base = guard.path().canonicalize().unwrap();
    for dir in ["caches", "logs", "volumes/Disk/501"] {
        fs::create_dir_all(base.join(dir)).unwrap();
    }
    (guard, base.clone(), FakeRoots(base))
}

fn erase_request(rel: &str, path: &Path) -> Request {
    let meta = fs::symlink_metadata(path).unwrap();
    Request::Erase {
        root: HelperRoot::SystemCaches,
        rel: rel.to_owned(),
        dev: meta.dev(),
        ino: meta.ino(),
        mode: EraseMode::Delete,
    }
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
        helper_protocol::parse_request(
            r#"{"op":"erase","root":"SystemCaches","rel":"com.example/Cache.db","dev":1,"ino":2,"mode":"Delete"}"#
        ),
        Ok(Request::Erase {
            root: HelperRoot::SystemCaches,
            rel: "com.example/Cache.db".to_owned(),
            dev: 1,
            ino: 2,
            mode: EraseMode::Delete,
        })
    );
    assert_eq!(
        helper_protocol::parse_request("{\"op\":\"ping\"}\n"),
        Ok(Request::Ping)
    );
}

#[test]
fn rejects_unlisted_roots_paths_and_modes() {
    let erase = |root: &str, rel: &str, mode: &str| {
        format!(r#"{{"op":"erase","root":{root},"rel":"{rel}","dev":1,"ino":2,"mode":"{mode}"}}"#)
    };
    for line in [
        r#"{"op":"size","root":"System"}"#.to_owned(),
        r#"{"op":"size","root":{"ExternalTrash":".."}}"#.to_owned(),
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
        erase("\"SystemCaches\"", "com.apple.iconservices", "Delete"),
        // APFS büyük-küçük harf duyarsız: aynı klasörün farklı yazımı.
        erase("\"SystemCaches\"", "COM.APPLE.iconservices", "Delete"),
        erase("\"SystemLogs\"", "Com.Apple.xpc/log.txt", "Delete"),
        erase("\"SystemLogs\"", "com.apple", "Delete"),
        erase("\"SystemCaches\"", "x", "Trash"),
        format!(
            r#"{{"op":"size","root":"SystemLogs","pad":"{}"}}"#,
            "x".repeat(9000)
        ),
    ] {
        assert!(
            helper_protocol::parse_request(&line).is_err(),
            "kabul edilmemeli: {line}"
        );
    }
    // Harici Çöp'te kullanıcının kendi com.apple.* dosyası olabilir.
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
        helper_protocol::parse_request(&erase("\"SystemCaches\"", "com.applesoft", "Delete"))
            .is_ok()
    );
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
fn authorize_accepts_only_signed_maccare_at_fixed_path() {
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
}

#[test]
fn erase_checks_identity_and_refuses_symlinks() {
    let (_guard, base, roots) = fake_roots();
    fs::create_dir_all(base.join("caches/com.example")).unwrap();
    fs::write(base.join("caches/com.example/Cache.db"), b"12345").unwrap();
    fs::write(base.join("outside.txt"), b"keep").unwrap();
    std::os::unix::fs::symlink(base.join("outside.txt"), base.join("caches/link")).unwrap();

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
    };
    let mismatch = helper_protocol::handle(&mismatched, 501, &roots);
    assert!(!mismatch.ok);
    assert!(base.join("caches/com.example/Cache.db").exists());

    let link = helper_protocol::handle(
        &erase_request("link", &base.join("caches/link")),
        501,
        &roots,
    );
    assert!(!link.ok, "sembolik bağlantı reddedilmeli");
    assert_eq!(fs::read(base.join("outside.txt")).unwrap(), b"keep");

    let done = helper_protocol::handle(&good, 501, &roots);
    assert_eq!(done.freed, Some(5), "{done:?}");
    assert!(!base.join("caches/com.example/Cache.db").exists());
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
    let apple = erase_request("COM.APPLE.x", &base.join("caches/COM.APPLE.x"));
    assert!(!helper_protocol::handle(&apple, 501, &roots).ok);
    assert!(base.join("caches/COM.APPLE.x/a").exists());
}

#[test]
fn secure_erase_zeroes_through_the_helper() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/s.bin"), b"secret").unwrap();
    let mut request = erase_request("s.bin", &base.join("caches/s.bin"));
    if let Request::Erase { mode, .. } = &mut request {
        *mode = EraseMode::SecureDelete;
    }
    let response = helper_protocol::handle(&request, 501, &roots);
    assert_eq!(response.freed, Some(6), "{response:?}");
    assert!(!base.join("caches/s.bin").exists());
}

#[test]
fn size_sums_regular_files_of_one_root() {
    let (_guard, base, roots) = fake_roots();
    fs::create_dir_all(base.join("logs/a")).unwrap();
    fs::write(base.join("logs/a/x.log"), b"123").unwrap();
    fs::write(base.join("logs/y.log"), b"45").unwrap();
    std::os::unix::fs::symlink(base.join("logs/y.log"), base.join("logs/z.log")).unwrap();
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

    assert_eq!(response.bytes, Some(5), "{response:?}");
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
}

fn round_trip(verifier: FakeVerifier, roots: FakeRoots, line: &str) -> Response {
    let (client, server) = UnixStream::pair().unwrap();
    let worker =
        std::thread::spawn(move || helper_protocol::serve_connection(&server, &verifier, &roots));
    (&client).write_all(line.as_bytes()).unwrap();
    let mut reply = String::new();
    BufReader::new(&client).read_line(&mut reply).unwrap();
    worker.join().unwrap().unwrap();
    serde_json::from_str(&reply).unwrap()
}

#[test]
fn connection_from_unknown_sender_is_refused_before_reading() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/a.bin"), b"x").unwrap();
    let mut stranger = maccare_peer();
    stranger.path = PathBuf::from("/Users/x/evil");
    let request =
        serde_json::to_string(&erase_request("a.bin", &base.join("caches/a.bin"))).unwrap();

    let response = round_trip(FakeVerifier(stranger), roots, &format!("{request}\n"));

    assert!(!response.ok);
    assert!(response.reason.unwrap().contains("yönetici izni geçersiz"));
    assert!(base.join("caches/a.bin").exists());
}

#[test]
fn connection_from_maccare_erases_and_pings() {
    let (_guard, base, roots) = fake_roots();
    fs::write(base.join("caches/a.bin"), b"xyz").unwrap();
    let request =
        serde_json::to_string(&erase_request("a.bin", &base.join("caches/a.bin"))).unwrap();

    let response = round_trip(FakeVerifier(maccare_peer()), roots, &format!("{request}\n"));
    assert_eq!(response.freed, Some(3), "{response:?}");
    assert!(!base.join("caches/a.bin").exists());

    let (_guard2, _base2, roots2) = fake_roots();
    let ping = round_trip(FakeVerifier(maccare_peer()), roots2, "{\"op\":\"ping\"}\n");
    assert!(ping.ok);
    assert_eq!(ping.version.as_deref(), Some(env!("CARGO_PKG_VERSION")));
}

#[test]
fn malformed_bytes_get_a_refusal_reply() {
    let (_guard, _base, roots) = fake_roots();
    let (client, server) = UnixStream::pair().unwrap();
    let verifier = FakeVerifier(maccare_peer());
    let worker =
        std::thread::spawn(move || helper_protocol::serve_connection(&server, &verifier, &roots));
    (&client).write_all(b"\xff\xfe\n").unwrap();
    let mut reply = String::new();
    BufReader::new(&client).read_line(&mut reply).unwrap();
    worker.join().unwrap().unwrap();
    let response: Response = serde_json::from_str(&reply).unwrap();
    assert!(!response.ok);
}
