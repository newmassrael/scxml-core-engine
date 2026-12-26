# Octets no codec reads are a message a receive any takes, and the test log holds them (ADR 0102, amendment of 2026-12-26)

Octets of the system under test that their codec refuses, that end before the message does or of which some are left,
and a frame past the bound of the octets message type, ended a test case with `error`. They are now a message of the
port: no template matches it, a receive with no template takes it, and where no branch does it stays at the head of the
queue until a timer or the guard. A value the codec refuses, sent by the test case or handed by an adapter, is an
`error` as before.

## Who it concerns

A suite whose system ports carry messages of a codec or the octets message type, which Rust alone generates; who reads
`sce-test-log.v1` or the `record` frames of `sce-test-run.v1`; and who uses `sce_rust_runtime::test` itself: a system
adapter, a sink of the test log, or a machine written by hand. A suite of event schemas runs as before and writes the
same logs.

## What to do

- **Look first at each receive with no template that skips what a test case does not care for**
  (`<transition sce:receive="p" target="waiting"/>`). It skips malformed answers now too, where the run ended with
  `error`. Where such an answer is a verdict of its own, take what reads by a template first, and what is left does not
  read:

  ```xml
  <transition sce:receive="link" sce:test-template="the_answer" target="answered"/>
  <transition sce:receive="link" sce:test-template="any_frame" target="another_answer"/>
  <transition sce:receive="link" target="no_frame"/>
  ```

  `any_frame` is a template of the type whose root is `<sce:any-value/>`. A state with no receive any waits on, behind
  the octets at the head of its port, and its timer or the guard decides.
- **A reader of test logs** finds in a `message-detected` and a `message-received` exactly one of `value` and `octets`:
  `octets`, in upper-case hex, is every octet of a message no codec read, and its `type` is the one it was to be of. A
  reader that takes `value` for granted fails on it. The log does not say why they could not be read. The schema is
  `pre-release` and keeps its version; a log of a run that met no such octets is the bytes it was.
- **A reader of `record` frames** finds why in `detail`, beside a `message-detected` that holds `octets` and beside no
  other record. No program writes these frames yet.
- **Rust: generate the test components and take the runtime of one commit.** A receive with no template calls
  `ComponentContext::receive_any`, new, which returns nothing. A component generated before calls `receive`, which
  answers a message and panics on octets that are none.
- **Rust, written by hand:** `TestLogEvent::MessageDetected` and `MessageReceived` hold `content`, a `MessageContent`,
  in place of `value`: `Value(value)`, or `Unreadable { octets, why }`. A port's queue holds `Queued`, a `Message` or
  `UnreadableOctets`, so `Port::enqueue`, `snapshot` and `remove_head` and the reader `with_snapshot` calls take or
  give one. `LogKind` has `Unreadable`, the line of a result that says why, which the runner of a suite writes to its
  standard error beside the causes of an `error`. A `match` on any of them gains the arm.
- **A recorded trace** is read as before. One that ended at the input that ended its run goes on past it now, to the
  branch that takes it, a timer or the guard. `sce-codegen check-trace` reads the trace of a suite whose system ports
  carry messages of a codec, which it refused: a message fits as its octets, none of them decoded, or as its value.
