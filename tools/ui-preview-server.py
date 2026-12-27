"""MacCare arayüz önizleme sunucusu (yalnız geliştirme; uygulama paketine girmez).

Yalnız /ui/, IPC taslağını (/tools/ui-preview-stub.js) ve yerleşim denetimini
(/tools/ui-layout-audit.js) önbelleksiz sunar; .git, target, .claude gibi
dizinler açılmaz, düzenlenen ui/*.js her yüklemede yeniden okunur:
    python3 tools/ui-preview-server.py [port]        (varsayılan 8766)
    http://127.0.0.1:8766/ui/index.html#disk-haritasi
    http://127.0.0.1:8766/tools/ui-preview-stub.js   (IPC taslağı)
    http://127.0.0.1:8766/tools/ui-layout-audit.js   (yerleşim denetimi)
"""
import functools
import http.server
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
UI = os.path.join(ROOT, "ui")
STUB = os.path.join(ROOT, "tools", "ui-preview-stub.js")
AUDIT = os.path.join(ROOT, "tools", "ui-layout-audit.js")


class PreviewHandler(http.server.SimpleHTTPRequestHandler):
    def send_head(self):
        if self.path.split("?", 1)[0] == "/favicon.ico":
            self.send_response(204)
            self.end_headers()
            return None
        target = os.path.realpath(self.translate_path(self.path))
        if target not in (STUB, AUDIT) and not (target + os.sep).startswith(UI + os.sep):
            self.send_error(404)
            return None
        return super().send_head()

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()

    def log_request(self, code="-", size="-"):  # başarılı istekler sessiz; 4xx/5xx yolu ile görünür
        if int(code) >= 400:
            super().log_request(code, size)


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8766
    handler = functools.partial(PreviewHandler, directory=ROOT)
    http.server.ThreadingHTTPServer(("127.0.0.1", port), handler).serve_forever()
