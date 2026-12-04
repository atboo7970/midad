# Job application tracker

A first real midad program: read `applications.json`, print counts by status and
the applications that need a follow-up, and compile the whole thing to a
standalone AOT binary.

```
applications.json   the data (company, role, status, applied, last_follow_up)
tracker.md          the program (compiled and interpreted from the same file)
run.sh              builds the binary and runs it with today's date
```

## Build and run

```sh
cd examples/job-tracker

# build the AOT binary (the runtime archive is outside this directory, so
# point the linker at it)
MIDAD_RT_A=$(cd ../../target/release && pwd)/libmidad_rt.a \
  ../../target/debug/midadc tracker.md report -o tracker

# run it: <today> <cutoff> as ISO dates
./tracker 2026-12-03 2026-11-03
```

```
Job application tracker - as of 2026-12-03
Applications: 4
By status: applied 2, interview 1, offer 0, rejected 1
Needs follow-up (2, no contact since 2026-11-03):
  - Supabase / Software Engineer (interview, last contact 2026-10-30)
  - Lyve / Backend Engineer (applied, last contact 2026-11-01)
```

`run.sh` does the same with the real clock and a 30-day window:

```sh
MIDADC=../../target/debug/midadc ./run.sh
```

The same program runs in the interpreter, which is useful for checking the
binary against it:

```sh
cd examples/job-tracker
cargo run -q --manifest-path ../../Cargo.toml -p midad -- run tracker.md
```

Both engines print identical output. Missing file prints
`cannot read applications.json`; an empty array prints zero counts.

## How it works

- `read_file` returns `option<string>`; `is_none` plus an early return handles
  a missing file.
- Records are read with `json_get(doc, str(i) + ".company")` and friends,
  probing record `i` until `company` is missing.
- Dates are ISO strings, so `last < cutoff` compares them correctly as text.
  The cutoff is passed in from the shell.
- The report is one string built by concatenation and returned; the AOT entry
  point's return value is what the binary prints.

## Gaps and friction hit while building this

Everything below was hit for real while writing the ~60 lines above.

1. **No way to hold a JSON array of objects.** Native lists hold numbers only
   and native maps hold `string -> number`, so the result of `json.parse`
   (objects with string fields) has no native representation. Workaround:
   address each field by dotted path (`json_get(doc, "0.company")`), which
   forces the probe-until-missing loop instead of a `for` over records.
2. **`json_get` re-parses the document on every call.** The runtime helper
   runs `serde_json::from_str` each time, so this program parses the file
   four-plus times per record. Invisible at 4 rows, quadratic at 1,000. A
   native `json.parse` that returns something walkable would fix it.
3. **No date type and no date arithmetic.** The program cannot compute "today
   minus 30 days" itself, so the cutoff is an argument supplied by the shell.
   `time.now` is interpreter-only.
4. **No string-to-number conversion.** `str(42)` works, `int("42")` does not
   exist in either engine, so a number read out of JSON (which arrives as
   text) can never be used in arithmetic.
5. **No string lists and no `split` natively.** `split` returns
   `list<string>`, which the native subset cannot represent, so line-oriented
   parsing stays interpreter-only.
6. **No `print` in native builds.** The AOT entry's return value is the only
   output, so the entire report has to be assembled into a single string by
   concatenation and there is no way to report progress.
7. **No string interpolation.** Every line is manual `+` concatenation with
   `str(...)` around each number.
8. **Records have no type.** There is no struct or record type, so each field
   is fetched by name at each use; a misspelled field name silently yields
   `""`, which is indistinguishable from an empty value.
9. **Build friction.** The AOT linker resolves `target/release/libmidad_rt.a`
   relative to the current directory, so building from this subdirectory
   fails unless `MIDAD_RT_A` is set (run.sh finds it). The runtime archive also
   has to be rebuilt after any runtime change, or the link fails with
   undefined references.
10. **Two language additions this project forced.** String ordering
    (`<`, `<=`, `>`, `>=`) and `str(number | boolean)` did not exist in either
    engine; both were added (with tests) so the tracker could compare dates
    and print counts. `str(float)` stays interpreter-only so the two engines
    cannot disagree about float text.
11. **File paths are CWD-relative.** There is no path joining or
    script-relative resolution, so the binary must be run from this directory
    (or given a path you build yourself, which needs string work the language
    is not good at yet).

What worked well: options and `if let`/`unwrap_or` for file and JSON reads,
early returns, and the fact that the same file compiles and interprets with
identical output.
