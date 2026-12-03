package main

import "fmt"

func main() {
	total := 0
	for i := 0; i < 2000000000; i++ {
		if i%7 == 0 {
			total += i % 13
		} else {
			total++
		}
	}
	fmt.Println(total)
}
