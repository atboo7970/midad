# Editor support

A midad file is Markdown, so every editor already opens one. What no editor
knows is that the fenced blocks are a program.

`vscode/` holds a TextMate grammar (`syntaxes/midad.tmLanguage.json`), a
language configuration and the small `package.json` that makes VS Code load
them. The grammar is plain TextMate JSON, which is also what Sublime Text,
TextMate, Zed and anything built on `syntect` read, so it is the useful part if
you are wiring up another editor.

It is a grammar and nothing more: no diagnostics, no completion, no hover. The
checker is `midad check`, and it is the only one.

See `vscode/README.md` for installing it from this folder without publishing
anything.
