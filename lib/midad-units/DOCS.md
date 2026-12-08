# The units rule, written to be ported

This file is the rule, not the code. It is the whole of what
[units.md](units.md) does, in the order a port needs it: the tables, then the
functions with their inputs and outputs, then the one decision the rule makes,
then the examples that separate a correct port from a plausible one.

Nothing here depends on midad. A port to Python, TypeScript, Go, Rust or a
database is a transcription of the tables plus one `if`.

## What the problem is

A person says a quantity in the container or the piece it came in:

    ٤ حبات محشي فلفل        طبق ملوخية باللحمة        نص كيلو فراخ
    plate molokhia          spoon honey              ٢ كوباية شاي بلبن

A food table says something different: every dish has **one unit of its own** and
the grams that unit weighs.

    ملوخية باللحمة | طبق   | 320 g
    مسقعة          | طبق   | 250 g
    عسل            | ملعقة |  21 g
    بطاطس مقلية    | طبق   | 150 g
    محشي فلفل      | قطعة  |  90 g

Converting a phrase to grams needs both, and the naive answer (multiply the
number by the weight of the container that was named) is wrong whenever the
container named *is* the dish's own unit. «plate ملوخية» is one plate of
molokhia, and molokhia's plate weighs 320 g, not the 300 g a plate holds in
general.

## The three layers

    a word  ──spelling──▶  one canonical word  ──family──▶  a family
                                                                 │
    the family is compared with the dish's own unit's family ◀────┘
                                                                 │
    same family  ──▶ the dish's own unit answers (qty × dish grams)
    other family ──▶ the container's general weight answers (qty × container grams)

Everything below is one of those three layers.

## 1. Spelling

Applied to every word before anything else, in this order:

1. trim leading and trailing whitespace
2. lowercase (matters only for Latin)
3. replace every `ة` with `ه`
4. replace every `ى` with `ي`

Nothing else is normalised: no hamza folding, no diacritic stripping, no
tatweel removal. `أكواب` stays `أكواب` and is handled by being listed as a
singular alias instead. A port that strips hamza will disagree with this one on
unlisted words, so either keep the list in step or keep the normalisation.

Digits are read in three forms and all of them mean the same thing:
ASCII `0-9`, Arabic-Indic `٠-٩`, Persian `۰-۹`.

A leading `و` is dropped from a word of more than two characters, so «و٢ معالق»
is the same quantity as «٢ معالق».

## 2. One canonical singular

Two lookups, in this order: the singular table, then the spelling aliases.

### 2.1 Singulars (dual and plural → the word the dish's unit would use)

A dual carries its own quantity of two, so a port must return both the singular
and the "this said two" fact (see `quantity` below).

| word | singular | | word | singular |
| --- | --- | --- | --- | --- |
| طبقين | طبق | | صحنين | طبق |
| اطباق | طبق | | صحون | طبق |
| كوبين | كوب | | كوبايتين | كوب |
| كبايتين | كوب | | كبايات | كوب |
| اكواب | كوب | | معلقتين | معلقه |
| ملعقتين | معلقه | | ملاعق | معلقه |
| معالق | معلقه | | قطعتين | قطعه |
| قطعتان | قطعه | | قطع | قطعه |
| حتتين | حته | | حتت | قطعه |
| حبتين | حبه | | حبات | حبه |
| بيضتين | بيضه | | شريحتين | شريحه |
| شريحات | شريحه | | شرايح | شريحه |
| رغيفين | رغيف | | رغفان | رغيف |
| ارغفه | رغيف | | ارغفة | رغيف |
| ساندوتشين | ساندوتش | | سندوتشين | ساندوتش |
| ساندوتشات | ساندوتش | | سندوتشات | ساندوتش |
| كيسين | كيس | | اكياس | كيس |
| علبتين | علبه | | علب | علبه |
| قرصين | قرص | | اقراص | قرص |
| سيخين | سيخ | | اسياخ | سيخ |
| فنجانين | فنجان | | فناجين | فنجان |
| plates | plate | | bowls | bowl |
| cups | cup | | glasses | glass |
| pieces | piece | | spoons | spoon |
| loaves | loaf | | kilos | kilo |
| kilograms | kilogram | | grams | gram |

