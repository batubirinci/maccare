//! Uygulama tarafı yardımcı istemcisi: sahte taşıyıcı, sahte yetkilendirici,
//! geçici klasörler ve geçici sokette `serve_connection` çalıştıran sahte
//! yardımcı. Gerçek yardımcı soketi, SMAppService kaydı, AuthorizationCopyRights
//! ve root işlemi kullanılmaz.
#![allow(dead_code)]

#[path = "../src/cleanup.rs"]
mod cleanup;
#[path = "../src/eraser.rs"]
mod eraser;
#[path = "../src/helper_protocol.rs"]
mod helper_protocol;
#[path = "../src/model.rs"]
mod model;
#[path = "../src/motion.rs"]
mod motion;
#[path = "../src/persistence.rs"]
mod persistence;
#[path = "../src/scanner/mod.rs"]
mod scanner;
#[path = "../src/startup.rs"]
mod startup;
#[path = "../src/system_metrics.rs"]
mod system_metrics;
#[path = "../src/tauri_commands/mod.rs"]
mod tauri_commands;
#[path = "../src/theme.rs"]
mod theme;

use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    fs,
    io::{self, BufRead as _, BufReader, Write as _},
    os::unix::{
        fs::{MetadataExt as _, PermissionsExt as _},
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    rc::Rc,
    thread::JoinHandle,
};

use cap_std::{ambient_authority, fs::Dir};
use helper_protocol::{
    APP_EXECUTABLE, APP_IDENTIFIER, AUTH_INVALID, EraseMode, HelperRoot, Peer, PeerVerifier,
    Request, Response, RootOpener, Token,
};
use model::DisposalMode;
use tauri_commands::helper::{
    self, Authorizer, HelperTransport, SocketTransport, SystemCleanDto, SystemItemDto,
};

/// İstekleri kaydeder; yanıtı verilen işlevle üretir.
struct FakeTransport<F: Fn(&Request) -> io::Result<Response>> {
    seen: RefCell<Vec<Request>>,
    reply: F,
}

impl<F: Fn(&Request) -> io::Result<Response>> HelperTransport for FakeTransport<F> {
    fn call(&self, request: &Request) -> io::Result<Response> {
        self.seen.borrow_mut().push(request.clone());
        (self.reply)(request)
    }
}

fn fake<F: Fn(&Request) -> io::Result<Response>>(reply: F) -> FakeTransport<F> {
    FakeTransport {
        seen: RefCell::new(Vec::new()),
        reply,
    }
}

fn unreachable_helper(_: &Request) -> io::Result<Response> {
    Err(io::Error::from(io::ErrorKind::NotFound))
}

fn ok_with(response: Response) -> impl Fn(&Request) -> io::Result<Response> {
    move |_| {
        Ok(Response {
            ok: true,
            ..response.clone()
        })
    }
}

fn freed(bytes: u64) -> io::Result<Response> {
    Ok(Response {
        ok: true,
        freed: Some(bytes),
        ..Response::default()
    })
}

/// Sırayla verilen sonuçları döner; her yetki bırakıldığında sayaç artar.
struct FakeAuthorizer {
    results: RefCell<VecDeque<Result<String, String>>>,
    acquired: Cell<usize>,
    released: Rc<Cell<usize>>,
}

struct FakeGrant {
    hex: String,
    released: Rc<Cell<usize>>,
}

impl AsRef<str> for FakeGrant {
    fn as_ref(&self) -> &str {
        &self.hex
    }
}

impl Drop for FakeGrant {
    fn drop(&mut self) {
        self.released.set(self.released.get() + 1);
    }
}

impl Authorizer for FakeAuthorizer {
    type Grant = FakeGrant;

    fn acquire(&self) -> Result<FakeGrant, String> {
        self.acquired.set(self.acquired.get() + 1);
        let next = self
            .results
            .borrow_mut()
            .pop_front()
            .expect("beklenmeyen yetki isteği");
        next.map(|hex| FakeGrant {
            hex,
            released: Rc::clone(&self.released),
        })
    }
}

fn authorizer(results: &[Result<&str, &str>]) -> FakeAuthorizer {
    FakeAuthorizer {
        results: RefCell::new(
            results
                .iter()
                .map(|result| result.map(str::to_owned).map_err(str::to_owned))
                .collect(),
        ),
        acquired: Cell::new(0),
        released: Rc::new(Cell::new(0)),
    }
}

const HEX_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const HEX_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn temp() -> (tempfile::TempDir, PathBuf) {
    let guard = tempfile::tempdir().unwrap();
    let path = guard.path().canonicalize().unwrap();
    (guard, path)
}

fn item(rel: &str, ino: u64) -> SystemItemDto {
    SystemItemDto {
        rel: rel.to_owned(),
        dev: 7,
        ino,
    }
}

fn erases(transport_seen: &[Request]) -> Vec<(String, String)> {
    transport_seen
        .iter()
        .filter_map(|request| match request {
            Request::Erase { rel, auth, .. } => Some((rel.clone(), auth.clone())),
            _ => None,
        })
        .collect()
}

fn clean(
    home: &Path,
    items: &[SystemItemDto],
    mode: DisposalMode,
    transport: &impl HelperTransport,
    auth: &FakeAuthorizer,
) -> Result<SystemCleanDto, String> {
    // Seçilen her öğe son taramadandır.
    helper::clean_system_root_with(
        home,
        &HelperRoot::SystemLogs,
        items,
        items,
        mode,
        transport,
        auth,
    )
}

// --- Sistem kökü satırları ---------------------------------------------------

