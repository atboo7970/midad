#!/usr/bin/env python3
# -*- coding: utf-8 -*-


sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."


# Step 1: Split into words on single spaces
words = sentence.split()


# Step 2: Remove leading/trailing '.', ',', ';'
cleaned_words = []
for word in words:
    cleaned = word.strip(".,;")
    cleaned_words.append(cleaned)


# Step 3: Convert to lowercase
lower_words = [word.lower() for word in cleaned_words]


# Count word frequencies
from collections import Counter
word_counts = Counter(lower_words)


# Get total words and distinct words
total_words = len(lower_words)
distinct_words = len(word_counts)


# Get top 3 most frequent words, ties broken alphabetically
top_words = word_counts.most_common()
# Sort by frequency descending, then by word ascending
top_words.sort(key=lambda x: (-x[1], x[0]))
top_three = top_words[:3]


# Print the report
print(f"words {total_words}")
print(f"distinct {distinct_words}")
for word, count in top_three:
    print(f"top {word} {count}")
