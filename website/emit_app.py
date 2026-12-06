"""Emit the content the Angular app prerenders from.

build.py owns every fact on this site: the pages, the reference generated from
the binary, the executed examples, the search index. This module turns the pages
it just rendered into structured blocks plus metadata, so the Angular layer
renders components instead of swallowing one HTML string.

The output is website/app/src/content/site.json, and it is generated, not
committed.
"""
from __future__ import annotations

import html
import json
import pathlib
import re
from html.parser import HTMLParser

VOID = {"area", "base", "br", "col", "embed", "hr", "img", "input", "link",
        "meta", "param", "source", "track", "wbr"}


class Node:
    def __init__(self, tag, attrs=None, parent=None):
        self.tag = tag
        self.attrs = dict(attrs or {})
        self.children = []      # Node | str
        self.parent = parent

    def classes(self):
        return (self.attrs.get("class") or "").split()

    def text(self):
        out = []
        for child in self.children:
            out.append(child.text() if isinstance(child, Node) else child)
        return "".join(out)

    def html(self):
        inner = "".join(c.html() if isinstance(c, Node) else html.escape(c, quote=False)
                        for c in self.children)
        if self.tag == "#root":
            return inner
        attrs = "".join(f' {k}="{html.escape(v or "", quote=True)}"' for k, v in self.attrs.items())
        if self.tag in VOID:
            return f"<{self.tag}{attrs}>"
        return f"<{self.tag}{attrs}>{inner}</{self.tag}>"


class Tree(HTMLParser):
    """A small DOM, enough to cut an article into top-level blocks."""

    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.root = Node("#root")
        self.stack = [self.root]

    def handle_starttag(self, tag, attrs):
        node = Node(tag, attrs, self.stack[-1])
        self.stack[-1].children.append(node)
        if tag not in VOID:
            self.stack.append(node)

    def handle_startendtag(self, tag, attrs):
        self.stack[-1].children.append(Node(tag, attrs, self.stack[-1]))

    def handle_endtag(self, tag):
        for i in range(len(self.stack) - 1, 0, -1):
            if self.stack[i].tag == tag:
                del self.stack[i:]
                return

    def handle_data(self, data):
        self.stack[-1].children.append(data)


def inner(node):
    """The node's children, rendered: what goes inside a wrapper, not the wrapper."""
    if node is None:
        return ""
    return "".join(c.html() if isinstance(c, Node) else html.escape(c, quote=False)
                   for c in node.children)


def parse(fragment):
    tree = Tree()
    tree.feed(fragment)
    tree.close()
    return tree.root


def find(node, pred):
    for child in node.children:
        if isinstance(child, Node):
            if pred(child):
                return child
            found = find(child, pred)
            if found:
                return found
    return None


def blocks_of(article_html):
    """Cut one article into typed blocks the components can render."""
    root = parse(article_html)
    blocks = []
    for node in root.children:
        if isinstance(node, str):
            if node.strip():
                blocks.append({"type": "html", "html": node})
            continue
        cls = node.classes()
        if node.tag == "figure" and "code" in cls:
            code = find(node, lambda n: n.tag == "code")
            name = find(node, lambda n: "filename" in n.classes())
            blocks.append({
                "type": "code",
                "lang": node.attrs.get("data-lang", "text"),
                "filename": name.text().strip() if name else "",
                "codeHtml": inner(code),
                "text": code.text() if code else "",
            })
        elif node.tag == "figure" and "output" in cls:
            code = find(node, lambda n: n.tag == "code")
            label = find(node, lambda n: "label" in n.classes())
            blocks.append({
                "type": "output",
                "label": label.text().strip() if label else "output",
                "codeHtml": inner(code),
                "text": code.text() if code else "",
            })
        elif "example-error" in cls:
            blocks.append({"type": "callout", "kind": "error", "html": node.html()})
        elif "note" in cls:
            blocks.append({"type": "callout", "kind": "note", "html": node.html()})
        elif "limit" in cls:
            blocks.append({"type": "callout", "kind": "limit", "html": node.html()})
        elif "facts" in cls:
            blocks.append({"type": "facts", "html": node.html()})
        elif "playground" in cls:
            # The interactive editor is a component, not markup: the page carries
            # the place for it and the component draws it, so the prose around it
            # stays prerendered text.
            blocks.append({"type": "playground"})
        elif node.tag == "table" or "table" in cls:
            blocks.append({"type": "table", "html": node.html()})
        elif node.tag in ("ul", "ol"):
            blocks.append({"type": "list", "html": node.html()})
        else:
            blocks.append({"type": "html", "html": node.html()})
    return blocks


def toc_of(toc_html):
    items = []
    for m in re.finditer(r'<li class="l(\d)"><a href="#([^"]+)">(.*?)</a></li>', toc_html or ""):
        items.append({"level": int(m.group(1)), "id": m.group(2),
                      "text": html.unescape(re.sub(r"<[^>]+>", "", m.group(3)))})
    return items


