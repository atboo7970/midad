```fn
function solve(nums: list): number {
  let best = at(nums, 0);
  let i = 1;
  while (i < len(nums)) {
    if (at(nums, i) > best) {
      best = at(nums, i);
    }
    i = i + 1;
  }
  return best;
}
```
