# How to run this eval

Everything is frozen in `PREREGISTRATION.md`. This file is the protocol, so a
run can be repeated by a person or replaced by an API without changing the
measure.

## 1. Generate the prompts

    python3 eval/launch/gen_prompts.py

Writes `prompts/<model>/<lang>.txt`. It exits non-zero if `docs/LLM-BRIEF.md` no
longer matches `frozen.sha256`.

## 2. Ask each model, once per language

For each cell, in a **fresh chat**:

1. open the model's interface and select the model named in `task.json`;
2. paste the whole contents of `prompts/<model>/<lang>.txt` as the single
   message, and send it once;
3. when the reply is finished, save the reply text verbatim to
   `responses/<model>/<lang>.txt` (the raw text, code fences and prose
   included);
4. do not send a second message, do not re-ask, do not fix the code, do not
   open another chat for the same cell.

If the interface refuses, hits a limit, or returns nothing, save what it said
into the same file. That is a failure and it is part of the result.

With an API instead of a browser, the same thing is one call per cell: the
prompt file as the whole user message, one sample, response saved to the same
path. No system prompt of your own, no retries, no temperature tuning beyond
the provider default.

## 3. Score

    python3 eval/launch/score.py            # every model in task.json
    python3 eval/launch/score.py --refs     # harness self-check, should be Y/Y everywhere

Writes `code/<model>/<lang>.<ext>`, `results.json` and prints the table. It
needs `midad` on PATH or `MIDAD=/path/to/midad`, plus `python3`, `go` and
`node` with type stripping (`tsc` for the check stage).

## 4. Publish

`results.json` is the record. Every transcript in `responses/` is published with
it, unchanged, including the ones that failed. `RESULTS.md` is the written
summary and must match `results.json` cell for cell.
