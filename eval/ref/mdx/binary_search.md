```fn:solve
params: nums: list, target: int
returns: int
let lo = 0
let hi = len(nums) - 1
while lo <= hi do
  let m = (lo + hi) / 2
  if at(nums, m) == target then
    return m
  end
  if at(nums, m) < target then
    set lo = m + 1
  else
    set hi = m - 1
  end
end
return -1
```
