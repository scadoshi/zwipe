"""Drives headless Chrome over --remote-debugging-pipe: open a URL, run JS steps, screenshot."""
import json, os, subprocess

# CHROME overrides; otherwise the Linux headless shell, then the macOS Chrome app.
CHROME = os.environ.get("CHROME") or next(
    (p for p in (
        os.path.expanduser("~/.cache/ms-playwright/chromium_headless_shell-1248/chrome-headless-shell-linux64/chrome-headless-shell"),
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    ) if os.path.exists(p)),
    "chromium",
)

class Pipe:
    def __init__(self, width, height):
        r_in, w_in = os.pipe()   # we write -> chrome fd 3
        r_out, w_out = os.pipe() # chrome fd 4 -> we read
        def pre():
            os.dup2(r_in, 3); os.dup2(w_out, 4)
        # CHROME_EXTRA: more Chrome flags, space separated (--disable-web-security for a cross-port API).
        extra = os.environ.get("CHROME_EXTRA", "").split()
        self.proc = subprocess.Popen([CHROME, "--remote-debugging-pipe", "--no-sandbox", "--headless=new", "--hide-scrollbars",
            f"--window-size={width},{height}", "--user-data-dir=" + os.environ.get("PROFILE") or __import__("tempfile").mkdtemp(prefix="cdp-"), *extra, "about:blank"],
            pass_fds=(3, 4), preexec_fn=pre, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(r_in); os.close(w_out)
        self.w = os.fdopen(w_in, "wb", buffering=0); self.r = os.fdopen(r_out, "rb", buffering=0)
        self.buf = b""; self.id = 0; self.session = None; self.events = []
    def send(self, method, params=None, session=True):
        self.id += 1
        msg = {"id": self.id, "method": method, "params": params or {}}
        if session and self.session: msg["sessionId"] = self.session
        self.w.write(json.dumps(msg).encode() + b"\0")
        while True:
            m = self.read()
            if m.get("id") == self.id:
                if "error" in m: raise RuntimeError(m["error"])
                return m.get("result", {})
            self.events.append(m)
    def read(self):
        while b"\0" not in self.buf:
            chunk = self.r.read(65536)
            if not chunk: raise EOFError
            self.buf += chunk
        raw, self.buf = self.buf.split(b"\0", 1)
        return json.loads(raw)
