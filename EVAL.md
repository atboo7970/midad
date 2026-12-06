# LLM-friendliness evaluation

Status: the 20-task harness and its reference solutions are here. Two runs were
made on the 10-task harness in `bench/llm/` by the agent that built the compiler;
they are written up in [docs/LLM-EVAL.md](docs/LLM-EVAL.md) with their caveats.
No independent model has been run against the 20 tasks here, so there are no
first-try success numbers for them.

- `eval/tasks.json`: 20 small function tasks, 63 hidden tests.
- `eval/ref/`: reference solutions in midad (20) and Python (20). `python3 eval/run.py --refs --lang midad python` passes 20/20 for both, which only shows the tasks are solvable in each language.
- `eval/run.py --model-cmd CMD --lang midad python js`: CMD gets the prompt on stdin and prints code. One sample per task and language counts as first try.
- midad prompts include `eval/PRIMER_midad.md`, because no model has seen midad in training. Compare with that handicap in mind, and also run midad without the primer to see the cost of an unknown language.
- No JavaScript reference solutions yet; the JS path of the harness is untested.
- 20 tasks is a small sample; report counts, not just percentages.
