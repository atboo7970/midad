#!/usr/bin/env python3
"""An MCP server for midad, the AI-native language: the language agents write.

A thin wrapper over the `midad` binary. It adds no language surface: every tool
runs the binary with --json and returns what the binary said, so the answer to
"is this program correct" comes from the compiler, not from this file.

    python3 mcp/midad_mcp.py

An MCP client launches it with that command. Set MIDAD_BIN when the binary is
not named `midad` on PATH.

Transport: MCP over stdio, one JSON-RPC 2.0 message per line.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile

NAME = "midad"
VERSION = "0.1.0"
PROTOCOL_VERSIONS = ("2025-06-18", "2025-03-26", "2024-11-05")
CHECK_TIMEOUT = 60
RUN_TIMEOUT_DEFAULT = 10
RUN_TIMEOUT_MAX = 60

INSTRUCTIONS = (
    "midad is the AI-native language: the language agents write. A program is one "
    "Markdown file whose frontmatter starts with `midad: \"0.1\"`; the prose is "
    "documentation and the fenced blocks are the code. Call midad_spec before "
    "writing a program you are unsure about, midad_check before running it, and "
    "midad_run to execute it. A program declares what it may touch under "
    "`permissions:` and the checker refuses anything it did not declare. Language "
    "reference for a model: https://midad.dev/llms.txt"
)


def binary():
    """The midad binary to call: MIDAD_BIN, then PATH, then a sibling build."""
    configured = os.environ.get("MIDAD_BIN")
    if configured:
        return configured
    found = shutil.which("midad")
    if found:
        return found
    for candidate in ("target/release/midad", "target/debug/midad"):
        if os.path.isfile(candidate):
            return os.path.abspath(candidate)
    return None


def call_binary(args, timeout):
    """Run the binary and return (ok, payload, raw). Never uses a shell."""
    exe = binary()
    if exe is None:
        return False, {"error": "the midad binary was not found"}, (
            "midad is not on PATH. Install it (cargo install midad, or "
            "brew install midadlang/tap/midad) or set MIDAD_BIN to the binary.")
    try:
        done = subprocess.run([exe] + args, capture_output=True, text=True,
                              timeout=timeout, cwd=tempfile.gettempdir())
    except subprocess.TimeoutExpired:
        return False, {"error": "timeout"}, (
            "midad %s did not finish within %s seconds. A program with `route:` "
            "blocks serves HTTP and does not exit; so does an infinite loop."
            % (" ".join(args[:1]), timeout))
    except OSError as exc:
        return False, {"error": str(exc)}, "could not run %s: %s" % (exe, exc)
    raw = done.stdout.strip()
    try:
        payload = json.loads(raw) if raw else {}
    except ValueError:
        payload = {}
    ok = done.returncode == 0
    if not raw and done.stderr.strip():
        raw = done.stderr.strip()
    return ok, payload, raw


def program_path(arguments, tmpdir):
    """Where the program to check or run is: an inline source or a path."""
    source = arguments.get("source")
    if isinstance(source, str) and source.strip():
        path = os.path.join(tmpdir, "program.md")
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(source)
        return path
    path = arguments.get("path")
    if isinstance(path, str) and path.strip():
        return path
    return None


def text(content, is_error=False):
    return {"content": [{"type": "text", "text": content}], "isError": is_error}


def diagnostics_text(payload, raw):
    """The binary's verdict, as a short line and then the JSON it gave."""
    if not payload:
        return raw or "no output"
    lines = []
    summary = payload.get("summary") or {}
    if payload.get("ok"):
        lines.append("ok: %s file(s) checked, no diagnostics"
                     % payload.get("files", 1))
    else:
        lines.append("failed: %s error(s), %s warning(s)"
                     % (summary.get("errors", "?"), summary.get("warnings", "?")))
    for item in payload.get("diagnostics") or []:
        where = "%s:%s" % (item.get("file", "?"), item.get("line", "?"))
        lines.append("- %s %s: %s" % (where, item.get("code", ""), item.get("message", "")))
        if item.get("fix"):
            lines.append("  fix: %s" % item["fix"])
    lines.append("")
    lines.append(json.dumps(payload, indent=2, sort_keys=True))
    return "\n".join(lines)


def tool_check(arguments):
    tmpdir = tempfile.mkdtemp(prefix="midad-check-")
    try:
        path = program_path(arguments, tmpdir)
        if path is None:
            return text("give `source` (the program text) or `path` (a .md file)", True)
        ok, payload, raw = call_binary(["check", path, "--json"], CHECK_TIMEOUT)
        return text(diagnostics_text(payload, raw), not ok and not payload.get("ok", False))
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)


