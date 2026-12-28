#!/usr/bin/env python3
"""RT-01..07 defensive static contracts. No executable probes, attack input, OS or user data."""
import json
import pathlib
import sys
root=pathlib.Path(__file__).resolve().parents[1]
s=lambda f:(root/f).read_text()
checks={}
def includes(path,*markers):
    text=s(path);return all(marker in text for marker in markers)
checks["RT-01"]=includes("src/helper_protocol.rs","fn serve_connection","pub const MAX_LINE","fn is_apple_name","if envelope.nonce != nonce","fn validate_erase","rel.components().count() < 2") and includes("src/bin/maccare-helper.rs","erase_rule_matches","erase_rule_ready")
checks["RT-02"]=includes("src/scanner/leftovers.rs","normalize_bundle_id(&identity.bundle_id)","filter_map(|id| normalize_bundle_id(id))","Component::ParentDir","NAME_BLOCKLIST") and includes("src/scanner/bundle_identity.rs","to_ascii_lowercase","is_ascii")
checks["RT-03"]=includes("src/cleanup.rs","fn rename_exclusive","libc::RENAME_EXCL","parent_identity.is_none_or","source_identity","trash_identity")
checks["RT-04"]=includes("src/eraser.rs","fn preflight(","fn preflight_entry(","nlink()","has_blocking_flags(")
checks["RT-05"]=includes("src/tauri_commands/disk_map.rs","meta.dev(), meta.ino()","state.scope.is_protected(segments)") and includes("src/scanner/disk_map.rs","HOME_PROTECTED_TREES","to_ascii_lowercase()")
photos=s("src/scanner/photos.rs")
checks["RT-06"]=("opened.take(MAX_INPUT_BYTES + 1)" in photos and 0<=photos.find("check_dimensions(header_w, header_h)?")<photos.find("let cg_image = unsafe { CGImageSourceCreateImageAtIndex"))
c=json.loads(s("tauri.conf.json"))["app"]["security"]
checks["RT-07"]=("script-src 'self'" in c["csp"].split("; ") and set(c["assetProtocol"]["scope"])=={"$HOME/Downloads/**","$HOME/Pictures/**","$HOME/Desktop/**","$HOME/Documents/**"} and all(t not in s("ui/views-security.js") for t in ["innerHTML","outerHTML","insertAdjacentHTML"]))
for k,v in checks.items():print(k, "PRESENT" if v else "MISSING")
print("Scope: source-shape only; this does not prove OS enforcement or attack resistance.")
sys.exit(not all(checks.values()))
