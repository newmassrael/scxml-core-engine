# ADR 0203 — A cold codec is a table only where a size model finds its table smaller than its printed body, and its unit says the figures

- Status: Accepted (2026-12-08), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided rather than asked.
- Requested by: a downstream bare-metal consumer, 2026-12-07, as its SR17 ("a table no larger than the printed body
  it replaces", its SR7 restated), the precondition of its moving every cold codec and cold variant to a table.
- Amends: ADR 0180 D1 ("there is no cost model inside SCE"), for one build option of its own (D5).
- Related: ADR 0139 (the build's hot roots and the codecs it keeps printed), ADR 0155 (the first tables, measured
  larger), ADR 0173 decision 3 (a cold body reads and writes its fields out of line), ADR 0180 (a codec is printed or a
  table of its value's layout, read and written by one interpreter).

## Context

The consumer generates every codec off its hot path printed (`ColdCodecs::Printed`), each field read and written out
of line (ADR 0173 decision 3), because at its C4 reading, on ADR 0155's tables, the tables did not pay at any count of
codecs: its client's codec job rose from 32,316 to 38,635 B. It read three causes:

1. **The walker is a fixed cost** the image links whole: `read_table` 2,549 B, `write_table` 2,093, `Gate::open` 244.
2. **Each table's own code was larger than the printed body it replaced** (`init_body` 453 to 710 B, `decl_kexpr` 275
   to 480): a `TableSource` was four row matches per codec and per source type.
3. **A nested write went through `DynSink`**, a second instance of every nested writer.

ADR 0180 replaced ADR 0155's tables. Where each cause stands on it:

- Cause 3 is gone. The encoder is one non-generic function over `&mut dyn SceSink<Error = CodecError>`; a nested
  codec is a row whose table the same encoder walks, so no nested writer is instantiated at all, and what is left per
  sink type is `ErasedSink<K>`'s forwarders (four writes and a position), one instance per sink type an image writes
  into, never per codec.
- Cause 2 is gone as code: a table codec has no body of its own, only its `static` rows and one call of an entry point
  per method (ADR 0180 D9 criterion 4). It is not gone as bytes. A row (`CodecRow`) is wide, since it carries every
  form a field can take, about 136 B on a 32-bit target, where a printed body spends about 16 to 20 B of code on a
  field it reads or writes out of line. A table counts its rows once per type it states (the owned value, a view of
  its own, the parts), where a printed body counts each field once per body.
- Cause 1 stands: the walker (one `decode`, one `encode` and what they call) is a fixed cost an image that holds one
  table links whole, and it is paid back only by what the tables together save.

So whether a codec's table is the smaller is no longer a question of the generator's code shape but of two counts the
generator knows before anything is compiled: the rows its tables hold and the fields its printed bodies read and
write. The consumer's rule (a codec whose table reads larger than its printed body is named printed) asks it to learn
that count codec by codec from a regenerated image, where the generator can state it from the document and say it.

## Decision

### D1. The walker is one instance per image, and nothing of it is per codec

This record keeps ADR 0180 D3 as it stands and states it as what SR17 asked: the walker is `decode` and `encode`, each
one symbol, generic over no value and no sink; a table codec adds rows and entry-point calls, no instance of any body;
a sink type adds the forwarders of one `ErasedSink<K>`. No `DynSink`, no `TableSource` and no row match per codec is in
the runtime. Nothing of the runtime changes here.

### D2. A size model prices each type of a cold codec in both forms

`sce_build::forge::size_model` counts, from the codec's document (`CodecShape`: its fields, its variant and arms, its
gated fields, the fields that hold another codec, whether it has a view of its own, and why no table states it, as its
Rust generation answers), the bytes each of its types costs in each form, by one linear model whose coefficients are
stated (`SizeModel`):

- **as a table**: the table's header, a row per field and per variant, an arm row per arm, and one call of an entry
  point per method of the type (three for the owned value, two for a view, one for the parts);
- **printed**: per body the type reads and writes with (one read and one write for the owned value and a view, one
  write for the parts), a frame, a test per gate, a call per held codec, a dispatch per arm, and a read or a write per
  field.

The stated coefficients (`SizeModel::THIRTY_TWO_BIT`, the default) are those of a 32-bit bare-metal image built for
size: a row of 136 B, a header of 64, an arm of 32, an entry-point call of 12, a frame of 24, a field read of 16, a
field write of 20, a gate of 8, a held call of 16, an arm dispatch of 12, and a walker of 6,144. A build hands its own
(`BodyReadSites::build_lists_sized`) once its size ledger has read an image and refitted them; the model is a
statement of the generator's code, which the ledger checks, not a measurement SCE pretends to.

### D3. The set's choice: stated, reached, smaller in every type, and paying the walker

