package main

import "fmt"

func isPrime(n int64) bool {
	if n < 2 {
		return false
	}
	i := int64(2)
	for i*i <= n {
		if n%i == 0 {
			return false
		}
		i++
	}
	return true
}

func countPrimes(n int64) int64 {
	c := int64(0)
	k := int64(2)
	for k < n {
		if isPrime(k) {
			c++
		}
		k++
	}
	return c
}

func main() {
	fmt.Println(countPrimes(20000))
}
