#!/usr/bin/env python3
"""shell.py [PORT]: the demo with a shell behind it. Only for development.

It listens on the loopback interface, and the shell needs the token that is in the address it prints: any page that a
browser shows could otherwise reach it. No dependencies, so the part of WebSocket that it needs (RFC 6455) is here.
"""

import base64
import fcntl
import hashlib
import http.server
import json
import os
import pathlib
import pty
import secrets
import signal
import struct
import sys
import termios
import threading
import urllib.parse

OUT = pathlib.Path(__file__).resolve().parent.parent / "out"
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else 8124
TOKEN = secrets.token_urlsafe(24)
MAX_MESSAGE = 1 << 20


class Handler(http.server.SimpleHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def __init__(self, *args):
        super().__init__(*args, directory=str(OUT))

    def log_message(self, *args):
        pass

    def do_GET(self):
        url = urllib.parse.urlsplit(self.path)
        if url.path != "/pty":
            super().do_GET()
            return
        token = urllib.parse.parse_qs(url.query).get("token", [""])[0]
        origin = self.headers.get("Origin", "")
        hosts = {f"127.0.0.1:{PORT}", f"localhost:{PORT}"}
        if (
            not secrets.compare_digest(token.encode(), TOKEN.encode())
            or self.headers.get("Host") not in hosts
            or urllib.parse.urlsplit(origin).netloc not in hosts
        ):
            self.send_error(403)
            return
        key = self.headers.get("Sec-WebSocket-Key", "") + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11"
        self.send_response(101)
        self.send_header("Upgrade", "websocket")
        self.send_header("Connection", "Upgrade")
        self.send_header("Sec-WebSocket-Accept", base64.b64encode(hashlib.sha1(key.encode()).digest()).decode())
        self.end_headers()
        self.close_connection = True
        self.shell()

    def shell(self):
        pid, fd = pty.fork()
        if pid == 0:
            os.environ.update(TERM="xterm-256color", COLORTERM="truecolor")
            shell = os.environ.get("SHELL", "/bin/sh")
            os.execvp(shell, [shell, "-i"])
        thread = threading.Thread(target=self.output, args=(fd,), daemon=True)
        thread.start()
        try:
            while (message := self.read()) is not None:
                kind, data = message
                if kind == 1:
                    size = json.loads(data)
                    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack("HHHH", size["rows"], size["cols"], 0, 0))
                else:
                    while data:
                        data = data[os.write(fd, data):]
        except (OSError, ValueError, KeyError):
            pass
        finally:
            try:
                os.kill(pid, signal.SIGHUP)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)

    def output(self, fd):
        try:
            while data := os.read(fd, 65536):
                self.write(2, data)
        except OSError:
            pass
        try:
            self.write(8, b"")
        except OSError:
            pass

    def write(self, kind, data):
        size = len(data)
        if size < 126:
            head = struct.pack("!BB", 0x80 | kind, size)
        elif size < 65536:
            head = struct.pack("!BBH", 0x80 | kind, 126, size)
        else:
            head = struct.pack("!BBQ", 0x80 | kind, 127, size)
        self.connection.sendall(head + data)

    def exactly(self, size):
        data = self.rfile.read(size)
        if len(data) < size:
            raise OSError("closed")
        return data

    def read(self):
        """The next message, of one frame, as browsers send short ones. None at the end."""
        first, second = self.exactly(2)
        size = second & 0x7F
        if size == 126:
            size = struct.unpack("!H", self.exactly(2))[0]
        elif size == 127:
            size = struct.unpack("!Q", self.exactly(8))[0]
        if size > MAX_MESSAGE or not second & 0x80:
            return None
        mask = self.exactly(4)
        data = bytes(byte ^ mask[at % 4] for at, byte in enumerate(self.exactly(size)))
        kind = first & 0x0F
        return None if kind == 8 else (kind, data)


with http.server.ThreadingHTTPServer(("127.0.0.1", PORT), Handler) as server:
    print(f"http://127.0.0.1:{PORT}/?pty={TOKEN}", flush=True)
    server.serve_forever()
