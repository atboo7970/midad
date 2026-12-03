```fn:solve
params: nums: list
returns: list
let out = []
let i = 0
while i < len(nums) do
  if not contains(out, at(nums, i)) then
    set out = push(out, at(nums, i))
  end
  set i = i + 1
end
return out
```
