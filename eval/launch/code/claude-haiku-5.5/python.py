from collections import Counter


SENTENCE = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."


words = []
for raw in SENTENCE.split(" "):
    word = raw.strip(".,;").lower()
    if word:
        words.append(word)


counts = Counter(words)
ranked = sorted(counts.items(), key=lambda item: (-item[1], item[0]))


print(f"words {len(words)}")
print(f"distinct {len(counts)}")
for word, count in ranked[:3]:
    print(f"top {word} {count}")
