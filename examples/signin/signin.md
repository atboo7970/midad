---
midad: "0.1"
module: signin
imports:
  - lib/web/responses.md
  - lib/web/passwords.md
  - lib/web/request.md
  - lib/web/session.md
permissions:
  listen: ["127.0.0.1:8797"]
  db: ["signin.db"]
  fs_read: ["./public/"]
  fs_write: ["./public/"]
static: "./public"
---

# Sign in, end to end

Four routes that together are a real sign-in: a form, a sign-up that stores a
salted hash, a sign-in that sets a signed session cookie, and a page only a
signed-in caller can read. The password work and the cookie work are the
framework's (`lib/web/passwords.md`, `lib/web/session.md`), vendored into this
directory so the whole app travels as one folder. Storage is SQLite through
`db.*`, so nothing is kept in a variable that dies with the process.

Run it from this directory (`midad run .`), then:

    curl -s 127.0.0.1:8797/signin
    curl -s -d 'email=ada%40example.com&password=correct+horse+battery+staple' 127.0.0.1:8797/signup
    curl -s -d 'email=ada%40example.com&password=nope' 127.0.0.1:8797/signin
    curl -s -i -c jar -d 'email=ada%40example.com&password=correct+horse+battery+staple' 127.0.0.1:8797/signin
    curl -s -b jar 127.0.0.1:8797/me
    curl -s -i 127.0.0.1:8797/me
    curl -s -o /dev/null -w '%{http_code}\n' -b jar -X POST 127.0.0.1:8797/signout

`/me` answers a page when the cookie verifies and a `303` to `/signin` when it
does not, so a browser that is signed out lands on the form instead of an error.
`/private` keeps the API shape: `401` and a JSON error, because a caller that
asked for JSON did not ask for a redirect.

Both `application/x-www-form-urlencoded` (what the form posts) and JSON bodies
work: the framework parses either into the request's body map.

Three honest limits, stated here rather than left to be discovered:

- The cookie is not marked `Secure` because the demo serves plain HTTP on
  loopback. A deployment behind TLS passes `true` to `session.set_cookie`.
- The signing secret is random per process, so a restart signs everyone out.
  That is the right default for a demo and the wrong one for a service, which
  should read one secret from its environment and keep it.
- The sessions table is never pruned. A long-running deployment needs a delete
  for expired rows.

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

// The email a session id belongs to, or "" when the row is gone or too old.
function email_for(conn: number, sid: string): string {
  if (sid == "") {
    return "";
  }
  let rows = db.query(conn, "select email, made from sessions where sid = ?", [sid]);
  if (len(rows) == 0) {
    return "";
  }
  let row = at(rows, 0);
  if (not session.fresh(int_or(str(get(row, "made")), 0), 604800000)) {
    return "";
  }
  return str(get(row, "email"));
}
```

## Who is asking

The secret is a `state` cell, not a local: a `before` block's `let` is per
request, so a secret declared there would be new on every request and no cookie
would ever verify.

```state
secret: string = "";
```

```before
if (len(secret) == 0) {
  secret = random.hex(32);
}
```

```fn
// The signed-in email for this request, or "" when nobody is signed in. The
// cookie carries `sid.signature`, so a client that edits it is signed out
// instead of being trusted.
function who(req: map): string {
  let raw = session.cookie(req, "sid");
  if (is_none(raw)) {
    return "";
  }
  let sid = session.verify(secret, str(unwrap_or(raw, "")));
  if (is_none(sid)) {
    return "";
  }
  let conn = open_db();
  let email = email_for(conn, str(unwrap_or(sid, "")));
  db.close(conn);
  return email;
}
```

## Routes

```fn
function form_page(req: map): map {
  let page = "<form method=post action=/signin><input name=email><input name=password type=password><button>sign in</button></form>";
  return respond(200, page, {"content-type": "text/html; charset=utf-8"});
}

function signup(req: map): map {
  let conn = open_db();
  let email = request.text(req, "email");
  let password = request.text(req, "password");
  if (len(email) < 3 or len(password) < 8) {
    db.close(conn);
    return responses.bad_request("email and a password of at least 8 characters");
  }
  if (stored_for(conn, email) != "") {
    db.close(conn);
    return responses.error(409, "that email is already registered");
  }
  add_user(conn, email, password);
  db.close(conn);
  return responses.created({"ok": true, "email": email});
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
    return responses.error(401, "wrong email or password");
  }
  if (not passwords.verify_password(password, stored)) {
    db.close(conn);
    return responses.error(401, "wrong email or password");
  }
  let sid = add_session(conn, email);
  db.close(conn);
  let cookie = session.set_cookie("sid", session.sign(secret, sid), "/", 604800, false);
  return respond(303, {"ok": true, "email": email}, {"location": "/me", "set-cookie": cookie});
}

function me_page(req: map): map {
  let email = who(req);
  if (email == "") {
    return respond(303, {"error": "sign in first"}, {"location": "/signin"});
  }
  let page = "<h1>" + view_escape(email) + "</h1><form method=post action=/signout><button>sign out</button></form>";
  return respond(200, page, {"content-type": "text/html; charset=utf-8"});
}

function signout(req: map): map {
  let raw = session.cookie(req, "sid");
  if (is_some(raw)) {
    let sid = session.verify(secret, str(unwrap_or(raw, "")));
    if (is_some(sid)) {
      let conn = open_db();
      db.exec(conn, "delete from sessions where sid = ?", [str(unwrap_or(sid, ""))]);
      db.close(conn);
    }
  }
  let cookie = session.set_cookie("sid", "", "/", 0, false);
  return respond(303, {"ok": true}, {"location": "/signin", "set-cookie": cookie});
}

function private_page(req: map): map {
  let email = who(req);
  if (email == "") {
    return responses.error(401, "sign in first");
  }
  return responses.ok({"ok": true, "email": email});
}

// The page above interpolates one string, and a page built by hand is the one
// place where an email could arrive as markup.
function view_escape(text: string): string {
  let out = replace(text, "&", "&amp;");
  out = replace(out, "<", "&lt;");
  out = replace(out, ">", "&gt;");
  return out;
}
```

## Photos

A photo arrives as a multipart part, and the bytes never become a string: the
server keeps them and hands the route a handle, and `upload` writes them where
the route says. The write is checked against this program's `fs_write` grant,
the same check `fs.write` gets, so the grant above is the whole story about
where an upload can land.

```route:POST /photos
let body = get(req, "body");
let photo = get(body, "photo");
if (type_of(photo) != "map") {
  return responses.bad_request("send one file part named photo");
}
let part = int_or(str(get(photo, "part")), 0);
let name = str(get(photo, "filename"));
if (not upload(part, "public/" + name)) {
  return responses.server_error("the upload could not be written");
}
return responses.created({"url": "/" + name, "size": get(photo, "size")});
```

```route:GET /signin form_page
```
```route:POST /signup signup
```
```route:POST /signin signin
```
```route:GET /me me_page
```
```route:POST /signout signout
```
```route:GET /private private_page
```
