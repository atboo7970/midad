```fn:solve
params: s: string
returns: string
let parts = split(s, " ")
let out = []
let i = 0
while i < len(parts) do
  let w = at(parts, i)
  set out = push(out, upper(substr(w, 0, 1)) + lower(substr(w, 1, len(w))))
  set i = i + 1
end
return join(out, " ")
```