All keys are already in their normalised spelling (`ملعقة` is stored as
`معلقه`).

### 2.2 Spelling aliases (same word, one spelling)

| word | canonical |
| --- | --- |
| كوبايه | كوب |
| كبايه | كوب |
| كاس | كوب |
| كاسات | كوب |
| كيسان | كوب |
| صحن | طبق |
| ملعقه | معلقه |
| معلقه | معلقه (already canonical) |
| سندوتش | ساندوتش |

`كاس` and its plurals are **not** in the app's table this rule came from; they
were added here because «كاس» is how a glass is usually said. A port that has to
match the app exactly should drop those three rows.

## 3. Families

The family is what two words share when they mean the same unit. This is the
comparison that decides everything, so a port must have the same partition.

| family | words (after the two lookups above) |
| --- | --- |
| `plate` | طبق، plate، bowl |
| `cup` | كوب، cup، glass |
| `piece` | قطعه، حبه، حته، بيضه، piece |
| `spoon` | معلقه، spoon |
| `loaf` | رغيف، loaf |
| `sandwich` | ساندوتش |
| `slice` | شريحه |
| `disk` | قرص |
| `skewer` | سيخ |
| `cup_small` | فنجان |
| `bag` | كيس |
| `box` | علبه |
| `serving` | حصه |

Two consequences worth stating, because they look like bugs and are not:

- **plate, bowl and صحن are one family.** So «bowl مسقعة» on a dish whose unit is
  طبق is the dish's own unit, and the bowl's 300 g never applies.
- **piece, حبة, حتة, قطعة and بيضة are one family.** So «٤ حبات محشي» on a dish
  whose unit is قطعة is four pieces of that dish (4 × 90 g), not four general
  100 g pieces. An egg word on a piece dish counts in the dish's pieces too.

A word in no family is its own family: `family("برطمان")` is `"برطمان"`. Two
unknown words only match each other if they are the same word.

### 3.1 The plural fallback

A word that ends in `ات`, is longer than four characters, and whose stem (the
word without the final `ات`) is at least three characters long, takes its stem's
family — but only when that stem lands in a real family. This is how «شريحات»
and «سندوتشات» work without being listed. A stem that is not a known family
leaves the word as its own family; it never guesses.

## 4. The general weight of a container

Used **only** when the word's family differs from the dish's unit's family.

| word | grams | | word | grams |
| --- | --- | --- | --- | --- |
| طبق | 300 | | كوب | 200 |
| معلقه | 15 | | مغرفه | 30 |
| رغيف | 90 | | قطعه | 100 |
| حته | 100 | | حبه | 100 |
| حبات | 100 | | قطع | 100 |
| بيضه | 55 | | بيضتين | 55 |
| شريحه | 120 | | ساندوتش | 180 |
| كيس | 50 | | علبه | 250 |
| قرص | 30 | | سيخ | 80 |
| فنجان | 60 | | صدر | 200 |
| حصه | 150 | | شويه | 75 |
| وراك | 170 | | ورك | 170 |
| cup | 200 | | plate | 300 |
| bowl | 300 | | piece | 100 |
| loaf | 90 | | spoon | 15 |
| glass | 200 | | kilo | 1000 |
| kilogram | 1000 | | gram | 1 |

The lookup is on the canonical singular, so «صحن» finds طبق and «كوباية» finds
كوب. A word with no entry is **unknown** (0.0 in the midad code, `None` in a
port) and is not the same as a word that weighs zero.

## 5. Number words

