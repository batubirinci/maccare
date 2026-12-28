"""Portable EDD adapter: use the production locking/cancellation implementation.
Only remove serde and Tauri attributes (Linux runner has no Tauri macOS runtime).
"""
from pathlib import Path
import subprocess
import tempfile
import shutil

root = Path(__file__).resolve().parents[1]
source = (root / 'src/tauri_commands/scan_control.rs').read_text()
source = source.replace('use serde::Serialize;', '').replace(', Serialize)]', ')]')
source = '\n'.join(line for line in source.splitlines() if not line.lstrip().startswith(('#[tauri::command', '#[serde(')))
with tempfile.TemporaryDirectory() as tmp:
    d=Path(tmp)
    d.joinpath('scan_control.rs').write_text(source)
    shutil.copyfile(root/'src/tauri_commands/guide_owner.rs', d/'guide_owner.rs')
    d.joinpath('main.rs').write_text('''
mod guide_owner;
fn describe_error(e: &std::io::Error) -> String {e.to_string()}
mod scan_control;
#[test]
fn cannot_touch_a_different_scan_or_start_after_cancellation() {
    use scan_control::*;
    use std::{sync::{Arc, Barrier}, thread};
    let first=begin_guided_scan().unwrap();
    let barrier = Arc::new(Barrier::new(2)); let worker = Arc::clone(&barrier);
    let job = thread::spawn(move || run_scoped(Some(first), |stop,_|{
        worker.wait();worker.wait();assert!(stop.load(std::sync::atomic::Ordering::Relaxed));Ok(())
    }));
    barrier.wait();
    assert!(begin_guided_scan().is_err());
    stop_guided_scan(first);barrier.wait();job.join().unwrap().unwrap();
    assert!(run_scoped::<()>(Some(first),|_,_|panic!("revoked before start")).is_err());
    let second=begin_guided_scan().unwrap();
    run_scoped(Some(second),|stop,_|{
        stop_guided_scan(first);assert!(!stop.load(std::sync::atomic::Ordering::Relaxed));Ok(())
    }).unwrap();
    run(|stop,_|{stop_guided_scan(second);assert!(!stop.load(std::sync::atomic::Ordering::Relaxed));Ok(())}).unwrap();
}
''')
    out=d/'gate'
    subprocess.run(['rustc','--edition=2024','--test','-A','dead_code',str(d/'main.rs'),'-o',str(out)],check=True)
    subprocess.run([str(out)],check=True)
