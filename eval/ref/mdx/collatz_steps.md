```fn:solve
params: n: int
returns: int
let steps = 0
while n != 1 do
  if n % 2 == 0 then
    set n = n / 2
  else
    set n = 3 * n + 1
  end
  set steps = steps + 1
end
return steps
```
