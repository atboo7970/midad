---
midad: "0.1"
module: tests
imports:
  - ./units.md
---

# every test

Three groups, run in order: the vocabulary (spelling, plurals, families, weights),
the rule's branches, and the rows that used to be wrong. `midad run .` from this
directory prints one line per case and then the count of failures; `tests/run.sh`
turns that count into an exit code.

```fn
function check_text(label: string, got: string, want: string): number {
  if (got == want) {
    print("ok    " + label);
    return 0;
  }
  print("FAIL  " + label + " | got " + got + " | want " + want);
  return 1;
}

function check_close(label: string, got: float, want: float): number {
  let diff = got - want;
  if (diff < 0.0) {
    diff = 0.0 - diff;
  }
  if (diff < 0.005) {
    print("ok    " + label);
    return 0;
  }
  print("FAIL  " + label + " | got " + str(got) + " | want " + str(want));
  return 1;
}

function check_true(label: string, got: boolean): number {
  if (got) {
    print("ok    " + label);
    return 0;
  }
  print("FAIL  " + label + " | want true");
  return 1;
}

// `how` is a string inside a map, so it is read back with `str`.
function field(m: map, key: string): string {
  let v = get(m, key);
  if (is_null(v)) {
    return "";
  }
  return str(v);
}

function number_in(m: map, key: string): float {
  return float_or(field(m, key), -999.0);
}
```

## The vocabulary

No dish is involved here, so a failure means a table moved, not the rule.

```fn
function run_vocabulary(): number {
  let fails = 0;

  // Spelling: only ة and ى fold, plus trim and lowercase.
  fails = fails + check_text("normalize folds ة", units.normalize("ملوخية"), "ملوخيه");
  fails = fails + check_text("normalize folds ى", units.normalize("مسقعة"), "مسقعه");
  fails = fails + check_text("normalize trims and lowercases", units.normalize("  PLATE "), "plate");
  fails = fails + check_text("normalize leaves hamza alone", units.normalize("أكواب"), "أكواب");

  // Arabic-Indic and Persian digits become ASCII, so number parsing works.
  fails = fails + check_text("Arabic-Indic digits", units.ascii_digits("٤٢"), "42");
  fails = fails + check_text("Persian digits", units.ascii_digits("۱۲"), "12");
  fails = fails + check_text("digits pass through", units.ascii_digits("10"), "10");

  // One canonical singular per word.
  fails = fails + check_text("unit_key كوباية", units.unit_key("كوباية"), "كوب");
  fails = fails + check_text("unit_key كاس", units.unit_key("كاس"), "كوب");
  fails = fails + check_text("unit_key صحن", units.unit_key("صحن"), "طبق");
  fails = fails + check_text("unit_key ملعقة", units.unit_key("ملعقة"), "معلقه");
  fails = fails + check_text("unit_key سندوتش", units.unit_key("سندوتش"), "ساندوتش");
  fails = fails + check_text("unit_key dual طبقين", units.unit_key("طبقين"), "طبق");
  fails = fails + check_text("unit_key plural اطباق", units.unit_key("اطباق"), "طبق");
  fails = fails + check_text("unit_key English plural", units.unit_key("spoons"), "spoon");

  // The general weight of a container, Arabic and Latin on the same table.
  fails = fails + check_close("طبق weighs 300", units.container_grams("طبق"), 300.0);
  fails = fails + check_close("صحن weighs 300", units.container_grams("صحن"), 300.0);
  fails = fails + check_close("كوب weighs 200", units.container_grams("كوب"), 200.0);
  fails = fails + check_close("كاس weighs 200", units.container_grams("كاس"), 200.0);
  fails = fails + check_close("معلقة weighs 15", units.container_grams("معلقة"), 15.0);
  fails = fails + check_close("حبة weighs 100", units.container_grams("حبة"), 100.0);
  fails = fails + check_close("بيضة weighs 55", units.container_grams("بيضة"), 55.0);
  fails = fails + check_close("plate weighs 300", units.container_grams("plate"), 300.0);
  fails = fails + check_close("bowl weighs 300", units.container_grams("bowl"), 300.0);
  fails = fails + check_close("spoon weighs 15", units.container_grams("spoon"), 15.0);
  fails = fails + check_close("cup weighs 200", units.container_grams("cup"), 200.0);
  fails = fails + check_close("piece weighs 100", units.container_grams("piece"), 100.0);
  fails = fails + check_close("an unknown container is 0", units.container_grams("برطمان"), 0.0);

  // Families: the Arabic and the Latin word have to land in the same one.
  fails = fails + check_text("طبق is plate", units.family("طبق"), "plate");
  fails = fails + check_text("صحن is plate", units.family("صحن"), "plate");
  fails = fails + check_text("plate is plate", units.family("plate"), "plate");
  fails = fails + check_text("bowl is plate", units.family("bowl"), "plate");
  fails = fails + check_text("plates is plate", units.family("plates"), "plate");
  fails = fails + check_text("حبة is piece", units.family("حبة"), "piece");
  fails = fails + check_text("حبات is piece", units.family("حبات"), "piece");
  fails = fails + check_text("قطعة is piece", units.family("قطعة"), "piece");
  fails = fails + check_text("بيضة is piece", units.family("بيضة"), "piece");
  fails = fails + check_text("piece is piece", units.family("piece"), "piece");
  fails = fails + check_text("كوباية is cup", units.family("كوباية"), "cup");
  fails = fails + check_text("كاس is cup", units.family("كاس"), "cup");
  fails = fails + check_text("glass is cup", units.family("glass"), "cup");
  fails = fails + check_text("معلقة is spoon", units.family("معلقة"), "spoon");
  fails = fails + check_text("معالق is spoon", units.family("معالق"), "spoon");
  fails = fails + check_text("spoon is spoon", units.family("spoon"), "spoon");
  fails = fails + check_text("رغيف is loaf", units.family("رغيف"), "loaf");
  fails = fails + check_text("loaf is loaf", units.family("loaf"), "loaf");
  fails = fails + check_text("an unknown word is its own family", units.family("برطمان"), "برطمان");
  fails = fails + check_text("an empty word has no family", units.family(""), "");

  // A plural the table never met still lands in its stem's family.
  fails = fails + check_text("شريحات is slice", units.family("شريحات"), "slice");
  fails = fails + check_text("سندوتشات is sandwich", units.family("سندوتشات"), "sandwich");

  return fails;
}
```

