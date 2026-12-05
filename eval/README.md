# The eval: first-try success, measured

Two harnesses live here. Only one is the measure.

## The contract: whole program, stdout only (current)

`run_stdout.py` asks a model for a complete program, runs it, and compares what
it prints. Every language is treated the same way: no wrapper is generated, no
signature is imposed, and the only thing that counts is stdout. Tasks are frozen
in `tasks_stdout.json`; reference solutions live in `ref_stdout/<lang>/`.

    python3 eval/run_stdout.py --refs --lang midad
    python3 eval/run_stdout.py --model-cmd 'some-llm-cli' --lang midad python js go ts

`--model-cmd` receives one prompt on stdin and prints code on stdout. Nothing is
retried: one sample per (task, language) is first-try success or it is not.

Why this contract: a model writing Go writes a `package main` with its own
`main`, a model writing Python writes a script, and a model writing midad writes
a Markdown file with an `exec` block. Wrapping each of those in a generated
signature harness is the harness author's work, not the model's, and it hides the
mistakes that matter (a program that does not run, a program that prints the
wrong thing, a program that needs a build step nobody mentioned).

## Retired: the function-signature contract

`run.py` with `tasks.json` and `ref/` asked for a function named `solve` with a
fixed signature and called it from generated code. It is kept for history and is
**not** the measure. It could not cover Go (typed signatures per task) or
TypeScript (runner choice) without per-language wrapper plumbing, so it compared
three languages and called it a comparison. Its last honest numbers: midad 20/20,
python 20/20, with the two midad references fixed to use `idiv` for integer
division.

One lesson from retiring it: a self-check that reports `0/0 tasks passing` for a
language it could not find references for reads exactly like a pass. Both
harnesses now exit 1 and say so.
