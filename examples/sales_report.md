---
mdx: "0.1"
module: salesreport
---

# Sales report

Reads `examples/sales.json` and prints a plain-text monthly report.
Run it interpreted or compile the `report` function to a native binary —
both produce the same output.

```fn
function report(path: string): string {
  const doc = read_file(path);
  if (doc == "") {
    return "could not read " + path;
  }
  let out = "Sales report: " + json_get(doc, "product");
  out = out + " (" + json_get(doc, "currency") + ")\n";
  out = out + "- " + json_get(doc, "sales.0.month") + ": " + json_get(doc, "sales.0.units") + " units, revenue " + json_get(doc, "sales.0.revenue") + "\n";
  out = out + "- " + json_get(doc, "sales.1.month") + ": " + json_get(doc, "sales.1.units") + " units, revenue " + json_get(doc, "sales.1.revenue") + "\n";
  out = out + "- " + json_get(doc, "sales.2.month") + ": " + json_get(doc, "sales.2.units") + " units, revenue " + json_get(doc, "sales.2.revenue") + "\n";
  return out;
}
```

```exec
print(report("examples/sales.json"));
```
