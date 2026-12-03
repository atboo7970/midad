```fn:solve
params: a: int, b: int
returns: int
while b != 0 do
  let t = a % b
  set a = b
  set b = t
end
return a
```
