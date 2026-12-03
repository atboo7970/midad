```fn:solve
params: n: int
returns: bool
if n < 2 then
  return false
end
let i = 2
while i * i <= n do
  if n % i == 0 then
    return false
  end
  set i = i + 1
end
return true
```
