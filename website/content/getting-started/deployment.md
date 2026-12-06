---
title: Deploying a site
description: Running a routed midad site on a VPS with systemd and a reverse proxy, exporting it as static files when it needs no request-time logic, and installing midad on macOS.
---

# Deploying a site

A route in midad is a function in the `.md` file, so a page is built by the
binary at request time. Any host that can run a Linux binary works. A static
host - Netlify, GitHub Pages, S3 - cannot serve a routed site as it is; export
the static version instead, and only when the page needs no request-time logic.

## What a site needs

A file with at least one route needs `listen` in its permissions, and
`midad run file.md` starts a server instead of exiting:

````midad check site.md
---
midad: "0.1"
module: site
permissions:
  listen: ["127.0.0.1:8787"]
---

```route:GET /health
return respond(200, {"ok": true});
```
````

The build checks that this file passes the checker with that grant and no other
permission. `listen` is a grant like any other: `--listen` on the command line
cannot widen it, and an address outside the grant is refused at startup.

## On a VPS, by hand

Build the binary and copy it, with the site, to the server:

```sh
cargo build --release -p midad
scp target/release/midad you@your-vps:/opt/midad/midad
scp -r site you@your-vps:/opt/midad/site
```

The server needs no Rust, Node or other runtime: only the binary, the `.md` file
and any file the routes read.

Run it once in the foreground before you hand it to anything else:

```sh
cd /opt/midad/site
/opt/midad/midad run site.md
# midad: listening on http://127.0.0.1:8787
curl -s localhost:8787/health
```

Keep `127.0.0.1` and put a reverse proxy in front, or grant `"0.0.0.0:8787"` if
the binary faces the network directly.

## systemd

`/etc/systemd/system/midad-site.service`:

```ini
[Unit]
Description=midad site
After=network.target

[Service]
Type=simple
WorkingDirectory=/opt/midad/site
ExecStart=/opt/midad/midad run site.md
Restart=always
RestartSec=2
User=www-data
Group=www-data
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=/opt/midad/site

[Install]
WantedBy=multi-user.target
```

```sh
sudo systemctl daemon-reload
sudo systemctl enable --now midad-site
journalctl -u midad-site -f
```

`ReadWritePaths` is there because a command such as `export` writes into the
working directory, and because `persist:` writes a state file there. Drop it if
the site only reads.

## Reverse proxy

Caddy gets a certificate on its own:

```
example.com {
  reverse_proxy 127.0.0.1:8787
}
```

or nginx, then `certbot --nginx -d example.com`:

```
server {
  listen 80;
  server_name example.com;

  location / {
    proxy_pass http://127.0.0.1:8787;
    proxy_set_header Host $host;
    proxy_set_header X-Forwarded-For $remote_addr;
  }
}
```

## Shipping a change

Edit the `.md` file, or copy a new one, then restart the unit:

```sh
sudo systemctl restart midad-site
```

The file is read at startup and there is no reload signal, so a restart is the
deploy.

## What the server does and does not do

- Every request goes through the routes in the file. An unmatched path returns
  `404` and a known path with the wrong method returns `405`, both as JSON.
- State lives in the process and resets on restart, unless the frontmatter sets
  `persist: state.json`, which writes the declared state variables to that file
  after each change and reads them back at startup. [Routes and
  serving](../handbook/routes.md) covers the `state` block itself.
- One process, in-memory state, no sessions, no TLS, no compression, no access
  log, no rate limiting. TLS and compression belong in the proxy; stdout and
  stderr go to journald.
- Request bodies are capped at 1 MiB, and each request gets a fixed step budget,
  so a runaway handler fails that request instead of hanging the server.
- One binary, no dependencies. A small VPS (1 vCPU, 512 MB) is enough for a
  documentation or landing site.

## Static export instead

When the page needs no request-time logic, `midad run site.md export` writes the
rendered HTML into the working directory and a static host serves it. That is
how this documentation is published: no server, no process, every page an HTML
file.

## On macOS

**Not tested on a Mac.** Everything below is written from the build as it exists
in this repository and from what the toolchain documents; no part of it has been
run on macOS, and the list of unverified things is at the end.

```sh
git clone https://github.com/midadlang/midad.git && cd midad && sh install.sh
```

`install.sh` builds the release binary, copies it to `~/.local/bin/midad`, runs
`midad --version` to prove the copy works, and prints the one `export PATH` line
if that directory is not already on your path. `PREFIX=/usr/local sh install.sh`
installs somewhere else. It needs Rust and the Xcode Command Line Tools first
and does not install either for you:

1. `xcode-select --install` for `cc`, which is Apple clang.
2. Rust from rustup: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`,
   then `source "$HOME/.cargo/env"`.

Nothing else: no Node, no Go, no C libraries. The C backend only needs the `cc`
from the first step, and it calls `cc -O2 -fno-math-errno -pthread`, all of
which Apple clang accepts. To prove it on your machine rather than take this
page's word for it:

```sh
midad build examples/inventory/report.md --native-all -o /tmp/report && /tmp/report
```

It must print the same seven lines as `midad run examples/inventory/report.md`.
If the two differ, that is a bug worth reporting; if the build fails, the error
says whether `cc` or the code was at fault.

### What is unverified on macOS

- That the build succeeds at all: no CI, no Mac, no cross-compile check.
- Apple clang's `-O2` output against the numbers on [Measured
  performance](../handbook/performance.md), which were measured with gcc on x86-64 Linux.
- Apple silicon: `-march=native` is not used anywhere, so the binary should be
  portable, but arm64 has never been built here.
- `sysconf(_SC_NPROCESSORS_ONLN)`, which `par` uses for its default thread
  count.
- The HTTP server: it uses Tokio, which supports macOS, but it has not been run
  on one.
- rustup's minimum version against this codebase.
- Any macOS-specific linking or dylib behaviour.

If something fails, the useful report is the command, the exact output, and
`cc --version` plus `rustc --version`.
