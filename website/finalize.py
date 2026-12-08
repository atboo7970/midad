#!/usr/bin/env python3
"""Put every internal page link into the one public URL shape.

Two things make the prerendered HTML disagree with the URLs the pages actually
have. Angular writes a router link as /docs/handbook/types, without the
slash the directory needs. And a link written relative to the page it sits on
("check/", "../explain/") is resolved by the browser against <base href>, not
against the page, so from /docs/cli/ it lands on /check/ and 404s.

So: a page link becomes an absolute path under the base path, with a trailing
slash and no index.html, computed from where the page really is. Assets
(anything with a file extension) and external links are left alone. A fragment
is not: "#what-this-is" becomes the page's own address plus the fragment,
because <base href="/"> would otherwise resolve it against the site root and
send the reader to the landing page.

It also writes the 404 page. GitHub Pages answers any unknown path with the
404.html at the artifact root and a 404 status, so that file is the only thing a
reader with a stale or mistyped link ever sees. It is built here, from the same
nav.json the sidebar and the landing index come from, so it cannot drift from
the documentation it is meant to lead back to.

    python3 website/finalize.py website/app/dist/app/browser
"""
from __future__ import annotations

import html
import json
import pathlib
import posixpath
import re
import sys

BASE = "/"
LINK = re.compile(r'(href=")([^"]+)(")')


def one_shape(href: str, page_dir: str) -> str:
    if href.startswith("#"):
        # Every page carries <base href="/">, so a bare fragment is resolved
        # against the site root: "#what-this-is" would send the reader to the
        # landing page. The page's own address has to be spelled out.
        return BASE + page_dir + href
    if href.startswith(("http://", "https://", "//", "mailto:", "data:")):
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


NOT_FOUND = "404.html"

# The 404 page is served at any depth, so every asset and link in it is absolute.
NOT_FOUND_CSS = (
    "@media(min-width:1181px){main#main{grid-column:2 / -1}}"
    # on a phone the message comes first and the menu follows it, so a lost
    # reader is not made to scroll past thirty-three links to learn what happened
    "@media(max-width:1000px){main#main{grid-row:1}details#nav{grid-row:2}}"
    ".top-links{margin-left:auto}"
    ".notfound{max-width:74ch}"
    ".notfound .asked{font-family:var(--mono);font-size:12.5px;color:var(--muted);"
    "margin:0 0 16px;word-break:break-all}"
    ".notfound .asked code{color:var(--ink)}"
    ".notfound h2:first-of-type{margin-top:26px}"
    ".notfound ul{list-style:none;padding:0;margin:0 0 14px}"
    ".notfound ul li{margin:0;padding:5px 0;border-bottom:1px solid var(--rule)}"
    ".notfound ul li a{border:0;color:var(--ink)}"
    ".notfound ul li a:hover{color:var(--accent);text-decoration:underline}"
    ".notfound ul li span{display:block;font-family:var(--mono);font-size:11px;color:var(--muted)}"
)

THEME_TOGGLE = (
    "(function(){var b=document.querySelector('.theme');if(!b){return;}"
    "b.addEventListener('click',function(){var d=document.documentElement;"
    "var t=d.dataset.theme==='dark'?'light':'dark';d.dataset.theme=t;"
    "b.setAttribute('aria-label',t==='dark'?'Switch to light':'Switch to dark');"
    "try{localStorage.setItem('midad-theme',t)}catch(e){}});})();"
)


def nav_groups() -> list[dict]:
    nav = pathlib.Path(__file__).resolve().parent / "app/src/content/nav.json"
    if not nav.exists():
        sys.exit(f"{nav} is missing: build the app's content before finalizing")
    return json.loads(nav.read_text())["nav"]


def shell_parts(source: str) -> tuple[str, str]:
    """The wordmark and the before-first-paint theme script, taken from a page
    the app itself rendered, so the 404 cannot fall out of step with them."""
    wordmark = re.search(r'<svg class="mark".*?</svg>\s*<svg class="wordmark".*?</svg>', source, re.S)
    if not wordmark:
        wordmark = re.search(r'<svg class="wordmark".*?</svg>', source, re.S)
    theme = re.search(r"<script>\s*/\* before first paint.*?</script>", source, re.S)
    if not wordmark or not theme:
        sys.exit("a prerendered page has no wordmark or no theme script")
    return wordmark.group(0), theme.group(0)


def sidebar(groups: list[dict]) -> str:
    out = []
    for group in groups:
        out.append('<div class="group"><div class="group-title">' + html.escape(group["title"]) + "</div><ul>")
        for item in group["items"]:
            out.append('<li><a href="' + html.escape(item["href"]) + '">' + html.escape(item["label"]) + "</a></li>")
        out.append("</ul></div>")
    return "".join(out)


