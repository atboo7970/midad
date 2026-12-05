---
midad: "0.1"
module: site_demo
persist: ./data.json
permissions:
  listen: ["127.0.0.1:8799"]
  fs_read: ["./data.json"]
  fs_write: ["./data.json"]
  env: ["ADMIN_TOKEN"]
---

# A site that stays up

The demo for the shape [../../docs/READINESS.md](../../docs/READINESS.md) calls
ready today: a server-rendered page, a form that writes to a JSON document on
disk, a timestamp on every row, and an admin view behind a token from the
environment. No per-user passwords, so it needs no randomness or hashing, which
are the two things midad does not have yet.

Run it from this directory, then open the page:

    ADMIN_TOKEN=let-me-in midad run .
    curl -s 127.0.0.1:8799/
    curl -s -i '127.0.0.1:8799/join?email=ada@example.com'
    curl -s -X POST 127.0.0.1:8799/join -H 'content-type: application/json' -d '{"email":"grace@example.com"}' -i
    curl -s -H 'x-admin-token: let-me-in' 127.0.0.1:8799/admin
    curl -s -o /dev/null -w '%{http_code}\n' 127.0.0.1:8799/admin

Stop it and start it again: the signups are still there, because `persist:` wrote
them to `data.json` after every request.

## State

```state
signups: list = [];
visits: number = 0;
```

## Templates

```html:row
li.entry
  span.email {{ email }}
  |  joined {{ when }}
```

```html:page
doctype html
html
  head
    title {{ title }}
  body
    h1 {{ title }}
    p.note {{ note }}
    ul.entries
      | {{! rows }}
    form.join(method="get", action="/join")
      input.email(name="email", type="email", placeholder="you@example.com")
      button(type="submit") Join
```

## Functions

```fn
// The form submits with GET, so the address arrives in the query string; an API
// client sends JSON instead. There is no urlencoded body parsing and no raw
// bytes in the request map, which is why the form does not POST.
function submitted_email(req: map): string {
  let q = get(req, "query");
  if (type_of(q) == "map") {
    if (has(q, "email")) {
      return trim(str(get(q, "email")));
    }
  }
  let body = get(req, "body");
  if (type_of(body) == "map") {
    if (has(body, "email")) {
      return trim(str(get(body, "email")));
    }
  }
  return "";
}

function already_joined(email: string): bool {
  let i = 0;
  while (i < len(signups)) {
    let row = at(signups, i);
    if (str(get(row, "email")) == email) {
      return true;
    }
    i = i + 1;
  }
  return false;
}

function rows_html(): string {
  let out = "";
  let i = 0;
  while (i < len(signups)) {
    let row = at(signups, i);
    out = out + html("row", {"email": str(get(row, "email")), "when": str(get(row, "at"))});
    i = i + 1;
  }
  return out;
}

function join_here(email: string): map {
  if (email == "") {
    return respond(400, {"error": "`email` is required"});
  }
  if (not contains(email, "@")) {
    return respond(400, {"error": "`email` must look like an address"});
  }
  if (len(email) > 200) {
    return respond(400, {"error": "`email` is too long"});
  }
  if (already_joined(email)) {
    return respond(303, {"error": "already joined"}, {"location": "/"});
  }
  signups = push(signups, {"email": email, "at": time.iso(time.now())});
  return respond(303, {"joined": email}, {"location": "/"});
}

function header(req: map, name: string): string {
  let hs = get(req, "headers");
  if (type_of(hs) != "map") {
    return "";
  }
  if (not has(hs, name)) {
    return "";
  }
  return str(get(hs, name));
}
```

## Routes

```route:GET /
visits = visits + 1;
let note = "Visits so far: " + str(visits) + ". People joined: " + str(len(signups)) + ".";
return respond_html(200, html("page", {"title": "Join the waitlist", "note": note, "rows": rows_html()}));
```

```route:GET /health
return respond(200, {"status": "ok", "signups": len(signups), "visits": visits});
```

```route:GET /join
return join_here(submitted_email(req));
```

```route:POST /join
return join_here(submitted_email(req));
```

```route:GET /admin
let token = env.get("ADMIN_TOKEN");
if (token == "") {
  return respond(503, {"error": "ADMIN_TOKEN is not set on the server"});
}
let given = header(req, "x-admin-token");
if (given != token) {
  return respond(401, {"error": "admin token required"});
}
return respond(200, {"signups": signups, "visits": visits});
```

```route:GET /signups.json
return respond(200, signups);
```
