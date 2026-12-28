#!/usr/bin/env python3
"""Type-check the unchanged security modules against the real Darwin Rust target.
Only the neighboring app types/command attribute are stubbed: this is not an app
build or SDK/runtime validation. Does not run host probes or call any Security API.
"""
import os
import pathlib
import sys
import subprocess
import shutil
import tempfile

repo = pathlib.Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as td:
    b = pathlib.Path(td)
    for d in ["src/wrapper", "attr/src"]:
        (b / d).mkdir(parents=True, exist_ok=True)
    shutil.copy(repo / "Cargo.lock", b / "Cargo.lock")
    (b / "src/wrapper/security").symlink_to(repo / "src/tauri_commands/security", target_is_directory=True)
    (b / "Cargo.toml").write_text('''[package]
name="maccare-security-darwin-contract"
version="0.0.0"
edition="2024"
[dependencies]
local-attribute={path="attr"}
libc="=0.2.190"
cap-std="=4.0.3"
core-foundation-sys="=0.8.7"
serde={version="=1.0.229",features=["derive"]}
serde_json="1"
plist="=1.10.1"
''')
    (b / "attr/Cargo.toml").write_text('''[package]
name="local-attribute"
version="0.0.0"
edition="2024"
[lib]
proc-macro=true
''')
    (b / "attr/src/lib.rs").write_text('''#[proc_macro_attribute]
pub fn command(_:proc_macro::TokenStream, item:proc_macro::TokenStream)->proc_macro::TokenStream{item}
''')
    (b / "src/lib.rs").write_text('''
#![allow(dead_code,unused_imports)]
extern crate self as tauri;
pub use local_attribute::command;
mod wrapper;
mod scanner{
use std::{path::Path,io};use cap_std::fs::Dir;
pub fn open_verified_home(_: &Path)->io::Result<Dir>{unimplemented!()}
pub mod trash_probe{use super::*;pub fn open_trash(_: &Dir)->io::Result<Dir>{unimplemented!()}}
}
mod persistence{
use std::path::Path;
pub struct LocalStore;
pub struct Rules;
impl Rules{
 pub fn excludes(&self,_: &Path)->bool{unimplemented!()}
 pub fn protects_selection(&self,_: &Path)->bool{unimplemented!()}
 pub fn integrity_issue(&self)->Option<&'static str>{unimplemented!()}
}
impl LocalStore{pub fn exclusion_rules(_: &Path)->Rules{unimplemented!()}}
}
''')
    (b / "src/wrapper/mod.rs").write_text('''
pub mod security;
pub fn get_verified_home()->Result<std::path::PathBuf,String>{unimplemented!()}
pub mod scan_control{
use std::{io,sync::atomic::AtomicBool};
pub fn run<T>(_:impl FnOnce(&AtomicBool,&dyn Fn(usize))->io::Result<T>)->Result<T,String>{unimplemented!()}
pub fn cancelled_error()->io::Error{unimplemented!()}
pub fn cancel(){unimplemented!()}
}
pub mod helper{pub fn registration_observation()->&'static str{unimplemented!()}}
''')
    cmd = ["cargo", "clippy", "--offline", "--target", "aarch64-apple-darwin", "--lib","--", "-D", "warnings"]
    sys.exit(subprocess.run(cmd, cwd=b,env=os.environ.copy()).returncode)
