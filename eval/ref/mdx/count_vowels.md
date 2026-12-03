```fn:solve
params: s: string
returns: int
let cs = chars(lower(s))
let n = 0
let i = 0
while i < len(cs) do
  if contains("aeiou", at(cs, i)) then
    set n = n + 1
  end
  set i = i + 1
end
return n
```
