# 24_compiled_handler_no_budget

The interpreter path has a 50M-step fuel and a 2 s per-request budget (a spinning inline route answers 500 'time budget exhausted' after 2.0 s and the server stays healthy). A *named* handler is compiled to native code, which has neither: one request to it spins forever, holding the interpreter slot, and every later request to the server hangs. Confirmed: a second request and an unrelated path both time out while the process burns CPU.
