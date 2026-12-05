a, b = 1, 1
for _ in range(3, 21):
    a, b = b, a + b
print(b)
