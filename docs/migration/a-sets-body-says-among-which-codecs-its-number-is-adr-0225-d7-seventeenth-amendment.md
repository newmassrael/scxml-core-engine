# A set's body says among which codecs its number is (ADR 0225, D7, seventeenth amendment)

A Rust admission set that reads a body by a codec of its own (`<sce:body>` of an `<sce:admission-set>`) named that
codec by its place among the codecs of its generation. A read of another generation took the place as one of its own,
and read the body by whichever codec stood there. The number says now whose place it is, and a read none of whose codecs
has it refuses the entry by name. No byte a codec reads or writes changes, and no verdict of a read under a set of its
own generation.

## Who it concerns

A consumer of the Rust backend that compiles two generations of one document into one program, or that builds an
`AdmissionSet` with a `SetBody`, calls `AdmissionSet::body_number` or `ChainAdmit::known_body`, or lists the values of
`Refusal`. No other backend: a set's body holds the read of its codec there.

## What to do

- **A `SetBody` written by hand** is made by `SetBody::of::<B>(site, id, "<document>")`, `B` the bodies its chain is
  read by. `SetBody { site, id, number: codec_number(<B as ChainBodies>::CODECS, "<document>") }` no longer compiles:
  the place among one generation's codecs is no field of it any more, and the number it holds instead is private.
- **A set written by hand with `bodies: &[]`** is of no generation and reads every chain as it did.
- **Nothing is larger.** A `SetBody` is 16 bytes, as it was: the number stands in the room its alignment left. A read
  by `ByDocument`, and one by a set that names no body, compares nothing more. The read of a body a set names a codec
  for compares the number with those of its own codecs, one subtraction more than it made.
- **`Refusal::ForeignSetBody`** is new. The entry is refused for it, and the frame with `CodecError::ChainEntryRefused`,
  where the read is judged by a set that names a codec none of the read's has the number of. A program that meets it
  hands a read the set of another generation: name the set of the codec's own module, or generate both documents in one
  set.
- **`AdmissionSet::body_number(site, id)`** is `AdmissionSet::body_of(site, id)`, which answers the `SetBody`, and
  `SetBody::number_among::<B>()`, which answers the place among the codecs of `B`: `Ok(None)` where the body names a
  codec by a name `B` holds none of, `Err(Refusal::ForeignSetBody)` as above.
- **`ChainAdmit::known_body`** takes the reader by `&mut`, since it records that refusal.
