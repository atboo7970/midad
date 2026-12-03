package main

import (
	"encoding/json"
	"fmt"
)

func main() {
	var doc struct {
		Name string `json:"name"`
		Age  int    `json:"age"`
	}
	if err := json.Unmarshal([]byte(`{"name": "ada", "age": 36}`), &doc); err != nil {
		fmt.Println("?")
		return
	}
	fmt.Println(doc.Name)
}
