# ADR 0239 — A value a model drafts is a standard seam of one operation: the host sends what the document chose, checks the answer against its schema before the machine reads it, and records what left

- Status: Accepted (2026-12-17), under the owner's standing rule: the most long-term correct, textbook structure,
  cost ignored, decided and not asked. "Order of work" lists the steps; steps 1 to 5 land with this record.
- Requested by: a downstream consumer whose documents draft a report from a deterministic merge of their inputs, a
  draft a person edits and submits. A language model may write the draft; it decides nothing. Every rule of the
  document (who submits, with what right, by which deadline) holds whatever the model answers, and the document
  checks the draft before it keeps it. The consumer also asked for the weeks of ISO 8601 in a time zone, the
  periods its reports cover (D11).
- Amends: ADR 0170, "Amended 2026-12-07: the host features are standard seams" (one more standard seam, which a host
  feature stood beside before it: D10); ADR 0087, section 4 (the model feature `sce-host-model-generate` keeps its
  form and gains a seam beside it); docs/SCE_SEAMS.md section 3.6; docs/SCE_ACCEPTED_SUBSET.md section 2.12;
  docs/SCE_CODEC_CONSUMER_MIGRATION.md; docs/SCE_HOST_FEATURES.md section 2 (the weeks of D11).
- Depends on: ADR 0170 (D1, D2: a seam, its world and the backends that generate it); ADR 0212 (the shape this
  record copies: a world state of history variables, an outcome that leads with a refusal, a personal mark on what
  names a person); ADR 0150, D5 (a credential is the deployment's, named by a handle) and its bounds of an outbound
  exchange; ADR 0169, D10 to D12 (a seam replaced by the havoc of its contract, the property that must survive it,
  and the validator where a result enters a machine); ADR 0178, D6 (the simulated world of a contract); ADR 0109,
  D14 (the marks); ADR 0087 (an answer schema by id, `<sce:lift>`).
- Adds no diagnostic code, no grammar and no lane: the documents are a seam, two records, an enumeration, three
  algorithms and their two records, read by what reads them already.

## Context

ADR 0087 gave a statechart a model: the host feature `sce-host-model-generate` takes a prompt, the id of an answer
schema, a count of tokens and a temperature, and answers a text that `<sce:lift>` reads into a record of the schema.
It is an invocation of the host and no seam. Nothing a judge reads says what it promises, so ADR 0169's havoc has no
contract to replace it by; which provider answers is the host's wiring, with no name a document gives; nothing records
what left the deployment; and what the document sends is one prompt text, so which values of the deployment are in it
is not a fact anything can state.

The consumer's need is the opposite on each point. The model is one input among others, and the property that
matters is the document's: a draft is kept only when it is a value of its schema, the submission stays the person's,
and the deadline stays the document's, for any answer. That is ADR 0169, D11 read for this seam: every property of
the document holds with the seam replaced by the havoc of its contract, and the contract says only what a model can
be held to, the shape of its answer.

ADR 0170's amendment of 2026-12-07 made each host feature a standard seam a statechart calls in its place, so a
model is one more. ADR 0212 is the nearest standard seam: one whose host talks to a remote provider over HTTP with a
credential the document never sees, whose promises span calls and are stated over a world state, and whose answer
names a person. This record copies its shape.

## Decision

### D1. The documents

Three documents under `stdlib/model/`, beside the requests and results of ADR 0087 under `stdlib/host/`:

| Document | Kind | What it is |
|---|---|---|
| `sce:std/model/generation.scxml` | seam `generation` | the world and the operation `generate` |
| `sce:std/model/generation_answered.scxml` | record `generation_answered` | what `generate` answers |
| `sce:std/model/generation_outcome.scxml` | enumeration `generation_outcome` (`uint8`) | what became of the call |

### D2. One operation, every rule given by the document

`generate` takes:

- `provider` (`string[64]`): the id under which the host's configuration names a provider (D7);
- `instruction` (`string[model_prompt=8192]`): what the model is asked to do, the document's own text;
- `input` (`string[model_input=16384]`): the text of a value of the input schema, the only data that leaves (D8);
- `input_schema` and `answer_schema` (`string[128]`): the ids of the schemas of the input and of the answer;
- `max_tokens` (`uint32`, not 0) and `temperature_milli` (`uint16`, at most 2000), as ADR 0087 bounds them;
- `within_ms` (`uint32`, 1 to 600000): the most the document waits, its rule and no default of the host's.

A call that breaks one of the bounds is `invalid_argument` (D3) and sends nothing. The named bounds `model_prompt`
and `model_answer` are ADR 0087's; `model_input` is new, and a deployment gives each another number by
`--limit` as it gives any named bound.

### D3. One refusal from a closed set

`generation_outcome` leads with a refusal, its value zero, and ends with its success (ADR 0212, D5):

| Variant | Where it arises | Sent |
|---|---|---|
| `invalid_argument` | a bound of D2 is broken, or the input is no value of its schema, or a schema id is none the host holds | no |
| `unknown_provider` | the configuration names no provider of that id | no |
| `busy` | the host or the provider serves as many calls as it may | no, or yes when the provider said so |
| `too_large` | the input is more than the provider takes, or the answer more than the record holds | no, or yes when the answer was |
| `timed_out` | no answer within `within_ms` | yes |
| `provider_unreachable` | the provider could not be reached, or failed of itself | yes |
| `provider_refused` | the provider declined the request, or the credential the host presented | yes |
| `schema_not_met` | the provider answered a text that is no value of the answer schema | yes |
| `answered` | the answer is a value of the answer schema (D6) | yes |

A provider that answers in its own words is mapped onto these by its adapter (D7): an HTTP 429 is `busy`, a 401 or
403 `provider_refused`, a 5xx or a connection that fails `provider_unreachable`, a refusal in the provider's own
answer (a content filter, a refusal field) `provider_refused`. A refusal never carries text: the record's answer is
empty unless the outcome is `answered` (D5).

### D4. The record holds the answer and the record of the call

`generation_answered` holds `outcome`; `answer` (`string[model_answer=4096]`), marked personal, since a model's
text about the input may repeat what the input says of a person, so a `<log>` of it writes its marker (ADR 0109, D14);
and the record of the call: `provider` (the id the call named), `model` and `model_version` (what the host asked
of that provider and the version it answered with, or the one its configuration names), `input_schema` (whose fields
are what left) and `sent` (whether the input was handed to the provider). Token counts are not in it: no rule of the
consumer reads them, and a deployment that bills by them reads the host's log.

### D5. The world, its state and the promises

The world is the host's configuration of its providers, each one's credential, its table of schemas, and the
provider it speaks to. Its calls are `admit` (may the call be sent: the checks the host makes before anything
leaves), `send` (hand the input to the provider, answer what it did), `model` and `model_version` (what answered),
`answer` (the provider's text) and `check` (is a text a value of a schema the host holds). No contract reads a
credential, a key or the provider's request.

Its state is history variables (Abadi and Lamport, 1991) no deployment keeps: `admitted` (admitted and not yet
sent), `sends` (how many inputs were ever sent), `sent_provider` and `sent_input` (the last sent), `pending` (an
answer awaits its check), and `checked`, `checked_schema` and `conformed` (the last check and its verdict).

The operation promises, the first six over its parameters and its record, which the checked caller checks at every
call:

1. `answered` carries a non-empty answer and every refusal an empty one;
2. the record names the provider and the input's schema the call named;
3. a model is named exactly when the input was sent;
4. a call that breaks a bound of D2 is `invalid_argument`;
5. `invalid_argument` and `unknown_provider` sent nothing;
6. `timed_out`, `provider_unreachable`, `provider_refused`, `schema_not_met` and `answered` sent the input;

and three over the world, which are the body's proof's (the caller holds no world state):

7. a call that sent anything sent the document's input to the provider it named, once, and one that sent nothing
   left `sends`, `sent_provider` and `sent_input` as they were;
8. `answered` carries the text the host's check found a value of the answer schema the document named;
9. the call leaves nothing admitted and no answer unchecked.

The seam declares no `<sce:function>`, so the C11 harness of a body is written as the Kani harness is, and its
parameters are texts and numbers, so the simulated world and the formal model of a caller read it (ADR 0170's
amendments of 2026-12-08).

### D6. The answer is checked before the machine reads it

The host checks the provider's text against the answer schema and answers `schema_not_met` when it is no value of
it, so the text a machine reads from an `answered` call is always one: the host can count a provider that answers
off its schema, and a deployment may retry another provider by its own rule. The machine still reads the answer
with `<sce:lift>` (ADR 0087), and the lift's refusal is the machine's own validator where a result enters it (ADR
0169, D12): two readings of one schema, the host's to answer the outcome, the machine's to keep the value.

No text of a document holds U+0000 (ADR 0087, section 2.3), so a machine refuses at its door a completion that
carries one. The host therefore answers `schema_not_met` for a provider's text that holds it, whatever the checker
says, and cuts a model's version before it.

There is one reader of a schema, not two. The checker the host holds for an id is the one the build writes from the
schema document the lift reads (order step 6); until that step lands a deployment registers the checker of each
schema it names, and SCE ships no general JSON Schema validator in a runtime, which would be a second reader of a
schema the build already reads.

### D7. A provider is host configuration named by id

A provider is a row of the host's configuration: its id, the model it asks for and the version it expects, the
handle of its credential, its origin, and its limits (the most bytes of input it takes, the most calls at once).
The credential is named by its handle and resolved when the host sends, sent only to the provider's origin, never
written into a log or a machine's data (ADR 0150, D5); the exchange is ADR 0150's, bounded as it bounds one. Below
the configuration is the adapter, `GenerationProvider` of `sce-rust-host-features`: one call that takes what is
sent and answers the provider's text or one refusal. An adapter per protocol (an OpenAI-compatible chat completion
with a JSON schema response format; a llama.cpp server with its schema) is the host's (order step 7), and an
application writes none: an application's client of a vendor's API is what this record exists to replace.

The reference host holds the configuration, the adapters, the checkers and the call log behind the world calls of
D5, and a deterministic `ScriptedGenerationProvider` that answers from a script and reaches no network, which every
test uses.

### D8. The document chooses what leaves, by the marks of its input schema

What leaves is the input and nothing else: the instruction is the document's text and holds none of the
deployment's data, and the input is the text of a value of the input schema the document declares. Its fields, and
their marks, are what leaves, so a document chooses them where it declares that schema, with the marks every reader
of a record already sees. The host refuses an input that is no value of its schema (`invalid_argument`), so no
field the schema leaves out can leave. A field marked secret never leaves: the build refuses an input schema with
one (order step 6), and until then the host's admission refuses it as `invalid_argument`.

### D9. What left is recorded with the call

The host keeps a record of each call: the provider, the model and its version, the input schema, the names of the
fields of the input that left, whether it was sent and the outcome. It holds no value of the input and no text of
the answer, so the record shows which fields of a deployment left it without being another place they are kept. The
record of the call in the answer (D4) is the part of it the document reads.

### D10. The document's rules hold for every answer

ADR 0169, D11 is held of this seam by a test of a statechart that drafts and submits (`sce-rust-world`): its rules
(a draft is kept only when the lift reads it; nothing is submitted but on the person's event; nothing after the
deadline) hold under every record the contract admits, as the havoc of D10 of that record answers it, and under the
reference body over the simulated world of the contract (ADR 0178, D6), every answer of every world call tried. The
machine also takes `error.execution` while it drafts, which its door puts in place of a completion whose data does not
fit the record: a body that answers what no text can be leaves the report blank, not waiting for an answer that was
refused.

### D11. The weeks of ISO 8601 in a time zone

Three algorithms and two records under `stdlib/time/`:

- `iso_week_of_days` (a day count to its `iso_week_date`: the week-numbering year, the year of the week's
  Thursday; the week, the first being the one that holds the first Thursday; the day from Monday 1);
- `iso_week_start` (a year and a week to the day count of its Monday, `precondition` past the year's last week);
- `iso_week_span_at` (an instant and a zone's transition table to its `iso_week_span`: the year, the week, and the
  instants its Monday's local midnight and the next Monday's name).

The zone is the host's transition table, as `utc_offset_at` and `utc_from_local` read it; SCE carries no zone rules
and nothing else is missing. A week across a change of the clock is 167 or 169 hours, and a midnight the clock skips
begins the week at the transition. Each is a conformance fixture of every algorithm backend, with a model in
`gen_cases.py` that `datetime.date.isocalendar` holds.

### D12. Backends

The seam and its records generate for Rust and C11, and every other backend refuses the seam by name (ADR 0170, D2);
a statechart that calls it is generated where ADR 0170 lets a statechart call a seam. The algorithms of D11 are
every algorithm backend's.

## Consequences

- A document that drafts with a model has a contract a judge reads, so its rules are proved under the havoc of the
  model and not assumed of it.
- Which fields leave is a fact of the document, recorded with every call; a deployment shows it from its log.
- The provider is configuration: a deployment moves from an external service to an in-house model by a row, and no
  document changes.
- ADR 0087's feature stays for what it served; a document that needs a provider by id, a record of what left or a
  judge's contract calls the seam (docs/SCE_CODEC_CONSUMER_MIGRATION.md).
- Until order step 6, a deployment registers a checker for each schema it names.

## Alternatives

- **Extend `sce-host-model-generate`** with a provider id and a log. Rejected: an invocation has no contract, so
  the property of D10 has nothing to replace the model by.
- **A seam per provider.** Rejected: the documents would name vendors, and moving to an in-house model would change
  them; the provider is configuration (D7).
- **The machine's lift as the only check.** Rejected: the host could not tell an answer off its schema from a good
  one, so it could neither count nor retry it, and `answered` would promise nothing about the text (D6).
- **A JSON Schema validator in the runtime.** Rejected: a second reader of a schema the build reads (D6).
- **A record as the input parameter.** A seam's parameter is no record (ADR 0170); the text of a value of a declared
  schema carries the same fields, and step 6 lets a call name the record and the build print it.

## Order of work

1. **This record and the documents** of D1, with the sections of docs/SCE_SEAMS.md, docs/SCE_ACCEPTED_SUBSET.md,
   docs/SCE_CODEC_CONSUMER_MIGRATION.md and docs/SCE_HOST_FEATURES.md.
2. **The interface is held by tests** of `sce-build`: the documents are checked, generate for Rust and C11 and are
   refused elsewhere, the Rust unit declares the world's calls and the operation, the checked caller checks the six
   clauses of D5, the outcome leads with a refusal, the answer is personal in a log, and the Kani harness, the C11
   harness and the simulated world are written from the contract.
3. **The reference host** of D7 and D9 in `sce-rust-host-features`: the configuration, the adapter trait, the
   scripted provider, the checkers by id and the call log, behind the world calls of D5, with tests that reach no
   network.
4. **The property of D10** in `sce-rust-world`.
5. **The weeks of D11**, with their fixtures and models.
6. **The build writes the schemas' checkers.** A call of the seam names its input and answer schemas by document
   (`sce:input`, `sce:answer`, as ADR 0087's invoke names its answer), the build writes their ids into the call and
   the checker of each into the host's table, generated from the schema document as the lift is, and refuses an
   input schema with a secret field (a new code, entered in the acceptance appendix with it). The registered
   checkers of step 3 are then gone.
7. **The adapters of D7** over the exchange of ADR 0150, each tested against recorded exchanges and no network.
8. **The worked example** in `tests/seam_consumer`: a statechart that drafts, a body over the reference host, a
   test for each refusal.

## Open questions

None the consumer's request leaves open. A deployment that must bound what it spends per call by tokens would add a
parameter, by an amendment of D2.
