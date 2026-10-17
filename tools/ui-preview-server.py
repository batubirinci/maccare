"""MacCare arayüz önizleme sunucusu (yalnız geliştirme; uygulama paketine girmez).

Yalnız /ui/ ve IPC taslağını (/tools/ui-preview-stub.js) önbelleksiz sunar; .git, target, .claude gibi
dizinler açılmaz, düzenlenen ui/*.js her yüklemede yeniden okunur:
    python3 tools/ui-preview-server.py [port]        (varsayılan 8766)
    http://127.0.0.1:8766/ui/index.html#disk-haritasi
    http://127.0.0.1:8766/tools/ui-preview-stub.js   (IPC taslağı)
"""
import functools
import http.server
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8766
ALLOWED = (os.path.join(ROOT, "ui") + os.sep, os.path.join(ROOT, "tools", "ui-preview-stub.js"))


class NoStore(http.server.SimpleHTTPRequestHandler):
    def send_head(self):
        target = os.path.realpath(self.translate_path(self.path))
        if not target.startswith(ALLOWED):
            self.send_error(404)
            return None
        return super().send_head()

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_request(self, *args):  # erişim günlüğü kapalı; hata satırları (log_error) görünür kalır
        pass


if __name__ == "__main__":
    handler = functools.partial(NoStore, directory=ROOT)
    http.server.ThreadingHTTPServer(("127.0.0.1", PORT), handler).serve_forever()
