```fn
function solve(nums: list): number {
  let total = 0;
  let i = 0;
  while (i < len(nums)) {
    total = total + at(nums, i);
    i = i + 1;
  }
  return total;
}
```
