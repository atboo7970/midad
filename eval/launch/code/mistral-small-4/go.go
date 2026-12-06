package main


import (
	"fmt"
	"sort"
	"strings"
)


func main() {
	sentence := "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."


	// Split into words on single spaces
	words := strings.Fields(sentence)


	// Clean words: remove leading/trailing punctuation and convert to lowercase
	cleanWords := make([]string, len(words))
	for i, word := range words {
		cleanWord := strings.Trim(word, ".,;")
		cleanWords[i] = strings.ToLower(cleanWord)
	}


	// Count word frequencies
	freq := make(map[string]int)
	for _, word := range cleanWords {
		freq[word]++
	}


	// Get distinct word count
	distinctCount := len(freq)


	// Prepare list of (word, count) pairs for sorting
	type wordCount struct {
		word  string
		count int
	}
	var wordCounts []wordCount
	for word, count := range freq {
		wordCounts = append(wordCounts, wordCount{word, count})
	}


	// Sort by count descending, then by word ascending
	sort.Slice(wordCounts, func(i, j int) bool {
		if wordCounts[i].count != wordCounts[j].count {
			return wordCounts[i].count > wordCounts[j].count
		}
		return wordCounts[i].word < wordCounts[j].word
	})


	// Print report
	fmt.Printf("words %d\n", len(cleanWords))
	fmt.Printf("distinct %d\n", distinctCount)
	for i := 0; i < len(wordCounts) && i < 3; i++ {
		fmt.Printf("top %s %d\n", wordCounts[i].word, wordCounts[i].count)
	}
}
