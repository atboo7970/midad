# Pre-registration: does a model write midad right the first time?

Frozen before any model was asked to write anything. The commit this file was
added in is the timestamp; the hashes at the bottom pin the exact bytes that
were used, so a later edit to the task, the prompt or the brief cannot explain a
better number.

## The question

midad is a small language that checks more than the languages around it. The
claim this eval exists to test is narrow:

> Given the same small program to write, a model produces a correct program on
> the first attempt more often in midad than in Python, Go or TypeScript.

Speed is not part of it. midad is slower than Go and slower than Node on the
interpreter, and nothing here is a speed number.

## What is measured

One task, four languages, several models, one attempt each. For every
(model, language) cell:

1. the frozen prompt in `prompts/<model>/<lang>.txt` is sent once, in a fresh
   chat;
2. the reply is saved verbatim as `responses/<model>/<lang>.txt`;
3. the code is extracted by the rule below, with no edits;
4. two stages are recorded:
   - **checks**: the language's own checker accepts the file
     (`midad check`, `python3 -m py_compile`, `go vet`, `tsc --noEmit`);
   - **correct**: the program runs and its stdout equals the expected output
     byte for byte, with trailing whitespace stripped at both ends.
5. everything else, a refusal, no code, a crash, different output, is a
   failure, recorded with its reason and the full reply kept.

**First attempt** means one prompt and one reply per cell. No follow-up
messages, no compiler error shown back to the model, no repairs, no retries, no
best-of-n. A cell that fails stays failed.

### Extraction rule

Fixed per language, before any run:

- **midad**: the reply is the file. One outer fence is removed if the whole
  reply is wrapped in one. If the reply still does not begin at its frontmatter,
  the lines before the first line that is exactly `---` are dropped, because a
  midad program starts there. Nothing else is changed.
- **python, go, ts**: the contents of the first fenced block, or the whole reply
  if it has none.

No imports are added, no signature is wrapped, no compiler error is fed back,
and no whitespace is touched beyond a trailing newline.

## The task

The prompt is `task_prompt.txt` with `{LANG}` replaced. In full:

> Write a complete, runnable program in {LANG} that prints a report about this
> sentence:
>
> The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A
> quick fox is a happy fox.
>
> Definitions:
> 1. The sentence is split into words on single spaces.
> 2. Any leading or trailing '.' ',' or ';' characters are removed from each
>    word.
> 3. Words are compared and printed in lowercase.
> 4. The report is exactly these lines and nothing else:
>    words <how many words there are>
>    distinct <how many different words there are>
>    top <word> <count>
>    with one "top" line for each of the three most frequent words, most
>    frequent first, ties broken alphabetically (a before b). If there are fewer
>    than three different words, print one "top" line for each of them.
>
> The sentence must be a literal inside the program: do not read standard
> input, a file, or the network.
>
> Return only the code, with no explanation and no example output.

Chosen because it is a standard small program (a word-frequency report), solved
by string handling, a map, sorting and formatted output in all four languages,
and long enough that a first-try pass is a real signal rather than a coin flip.
The tie-break rule is deliberate: a program that sorts by count and ignores the
alphabetical rule prints a different answer, so the task measures care and not
just syntax.

Expected stdout, computed independently in Python before any model ran and
produced identically by the four reference solutions in `ref/`:

```
words 22
distinct 13
top fox 4
top the 4
top a 2
```

## The prompt asymmetry, stated up front

No model has midad in its training data. Handing midad a task with no
documentation would measure whether the model has seen the language, not
whether the language is easy to write. So:

- **midad**: the prompt is `docs/LLM-BRIEF.md` from this repository, verbatim,
  then a separator, then the task text. That brief is the language's own brief
  for models and was not written or edited for this eval.
- **Python, Go, TypeScript**: the task text alone. No documentation, no primer.

The asymmetry favours midad, which is why it is written down here. It is also
the honest framing: someone adopting midad reads a brief once; someone writing
Python already knows Python. A second arm with midad and no brief would price
the handicap; it is optional, below, and is not part of the headline.

## The models

Consumer chat interfaces, signed out, used the way a person would use them:

| cell | interface | model, as the interface names it |
| --- | --- | --- |
| `chatgpt-web` | chatgpt.com | default model served to a signed-out session |
| `gpt-6-luna` | duck.ai | GPT-6 Luna |
| `claude-haiku-5.5` | duck.ai | Claude Haiku 5.5 |
| `mistral-small-4` | duck.ai | Mistral Small 4 |

Secondary cells, run only if the anonymous interface allows, reported
separately and never mixed into the table above: `gpt-oss-120b` and
`gemma-4-31b`, both on duck.ai.

Why these: they are the models reachable with no API key and no account. No
provider API key exists in this environment, and creating accounts to get one
was out of scope for this task. That limitation is real and is repeated
wherever the result is published.

