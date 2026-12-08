---
midad: "0.1"
module: units
---

# units

Arabic says a quantity in the container or the piece it came in: "طبق ملوخية",
"٢ كوباية شاي", "٤ حبات محشي", and, from menus, "plate molokhia" or "spoon honey".
A food table says something different: each dish has **one** unit of its own and
the grams that unit weighs ("ملوخية باللحمة: طبق، ٣٢٠ جم"). Turning the first into
grams is this library's whole job.

It does that in three steps, and each step is a table you can read:

1. **A word becomes a family.** طبق، صحن، plate and bowl are all the `plate`
   family; حبة، حتة، قطعة، بيضة، piece are all the `piece` family; كوباية، كاس،
   glass and cup are all the `cup` family. Spelling and number stop mattering
   here.
2. **A family has a general weight.** A `plate` is 300 g, a `spoon` is 15 g, a
   `piece` is 100 g, whatever is on it. This is the fallback, not the answer.
3. **The dish's own unit wins when the families match.** If the word someone
   said is in the same family as the dish's own unit, that unit is the unit they
   meant and the general container weight is not used at all: "plate ملوخية" is
   one plate of molokhia, and molokhia's plate weighs 320 g, not 300. Only when
   the families differ does the general container weight get converted through
   the dish's serving weight.

The rule is written out for a port in [DOCS.md](DOCS.md); this file is the
implementation.

## API

    units.normalize(word)                      spelling normalisation only
    units.unit_key(word)                       the word as one canonical singular
    units.family(word)                         the family a unit word belongs to
    units.container_grams(word)                the general weight, 0.0 when unknown
    units.number_of(word)                      a number word or digits as a float, -1.0 when not a number
    units.quantity(text)                       {qty, unit, assumed} from a phrase
    units.convert(qty, unit, dish_unit, dish_grams)   {grams, portions, how, assumed}
    units.grams(text, dish_unit, dish_grams)   the same, from a phrase

