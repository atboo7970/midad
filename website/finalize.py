#!/usr/bin/env python3
"""Put every internal page link into the one public URL shape.

Two things make the prerendered HTML disagree with the URLs the pages actually
have. Angular writes a router link as /midad/docs/handbook/types, without the
slash the directory needs. And a link written relative to the page it sits on
("check/", "../explain/") is resolved by the browser against <base href>, not
against the page, so from /midad/docs/cli/ it lands on /midad/check/ and 404s.

So: a page link becomes an absolute path under the base path, with a trailing
slash and no index.html, computed from where the page really is. Assets
(anything with a file extension), external links and fragments are left alone.

    python3 website/finalize.py website/app/dist/app/browser
"""
from __future__ import annotations

import pathlib
import posixpath
import re
import sys

BASE = "/midad/"
LINK = re.compile(r'(href=")([^"]+)(")')


def one_shape(href: str, page_dir: str) -> str:
    if href.startswith(("http://", "https://", "//", "mailto:", "data:", "#")):
        return href
    path, hash_mark, fragment = href.partition("#")
    path, question, query = path.partition("?")
    if not path:
        return href
    if path.startswith("/"):
        absolute = posixpath.normpath(path)
    else:
        absolute = posixpath.normpath(posixpath.join(BASE, page_dir, path))
    if not absolute.startswith(BASE):
        return href
    tail = absolute[len(BASE):]
    if not tail:
        return BASE + (hash_mark + fragment if hash_mark else "") + (question + query if question else "")
    head, _, last = tail.rpartition("/")
    if last in ("index", "index.html"):
        tail = head
    elif "." in last:
        return href
    absolute = BASE + tail
    if not absolute.endswith("/"):
        absolute += "/"
    return absolute + (hash_mark + fragment if hash_mark else "") + (question + query if question else "")


def main() -> int:
    if len(sys.argv) != 2:
        sys.exit("usage: finalize.py <browser output dir>")
    root = pathlib.Path(sys.argv[1])
    pages = sorted(root.rglob("index.html"))
    if not pages:
        sys.exit(f"{root} has no prerendered pages")
    changed = 0
    for page in pages:
        page_dir = str(page.parent.relative_to(root))
        page_dir = "" if page_dir == "." else page_dir + "/"
        source = page.read_text()
        rewritten = LINK.sub(lambda m: m.group(1) + one_shape(m.group(2), page_dir) + m.group(3), source)
        if rewritten != source:
            page.write_text(rewritten)
            changed += 1
    print(f"{len(pages)} pages, {changed} rewritten to the trailing-slash shape")
    return 0


if __name__ == "__main__":
    sys.exit(main())
