package main


import (
	"fmt"
	"sort"
	"strings"
)


type entry struct {
	word  string
	count int
}


func main() {
	sentence := "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."


	counts := make(map[string]int)
	words := strings.Split(sentence, " ")


	for _, word := range words {
		word = strings.Trim(word, ".,;")
		word = strings.ToLower(word)
		counts[word]++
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
	fmt.Printf("distinct %d\n", len(counts))


	limit := 3
	if len(entries) < limit {
		limit = len(entries)
	}
	for _, item := range entries[:limit] {
		fmt.Printf("top %s %d\n", item.word, item.count)
	}
}
