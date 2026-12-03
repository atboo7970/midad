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
greeting: string = "hello";
count: number = 0;
tags: list = ["a", "b"];
```

## Logic

```fn
function fib(n: number): number {
  if (n < 2) {
    return n;
  }
  return fib(n - 1) + fib(n - 2);
}
```

```ai:intent
name: mood
input: text: string
output: string
prompt: Classify the mood of the text as happy, sad or neutral.
fallback: "neutral"
```

```fn
function main() {
  let cfg = fs.read("config.txt");
  let i = 0;
  while (i < 3) {
    count = count + 1;
    i = i + 1;
  }
  print(greeting + " " + str(fib(10)) + " " + mood(cfg));
}
```

A regular code block is ignored:

```rust
fn this_is_not_run() {}
```
