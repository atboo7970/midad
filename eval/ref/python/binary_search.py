def solve(nums, target):
    lo, hi = 0, len(nums)-1
    while lo <= hi:
        m = (lo+hi)//2
        if nums[m] == target:
            return m
        if nums[m] < target:
            lo = m+1
        else:
            hi = m-1
    return -1
