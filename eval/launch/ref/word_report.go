package main

import (
	"fmt"
	"sort"
	"strings"
)

func main() {
	sentence := "The quick brown fox jumps over the lazy dog. The dog barks; the fox runs. A quick fox is a happy fox."
	parts := strings.Split(sentence, " ")
	counts := map[string]int{}
	for _, p := range parts {
		w := strings.ToLower(strings.Trim(p, ".,;"))
		counts[w]++
	}
	type wc struct {
		w string
		c int
	}
	var list []wc
	for w, c := range counts {
		list = append(list, wc{w, c})
	}
	sort.Slice(list, func(i, j int) bool {
		if list[i].c != list[j].c {
			return list[i].c > list[j].c
		}
		return list[i].w < list[j].w
	})
	fmt.Printf("words %d\n", len(parts))
	fmt.Printf("distinct %d\n", len(counts))
	for i := 0; i < 3 && i < len(list); i++ {
		fmt.Printf("top %s %d\n", list[i].w, list[i].c)
	}
}
