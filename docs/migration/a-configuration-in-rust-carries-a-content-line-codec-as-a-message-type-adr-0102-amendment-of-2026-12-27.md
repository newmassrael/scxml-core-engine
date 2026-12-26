# A configuration in Rust carries a content-line codec as a message type (ADR 0102, amendment of 2026-12-27)

A test configuration whose system port carries a codec of `sce:encoding="content-line"` declares its codec door on Rust:
a run takes such a message as its lines, reads them with the codec's own generated decode into the record view, and
writes a send back with the codec's own encode. A property and a parameter of a property that occurs once are each the
field of its id, and one that may be absent is a field of no value. The values of a line cut at a separator, and the
lines of a repeated property, are a list, empty where there is no line. A line that carries parameters is a line record
of the view, which holds the line's value under the property's id. Until now such a configuration was refused by name.

## Who it concerns

A consumer that generates a test configuration in Rust. No codec, no runtime and no other backend changes.

## What to do

Nothing for a configuration generated today. To run a suite whose messages are content-line codecs, generate it with
`--with-imports`.