A codec off the hot path and not kept printed (its build's `--printed` list) is a table only where all of these hold;
each is decided for the set, since a table reads the codecs it holds by their tables:

1. **A table states it**: its own generation does not refuse a table, and every codec it holds, transitively, is
   stated too. A cycle of holding is no table. A codec the build keeps printed states no layout, so a codec that
   holds one is printed and its answer names it; a hot codec states its layout (ADR 0180 D2) and may be held.
2. **It is counted with what it reaches**: its table's figure in each type adds the table data of every codec it
   reaches that is not a table of its own, since the image then holds those rows for it alone.
3. **It is smaller in every type**: in each type it has, its table is strictly smaller than its printed body, so no
   reading of the image, whichever of its types it reads or writes, holds more of it as a table. A fixpoint removes
   any codec that fails, and recounts the others.
4. **The set pays the walker**: the set keeps its tables only where what they save together is more than
   `SizeModel::walker`; otherwise every one is printed and its answer says by how much the set fell short.

### D4. `ColdCodecs::Smaller` generates the model's choice and says it

A third value of the build's cold form, beside `Tables` (the default, unchanged) and `Printed`:

- each cold codec is generated as a table where D3 makes it one, and printed with its fields out of line otherwise;
- every layout the `Tables` build states is stated, so a codec's public types do not depend on the model's answer
  (ADR 0180 D2, ADR 0140's amendment of 2026-11-26);
- each cold codec's unit carries one comment line, "`{Codec}` by the size model (docs/adr/0203): ...", with its form,
  each type's two figures and the reason; a hot codec, or one kept printed, has none;
- the answers are the build's to read, per codec (`HotCodecs::size_of`, `HotCodecs::sizes`, each a `CodecSize` that
  serialises with its figures and reason), and `BodyReadForms::model_printed` says the model's answer to the
  generator.

A build that does not ask for `Smaller` generates exactly what it did.

**Amendment (2026-12-25): the command line names the form.** The option was the library's alone, so a consumer that
generates by `sce-codegen` had every cold codec a table and kept a second generator of its own, linked against the
library, for this one choice. `generate` and `deployment` take `--cold-codecs tables|printed|smaller`, `tables` by
default. It is one flag for the tree and for the deployment that serves it, since a tree of `printed` states no layout
and its deployment then states itself to no table. It is refused without `--inline-decode-for`: a set that names no
hot roots prints every codec, and a form given to it would be ignored without a word. The model's coefficients stay the
library's to refit (`build_lists_sized`): they are a fit to an image and no choice of a form.

### D5. ADR 0180 D1 amended: a size model, for the build that asks for it

ADR 0180 D1 refused a cost model inside SCE because the cost of a form is a fact of one image's workload. That holds
for instructions, and hotness stays the build's declaration, as do the codecs it keeps printed. The bytes of a form
are not a fact of a workload: they are a fact of the code the generator writes, which the generator can count. So
this record adds a model for bytes alone, which a build asks for by name, whose coefficients the build may refit, and
whose every answer is written beside the codec it decides, so the size ledger can hold it per codec. ADR 0180's
alternative "A cost model or a feature that chooses the form" stays refused for a feature and for any model of
instructions.

## Consequences

- At the stated coefficients every cold codec is printed: a row is wider than what a printed body spends on a field,
  so no table is smaller than its printed body in every type, and the set saves nothing to set against the walker.
  This is the honest answer to SR17 today, and the consumer's `ColdCodecs::Printed` build and its `Smaller` build
  generate the same forms; the units say why.
- What would make tables the smaller is a narrower row: a row laid out by its form, the rows of a codec packed, or
  the forms a codec does not use left out of its row. That is a change of the runtime's row layout and of every table
  the generator prints, and is the open next step; the model's `row` coefficient is where it shows, and this record's
  tests already hold the generator to the model's answer whatever the coefficients.
- A build of `Smaller` costs the generator one refusal check of each codec's document more, to know whether a table
  states it.
- No public type, generated name or byte on any wire changes; no golden and no committed generated tree moves, since
  the unit's comment is written only under `Smaller`.

## Alternatives considered

- **Keep the consumer's rule alone** (a codec whose table reads larger is named printed). It asks for one regenerated
  image per guess and a list kept by hand against every document change. Refused: the generator knows the counts.
- **Choose per codec without the set** (each codec against its own printed body, its reach and the walker ignored).
  A table that holds a printed codec cannot read it by its table, and a table smaller than its body can still leave
  the image larger once the walker is linked. Refused: D3.
- **A table where it is smaller in total over its types.** An image that reads only one type of a codec would then
  hold more of it as a table. Refused: smaller in every type.
- **Measure by compiling each form.** A compilation per codec and per form, for a target the generator does not own.
  Refused: the model is linear and stated, and the ledger refits it.
- **Make `Smaller` the default.** It would change what every existing build generates on a model no image has yet
  confirmed. Refused for now: the default stays `Tables` until a reading holds the model.

## Acceptance

The consumer's size ledger reads each codec of its two images in a `Smaller` build and puts the bytes it finds beside
the figures the codec's unit states: the form chosen is the smaller one the image holds, per codec. Where a figure is
off, the consumer refits `SizeModel` by `build_lists_sized` and the record of the reading goes under "Measured".

## Measured

Nothing yet.

## Tests

- `sce-build` `forge::size_model` unit tests: each type's figures are the model's terms; a view type only where the
  codec has one of its own; a table larger in one type is printed; a table smaller in every type is one only where the
  set pays the walker; a table counts the rows it reaches; a codec that holds one no table states is printed and says
  which; a codec that holds itself is no table; at the stated model a small cold codec is printed and says by how
  much.
- `sce-build/tests/a_cold_codec_is_a_table_only_where_its_table_is_the_smaller.rs`: every cold codec of a set has
  the model's answer and no hot one has; at the stated model every cold codec of the request's set is printed, states
  the same layouts as under `Tables` and says its answer in its unit; under a model where tables are smaller, the
  model finds a table states a codec exactly where the `Tables` build writes it by one, and the `Smaller` build
  writes by its table exactly the codecs the model makes tables; a codec that holds one kept printed is no table and
  names it.
