```fn:solve
params: s: string
returns: int
let parts = split(s, " ")
let n = 0
let i = 0
while i < len(parts) do
  if at(parts, i) != "" then
    set n = n + 1
  end
  set i = i + 1
end
return n
```
