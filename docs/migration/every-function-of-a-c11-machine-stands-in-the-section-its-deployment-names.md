# Every function of a C11 machine stands in the section its deployment names

A deployment that gives a machine a section (`platform.c11_section_attribute.class`) places every function of the
machine there. Three kinds were left out, and stood in the default section:

- the doors the machine's header defines inline, `<machine>_init_with_session_id`, `<machine>_hold_incarnation` and
  `<machine>_raise_platform_error` among them, where a compiler emitted one as a function of its own;
- the functions its source runs its invocations and holds an event's data by, and the host's half of a typed
  `<invoke>`: `<machine>_complete_invoke_<id>` and `<machine>_register_invoker_of_<type>`;
- the doors of its saved unit, `<machine>_save`, `<machine>_judge` and `<machine>_restore`.

The header names the placement of what it defines in a macro of its own, `<MACHINE>_SM_FN`.

## Who it concerns

A consumer that places C11 machines in a section of its linker script, whether the deployment names the section or
the build gives `SCE_SM_FN` itself. A machine with no section is generated as before but for the macros, which are
empty.

## What to do

Regenerate, and give the section the room of what now stands in it. A unit of the host that calls a door the header
defines may hold a copy of it in the machine's section as well, and a child's doors stand in the child's section in
its parent's unit. The functions of value types and of algorithms, `static inline` in the headers that declare them,
stand where the unit that uses them does, as before.
