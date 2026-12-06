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


	// Clean each word: remove leading/trailing punctuation and lowercase
	cleanWords := make([]string, len(words))
	for i, w := range words {
		w = strings.Trim(w, ".,;")
		cleanWords[i] = strings.ToLower(w)
	}


	// Count word frequencies
	freq := make(map[string]int)
	for _, w := range cleanWords {
		freq[w]++
	}


	// Prepare list of distinct words for sorting
	distinct := make([]string, 0, len(freq))
	for w := range freq {
		distinct = append(distinct, w)
	}


	// Sort distinct words alphabetically for tie-breaking
	sort.Strings(distinct)


	// Sort by frequency descending, then alphabetically ascending
	sort.Slice(distinct, func(i, j int) bool {
		if freq[distinct[i]] != freq[distinct[j]] {
			return freq[distinct[i]] > freq[distinct[j]]
		}
		return distinct[i] < distinct[j]
	})


	// Print report
	fmt.Println("words", len(cleanWords))
	fmt.Println("distinct", len(distinct))
	for i := 0; i < len(distinct) && i < 3; i++ {
		fmt.Println("top", distinct[i], freq[distinct[i]])
	}
}