`how` says which branch answered: `"unit"` (the dish's own unit), `"container"`
(the general container weight), `"grams"`, `"kilo"`, `"pinch"` (شوية) or
`"serving"` (no unit word at all, so the number counts servings).

## Spelling

Two normalisations only, and both are the app's: `ة` folds to `ه` and `ى` folds
to `ي`, then the word is trimmed and lowercased so `PLATE` is `plate`. Nothing
else is folded: a port that strips hamza or diacritics will disagree with this
one on words like «أكواب», which is listed as an alias instead.

```fn
function normalize(word: string): string {
  let w = trim(lower(word));
  w = replace(w, "ة", "ه");
  w = replace(w, "ى", "ي");
  return w;
}
```

`bare` drops a leading و, because "و٢ معالق" is the same quantity as "٢ معالق".
It only drops it from a word that is not already known, because «واحد» starts with
a و and is still one: a number word, a plural or a container keeps its first
letter.

```fn
function bare(word: string): string {
  if (has(number_words(), word) or has(singulars(), word) or container_grams(word) > 0.0) {
    return word;
  }
  if (starts_with(word, "و") and len(word) > 2) {
    return substr(word, 1, len(word) - 1);
  }
  return word;
}
```

Digits arrive in Arabic-Indic (٠-٩), Persian (۰-۹) or ASCII. They are all mapped
to ASCII before anything tries to read a number.

```fn
function digit_map(): map {
  let m = {};
  m = put(m, "٠", 0);
  m = put(m, "١", 1);
  m = put(m, "٢", 2);
  m = put(m, "٣", 3);
  m = put(m, "٤", 4);
  m = put(m, "٥", 5);
  m = put(m, "٦", 6);
  m = put(m, "٧", 7);
  m = put(m, "٨", 8);
  m = put(m, "٩", 9);
  m = put(m, "۰", 0);
  m = put(m, "۱", 1);
  m = put(m, "۲", 2);
  m = put(m, "۳", 3);
  m = put(m, "۴", 4);
  m = put(m, "۵", 5);
  m = put(m, "۶", 6);
  m = put(m, "۷", 7);
  m = put(m, "۸", 8);
  m = put(m, "۹", 9);
  return m;
}

function ascii_digits(text: string): string {
  let digits = digit_map();
  let out = "";
  for ch in chars(text) {
    if (has(digits, ch)) {
      out = out + str(get(digits, ch));
    } else {
      out = out + ch;
    }
  }
  return out;
}
```

## One word, one singular

Plurals and duals are a table, not a stemmer, because Arabic breaks the rules
more often than it follows them: «ملاعق» is a spoon plural, «طبقين» is two
plates, and «اطباق» is plates again. A dual says two on its own, so it also sets
the quantity.

```fn
function singulars(): map {
  let m = {};
  m = put(m, "طبقين", "طبق");
  m = put(m, "صحنين", "طبق");
  m = put(m, "اطباق", "طبق");
  m = put(m, "صحون", "طبق");
  m = put(m, "كوبين", "كوب");
  m = put(m, "كوبايتين", "كوب");
  m = put(m, "كبايتين", "كوب");
  m = put(m, "كبايات", "كوب");
  m = put(m, "اكواب", "كوب");
  m = put(m, "معلقتين", "معلقه");
  m = put(m, "ملعقتين", "معلقه");
  m = put(m, "ملاعق", "معلقه");
  m = put(m, "معالق", "معلقه");
  m = put(m, "قطعتين", "قطعه");
  m = put(m, "قطعتان", "قطعه");
  m = put(m, "قطع", "قطعه");
  m = put(m, "حتتين", "حته");
  m = put(m, "حتت", "قطعه");
  m = put(m, "حبتين", "حبه");
  m = put(m, "حبات", "حبه");
  m = put(m, "بيضتين", "بيضه");
  m = put(m, "شريحتين", "شريحه");
  m = put(m, "شريحات", "شريحه");
  m = put(m, "شرايح", "شريحه");
  m = put(m, "رغيفين", "رغيف");
  m = put(m, "رغفان", "رغيف");
  m = put(m, "ارغفه", "رغيف");
  m = put(m, "ارغفة", "رغيف");
  m = put(m, "ساندوتشين", "ساندوتش");
  m = put(m, "سندوتشين", "ساندوتش");
  m = put(m, "ساندوتشات", "ساندوتش");
  m = put(m, "سندوتشات", "ساندوتش");
  m = put(m, "كيسين", "كيس");
  m = put(m, "اكياس", "كيس");
  m = put(m, "علبتين", "علبه");
  m = put(m, "علب", "علبه");
  m = put(m, "قرصين", "قرص");
  m = put(m, "اقراص", "قرص");
  m = put(m, "سيخين", "سيخ");
  m = put(m, "اسياخ", "سيخ");
  m = put(m, "فنجانين", "فنجان");
  m = put(m, "فناجين", "فنجان");
  m = put(m, "plates", "plate");
  m = put(m, "bowls", "bowl");
  m = put(m, "cups", "cup");
  m = put(m, "glasses", "glass");
  m = put(m, "pieces", "piece");
  m = put(m, "spoons", "spoon");
  m = put(m, "loaves", "loaf");
  m = put(m, "kilos", "kilo");
  m = put(m, "kilograms", "kilogram");
  m = put(m, "grams", "gram");
  return m;
}
```

`unit_key` is the one place a spelling is chosen: كوباية and كاس are both `كوب`,
صحن is `طبق`, and both spellings of معلقة become one, so comparing a word
someone said with a dish's own unit is a comparison of the same thing.

```fn
function unit_key(word: string): string {
  let n = normalize(word);
  let s = singulars();
  if (has(s, n)) {
    n = str(get(s, n));
  }
  if (n == "كوبايه" or n == "كبايه") {
    return "كوب";
  }
  if (n == "كاس" or n == "كاسات" or n == "كيسان") {
    return "كوب";
  }
  if (n == "صحن") {
    return "طبق";
  }
  if (n == "معلقه" or n == "ملعقه") {
    return "معلقه";
  }
  if (n == "سندوتش") {
    return "ساندوتش";
  }
  return n;
}
```

## Families

A family is what two words share when they mean the same unit. The families are
named in English so a port has a stable identifier per family; the Arabic and
Latin words that land in each one are the data.

```fn
function family(word: string): string {
  let n = unit_key(word);
  if (n == "") {
    return "";
  }
  if (n == "طبق" or n == "plate" or n == "bowl") {
    return "plate";
  }
  if (n == "كوب" or n == "cup" or n == "glass") {
    return "cup";
  }
  if (n == "قطعه" or n == "حبه" or n == "حته" or n == "بيضه" or n == "piece") {
    return "piece";
  }
  if (n == "معلقه" or n == "spoon") {
    return "spoon";
  }
  if (n == "رغيف" or n == "loaf") {
    return "loaf";
  }
  if (n == "ساندوتش") {
    return "sandwich";
  }
  if (n == "شريحه") {
    return "slice";
  }
  if (n == "قرص") {
    return "disk";
  }
  if (n == "سيخ") {
    return "skewer";
  }
  if (n == "فنجان") {
    return "cup_small";
  }
  if (n == "كيس") {
    return "bag";
  }
  if (n == "علبه") {
    return "box";
  }
  if (n == "حصه") {
    return "serving";
  }
  // A plural this table never met: شريحات، سندوتشات. The stem is only trusted
  // when it lands in a family of its own, so an unknown word stays unknown.
  if (len(n) > 4 and substr(n, len(n) - 2, 2) == "ات") {
    let stem = substr(n, 0, len(n) - 2);
    if (len(stem) >= 3) {
      let f = family(stem);
      if (f != "" and f != stem) {
        return f;
      }
    }
  }
  return n;
}
```

## The general weight of a container

These are the weights used when the dish's own unit is a *different* family:
what a plate holds when the dish is measured in cups, what a spoon holds when the
dish is measured in pieces. They are the app's numbers.

```fn
function containers(): map {
  let m = {};
  m = put(m, "طبق", 300.0);
  m = put(m, "صحن", 300.0);
  m = put(m, "كوب", 200.0);
  m = put(m, "كوبايه", 200.0);
  m = put(m, "كاس", 200.0);
  m = put(m, "معلقه", 15.0);
  m = put(m, "مغرفه", 30.0);
  m = put(m, "رغيف", 90.0);
  m = put(m, "قطعه", 100.0);
  m = put(m, "حته", 100.0);
  m = put(m, "حبه", 100.0);
  m = put(m, "حبات", 100.0);
  m = put(m, "قطع", 100.0);
  m = put(m, "بيضه", 55.0);
  m = put(m, "بيضتين", 55.0);
  m = put(m, "شريحه", 120.0);
  m = put(m, "ساندوتش", 180.0);
  m = put(m, "كيس", 50.0);
  m = put(m, "علبه", 250.0);
  m = put(m, "قرص", 30.0);
  m = put(m, "سيخ", 80.0);
  m = put(m, "فنجان", 60.0);
  m = put(m, "صدر", 200.0);
  m = put(m, "حصه", 150.0);
  m = put(m, "شويه", 75.0);
  m = put(m, "وراك", 170.0);
  m = put(m, "ورك", 170.0);
  m = put(m, "cup", 200.0);
  m = put(m, "plate", 300.0);
  m = put(m, "bowl", 300.0);
  m = put(m, "piece", 100.0);
  m = put(m, "loaf", 90.0);
  m = put(m, "spoon", 15.0);
  m = put(m, "glass", 200.0);
  m = put(m, "kilo", 1000.0);
  m = put(m, "kilogram", 1000.0);
  m = put(m, "gram", 1.0);
  return m;
}

function container_grams(word: string): float {
  let c = containers();
  let k = unit_key(word);
  if (has(c, k)) {
    return float_or(str(get(c, k)), 0.0);
  }
  return 0.0;
}
```

## Number words

`نص` and `ربع` are quantities, not units, and «ربع بطة» is one serving of a dish
whose own unit is ربع. Ten is as far as this table goes: above ten, people write
digits.

```fn
function number_words(): map {
  let m = {};
  m = put(m, "نص", 0.5);
  m = put(m, "نصف", 0.5);
  m = put(m, "ربع", 0.25);
  m = put(m, "واحد", 1.0);
  m = put(m, "واحده", 1.0);
  m = put(m, "اتنين", 2.0);
  m = put(m, "تنين", 2.0);
  m = put(m, "اثنين", 2.0);
  m = put(m, "اثنتين", 2.0);
  m = put(m, "تلات", 3.0);
  m = put(m, "تلاته", 3.0);
  m = put(m, "ثلاثه", 3.0);
  m = put(m, "ثلاث", 3.0);
  m = put(m, "اربع", 4.0);
  m = put(m, "اربعه", 4.0);
  m = put(m, "خمس", 5.0);
  m = put(m, "خمسه", 5.0);
  m = put(m, "ست", 6.0);
  m = put(m, "سته", 6.0);
  m = put(m, "سبع", 7.0);
  m = put(m, "سبعه", 7.0);
  m = put(m, "تمان", 8.0);
  m = put(m, "تمانيه", 8.0);
  m = put(m, "ثمان", 8.0);
  m = put(m, "ثماني", 8.0);
  m = put(m, "تسع", 9.0);
  m = put(m, "تسعه", 9.0);
  m = put(m, "عشر", 10.0);
  m = put(m, "عشره", 10.0);
  m = put(m, "one", 1.0);
  m = put(m, "two", 2.0);
  m = put(m, "three", 3.0);
  m = put(m, "four", 4.0);
  m = put(m, "five", 5.0);
  m = put(m, "six", 6.0);
  m = put(m, "seven", 7.0);
  m = put(m, "eight", 8.0);
  m = put(m, "nine", 9.0);
  m = put(m, "ten", 10.0);
  m = put(m, "half", 0.5);
  m = put(m, "quarter", 0.25);
  return m;
}

function number_of(word: string): float {
  let w = bare(normalize(word));
  let nw = number_words();
  if (has(nw, w)) {
    return float_or(str(get(nw, w)), -1.0);
  }
  let digits = ascii_digits(w);
  if (digits == "") {
    return -1.0;
  }
  return float_or(digits, -1.0);
}
```

## Reading a phrase

`quantity` reads one phrase and answers the number and the unit word in it.
Anything it does not know is skipped, which is why «plate ملوخية باللحمة» leaves
`unit` as `plate` and «برطمان مربى» leaves `unit` empty: an unknown container is
not guessed at, it is dropped, and the number then counts servings.

```fn
function quantity(text: string): map {
  let out = {};
  out = put(out, "qty", -1.0);
  out = put(out, "unit", "");
  let dual = singulars();
  for raw in split(trim(text), " ") {
    let t = bare(normalize(str(raw)));
    if (t == "") {
      continue;
    }
    if (has(dual, t)) {
      if (str(get(out, "unit")) == "") {
        out = put(out, "unit", str(get(dual, t)));
      }
      if (float_or(str(get(out, "qty")), -1.0) < 0.0) {
        out = put(out, "qty", 2.0);
      }
      continue;
    }
    if (t == "جرام" or t == "جرامات" or t == "جم" or t == "gram") {
      out = put(out, "unit", "جرام");
      continue;
    }
    if (t == "كيلو" or t == "كيلوجرام" or t == "كيلوغرام" or t == "kilo" or t == "kilogram") {
      out = put(out, "unit", "كيلو");
      continue;
    }
    if (t == "شويه") {
      out = put(out, "unit", "شويه");
      if (float_or(str(get(out, "qty")), -1.0) < 0.0) {
        out = put(out, "qty", 1.0);
      }
      continue;
    }
    let n = number_of(t);
    if (n >= 0.0) {
      if (float_or(str(get(out, "qty")), -1.0) < 0.0) {
        out = put(out, "qty", n);
      }
      continue;
    }
    if (container_grams(t) > 0.0) {
      out = put(out, "unit", t);
    }
  }
  let assumed = false;
  if (float_or(str(get(out, "qty")), -1.0) < 0.0) {
    out = put(out, "qty", 1.0);
    assumed = true;
  }
  out = put(out, "assumed", assumed);
  return out;
}
```

## The conversion

The whole rule is one `if`: **same family, the dish's unit wins; different
family, the container's general weight is converted through the dish's serving
weight.** The serving weight is the dish's grams per its own unit.

```fn
function convert(qty: float, unit: string, dish_unit: string, dish_grams: float): map {
  let out = {};
  let serving = dish_grams;
  if (serving < 1.0) {
    serving = 150.0;
  }
  let u = unit_key(unit);
  let grams = qty * serving;
  let how = "serving";
  let assumed = false;
  if (u == "جرام" or u == "gram") {
    grams = qty;
    how = "grams";
  } else if (u == "كيلو" or u == "كيلوغرام" or u == "كيلوجرام" or u == "kilo" or u == "kilogram") {
    grams = qty * 1000.0;
    how = "kilo";
  } else if (u == "شويه") {
    grams = 75.0;
    how = "pinch";
    assumed = true;
  } else if (u != "") {
    let fu = family(u);
    if (fu != "" and fu == family(unit_key(dish_unit))) {
      // The word and the dish's own unit are the same family: the dish's unit is
      // what was meant, and the general container weight is not used at all.
      grams = qty * serving;
      how = "unit";
    } else {
      let w = container_grams(u);
      if (w <= 0.0) {
        w = 150.0;
        assumed = true;
      }
      grams = qty * w;
      how = "container";
    }
  }
  out = put(out, "grams", round2(grams));
  out = put(out, "portions", round2(grams / serving));
  out = put(out, "how", how);
  out = put(out, "assumed", assumed);
  return out;
}

function round2(x: float): float {
  let scaled = x * 100.0;
  let whole = float(int(scaled + 0.5));
  return whole / 100.0;
}
```

`grams` is the entry point most callers want: a phrase, the dish's own unit and
its grams, and back come the grams and how they were arrived at.

```fn
function grams(text: string, dish_unit: string, dish_grams: float): map {
  let q = quantity(text);
  let out = convert(float_or(str(get(q, "qty")), 1.0), str(get(q, "unit")), dish_unit, dish_grams);
  out = put(out, "qty", float_or(str(get(q, "qty")), 1.0));
  out = put(out, "unit", str(get(q, "unit")));
  if (is_true(get(q, "assumed"))) {
    out = put(out, "assumed", true);
  }
  return out;
}

function is_true(v: any): boolean {
  if (is_null(v)) {
    return false;
  }
  return str(v) == "true";
}
```
