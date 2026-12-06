sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."


# Process the sentence
words = sentence.split()
processed_words = []
for word in words:
    cleaned_word = word.strip('.,;')
    processed_words.append(cleaned_word.lower())


# Generate report
word_count = len(processed_words)
distinct_words = set(processed_words)
distinct_count = len(distinct_words)


# Count word frequencies
from collections import defaultdict
freq = defaultdict(int)
for word in processed_words:
    freq[word] += 1


# Sort by frequency (descending) and then alphabetically (ascending)
sorted_words = sorted(freq.items(), key=lambda item: (-item[1], item[0]))


# Print report
print(f"words {word_count}")
print(f"distinct {distinct_count}")
for word, count in sorted_words[:3]:
    print(f"top {word} {count}")
