# Programs built on midad

Programs written in midad that are big enough to have a shape worth copying.
Each entry says what it is, what it is made of, and where the source is. Nothing
here is a claim about adoption: an entry is either first-party, written by
midad's own author, or it says whose it is.

## First-party

### daftar-alakl (دفتر الأكل)

An Egyptian-Arabic food diary. You write a sentence like
«اكلت الصبح ٣ بيضات مقلية ورغيفين عيش بلدي» and it resolves the foods, the
quantities and the meal, then shows the calories with the source of every
number.

- **Shape**: four services, each a program of its own on its own port —
  `gateway` 8810 (chat page, session, routing), `parser` 8812 (the sentence),
  `catalog` 8811 (the dish table, match and search), `diary` 8813 (accounts,
  entries, corrections, month view).
- **Declared surface**: each service carries its own `midad.toml`, `main.md`,
  and `permissions:` and `imports:` in the frontmatter. The gateway, for one,
  declares `listen` on 127.0.0.1:8810, `net` to the other three ports, and
  `fs_read` on its `static/` directory.
- **Tests**: 93 sentences in three suites — 46 written before any measurement,
  27 written after the fixes, and 20 blind ones run once — over the four
  services.
- **Licence**: MIT.
- **Built on**: midad 0.4.0.
- **Source**: <https://github.com/atboo7970/daftar-alakl>, announced in
  [midadlang/midad#49](https://github.com/midadlang/midad/issues/49).

This entry is first-party: the program was written by midad's own author. It is
not an outside user, and it is not evidence that anyone else has built on the
language.
