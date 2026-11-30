"""Serve the deterministic runtime fixture on loopback; no services or dependencies."""

from http import HTTPStatus
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from threading import Thread

HOST = "127.0.0.1"
PORT = 8765
OTHER_PORT = 8766
PAGES = {"/": "index.html", "/next": "next.html", "/frame": "frame.html"}
ROOT = Path(__file__).resolve().parent


class FixtureHandler(BaseHTTPRequestHandler):
    def do_GET(self):
        path = self.path.partition("?")[0]
        if self.server.server_port == OTHER_PORT:
            self.send_text(b"Other origin: navigation should not reach this page.")
        elif path == "/redirect":
            self.send_response(HTTPStatus.FOUND)
            self.send_header("Location", f"http://{HOST}:{OTHER_PORT}/blocked-redirect")
            self.end_headers()
        elif path in PAGES:
            self.send_text((ROOT / PAGES[path]).read_bytes())
        else:
            self.send_error(HTTPStatus.NOT_FOUND)

    def send_text(self, body):
        self.send_response(HTTPStatus.OK)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    with (
        ThreadingHTTPServer((HOST, PORT), FixtureHandler) as original,
        ThreadingHTTPServer((HOST, OTHER_PORT), FixtureHandler) as other,
    ):
        Thread(target=other.serve_forever, daemon=True).start()
        print(f"Fixture: http://{HOST}:{PORT}/; other origin: http://{HOST}:{OTHER_PORT}/", flush=True)
        try:
            original.serve_forever()
        except KeyboardInterrupt:
            pass
        finally:
            other.shutdown()
