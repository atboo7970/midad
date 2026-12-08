#!/usr/bin/env python3
"""Check that every surface that names midad carries the same line, and say what drifted.

Two fixed lines, and only these two:

  full   midad is the AI-native language, the language agents write.
  short  midad - a programming language.

Arabic, once the Arabic page exists:

  full   مداد هي اللغة التي يكتبها الذكاء الاصطناعي.
  short  مداد - لغة البرمجة.

Run with no arguments: print every surface and what it carries.
Run with --drift: print only the surfaces that carry neither line, or carry a
version that is not the version in the repository. That is the weekly run.

Standard library only, so a weekly run needs nothing installed.
"""
from __future__ import annotations

import json
import re
import sys
import urllib.error
import urllib.request

FULL_EN = "the AI-native language, the language agents write"
SHORT_EN = "a programming language"
FULL_AR = "اللغة التي يكتبها الذكاء الاصطناعي"
SHORT_AR = "لغة البرمجة"
REPO = "midadlang/midad"
BRANCH = "elbayoumi-patch-1"
FORK = "elbayoumi/agentlanguages"


def get(url: str, timeout: int = 20, ua: str = "midad-surface-check") -> tuple[int, str]:
    req = urllib.request.Request(url, headers={"User-Agent": ua, "Accept": "*/*"})
    try:
        with urllib.request.urlopen(req, timeout=timeout) as r:
            return r.status, r.read().decode("utf-8", "replace")
    except urllib.error.HTTPError as e:
        return e.code, e.read().decode("utf-8", "replace")[:400]
    except Exception as e:
        return 0, f"{type(e).__name__}: {e}"


def get_json(url: str, ua: str = "midad-surface-check"):
    code, body = get(url, ua=ua)
    try:
        return code, json.loads(body)
    except Exception:
        return code, None


def carries(text: str) -> str:
    flat = " ".join(text.split())
    if FULL_EN in flat:
        return "full"
    if SHORT_EN in flat.lower() and "midad" in flat.lower():
        return "short"
    if FULL_AR in flat:
        return "full-ar"
    if SHORT_AR in flat and "مداد" in flat:
        return "short-ar"
    return ""


def repo_version() -> str:
    code, body = get(f"https://raw.githubusercontent.com/{REPO}/main/Cargo.toml")
    if code != 200:
        return "?"
    m = re.search(r'^version\s*=\s*"([^"]+)"', body, re.M)
    return m.group(1) if m else "?"


def check() -> list:
    rows = []
    version = repo_version()

    def add(surface, text, note="", required=True):
        rows.append({"surface": surface, "line": carries(text), "text": " ".join(text.split())[:150],
                     "note": note, "required": required})

    code, data = get_json(f"https://api.github.com/repos/{REPO}")
    add("github: repo description", (data or {}).get("description") or f"HTTP {code}")

    code, body = get(f"https://raw.githubusercontent.com/{REPO}/main/README.md")
    head = "\n".join(body.splitlines()[:40]) if code == 200 else f"HTTP {code}"
    add("github: README opening", head)

    code, data = get_json("https://crates.io/api/v1/crates/midad")
    crate = (data or {}).get("crate") or {}
    add("crates.io: description", crate.get("description") or f"HTTP {code}")
    pub = crate.get("max_version") or "?"
    rows.append({"surface": "crates.io: version", "line": "", "text": f"published {pub}, repo {version}",
                 "note": "" if pub == version else "registry is behind the repository",
                 "required": True})

    code, data = get_json("https://pypi.org/pypi/midad/json")
    info = (data or {}).get("info") or {}
    add("pypi: summary", info.get("summary") or ("not published" if code == 404 else f"HTTP {code}"),
        note="" if code == 200 else "not published", required=False)

    code, data = get_json("https://registry.npmjs.org/midad")
    desc = (data or {}).get("description") or ("free" if code == 404 else f"HTTP {code}")
    rows.append({"surface": "npm: name", "line": "", "text": desc,
                 "note": "" if code == 404 else "name held by another package", "required": False})

    code, body = get("https://midad.dev/llms.txt")
    add("midad.dev/llms.txt", body[:400] if code == 200 else f"HTTP {code}")

    code, body = get("https://midad.dev/")
    title = re.search(r"<title>(.*?)</title>", body, re.S)
    desc = re.search(r'<meta name="description" content="(.*?)"', body, re.S)
    add("midad.dev home: title+description",
        ((title.group(1) if title else "") + " " + (desc.group(1) if desc else "")) or f"HTTP {code}")

    code, body = get("https://midad.dev/ar/")
    ar_title = re.search(r"<title>(.*?)</title>", body, re.S)
    add("midad.dev/ar/", (ar_title.group(1) if ar_title else "") if code == 200 else f"HTTP {code}",
        note="" if code == 200 else "no Arabic page", required=True)

    code, data = get_json("https://dev.to/api/articles?username=elbayoumi&per_page=30")
    for post in (data or []) if isinstance(data, list) else []:
        add("dev.to: " + str(post.get("title", ""))[:40],
            (post.get("description") or "") + " " + (post.get("title") or ""), required=False)

    code, body = get(f"https://raw.githubusercontent.com/{FORK}/{BRANCH}/src/content/languages/midad.md")
    m = re.search(r'^one_liner:\s*"?(.*)"?$', body, re.M) if code == 200 else None
    add("agentlanguages: one_liner", m.group(1) if m else f"HTTP {code}",
        note="fork branch" if code == 200 else "not reachable", required=False)

    return rows


def main() -> int:
    rows = check()
    drift = [r for r in rows if (r["required"] and not r["line"]) or r["note"].startswith("registry is behind")]
    show = drift if "--drift" in sys.argv else rows
    for r in show:
        tag = r["line"] or "-"
        print(f"{r['surface']:<42} {tag:<9} {r['text']}" + (f"   [{r['note']}]" if r["note"] else ""))
    if "--drift" in sys.argv:
        print(f"\n{len(drift)} surface(s) drifted, {len(rows)} checked.")
    return 1 if drift else 0


if __name__ == "__main__":
    sys.exit(main())
