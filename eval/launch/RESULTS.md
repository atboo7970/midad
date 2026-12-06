# First-try result: 3 models, 4 languages, one task

Status: partial run. Twelve of sixteen primary cells were run. This file reports
what came back, unchanged, including the part that contradicts the hypothesis.

Pre-registration: `PREREGISTRATION.md`, commit `110c39d` (amended in `ac0f18a`
before the first cell). Scoring rule, task, prompts and expected output were
frozen before any model was asked anything. Raw replies: `responses/<model>/`.
Extracted programs: `code/<model>/`. Machine record: `results.json`.

## The table, as measured

| model (interface) | midad | Python | Go | TypeScript |
| --- | --- | --- | --- | --- |
| GPT-6 Luna (duck.ai) | fail check | pass | pass | pass |
| Claude Haiku 5.5 (duck.ai) | fail check | pass | pass | pass |
| Mistral Small 4 (duck.ai) | fail check | pass | pass | pass |

Counts: midad 0/3, Python 3/3, Go 3/3, TypeScript 3/3. Nine of twelve cells were
correct on the first attempt; the three misses are all midad.

No cell was a refusal or a question. Every reply was code.

## The one line a skeptic needs

The midad prompt carries `docs/LLM-BRIEF.md` verbatim; the Python, Go and
TypeScript prompts carry the task alone. The asymmetry favours midad and it did
not help.

## What actually failed, and it is not the language

All three midad failures are at line 1, in the frontmatter, and all three are
different invented shapes:

| model | what it wrote | checker says |
| --- | --- | --- |
| GPT-6 Luna | `format: midad` / `version: 1` | missing `midad:` version key |
| Claude Haiku 5.5 | `midad: 1` | missing field `module` |
| Mistral Small 4 | `format: midad/1` | missing `midad:` version key |

Cause: `docs/LLM-BRIEF.md` never prints the frontmatter block. It says "it must
start with YAML frontmatter that declares the format version" and then points at
`brief/evens.md` as the example, a file a model reading a pasted brief does not
have. Three models, three guesses, three different wrong answers. The language
was never reached.

This is a documentation defect with a one-block fix, and it is the single most
valuable thing this run produced. It is reported here rather than repaired,
because the pre-registration says the brief is not edited until the result is
published.

## Diagnostic, not part of the measure

Not scored. To separate "wrong frontmatter" from "wrong program", each midad
file had its frontmatter replaced mechanically with the correct three lines and
nothing else changed, then was checked and run again:

| model | after the frontmatter is fixed |
| --- | --- |
| GPT-6 Luna | no entry point: the `exec` fence tag was lost in capture (see below) |
| Claude Haiku 5.5 | `midad check` passes; running fails: `if let` needs an option, found int |
| Mistral Small 4 | `..` is not an expression; also uses `.slice()`, which is not a builtin |

So fixing the brief would not have handed anyone a pass. The programs still had
to be right, and two of the three still were not.

## Interface caveat that hits midad hardest

These cells were run through duck.ai, which renders Markdown. A midad program is
itself fenced Markdown, so the interface renders the program instead of showing
it: nested fences, block tags and underscores do not survive intact.

Observed, and visible in `responses/`:

- GPT-6 Luna's ` ```exec ` opening fence was lost; the word `exec` arrived as
  plain text, so the file has no entry point.
- Underscores came back escaped as `\_` in the same reply (`word\_count`).

This is a capture artefact and it penalises midad specifically: Python, Go and
TypeScript programs contain no fences, so nothing about them is mangled. It is
the reason the midad numbers here should be treated as a lower bound, not as a
measurement of the language.

## What this run does not show

- **n = 3 models, 1 attempt per cell.** Not a rate. Counts only.
- **No frontier API models.** No provider key exists in this environment, so the
  cells are consumer chat interfaces, signed out, today's model, unpinned.
- **`chatgpt-web` did not run.** chatgpt.com answered one throwaway probe and
  then required sign-in for further messages. The four cells are missing, not
  failed.
- **The two secondary duck.ai cells did not run** (`gpt-oss 120B`,
  `gemma-4 31B`). They were queued behind the primary cells when the sandbox was
  reset and were not re-run.
- **One task.** A 30-line program says nothing about a 300-line one.

## What to do next

1. Put the frontmatter block in `docs/LLM-BRIEF.md`, literally, as three lines.
   One block, no prose needed.
2. Re-run the midad arm on a surface that does not render Markdown: a plain text
   API, or a paste buffer read back verbatim. The current interface cannot carry
   a midad program faithfully.
3. With an API key, run the frontier models. That is the version worth
   publishing.
