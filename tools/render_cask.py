"""Render a tap Cask only from an existing, checksum-verified final release DMG."""
import argparse
import hashlib
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ARCHES = {"arm64": "arm64", "x86_64": "x86_64"}


def render(dist, tag, arch):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9][A-Za-z0-9.-]*)?", tag):
        raise ValueError("Invalid release tag")
    if arch not in ARCHES:
        raise ValueError("Unsupported architecture")
    name = f"MacCare-{tag}-macos-{arch}.dmg"
    sums = (dist / "SHA256SUMS.txt").read_text(encoding="utf-8").splitlines()
    matches = [m[1] for line in sums if (m := re.fullmatch(r"([0-9a-f]{64}) [ *]" + re.escape(name), line))]
    if len(matches) != 1:
        raise ValueError("Expected one checksum for the exact final DMG")
    with (dist / name).open("rb") as stream:
        digest = hashlib.sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    if digest.hexdigest() != matches[0]:
        raise ValueError("Final DMG checksum does not match")
    template = (ROOT / "docs/homebrew-cask-template.rb").read_text(encoding="utf-8")
    return (template.replace("@VERSION@", tag[1:]).replace("@SHA256@", matches[0])
            .replace("@ARCH@", ARCHES[arch]))


if __name__ == "__main__":
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--dist", required=True, type=Path)
    p.add_argument("--tag", required=True)
    p.add_argument("--arch", required=True, choices=ARCHES)
    args = p.parse_args()
    data = render(args.dist, args.tag, args.arch)
    (args.dist / "maccare.rb").write_text(data, encoding="utf-8")
