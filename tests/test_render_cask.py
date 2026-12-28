import hashlib
import importlib.util
from pathlib import Path
import tempfile
import unittest
root = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('render_cask', root/'tools/render_cask.py')
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

class CaskTests(unittest.TestCase):
    def test_verified_and_rejects_tampering(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            payload = b'fixture only'
            name = 'MacCare-v0.1.0-macos-arm64.dmg'
            (out / name).write_bytes(payload)
            digest = hashlib.sha256(payload).hexdigest()
            (out / 'SHA256SUMS.txt').write_text(f'{digest}  {name}\n')
            value = module.render(out, 'v0.1.0', 'arm64')
            self.assertIn(digest, value)
            self.assertIn('depends_on arch: :arm64', value)
            self.assertNotIn(':no_check', value)
            (out / name).write_bytes(b'changed')
            with self.assertRaises(ValueError):
                module.render(out, 'v0.1.0', 'arm64')
            with self.assertRaises(ValueError):
                module.render(out, '../v0.1.0', 'arm64')
            with self.assertRaises(ValueError):
                module.render(out, 'v0.1.0', 'other')


    def test_manifest_must_name_the_exact_architecture_once(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp)
            payload = b'second fixture'
            name = 'MacCare-v1.2.3-macos-x86_64.dmg'
            (out / name).write_bytes(payload)
            digest = hashlib.sha256(payload).hexdigest()
            for rows in [f'{digest}  other.dmg\n', (f'{digest}  {name}\n')*2]:
                (out / 'SHA256SUMS.txt').write_text(rows)
                with self.assertRaises(ValueError):
                    module.render(out, 'v1.2.3', 'x86_64')
            (out / 'SHA256SUMS.txt').write_text(f'{digest} *{name}\n')
            value = module.render(out, 'v1.2.3', 'x86_64')
            self.assertIn('depends_on arch: :x86_64', value)
            self.assertIn('macos-x86_64.dmg', value)
