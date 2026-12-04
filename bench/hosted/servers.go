// The same two routes the midad programs serve, in Go's standard library.
// usage: go run servers.go PORT
package main

import (
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"strconv"
	"strings"
)

type item struct {
	ID    int      `json:"id"`
	Name  string   `json:"name"`
	Price float64  `json:"price"`
	Tags  []string `json:"tags"`
	Ok    bool     `json:"ok"`
}

func main() {
	http.HandleFunc("/links/", func(w http.ResponseWriter, r *http.Request) {
		id := strings.TrimPrefix(r.URL.Path, "/links/")
		q := r.URL.Query().Get("q")
		w.Header().Set("content-type", "application/json")
		fmt.Fprintf(w, "\"%s|%s|%s\"", id, q, strconv.Itoa(0))
	})
	http.HandleFunc("/big", func(w http.ResponseWriter, r *http.Request) {
		xs := make([]item, 0)
		for i := 0; i < 500; i++ {
			xs = append(xs, item{i, "item-" + strconv.Itoa(i), 1.5, []string{"a", "b"}, true})
		}
		w.Header().Set("Content-Type", "application/json")
		json.NewEncoder(w).Encode(xs)
	})
	if err := http.ListenAndServe("127.0.0.1:"+os.Args[1], nil); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
