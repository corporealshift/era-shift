#!/usr/bin/env python3
"""Serve the screenshot page on port 8742 without browser caching, so
re-recorded shots and samples under the same names show up at once."""
import http.server, os, sys

class NoCache(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-cache, no-store, must-revalidate")
        self.send_header("Expires", "0")
        super().end_headers()

os.chdir(os.path.dirname(os.path.abspath(__file__)))
port = int(sys.argv[1]) if len(sys.argv) > 1 else 8742
http.server.ThreadingHTTPServer(("0.0.0.0", port), NoCache).serve_forever()
