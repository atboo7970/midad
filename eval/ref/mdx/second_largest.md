```fn
function solve(nums: list): number {
  let best = -1;
  let second = -1;
  let seen_best = false;
  let i = 0;
  while (i < len(nums)) {
    let x = at(nums, i);
    if (not seen_best) {
      best = x;
      seen_best = true;
    } else {
      if (x > best) {
        second = best;
        best = x;
      } else {
        if (x < best and (second == -1 or x > second)) {
          second = x;
        }
      }
    }
    i = i + 1;
  }
  return second;
}
```
