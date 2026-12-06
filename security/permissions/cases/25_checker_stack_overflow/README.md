# 25_checker_stack_overflow

The parser caps nesting (E0100 'expression is nested too deeply'), but the checker's recursive walk has no depth cap: `let x = 1+1+...` with 100k terms overflows the stack and aborts `midad check` with SIGABRT. A file from an untrusted source takes down the check step (and any CI that runs it).
