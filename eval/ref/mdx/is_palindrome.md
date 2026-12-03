```fn:solve
params: s: string
returns: bool
let cs = chars(s)
let i = 0
let j = len(cs) - 1
while i < j do
  if at(cs, i) != at(cs, j) then
    return false
  end
  set i = i + 1
  set j = j - 1
end
return true
```
