# ADR 0050 — A build's bounds are read by name, and a send is held to the bound that reads it

- Status: Accepted (2026-10-21) and implemented, under the owner's standing rule: the most
  long-term correct way, cost ignored
- Date: 2026-10-21
- Scope: `crate::limits` and the readers of `sce:limit` (`forge::parser` keeps the name beside a
  field's `sce:max-size`, `ForgeField::limit`, `RecordField::limit`); the expression layer
  (`forge::expr`'s `lower_build_limits`, `TypeCtx::limits`); the statechart's scope
  (`StaticScope::limits`, `named_limits`) and the algorithm's (`AlgorithmTypes`); the machine's
  declaration of its bounds on the six generated backends (`StaticTarget::limits_def`); the
  event-schema unit's templates; the check of a `<send>` (`forge::static_datamodel`,
  `SentValue::misfit`, `declared_text_bound`); docs/SCE_ACCEPTED_SUBSET.md ("A bound a deployment
  chooses", "A bound is read by its name", "A text is held to the bound of the field that reads
  it", the EventSchema kind)
- Related: ADR 0046 section 6 (the shared list's bounds, `shared_typed_text` among them),
  ADR 0005 (`sce-static` closes its gaps by bounding and declaring), ADR 0047 (a check hole of the
  same shape, H2), the send rule of 2026-10-21 (a sent value is held to the field that reads it)
- Amended (2026-12-06): the declared bound of a sent value, a render's hole and a lift's text is
  read by the one analysis of text bounds every lowering reads (`forge::text_bound`,
  `present_bound_of`, which `declared_text_bound` in `forge::static_datamodel` calls), where
  the check kept a reading of its own. Where the two read an optional value apart, the bound is
  its element's: an absent value carries no bytes (ADR 0055, section 1), so `optional<string[B]>`
  and `optional<bytes[B]>` are held at `B`. The one analysis also bounds a number joined to a
  text by its type's longest text, and a call by the bound its callee declares on what it returns;
  a call whose callee declares none is held where it arrives, as before (section 4)
- Amended (2026-12-08): a build writes its limits once, in a limits file every command of the
  build is given (`sce-codegen --limits FILE`), with the command line's `--limit` laid over it by
  name (section "Amended: a build writes its limits once")
- Amended by: ADR 0153 (D7), in section 4: a reference to a blob is held to the bound of the
  field that reads it as a text is, by the size the store wrote into it. The bound stands on the
  reference's place (`sce:max-size` and `sce:limit`); a place of a smaller one refuses a
  reference from a place of a larger one where it is sent, and an assignment narrows it

## Context

A `sce-static` document bounds every text, byte string and list it holds, and `sce:limit` names a
bound so that a build moves every element that carries the name together
(`sce-codegen --limit name=N`). An application built on the standard shared list found three
gaps around those bounds:

1. **Nothing generated names a bound.** A schema field's `sce:max-size` became the size of a
   buffer and nothing else: no constant in any backend's generated code. A host that must stop a
   title past 32 bytes before it sends it (a screen that counts, an input that refuses) copied
   `32` by hand, and a deployment built with `--limit shared_typed_text=64` left every copy
   behind without a word.
2. **A statechart cannot read a bound.** It holds a text to its bound only by failing an
   assignment past it; a guard that tells the user, or a statechart that cuts a text to fit,
   had no value to compare with.
3. **A send ignores the receiver's bound** (a defect). `check` accepted
   `<param name="text" expr="written.text"/>` where `written.text` is a record's 96-byte field and
   the receiver, the list's `record_list.edit`, reads a 32-byte one. The list refused every
   delivery past 32 bytes when it read it, and the parent was told nothing; the rule that holds a
   sent value to the field that reads it held its kind and not its bound.

## Decision

### 1. One number per name, the build's

The value of a bound is the number the build resolved it to: the one `--limit` gave the name,
or the one its element wrote. The readers already resolve it where they read the element
(`crate::limits::resolve`); the name is now kept beside the resolved number
(`ForgeField::limit` for a schema field, `Variable::limit` for a statechart's variable, and the
algorithm's local and return), so the generated code and an expression can name it. A document
names a set of bounds (`named_limits`): its own variables' and its imported schemas' fields'
for a statechart; its locals', its return's and its records' text fields' for an algorithm.
Where two of its elements name one bound and resolve to two numbers, the name has no one value:
it is declared by no constant and a read of it is refused naming both numbers. (A build of the
repository's documents keeps one number per name, as
`the_bounds_of_the_repository_that_share_a_name_write_one_number` already holds.)

### 2. A statechart and an algorithm read a bound as `_x.limits.<name>`

SCXML reserves the system variable `_x` for what a platform adds to a session's variables, and
no document may declare it, so a read under it cannot collide with a variable, an import's
alias or a builtin. `_x.limits.shared_typed_text` reads the number the build gave the bound.
The expression layer writes the read as the integer literal of that number before anything else
reads the tree (`lower_build_limits`), so it is the same on every backend and in the
Interpreter's lowering, and it is held to the place it lands in as any literal is (a bound of
300 read into a `uint8` is refused when the document is built, as `300` would be). A name the
document does not name is `expression/unknown-member`, naming the ones it does; a name with two
numbers is `expression/unsupported-construct`.

A literal rather than a typed value of its own is the reading because the number is the
build's, fixed before any code is generated: a literal is the one form every backend and the
Interpreter already spell alike, and a typed read would need a declaration in scope at every
place an expression is lowered (a machine's methods, an algorithm's body, an adapter, the
Interpreter's document), where the constant of section 3 lives only in the machine's unit.

### 3. A machine and a schema's unit declare each bound as a typed constant

- **A machine** declares every bound it names (section 1) with one value, named by the machine
  and the bound: Rust `<Machine>Limits::<NAME>` (`u32`, associated constants of a unit struct),
  Kotlin `object <Machine>Limits` (`const val … : UInt`), C++ `struct <Machine>Limits` (`static
  constexpr std::uint32_t`), Go `<Machine>Limit<Name>` (`uint32`, package constants named by the
  machine as everything a package of several machines declares is), Python `class
  <Machine>Limits` (`int`) and C `<MACHINE>_LIMIT_<NAME>` (`UINT32_C`). It is declared beside the
  machine's own types (`StaticTarget::limits_def`).
- **A schema's unit** declares, for each `string` and `bytes` field with a `sce:max-size`,
  `<FIELD>_MAX_SIZE` (Go `<Field>MaxSize`, C `<SCHEMA>_<FIELD>_MAX_SIZE`), its comment naming the
  `sce:limit` when one names the bound, beside the event name and revision the unit already
  names.

A bound is a count of bytes or elements that fits 32 bits (`crate::limits` refuses any other),
so every constant is the language's unsigned 32-bit integer, the type a length is read as in a
`sce-static` document. The machine's constant is what a host that drives the machine reads; the
schema's is what a host that builds the schema's payload reads; both are the number the build
resolved, so neither can disagree with the buffer.

### 4. A send is held to the bound of the field that reads it

Where the rule of 2026-10-21 holds a `<param>` of a `<send>` to the field that reads it (the
schema the document declares the event by, and the schema each child the send is delivered to
declares it by), a string or a byte string is also held to the field's `sce:max-size`: a value
whose declared bound is past it is refused at the `<param>` as `scxml/static-datamodel-rule`,
naming both bounds. The declared bound of a value (`declared_text_bound`, which reads
`forge::text_bound::present_bound_of`) is a literal's length, a variable's `sce:capacity`, the
`sce:max-size` of a field of a record variable, of the element a
list of records is indexed at, of a `<foreach>`'s record item or of the payload, the larger of a
conditional's two values and the sum of a join's two — each as the build resolved it, so a build
that moves both bounds together keeps a send that fits. A value whose length nothing declares
(a call) is held where it arrives, as before.

The narrowing the language offers is the assignment: the value taken into a variable whose
`sce:capacity` is the field's bound, which fails as `error.execution` when it does not fit (and
the transition's block ends, §4.9 of SCXML, before anything is sent), and that variable sent.
The refusal says so. No new narrowing form is added: an assignment is already the one place a
text is held to a bound, on every backend and in the Interpreter alike.

## Alternatives considered

- **A builtin function, `limit('shared_typed_text')`.** A call of a name an author may also
  declare (an import's alias, a variable), a string argument where only a literal means anything,
  and a new callee the closed scope, the enum judge and seven lowerings would each have to know.
- **Reading a field's bound, `Edit.text.maxSize`.** It answers a schema's field, not a
  deployment's bound: a statechart that holds a list named `merge_values` and imports no schema
  that names it could not read it, and two fields bounded by one name would be two reads of one
  number.
- **A typed read lowered to the machine's constant.** Section 2: a declaration in scope at every
  lowering site, for a value the build already fixed.
- **The constants on each backend's payload type** (a Rust associated constant of
  `<Machine><Event>Payload`). A machine generates a payload type only for the events it reads; a
  bound named by a variable or a list has no payload type to hang on; and the schema's own unit
  already is the type a payload is built from.
- **Refusing every sent text whose bound nothing declares**, as a typed host request does. It
  would refuse a join of a text and a number or a call's text, whose length is a run-time fact,
  and give the author nothing the field's own read does not; what is refused here is a send that
  the build can see may not fit.
- **Holding the bound at the send at run time, before the message leaves.** A send that cannot
  fit is the author's to see when the document is built, and the run-time refusal where the
  message is read already exists and stays.

## Consequences

- A host reads `RecordListParentLimits::SHARED_TYPED_TEXT` (or the schema's `TEXT_MAX_SIZE`)
  and holds a title to it; a deployment that builds with another number moves the host's
  constant with the buffer.
- A statechart compares a text with its bound by name (`len(title) <=
  _x.limits.shared_typed_text`), and so does an algorithm.
- A parent that sends a record's 96-byte text as a 32-byte field is refused when it is built,
  and narrows it by an assignment it writes.
- Every committed tree of a machine that names a bound, and every committed schema unit with a
  bounded field, gains its constants.

## Amended: a build writes its limits once (2026-12-08)

### Context

Section 1 makes the value of a bound "the build's", and gave the build one way to say it:
`--limit name=N` on a command line. A build is more than one command line. It generates each lane
(`generate`, `orchestrate`), checks (`check`), writes the models (`model`) and runs the formal
judges, and each is a run of the program that has to be told the numbers again. A repository built
on SCE gave `--limit random_bytes=16` in the script that generates and not in the one that judges:
`model` refused a document `generate` took, and where it had not refused, the model would have
been of a machine nobody builds. ADR 0156's amendment of the same day made every command read a
document alike under one set of limits. It did not make the build hold one set.

What carried the numbers, each for one route: the command line's `--limit`; `Generation::limit` of
`sce-codegen-build`, for a build script; `LIMITS` of `sce_add_forge`, for CMake; the `arguments` of
a tree's declaration (`tools/codegen/trees/*.toml`); and `limits` of an implementation in a seams
manifest (ADR 0170, "Amended for the first seam written above another", item 4), which only the
judge of seams reads. No one of them is read by every command. The `limits` a `deploy.yaml` gives
a machine are another thing, the capacities a `<sce:capacity source="deploy">` reads, and a
document set built with no deployment has none.

### Decision

1. **The limits file.** One JSON object, `v` and `limits`, the number of each bound by its name as
   `--limit` takes one:

   ```json
   {"v": 1, "limits": {"frame_max": 2048, "random_bytes": 16}}
   ```

   It is written by the repository that owns the build and never by SCE
   (`schemas/sce-limits.v1.schema.json`, `pre-release`; `SCE_WIRE_CONTRACTS.md`). Its one reader,
   `Limits::from_file_text` in `crate::limits`, refuses a key it does not know, a file of another
   `v`, a name that is no limit name and a number that is no positive whole number of 32 bits,
   every problem at once (`cli/usage`); a file that cannot be read is `cli/read-input`. Either
   ends the run before a document is read.
2. **Every command of the build is given it.** `sce-codegen --limits FILE <command>`, global as
   `--limit` is. The program resolves the limits of the run once, before any command
   (`limits_of_run`), and they are in scope for the whole run as before (`crate::limits::scope`),
   so nothing past the command line knows whether a number came from the file or from the line.
   Each route that runs the program gives the same file: `Generation::limits_file`
   (`sce-codegen-build`), `LIMITS_FILE` of `sce_add_forge`, a tree declaration's `arguments`.
3. **The command line is laid over the file.** A `--limit name=N` beside `--limits` gives `name`
   the number `N` for that run and leaves every other name the file's (`Limits::overlaid`): a
   probe at another number, a lane built larger. Such a run is another build than the file's, and
   item 7 is what shows it.
4. **A name no document of a run carries moves nothing there**, as under `--limit`, so one file
   serves a command that reads one document and a command that reads forty.
5. **The file is an input of what a run writes.** The `source-hash` folds the limits of the run
   whole (`forge::drift`), so the file's numbers are in every header as the command line's were,
   and a tree generated under the file is the tree the same numbers on a command line generate.
   The file is among the prerequisites of a generation (`--write-deps`) and the files it read
   (`--reads`), so a build system and an action cache (ADR 0097) make the generation again when
   the file changes.
6. **An implementation of a seams manifest that names no `limits` is judged at the run's.**
   Because the hash folds the limits whole, an interface generated under the build's file is
   headed by a hash no subset of the file's names gives: a manifest that repeated the numbers by
   implementation would be a second place to write them, and one that repeated only the names a
   seam carries would be refused as the manifest not as the tree. So an entry with no `limits` is
   read at the limits of the run that reads the manifest (`formal seams --limits FILE`), which
   are none where the run is given none, as before. An entry that names `limits` names them
   whole, and the run's are not laid under it: it says what numbers its interface was generated
   at. This replaces "absent, the seam is read as written" of ADR 0170's item 4.
7. **A build given other numbers does not pass for this one.** What shows a number is as it was,
   and was read again for this amendment. A refusal that rests on a bound a name carries says the
   name and the number this build gives it (`forge::expr::judge_bounded_argument`). A model lists
   each limit it took, with its number, among the bounds a verdict that holds is said within
   (`crate::limits::applied`; the verdict reads "holds within: the limit `drawn` the model is
   built with (16) reached"), and a model built as written lists none. The `source-hash` of every
   generated file differs, and the label of a seam's implementation carries its limits. So a
   command given another number than the build's, by a `--limit` laid over the file or by no file
   at all, answers in its own numbers.

### Moving a build to the file

The limits are written there once. A repository that gives `--limit` today:

- writes the numbers of every `--limit` of its scripts into one limits file at its root;
- gives `--limits <file>` to every `sce-codegen` command it runs, those that generate
  (`generate`, `orchestrate`), those that check (`check`, and `verify`, which computes a tree's
  `source-hash` again) and those that judge (`model`, each `formal` command), and takes the
  `--limit` lists out; where a build script or CMake runs the program, `.limits_file(...)` and
  `LIMITS_FILE` give it;
- takes `limits` out of each implementation of its seams manifest whose numbers are the build's,
  and gives `formal seams` the file;
- generates again. The `source-hash` of a tree moves only where the file holds a name the old
  command line of that tree did not give, since the hash folds the limits whole.

### Not chosen

- **Finding the file by walking up from the working directory**, as a compiler finds its project
  file. A command could then not be run without it. But a checkout of SCE vendored under a
  consumer's tree would run its own tests and gates under the consumer's numbers wherever the two
  share a name (the standard documents name bounds), and no command line would say which file
  moved an output. Every other input of a run is named on its command line, and the limits file
  is too; what is left of "a command line can leave the file out" is answered by item 7.
- **An environment variable that names the file.** The same ambient input by another road, and
  absent from a build's recorded command lines.
- **The words of the command line in a text file**, one `name=N` a line. One grammar, but no
  version to refuse and no schema a repository's tools can hold the file to; the object is the
  one a seams manifest already writes.
- **The limits in `deploy.yaml`.** A deployment places machines. A library and a formal model are
  built with limits and no deployment, and `model` reads none.

### Tests

`crate::limits`: `a_limits_file_validates_against_the_wire_schema`,
`the_limits_schema_rejects_what_the_reader_refuses`,
`a_text_that_is_no_limits_file_is_refused_with_every_reason`,
`the_command_line_is_laid_over_the_file_by_name`.
`sce-build/tests/a_document_is_judged_alike_by_generate_and_by_model.rs`:
`every_command_reads_the_limits_one_file_holds` (`check`, `model` and `formal obligations` under
one file and under the command line laid over it),
`a_file_that_holds_no_limits_ends_every_command_with_its_reasons`,
`a_model_names_each_limit_it_is_built_with_and_its_number` (item 7).
`sce-build/tests/a_limit_moves_every_bound_that_names_it.rs`:
`a_limits_file_builds_what_the_same_limits_on_the_command_line_build` (items 3 and 5).
`formal::seams`: `an_implementation_that_names_no_limits_is_built_at_the_runs` (item 6).
`sce-codegen-build`: `a_run_is_spelled_as_the_command_line_takes_it`;
`sce-build/tests/the_conformance_cmake_route_declares_what_the_generator_plans.rs`:
`every_forge_generation_is_run_with_the_limits_file_of_its_call`.
