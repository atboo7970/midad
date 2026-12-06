// Serve one dynamic route, the same route as routes.md and routes.js.
package main

import (
	"fmt"
	"net/http"
	"os"
	"strings"
)

func main() {
	port := "127.0.0.1:8080"
	if len(os.Args) > 1 {
		port = "127.0.0.1:" + os.Args[1]
	}
	http.HandleFunc("/k/", func(w http.ResponseWriter, r *http.Request) {
		id := strings.TrimPrefix(r.URL.Path, "/k/")
		q := r.URL.Query().Get("q")
		// The midad route answers a JSON string (respond(200, str) serialises it),
		// so this writes the same bytes rather than approximating the response.
		w.Header().Set("content-type", "application/json")
		fmt.Fprintf(w, "%q", id+"|"+q)
	})
	srv := &http.Server{Addr: port}
	if err := srv.ListenAndServe(); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
