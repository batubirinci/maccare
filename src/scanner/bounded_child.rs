//! Bounded output for the read-only snapshot listing subprocess.
use std::{
    io::{self, Read},
    os::fd::AsRawFd,
    process::Child,
    time::{Duration, Instant},
};

pub fn capture(mut child: Child, max: usize, timeout: Duration) -> Option<String> {
    let mut result = || {
        let mut pipe = child.stdout.take()?;
        let fd = pipe.as_raw_fd();
        // SAFETY: pipe owns fd; F_GETFL and F_SETFL change only this read endpoint.
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return None;
        }
        let deadline = Instant::now().checked_add(timeout)?;
        let mut bytes = Vec::new();
        let mut buf = [0u8; 8192];
        let mut eof = false;
        loop {
            if Instant::now() >= deadline {
                return None;
            }
            if !eof {
                match pipe.read(&mut buf) {
                    Ok(0) => eof = true,
                    Ok(n) if bytes.len().checked_add(n)? <= max => {
                        bytes.extend_from_slice(&buf[..n]);
                        continue;
                    }
                    Ok(_) => return None,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
                    Err(_) => return None,
                }
            }
            if let Some(status) = child.try_wait().ok()? {
                if !status.success() {
                    return None;
                }
                if eof {
                    return String::from_utf8(bytes).ok();
                }
            }
            std::thread::sleep(Duration::from_millis(8));
        }
    };
    let output = result();
    // Drop stdout on return instead of stranding a reader thread if a
    // subprocess's descendant kept the pipe open. Never signal an unrelated PID.
    if !matches!(child.try_wait(), Ok(Some(_))) {
        let _ = child.kill();
        let _ = child.wait();
    }
    output
}
