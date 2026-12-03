```fn:solve
params: s: string
returns: string
let cs = chars(s)
let out = ""
let i = len(cs) - 1
while i >= 0 do
  set out = out + at(cs, i)
  set i = i - 1
end
return out
```
