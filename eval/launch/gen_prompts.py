#!/usr/bin/env python3
"""Generate the frozen prompts, one file per (model, language).

The prompt for every language is task_prompt.txt with {LANG} replaced. The
prompt for midad is docs/LLM-BRIEF.md (the language's own brief for models,
verbatim) followed by the same task text. That asymmetry is pre-registered:
no model has midad in its training data.

    python3 eval/launch/gen_prompts.py

It refuses to run if the brief has changed since it was frozen.
"""
import argparse
import hashlib
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(HERE))
BRIEF = os.path.join(REPO, "docs", "LLM-BRIEF.md")
FROZEN_FILE = "frozen.sha256"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--template", default="task_prompt.txt")
    ap.add_argument("--out", default="prompts")
    ap.add_argument("--frozen", default="frozen.sha256")
    a = ap.parse_args()
    task = json.load(open(os.path.join(HERE, "task.json")))
    template = open(os.path.join(HERE, a.template)).read()
    brief = open(BRIEF).read()
    frozen = open(os.path.join(HERE, a.frozen)).read().split()[0]
    got = hashlib.sha256(brief.encode()).hexdigest()
    if got != frozen:
        sys.exit(
            "docs/LLM-BRIEF.md changed since the pre-registration was frozen:\n"
            f"  frozen {frozen}\n  now    {got}\n"
            "The eval is frozen; do not edit the brief until the result is published."
        )
    for model in task["models"]:
        outdir = os.path.join(HERE, a.out, model["id"])
        os.makedirs(outdir, exist_ok=True)
        for lang in task["languages"]:
            text = template.replace("{LANG}", task["language_names"][lang])
            if lang == "midad":
                text = brief + "\n---\n\n" + text
            path = os.path.join(outdir, lang + ".txt")
            with open(path, "w") as f:
                f.write(text)
            print(f"{model['id']}/{lang}.txt  {len(text)} bytes  sha256 {hashlib.sha256(text.encode()).hexdigest()[:16]}")


main()
