#!/usr/bin/env python3
"""First-try success harness: midad vs Python vs JavaScript.

  python3 eval/run.py --refs                       # validate harness with the reference solutions (midad, python)
  python3 eval/run.py --model-cmd 'my-llm-cli' --lang midad python js --samples 1

--model-cmd receives the task prompt on stdin and prints code on stdout.
Nothing is retried: one sample per (task, language) counts as first-try.
"""
import argparse, json, os, re, subprocess, sys, tempfile
HERE = os.path.dirname(os.path.abspath(__file__))
MIDAD = os.environ.get("MIDAD", os.path.join(HERE, "..", "target", "release", "midad"))
tasks = json.load(open(os.path.join(HERE, "tasks.json")))

def strip_fences(code, lang):
    if lang == "midad":
        return code.strip() + "\n"          # midad code IS fenced blocks
    m = re.search(r"```(?:\w+)?\n(.*?)```", code, re.S)
    return (m.group(1) if m else code).strip() + "\n"

def jval(v):
    return json.dumps(v, separators=(",", ":"))


def ref_dir(lang):
    """Where a language's reference solutions live.

    The midad references predate the rename from mdx to midad and the directory
    kept its old name: twenty files moved for a label is churn, and the harness
    only needs one place to look.
    """
    for name in ((lang, "mdx") if lang == "midad" else (lang,)):
        d = os.path.join(HERE, "ref", name)
        if os.path.isdir(d):
            return d
    return os.path.join(HERE, "ref", lang)

def program(lang, code, args):
    a = ", ".join(jval(x) for x in args)
    if lang == "midad":
        midadargs = ", ".join(jval(x) for x in args)
        return ('---\nmdx: "0.1"\nmodule: t\n---\n' + code + '\n```exec\nprint(json.stringify(solve(' + midadargs + ')));\n```\n'), ".md"
    if lang == "python":
        return code + f"\nimport json\nprint(json.dumps(solve({a}), separators=(',', ':')))\n", ".py"
    if lang == "js":
        return code + f"\nconsole.log(JSON.stringify(solve({a})))\n", ".js"
    raise SystemExit("unknown lang " + lang)

def run_test(lang, code, test):
    src, ext = program(lang, code, test["args"])
    with tempfile.NamedTemporaryFile("w", suffix=ext, delete=False) as f:
        f.write(src); path = f.name
    cmd = {"midad": [MIDAD, "run", "--no-limit", path], "python": ["python3", path], "js": ["node", path]}[lang]
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=20)
    finally:
        os.unlink(path)
    if r.returncode != 0:
        return False, (r.stderr or r.stdout)[-300:]
    try:
        got = json.loads(r.stdout.strip().splitlines()[-1])
    except Exception:
        return False, "unparseable output: " + r.stdout[-100:]
    return got == test["expected"], f"got {got!r} expected {test['expected']!r}"

def prompt_for(lang, t):
    names = {"midad": "midad", "python": "Python 3", "js": "JavaScript (Node)"}
    p = ""
    if lang == "midad":
        p += open(os.path.join(HERE, "PRIMER_midad.md")).read() + "\n"
    p += f"Write a function named solve in {names[lang]}.\nSignature: {t['signature']}\nTask: {t['description']}\n"
    p += "Return only code. Do not read input or print anything.\n"
    return p

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--refs", action="store_true")
    ap.add_argument("--model-cmd")
    ap.add_argument("--lang", nargs="+", default=["midad", "python", "js"])
    ap.add_argument("--samples", type=int, default=1)
    ap.add_argument("--out", default="eval/results.json")
    a = ap.parse_args()
    results = {}
    empty = False
    for lang in a.lang:
        ok_tasks = 0; total = 0; detail = []
        for t in tasks:
            for s in range(1 if a.refs else a.samples):
                total += 1
                if a.refs:
                    ext = {"midad": "md", "python": "py", "js": "js"}[lang]
                    p = os.path.join(ref_dir(lang), f"{t['name']}.{ext}")
                    if not os.path.exists(p):
                        total -= 1; continue
                    code = open(p).read()
                else:
                    out = subprocess.run(a.model_cmd, shell=True, input=prompt_for(lang, t), capture_output=True, text=True, timeout=300).stdout
                    code = strip_fences(out, lang)
                results_t = [run_test(lang, code, tc) for tc in t["tests"]]
                passed = all(r[0] for r in results_t)
                ok_tasks += passed
                detail.append({"task": t["name"], "passed": passed, "failures": [r[1] for r in results_t if not r[0]][:1]})
        results[lang] = {"passed": ok_tasks, "total": total, "detail": detail}
        print(f"{lang}: {ok_tasks}/{total} tasks fully passing")
        # A language with no reference solutions checks nothing, and printing
        # `0/0 tasks passing` next to a real `20/20` reads like a pass. It is
        # not: it means the harness could not find the files.
        if total == 0:
            print(f"   no reference solutions for {lang} under {ref_dir(lang)}: a run that checks nothing is not a pass")
            empty = True
        for d in detail:
            if not d["passed"]:
                print("   FAIL", d["task"], d["failures"])
    json.dump(results, open(a.out, "w"), indent=1)
    if empty:
        sys.exit(1)

main()
