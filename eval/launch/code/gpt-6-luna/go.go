package main


import (
	"fmt"
	"sort"
	"strings"
)


func main() {
	sentence := "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."


	counts := make(map[string]int)
	words := strings.Split(sentence, " ")


	for _, word := range words {
		word = strings.ToLower(strings.Trim(word, ".,;"))
		counts[word]++
	}


	type entry struct {
		word  string
		count int
	}


	entries := make([]entry, 0, len(counts))
	for word, count := range counts {
		entries = append(entries, entry{word, count})
	}


	sort.Slice(entries, func(i, j int) bool {
		if entries[i].count != entries[j].count {
			return entries[i].count > entries[j].count
		}
		return entries[i].word < entries[j].word
	})


	fmt.Printf("words %d\n", len(words))
	fmt.Printf("distinct %d\n", len(entries))


	limit := 3
	if len(entries) < limit {
		limit = len(entries)
	}
	for i := 0; i < limit; i++ {
		fmt.Printf("top %s %d\n", entries[i].word, entries[i].count)
	}
}
