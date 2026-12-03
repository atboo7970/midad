package main

import "fmt"

func main() {
	s := ""
	for i := 0; i < 5000; i++ {
		s += "ab"
	}
	fmt.Println(len(s))
}
