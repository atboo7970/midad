---
title: Passwords
description: The passwords module of the midad web library: a written-down hash format over crypto.pbkdf2_sha256, a comparison that does not leak position, and session ids.
---

Password hashing and session ids, on the builtins that do the byte work:
`crypto.pbkdf2_sha256`, `random.hex` and `time.now`. Nothing here invents a
construction; the format is written down so a stored hash can be read by
something that is not this program.

A stored hash is one string:

```text
pbkdf2-sha256$<iterations>$<salt hex>$<hash hex>
```

The salt is 16 random bytes from the kernel, so two people with the same password
do not get the same hash. The iteration count travels with the hash, so raising it
later does not invalidate what is already stored. `hash_password` uses 600,000
iterations, the OWASP figure for PBKDF2-HMAC-SHA256; it is slow on purpose, and
this is the one place where slow is the feature. `hash_password_with` takes the
count so a test does not wait for it.

| Function | Answers |
| --- | --- |
| `passwords.hash_password(password)` | a stored hash at 600,000 iterations |
| `passwords.hash_password_with(password, iterations)` | the same, at the count given |
| `passwords.verify_password(password, stored)` | whether the password matches a stored hash |
| `passwords.same(a, b)` | whether two strings are equal, comparing every character |
| `passwords.session_id()` | 32 random bytes as hex |
| `passwords.session_fresh(made_ms, ttl_ms)` | whether a session made at `made_ms` is inside `ttl_ms` |

A stored string that is not in the format above is a false answer, not an error:
a corrupt row must not let anyone in, and must not take the request down either.

## A hash, a check, and the two ways it refuses

````midad run passwords-example.md
---
midad: "0.1"
module: passwords_example
imports:
  - ./passwords.md
---

```exec
let stored = passwords.hash_password_with("correct horse", 1000);
let parts = split(stored, "$");
print("parts: " + str(len(parts)));
print("scheme: " + str(at(parts, 0)));
print("iterations: " + str(at(parts, 1)));
print("salt hex: " + str(len(str(at(parts, 2)))));
print("right: " + str(passwords.verify_password("correct horse", stored)));
print("wrong: " + str(passwords.verify_password("wrong horse", stored)));
print("corrupt row: " + str(passwords.verify_password("correct horse", "not-a-hash")));
print("session id hex: " + str(len(passwords.session_id())));
print("fresh: " + str(passwords.session_fresh(time.now(), 60000)));
print("expired: " + str(passwords.session_fresh(time.now() - 120000, 60000)));
print("no session: " + str(passwords.session_fresh(0, 60000)));
```
````

```output
parts: 4
scheme: pbkdf2-sha256
iterations: 1000
salt hex: 32
right: true
wrong: false
corrupt row: false
session id hex: 64
fresh: true
expired: false
no session: false
```

The salt and the hash differ on every run, so the page prints their shape rather
than their value.

## What it does not do

- It does not stop an attacker who already has the database from trying
  passwords offline; it only makes each try expensive.
- It does not rate limit, lock accounts or notice a brute force. That belongs in
  the route, with a counter and `time.now`.
- It does not store anything: a caller keeps the string wherever it keeps its
  rows, which today is `persist:` or SQLite.

## The module as it ships

```lib lib/midad-web/passwords.md
```