| word | value | | word | value |
| --- | --- | --- | --- | --- |
| نص | 0.5 | | نصف | 0.5 |
| ربع | 0.25 | | واحد | 1 |
| واحده | 1 | | اتنين | 2 |
| تنين | 2 | | اثنين | 2 |
| اثنتين | 2 | | تلات | 3 |
| تلاته | 3 | | ثلاثه | 3 |
| ثلاث | 3 | | اربع | 4 |
| اربعه | 4 | | خمس | 5 |
| خمسه | 5 | | ست | 6 |
| سته | 6 | | سبع | 7 |
| سبعه | 7 | | تمان | 8 |
| تمانيه | 8 | | ثمان | 8 |
| ثماني | 8 | | تسع | 9 |
| تسعه | 9 | | عشر | 10 |
| عشره | 10 | | one … ten | 1 … 10 |
| half | 0.5 | | quarter | 0.25 |

Anything else is tried as digits (after the digit conversion above). A word that
is neither is not a number: `number_of` answers -1.

Ten is the end of the table on purpose: above ten people write digits.

## 6. The functions

Each one is stated as: name, input, output, and the conditions that decide the
output.

### `normalize(word: string) -> string`

The four steps in §1. Total: it always answers a string, and `""` stays `""`.

### `unit_key(word: string) -> string`

Input: one word. Output: its canonical singular.
Condition: §2.1 is applied first, then §2.2. A word in neither table comes back
normalised and unchanged.

### `family(word: string) -> string`

Input: one word. Output: a family id from §3, or the word itself when it is in no
family, or `""` for an empty input.
Condition: `unit_key` first, then §3, then the §3.1 plural fallback.

### `container_grams(word: string) -> number`

Input: one word. Output: the grams in §4, or `0` when the word has no entry.
Condition: lookup is on `unit_key(word)`.

### `number_of(word: string) -> number`

Input: one word. Output: its value, or `-1` when the word is not a number.
Condition: §5 first, then digits. `-1` is a sentinel, so a caller must check it
before multiplying.

### `quantity(text: string) -> {qty, unit, assumed}`

Input: a phrase. Output: the number in it, the unit word in it, and whether the
number was assumed.

The phrase is split on spaces and each token is examined in this order; the first
rule that matches a token uses it and moves on:

| token | effect |
| --- | --- |
| in the singular table (§2.1) | `unit` = its singular, if `unit` is still empty; `qty` = 2, if `qty` is still unset |
| `جرام`، `جرامات`، `جم`، `gram` | `unit` = `جرام` |
| `كيلو`، `كيلوجرام`، `كيلوغرام`، `kilo`، `kilogram` | `unit` = `كيلو` |
| `شويه`، `شوية` | `unit` = `شويه`; `qty` = 1 if still unset |
| a number (§5 or digits) | `qty` = that number, if still unset |
| a word with a container weight (§4) | `unit` = that word |
| anything else | ignored |

Then, if no number was found, `qty` = 1 and `assumed` = true. The first number
and the first unit word win; a later one does not overwrite.

An unknown container word is ignored rather than guessed, which means «برطمان
مربى» has no unit and its number counts servings. That is a documented
limitation, not a decision to invent a weight.

### `convert(qty, unit, dish_unit, dish_grams) -> {grams, portions, how, assumed}`

Inputs: the number, the unit word that was said (may be `""`), the dish's own
unit word, and the grams that dish's own unit weighs.

`serving` = `dish_grams`, except that a `dish_grams` below 1 is replaced by 150
(a dish with no weight of its own is a serving of 150 g).

Then exactly one branch answers:

| condition | grams | `how` | `assumed` |
| --- | --- | --- | --- |
| unit is empty | `qty × serving` | `serving` | false |
| unit is `جرام` | `qty` | `grams` | false |
| unit is `كيلو` | `qty × 1000` | `kilo` | false |
| unit is `شويه` | 75 | `pinch` | true |
| `family(unit) == family(dish_unit)` and that family is not `""` | `qty × serving` | `unit` | false |
| otherwise | `qty × container_grams(unit)` | `container` | true when the container weight was unknown |
| otherwise, unknown container | `qty × 150` | `container` | true |

