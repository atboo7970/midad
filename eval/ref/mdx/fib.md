```fn:solve
params: n: int
returns: int
let a = 0
let b = 1
let i = 0
while i < n do
  let t = a + b
  set a = b
  set b = t
  set i = i + 1
end
return a
```
