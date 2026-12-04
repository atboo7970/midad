package main

import (
	"fmt"
	"strings"
)

func esc(s string) string {
	s = strings.ReplaceAll(s, "&", "&amp;")
	s = strings.ReplaceAll(s, "<", "&lt;")
	s = strings.ReplaceAll(s, ">", "&gt;")
	s = strings.ReplaceAll(s, "\"", "&quot;")
	return strings.ReplaceAll(s, "'", "&#39;")
}

func render(rows []string, ns []int) string {
	var b strings.Builder
	b.WriteString("<table>")
	for _, r := range rows {
		b.WriteString("<tr><td>")
		b.WriteString(esc(r))
		b.WriteString("</td>")
		for _, n := range ns {
			b.WriteString("<td>")
			fmt.Fprintf(&b, "%d", n)
			b.WriteString("</td>")
		}
		b.WriteString("</tr>")
	}
	b.WriteString("</table>")
	return b.String()
}

func main() {
	rows := strings.Split("row", "o")
	ns := []int{1, 2, 3}
	last := ""
	for k := 0; k < 200000; k++ {
		last = render(rows, ns)
	}
	fmt.Println(last)
}
