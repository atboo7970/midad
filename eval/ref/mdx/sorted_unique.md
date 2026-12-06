```fn
function solve(nums: list): list {
  let out = [];
  let i = 0;
  sort(nums);
  let s = nums;
  while (i < len(s)) {
    if (len(out) == 0 or at(out, len(out) - 1) != at(s, i)) {
      push(out, at(s, i));
    }
    i = i + 1;
  }
  return out;
}
```
