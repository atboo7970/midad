#!/usr/bin/env python3
"""The measurement page, and the ratio gate.

Times are what a reader wants. The gate never uses them: it uses ratios measured
in the same run, midad over Go and midad over Node, so a slower or faster
machine moves both sides of the ratio together and cancels out. Absolute
numbers go in the report; a ratio more than 3% worse than the committed ratio
fails the gate.

Every number here comes from this run or from a file in this commit. Nothing is
typed in by hand.

  python3 bench/measure.py --report measurements.md      # the page, one run
  python3 bench/measure.py --check                       # the gate, for CI
  python3 bench/measure.py --write-baseline              # refresh the ratios

The suite runs every workload in midad, Go and Node on this machine in one
session (bench/suite.py). If Go or Node is missing, both modes fail: a gate that
skips the comparison quietly is a gate that reports success it never measured.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASELINE = os.path.join(ROOT, "bench", "baseline-ratios.json")
SCORE = os.path.join(ROOT, "docs", "READINESS-SCORE.md")
REVIEW = os.path.join(ROOT, "docs", "REVIEW.md")
MIDAD = os.path.join(ROOT, "target", "release", "midad")

# The fixed set the gate compares. A workload added here has no baseline until
# the baseline is refreshed, and that is an error, not a silent pass.
LANGS = ("go", "node")
COLUMN = "native"
GATE_PCT = 3.0
# A ratio built from a run whose own spread is wider than this cannot be gated:
# the noise is bigger than the gate. That is a failure, not a skip.
MAX_SPREAD_PCT = 10.0


def die(msg):
    sys.stderr.write("measure: %s\n" % msg)
    raise SystemExit(2)


def require_toolchains():
    missing = [t for t in ("go", "node") if not shutil.which(t)]
    if missing:
        die("missing toolchain on PATH: %s. The comparison needs both Go and Node "
            "in the same run; refusing to report a ratio that was not measured." % ", ".join(missing))


def run_suite(reps, only):
    require_toolchains()
    out = tempfile.mktemp(suffix=".json")
    cmd = [sys.executable, os.path.join(ROOT, "bench", "suite.py"), "--json", out, "--reps", str(reps)]
    for name in only or []:
        cmd += ["--only", name]
    proc = subprocess.run(cmd, cwd=ROOT)
    if proc.returncode != 0 or not os.path.exists(out):
        die("bench/suite.py did not produce a record (exit %d)" % proc.returncode)
    with open(out) as f:
        return json.load(f)


def ratios(record):
    """midad over Go, midad over Node, per workload. Higher is slower."""
    out, absent = {}, []
    for name in sorted(record["workloads"]):
        runs = record["workloads"][name]["runs"]
        for lang in LANGS:
            if COLUMN not in runs or lang not in runs:
                absent.append("%s/%s" % (name, lang))
                continue
            out["%s/%s" % (name, lang)] = runs[COLUMN]["median_ms"] / runs[lang]["median_ms"]
    if absent:
        die("no measurement for %s. Go and Node must both run for every workload; "
            "refusing to gate on a partial set." % ", ".join(absent))
    return out


def noisy(record):
    """Ratios whose two sides were measured too loosely to gate on."""
    out = []
    for name in sorted(record["workloads"]):
        runs = record["workloads"][name]["runs"]
        for lang in (COLUMN,) + LANGS:
            if lang in runs and runs[lang]["spread_pct"] > MAX_SPREAD_PCT:
                out.append(("%s/%s" % (name, lang), runs[lang]["spread_pct"]))
    return out


def load_baseline():
    if not os.path.exists(BASELINE):
        die("no committed baseline at %s. Run --write-baseline once, on a quiet machine, "
            "and commit it." % os.path.relpath(BASELINE, ROOT))
    with open(BASELINE) as f:
        return json.load(f)


def compare(current, baseline):
    base = baseline["ratios"]
    worse, missing, new = [], [], []
    for key, value in sorted(current.items()):
        if key not in base:
            new.append(key)
            continue
        limit = base[key] * (1 + GATE_PCT / 100.0)
        if value > limit:
            worse.append((key, base[key], value, (value / base[key] - 1) * 100))
    for key in sorted(base):
        if key not in current:
            missing.append(key)
    return worse, missing, new


def readme_numbers():
    """Test count and readiness score, read from the generated page in this commit."""
    numbers = {}
    if os.path.exists(SCORE):
        text = open(SCORE).read()
        m = re.search(r"\|\s*suite size\s*\|\s*(\d+) tests in (\d+) integration files", text)
        if m:
            numbers["tests"] = int(m.group(1))
            numbers["test_files"] = int(m.group(2))
        m = re.search(r"^total\s+([\d.]+) of 100", text, re.M)
        if m:
            numbers["readiness"] = float(m.group(1))
    return numbers


def findings():
    """Open and closed findings from the review's own summary table."""
    out = {"found": 0, "fixed": 0, "open": 0}
    if not os.path.exists(REVIEW):
        return out
    text = open(REVIEW).read()
    for line in text.splitlines():
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) == 4 and cells[0].lower() in ("critical", "high", "medium", "low", "total"):
            try:
                nums = [int(c) for c in cells[1:]]
            except ValueError:
                continue
            for key, value in zip(("found", "fixed", "open"), nums):
                out[key] += value
    return out


