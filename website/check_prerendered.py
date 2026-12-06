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
import json
import pathlib
import posixpath
import re
import sys

MIN_WORDS = 120
NOT_FOUND = "404.html"
BASE = "/"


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

    # The table of contents has to be in the HTML, not drawn by a script after the
    # page loads: with JavaScript off it is the only way to see the shape of a long
    # page, and it was missing on every generated page whose headings already had
    # ids (the component renders nothing when it has no entries). A page with
    # several headings and an empty toc is that defect, so it fails here.
    article = re.search(r"<article\b.*?</article>", source, re.S)
    body = article.group(0) if article else source
    headings = re.findall(r"<h[23][^>]*>", body)
    toc_el = re.search(r"<app-on-page-toc\b[^>]*>(.*?)</app-on-page-toc>", source, re.S)
    if toc_el is not None and len(headings) >= 3:
        # A toc entry's href is the page's own address plus the fragment once
        # finalize.py has run, because <base href="/"> would send a bare
        # "#id" to the landing page. Count both shapes: what is being checked
        # is that the entries are in the HTML at all.
        entries = len(re.findall(r'<li[^>]*>\s*<a [^>]*href="[^"]*#', toc_el.group(1)))
        if entries < 3:
            problems.append(f"{len(headings)} headings but {entries} entries in the "
                            "prerendered On this page list")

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

    Every page carries <base href="/">, so a relative link resolves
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


def not_found_problems(root: pathlib.Path, locs: set[str]) -> list[str]:
    """The 404 page GitHub Pages serves at every unknown path.

    It is not a documentation page: it must not be indexed, it cannot own a
    canonical (one file answers every wrong address), and its only job is to
    lead a reader back. So it is checked for the way out, not for an article.
    """
    page = root / NOT_FOUND
    if not page.is_file():
        return ["is missing from the output: GitHub Pages would answer every unknown path with its own page"]
    source = page.read_text()
    problems: list[str] = []

    if not re.search(r"<title>(.*?)</title>", source, re.S):
        problems.append("no <title>")
    h1s = re.findall(r"<h1[^>]*>(.*?)</h1>", source, re.S)
    if len(h1s) != 1:
        problems.append(f"{len(h1s)} <h1> elements, expected one")
    if not re.search(r'<meta name="robots" content="noindex"', source):
        problems.append("no robots noindex: an error page must not be indexed")
    if re.search(r'<link rel="canonical"', source):
        problems.append("declares a canonical, but one file answers every unknown path")

    nav = pathlib.Path(__file__).resolve().parent / "app/src/content/nav.json"
    if nav.exists():
        for group in json.loads(nav.read_text())["nav"]:
            for item in group["items"]:
                if f'href="{item["href"]}"' not in source:
                    problems.append(f"does not link to {item['href']}: the way back is incomplete")

    if any(loc.rstrip("/").endswith("/" + NOT_FOUND) for loc in locs):
        problems.append("is listed in sitemap.xml")

    words = len(visible_text(source).split())
    if words < 60:
        problems.append(f"{words} words with scripts stripped, expected 60: this page has to explain itself")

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

    extra = [root / NOT_FOUND] if (root / NOT_FOUND).is_file() else []
    problems.extend(link_problems(pages + extra, root))
    problems.extend(f"{NOT_FOUND}: {problem}" for problem in not_found_problems(root, locs))

    if problems:
        print(f"{len(problems)} problems in {len(pages)} prerendered pages:", file=sys.stderr)
        for problem in problems:
            print("  " + problem, file=sys.stderr)
        return 1

    print(f"{len(pages)} prerendered pages, every one readable with scripts off")
    print(f"{len(locs)} sitemap URLs, every canonical among them, one shape")
    print("every internal link lands on a prerendered page, no .html, no bare path")
    print(f"{NOT_FOUND} leads back into the docs, carries no canonical and stays out of the sitemap")
    return 0


if __name__ == "__main__":
    sys.exit(main())
