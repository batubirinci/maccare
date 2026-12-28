//! Synthetic commands only; no disk enumeration, tmutil, shell or real user data.
#[path = "../src/scanner/bounded_child.rs"]
mod bounded_child;
use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn fixture(code: &str, cap: usize, ms: u64) -> Option<String> {
    let child = Command::new("python3")
        .arg("-c")
        .arg(code)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    bounded_child::capture(child, cap, Duration::from_millis(ms))
}

#[test]
fn capture_is_bounded_and_safely_distinguishes_failure() {
    assert_eq!(fixture("print('ok')", 32, 2_000).as_deref(), Some("ok\n"));
    assert!(fixture("print('x' * 400_000)", 256, 2_000).is_none());
    assert!(
        fixture(
            "import sys;sys.stdout.buffer.write(bytes([255]))",
            256,
            2_000
        )
        .is_none()
    );
    assert!(fixture("raise SystemExit(2)", 256, 2_000).is_none());
}
#[test]
fn timeout_does_not_wait_for_inherited_pipe_or_sleeping_producer() {
    let t = Instant::now();
    assert!(fixture("import time;time.sleep(5)", 256, 65).is_none());
    assert!(fixture("import subprocess,sys;subprocess.Popen([sys.executable,'-c','import time;time.sleep(.8)'])",256,150).is_none());
    assert!(t.elapsed() < Duration::from_secs(2));
}
