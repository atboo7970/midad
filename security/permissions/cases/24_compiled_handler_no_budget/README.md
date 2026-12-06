# 24_compiled_handler_no_budget

The interpreter path has a 50M-step fuel and a 2 s per-request budget, so a
spinning inline route answers 500 'step budget exhausted' and the server stays
healthy. A *named* handler is compiled to native code, and until 0.2.2 that path
had neither: one request to it spun forever, holding the runtime, and every later
request to the server hung.

A compiled handler now carries the same budget, set from the same two numbers the
interpreter uses: one step per loop iteration, checked every 1024 iterations, plus
the same 2 s deadline. The spinning request answers 500 and the next request on
the same server is served.
