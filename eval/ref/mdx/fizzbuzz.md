```fn:solve
params: n: int
returns: list
let out = []
let i = 1
while i <= n do
  if i % 15 == 0 then
    set out = push(out, "FizzBuzz")
  else
    if i % 3 == 0 then
      set out = push(out, "Fizz")
    else
      if i % 5 == 0 then
        set out = push(out, "Buzz")
      else
        set out = push(out, str(i))
      end
    end
  end
  set i = i + 1
end
return out
```
