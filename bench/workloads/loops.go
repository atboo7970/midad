package main

import "fmt"

func main() {
	sum := 0
	for i := 0; i < 20000000; i++ {
		sum += i
	}
	fmt.Println(sum)
}
