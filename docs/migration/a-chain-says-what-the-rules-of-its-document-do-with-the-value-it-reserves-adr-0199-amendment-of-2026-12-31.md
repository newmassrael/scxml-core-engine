# A chain says what the rules of its document do with the value it reserves (ADR 0199, amendment of 2026-12-31)

A chain that reserves a value of its entries' carrier (`reserved-flag`, `reserved-value`) may state
`reserved="refuse"` beside them: a read judged by the document's own rules, that is one whose reader names no set,
refuses an entry of the value first, whatever its mandatory flag says. `read` is the default, and what every document
says today. The sets a document names keep the answer they had.

## Who it concerns

- A consumer whose reader refuses the reserved value and names a set for that alone: its document can say so, and the
  read by the document's rules is then the one it needs.
- A consumer that writes an `AdmissionSet` by hand, or reads the field of one, in any language: the rule of the
  reserved value is no boolean any more.
- A C11 or C++ consumer that writes a `sce_forge_chain_rules_t` or a `ChainRules` by hand.

A consumer that only names the sets its documents print changes nothing, and no byte a codec reads or writes moves.

## What to do

- **To refuse the value by the document's rules,** state `reserved="refuse"` on the `<sce:tlv-chain>` that reserves
  it, and drop the set that was there for it. `reserved` without `reserved-flag` and `reserved-value` is refused as
  `codec/chain-admission-incomplete`.
- **`AdmissionSet::refuse_reserved` is `reserved: ReservedRule`** (Rust, C++, Kotlin, Python, Swift; `Reserved` in Go,
  a `uint8_t reserved` holding a `sce_forge_reserved_rule_t` in C11). Write `Refuse` for `true` and `Read` for
  `false`, as the language spells them:

  | Language | `true` was | `false` was | as the chain states |
  |---|---|---|---|
  | Rust, C++ | `ReservedRule::Refuse` | `ReservedRule::Read` | `ReservedRule::AsStated` |
  | C11 | `SCE_FORGE_RESERVED_REFUSE` | `SCE_FORGE_RESERVED_READ` | `SCE_FORGE_RESERVED_AS_STATED` |
  | Go | `codec.ReservedRefuse` | `codec.ReservedRead` | `codec.ReservedAsStated` |
  | Kotlin | `ReservedRule.Refuse` | `ReservedRule.Read` | `ReservedRule.AsStated` |
  | Python | `ReservedRule.REFUSE` | `ReservedRule.READ` | `ReservedRule.AS_STATED` |
  | Swift | `.refuse` | `.read` | `.asStated` |

  A set made of the document's own with `..AdmissionSet::DOCUMENT` compiles unchanged and now leaves the value to each
  chain. That is what it did for every chain that says nothing.
- **C11 and C++ `ChainRules`** hold `bool refuse_reserved` after `id_shift`, which is a `uint8_t` now: an
  initialiser by position gains `false` in third place.
- **Regenerate** with the generator of this release: the headers and files it prints name the new members, and the
  runtimes beside them no longer hold the old ones.
