# The loop of a chain is held in place where a build names the chain (ADR 0225, D7, eleventh amendment)

## Who it concerns

No byte a codec reads or writes changes, and no verdict. A build that names
hot codecs generates them again; one that names none generates what it did.

## What to do

- **What naming a codec hot does for a chain, and what it does not.** `--inline-decode-for`
  (`BodyReadSites::hot_codecs`) prints the codec's read a second time as a form held in place (`read_with_inline`),
  which a codec that is hot itself holds where it reads this one. In that form the codec's fields, its ZInts and the
  codecs it holds are read in place. In the codec's own `read_with` and `read_into_with` it changes one thing: the
  codec's fields are read there and not through the runtime's out-of-line field forms, as those of a codec off the hot
  path are. That is all a codec named as a root gets where no parent of it is hot. It does nothing for the loop of a
  chain: neither the codec's own reads nor its form held in place holds one, and each calls the one walk every chain
  over the entry codec shares.
- **What changed.** From the ninth amendment to this one, a codec named hot held the loop of each of its chains in
  place, in its own reads and in its form held in place, for a read by `ByDocument` ("A Rust read names its chains'
  admission as a type" above). The rule `ChainSiteRule<Straight<A>>`, which a hot codec's sites had, is now that of a
  named chain alone, and an override of `ChainHook::walk` is handed it there. A build that named codecs hot gets those
  bytes back (467 to 738 for each such chain in one consumer's image at x86_64, opt-level 3) and gives up the
  instructions they saved (about 137 of a delete's read with one extension, an estimate from that image's listing).
- **To have the loop in place, name the chain.** `generate --with-imports --views --inline-decode-for [<codec>..]
  --inline-chain <codec>.<chain>`, or through the library

  ```rust
  let hot = sites.hot_codecs(HOT_DECODE_CODECS)?;
  let lists = sites.inline_chains(hot, ["codec_zenoh_msg_put.extensions"])?;
  // InlineDecode::Codecs(lists), as before.
  ```

  The reads of that codec's own view, `read_with` and `read_into_with`, then hold the loop for a read by
  `ByDocument`, whoever calls them. The codec need not be hot, no codec that holds it need be named, and neither its
  parent nor an arm beside it grows. Where the codec is hot as well, its form held in place, a second copy of its read
  already, holds the loop too. The rule of the chain's site says it in the generated source: its type is
  `ChainSiteRule<Straight<..>>` and its comment what the name costs.
- **What the name costs besides the loop.** A codec read by one body with others of its shape (`shared_bodies`,
  docs/adr/0225, D4) leaves that body for one of its own. A codec off the hot path is kept printed, as `--printed`
  keeps one, whatever form `--cold-codecs` gives the others, and its unit states no size of the size model's.
  `sce-codegen deployment` takes no `--inline-chain`: what it writes does not depend on it.
- **A name that would do nothing is refused** before anything is written, by `codegen/inline-chain-not-walkable`: one
  that is not `<codec>.<chain>`, a chain the codec has not, a chain whose view scans it by a rule of its own type, and
  a chain of a codec generated without its view. A name of no codec of the set, or of two, is refused as one of
  `--inline-decode-for` is.
- **`{Codec}HeldWalk`** is what the form held in place of a hot codec scans a named chain by. It scans one not named by
  `{Codec}Walk`, the walk the list names, as every entry point does. No list names the first, and a consumer does not.