## The rule, one branch at a time

Every case states the `how` it expects, because a number can come out right by
the wrong branch.

```fn
function run_rule(): number {
  let fails = 0;

  // Same family: the dish's unit answers, and the container's general weight is
  // not used at all.
  let a = units.convert(1.0, "plate", "طبق", 320.0);
  fails = fails + check_close("plate on a طبق dish is 320 g", number_in(a, "grams"), 320.0);
  fails = fails + check_text("plate on a طبق dish answers by unit", field(a, "how"), "unit");
  fails = fails + check_close("plate on a طبق dish is one portion", number_in(a, "portions"), 1.0);

  let b = units.convert(4.0, "حبات", "قطعة", 90.0);
  fails = fails + check_close("4 حبات on a قطعة dish is 360 g", number_in(b, "grams"), 360.0);
  fails = fails + check_text("4 حبات answers by unit", field(b, "how"), "unit");

  // Different family: the container weight converts through the serving weight,
  // so two cups of a 50 g bag dish is eight portions.
  let c = units.convert(2.0, "كوباية", "كيس", 50.0);
  fails = fails + check_close("2 كوباية on a كيس dish is 400 g", number_in(c, "grams"), 400.0);
  fails = fails + check_close("2 كوباية on a كيس dish is 8 portions", number_in(c, "portions"), 8.0);
  fails = fails + check_text("2 كوباية answers by container", field(c, "how"), "container");

  // A piece word on a plate dish is a different family, so the piece weight
  // applies and the dish's serving weight does not.
  let d = units.convert(4.0, "حبات", "طبق", 150.0);
  fails = fails + check_close("4 حبات on a طبق dish is 400 g", number_in(d, "grams"), 400.0);
  fails = fails + check_text("4 حبات on a طبق dish answers by container", field(d, "how"), "container");

  // The three units that never convert.
  let e = units.convert(100.0, "جرام", "طبق", 320.0);
  fails = fails + check_close("100 جرام is 100 g", number_in(e, "grams"), 100.0);
  fails = fails + check_text("100 جرام answers by grams", field(e, "how"), "grams");
  fails = fails + check_close("100 جرام is 0.31 of a 320 g طبق", number_in(e, "portions"), 0.31);

  let f = units.convert(0.5, "كيلو", "طبق", 320.0);
  fails = fails + check_close("نص كيلو is 500 g", number_in(f, "grams"), 500.0);
  fails = fails + check_text("نص كيلو answers by kilo", field(f, "how"), "kilo");

  let g = units.convert(1.0, "شوية", "طبق", 320.0);
  fails = fails + check_close("شوية is 75 g", number_in(g, "grams"), 75.0);
  fails = fails + check_text("شوية answers by pinch", field(g, "how"), "pinch");
  fails = fails + check_true("شوية is flagged assumed", field(g, "assumed") == "true");

  // No unit word: the number counts servings.
  let h = units.convert(2.0, "", "طبق", 320.0);
  fails = fails + check_close("2 with no unit is two servings", number_in(h, "grams"), 640.0);
  fails = fails + check_text("no unit answers by serving", field(h, "how"), "serving");

  // A dish with no serving weight of its own falls back to 150 g.
  let i = units.convert(1.0, "", "طبق", 0.0);
  fails = fails + check_close("a dish with no grams falls back to 150", number_in(i, "grams"), 150.0);

  // An unknown container word is not guessed at: it is 150 g, flagged.
  let j = units.convert(1.0, "برطمان", "طبق", 320.0);
  fails = fails + check_close("an unknown container is 150 g", number_in(j, "grams"), 150.0);
  fails = fails + check_text("an unknown container answers by container", field(j, "how"), "container");
  fails = fails + check_true("an unknown container is flagged assumed", field(j, "assumed") == "true");

  // Reading a phrase.
  let q1 = units.quantity("٤ حبات محشي فلفل");
  fails = fails + check_close("phrase quantity ٤", number_in(q1, "qty"), 4.0);
  fails = fails + check_text("a plural is stored as its singular", field(q1, "unit"), "حبه");

  let q2 = units.quantity("نص كيلو فراخ");
  fails = fails + check_close("phrase quantity نص", number_in(q2, "qty"), 0.5);
  fails = fails + check_text("phrase unit كيلو", field(q2, "unit"), "كيلو");

  let q3 = units.quantity("١٠٠ جرام ملوخية");
  fails = fails + check_close("phrase quantity ١٠٠", number_in(q3, "qty"), 100.0);
  fails = fails + check_text("phrase unit جرام", field(q3, "unit"), "جرام");

  let q4 = units.quantity("طبقين ملوخية");
  fails = fails + check_close("a dual sets the quantity", number_in(q4, "qty"), 2.0);
  fails = fails + check_text("a dual sets the unit", field(q4, "unit"), "طبق");

  let q5 = units.quantity("ملاعق عسل");
  fails = fails + check_close("a plural with no number counts two", number_in(q5, "qty"), 2.0);
  fails = fails + check_text("a plural sets the unit", field(q5, "unit"), "معلقه");

  let q6 = units.quantity("شوية سكر");
  fails = fails + check_close("شوية sets the quantity", number_in(q6, "qty"), 1.0);
  fails = fails + check_text("شوية sets the unit", field(q6, "unit"), "شويه");

  let q7 = units.quantity("برطمان مربى");
  fails = fails + check_text("an unknown container leaves the unit empty", field(q7, "unit"), "");
  fails = fails + check_close("a phrase with no number counts one", number_in(q7, "qty"), 1.0);
  fails = fails + check_true("a phrase with no number is assumed", field(q7, "assumed") == "true");

  // The one-call form, phrase in, grams out.
  let w = units.grams("٣ معالق عسل", "ملعقة", 21.0);
  fails = fails + check_close("3 spoons of honey is 63 g", number_in(w, "grams"), 63.0);
  fails = fails + check_text("3 spoons of honey answers by unit", field(w, "how"), "unit");

  return fails;
}
```

