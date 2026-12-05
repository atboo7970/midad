package main

import (
	"fmt"
	"strconv"
	"strings"
)

func main() {
	found, n := 0, 2
	out := []string{}
	for found < 10 {
		isP := true
		for d := 2; d*d <= n; d++ {
			if n%d == 0 {
				isP = false
			}
		}
		if isP {
			out = append(out, strconv.Itoa(n))
			found++
		}
		n++
	}
	fmt.Println(strings.Join(out, " "))
}