#[test]
fn rows_need_admin_when_helper_is_missing_and_list_vendor_contents() {
    let (_guard, base) = temp();
    let caches = base.join("caches");
    fs::create_dir_all(caches.join("com.example.app/sub")).unwrap();
    fs::write(caches.join("com.example.app/a.cache"), b"x").unwrap();
    std::os::unix::fs::symlink(base.join("elsewhere"), caches.join("com.example.app/link"))
        .unwrap();
    fs::create_dir_all(caches.join("com.apple.iconservices")).unwrap();
    fs::write(caches.join("com.apple.iconservices/x"), b"x").unwrap();
    fs::create_dir_all(caches.join("COM.APPLE.Other")).unwrap();
    fs::write(caches.join("COM.APPLE.Other/y"), b"x").unwrap();
    fs::write(caches.join("stale.db"), b"x").unwrap();
    std::os::unix::fs::symlink(base.join("elsewhere"), caches.join("link")).unwrap();
    let shared = caches.join("shared");
    fs::create_dir_all(&shared).unwrap();
    fs::write(shared.join("z"), b"x").unwrap();
    fs::set_permissions(&shared, fs::Permissions::from_mode(0o777)).unwrap();
    let locked = caches.join("locked");
    fs::create_dir_all(&locked).unwrap();
    fs::write(locked.join("w"), b"x").unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();

    let rows = helper::scan_system_roots_with(
        &[(HelperRoot::SystemCaches, caches)],
        &fake(unreachable_helper),
    );
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(rows.len(), 1);
    assert!(rows[0].needs_admin);
    assert_eq!(rows[0].bytes, None);
    assert_eq!(rows[0].issue.as_deref(), Some("Yönetici izni gerekli"));
    let rels: Vec<_> = rows[0].items.iter().map(|item| item.rel.as_str()).collect();
    assert_eq!(
        rels,
        ["com.example.app/a.cache", "com.example.app/sub"],
        "üst düzey dosya, com.apple*, paylaşımlı klasör ve bağlantılar listelenmez"
    );
    assert_eq!(rows[0].unlisted_folders, 1, "okunamayan satıcı klasörü");
}

#[test]
fn external_trash_rows_list_top_level_entries() {
    let (_guard, base) = temp();
    let trash = base.join("trash");
    fs::create_dir_all(trash.join("Old Folder")).unwrap();
    fs::write(trash.join("old.zip"), b"x").unwrap();

    let rows = helper::scan_system_roots_with(
        &[(HelperRoot::ExternalTrash("Disk".to_owned()), trash.clone())],
        &fake(unreachable_helper),
    );

    let rels: Vec<_> = rows[0].items.iter().map(|item| item.rel.as_str()).collect();
    assert_eq!(rels, ["Old Folder", "old.zip"]);
    let meta = fs::symlink_metadata(trash.join("old.zip")).unwrap();
    assert_eq!(
        (rows[0].items[1].dev, rows[0].items[1].ino),
        (meta.dev(), meta.ino())
    );
}

#[test]
fn rows_take_size_from_helper() {
    let (_guard, base) = temp();
    fs::create_dir_all(base.join("logs")).unwrap();
    let transport = fake(ok_with(Response {
        bytes: Some(4096),
        ..Response::default()
    }));

    let rows =
        helper::scan_system_roots_with(&[(HelperRoot::SystemLogs, base.join("logs"))], &transport);

    assert!(!rows[0].needs_admin);
    assert_eq!(rows[0].bytes, Some(4096));
    assert_eq!(
        transport.seen.borrow().as_slice(),
        [Request::Size {
            root: HelperRoot::SystemLogs
        }]
    );
}

#[test]
fn volume_on_same_device_is_not_an_external_trash() {
    let (_guard, base) = temp();
    let volumes = base.join("Volumes");
    fs::create_dir_all(volumes.join("Fake/.Trashes/501")).unwrap();
    std::os::unix::fs::symlink("/", volumes.join("Macintosh HD")).unwrap();

    let roots = helper::system_root_paths(&volumes, 501);

    assert_eq!(
        roots
            .iter()
            .map(|(root, _)| root.clone())
            .collect::<Vec<_>>(),
        [HelperRoot::SystemCaches, HelperRoot::SystemLogs]
    );
}

// --- Sistem kökü temizliği (K8) ----------------------------------------------

#[test]
fn trash_mode_is_refused_before_any_request_or_prompt() {
    let (_guard, home) = temp();
    let transport = fake(|_: &Request| freed(1));
    let auth = authorizer(&[]);

    assert!(
        clean(
            &home,
            &[item("v/a.log", 70)],
            DisposalMode::Trash,
            &transport,
            &auth
        )
        .is_err()
    );
    assert!(transport.seen.borrow().is_empty());
    assert_eq!(auth.acquired.get(), 0);
}

#[test]
fn missing_helper_fails_before_the_password_prompt() {
    let (_guard, home) = temp();
    let transport = fake(unreachable_helper);
    let auth = authorizer(&[]);

    let error = clean(
        &home,
        &[item("v/a.log", 70)],
        DisposalMode::Delete,
        &transport,
        &auth,
    )
    .unwrap_err();

    assert!(error.contains("Yönetici izni gerekli"), "{error}");
    assert_eq!(auth.acquired.get(), 0);
}

#[test]
fn cancelled_prompt_sends_no_erase() {
    let (_guard, home) = temp();
    let transport = fake(|_: &Request| freed(1));
    let auth = authorizer(&[Err("Yönetici izni verilmedi; hiçbir öğe silinmedi.")]);

    let error = clean(
        &home,
        &[item("v/a.log", 70)],
        DisposalMode::Delete,
        &transport,
        &auth,
    )
    .unwrap_err();

    assert!(error.contains("verilmedi"), "{error}");
    assert!(erases(&transport.seen.borrow()).is_empty());
}

