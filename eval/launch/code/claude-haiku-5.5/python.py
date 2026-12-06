import collections


SENTENCE = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."




def main():
    words = [w.strip(".,;").lower() for w in SENTENCE.split(" ")]
    counts = collections.Counter(words)


    print(f"words {len(words)}")
    print(f"distinct {len(counts)}")


    ranked = sorted(counts.items(), key=lambda kv: (-kv[1], kv[0]))
    for word, count in ranked[:3]:
        print(f"top {word} {count}")




if __name__ == "__main__":
    main()
