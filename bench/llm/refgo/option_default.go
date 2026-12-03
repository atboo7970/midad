package main

import "fmt"

func positive(n int) (int, bool) {
	if n > 0 {
		return n, true
	}
	return 0, false
}

func main() {
	v, ok := positive(-3)
	if !ok {
		v = 0
	}
	fmt.Println(v)
}