#[test]
fn one_grant_per_operation_is_sent_with_every_erase_and_destroyed_once() {
    let (_guard, home) = temp();
    let items = [item("v/a.log", 70), item("v/b.log", 71)];
    let transport = fake(|request: &Request| match request {
        Request::Erase { rel, .. } if rel == "v/b.log" => {
            Ok(Response::fail("öğe taramadan sonra değişti"))
        }
        _ => freed(10),
    });
    let auth = authorizer(&[Ok(HEX_A)]);

    let report = clean(&home, &items, DisposalMode::SecureDelete, &transport, &auth).unwrap();

    assert_eq!(report.moved_count, 1);
    assert_eq!(report.failed_count, 1);
    assert_eq!(report.skipped_count, 0);
    assert_eq!(report.freed_bytes, 10);
    assert!(report.issues[0].contains("v/b.log"), "{:?}", report.issues);
    assert!(
        report.issues.iter().all(|issue| !issue.contains(HEX_A)),
        "yetki dış biçimi rapora yazılmaz"
    );
    assert_eq!(transport.seen.borrow()[0], Request::Ping {});
    assert_eq!(
        transport.seen.borrow()[1],
        Request::Erase {
            root: HelperRoot::SystemLogs,
            rel: "v/a.log".to_owned(),
            dev: 7,
            ino: 70,
            mode: EraseMode::SecureDelete,
            auth: HEX_A.to_owned(),
        }
    );
    assert_eq!(
        erases(&transport.seen.borrow()),
        [
            ("v/a.log".to_owned(), HEX_A.to_owned()),
            ("v/b.log".to_owned(), HEX_A.to_owned())
        ]
    );
    assert_eq!(auth.acquired.get(), 1);
    assert_eq!(auth.released.get(), 1);
}

#[test]
fn expired_grant_is_destroyed_renewed_once_and_the_same_item_retried() {
    let (_guard, home) = temp();
    let items = [item("v/a.log", 70), item("v/b.log", 71)];
    let transport = fake(|request: &Request| match request {
        Request::Erase { auth, .. } if auth == HEX_A => Ok(Response::fail(AUTH_INVALID)),
        _ => freed(5),
    });
    let auth = authorizer(&[Ok(HEX_A), Ok(HEX_B)]);

    let report = clean(&home, &items, DisposalMode::Delete, &transport, &auth).unwrap();

    assert_eq!(report.moved_count, 2);
    assert_eq!(report.failed_count, 0);
    assert_eq!(
        erases(&transport.seen.borrow()),
        [
            ("v/a.log".to_owned(), HEX_A.to_owned()),
            ("v/a.log".to_owned(), HEX_B.to_owned()),
            ("v/b.log".to_owned(), HEX_B.to_owned())
        ]
    );
    assert_eq!(auth.acquired.get(), 2);
    assert_eq!(auth.released.get(), 2, "eski ve yeni yetki bırakıldı");
}

#[test]
fn second_invalid_grant_stops_and_skips_the_rest() {
    let (_guard, home) = temp();
    let items = [
        item("v/a.log", 70),
        item("v/b.log", 71),
        item("v/c.log", 72),
    ];
    let transport = fake(|request: &Request| match request {
        Request::Erase { rel, .. } if rel == "v/a.log" => freed(3),
        Request::Erase { .. } => Ok(Response::fail(AUTH_INVALID)),
        _ => freed(0),
    });
    let auth = authorizer(&[Ok(HEX_A), Ok(HEX_B)]);

    let report = clean(&home, &items, DisposalMode::Delete, &transport, &auth).unwrap();

    assert_eq!(report.moved_count, 1);
    assert_eq!(report.skipped_count, 2);
    assert_eq!(
        erases(&transport.seen.borrow()),
        [
            ("v/a.log".to_owned(), HEX_A.to_owned()),
            ("v/b.log".to_owned(), HEX_A.to_owned()),
            ("v/b.log".to_owned(), HEX_B.to_owned())
        ],
        "durduktan sonra istek gitmez"
    );
    assert!(
        report.issues.iter().any(|issue| issue.contains("atlandı")),
        "{:?}",
        report.issues
    );
    assert_eq!(auth.released.get(), 2);
    assert_eq!(
        report.attempted,
        [item("v/a.log", 70)],
        "yetki yüzünden yürütülmeyen öğeler taramada kalır"
    );
}

#[test]
fn cancelled_renewal_stops_and_skips_the_rest() {
    let (_guard, home) = temp();
    let items = [item("v/a.log", 70), item("v/b.log", 71)];
    let transport = fake(|request: &Request| match request {
        Request::Erase { .. } => Ok(Response::fail(AUTH_INVALID)),
        _ => freed(0),
    });
    let auth = authorizer(&[Ok(HEX_A), Err("Yönetici izni verilmedi.")]);

    let report = clean(&home, &items, DisposalMode::Delete, &transport, &auth).unwrap();

    assert_eq!(report.moved_count, 0);
    assert_eq!(report.skipped_count, 2);
    assert_eq!(erases(&transport.seen.borrow()).len(), 1);
    assert_eq!(auth.released.get(), 1);
    assert!(report.attempted.is_empty());
}

#[test]
fn grant_is_destroyed_when_the_operation_panics() {
    let (_guard, home) = temp();
    let transport = fake(|request: &Request| match request {
        Request::Ping {} => freed(0),
        _ => panic!("taşıyıcı çöktü"),
    });
    let auth = authorizer(&[Ok(HEX_A)]);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        clean(
            &home,
            &[item("v/a.log", 70)],
            DisposalMode::Delete,
            &transport,
            &auth,
        )
    }));

    assert!(result.is_err());
    assert_eq!(auth.released.get(), 1);
}

