"""MacCare arayüz önizleme sunucusu (yalnız geliştirme; uygulama paketine girmez).

Depo kökünü önbelleksiz sunar, böylece düzenlenen ui/*.js her yüklemede yeniden okunur:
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


class NoStore(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_message(self, *args):
        pass


handler = functools.partial(NoStore, directory=ROOT)
http.server.ThreadingHTTPServer(("127.0.0.1", PORT), handler).serve_forever()
