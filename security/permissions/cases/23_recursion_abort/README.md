# 23_recursion_abort

Unbounded midad recursion is not counted: the interpreter overflows the OS stack and the process aborts (`stack overflow, aborting`, SIGABRT). `midad check` says ok, and the sandbox that the website playground uses has an 800-frame cap the real runtime does not. Behind a route this is a remote kill: one unauthenticated request aborts the process, the listener dies with it, and no fuel or time budget can interrupt a stack overflow. Measured on the debug build: 200 frames fine, 400 abort.
