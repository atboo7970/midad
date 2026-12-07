#!/usr/bin/env python3
"""Render a release post from the changelog and a per-release manifest.

A release is not done when the binaries are up: it is done when there is a short
post that says what changed, why it matters and what it cost. This script is the
whole of the writing step, so it is one command and not a writing project:

    python3 bench/release_post.py --version 0.4.0 > /tmp/post-0.4.0.md

Inputs, and nothing else:

  CHANGELOG.md                  the `## <version> - <date>` section: what changed
  bench/release-notes/<v>.json  the numbers this release measured, each naming
                                the file that carries it, and the one paragraph
                                that says why the release matters

`--check` verifies the manifest instead of printing: the version is the
workspace version, every number's source file exists and contains the value, and
every limit named is a heading in docs/LIMITS.md. A number whose source does not
carry it is the one thing this script refuses to print, because a post that
quotes a figure nothing in the tree supports is worse than no post.
"""
import argparse
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent


def workspace_version():
    text = (ROOT / "Cargo.toml").read_text()
    m = re.search(r"^\[workspace\.package\][\s\S]*?^version\s*=\s*\"([^\"]+)\"", text, re.M)
    if not m:
        sys.exit("Cargo.toml has no [workspace.package] version")
    return m.group(1)


def changelog_section(version):
    text = (ROOT / "CHANGELOG.md").read_text()
    m = re.search(rf"^##\s+{re.escape(version)}\s+-\s+(\d{{4}}-\d{{2}}-\d{{2}})\s*$", text, re.M)
    if not m:
        sys.exit(f"CHANGELOG.md has no section for {version}")
    date = m.group(1)
    body = text[m.end():]
    end = re.search(r"^##\s", body, re.M)
    if end:
        body = body[: end.start()]
    return date, bullets_of(body), []


def bullets_of(body):
    """The bullets of a changelog section, in order.

    A section groups its bullets under `### Changed`, `### Added` and
    `### Fixed`. A heading is not a wrapped tail of the bullet above it: the
    first version of this reader glued "### Added" onto the end of the last
    bullet before it, so the 0.5.0 post lost the break between groups.
    """
    bullets = []
    for line in body.splitlines():
        s = line.strip()
        if s.startswith("#"):
            continue
        if s.startswith("- ") or s.startswith("* "):
            bullets.append(s[2:].strip())
        elif s and bullets:
            # the changelog wraps a bullet over several lines; the wrapped part
            # belongs to the bullet above it, not to a sentence of its own
            bullets[-1] = bullets[-1] + " " + s
    return bullets


def manifest(version):
    path = ROOT / "bench" / "release-notes" / f"{version}.json"
    if not path.exists():
        sys.exit(f"no manifest: {path.relative_to(ROOT)}")
    return json.loads(path.read_text())


def problems(version, man):
    out = []
    if version != workspace_version():
        out.append(f"the manifest is for {version} and Cargo.toml says {workspace_version()}")
    for n in man.get("numbers", []):
        src = ROOT / n["source"]
        if not src.exists():
            out.append(f"{n['what']}: {n['source']} does not exist")
            continue
        text = src.read_text()
        needle = n.get("needle") or f"{n['value']} {n.get('unit', '')}".strip()
        if needle not in text:
            out.append(f"{n['what']}: {n['source']} does not contain {needle!r}")
    limits = (ROOT / "docs" / "LIMITS.md").read_text()
    for name in man.get("limits", []):
        if f"## {name}" not in limits:
            out.append(f"docs/LIMITS.md has no section {name!r}")
    if not man.get("why", "").strip():
        out.append("the manifest has no why paragraph")
    return out


def render(version, man):
    date, bullets, _ = changelog_section(version)
    headline = man.get("headline") or (bullets[0].split(".")[0] if bullets else "")
    out = [f"# midad {version}: {headline}", ""]
    out += [man["why"].strip(), "", f"Released {date}.", ""]
    out += ["## What changed", ""]
    out += [f"- {b}" for b in bullets]
    out += ["", "## What it cost, measured", ""]
    out += ["| what | measured | source |", "| --- | --- | --- |"]
    for n in man.get("numbers", []):
        out.append(f"| {n['what']} | {n['value']} {n.get('unit', '')} | `{n['source']}` |".replace("  ", " "))
    out += ["", "## What is still not there", ""]
    for name in man.get("limits", []):
        out.append(f"- {name}: see `docs/LIMITS.md`")
    out += ["", "## Install", ""]
    out += ["```", "cargo install midad", "brew install midadlang/tap/midad", "```"]
    out += ["", f"Archives and their checksums: https://github.com/midadlang/midad/releases/tag/v{version}", ""]
    out += [f"Full changelog: https://github.com/midadlang/midad/blob/main/CHANGELOG.md", ""]
    return "\n".join(out)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", required=True)
    ap.add_argument("--check", action="store_true")
    a = ap.parse_args()
    man = manifest(a.version)
    bad = problems(a.version, man)
    if a.check:
        if bad:
            sys.exit("\n".join(bad))
        print(f"{a.version}: manifest ok")
        return
    if bad:
        sys.exit("\n".join(bad))
    sys.stdout.write(render(a.version, man))


if __name__ == "__main__":
    main()
