package main


import (
	"fmt"
	"sort"
	"strings"
)


func main() {
	const sentence = "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."


	raw := strings.Split(sentence, " ")
	counts := make(map[string]int)
	for _, w := range raw {
		w = strings.Trim(w, ".,;")
		w = strings.ToLower(w)
		counts[w]++
	}


	words := make([]string, 0, len(counts))
	for w := range counts {
		words = append(words, w)
	}
	sort.Slice(words, func(i, j int) bool {
		if counts[words[i]] != counts[words[j]] {
			return counts[words[i]] > counts[words[j]]
		}
		return words[i] < words[j]
	})


	fmt.Printf("words %d\n", len(raw))
	fmt.Printf("distinct %d\n", len(counts))
	top := 3
	if len(words) < top {
		top = len(words)
	}
	for i := 0; i < top; i++ {
		fmt.Printf("top %s %d\n", words[i], counts[words[i]])
	}
}