#[test]
fn empty_selection_asks_for_nothing() {
    let (_guard, home) = temp();
    let transport = fake(|_: &Request| freed(0));
    let auth = authorizer(&[]);

    let report = clean(&home, &[], DisposalMode::Delete, &transport, &auth).unwrap();

    assert_eq!(report.moved_count, 0);
    assert!(transport.seen.borrow().is_empty());
}

// --- Durum ------------------------------------------------------------------

#[test]
fn status_reports_reachability_version_approval_and_rejection() {
    let same = helper::status_with(
        "enabled",
        &fake(ok_with(Response {
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            ..Response::default()
        })),
    );
    assert!(same.reachable);
    assert_eq!(same.issue, None);

    let stale = helper::status_with(
        "enabled",
        &fake(ok_with(Response {
            version: Some("0.0.1".to_owned()),
            ..Response::default()
        })),
    );
    assert!(stale.issue.unwrap().contains("sürümü"));

    let rejected = helper::status_with(
        "enabled",
        &fake(|_: &Request| {
            Ok(Response::fail(
                "yönetici izni geçersiz: beklenmeyen istemci",
            ))
        }),
    );
    assert!(!rejected.reachable);
    assert!(rejected.issue.unwrap().contains("yönetici izni geçersiz"));

    let no_rule = helper::status_with(
        "enabled",
        &fake(ok_with(Response {
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            rule_ready: Some(false),
            ..Response::default()
        })),
    );
    assert!(no_rule.reachable);
    assert!(
        no_rule
            .issue
            .unwrap()
            .contains(helper_protocol::ERASE_RULE_MISSING)
    );

    let pending = helper::status_with("requiresApproval", &fake(unreachable_helper));
    assert!(pending.issue.unwrap().contains("onay bekliyor"));

    let missing = helper::status_with("notRegistered", &fake(unreachable_helper));
    assert!(!missing.reachable);
    assert_eq!(
        missing.issue, None,
        "kayıtsızken bağlantı hatası sorun sayılmaz"
    );
}

// --- Uçtan uca: geçici sokette gerçek protokol sunucusu -----------------------

struct FakeRoots(PathBuf);

impl RootOpener for FakeRoots {
    fn open(&self, root: &HelperRoot, _uid: u32) -> io::Result<Dir> {
        let name = match root {
            HelperRoot::SystemCaches => "caches",
            HelperRoot::SystemLogs => "logs",
            HelperRoot::ExternalTrash(_) => "trash",
        };
        Dir::open_ambient_dir(self.0.join(name), ambient_authority())
    }
}

/// Uygulama kimliği; yetki yalnız `HEX_A` dış biçimiyle geçer.
struct AppVerifier {
    accept: bool,
}

impl PeerVerifier for AppVerifier {
    fn token(&self, _stream: &UnixStream) -> io::Result<Token> {
        Ok([1; 8])
    }

    fn identify(&self, _token: &Token) -> io::Result<Peer> {
        Ok(Peer {
            uid: 501,
            admin: true,
            path: PathBuf::from(if self.accept {
                APP_EXECUTABLE
            } else {
                "/tmp/evil"
            }),
            identifier: Some(APP_IDENTIFIER.to_owned()),
            signature_valid: true,
        })
    }

    fn check_erase_right(&self, external_form: &[u8; 32]) -> Result<(), String> {
        if external_form == &[0xaa; 32] {
            Ok(())
        } else {
            Err("yanlış yetki".to_owned())
        }
    }

    fn erase_rule_ready(&self) -> bool {
        true
    }
}

/// `connections` bağlantıya `serve_connection` ile hizmet eden sahte yardımcı.
fn serve(
    dir: &Path,
    roots: PathBuf,
    connections: usize,
    accept: bool,
) -> (PathBuf, JoinHandle<()>) {
    let socket = dir.join("h.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let handle = std::thread::spawn(move || {
        let roots = FakeRoots(roots);
        let verifier = AppVerifier { accept };
        for _ in 0..connections {
            let (stream, _) = listener.accept().unwrap();
            helper_protocol::serve_connection(&stream, &verifier, &roots).unwrap();
        }
    });
    (socket, handle)
}

#[test]
fn socket_transport_completes_the_nonce_handshake() {
    let (_guard, base) = temp();
    let (socket, server) = serve(&base, base.clone(), 1, true);

    let response = own_socket(socket).call(&Request::Ping {}).unwrap();

    server.join().unwrap();
    assert!(response.ok);
    assert_eq!(response.version.as_deref(), Some(env!("CARGO_PKG_VERSION")));
}

#[test]
fn socket_transport_returns_the_rejection_line() {
    let (_guard, base) = temp();
    let (socket, server) = serve(&base, base.clone(), 1, false);

    let response = own_socket(socket).call(&Request::Ping {}).unwrap();

    server.join().unwrap();
    assert!(!response.ok);
    assert!(
        response
            .reason
            .unwrap()
            .starts_with("yönetici izni geçersiz")
    );
}

#[test]
fn system_clean_erases_through_the_real_protocol() {
    let (_guard, base) = temp();
    let logs = base.join("logs");
    fs::create_dir_all(logs.join("vendor")).unwrap();
    fs::write(logs.join("vendor/old.log"), vec![0u8; 300]).unwrap();
    fs::write(logs.join("vendor/keep.log"), b"k").unwrap();
    let home = base.join("home");
    fs::create_dir_all(&home).unwrap();
    let rows = helper::scan_system_roots_with(
        &[(HelperRoot::SystemLogs, logs.clone())],
        &fake(unreachable_helper),
    );
    let selected: Vec<_> = rows[0]
        .items
        .iter()
        .filter(|item| item.rel == "vendor/old.log")
        .cloned()
        .collect();
    // Ping + tek erase = iki bağlantı.
    let (socket, server) = serve(&base, base.clone(), 2, true);
    let auth = authorizer(&[Ok(HEX_A)]);

    let report = helper::clean_system_root_with(
        &home,
        &HelperRoot::SystemLogs,
        &selected,
        &rows[0].items,
        DisposalMode::Delete,
        &own_socket(socket),
        &auth,
    )
    .unwrap();

    server.join().unwrap();
    assert_eq!(report.moved_count, 1, "{:?}", report.issues);
    assert_eq!(report.freed_bytes, 300);
    assert!(!logs.join("vendor/old.log").exists());
    assert!(logs.join("vendor/keep.log").exists());
    assert_eq!(auth.released.get(), 1);
}