def start_here(groups: list[dict]) -> str:
    """Five doors, not thirty-three: the sidebar already carries the full index."""
    wanted = ["/docs/", "/docs/getting-started/install/", "/docs/tour/", "/docs/reference/", "/docs/limits/"]
    labels = {}
    for group in groups:
        for item in group["items"]:
            labels[item["href"]] = item["label"]
    out = ['<ul>']
    for href in wanted:
        if href not in labels:
            continue
        out.append('<li><a href="' + html.escape(href) + '">' + html.escape(labels[href]) + "</a></li>")
    out.append("</ul>")
    return "".join(out)


def not_found_page(groups: list[dict], wordmark: str, theme: str, stylesheet: str) -> str:
    known = sorted({"/", "/docs/"} | {item["href"] for group in groups for item in group["items"]})
    rescue = (
        "(function(){var known={"
        + ",".join('"' + html.escape(k) + '":1' for k in known)
        + "};var p=location.pathname.replace(/\/{2,}/g,'/').replace(/\/index\.html$/,'/')"
        ".replace(/\.html$/,'/').toLowerCase();if(p.charAt(p.length-1)!=='/'){p+='/';}"
        "if(known[p]&&p!==location.pathname){location.replace(p);return;}"
        "var el=document.getElementById('miss');if(el){el.hidden=false;"
        "el.querySelector('code').textContent=location.pathname;}})();"
    )
    parts = [
        "<!DOCTYPE html><html lang=\"en\" dir=\"ltr\"><head>",
        '<meta charset="utf-8">',
        '<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">',
        "<title>Page not found - midad docs</title>",
        '<meta name="description" content="This address is not part of the midad documentation. '
        'Every page of the midad documentation is one link away from here.">',
        '<meta name="robots" content="noindex">',
        '<meta name="color-scheme" content="light dark">',
        '<meta name="theme-color" content="#fbfaf7" media="(prefers-color-scheme: light)">',
        '<meta name="theme-color" content="#0c0e0d" media="(prefers-color-scheme: dark)">',
        '<link rel="icon" type="image/png" sizes="32x32" href="/favicon-32.png">',
        '<link rel="icon" type="image/png" sizes="16x16" href="/favicon-16.png">',
        theme,
        '<link rel="stylesheet" href="/' + html.escape(stylesheet) + '">',
        "<style>" + NOT_FOUND_CSS + "</style>",
        "</head><body>",
        '<header class="top"><div class="top-inner">',
        '<a class="brand" href="/" aria-label="midad docs"><span>' + wordmark + '</span><span class="docs">docs</span></a>',
        '<nav aria-label="Project" class="top-links"><a href="/">Home</a>'
        '<a href="https://github.com/midadlang/midad">GitHub</a>'
        '<a href="https://github.com/midadlang/midad/releases">Releases</a></nav>',
        '<button type="button" class="theme" aria-label="Switch theme">'
        '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" aria-hidden="true">'
        '<circle cx="12" cy="12" r="9"></circle><path d="M12 3v18"></path>'
        '<path d="M12 3a9 9 0 0 1 0 18" fill="currentColor" stroke="none"></path></svg></button>',
        "</div></header>",
        '<div class="shell">',
        '<details id="nav" class="nav" open><summary>Documentation menu</summary>'
        '<aside class="side">' + sidebar(groups) + "</aside></details>",
        '<main id="main">',
        '<nav aria-label="Breadcrumb" class="crumbs"><ol><li><a href="/">midad</a></li>'
        "<li>Page not found</li></ol></nav>",
        '<article class="notfound">',
        "<h1>This page does not exist</h1>",
        "<p>Nothing is published at that address. Every page of the documentation is listed in "
        "the menu, and the search box on any docs page looks through all of the text.</p>",
        '<p class="asked" id="miss" hidden>You asked for <code></code></p>',
        "<h2>Start here</h2>",
        start_here(groups),
        "<h2>Everything in the documentation</h2>",
        "<p>The menu lists every page under the same six headings the docs use. "
        "If a link brought you here, it was written for an older shape of this site: "
        "pages are published as directories, so <code>/docs/handbook/types</code> is "
        "<a href=\"/docs/handbook/types/\">/docs/handbook/types/</a>.</p>",
        "</article>",
        "</main>",
        "</div>",
        "<script>" + rescue + "</script>",
        "<script>" + THEME_TOGGLE + "</script>",
        "</body></html>",
    ]
    return "".join(parts)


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
    styles = sorted(path.name for path in root.glob("styles-*.css"))
    if len(styles) != 1:
        sys.exit(f"expected one styles bundle in {root}, found {styles or 'none'}")
    groups = nav_groups()
    shell_page = pages[0]
    for page in pages:
        if 'class="wordmark"' in page.read_text():
            shell_page = page
            break
    wordmark, theme = shell_parts(shell_page.read_text())
    (root / NOT_FOUND).write_text(not_found_page(groups, wordmark, theme, styles[0]))
    print(f"{len(pages)} pages, {changed} rewritten to the trailing-slash shape")
    print(f"{NOT_FOUND} written from nav.json: {sum(len(g['items']) for g in groups)} links back into the docs")
    return 0


if __name__ == "__main__":
    sys.exit(main())
