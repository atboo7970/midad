# LLM-friendliness evaluation

Status: harness and task set exist; **no LLM was run**, so there are no
first-try success numbers.

- `eval/tasks.json`: 20 small function tasks, 63 hidden tests.
- `eval/ref/`: reference solutions in mdx (20) and Python (20). `python3 eval/run.py --refs --lang mdx python` passes 20/20 for both, which only shows the tasks are solvable in each language.
- `eval/run.py --model-cmd CMD --lang mdx python js`: CMD gets the prompt on stdin and prints code. One sample per task and language counts as first try.
- mdx prompts include `eval/PRIMER_mdx.md`, because no model has seen mdx in training. Compare with that handicap in mind, and also run mdx without the primer to see the cost of an unknown language.
- No JavaScript reference solutions yet; the JS path of the harness is untested.
- 20 tasks is a small sample; report counts, not just percentages.
