---
title: Sessions and cookies
description: The session module of the midad web library: reading a cookie, setting one, signing a session id with HMAC and checking its age.
---

A cookie is a string the browser sends back, so a session is two pieces of
string work and one signature: read the value out of the `Cookie` header, sign
it so a client cannot invent one, and check its age. Nothing here keeps a secret
of its own; the secret is the program's, and it is the one thing that must not be
in the source.

The signature is `crypto.hmac_sha256(secret, sid)`, hex encoded, and the cookie
carries `sid.signature`. A signed value that was edited in any way fails to
verify, and a value that is not in the two-part shape fails without an error, so
a garbage cookie is a signed-out request rather than a broken one.

| Function | Answers |
| --- | --- |
| `session.cookie(req, name)` | one cookie's value, or `None` when the request carries no such cookie |
| `session.set_cookie(name, value, path, max_age, secure)` | the value for a `set-cookie` header |
| `session.sign(secret, sid)` | `sid.signature` |
| `session.verify(secret, value)` | the session id, or `None` when the value is missing, malformed or signed with another secret |
| `session.same_text(a, b)` | whether two strings are equal, comparing every character |
| `session.fresh(created, max_age)` | whether a session created at `created` is still inside its lifetime |

A cookie value may itself contain `=`, so only the first one splits name from
value. `set_cookie` always writes `HttpOnly` and `SameSite=Lax`, and adds
`Max-Age` and `Secure` when asked; a `max_age` of 0 or less leaves a session
cookie that dies with the browser. `same_text` compares the whole string instead
of returning at the first difference, so the time taken does not say where the
first wrong character was.

## A signed cookie, and the four ways it fails

````midad run session-example.md
---
midad: "0.1"
module: session_example
imports:
  - ./session.md
---

```exec
let secret = "s3cret";
let signed = session.sign(secret, "abc123");
print("parts: " + str(len(split(signed, "."))));
print("verify: " + unwrap_or(session.verify(secret, signed), "rejected"));
print("wrong secret: " + unwrap_or(session.verify("other", signed), "rejected"));
print("tampered: " + unwrap_or(session.verify(secret, "abc123.deadbeef"), "rejected"));
print("not two parts: " + unwrap_or(session.verify(secret, "abc123"), "rejected"));
let req: map = {"headers": {"cookie": "theme=dark; sid=xyz=1"}};
print("cookie: " + unwrap_or(session.cookie(req, "sid"), "none"));
print("missing cookie: " + unwrap_or(session.cookie(req, "nope"), "none"));
print(session.set_cookie("sid", signed, "/", 3600, true));
print(session.set_cookie("sid", signed, "/", 0, false));
print("fresh: " + str(session.fresh(time.now(), 60)));
print("stale: " + str(session.fresh(time.now() - 3600, 60)));
print("no expiry: " + str(session.fresh(time.now() - 999999, 0)));
```
````

```output
parts: 2
verify: abc123
wrong secret: rejected
tampered: rejected
not two parts: rejected
cookie: xyz=1
missing cookie: none
sid=abc123.c769096b4d5745c128ffb221dc2e2d5cb38b4a1cae423cf413b12cbef730bc57; Path=/; HttpOnly; SameSite=Lax; Max-Age=3600; Secure
sid=abc123.c769096b4d5745c128ffb221dc2e2d5cb38b4a1cae423cf413b12cbef730bc57; Path=/; HttpOnly; SameSite=Lax
fresh: true
stale: false
no expiry: true
```

## What it does not do

It does not encrypt anything, so a session id is readable by the client; it is a
random id, and that is fine. It does not rotate ids on privilege change, which is
the app's decision at sign-in. It does not keep the session on the server, so
signing out has to drop the cookie and the server has to be able to forget the
id; `examples/signin` keeps the id in SQLite for exactly that reason.

## The module as it ships

```lib lib/midad-web/session.md
```
