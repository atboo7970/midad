---
mdx: "0.1"
module: fibbench
---

```fn:fib
params: n: int
returns: int
if n < 2 then
  return n
end
return fib(n - 1) + fib(n - 2)
```

```exec
print(str(fib(27)))
```
