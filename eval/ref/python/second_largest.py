def solve(nums):
    u = sorted(set(nums))
    return u[-2] if len(u) >= 2 else -1
