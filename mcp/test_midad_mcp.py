#!/usr/bin/env python3
"""Drive mcp/midad_mcp.py over stdio and check what it answers.

    python3 mcp/test_midad_mcp.py

Needs a midad binary on PATH or in MIDAD_BIN. Exits non-zero on the first
failure, so CI can run it after a build.
"""

import json
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SERVER = os.path.join(HERE, "midad_mcp.py")

GOOD = """---
midad: "0.1"
module: hello
---

# Hello

```fn
function total(n: number): number {
  return n + 1;
}
```

```exec
print(str(total(5)));
```
"""

NEEDS_GRANT = """---
midad: "0.1"
module: perm
---

# Perm

```exec
let t = read_file("x.txt");
if let Some(v) = t {
  print(v);
}
```
"""

failures = []


def check(label, condition, detail=""):
    if condition:
        print("ok   %s" % label)
    else:
        print("FAIL %s %s" % (label, detail))
        failures.append(label)


def main():
    proc = subprocess.Popen([sys.executable, SERVER], stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, text=True, bufsize=1)
    counter = [0]

    def send(method, params=None, notify=False):
        message = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            message["params"] = params
        if not notify:
            counter[0] += 1
            message["id"] = counter[0]
        proc.stdin.write(json.dumps(message) + "\n")
        proc.stdin.flush()
        if notify:
            return None
        line = proc.stdout.readline()
        if not line:
            raise SystemExit("the server closed the connection")
        return json.loads(line)

    def tool(name, arguments):
        answer = send("tools/call", {"name": name, "arguments": arguments})
        result = answer.get("result") or {}
        body = "".join(part.get("text", "") for part in result.get("content", []))
        return result.get("isError", False), body

    try:
        started = send("initialize", {"protocolVersion": "2025-06-18",
                                      "capabilities": {},
                                      "clientInfo": {"name": "test", "version": "0"}})
        result = started.get("result") or {}
        check("initialize answers with a protocol version", bool(result.get("protocolVersion")),
              str(result))
        check("the server names itself", (result.get("serverInfo") or {}).get("name") == "midad",
              str(result.get("serverInfo")))
        check("it tells a client what midad is", "AI-native language" in
              (result.get("instructions") or ""))
        send("notifications/initialized", None, notify=True)

        listed = (send("tools/list").get("result") or {}).get("tools", [])
        names = sorted(tool["name"] for tool in listed)
        check("four tools, discover check run spec explain",
              names == ["midad_check", "midad_explain", "midad_run", "midad_spec"], str(names))

        is_error, body = tool("midad_check", {"source": GOOD})
        check("a correct program passes check", not is_error and body.startswith("ok:"), body[:200])

        is_error, body = tool("midad_check", {"source": NEEDS_GRANT})
        check("an undeclared file read is refused", is_error and "E0300" in body, body[:300])
        check("the refusal names the grant to add", "fs_read" in body, body[:300])

        is_error, body = tool("midad_run", {"source": GOOD})
        check("a program runs and its output comes back", not is_error and "6" in body, body[:200])

        is_error, body = tool("midad_spec", {"section": "summary"})
        check("spec summary carries the builtins", not is_error and '"builtin_count"' in body,
              body[:200])

        is_error, body = tool("midad_explain", {"code": "E0300"})
        check("explain gives the fix", not is_error and "fix:" in body, body[:200])

        is_error, body = tool("midad_run", {"source": GOOD, "timeout_seconds": 1})
        check("a short timeout is accepted", not is_error, body[:200])

        answer = send("tools/call", {"name": "no_such_tool", "arguments": {}})
        check("an unknown tool is a protocol error",
              (answer.get("error") or {}).get("code") == -32601, str(answer))
    finally:
        proc.stdin.close()
        proc.wait(timeout=10)

    if failures:
        print("\n%d failed: %s" % (len(failures), ", ".join(failures)))
        return 1
    print("\nall checks passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
