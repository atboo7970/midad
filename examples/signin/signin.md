---
midad: "0.1"
module: signin
imports:
  - ../../lib/midad-web/passwords.md
  - ../../lib/midad-web/request.md
permissions:
  listen: ["127.0.0.1:8797"]
  db: ["signin.db"]
---

# Sign in, end to end

Four routes that together are a real sign-in: a form, a sign-up that stores a
salted hash, a sign-in that sets a cookie, and a page that only a signed-in
caller can read. The password work is `lib/midad-web/passwords.md`; the storage
is SQLite through `db.*`, so nothing is kept in a variable that dies with the
process.

Run it from this directory (`midad run .`), then:

    curl -s 127.0.0.1:8797/signin
    curl -s -d 'email=ada%40example.com&password=correct+horse+battery+staple' 127.0.0.1:8797/signup
    curl -s -d 'email=ada%40example.com&password=nope' 127.0.0.1:8797/signin
    curl -s -i -c jar -d 'email=ada%40example.com&password=correct+horse+battery+staple' 127.0.0.1:8797/signin
    curl -s -b jar 127.0.0.1:8797/private
    curl -s -o /dev/null -w '%{http_code}\n' 127.0.0.1:8797/private

Both `application/x-www-form-urlencoded` (what the form posts) and JSON bodies
work: the framework parses either into the request's body map.

Two honest limits, stated here rather than left to be discovered: the cookie is
not marked `Secure` because the demo serves plain HTTP on loopback, and the
session table is never pruned, so a long-running deployment needs a delete for
expired rows.

## Storage

```fn
// The connection is opened and closed inside one request. SQLite opens a file
// handle cheaply and the demo has no pool; a busy service would keep one open.
function open_db(): number {
  let conn = db.open("signin.db");
  db.exec(conn, "create table if not exists users (email text primary key, stored text not null)", []);
  db.exec(conn, "create table if not exists sessions (sid text primary key, email text not null, made integer not null)", []);
  return conn;
}

function stored_for(conn: number, email: string): string {
  let rows = db.query(conn, "select stored from users where email = ?", [email]);
  if (len(rows) == 0) {
    return "";
  }
  return str(get(at(rows, 0), "stored"));
}

function add_user(conn: number, email: string, password: string): number {
  return db.exec(conn, "insert into users (email, stored) values (?, ?)", [email, passwords.hash_password(password)]);
}

function add_session(conn: number, email: string): string {
  let sid = passwords.session_id();
  db.exec(conn, "insert into sessions (sid, email, made) values (?, ?, ?)", [sid, email, time.now()]);
  return sid;
}

function email_for(conn: number, sid: string): string {
  if (sid == "") {
    return "";
  }
  let rows = db.query(conn, "select email from sessions where sid = ?", [sid]);
  if (len(rows) == 0) {
    return "";
  }
  return str(get(at(rows, 0), "email"));
}
```

## Cookies

```fn
// `sid=<hex>` out of a Cookie header. The header is the only place a browser
// sends it, so this is the whole read path.
function cookie_sid(req: map): string {
  let headers = get(req, "headers");
  if (type_of(headers) != "map") {
    return "";
  }
  if (not has(headers, "cookie")) {
    return "";
  }
  let raw = str(get(headers, "cookie"));
  if (not contains(raw, "sid=")) {
    return "";
  }
  let rest = at(split(raw, "sid="), 1);
  return at(split(rest, ";"), 0);
}
```

## Routes

```fn
function form(req: map): map {
  let page = "<form method=post action=/signin><input name=email><input name=password type=password><button>sign in</button></form>";
  return respond(200, page, {"content-type": "text/html; charset=utf-8"});
}

function signup(req: map): map {
  let conn = open_db();
  let email = request.text(req, "email");
  let password = request.text(req, "password");
  if (len(email) < 3 or len(password) < 8) {
    db.close(conn);
    return respond(400, {"error": "email and a password of at least 8 characters"});
  }
  if (stored_for(conn, email) != "") {
    db.close(conn);
    return respond(409, {"error": "that email is already registered"});
  }
  add_user(conn, email, password);
  db.close(conn);
  return respond(201, {"ok": true, "email": email});
}

function signin(req: map): map {
  let conn = open_db();
  let email = request.text(req, "email");
  let password = request.text(req, "password");
  let stored = stored_for(conn, email);
  if (stored == "") {
    db.close(conn);
    // The same answer for an unknown email and a wrong password: the reply
    // must not say which emails exist.
    return respond(401, {"error": "wrong email or password"});
  }
  if (not passwords.verify_password(password, stored)) {
    db.close(conn);
    return respond(401, {"error": "wrong email or password"});
  }
  let sid = add_session(conn, email);
  db.close(conn);
  return respond(200, {"ok": true, "email": email}, {"set-cookie": "sid=" + sid + "; HttpOnly; Path=/; SameSite=Lax"});
}

function private_page(req: map): map {
  let conn = open_db();
  let email = email_for(conn, cookie_sid(req));
  db.close(conn);
  if (email == "") {
    return respond(401, {"error": "sign in first"});
  }
  return respond(200, {"ok": true, "email": email});
}
```

```route:GET /signin form
```
```route:POST /signup signup
```
```route:POST /signin signin
```
```route:GET /private private_page
```
