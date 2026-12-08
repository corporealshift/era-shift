#!/usr/bin/env python3
"""Stamp every image and audio link in screenshots/index.html with the
file's modification time (?v=...), so browsers fetch a file again when it
changes. Run after adding or re-recording shots."""
import os, re
d = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "screenshots")
p = os.path.join(d, "index.html")
s = open(p).read()
def stamp(m):
    attr, path = m.group(1), m.group(2)
    f = os.path.join(d, path)
    if not os.path.exists(f):
        return m.group(0)
    return f'{attr}="{path}?v={int(os.path.getmtime(f))}"'
s = re.sub(r'(src|href)="([^"?#:]+\.(?:png|jpg|jpeg|gif|webp|ogg|mp3|wav|mp4|webm))(?:\?v=\d+)?"', stamp, s)
open(p, "w").write(s)
