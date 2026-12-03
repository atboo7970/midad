---
midad: "0.1"
module: job_tracker
permissions:
  fs_read: ["applications.json"]
---
# Job application tracker

Reads `applications.json` from the working directory and prints a report:
counts by status, plus the open applications that have had no contact since
a cutoff date.

Dates are ISO (`YYYY-MM-DD`), so lexicographic string order is date order.
The two date arguments come from the shell (`run.sh`) so the program itself
stays deterministic and testable.

```fn
function field(doc: string, i: number, name: string): string {
  return unwrap_or(json_get(doc, str(i) + "." + name), "");
}

function report(today: string, cutoff: string): string {
  const loaded = read_file("applications.json");
  if is_none(loaded) {
    return "cannot read applications.json\n";
  }
  const doc = unwrap_or(loaded, "");
  let i = 0;
  let total = 0;
  let applied = 0;
  let interview = 0;
  let offer = 0;
  let rejected = 0;
  let stale = 0;
  let lines = "";
  let running = true;
  while (running) {
    const company = field(doc, i, "company");
    if (company == "") {
      running = false;
    } else {
      total = total + 1;
      const status = field(doc, i, "status");
      if (status == "applied") {
        applied = applied + 1;
      }
      if (status == "interview") {
        interview = interview + 1;
      }
      if (status == "offer") {
        offer = offer + 1;
      }
      if (status == "rejected") {
        rejected = rejected + 1;
      }
      let last = field(doc, i, "last_follow_up");
      if (last == "") {
        last = field(doc, i, "applied");
      }
      const active = status == "applied" || status == "interview";
      if (active && last < cutoff) {
        stale = stale + 1;
        lines = lines + "  - " + company + " / " + field(doc, i, "role") + " (" + status + ", last contact " + last + ")\n";
      }
      i = i + 1;
    }
  }
  let out = "Job application tracker - as of " + today + "\n";
  out = out + "Applications: " + str(total) + "\n";
  out = out + "By status: applied " + str(applied) + ", interview " + str(interview) + ", offer " + str(offer) + ", rejected " + str(rejected) + "\n";
  if (stale == 0) {
    out = out + "Needs follow-up: none\n";
  } else {
    out = out + "Needs follow-up (" + str(stale) + ", no contact since " + cutoff + "):\n" + lines;
  }
  return out;
}
```

```exec
print(report("2026-12-03", "2026-11-03"));
```
