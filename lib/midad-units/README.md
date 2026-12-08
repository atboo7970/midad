# midad-units

Container and piece words to grams, for Arabic and for the Latin words menus
use. One module, one rule: when the word someone said is the same family as the
dish's own unit, the dish's unit is what they meant; when it is a different
family, the container's general weight converts through the dish's serving
weight.

    units.grams("plate ملوخية باللحمة", "طبق", 320.0)   -> 320 g, how "unit"
    units.grams("٢ كوباية شيبسي", "كيس", 50.0)          -> 400 g, how "container"
    units.grams("٤ حبات محشي فلفل", "قطعة", 90.0)       -> 360 g, how "unit"

The dish's unit and its grams are arguments, because the food table owns those
numbers. What lives here is the vocabulary (طبق، كاس، معلقة، حبة، plate، bowl،
spoon, their plurals and their spellings), the families those words fall into,
the general weight of each container, and the one decision that turns a phrase
into grams.

## Using it

There is no package manager: copy the file in, or let midad copy it.

    midad vendor ../../lib/midad-units --into lib/units

then, in the program that needs it:

```yaml
imports:
  - ./lib/units/units.md
```

```fn
function grams_for(phrase: string, dish_unit: string, dish_grams: float): float {
  let answer = units.grams(phrase, dish_unit, dish_grams);
  return float_or(str(get(answer, "grams")), 0.0);
}
```

`answer` also carries `portions`, `how` (`unit`, `container`, `grams`, `kilo`,
`pinch`, `serving`) and `assumed`, so a caller can show the reader which branch
answered and whether anything was guessed.

## Tests

The tests are midad programs, and `tests.md` runs all of them: the vocabulary,
the rule's branches, then the five rows that used to be wrong with the dish
weights they were wrong on, next to the rows that were already right.

    midad run .                       # from this directory: prints ok/FAIL per case
    sh tests/run.sh                   # same, and fails the shell on any failure

## The rule, written for a port

[DOCS.md](DOCS.md) is the rule without the midad: the tables, each function's
inputs and outputs, the branch table that decides the answer, the examples that
separate a correct port from a plausible one, and the decisions a port has to
keep. Start there if you are writing this in another language.