// --- Gözden geçirme düzeltmeleri ----------------------------------------------

/// Yalnız bu test sürecinin uid'iyle dinleyen sokete güvenen taşıyıcı.
fn own_socket(path: PathBuf) -> SocketTransport {
    SocketTransport {
        path,
        // SAFETY: salt okunur kimlik sorgusu.
        peer_uid: unsafe { libc::getuid() },
    }
}

#[test]
fn socket_not_owned_by_the_expected_uid_gets_no_bytes() {
    let (_guard, base) = temp();
    let socket = base.join("fake.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut received = Vec::new();
        std::io::Read::read_to_end(&mut stream, &mut received).unwrap();
        received
    });

    let error = SocketTransport {
        path: socket,
        peer_uid: 0,
    }
    .call(&Request::Ping {})
    .unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
    assert!(
        error.to_string().contains("bağlantısına güvenilemedi"),
        "{error}"
    );
    assert!(
        server.join().unwrap().is_empty(),
        "sahte sunucuya bayt gitmez"
    );
}

#[test]
fn reply_cut_after_the_request_reports_a_possible_partial_erase() {
    let (_guard, base) = temp();
    let socket = base.join("cut.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    // Her bağlantıda el sıkışır, isteği okur ve yanıt vermeden kapatır.
    let server = std::thread::spawn(move || {
        for _ in 0..2 {
            let (stream, _) = listener.accept().unwrap();
            (&stream).write_all(b"{\"nonce\":\"n\"}\n").unwrap();
            let mut line = String::new();
            BufReader::new(&stream).read_line(&mut line).unwrap();
        }
    });
    let transport = own_socket(socket);

    let erase = transport
        .call(&Request::Erase {
            root: HelperRoot::SystemLogs,
            rel: "v/a.log".to_owned(),
            dev: 1,
            ino: 2,
            mode: EraseMode::Delete,
            auth: HEX_A.to_owned(),
        })
        .unwrap_err();
    let ping = transport.call(&Request::Ping {}).unwrap_err();

    server.join().unwrap();
    assert_eq!(erase.to_string(), helper::REPLY_CUT);
    assert_eq!(
        helper::REPLY_CUT,
        "Süre sınırı aşıldı; öğe kısmen silinmiş olabilir."
    );
    assert_eq!(ping.to_string(), "yardımcıdan yanıt alınamadı");
}

#[test]
fn authorization_ffi_layout_and_external_form_without_prompt() {
    assert_eq!(size_of::<helper::AuthorizationItem>(), 32);
    assert_eq!(size_of::<helper::AuthorizationItemSet>(), 16);

    // AuthorizationCreate(NULL, NULL, 0) → MakeExternalForm → Free; CopyRights yok.
    // -60008 (errAuthorizationInternal): giriş yapılmış kullanıcı oturumu dışında
    // (ssh, ajan sanal alanı) authd güvenlik oturumu bulamaz; yalnız bu kod atlanır.
    let no_session = helper::auth_failure_text(-60008);
    let skip = |error: &str| {
        let skipped = error == no_session;
        if skipped {
            eprintln!(
                "authorization_ffi_layout_and_external_form_without_prompt: Authorization kısmı atlandı: güvenlik oturumu yok (-60008)"
            );
        }
        skipped
    };
    let mut grant = match helper::SecGrant::create() {
        Ok(grant) => grant,
        Err(error) if skip(&error) => return,
        Err(error) => panic!("{error}"),
    };
    match grant.make_external_form() {
        Ok(()) => {}
        Err(error) if skip(&error) => return,
        Err(error) => panic!("{error}"),
    }
    let hex = grant.as_ref();

    assert_eq!(hex.len(), 64);
    assert!(
        hex.bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    );
    assert!(helper_protocol::decode_auth(hex).is_ok());
}

#[test]
fn authorization_failures_have_readable_turkish_text() {
    for status in [-60005, -60006, -60007, -1] {
        let text = helper::auth_failure_text(status);
        assert!(text.ends_with("hiçbir öğe silinmedi."), "{text}");
    }
    assert!(helper::auth_failure_text(-60005).contains("reddedildi"));
    assert!(helper::auth_failure_text(-60006).contains("verilmedi"));
    assert!(helper::auth_failure_text(-60007).contains("istenemedi"));
    assert!(helper::auth_failure_text(-1).contains("hata kodu -1"));
}

#[test]
fn rows_are_capped_and_report_the_truncated_count() {
    let (_guard, base) = temp();
    let logs = base.join("logs");
    fs::create_dir_all(logs.join("vendor")).unwrap();
    for index in 0..helper::MAX_ROOT_ITEMS + 3 {
        fs::write(logs.join(format!("vendor/{index:05}.log")), b"").unwrap();
    }

    let rows = helper::scan_system_roots_with(
        &[(HelperRoot::SystemLogs, logs)],
        &fake(unreachable_helper),
    );

    assert_eq!(rows[0].items.len(), helper::MAX_ROOT_ITEMS);
    assert_eq!(rows[0].truncated_count, 3);
    assert_eq!(rows[0].items[0].rel, "vendor/00000.log");
}

#[test]
fn symlinked_trashes_folder_is_not_a_user_trash() {
    let (_guard, base) = temp();
    let real = base.join("Real");
    fs::create_dir_all(real.join(".Trashes/501")).unwrap();
    let linked = base.join("Linked");
    fs::create_dir_all(base.join("elsewhere/501")).unwrap();
    fs::create_dir_all(&linked).unwrap();
    std::os::unix::fs::symlink(base.join("elsewhere"), linked.join(".Trashes")).unwrap();

    assert_eq!(
        helper::user_trash(&real, 501),
        Some(real.join(".Trashes/501"))
    );
    assert_eq!(helper::user_trash(&linked, 501), None);
    assert_eq!(helper::user_trash(&real, 502), None);
}

#[test]
fn items_outside_the_last_scan_are_skipped() {
    let (_guard, home) = temp();
    let scanned = [item("v/a.log", 70), item("v/b.log", 71)];
    let requested = [
        item("v/a.log", 70),
        // Aynı yol, farklı kimlik.
        item("v/b.log", 99),
        item("/etc/passwd", 1),
    ];
    let transport = fake(|_: &Request| freed(1));
    let auth = authorizer(&[Ok(HEX_A)]);

    let report = helper::clean_system_root_with(
        &home,
        &HelperRoot::SystemLogs,
        &requested,
        &scanned,
        DisposalMode::Delete,
        &transport,
        &auth,
    )
    .unwrap();

    assert_eq!(report.moved_count, 1);
    assert_eq!(report.skipped_count, 2);
    assert_eq!(
        report
            .issues
            .iter()
            .filter(|issue| issue.contains("taramada olmayan öğe"))
            .count(),
        2,
        "{:?}",
        report.issues
    );
    assert_eq!(
        erases(&transport.seen.borrow()),
        [("v/a.log".to_owned(), HEX_A.to_owned())]
    );
}

#[test]
fn nothing_from_the_scan_asks_for_no_password() {
    let (_guard, home) = temp();
    let transport = fake(|_: &Request| freed(1));
    let auth = authorizer(&[]);

    let report = helper::clean_system_root_with(
        &home,
        &HelperRoot::SystemLogs,
        &[item("v/a.log", 70)],
        &[],
        DisposalMode::Delete,
        &transport,
        &auth,
    )
    .unwrap();

    assert_eq!(report.skipped_count, 1);
    assert!(transport.seen.borrow().is_empty());
    assert_eq!(auth.acquired.get(), 0);
}

#[test]
fn last_system_scan_is_remembered_per_root_and_consumed_after_cleaning() {
    let logs_item = item("v/a.log", 70);
    let rows = vec![helper::SystemRootDto {
        root: HelperRoot::SystemLogs,
        title: String::new(),
        path: String::new(),
        bytes: None,
        needs_admin: false,
        items: vec![logs_item.clone(), item("v/b.log", 71)],
        unlisted_folders: 0,
        truncated_count: 0,
        issue: None,
    }];

    helper::remember_system_scan(&rows);

    assert_eq!(helper::scanned_items(&HelperRoot::SystemCaches), []);
    assert_eq!(helper::scanned_items(&HelperRoot::SystemLogs).len(), 2);
    helper::forget_scanned(&HelperRoot::SystemLogs, &[logs_item]);
    assert_eq!(
        helper::scanned_items(&HelperRoot::SystemLogs),
        [item("v/b.log", 71)]
    );
}

#[test]
fn missing_erase_rule_stops_without_a_second_prompt() {
    let (_guard, home) = temp();
    let items = [item("v/a.log", 70), item("v/b.log", 71)];
    let transport = fake(|request: &Request| match request {
        Request::Erase { .. } => Ok(Response::fail(helper_protocol::ERASE_RULE_MISSING)),
        _ => freed(0),
    });
    let auth = authorizer(&[Ok(HEX_A)]);

    let report = clean(&home, &items, DisposalMode::Delete, &transport, &auth).unwrap();

    assert_eq!(auth.acquired.get(), 1, "yenileme yok");
    assert_eq!(report.skipped_count, 2);
    assert_eq!(erases(&transport.seen.borrow()).len(), 1);
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue.contains(helper_protocol::ERASE_RULE_MISSING))
    );
}