## The five that were wrong, and the ones that were right

The dish weights are the app's own rows, so these numbers are the ones a user
saw. Before the families were unified a Latin container word and a plural like
«حبات» fell outside the dish's family, so the general container weight answered
instead of the dish's unit: a plate of molokhia came out 300 g rather than 320, a
bowl of moussaka 300 rather than 250, a spoon of honey 15 rather than 21, a plate
of fries 300 rather than 150, and four stuffed peppers 400 rather than 360.

```fn
function run_regressions(): number {
  let fails = 0;

  // 1. plate ملوخية باللحمة | طبق | 320 g | was 300
  let molokhia = units.grams("plate ملوخية باللحمة", "طبق", 320.0);
  fails = fails + check_close("plate ملوخية باللحمة is 320 g", number_in(molokhia, "grams"), 320.0);
  fails = fails + check_text("plate ملوخية باللحمة answers by unit", field(molokhia, "how"), "unit");

  // 2. bowl مسقعة | طبق | 250 g | was 300
  let moussaka = units.grams("bowl مسقعة", "طبق", 250.0);
  fails = fails + check_close("bowl مسقعة is 250 g", number_in(moussaka, "grams"), 250.0);
  fails = fails + check_text("bowl مسقعة answers by unit", field(moussaka, "how"), "unit");

  // 3. spoon عسل | ملعقة | 21 g | was 15
  let honey = units.grams("spoon عسل", "ملعقة", 21.0);
  fails = fails + check_close("spoon عسل is 21 g", number_in(honey, "grams"), 21.0);
  fails = fails + check_text("spoon عسل answers by unit", field(honey, "how"), "unit");

  // 4. plate بطاطس مقلية | طبق | 150 g | was 300 (and 444 kcal was 222)
  let fries = units.grams("plate بطاطس مقلية", "طبق", 150.0);
  fails = fails + check_close("plate بطاطس مقلية is 150 g", number_in(fries, "grams"), 150.0);
  fails = fails + check_text("plate بطاطس مقلية answers by unit", field(fries, "how"), "unit");

  // 5. 4 حبات محشي فلفل | قطعة | 90 g | was 400
  let peppers = units.grams("4 حبات محشي فلفل", "قطعة", 90.0);
  fails = fails + check_close("4 حبات محشي فلفل is 360 g", number_in(peppers, "grams"), 360.0);
  fails = fails + check_text("4 حبات محشي فلفل answers by unit", field(peppers, "how"), "unit");

  // The same five said the Arabic way, which was right before and stays right.
  let arabic = units.grams("طبق ملوخية باللحمة", "طبق", 320.0);
  fails = fails + check_close("طبق ملوخية باللحمة is 320 g", number_in(arabic, "grams"), 320.0);
  fails = fails + check_text("طبق ملوخية باللحمة answers by unit", field(arabic, "how"), "unit");

  let pieces = units.grams("٤ قطع محشي فلفل", "قطعة", 90.0);
  fails = fails + check_close("٤ قطع محشي فلفل is 360 g", number_in(pieces, "grams"), 360.0);
  fails = fails + check_text("٤ قطع محشي فلفل answers by unit", field(pieces, "how"), "unit");

  // حتة is the same family as قطعة, so it counts as the dish's unit too.
  let hattat = units.grams("٤ حتت محشي فلفل", "قطعة", 90.0);
  fails = fails + check_close("٤ حتت محشي فلفل is 360 g", number_in(hattat, "grams"), 360.0);
  fails = fails + check_text("٤ حتت محشي فلفل answers by unit", field(hattat, "how"), "unit");

  // Rows that were right before the fix and must not move now.
  let tea = units.grams("٢ كوباية شاي بلبن", "كوب", 200.0);
  fails = fails + check_close("2 كوباية شاي is 400 g", number_in(tea, "grams"), 400.0);
  fails = fails + check_text("2 كوباية شاي answers by unit", field(tea, "how"), "unit");

  let spoons = units.grams("٣ معالق عسل", "ملعقة", 21.0);
  fails = fails + check_close("3 معالق عسل is 63 g", number_in(spoons, "grams"), 63.0);

  let kilo = units.grams("نص كيلو فراخ مشوية", "طبق", 350.0);
  fails = fails + check_close("نص كيلو is 500 g", number_in(kilo, "grams"), 500.0);
  fails = fails + check_text("نص كيلو answers by kilo", field(kilo, "how"), "kilo");

  let grams100 = units.grams("١٠٠ جرام ملوخية باللحمة", "طبق", 320.0);
  fails = fails + check_close("100 جرام is 100 g", number_in(grams100, "grams"), 100.0);
  fails = fails + check_text("100 جرام answers by grams", field(grams100, "how"), "grams");

  let bread = units.grams("٢ رغيف عيش بلدي", "رغيف", 90.0);
  fails = fails + check_close("2 رغيف is 180 g", number_in(bread, "grams"), 180.0);
  fails = fails + check_text("2 رغيف answers by unit", field(bread, "how"), "unit");

  let dual = units.grams("طبقين ملوخية باللحمة", "طبق", 320.0);
  fails = fails + check_close("طبقين is 640 g", number_in(dual, "grams"), 640.0);
  fails = fails + check_close("طبقين is two portions", number_in(dual, "portions"), 2.0);

  // A container of a different family still converts, before and after.
  let chips = units.grams("٢ كوباية شيبسي", "كيس", 50.0);
  fails = fails + check_close("2 كوباية شيبسي is 400 g", number_in(chips, "grams"), 400.0);
  fails = fails + check_text("2 كوباية شيبسي answers by container", field(chips, "how"), "container");

  return fails;
}
```

```exec
print("midad-units");
let fails = 0;
fails = fails + run_vocabulary();
fails = fails + run_rule();
fails = fails + run_regressions();
print("");
print("failures: " + str(fails));
```
