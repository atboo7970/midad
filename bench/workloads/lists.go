package main

import "fmt"

func main() {
	xs := []int{}
	for i := 0; i < 20000; i++ {
		xs = append(xs, i)
	}
	sum := 0
	for _, v := range xs {
		sum += v
	}
	fmt.Println(sum)
}