def crumbs_of(crumbs_html):
    items = []
    for m in re.finditer(r'<li>(?:<a href="([^"]+)">)?(.*?)(?:</a>)?</li>', crumbs_html or ""):
        text = html.unescape(re.sub(r"<[^>]+>", "", m.group(2))).strip()
        if text:
            items.append({"href": m.group(1) or "", "label": text})
    return items


def landing_of(source):
    """Cut the hand-written landing page into the pieces the Angular page renders.

    The landing page is written by hand, not generated: what this does is hand
    each region to the component that draws it, so the page is components and
    content, not one swallowed HTML string.
    """
    root = parse(source)

    def by_class(name, within=None):
        return find(within or root, lambda n: name in n.classes())

    def pres(within):
        found = []

        def walk(node):
            for child in node.children:
                if not isinstance(child, Node):
                    continue
                if child.tag == "pre":
                    found.append(child)
                else:
                    walk(child)

        walk(within)
        return found

    def code_of(node):
        code = find(node, lambda n: n.tag == "code")
        return (inner(code), code.text() if code else "")

    def bars(within):
        found = []

        def walk(node):
            for child in node.children:
                if isinstance(child, Node):
                    if "bar" in child.classes():
                        found.append(inner(child))
                    else:
                        walk(child)

        walk(within)
        return found

    def tidy(fragment):
        if not fragment:
            return ""
        fragment = fragment.replace('href="docs/limits.html"', 'href="/docs/limits/"')
        fragment = fragment.replace('href="docs/"', 'href="/docs/"')
        fragment = fragment.replace('href="./"', 'href="/"')
        return fragment.strip()

    head = find(root, lambda n: n.tag == "head")
    title = find(head, lambda n: n.tag == "title")
    description = find(head, lambda n: n.tag == "meta" and n.attrs.get("name") == "description")
    ld = find(head, lambda n: n.tag == "script" and "ld+json" in (n.attrs.get("type") or ""))
    jsonld = None
    if ld:
        try:
            jsonld = json.loads(ld.text())
        except ValueError:
            jsonld = None

    grid = by_class("grid")
    hero = by_class("hero", grid)
    term = by_class("term", grid)
    term_pres = pres(term)
    term_bars = bars(term)
    code_html, code_text = code_of(term_pres[0]) if term_pres else ("", "")
    out_html, out_text = code_of(term_pres[1]) if len(term_pres) > 1 else ("", "")

    cols = by_class("cols")
    sections = {}
    ordered = []
    for node in cols.children:
        if isinstance(node, Node) and node.tag == "section":
            sections[node.attrs.get("id", "")] = node
            ordered.append(node)

    # the table section is the first one; its anchor lives on the column wrapper
    measured = sections.get("measured") or (ordered[0] if ordered else None)
    table = find(measured, lambda n: n.tag == "table") if measured else None
    headers, rows, caption = [], [], ""
    if table is not None:
        thead = find(table, lambda n: n.tag == "thead")
        if thead:
            headers = [th.text().strip() for th in thead.children[0].children
                       if isinstance(th, Node)]
        tbody = find(table, lambda n: n.tag == "tbody")
        if tbody:
            for tr in tbody.children:
                if not isinstance(tr, Node):
                    continue
                cells = [c for c in tr.children if isinstance(c, Node)]
                if not cells:
                    continue
                rows.append({
                    "name": cells[0].text().strip(),
                    "cells": [{"v": c.text().strip(), "cls": " ".join(c.classes())}
                              for c in cells[1:]],
                })
        cap = find(table, lambda n: n.tag == "caption")
        caption = tidy(inner(cap)) if cap else ""

    def section(id_):
        node = sections.get(id_)
        if node is None:
            return {"heading": "", "list": "", "note": ""}
        h2 = find(node, lambda n: n.tag == "h2")
        ul = find(node, lambda n: n.tag in ("ul", "ol"))
        note = find(node, lambda n: "note" in n.classes())
        return {
            "heading": tidy(inner(h2)) if h2 else "",
            "list": tidy(inner(ul)) if ul else "",
            "note": tidy(inner(note)) if note else "",
        }

    footer = find(root, lambda n: n.tag == "footer")

    return {
        "title": title.text().strip() if title else "midad",
        "description": description.attrs.get("content", "") if description else "",
        "jsonld": jsonld,
        "hero": tidy(inner(hero)) if hero else "",
        "term": {
            "bars": [tidy(b) for b in term_bars],
            "code": {"lang": "markdown", "filename": "report.md",
                     "codeHtml": code_html, "text": code_text},
            "output": {"label": "output", "codeHtml": out_html, "text": out_text},
        },
        "measured": {
            "heading": tidy(inner(find(measured, lambda n: n.tag == "h2"))) if measured else "",
            "headers": headers,
            "rows": rows,
            "caption": caption,
        },
        "limits": section("limits"),
        "install": section("install"),
        "footer": tidy(inner(footer)) if footer else "",
    }
