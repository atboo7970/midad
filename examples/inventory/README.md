# inventory: a medium-size example

Two programs over one document. `report.md` builds a map from a JSON string,
sums it, converts a rate through a result, and lists what to reorder.
`check_stock.md` answers one question per item, with options for "not stocked"
and `?` for "propagate the missing value".

```
midad run examples/inventory/report.md
midad run examples/inventory/check_stock.md
midad build examples/inventory/report.md --native-all -o /tmp/report && /tmp/report
```

Both programs print the same lines through the interpreter and through the C
backend. `data.json` is the same document as the string inside each program, for
reading; the C backend has no file reads, so each program carries its own copy
instead of sharing a module.
