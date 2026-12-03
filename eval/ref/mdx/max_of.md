```fn:solve
params: nums: list
returns: int
let best = at(nums, 0)
let i = 1
while i < len(nums) do
  if at(nums, i) > best then
    set best = at(nums, i)
  end
  set i = i + 1
end
return best
```
