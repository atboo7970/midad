---
midad: "0.1"
module: salesreport
permissions:
  fs_read: ["*"]   # reads whatever file you point it at
---

# Sales report

Reads `examples/sales.json` and prints a plain-text monthly report.
Run it interpreted or compile the `report` function to a native binary —
both produce the same output.

```fn
function field(doc: string, path: string): string {
  return unwrap_or(json_get(doc, path), "?");
}

function report(path: string): string {
  if let Some(doc) = read_file(path) {
    let out = "Sales report: " + field(doc, "product");
    out = out + " (" + field(doc, "currency") + ")\n";
    out = out + "- " + field(doc, "sales.0.month") + ": " + field(doc, "sales.0.units") + " units, revenue " + field(doc, "sales.0.revenue") + "\n";
    out = out + "- " + field(doc, "sales.1.month") + ": " + field(doc, "sales.1.units") + " units, revenue " + field(doc, "sales.1.revenue") + "\n";
    out = out + "- " + field(doc, "sales.2.month") + ": " + field(doc, "sales.2.units") + " units, revenue " + field(doc, "sales.2.revenue") + "\n";
    return out;
  }
  return "could not read " + path;
}
```

```exec
print(report("examples/sales.json"));
```
