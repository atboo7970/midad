function esc(s) {
  return s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;").replace(/'/g, "&#39;");
}
function render(rows, ns) {
  let out = "<table>";
  for (const r of rows) {
    out += "<tr><td>" + esc(r) + "</td>";
    for (const n of ns) out += "<td>" + n + "</td>";
    out += "</tr>";
  }
  return out + "</table>";
}
const rows = "row".split("o");
const ns = [1, 2, 3];
let last = "";
for (let k = 0; k < 200000; k++) last = render(rows, ns);
console.log(last);