def tool_run(arguments):
    tmpdir = tempfile.mkdtemp(prefix="midad-run-")
    try:
        path = program_path(arguments, tmpdir)
        if path is None:
            return text("give `source` (the program text) or `path` (a .md file)", True)
        timeout = arguments.get("timeout_seconds") or RUN_TIMEOUT_DEFAULT
        try:
            timeout = max(1, min(RUN_TIMEOUT_MAX, int(timeout)))
        except (TypeError, ValueError):
            timeout = RUN_TIMEOUT_DEFAULT
        extra = arguments.get("args") or []
        if not isinstance(extra, list) or any(not isinstance(a, str) for a in extra):
            return text("`args` must be a list of strings", True)
        ok, payload, raw = call_binary(["run", path, "--json"] + extra, timeout)
        if not payload:
            return text(raw or "no output", not ok)
        output = payload.get("output", "")
        header = "exit ok, output:" if ok else "failed:"
        body = [header, output.rstrip("\n") if output else "(no output)"]
        diagnostics = payload.get("diagnostics") or []
        for item in diagnostics:
            body.append("- %s:%s %s: %s" % (item.get("file", "?"), item.get("line", "?"),
                                            item.get("code", ""), item.get("message", "")))
            if item.get("fix"):
                body.append("  fix: %s" % item["fix"])
        return text("\n".join(body), not ok)
    finally:
        shutil.rmtree(tmpdir, ignore_errors=True)


SPEC_SECTIONS = ("summary", "types", "operators", "builtins", "layout",
                 "diagnostics", "all")


def tool_spec(arguments):
    section = arguments.get("section") or "summary"
    if section not in SPEC_SECTIONS:
        return text("`section` is one of: %s" % ", ".join(SPEC_SECTIONS), True)
    ok, payload, raw = call_binary(["spec", "--json"], CHECK_TIMEOUT)
    if not payload:
        return text(raw or "no output", True)
    if section == "all":
        return text(json.dumps(payload, indent=2, sort_keys=True), False)
    if section == "builtins":
        rows = ["%s(%s) -> %s" % (b.get("name"), ", ".join(
            "|".join(p) if isinstance(p, list) else str(p) for p in b.get("params", [])),
            b.get("returns"))
            for b in payload.get("builtins", [])]
        return text("builtins, %d of them:\n%s" % (len(rows), "\n".join(rows)), False)
    if section == "summary":
        names = [b.get("name") for b in payload.get("builtins", [])]
        body = {
            "language": payload.get("language"),
            "language_version": payload.get("language_version"),
            "version": payload.get("version"),
            "types": payload.get("types"),
            "operators": payload.get("operators"),
            "layout": payload.get("layout"),
            "builtin_count": len(names),
            "builtins": names,
            "diagnostic_codes": payload.get("diagnostics"),
        }
        return text(json.dumps(body, indent=2, sort_keys=True), False)
    value = payload.get(section)
    if isinstance(value, int):
        return text("%s: %d entries. `midad_explain` takes one code and returns what it "
                    "means and how to fix it." % (section, value), False)
    return text(json.dumps(value, indent=2, sort_keys=True), False)


def tool_explain(arguments):
    code = arguments.get("code")
    if not isinstance(code, str) or not code.strip():
        return text("give `code`, a diagnostic code such as E0300", True)
    ok, payload, raw = call_binary(["explain", code.strip().upper(), "--json"],
                                   CHECK_TIMEOUT)
    if not payload:
        return text(raw or "no output", True)
    body = ["%s %s: %s" % (payload.get("code"), payload.get("severity"),
                           payload.get("message"))]
    if payload.get("fix"):
        body.append("fix: %s" % payload["fix"])
    return text("\n".join(body), not ok)


