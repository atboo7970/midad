from collections import Counter


sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."


words = [word.strip(".,;").lower() for word in sentence.split(" ")]
counts = Counter(words)


print(f"words {len(words)}")
print(f"distinct {len(counts)}")


for word, count in sorted(counts.items(), key=lambda item: (-item[1], item[0]))[:3]:
    print(f"top {word} {count}")