#[test]
fn ping_without_the_erase_rule_stops_before_the_password_prompt() {
    let (_guard, home) = temp();
    let transport = fake(ok_with(Response {
        rule_ready: Some(false),
        ..Response::default()
    }));
    let auth = authorizer(&[]);

    let error = clean(
        &home,
        &[item("v/a.log", 70)],
        DisposalMode::Delete,
        &transport,
        &auth,
    )
    .unwrap_err();

    assert!(
        error.contains(helper_protocol::ERASE_RULE_MISSING),
        "{error}"
    );
    assert_eq!(auth.acquired.get(), 0);
    assert_eq!(transport.seen.borrow().as_slice(), [Request::Ping {}]);
}

#[test]
fn transport_error_mid_operation_moves_on_and_never_leaks_the_external_form() {
    let (_guard, home) = temp();
    let items = [item("v/a.log", 70), item("v/b.log", 71)];
    let transport = fake(|request: &Request| match request {
        Request::Erase { rel, .. } if rel == "v/a.log" => {
            Err(io::Error::new(io::ErrorKind::TimedOut, helper::REPLY_CUT))
        }
        _ => freed(4),
    });
    let auth = authorizer(&[Ok(HEX_A)]);

    let report = clean(&home, &items, DisposalMode::Delete, &transport, &auth).unwrap();

    assert_eq!(report.moved_count, 1);
    assert_eq!(report.failed_count, 1);
    assert!(
        report.issues[0].contains("kısmen silinmiş"),
        "{:?}",
        report.issues
    );
    assert!(report.issues.iter().all(|issue| !issue.contains(HEX_A)));

    // Err dönen yollar da dış biçimi taşımaz.
    let cancel = authorizer(&[Err("Yönetici izni verilmedi; hiçbir öğe silinmedi.")]);
    for result in [
        clean(&home, &items, DisposalMode::Trash, &transport, &auth),
        clean(
            &home,
            &items,
            DisposalMode::Delete,
            &fake(unreachable_helper),
            &auth,
        ),
        clean(&home, &items, DisposalMode::Delete, &transport, &cancel),
    ] {
        let error = result.unwrap_err();
        assert!(!error.contains(HEX_A) && !error.contains(HEX_B), "{error}");
    }
}

