# midad for agents (MCP)

An MCP server that lets an agent discover midad, check a program before running
it, and run it. It is a thin wrapper: every answer comes from the `midad` binary
with `--json`, so the compiler is the authority, not this server. It adds no
language surface.

midad is the AI-native language: the language agents write. A program is one
Markdown file, and the permissions it needs are declared in its own frontmatter.

## What it needs

- the `midad` binary: `cargo install midad --locked`, or
  `brew install midadlang/tap/midad`, or a release archive
- Python 3.9 or newer. Nothing else; there is no package to install.

The server finds the binary as `MIDAD_BIN`, then `midad` on `PATH`, then
`target/release/midad` in the current directory.

## Point a client at it

Any MCP client that launches a stdio server takes the same block. For Claude
Desktop (`claude_desktop_config.json`), Cursor, or VS Code's `mcp.json`:

```json
{
  "mcpServers": {
    "midad": {
      "command": "python3",
      "args": ["/absolute/path/to/midad/mcp/midad_mcp.py"],
      "env": { "MIDAD_BIN": "/absolute/path/to/midad" }
    }
  }
}
```

Without an absolute path, `command` may be `midad-mcp` once the file is on
`PATH`; `MIDAD_BIN` is only needed when the binary is not named `midad` on
`PATH`.

## The tools

| tool | what it answers |
| --- | --- |
| `midad_check` | the diagnostics for a program, each with a code, a position and the fix when there is one. A program that reads a file, opens a socket or starts a process it did not declare is refused with E0300. |
| `midad_run` | what the program printed, or the diagnostics that stopped it. A timeout, default 10 seconds, because a program with `route:` blocks serves HTTP and does not exit. |
| `midad_spec` | the language from the compiler: types, operators, the project layout, 74 builtins with their types, and the diagnostic codes. `section` picks one. |
| `midad_explain` | what one diagnostic code means and how to fix it. |

There is also one prompt, `write_midad_program`, which asks for a task and
returns the instructions that make an agent call `midad_spec`, then
`midad_check`, then `midad_run`.

## Check it

```console
$ MIDAD_BIN=/path/to/midad python3 mcp/test_midad_mcp.py
```

It drives the server over stdio the way a client does and exits non-zero on a
failure, so CI can run it after a build.