TOOLS = [
    {
        "name": "midad_check",
        "description": (
            "Type-check, lint and audit the permissions of a midad program before it "
            "runs. Give the program text in `source` or a file in `path`. Returns the "
            "diagnostics the compiler gave, each with a code, a position and, when it "
            "has one, the fix. A program that reaches for a file, a host or a process "
            "it did not declare is refused here with E0300."),
        "inputSchema": {
            "type": "object",
            "properties": {
                "source": {"type": "string",
                           "description": "the whole program, a Markdown file with midad frontmatter"},
                "path": {"type": "string",
                         "description": "path to a .md program on disk, when it is already a file"},
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "midad_run",
        "description": (
            "Run a midad program and return what it printed. Give the program text in "
            "`source` or a file in `path`. A program with `route:` blocks serves HTTP "
            "and does not exit, so give `timeout_seconds` when it might not stop."),
        "inputSchema": {
            "type": "object",
            "properties": {
                "source": {"type": "string", "description": "the whole program"},
                "path": {"type": "string", "description": "path to a .md program on disk"},
                "args": {"type": "array", "items": {"type": "string"},
                         "description": "arguments passed to the program's `command:` blocks"},
                "timeout_seconds": {"type": "integer", "minimum": 1,
                                    "maximum": RUN_TIMEOUT_MAX,
                                    "description": "how long to wait, default 10, at most 60"},
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "midad_spec",
        "description": (
            "The language itself, from the compiler: types, operators, the project "
            "layout, the builtin functions with their types, and every diagnostic code. "
            "Call this before writing a program in a language you have not written."),
        "inputSchema": {
            "type": "object",
            "properties": {
                "section": {"type": "string", "enum": list(SPEC_SECTIONS),
                            "description": "summary (default), types, operators, builtins, layout, diagnostics, or all"},
            },
            "additionalProperties": False,
        },
    },
    {
        "name": "midad_explain",
        "description": "What a midad diagnostic code means and how to fix it.",
        "inputSchema": {
            "type": "object",
            "properties": {"code": {"type": "string",
                                    "description": "a diagnostic code, such as E0300"}},
            "required": ["code"],
            "additionalProperties": False,
        },
    },
]

HANDLERS = {"midad_check": tool_check, "midad_run": tool_run,
            "midad_spec": tool_spec, "midad_explain": tool_explain}

PROMPT = {
    "name": "write_midad_program",
    "title": "Write a midad program",
    "description": "Write a program in midad, the AI-native language, and check it before running it.",
    "arguments": [{"name": "task", "description": "what the program should do",
                   "required": True}],
}


def prompt_get(arguments):
    task = (arguments or {}).get("task") or "a program that prints the numbers 1 to 10"
    body = (
        "Write a midad program for this task: %s\n\n"
        "midad is the AI-native language: the language agents write. A program is one "
        "Markdown file that starts with this frontmatter:\n\n"
        "---\nmidad: \"0.1\"\nmodule: <name>\n---\n\n"
        "Then prose, then fenced blocks: ```fn for typed functions, ```exec for the "
        "statements that run, ```route:METHOD /path for HTTP, ```command:name for a CLI "
        "subcommand. Call midad_spec first to get the builtins and the types, call "
        "midad_check on the program you wrote, fix every diagnostic it gives, and only "
        "then call midad_run. If the program touches a file, a host or a process, "
        "declare it under `permissions:` in the frontmatter.\n" % task)
    return {"messages": [{"role": "user",
                          "content": {"type": "text", "text": body}}]}


def handle(request):
    method = request.get("method")
    params = request.get("params") or {}
    request_id = request.get("id")

    if method == "initialize":
        asked = params.get("protocolVersion")
        version = asked if asked in PROTOCOL_VERSIONS else PROTOCOL_VERSIONS[0]
        return {"protocolVersion": version,
                "capabilities": {"tools": {"listChanged": False},
                                 "prompts": {"listChanged": False}},
                "serverInfo": {"name": NAME, "version": VERSION},
                "instructions": INSTRUCTIONS}
    if method == "ping":
        return {}
    if method == "tools/list":
        return {"tools": TOOLS}
    if method == "tools/call":
        name = params.get("name")
        handler = HANDLERS.get(name)
        if handler is None:
            raise KeyError("unknown tool: %s" % name)
        arguments = params.get("arguments") or {}
        if not isinstance(arguments, dict):
            raise ValueError("arguments must be an object")
        return handler(arguments)
    if method == "prompts/list":
        return {"prompts": [PROMPT]}
    if method == "prompts/get":
        if params.get("name") != PROMPT["name"]:
            raise KeyError("unknown prompt: %s" % params.get("name"))
        return prompt_get(params.get("arguments"))
    if method == "resources/list":
        return {"resources": []}
    if method in ("notifications/initialized", "notifications/cancelled"):
        return None
    if method == "shutdown":
        return {}
    raise KeyError("unknown method: %s" % method)


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            request = json.loads(line)
        except ValueError:
            sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": None,
                                         "error": {"code": -32700,
                                                   "message": "parse error"}}) + "\n")
            sys.stdout.flush()
            continue
        if not isinstance(request, dict) or "method" not in request:
            continue
        request_id = request.get("id")
        try:
            result = handle(request)
        except KeyError as exc:
            if request_id is None:
                continue
            sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": request_id,
                                         "error": {"code": -32601,
                                                   "message": str(exc).strip("'\"")}}) + "\n")
            sys.stdout.flush()
            continue
        except Exception as exc:  # a tool must never take the server down
            if request_id is None:
                continue
            sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": request_id,
                                         "error": {"code": -32603,
                                                   "message": "%s: %s" % (type(exc).__name__, exc)}}) + "\n")
            sys.stdout.flush()
            continue
        except ValueError as exc:
            if request_id is None:
                continue
            sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": request_id,
                                         "error": {"code": -32602,
                                                   "message": str(exc)}}) + "\n")
            sys.stdout.flush()
            continue
        if request_id is None:
            continue
        sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": request_id,
                                     "result": result}) + "\n")
        sys.stdout.flush()


if __name__ == "__main__":
    main()