// --- Bayat kayıt (uygulama değiştirildikten sonra) -----------------------------

/// launchd soketi tutar ama yardımcıyı başlatamaz: bağlantı kurulur, Challenge
/// hiç gelmez. Dinleyici hiç `accept` etmez.
#[test]
fn socket_that_never_sends_a_challenge_reports_helper_not_started() {
    let (_guard, base) = temp();
    let socket = base.join("stale.sock");
    let _listener = UnixListener::bind(&socket).unwrap();
    let started = std::time::Instant::now();

    let error = own_socket(socket).call(&Request::Ping {}).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotConnected);
    assert_eq!(error.to_string(), helper::HELPER_NOT_STARTED);
    assert!(started.elapsed() < helper::CHALLENGE_TIMEOUT + std::time::Duration::from_secs(2));
}

#[test]
fn socket_closed_before_the_challenge_reports_helper_not_started() {
    let (_guard, base) = temp();
    let socket = base.join("closed.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let server = std::thread::spawn(move || drop(listener.accept().unwrap()));

    let error = own_socket(socket).call(&Request::Ping {}).unwrap_err();

    server.join().unwrap();
    assert_eq!(error.kind(), io::ErrorKind::NotConnected);
}

#[test]
fn enabled_registration_without_a_running_helper_needs_repair() {
    let not_started = || io::Error::new(io::ErrorKind::NotConnected, helper::HELPER_NOT_STARTED);
    let stale = helper::status_with("enabled", &fake(move |_: &Request| Err(not_started())));

    assert!(!stale.reachable);
    assert!(stale.needs_repair);
    assert!(
        stale
            .issue
            .as_deref()
            .unwrap()
            .contains("Yardımcı başlatılamıyor (uygulama güncellendikten sonra kayıt yenilenmeli)")
    );

    // Kayıtsızken ya da onay beklerken onarım önerilmez; sağlam yardımcıda da.
    for registration in ["notRegistered", "requiresApproval", "notFound"] {
        let dto = helper::status_with(registration, &fake(move |_: &Request| Err(not_started())));
        assert!(!dto.needs_repair, "{registration}");
    }
    let healthy = helper::status_with(
        "enabled",
        &fake(ok_with(Response {
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            ..Response::default()
        })),
    );
    assert!(!healthy.needs_repair);
}

/// Kayıt çağrılarını sırasıyla kaydeden sahte SMAppService.
struct FakeDaemon {
    calls: RefCell<Vec<&'static str>>,
    status: Cell<&'static str>,
    /// `register` sonrası durum.
    after_register: &'static str,
    unregister_fails: bool,
}

impl helper::DaemonService for FakeDaemon {
    fn status(&self) -> &'static str {
        self.calls.borrow_mut().push("status");
        self.status.get()
    }

    fn register(&self) -> Result<(), String> {
        self.calls.borrow_mut().push("register");
        self.status.set(self.after_register);
        Ok(())
    }

    fn unregister(&self) -> Result<(), String> {
        self.calls.borrow_mut().push("unregister");
        if self.unregister_fails {
            return Err("Operation not permitted".to_owned());
        }
        self.status.set("notRegistered");
        Ok(())
    }

    fn open_login_items(&self) {
        self.calls.borrow_mut().push("open_login_items");
    }
}

fn daemon(after_register: &'static str, unregister_fails: bool) -> FakeDaemon {
    FakeDaemon {
        calls: RefCell::new(Vec::new()),
        status: Cell::new("enabled"),
        after_register,
        unregister_fails,
    }
}

#[test]
fn repair_unregisters_then_registers_and_requeries() {
    let fake_daemon = daemon("enabled", false);
    let transport = fake(ok_with(Response {
        version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        ..Response::default()
    }));

    let dto =
        helper::repair_with(&idle(), &fake_daemon, &transport, std::time::Duration::ZERO).unwrap();

    assert_eq!(
        fake_daemon.calls.borrow().as_slice(),
        ["status", "unregister", "register", "status"]
    );
    assert_eq!(dto.registration, "enabled");
    assert!(dto.reachable && !dto.needs_repair);
    assert_eq!(transport.seen.borrow().as_slice(), [Request::Ping {}]);
}

#[test]
fn repair_that_needs_approval_again_opens_login_items() {
    let fake_daemon = daemon("requiresApproval", false);

    let dto = helper::repair_with(
        &idle(),
        &fake_daemon,
        &fake(unreachable_helper),
        std::time::Duration::ZERO,
    )
    .unwrap();

    assert_eq!(
        fake_daemon.calls.borrow().as_slice(),
        [
            "status",
            "unregister",
            "register",
            "status",
            "open_login_items"
        ]
    );
    assert_eq!(dto.registration, "requiresApproval");
}

#[test]
fn failed_unregister_stops_the_repair() {
    let fake_daemon = daemon("enabled", true);

    let error = helper::repair_with(
        &idle(),
        &fake_daemon,
        &fake(unreachable_helper),
        std::time::Duration::ZERO,
    )
    .unwrap_err();

    assert!(error.contains("Operation not permitted"), "{error}");
    assert_eq!(
        fake_daemon.calls.borrow().as_slice(),
        ["status", "unregister"]
    );
}

