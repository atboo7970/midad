def solve(nums):
    out = []
    for n in nums:
        if n not in out:
            out.append(n)
    return out
