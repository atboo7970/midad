package main

import "fmt"

func larger(a, b int) int {
	if a > b {
		return a
	}
	return b
}

func main() {
	fmt.Println(larger(17, 42))
}