/// Her test kendi etkinlik sayacını kullanır (küresel sayaç paralel testleri bozardı).
fn idle() -> helper::HelperActivity {
    helper::HelperActivity::new()
}

/// Onarım yalnız etkin (ama bayat) kayıtta: onay bekleyen ya da kayıtsız
/// serviste `unregister` onayı/kaydı boşuna siler.
#[test]
fn repair_requires_an_enabled_registration() {
    for status in ["requiresApproval", "notRegistered", "notFound"] {
        let fake_daemon = daemon("enabled", false);
        fake_daemon.status.set(status);

        let error = helper::repair_with(
            &idle(),
            &fake_daemon,
            &fake(unreachable_helper),
            std::time::Duration::ZERO,
        )
        .unwrap_err();

        assert!(error.contains("kayıt etkin değil"), "{status}: {error}");
        assert_eq!(
            fake_daemon.calls.borrow().as_slice(),
            ["status"],
            "{status}"
        );
    }
}

/// Temizlik ve ölçüm (sıralı yardımcıyı meşgul eder) iç içe/eşzamanlı olabilir:
/// sayaç, biri bitince diğeri sürerken meşgul kalır.
#[test]
fn activity_counter_stays_busy_until_every_guard_ends() {
    let activity = idle();
    assert!(!activity.busy());
    let clean = activity.begin();
    let measure = activity.begin();
    drop(clean);
    assert!(activity.busy(), "ölçüm hâlâ sürüyor");
    drop(measure);
    assert!(!activity.busy());
}

#[test]
fn registration_changes_and_status_probe_wait_while_the_helper_is_busy() {
    let activity = idle();
    let _measuring = activity.begin();
    let fake_daemon = daemon("enabled", false);
    let transport = fake(unreachable_helper);

    for result in [
        helper::repair_with(
            &activity,
            &fake_daemon,
            &transport,
            std::time::Duration::ZERO,
        ),
        helper::register_with(&activity, &fake_daemon, &transport),
        helper::unregister_with(&activity, &fake_daemon, &transport),
    ] {
        assert_eq!(result.unwrap_err(), helper::CLEAN_BUSY);
    }
    assert!(fake_daemon.calls.borrow().is_empty(), "kayda dokunulmaz");

    let status = helper::status_for(&activity, &fake_daemon, &transport);
    assert!(!status.needs_repair, "meşgulken bayat sayılmaz");
    assert_eq!(status.issue.as_deref(), Some(helper::CLEAN_BUSY));
    assert!(transport.seen.borrow().is_empty(), "meşgulken yoklama yok");
}

/// Soğuk başlatma 3 sn'yi aştı (`NotConnected`): istek hiç gönderilmedi. İşlem
/// durur (her öğede 3 sn beklenmez); bu ve kalan öğeler atlanır, taramada kalır.
#[test]
fn helper_that_does_not_start_stops_the_operation_and_skips_the_rest() {
    let (_guard, home) = temp();
    let items = [
        item("v/a.log", 70),
        item("v/b.log", 71),
        item("v/c.log", 72),
    ];
    let transport = fake(|request: &Request| match request {
        Request::Erase { rel, .. } if rel == "v/b.log" => Err(io::Error::new(
            io::ErrorKind::NotConnected,
            helper::HELPER_NOT_STARTED,
        )),
        _ => freed(2),
    });
    let auth = authorizer(&[Ok(HEX_A)]);

    let report = clean(&home, &items, DisposalMode::Delete, &transport, &auth).unwrap();

    assert_eq!(report.moved_count, 1);
    assert_eq!(report.failed_count, 0);
    assert_eq!(report.skipped_count, 2);
    assert_eq!(report.attempted, [item("v/a.log", 70)]);
    assert_eq!(erases(&transport.seen.borrow()).len(), 2, "c gönderilmez");
    assert!(
        report
            .issues
            .iter()
            .any(|issue| issue == "2 öğe atlandı: yardımcı başlatılamadı"),
        "{:?}",
        report.issues
    );
    assert_eq!(auth.released.get(), 1);
}

/// unregister ile register arasındaki beklemede ölçüm başlarsa kayıt silinmiş
/// kalmamalı: onarım kaydı tamamlar.
struct BusyAfterUnregister<'a> {
    inner: FakeDaemon,
    activity: &'a helper::HelperActivity,
    started: RefCell<Option<helper::ActivityGuard<'a>>>,
}

impl helper::DaemonService for BusyAfterUnregister<'_> {
    fn status(&self) -> &'static str {
        self.inner.status()
    }

    fn register(&self) -> Result<(), String> {
        self.inner.register()
    }

    fn unregister(&self) -> Result<(), String> {
        let result = self.inner.unregister();
        *self.started.borrow_mut() = Some(self.activity.begin());
        result
    }

    fn open_login_items(&self) {
        self.inner.open_login_items();
    }
}

#[test]
fn repair_finishes_registering_even_if_the_helper_becomes_busy_meanwhile() {
    let activity = idle();
    let fake_daemon = BusyAfterUnregister {
        inner: daemon("enabled", false),
        activity: &activity,
        started: RefCell::new(None),
    };

    let result = helper::repair_with(
        &activity,
        &fake_daemon,
        &fake(unreachable_helper),
        std::time::Duration::ZERO,
    );

    assert!(result.is_ok(), "{result:?}");
    assert_eq!(
        fake_daemon.inner.calls.borrow().as_slice(),
        ["status", "unregister", "register", "status"]
    );
    assert_eq!(result.unwrap().registration, "enabled");
}