`portions` = `grams / serving`, rounded to two decimals. `grams` is rounded to two
decimals as well, so `4 حبات` of a 90 g piece is exactly 360 and a cup conversion
does not carry a tail of digits into the next calculation.

**This table is the rule.** Everything above exists to fill in the two
`family(...)` calls and `container_grams(...)`.

### `grams(text, dish_unit, dish_grams) -> {grams, portions, how, assumed}`

`quantity(text)` then `convert(...)`, with the phrase's `qty` and `unit` echoed
back in the result, and `assumed` true if either step assumed something.

## 7. The examples that separate a correct port from a plausible one

Five rows were wrong in the app before the families were unified. Each is a dish
row from the app's table, the phrase a user said, and what the two answers are.

| phrase | dish unit | dish grams | wrong answer | correct answer | why the wrong one happened |
| --- | --- | --- | --- | --- | --- |
| plate ملوخية باللحمة | طبق | 320 | 300 | **320** | `plate` was not in the طبق family, so the general plate weight answered |
| bowl مسقعة | طبق | 250 | 300 | **250** | same, for `bowl` |
| spoon عسل | ملعقة | 21 | 15 | **21** | `spoon` was not in the معلقة family |
| plate بطاطس مقلية | طبق | 150 | 300 | **150** | as the first, and the calories were wrong with it: 444 for 300 g instead of 222 |
| 4 حبات محشي فلفل | قطعة | 90 | 400 | **360** | «حبات» was not in the قطعة family, so four general 100 g pieces answered |

Rows that were already right and must stay right:

| phrase | dish unit | dish grams | answer | `how` |
| --- | --- | --- | --- | --- |
| طبق ملوخية باللحمة | طبق | 320 | 320 | unit |
| ٤ قطع محشي فلفل | قطعة | 90 | 360 | unit |
| ٤ حتت محشي فلفل | قطعة | 90 | 360 | unit |
| ٢ كوباية شاي بلبن | كوب | 200 | 400 | unit |
| ٣ معالق عسل | ملعقة | 21 | 63 | unit |
| نص كيلو فراخ مشوية | طبق | 350 | 500 | kilo |
| ١٠٠ جرام ملوخية باللحمة | طبق | 320 | 100 | grams |
| ٢ رغيف عيش بلدي | رغيف | 90 | 180 | unit |
| طبقين ملوخية باللحمة | طبق | 320 | 640 | unit |
| ٢ كوباية شيبسي | كيس | 50 | 400 | container |

The last one is the counter-example to the rule: a cup of a bag-measured dish is
*not* the dish's unit, so the cup's 200 g converts through the 50 g serving and
two cups are eight servings, 400 g.

## 8. Decisions a port must keep, and why

- **The dish's unit wins on a family match, before any weight is consulted.**
  Multiplying by the container weight and then "fixing" it up is how the five
  wrong answers happened.
- **Families, not words.** The comparison is between families, so a new spelling
  of an existing unit is one table row, not a new branch.
- **Unknown is not zero.** An unknown container word answers "unknown" and the
  conversion then uses 150 g *and says it assumed it*. A port that silently
  treats unknown as 0 g will divide by zero or answer 0.
- **`qty` defaults to 1 and says so.** «شوية سكر» is one pinch, «برطمان مربى» is
  one serving; both are flagged.
- **A dish with no serving weight is 150 g.** This is the app's fallback and it
  is applied before any branch, so it also decides `portions`.
- **Rounding happens once, at the end.** Round `grams` and `portions`, never the
  inputs.

## 9. What this library does not do

- It does not know dishes. It takes the dish's unit word and grams as arguments,
  so the food table stays the food table's business.
- It does not parse a full sentence: meal words, negation and verbs are not its
  job, and a phrase it does not understand leaves the unit empty rather than
  guessing.
- It does not convert calories. A caller multiplies by its own per-gram figure;
  the five-row regression exists because that figure was applied to the wrong
  grams.
- It does not cover every Arabic unit. The tables are the app's, plus كاس. A
  missing word is a table row, not a code change.
