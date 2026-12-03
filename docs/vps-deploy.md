# Running an midad site on a VPS

A route in midad is a function in the `.md` file, so the page is built by the midad
binary at request time. Any host that can run a Linux binary works. Static
hosts (Netlify, GitHub Pages, S3) cannot serve a routed site as is; export the
static version with `midad run site.md export` only when the page needs no
request-time logic.

## 1. Build the binary

    cargo build --release -p midad
    # target/release/midad

Copy the binary and the site folder to the server:

    scp target/release/midad you@your-vps:/opt/midad/midad
    scp -r site you@your-vps:/opt/midad/site

The server needs no Rust, Node or other runtime. Only the binary, the `.md`
file and any file the routes read (here `landing.html`).

## 2. Check the listen permission

`midad run` binds an address only when the file grants it:

    permissions:
      listen: ["127.0.0.1:8787"]

Keep `127.0.0.1` and put a reverse proxy in front, or grant `"0.0.0.0:8787"` if
the binary faces the network directly. `--listen` cannot widen the grant: an
address outside it is refused at startup.

## 3. Run it by hand first

    cd /opt/midad/site
    /opt/midad/midad run site.md
    # midad: listening on http://127.0.0.1:8787

    curl -s localhost:8787/health

## 4. systemd unit

`/etc/systemd/system/midad-site.service`:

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

    sudo systemctl daemon-reload
    sudo systemctl enable --now midad-site
    journalctl -u midad-site -f

`ReadWritePaths` is there because a command such as `export` writes into the
working directory, and because `persist:` (below) writes a state file there.
Drop it if the site only reads.

## 5. Reverse proxy

Caddy, which gets a certificate on its own:

    example.com {
      reverse_proxy 127.0.0.1:8787
    }

or nginx:

    server {
      listen 80;
      server_name example.com;

      location / {
        proxy_pass http://127.0.0.1:8787;
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $remote_addr;
      }
    }

then `certbot --nginx -d example.com`.

## 6. Deploying a change

Edit the `.md` file (or copy a new one), then:

    sudo systemctl restart midad-site

The file is read at startup; there is no reload signal.

## What the server does and does not do

- Every request goes through the routes in the file. An unmatched path returns
  `404`, a known path with the wrong method returns `405`, both as JSON.
- State lives in the process and resets on restart, unless the frontmatter sets
  `persist: state.json`, which writes the declared state variables to that file
  after each change and reads them back at startup.
- One process, in-memory state, no sessions, no TLS, no compression, no access
  log, no rate limiting. TLS and compression belong in the proxy; stdout and
  stderr go to journald.
- Request bodies are capped at 1 MiB, and each request gets a fixed step budget,
  so a runaway handler fails that request instead of hanging the server.
- One binary, no dependencies. A small VPS (1 vCPU, 512 MB) is enough for a
  documentation or landing site.
