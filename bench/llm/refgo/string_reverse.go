package main

import "fmt"

func main() {
	s := "stressed"
	for i := len(s) - 1; i >= 0; i-- {
		fmt.Println(string(s[i]))
	}
}
