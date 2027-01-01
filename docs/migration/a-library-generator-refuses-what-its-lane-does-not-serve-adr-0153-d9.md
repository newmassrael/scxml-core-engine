# A library generator refuses what its lane does not serve (ADR 0153 D9)

The command refused a machine that runs an operation, or holds a type or construct, that a backend does not serve. The
library entry points of `generator` (`generate_cpp`, `generate_c11`, `generate_kotlin`, `generate_go`,
`generate_swift`, `generate_python`, their template-string forms and the Rust ones) asked none of that: they wrote code
for such a machine, or the C11 one stopped the process on a reference to a blob. They now refuse it as the command does.

## Who it concerns

A caller of those functions, the web build among them, that generates a machine itself and does not go through
`emit_model_artifacts`. Callers of the command are not concerned.

## What to do

- The function answers a `GenerateError` naming what the lane does not serve, such as
  `CodegenStandardHostTypeNotServed` or `CodegenTextCodecNotServed`, before it reads a template.
- Generate such a machine for a lane that serves it, or take the construct out of the document.
