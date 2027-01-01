# A message catalog in another script of its language is held to the language's plurals (ADR 0158)

A language counts alike in each script it is written in. A catalog in a script that is not the likely one of its
language, as `sr-Latn` and `az-Arab`, was held to CLDR's root, which has the one plural category `other`, and is now
held to the rules of its language, as `sr` and `az` are.

## Who it concerns

Who writes a message catalog in such a script whose messages choose by a number (`:integer`, `:number`).

## What to do

A catalog in Serbian in Latin letters writes a variant for each category of Serbian, `one`, `few` and `*`. One that
wrote `*` alone is refused by `validation/message-argument`, which names the category that has no variant; one that
wrote `one` and `few` was refused for them, and is accepted.
