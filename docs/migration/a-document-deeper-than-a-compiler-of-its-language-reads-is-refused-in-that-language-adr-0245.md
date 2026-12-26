# A document deeper than a compiler of its language reads is refused in that language (ADR 0245)

A statechart or a component whose generated code goes past what a compiler of the language reads is refused in that
language, as `generate/unsupported-feature` at the element whose content no longer fits, and is generated in the others.
It was generated before, and the compiler refused its code or ended by a signal. In a component an expression with too
many brackets within one another is refused as `expression/unsupported-construct`.

An `<if>` or a `<foreach>` within 25 others on Kotlin, and within 50 on Rust and Python, was refused in the words of the
template engine. It is generated now, up to what the compiler reads.

## Who it concerns

- A consumer whose documents a program writes: a long `<if>` with an `<elseif>` a case, or content nested by a rule.
  In C++, C11 and Kotlin each `<elseif>` stands in the `<if>` before it, and the shortest chain refused has somewhat
  fewer than the 100 blocks MSVC states.
- A consumer that generates Python from loops within 20 loops, in a statechart or in an algorithm.

The longest chain that was measured has 20 `<elseif>`s and the deepest content 9 levels, so no other consumer has
anything to do.

The code of a document that is generated does what it did. Its text differs in six places, where a chain of `else if`
had one for each of several things that stand side by side and each has an `if` of its own now: the guarded transitions
of a state on one event and the cases of a union in C11, the events whose data has a type in Kotlin, a `<send>` to an
invocation with `sce:candidates` in C++, the arms of a group of gated fields of a codec in C11 and C++, and the byte
strings that share one length of a codec in C11, C++ and Kotlin. In a C11 machine with a script engine one comment
names another template.

## What to do

- **Read the number in the refusal**, which names the compiler. The table of every language is in
  docs/SCE_ACCEPTED_SUBSET.md §3.11.
- **Write a long chain over one value as a table** the document reads, or as an `<if>` of a few ranges that each hold
  their own cases.
- **Give content that nests by a rule a state of its own** for what the inner levels do.
