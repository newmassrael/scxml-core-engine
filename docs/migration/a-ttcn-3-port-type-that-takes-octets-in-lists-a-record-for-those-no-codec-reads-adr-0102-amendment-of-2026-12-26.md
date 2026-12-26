# A TTCN-3 port type that takes octets in lists a record for those no codec reads (ADR 0102, amendment of 2026-12-26)

## Who it concerns

Who runs a suite exported by `sce-codegen export-ttcn3` whose port types take in a message of a codec or of the octets
message type: the test ports, the logger, and a types module or a manifest reader written apart from SCE. The export of
a suite of event schemas is the text it was.

## What to do

- The types module declares `type record unreadable_octets { charstring message_type, octetstring octets }` once, and
  each such port type lists `in unreadable_octets;` last. Generate the port classes again.
- The test port enqueues one where the decoding function of the message's type answers 1 or 2 or leaves octets, or where
  a frame is past the bound of the octets message type: the type's name and every octet as it came, in place of a dynamic
  error. A `receive` with no argument takes it, and no template of the suite is of its type. There is no codec function
  of it.
- The logger writes a detected or received `unreadable_octets` as a record of the test log with `type` from
  `message_type` and `octets` in place of `value`.
- The manifest states the record with no `event`, its fields of two forms of type new to it, `{"kind":"charstring"}` and
  an `octetstring` with no `max_octets`. A types module written apart from SCE declares it too.
- An event schema, a codec or another document whose record would be named `unreadable_octets` is refused in such a suite
  (`test-profile/export-name`): rename the document.
