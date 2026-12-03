package main

import "fmt"

func isPrime(n int) bool {
	if n < 2 {
		return false
	}
	for d := 2; d*d <= n; d++ {
		if n%d == 0 {
			return false
		}
	}
	return true
}

func main() {
	n := 0
	for i := 2; i < 50; i++ {
		if isPrime(i) {
			n++
		}
	}
	fmt.Println(n)
}