def spec_coverage():
    """Builtins named by at least one test, out of the builtins the binary lists."""
    if not os.path.exists(MIDAD):
        return None
    spec = subprocess.run([MIDAD, "spec"], capture_output=True, text=True)
    if spec.returncode != 0:
        return None
    names = re.findall(r"^  ([a-z_][a-z0-9_]*)\([^)]*\)", spec.stdout, re.M)
    if not names:
        return None
    tests = ""
    for base, _dirs, files in os.walk(os.path.join(ROOT, "crates")):
        if os.sep + "tests" not in base:
            continue
        for name in files:
            if name.endswith(".rs"):
                tests += open(os.path.join(base, name), errors="ignore").read()
    covered = [n for n in names if re.search(r"\b%s\b" % re.escape(n), tests)]
    return {"covered": len(covered), "total": len(names)}


def table(record, current, baseline):
    base = (baseline or {}).get("ratios", {})
    lines = ["| workload | midad (native) | Go | Node | midad/Go | midad/Node | vs baseline |",
             "| --- | ---: | ---: | ---: | ---: | ---: | --- |"]
    for name in sorted(record["workloads"]):
        runs = record["workloads"][name]["runs"]
        if COLUMN not in runs:
            continue
        def ms(lang):
            return ("%.1f ms" % runs[lang]["median_ms"]) if lang in runs else "n/a"
        rg, rn = current.get("%s/go" % name), current.get("%s/node" % name)
        marks = []
        for lang, ratio in (("go", rg), ("node", rn)):
            key = "%s/%s" % (name, lang)
            if ratio is None:
                marks.append("%s not measured" % lang)
            elif key in base:
                delta = (ratio / base[key] - 1) * 100
                marks.append("%s %+.1f%%" % (lang, delta))
            else:
                marks.append("%s new" % lang)
        lines.append("| %s | %s | %s | %s | %s | %s | %s |" % (
            name, ms(COLUMN), ms("go"), ms("node"),
            ("%.2f" % rg) if rg else "n/a", ("%.2f" % rn) if rn else "n/a",
            ", ".join(marks)))
    return "\n".join(lines)


