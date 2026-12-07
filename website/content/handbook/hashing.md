---
title: Hashing, hex and randomness
description: crypto.sha256, crypto.hmac_sha256, crypto.pbkdf2_sha256, hex.encode and hex.decode, random.hex — what each one answers, and which backends run them.
---

# Hashing, hex and randomness

Six builtins do the byte work that sessions, passwords and signatures are made
of. Every one of them takes and answers **strings**; there is no byte type, so a
digest comes back as lowercase hex and `hex.decode` is how you go the other way.

## Digests

````exec
print(crypto.sha256("midad"));
print(crypto.hmac_sha256("key", "midad"));
print(hex.encode("midad"));
print(str(hex.decode("6d69646164")));
print(str(hex.decode("zz")));
````

```output
7dab8b2c5bc9a9a3cd31e84b03932fb4b539c70323feeb598ef845be303ff525
df619cb7de1094544abc641fabb21f57840dcc5bfe96d8e87b52ca8f280ee674
6d69646164
Some(midad)
None
```

`crypto.sha256(s)` is the SHA-256 of a string, as 64 hex characters.
`crypto.hmac_sha256(key, message)` is the HMAC under that key, in the same shape,
which is what a signed cookie or a webhook signature is built from: sign the
value, send `value.signature`, and verify by recomputing.

`hex.encode` turns the bytes of a string into hex and `hex.decode` turns hex back
into a string — an **option**, so text that is not valid hex is `None` rather than
an abort. `hex.encode("midad")` and `hex.decode("6d69646164")` round-trip.

## Passwords and random values

````exec
print(str(len(random.hex(16))));
print(str(len(crypto.pbkdf2_sha256("pw", "salt", 1000, 32))));
````

```output
32
64
```

`random.hex(n)` answers `2n` hex characters from the system's generator: 16 bytes
of randomness is a session id, and 32 is a key. It is the only randomness in the
language.

`crypto.pbkdf2_sha256(password, salt, iterations, key_len)` is PBKDF2-HMAC-SHA256
and answers `key_len` bytes as hex, so `key_len` of 32 is 64 characters. The
iterations are yours to choose and to store: a stored hash has to record them,
or a later verification cannot reproduce it. `lib/midad-web/passwords.md` writes
one format down — `pbkdf2-sha256$<iterations>$<salt hex>$<hash hex>` — so a hash
can be read by something that is not this program.

## Which backends run them

This is the part that decides whether the code compiles, so it is worth knowing
before you write it:

| builtin | interpreter | C | Cranelift |
| --- | --- | --- | --- |
| `crypto.sha256` | yes | yes | refused by name |
| `crypto.hmac_sha256` | yes | yes | refused by name |
| `crypto.pbkdf2_sha256` | yes | refused by name | refused by name |
| `hex.encode`, `hex.decode` | yes | yes | refused by name |
| `random.hex` | yes | yes | refused by name |

So a program that hashes runs in the interpreter and on the C backend, and
`crypto.pbkdf2_sha256` runs in the interpreter only. The per-builtin
[builtins reference](../reference/builtins.md) is generated from the same
measurement; this table is that page's rows for these six.

## What is not there

- **No SHA-1, MD5 or SHA-512.** SHA-256 is the only digest, and HMAC only over it.
- **No base64.** Hex is the only encoding.
- **No byte type.** Everything is a UTF-8 string, so binary is carried as hex.
- **No `random.int`, no seeded generator.** `random.hex` is the whole surface,
  which means a reproducible sequence is not something the language offers.
