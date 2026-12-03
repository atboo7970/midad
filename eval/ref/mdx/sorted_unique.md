```fn:solve
params: nums: list
returns: list
let out = []
let i = 0
let s = sort(nums)
while i < len(s) do
  if len(out) == 0 or at(out, len(out) - 1) != at(s, i) then
    set out = push(out, at(s, i))
  end
  set i = i + 1
end
return out
```
