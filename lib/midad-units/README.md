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
    midad run DOCS.md                 # the documentation checking itself
    sh tests/run.sh                   # both of them, and fails the shell on any failure

## The rule, in midad

[DOCS.md](DOCS.md) is the rule itself, written in midad: every table is a
function returning data, every condition is a function you can call, and every
example is a row that the file checks against `units` when you run it. It ends
with what midad could not say yet.

It is the place to start if you are porting this to another language: the
tables are the vocabulary to copy, the functions are the shape to copy, and the
rows under «الحالات اللي بتفرّق» are the cases a port gets wrong. Run it and it
tells you whether a change to the library broke one of them.

    midad run DOCS.md
