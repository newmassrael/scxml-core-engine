# C++ raise<Event> takes a text and a byte string as a view and answers a refusal, ADR 0086, section 7.4

The payload struct of a generated C++ machine holds a `string[N]` and a `bytes[N]` entry of an event's schema in the
type of its bound, `SCE::Forge::OwnedText<N, Storage>` and `SCE::Forge::OwnedBytes<N, Storage>`, as its variables and
the schema's own unit hold them, where it held an open `std::string` and `std::vector<uint8_t>`. The seam that raises
the event takes each as a view of what the host holds, holds it to its bound and copies it once, into the payload the
event carries. Before, a host's text past its bound was raised, and read by the machine at whatever length it had.

## Who it concerns

It concerns a C++ host that calls `raise<Event>` of an event whose schema holds a text, a byte string, or an optional
one of either, and code that names a member of a `<Machine><Event>Payload`. An event of numbers, truth values and enums
is raised as before. A delivery that arrives as data was held to its bounds already.

## What to do

- **Read what `raise<Event>` answers.** Where the schema holds a text or a byte string it answers a `std::string` marked
  `[[nodiscard]]`, empty where it raised the event, and otherwise the refusal
  (`'name' is 9 bytes, past the 8 its type declares`), with nothing raised. A text that is not well-formed UTF-8 is
  refused too.
- **Hand it what you hold.** A text is taken as a `std::string_view` and a byte string as an
  `SCE::Forge::Span<const std::uint8_t>`, an optional one as `std::optional` of the view: a `std::string`, a literal and
  a `std::vector<std::uint8_t>` convert as they are. Bytes written in braces name their list,
  `std::vector<std::uint8_t>{1, 2}`.
- **An event whose schema holds a list or a record** takes each such field by `const` reference; a call that moved its
  value in goes on compiling, and the value is copied once.
- **A payload you build yourself** is filled through its types: `payload.name.assign(text)` answers whether the text
  lies within the bound, and `decltype(payload.name)::literal("beta")` holds a literal the compiler judges.
- Generate the machine again with the runtime of the same commit.
