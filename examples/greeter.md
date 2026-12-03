---
mdx: "0.1"
module: greeter
entry: main
permissions:
  fs_read: ["config.txt"]
  ai: true
---

# Greeter

Prose like this is documentation only and is never executed.

## State

```state
greeting: string = "hello"
count: int = 0
tags: list = ["a", "b"]
```

## Logic

```fn:fib
params: n: int
returns: int
if n < 2 then
  return n
end
return fib(n - 1) + fib(n - 2)
```

```ai:intent
name: mood
input: text: string
output: string
prompt: Classify the mood of the text as happy, sad or neutral.
fallback: "neutral"
```

```fn:main
returns: void
let cfg = fs.read("config.txt")
let i = 0
while i < 3 do
  set count = count + 1
  set i = i + 1
end
print(greeting + " " + str(fib(10)) + " " + mood(cfg))
```

A regular code block is ignored:

```rust
fn this_is_not_run() {}
```
