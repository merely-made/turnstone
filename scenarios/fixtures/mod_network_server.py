# Copyright 2026 Mark Alan Boykin
# SPDX-License-Identifier: MPL-2.0
"""Serve scenarios/mod_projects_network.scn on 127.0.0.1:43118.

/page is the page a mod attaches to; /headline answers at once, /slow after eight
seconds, /away with a redirect to localhost, a site the mod's manifest does not name.
Each request is printed with whether it carried a cookie."""
import http.server
import time

PAGE = (
    b'<!doctype html><html><head><meta charset="utf-8"></head><body style="margin:16px;'
    b'font:22px sans-serif;color:#1d2b3a;background:#eef3f8"><h1>Before the fetch</h1></body></html>'
)


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        cookie = "with a cookie" if self.headers.get("cookie") else "no cookie"
        print(self.headers.get("host"), self.path, cookie, flush=True)
        if self.path == "/slow":
            time.sleep(8)
        away = self.path == "/away"
        body = PAGE if self.path == "/page" else b"Fetched from " + self.path.encode()
        self.send_response(302 if away else 200)
        if away:
            self.send_header("Location", "http://localhost:43118/stolen")
        self.send_header("Content-Type", "text/html" if self.path == "/page" else "text/plain")
        self.send_header("Set-Cookie", "id=1; Path=/")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        try:
            self.wfile.write(body)
        except OSError:
            print("gave up on", self.path, flush=True)

    def log_message(self, *args):
        pass


http.server.ThreadingHTTPServer(("127.0.0.1", 43118), Handler).serve_forever()
