# The cost of a call or a macrostep counts the text a built-in function reads (ADR 0169, D2 item 5)

A call of `matches`, `search`, `regexp`, `nfc`, `is_nfc`, `nfkc`, `is_nfkc`, `is_stabilized`, `member` or `eq` cost one
tick whatever text it was handed. It now costs its reading of the text, so the cost of a document that calls one is a
bound of the work it does. No default budget changed.

## Who it concerns

A consumer with an algorithm or a machine that calls one of these functions: its cost is higher, and a document that was
within its budget may be past it. No document of the standard library calls one, so none costs more and none is refused.

The functions whose cost is more than a tick for each byte of the text:

| Function | Ticks for a text of `n` bytes |
|---|---|
| `matches(t, r)`, `search(t, r)`, `r` a value and no literal | `regexp_nfa_states` for each byte of `t` and of `r` |
| `matches(t, 'r')`, `search(t, 'r')` past the limit `regexp_states` | the states of the automaton for each byte |
| `nfc(t)`, `is_nfc(t)` | `3n` times one more than the binary digits of `3n` |
| `nfkc(t)`, `is_nfkc(t)` | `11n` times one more than the binary digits of `11n` |

At the library's limits a call that tests a text by a supplied regular expression passes the default budget of a call,
2^24 ticks, where the two are more than about 16000 bytes together, and one that calls `nfkc` where its text is more
than about 72000 bytes.

What a document does and what is generated of it do not change.

## What to do

Where a document is refused with `obligation/cost-over-budget`, the message has the term and its value at the build.
Lower the bound of the text, or the limit `regexp_nfa_states` where the regular expressions a deployment takes are
small, or declare what the work needs: `<sce:budget ticks="..."/>` in the algorithm's signature or on the machine's root, as a
term of the limits the cost reads.
