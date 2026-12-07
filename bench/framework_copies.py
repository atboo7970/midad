#!/usr/bin/env python3
"""midad-web is vendored, so its copies must not drift.

midad has no package manager, and an import that climbs out of a project
directory is a warning for a good reason: a project that imports from outside
itself does not travel. So each app that uses the framework carries its own copy
of the four modules, and three copies of the same file drift the first time
somebody edits one of them.

This compares them byte for byte. It runs in CI, so a change to lib/midad-web
that forgets the apps fails the build instead of shipping two behaviours.
"""
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MODULES = ["responses.md", "request.md", "validate.md", "view.md"]
SOURCE = ROOT / "lib" / "midad-web"
# Each app carries the modules it imports, so the list is per app rather than
# one list for all of them: the sign-in app has no view or validate page but it
# does carry the password and session helpers.
COPIES = [
    (ROOT / "examples" / "notes-app" / "lib" / "web", MODULES),
    (ROOT / "examples" / "links-app" / "lib" / "web", MODULES),
    (
        ROOT / "examples" / "signin" / "lib" / "web",
        ["responses.md", "request.md", "passwords.md", "session.md"],
    ),
]


def main() -> int:
    problems = []
    for module in MODULES:
        want = SOURCE / module
        if not want.is_file():
            problems.append(f"{want.relative_to(ROOT)}: missing")
            continue
        base = want.read_bytes()
        for copy_dir, modules in COPIES:
            if module not in modules:
                continue
            got_path = copy_dir / module
            if not got_path.is_file():
                problems.append(f"{got_path.relative_to(ROOT)}: missing")
                continue
            got = got_path.read_bytes()
            if got != base:
                problems.append(
                    f"{got_path.relative_to(ROOT)}: differs from "
                    f"{want.relative_to(ROOT)} ({len(got)} vs {len(base)} bytes)"
                )
    if problems:
        print("framework copies have drifted:", file=sys.stderr)
        for p in problems:
            print(f"  {p}", file=sys.stderr)
        print("\ncopy the four files from lib/midad-web/ into each app's lib/web/", file=sys.stderr)
        return 1
    print(f"{len(MODULES)} framework modules identical in {1 + len(COPIES)} places")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
