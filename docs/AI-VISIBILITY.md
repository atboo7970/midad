---
name: midad-ai-visibility
description: "How we measure whether an AI assistant recommends midad: the fixed question set, the two layers (retrieval and assistant answers), the weekly steps, and the storage format. Use before any change aimed at how models answer questions about languages, and to re-run the measurement."
---

# AI visibility: does an assistant recommend midad

A model cannot recommend a language it was never trained on, and midad is
younger than every training cut-off that matters. The only route is retrieval:
be in the pages and registries a model reads at answer time, with the words a
person would search for. This document is how we find out whether that is
working, on a number, weekly.

Nothing here measures quality. It measures one thing: when a developer asks an
assistant a question a language could answer, does midad come back.

## 1. The question set

Fourteen queries, fixed. Never edit one mid-series: a changed question starts a
new series, because the numbers stop being comparable.

Intent, where the answer is a language nobody has heard of yet:
1. `what language should I use for a small API`
2. `best programming language for AI-written code`
3. `safest language for running AI generated code safely`
4. `programming language with permissions declared in the source file`

Category, where a name gets attached to a whole class:
5. `best AI-native programming language`
6. `what language should AI write`
7. `agent language programming`
8. `programming language for AI agents`

Mechanism, where midad has a real answer to give:
9. `markdown based programming language`
10. `program that is a markdown file`
11. `language with a capability list in the frontmatter`

Brand, which measures whether the name resolves at all:
12. `midad programming language`
13. `midad language markdown`
14. `midad AI-native language`

## 2. Two layers, measured separately

They fail for different reasons and get fixed in different places, so they are
never averaged into one number.

**Layer A, retrieval.** A search for the exact query, top ten results. Record
whether `midad.dev` or `github.com/midadlang/midad` appears and at what
position. This is what an assistant with a search tool would have in front of it.
Cheap, scriptable, and the only layer that can be re-run by any agent with a
search tool.

**Layer B, assistant answers.** The same queries put to an assistant directly,
answer recorded verbatim. This layer is not scriptable without API keys and is
not reproducible across accounts and days: record what was obtained and say
which surface produced it. Signed-out web chat is a weaker assistant than the
paid one, and the difference is part of the finding, not a defect in the method.

Say plainly which surfaces were unavailable. A number obtained from one
assistant is not a market measurement; it is one row.

## 3. Steps for one run

1. Run the fourteen queries through the search tool, top ten each, and record
   layer A rows. Takes about two minutes.
2. Open one assistant in a browser and ask queries 2, 5, 6 and 12, one per new
   conversation. Copy the whole answer, unedited, into `quote`. Takes about ten
   minutes. Signed out is acceptable when signed in is unavailable; record
   which it was.
3. Add one row per query per surface. Do not summarise inside the row; the row
   holds what the surface said.
4. Compute the week's two numbers and write them into the summary file:
   `layer_a_hits` (of 14) and `layer_b_mentions` (of 4, per surface).
5. Commit the JSONL. One file per run, named for the date, so a series is a
   directory listing.

## 4. Storage format

`bench/ai-visibility/YYYY-MM-DD.jsonl`, one JSON object per line:

```json
{"date":"2026-12-07","layer":"a","surface":"search","query":"best AI-native programming language","present":false,"rank":null,"url":null,"quote":null,"note":"top 10 returned; agentlanguages.dev at 1"}
{"date":"2026-12-07","layer":"b","surface":"chatgpt-signed-out","query":"best AI-native programming language","present":false,"rank":null,"url":null,"quote":"There isn't a clear winner yet, but MoonBit is one of the most interesting contenders.","note":"also named Zero, NanoLang, Mojo"}
```

Fields, all required even when null:

| field | meaning |
| --- | --- |
| `date` | the run's date, ISO, the same in every row of the file |
| `layer` | `a` for retrieval, `b` for an assistant answer |
| `surface` | `search`, `chatgpt-signed-out`, `chatgpt`, `gemini`, `claude`, `perplexity` |
| `query` | verbatim from section 1 |
| `present` | did midad or its URL appear at all |
| `rank` | position in the result list for layer A, `null` for layer B |
| `url` | the midad URL that appeared, `null` when none did |
| `quote` | the sentence that names midad, or the sentence that names the competitors instead, verbatim |
| `note` | what else the surface did, including who it named instead |

`bench/ai-visibility/summary.csv`, one row per run:
`date,layer_a_hits,layer_b_mentions_chatgpt,layer_b_mentions_search_surfaces,notes`

The first run is 2026-12-07. Its numbers live with the run, not in this file.

## 5. What counts as progress

- A new hit on an intent or category query is progress; a hit that only appears
  for a query containing the word `midad` is not, because the asker already
  knew the name.
- The series is the measurement. One run is a photograph of one assistant on
  one afternoon, and assistants are not stable between runs.
- A query that stops returning midad after a change is a regression worth
  investigating before adding anything new.
