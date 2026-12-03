package main

import (
	"fmt"
	"strconv"
)

func main() {
	m := map[string]int{}
	for i := 0; i < 20000; i++ {
		m["k"+strconv.Itoa(i)] = i
	}
	fmt.Println(len(m))
}
