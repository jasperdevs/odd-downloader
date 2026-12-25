"""A web server with one video and all kinds of trouble, to try downloads without bothering a real site.

    python scripts/try/server.py <video.mp4> [port]

/video.mp4 is fine. /cuts/ breaks the connection after every MB, /slow/ gives 200 KB a second, /gone/ is 404,
/never/ is 403, /often/ is 429, /empty/ is an empty file, /broken/ is text that calls itself a video. /page/ is a web page with three
videos, the first with subtitles, and /live/ is a stream that has not ended. With an MP3 of 2 seconds instead of the
video, /stream/x.m3u8 is one that goes on, and /stream/short.m3u8 ends after a while. The name after that is up to you,
so it can be as odd as you like."""
import http.server
import socketserver
import pathlib
import sys
import time
import urllib.parse

DATA = pathlib.Path(sys.argv[1]).read_bytes()
CODES = {"gone": 404, "never": 403, "often": 429}
TEXTS = {
    "page": ("text/html", """<!doctype html><title>Three films</title>
<video src="/video/One.mp4"><track kind="subtitles" srclang="en" src="/words/en.vtt"></video>
<video src="/video/Two.mp4"></video><video src="/video/Three.mp4"></video>"""),
    "words": ("text/vtt", "WEBVTT\n\n00:00.500 --> 00:02.000\nHello there.\n"),
    "live": ("application/vnd.apple.mpegurl", "#EXTM3U\n#EXT-X-TARGETDURATION:4\n#EXT-X-MEDIA-SEQUENCE:1\n#EXTINF:4,\n/video/1.ts\n"),
}


BEGAN = []


def stream(name):
    """The list of the pieces as it is now. Every 2 seconds there is one more. It begins when somebody asks for it, however late that is."""
    if not BEGAN:
        BEGAN.append(time.time())
    last = int((time.time() - BEGAN[0]) / 2) + 3
    ends = name.startswith("short") and last > 6
    pieces = range(max(0, min(last, 6) - 4), 6) if ends else range(max(0, last - 4), last)
    return "\n".join(["#EXTM3U", "#EXT-X-VERSION:3", "#EXT-X-TARGETDURATION:3", f"#EXT-X-MEDIA-SEQUENCE:{pieces[0]}",
                      *(f"#EXTINF:2.0,\n/video/{piece}.mp3" for piece in pieces), *(["#EXT-X-ENDLIST"] if ends else []), ""])


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def do_HEAD(self):
        self.answer(body=False)

    def do_GET(self):
        self.answer(body=True)

    def answer(self, body):
        kind = urllib.parse.unquote(self.path).strip("/").split("/")[0]
        if kind in CODES:
            self.send_response(CODES[kind])
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        if kind in TEXTS or kind == "stream":
            what, text = TEXTS["live"][0], stream(self.path.split("/")[-1])
            if kind != "stream":
                what, text = TEXTS[kind]
            self.send_response(200)
            self.send_header("Content-Type", what)
            self.send_header("Content-Length", str(len(text)))
            self.end_headers()
            if body:
                self.wfile.write(text.encode())
            return
        data = b"" if kind == "empty" else b"This is not a video.\n" * 200 if kind == "broken" else DATA
        start, wanted = 0, self.headers.get("Range", "")
        if wanted.startswith("bytes=") and data:
            first, _, last = wanted[6:].partition("-")
            start = int(first or 0)
            if start >= len(data):
                self.send_response(416)
                self.send_header("Content-Length", "0")
                self.end_headers()
                return
            data_end = min(int(last) + 1, len(data)) if last else len(data)
            part = data[start:data_end]
            self.send_response(206)
            self.send_header("Content-Range", f"bytes {start}-{data_end - 1}/{len(data)}")
        else:
            part = data
            self.send_response(200)
        self.send_header("Content-Type", "video/mp4")
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Length", str(len(part)))
        self.end_headers()
        if not body:
            return
        if kind == "cuts" and len(part) > 1_000_000:
            self.wfile.write(part[:1_000_000])
            self.close_connection = True
            self.connection.close()
        elif kind == "slow":
            for at in range(0, len(part), 20_000):
                self.wfile.write(part[at:at + 20_000])
                time.sleep(0.1)
        else:
            self.wfile.write(part)


class Server(http.server.ThreadingHTTPServer):
    def server_bind(self):
        """Without asking for the name of this computer first, which can take half a minute on a Mac."""
        socketserver.TCPServer.server_bind(self)
        self.server_name, self.server_port = self.server_address[:2]


if __name__ == "__main__":
    server = Server(("127.0.0.1", int(sys.argv[2]) if len(sys.argv) > 2 else 8765), Handler)
    server.handle_error = lambda *_: None
    server.serve_forever()
