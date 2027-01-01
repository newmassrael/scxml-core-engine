# A number selects by the function its select is written on (ADR 0158)

MessageFormat 2 has the option `select` of `:integer` and `:number` written as a literal on the function that selects,
and not taken from the value the function is applied to. A message catalog that applies one of them to a name whose
declaration writes `select`, and writes none itself, is refused by `validation/message-argument`. It was accepted, and
read as if the option were written there too.

## Who it concerns

Who writes a message with two functions on one number, as
`.local $n = {$count :integer select=ordinal} .local $m = {$n :integer}`.

## What to do

Write `select` on the second function too, or select by the first name.
