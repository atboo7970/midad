package main

import "fmt"

func main() {
	t := 0
	for i := 1; i <= 100; i++ {
		if i%2 == 0 {
			t += i
		}
	}
	fmt.Println(t)
}
