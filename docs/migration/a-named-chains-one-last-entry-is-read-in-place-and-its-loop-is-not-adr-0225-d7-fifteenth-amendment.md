# A named chain's one last entry is read in place, and its loop is not (ADR 0225, D7, fifteenth amendment)

No byte a codec reads or writes changes, and no verdict. What `--inline-chain` (`BodyReadSites::inline_chains`) buys
does: the read of one entry at the chain's site, where it bought the whole loop.

## Who it concerns

A build that names a chain to `--inline-chain`, or to `BodyReadSites::inline_chains`. One that names none generates
what it did.

## What to do

- **A name of a chain that knows one identity stays as it is.** Its site compares the frame's next byte with a constant
  and, where the frame holds that identity's entry and declares no other after it, reads the entry there. Every other
  frame is read by the one walk every chain over the entry codec shares. The site held the loop before, and holds it no
  more.
- **A name of any other chain is refused** before a file is written, by `codegen/inline-chain-not-walkable`. The message
  names the chain and says how many identities it knows. Drop the name, and the chain is walked as every chain no build
  names is; or, where the document should know one identity, state one `<sce:known>` in it. Refused by the same code
  are a name of a chain that ends with its frame (`terminate-on` absent), of one whose entry does not start with its
  identifier carrier as one `uint8` that holds the identity and the flag, and of one whose one identity holds the flag
  that says another entry follows.
- **A name reaches the arms its codec is read by one body with.** Where `shared_bodies` holds the named codec's read
  beside others' (docs/adr/0225, D4), each of those whose chain of that name admits the same is read so too, and the
  body stays one. Before, the named codec left it for a body of its own. An arm that admits otherwise is read as with
  no name. To name one arm is enough: to name each of them says the same.
- **The rule of a named site** is printed at the type `ChainSiteRule<SoleLast<..>>`, where it was
  `ChainSiteRule<Straight<..>>`. An override of `ChainHook::walk` that walks at `rule.walked()` needs no change; one
  that named `Straight` names `SoleLast`, or no type.
- **`ListWalkWith` has a second function**, `read_into_in_place`, by which a site reads that entry. It is provided, as a
  call of `read_into_with`, so a walk written by hand compiles as it is. The generated walk of a codec on the build's
  hot path states it: there the entry is read by the form held in place.
- **What to measure.** The site grows by one entry's read where it grew by a loop, in each function that reads the
  chain by `ByDocument`: the codec's own `read_with` or `read_into_with`, the body it shares with other arms, and its
  form held in place where it is hot.
- **`Straight` is no type of the runtime any more.** No generated code of this commit names it. Code of your own that
  handed a chain's walk a rule at `Straight::of(..)` hands the rule at the admission it wrapped, and the chain is walked
  out of line, or at `SoleLast::new()` for the one last entry of a chain of one identity.
