```fn:solve
params: s: string
returns: string
let cs = chars(s)
let out = ""
let i = 0
while i < len(cs) do
  let j = i
  while j < len(cs) and at(cs, j) == at(cs, i) do
    set j = j + 1
  end
  set out = out + at(cs, i) + str(j - i)
  set i = j
end
return out
```
