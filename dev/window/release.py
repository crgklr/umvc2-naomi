#!/usr/bin/env python3
"""A page of releases like GitHub's, on this computer, with one release of UMVC2: release.py FOLDER-WITH-UMVC2 VERSION [PORT].
For the app: UMVC2_NAOMI_FROM=http://127.0.0.1:PORT."""
import http.server, io, sys, tarfile

folder, version, port = sys.argv[1], sys.argv[2], int((sys.argv[3:] or ["8034"])[0])
packed = io.BytesIO()
with tarfile.open(fileobj=packed, mode="w:gz", compresslevel=1) as archive:
    archive.add(folder, f"UMVC2-{version}", filter=lambda entry: None if entry.name.endswith("/.git") else entry)


class Page(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path == "/releases/latest":
            self.send_response(302)
            self.send_header("Location", f"http://127.0.0.1:{port}/releases/tag/{version}")
            self.send_header("Content-Length", "0")
            self.end_headers()
        elif self.path == f"/archive/refs/tags/{version}.tar.gz":
            self.send_response(200)
            self.send_header("Content-Length", str(packed.getbuffer().nbytes))
            self.end_headers()
            self.wfile.write(packed.getbuffer())
        else:
            self.send_error(404)


print("ready", flush=True)
http.server.ThreadingHTTPServer(("127.0.0.1", port), Page).serve_forever()
