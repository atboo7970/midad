---
midad: "0.1"
module: passwords
---

# Passwords and sessions

Password hashing and session ids, on the builtins that do the byte work:
`crypto.pbkdf2_sha256`, `random.hex` and `time.now`. Nothing here invents a
construction; the format is written down so a stored hash can be read by
something that is not this program.

A stored hash is one string:

    pbkdf2-sha256$<iterations>$<salt hex>$<hash hex>

The salt is 16 random bytes from the kernel, so two people with the same
password do not get the same hash. The iteration count travels with the hash, so
raising it later does not invalidate what is already stored.

```fn
// 600,000 iterations is the OWASP figure for PBKDF2-HMAC-SHA256. It is slow on
// purpose: this is the one place where slow is the feature.
function hash_password(password: string): string {
  return hash_password_with(password, 600000);
}

function hash_password_with(password: string, iterations: number): string {
  let salt = random.hex(16);
  let hash = crypto.pbkdf2_sha256(password, salt, iterations, 32);
  return "pbkdf2-sha256$" + str(iterations) + "$" + salt + "$" + hash;
}

// Compare every character instead of returning at the first difference, so the
// time taken does not say where the first wrong character was. It still leaks
// the length of the stored hash, which is public anyway.
function same(a: string, b: string): bool {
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

// Check a password against a stored hash. A stored string that is not in the
// format above is a false answer, not an error: a corrupt row must not let
// anyone in, and must not take the request down either.
function verify_password(password: string, stored: string): bool {
  let parts = split(stored, "$");
  if (len(parts) != 4) {
    return false;
  }
  if (str(at(parts, 0)) != "pbkdf2-sha256") {
    return false;
  }
  let iterations = int_or(str(at(parts, 1)), 0);
  if (iterations < 1) {
    return false;
  }
  let salt = str(at(parts, 2));
  let want = str(at(parts, 3));
  let got = crypto.pbkdf2_sha256(password, salt, iterations, 32);
  return same(got, want);
}

// A session id: 32 bytes from the kernel, hex. Guessing one is guessing 256
// bits, which is not a thing that happens.
function session_id(): string {
  return random.hex(32);
}

// Sessions are stored with the millisecond they were made, and a session is
// good for `ttl_ms` from then. Expiry is checked where the session is read.
function session_fresh(made_ms: number, ttl_ms: number): bool {
  if (made_ms < 1) {
    return false;
  }
  return time.now() < made_ms + ttl_ms;
}
```

## What this does not do

- It does not stop an attacker who already has the database from trying
  passwords offline; it only makes each try expensive.
- It does not rate limit, lock accounts or notice a brute force. That belongs in
  the route, with a counter and `time.now`.
- It does not store anything: a caller keeps the string wherever it keeps its
  rows, which today is `persist:` or SQLite.
