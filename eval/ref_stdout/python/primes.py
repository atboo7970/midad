found = 0
n = 2
out = []
while found < 10:
    is_p = True
    d = 2
    while d * d <= n:
        if n % d == 0:
            is_p = False
        d += 1
    if is_p:
        out.append(str(n))
        found += 1
    n += 1
print(" ".join(out))
