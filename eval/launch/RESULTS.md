# First-try result: 3 models, 4 languages, one task

Two runs. Run 1 is what the frozen pre-registration produced. Run 2 repeats it
after fixing the two defects run 1 exposed. Both tables are reported; neither is
edited.

Pre-registration: `PREREGISTRATION.md`, commit `110c39d`, amended in `ac0f18a`
(before run 1) and in `45ef228` (before any run-2 cell was counted). Raw replies:
`responses/` for run 1, `responses2/` for run 2. Extracted programs: `code/`.
Machine records: `results.json`, `results2.json`.

## Run 1, as measured

Frozen brief, single-fence capture.

| model (duck.ai, signed out) | midad | Python | Go | TypeScript |
| --- | --- | --- | --- | --- |
| GPT-6 Luna | fail check | pass | pass | pass |
| Claude Haiku 5.5 | fail check | pass | pass | pass |
| Mistral Small 4 | fail check | pass | pass | pass |

midad 0/3, Python 3/3, Go 3/3, TypeScript 3/3. No cell was a refusal or a
question.

Run 1 hit one defect: `docs/LLM-BRIEF.md` never printed the frontmatter block.
It said a program "must start with YAML frontmatter that declares the format
version" and pointed at `brief/evens.md`, a file a model reading a pasted brief
does not have. All three midad misses were at line 1, and the three models
invented three different wrong shapes (`format: midad` / `version: 1`;
`midad: 1`; `format: midad/1`). The language was never reached.

## Run 2, after the two fixes

The brief now prints the exact frontmatter bytes. The capture asks for the file
inside a tilde fence between `FILE-BEGIN` and `FILE-END`, identically for all
four languages, because a Markdown-rendering chat UI otherwise renders a midad
program instead of showing it and collapses leading whitespace outside a code
block.

| model (duck.ai, signed out) | midad | Python | Go | TypeScript |
| --- | --- | --- | --- | --- |
| GPT-6 Luna | **pass** | pass | pass | pass |
| Claude Haiku 5.5 | fail check | pass | pass | pass |
| Mistral Small 4 | not counted | pass | pass | pass |

midad 1/3 counted, Python 3/3, Go 3/3, TypeScript 3/3.

**GPT-6 Luna passed midad first try.** Correct frontmatter, correct tie-break,
byte-identical output, on one attempt, with no compiler feedback. That is the
claim this eval exists to test and it held for one model.

**Claude Haiku 5.5 failed on real code**, not on line 1: `words = push(words,
...)`, when `push` changes its argument in place and answers nothing. The
checker caught it with a message naming the fix, which is the language doing
what the hypothesis says it does, one step too late for the first attempt.

**Mistral Small 4 is not counted.** Its frontmatter was correct, but the model
ignored the fence instruction and returned the file as bare Markdown, and the
interface rendered the closing `---` of the frontmatter as a horizontal rule and
dropped it from the text. The cell cannot be scored without editing the model's
output, which the rule forbids. It is reported as a capture loss, not a failure.

## What the one real midad failure actually looked like

Claude Haiku 5.5 wrote a program that looks right and is not. It used `push` as
if it returned the list:

```
words = push(words, clean(str(w)));
```

`push` changes its first argument in place and answers nothing, so that line has
no value to assign. `midad check` rejected it and named the fix in its message:
"write `push(...)` as a statement of its own instead of `x = push(...)`".

That is the honest shape of what this eval measures. It is not that midad is
easier to guess. It is that when a model guesses wrong, midad's checker tells it
what is wrong, in words, on the first run. A first attempt is scored before that
help arrives, so the help does not count here; it is what makes the second
attempt cheap, and it is the thing no other language in this table did for its
own failures.

## The sentence a skeptic needs, above both tables

The midad prompt carries `docs/LLM-BRIEF.md` verbatim; the Python, Go and
TypeScript prompts carry the task alone. The asymmetry favours midad, it is the
honest condition (no model has midad in training), and in run 1 it did not help.

## What these runs do not show

- **n = 3 models, one attempt per cell.** Counts, not rates.
- **No frontier API models.** No provider key exists in this environment.
- **`chatgpt-web` never ran.** chatgpt.com answered one throwaway probe and then
  required sign-in. Missing, not failed, in both runs.
- **The two secondary duck.ai cells did not run** (`gpt-oss 120B`,
  `gemma-4 31B`).
- **A consumer chat interface is not an API.** Unpinned model versions, hidden
  system prompts, and a Markdown renderer between the model and the scorer. Two
  run-2 midad captures were damaged by that renderer; one was recovered by the
  tilde fence, one was not.
- **One task, 30 lines.** Nothing here speaks to a 300-line program.

## Where this lives

Permanent home: **https://github.com/midadlang/midad/tree/eval/preregistration-first-try**
The repository moved from `mdexec/midad` to the `midadlang` organisation on
6 December 2026; the old URL redirects, but the one above is the permanent one.

Raw replies are in `responses/` (run 1) and `responses2/` (run 2); extracted
programs in `code/`; machine records in `results.json` and `results2.json`.

## What to do next

1. Land the brief fix. It is one block and it changed a 0/3 into a 1/3.
2. Run the same two arms through an API when a key exists: no renderer, pinned
   model, one call per cell. That is the version to publish.
3. If a chat UI is the only surface available, keep the tilde fence and check
   every midad capture for a surviving closing `---` before scoring.
