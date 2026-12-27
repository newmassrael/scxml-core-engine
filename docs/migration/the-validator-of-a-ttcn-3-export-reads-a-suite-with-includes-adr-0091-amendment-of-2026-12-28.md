# The validator of a TTCN-3 export reads a suite with includes (ADR 0091, amendment of 2026-12-28)

`sce-ttcn3-validate` refused a suite that holds an `<xi:include>`, in the suite's document or in a test component. It
reads one now, and holds what the include brings to the three checks as it holds everything else. It accepts the forms
the export accepts (docs/SCE_ACCEPTED_SUBSET.md §2.7) and refuses each of the others by name, with the row and the file
the include is written in.

## Who it concerns

- A consumer whose test components share states or whose suites share declarations by `<xi:include>`.
- A consumer that calls `sce_ttcn3_validator::validate` or `validate_directory` from Rust, or implements its `Files`.
- A consumer that runs the generator with `SCE_FILE_ROOT` set: the validator keeps to the folder now as the generator
  does.

## What to do

- **Give the validator the `-I <dir>`s the export was given**, in the same order: `sce-ttcn3-validate -I common
  suite.scxml out`. An include of a component is not searched in them, by either program.
- **Run both programs from one directory** where an include is found from the working directory. Run from two, they may
  find two files, and the validator then says that the witness names no construct of the suite.
- **Pass the include directories to `validate` and `validate_directory`**, `&[]` where there are none: they are the
  second argument.
- **`witness::Construct` has a member `file`**, and a construct's row is a `documents::Row`, a line and the file of it
  where that is not the document. `Files::included` answers what an include names; it is given for an implementation
  that looks beside the including file alone.
- **A component two of whose states have one id is not read**, and is named with both rows. An include brings such a
  pair where one file is included twice in one document.