## What this design cannot show

- **n = 1 per cell.** Sixteen runs cannot separate a 60% model from a 90% model.
  Counts are reported, not rates, and no cell is a percentage.
- **A chat interface is not an API.** Hidden system prompts, product-side
  changes and version drift are uncontrolled; the model is whatever the product
  served at the time, recorded from the interface where it says so.
- **One task, one length.** A 30-line task says nothing about a 300-line
  program.
- **The brief carries weight.** Its gaps are part of the result, not noise to be
  tuned away.
- **The references were written by the agent that ran this**, having read the
  brief. They prove the task is solvable in all four languages and nothing more.

## Pre-committed analysis

- Report a table of model × language with `checks` and `correct` per cell, plus
  the reason for every miss.
- Publish every transcript, refusals and bad code included.
- **If midad does not win, that is the result.** A run that contradicts the
  hypothesis is published unchanged and the launch copy must not claim
  otherwise.
- No prompt tuning after the first run. A failure caused by the brief is
  reported as a brief defect with the exact line that misled, and the brief is
  not edited until the result is published.

## Frozen inputs

See `frozen.sha256` for the digests of `task.json`, `task_prompt.txt` and
`docs/LLM-BRIEF.md` as used. `gen_prompts.py` refuses to generate prompts if the
brief no longer matches.

## Amendment 1, before the first cell was run

One line of the prompt changed before any model was asked to do the task:
"Return only the code, with no explanation and no example output" became
"Return only the code, inside a single fenced code block, with no explanation
and no example output."

Why: while probing the interfaces (two throwaway messages, neither of them a
cell of this eval, one of which was never answered), duck.ai was found to strip
leading whitespace from any answer that is not in a fenced code block. A model
that answered with raw indented Python would have failed on the interface's
rendering rather than on its own code, and that would have hurt Python only,
because Python is the only one of the four languages whose semantics depend on
indentation. Asking every model for one fenced block, identically in all four
languages, removes that artefact. It is not tuning towards midad: it applies to
every cell and it asks for the same thing of every model.

Nothing else changed. The task, the expected output, the scoring rule, the
extraction rule and the model list are as registered above.

## Amendment 2, before any cell of run 2 was run

Run 1 is recorded in commit `1915f09` and is not changed by this amendment. Run
2 repeats the same task, the same scoring rule, the same expected output and the
same models. Exactly two things changed, both before the first run-2 cell:

1. **The brief.** `docs/LLM-BRIEF.md` now prints the frontmatter block verbatim,
   as the actual first bytes of a file, with the real field names. Before this,
   the brief said only that a program "must start with YAML frontmatter that
   declares the format version" and pointed at `brief/evens.md`, a file a model
   reading a pasted brief does not have. All three run-1 midad misses were at
   line 1 because of that. Nothing else in the brief was rewritten.

2. **The capture.** The last line of the prompt no longer asks for a fenced code
   block. Every language, identically, is asked to write the complete file
   between a line reading exactly `FILE-BEGIN` and a line reading exactly
   `FILE-END`, with nothing outside those two lines. Reason: a midad program is
   itself fenced Markdown, so a chat interface that renders Markdown renders the
   program instead of showing it. Run 1 lost one `exec` fence tag and had
   underscores escaped, in the midad cell only. Sentinels remove that, and the
   instruction is the same shape for all four languages, so it cannot favour one.

Extraction for run 2: the file is whatever sits between the sentinel lines. If a
reply carries no sentinels, the run-1 extraction rule is used and the cell is
flagged `sentinel_fallback` in `results2.json`, so nothing is silently scored
under a rule that did not apply.

Frozen inputs for run 2 are in `frozen-run2.sha256`. `frozen.sha256` still holds
the run-1 digests and is what `gen_prompts.py` checks by default.

## Amendment 3, before any run-2 cell was counted

Sentinels alone were not enough, and one probe proved it. The first run-2 attempt
(gpt-6-luna, Python) came back between FILE-BEGIN and FILE-END with every line of
indentation flattened: `print(f"top {word} {count}")` arrived at column 0. That
is the interface's plain-text rendering collapsing leading whitespace, not the
model's code, and it would have failed Python and only Python. That cell is
discarded and is not in the results.

The fix, tested with one throwaway message before any cell was counted: ask for
the file inside a single fenced block whose fence is three tilde characters
(`~`). A rendered code block preserves whitespace exactly, and a tilde fence is
not terminated by the backtick fences a midad file contains. The instruction is
the same for all four languages, and the sentinel lines sit inside the block as
its first and last line.

Extraction: the file is the text between the FILE-BEGIN line and the FILE-END
line, from the rendered code block. A reply with no sentinels falls back to the
run-1 rule and is flagged `sentinel_fallback` in the results.
