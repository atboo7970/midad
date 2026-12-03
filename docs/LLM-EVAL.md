# Can a model write midad first time? Two runs, honestly labelled

**Read this first.** The result below is one writer, ten small tasks, two
attempts, and a brief that I wrote for the occasion. The writer is the agent
that built this compiler, which is the biggest limitation of the whole thing:
see the caveats in the second run below. It is not a benchmark, not a
comparison with another language, and not evidence that midad is generally
AI-friendly. It measures one narrow thing: given the brief in
[LLM-BRIEF.md](LLM-BRIEF.md) and nothing else, can a writer produce programs
that parse, type-check and print the required output on the first try.

Result: **10 of 10 on all three stages**, first attempt, no repairs.

## Method

- `bench/llm/tasks.json` holds ten tasks. Each names an id, a prompt, and the
  exact stdout the program must print.
- `bench/llm_eval.py --dir DIR --lang midad` scores a directory of `<id>.md`
  files. Stages run in order and later stages need earlier ones: parse (the
  file loads as an midad program), type-check (the checker accepts it), run (its
  stdout equals the expected stdout byte for byte, trailing newline included).
- The same harness scores `bench/llm/ref` (my reference solutions) 10/10 and
  `bench/llm/refgo` (the same ten tasks in Go) 10/10, so a pass is not the
  harness waving everything through.
- The writer received only the brief and the task list: no reference solutions,
  no repository, no scorer. It wrote each program once and did not run anything.

## The ten tasks

`fizzbuzz`, `sum_list`, `word_count`, `map_lookup`, `function_max`,
`fib_recursive`, `json_field`, `option_default`, `string_reverse`,
`prime_count`. Between them they need a function, recursion, a `while` loop,
nested `if`, list building, list indexing, a map, `split`, `chars`, string
comparison, `json_get`, and an option returned from a function. Each solution is
10 to 25 lines.

## Second run, same tasks

The same writer ran the ten tasks again from the same brief, without opening
`bench/llm/ref/`, and the same harness scored the output:

| stage | run 1 | run 2 |
| --- | --- | --- |
| parses as an midad program | 10/10 | 10/10 |
| type-checks | 10/10 | 10/10 |
| prints the exact expected stdout | 10/10 | 10/10 |

**The caveat that matters most: both runs were written by the agent that built
the compiler.** It knows the language from the inside and has read the reference
solutions. Twenty of twenty is a self-test, not a measurement of what a fresh
model does with this brief. It shows the brief is sufficient for these ten tasks
and that nothing in the language trips a careful writer. It does not show how
often a model that has never seen midad gets a program right on the first try.

What a real measurement needs, and what is still missing:

- a writer with no access to the repository, the reference solutions or the
  compiler's source;
- a brief frozen and hashed before the run, so a later edit to the brief cannot
  explain a better score;
- several writers, several attempts per task, reported per attempt rather than
  best-of;
- the same ten tasks in a second language scored by the same harness, so a
  failure rate has something to be compared against. The `refgo` 10/10 below is
  a harness check, not a comparison: those programs were written by the same
  writer.

## What the run says, and what it does not

It says: this brief is sufficient for these ten tasks, and the language has no
construct that a competent writer gets wrong by default. Every program used the
same shape the brief describes, and the one place where the language forced a
decision (`at` returning `any`) the writer cast defensively and was right.

It does not say: that midad is easier for a model than Go or Python (no
comparison was run), that the result holds for longer programs (the tasks are
small), that it holds for another model (one model, unnamed here), or that it
holds without the brief (the brief is doing a lot of work). A run with a
weaker brief, a second model, or a 200-line program would each be a different
result and none of them has been done.

## What the writer flagged, and what changed

The writer was asked to note anything the brief left unclear. Five things came
back; four were gaps in the brief and one is a cost of the language.

1. **Option return type name.** The brief never listed the words usable in a
   signature. Fixed: a table of `number`, `float`, `string`, `boolean`, `list`,
   `map`, `option`, `result`, `any`, `void`, plus the `number?` sugar.
2. **What `get` and `json_get` return.** The brief showed the calls but not
   their result type. Fixed: both are options, stated in the table, and the
   paragraph on `any` says how to unwrap them.
3. **String escapes.** No escape table. Fixed: `\"`, `\\`, `\n`, `\t`, and
   nothing else. `\r` and `\u` are not supported.
4. **All-paths-return and nested blocks.** The brief said every path must
   return but not whether a `return` inside an `if` counts. Fixed: it does, and
   a path reaching the closing `}` without returning is the error.
5. **Casts around `at`.** Fixed in the brief, but this one is a language cost,
   not a documentation gap: see below.

Two more brief defects were found while checking the fixes, both mine: the
example used an undefined `parse` function, and it showed a one-line
`if let Ok(v) = f() { ... }`, which does not parse. midad opens a block on the
line that ends with `{` and closes it on a line of its own; one statement per
line. The brief now says so.

## The language cost: lists are untyped

`at(list, i)` returns `any`, and a list literal's element type is not tracked.
So every read from a list needs a cast before it is used as a number or a
string: `total + int(at(nums, j))`, `str(at(words, i)) == "cat"`. The checker
accepts the bare value only where `any` is allowed, which is not where it is
useful.

This is the single most common thing the writer had to work around, and it is
why `sum_list`, `word_count` and `string_reverse` carry casts that a typed
language would not need. It is recorded in [SPEC.md](../SPEC.md) section 8 as a
goal not met. Fixing it means typed collections (`list of number`, a generic
element type, or inference from the literal), which is a language change, not a
brief change.

## Reproducing it

```
python3 bench/llm_eval.py --dir bench/llm/ref --lang midad     # 10/10 reference
python3 bench/llm_eval.py --dir bench/llm/refgo --lang go    # 10/10 in Go
python3 bench/llm_eval.py --dir <writer-dir> --lang midad      # score a writer
```

The writer's files are not in the repository: they are one run's output, not a
fixture, and committing them would invite treating one pass as a standard.
