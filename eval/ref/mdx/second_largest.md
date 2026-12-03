```fn:solve
params: nums: list
returns: int
let best = -1
let second = -1
let seen_best = false
let i = 0
while i < len(nums) do
  let x = at(nums, i)
  if not seen_best then
    set best = x
    set seen_best = true
  else
    if x > best then
      set second = best
      set best = x
    else
      if x < best and (second == -1 or x > second) then
        set second = x
      end
    end
  end
  set i = i + 1
end
return second
```
