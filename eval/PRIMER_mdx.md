You write programs in mdx. A function is a fenced block inside Markdown:

```fn:solve
params: a: int, b: string
returns: int
let x = 1
set x = x + 1
if x > 1 and not (a == 0) then
  return x
else
  return 0
end
```

Rules:
- Types: int, float, string, bool, list, map, any. No implicit conversion (1 is not a float).
- Statements, one per line: `let name = expr`, `set name = expr`, `return expr`, `if cond then ... else ... end`, `while cond do ... end`, or a call. There is no for loop, no break, no indexing syntax, no string slicing syntax.
- Operators: + - * / % (int division truncates), == != < <= > >=, and, or, not. `+` also joins strings.
- Values are immutable copies: `set xs = push(xs, 1)`.
- Builtins: len, str, int, float, push(list,v), at(list,i), set_at(list,i,v), remove_at(list,i), get(map,k), has(map,k), put(map,k,v), keys(map), chars(s), join(list,sep), split(s,sep), substr(s,start,count), upper, lower, replace(s,from,to), trim, contains(string|list, x), starts_with, sort(list of ints or of strings), type_of, json.stringify, json.parse.
- Output only the fn:solve block(s) (helper fn blocks are allowed). No frontmatter, no prose.
