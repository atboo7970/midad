---
midad: "0.1"
module: session
---

# Sessions

A cookie is a string the browser sends back, so a session is two pieces of
string work and one signature: read the value out of the `Cookie` header, sign
it so a client cannot invent one, and check its age. Nothing here keeps a
secret of its own; the secret is the program's, and it is the one thing that
must not be in the source.

The signature is `crypto.hmac_sha256(secret, sid)`, hex encoded, and the cookie
carries `sid.signature`. A signed value that was edited in any way fails to
verify, and a value that is not in the two-part shape fails without an error,
so a garbage cookie is a signed-out request rather than a broken one.

```fn
// One cookie's value, or None when the request carries no such cookie. The
// value may itself contain `=`, so only the first one splits name from value.
function cookie(req: map, name: string): option {
  let headers = get(req, "headers");
  if (type_of(headers) != "map") {
    return None;
  }
  if (not has(headers, "cookie")) {
    return None;
  }
  let pairs = split(str(get(headers, "cookie")), ";");
  let i = 0;
  while (i < len(pairs)) {
    let bits = split(trim(at(pairs, i)), "=");
    if (len(bits) >= 2) {
      if (trim(at(bits, 0)) == name) {
        let j = 1;
        let value = "";
        while (j < len(bits)) {
          if (j > 1) {
            value = value + "=";
          }
          value = value + str(at(bits, j));
          j = j + 1;
        }
        return Some(value);
      }
    }
    i = i + 1;
  }
  return None;
}

// The value for a `set-cookie` response header. `HttpOnly` keeps the cookie
// away from scripts, `SameSite=Lax` keeps it off a cross-site POST, and
// `max_age` of 0 or less leaves it a session cookie that dies with the browser.
function set_cookie(name: string, value: string, path: string, max_age: number, secure: bool): string {
  let out = name + "=" + value + "; Path=" + path + "; HttpOnly; SameSite=Lax";
  if (max_age > 0) {
    out = out + "; Max-Age=" + str(max_age);
  }
  if (secure) {
    out = out + "; Secure";
  }
  return out;
}

// A session id and its signature, as one cookie value.
function sign(secret: string, sid: string): string {
  return sid + "." + crypto.hmac_sha256(secret, sid);
}

// Compare every character instead of returning at the first difference, so the
// time taken does not say where the first wrong character was.
function same_text(a: string, b: string): bool {
  if (len(a) != len(b)) {
    return false;
  }
  let diff = 0;
  let i = 0;
  while (i < len(a)) {
    if (substr(a, i, 1) != substr(b, i, 1)) {
      diff = diff + 1;
    }
    i = i + 1;
  }
  return diff == 0;
}

// The session id a signed cookie carries, or None when the cookie is missing,
// malformed, or signed with another secret.
function verify(secret: string, value: string): option {
  let parts = split(value, ".");
  if (len(parts) != 2) {
    return None;
  }
  let sid = str(at(parts, 0));
  if (len(sid) == 0) {
    return None;
  }
  if (not same_text(crypto.hmac_sha256(secret, sid), str(at(parts, 1)))) {
    return None;
  }
  return Some(sid);
}

// Whether a session created at `created` (seconds, as `time.now()` answers) is
// still inside its lifetime. A `max_age` of 0 or less never expires.
function fresh(created: number, max_age: number): bool {
  if (max_age <= 0) {
    return true;
  }
  return time.now() - created <= max_age;
}
```

What this does not do, and why: it does not encrypt anything, so a session id
is readable by the client (it is a random id, and that is fine). It does not
rotate ids on privilege change, which is the app's decision at sign-in. It does
not keep the session on the server, so signing out has to drop the cookie and
the server has to be able to forget the id; `examples/signin` keeps the id in
SQLite for exactly that reason.
