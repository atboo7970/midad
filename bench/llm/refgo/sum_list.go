package main

import "fmt"

func main() {
	var xs []int
	for i := 1; i <= 100; i++ {
		xs = append(xs, i)
	}
	total := 0
	for _, v := range xs {
		total += v
	}
	fmt.Println(total)
}
