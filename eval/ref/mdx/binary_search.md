```fn
function solve(nums: list, target: number): number {
  let lo = 0;
  let hi = len(nums) - 1;
  while (lo <= hi) {
    let m = idiv(lo + hi, 2);
    if (at(nums, m) == target) {
      return m;
    }
    if (at(nums, m) < target) {
      lo = m + 1;
    } else {
      hi = m - 1;
    }
  }
  return -1;
}
```
