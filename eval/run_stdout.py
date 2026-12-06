#!/usr/bin/env python3
"""First-try success, whole program, stdout only.

  python3 eval/run_stdout.py --refs --lang midad python js go ts
  python3 eval/run_stdout.py --model-cmd 'my-llm-cli' --lang midad python go --samples 1

A candidate is a complete program in its own language. It is written to a file
and run as a program; nothing wraps it and nothing calls into it. The check is
what it printed. That is what an AI actually writes, and it is the only contract
that treats Go and TypeScript the same as midad and Python.

`--model-cmd` receives one prompt on stdin and prints code on stdout. Nothing is
retried: one sample per (task, language) is first-try success or it is not.
"""
import argparse, json, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
MIDAD = os.environ.get("MIDAD", os.path.join(HERE, "..", "target", "release", "midad"))
tasks = json.load(open(os.path.join(HERE, "tasks_stdout.json")))

EXT = {"midad": "md", "python": "py", "js": "js", "go": "go", "ts": "ts"}
NAME = {"midad": "midad", "python": "Python 3", "js": "JavaScript (Node)", "go": "Go", "ts": "TypeScript"}


def ref_path(lang, task):
    return os.path.join(HERE, "ref_stdout", lang, f"{task['name']}.{EXT[lang]}")


def strip_fences(code, lang):
    if lang == "midad":
        return code.strip() + "\n"  # a midad program IS fenced blocks
    m = re.search(r"```(?:\w+)?\n(.*?)```", code, re.S)
    return (m.group(1) if m else code).strip() + "\n"


def command(lang, path):
    if lang == "midad":
        return [MIDAD, "run", "--no-limit", path]
    if lang == "python":
        return ["python3", path]
    if lang == "js":
        return ["node", path]
    if lang == "go":
        return ["go", "run", path]
    if lang == "ts":
        # Node can strip types without a build step in recent versions; if it
        # cannot, this run says so instead of counting a silent failure.
        return ["node", "--experimental-strip-types", path]
    raise SystemExit("unknown lang " + lang)


def run_one(lang, code, task):
    ext = EXT[lang]
    with tempfile.NamedTemporaryFile("w", suffix="." + ext, delete=False) as f:
        f.write(code)
        path = f.name
    try:
        r = subprocess.run(command(lang, path), capture_output=True, text=True, timeout=60, cwd=os.path.dirname(path))
    except subprocess.TimeoutExpired:
        return False, "timed out"
    finally:
        try:
            os.unlink(path)
        except OSError:
            pass
    if r.returncode != 0:
        return False, (r.stderr or r.stdout)[-300:]
    got = r.stdout.strip()
    want = task["expected_stdout"].strip()
    if got == want:
        return True, ""
    return False, f"got {got[:120]!r} wanted {want[:120]!r}"


def prompt_for(lang, task):
    p = ""
    if lang == "midad":
        p += open(os.path.join(HERE, "PRIMER_midad.md")).read() + "\n"
    p += task["prompt"] + "\n"
    p += f"Write it in {NAME[lang]}. Print exactly what the task asks and nothing else. Return only code.\n"
    return p


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--refs", action="store_true")
    ap.add_argument("--model-cmd")
    ap.add_argument("--lang", nargs="+", default=["midad", "python", "js", "go", "ts"])
    ap.add_argument("--samples", type=int, default=1)
    ap.add_argument("--out", default=os.path.join(HERE, "results_stdout.json"))
    a = ap.parse_args()
    if not a.refs and not a.model_cmd:
        raise SystemExit("pick --refs (check the harness with reference solutions) or --model-cmd")
    results = {}
    empty = []
    for lang in a.lang:
        ok = total = 0
        detail = []
        for t in tasks:
            if a.refs:
                path = ref_path(lang, t)
                if not os.path.exists(path):
                    continue
                code = open(path).read()
                passed, why = run_one(lang, code, t)
                total += 1
            else:
                passed, why = False, ""
                for _ in range(a.samples):
                    out = subprocess.run(a.model_cmd, shell=True, input=prompt_for(lang, t), capture_output=True, text=True, timeout=600).stdout
                    passed, why = run_one(lang, strip_fences(out, lang), t)
                    total += 1
                    if not passed:
                        break
            ok += passed
            detail.append({"task": t["name"], "passed": passed, "why": why[:300]})
        results[lang] = {"passed": ok, "total": total, "detail": detail}
        print(f"{lang}: {ok}/{total} tasks fully passing")
        for d in detail:
            if not d["passed"]:
                print("   FAIL", d["task"], d["why"])
        # A language with no reference solutions checks nothing. Printing `0/0`
        # next to a real `4/4` reads like a pass, and it is not one.
        if total == 0:
            print(f"   no reference solutions for {lang} under eval/ref_stdout/{lang}/: a run that checks nothing is not a pass")
            empty.append(lang)
    json.dump(results, open(a.out, "w"), indent=1)
    if empty:
        print("languages with no references:", ", ".join(empty))
        sys.exit(1)


main()
