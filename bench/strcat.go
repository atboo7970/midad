package main

import "fmt"

func build(n int64) int {
	s := ""
	i := int64(0)
	for i < n {
		s = s + "ab"
		i++
	}
	return len(s)
}

func main() {
	fmt.Println(build(20000))
}
