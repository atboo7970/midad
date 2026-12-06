#!/usr/bin/env python3
"""Audit the prerendered Angular output: the page has to be readable with no JavaScript.

The static site's gate lives in build.py and audits site/docs. Once the app is
what ships, the bytes that reach a crawler are the prerendered ones, so the same
promises have to hold there: a title, one h1, a description, a canonical, the
structured data, and enough text that a reader without scripts still gets the
page.

    python3 website/check_prerendered.py website/app/dist/app/browser

Exit status is non-zero and every problem is listed, the same way build.py does.
"""
from __future__ import annotations

import html
import pathlib
import posixpath
import re
import sys

MIN_WORDS = 120
BASE = "/midad/"


def visible_text(source: str) -> str:
    source = re.sub(r"<script.*?</script>", " ", source, flags=re.S | re.I)
    source = re.sub(r"<style.*?</style>", " ", source, flags=re.S | re.I)
    source = re.sub(r"<!--.*?-->", " ", source, flags=re.S)
    return html.unescape(re.sub(r"<[^>]+>", " ", source))


def audit(path: pathlib.Path) -> list[str]:
    source = path.read_text()
    problems = []

    title = re.search(r"<title>(.*?)</title>", source, re.S)
    if not title or not title.group(1).strip():
        problems.append("no <title>")

    h1s = re.findall(r"<h1[^>]*>(.*?)</h1>", source, re.S)
    if not h1s:
        problems.append("no <h1>")
    elif len(h1s) > 1:
        problems.append(f"{len(h1s)} <h1> elements, expected one")

    if not re.search(r'<meta name="description" content="[^"]{20,}"', source):
        problems.append("no meta description")

    if not re.search(r'<link rel="canonical" href="https://[^"]+"', source):
        problems.append("no absolute canonical")

    if "application/ld+json" not in source:
        problems.append("no JSON-LD")

    words = len(visible_text(source).split())
    if words < MIN_WORDS:
        problems.append(f"{words} words with scripts stripped, expected {MIN_WORDS}")

    if "<app-root></app-root>" in source and words < MIN_WORDS:
        problems.append("the app root is empty: this page was not prerendered")

    return problems


def urls_of(root: pathlib.Path) -> tuple[set[str], list[str]]:
    """The sitemap's URLs, and the problems with the shape of any public URL."""
    sitemap = root / "sitemap.xml"
    problems = []
    if not sitemap.exists():
        return set(), ["sitemap.xml is missing from the output"]
    locs = set(re.findall(r"<loc>([^<]+)</loc>", sitemap.read_text()))
    for loc in locs:
        if loc.endswith(".html"):
            problems.append(f"sitemap.xml: {loc} ends in .html")
        elif not loc.endswith("/"):
            problems.append(f"sitemap.xml: {loc} has no trailing slash")
    return locs, problems


def link_problems(pages: list[pathlib.Path], root: pathlib.Path) -> list[str]:
    """Every internal link resolves to a page that exists, in the one public shape.

    Every page carries <base href="/midad/">, so a relative link resolves
    against the base path, not against the page. Either way the target has to be
    a directory that was prerendered, and it must not carry .html: two shapes
    for one page is what this gate exists to catch.
    """
    problems: list[str] = []
    seen: set[tuple[str, str]] = set()
    for page in pages:
        for href in re.findall(r'(?:href|src)="([^"]+)"', page.read_text()):
            if href.startswith(("http://", "https://", "//", "mailto:", "data:", "#")):
                continue
            path = href.split("#")[0].split("?")[0]
            if not path:
                continue
            absolute = path if path.startswith("/") else posixpath.join(BASE, path)
            if not absolute.startswith(BASE):
                problems.append(f"{page.relative_to(root)}: {href} is outside {BASE}")
                continue
            target = posixpath.normpath(absolute)[len(BASE):]
            if target in ("", "."):
                continue
            if "." in posixpath.basename(target):
                if not (root / target).is_file():
                    problems.append(f"{page.relative_to(root)}: {href} does not exist")
                continue
            if not path.endswith("/") or posixpath.basename(target) in ("index", "index.html"):
                key = (str(page.relative_to(root)), href)
                if key not in seen:
                    seen.add(key)
                    problems.append(f"{page.relative_to(root)}: {href} is not the trailing-slash shape")
                continue
            if not (root / target / "index.html").is_file():
                problems.append(f"{page.relative_to(root)}: {href} does not exist")
    return problems


def main() -> int:
    if len(sys.argv) != 2:
        sys.exit("usage: check_prerendered.py <browser output dir>")
    root = pathlib.Path(sys.argv[1])
    if not root.is_dir():
        sys.exit(f"{root} is not a directory: build the app first")

    pages = sorted(root.rglob("index.html"))
    if not pages:
        sys.exit(f"{root} has no prerendered index.html: nothing was prerendered")

    problems = []
    locs, url_problems = urls_of(root)
    problems.extend(url_problems)

    for page in pages:
        for problem in audit(page):
            problems.append(f"{page.relative_to(root)}: {problem}")

        # one URL shape: the canonical a page declares is the URL the sitemap
        # lists, and both end in a slash with no .html anywhere
        source = page.read_text()
        found = re.search(r'<link rel="canonical" href="([^"]+)"', source)
        if found:
            canonical = found.group(1)
            if canonical.endswith(".html") or not canonical.endswith("/"):
                problems.append(f"{page.relative_to(root)}: canonical {canonical} is not the trailing-slash shape")
            elif locs and canonical not in locs:
                problems.append(f"{page.relative_to(root)}: canonical {canonical} is not in sitemap.xml")

    problems.extend(link_problems(pages, root))

    if problems:
        print(f"{len(problems)} problems in {len(pages)} prerendered pages:", file=sys.stderr)
        for problem in problems:
            print("  " + problem, file=sys.stderr)
        return 1

    print(f"{len(pages)} prerendered pages, every one readable with scripts off")
    print(f"{len(locs)} sitemap URLs, every canonical among them, one shape")
    print("every internal link lands on a prerendered page, no .html, no bare path")
    return 0


if __name__ == "__main__":
    sys.exit(main())
