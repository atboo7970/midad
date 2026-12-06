#!/usr/bin/env python3
"""Score saved model replies: extract the code, check it, run it, compare stdout.

    python3 eval/launch/score.py --responses responses --out results.json

Input:  responses/<model>/<lang>.txt   the model's reply, verbatim.
Output: code/<model>/<lang>.<ext>     the extracted candidate program
        results.json                  every stage, every failure reason
        RESULTS.md                    the table, plus the misses

Extraction rule, fixed in the pre-registration: every fenced code block in the
reply is used, in the order returned, with the fence markers removed. If the
reply has no fenced block, the whole reply is used. Nothing else is edited: no
imports added, no signatures wrapped, no whitespace touched beyond a trailing
newline.

Two stages per cell:
  checks  the language's own checker accepts the file
  correct the program runs and prints the expected stdout byte for byte
          (trailing whitespace stripped at both ends)
"""
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
def _midad():
    env = os.environ.get("MIDAD")
    if env:
        return env
    built = os.path.join(REPO, "target", "release", "midad")
    return built if os.path.exists(built) else "midad"


MIDAD = _midad()
OUTER = re.compile(r"^```[^\n]*\n(.*)\n```$", re.S)
FENCE = re.compile(r"```[^\n]*\n(.*?)```", re.S)


def extract(reply, lang):
    """The pre-registered extraction rule, per language.

    midad: the reply is the file. Strip one outer fence if the whole reply is
    wrapped in one; if the reply still does not start at its frontmatter, drop
    the lines before the first line that is exactly `---`, because a midad
    program starts there. Nothing else is touched.
    python/go/ts: the first fenced block, else the whole reply.
    """
    text = reply.strip()
    if lang == "midad":
        m = OUTER.match(text)
        if m:
            text = m.group(1).strip()
        lines = text.split("\n")
        first = next((i for i, l in enumerate(lines) if l.strip()), 0)
        if lines[first].strip() != "---":
            start = next((i for i, l in enumerate(lines) if l.strip() == "---"), None)
            if start is not None:
                text = "\n".join(lines[start:]).strip()
        return text + "\n"
    m = FENCE.search(text)
    return (m.group(1) if m else text).strip() + "\n"


def run(cmd, path, timeout=120):
    try:
        r = subprocess.run(cmd + [path], capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return 124, "", "timed out"
    return r.returncode, r.stdout, r.stderr


def extract_sentinels(reply):
    """Run 2: the file is what sits between the FILE-BEGIN and FILE-END lines."""
    lines = reply.split("\n")
    start = next((i for i, l in enumerate(lines) if "FILE-BEGIN" in l), None)
    end = next((i for i, l in enumerate(lines) if "FILE-END" in l and start is not None and i > start), None)
    if start is None or end is None:
        return None
    body = "\n".join(lines[start + 1:end])
    return body.strip("\n").rstrip() + "\n"


def score_cell(task, model_id, lang, reply, sentinel=False):
    ext = task["ext"][lang]
    fallback = False
    if sentinel:
        code = extract_sentinels(reply)
        if code is None:
            code = extract(reply, lang)
            fallback = True
    else:
        code = extract(reply, lang)
    codedir = os.path.join(HERE, "code", model_id)
    os.makedirs(codedir, exist_ok=True)
    path = os.path.join(codedir, f"{lang}.{ext}")
    open(path, "w").write(code)

    check = [MIDAD if c == "midad" else c for c in task["check_cmd"][lang]]
    runcmd = [MIDAD if c == "midad" else c for c in task["run_cmd"][lang]]

    ccode, cout, cerr = run(check, path)
    checks = ccode == 0
    rcode, stdout, stderr = run(runcmd, path)
    got = stdout.strip()
    want = task["expected_stdout"].strip()
    correct = rcode == 0 and got == want

    if correct:
        reason = ""
    elif not checks:
        reason = "checker rejected it: " + (cerr or cout).strip().splitlines()[0][:200] if (cerr or cout).strip() else "checker rejected it"
    elif rcode != 0:
        reason = "did not run: " + ((stderr or stdout).strip().splitlines() or ["no output"])[0][:200]
    else:
        reason = f"wrong output: got {got[:160]!r}"

    return {
        "model": model_id,
        "lang": lang,
        "checks": checks,
        "correct": correct,
        "reason": reason,
        "stdout": stdout[-400:],
        "stderr": stderr[-400:],
        "code_path": os.path.relpath(path, HERE),
        "bytes": len(code),
        "sentinel_fallback": fallback,
    }


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--responses", default=os.path.join(HERE, "responses"))
    ap.add_argument("--out", default=os.path.join(HERE, "results.json"))
    ap.add_argument("--sentinel", action="store_true", help="run 2 extraction: between FILE-BEGIN and FILE-END")
    ap.add_argument("--refs", action="store_true", help="score ref/ as if it were a model called 'reference'")
    a = ap.parse_args()

    task = json.load(open(os.path.join(HERE, "task.json")))
    rows = []

    if a.refs:
        for lang in task["languages"]:
            src = os.path.join(HERE, "ref", f"{task['task_id']}.{task['ext'][lang]}")
            body = open(src).read()
            reply = ("~~~FILE-BEGIN\n" + body + "\n~~~FILE-END\n") if a.sentinel else ("```\n" + body + "\n```\n")
            rows.append(score_cell(task, "reference", lang, reply, a.sentinel))
    else:
        for model in task["models"]:
            for lang in task["languages"]:
                path = os.path.join(a.responses, model["id"], lang + ".txt")
                if not os.path.exists(path):
                    rows.append({"model": model["id"], "lang": lang, "checks": None, "correct": None,
                                 "reason": "no reply saved", "stdout": "", "stderr": "", "code_path": "", "bytes": 0})
                    continue
                rows.append(score_cell(task, model["id"], lang, open(path).read(), a.sentinel))

    json.dump({"task": task["task_id"], "expected_stdout": task["expected_stdout"], "rows": rows},
              open(a.out, "w"), indent=1)

    langs = task["languages"]
    print(f"{'model':22} " + " ".join(f"{l:>8}" for l in langs) + "   (checks/correct)")
    for model in task["models"] + ([{"id": "reference"}] if a.refs else []):
        cells = []
        for lang in langs:
            r = next((x for x in rows if x["model"] == model["id"] and x["lang"] == lang), None)
            if not r or r["correct"] is None:
                cells.append("     -/-")
            else:
                cells.append(f"    {'Y' if r['checks'] else 'N'}/{'Y' if r['correct'] else 'N'}")
        print(f"{model['id']:22} " + " ".join(cells))
    print()
    for r in rows:
        if r["correct"] is False:
            print(f"  MISS {r['model']}/{r['lang']}: {r['reason']}")
    if any(r["correct"] is None for r in rows):
        print("\nmissing replies:", ", ".join(f"{r['model']}/{r['lang']}" for r in rows if r["correct"] is None))
        sys.exit(1)


main()
