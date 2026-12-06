# 26_broken_pipe_panic

`midad run prog.md | head` makes `print` write to a closed pipe and the runtime panics (`failed printing to stdout: Broken pipe (os error 32)`, exit 101). Any program whose consumer exits early panics instead of stopping quietly.
