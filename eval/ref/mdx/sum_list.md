```fn:solve
params: nums: list
returns: int
let total = 0
let i = 0
while i < len(nums) do
  set total = total + at(nums, i)
  set i = i + 1
end
return total
```
