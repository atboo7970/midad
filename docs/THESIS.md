# Thesis

## Thesis: the criterion moves
Languages are chosen for what a team can read, review and keep. Markdown states the
criterion it inherited: "Readability, however, is emphasized above all else" [2].
When a model writes the code, that reader changes: a person reviewing forty
generated files does not read them, they ask what the program may do. The criterion
becomes machine verification before execution, in a form the writer can act on.

No mainstream language was designed for that. Java tried and withdrew: JEP 411
deprecated the Security Manager for removal in Java 17 as "unwieldy, slow, and
falling out of favor" [3], a policy for a whole application, not a manifest for one
file. WASI put it below the language, where a module "starts with no ambient
authority and can only do what the host explicitly grants" [4], and the program
does not know it exists.

midad puts it in the file. `permissions:` is frontmatter in the same document as the
code; the checker compares a literal target before the program runs, the interpreter
re-checks the resolved path at the call, and the refusal names the grant and the
target:

    × E0300: `db.open` on "other.db" is not permitted: missing `db` permission

That sentence is the thesis: written for a reader who cannot read the program, and
repairable by a machine, because it says what to add, where a container answers
"permission denied" with no list.

## Antithesis: five ways this loses
1. **Models close the gap without us.** A model gets better at the languages it was
   trained on every quarter, at no cost to midad. This project is four days old, has
   no external users yet, and no model has seen it, so every program needs a brief
   first [6]. If TypeScript's first-pass rate rises until compiler errors are rare, a
   language built around them solves last year's problem.
2. **The boundary is moving out of the language.** WASI's rule [4] is `permissions:`
   one layer down, for every language that compiles to Wasm; Deno ships the runtime
   half today [3]; Mastra ships sandboxes, says `LocalSandbox` "isn't isolated or
   secure", and Pydantic AI ships microVMs [6]. If the platform owns the grant, the
   frontmatter is a duplicate that drifts.
3. **Languages win through a platform.** 97% of Docker's engine is Go, 96% of VS Code
   is TypeScript, 66% of PyTorch is Python [2], and each had one thing that could not
   be had elsewhere. midad has none: no editor beyond syntax colouring, no registry
   with content, no cloud, no framework anyone needs.
4. **One author against vendors that ship.** Spring "came into being in 2003" [2];
   JetBrains ships Koog with A2A, persistence and tracing; Spring ships Spring AI Agent
   at 0.8.0 with checkpointing and A2A. midad has no provider, no streaming, no
   checkpointing, no support [6].
5. **Adoption is distribution, not merit.** Four days with no external users is not a
   curve; the language that wins is the one already installed.

What would make midad irrelevant within two years: a static per-file manifest in a
mainstream runtime; WASI grants as the default deployment boundary; first-pass rates
near 95% on TypeScript and Java; or per-tool permissioning standardised by MCP hosts.

## Synthesis: the version that survives
What survives is smaller than "midad is the future": one step, one file, one grant list.
The grant exists. The step, callable from outside midad and refused when it exceeds the
list, does not. Four conditions, each with a signal and a failing number.

**C1. A model writes midad as well as it writes what it was trained on, on programs
rather than toy functions.** Signal: first-pass correctness on the T2 tier of the eval
in AGENTS.md, 20 whole programs, 3 writers, 50 attempts per arm, brief frozen and
hashed. Failing: over 10 points below TypeScript, or more iterations to green than
Java.

**C2. The refusal pays for itself.** Signal: the silent-wrong rate on T2, and the share
of programs that refuse an action they were not granted. Failing: midad's silent-wrong
rate is not lower than TypeScript's, or a correct program costs more iterations than
the same program in TypeScript.

**C3. Someone outside midad calls a step.** Signal: one non-midad caller, an MCP host or
a CI job or one of the five frameworks, running a midad step on every merge, with a
checkpoint row in SQLite and a resume after `kill -9`. Failing: at 1.0 there is no such
caller, or no provider behind `ai:intent`, which today runs only its `fallback:` [1].

**C4. Distribution without beating anyone.** Agents already run in three places midad can
enter without a language decision: MCP tool servers, where a file is one tool; CI, where
a step runs a model-written program on every merge; and the frameworks' tool steps, where
the framework keeps the graph and midad owns a file. Signal: repositories running `midad
run` in CI, and crates.io downloads per month, which start near zero [5]. Failing: three
months after the step primitive ships, no repository outside midadlang runs a midad step,
and downloads stay under 1,000.

C1 and C2 are answered by a harness that exists and cost a weekend; if they fail, the
thesis is dead and these docs should say so. C3 and C4 need the smallest thing the
project could ship: a provider behind `ai:intent`, a JSON-in and JSON-out step, a
checkpoint row on SQLite.

If only C1 holds, midad is a well-documented language nobody uses; if both hold and C4
produces external callers, it is the contract layer for agent steps, a real thing to be
and not what the ambition says. That is the version that survives, smaller than the
ambition on purpose: a plan that needs the industry to change how it picks languages is
not a plan.

## Sources
[1] This tree: SPEC.md section 5, docs/SECURITY.md, docs/DIAGNOSTICS.md, docs/LIMITS.md
[2] Markdown daringfireball.net/projects/markdown/syntax ; Go FAQ go.dev/doc/faq ; GitHub language stats api.github.com/repos/{moby/moby,microsoft/vscode,pytorch/pytorch}/languages ; Spring overview docs.spring.io/spring-framework/reference/overview.html
[3] JEP 411 openjdk.org/jeps/411 ; Deno permissions docs.deno.com/runtime/fundamentals/security/
[4] WASI wasi.dev
[5] crates.io `midad` (created 2026-12-04) and api.github.com/repos/midadlang/midad, both read 2026-12-07
[6] docs/AGENTS.md: framework sources, the pilot table and its caveats
