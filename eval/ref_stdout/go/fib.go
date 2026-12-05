package main

import "fmt"

func main() {
	a, b := 1, 1
	for i := 3; i <= 20; i++ {
		a, b = b, a+b
	}
	fmt.Println(b)
}
