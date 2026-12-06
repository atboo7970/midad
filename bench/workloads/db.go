// A group-by over 200,000 records: the CPU side of a query, no storage engine.
package main

import (
	"fmt"
	"strconv"
)

func main() {
	sums := map[string]int{}
	counts := map[string]int{}
	for i := 0; i < 200000; i++ {
		key := "r" + strconv.Itoa(i%97)
		amount := (i * 7) % 1000
		sums[key] += amount
		counts[key]++
	}
	total := 0
	for k := 0; k < 97; k++ {
		key := "r" + strconv.Itoa(k)
		total += sums[key]
		fmt.Printf("%s=%d/%d\n", key, sums[key], counts[key])
	}
	fmt.Printf("total=%d\n", total)
}
