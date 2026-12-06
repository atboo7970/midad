sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."
words = [w.strip(".,;").lower() for w in sentence.split(" ")]
counts = {}
for w in words:
    counts[w] = counts.get(w, 0) + 1
order = sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))
print(f"words {len(words)}")
print(f"distinct {len(counts)}")
for w, c in order[:3]:
    print(f"top {w} {c}")