def report(record, current, baseline, commit):
    nums = readme_numbers()
    found = findings()
    cov = spec_coverage()
    head = []
    head.append("# Measurements")
    head.append("")
    head.append("Generated by `bench/measure.py` from commit `%s`, one machine, one session, "
                "%d timed runs per implementation, median reported. Go and Node ran in the "
                "same job as midad." % (commit, record.get("reps", 0)))
    head.append("")
    head.append("| | |")
    head.append("| --- | --- |")
    head.append("| CPU count | %s |" % record.get("cpu_count", "?"))
    if "tests" in nums:
        head.append("| Tests | %d in %d integration files |" % (nums["tests"], nums["test_files"]))
    if cov:
        head.append("| Builtins named by a test | %d of %d |" % (cov["covered"], cov["total"]))
    if "readiness" in nums:
        head.append("| Readiness score | %.2f of 100 |" % nums["readiness"])
    head.append("| Review findings | %d found, %d fixed, %d open |" % (found["found"], found["fixed"], found["open"]))
    head.append("")
    head.append(table(record, current, baseline))
    head.append("")
    worse, missing, new = compare(current, baseline)
    if worse:
        head.append("## Slower than the committed baseline, past the %g%% gate" % GATE_PCT)
        head.append("")
        for key, base, now, pct in worse:
            head.append("- `%s`: %.2f -> %.2f (%+.1f%%)" % (key, base, now, pct))
    else:
        head.append("No workload is more than %g%% slower than the committed baseline." % GATE_PCT)
    wide = noisy(record)
    if wide:
        head.append("")
        head.append("Measured too loosely to gate on this run (spread over %g%%): %s."
                    % (MAX_SPREAD_PCT, ", ".join("`%s` %.1f%%" % w for w in wide)))
    if missing or new:
        head.append("")
        head.append("The fixed set changed: %s. Refresh the baseline deliberately, in its own commit."
                    % ", ".join(missing + new))
    head.append("")
    head.append("Ratios are midad over the other language: below 1.00 is faster. The gate reads only "
                "these, because both sides are measured on the same machine in the same run.")
    return "\n".join(head) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--report", metavar="PATH", help="write the one-page report here")
    ap.add_argument("--check", action="store_true", help="fail if a ratio regressed past the gate")
    ap.add_argument("--write-baseline", action="store_true", help="replace the committed ratios with this run's")
    ap.add_argument("--reps", type=int, default=3)
    ap.add_argument("--only", action="append")
    ap.add_argument("--from-record", metavar="PATH", help="use a suite record already on disk instead of running it")
    args = ap.parse_args()
    if not (args.report or args.check or args.write_baseline):
        ap.error("choose --report, --check or --write-baseline")

    if args.from_record:
        with open(args.from_record) as f:
            record = json.load(f)
        require_toolchains()
    else:
        record = run_suite(args.reps, args.only)
    current = ratios(record)
    baseline = None if args.write_baseline else load_baseline()

    if args.write_baseline:
        commit = subprocess.run(["git", "-C", ROOT, "rev-parse", "--short", "HEAD"],
                                capture_output=True, text=True).stdout.strip()
        payload = {
            "note": "Ratios, not times: midad over Go and midad over Node, measured in one run on one "
                    "machine. The gate compares against these; absolute times live in the report.",
            "gate_pct": GATE_PCT,
            "column": COLUMN,
            "commit": commit,
            "ratios": {k: round(v, 4) for k, v in sorted(current.items())},
        }
        with open(BASELINE, "w") as f:
            json.dump(payload, f, indent=2, sort_keys=True)
            f.write("\n")
        baseline = payload
        print("wrote %s with %d ratios" % (os.path.relpath(BASELINE, ROOT), len(current)))

    if args.report:
        commit = subprocess.run(["git", "-C", ROOT, "rev-parse", "--short", "HEAD"],
                                capture_output=True, text=True).stdout.strip()
        text = report(record, current, baseline, commit)
        with open(args.report, "w") as f:
            f.write(text)
        print("wrote %s" % args.report)

    if args.check:
        wide = noisy(record)
        if wide:
            for key, spread in wide:
                print("NOISY %s: spread %.1f%% over %d runs" % (key, spread, record.get("reps", 0)))
            die("the measurement is too noisy to gate on (%g%% spread limit). Raise --reps."
                % MAX_SPREAD_PCT)
        worse, missing, new = compare(current, baseline)
        if missing:
            die("the baseline has ratios this run did not measure: %s" % ", ".join(missing))
        if new:
            die("the baseline has no ratio for %s. Run --write-baseline and commit it." % ", ".join(new))
        if worse:
            for key, base, now, pct in worse:
                print("SLOWER %s: %.2f -> %.2f (%+.1f%%)" % (key, base, now, pct))
            die("%d workload(s) more than %g%% slower than the committed baseline" % (len(worse), GATE_PCT))
        print("ratios within %g%% of the committed baseline (%d workloads, midad/%s)"
              % (GATE_PCT, len(current) // len(LANGS), "/".join(LANGS)))


if __name__ == "__main__":
    main()
