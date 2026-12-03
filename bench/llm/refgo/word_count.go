package main

import (
	"fmt"
	"strings"
)

func main() {
	n := 0
	for _, w := range strings.Split("the cat sat on the cat mat", " ") {
		if w == "cat" {
			n++
		}
	}
	fmt.Println(n)
}
