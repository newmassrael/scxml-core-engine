# A configuration in Rust carries a CBOR codec as a message type (ADR 0102, amendment of 2026-12-27)

A test configuration whose system port carries a codec of `sce:encoding="cbor"` declares its codec door on Rust: a run
takes such a message as its octets, reads them with the codec's own generated decode into the record view, and writes a
send back with the codec's own encode. Each entry is the field of its id. A record, a union and a list are held in the
types their own documents' units declare, and an `optional<T>` entry the map leaves out is a field of no value. Until now
such a configuration was refused by name.

A configuration whose system port carries a codec one of whose fields holds a value the test log writes no form of, a
float at any depth, is refused at the codec's import (`generate/unsupported-feature`), and the refusal names the field and
says what to write instead. A content-line codec is refused as before.

A field of a positional codec whose id is written in camel case crosses its door too, spelled as each side's struct
spells it; it was refused by name.

## Who it concerns

A consumer that generates a test configuration in Rust, and one that reads the text of a codec refusal of the door: a
value of a view its codec does not carry is said to be "outside its codec's bounds", where it was said to hold more than
them. No codec, no runtime and no other backend changes.

## What to do

Nothing for a configuration generated today. To run a suite whose messages are CBOR codecs, generate it with
`--with-imports`. Where a codec states a measured value as a float, state it as an integer that counts a stated fraction of
the unit, or as a text of a stated bound; the document's own decode and encode take a float as before.
