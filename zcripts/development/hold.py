#!/usr/bin/env python3
"""Holds API replies so loading skeletons stay up long enough to look at.

Listens on PORT (default 3301) and forwards to UPSTREAM (default http://127.0.0.1:3100,
where up.sh starts zerver), holding every GET, every POST under /api/card (search and lookup) and the
Suggested deal (POST /api/commander/deal) for HOLD_MS
(default 4000). Writes pass straight through.

Build the client against it: the web app with BACKEND_URL=http://localhost:3301 on dx
serve, the app with the same BACKEND_URL at build. Stop it with Ctrl-C.
"""

import http.server
import os
import socketserver
import time
import urllib.error
import urllib.request

PORT = int(os.environ.get("PORT", "3301"))
UPSTREAM = os.environ.get("UPSTREAM", "http://127.0.0.1:3100")
HOLD = int(os.environ.get("HOLD_MS", "4000")) / 1000
SKIPPED = ("host", "content-length", "connection")
DROPPED = ("transfer-encoding", "connection", "content-length")
HELD_POSTS = ("/api/card", "/api/commander/deal")


class Hold(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def forward(self):
        length = int(self.headers.get("content-length") or 0)
        body = self.rfile.read(length) if length else None
        if self.command == "GET" or (self.command == "POST" and self.path.startswith(HELD_POSTS)):
            time.sleep(HOLD)
        request = urllib.request.Request(UPSTREAM + self.path, data=body, method=self.command)
        for key, value in self.headers.items():
            if key.lower() not in SKIPPED:
                request.add_header(key, value)
        try:
            reply = urllib.request.urlopen(request, timeout=60)
        except urllib.error.HTTPError as error:
            reply = error
        data = reply.read()
        self.send_response(reply.status if hasattr(reply, "status") else reply.code)
        for key, value in reply.headers.items():
            if key.lower() not in DROPPED:
                self.send_header(key, value)
        self.send_header("content-length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    do_GET = do_POST = do_PUT = do_PATCH = do_DELETE = do_OPTIONS = forward


class Server(socketserver.ThreadingMixIn, http.server.HTTPServer):
    daemon_threads = True


if __name__ == "__main__":
    print(f"holding :{PORT} -> {UPSTREAM} for {int(HOLD * 1000)}ms")
    Server(("127.0.0.1", PORT), Hold).serve_forever()
