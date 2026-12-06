package main


import (
	"fmt"
	"sort"
	"strings"
)


func main() {
	const sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."


	counts := make(map[string]int)
	words := 0


	for _, raw := range strings.Split(sentence, " ") {
		w := strings.ToLower(strings.Trim(raw, ".,;"))
		if w == "" {
			continue
		}
		words++
		counts[w]++
	}


	type entry struct {
		word  string
		count int
	}
	entries := make([]entry, 0, len(counts))
	for w, c := range counts {
		entries = append(entries, entry{w, c})
	}
	sort.Slice(entries, func(i, j int) bool {
		if entries[i].count != entries[j].count {
			return entries[i].count > entries[j].count
		}
		return entries[i].word < entries[j].word
	})


	fmt.Printf("words %d\n", words)
	fmt.Printf("distinct %d\n", len(counts))
	for i := 0; i < len(entries) && i < 3; i++ {
		fmt.Printf("top %s %d\n", entries[i].word, entries[i].count)
	}
}
