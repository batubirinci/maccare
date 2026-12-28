//! Child processes are fixed by the caller. Never inherit shell, user environment, stdin, or stderr UI.
use std::{
    ffi::OsStr,
    io::{self, Read},
    os::fd::AsRawFd,
    path::Path,
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

pub struct Output {
    pub ok: bool,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
}
struct Guard(Child);
impl Drop for Guard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn nonblock(fd: i32) -> Option<()> {
    // SAFETY: only F_GETFL/F_SETFL applied to our still-open pipe.
    unsafe {
        let flags = libc::fcntl(fd, libc::F_GETFL);
        (flags >= 0 && libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) >= 0).then_some(())
    }
}
fn drain<R: Read>(r: &mut R, out: &mut Vec<u8>, max: usize) -> Option<()> {
    let mut buf = [0; 4096];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return Some(()),
            Ok(n) => {
                if out.len().saturating_add(n) > max {
                    return None;
                }
                out.extend_from_slice(&buf[..n])
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => return Some(()),
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        }
    }
}
pub fn run(
    program: &Path,
    args: &[&OsStr],
    timeout: Duration,
    max: usize,
    cancel: &AtomicBool,
) -> Option<Output> {
    if cancel.load(Ordering::Relaxed) || !program.is_absolute() {
        return None;
    }
    let mut child = Guard(
        Command::new(program)
            .args(args)
            .env_clear()
            .env("LC_ALL", "C")
            .env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin")
            .current_dir("/")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .ok()?,
    );
    let (mut stdout, mut stderr) = (child.0.stdout.take()?, child.0.stderr.take()?);
    nonblock(stdout.as_raw_fd())?;
    nonblock(stderr.as_raw_fd())?;
    let mut out = Vec::new();
    let mut err = Vec::new();
    let deadline = Instant::now() + timeout;
    loop {
        if cancel.load(Ordering::Relaxed) || Instant::now() >= deadline {
            return None;
        }
        drain(&mut stdout, &mut out, max)?;
        drain(&mut stderr, &mut err, 8192)?;
        if let Some(status) = child.0.try_wait().ok()? {
            drain(&mut stdout, &mut out, max)?;
            drain(&mut stderr, &mut err, 8192)?;
            return Some(Output {
                ok: status.success(),
                out,
                err,
            });
        }
        thread::sleep(Duration::from_millis(10));
    }
}
pub fn fixed(
    program: &'static str,
    args: &[&'static str],
    max: usize,
    cancel: &AtomicBool,
) -> Option<Output> {
    run(
        Path::new(program),
        &args.iter().map(OsStr::new).collect::<Vec<_>>(),
        Duration::from_secs(2),
        max,
        cancel,
    )
}
