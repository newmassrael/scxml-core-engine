# A port queue of a test component has a capacity (ADR 0242, D8)

## Who it concerns

Whoever runs a test case in which more than 16 messages wait in one port's queue,
builds a `Configuration` of a test profile runtime by naming every field, or
calls a runtime's `Port` directly.

A `<sce:test-port>` takes `capacity`, the most messages its queue holds; it is 16
where the port states none. A message appended to a full queue ends the test case
with `error`. The Rust, C++, Go, Kotlin, Python and Swift runtimes bounded no
queue before, and C11 bounded the queues of a run together. Once a run has ended
with `error`, its test log holds nothing more of what a component does.

## What to do

- A test case that holds more than 16 messages in one queue states the
  `capacity` on the port of its component.
- Rust: a struct literal of `Configuration` names `capacities_of_type`, and
  `Port::enqueue` answers whether the message was queued.
- C++: `SCE::Test::Port::enqueue` answers whether the message was queued.
- C11: `sce_test_configuration_t` ends with the stated capacities and their
  count, which a positional initializer gives (`NULL, 0u` for none).
- Regenerate your test units together with the runtime.
