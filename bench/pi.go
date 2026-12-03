package main

import "fmt"

func pi4() float64 {
	s := 0.0
	k := 0.0
	sign := 1.0
	for k < 4000000.0 {
		s = s + sign/(2.0*k+1.0)
		sign = 0.0 - sign
		k = k + 1.0
	}
	return s * 4.0
}

func main() {
	fmt.Println(pi4())
}
