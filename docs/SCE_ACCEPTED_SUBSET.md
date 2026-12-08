# SCE Accepted Subset

**Positive-form counterpart to `SCE_ERROR_CONTRACT.md`.** The error
contract catalogues the signals SCE emits when it *rejects* an input;
this document catalogues what SCE *accepts*. Upstream automation (LLM
drafters, IDE drafters, repair loops) should consult this doc to
determine whether a given SCXML document is in the accepted subset
before invoking `sce-codegen` — turning acceptance into a static
property instead of a trial-and-error loop.

Audience: authors and tooling producing SCXML for SCE, not runtime
consumers of generated code. Runtime semantics (W3C execution order,
event routing, datamodel behaviour) are documented in `ARCHITECTURE.md`
and the W3C SCXML recommendation; this doc is **build-time acceptance
only**.

The appendix at the bottom enumerates every `DiagnosticCode` the
toolchain can emit and partitions them by whether the author can
prevent them by writing better SCXML (*Acceptance boundary*) or not
(*Diagnostic-only*, i.e. I/O and infrastructure failures). The
enumeration is kept honest by the `acceptance_doc_covers_every_code`
test in `sce-build/src/forge/diagnostic.rs` — adding a new
`DiagnosticCode` variant without listing it here breaks the build.

---

## §1 W3C SCXML inclusions

SCE-codegen accepts the W3C SCXML 1.0 subset that all five backends
(C++, Kotlin, Rust, Go, Python) currently ship at **202/202** parity
against the W3C IRP suite. See the per-backend memoranda for the
concrete pass sets — `rust_backend_next_steps.md`,
`python_bindings_progress.md`, `go_backend_status.md`,
`kotlin_lua_engine.md` (JVM/Android), and the C++ test targets in
`tests/CMakeLists.txt`.

The accepted surface comprises:

- **Core constructs**: `<state>`, `<parallel>`, `<final>`, `<history>`
  (shallow and deep — W3C §3.10.2 requires the default `<transition>`
  child; see [state-reference
  resolution](#statechart-state-reference-resolution)), `<initial>`,
  nested compound states.
- **Transitions**: event triggers, cond guards, targets, target sets,
  `type="internal"`, eventless transitions, wildcard event
  descriptors (`*`, `event.*`).
- **Executable content**: `<onentry>`, `<onexit>`, `<if>`/`<elseif>`/
  `<else>`, `<foreach>`, `<raise>`, `<send>` (internal targets,
  `#_internal`, `#_parent`, `#_invokeid`, delayed sends),
  `<cancel>` (W3C §6.3 — MUST carry `sendid` or `sendidexpr`; the
  both-empty shape is rejected at parse time, wire
  `validation/require-either`), `<assign>` (W3C §5.4.2 — `expr` or
  children, exactly one: both is refused at parse time as
  `validation/incompatible-attributes`, neither as
  `validation/missing-attribute` naming `expr`), `<log>`, `<script>`.
- **Datamodel**: `<datamodel>` / `<data>` with expression-language
  assignment, under the two data models SCE implements — see
  [the `datamodel` attribute](#the-datamodel-attribute) for which
  values are accepted, what the Null data model withholds, and what
  declaring `ecmascript` currently obliges.
- **Invoke**: `<invoke type="scxml">` with inline `<content>` or
  external `src`, static param binding via `<param>` and `<finalize>`.
  A child named by `src`, or listed in a hybrid invoke's
  `sce:candidates`, that the build finds is read with its parent, with
  the parent's include directories: a child that is refused refuses its
  parent, with the child's own record at its own row and the parent's
  reference as a `reached-from` site (SCE_ERROR_CONTRACT §2.4), as an
  in-line child that is refused does. A child the build does not find is
  given a script engine and declares no names.
- **HTTP event processor**: `<send type="BasicHTTPEventProcessor">`
  for W3C §C.2 conformance (all five backends tested against the
  `HttpAotTest` harness).
- **Communication**: `_ioprocessors`, `_sessionid`, `_name`,
  `_event` (excluding the exclusions listed in §3).

**Identifier-bearing attributes are checked against the grammar W3C
gives them, at parse.** W3C SCXML types a state's `id` as `ID`
(§3.3.1, §3.4.1, §3.7.1 — *"A valid id as defined in [XML Schema]"*)
and describes an event name as alphanumeric tokens separated by `.`
(§3.12.1). `schemas/sce-forge.xsd` is `xs:any lax` for W3C structural
elements and cannot enforce either, so `scxml_identifier::reject_malformed`
does: one sweep of the post-expansion document from
`SCXMLParser::parse_impl`, driven by a table of every attribute W3C
types `ID`, `IDREF(S)` or event. Until 2026-09-14 nothing did, and a
document with `<state id="s0*/X">` and `<transition event="go*/Y"
target="done*/Z">` generated without a diagnostic — the ids became
code identifiers, `…_STATE_S0*/X` in C and `S0*/X = 1` in Python, so
the emitted source did not compile.

**An `sce:` attribute on a W3C element has a reader, or is refused.**
The same `lax` wildcard admits any `sce:*` attribute on a W3C element,
and XSD 1.0 cannot say which global attribute may sit on which element.
So both parsers read every `sce:` attribute through one channel
(`sce_attr`) that records the read on the parse's ledger
(`read_ledger`), and when the parse ends every `sce:` attribute on a W3C
element that nothing asked for is refused as
`validation/sce-attribute-unread`, one record per attribute at its own
row. What an element takes is therefore the parser's own reads, not a
list kept beside them. Until 2026-09-28 none of this was checked:
`sce:unresolved` on an `<onentry>`, `sce:req` on a forge root, a CBOR
codec's input `sce:type`, and 79 conformance documents' `sce:codec-id`
were all accepted and read by nobody. Two kinds of attribute are left
alone on purpose: one a reader consults and chooses not to carry
(`sce:unit`, documentation only per SCE_FORGE.md §3.3; a `<data>`'s
typed I/O declaration outside `datamodel="sce-static"`), which is
acknowledged at the site that makes the choice; and one inside a value
carried as written — `<content>`, a `<data>` or `<assign>` value — which
is the value's, for whoever reads it.

**An SCE element of a forge document has a reader, or is refused, and a
misplaced one is told where it is read.** The `<scxml>` root admits SCE
elements laxly, because one root serves every kind, so the same ledger
records which SCE names each reader asked each parent for. When the parse
ends, the first SCE element nothing took is refused at its own row. If
another element of the document was asked for that name (a `<sce:helper>`
under a procedure's root, where its `<datamodel>` reads helpers), the
refusal is `validation/misplaced-element`: `actual` is the element's tag,
`fix` is `move_element` with the element it moves under, and a
`destination` related site gives that element's row (SCE_ERROR_CONTRACT
§2.4, §3.1). Otherwise it is `validation/unexpected-child-element`, with
the names its parent was asked for as the candidates. Until 2026-11-16 a
misplaced element was offered those names as renames, which sent the author
to change a name that was right.

**An unqualified attribute on a W3C element is one the Recommendation
defines for it, or is refused.** The same `lax` wildcard admits any
attribute on a W3C element, and the parsers read the attributes they know
by name, so one the Recommendation does not define for the element was
never asked for and nothing said so. Measured 2026-10-11 on a document an
AI wrote: `<state id="main" type="parallel">` built with exit 0 and meant
an ordinary compound state, so only its first region was entered and six
of eight test cases failed (`<parallel>` is the element for concurrent
regions; `<state>` takes `id` and `initial`). `scxml_attributes` holds the
Recommendation's attribute table for each element — held to the
specification ledger by
`an_scxml_attribute_outside_the_standard_is_refused` — and both parsers
refuse the document as `validation/unknown-scxml-attribute`, one record per
attribute at its own row, naming what the element takes, the nearest
spelling, and for the `type="parallel"` and `<send expr>` mistakes the
element or child that was meant. Qualified attributes belong to their own
namespace (`sce:` has the check above), and a value carried as written —
a `<data>` or `<content>` — is its own reader's to judge. The same
silence was in this repository: a `<send expr="_event.data"/>` whose data
was never sent, and three W3C fixtures whose converter wrote a condition
as `expr` on a `<transition>`.

**A child of a W3C element is one the Recommendation's content model admits
there, or is refused.** The parsers ask each element for its children by
name, and the same `lax` wrapper takes any child, so one written where no
reader asks was dropped with everything inside it. Reported 2026-12-03: a
`<transition>` written as a child of `<scxml>` built with exit 0 from
`generate`, the `<assign>` it held never ran, and the surface listed no
input for its event. `scxml_content_model` holds each element's "Children"
section: which children it takes, how many of each (one `<datamodel>` in the
root or a state, one `<donedata>` in a `<final>`, exactly one `<transition>` in
an `<initial>` or `<history>`), the two it takes one of (the `<content>` and
`<param>` of a `<send>` or a `<donedata>`), the order an `<if>` keeps
(`<else>` after every `<elseif>`), and the children a statechart's root holds
at least one of (`<state>`, `<parallel>` or `<final>`). The table is one file,
`sce/src/parsing/scxml_content_model.json`, which `sce-build` and the
Interpreter's parser both compile in, so the two engines refuse the same
documents; it is held to the specification ledger by
`an_scxml_child_outside_its_content_model_is_refused`. Every parser runs it
before any reader asks for a child: the statechart parser and the
Interpreter's, and the forge parser, whose root declares no state and so is
not asked for one. A child written where it is not admitted is refused
as `validation/unexpected-child-element`, one record per child at its tag:
`actual` is the tag as written, `message` names the parent, what it takes
and the elements that do take the child, and `fix` is `replace_one_of` with
the nearest spellings only where the name is no SCXML element at all
(`<trnsition>`), since a known element in the wrong place is moved, not
renamed. Only the SCXML namespace is judged: an element of another namespace
is admitted wherever the schema's `##other` wildcard stands, and SCE's are
judged by the read ledger above and by the reader of executable content. SCE's
native blocks, `<cpp>` and `<kt>` in a `<script>`, are admitted, one per
`<script>`, which is all its reader takes. The children of `<data>`,
`<assign>` and `<content>` are a value and are not judged. A child that is
missing is refused at the tag of the element that lacks it, with nothing
`actual` and no `fix`, since what to write is the author's:
`validation/missing-element` for the one `<transition>` of an `<initial>` or
`<history>`, and `validation/empty-collection` for a statechart's root that
holds no state. The `<foreach>` the Recommendation's prose asks to hold
executable content is not held to it: its schema says zero or more, and the
W3C conformance documents write it empty. Measured 2026-12-03 over the
committed documents (`git ls-files '*.scxml'`): none breaks its content model
but the cross-producer fixtures written to be refused.

This was never the comment-encoding problem §2.10 describes, and the
repair is not an encoder. The comments are already safe: the
generator encodes every value a template writes into one, ids and
free-text fields alike. What the grammar is owed for is the CODE an id
becomes — an identifier, and the string literals §2.10 registers as
open — and an id that satisfies the W3C grammar cannot carry `*/`, a
line terminator or a trailing `\` there either.

Two grammars, because W3C gives two, and they differ at the first
character: an XML Name may not begin with a digit and an event token
may. Both readings were measured rather than recalled, and each
refutes the other's over-reach — taking §3.12.1's "alphanumeric"
literally rejects W3C's own conformance documents 364 and 576, whose
event is `In-s11p112`, while reading it as an XML Name rejects
§3.12.1's own calculator example, `<transition event="DIGIT.0">`. The
wire codes are `validation/malformed-identifier` and
`validation/event-name-grammar`, split so a consumer branching on the
code opens the clause its document actually broke.

⚠ **Where SCE is narrower than W3C, and why.** Both grammars are
ASCII, and the event grammar refuses `:`. W3C is wider on both counts
— an XML Name admits most of Unicode's letters, and §3.12.1 shows
`<transition event="ccxml:connection.alerting"/>` under the words
*"This markup is legal"*. SCE narrows because these values do not stay
in the document: an id and an event name each become a code identifier
in C, C++, Kotlin, Rust, Go and Python. A value the sweep admits is one
all six can carry. Measured 2026-09-14 over the 735 SCXML documents
this repository commits — `git ls-files '*.scxml'`, the enumeration the
corpus test uses — the narrowing costs nothing here: no document uses a
Unicode or `:`-bearing identifier. But it is a boundary SCE draws and
not one W3C drew, which is why it is written here rather than left for
a rejected author to find. The names SCE's own elements carry, and a
forge document's `<data id>`, are held to a narrower grammar still —
§2.14.

⚠ The enumeration is named because the number alone rotted once. This
paragraph read "794 documents" until 2026-09-14, a count taken by
walking the filesystem past a hand-written skip list — which counted
generated build output as source, and which the corpus test dropped for
exactly that reason. A bare total invites the reader to re-take it with
whatever walk comes to hand, and the two walks do not agree — a `find`
over this tree answers a different number on every machine, because it
counts whatever the last build wrote.

The **AOT code generator** is the default path; the Interpreter exists
as a fallback for documents that cannot be statically generated. At
HEAD, `tests/CMakeLists.txt` lists every W3C IRP test in
`W3C_AOT_TESTS` and `W3C_INTERPRETER_ONLY_TESTS` is empty — i.e. the
full IRP suite generates statically on every supported backend. The
categories in §3 describe the *kinds* of constructs that would route a
document to the interpreter fallback if it contained them, independent
of whether the IRP suite happens to exercise those categories today.

The acceptance boundary for each specific rejection is linked from the
appendix. Codes are grouped by pipeline stage, matching the Stage
taxonomy in `SCE_ERROR_CONTRACT.md` §4.

### The `datamodel` attribute

W3C SCXML §3.2 gives `datamodel` the valid values `"null"`,
`"ecmascript"`, `"xpath"` "or other platform-defined values", and leaves
its default platform-specific. §B adds the obligation: a conformant
processor MUST support the null data model and MAY support the others.

SCE accepts three values and rejects the rest at parse:

| Value | Status |
|---|---|
| `null` | Accepted — §B.1 enforced (see below) |
| `ecmascript` | Accepted — evaluated by the injected script engine |
| `sce-static` | Accepted — SCE's platform-defined, statically typed data model (§2.15) |
| `xpath` | Rejected, `scxml/unsupported-datamodel` — a spec-defined data model SCE has not implemented |
| anything else | Rejected, `scxml/unsupported-datamodel` — §3.2 permits platform-defined values and SCE defines no other |
| absent | `ecmascript` |

The default is a choice, not an inference. §3.2 leaves it to the
platform, and SCE picks `ecmascript` because a document that omits the
attribute and then writes `cond="x > 1"` is asking for a value
expression language that the Null data model does not have. The choice
is made in one place (`sce_build::model::Datamodel`'s `Default`) so the
engines cannot answer it differently.

**Null data model.** §B.1 is not "a data model with nothing in it" — it
withholds four languages separately, and SCE reports each under its own
sub-section as `scxml/null-datamodel-forbids-construct`:

| Rule | Withheld |
|---|---|
| §B.1.1 | The underlying data model — `<datamodel>`, `<data>`, `<assign>`, `<foreach>` |
| §B.1.2 | Boolean expressions other than `In(id)` |
| §B.1.3 | Location expressions — `location=`, `idlocation=` |
| §B.1.4 | Value expressions — `expr=`, `srcexpr=`, `targetexpr=`, `delayexpr=`, `eventexpr=`, `typeexpr=` |
| §B.1.5 | Scripting |

Three deliberate narrowings, all extensions rather than readings:

- **Literal `<donedata>` / `<content>` / `<param>` are admitted.** §B.1.7
  withholds the §5 elements wholesale. SCE refuses only those that need
  the data model itself (the §B.1.1 row above) and admits the other three
  when they carry literals, because §B.1 withholds four *languages* and a
  literal payload names an expression in none of them. An `expr` on any
  of them is still refused — by the §B.1.3/§B.1.4 rows, under the
  sub-section that actually withholds the language. Inline `<content>`
  text, of a `<send>` and of a `<donedata>` alike, takes the one reading
  inline content has under every data model, with no expression to read
  in it: the XML as written, or the space-normalized string. It is
  finished at build time and costs no script engine, and the Interpreter
  reads it the same way.
- **Native `<script><cpp>…</cpp></script>` / `<kt>` is admitted.** It is
  SCE's native host action (§2.11), lowered straight into the generated
  language with no script engine involved, so §B.1.5 withholds nothing it
  uses. A `<script>` carrying data model script text — or mixing text
  with native blocks — is still refused.
- **Native `cond="cpp:…"` / `cond="kt:…"` is admitted**, on `<transition>`
  and on `<if>` / `<elseif>` alike. The same door as the `<script>` form
  above, for the same reason: the prefix is stripped and the body lowered
  into the generated language, so §B.1.2 withholds nothing it uses. Until
  2026-09-16 only the `<script>` half was admitted, and a consumer pairing
  `cpp:` guards with `datamodel="null"` was refused beside documents whose
  `<script><cpp>` passed — the asymmetry, not the rule, was the defect.
  ⚠ The same day, admitting it revealed a second asymmetry one layer down:
  the `<if>` templates had no native arm and folded such a guard to
  `if (false)`. See §3 for that half. The prefix must be the literal start
  of the condition, matching the sites that lower it; a leading space would
  be an admission the backend cannot honour. ADR 0003 records the decision
  and pairs it with `docs/SCE_SCRIPT_ENGINE_CENSUS.md`, which counts
  native-prefix use so an escape hatch cannot quietly become the path.

A nested `<scxml>` inside `<content>` declares its own data model and is
judged as the document it is, not by its parent's declaration. `sce:`
extension elements are governed by §2 below, not by Appendix B.

**What `ecmascript` currently means.** §B.2 obliges an implementation
that accepts this value to support the third edition of ECMAScript. The
answer depends on the backend, and this paragraph used to say otherwise
("SCE does not ship an ECMAScript engine: an expression is **parsed** at
generation time and emitted as Lua"). Measured 2026-08-27 —
`docs/SCE_LUA_TRANSLATION_SEAM.md` carries the per-backend table:

- **Rust, Go, Python, C11** receive Lua. The expression is **parsed** at
  generation time and lowered by `sce-build/src/ecmascript/`, and the
  injected engine evaluates that. It is a translation, not an ECMAScript
  implementation — but the boundary of what it translates is declared
  below, which is what this paragraph used to record as open.
- **C++** receives the author's ECMAScript source and hands it to the
  injected engine unchanged, because its generated code takes that engine
  by injection and cannot know at generation time which one arrives. It
  ships and defaults to a real ECMAScript engine — QuickJS
  (`SCE_SCRIPT_ENGINE=quickjs`) — so on its default configuration a
  document IS evaluated as ECMAScript, and the ECMA-262 case table
  (`tests/ecmascript/ecma262_semantics.json`) is answered in full.
- **Kotlin** was on that side until 2026-08-30 and is on the first one
  now: its templates render through the pair filter, so a run's
  `--script-engine` selects which language the artifact carries, and the
  DEFAULT is lowered Lua. A Kotlin host that configures nothing is
  therefore handed lowered Lua and the Lua engine that evaluates it —
  `W3CTestBase.DEFAULT_ENGINE` and the Spring starter's
  `scxmlScriptEngine` bean both name it, which is what makes the default
  artifact and the default host one configuration rather than two.
  Generating with `--script-engine ecmascript` puts it back on the C++
  side, and Rhino or QuickJS then evaluate the author's own text.

  Selecting Lua on C++, or ECMAScript-carrying input on the Kotlin Lua
  engine, reaches `sce-build`'s ECMAScript frontend, which PARSES the
  author's text and lowers it at run time — the same frontend the
  build-time lowering uses, linked into the engine. Its
  disagreements with ECMA-262, if any, are enumerated in
  `tests/ecmascript/lua_engine_divergences.json` and
  `tests/ecmascript/kotlin_lua_divergences.json`; both lists are EMPTY as
  of 2026-08-30. Each entry names the PATH it is about (`diverges_on`):
  the run-time route, or the build-time lowering a run reaches by asking
  for `--script-engine lua`. Two routes into one engine fail differently,
  and a list that did not separate them could only ever shrink when the
  route it named was repaired.

  ⚠ Both lists reached empty through the frontend rather than through a
  repair of what came before it — a per-backend `EcmaScriptToLuaTransformer`
  that rewrote the same text WITHOUT parsing it, and so could not say
  where an operand ended. C++ has deleted its copy; Kotlin's is still
  compiled in as the fallback for text the frontend refuses, so an
  expression outside the case table is still guessed at there rather than
  refused.

The manifest reports which of the two a given run produced, in
`script_engine_language` (`SCE_ERROR_CONTRACT.md` §10.1).

The frontend is `sce-build/src/ecmascript/`: a recursive-descent reader
of the ECMAScript expression grammar (and, for `<script>` bodies and
function literals, the statement grammar), sharing its lexer with the
Forge dialect so the two cannot disagree about what a literal or an
identifier is.

*Accepted*: the operators and literals of ECMA-262 expressions —
including `==`/`!=`, which the Forge dialect forbids — plus array and
object literals, `typeof`, `instanceof Array`, `new`, function
expressions, `++`/`--`, assignment and compound assignment; and as
statements, `var`, `if`, `while`, `for`, `for…in`, `return`, `break`,
`continue`, function declarations and blocks.

*Refused, by name*: a reserved word used as a value; `instanceof`
against anything but `Array`; a `Math` member outside the mapped set;
arrow functions, template literals, `??`, `?.` and spread (refused at
the lexer, as in the Forge dialect); `switch`, `do…while`, `try`/
`throw`, `with` and labelled statements; a parameter or local named
after a Lua keyword.

**A refusal is not a build failure.** §5.9.1 requires that a `cond`
which cannot be evaluated raise `error.execution` and read as false, and
§5.4 says the same of `<assign expr>`; W3C tests 309 and 344 write
`cond="return"` for exactly that. Refusing at generation time would make
those documents ungeneratable rather than conformant, so a refused
expression is emitted as Lua that raises when evaluated, carrying the
parser's message.

**A refusal is reported.** Not being a build failure is not a reason to
be silent, and it was: the verdict was reached at generation time and
survived only as a string literal inside the generated source, so
`check` answered `status: "ok"` and `generate` exited `0` listing
artifacts for a document that cannot run. Every refusal is now emitted
as an `expression/*` diagnostic on stderr — the stage
`SCE_ERROR_CONTRACT.md` §4 already defines for "ECMAScript unsupported
constructs" — anchored on the element that wrote the expression and
naming which of that element's expressions was refused. The run still
succeeds: records on stderr with exit `0` and a manifest on stdout is
how a reported refusal differs from a fatal one, which no consumer needs
a new field to read (§1, §10.2).

`--lint` promotes it to fatal. That flag already separates the two kinds
of author — the design-time statechart lints are off by default because
the W3C corpus declares unreachable states on purpose — and a refused
expression is the same shape of claim: conformance obliges SCE to
generate one, and nothing obliges an author to write one.
`sce-build/src/ecmascript_acceptance.rs` is the walker;
`sce-build/tests/ecmascript_acceptance_parity.rs` binds it to the
filters by comparing, over every document this repository tracks, the
refusals it reports against the raises the generated artifacts carry.

**A native `cond` is not an ECMAScript expression, and only one backend
lowers it.** `cpp:` and `kt:` name the language the guard is written in;
the C++ and Kotlin templates strip the prefix and emit the body, and no
other backend has that branch. Generating such a document for another
backend is refused with `generate/unsupported-feature` on the backend
axis. Before that refusal existed, Rust, Go and C11 emitted the guard
verbatim — `if cpp:hardware.hasPower()`, which no compiler accepts — and
Python lowered it through this frontend, producing a guard that raises
on every evaluation and a transition that can never be taken. All four
reported success.

**A native `cond` is admitted on `<if>` and `<elseif>`, not only on
`<transition>`.** The two are the same guard written in two places and
lower identically. ⚠ Until 2026-09-16 they did not: the admission landed
on the transition door alone, and an `<if cond="cpp:…">` fell past every
arm to the constant fold, which emits `if (false)`. The branch body
became dead code and an `<else>` beside it ran unconditionally — a wrong
output rather than a missing one, with no diagnostic and exit 0. The
decision now lives in one place (`parser::resolve_cond`) that all three
sites call, because a second site is what let the two answers differ.
`generate/unsupported-feature` also refuses a `cond` that reaches no
lowering arm at all, so the next kind of guard a template has no branch
for stops the build instead of folding to `false`.

**Operators Lua does not share** — `+` (concatenation or addition
depending on the operands), `==` (coercing), `%` (truncating), the
bitwise family (over ToInt32), and computed indexing (zero-based over a
one-based store) — are emitted as calls into
`sce/include/scripting/ecma_semantics.lua`, one definition that every
backend's engine loads. `sce-build/tests/ecmascript_semantics.rs` pins
each against the ECMA-262 clause it comes from, by evaluating the
emitted Lua in the production engine rather than in a test-local one.

**XML is a DOM structure, and DOM Level 1 Core is the vocabulary.**
§B.2.1 obliges the Processor to *"create the corresponding DOM
structure"* for a `<data>` element's XML content or `src`, and §B.2.8.1
says the same for an XML `_event.data`. Those two are the only places
the Recommendation asks for a DOM — an `<assign>`'s children are
§5.4.2's "in-line specification of a legal data value" and §B.2.7 names
only `expr`, so the string reading they get is not a gap.

What a handle answers:

| | Members |
|---|---|
| Node | `nodeType` (1 element, 3 text, 4 CDATA section, 9 document), `nodeName`, `nodeValue`, `parentNode`, `childNodes`, `firstChild`, `lastChild`, `nextSibling`, `previousSibling`, `hasChildNodes()`, `textContent` (DOM Level 3) |
| Element | `tagName`, `getAttribute()`, `hasAttribute()` (DOM Level 2), `getElementsByTagName()`, and SCE's own `getTagName()` |
| CharacterData | `data` |
| Document | `documentElement`, plus the Element vocabulary for its document element |
| NodeList | the host language's array: `length` and `[i]` |

The variable holds the *document*, which reports `nodeType` 9 and
answers the Element vocabulary for its document element — the delegation
`getAttribute()` and `getTagName()` performed before this surface
existed, widened rather than narrowed. `getTagName()` is SCE's own name
for the `tagName` property and stays because committed trees call it.

Three narrowings, all of them the reference backend's:

- **A whitespace-only text run is not a node**, and neither is a comment
  or a processing instruction — pugixml's `parse_default`, which the C++
  backend parses with, omits `parse_ws_pcdata`, `parse_comments` and
  `parse_pi`. Whitespace that is *not* the whole run is kept: `<p>a <b/>
  c</p>` has three children and a `textContent` of `"a  c"`.
- **The surface is read-only.** `setAttribute`, `appendChild`,
  `createElement`, the namespace-aware getters and the rest of DOM's
  mutation and factory vocabulary are refused by name
  (`expression/unsupported-builtin`, §3.5's rule applied to a second
  specification): a DOM built from `<data>` content or an arriving
  `_event.data` is the document that was parsed, and §B.2.4's location
  expressions are how this datamodel changes values.
- **`item(i)` is refused too**, because a NodeList is the host
  language's own array in every backend — `[i]` reads it and `length`
  measures it, and there is no receiver for a method to bind.

Seven bindings implement this — two C++ engines, three Kotlin engines,
Rust, Go, Python and C11 — and they are measured against one table,
`tests/ecmascript/dom_read_surface.json`, which carries every case twice:
the author's ECMAScript and the Lua the frontend lowers it to.
`sce-build/tests/dom_read_surface_table.rs` asserts the second IS the
frontend's own lowering of the first, so a reader cannot be asked a
spelling the emitter does not produce. Before that table, all seven
carried `getElementsByTagName`, `getAttribute` and `getTagName` and
nothing else, which is exactly the vocabulary the W3C IRP suite reads:
`d.tagName` answered nil on every backend with 204/204 fixtures green.

---

## §2 SCE extensions grammar

SCE adds a small set of extension elements and attributes for
functionality beyond plain SCXML. All SCE extensions live under the
namespace URI `https://sce.example/ns/1` (constant `SCE_NAMESPACE` in
`sce-build`). Unqualified or wrongly-namespaced attributes are rejected
as schema violations (`xml/schema-validation`).

That rejection is the AOT pipeline's, and it is worth saying which
engine makes it, because the two do not accept the same documents.
`sce-build` validates against `sce-forge.xsd` before codegen, so a
wrongly-namespaced attribute stops there. The C++ Interpreter has no
XSD stage — it parses with pugixml, which has no schema-validation
surface, and `sce/` links libxml2 nowhere — so the same document is
parsed rather than refused, and what stands in the schema's place is
the structural checking in `sce/src/parsing/` (for the root namespace,
`SCXMLParser::parseInternal` answering `ParseWrongRootElement`).

This is a decided asymmetry, not a gap: giving the Interpreter a stage
would mean a second XML library in one binary, replacing pugixml across
its parser, or hand-writing a validator for `schemas/sce-forge.xsd`.
The axis is whether schema validation is AVAILABLE rather than which
language a backend is written in — `validate_or_skip` guarantees only
that validation runs when a schema is, returning
`NotValidated(SchemaNotFound|FeatureDisabled)` otherwise, so what the
producer side really holds is that it says when it did not validate.
`SCE_WIRE_CONTRACTS.md` and the comment on
`ParsingCommon::isScxmlNamespace` carry the same distinction.

### §2.1 Forge kinds — `sce:kind`

The `sce:kind` attribute on the root `<scxml>` element selects the
forge kind the document compiles to. The closed value set is the
thirty-three variants of `ForgeKind`, written in the `sce:kind` attribute
as the kebab-case tokens below (source of truth:
`sce-build/src/forge/model.rs` `ForgeKind::from_attr`; see
`forge_kinds_catalog.md` for the stateful/stateless/inline-eligible
matrix):

```
statechart   procedure   transform   lookup       condition
codec        validator   filter      interpolation
timer        observer    algorithm   link         worker
buffer-pool  bounded-collection      enum         event-schema
queue        feature-model            broadcast-log
text-template                         union
test-template          test-port-type test-component
test-configuration     test-case      test-suite
properties             exploration  view
inductive
```

`inductive` (docs/adr/0164, D1) is a recursive group of types: one `<sce:record name>` per
record member, holding a `<datamodel>` of fields written as an event schema's are
(`sce:direction="in"`), and one `<sce:union name>` per union member, holding a
`<datamodel>` of one tag written as a union document's is, a case's `record` an
imported event schema or a record member of the document. Inside the document a member
is named `record:<name>` or `union:<name>`, with no import and no bracket
(`validation/attribute-rule-violated` on a bracket there). Every member lies on a cycle
of the document (`inductive/member-not-recursive`), has a finite value, the least fixed
point of the equations its members state (`inductive/uninhabited`, naming the field that
cannot be filled), and has a name no other member and no import's alias has
(`inductive/member-name-taken`); a later revision adds no field that holds a member of
its own document (`validation/attribute-rule-violated` on `sce:since`); and a union
member's cases are judged against its tag's enum as a union document's are. Another
document imports one member, `<sce:import kind="inductive" src member as>`, `member`
required on that import and refused on every other, and states its node bound where it
uses it, `record:<alias>[N]` or `union:<alias>[N]`, with a depth bound after a comma
where it states one, `union:<alias>[N, depth D]`, each bound a number or `name=N` moved
by `--limit`. A use with no bracket, a depth bound past the node bound and a bracket on a
record or a union that is no member are `validation/attribute-rule-violated`; a node bound
below its member's least value, or a depth bound below its least depth, as written or
after a build moved it, is `inductive/bound-below-least-value`; a `member` that names no
member of the document is `validation/invalid-attribute`. A `sce-static` variable of a
member is built whole from its `<sce:set>`s, as a record variable is. No backend lowers a
value of a member yet: generating an inductive document, and every position that holds
such a value, is refused by name (`generate/unsupported-feature`); so are an
algorithm's `<sce:function>`, `<sce:measure>` and an `<sce:assign outcome>`, whose
recursion D8 decides. `sce-codegen model` refuses each variable of a member by name.

`properties` and `exploration` are the documents of a formal judgement of one machine
(docs/adr/0115, D15), declarations that emit nothing on any backend and are read by
`sce-codegen formal properties`. A `properties` document holds one `<sce:machine src>`,
the statechart it is of; any number of `<sce:observer id src>`, each a statechart that
takes every observation of the machine as its event, `id` an identifier a condition
reads it by; at most one `<sce:assume>`; and one `<sce:guarantee>` of at least one
property. Each block holds properties in five forms, each named by the `sce:req` token
it states in `req`, unique in the document: `<sce:always cond>`, `<sce:step cond>`,
`<sce:recurs cond unless>`, `<sce:leads-to from to>` and `<sce:possible cond>`.
`<sce:assume>` may also hold one `<sce:arrival when="settled"/>`, a form of its own
written nowhere else: the host gives the machine its next event from outside only when
it is settled (running, its macrostep ended and its external queue empty), and the
machine is held to settling again. An `exploration` document holds one `<sce:machine
src features>`, `features` a space-separated list of feature names (ADR 0057 §2), each
once, written exactly where the machine carries feature conditions: the variant judged,
the features the machine is built with, empty for the variant with no feature on;
`host-processors`, where it is written, a space-separated list of the types of the Event
I/O Processors the build's host is declared to serve (docs/adr/0214, D2), each once and
none under the reserved prefix `sce:`, as `generate --host-processor` names each; and at
most one `<sce:outside most>` of one `<sce:event name>` per event that may
come from outside, a name of non-empty dot-separated tokens, unique in the document,
with `most`, where it is written, above 0 exactly when an event is named; an exploration
of properties that assume `<sce:arrival when="settled"/>` leaves `most` out, and every
other that names an event writes it, which the judge holds. A missing attribute or
element, an empty value other than of `features`, a name or `req` written twice, a
second `<sce:machine>`,
`<sce:assume>`, `<sce:guarantee>`, `<sce:outside>` or `<sce:arrival>`, a `when` other
than `settled`, a `most` that is no count, a feature written twice or outside the
grammar of a feature name, a host processor written twice or under `sce:`, and
`features` or `host-processors` on the `<sce:machine>` of a `properties`
document are refused by the parser with the `validation/*` codes those shapes take
everywhere. The judge reads the machine as the variant its exploration names, through
the projection `generate --features` reads, which holds the selection to the machine's
feature model; an exploration that names no variant of a machine with feature
conditions is `formal/declaration`, naming the features the conditions name. What a
condition may read, and which forms have a translation into the machine's model, are
the judge's (`sce-codegen formal properties`).

Either document may be of a deployment of machines in place of one machine
(docs/adr/0214, D7 and D8): one `<sce:deployment src>`, the deployment's YAML, stands
where `<sce:machine>` would, and a document that writes both, or a second
`<sce:deployment>`, is refused by the parser. An `exploration` of a deployment holds
one `<sce:member machine exploration>` for each machine of the product, at least one,
`machine` its name in the deployment, written once, and `exploration` the exploration
that machine is judged alone with; at most one `<sce:wire most>`, the most events a
wire of the product holds at once, a count above 0; at most one `<sce:journal most>`,
the most entries a journal a member follows holds, a count above 0 (D5); and no
`<sce:outside>`, `<sce:deployed>` or `<sce:sampled>`, which each member's own
exploration writes. A `<sce:member>`, a `<sce:wire>` or a `<sce:journal>` in an
exploration of one machine is refused. The
judge holds the rest, each `formal/declaration`: that the two documents are of the
same deployment, that the deployment declares each member, that a member's exploration
is of that machine's document, that a member which sends another has a binding for it
and the exploration a `<sce:wire>`, that the exploration has a `<sce:journal>` where a
member follows the journal of another (`follows:` of the deployment), and that a
member another sends, or whose journal it follows says a fact, bounds its arrivals
(`most`). Of the properties of a deployment the judge has a translation for
each form of `<sce:guarantee>` (`<sce:always>`, `<sce:step>`, `<sce:recurs>`,
`<sce:leads-to>`, `<sce:possible>`), whose conditions read each machine by its name
in the deployment (`first.In('s')`, `first.x`, `first.sent('#to', 'event')`); in an
`<sce:step>`, `previous(e)` reads each machine `e` reads at the observation before
that machine's own last. An `<sce:recurs>` and an `<sce:leads-to>` are judged with
what each binding promises its wire and no more (docs/adr/0214, D6), which the
report names: a wire whose binding declares no `receipt: durable` may hold or drop
an event for ever. An `<sce:assume>`, an `<sce:observer>`, an `<sce:refines>`,
`_event` in a condition, a `previous()` outside an `<sce:step>` or inside another, a
binding of `delivery: causal` and a member that follows the journal of another from a
pool keyed by a field of an entry's data (`sessions.key_from: data.<field>`) are
refused by name (`formal/no-translation`).

The properties of a deployment may also hold the argument by which they follow from
each machine's own (docs/adr/0214, D9): any number of `<sce:contract machine
properties>`, each machine named once, `properties` that machine's own properties
document; and any number of `<sce:discharge assume of by from>`, the assumption
`assume` of the machine `of` discharged by the guarantee `by` of the machine `from`,
where `of` and `from` are two machines a contract names and one machine discharges an
assumption once. An `exploration` of a deployment may write one `<sce:composed/>`
where `<sce:wire most>` and `<sce:journal most>` would stand, and not beside either.
A contract or a discharge in the properties of one machine, and a `<sce:composed/>` in
an exploration of one, are refused by the parser. The judge then judges each member alone by its contract and
composes the verdicts; it holds the rest: that a contract is of a member and of that
member's document, that a discharge names an assumption and a guarantee the two
contracts state, that an event a member sends, or a fact it says into a journal
another follows, is one the receiver's exploration gives (`formal/declaration`), and
that a guarantee of the deployment reads one machine and is no `<sce:possible>`, an
assumption discharged is an `<sce:always>`, and a guarantee that discharges one is an
`<sce:always>` over `sent('<destination>', '<event>')` alone (`formal/no-translation`).

`view` is a read model (docs/adr/0151, D1). Amended by: ADR 0151 (D1, D2, D3, D5, D6,
D8 and D12, step 2 of its order of work): a view document holds at most one
`<sce:viewer of>`, `person` or `instance`; one `<sce:table name>` per input table, of a
`type` that is a `map<K, V>[B]` or a `set<K>[B]`, or of another `view` it imports,
each saying who may read a row by one `<sce:visible relations relation object at>`
(`at`, where written, the row's unsigned field that holds the position of the relations'
stream its writer read) or `public="true"`; and then one `<sce:query>` and one
`<sce:result type key bound>`, or one `<sce:relation name object>` per relation of a
document of relations. A query is one
`<sce:from table as>`, then `<sce:join table as on kind>` (`inner`, or `left`, whose
right side is of an optional type) and `<sce:where cond>` in the order they apply, then
one `<sce:group by>` of `<sce:field>`, `<sce:count>`, `<sce:sum>`, `<sce:min>`,
`<sce:max>` and `<sce:nest name row order bound>` columns, or one `<sce:select>` of
`<sce:field name expr>`, then at most one `<sce:order by>`, its keys each followed by
`asc` or `desc` or neither and, on a key that may be absent, by `absent first` or
`absent last`. A nest's column is a record that declares exactly `rows`, a list of the
nest's row record at its bound, and `total`, an unsigned integer. A relation's rewrite is
united from `<sce:direct subjects>`, `<sce:computed relation>`,
`<sce:through relation then>` and `<sce:all>` terms, less what
one `<sce:but-not>` derives; `subjects` names the sets of principals
(`object#relation`) a tuple's subject is expanded through. The document of relations
reads one `set<record:Tuple>[B]` whose record declares `object_type`, `object_id`,
`relation`, `subject_type`, `subject_id` and `subject_relation`, a text empty for a
principal. The parser
refuses a shape the document breaks alone with the `validation/*` codes those shapes take
everywhere. The build then reads the document, and every view it imports, into one
plan (`sce-build/src/forge/view`): each table read first by the filter of its viewer's
relation; for a view with a viewer, lifted over every viewer, each join of two relations
that carry the viewer on equal viewers and each group, order, nest and the result keyed
by the viewer first; the key of each operator's rows inferred by functional dependency;
every order by the one total comparison each type has (a floating number by IEEE
754-2019 totalOrder, a text by its code points, an absent value first under `asc`)
and completed by the result's key; a floating sum kept in a long accumulator and rounded
once; every count of rows a term of the named bounds. It
refuses a result whose key it does not infer (`view/result-key-not-unique`), a result or
a nest whose bound may be reached and which states no order (`view/bound-without-order`),
a view that reads itself (`view/cycle`), a relation that depends on its own exclusion
(`view/relation-cycle-through-exclusion`), a table of a type that says nobody may read it
(`view/table-without-visibility`), a view that reads what its viewer may not
(`view/viewer-mismatch`), an expression it does not prove total, by the rule of
docs/adr/0133 (`view/expression-may-fail`), and a count, an integer sum or a nest's
`total` its field's type may not hold (`view/aggregate-may-overflow`). Rust is the lane
(D11): it prints a view with no viewer as the circuit that maintains it, over the
operators of `sce_forge_runtime::view_maintenance` (the runtime's `view-maintenance`
feature, which turns on `alloc`), and refuses a view with a viewer by name
(`generate/unsupported-feature`) until a person may be one; every other backend and the
Interpreter refuse a valid view by name (`view/backend-unsupported`).

A view may declare the values a read supplies (docs/adr/0194; amended by its D1 to D5,
D9 and D11, steps 2 and 3 of its order of work): after its imports and its viewer and
before its tables, any number of `<sce:param name type>`, each named once and used as
`$name` in a `<sce:where>`, where a top-level conjunct (a conjunct of `&&`) names it as a
lookup `col === $p` or as a seek bound `col OP $p` (`<`, `<=`, `>`, `>=`, either side)
of a column of a relation in scope of the parameter's type; a seek bound's column is the
result's seek column, the first column the order names that no lookup fixes, carried
unchanged by the projection. A view with parameters declares, after its result, one
`<sce:page type after>`: `after` a record that declares exactly the seek key, the columns
the order names and then the result key's columns it does not, each of its type in the
result, and `type` a record of exactly `rows`, a list of the result's record at its bound,
`total`, an unsigned integer that holds the result's rows, and `next`, an optional
`after` record; the order then names only columns of the result. The build takes each
conjunct that names a parameter out of its where, carries a lookup's column through
every operator after it as the column `_param_<name>` (a group holding it in its `by`),
begins the order and the result's key with those columns after the viewer, and ends the
plan of a view read by pages at its order, uncut. It refuses a parameter no expression
names (`view/parameter-unused`); a parameter that stands in no top-level conjunct, in
two, in a bound of another column than the seek column, or in a document of relations
(`view/parameter-not-keyed`); a parameter of another type than its column
(`view/parameter-type-mismatch`); parameters with no page, and a page or an `after`
record of another shape (`view/page-mismatch`); a page of a view that states no order
(`view/bound-without-order`); and a view that reads a view with parameters as a table
(`view/parameterized-view-read`). A page is the rows of the binding whose seek key is
after `after`, the first `min(limit, bound)` of them, `total` the count of the binding's
rows and `next` the seek key of the last row read where a row follows it: the reference
evaluator answers it, and `sce-codegen view eval --param NAME=JSON --after JSON
--page-limit N` prints it. Rust refuses a view read by pages by name
(`generate/unsupported-feature`) until its arrangement is printed (ADR 0194, D5).

A `sce-static` statechart holds a view's value in a variable (docs/adr/0151, D9):
`<data id sce:view="Alias">` names the view the document imports under `Alias`, and one
`<sce:bind table expr>` per table the view declares names the map or set variable of
that table's type it reads. The variable is of the record `<Alias>Value`, `rows` a list
of the view's result record at its bound and `total` an unsigned integer, which every
expression reads as any record; the result's record must be imported by the statechart.
A binding that leaves a table unbound, binds one twice, names a table no view declares,
states `follows`, names a variable of another type, or names an alias that is no view or
under which nothing is imported, is `view/binding-mismatch`. The variable takes no
`expr`, `src`, `sce:type`, `sce:from` or in-line content and is no input
(`scxml/static-datamodel-rule`), and a statement that writes it or a place in it is
`view/assigned`. Rust keeps the value by the view's circuit, fed by each put and remove
of a bound variable and built again after any other write of one, where the machine is
built, after its parameters and after a restore; every other backend and the
Interpreter refuse the variable by name (`view/backend-unsupported`).

The six `test-` kinds are the test profile (docs/adr/0091; their forms are
`docs/SCE_TEST_PROFILE.md` §11). Five are declarations read by the forge parser:
`test-port-type` (`<sce:message type direction>` per message, `direction` one of `in`,
`out`, `inout`), `test-template` (a root `sce:type`, value parameters as
`<data sce:direction="in">` with no `expr`, and exactly one matcher of the §11.4
table), `test-configuration` (`<sce:mtc>`, `<sce:ptc>`, `<sce:system-port>`,
`<sce:map>`, `<sce:connect>` of two `<sce:endpoint>`), `test-case` (a root
`sce:configuration`) and `test-suite` (`<sce:module-parameter id type value>` and
`<sce:execute test-case guard requires>`). `test-component` is a `sce-static`
statechart, read by the statechart parser, that takes the profile's `<sce:test-port>`,
`<sce:test-timer>`, `<sce:setverdict>`, `<sce:start-timer>` and `<sce:stop-timer>`,
`sce:receive`, `sce:timeout`, `sce:test-template`, `sce:template-args` and
`sce:module-parameter`; in any other statechart those attributes are refused as unread
(`validation/sce-attribute-unread`). Each document is held to what it states alone: a
data model other than `sce-static` is `test-profile/datamodel`; a matcher its
position's type does not admit, and `any-value-or-none` as an element of a
`list-match`, are `test-profile/matcher-type`; a literal outside its type is
`test-profile/literal`; a `param` or `args` entry that is no formal parameter is
`test-profile/template-parameter`; a template whose type holds a float is
`test-profile/template-float`; a guard that is not a delay in whole microseconds is
`test-profile/duration`; a port of the test system interface mapped by no `<sce:map>`
or by two, and a component port joined twice, are `test-profile/port-connection`. A
missing or misplaced attribute, a name declared twice, an alias that names no import of
its kind, a `value-list` of fewer than two matchers, a `complement` of none and a
`length-min` past `length-max` are refused with the shape codes every kind uses
(`validation/missing-attribute`, `validation/duplicate-id`, `validation/invalid-attribute`,
`validation/attribute-rule-violated`, `validation/exactly-one-attribute`). The rules that
need an imported document are asked where the imports are read. For a template, every
position below a field of an imported record or a case of an imported union is held to the
same rules, and to these: a `record-match` whose fields and its record's fields are not one
to one is `test-profile/record-fields`; a `union-match` whose variant the union does not
declare is `validation/invalid-attribute`, and one that holds a matcher for a case of no
record, or none for a case of one, `validation/attribute-rule-violated`; a literal of an
enum that names none of its variants is `test-profile/literal`; a `template-ref` whose
template's type is not its position's is `test-profile/matcher-type`, and one whose `args`
do not bind the template's formal parameters one to one, each by a parameter of its type,
`test-profile/template-parameter`; references that form a cycle are
`validation/cross-kind-circular-dependency`. A backend generates a document of
the profile only once its runtime lands there for the document's kind, and until then
generation refuses one by name (`generate/unsupported-feature`). C++ generates a template
(`docs/SCE_TEST_PROFILE.md` §11.9), and refuses one whose type reaches a union at any
depth by the union's own refusal (`generate/unsupported-feature`): it generates the
union's unit, and its test profile matches no union yet
(`codegen_matrix::TEST_PROFILE_UNION_BACKENDS`). Rust, Kotlin and Go
generate a template too, one whose type reaches a union among them, a `union-match`
holding where the union is in the case its `variant` names. Python generates a
template too, and refuses one whose type reaches a union as C++ does. C11 generates a
template too, refuses one whose type reaches a union as C++ does (it generates the
union's unit, and its test profile matches no union yet), and refuses with
`generate/unsupported-feature` one that references, inside a list, a template of an
optional type; its event schema unit holds a byte string of one entry in the buffer of
its bound beside its length, which a template compares, counts and builds. Swift generates a template
too, so every backend generates one; it refuses one whose type reaches a union as C++
does, and refuses with `generate/unsupported-feature` one whose type, or a formal
parameter's, holds at any depth a record or an enum whose own Swift unit is not written
(a record with a byte string that may be absent, an enum of an open set of variants), by
what that unit is refused for. C++ generates a test
component, its machine driven by the profile's runtime through the doors of
`docs/SCE_TEST_PROFILE.md` §12.3, each module parameter read from the run before the
machine starts, and refuses, with `generate/unsupported-feature`, one that uses a template
whose type reaches a union. Rust generates a test component too, through the same doors,
each module parameter read from the run before the machine starts, and refuses with
`generate/unsupported-feature` one whose receive branch's content reads a message of a
record with a text, byte string or enum field, one that declares `<sce:action>`, and every
one under `--no-std`, since the profile's runtime is `std` only. Kotlin generates a test
component too, through the same doors, each module parameter read from the run before the
machine starts, copies a message of a record with a text, byte string or enum field that a
branch's content reads, and refuses with `generate/unsupported-feature` one that declares
`<sce:action>`. Go generates a test component too, through the same doors, each module
parameter read from the run before the machine is built, copies such a message as Kotlin
does, and refuses with `generate/unsupported-feature` one that declares `<sce:action>` and
one that uses a template whose type reaches a union, as C++ does; a component that uses a
template is generated under `--go-module-prefix`, the module path its template packages
are imported by. Python generates a test component too, through the same doors, each
module parameter read from the run before the machine starts, copies such a message as
Kotlin and Go do, and refuses with `generate/unsupported-feature` one that declares
`<sce:action>` and one that uses a template whose type reaches a union. C11 generates a
test component too, through the same doors, a component in storage its factory owns,
each module parameter read from the run between the machine's construction and the entry
into its initial configuration, copies a number, a `bool`, a text, an enum and an optional
value of each of such a message, and refuses with `generate/unsupported-feature` one whose
branch reads a message with a byte string, one that declares `<sce:action>` and one that
uses a template whose type reaches a union. Swift generates a test component too, through
the same doors, so every backend generates one, each module parameter read from the run
before the engine is built; it copies such a message as Kotlin, Go and Python do, and
refuses with `generate/unsupported-feature` one that declares `<sce:action>` and one that
uses a template whose type reaches a union. A backend that generated a component and not
a suite's tables would refuse one that declares a module parameter by name; none does. On
every such backend a variable of an enum bound to a template's
parameter crosses into the enum unit's type, and one of an optional enum is refused by
name. A module parameter whose type is not a scalar, `string[N]` or `bytes[N]` is refused
by name (`generate/unsupported-feature`) on every backend. Every backend generates the
tables of a test configuration, a test case and a suite, and writes no file for a port
type (§11.9, §12.6, slices 5 and 6); each refuses a suite whose guard is past the
microseconds the runtime's clock counts to. Go's tables import what they read below
`--go-module-prefix`, a component's machine from the directory of its name, and are
refused by name without one; Python's import what they read as sibling modules, a
component's machine as `<machine>_sm`; C11's include what they read by its header and
make every machine from storage the caller places; Swift's are the members of an enum
named by the document, and name what they read bare, as the one module of a run declares
it.

A port type, a configuration, a test case and a suite are then held to the rules their
imports decide (`docs/SCE_TEST_PROFILE.md` §11.3, §11.6 to §11.8), and a document a
suite reaches through its test cases and their configurations is held with it, each
refusal placed in the document that breaks the rule. Two message types of a port type
with one event name are `test-profile/message-event-name`. A configuration's
`<sce:mtc>` and `<sce:ptc>` name test components and its system ports port types, and a
document of another kind is `import/kind-mismatch`, as a test case's configuration and a
suite's test case are; a test component is read by the statechart parser, so a
configuration reads its ports, the PTCs it invokes and the module parameters it reads. A
`connect` or `map` naming a port its component's type does not declare is
`validation/invalid-attribute`. A `connect` whose ports' lists do not agree (each `out`
list within the other's `in` list, one `out` list not empty) and a `map` whose do not
(the component port's `out` list within the system port's, the system port's `in` list
within the component port's, one of those not empty), the lists compared by the event
schema documents the messages are, are `test-profile/port-lists`; a component port that
no `connect` or `map` joins is `test-profile/port-connection`. A PTC that is the `id` of
no `<invoke>` of the configuration's components or of more than one, whose `<invoke>`
starts a document other than its type, or that no chain of invocations from the MTC
creates, and an `<invoke>` of a component that names no declared PTC, are
`test-profile/ptc-invocation`. A suite's selection that names a feature its feature
model does not declare is `validation/feature-undeclared` (ADR 0057 §3), and a module
parameter a component of one of its test cases reads that the suite does not declare,
or declares of another type, is `test-profile/module-parameter`.
A `test-component` is held to the refusals of docs/adr/0091 §3 and
`docs/SCE_TEST_PROFILE.md` §8.2 and §11.5 before any rule of the data model or of the
statechart is asked of it. A native condition (`cpp:`, `kt:`) is
`test-profile/native-code`; a cause the script-engine analysis names is
`test-profile/script-engine`; `<parallel>`, `<history>`, `<script>`, `<donedata>`,
`<raise>`, `<cancel>` and an `<sce:import kind="feature-model">` (feature conditions
appear only on a suite's `<sce:execute>`, `docs/SCE_TEST_PROFILE.md` §11.8, §11.10) are
`test-profile/component-construct`; `_event` read anywhere but in the executable content
of a receive branch, a branch's `cond` among those places, or in a receive any branch,
which stores no message (ES 201 873-1 §22.2.2, restriction d), is
`test-profile/message-read`, as is a receive branch that reads the message of a record
the component does not import as an `event-schema`; the message is typed by that record. A `<send>` is exactly `type` (the test-port processor),
`target` (a declared port), `sce:test-template` and `sce:template-args`: another type, a
target of `#_internal`, `event`, `eventexpr`, `targetexpr`, `typeexpr`, `delay`,
`delayexpr`, `namelist`, `id`, `idlocation`, a `<param>` or a `<content>` is
`test-profile/send`. An `<invoke>` is a PTC, `type` the test-component invocation with a
literal `id` and a `src` that is a test component: another type, `typeexpr`, `srcexpr`,
`idlocation`, `namelist`, `autoforward`, a `<param>`, a `<content>`, a `<finalize>` or a
`src` of another kind is `test-profile/invoke`. A transition with an `event` other than
`done.invoke.<id>` of an `<invoke>` of its own state, with more than one of `event`,
`sce:receive` and `sce:timeout`, or with a template and no `sce:receive` is
`test-profile/branch`; a done branch with no target, or one that targets the invoking
state or a state inside it, is `test-profile/done-branch`. A module parameter with an
`expr`, or written by `<assign>`, `<foreach>`, `<sce:append>`, `<sce:clear>`, `<sce:lift>`
or `<sce:render>`, is `test-profile/module-parameter-written`. A timer's default or a
`<sce:start-timer>` duration that is not a delay in whole microseconds is
`test-profile/duration`. `<sce:setverdict>`, `<sce:start-timer>` and `<sce:stop-timer>`
are executable content, run in their place in their block; in a statechart that is not
a `test-component` each is `validation/unexpected-child-element`. Read with the documents it names: `sce:template-args` whose count
or whose variables' types differ from the template's formal parameters is
`test-profile/template-parameter`; a sent template whose record is not on its port type's
`out` list, or a received one not on its `in` list, is `test-profile/port-direction`; a
sent template that is not specific, through every template it references, is
`test-profile/specific-template`. A port or a timer declared twice, a reference to a
port, timer, port type, template or variable the component does not declare or import,
and a `<send>` or `<invoke>` without an attribute its form needs, or a
`<sce:start-timer>` without a duration of a timer that declares no default, take the
shape codes (`validation/duplicate-id`, `validation/invalid-attribute`,
`validation/missing-attribute`); a verdict's `reason` that is not a string is refused by
the expression codes, where every expression of the data model is typed.

A suite exported to TTCN-3 (`sce-codegen export-ttcn3`, `docs/SCE_TEST_PROFILE.md` §9.5)
is first held to every rule above, and then writes every name of its documents as they
write it: a name that is no TTCN-3 identifier, is a word the export reserves, or is one
identifier with another name of a scope that sees both is `test-profile/export-name`,
never renamed. An enum of an open set, a float, a list of values that may be absent, and
a template or a formal parameter of a list type have no TTCN-3 form there and are
`generate/unsupported-feature`.

A recorded input trace checked against its suite (`sce-codegen check-trace`,
`docs/SCE_TTCN3_LANE.md` §10.2) is read after the suite is held to the rules above. A
text that is no trace, out of the order of its instants or not its one canonical text is
`test-profile/trace-text`; a trace of another suite, or of a test case the suite does not
run, is `test-profile/trace-test-case`; an input on a port that is no system port of the
test case's configuration is `test-profile/trace-port`; an input of a type its port's `in`
list does not name is `test-profile/trace-type`; and a value that does not belong to its
type is `test-profile/trace-value`.

`union` (docs/adr/0092, section 1) is a value that is exactly one of several shapes,
told apart by a tag of a closed enum. Its `<datamodel>` holds exactly one `<data>`, the
tag: the `id` is the key the tag is written under, and the `sce:type` an
`enum:<alias>` of a closed enum the document imports. Under the tag, one
`<sce:case variant="v" record="R"/>` per variant of that enum, in any order: `record`
names an imported event schema whose record the case holds, and a case without it is
empty, its tag alone; two cases may hold one record. A datamodel of no `<data>` or of
two, a tag of another type, and a tag whose enum is open
(`sce:strict-variants="false"`) are `validation/attribute-rule-violated`; a `record`
that names no imported event schema is `validation/invalid-attribute` with the
candidates. Cases that are not one to one with the enum's variants (a variant with no
case, a case naming no variant, a variant given two cases), a union of no case, and
one whose every case is empty (which is its enum) are `validation/union-cases`, naming
each; a case's record that declares a field whose `id` is the tag's key is
`validation/union-tag-collision`. A union declares no revision of its own: its
revision is its tag enum's. A field, a variable or an algorithm's slot names one as
`union:<alias>`, through `<sce:import kind="union">`. Kotlin generates a union
document as a sealed interface, `val kind` on it, one nested case per variant (a
`data class` holding the case's record as `value`, or a `data object` for an empty
case) and a `proven<Case>()` read per case that holds a record, beside `REVISION`,
`DATA_MAX_LEN`, `SCHEMA_ID` and `JSON_SCHEMA`; and an event schema's field of the
union at any depth as that interface. Rust generates it as an enum deriving `Debug`,
`Clone` and `PartialEq`, one variant per case (holding the case's record, or none
for an empty case), a `<tag>(&self)` read of the tag and a total `as_<case>(&self)`
view per case that holds a record, `None` in another case, so the unit holds no
panic (an algorithm reads a proven case through the forge runtime's
`union_case::proven` of the view), beside the same four constants; and a field of
the union at any depth as that enum. A tag whose key names no Rust method, or would
hide a derived one (`clone`, `eq`, `fmt`), is refused by name. Swift generates it as an
enum, `Equatable` and `Sendable`, one case per variant (holding the case's record, or
nothing for an empty case) spelled as the tag's own Swift enum spells the variant, a
`kind` property and a `proven<Case>` property per case that holds a record, and, as
members of the enum, `revision`, `dataMaxLen`, `schemaID` and `jsonSchema`; a field of
the union at any depth is that enum. No type has a zero (docs/adr/0099), so a Swift
payload, whatever its fields hold, is built whole by its initialiser of every field. A
case named for a word Swift reserves, for a
member of the enum, or as another case is refused by name. Every other backend
refuses a union document and a union field by name. A statechart's variable of a union, and its read or send
of a payload that holds one, are composed values: a backend whose statechart does
not lower them refuses each by name, as it refuses any composed value it does not
lower (`generate/unsupported-feature`). The Rust machine reads a payload that holds
a union at any depth: it holds the union as a sum of its own whose cases hold the
machine's records, so the statechart imports the tag's enum; the record each case
holds is known through the union's own import, as a record another record holds is
(docs/adr/0086, section 1, item 8, as amended 2026-12-03); the lift reads the tag
first and then the case's record; a tag read is the sum's tag method, and a field
read is the proven read of the one case the tests leave, or, where they leave
several cases that share a field whose value is copied as it is read (a number, a
`bool`, an enum or an optional one), its one accessor. A shared field of any other
type is read only where a test proves one case on Rust. A `<foreach>` over a list
a proven case holds walks it there. An algorithm's parameter, return and local of
`union:<alias>` (docs/adr/0092, Landing order step 5) are read by the same narrowing,
its local built whole as the case its tag names, and its body judged for the point
where every case returned before any backend is asked; Rust, C++, Kotlin, Go, Swift,
Python and C11 lower it on the type the union's own unit declares, the Interpreter on
the wire's own object, and a backend not listed in `ALGORITHM_UNION_BACKENDS` refuses
it by name
(SCE_FORGE.md section 4.12, "Unions"). A statechart hands such an algorithm a union
and takes one back as it does a record (A union, under "State an algorithm takes and
gives back", below). Another algorithm hands it a union parameter or local by name,
as the argument of a parameter of the same union document, compared by the
document's identity; a union of another document and an argument that is no name of
a union are refused (`expression/unsupported-construct`), and an algorithm whose
return is a union is called by a host and a statechart alone (docs/adr/0092,
"Decided while handing a union from one algorithm to another").

`text-template` (docs/adr/0087, section 3) is a text with typed holes, rendered by
one pure function into the same bytes on every backend. Its holes are the `<data>`
of its `<datamodel>`, read by the type grammar an event schema's fields are read by:
a `string[B]`, which states `sce:trust="trusted"` or `"untrusted"`; a fixed-width
integer; or a value of a closed enum the template imports. Its text is the one
`<sce:text>`'s character data as XML hands it (line ends normalized, entities
expanded, nothing trimmed), each `<sce:put hole="x"/>` standing where `x`'s text
goes; every hole is put at least once. A template with an untrusted hole declares
one `<sce:fence open close>`, two markers of printable ASCII of 1 to 32 bytes each,
neither inside the other nor in the template's own text. Rendering puts each literal
part's UTF-8 bytes; a trusted text as it is; an untrusted one between the markers,
every occurrence of either marker removed from it until none is left (the leftmost
first, the longer where both start at one byte); an integer's decimal digits, `-`
before a negative one; and an enum value's declared name. The build computes the
longest text a template renders, `MAX_LEN`: the literal bytes, and for each put `B`
for a trusted text, `|open| + B + |close|` for an untrusted one, the most digits of an
integer with its sign, and the enum's longest name. Every backend generates a unit
with `REVISION`, `MAX_LEN`, the two markers where a hole is untrusted, and a `render`
that takes the holes in declaration order (a text and an enum value's declared name
as the language's text, an integer at its own width); Rust, Go, Kotlin, Python, C++
and Swift return the text, and C11 writes into the caller's buffer of `MAX_LEN + 1`
bytes and answers it, or `NULL` when it does not fit. The removal of the markers is
one function of each language's forge runtime (`sce_forge_runtime::text_template`,
`texttemplate.RemoveMarkers`, `com.sce.forge.runtime.TextTemplate`,
`sce_forge_runtime.text_template`, `sce/forge/text_template.h` for C and C++, and
`SceForgeRuntime.TextTemplate`). A hole of another type (a real, a `bool`, a byte
string, an optional, a record, a list), `sce:trust` missing on a text hole or written
on another, a hole declared twice or twice in snake case, a hole whose id is not a
letter and then letters, digits or `_`, a `<sce:put>` naming no hole, a hole never put,
and an enum hole whose enum is open are `validation/text-template-hole`; an untrusted
hole with no fence, a fence with no untrusted hole, a second fence, and a marker that
breaks a rule of markers are `validation/text-template-fence`. A `sce-static`
statechart renders a template with `<sce:render>` (§2.15).

`broadcast-log` (RFC §synth-5-S, ADR 0062) is a bounded log that one producer
appends to and any number of readers read, each by a cursor of its own; a full log forgets
its oldest entry and tells a reader that was too slow how many it missed. Its
`<sce:element-type>`, `<sce:producers>`, `<sce:progress>` and `<sce:retention>`
(`entries="N"`, or `source="deploy" key="…"`) are all required and none has a
default. The document parses and is checked on every backend. Every backend lowers it
(Swift for the elements its codec lowers, below), over `sce_forge_runtime::broadcast_log`,
`com.sce.forge.runtime.broadcastlog`, `sce_forge_runtime.broadcast_log`,
`sce-forge-runtime/broadcastlog` and `sce/forge/broadcast_log.h` (the Python row is one ring under one lock and gives
`blocking`; Kotlin's sizes are `Int`s, so a retention or an element size that would
overflow one is refused): a module that states the
retention, the slots (`retention + 1`), the element's largest encoded size and the
words an entry holds, and gives typed `publish` and `read` over the element, whose
wire bytes the log stores. It is generated from a document set that holds the
element's codec (`orchestrate`, or `check` with `--forge`), because the size is
read from that document; a single-document compile has none to read and is refused,
naming what is missing, as is a deploy-key retention given no deploy or no
`--target-machine`. A deploy-key retention whose limit the target machine does not
declare is refused on the retention row (`broadcast-log/deploy-limit-unresolved`),
with the declared limits as the candidates of its fix. The Go backend lowers it the same way over
`sce-forge-runtime/broadcastlog`, as a package whose typed `Publish` and `Read` take
and return the element package's struct, from the same document set and with the same
refusals, and needs `--go-module-prefix` to import the element's package. The C11
backend lowers it over `sce/forge/broadcast_log.h`: a header whose macros state the
same numbers and whose typed `publish` and `read` call the element codec's
`<element>_encode_to_buf` and `<element>_decode`; it refuses a retention above
4294967294 and an element of more than 4294967295 words, which the runtime cannot
count. The C++ backend lowers it to a header `<name>.h` over `sce/forge/broadcast_log.h`
(or `sce/forge/broadcast_log_narrow.h` for a narrow target, below) with the same
constants and typed `publish` and `read` (the answers are a `Published` struct and a
`std::variant`). The Swift backend holds the kind for the elements its codec lowers,
a positional frame of fixed-width integers: it writes an enum `<Name>` over
`SceForgeRuntime.BroadcastLog` (a ring of `Atomic<UInt64>` cells, the 64-bit row only)
with the same constants and typed `publish` and `read`, whose answers are the enums
`<Name>.Publish` and `<Name>.Read`. Such an element asks its caller for nothing, so its
entry is the length word and the bytes, with no flag input, no tag and nothing that
borrows its buffer. Any other element is refused by name before anything is written, with
the Swift codec's own refusal for it (`generate/unsupported-feature`: `codec 'x': a flag
input has no Swift lowering yet`, and likewise a variant, an encoding, a bit field, a
variable-length field), and a deploy whose target has no 64-bit atomic, which selects the
narrow row, is refused by name because the Swift runtime has no narrow row. No language
is refused for a missing runtime row. An element whose codec takes flag
inputs or a variant's tag from its caller is held on every language that lowers the
kind but Swift: the entry stores them in context words between its length word and its bytes
(one bit a flag input, 64 to a word or 32 in a narrow row, and one word for the tag), `publish` takes the
flags and reads the tag off the element, and `read` returns the flags with the item
(the element reports its own tag), so each reader decodes an entry under what it was
published under; an element that asks for neither has the entry and the
signatures it always had. A CBOR map with a string or byte-string entry is held on
every language that lowers the kind whole (Swift refuses a CBOR codec by name, as
above), and no element is refused for its shape there. Rust
decodes such an entry to a view of the buffer, so its log stores and returns the
map's owned mirror, `{Name}Owned<Inline>`, which the codec generates when every
string and byte string of the map states its bound (`sce:max-size`, or the
`sce:length` of an exact byte string), and which has `try_into_owned_in_origin`
under `generate --owned-origin` as every other Rust owned mirror does; a map with an
entry that states none has no mirror and no largest encoded size, and is refused as
`broadcast-log/element-size-unbounded`. Python, Kotlin, Go, C11 and C++ hold that
element as it decodes: their decoded values own their bytes. A
document is refused when `producers` is
`many` (`broadcast-log/producers-many-unsupported`), when its
`<sce:element-type>` names no codec or procedure of the build
(`broadcast-log/element-type-not-a-kind`), when the element is a codec whose
largest encoded size is not a constant of the build or a procedure, which has no
wire form (`broadcast-log/element-size-unbounded`), and when the progress it
declares is more than its selection row gives (`broadcast-log/progress-unreachable`)
or than the target language can give (`broadcast-log/progress-unreachable-on-backend`,
Python gives `blocking`). A codec has such a size when every variable-length
field declares its bound (`sce:max-size` on a `tail` or `length-ref` field, a
CBOR or content-line string or byte string, `max-count` on a `<sce:repeat>`) and
every codec it embeds, repeats, chains or dispatches to has one; the refusal names
the field and the declaration that is missing, on the `<sce:element-type>` row,
for every language and for `check`. A stamp narrower than 64 bits asks the
deploy for `queues.<log>.min_wrap_ops`, the longest pause in publishes the design
relies on (`broadcast-log/wrap-bound-unstated`,
`broadcast-log/wrap-bound-below-deploy-minimum`, whose bound is half the stamp space
less the log's slots) and a retention one less than a power of two
(`broadcast-log/slots-not-a-divisor-of-the-stamp-space`). Rust, C11 and C++ judge them
where the deploy gives a target without 64-bit atomics: a device whose `target`
triple, or a machine whose `platform.atomic_rmw_width`, is 32 or 0 is generated over
a narrow row (a 32-bit stamp, 32-bit words, and context words of 32 bits, so flag `i`
is bit `i % 32` of context word `i / 32`): `sce_forge_runtime::broadcast_log_narrow`
for Rust, `sce/forge/broadcast_log_narrow.h` for C11 (a separate header from the
64-bit one) and for C++ (the one `BroadcastLog` class template of
`sce/forge/broadcast_log.h` over the lane `Narrow<32>`, as `NarrowBroadcastLog`, so
that the 64-bit and the narrow row are one text). The three renderers choose the row
through one function and ask the three refusals of it with one set of messages; a
deploy that states no target, or a width of 64, keeps the 64-bit row and asks
nothing, and its text is what it was. A sequence number of a narrow row is a count
modulo 2^32, a narrow log has no horizon, and a reader's `reader_at` reads its
argument modulo 2^32. Where a target has no read-modify-write instruction (a width of
0) the publisher is taken by ownership (`split`, or `publisher_unchecked` for a log in
static storage) and not by the swap or compare-and-swap of `publisher`. A triple the
generator does not know with no width beside it, and a width that contradicts the
triple, are refused (`generate/invalid-config`), and so is an element whose largest
encoding does not fit the narrow row's 32-bit length word. The other languages keep
one row each and judge none of them.

`buffer-pool` is MCU-class (Rust and C11, RFC §synth-5-E): `<sce:slot-count>`,
`<sce:slot-size>`, `<sce:section>`, `<sce:alignment>`, an optional
`<sce:dma-channel>`, `<sce:cache-policy>`, an optional
`<sce:variant>reassembly</sce:variant>` with its three fields, and an optional
`<sce:sharing>`, `owner` (the default) or `shared`; any other sharing is refused
by the grammar. Amended by: ADR 0111 (D4): the storage type decides what a pool
keeps, as a map's storage does (ADR 0154). The pool over its own storage (Rust
`Owned`, C11 the header's static pool) lends every slot whole and keeps the
layout and the functions it had before: one state per slot, a handle that is the
slot's number, and no length, book, generation or index. A pool over a span the
caller holds (Rust `over`, C11 `<pool>_over_t` made by `<pool>_init_over`) is
made with a run-time count up to the slot count and cut into slots of a run-time
length up to the slot size; each lending names its length and a headroom kept
in front of the frame for a link's prefix, and a count, a length or a span out
of range is refused (`Err`; `false`). A lent slot crosses an interface as its
index, its number and the generation of the lending, which rebuilds its handle
once and is refused, counted as an ownership violation, when stale or forged
(amended by ADR 0154, accepted 2026-12-05: the index is SCE's one generational
index, Rust `sce_portable_bytes::SlotIndex` and C11 `sce_slot_index_t`, its
generation 64 bits, and a slot whose generation would wrap is retired as it
returns, never lent again; a `shared` pool moves the 64-bit word atomically or
in the critical section on a target with no 64-bit atomic); a
received slot is lent to the events of its frame and returns with its last
holder. Its book is plain cells moved by whoever holds the drive, or, for a
`shared` pool, atomic words, each transition a compare-and-swap, or the
deployment's critical section on a target with none (`critical-section` in Rust,
`_sce_critical_enter` and `_sce_critical_exit` in C11); a `shared` pool's own
storage keeps that atomic book too. An empty pool is all zero. C11: the lending
form is `<pool>_over.h`, which includes `<pool>.h`, and only a program that
lends includes it; `<pool>.h` includes and declares what it did before the
book, but for a `shared` pool, whose header includes `<pool>_over.h` for its
book. A link's sends into a `<pool>_over_t` are likewise `<link>_over.h`.

`feature-model` is a declaration (ADR 0057 §2): its `<sce:feature
name="…" requires="…"/>` children name the features of a product line and
what each requires, and it emits nothing on any backend. A statechart reads
it through `<sce:import kind="feature-model">`. A model is refused when a
name is not a feature name (`validation/feature-name-invalid`), when two
features share a name (`validation/feature-declared-twice`), when a
`requires` entry names no feature of the model
(`validation/feature-requirement-undeclared`), and when features require
each other in a cycle (`validation/feature-model-cycle`).

Omitting `sce:kind` defaults to `Statechart`. Values outside this set
are rejected as `validation/unsupported-kind`. The phase 2/3 runtime
packages for the stateful kinds (Validator, Filter, Timer, Observer)
are described in `forge_phase3_complete.md`.

**A kind may also be declared IN PLACE**, on a `<data>` element of an
outer statechart's `<datamodel>`. The element takes the role the
`<scxml>` root takes in a document of its own, so the content is a
standalone kind's content and the same parsers, validators and
renderers read it; the artifact is a sibling named
`<machine>_<data id>`. Only a kind that keeps no state between calls
can be declared this way (`is_inline_eligible()` → true): transform,
lookup, condition, codec.

These declarations emit companion artifacts for the host to call. They do
not bind the declaration id to a script-engine function or datamodel value;
automatic invocation from a guard or action is not supplied by this syntax.

An `sce:kind` on a `<data>` that this site cannot admit — a value no
kind goes by, or a kind requiring a standalone document — is rejected as
`validation/kind-not-inline-eligible`, whose `fix.candidates` are the
four above rather than all eighteen. ⚠ Until 2026-09-22 both were
accepted and the `<data>` became an ordinary datamodel variable
carrying the same id, so a guard naming it read the variable and the
document's `sce:kind` decided nothing.

**Document name — the file stem, not the `name` attribute, except for
`sce:kind="algorithm"`.** The compiled model's name, which every
backend derives its type and file names from, is the document's file
stem. A `name` attribute on the root `<scxml>` element of a forge
document is accepted and ignored: `enum_hex_values.scxml` declaring
`name="opcode"` compiles to `EnumHexValues`, and a document with no
`name` attribute at all compiles the same way. Only the root element's
attribute is inert — `name` on a child (`<sce:variant name>`,
`<sce:flag name>`, `<sce:link name>`) names the thing it sits on and is
used normally.

`sce:kind="algorithm"` is the one exception, because its artifact is a
function rather than a type: the root `name` names the emitted
function, and the file stem does not appear in the output at all.
`algorithm_bytes_equal.scxml` declaring `name="bytes_equal"` emits
`bytes_equal.rs` with `pub fn bytes_equal`, the C11 symbol
`bytes_equal`, and the C++ namespace `SCE::Generated::BytesEqual` —
which is what a cross-document caller resolves against, so the name is
load-bearing rather than decorative there. The rule as stated above
carried no exception until the corpus was measured against it:
`the_identity_rule_holds_for_every_kind_the_corpus_declares` now
generates every committed document whose root `name` disagrees with its
stem and checks which one the artifact takes, so a kind cannot leave
the rule silently.

The grammar admits the attribute (`name` is optional on the root) and
many in-tree documents carry one, so this is stated rather than
enforced: rejecting it would redefine the language against its own
corpus instead of fixing a defect. Examples in this document that
show a root `name` — the `sce:kind="enum"` opt-out sample under
"Opt-out for open-set vocabularies" among them — are naming the
document for the reader, not selecting the emitted type.

This is the one place a forge kind departs from
`sce:kind="statechart"`, where W3C SCXML 5.10 requires the root `name`
attribute to be bound to the `_name` system variable (W3C tests
323/324/329/346).

### §2.2 Typed fields — `<sce:field>`

Structured data carriers used by codec / validator / filter / etc.
kinds. Required attributes:

- `id` — unique within the enclosing kind (duplicates are rejected as
  `validation/duplicate-id`). ⚠ Unique across the document's WHOLE
  expression namespace, not only among `<data>`: fields, algorithm
  parameters, consts and locals, procedure helpers, observer monitors,
  codec flag inputs and every `<sce:import as="…">` alias share one scope,
  because every backend lowers them into one. An algorithm local that
  reuses an earlier name keeps its own code,
  `algorithm/local-shadows-param`. Measured 2026-09-21 before this was
  one check: two inputs named alike generated on all six backends, an
  input and an output named alike were refused as a transform cycle,
  a parameter shadowed an import alias silently, and a duplicate
  parameter was refused by the renderer as one backend's gap.
- `sce:type` — closed value set of fixed-width scalar tokens
  (source of truth: `SceType::from_attr` in
  `sce-build/src/forge/model.rs`): `uint8`, `uint16`, `uint32`,
  `uint64`, `int8`, `int16`, `int32`, `int64`, `float32`, `float64`,
  `bool`, `string`, `bytes`. An enum-typed field uses the
  `enum:<alias>` form referencing an imported `sce:kind="enum"`
  document (§2 EventSchema / NL→IR Item C1). Values outside this set
  are rejected as `validation/invalid-attribute`.

Field cardinality and direction constraints are enforced per-kind —
e.g. `Transform` requires at least one input and one output field
(`validation/empty-collection`, `validation/invalid-direction`).

**Naming an enum's variant in an expression.** An `expr=` (or any
other forge expression) refers to a variant of an imported enum as
`<alias>.<variant>`, with the alias the `<sce:import as="…">` gave the
enum document and the variant spelled exactly as that document declares
it:

```xml
<sce:import as="Tone" src="tone.scxml" kind="enum"/>
<data id="alarm" sce:type="bool" sce:direction="in"/>
<data id="tone" sce:type="enum:Tone" sce:direction="out"
      expr="alarm ? Tone.LOUD : Tone.QUIET"/>
```

Each backend receives its own spelling of the reference (`Tone::Loud`,
`TONE_LOUD`, …) from the one place that also spells the declaration, so
the two cannot drift. This holds in every forge kind whose expressions
read fields — transform, condition, validator, observer, procedure,
codec, lookup, filter and algorithm — not only the transform.

⚠ **A member the enum does not declare is refused**, as
`expression/unknown-enum-variant`, with the declared set as the fix.
The set is offered whole, not narrowed to a guess: `Tone.RED` against
an enum declaring `QUIET SOFT LOUD` is not a spelling of any of them,
and which one the author meant is a decision for whoever wrote the
specification. Measured 2026-09-21: before this refusal such a
reference generated with exit 0 on all six backends and named nothing
in any of them.

⚠⚠ **So is an operand nothing declares.** A forge expression may read
only its own kind's fields, its imports and its `<sce:helper>`
declarations — there is no host behind it — so `conut + 1` beside
`<data id="count">` is refused as `expression/unknown-identifier`
with `count` offered, the same code and the same suggestion rule the
ECMAScript datamodel uses. Measured the same day: it too generated
with exit 0, and Python met the undeclared name only when the line
first ran.

⚠⚠ **So is a member of a value.** Only a record has members a forge
expression may read — a stateful import's alias (`frame.msg_id`), a
procedure's `_event`, and an algorithm's `<sce:foreach>` item over a
bounded collection (`entry.pattern`). Every other declaration — a
field, a parameter, a const, a local, a byte item, an enum-typed value
— is a value, so `label.length` beside `<data id="label"
sce:type="string">` is refused as `expression/member-of-non-record`,
with no fix: `len(label)` is how an expression asks for a length, and
which read the author meant does not follow from the member written.
The same holds one level down: `frame.msg_id.foo` asks a record's
scalar field for a member. Measured 2026-09-21: `x.foo` on a `uint8`
input generated with exit 0 on all six backends and named nothing in
any of them.

⚠⚠ **And so is a member a record does not declare.** A stateful
import's members are its fields and methods — a codec imported as
`frame` has `frame.msgId` and `frame.encode()` — and a bounded
collection's item has its element's fields, so `frame.msgIdd` is
refused as `expression/unknown-member` with every declared member
offered, as an enum's variants are. Two records are not judged, and
say so rather than pass by accident: `_event`, whose members are the
triggering event's and belong to its schema, and an item of a
collection whose element document is not beside it. The element is
read where the collection names it, the document `<element-type>.scxml`
in the collection's directory, with the import that names the
collection, so a document generated on its own and the same document
in a document set judge its item alike: a document means what it and
the documents its imports reach say, whichever route brings it to the
generator.
Measured 2026-09-21: the only member check ran on algorithms, where an
import's alias is not a value at all, so a misspelled field of an
import in a procedure generated with exit 0.

**An `sce:` attribute this tree does not read is refused**, as
`validation/unknown-sce-attribute`, with the nearest known names as
the fix. The parser looks attributes up by name, so one it does not
look for is not unused — it is invisible, and the author's sentence
and the machine's behaviour part company in silence. Measured
2026-09-18: `sce:totallyMadeUpAttribute` generated with exit 0, and a
conformance fixture had carried `sce:pre-transform="…"` — announced in
its own comment as pre-processing the filter's input — while nothing
read it and the filter smoothed the raw input. A misspelling is the
same failure with a likelier cause: `sce:directon="out"` left the
field at its default and said nothing.

⚠ It is a NAME check, not a placement check: a known name on an
element that does not accept it still passes. ⚠⚠ It covers the forge
kinds only. Statecharts carry a different `sce:` vocabulary
(`sce:req` on states and transitions, the datamodel families) which
has not been measured the same way, and running one list over both
would refuse valid documents.

**`sce:default-covers` — answering the value-space coverage report.**
On an enum-typed input `<data>` of a `sce:kind="transform"`, it names
the variants of that input's value space which reach the expression's
default branch *on purpose*:

```xml
<data id="terrain" sce:type="enum:Terrain" sce:direction="in"
      sce:default-covers="COASTAL ALPINE DESERT"/>
```

`sce-codegen coverage` reports which variants nothing in a document
tests for (§B). That report is deliberately exit-0 — falling through to
a default is legal and often right — but a report with no way to answer
it re-asks the same question forever, and a list that never shrinks is a
list nobody reads.

⚠ **It names the variants rather than being a flag, so the claim
expires.** Add a variant to the enum document and the new one is
unacknowledged, so the question comes back — which is exactly right, because
a value space growing is when the author has something new to decide. A
boolean `sce:default-is-deliberate` would have gone silent forever on the
day the platform added a value.

⚠⚠ **A claim can be false, and a false claim is refused rather than
reported.** The gap is legal; an untrue statement about the document is
not — the same failure `unknown-sce-attribute` exists to prevent. Three
ways, three codes, because the repairs have three shapes:

- *names something the value space does not declare* — usually drift,
  after a variant was renamed upstream. Refused as
  `validation/default-covers-unknown-variant`; the fix offers the
  declared variants.
- *names a variant the document's own conditions test for* — the name is
  real and the list is stale. Refused as
  `validation/default-covers-tested-variant`; the fix drops that name.
- *sits on a field with no value space* — a non-enum type, or an output.
  Refused as `validation/default-covers-not-a-value-space`; the fix drops
  the attribute.

⚠ The codes are written inline here rather than as a table, because the
appendix below is keyed on a `| `code` |` row and each code must sit in
exactly one of those (`acceptance_doc_covers_every_code`).

**`sce:retain` / `sce:initial` — a value that outlives the program.**
On a forge `<data>` field, the pair declares that the field's value is
kept between runs and names the value it has before anything has ever
been stored:

```xml
<data id="prevMode" sce:type="enum:Mode" sce:direction="in"
      sce:retain="battery" sce:initial="NORMAL"/>
```

⚠ **SCE does not implement persistence** — where a value is kept between
runs belongs to the host. SCE declares it, carries it into the forge AST
so the host knows what to provision, and checks the one question it can
answer: whether `sce:initial` names a value the field's type could ever
hold (an enum variant, `true`/`false`, an integer inside the declared
width). That check earns its place because the initial value is taken on
the day a system is first switched on and on no other day — the value
least likely to be reached by a test, and the one whose mistake survives
longest.

⚠⚠ **The scope label is opaque.** SCE compares it for equality and never
interprets it, so `"battery"`, `"ignition"` and `"sd-card"` are all
simply labels. The measurement behind this surface is automotive, and
enumerating its two stores here would put one domain's vocabulary in a
general tool — the same reason `sce:req` ids are never normalised. What
a label means, and whether that store exists, is the deployment's
business.

⚠⚠⚠ **A retained field needs an initial value, and an initial value
needs a reader.** Both orphans are refused as
`validation/attribute-rule-violated` with the missing partner named. A
retained field with no initial value is undefined on its first run. An
initial value is read by a store (`sce:retain`) or, on a transform, by
`previous(<field>)` on the first activation (§3.4.1); a field with
neither is computed afresh every cycle, so nothing reads it. That second
rule is decided in validation rather than while parsing, because whether
a field is read through `previous()` is known only once the expressions
are, and the refusal carries the row `sce:initial` is written on. No new
diagnostic code: this is the orphan shape `sce:quantity` / `sce:scale` /
`sce:offset` already established.

**`<sce:cycle>` — an order the document states.** An ordered sequence of
named alternatives drawn from an imported value space, each optionally
carrying the condition under which it is present:

```xml
<sce:cycle id="panels" of="Panel">
  <sce:step name="LIST"/>
  <sce:step name="GRID"   when="gridAvailable"/>
  <sce:step name="DETAIL" when="itemSelected"/>
  <sce:step name="MAP"    when="locationKnown"/>
</sce:cycle>
```

⚠ **The order belongs to the document, not to the value space**, and
that is the whole reason the element exists. The obvious design walks
the imported enum's declaration order and skips what is unavailable — no
new element, one intrinsic. It is wrong, and measurably so. In surveyed
material a prose specification and the platform value space it draws on
listed the **same seven alternatives in two different orders**: they
agreed on the first three, and one variant the specification put
**fourth** the value space declared **last**. So "the next alternative"
would have been wrong in a way a fixture that steps one place cannot
see — the two orders share a prefix, which is exactly what a small
example fails to distinguish. A value space says *which* values exist; a
cycle says *in what order* a user walks them.

⚠ The shape of that disagreement is the measurement and it is stated
here; the variant names are the surveyed document's identity and are
not. The example above is therefore an invented one, chosen to show a
conditional step rather than to reproduce anything observed.

⚠⚠ **The steps are a subset.** A value space usually holds values that
are not stops at all — an `OFF`, an `INVALID`, a `MAX` sentinel — and
requiring every variant would force conditions for values that are not
alternatives. The names are checked against the value space, so a
misspelled stop is refused rather than becoming a position no cursor can
reach.

⚠⚠⚠ **`when` sits on the step** because that is how the source notation
writes it: one table whose rows are the alternatives in order, each row
carrying the condition under which it is present. An earlier design
passed availability in as a bitmask, which made the author write bit
positions by hand — positions meaningful only relative to a list
declared elsewhere.

Refused, as `validation/invalid-attribute` with the legal names as
candidates or as the existing cardinality codes: a step naming no
value, an `of` that is not an imported enum alias (a document that
imports no enum has no candidate, and breaks the rule instead:
`validation/attribute-rule-violated`), fewer than two stops (nothing to navigate), and a
repeated name (one value in two positions makes `next` ambiguous). One
value space may carry several cycles, and one alternative may be a stop
on more than one of them.

**Navigating a cycle** — four calls, usable in any `transform`
expression:

| Call | Answers |
|---|---|
| `cycle_has(c, cur)` | is `cur` a stop that is currently present |
| `cycle_first(c, cur)` | the first present stop, or `cur` when none is |
| `cycle_next(c, cur)` | the next present stop after `cur`, wrapping |
| `cycle_prev(c, cur)` | the previous present stop, wrapping |

The boundary rules are decided once, in
`sce-build/src/forge/cycle_expand.rs`, and hold for every target:

- **Nothing present.** `cycle_first` answers the `cur` it was given.
  That is why it takes one: naming the first *declared* stop instead
  would be the primitive claiming a presence the document's own
  condition denies.
- **The cursor is not a stop.** `cycle_next` / `cycle_prev` answer it
  unchanged. Walking the cycle is the only thing they do, and "not on
  the cycle" is not a walk. Snapping to the first stop is a defensible
  rule — the surveyed specification states exactly that one — which is
  precisely why it belongs in the document, written with `cycle_has`;
  folded into the primitive it would vanish from the document and the
  specification's sentence would have nothing to read against. Standing
  still is also the louder failure: a document that forgets the rule
  gets a cursor that sticks rather than one that silently jumps.
- **A cursor on an absent stop still navigates from its position.**
  `cycle_has` reports the absence; what to do about it is the
  document's call.

⚠ **These are expanded, not lowered.** The four calls are rewritten into
ordinary conditional expressions once, before any backend sees the
document, because nothing about walking a declared list differs per
language — unlike `round`, whose halfway rule genuinely does. One
rewrite instead of six emitter arms, and a seventh backend inherits it.

⚠⚠ **On Go they are exactly as portable as any conditional.** Go has no
conditional expression, so its emitter lowers `c ? a : b` to a typed,
immediately invoked function literal, which evaluates only the chosen
branch as the other backends do. It refuses a conditional only when it
cannot name the literal's result type — neither the slot the value flows
into nor the branches are typed (`expression/go-ternary-unsupported`).
The cycle surface is exactly as portable as the rest of the expression
language, no more and no less.

⚠⚠⚠ **`cycle_next` expands to O(n²) terms** — the expression language
has no way to bind the cursor's position once and reuse it. At the arity
this was built for (seven stops, 49 terms) that is fine; the escape
hatch, if it ever is not, is a generated helper function per cycle,
which is O(n) with a local.

### §2.3 Context objects — `<sce:context>`

Per-kind context objects carrying stateful scratch data. Rules:

- The element is matched by NAMESPACE, not by prefix: it must be
  `context` in `http://sce.dev/ext`, which a document declares as
  `<scxml … xmlns:sce="http://sce.dev/ext">`. Stated here because the
  failure is silent in the worst way — a declaration under any other URI
  is not an `sce:context` element to the parser, so a `cpp:` guard
  naming objects reports *"references objects but no `<sce:context>`
  declarations found"*, the identical diagnostic to declaring none at
  all. The message cannot separate absent from present-under-the-wrong-key,
  and a reader who trusts it goes looking for a missing element that is
  sitting in front of them.
- The `id` is unique across all context objects in the document
  (`validation/duplicate-context-object`).
- The `id` does not collide with a type alias the C++ codegen emits
  on the generated state-machine class. At HEAD the reserved set is
  `{ policy }` — comparison is case-insensitive because Jinja2's
  `capitalize` filter maps `policy`, `Policy`, and `POLICY` to the
  same `PolicyType` alias (`validation/reserved-context-id`). The
  set is not maintained by hand: `RESERVED_CONTEXT_IDS` in
  `sce-build/src/parser.rs` is a `LazyLock` that scans
  `tools/codegen/templates/state_machine.jinja2` for literal
  `using {Id}Type =` aliases at first access. Adding a new class-
  scope alias to the template therefore extends the reserved set
  automatically — no parallel const to update, and no drift window
  between template and parser.
- Kinds that require a context object (e.g. Validator for history
  tracking) reject documents that omit it
  (`validation/missing-context`).

### §2.4 Cross-file composition — `<sce:import>`

Imports a standalone SCXML document that declares a non-Statechart
kind, for use in an outer statechart via `<invoke>` or inline via
`<data>`. Required attribute:

- `src` — filesystem path to the imported SCXML file (resolved
  relative to the importing file). The path must resolve
  (`import/file-not-found`) and parse (`import/not-forge`) to a
  document with a recognised `sce:kind`.

Optional attribute:

- `kind` — if present, the importer asserts the imported document's
  `sce:kind` matches. Mismatches are rejected as
  `import/kind-mismatch`.

Circular imports across the manifest graph are rejected as
`manifest/circular-dependency`. The record names one cycle, its
documents alone in import order (`a.scxml → b.scxml → a.scxml`, begun
at the least path), not every document that imports into it; it stands
on the import that leaves the cycle's first document, `actual` being
that import's `src`, and each other import on the cycle is an
`also-refused` site (SCE_ERROR_CONTRACT §2.4).

The documents built together — every input of one `orchestrate` run, or
of one `check` over a document set — share one namespace. With
`--with-imports` the set is grown by every document its inputs reach (the
walk `generate --with-imports` makes), each once, so a document named and
reached, or named twice, is one input. Two of them
declaring the same name are rejected as
`manifest/duplicate-document-name`, whatever their kinds: a reference
by name would have two answers, and each document's generated symbols
derive from its name. The record is located at the later input and
names the earlier one as a `related` site. Two inputs whose generated
artifacts land on the same path — which distinct names do not rule
out, since each kind derives its file names by its own rule (a
statechart `machine` and a forge document `machine_sm` both write
`machine_sm.rs`) — are rejected as `manifest/artifact-path-collision`
rather than one overwriting the other.

A statechart's document name is its file stem, not its `name`
attribute, so two statecharts sharing a file name in different
directories are one name declared twice.

Every name a backend writes for a statechart's machine (its files, its
module, package or namespace, its types and symbols, and the name a
parent starts it by) spells that stem as an identifier, by the rule a
forge document's artifacts already follow (`filters::to_snake_case`:
a hyphen or a dot becomes an underscore, a capital after a lower-case
letter or a digit opens a word, and every letter is written in lower
case). `job-tester.scxml` is the
machine `job_tester`: `job_tester_sm.rs`, `job_tester_sm.h` with
`namespace SCE::Generated::job_tester`, the Python module
`job_tester_sm`, as `bounded-collection.scxml` writes
`bounded_collection.rs`. A stem already in lower snake case is written
unchanged. The spelling is made once, where the parser names the model
(`model::statechart_machine_name`), and every name above derives from
the model's. A build that declares the machine's files before it runs
the generator reads the name from the generator's plan
(`sce-codegen --plan --plan-machines`, `cmake/SCECodegenPlan.cmake`)
rather than spelling the stem itself. The file keeps the stem as written: a parent's
`<invoke src="job-tester.scxml">` reads that file and starts the
machine `job_tester`, a run stages a child document under its own file
name, a `deploy.yaml` `source:` of `job-tester.scxml` is found by the
machine it names, and a diagnostic names the path the caller gave. Two
statecharts whose stems spell one identifier (`job-tester` and
`job_tester`) are one name declared twice. A stem the spelling leaves
no identifier, one that starts with a digit, is written as spelled,
as a forge document's is, and the target's compiler is what refuses
it.

An import the document never names — no `enum:<alias>` type, no
expression reading `<alias>`, no structural reference such as a codec
body — is still resolved and checked by every rule above, but the
generated code does not depend on it: no backend emits an include or
import for it. Go refuses an unused import outright, and the backends
must agree on what a document depends on, so the question is answered
once for all of them (`sce-build/src/forge/import_use.rs`).

A procedure or a validator that imports a kind that keeps state (a
codec, a filter) holds one unit of it, as a member under the prefix a
statechart's variable is held under on the same backend (docs/adr/0213,
D10): `v_<snake_case alias>` in Rust, C++, C11 and Python,
`v<PascalCase alias>` in Kotlin, Go and Swift. No member the generated
type has for itself is spelled in that prefix, so an alias may be any
name: `doneData`, `service_handler` and `validate` are aliases like
`frame`. In a procedure the alias is one of its members with its data
and helpers, so an alias and a datum a fold spells alike are refused
(§2.14.2). A host that named the unit by its alias reads it by a reader
of that name: `sm.frame()` on Rust (`&mut` of the unit), the property
`sm.frame` on Python, `v.Frame()` on a Go validator. The reader is not
written under a name the type has for something else (a function of
the Rust struct, a name of the Python class, the Go validator's
`Validate`). A C++ and a C11 validator are a `struct` and a state the
host declares, and the unit is their member `v_<snake_case alias>`.
Elsewhere the unit is private to the generated type.

**Name references between documents must resolve.** `<sce:import>` is
the path-based route; a `sce:kind="link"` document also names sibling
documents by *name*, and those names are joined against the build:

- `<sce:framer ref>` names a `sce:kind="codec"` document
  (`link/framer-ref-not-declared` when it names none).
- `<sce:rx-pool ref>`, `<sce:tx-pool ref>` and `<sce:stage-pool ref>`
  name a `sce:kind="buffer-pool"` document
  (`link/pool-ref-not-declared`).

A ref resolves either way it can be spelled: the named document may be
one of the build's inputs, or an `<sce:import>` alias of the matching
kind on the link document itself. Both diagnostics carry the reachable
names of that kind as `Fix::ReplaceOneOf` candidates.

These joins fire from the multi-document entry points — `orchestrate`
and `check` over a document set — and not from a single-document
`generate`, which is handed one file and cannot tell a name declared
elsewhere in the build from one declared nowhere. The distinction is
load-bearing rather than lenient: downstream checks that follow these
refs (`link/pool-slot-smaller-than-framer-max`, the deploy-time
burst-absorption and reassembly validators) skip the link when a ref
does not resolve, which is right for a partial topology and would
otherwise let a misspelt ref switch them off silently.

### §2.5 Communication patterns — `sce:pattern`

For distributed deployments under `--deploy`, the `sce:pattern`
attribute on `<send>` declares the communication pattern the send
follows. The enum carries seven variants defined in
`sce-build/src/mesh/pattern.rs` (source of truth):

```
FireForget   Request   Reply   Notify   Subscribe   Publish   Field
```

Per-transport capability tables constrain which patterns each
transport (`local`, `shm`, `someip`, `zenoh_keyexpr`) can realise
(`mesh/topology-pattern-capability-violation`). **Realization status:**
at HEAD only `FireForget` is fully realized end-to-end across all
transports; the remaining six patterns have partial codegen and are
tracked in `mesh_pattern_realization_gap.md`. Documents using
non-`FireForget` patterns are accepted by the validator (they match the
enum) but may generate code that panics or under-realises the
pattern semantics. Treat non-`FireForget` patterns as **experimental**
until the pattern-realization session lands.

### §2.6 Mesh-RPC invoke — `<invoke type="sce:mesh-rpc">`

Explicit extension for RPC-style cross-machine invokes under
`--deploy`. Documented in `SCE_MESH.md` §9.5. It is realized end to end by
the router the build generates for the deployment on C++, and on every other
generated backend by the router the host registers (§9.5, "Backend coverage —
two routes, one per backend"); the Interpreter has no Mesh route and answers
`error.execution`, as it does for any invoke type it does not run. Under
`datamodel="sce-static"` the request's `<param>`s and its `srcexpr` are typed
expressions over the machine's fields (§2.15, "Params"; docs/adr/0005,
decisions 5 and 7).
Acceptance is conditional on the deploy topology resolving both ends
of the RPC pair (`mesh/topology-receiver-not-declared`,
`mesh/topology-unresolved-targets`).

### §2.7 XInclude composition — `<xi:include>`

Multi-file SCXML composition via W3C XInclude (namespace
`http://www.w3.org/2001/XInclude`) is processed at parse time so
the AOT code generator consumes the same effective document as
the C++ runtime (`PugiXMLDocument::processXInclude`). Accepted
shape:

```xml
<scxml xmlns:xi="http://www.w3.org/2001/XInclude">
  <xi:include href="guards.xml"/>
</scxml>
```

Semantics match the minimal subset the runtime implements: the
children of the included document's root element are spliced
in place of the `<xi:include>` node — the root element itself
is discarded, so authors bundle N top-level fragments under any
XML wrapper (e.g. `<fragment>…</fragment>`) without affecting
SCXML validity, and a single `<xi:include>` composes them all.
`href` resolves absolute-first, then relative to the including
file, then against any operator-configured include directories
(the repeatable `--include-dir` / `-I` flag, in declaration
order), then relative to the current working directory; recursion
is bounded by a documented depth limit (mirrored from the
runtime), and cycles are detected. The include-directory search
path lets a fragment be referenced by bare name independent of
the including file's directory depth; the C++ runtime mirrors the
same precedence via `PugiXMLDocument::setIncludeDirs`.

Unsupported W3C XInclude features are rejected explicitly rather
than silently ignored — accepting them at build time would
produce state machines diverging from runtime parse:

- `parse="text"` — `xml/xinclude-unsupported`.
- `xpointer=` — `xml/xinclude-unsupported`.
- `<xi:fallback>` — `xml/xinclude-unsupported`.
- Inclusion of the root element itself — a fragment whose root holds
  no element and no text beyond XML whitespace, so the children rule
  would splice nothing where W3C XInclude would include the root —
  `xml/xinclude-unsupported`, naming the root. Wrap the element in a
  container: `<fragment><data id="x"/></fragment>`.

Rejections the AOT pipeline hard-errors on (the C++ runtime
warns-and-skips the same inputs; matching behaviour at
build-time is preferable to silent divergence): missing or empty
`href` (`xml/xinclude-missing-href`, fixable), unresolvable
`href` (`xml/xinclude-not-found`), filesystem read failures
(`xml/xinclude-read-error`), cycles (`xml/xinclude-cycle`),
depth overflow (`xml/xinclude-too-deep`), and malformed
included files (`xml/xinclude-malformed`).

### §2.8 Deploy manifest (`deploy.yaml`)

Accepted when `--deploy <path>` is passed. Schema is enforced by
serde with `deny_unknown_fields` (`mesh/deploy-parse` on unknown
keys). Only `version: 1` is accepted
(`mesh/deploy-unsupported-version`); machine names are globally unique
across all devices (`mesh/deploy-duplicate-machine`). The
`transports:` block is device-level; `bindings:` is per-target
(see `mesh_phase3_patterns.md`). External event/group/field catalogues
referenced from `bindings:` follow the rules in §2.5 and must resolve
in full (`mesh/external-unresolved-names`).

- Amended by: ADR 0113 (D1, D2, D4, D6 and D7): `instances: open` and
  `members:` on a machine entry, and an instance's origin as a target, below;
  their codes (`mesh/deploy-invalid-instances`, `mesh/deploy-invalid-members`,
  `mesh/topology-open-machine-named-literally`,
  `mesh/codegen-open-instances-unsupported`) are in the appendix.
- Amended by: ADR 0181 (D2, D8 and D10): an open machine itself is generated
  for C++ as well, an instance under `receipt: transport`; every other machine
  of a deployment that declares one stays Rust's, below. No code is added.

What a client may cost a server is bounded by keys of its own (amended
by ADR 0109, decisions D1 and D2): a machine's `sessions:` takes
`max_live` (default 100000) and `max_inbox` (default 64), each at least
1 (`mesh/deploy-invalid-sessions`), and the accepting side of an
`https` binding takes `max_clients` (100000), `max_response_bytes`
(its `max_body_bytes`), `rate:` (`none`, or the limiters `address`,
`client`, `failed_auth` and `new_names`, each `{ interval_ms, burst }`
or `none`, and `max_tracked`) and `trusted_proxies` (CIDR blocks), each
checked by value and by side (`mesh/topology-invalid-binding-field`).
SCE_MESH.md sections 14.4 and 22 give their meaning and defaults. A
machine's `sessions:` also takes `commit_delay_us` (amended by ADR 0109,
decision D15): how long the pool's committer waits before it takes a
batch, default 0, at most 100000 (`mesh/deploy-invalid-sessions`). A
machine that follows journals takes `position_from` too (amended by
ADR 0116, decision D5): `data.<field>`, a field other than the key's
that a request declares as a `uint64` or an `optional<uint64>`, the
position of the journals the pool follows its session must have read
before it takes the request (`mesh/deploy-invalid-sessions`).
SCE_MESH.md section 14.4 gives its meaning.

What proves an `https` exchange end to end is declared by keys of the
binding too (amended by ADR 0109, decision D9): the accepting side takes
`sign` (the id of a `sign` key of the server's host, every `200` signed
with it) and, beside `authenticator: key`, `max_skew_ms` (default
300000); the dialing side takes `verify` (the name of a trust set of the
client's host, every `200` verified under it); and `authenticator` takes
`key`. Each name is 1 to 64 bytes and the skew a positive integer that
fits 32 bits, each checked by value and by side
(`mesh/topology-invalid-binding-field`). SCE_MESH.md section 22.9 gives
their meaning. Beside `authenticator: key` the accepting side takes
`fresh_ms` too (amended by ADR 0117, decision D4), the freshness step a
request signs a value of: a positive integer that fits 32 bits, read on
the binding of an open machine alone, where it is required
(`mesh/deploy-invalid-instances`) and with no default, and refused on
any other binding (`mesh/topology-invalid-binding-field`).

What a deployment keeps across a crash is declared by the keys of
SCE_MESH.md section 10.11 (amended by ADR 0109, decision D10): a
machine takes `persistence: checkpoint` and a `receipt: { window,
retry_ms }` block, and a binding takes `receipt: transport` (the
default) or `receipt: durable`; the accepting side of an `https`
binding takes `retain_ms` (default 2592000000, thirty days), read only
under `receipt: durable` and at least the binding's `absence_ms`
(`mesh/topology-invalid-binding-field`). A block with a field below 1,
or on a machine with no durable binding, is refused
(`mesh/deploy-invalid-receipt`); a durable binding one of whose
machines is not checkpointed (by `persistence: checkpoint`, by being a
keyed pool, or by the tree of a machine that is) is refused naming that
machine (`mesh/deploy-receipt-without-persistence`); a machine that
asks for either generated for a backend other than Rust is refused by
name (`mesh/codegen-durable-receipt-unsupported`); and
`persistence: checkpoint` on a document that saves nothing is refused
(`mesh/codegen-persistence-without-saved-state`).

A machine takes `instances: open`, the one value of the key (docs/adr/0113,
D1): any number of copies of it run, each an instance. It is refused, as
`mesh/deploy-invalid-instances`, beside `sessions:`, `server:` or
`invoked_by:`, on a machine another names in `invoked_by:`, in a
`partitions:` entry, with a causal binding, and where a binding of the
machine, or to it, is on a transport that serves no open machine (every one
but `https`) or is dialed by the other side. A document that names it by a
literal `<send target="#m">` or `<invoke type="sce:mesh-rpc" src="#m">` is
refused when its machine is generated
(`mesh/topology-open-machine-named-literally`): an instance is addressed by
the origin its event carried, `<send targetexpr="_event.origin">`. A
deployment that declares one is generated for Rust. For C++ the open machine
itself is generated, as the dialing side of an instance under
`receipt: transport` (docs/adr/0181, D2 and D8), and every other machine of
the deployment, its server among them, is refused by name, as each of its
machines is on every other backend
(`mesh/codegen-open-instances-unsupported`). A C++ instance under
`receipt: durable` or `persistence: checkpoint` is refused as every C++
machine under them is (`mesh/codegen-durable-receipt-unsupported`).

A machine whose document reads the person an instance acts for (`<scxml sce:principal>`,
§2.15; docs/adr/0116, D10) is generated with its deployment only where a person is
proved: bound to at least one open machine, each such binding under the `key`
authenticator (every other proves no key a proof of a person is bound to), with `sign:` on
the server's side and `verify:` on the instances', and under `receipt: durable` (an event
is told the person of the incarnation it was taken in under, which only an instance's
completion records judge, docs/adr/0113, D5); each missing is refused naming the binding
(`mesh/codegen-principal-unproved`). The same predicate says where a machine holds the person
its events and runs are said for: one bound where a person is proved holds it whether or not
its document reads one, and its journal entries and host-run invocations are recorded as made
for that person (docs/adr/0116, D7 and decision 3 of "Decided while making a person cost
nothing where none is read"); a `no_std` Rust build of it is refused by name
(`generate/unsupported-feature`).

An open machine declares the terms a server holds its instances to,
`members: { lease_ms, provisional_ms, max_instances }` (docs/adr/0113, D4
and D6), none of which has a default: a member a session kept a message of
lives `lease_ms` past its last exchange, one no session kept yet, and an offer,
`provisional_ms`, and at most `max_instances` stand at once. An open machine
without the section is refused as `mesh/deploy-invalid-instances`; a field
below 1, a `provisional_ms` longer than `lease_ms`, or the section on a
machine that runs once, as `mesh/deploy-invalid-members`. An instance's
origin, `mesh://<machine>/<instance>`, is a Mesh target on the Rust lane, as
`#peer` is, whether a `targetexpr` computes it or a `target` writes it; every
other backend refuses a document that writes one, by its backend's name
(`generate/unsupported-feature`), and its runtime refuses a computed one as a
target it cannot address.

- Amended by: ADR 0114 (D1, D2, D4 and D6, steps 3 and 4 of its order of work):
  `journal:`, `follows:` and `streams:`, with their refusals, and what a session
  of a machine that follows a journal is handed.
- Amended by: ADR 0114 (D4, amended 2026-11-28): `sessions: { key_from: none }`,
  a follower that keeps one session.

The event journal (docs/adr/0114) is declared by three keys. A machine takes
`journal: true` (D1): its sessions keep a journal of the facts their document
says with `<send type="sce:journal">` (§2.15). A machine takes `follows:`, a
list of names (D4): each a machine of the deployment that keeps a journal, or
an observed stream, whose entries the pool delivers in order to the session
`sessions.key_from` names for each, or, when `key_from` is `none`, to the one
session the pool keeps, whose key is the empty key and which every input the pool
takes is for (D4, amended 2026-11-28). The deployment takes `streams:` (D6),
observed streams by name, each with `schemas:`, the paths of the event schema
documents its entries are records of. Refused, as
`mesh/deploy-invalid-journal`: `journal: true` or `follows:` on a machine
that declares no `sessions:`; `follows:` on a pool whose `key_from` is
`client`, since an entry comes on no client's link (one whose `key_from` is
`none` is accepted); a machine that follows
itself, whose own entries would take effect twice; a name followed twice, one
that is neither a machine nor a stream, a machine that keeps no journal, and a
machine of another device, whose journal is in a store no process of this one
opens; a stream whose name is not a letter followed by letters, digits, `_` or
`-`, or is a machine's, and one that names no schema, one twice, or one by an
empty or absolute path. A machine that keeps or follows a journal is a keyed
pool, which only the Rust host core serves
(`mesh/codegen-keyed-pool-unsupported`; a pool a C11 host or a Rust one
generated `--no-std` keeps in storage it lends keeps and follows no journal,
docs/adr/0113, D7 as amended on 2026-12-05). Where the machine is generated with its
deployment, the documents are read: a document that says facts on a machine that
declares no `journal: true`, `journal: true` on one whose document says none, and
a value held to the journal's facts written on an event that is no entry the
machine says or follows, a machine that follows a journal whose document has a
top-level `<final>` (a session keeps the position it took in of each journal in its
checkpoint, which a session that ends takes with it, so an entry handed again after
its end would take effect twice), and a followed entry whose record has no
deterministic CBOR are refused (`mesh/codegen-journal-mismatch`), the held value
placed on the transition and the ending on the `<final>` in the machine's
document; the events
of the entries a machine follows (a followed machine's facts, the events of a
stream's schemas, each of which must be an event schema,
`mesh/topology-receiver-source-parse` otherwise) key its sessions as its requests
do, each schema the document imports declaring the `key_from` field as a key
(`mesh/deploy-sessions-key-not-in-request`), so a pool that serves no request
and follows a journal is a view of it. A pool whose `key_from` is `none` reads no
field of them, and a followed entry whose schema its document does not import is
refused (`mesh/deploy-invalid-sessions`), since nothing says the record it is read
by.

The Rust host core hands each entry of a followed journal, in the order of its
positions, to the session its `key_from` field names, or to the one session of a
pool whose `key_from` is `none`, as an external event of the
entry's event whose data is the entry's record; its `_event.origintype` is
`sce:journal` and its `_event.origin` is `journal://<machine>/<key>/<position>`
(`journal://<machine>//<position>` for the one session of a machine that keeps
one, its key empty), or `journal://<stream>/<position>` for an observed stream. The session keeps the
position it took in of each journal in its checkpoint and drops a repeat, so each
entry takes effect once (SCE_MESH.md §14.4, "Keyed session pool"). A follower
and the machines it follows keep their sessions in one store, a session being its
machine and its key (docs/adr/0114, D2).

#### §2.8.1 `variant_defaults:` (RFC variant-default-overlay Atomic A)

Optional top-level map carrying per-codec default-arm overrides for
`<sce:variant>` peek-byte dispatch. Wire-spec invariants (bit
positions and `<sce:flag value=...>` MID constants) stay in the
SCXML — they are shared by every consumer. The *choice* of which
arm a freshly-constructed `Default::default()` dispatches to is
per-consumer convention and lives here instead:

```yaml
variant_defaults:
  codec_zenoh_request: 0x03    # client convention: query is the default
  codec_zenoh_response: 0x04   # reply is the default response body
```

Resolution order at codegen time:
1. If `variant_defaults` names the codec, the overlay value selects
   the default arm. `<sce:arm value="V"/>` matching `V == overlay
   value` becomes the Default-trait body; all peer arms have any
   SCXML-side `default="true"` marker cleared.
2. Otherwise the SCXML's own `<sce:arm default="true"/>` marker
   selects the default arm (legacy Atomic α-γ path, unchanged).
3. Otherwise `codec/variant-no-default-arm` fires at the cross-doc
   gate (§5.B Atomic γ-3 contract).

Overlay entries naming a value that no `<sce:arm value=...>`
declares fire `codec/variant-default-overlay-arm-not-declared`;
the `Fix::ReplaceOneOf` candidate set is the codec's declared
arm values (sorted, hex-formatted). An entry naming an arm that
names a build feature (`<sce:arm feature=...>`, docs/adr/0072)
fires `codec/variant-feature-on-required-arm`: the default arm is
held by every build.

Backward-compat: deploy paths that omit `variant_defaults` (or
omit a specific codec entry) preserve the SCXML's existing
`default="true"` markers byte-identically. The 107 existing
`compile_forge_with_imports` call sites (no deploy) are unaffected.

#### §2.8.2 `<sce:variant-dispatch>` import-site dispatch (RFC §5.B B5-ν inversion)

B5-ν inversion places dispatch ownership at the composition root:
the parent codec declares — at its `<sce:import>` site — which of
its own flags drives an imported variant codec's arm selection.
The leaf codec describes only its body (variant arms + their wire
shapes); it carries no `tag=` attribute and no
`<sce:requires-parent-flags>` block for B5-ν purposes.

```xml
<!-- Leaf: pure body, no parent reference -->
<scxml sce:kind="codec" name="codec_zenoh_keyexpr">
  <datamodel>
    <sce:variant>
      <sce:arm value="0x00" type="codec_keyexpr_nonlocal" default="true"/>
      <sce:arm value="0x01" type="codec_keyexpr_local"/>
    </sce:variant>
  </datamodel>
</scxml>

<!-- Parent declares dispatch at the import site -->
<scxml sce:kind="codec" name="codec_zenoh_push">
  <sce:import src="codec_zenoh_keyexpr.scxml" kind="codec" as="key">
    <sce:variant-dispatch flag="header.M"/>
  </sce:import>
  <datamodel>
    <sce:flags id="header" sce:type="uint8">
      <sce:flag name="mid" bit="0" width="5" value="0x1d"/>
      <sce:flag name="M" bit="6"/>
    </sce:flags>
    <sce:embed id="key" type="key" sce:byte="1"/>
  </datamodel>
</scxml>
```

The leaf's decode signature gains a `tag: u8` parameter; the leaf
matches `tag` directly to pick the arm. Encode is unchanged — the
active arm is the language-level enum discriminant. The parent's
decode extracts the dispatch tag from its own flag carrier
(`(carrier >> bit) & mask`) and passes it to the leaf. The parent's
encode pre-computes the carrier's bit value from the embedded
variant's active arm and ORs it into the carrier before emitting
the carrier bytes.

Parents importing a variant codec **without** `<sce:variant-dispatch>`
fall back to the leaf's `<sce:arm default="true"/>` arm as the
construction-time tag input (Q-D-3 (a)). This is the case when arm
bodies happen to be wire-distinguishable by other means, or when the
author selects the arm at construction.

Cross-doc constraints (parent-local validator):

- `<sce:variant-dispatch flag="X.Y"/>` must resolve against the
  parent's own fields — both the carrier `X` and the flag `Y` must
  exist on the parent →
  `codec/variant-dispatch-flag-not-resolved`
  (`Fix::ReplaceOneOf` candidates = available carriers / flags).
- The named flag's `width` must fit the imported variant's arm count →
  `codec/variant-dispatch-bit-width-mismatch`.
- A parent without `<sce:variant-dispatch>` importing a variant codec
  without a `default="true"` arm cannot resolve the dispatch tag →
  `codec/variant-dispatch-arms-not-distinguishable-without-default`.
- The named flag must not carry a static `<sce:flag value="V"/>`
  constant (the bit is derived, not constant) →
  `codec/variant-dispatch-flag-has-static-value`.
- The flag carrier field must precede the embed field in the parent's
  `<datamodel>` declaration order →
  `codec/variant-dispatch-carrier-after-embed`.

Multi-bit dispatch: B5-ν inversion preserves B5-β's bit-range width
semantics. A `flag="X.Y"` form on a 3-bit flag dispatches over 8
arm values.

#### §2.8.3 An arm compiled under a build feature (docs/adr/0072)

`<sce:arm feature="<name>">` names a build feature the arm is compiled
under, in Cargo's kebab case (`[a-z][a-z0-9-]*`). A build with the
feature on holds the arm; a build with it off has no such arm, and its
decode refuses the arm's tag. The feature is on by default.

"This build does not take that body" and "a tag this document does not
know" are different facts: the catch-all `<sce:default>` keeps the
second, and a frame of a left-out arm is refused rather than read as the
catch-all's body, which would misread it without an error (a
`<sce:flag value=...>` constant is the value a body's `Default` holds and
is not checked on decode; a constant every frame holds, which a decode
refuses any other value of, is `fixed`, SCE_FORGE.md §4.6 and
docs/adr/0100 §3). Because the refusal keeps the decode total, a
gated arm needs no catch-all.

```xml
<sce:variant tag="peek.mid">
  <sce:peek-byte id="peek" sce:type="uint8">
    <sce:flag name="mid" bit="0" width="5"/>
  </sce:peek-byte>
  <sce:arm value="0x01" type="msg_put" feature="request-put-del"/>
  <sce:arm value="0x02" type="msg_del" feature="request-put-del"/>
  <sce:arm value="0x03" type="query" default="true"/>
  <sce:default type="query"/>
</sce:variant>
```

How each backend leaves the arm out:

| Backend | A build without the feature |
|---|---|
| Rust | every item naming the arm carries `#[cfg(feature = "<name>")]`: the variant of each variant enum, each match arm, the source interface's type parameter and the imports only the arm uses; the decode's match on the tag holds, under `#[cfg(not(feature = "<name>"))]`, an arm that returns `CodecError::VariantArmNotBuilt` for the arm's tag; the crate that compiles the codec declares the feature, on by default |
| C | the arm's kind constant, union member and switch cases sit inside `#if SCE_FEATURE_<NAME>` (upper case, `-` as `_`), which the header defines to 1 unless the build defined it; a build defines it to 0, and the decode's case for the arm's tag returns `SCE_FORGE_CODEC_VARIANT_ARM_NOT_BUILT` in the `#else` branch |
| C++ | as in C, with the same macro: the arm's alternative in the `std::variant` and its decode and encode branches sit inside `#if SCE_FEATURE_<NAME>`; the alternatives of such a variant are named by type (`std::in_place_type_t`, `std::get_if`) and a parent's carrier bits count the embedded body's index per build, so no index moves; the decode's case for the arm's tag answers `CodecError::VariantArmNotBuilt` in the `#else` branch |
| Go, Kotlin, Python | the arm is kept in every build, which is the feature on |

The attribute is refused where every build must hold the arm:

- on the `default="true"` arm, which the codec's `Default` value is built
  from, and on the arm a deploy `variant_defaults` entry chooses →
  `codec/variant-feature-on-required-arm`;
- on `<sce:default>`, which stands for every tag the document does not
  name, and with a name outside the grammar: the XSD declares neither and
  refuses them first (`xml/schema-validation`); a build without the
  grammar (the `xsd` feature off, as the browser build) is refused by the
  parser with `codec/variant-feature-on-required-arm` and
  `validation/attribute-rule-violated`.

The Rust generator also refuses a variant in which every arm whose body
borrows from the frame names a feature: a build without the feature
would declare a lifetime its variant enum does not use.

#### §2.8.4 A machine's configuration: `config:` and `config_file:` (docs/adr/0109, D12)

A machine entry gives the values its document declares the deployment supplies
(§2.15, "A value the deployment supplies"), in one of two places:

```yaml
topology:
  host:
    machines:
      calendar:
        source: calendar.scxml
        config:
          limits: { max_rows: 200, label: main }
          hosts: [a.example, b.example]
      reminder:
        source: reminder.scxml
        config_file: /etc/reminder/config.json
```

`config:` maps each value's `<data>` id to its value, written as YAML. It is checked
against the machine's document when the machine is generated with the deployment
(`generate --deploy`): a value the document declares and `config:` leaves out, and an
entry that writes neither key for a machine that declares one, is
`mesh/deploy-config-missing`; a key the document declares no value of is
`mesh/deploy-config-unknown`, its fix a `replace_one_of` among the values the document
declares and `config:` does not give yet (none when every one is given); a value that
is no value of its type by the type's payload schema (docs/adr/0087, section 1: every
bound held, an integer in its type's range, a 64-bit one written as a YAML integer or as
the text of its digits, a byte string as the text of its bytes, an enum value by its
variant's name, a record by every field it declares and no other key, an absent
optional value written `null`) is `mesh/deploy-config-invalid`, its `actual` the key
and the strict RFC 6901 pointer of the place (`config/limits/max_rows`). What is
accepted is written beside the machine as `<machine>.config.json`: one JSON object of
the values by id, in declaration order, each record's fields in the order its schema
declares them, the text the machine's `<Machine>Deployment::read` reads.

`config_file:` names a file the host reads at start and hands to the same reader, which
holds it to the lift's refusals (docs/adr/0087, section 2.3): a file that does not read
leaves the host the refusal, which names the place and the code, and no machine. The
build cannot see the file; it refuses a `config_file:` of a machine whose document
declares no value (`mesh/deploy-config-invalid`). A machine writes at most one of the
two, and a `config_file:` names a path: both, or an empty path, is
`mesh/deploy-config-invalid` where the deployment is read. The build's manifest lists
each value with its type (`surface.deployment`). A changed configuration takes effect at
the machine's next start; a saved state holds none of it.

### §2.9 Composition extensions — `<sce:template>`

`<sce:template>` / `<sce:use>` / `<sce:param>` add parameterised XML
composition adjacent to XInclude (§2.7). XInclude handles
byte-identical reuse; `sce:template` handles fragments that differ by
a small closed set of constants. Both paths expand templates: the
AOT pipeline in sce-build (`crate::template::expand`) per RFC §6.5
Phase A, and the C++ Interpreter runtime in
`SCE::PugiXMLDocument::processSceTemplate` per RFC §3 Phase B M5 —
documents produced by each path are byte-equivalent after
canonicalisation, pinned by the CTest harness under
`tests/w3c_phase_b_parity/`. Each failure mode raises a typed
`SCE::parsing::Template<Variant>` subtype agreeing 1:1 with the Rust
`xml/template-*` DiagnosticCode set (pinned by
`cpp_template_subtypes_match_rust_diagnostic_codes`).

Expansion semantics (RFC §3):

- A template declaration is a standalone XML file whose root is
  `<sce:template name="...">`. Children `<sce:param name="..."
  required="true"|default="...">` declare parameters; remaining
  children form the template body.
- `<sce:use template="relative/path.xml" ...>` at the call site
  resolves the template file with XInclude precedence
  (absolute-first, then base-directory, then operator-configured
  include directories via `--include-dir` / `-I`, then cwd), binds
  every non-reserved attribute as a parameter value, and splices
  the rendered body in place of the `<sce:use>` node. Attributes
  named `template` are reserved. With an include directory on the
  search path a case file can reference a shared template by bare
  name (`template="guard.sce-template.xml"`) instead of a
  depth-coupled relative path.
- `{$name}` tokens inside the template body (attribute values and
  text nodes) are replaced by the parameter's bound string in a
  single lexical pass. Substitution does not cascade — a bound
  value that itself contains `{$other}` is emitted verbatim.
- Nesting is bounded by `MAX_TEMPLATE_DEPTH = 10` (mirrors
  XInclude). Cycles are detected via the same path-stack mechanism.

Rejections the AOT pipeline hard-errors on: unresolvable template
path (`xml/template-not-found`), filesystem read failures
(`xml/template-read-error`, Diagnostic-only), malformed template
file or malformed `<sce:param>` declaration
(`xml/template-malformed`), `<sce:use>` missing the required
`template` attribute (`xml/template-missing-attribute`, fixable),
omitted `required="true"` parameter
(`xml/template-missing-param`, fixable), unknown attribute on
`<sce:use>` (`xml/template-unknown-param`), cycles
(`xml/template-cycle`), and depth overflow
(`xml/template-too-deep`).

Those eight name ways expansion can fail. Expansion *not having been
attempted* is named separately by `xml/preprocessor-not-run`, raised
when a `<sce:use>` or `<xi:include>` survives into parsing. Both
pipelines hold the precondition: the file-based entries
(`SCXMLParser::parse_file`, `compile_forge_file`) run the expander
themselves, but the in-memory entries take already-read content, so a
caller that drives the pipeline itself can hand them unexpanded bytes.
Both parsers then select children by tag name with no else-branch and
skip the directive in silence. In a `lookup` with `sce:default` that
turns a dropped row into a plausible answer rather than a visible
failure; in a statechart it drops whole states from a model that
reports no error.

The check cannot live in the XSD. `<sce:use>` is a declared element
whose containers are `xs:any processContents="lax"`, so the schema
calls an unexpanded document valid by construction — and it must keep
doing so, since template authoring and editor integrations both work
on documents that have not been expanded yet. Only the document tree
can tell "not yet expanded" from "not expandable".

Post-expansion diagnostic attribution (RFC §6.3 Q3 depth-1 rule, as
implemented by `crate::position_map::Origin::CallSite` and
`Origin::File` emitted during `template::expand`):

- When a diagnostic fires in bytes produced by `{$param}`
  substitution, `location.{file, row, col}` points at the offending
  `<sce:use>` element in the **caller document** — the call site
  that supplied the parameter bindings (attributes on `<sce:use>`,
  per the XSD in `schemas/sce-forge-ext.xsd`). Column precision
  inside the substituted value is deliberately collapsed (every
  byte of every substituted region shares the same single (row,
  col) — the `<sce:use>`'s element position).
- When a diagnostic fires in template-body bytes (regions copied
  1:1 from the template file during expansion, i.e. not produced
  by `{$param}` substitution), `location.{file, row, col}` points
  at the template file's own (row, col). This lets template authors
  navigate to the body they wrote rather than to a caller that did
  nothing wrong.

Other XML meta-processing primitives (parameter entities,
conditional inclusion, computed attributes, Turing-complete
templating) remain out of scope — see `ARCHITECTURE.md` → "Scope &
Composition" for the discipline gate.

---

## §3 Exclusions (cannot be statically generated)

Documents using any of the following constructs fall outside the
statically-generated subset. At HEAD these would be routed to the
Interpreter fallback by `sce-codegen generate`; a document that
otherwise targets the statically-generated AOT path
(`sce-codegen` with `-l <lang>`) is rejected rather than silently
downgraded. The current W3C IRP pass matrix contains no such
documents, so `W3C_INTERPRETER_ONLY_TESTS` in `tests/CMakeLists.txt`
is empty at HEAD — but the rejection categories remain load-bearing
for arbitrary author-supplied input.

The categories and their primary rejection signals:

### §3.1 Dynamic file I/O at the invoke boundary

Nothing here is excluded any more. This section used to say that
`<invoke srcexpr="pathVar"/>` was rejected when generating AOT code
or compiling under `--deploy`, signalled as
`validation/dynamic-features`, "because the set of reachable invoke
targets must be known at build time to drive codegen". Every backend
generates the construct instead, and the reachable set being known at
build time is *how* — §2.13 describes the path each one takes. The
conformance registry carries fixture 216 (`srcexpr runtime
evaluation`) on the static path, and compiling the same document
under `--deploy` writes the same child stub rather than refusing it.

What the original sentence was reaching for survives in §2.13 as a
residue rather than a refusal, and it is sharper than the sentence
was: on five of the six backends the build-time set is a set of
**one**, so the value the expression computes cannot select between
targets — it is evaluated, and then the pre-generated child runs
whatever it said.

### §3.2 Documents without an initial state

Nothing here is excluded any more. This section used to say that a
document relying on W3C SCXML's default-initial-state semantics —
neither an `initial=` attribute nor an `<initial>` child — was
rejected at generation time as `validation/missing-element` or
`validation/require-either`. The parser resolves the default before
any gate sees the model: `SCXMLParser` fills the root's `initial`
with the first child state in document order (§scxml-3.2, §scxml-3.3),
and does the same for every compound state. A parsed document
therefore never arrives at the branch that would refuse it, and the
conformance registry carries fixture 350 (`Default initial state
(first child in document order)`) on the static path.

`can_generate_static` still holds that branch, still raising
`validation/dynamic-features` — not either code this section named —
for a caller that builds an `SCXMLModel` without going through the
parser. Its unit test says as much in its own comment. Reachable only
that way, it is not something a document can be refused for, and an
author choosing between engines on the strength of this paragraph was
being sent to the Interpreter for a construct the static path
handles.

### §3.3 Runtime event metadata references

Nothing here is excluded any more. This section used to say that a
guard reading `_event.origintype` was rejected as
`expression/unsupported-construct` because AOT output had no way to
populate the slot. The generated code populates it, and five W3C
fixtures the conformance registry carries — 198, 230, 253, 336 and
352 — read the field and pass on every backend, so the exclusion had
outlived its cause and the document was stating a refusal the producer
does not make.

Every field §scxml-5.10.1 names reads on every backend.
`ecmascript_member_access::every_field_the_specification_names_still_reads`
runs each of the seven on the engine a generated machine uses, so this
paragraph cannot go stale again without a test going red. What a call
on one of those fields does is §3.7.

That is the script engine's `_event`. A machine of `datamodel="sce-static"` has no
script engine and no `_event` of its own: it reads the payload of an event,
`_event.data.<field>`, and no other member, so a `cond` or an `expr` that names one
(`_event.origin`, `_event.name`, …) is refused where it is written
(`scxml/static-datamodel-rule`), as it was not until 2026-10-17, when `check` accepted it
and `generate` wrote `_event.origin` into the code of every language as it stood, for the
compiler of the generated language to refuse as an unknown name.
`a_static_machine_reads_no_event_metadata` holds this. What a link may deliver to such a
machine is decided where the link is known, by the host
(`Endpoint::forbid_events_from` of the Rust Mesh host), and not by the machine.

### §3.4 Unsupported expression-language constructs

The forge expression language (SCE_FORGE.md §3.4) is a typed subset of
ECMAScript with a Lua-compatible runtime. Constructs that either have
no typed interpretation or are explicitly excluded:

- Loose equality / inequality (`==`, `!=`) —
  `expression/strict-equality`. Use `===` / `!==`. Extended SCXML is a
  typed language and admits no implicit coercion, so the operator whose
  ECMAScript meaning *is* coercion has no interpretation here
  (SCE_FORGE.md §3.4). The rejection carries a
  `replace_with` fix, and both lowerings agree on the result: codegen
  emits the target language's `==`, and the script-engine path rewrites
  `===` → Lua `==` / `!==` → `~=`.

  This applies to Extended SCXML expressions — a transition `cond` that
  reads typed `_event.data.<field>` from an imported EventSchema. A
  `cond` on an un-schema'd event is plain ECMAScript evaluated by the
  script engine, where `==` is legal and stays legal (the W3C corpus
  depends on it).
- A string literal escape the expression language does not read —
  `expression/unsupported-string-escape`, placed at the escape, which
  rides `actual`. A literal is read once, by the lexer both dialects
  share, into the text it denotes; every backend then writes that text
  through its own string-literal escaper, so what a literal holds does
  not depend on what the target language makes of the author's
  spelling. Both dialects read ECMA-262's escapes: `\\`, `\'`, `\"`,
  `\b`, `\f`, `\n`, `\r`, `\t`, `\v`, `\0` before anything but a digit,
  `\xHH`, `\uHHHH`, `\u{H…}` up to 10FFFF, a backslash before a line
  break (which continues the literal and denotes nothing), and two `\u`
  escapes that are the halves of a surrogate pair, which denote the one
  character they make. Refused in both: a malformed `\x`, `\u` or
  `\u{…}`, and a surrogate that is not half of a pair, which no
  backend's string holds. A forge expression also refuses a digit after
  a backslash (a legacy octal) and a backslash before a character that
  has no escape meaning: ECMAScript reads `'c\d'` as `cd`, which an
  author who wrote it almost never meant, so the document says `cd` or
  `c\\d`. The W3C ECMAScript datamodel reads both as ECMAScript does
  (Annex B's legacy octal, and the character itself). A string that
  holds U+0000 is refused on C11, whose string ends at its first zero
  byte, and is held whole everywhere else. A literal longer than one
  string literal of the target holds is written as the characters of
  its bytes: a compound literal on C11 past 4095 bytes, a `std::string`
  on C++ past 65,535 bytes or wherever it holds a U+0000, and a
  `buildString` of pieces on Kotlin past one class-file constant. The C11
  and C++ templates write a document's own text the same way — a `<log>`
  label, inline `<content>`, `<data>` and `<donedata>` content, a static
  `<param>`, a `<script>` and a `<finalize>` body — through the template
  filters `c_text_expr`, `c_char_array_init` and `cpp_text_expr`; where a
  pointer to the text is kept past the statement (a host's parameter, a
  host request's content) the text is an array of static storage, never a
  compound literal, which lives only as long as its block
  (`sce-build/tests/a_long_document_text_is_held_as_characters_in_c_and_cpp.rs`).
  ⚠ Until 2026-11-04 the lexer kept the source spelling and every
  backend pasted it between double quotes: a `'` literal holding a `"`
  did not compile, `'$name'` was a Kotlin template expression, `'\x41'`
  was an escape Kotlin and Swift do not have, and `'\u{e9}'` one only
  Rust and Swift have.
- A conditional expression whose result type Go cannot name (Go-only:
  the emitter lowers `c ? a : b` to a typed function literal and needs
  a type from the slot the value flows into or from its branches) —
  `expression/go-ternary-unsupported`. Give the value a typed
  destination, or type one of the branches.
- A value of one kind where the place it flows into declares another —
  `expression/type-mismatch`. An output, a local, a returned value, a
  condition and a parameter each declare the type of what lands in them,
  and with no implicit coercion a `bool` is not a number and a number is
  not a `bool`. A real is not an integer either: the backends do not
  agree on rounding it, so a real where an integer is declared is refused
  — `round(…)` or `floor(…)` says which the document means. An integer
  stands as any integer width, wrapped to it, or as a real; a real as a
  real of either width; a string as bytes. Judged once, before any
  backend emits, so every backend refuses the same documents. ⚠ Until
  2026-09-24 nothing judged it: a comparison assigned to a `uint16` local
  generated on all six backends and compiled only on those that convert
  on their own, and a real assigned there reached Rust as an `f32`
  assigned to a `u16`.
- A call of a function the document registered — an imported algorithm,
  transform, condition, lookup or interpolation, a `<sce:helper>`, a
  stateful import's method — with more or fewer arguments than it takes
  — `expression/argument-count-mismatch`, placed at the callee.
- An integer literal the type it takes cannot hold —
  `expression/literal-out-of-range`, placed at the literal. A literal
  takes the type of the place it lands in, of the operand it meets, or of
  the parameter it is passed to; a leading minus is part of it, so `-128`
  stands as an `int8` and `-1` as no unsigned type, and a literal wider
  than 64 bits stands as none. ⚠ Until 2026-09-24 nothing judged it:
  `300` as a `uint8`'s initial value generated on all six backends —
  rustc and `go build` refused it, C, C++ and Kotlin made it 44, and
  Python kept 300.
- Free-form tokens not part of the grammar —
  `expression/unsupported-construct`, `expression/unexpected-token`,
  `expression/invalid-lvalue`, `expression/type-coercion`,
  `expression/parse-mismatch`, `expression/lex` and `expression/empty`
  (and inside a string literal, `expression/unsupported-string-escape`).
  ⚠ This line also said an integer literal's overflow dispatches as
  `validation/numeric-parse`; no expression literal reaches that code,
  which judges attribute values — measured 2026-09-24, an expression
  compared with `99999999999999999999999` checked clean.

### §3.4.1 The forge expression vocabulary — twenty-one names

A forge expression (`expr=` on an `sce:kind` document's `<data>`, and every
expression of a `datamodel="sce-static"` statechart) may call exactly twenty-one
names without the document registering them:

| Name | What it does |
|---|---|
| `len(x)` | length of a `bytes` or `string` |
| `eq(a, b)` | bytes comparison |
| `round(x)` | nearest whole number, **half away from zero** |
| `floor(x)` | largest whole number not greater than `x`, **toward −∞** |
| `matches(t, r)` | whether the whole of the `string` `t` is in the language of the I-Regexp `r` (RFC 9485; RFC 9535 section 2.4.6), a `bool` (docs/adr/0149, D1) |
| `search(t, r)` | whether some part of `t` is, the text around it any well-formed text (RFC 9535 section 2.4.7), a `bool` |
| `nfc(t)` | the NFC of the `string[B]` `t` by the pinned Unicode data, a `string[3B]` (docs/adr/0149, D5) |
| `is_nfc(t)` | whether `t` is in NFC, a `bool` |
| `nfkc(t)` | the NFKC of `t`, a `string[11B]`: eleven is the largest growth of a text under NFKC at the pin, read from its data (docs/adr/0188, D1 and D6) |
| `is_nfkc(t)` | whether `t` is in NFKC, a `bool` |
| `is_stabilized(t)` | whether no code point of `t` is unassigned at the pin, a noncharacter excepted, so that no later version normalises it otherwise, a `bool` (docs/adr/0188, D2) |
| `wrappingAdd(a, b)`, `wrappingSub(a, b)`, `wrappingMul(a, b)`, `wrappingNeg(a)` | the exact result modulo 2^W of the operands' one integer type (docs/adr/0063) |
| `saturatingAdd(a, b)`, `saturatingSub(a, b)`, `saturatingMul(a, b)`, `saturatingNeg(a)` | the exact result held to that type's bounds; `saturatingNeg` of a signed type only |
| `max(a, b)`, `min(a, b)` | the greater and the lesser of two values of the operands' one integer type, which is one of them (added 2026-11-29) |

The last ten never fail, so they raise no `error.execution` in a
`sce-static` machine and need no `may-fail` in an algorithm. Their typing
rules (one declared integer type, a literal taking it, no operation of
literals alone) and their lowering are SCE_FORGE.md §3.4.2.

`matches` and `search` take a regular expression written as a string literal,
an I-Regexp (RFC 9485), which the build compiles (docs/adr/0149, D2). A literal
that is not one is refused as `expression/invalid-regexp` where the grammar
stops; one whose Thompson's automaton passes the bound `regexp_nfa_states`
(1024) is refused as `expression/regexp-too-large`, naming the count and the
bound; any other second argument is `expression/unsupported-construct`. All
three are judged on every lane. The Rust lane prints the minimal deterministic
automaton over bytes when the subset construction stays within `regexp_states`
(4096), and Thompson's automaton with its classes' ranges otherwise: each test
takes time linear in the text. `sce-codegen --limit` moves either bound. Every
other lane and the Interpreter refuse a call of either by name
(docs/adr/0149, D6).

`nfc`, `is_nfc`, `nfkc`, `is_nfkc` and `is_stabilized` read the Unicode data
`unicode/pin.toml` names, and a unit that calls one asserts when it is
compiled that its runtime holds that version. A normal form of a text is
written into storage of the text's bound times the form's growth, so a store
into a place that large is proven and one into a smaller place is a checked
store; a normal form of a text with no bound is refused as
`expression/unsupported-construct`, naming the subexpression that has none
(docs/adr/0188, D6). The Rust lane serves the five; every other lane and the
Interpreter refuse a call of one by name, as `expression/unsupported-construct`
(docs/adr/0188, D5). Amended by: ADR 0188 (D1, D2, D5 and D6).

The twenty-one are declared before any document. A call of one of them is the
vocabulary's whatever the document declares, so an import alias or an
`<sce:helper>` the document declares under one of these names could never be
called, and is refused where it is declared as `validation/duplicate-id`
(`duplicate name (expression vocabulary and import alias)`). A value of such a
name is not refused: no expression calls a value, so a parameter `len` stays a
parameter.

**And, in a transform's output expressions only, `previous(x)`** — the
value field `x` of the same document held at the end of the previous
activation. `x` is an input or an output of that document and nothing
else; any other argument is refused as `expression/parse-mismatch`, and
an unknown name as `expression/unknown-identifier`. On the first
activation `previous(x)` is `x`'s `sce:initial`, which is therefore
required on any field read this way (`validation/missing-attribute`,
with the attribute to add as the fix). A read through `previous()` is not
a dependency, so it cannot close an output cycle: `x = previous(x) + 1`
is legal where `x = x + 1` is `validation/transform-output-cycle`.

**And, on every enum a document imports, its two conversions** (docs/adr/0047):
`<alias>.toNumber(value)` is the number the variant of `value` declares, a value
of the enum's carrier (`sce:underlying-type`), and `<alias>.fromNumber(number)` is
the variant that declares `number`. `toNumber` takes a value of that same enum
and `fromNumber` an integer; anything else is `expression/unsupported-construct`.
A number no variant of a closed enum declares — one the carrier cannot hold
included — is the failure `out-of-range`, not a value, so `fromNumber` of a closed
enum is `may-fail` (SCE_FORGE.md §3.4.1): a `sce-static` statechart
receives it as `error.execution` with nothing written, an algorithm only where it
declares `may-fail` itself, and a variable's initial value never. An open enum
(`sce:strict-variants="false"`) holds every number of its carrier, and its
`fromNumber` cannot fail. A variant named `toNumber` is still that variant where it
is read and not called.

**How every backend lowers it.** Each output stays a pure function. A
field read through `previous()` adds one parameter, `previous_<x>`, to
every output function, after the inputs and in the order inputs then
outputs — so a field of the document spelled `previous_<x>` collides
with it and is refused as `validation/duplicate-id`. Beside the
functions, the transform gains a **holder**: the object that keeps each
of those values between activations. It has three operations and one
record type, named `<Name>` and `<Name>Outputs` for the document's
PascalCase name:

| | C++ / Kotlin / Python | Rust | Go | C11 |
|---|---|---|---|---|
| a holder at every `sce:initial` | `<Name>()` | `<Name>::new()` | `New<Name>()` | `<name>_init(&h)` on a `<name>_state_t` |
| back to every `sce:initial` | `reset()` | `reset()` | `Reset()` | `<name>_reset(&h)` |
| one activation | `update(inputs…)` | `update(inputs…)` | `Update(inputs…)` | `<name>_update(&h, inputs…)` |
| a holder from stored values ¹ | `<Name>.restored(stored…)` ² | `<Name>::restored(stored…)` | `Restored<Name>(stored…)` | `<name>_restore(&h, stored…)` |

¹ Only when a field read through `previous()` is also `sce:retain`. A
retained value outlives the program, keeping it is the host's, and this
is where the host hands it back: each retained field's stored value, in
cell order, while every other kept value starts at its `sce:initial`.
`reset()` still returns every one to `sce:initial` — the value of the
first day, not of the last boot. ² A static member on C++, a companion
function on Kotlin, a classmethod on Python.

One activation computes EVERY output from this activation's inputs and
the kept values, and only then replaces each kept value — an input's
with this activation's input, an output's with what it just computed —
and returns every output in the record (`<name>_outputs_t` on C11). No
field a document declares can take a name the holder introduces for
itself: a field named `holder`, `out` or `self` is legal, and the
holder's own name moves out of its way. A host learns that a document has
a holder, and the names to call, from the `holder` object in
`sce-codegen generate`'s manifest (`SCE_ERROR_CONTRACT.md` §10.1) —
whether a transform keeps state is its content, not its `sce:kind`.

⚠ **Two cells are refused**, each as `generate/unsupported-feature`
pointing at the read, before any renderer runs: a `bytes` field on every
backend (a buffer kept between activations needs a capacity no cell
declares), and a `string` field on C11 (a string is a pointer into the
caller's buffer, which the next activation may overwrite). The other
five backends keep an owned string.

⚠ **A transform that reads `previous()` cannot be called through an
import yet.** An `<sce:import kind="transform">` stands for a pure
function the importing document calls with its own values, and such a
transform's functions also take the values its holder keeps — which the
importer has nowhere to keep. A document that names such an import is
refused as `generate/unsupported-feature` on the `<sce:import>`
element's own line, rather than emitted as a call with too few
arguments. One that only declares it depends on nothing (§2.4) and
passes.

Everything else callable reaches a forge expression by being REGISTERED —
a stateless cross-file import, an `<sce:helper>`, or a stateful import's
method. A name in neither place is refused as
`expression/unsupported-builtin`, and the message names *the forge
expression layer* rather than the ECMAScript datamodel: they are different
vocabularies, and `Math.round` is in the second but not the first.

**`round` rounds half away from zero, and SCE enforces that rather than
inheriting it.** The backends disagree:

- C/C++ `std::llround`, Rust `f64::round`, Go `math.Round` — half away from
  zero (`0.5 → 1`, `2.5 → 3`, `-0.5 → -1`)
- Python `round`, Kotlin `kotlin.math.round` — **half to even**
  (`0.5 → 0`, `2.5 → 2`)

Python and Kotlin are therefore lowered through `floor(x + 0.5)` /
`ceil(x - 0.5)` by sign instead of the language builtin. The divergence is
visible only at `.5`, so `tests/forge/resources/transform_rounding.scxml`
feeds `0.5`, `2.5` and their negatives — `1.5` alone would not separate the
two rules, because that is the one boundary case where they agree.

The result type is the declared output's integer type, not a fixed width:
`<data sce:type="int32" expr="round(raw * 0.1 - 40.0)"/>` yields `int32`. The
same holds for `floor`.

**`floor` goes toward −∞, which is not what truncation does.** `floor(-2.7)`
is `-3`; discarding the fractional part gives `-2`. They agree on every
non-negative input, so a fixture of positives cannot tell them apart and would
accept either lowering in all six backends —
`tests/forge/resources/transform_floor.scxml` therefore carries `-2.7`,
`-0.5`, `-0.999` and `-1.999`, `-0.5` being the sharpest (toward −∞ it is
`-1`, toward zero it is `0`).

⚠ Unlike `round`, the backends already agree here: C/C++ `std::floor`, Rust
`f64::floor`, Go `math.Floor`, Python `math.floor` and Kotlin
`kotlin.math.floor` all go toward −∞, so none of them needs the sign branch
`round` needs in Python and Kotlin. The fixture exists anyway, and its history
is the reason: it was first written the other way round, on the reading that
the source notation's word means "discard the digits". The implementation this
generator must agree with uses floor throughout and truncation nowhere. A
word's connotation is not evidence about a boundary.

⚠⚠ Neither `round(x, digits)` nor `floor(x, digits)` is provided, and neither
is needed: "round down to two decimals" is `floor(x * 100) / 100` and a
quantise-to-a-grid is `floor(x / step) * step`. Both compose from these names
plus arithmetic that already lowers. A digit-taking overload would be a second
spelling of something the vocabulary can already say, and a second place for
the boundary rule to drift.

### §3.5 ECMAScript standard-library names the datamodel does not carry

W3C SCXML Appendix B.2 names ECMAScript as a data model but does not
oblige a processor to implement all of ECMA-262's standard library.
SCE implements the part its corpus reaches for, in one shared
`ecma_semantics.lua` every engine loads, and refuses the rest **by
name** — `expression/unsupported-builtin`:

- **Method calls.** `.map()`, `.filter()`, `.trim()`, `.getTime()`,
  `.startsWith()` and the rest of ECMA-262's prototype vocabulary.
  What the datamodel lowers is `charAt`, `concat`, `indexOf`, `join`,
  `push`, `replace`, `reverse`, `slice`, `sort`, `split`, `substring`,
  `toLowerCase`, `toString`, `toUpperCase`, plus `length` as a
  property; the diagnostic carries that list as its
  `fix: replace_one_of` candidates. The method is named without the
  call — `actual` is `.map`, a candidate `.join` — because the call
  carries the author's arguments: the name is what stands on the
  reported row, and a candidate replaces it and leaves the arguments
  where they were written.
- **Members of a namespace SCE installs.** `Math` — the functions of
  ECMA-262 15.8.2 minus the names Lua has no primitive for, and all
  eight constants of 15.8.1 — plus `JSON.parse` / `JSON.stringify` and
  `Object.keys`. A member outside one of those sets — `JSON.serialize`,
  `Math.tanh` — is refused against the set.

A method name in *neither* list is emitted as an ordinary field call,
because an author's own object is entitled to it:
`<data id="handlers" expr="{ retry: function() {…} }"/>` followed by
`handlers.retry()` is accepted and lowered.

Like every other expression refusal (§10.2 of `SCE_ERROR_CONTRACT.md`)
this is reported without failing the build — W3C §5.9.1 obliges an
unevaluable expression to raise `error.execution` at runtime rather
than be refused at generation time — and `--lint` promotes it to fatal
for documents this repository writes.

The record is placed at the refused token, on the row and column it
sits on, and its `actual` is the token as the document spells it: a
document that wrote `arr['map'](f)` is told `['map']`, and a `cond`
continued below its `<transition` row is refused on the row that holds
the token. A candidate replaces exactly that text, so the literal key
and the dot spelling take the same repair. A `<script>` body is element
text rather than an attribute, and its refusals are placed at the
`<script>` element.

`sce_build::ecmascript::builtins` is the single owner of both lists;
`sce-build/tests/ecmascript_builtin_vocabulary.rs` binds them to the
emitter and to the shared Lua library, so a name cannot be promised in
one place and missing from the other.

### §3.6 Identifiers the document does not declare

§3.5 decides a name from the name alone. A bare identifier cannot be
decided that way: `Date` is a global ECMA-262 defines, and it is also a
legal `<data id="Date">`. So the frontend resolves identifiers against
the document — every `<data id>` at any depth, every `<foreach item>`
and `<foreach index>`, every `<assign location>` and `<send
idlocation>` naming a variable, and every top-level `var` and
`function` a `<script>` declares (those are emitted without `local`
precisely so a later `cond` can read them, W3C test 302). Names bound
inside one expression — function parameters, a `var` in a function
body — are lexical and tracked as the expression is walked, including
ECMA-262's `var` hoisting.

A name left over is refused in one of two readings:

- **`expression/unsupported-builtin`**, when ECMA-262 defines it as a
  global and SCE does not install it — `Date`, `isNaN`, `Promise`,
  `console`. The candidates are the globals this datamodel *does*
  bind: `Math`, `JSON`, `Object`, `String`, `Number`, `Boolean`,
  `parseInt`, `parseFloat`, `In`.
- **`expression/unknown-identifier`**, when nothing defines it at all
  — a misspelling, or a `<data>` yet to be written. The candidates are
  the document's own declarations within a small edit distance, so
  `conut` beside a `<data id="count">` carries `count` as its
  `fix: replace_one_of`. There may be none, in which case the record
  carries no `fix` (§3 of `SCE_ERROR_CONTRACT.md`).
- **`expression/inline-kind-not-a-value`**, when it is the `id` of an
  inline kind the document declares (`cond="canEnterProgramming"`
  beside `<data id="canEnterProgramming" sce:kind="condition">`). The
  name is declared, but an inline kind is an artifact the host imports
  and calls, not a value of the datamodel (SCE_FORGE.md §3.4, "Kind
  Reference Resolution"), so the record names it as that and carries no
  `fix`. Until 2026-11-16 it was `expression/unknown-identifier`, which
  told the author to declare a name that already was.

Two positions are deliberately exempt. `typeof x` on an undeclared name
is ECMA-262 11.4.3's one non-throwing read — it is how a document asks
whether something exists — and an `<assign location>` is a *write*,
which is how this datamodel's globals come into existence (§scxml-5.4
makes a location that cannot be created a runtime `error.execution`,
which every backend's assign path already raises).

`sce_build::ecmascript::scope` owns the declarations and
`sce_build::ecmascript::resolve` owns the walk;
`sce-build/tests/ecmascript_identifier_scope.rs` binds both to the
corpus and to the installed vocabulary.

### §3.7 Names this datamodel provides, written as a call

§3.5 and §3.6 both ask whether a name exists. This one asks what was
done with a name that does: `t.length()`, `Math.PI()` and
`_sessionid()` each reach for something this datamodel provides and
then call it. ECMA-262 11.2.3 answers that with a TypeError, and
before this rule the datamodel answered it with a `nil` at runtime and
`status: "ok"` at generation time.

Four closed lists carry the names, and each is closed for a reason
rather than by sampling:

- **`length`** — the only data property ECMA-262 gives a value in this
  datamodel's value space, on a string (15.5.5.1) and on an array
  (15.4.5.2). The emitter already lowers `.length` to Lua's `#` for
  every receiver, so the call form cannot be reaching an author's own
  method.
- **`Math`'s constants** — all eight of 15.8.1.
- **The system variables** — `_event`, `_sessionid`, `_name`,
  `_ioprocessors`, `_x`. A session binds each to a string or a table.
- **`_event`'s fields** — the seven §scxml-5.10.1 obliges every event to
  carry: `name`, `type`, `sendid`, `origin`, `origintype`, `invokeid`,
  `data`. The clause types the first six as character strings or URIs,
  and `data` is whatever the sender included, which reaches the
  datamodel as a `ScriptValue` — a union with no callable member. So
  `cond="_event.name() == 'go'"` calls a string.

  This list decides what a *call* is refused on, and nothing else. The
  clause obliges those fields to be **present**; it does not say an
  event carries only them, and W3C test178 reads `_event.raw` — a field
  the specification never names, which an Event I/O Processor supplies
  and which this repository registers, generates and runs. A member
  outside the list is left alone in both positions, exactly as an
  author's own object is, and the receiver is what decides the rule:
  `handlers.name()` is the author's own function and stays legal.

The refusal is `expression/property-not-callable`, and its repair is
the name itself: the record carries `fix: replace_with` naming the
property, so `t.length()` becomes `t.length` without the consumer
consulting anything. A call that carried arguments is the one shape
with no single replacement — dropping it would discard them — so that
record names the property and carries no `fix` (§3 of
`SCE_ERROR_CONTRACT.md`).

This is why the code is distinct from `expression/unsupported-builtin`
rather than reusing it. That code states the name is absent and offers
what is present in its place; stating it of `Math.PI` was false for as
long as the two shared a variant.

Every rule in §3.5 through §3.7 is stated about the property being
named, not about the syntax that names it. ECMA-262 11.2.1 defines
`t.length` as `t['length']` — one operation with two spellings — so the
frontend folds a literal key into the member form as it parses, before
any of these rules run. While the two spellings were two AST nodes,
each rule reached only one of them: `t['length']` became a field access
that read a `nil` where `t.length` is measured, `Math['PI']` indexed a
table this datamodel does not install, and `_event['name']()` generated
cleanly one token away from a refusal. A key that names nothing this
datamodel knows lowers exactly as it did.

A fifth list decides the other position the same mistake reaches: the
namespace itself. `Math`, `JSON` and `Object` are reached through a
member — `Math.abs(x)`, `JSON.parse(s)` — and written as the call
itself none of them is a function. `Math()`, `Object()` and
`new Object()` used to reach the engine verbatim, where `Math` is not
bound at all (the emitter rewrites `Math.<member>` to Lua's own `math`,
so the capitalised name exists nowhere) and the other two are tables no
engine makes callable. All three died on evaluation with `status: "ok"`
at generation time.

The refusal is `expression/namespace-not-callable`, and it carries no
`fix`. Dropping the call is not the repair — `Math` alone is refused
too, so that edit turns one refusal into another — and naming a member
means naming its arguments, which is the author's decision. The members
that may stand there ride `expected` as metadata instead, which is the
non-overlap shape §3.2 of `SCE_ERROR_CONTRACT.md` gives a producer with
no structured repair to propose.

This is why the code is distinct from `expression/property-not-callable`
rather than reusing it: that code's whole promise is that the name it
reports holds a value, and a namespace holds none this datamodel hands
out.

The rule states one thing about three positions, and the third is the
read. `<assign expr="Math"/>` used to generate on every backend and mean
two different things: the four that lower to Lua answered it with a
`ReferenceError` — `Math.<member>` is rewritten to Lua's own `math`, so
the capitalised name is bound nowhere — and the two that hand the
author's ECMAScript to an ECMAScript engine answered it with the object
the language defines. One document, two meanings, nothing reported. That
read is `expression/namespace-not-a-value`, and its member list carries
both halves of the vocabulary because a read may legally name `Math.PI`
where a call may not.

A literal written as the thing being called is the third position, and
the only one whose callee needs no list at all: `1()`, `'abc'()` and
`null()` are typed by having been written. What they produced was worse
than a wrong lowering — `1()` and `true()` are not Lua at all, so the
chunk carrying one failed to load rather than failing to run, while
`check` answered ok. The refusal is `expression/literal-not-callable`
and it carries neither `expected` nor `fix`: dropping the call leaves
the literal, which is not what the author was reaching for, and nothing
else follows from what was written.

The rule stops at literals. `(1 + 2)()` is a call on something this
datamodel could also prove is not a function, but proving it means
inferring a type, and the ECMAScript frontend has no inference pass
between its AST and its emitter — the W3C datamodel is untyped and so is
the engine underneath.

The member reach itself is checked for every namespace now, not only for
`Math`. `JSON` and `Object` are ordinary tables this repository installs,
so `JSON.serialize` was emitted as a field access on one of them and read
`nil` at runtime — the same silence the call form
`JSON.serialize(x)` had already stopped answering with. Membership is a
fact for all three namespaces, so it is asked in both positions for all
three: an unknown member is `expression/unsupported-builtin` whether it
was read or called.

`sce_build::ecmascript::builtins` owns the five lists,
`sce_build::ecmascript::parser` folds the two spellings, and
`sce-build/tests/ecmascript_property_calls.rs` plus
`sce-build/tests/ecmascript_member_access.rs` bind each rule to the
engine that runs the lowered expression.

### §3.8 Inline `<content>` text is not an expression that must parse

§3.5 through §3.7 judge text that *claims* to be an expression — an
`expr` attribute, a `cond`, a `<script>` body. Inline `<content>` text
makes no such claim, and §B.2 gives it ordered readings instead: an
expression if it is one, XML if it opens with `<`, and otherwise a
string. `<content>21</content>` is therefore the number 21 (W3C test
529), `<content>'foo'</content>` the string `foo` (test 294), and
`<content>inline payload</content>` the string `inline payload` — no
diagnostic, because nothing was refused.

The three places the specification puts inline content take the same
readings: `<data>`, `<send><content>` and `<donedata><content>`. The
last of them did not, and the difference was visible from outside — the
inline body shared a model variant with the `expr` attribute, so a
payload of ordinary prose was lowered as an expression, reported as
`expression/unexpected-token` against a document that had written no
expression, and reached `error.execution` at runtime.

`<content expr="X"/>` keeps the reading its attribute names: X is an
expression, and one that cannot be evaluated raises `error.execution`
rather than being refused at build time (§scxml-5.9.1, W3C test 344).
The two are distinct model variants for that reason.

`sce_build::filters::to_lua_data_content` carries the readings for the
backends that lower to Lua and `to_author_data_content` for the two that
hand the author's ECMAScript to an ECMAScript engine;
`sce-build/tests/donedata_inline_content.rs` binds both to the engine
that runs the result.

### §3.9 Where a document writes

§3.5 through §3.8 judge text a document *reads*. Four attributes name a
place it **writes**: `<assign location>`, `<send idlocation>`,
`<foreach item>` and `<foreach index>`. §scxml-B-2 restricts each to a
location expression — an identifier, or a member/index path rooted at
one — and SCE lowers all four through the same ECMAScript frontend the
reads go through.

That the two go through one frontend is the point, not an
implementation detail. ECMA-262 11.2.1 defines `arr[0]` once, and a
Lua table's first element is at index 1, so a write spliced verbatim
and a read that was lowered name *different cells*: `<assign
location="arr[0]" expr="99"/>` followed by `cond="arr[0] == 99"` took
the false branch on every backend that runs the datamodel on Lua, with
no diagnostic and exit 0.

A target that is not a location expression — `location="1 + 1"`,
`item="'continue'"`, an unterminated string — is reported at the
element that wrote it, as `expression/invalid-lvalue` or whichever
`expression/*` code the parse failed with. Like a `cond` that cannot be
evaluated (§3.4), it does not make the document ungeneratable:
§scxml-5.4 makes a location that denotes nothing a runtime
`error.execution`, so the artifact carries an assignment target that
raises the same message when the engine reaches it.

Unlike a read, a write target is **not** resolved against the
document's declarations — writing is how this datamodel's globals come
into existence (§3.6 states the same exemption from the other side).
`<param location>` is a read, not a write: the value at that location
becomes the payload field, so it goes through the value seam.

`sce_build::ecmascript::to_lua_location` lowers the target,
`sce_build::filters::to_lua_location` is the seam every backend
template goes through, and
`sce-build/tests/ecmascript_write_targets.rs` runs a write and a read
of the same authored text on the engine a generated machine uses.

### §2.10 Metadata annotations — `sce:req` / `sce:provenance` / `sce:unresolved`

NL→IR Mapping Roadmap Items 1, 5, and 6 add three metadata
attribute families that any IR generator (NL→IR pipeline,
hand-authored DSL, ARXML transcoder) may attach to `<state>`,
`<parallel>`, `<final>`, `<transition>`, `<onentry>`, `<onexit>`,
the executable-content actions inside those blocks, `<invoke>`, and
a statechart's `<data>` — in the document's `<datamodel>` and in a
state's. The annotations are pure metadata — emitted code is
byte-identical to the unannotated form, byte-stable goldens stay
unchanged.

⚠ **`<data>` joined the list on 2026-09-28, and it is where a guess
most often sits**: a threshold a specification names without a number
is a variable's initial value. Before then the grammar accepted the
attributes there and the parser dropped them, so `sce-codegen
unresolved` listed every other marker in a document and not these
(measured: two of seven markers one document wrote). A marker written
in element form inside a `<data>` is read as an annotation and is not
part of the variable's in-line value (§scxml-5.4). What `<data>` does
not yet have is the generated-source comment the other sites carry
(see below): its annotations reach `requirements`, `unresolved`, the
transition table, the manifest comparison and `--strict-unresolved`,
and no backend echoes them next to the variable's declaration.

**`sce:req`** — whitespace-separated requirement IDs.

```xml
<state id="armed" sce:req="REQ_AB_12345 REQ_CD_67890">
  <transition event="go" target="firing" sce:req="REQ_AB_12346"/>
</state>
```

Tokens are opaque to SCE (no shape enforcement — IR generators
own the semantic layer). Duplicates on a single node fail at
parse time with `validation/duplicate-requirement-id`. Block
annotations on `<onentry>` / `<onexit>` inherit onto every
action inside the block — including actions nested inside
`<if>` / `<foreach>` there — appended after any per-action ids.
`sce-codegen requirements <file>` emits one NDJSON record per
annotated node for downstream req-coverage tooling — annotated
by `sce:req` or by `sce:provenance`, since the two are
orthogonal and either alone is worth reporting.

In a document of any other kind, `sce:req` on the `<scxml>` root is the
claim of the document as a whole: a forge document is one artifact,
and its root is the one node every kind has. The review table and the
acceptance report give the root's row first (`document`), and a lookup's
`<sce:entry>` rows follow it. Until 2026-11-16 the root of a forge
document was refused as `validation/sce-attribute-unread` when it
carried `sce:req`, and the review table refused every kind but lookup
(docs/adr/0106, item G3).

With `--manifest`, several files are read as ONE design:
`sce-codegen requirements front.scxml press.scxml --manifest m.json`.
A statechart that closes its interface is checked together with the
event schemas it imports, and a schema claims nothing, so measured file
by file every requirement reads `missing` in each of them, which is true
of the schema and says nothing about the design. The claims of every
document are pooled and classified once, by the function that answers
for a single document: a requirement is met when a node of any of them
carries it, and an id the manifest does not hold is `dangling` wherever
it is cited. Each node path then names its document
(`front.scxml#states.idle`), because `states.idle` is a place in every
statechart; with one document the paths are unqualified as before.
Several documents without `--manifest` are refused (`cli/usage`):
without a denominator the claims of several files in one stream would
not say which file a node is in.
`sce-build/tests/a_design_of_several_documents_is_measured_together.rs`
holds each of these.

With `--with-imports` the design is the documents named and every document
they reach, found by the walk `generate --with-imports` (and `orchestrate
--with-imports`, over a document set) makes: what an
`<sce:import>` names, transitively, the element a collection names, and a
statechart a statechart starts. A standard-library document the walk reaches
is not part of it: it has no file an acceptance could pin and is not where an
owner's requirements are claimed. `acceptance-report`, `accept` and
`acceptance-check` take the same set as `requirements`, read by one reader
(`sce_build::design_set`). The report credits a requirement wherever in the
set it is claimed, a requirement claimed in an imported algorithm among them,
and shows its evidence document by document (`evidence in
algorithm_outer.scxml:`), each open matter led by its document. The
acceptance record names the documents (`documents`, when more than one was
named, the entry first) and the reach (`with_imports`), pins every file any
of them reads, and is checked by reading the same set again, so a change to
any input of it lapses the acceptance and a document of the set that is gone
is a lapse. `acceptance-delta` compares such a record with its own documents
and refuses a `--design` draft of one document against it. A document named
alone, without `--with-imports`, is the design it always was: its page, its
record and its classification are unchanged, and a claim made in what it
imports is not credited to it.
`sce-build/tests/an_acceptance_answers_for_a_design_of_several_documents.rs`
holds each of these.

⚠ "Opaque" is checked, not merely promised:
`sce-build/tests/requirement_id_opacity.rs` drives ten id
spellings through the parser — a leading digit, a bare number,
a slash, a hash, a colon — and fails if any is refused or
rewritten. That sentence was unenforced until the file existed,
and the tree contradicted it: a `RequirementId::validate`
enforcing a letter-or-underscore first character sat in
`provenance.rs` with no production caller. It is deleted.
Re-adding shape enforcement means changing this paragraph
first, and note what it would cost — ISO 13400-2 numbers its
requirements `3.DoIP-152`, which a leading-character rule
refuses.

⚠⚠ **Annotation text is encoded for the comment it lands in.**
Opacity has a downstream cost, and it was wider than first
registered. An id may contain `*/` or end in `\`, and an
`sce:unresolved` reason may carry a newline (`&#10;`). Measured
2026-09-13 through all six backends, each of those put author
text into generated code: the C11 block comment closed at `*/`;
the five line-comment backends broke at the newline, where
Python then failed to compile and Go parsed the injected line as
a statement; and a trailing `\` spliced the next C++ line into
its comment. The emitter's own header had called the newline case
"author-side hygiene, not a SCE invariant" — text that is opaque
by contract cannot be the author's job to keep out of the
emitter's syntax.

Every template value written into a comment is therefore encoded,
and not by the templates. `generator::register_template` is the one
way a template enters an environment; it reads the template in the
language it emits (`sce_build::template_lexing`) and routes each
`{{ … }}` that sits inside a comment through
`sce_build::comment_text::encode`, which writes `\`, LF, CR, the `/`
of `*/` and the `*` of `/*` as `\xHH` and leaves every other
character alone. An ordinary value is byte-identical, and the
grammar is the same in all six backends. The annotation values were
the first case and not the only one: measured 2026-09-13, 963
template interpolations sat inside a comment and none was encoded —
the C11 comment echoing a `<log>` element's `expr` closed at `*/`,
and the Go comment echoing a `<data>` element's `expr` put a line
break into code. The one macro whose comment delimiters come from a
variable (`_macros/sce_annotation_marker.jinja2`) cannot be read that
way and writes `| comment_text` itself. **A reader recovering ids,
anchors or reasons from generated source must decode them** with
`comment_text::decode`, which refuses a payload the encoder did not
write. `sce-build/tests/a_value_written_into_a_comment_is_encoded.rs`
holds the arrangement — one registration door, a per-syntax census,
no second encoder inside a comment, and hostile documents rendered
through all six backends — and
`sce-build/tests/sce_annotation_emission.rs::hostile_annotation_text_stays_inside_its_comment`
holds the annotation macro.

**A value written into a string literal is escaped for it, at the
same door.** A comment has one encoder; a string literal's is the
emitted language's own escaper, and templates applied one at some
sites and not at others — so whether an author's text was safe
depended on whether whoever wrote that template line remembered.
`generator::register_template` now reads each template once and routes
every interpolation landing inside a literal through that syntax's
escaper (`literal_text::encode_template_literals`), exactly as it
already does for comments, so the guarantee is a property of the door
rather than of a filter a template author can forget.

The census is **derived rather than recorded** — a number this document
kept would be a number nothing re-measures — by
`the_census_the_documentation_cites_is_derived_from_the_tree` in
`sce-build/tests/a_value_written_into_a_string_literal_is_escaped.rs`,
which prints it. Read 2026-09-14 over the 282 `(template, syntax)`
pairs the loaders register: 1868 interpolations land in an escapable
literal and 1435 carry no escaper of their own. Most are ids, events
and derived names, which §1 above checks against W3C's grammar **at
parse** and which therefore cannot carry a quote or a line break; the
remainder — 349 sites — is free text and expressions (`cond`, `expr`,
`location`, `<log label>`, `src`, `namelist`), which no grammar
constrains and which W3C does not permit SCE to constrain. The
measured breaking case was a `<log label>` holding a line break,
written unescaped into a C++ (`SCE_LOG_INFO("…")`) and a Go
(`fmt.Println("…")`) literal so that the emitted source did not
compile.

**A RAW literal takes the opposite treatment, and the door tells the
two apart.** Go's `` ` ``, Rust's `r#"…"#`, C++'s `R"d(…)d"` and
Kotlin's `"""` process no escape sequence, so escaping a value for one
corrupts it rather than protecting it — measured 2026-09-14, when a
first version of this door wrote `<data>` XML content into the Rust
and Go backends as `<books xmlns=\"\">\n …`, wrong in the parsed
document and silent at compile time. `template_lexing` therefore
classifies a raw literal as its own class, and the door answers it two
ways. Where the closing sequence is a character free text all but
never carries — Go's backtick, which holds the sites that put Lua
source into readable Go — the value passes through untouched and a
value that does carry one is refused, naming it. Where it is not —
Rust's `"#`, which an `href="#top"` attribute is enough to produce —
the template itself is refused at registration, and its repair is to
write an escapable literal. One template did: the Rust `<data>` DOM
site, which now emits an escaped literal of the same string.

⚠ **Still open — a literal that is a FORMAT string needs more than
escaping.** `SCE_LOG_*` expands to `fmt`, where `{` and `}` are a
replacement field, and Go's `fmt.Printf` reads `%` as a verb. Escaping
for the literal correctly leaves both alone, so a value carrying one
must not be spliced into a format string at all — it belongs in an
argument. `escape_cpp_format` is the stronger filter for the sites
that still splice, and the door defers to it where a template applies
it. Registered, not fixed.

**Sourcemap markers are read back through the grammar that wrote
them.** A `SCE-MAP:` marker is a comment, so the path and attribution
it carries are encoded like any other comment value, and
`forge::sourcemap::read_marker` — the reader the ownership walker runs
after every generate — decodes each field with `comment_text::decode`
and refuses a field the encoder did not write. A marker spelled in
Rust rather than rendered from a template, such as a rejected
document's stub, is written by `forge::sourcemap::marker_payload`
through the same encoder. A Go `//line` directive is the exception,
because its reader is the Go toolchain, which decodes nothing:
`template_lexing` classifies it as a directive rather than a comment,
and the door passes a value in one through untouched and refuses the
line break that would end it. The C-family `#line N "…"` and Rust
`#[doc = "…"]` forms are string literals, escaped at the literal door.
`sce-build/tests/sourcemap_ownership_walker.rs` generates a document
whose name the encoder changes through all six backends and reads
every marker and directive back.

**`sce:provenance`** — spec-document anchors.

Two equivalent forms:

```xml
<state id="armed" sce:provenance="OEM-SPEC-01@23#4.4.2:page=118"/>

<state id="armed">
  <sce:provenance doc-id="OEM-SPEC-01" rev="23" section="4.4.2" page="118"/>
  <sce:provenance doc-id="WORKBOOK-2" section="Sheet1" row="41"/>
  <sce:provenance doc-id="ISO-14229-1" section="11.2.1"/>
</state>
```

The compact URI form is `doc_id[@rev][#section[:position]]`. The
element form decomposes the same grammar — `doc-id` is its only
required attribute — and allows multi-document anchoring on a
single node.

An anchor names a **division** of the source in `section` and,
optionally, a **position** inside it. The two are separate
because they answer different questions and only one of them is
shaped by the kind of source: every source has divisions a
reviewer can be sent to — a numbered subclause, a worksheet, a
package — and the per-division coverage counts group by that key
for all of them alike. Where inside the division is source-shaped,
so it is one of a closed set:

| Position | Compact spelling | Element attribute | A source that uses it |
|---|---|---|---|
| page | `:page=118` | `page="118"` | a paginated specification |
| row | `:row=41` | `row="41"` | a worksheet |
| path | `:path=/Elem/x` | `path="/Elem/x"` | a structured document |

A compact form whose trailing `:` segment spells none of these
leaves it part of the section — a division id may legitimately
contain a colon, and losing the division would be worse than
carrying no position. The bare spelling `#4.4.2:118` is also
still read as a page: it predates the closed set, and removing it
would not fail an unmigrated document but silently re-read the
number as part of a longer division id. Both forms attach to every element `sce:req` does
(`<state>`, `<final>`, `<parallel>`, `<transition>`, `<data>`, `<onentry>`,
`<onexit>`, executable content, `<invoke>`), compose additively
in document order, and inherit from `<onentry>` / `<onexit>` onto
every action in the block exactly as `sce:req` does — matched on
`doc_id`, so an action's own anchor for a document is not
overwritten by the block's. Pass-through to the diagnostic
`spec_provenance` field — SCE never infers it.

Two rejections, both defending the `(doc_id, rev)` set a
consumer compares against the revisions actually in force. An
anchor that names no document — an empty value, a compact URI
with an empty `doc_id` (`@23`), or an element without a usable
`doc-id` — fails at parse time with
`validation/provenance-malformed`; accepting it would be
indistinguishable downstream from a node that was never
annotated. The same `doc_id` twice on one node, in any
combination of the two forms, fails with
`validation/provenance-duplicate` — the node would otherwise
carry two answers to which revision governs it.

`sce-codegen requirements <file>` carries the anchors on each
record's `spec_provenance`, verbatim and in document order, and
omits the field on a node that has none. SCE reports what the IR
claims to depend on; comparing that set against the revisions
actually in force belongs to whoever owns the document set.

The anchors reach two further surfaces. Generated source carries
them as a comment on every backend, one line per anchor in the
same compact spelling the attribute uses, next to the `sce:req`
line — so a reader of the emitted code can go to the paragraph
without going back to the SCXML. And a rejection raised about an
anchored node carries them on the diagnostic wire's
`spec_provenance`, so a CI gate that refuses a build hands the
reader the document to consult rather than only the line to look
at.

**An anchor governs what it encloses.** A diagnostic carries the
anchors of the innermost anchored node that *encloses* its
location, not only of the exact node complained about — so
annotating `<state id="s0">` answers for a `<transition>` inside
it, and an author does not have to repeat the attribute on every
descendant to keep the link. The consequence worth writing down
is what an *empty* `spec_provenance` means, and it means exactly
one thing: no node enclosing that location carried an anchor. It
never means the complaint came from a stage that does not carry
them. `SCE_ERROR_CONTRACT.md` §2.1.2 is the normative statement, and
which codes satisfy it today is a lookup rather than something to
assume: `sce-codegen provenance-roster` publishes one line per
code, with a verdict and a reason, so nobody has to read SCE's
source to find out. The table behind it is compile-time
exhaustive and carries a written reason for every code that does
not carry — `forge::diagnostic::anchor_carriage`, which left
`#[cfg(test)]` on 2026-09-14 for exactly that reason. ⚠ A code
the roster reports as `unknown` or `pending` has not been shown
to fail this clause; it has not been shown to meet it either.

**`sce:unresolved`** — explicit "revisit later" markers.

Two equivalent forms (attribute carries one marker; element
form allows multiple per node):

```xml
<state id="armed"
       sce:unresolved="tbd_threshold"
       sce:unresolved-reason="awaiting calibration"
       sce:unresolved-candidates="42 50 65"/>

<state id="armed">
  <sce:unresolved id="tbd_target" reason="route TBD" candidates="left right"/>
</state>
```

Default builds carry the marker silently in the model — the
`sce-codegen unresolved <file>` NDJSON report surfaces it for IDE
/ linter / dashboard consumers. `--strict-unresolved` on
`generate` lifts the marker to a build-failing
`validation/unresolved-placeholder` so production CI gates
cannot merge unresolved IR.

The three families compose freely on a single node — `sce:req`,
`sce:provenance`, and `sce:unresolved` are orthogonal axes.

#### §2.10.1 Why the document is its kind — `<sce:kind-basis>`

The families above say where a node comes from. None of them says why the
document is a transform rather than a lookup, and that is the first
decision an author makes from a specification — one the product cannot
make, because the evidence is prose. Until this element the reason lived
only in the conversation that produced the document, so the owner
reviewing the pseudocode saw a kind and never the clauses it was chosen
from.

```xml
<scxml ... sce:kind="transform" name="adc_to_volts">
  <sce:kind-basis>
    <sce:evidence provenance="SPEC-7@2#4.1">the voltage is one formula over
      the current count</sce:evidence>
    <sce:rejected kind="interpolation">the text gives a formula, not values
      at breakpoints</sce:rejected>
  </sce:kind-basis>
  ...
</scxml>
```

- **Where**: directly under the `<scxml>` root, at most once, on every kind
  alike — a statechart's root as much as a forge root. An inline kind
  (`<data sce:kind>`) takes its statechart's.
- **`<sce:evidence>`**, one or more: the author's account of what the
  specification states, as text. `provenance`, optional, is the compact
  anchor of `sce:provenance` (`doc_id[@rev][#section[:position]]`).
- **`<sce:rejected kind="…">`**, any number: a kind considered and not
  chosen, and as text the behaviour that ruled it out.
- **The kind left open**: when the specification does not decide between
  kinds and a draft is written anyway, the choice is marked as undecided
  with the `sce:unresolved` family on the `<sce:kind-basis>` element
  itself — `sce:unresolved="kind"`, `sce:unresolved-reason` saying what the
  specification would have to state, and `sce:unresolved-candidates`
  naming the OTHER kinds still open (never the declared one, never one it
  also rejects). It is the marker it is everywhere else:
  `--strict-unresolved` refuses the build, `sce-codegen unresolved` lists
  it with `node_path` `<kind-basis>` in both pipelines, and the page
  writes it inside the `kind-basis:` block.
- **Metadata only**: no code generator reads it, so it changes no
  generated construct (the input-hash headers still move with the
  document's bytes, as they do for a comment). It reaches `sce-codegen pseudo`, as a `kind-basis:` block under the
  document's head line, the acceptance report, the AST export
  (`ParsedForge.kind_basis`), and the manifest, as
  `document_kind.basis_recorded`.

Every fault is `validation/kind-basis-malformed`, raised by the parser in
every build: a second basis, one anywhere but on the root, an
`<sce:evidence>` or `<sce:rejected>` outside a basis, a basis with no
evidence, an element with no text, a child it does not take, a
`<sce:rejected>` with no kind or a kind SCE does not have, the same kind
rejected twice, and — the contradiction the element exists to catch — a
`<sce:rejected>` naming the kind the document declares. An anchor that
names no document is `validation/provenance-malformed`, as everywhere
else. The schema (`sce-forge-ext.xsd`) is deliberately looser than the
parser, so that one code carries every fault whether or not the build
compiles the schema in.

### §2.11 Native host actions — `<sce:action>` (W3C SCXML G.7)

Amended by: ADR 0170 (the amendment of order step 6, items 8 and 9): a
`datamodel="sce-static"` statechart that imports a seam
(`<sce:import kind="seam">`) calls every `<sce:action>` through one, as
`name="<alias>.<operation>"` of an operation with no result, each
`<sce:arg name>` a parameter of it; the signature is the seam's, not one
inferred from the call sites, `<Machine>Actions` is bound by
`<Machine>Seams`, and a breach of the operation's contract at the call raises
`error.seam.contract` or `error.seam.timeout` and ends the block. Rust,
C11 (ADR 0170, the amendment for a C11 machine that calls a seam, items 4
and 8: the table `<machine>_actions_t` of a C11 machine has a member per
imported seam, named by its alias, which answers the seam's checked caller)
and C++ (the amendment for a C++ machine that calls a seam, items 4 and 8:
`<Machine>Actions` has a method per imported seam, named by its alias,
which answers a pointer to the checked caller of the seam's C11 header, and
the machine calls the operation through the entry that header declares);
every other lane refuses such a statechart by name.

A `<sce:action>` is a W3C SCXML §G.7 Custom Action Element that
names a host operation dispatched **without a runtime script
engine**. It is the engine-free counterpart, for *effects*, of the
typed `_event.data` guard lowering: the statechart keeps the
operation symbolic (language-neutral SSOT), each argument flows
through the imported EventSchema's typed-payload channel, and the
host supplies the behaviour by implementing a generated trait.

```xml
<transition event="fragment.received" target="assembling">
  <sce:action name="append_fragment_payload" effect="notice">
    <sce:arg expr="_event.data.payload"/>
    <sce:arg expr="_event.data.offset"/>
  </sce:action>
</transition>
```

**Every backend** lowers it, each to its own language's expression of
an interface. One lowering serves all six — the SCXML names the
operation symbolically and the emitter spells it the way a host author
in that language would write it, so the six cannot drift into six
lowerings:

| backend | interface | how the host arrives |
|---|---|---|
| Rust | `pub trait <Machine>Actions` | `Policy<A: …Actions>` type parameter |
| C++ | `struct <Machine>Actions` (abstract) | the machine's only constructor |
| Kotlin | `interface <Machine>Actions` | first constructor parameter |
| Go | `type <Machine>Actions interface` | `New<Machine>Policy(actions)` |
| Python | `class <Machine>Actions(Protocol)` | `__init__(self, actions)` / `create_engine(actions)` |
| C11 | `<machine>_actions_t` (function-pointer vtable + `user_data`) | `<machine>_init_with_actions(sm, &vtable)` |

Parameter types come from the schema field types — Rust `bytes → &[u8]`
and `uint32 → u32`, Go `[]byte` / `uint32`, Kotlin `ByteArray` / `UInt`,
C++ `const std::vector<uint8_t>&`, Python `bytes` / `int`, C11 a
`const uint8_t *` plus its `size_t` length sibling.

Kotlin and Rust also generate `Recording<Machine>Actions`, from the same
signatures: an implementation that performs nothing and records every call, in
order, as a value of its `Call` type (Kotlin: a `data class` per operation, a
`data object` for one with no argument; Rust: a variant of
`<Interface>Call`), read through `calls`. A test drives the machine with it
and no hand-written host: send an event, read what the machine asked the host
to do, answer with an event, check the snapshot. A `bytes` argument is
recorded as a copy, so a recorded call compares by value. The other four
backends do not generate one yet.

#### Effect and realization (docs/adr/0038)

Every `<sce:action>` states whether the machine depends on the host
performing it, with the required, unqualified attribute `effect`:

```xml
<state id="engaged">
  <onentry>
    <sce:action name="start_keepalive" effect="duty" released-by="stop_keepalive"/>
    <sce:action name="note_engaged" effect="notice"/>
  </onentry>
  <onexit>
    <sce:action name="stop_keepalive" effect="duty"/>
  </onexit>
</state>
```

- `effect="duty"`: the machine's correctness depends on the host performing the
  operation. `effect="notice"`: it does not; the host may observe, record or
  drop it. An action with no `effect`, or with a value that is neither word,
  is refused at the element by the grammar (`xml/schema-validation`, which
  names the attribute and the two words); the parser holds the same two
  refusals for a document that was not validated against it
  (`validation/missing-attribute`, `validation/invalid-attribute`). One name carries
  one effect at every call site, because the effect belongs to the one host
  method that serves them (`validation/native-action-signature-conflict`).
- A duty an `<onentry>` takes may name its release with `released-by`: an
  action of the same machine, itself a duty, performed on the `<onexit>` of the
  same state, so every way out of the state releases what the entry took. A
  `released-by` off an `<onentry>`, on a notice, naming no action, naming one
  that is not performed on this state's `<onexit>`, or naming a notice, is
  refused (`validation/native-action-release`). A duty with no `released-by`
  lasts the machine's life.
- **The host declares what it does with the duties.** The generated interface of
  a machine that states a duty carries one member with no default, whose value
  is `performs` or `simulates`; a machine of notices has none and takes any
  host. A machine refuses a host that only simulates the duties where it is
  built with the host, unless the caller accepts a simulated host by name:

  | backend | the member | refusal | accepting one on purpose |
  |---|---|---|---|
  | Rust | `const REALIZATION: ::sce_rust_runtime::ActionRealization` | compile time, in `Policy::new` | `Policy::new_simulated` |
  | C++ | `virtual SCE::ActionRealization realization() const = 0` | `std::invalid_argument` at construction | a trailing `SCE::SimulatedHost::Accept` constructor argument |
  | Kotlin | `val realization: ActionRealization` | `require` at construction | `acceptSimulatedHost = true` |
  | Go | `Realization() sce.ActionRealization` | `New<Machine>Policy` panics | `NewSimulated<Machine>Policy` |
  | Python | `realization: ActionRealization` | `ValueError` at construction | `accept_simulated_host=True` |
  | C11 | `sce_action_realization_t realization` in the vtable | `_init_with_actions` answers `<MACHINE>_START_HOST_ACTIONS_INCOMPLETE` | `_init_with_simulated_actions`, and `_init_with_clock_and_simulated_actions` on a given clock |

  `performs` is a statement the host's author makes about the bodies of the
  methods, in a line a reviewer can find: SCE cannot read the bodies, and an
  empty body under `performs` is that author's false statement and not an
  unwritten fact. A child machine a parent's host answers is built the same way,
  so its duties are checked at its own construction, and the opt-in a caller gave
  the parent covers the children the parent builds. A refused child is not
  started: in generated C++ its constructor throws, and the runtime's pending-invoke
  loop catches a failed start, logs it and continues the macrostep, so the refusal
  is the child's absence and a logged error and not an exception at the parent's caller. The generated recorder
  (`Recording<Machine>Actions`) performs nothing and declares `simulates`.
- **The Interpreter says the same.** `INativeActionHost::realization()` is pure
  virtual, and `StateMachine::start()` refuses a simulating host of a document that
  states a duty unless the host was installed through
  `setSimulatedNativeActionHost`.
- **The manifest publishes the duties.** The stdout manifest's `host_duties`
  lists each site of a duty (`machine`, `action`, `state`, `on`, `released_by`),
  omitted when there is none: published, not enforced
  (`SCE_ERROR_CONTRACT.md` §10.1).
- **The pseudocode says it too:** a native action is a `call <name>:` block whose
  first clause is `effect <duty|notice>`, then `released-by <action>` when there is
  one, then the `arg` lines, and the reading back takes them as written.

The attribute is also what `schemas/sce-forge-ext.xsd` declares for the element,
where a misspelled sibling such as `releasedby` is an undeclared attribute.

**The Interpreter** loads a document at run time and has no interface to
generate, so its host is `INativeActionHost` (`sce/include/runtime/`),
installed with `StateMachine::setNativeActionHost` before `start()` — an
`<onentry>` of the initial state performs its actions during `start()`, the
reason the AOT host is a constructor requirement. The action's `name` is the
operation, and each `<sce:arg expr>` is an expression of the document's data
model, evaluated when the action runs, in document order, to a `bool`, an
integer, a real, a string or `null` (the absent value of an argument declared
`optional<T>`, §2.15); the host answers whether it performed the
operation. An action nobody performs is **not dropped**: no host installed, a
host that answers it provides no such operation, an argument that cannot be
evaluated, and an argument that is no value a host operation takes (an array,
an object, `undefined`) each raise `error.execution` — the rule §scxml-6.4.1
gives an `<invoke>` of a type the processor does not implement — and an
argument that fails stops the action before the host is called. It runs wherever
executable content does (inside an `<if>` too: the Interpreter has no v1
placement rule). A child session an `<invoke>` starts is given the host its parent's
host answers for it (`hostForChild`, "Child sessions" under §2.15).
Until this existed the Interpreter's action parser skipped the element like any
foreign one (§scxml-4.10), and the document's request vanished with no event.
`tests/integration/NativeActionRunsUnderTheInterpreterTest.cpp` holds it, and
`sce-codegen lower` lowers a `sce-static` document's arguments for it, so
`static_host_call` replays on the Interpreter with the same calls the
generated backends' hosts are given.

The host arrives where the machine is CONSTRUCTED on every backend, not
through a setter, and that is a requirement rather than a style: an
`<onentry>` in the initial state performs its act during
initialisation, so a host installed afterwards arrives one act too
late. Five backends make "the host was supplied" a compile-time fact;
C has no way to require a filled function pointer, so
`_init_with_actions` refuses a vtable with a NULL member and returns
`false`, leaving the machine uninitialised rather than running it into
a null call.

No backend's emitted machine carries a script engine for this
construct, so a statechart whose only effects are `<sce:action>`s
compiles under `#![no_std]` on Rust and links without Lua at all on
C11.

v1 acceptance contract (enforced at the validation stage):

- A `<sce:action>` is a **direct child** of a `<transition>`, an
  `<onentry>` / `<onexit>` block, or initial executable content (an
  `<initial>` transition or a history state's default transition).
  Nesting inside `<if>` / `<foreach>` is rejected — that call site is
  conditional or iterated, which v1 does not lower
  (`validation/native-action-placement`).
- Arguments require the triggering event's typed payload in scope,
  which happens only on a `<transition>`. An `<onentry>` / `<onexit>` /
  initial position has no triggering event, so only a **no-argument**
  `<sce:action>` is admissible there; an arg-bearing one is rejected
  (`validation/native-action-argument`).
- On a transition, each `<sce:arg>` is a bare `_event.data.<field>`
  reference (the `name` attribute, when present, names the trait
  parameter). A literal or derived argument, or one whose triggering
  event imports no EventSchema or whose schema is not all-primitive (an
  enum-typed field — the same eligibility rule as the typed-guard
  channel), is rejected (`validation/native-action-argument`).
- An argument's `<field>` must exist on the triggering event's
  imported EventSchema (`validation/invalid-reference` via the
  cross-kind field resolver).
- A `name` that recurs on more than one transition must carry the
  same argument types each time, so one generated trait method
  serves every call site; a divergence is rejected
  (`validation/native-action-signature-conflict`).
- A no-argument `<sce:action>` (e.g. `reset_slot()`) needs no
  schema and lowers to a bare trait call.

An arg-bearing action reads its values from the event's typed
payload, so the triggering event must be raised via its generated
typed inject. An event raised by NAME carries no payload and cannot
supply the arguments; the emitted call is wrapped in that backend's
typed-payload tag check, so the operation does not fire rather than
receiving a zero value the host would take for data. Rust says so as
well as skipping — a debug build `debug_assert!`s, and a release build
compiles the check away so an MCU pays nothing for it.

The construct is engine-free **by definition** — it never degrades to a
runtime fallback. That is why an ineligible argument is rejected at the
validation stage instead: there is no script-engine path to fall back
to, unlike the typed-guard channel one node over.

Until 2026-08-24 only the Rust backend lowered `<sce:action>` and the
other five refused it (`generate/unsupported-feature`). That refusal
was backend coverage rather than a design constraint — validation had
always been language-neutral — and it is retired. What replaced it is
`sce-build/tests/native_action_backend_parity.rs`, which asks all six
emitters the same questions from one place, plus six runtime channels
driving a real host implementation of the same document.

### §2.12 Unsupported `<invoke type>` (W3C SCXML 6.4.1)

Amended by: ADR 0170 (the amendment of order step 6, items 2 to 6): the type
`sce:seam` is SCE's own. `<invoke type="sce:seam" id="<id>"
sce:operation="<alias>.<operation>">` calls an operation of a seam the
statechart imports, one `<param>` per parameter; the call runs as the
invocation starts, its arguments and `_event.data.result` typed by the
operation, and its outcome is `done.invoke.<id>`, `error.seam.contract` or
`error.seam.timeout` with `_event.invokeid` set. A call the operation does
not admit is refused as `validation/seam-call`.

Amended by: ADR 0170 (the amendment for a C11 machine that calls a seam,
items 5 to 7): a C11 machine makes the call too, through the checked caller
its host's table answers. It hands the operation each `<param>` typed, with
no request record and no completion function for the host, and queues the
outcome itself; a text or a byte string a C body answers is read within the
bound the operation declares.

Amended by: ADR 0170 (the amendment for a C++ machine that calls a seam,
items 2 and 5 to 7): a C++ machine makes the call too, over the seam's C11
body, through the entry the seam's C11 header declares over the operation's
checked call, which the machine declares for itself. It hands the entry each
`<param>` typed, declares no request record and no invoker for `sce:seam`,
and queues the outcome itself; a byte string a C body answers past its bound,
or a number no variant of an enumeration declares, refuses the completion
whole, as `error.execution` where the document takes that event.

Amended by: ADR 0170 (the amendment of 2026-12-08 on the marks of a
completion): a field of the completion of a call that answers a record keeps
the mark (`sce:sensitivity`) the record's schema declares on it, so
`_event.data.<field>` of a marked field is a marked value wherever a mark is
judged (a `<log>` writes its marker, docs/adr/0109).

Amended by: ADR 0170 (the amendment for the first seam written above
another, item 1): a call carries an enumeration as a parameter and as the
result. The statechart imports the enumeration from the document the seam
imports it from, judged by the resolved source (an import of another
document of the same name is `validation/seam-call`, naming both sources),
and reads `_event.data.result` against `<alias>.<variant>` of its own import.
An open enumeration (`sce:strict-variants="false"`) is not carried, since a
machine holds a declared variant and nothing else. The Rust machine holds the
value in its own type for the enumeration and crosses it into the type the
enumeration's unit declares, which the seam takes, and back.

Amended by: ADR 0170 (the amendment of 2026-12-07, item 6): a call of an
operation that answers a record carries the record field by field: its
`done.invoke.<id>` holds the record's fields, `_event.data.<field>`, each of
the field's type (an enumeration's in the statechart's own), in place of
`_event.data.result`. The standard seams of the host features
(`sce:std/crypto`, `sce:std/auth`) each answer such a record.

Amended by: ADR 0170 (the amendment for a value that may be absent, item 7):
a call carries a `bool` or an integer that may be absent (`optional<T>`) as
a parameter, given by an expression of that type (`null` among them, a
present value lifted), and a `bool`, an integer or a text that may be absent
as the result or a field of the record an operation answers. Such a
parameter is no field of the call's request: the start site hands the
operation the typed value, and an argument whose evaluation can fail is
`validation/seam-call`. A text that may be absent given as a parameter, and
a byte string or an enumeration that may be absent, are refused on the call,
`validation/seam-call`. A call carries a list of a count (`list<T>[N]`) of
fixed-width integers or of texts as a parameter, given by the name of a list
variable whose element, text bound and count are each within the
parameter's; any other argument, a list an operation answers and a list of
any other element are `validation/seam-call`.

Amended by: ADR 0212: a sign-in through an identity provider is the standard
seam `sce:std/auth/identity.scxml`. A statechart imports it and the two
enumerations of its outcomes and calls `begin` (`provider`, `redirect`,
`lifetime_s`, the seconds the flow may live, from 1 to 3600, and what it
asks of the authentication: `max_age_s`, an `optional<uint32>` of seconds,
`null` where any age will do, and `acr`, a `list<string[256]>[8]` of the
context classes it takes, given by the name of a list variable, empty where
any class will do) and
`finish` (`flow_id`, `callback`, the callback bounded by the named bound
`identity_callback`). `done.invoke.<id>` of `begin` holds `outcome`,
`address` and `flow_id`; that of `finish` holds `outcome`, `issuer`,
`subject`, `email`, `email_verified`, `name`, `issued_ms`,
`multi_factor`, `auth_time_ms` (an `optional<int64>`) and `acr` (an
`optional<string[256]>`), every claim empty, false, zero or absent unless
the outcome is `verified`; `subject`, `email` and `name` are personal
values there, as the record marks them. No grammar, diagnostic
or lane is added: the call is a call of a seam as above.

An `<invoke>` whose `type` names no processor this platform
implements is **accepted, not rejected as malformed**: §scxml-6.4.1
defines the case — the processor "MUST place error.execution in the
internal event queue" — so the document is valid SCXML with a
defined meaning. Its entire observable is that one raise at invoke
time. No child session starts, `done.invoke.<id>` never fires, and
state exit has nothing to cancel.

```xml
<state id="probe">
  <invoke type="urn:example:no-such-processor"/>
  <transition event="error.execution" target="handled"/>
</state>
```

The supported set is closed: the `scxml` shorthand, the SCXML
processor URI with and without its trailing slash, and
`sce:mesh-rpc` (SCE_MESH.md §9.5). `typeexpr` resolves the type at
runtime and is therefore never classified at build time.

Both engines raise the same event, by different routes:

| Engine | §6.4.1 behaviour |
|---|---|
| Interpreter | `InvokeHandlerFactory::createHandler` returns null for a type outside the supported set and `InvokeExecutor::executeInvoke` raises `error.execution`. |
| AOT — C++ / Rust / Kotlin / Go / Python / C11 | The `<invoke>` is deferred at entry and the raise fires at macrostep end, preserving §scxml-6.4 ordering. Leaving the state first cancels the pending entry along with every other deferred invoke, so a machine that exits before the macrostep boundary raises nothing. |

No backend refuses the document. Refusing it would be a conformance
break rather than a coverage boundary: §6.4.1 assigns the construct a
meaning instead of declaring it malformed, so an AOT target that
rejected it would reject valid SCXML. The `<sce:action>` refusal above
is not a precedent here — that construct is an SCE extension with no
W3C meaning to preserve.

Accepting the document while emitting no raise is the failure this
subset clause guards against, because it reproduces the original
defect, in which the `<invoke>` vanished from the model entirely and
AOT produced no observable at all where the Interpreter produced one.
Wiring one backend does not close it for the rest: the model variant
that carries the unsupported invoke is skipped by each template's
`scxml`-family filter unless that backend is wired explicitly, so the
silent drop moves from the parser into the templates rather than
disappearing.

The runtime witness is
`integration_resources/invoke_unsupported_type/invoke_unsupported_type.scxml`,
driven on all seven channels (C++ Interpreter + AOT, Rust, Kotlin, Go,
Python, C11). It rests in its `probe` state and never completes on any
channel that drops the `<invoke>`.

#### Types the host runs (`--host-invoker TYPE`)

§6.4.1 leaves the invokable set to the platform, so a host may run a type
of its own. A build that declares `--host-invoker TYPE` makes every
`<invoke type="TYPE">` a start the host serves instead of the raise above.
The lifecycle is the W3C one, and the six AOT engines hold the bookkeeping,
not the host:

- **Start.** When the macrostep that entered the state settles, the host's
  registered invoker receives the request: `src` (or `srcexpr`, evaluated
  now), each `<param>` (a repeated name keeps every value, in order), the
  `namelist` values, the `<content>` (or `contentexpr`), and a **token**
  that identifies this start of this invoke. A declared type with no
  invoker registered raises `error.execution`.
- **Completion.** The host reports it with the start's token, and the
  document receives `done.invoke.<id>` — or the generic `done.invoke` when
  it names no specific one — with `_event.invokeid` set. A completion is
  accepted at most once, and only while its start is still running: one
  that arrives after the state exited, after a restart, or a second time is
  refused, as is a `done.invoke` for a host-run invoke raised through the
  ordinary event API.
- **Failure.** The host may instead report that the run failed, through the
  same door and under the same rules, and the document receives
  `error.invoke.<id>` — or the generic `error.invoke` — with the host's data
  and `_event.invokeid`. A run ends once, by completion, failure or
  deadline, whichever comes first. Either report may name the
  `_event.origin` / `_event.origintype` it carries, for a host whose
  invocation stands for another party (a Mesh router's `sce:mesh-rpc` names
  the peer that answered, SCE_MESH.md §9.5); left empty it carries what a
  host completion always has. The calls: Rust `fail_host_invoke` /
  `complete_host_invoke_from`, Go `FailHostInvoke` /
  `CompleteHostInvokeFrom`, C11 `_fail_host_invoke` /
  `_complete_host_invoke_from`, and `failHostInvoke` / `fail_host_invoke`
  beside an optional origin on the completion in Kotlin, C++ and Python.
- **Cancel.** Leaving the state cancels a start still running, once, with
  its token. A start that never ran or already completed is not cancelled.
- **Deadline.** The reserved `<param name="_sce_deadline_ms">` is the
  engine's and is not handed to the host. Its value is one or more ASCII
  digits, optionally followed by `.` and one or more `0`, within a signed
  64-bit count — one grammar for every runtime, held to
  `sce-build/tests/fixtures/host_processor/host_invoke_deadline_values.json`.
  If the deadline passes while the start is still running, the host is told
  to stop and the document receives `error.invoke.<id>` (or the generic
  `error.invoke`) with `_event.invokeid` set and `_event.data` the string
  `"deadline"`; a completion before it disarms it. A value outside the
  grammar raises `error.execution` and starts nothing. No `<cancel>` reaches
  a deadline. `sce:mesh-rpc` accepts the same name beside its own
  `_mesh_deadline_ms` (SCE_MESH.md §9.5).

The witness is `sce-build/tests/fixtures/host_processor/statechart_host_invoker.scxml`,
driven on the six AOT channels.

#### Typed interface — `sce:request` / `sce:result`

- Amended by: ADR 0109 (step 4 of its order of work): an enum field in a
  `sce:request` record, under `datamodel="sce-static"`, held to a value of its
  own enum where it is written, crossing as the name its enum declares and read
  back by that name on the Rust and C++ lanes; every other lane refuses it by
  name (`docs/adr/0109-a-server-on-the-public-network-keeps-what-it-owes-bounds-what-its-clients-cost-and-is-upgraded-in-place.md`).
- Amended by: ADR 0109 (D14): `sce:entry` on an `sce-host-audit-append`, whose
  `entry` is a record of the schema it names, crossing as its JSON payload, and
  `sce:sensitivity` on a field of an event schema, whose marks the build writes
  into the request's `sensitivity`; `validation/audit-entry-schema`.
- Amended by: ADR 0109 (Open question 9): a mark of `sce:sensitivity` holds in
  a `<log>` too, which writes `sce-secret` or `sce-personal` in place of a
  value read from a marked field (§2.15, "What a `<log>` shows").
- Amended by: ADR 0109 (D9, its record-level half; ADR 0107, Open question 1):
  `sce:payload` on the four COSE operations, whose request's byte string is the
  record it names as its deterministic CBOR, and whose completion's byte string
  is that record, the result's record derived by the build; Rust and C++ only;
  `validation/payload-record-schema` and the failure `not_a_record`.
- Amended by: ADR 0109 (D17): the signing and sealing records name their
  bounds (`cose_payload`, `cose_signed`, `cose_plaintext`, `cose_sealed`),
  which `--limit` moves, and a build whose bounds break a relation of the
  table of standard types is refused; `codegen/standard-host-bound-relation`.
- Amended by: ADR 0193 (D6): a `<param>` of a request field the library marks
  `secret` is a read of a field an event schema marks `secret`, or the empty
  literal; `validation/secret-request-field-unmarked`
  (`docs/adr/0193-a-document-imports-a-mac-key-into-its-hosts-key-ring-under-the-algorithm-it-names-from-a-field-it-marks-secret-and-sha-1-serves-only-as-the-hash-of-hmac.md`).

A host-run invoke may name the records its request and its completion
carry, each an alias of an imported event schema:

```xml
<sce:import kind="event-schema" src="perm_request.scxml" as="PermRequest"/>
<sce:import kind="event-schema" src="perm_result.scxml" as="PermResult"/>
...
<invoke type="x-app-host" id="perm" sce:request="PermRequest" sce:result="PermResult">
  <param name="scope" expr="'storage'"/>
  <param name="reason" expr="why"/>
</invoke>
```

`sce:request` makes the request a record: the `<param>`s are the schema's
fields, one each, so the host receives exactly one value per field and no
other parameter. `sce:result` types `_event.data` of that invoke's
completion, `done.invoke.<id>` — bound by the invoke, not by an event name,
so it does not conflict with the rule that refuses an event schema on
`done.invoke.*`. A guard reading a result field lowers natively like any
schema'd event's, and a completion whose data is not the record is refused
as any typed payload the data does not fit is: refused whole, with no
transition selected for it, and `error.execution` taken in its place
(docs/adr/0086, section 4.2). Such a completion has no typed inject seam (`raise_…`):
the engine accepts a host-run completion only through its completion call,
which checks that the start is still running. The generic `done.invoke`
stays untyped — several invokes share it.

Under `datamodel="sce-static"` a `<param>` of a typed request may be an
expression of the machine's fields, and is held to the field it supplies where
it is written (`scxml/static-datamodel-rule`): an integer whole in the field's
range (the same signedness and no wider, or an unsigned one into a wider signed
field), a real no wider than the field's, a bool, and a text or a byte string
whose bound by its type is no more than the field's `sce:max-size`
(docs/adr/0086, section 8.6 (c)): a variable's `sce:capacity`, the `string[B]`
or `bytes[B]` of a field of a record the machine holds, a literal's bytes, the
sum of a join's parts, the bound a call's callee declares on what it returns. A
value no type bounds is refused, naming the part of it that has none. A text
stands in a field of bytes as the bytes of its UTF-8 (SCE_FORGE.md §3.4, "Typing
convention"): its bound is counted in those bytes, a literal's included, and it
crosses as the byte string they are. A byte string is refused in a field of text,
since not every byte string is UTF-8 text. A computed
value that fails when the invocation starts, a checked operation overflowing, is
an argument that cannot be evaluated: `error.execution`, and the host is never
asked. The standard host features (docs/SCE_HOST_FEATURES.md) are typed
host-run invokes of this kind.

A typed request is held to its record where the invocation starts: each
`<param>`'s value, as the data model evaluated it, must be one its field's
type holds — a whole number within the declared width for an integer field
(refused rather than narrowed), a finite number for a fractional one, a
truth value for `bool`, a text for `string`, and for `bytes` a text of
characters up to U+00FF no longer than `sce:max-size`. A value that cannot
be evaluated or does not fit is an argument that cannot be evaluated
(§scxml-6.4.1): `error.execution`, and the host is never asked to start
the invocation — unlike an untyped `<param>`, which is reported and left
out, because the host was promised the whole record. The request still
crosses as text, each value spelled as its field's type spells it, so the
generated adapter below reads it back without a way to fail.

For each declared `type` the document types an invoke of, the backends
generate the host's side: the request and result records, an invoker
interface with a `start_<id>` taking the request record and a
`cancel_<id>` per typed invoke, an adapter that registers that interface
as the type's handler — dispatching by invoke id, and handing an invoke of
the same type the document does not type to a fallback handler the host
supplies with it — and a completion taking the result record. The
engine's own contract is unchanged; the interface is generated above it.

Every name of that interface is built from the invoke's id, in the case of
the backend, between a half and a tail that no name the engine or the
machine fixes begins and ends with (docs/adr/0213, step 8b), so an invoke
may have any id. Where the completion stands among the engine's own
functions it is `complete_invoke_<id>` (Rust, a function of the engine;
C11, `<machine>_complete_invoke_<id>`) or `completeInvoke<Id>`, with
`postCompleteInvoke<Id>` for a host on another thread (C++ and Kotlin,
members of the machine); elsewhere it is a function of the package or
module: `Complete<Machine><Id>` (Go), `complete<Machine><Id>` (Swift),
`complete_<id>` (Python). The records are `<Machine><Id>Request` and
`<Machine><Id>Result` (`<Id>Request` and `<Id>Result` on C++ and
Python), and on C11, whose one namespace holds every name of a machine,
`<machine>_invoke_<id>_request_t` and `<machine>_invoke_<id>_result_t`.

**A field that may be absent** (docs/adr/0055, step 10). A `sce:result` schema's
field may be `optional<T>` of a number, a `bool`, a text or a byte string: the
host completes the invocation with the record's JSON, which spells an absent
value `null`, its key written all the same, and a completion that leaves the key
out is refused as any typed payload the data does not fit is. The record the
generated interface hands the host holds the field in the backend's one optional
type (`Option<T>`, `T?`, `optional.Of[T]`, `Optional[T]`, `std::optional<T>`, and
in C11 the struct `sce_optional_<elem>_t`, whose text or byte string declares the
`sce:max-size` its buffer is declared over and is refused by name, as a feature
the backend does not lower yet, otherwise), and its `wire()` writes `null` for an
absent field, so the machine reads the completion's field as any optional value
(`_event.data.f`, narrowed by a test). A `sce:request` schema may not hold one: a
request is text, and a `<param>` that cannot be evaluated is left out of an
untyped one, so a key that is not there already means that and the carrier has no
spelling of absence left. The field is declared as its present type and the
`<param>` writes `x ?? d`.

**An enum field of a request** (docs/adr/0109, step 4 of its order of work). A
`sce:request` schema's field may be `enum:E`, under `datamodel="sce-static"`. The
`<param>` that supplies it is held to a value of that enum where it is written
(`scxml/static-datamodel-rule`): a variant (`E.<variant>`, through the document's
own import of the enum document the record imports, under any alias) or a
variable of it; a text, a value of another enum and a value that may be absent are
refused, and a text literal is refused at parse as a literal of any field that
holds no text is. The value crosses to the host as the name its enum declares for
it, which is what a host that reads the request untyped reads. The Rust and C++
records hold the field in the machine's own type for the enum (no default is
derived for a Rust record that holds one), and their adapters read it back by
that name (`from_sce_name` and `FromStr` in Rust, `<type>FromSceName` in C++).
Every other lane, the Interpreter included, refuses the machine by name where it
is written for that lane: `generate/unsupported-feature`, naming the invoke, the
field and the lanes that read one. A `sce:result` schema still holds no enum
field: the completion's record is read by a payload lift that reads none.

**A field a request marks secret** (docs/adr/0193, D6). Under
`datamodel="sce-static"`, the `<param>` that supplies a field a `sce:request`
schema marks `sce:sensitivity="secret"` is a read whose last step is a field an
event schema marks `secret`: `_event.data.f`, or `v.f` and `v.r.f` at any depth
of a record variable, the mark read from the record the step before reaches. The
empty literal, which holds nothing, is the one other value taken (a derivation
from a key leaves `secret` empty). Anything else is refused where it is written
as `validation/secret-request-field-unmarked`, naming the field, the expression
and the repair, before the request's fields are typed: a literal, a plain
variable, a whole record, a field of no mark inside a record a marked field
holds, and a value computed from marked places (a conditional, a concatenation),
since the rule follows no mark through an expression. The rule is the build's,
so it holds on every lane. The standard library marks an import's `material`, a
derivation's `secret`, a password and a stored hash
(docs/SCE_HOST_FEATURES.md, sections 7 and 13).
`sce-build/tests/a_secret_reaches_its_host_only_from_a_marked_place.rs` holds
it.

Refused at parse, on the row that shows the problem:

- `validation/typed-invoke-schema` — the attribute sits on an invoke SCE
  runs itself (`scxml`, `sce:mesh-rpc`) or one whose type is `typeexpr`;
  the invoke has no `id` (the generated interface is named after it); the
  attribute is empty; the alias names no imported event schema; the
  schema is a `sce:result` and has an enum-typed field, an optional one
  included, which the completion's payload lift does not read — declare it
  as its underlying integer type; the schema is a `sce:request` with an
  enum-typed field and the document's data model is not `sce-static`, which
  alone holds a value of the machine's own enum; or the schema is a
  `sce:request` and has a field that may be absent, which a text carrier has
  no spelling for (naming `??`).
- `validation/typed-invoke-request` — a `<param>` the schema lacks, a field
  no `<param>` supplies, a name given twice, a `namelist` / `<content>`
  beside the typed request, or a string literal its field cannot hold (a
  literal is the one value known before run time, so it is held to its
  field here rather than where the invocation starts).

### §2.13 Hybrid `<invoke>` — `srcexpr` / `contentexpr` (W3C SCXML 6.4)

An `<invoke>` that names its child through an expression rather than a
literal `src` or an inline `<content>` is **accepted on every
backend**, and §3.1 used to say the opposite. What it generates is a
*hybrid* invoke: `generate_hybrid_child_scxmls` synthesizes one
`<document>_hybrid<N>.scxml` per hybrid invoke — a stub whose only
state is an immediate `<final>` — and the parent instantiates that
child. The generator states the reasoning where it writes the stub: an
immediate-`<final>` child produces the §scxml-6.4 `done.invoke`
sequence "regardless of what the original SCXML expression would have
named".

```xml
<state id="a">
  <invoke type="scxml" srcexpr="pathVar"/>
  <transition event="done.invoke" target="b"/>
</state>
```

The contract every AOT backend implements — C++, Rust, Go, C11, Python
and Kotlin, with no row for any of them to differ in — is therefore
"the expression evaluates at invoke-fire time" (§scxml-6.4.3), not
"the evaluated string selects the child". The C11 template says so in
as many words,
and a failure to evaluate raises `error.execution` under one wording on
all six (`sce-build/tests/one_wording_for_an_invoke_expression_failure.rs`).

⚠ The consequence for an author is one sentence, and it is now a
choice rather than a limit: **declare `sce:candidates` and the value
selects among them; declare none and the child is the stub.**

```xml
<invoke type="scxml" srcexpr="pick"
        sce:candidates="chosen.scxml other.scxml"/>
```

With a set declared, the build generates one child per candidate and
the runtime picks by the evaluated value, matched on the document STEM
so `file:x.scxml`, `./x.scxml` and an absolute path all name one child.
A value naming none of them raises `error.execution` — the same answer
the Interpreter gives when a document will not load. Three refusals
guard the declaration at build time: beside a `contentexpr` (which
PRODUCES a document rather than naming one, so there is no finite set),
two entries sharing a stem (two documents claiming one answer), and an
attribute written and left empty.

Without a set the residue stands: the child is fixed at build time and
a child reached through `srcexpr` **does nothing**. That is the right
default rather than a gap — a build cannot know what an expression will
compute, and inventing a candidate set would be the generator guessing.
`--deploy` changes none of this; it writes the same stub.

How the child was named decides which document runs; it does not change
what the invoke's **arguments** are. A hybrid invoke's `namelist` and
`<param>`s are evaluated in the invoking session exactly as a static
invoke's are (§scxml-6.4.1): an unreadable `namelist` name is one
`error.execution` and no child, a failing `<param>` is reported and its
pair left out, and a value reaches the child only under a name the
CHOSEN candidate's own top-level `<data>` declares (§scxml-6.4.3). The
arguments are read after the value has chosen a candidate, so a value
naming none of them reads nothing — the Interpreter's order, which
loads the document first. Measured 2026-09-28: every AOT channel
evaluated none of them, the parser did not keep a hybrid invoke's
`namelist` at all, and each candidate was started with the invoke-level
child metadata, which a hybrid invoke never populates. The witness is
`integration_resources/a_hybrid_invoke_carries_its_arguments/`, whose
two candidates declare different names so a filter by the wrong one
leaks a name into the child the value chose.

**A hybrid `<invoke>` under `datamodel="sce-static"`** is the same declaration,
typed. A machine of this model has no script engine, so what the declaration
promises is held to what a machine can compute from its own fields, and what it
cannot is refused where it is written (`scxml/static-datamodel-rule`):

- `srcexpr` is a string the machine computes from its fields when the
  invocation starts. One that cannot be computed — a checked integer
  operation that overflows — is an attribute that cannot be evaluated:
  `error.execution`, and nothing starts. A `srcexpr` that is not a string is
  refused.
- `sce:candidates` is required. A hybrid invoke that declares none has no
  finite set of children to lower, and one whose `<content expr>` PRODUCES the
  child's document has none either; each is refused, and a document that
  must start a child by its text names it in `src` or in-line.
- Every candidate is a `datamodel="sce-static"` document this build read,
  beside the document, because a value has to arrive in a typed variable of
  it.
- The value names a candidate by the STEM of the document it names: the text
  after the last `/` or `\`, without a `file:` scheme, without the extension
  after its last `.`. The rule is one for every engine and for the build, which
  reads each declared candidate by it (`tests/document_stem/document_stem.json`
  is the table each is held to), so `file:x.scxml`, `./x.scxml` and an
  absolute path name one candidate and a value naming none of them is
  `error.execution`.
- The invoke's `<param>`s and `namelist` go to EVERY candidate, and each keeps
  what it declares a variable for (§scxml-6.4.3), typed against THAT
  candidate's variable. A candidate that declares none for a name evaluates the
  argument and leaves it out, and an argument that cannot be evaluated is
  reported (§scxml-5.7.1) whichever candidate was chosen: an argument is the
  invoke's, not the child's. A name no candidate declares would be dropped by
  every one, which is refused as a static child's is.

`static_invoke_hybrid.scxml` and its two candidates (`static_hybrid_first`,
`static_hybrid_second`) run four phases — a `file:` value, an absolute path, a
value whose `extra` cannot be held, and a document not declared — and each
`done.invoke` adds a power of ten, so the sum and the two errors say which
candidates ended and what was reported. Rust, Go, Kotlin, Python, C++ and C11
drive it (`a_static_hybrid_invoke_starts_the_candidate_its_value_names` in each),
and each is held to the stem table.

A machine that holds a hybrid `<invoke>` has the save API (§2.15, "Saving and
restoring"). A format-1 saved state names the invocation by its id and not the
candidate that was running, and a restore starts it again as entering the state
would: the start reads `srcexpr` from the restored variables and hands the
arguments' current values to every candidate. A format-2 state records the
candidate that was running with its whole state, and a restore resumes it whatever
`srcexpr` reads now (docs/adr/0045). Rust and Kotlin, the backends that have the
API, drive it (`a_static_hybrid_invoke_is_started_again_by_a_restore` in each;
Rust writes format 2 and holds both).

The Interpreter runs one once it is lowered (§2.15, "It runs once lowered"):
`sce-codegen lower --out-dir` writes the document and each candidate, lowered,
into one directory, the `srcexpr` becomes a call of the library's `candidate`,
which reduces the value to its stem by the same table and answers the file name
the lowered candidate is written under, and the Interpreter loads that file from
beside the invoking one. A value naming no declared document throws, so the
attribute cannot be evaluated: `error.execution`, and nothing starts.
`static_invoke_hybrid.scxml` runs under it as on the others, to 111 and two
errors (`AHybridInvokeStartsTheCandidateItsValueNames`).

The runtime witness for the selection itself is
`integration_resources/invoke_candidate_selects_the_child/`, driven on
all seven channels. Its two candidates announce themselves differently,
so the right child, the wrong child, a failure to load and a stub each
rest in a different state — the discriminator the note below says no
fixture had.

⚠⚠ Two of the six did not hold that contract when it was written down,
and both are recorded here rather than quietly repaired:
**Python** evaluated nothing at all, so a failing expression raised
nothing and the child started as though the document were fine.
**Kotlin** resolved the value into a document through
`ScxmlRuntimeInterpreter` — an interpreter fallback inside an AOT
backend, which ARCHITECTURE.md forbids, and one that could not ship:
that class lives in this repository's Kotlin **test** module, so every
generated file carrying a hybrid invoke imported a symbol a consumer's
runtime does not have and did not compile for them. It now spawns the
same stub as the rest.

⚠⚠⚠ What Kotlin lost when it moved onto the stub — it was the one AOT
channel whose child was the document the expression named — is what
`sce:candidates` gives back, and to all six rather than to Kotlin
alone. The sequence was wrong, and saying so is the point: the
capability was removed before its replacement existed, so the product
did less for the length of that gap. The replacement is not a
Kotlin-shaped patch; it is the build knowing a set and the runtime
choosing from it, which is why every backend has it now.

⚠⚠ No fixture's oracle can currently tell a stub from the named
document, which is why the divergence above could persist unremarked.
Conformance fixture 216 exists to prove that a `srcexpr` is evaluated
at runtime rather than at parse time — its own comment says the
invocation "will fail" if the pre-assignment value is used — but the
document it names is itself an immediate `<final>`, so a stub and the
real child are indistinguishable by `done.invoke` alone. What 216
pins on the static path is that evaluation happens and that
`done.invoke` arrives in order. What it cannot pin is the thing it was
written to test.

### §2.14 Names the generated code spells

A name an `sce:` element declares or refers to — a codec field, an
import alias, an enum variant, an algorithm variable, a native action —
and a forge document's `<data id>` reach generated source verbatim, in
C, C++, Kotlin, Rust, Go and Python, and forge expressions read them by
name. Each is held to one grammar, the **code identifier**: an ASCII
letter or `_`, then ASCII letters, digits or `_`. A reference through a
record (`header.S`, `telemetry.reset`) is code identifiers joined by
`.`. So is the name of a `<sce:action>` of a statechart that imports a seam
(§2.11, docs/adr/0170, the amendment of order step 6, item 8),
`<alias>.<operation>`: a reference through the import to an operation the
seam declares, each part a code identifier; that it names one imported seam
and one operation of it is `validation/seam-call`'s. In a statechart that
imports no seam an action's name is one code identifier. The `target` of a statechart's `<sce:append>`, `<sce:put>`, `<sce:remove>`
and `<sce:clear>` is a place (docs/adr/0108, D12): a code identifier followed by
`.field` steps, each a code identifier, and `[key]` steps, each an expression
judged as one where the statement is judged (`slots[k]`, `rows[peer].tags`). A
violation is refused at parse, on the attribute's own line, as
`validation/malformed-code-identifier`.

A code identifier of that shape is also refused when it is a word one of
the languages a document is generated in or run in reserves, as that
language spells that kind of name:
`override` (Rust), `pass` (Python), `object` (Kotlin), `auto` (C++) for a
`<data id>`, and `self` for a variant, which Rust spells `Self`. For C
and C++ a reserved word includes what the preprocessor takes first: a
macro the C library headers define (a const `eof` is `EOF` there) and a
name the standard reserves to the implementation (beginning `__`, or `_`
and a capital). The
spelling differs by kind and by backend — a const is `UPPER_SNAKE`
everywhere, so a const `default` is `DEFAULT` and is accepted; a variant
is `Pascal` in Rust and C++, so a variant `match` is `Match` and is
accepted — and a name that never becomes an identifier (a reference, a
`cycle` id, a `fold` binding) is not asked at all. It is refused for
every backend at once, as `validation/reserved-code-identifier` naming the
language and the spelling, rather than escaped per backend: these names
are spelled at many sites per kind, and an escape at some of them is a
mismatch at the rest. The Interpreter is asked as a backend is, of the
ECMAScript document it runs (`ecmascript`, the eighth language of the rule;
docs/adr/0213, D11): that document holds a variable of a
`datamodel="sce-static"` statechart (§2.15), and a parameter, a local and a
constant of an algorithm, under the name written, so none of them is a word
ECMAScript reserves (`function`, `instanceof`, `new`, `debugger`; `eval`,
`arguments` and the words strict code reserves, since the script engine
writes a variable in a strict function) or one of the three values no script
can write (`undefined`, `NaN`, `Infinity`). No other kind of name reaches
that document as an identifier, and no other is asked. A statechart's
`<data id>` is not held to this; where it becomes a typed reader, the
reader is escaped or withheld instead (`unreadable_variables`,
`SCE_ERROR_CONTRACT.md` §10.1).

A parameter of a repeated content-line property is refused the same way,
for a reason of its own. Each line of such a property is read into a record
that holds the line's parameters beside its value, and every backend names
that value `value`, or `values` where `sce:separator` makes it a list; C11
also holds `value_len` beside a text, and `values_len` and `values_count`
beside a list. A parameter spelled as one of them, in the spelling a backend
gives a record's member (snake_case in Rust, Python and C11, Pascal in Go, as
written in C++, Kotlin and Swift), would declare that member twice: a
duplicate field in Rust and C11, and in Python one dataclass field whose
second annotation replaced the first, so the parameter was read in the
value's place. It is refused as `validation/reserved-code-identifier`,
naming the first such backend and its spelling, with the reason in the
message. The record's member is not renamed instead: an author may write any
code identifier, so no name is one an author cannot reach. A parameter of a
property that occurs once is a member of the codec's value, beside the
property's own entry, and is not held to this.

A codec that declares a `<sce:variant>` is held the same way to the members
its value holds for the variant. Every backend holds the arm in a member
named `body`, and the value of a codec whose variant takes its tag from the
caller (no `tag` attribute) answers that tag by a member `tag`: a method in
Python and C++, `Tag` in Go, a property in Kotlin and Swift. A field, flags
carrier, list, chain, embed or positional `<data>` spelled as one of them, in
a backend that holds the member beside the author's, and a flag whose
accessor is spelled so in C++, Go or Python, would declare it twice: a
duplicate member in most backends, and in Python a dataclass field whose
default was the method `tag`. Swift and C11 refused such a document by name
when they printed it and the rest generated it; it is refused at parse, for
every backend, as `validation/reserved-code-identifier` with the reason in
the message. A field named `tag` beside a variant with a tag of its own is
no member of the variant's and is accepted, as `codec_origin_choice` writes
it.

A parameter of a host operation, an `<sce:arg name>` of a host's act, keeps
the name the document gives it in every backend's interface, and the names
the generator writes beside it are in a space of the generator's own: `sce`
and every name whose first word is `sce` (the C11 act's first parameter
`sce_user_data`, which the table's `user_data` is handed back in, the
`sceArguments` a traced host builds, a recorder's `sce_tell` or
`sceRecorded`). A parameter in that space, in any backend's spelling, is
refused, and so is one spelled as a name of the runtime that a traced host or a
recorder reads unqualified beside the parameters: `optional` in Go, `Call`,
`Json`, `LinkedHashMap` and `SavedValues` in Kotlin, `SavedValues` and
`writeJSON` in Swift. Each is refused as
`validation/reserved-code-identifier`, naming the first such backend and its
spelling, with the reason in the message (docs/adr/0213, amendment of
2026-12-09). Every other name is taken, `user_data` among them. An argument of
a call of a seam names the parameter its seam declares and is not held to
this.

Python has a second kind of refusal, for a name that is no keyword and
still cannot be the author's. A generated Python decoder is one function
that reads from `cursor`, calls `bytes(…)` and `range(…)`, builds its
result with `cls(…)` and binds a local per field in that scope, so an
author's names and the generator's own met there: a field called `bytes`
made `bytes = bytes(raw)` an `UnboundLocalError`, one called `cursor`
replaced the cursor, one called `cls` made `cls(…)` a call on an integer —
accepted, generated, and wrong. The decoder now binds a field's value under
`f_<field>`, a prefix nothing the generator writes begins with, so a field
called `len`, `bytes`, `list`, `body`, `value` or `raw` works and nothing
about it is refused. What cannot be kept apart that way is a name that is
itself the public name: a codec field is the dataclass attribute, a flag
its accessor, a flag-input a parameter of `decode` and `encode`. Those are
refused, as `validation/reserved-code-identifier` with the reason in the
message, when the generated class or call already uses the name for
something else: `decode`, `encode` and `encode_to_bytes` (methods every
generated codec class defines) and `_decode_at` (the read a CBOR map's and
a content-line component's `decode` makes, a method of its class, which a
field declared before it would take as its default), `classmethod`, `field`
and `property` (what
the class bodies of the value and of the `Protocol` its source satisfies
evaluate while they are built), any `__x__` name, and for a
flag-input `cls`, `cursor`, `self`, `w`, `tag`, `parent_flags` or a name
beginning `f_`. A positional codec's field is a field however it is written:
a `<data>` that carries `sce:byte` is read as a `<sce:field>` is and is held
under its id the same way, so it is refused the same names; a `<data>` that
is the input frame, or carries no byte, is no field. An entry of a CBOR map
or of a content-line component (a
`<data>` that is not the input frame, a line's parameter too) is an
attribute of the value's dataclass, or of a line record, and a member of the
`Protocol` its source satisfies, so it is refused the same names a codec
field is. What a class body can name where it is called instead it names
there: a list's default is made by `field(default_factory=lambda: [])`, an
enum's default, of a map's or a component's entry and of a positional
codec's field alone or in a group's arm, by a lambda as well, so a field
spelled as the module alias the enum is imported under is not read in its
place, and a CBOR map
reads a record by a function of the module rather than a `@staticmethod`,
so `list` and `staticmethod` are names an author may use. The lists are not
written by hand:
`a_python_codec_keeps_an_authors_names_apart_from_its_own` derives each
from the committed Python output and from the Python it generates of the
CBOR and content-line documents it names, fails when a template change makes
one stale, and runs every Python builtin and every name that output uses as a
field of each shape that binds a local, an entry of a map and a property of a
component, reading the field back from a decoded value and from one made by
default.

Go was measured, not assumed. It keeps its own locals apart from an author's
names, so the Python defect was not expected there; but a Go struct holds a
field and a method in one table, every codec struct carries `Encode` and
`EncodeToBytes`, and a codec Go prints from its plan (docs/adr/0081 step 4)
presents a member by an exported method of its Pascal name and holds it in an
unexported field of that name with the first letter lowered. That field is a
Go keyword for `chan`, `go`, `map`, `range` and `select` (and for `Map` or
`map_`), words no other backend reserves, so a codec member is refused in the
document in that spelling as well as in its Pascal one. The names are derived
as the Python oracle derives them — every identifier that at least three
committed Go outputs use, each as written and in the snake_case an author
would write for it, joined with Go's universe scope and its keywords, each as
written and capitalized — and
`a_go_codec_keeps_an_authors_names_apart_from_its_own` gives each to a field of
the same eleven shapes, builds every generated package, runs the ones that
build (a frame decoded and encoded back, the field read back through
reflection) and finds none that breaks, printing how many names it gave, how
many the document refused and how many modules it ran. Before the unexported
field's spelling was asked, the five keywords broke nine of the eleven shapes (45 renamings,
`syntax error: unexpected chan, expected field name or embedded type`). What stops `Encode` and `EncodeToBytes` is the
method list above, which is compared as snake_case, so `encode` and `Encode`
are one name to it; with `encode` taken off the list, 22 renamings fail with
`field and method with the same name Encode`, which is the oracle shown able to
fail.

The other forge kinds whose Python is a function — algorithm, condition,
filter, interpolation, lookup, observer, transform, validator — meet the
same question with the author's names as the function's own locals, and
refuse nothing for it. A name that the function's code would otherwise hide
is spelled with a trailing `_` (PEP 8's spelling), and only that name: an
algorithm variable called `len` is `len_`, so `n = len(data)` still calls the
builtin; a validator input called `abs` is `abs_`, and `delta` no longer meets
the template's own temporary, which is `_delta` now. The escape is a shift, so
an author's own `len_` is `len__` and two names never meet at one spelling.
One function spells the declaration, every read and every call, so a name
cannot be escaped in one place and not another — an interpolation input
written `engineRpm` was declared `engine_rpm` and read as `engineRpm`, a
`NameError`, until its body was spelled by the same function. A record field
of a transform's outputs is an attribute and is not escaped: a host reading
`outputs.abs` by name still finds it. The names escaped are
`PYTHON_GENERATED_NAMES` in `sce-build/src/forge/generator.rs`, and
`a_python_kind_keeps_an_authors_names_apart_from_its_own` runs every document
of those kinds with each name it declares renamed to each builtin and each
name the kind's committed Python uses, and compares what the generated module
does — about 15 000 renamings — and a second test fails when the committed
output starts to use a name that list does not carry.

The same kinds in Go were measured the same way and were not safe. A Go
function writes an author's name as written, in the scope of the predeclared
names its body calls, so `a_go_kind_keeps_an_authors_names_apart_from_its_own`
renames every name each document declares to every predeclared identifier,
every package a generated file imports and every name the kind's committed Go
uses, builds the result, and its first run found 1 982 of about 14 000 accepted
renamings that did not compile. The causes were four. An `<sce:param name>` was
the one declaration of the function that was not held to the reserved-word
check, so a parameter called `for` or `func` was accepted and generated; it is
refused now, as a variable is. A local that hides a predeclared name or a
package the body names (`len`, `uint16`, `math`, `lookup`) is spelled with a
trailing `_`, by one function (`go_local_spelling`) for the declaration, every
read and every call, as a shift, so an author's own `len_` is `len__` and two
names never meet. What the generator itself declares inside a function — the
receiver, the queue of an observer, the temporary of a rate-of-change check —
is under the prefix `sce` (`sceSelf`, `sceEvents`, `sceDelta`), and so are the
package-level tables (`sceKeys`, `sceValues`, `sceAxisRpm`), which an author's
`values` or `axisRpm` used to hide or redeclare; a name that begins `sce` is
shifted off them. And the names a file declares at the package level at a
fixed spelling (`ValidationResult`, `ForgeDomainTag` and its constants, a
lookup's `<Output><Value>` constants) are kept off the locals that read them,
and an observer monitor called `Update` is a struct field beside the method of
that name, so it is spelled `Update_`. A fifth cause appeared when the oracle
was taught to write the sibling packages a document imports beside it, each
generated from its own document under its own name, so that the documents that
import one are renamed like the rest: an input, a variable or a parameter
called `condition_threshold` hid the package a condition of that name was
generated into, and a call through it was a call on a float (`imported and not
used`, or `not enough arguments`). The package's name is the imported
document's, which the author of the importing one never chose, so a STATELESS
import (the kinds called as a function in a body) is imported under
`sce_<package>`, a name that begins with the generator's prefix and which the
shift keeps every author name off. A stateful one is held as a member and used
by its type at the package level, and a codec reaches its sibling through the
package's own name in a dozen places that are not names an author chooses, so
it keeps the name. The final run built 17 640 accepted renamings of 75
documents (2 711 refused in the document, 47 left out because two of the
author's own names fold to one) and none failed to compile; 10 documents are
not renamed because their own text is refused (the fixtures refused on purpose
and the ones that need an option a bare run does not give). Two tests derive
the lists rather than hold them: the predeclared names are read
from `go doc -all builtin`, and the packages from the import blocks of the
committed Go, so a Go release that adds a builtin or a template that imports
one more package fails with the name in the message.

The oracle builds, it does not run, and it counts a renaming as built only
when the package was in the build: a file name that ends in `_386` is a
build constraint to Go, `go build ./...` leaves it out without a word, and the
case numbered 386 had been counted as built without being compiled, which
`go list ./...` now rules out, and a sibling that does not build is reported as
the module's defect, since `go build` reports it and leaves its importers
uncompiled and unreported.

Building the controls first found two documents whose unrenamed text did not
build as Go, and both were defects of their own and not of a name. A transform
of an `int8` carrying `sce:quantity`, read as `raw * 0.5`, lost the conversion
the same body without the annotation carries: the emitters' coercion did not
see through a quantity to its numeric base, so Go wrote an integer times a
float (`0.5 truncated to int8`) and Rust the same (`i8 * 0.5`). A quantity is
now emitted as its numeric base, on the operand and on the context it is
asked for. And an observer that imports a condition emitted the alias it was
given (`isOverheat`) and no import, in every backend: its expression map was
empty. It resolves a stateless import as a validator does now, and the
committed outputs of that document are pinned in five backends. What an
observer does not do is hold a STATEFUL import (a filter, a codec): it keeps a
threshold state per monitor and no member for another kind's state, and the
import used to be accepted and the member it names left undeclared, in every
backend. It is refused, in all six, as `generate/unsupported-feature` naming
the observer, the import and why.

Python has the fault the Go oracle found in a stateless import, and the Python
oracle found it when it was taught to run the documents that import a sibling
(it loads each module as a member of the package its directory is, with the
siblings it imports beside it, instead of skipping them): an input called
`condition_threshold` replaced the module of that name for the rest of the
function, and the call through it was an `AttributeError`. A stateless import is
brought in as `from . import condition_threshold as sce_condition_threshold`
and called through the alias (`python_module_alias`), and a name that begins
`sce_` is shifted off it as every other name the generator keeps is. A stateful
one (`from .simple_codec import SimpleCodec`) is used by its type and keeps its
spelling. It ran 74 of 85 documents and 28 673 renamings and found nothing else
that a name decides, besides the two states above.

C is the backend where a name is likeliest to decide, because a function, a
variable and a typedef name share one namespace per scope and the headers the
generated C includes bring in names of all three. `a_c_kind_keeps_an_authors_names_apart_from_its_own`
compiles every renaming of the eight kinds as a translation unit
(`-std=c11 -Wall -Wextra -Werror -fsyntax-only`, the contract the generated
headers are held to), with the sibling headers a document includes beside it,
and its first run found 325 of 21 929 accepted renamings that did not build.
Four causes. A parameter or variable called like a library type or function
(`uint32_t`, `size_t`, `strcmp`, `floor`) was a declaration in the scope of the
body that used it. The generator's own locals were plain names an author could
equally choose (`x`, `tx`, `v0`, `c0`, `sum`, `count`, `out`, `delta_`, `self`,
`events`), redeclared in the same scope as an author's parameter. A name under a
prefix the generator already used (`sce_failure_`, `sce_cond1_`, `_st`, `_i`)
was one an author could equally choose. And a local called like the function of
an imported document hid it. The generator's locals are now under `sce_`, and an
author's name is spelled by one function (`c11_local_spelling`) for the
declaration, every read and every call, as the same shift the other backends
use: a name that begins `sce_` or `_`, or is one of `C11_RESERVED_NAMES`, gets
one more trailing `_`, so no two names meet. `C11_RESERVED_NAMES` is derived,
and a second test fails with the name when the committed C starts to use a
library name it does not carry: it preprocesses the library headers the committed
C includes and takes every macro, typedef and function they declare. The final
run built 22 060 accepted renamings and none failed. What is left out is stated:
C cannot bring a function in under another name, so an author's name that is the
function of a document it imports (`condition_threshold_check`) hides it, and 23
renamings of that kind are counted and not asked. Go and Python bring such a
function in under an alias and call through it, which is why they do not have it.

C++ keeps most names apart by scope, since an imported function is called through
its namespace (`SCE::Generated::X::f`) and a class member is looked up in its
class, so no name is left out as in C. `a_cpp_kind_keeps_an_authors_names_apart_from_its_own`
compiles every renaming of the eight kinds as a translation unit
(`-std=c++17 -Wall -Wextra -Werror -fsyntax-only`; C++17 because that is the
standard a consumer builds the generated code at, docs/adr/0059), and what it
found is four causes, all of the same kind: a name the generator writes itself
that an author could equally choose.
A parameter or datum called like a library type the body names after it
(`int32_t`, `size_t`) or like the generated `ForgeDomain` was a declaration in
the scope of that use. The generator's own locals were plain names (`events` in
an observer, `delta` in a validator's rate-of-change check, the `KEYS` and
`VALUES` of a lookup, the axis tables and `VALUES` member of an interpolation)
and are now under `sce_`. A name ending in `_` is the spelling of a member of a
generated class (`alarm_`, `prevSpeed_`, `impl_`), so an input called that read
the member's `double` or `bool` instead of itself. And a name that begins `SCE_`
was a macro of an include guard (`SCE_FORGE_…_H`). An author's name is spelled
by one function (`cpp_local_spelling`) for the declaration, every read and every
call, as the same shift the other backends use: a name whose stem is one of
`CPP_RESERVED_NAMES`, or begins `sce_` or `SCE_`, or ends in `_`, gets one more
trailing `_`, so no two names meet. The final run built 18 917 accepted renamings
and none failed; 2 993 more were refused by the generator, 10 are left out
because two of the author's own names in the document fold to one, and 10
documents are not renamed because the generator refuses them unrenamed. Taking
`int32_t` out of the reserved list, and the trailing `_` out of the shift,
each turned the run red (39 renamings that did not build). C has a second test
that reads the library headers' own declarations; C++ has none, because a C++
header declares mostly members and namespace members that no local meets, and a
derivation that cannot tell those apart would need a list of exceptions. The
oracle's candidates are every identifier the committed C++ writes, so a template
that starts to write one more library name bare is asked about it.

Rust keeps a local, a type, a module and a field in namespaces of their own, and
an imported document's function is called through its module, so far fewer names
decide anything there, and what it found is four faults.
`a_rust_kind_keeps_an_authors_names_apart_from_its_own` compiles every renaming
of the eight kinds as a module of a crate (`--edition=2021 --crate-type=lib -D
warnings`) against the runtime crate a generated file names, built once from
this tree with the workspace's lock file. The first run built 15 723 accepted
renamings and 103 did not; the last built 15 763 and none failed. A function the
file brings in with `use`
(`lookup`, `linear`, `bilinear`) was hidden by an input of that name, so each is
imported under the generator's prefix (`use … as sce_lookup`), and the
observer's own queue is `sce_events`, so an input called `events` no longer
reads it. An author's name is spelled by one function (`rust_local_spelling`) for
the declaration, every read and every call: snake_case, which the compiler holds
a binding to where warnings are denied, with one more trailing `_` when that
begins `sce_`. Two faults were not about a collision at all. An interpolation
declared its inputs snake_case in the signature and read them as the author wrote
them in the body, so any camelCase input was `cannot find value`; the body reads
the name the signature declared. And an observer wrote each monitor as a struct
field as written, so `coolantTemp` was a `non_snake_case` warning, an error where
warnings are denied (66 of the renamings). It is now snake_case like every other
name an author gives, which makes two monitors that fold to one field a refusal:
`overHeat` beside `over_heat` is `validation/colliding-code-identifier`, as
`observer-monitor` in the table. Three changes at once (the shift, the monitor
field and the interpolation body each undone) turned the oracle red with 85
renamings that did not build, in those three classes.

Kotlin has the most to hide, because a class in qualifier position wins over a
local of the same name: an input called `UByte` is read as the type's companion
in `UByte.toInt()`, and one called `ForgeDomainTag`, or like a sibling document's
class, does not reach the object it names. The classes in scope are every one of
the standard library's and the platform's, so no list of them is complete and
the rule is the shape and not the list. `kotlin_local_spelling` shifts a name
that begins with a capital, the package roots a call is written through (`com`,
`kotlin`) and the generator's own prefix, for the declaration, every read and
every call. The generator's own names follow it: the observer's queue is
`sceEvents`, a validator's kept value is `scePrev<Name>` (an input called
`prevSpeed` beside the member for `speed` was assigned to), and the signed
element a bytes loop iterates is `sceRaw_<item>`. A lookup's enum is named for its
output, so an output called `uByte` was the enum `UByte` and stood in for the
type of the input in the same file: a type the generator declares from an
author's id is kept off the standard type names (`kotlin_declared_type_name`,
with `KOTLIN_TYPE_NAMES` pinned to the type mapping), and an interpolation read
each input as the author wrote it where the signature spelled it, as the Rust
one did. `a_kotlin_kind_keeps_an_authors_names_apart_from_its_own` compiles the
renamings against the forge runtime built once from this tree, hundreds in a run
because `kotlinc` is a JVM that takes seconds to start, and tells each error back
to the renaming whose file it names. The first run built 15 456 accepted
renamings and 73 did not; the last built 15 863 and none failed. Two controls
are not renamed because they do not build alone: one reads a record type the host
supplies and one is a test file that imports `kotlin.test`. A third did not build
either, for a reason that is not a name and is fixed: a scalar `<sce:const>` of an
unsigned type was written `const val POLY: UShort = (4129).toUShort()`, a call and
so not a constant, and was read in `word.toInt() and POLY`, an `Int` beside a
`UShort`, because a scalar constant was typed `Unknown` and so never converted. It
is now an unsigned literal (`4129u`) typed by its declared type like a parameter,
and `a_kotlin_scalar_const_of_an_unsigned_type_compiles` compiles it, which no
committed output did.

What each oracle asks was widened when Kotlin showed what a list of committed
outputs leaves out. The candidates of a renaming are the identifiers of the
committed outputs of its kind and of the language, and now also every identifier
the generator writes for the document itself, read from its own unrenamed output:
a name the generator derives from a document's names (a member, a loop index) is
asked about whether or not a committed output still spells it, and a document
with no committed output is asked at all. That found names every backend had
written plainly. The loop over a bounded collection used `slot_idx` (`slotIdx`)
and an item-derived `<item>_ptr` or `<item>_opt`, now under the generator's
prefix, and Go reads the collection's bound through its `Capacity()` method and
no longer through the package-qualified constant, which a parameter named like the
package hid. A transform that reads `previous()` calls a function named from each
output (`computeDelta`) from a method that has the inputs as parameters, and an
input of that name hid it: C++ and Rust qualify the call, and Python and Go call
it through a name under the prefix. C reads library names too (`llround`,
`fprintf`, `stderr`) that no committed output holds, so its pin reads the
generated output of every document, and a C name that ends `_t` is shifted whole,
because every typedef the generated C declares is `<name>_t` and the suffix is
POSIX's. Three kinds of name that no keyword list holds were accepted and read as
something else, and are refused for every backend like a keyword: `_` (the
wildcard in Rust, an unnamed parameter in Kotlin, the blank identifier in Go), a
Python `__x__` name (`__init__` as a field replaced the constructor, `__import__`
as a parameter replaced the builtin), and a forge procedure's state or final id
that is a keyword once spelled as the enum member it becomes (`false` is Python's
`False`). A Python helper is written bare where it is called, so its name is
checked as Python writes it. The Python oracle now reports a case whose source
does not parse as a case, where it stopped the run without saying which.

A procedure and a timer are classes, and an author's names meet different
names there. A procedure stored each input, internal and helper as
`self._<name>` on a subclass of `ProcedureStateMachine`, so an input called
`is_final` hid the method `run_to_completion` calls (`self._is_final(state)`,
a call on a bool), one called `done_data` replaced the dictionary a `donedata`
writes and one called `service_handler` replaced the handler. The storage is
private, so it is spelled `self.v_<snake_case name>`, the attribute a
statechart's variable is held as (docs/adr/0213, D10): no attribute or method
of the class or its base begins `v_`, and nothing is refused for it. (It was
shifted off a list of the class's own names before, `is_final_`; the list is
gone with the shift.) The generated `execute(handler, …)` wrapper binds
`handler` and `sm` itself, so an input called either was a duplicate argument
or was overwritten by the machine, and its parameters are spelled under the
same shift (`PYTHON_PROCEDURE_WRAPPER_NAMES`). One name cannot be kept apart:
each input and helper has a public setter `set_<name>`, and the base class has
`set_service_handler`, which the wrapper calls to hand the service handler
over, so an input or helper of that name is refused
(`validation/reserved-code-identifier`, the reason in the message). A timer
spells its events and its state into method names behind a prefix
(`fire_<event>`, `on_reset_<event>`, `on_cancel_<state>_exit`), where nothing
of the class's own can meet them, and the same oracle runs it against a
recording timer and handler and compares what they were asked. A transition's
`ok` and `fail` are not names an author chooses: they are the two answers a
service gives, which the generated code wires to `Event.Ok` and `Event.Fail`.
The two lists, and that no member of the class or its base is spelled in the
prefix, are read off the committed output and the runtime's base class by
`the_names_a_generated_procedure_keeps_for_itself_are_the_ones_its_output_shows`.

On Rust a procedure is a struct whose fields are the template's
(`service_handler`, `done_data`, `pending_event_data`) beside one for each
datum and each helper, and `execute(handler, …)` takes each helper and each
input as a parameter and builds the machine in `sm`. A datum `doneData` was a
second `done_data` of the struct, an input `handler` a second parameter, and an
input `sm` was replaced by the machine before it was handed over. Each datum
and helper is held as `v_<snake_case name>`, the member a statechart's
variable is held as (docs/adr/0213, D10), in the struct and among the
parameters; the template names nothing so spelled, and nothing is refused for
it. The setter a host calls keeps the author's name (`set_<snake_case name>`).
`a_procedure_takes_every_name_its_template_gives_as_a_name_of_the_document`
reads the template's names off the template and gives each to a procedure as
a datum, an input and a helper.

Every other backend holds them the same way, under the prefix its statechart's
variable has: `v_<snake_case name>` in C++, C11 and Python, `v<PascalCase
name>` in Kotlin, Go and Swift. Before, C++ wrote a datum `doneData` as a
second `doneData_` of the class, Go an input `handler` as a second parameter of
`newPolicy`, Kotlin a datum `serviceHandler` as a property that hid the base's,
C11 an input `current` as the local its decision tree walks with, and Swift
refused a variable named for a member of the class. The member is the
parameter of the function that builds the procedure where a caller gives it by
position (C++, Go, C11, Swift); where a caller may name it (Kotlin, Python) the
parameter keeps the author's spelling, shifted off the two names the wrapper
binds itself (`handler`, `sm`; `KOTLIN_PROCEDURE_WRAPPER_NAMES`,
`PYTHON_PROCEDURE_WRAPPER_NAMES`). The setter keeps the author's name on every
backend that has one. Two members of one procedure that a fold spells as one
(`seedKey` beside `seed_key`, a datum beside a helper) are refused where the
document is read (§2.14.2).
`a_procedure_holds_what_its_document_names_under_the_variables_prefix` gives a
procedure every name its backend's template writes as a datum, an input and a
helper, and holds the generated code to the catalog procedure's with the
member, the setter and the named parameter exchanged and no other name moved.

Two of an author's own names that a backend spells as one are a different
fault: `minRpm` beside `min_rpm` is two names in the document and one
parameter to the generated Python, which the interpreter refuses as a
duplicate argument, one field in Rust and a codec decoder that reads two
fields into one local. They are refused for every backend at once, as
`validation/colliding-code-identifier`, on the later declaration's own
attribute, naming both names and every backend that folds them — the same
narrowing as a reserved word, and for the same reason: whether a document is
accepted must not depend on which backend a deployment builds. Two names are
compared only where the generated code puts them in one namespace, so `Foo`
beside `foo` is refused as two codec fields (Rust, Python, C11 and Go spell
them alike) and a codec member beside a flag's accessor only in C++, Go and
Python, where a class holds both in one table; Kotlin and C++ write a codec
member as written, so they fold nothing and are not named in a message that
they do not cause. What is compared is `SCOPES` in
`sce-build/src/forge/declared_names.rs`: a forge document's input (its
`<data id>` where `sce:direction="in"`, for the kinds that spell it
snake_case; an algorithm's `<sce:param>`), a codec's members and its flag
accessors and inputs, a const, and a procedure's data of every direction beside
its helpers: `seedKey` and a helper `seed_key` were one `self._seed_key` in
Python, so the helper replaced the datum and `seed_key(seedKey)` called the
helper with itself, and one field in Rust and one member in C11. A procedure's
states are the members of one enum, spelled Pascal in Rust, C++, Kotlin and
Python, so `init` and `init__` are both `Init`: Python refuses the class at
import (`TypeError: 'Init' already defined`) and the others declare one variant
twice. The Python oracle found it when it began to run the documents that
import a sibling, as a rename of a state to `init__`. An observer's monitors are
fields of one struct, which Rust spells snake_case, so `overHeat` beside
`over_heat` is one field there; C11 spells its flag `<snake>_active`, which is
the same fold behind a suffix the measurement cannot see, and the refusal is for
every backend all the same.
`a_forge_declaration_is_spelled_the_way_the_collision_rule_says` holds the
table to the templates: it renames every declaration of every committed forge
document and reads the name back in each backend, so a convention that
changes fails there.

What the rule does not compare is stated, not assumed safe. An output, an
internal (a procedure's excepted) and a lookup's output type are spelled by
the role they play and are not claimed; a `<sce:var>` is function-local and two of them in different
blocks are legitimately two; a C++ embed is a member written as written and a
decode local in snake_case, which is two spellings and compares as neither; a
codec's field local in a Rust decoder and a flag input of the same spelling
share a function and are not compared. Measured with
`measure_the_spelling_of_every_declaring_attribute`, which is how a row is
added.

The document's own name reaches generated Python too. The first line of a
module the library returns is the source-map marker, `# SCE-MAP:
<document>:<line>`, and a name ending in `coding` (`zenoh_encoding`,
`transcoding`) made it `…coding:23`, which PEP 263 reads as the declaration of
an encoding called `23`: the file was a `SyntaxError: unknown encoding` to
every import, and invisible to anything that compiles the text as a string,
which ignores the declaration. A module whose first two lines the interpreter
would read as an encoding declaration is now headed `# -*- coding: utf-8 -*-`,
which is what the templates emit; every other module is byte for byte as it
was. `a_python_module_is_never_read_as_declaring_an_encoding` imports the
modules of such names and reads every committed Python golden the way the
interpreter reads a file; the one it found was the committed golden of
`codec_zenoh_encoding`, unreadable for as long as it had been pinned as text.

This is the narrowing §1 draws for W3C's identifiers, drawn for the
names SCE owns, and it is narrower than an XML Name in the same
direction for the same reason: `-` and `.` are operators in every target
language and in the forge expression language, and non-ASCII letters are
not spelled alike by all six. A statechart's `<data id>` stays §1's
`xs:ID`; a forge document's is a code identifier because its own
expressions and generated code use it as one. Which attributes are
covered is `SCE_IDENTIFIER_ATTRIBUTES` in
`sce-build/src/scxml_identifier.rs`, and a name of another document — a
pool's or a framer's `ref` — is that document's name and is not among
them.

Measured 2026-09-22, before the rule existed, the forge pipeline checked
none of these: a transform whose `<data id>` was two Hangul letters
passed the parse and was refused by the expression lexer with no line,
and one whose `<data id>` was `raw-value` passed `check` in all six
languages and generated the C++ parameter `int32_t raw - value`. Over
every tracked `.scxml` document the rule refuses none.

#### §2.14.1 Names a statechart's generated code declares

A statechart's state ids, `<history>` ids and event names are not held
to the code identifier grammar — they stay §1's `xs:ID` and W3C SCXML
3.12.1's event tokens — but every backend declares a member for each of
them, in its own convention: C++ capitalises a state's first letter
(`idle` is `Idle`), Rust, Go and Kotlin write PascalCase, Python writes
`UPPER_SNAKE`, and C11 upper-cases under a machine prefix and names a
function after each state's `<onentry>` and `<onexit>` blocks in lower
case. Two names the document keeps apart can therefore become one
member. XML Names are case-sensitive, so `idle` and `Idle` are two
conforming states, and every backend spells both alike; `doorOpen` and
`door_open` are spelled alike by Rust, Go, Python and Kotlin. A name can
also become a member the generated code declares for itself: C11's
`<PREFIX><MACHINE>_STATE_COUNT`, `_HIST_NONE` and `_EVENT_NONE`, C++'s
`Event::NONE`, the eventless `Null` of Rust and Go, Python's `NULL`, and
in Kotlin the `Self` object of an event that is also the prefix of
others (`foo` beside `foo.zoo`).

Such a document is refused before any code is written, for every
backend at once, as `scxml/generated-name-collision` naming both names
and each backend that folds them. It is not a W3C violation — §3.14 is
satisfied — and it is not escaped per backend, for §2.14's reason: each
name is spelled at many sites per backend, and a rename at some of them
is a mismatch at the rest. The spelling asked is each template's own
(`sce-build/src/member_names.rs` calls the filter the template calls),
so what this rule refuses and what generation would have written cannot
disagree.

A name of the right shape can also be a word a backend reserves where it
writes the member bare. `self` is a conforming state id, and Rust spelled
it the variant `Self`, which does not parse. Such a name is escaped, not
refused, and the escape is part of the one spelling every site of a
backend calls, so a member is not escaped where it is declared and bare
where it is used. The PascalCase spelling Rust, Go and Kotlin share writes
Rust's `Self` with a trailing `_` (`r#Self` is no identifier), so a state
`self` is `Self_` there. Swift writes a word it reserves in backticks
(`` `in` ``), except the words its grammar reads after a `.` (`self`,
`Self`, `init`, `Type`, `Protocol`), which take a trailing `_`. No C++
keyword begins with a capital, but the preprocessor runs first: a C++
member spelled as a macro the C library headers define (`EOF`, `NULL`,
`INFINITY`, `EXIT_SUCCESS`, `SIGINT`, `INT32_MAX`, and `TRUE` and
`FALSE`, which platform headers define), as a name the standard reserves
to the implementation (beginning `__`, or `_` and a capital), or
beginning with a digit is written after an `m` (`mEOF`). Python writes
`UPPER_SNAKE`, which no keyword is, but `Enum` takes a `_sunder_`, a
`__dunder__` or a `__private` name for something other than a member, so
those are written after an `m` too (`m_X_`). C11 writes every member
after its machine prefix and needs no escape.

A name can also spell no identifier at all. An event token may begin
with a digit (W3C's own calculator example writes `DIGIT.0`), which an
XML Name may not, so an event `1x`, or a state `_1`, whose PascalCase or
lowerCamel spelling begins with a digit, is written after a `_` (`_1x`)
in Rust, Go, Kotlin and Swift. A state or an event token made of
delimiters alone (`_`, `_-_`) has no word left in those spellings and is
`_Blank` (`_blank` in Swift); two such names are one member and are
refused as above. Nothing a conforming document can name is left
without a spelling, so no name is refused for being unrepresentable.

Every escape is injective: it adds a character the unescaped spelling
never holds in that place (a `_` to a spelling with none, a lower-case
`m` before a spelling that begins with a capital, a digit or `_`), or puts
in backticks the identifier the name is spelled as already. It cannot meet
another name, and the collision rule above compares the escaped
spellings. A C library macro is also refused as a code identifier
(§2.14) where C or C++ declares the name as written, and a `<data>` id
spelled as one has no typed reader (`keyword`).

Measured 2026-09-29, before the rule existed: `idle` beside `Idle`
passed `check --lint` and `generate` with exit status 0 in all six
backends, and C++ generated `enum class State : uint8_t { Idle, Idle };`.
The Python generated for `doorOpen` beside `door_open` did not import
(`TypeError: 'DOOR_OPEN' already defined as 0`). Over every tracked
`.scxml` document the rule refuses none, and moving the C and C++
templates' spelling into the filters it calls left every byte those
documents generate unchanged.

#### §2.14.2 Two names of one kind in snake_case, camelCase and PascalCase

- Decided by: ADR 0213, D9.

A document's names are case-sensitive, and generated code spells a name
in the convention of its language. The seven backends write three
between them: snake_case (the members and functions of Rust, Python and
C11), camelCase (the methods and properties of Kotlin, Swift and C++)
and PascalCase (what Go exports, and the name of a type). `countMax` and
`count_max` are two variables to the document and one member,
`v_count_max`, to a backend that writes snake_case: Python holds one
variable where the document declared two and says nothing, and the rest
declare a member twice. A host action `__` is no name at all in camelCase
(a variable's id begins with a letter, §2.15, so each fold of one is a
name).

The rule is the document language's, and names no backend:

- two names of one kind declared in one scope differ in snake_case, in
  camelCase and in PascalCase;
- each of those three spellings of a name is itself a code identifier
  (§2.14): a name begins with a letter once its leading underscores are
  dropped.

A document that breaks it is refused where it is read, as
`validation/folded-code-identifier`, on the later declaration's own
attribute value, naming both names, the fold and the spelling the two
share (or the name, the fold and the spelling that is none). The repair
is a rename (`fix.kind = "rename_duplicate"`, the later name in `id`);
which name to give is the author's. The verdict is the same for `check`,
for `check --lint` and for every `--language`, and does not change when a
backend changes how it spells a name: the folds asked are the three
below whatever any template writes, and the tests of ADR 0213, D9 hold
each backend's spelling of these names to them, not the rule to the
backends.

| Fold | The spelling |
|---|---|
| snake_case | `.` and `-` become `_`, a `_` is written before a capital that follows a lower-case letter or a digit, and every letter is lowered: `countMax` is `count_max` |
| PascalCase | the name is cut at each `.`, `_` and `-`, and the first letter of each piece is raised: `count_max` is `CountMax`, and so is `count__max` |
| camelCase | as PascalCase, with the first piece as written where the name begins with it: `count_max` is `countMax`, `_count` is `Count`, `_` is nothing |

The kinds of name the rule holds, and where two of a kind meet:

| Kind | Declared by | Scope |
|---|---|---|
| variable | `<data id>` of a statechart under `datamodel="sce-static"` | one machine: the `<scxml>` that owns it, so a child written in `<content>` is apart from its parent |
| host action | `<sce:action name>` of a statechart that imports no seam | one machine; a name written at several calls is one action |
| argument | `<sce:arg name>` | the one `<sce:action>` it is given to |
| import alias | `<sce:import as>`, in a statechart and in a forge document | one document |
| procedure member | `<data id>`, `<sce:helper name>` and `<sce:import as>` of a procedure | one procedure; a datum, a helper and the unit of an import are compared with each other, being members of one class. An alias is an import alias as well, and is asked as both |
| enum variant | `<sce:variant name>` of an enum document | one enum, whichever `<data>` holds the variant |

Two names of two kinds are not compared: a variable and a host action of
one spelling are a member and a method of two types. What stands beside
this rule, each for names it does not hold:

- a statechart's states, history states and events are compared in each
  backend's own spelling, sentinels and escapes included (§2.14.1);
- a forge document's declarations are compared by the table of how each
  backend spells each kind (§2.14);
- an `<invoke id>` is escaped, not refused: a lower-snake id is spelled
  as written and any other is written after a mark no lower-snake id
  holds, so two ids are two names in every backend;
- a `<data id>` under a script data model is a name of the script
  engine's, which tells every spelling apart;
- a statechart that imports a seam names no operation of its own: it
  calls what the seam declares, and the seam's names are a forge
  document's.

An enum's variant is an enumerator in each backend's convention
(PascalCase in Rust, C++ and Go, `UPPER_SNAKE`, which is snake_case
raised, in Kotlin, Python and C11, camelCase in Swift) and a case of
every union whose tag the enum is: a class, a constructor, a member, a
proven read. So the rule is held where the enum is read, and a union's
unit does not ask whether two of its cases are one name. Before it, an
enum of `dot` and `Dot` passed `check`, its own unit declared one
enumerator twice on six backends, and each backend's union refused the
pair in words of its own, where a union held the enum at all.

It is refused and not escaped because no escape keeps the names a host
reads. A backend's convention is not its choice (Rust warns on a member
that is not snake_case; Go exports only a name that begins with a
capital), so a spelling that kept `countMax` apart from `count_max` on a
snake_case backend would write one of the two in a form no host expects,
for every document that names a variable in camelCase and has no such
pair. ADR 0213, D9 has the mappings weighed.

Measured 2026-12-08, before the rule existed: over the 2,344 tracked
`.scxml` documents it is asked of 1,556 variables, 192 host actions, 26
arguments, 1,653 import aliases and the 383 variants of 91 enums, and
refuses none.

### §2.15 Static data model — `datamodel="sce-static"`

- Amended by: ADR 0167 (D1 and D4, step 3 of its order of work): a `<send>`
  whose `<param>` value cannot be computed is not sent, and a host call whose
  argument fails ends its block, on every backend ("A message is whole or not
  sent", below, and "Host actions").
- Amended by: ADR 0172 (D1 and D2, steps 2 and 3 of its order of work):
  `sce:direction="in"` on a statechart's `<data>`, refused before, declares an
  input, a value the host provides, sampled once when each turn opens ("An input
  the host provides", below).
- Amended by: ADR 0172 (D3, steps 2 and 3 of its order of work): `_x.now_ms`, the
  instant a turn opened at, is the platform's variable under `_x` beside
  `_x.limits` and `_x.principal` ("The turn's instant", below).
- Amended by: ADR 0172 (D4, step 4 of its order of work): the Interpreter reads an
  input and `_x.now_ms` from the sample it takes as each turn opens, its native
  action host asked for each input by name, and a replay scenario states what the
  host holds (`inputs`, "A scenario of a static machine", below).
- Amended by: ADR 0172 (D1a): an input declares its range with `sce:range-min` and
  `sce:range-max`, which the analyses read it over and every lane's host answers it
  in ("An input the host provides", below).
- Amended by: ADR 0172 (D7, step 7 of its order of work): a C11, a C++, a Go, a
  Python, a Kotlin and a Swift machine sample each input and the clock once as each
  turn opens and replay the lease's scenario, so every lane lowers an input and
  `_x.now_ms` and no lane refuses either ("An input the host provides" and "The
  turn's instant", below).
- Amended by: ADR 0165 (D1 to D3, D6 and D7, steps 5 and 6 of its order of work):
  `<sce:graph>` declares a graph over two of a statechart's tables, and
  `<sce:reach>`, `<sce:breadth-first>`, `<sce:shortest-paths>`,
  `<sce:topological-order>` and `<sce:prune>` read it and write named variables
  whole, on the Rust lane ("A graph over a machine's tables", below).

§3.2 permits "other platform-defined values" of `datamodel`, and
`sce-static` is the one SCE defines: a statically typed data model whose
variables are native fields of the generated machine and whose
expressions are written in the forge expression language (§3.4.1), so a
document that declares it needs no script engine. `ecmascript` is
unchanged by it.

Its rules, each refused at parse as `scxml/static-datamodel-rule`, on the
line of the element or attribute that breaks it:

| Construct | Rule |
|---|---|
| `<data>` without `sce:type` | Every variable declares its type |
| `<data src>` | The initial value is `expr` — `src` is read at run time and has no type |
| `<data>` with in-line content | The initial value is `expr` — in-line content has no type |
| `<data>` without `expr` | Every variable declares its initial value; no zero, empty string or first variant stands in. A record variable's is its `<sce:set>`s, and it takes no `expr`; a list starts empty and takes `sce:capacity` instead |
| `<script>` with script text | No scripting language; a native `<script><cpp>` / `<kt>` block is admitted, as under `null` |
| a `<send idlocation>` that names no string variable the id fits (see **Generated send ids** below) | No typed form: it is evaluated as script-engine text by every backend's templates |
| a `<send typeexpr>` that declares no `sce:types`, one written beside a `type` or a `targetexpr`, or a `sce:types` that names a type other than the SCXML or BasicHTTP processor, two entries of one type, no entry, or a send with no `typeexpr` | See **A computed type** below. A `typeexpr` is a string expression; the processors it can take are declared, since a machine with no script engine has nothing to learn them from when the send runs. Refused at the attribute as `scxml/static-datamodel-rule` (the missing declaration and the two types or targets) or where `sce:types` is written (`validation/incompatible-attributes`, `validation/empty-value`) |
| a `<send targetexpr>` that declares no `sce:targets`, one written beside a `target`, or a `sce:targets` that names a route the SCXML Event I/O Processor cannot address, a Mesh peer, two entries of one route, no entry, a send with no `targetexpr`, or a `type` other than the SCXML processor | See **A computed target** below. A `targetexpr` is a string expression; the routes it can take are declared, since a machine with no script engine has nothing to learn them from when the send runs. Refused at the attribute as `scxml/static-datamodel-rule` (the missing declaration and the two targets) or where `sce:targets` is written (`validation/incompatible-attributes`, `validation/empty-value`) |
| a hybrid `<invoke>` that declares no `sce:candidates`, one whose `<content expr>` produces the child's document, a candidate that is not a `sce-static` document this build read, a `srcexpr` that is not a string, or an argument no candidate declares a variable for or of another type than the candidate's variable | See **A hybrid `<invoke>`** under §2.13. Refused at the `<invoke>` (or its `<param>`) as `scxml/static-datamodel-rule`: with no declared set there is no finite list of children to lower, and an argument every candidate would drop is refused as a static invoke's is |
| `<invoke idlocation>` on a host-run invocation or a Mesh request | Refused: such an invocation is started under the id the build wrote (the `id`, or `<state>.platform_N`), so there is no generated id to keep; a document that must name it writes `id`, which `done.invoke.<id>` and `error.invoke.<id>` already match. On a child session (`type="scxml"`, in-line, by `src` or hybrid) it is admitted: each start is started under `<state>.<start>.<id>` (docs/adr/0045), the id the child's events carry and a saved tree holds as the child's `invokeid`, and `idlocation` names a string variable the document declares whose `sce:capacity` exceeds the longest such id (the start a count of up to twenty digits), or is refused on its line. Every backend that saves writes it |
| a `<param>` or a `namelist` name of an `<invoke type="scxml">` whose child is not a `sce-static` document this build read, does not declare the name as a top-level `<data>`, declares it as a list, a record, an enum or bytes (or an optional value of an enum, bytes or a record), is handed it twice, is handed a value not of the variable's type, or is a variable of `optional<T>` that starts at a value and is handed a value that may be absent | See **Child sessions** below. Refused at the `<param>` as `scxml/static-datamodel-rule` (a value of the wrong type as the expression's own refusal) rather than accepted and never delivered |
| a `<finalize>` of an `<invoke type="scxml">` | §6.5 runs it in the invoking machine before a child's event is processed, but the model keeps its body as one script text and the generated code hands that text to a script engine this model never builds (measured 2026-10-01: the Rust body is an empty block, Kotlin finds no engine): the assignment would be accepted and never run. Refused at the `<invoke>` as `scxml/static-datamodel-rule`; the invoking state takes what the child sent in a transition. An EMPTY `<finalize/>` beside a `<param location>` or a `namelist` is the same refusal: §6.5.2 gives it the meaning "update each from the event's data of that name", which the model writes out as that script text. Lowering a body is not the obstacle — a `<finalize>` runs before any child event is processed, to read that event's `_event.data`, and no type rule reaches a payload that arrives from whichever event comes next; a body that reads none has no consumer. Under `ecmascript` the same document runs it |
| a `<param>` or a `namelist` name of a `<send>` whose value is of a kind the field that reads it cannot hold — a field of the schema this document declares the event by, or of the schema a child the send is delivered to (`#_<id>`) declares it by | See **Child sessions** below ("What a send carries is held to the field that reads it"). Refused at the `<param>` as `scxml/static-datamodel-rule`: no delivery of it fits the schema |
| a `<param>` or a `namelist` name of a `<send>` whose text or byte string has a declared bound past the `sce:max-size` of the field that reads it | See **Child sessions** below ("A text is held to the bound of the field that reads it", docs/adr/0050). Refused at the `<param>` as `scxml/static-datamodel-rule`, naming both bounds and the narrowing: an assignment to a variable of the field's bound |
| a `<param>` of a `<send>`, of a host-run `<invoke>` or of a `<donedata>` whose value is not a bool, a string, a byte string, an integer, a real or an enum value held by a variable, a field of a record variable or a field of the payload, or reads a payload that is not in scope | See **Params** below. Refused at the `<param>` as `scxml/static-datamodel-rule`. An `<invoke>` typed by `sce:request` is held to its record: a literal where it is written, a computed value by its type (below) |

**Expressions.** Every other expression is a forge expression judged
against one closed scope — the declared variables at their `sce:type`, each
record variable's `<id>.<field>`, the triggering event's
`_event.data.<field>` when the event carries an imported schema (a read of
`_event.data` in an entry, an exit or a transition on an event no imported
schema declares names no value, and is `scxml/static-datamodel-rule` in whatever
expression it stands), the imported enums, and `In(<state id>)` — gathered once by
`crate::forge::type_ctx::StaticScope`, which validation, the host-action
check and the lowering all read, and which shares its payload registration
with the typed guard path. Each is judged against the
place it lands in: a `<data expr>` and an `<assign expr>` against the
variable's type (the `location` must name a declared variable), a
transition's or `<if>`/`<elseif>`'s `cond` as `bool`, a `<log expr>` as
whatever it is and then as one of the values a `<log>` shows (below), a
`<param expr>` as one of the values a param carries (below).
A name the scope does not carry, and a
value of a kind the place does not admit, are refused at the expression's
own range with the expression layer's codes (`expression/unknown-identifier`,
`expression/type-mismatch`, …). The ECMAScript frontend is never asked to
lower a `sce-static` document's expressions.

**What a `<log>` shows.** A `<log expr>` takes a bool, a string, an integer, a
real, a value of an enum, or an optional value of one of those, shown as `null`
where it is absent. These are the values every backend has a text for. Any
other value is
refused at parse, for every target, as `scxml/static-log-unloggable-value`, at
the `expr` on the `<log>`'s own row, naming the expression and its type as a
`sce:type` spells it:

| Value | Why it is refused |
|---|---|
| a byte string (`bytes`, a `bytes` field of a record or of the payload), and `optional<bytes>` | The C++ log writes each value through its `operator<<` (docs/adr/0060), and a `std::vector<uint8_t>` has none; the C11 log hands its seam a text the runtime's own routines build (docs/adr/0110), and they have none for a byte string. The other backends print it each their own way: Rust and Go as a list of byte numbers, Python as a `b'…'` literal, Kotlin as the array's identity |
| a record (a record variable, a `<foreach>`'s record item, `_event.data` taken whole), and `optional<record:…>` | Neither C++ nor C11 has a text for a struct; Rust, Go, Kotlin and Python print each their own rendering of its fields |
| a value the data model gives no type, and `null` | No backend has a type to write it by |

The rule is the document's, not one backend's, because one portable
document is compiled per target (docs/adr/0003): a value one backend cannot
log would make the same document fail to compile there and print differently
everywhere else. The repair is to log what the value holds — a field of the
record, the `len()` of the byte string. A list variable is not a value at all
and is refused before its type is asked, as it is anywhere an expression reads
one (`expression/unsupported-construct`, see **List variables** below). The
rule is the static data model's alone: under `ecmascript` a `<log expr>` is
evaluated by the script engine, which shows any value at run time.

**A value a schema marks** (docs/adr/0109, Open question 9). A `<log expr>` that
reads a field an event schema marks with `sce:sensitivity` (the payload's,
`_event.data.password`; a record variable's, `attempt.password`; a field of a
record a list, a map or a union holds, at any depth), or reads a value that holds
one, writes the mark's marker in place of the whole value: `sce-secret` for a
`secret` field, the text an audit entry holds in its place, and `sce-personal` for
a `personal` one, with no digest, since a log line has no pseudonymisation key.
The whole value is replaced, not the read alone: a value computed from a marked
field (`len(attempt.password)`, a text joined to it, a comparison with it) says
something of it. Where it reads both marks, `sce-secret` is written. The value is
not computed for the log line, so an operation on it that would fail (an underflow,
an overflow) does not raise `error.execution` there: whether it fails is a signal of
the value too. The build
lowers the marker's literal where the expression stood, so Rust, Go, Kotlin,
Python, C++, Swift, C11, the Interpreter's lowering and a test component's log
write the same text, and a `<log>` of an unmarked field is written as before. A
value carried out of a marked field into a place of no mark (an `<assign>` to a
text variable, a `<param>` of an unmarked field) is no longer marked, as an audit
entry's unmarked field is written as it stands: a document keeps a secret in a
field that marks it. Under `ecmascript` no value has a type a mark can follow, so
a statechart of any data model but `sce-static` that imports an event schema, or a
union, marking a field at any depth is refused at the `<sce:import>`, naming the
field and its mark (`validation/attribute-rule-violated` on `src`), as a schema
that grew is.

**An enum field of a payload.** An event whose schema declares an enum field
(`<data id="layout" sce:type="enum:ViewMode" sce:direction="in"/>`) is read as
`_event.data.layout`, a value of the enum as a variable of it is: compared with `===`
and `!==` to a variant or to another value of the same enum, stored in a variable
of it, taking no number and no arithmetic. It travels as the variant's declared
name, a JSON string, as a saved state holds it, and a name the enum does not
declare — or a value that is no text — does not fit the schema: the delivery is
refused as any payload that does not is, and writes nothing. The typed channel holds
the field in the machine's own type for the enum document the schema imports
(docs/adr/0054): an alias is the name one document gives an enum, so the schema's
`enum:ViewMode` names the document the schema's own import resolves to, and says
nothing about what `ViewMode` names in the statechart. Where the statechart imports
that document, under any alias, the field is a value of that import's enum; where it
does not, the machine declares its type for the enum all the same, named from the
enum document's own name (`<Machine><Document>Enum`, C's `<document>_enum_t` as
ever), and the statechart's text cannot name it. A statechart imports the enum only
to name it — a variant, a variable of it, a conversion — and a document that reads
only another field of the payload, or keeps the payload whole, imports nothing
(`static_payload_enum_unimported`). A statechart that imports another document under
the alias the schema writes has two enums, and a variant of its own is no value of the
field. Rust, Go, Kotlin, Python, C++ and C11 lift the field
into that type and write it back as the variant's declared name (Rust's `match`, Go's
function literal over the name, Kotlin's `declaredName`, Python's `sce_name`, C++'s
`sceLogName` and C11's `strcmp` chain over a buffer as long as the longest name, with
the wire writer's `switch`); the Interpreter reads it through the library's `field`,
given the variants the enum declares. C11 declares the enum before the payload channel
in the header, since a struct names a type only after it is declared.
`static_payload_enum` holds every backend to it, `a_payload_holds_an_enum_field.rs`
holds what the judge knows of it, and
`a_payload_enum_field_is_held_in_the_machines_own_enum_on_every_backend_that_lowers_it`
reads the generated machines. The field is the same value of its enum beside a field
that holds a list, a record or a union, of the payload, of a record variable and of a
loop's record item alike: the judge reads the enum fields from the schema whole, not
from its view of one entry per field, which a schema that holds a composition has none
of. Measured 2026-11-17, a comparison of such a field with a variant of its own enum
was refused as one with another enum's value. `static_payload_enum_grown` holds every
backend to it, through a list of records a later revision added, and
`an_enum_field_beside_a_composed_field_is_a_value_of_its_enum.rs` the judge and the
lowering. Measured 2026-10-04, Rust, Go, Kotlin, Python and C++
had stopped on such a read with a panic (exit 101, "reached a context built by
`LangCtx::primitive`") and only C refused; the payload structs of a machine that
holds an enum derive no `Default` in Rust, since the enum has no value to start from.
A conditional whose branches are a payload's enum field and a variant has no type Go
can name and is refused there as it was for any value of no type.

**Params.** A `<param>` of a `<send>`, of an `<invoke>` the host runs
(§2.12), of a Mesh request (§2.6; the six generated languages lower it, with the
`srcexpr` that names its peer, and `sce-codegen lower` lowers it for the Interpreter,
which serves it by the router its host registers, docs/adr/0084 D6 and D7;
`statechart_static_mesh_request` runs it on Rust,
Kotlin, Go, Python and C11, and `brake_static_invoke` and `brake_static_srcexpr` on
C++) and of a
`<final>`'s `<donedata>` is a typed expression read from the
machine's fields at the moment the element runs — W3C SCXML 6.2.3 evaluates a
`<send>`'s arguments once, at the send, a start of an invoke is the same
instant, and a `<final>`'s donedata is evaluated as the state is entered (5.5)
— and lowered to native
code, so it needs no script engine and reads the value the field holds now,
which a copy kept anywhere else would not. A BasicHTTP `<send>` carries the same
pairs: the engine hands its transport the text each value spells (a string as
itself, an integer as its decimal digits, a bool as `true` or `false`, a real as
its ECMAScript `String()`), and the transport renders the form from it
(docs/adr/0005, decision 4; `static_send_http`, held on each engine by a test
that records the request — Rust, Kotlin, Go, Python and C++ through the engine's
callback for it, and C11 through a client of its own that a test provides in place of
the platform's). A `location` names a variable and is
read as `expr="<variable>"`. A `<send>`'s `namelist` is the `<param name="x"
expr="x"/>` of each name in it, after the `<param>`s the element writes, held to
the same rule: a name no variable declares, or a variable of a type that has no
spelling below, is refused at the attribute. The Interpreter's lowering leaves
the attribute as written and its own element reads the names
(`scenarios/static_send_namelist.json`, on the six generated backends and the
Interpreter). The `namelist` of an `<invoke>` a host runs is the same: the host
is handed the pairs of its names beside the `<param>`s, and the generator writes
the same code for `namelist="a b"` as for the two `<param>`s it abbreviates
(`a_host_run_invoke_namelist_is_the_params_it_abbreviates_and_needs_no_engine`,
and `statechart_static_host_params`, whose invoke names `delta` and `ratio` this
way, on the Rust, Go, Kotlin, Python and C11 machines). C11 refuses a name that
a `<param>` of the same invoke already names, as it does for two `<param>`s; a
request typed by `sce:request` takes no `namelist` under any data model. The
`srcexpr` of that `<invoke>` is a string the machine computes from its fields
when the invocation starts, and it is the `src` the host is handed; it takes no
`src` beside it, a machine with one needs no script engine, and C11 writes an
expression that joins text into a buffer the data model sizes, as it does for a
delay (below). A saved
state holds the request as it was handed, so a restore starts the invocation
again from the `src` it was saved with and never computes it a second time
(`statechart_static_host_invoke`, whose invoke reads its `src` from the string
`place`, on the Rust, Kotlin and C11 machines). A host-run `<invoke>`'s
`<content expr>` is the body the service runs, not event data, so it is a string
the machine computes from its fields when the invocation starts, as the `src`
is, and it is the `content` the host is handed as the text it is — a value of any
other type is refused at the attribute. An invocation whose body cannot be
computed is an attribute that cannot be evaluated (§scxml-6.4.1): `error.execution`
is raised and nothing starts, the host is never asked, and a machine with one
needs no script engine. C11 writes an expression that joins text into a buffer
the data model sizes, as it does in a `srcexpr`; the saved request already holds the `content`, so
a restore starts the invocation with the body it was saved with
(`statechart_static_host_params`, whose invoke reads its body from `label` through
a condition over `huge`). A
`<send>`'s `<content expr>` that names a place holding a record — a record
variable, a field of one, the payload of the event the transition is on
(`_event.data`) or a record within it (`_event.data.terms`) — is the event's data
whole (docs/adr/0086, section 5, item 2, as amended 2026-12-03), and so is the item
of a `<foreach>` over a list of records of one entry per field. Where the document imports a schema for
the event, the record is held to it as one value: a record of that schema fits,
and a record of another document fits when it holds no field the schema does not
declare and every field its first revision declares; a misfit is refused once,
naming the schema, the record and the field. The record crosses as the
`<param name="f" expr="record.f"/>` of each of its fields, held to the same rule a
param is, a list, a record or another composed field by its name; it takes no
`<param>` or `namelist` beside it (§scxml-6.2.4: the element carries its data one
way). A place that holds a list, a map or a set, named whole, is refused: such a
value crosses as a field of the event's record, by name. One value sent as an
event whose schema holds a composed field every delivery carries gives that
field none, and is refused as a `<send>` of no pair is. A `namelist` name the
event's schema does not declare is refused as a `<param>` of that name is
(`validation/event-payload-field-unknown`). A refusal of a field of the record, by the
judge or by a backend's lowering, is said of the `<content expr>` and the field and is
placed on that attribute, never on a `<param>` the author did not write. A record the
payload holds at any depth, and an enum such a record's field holds, are known through
the imports of the schema that declares each (docs/adr/0086, section 1, item 8, as
amended 2026-12-03): a relay of `_event.data` needs no import of the records and enums
the payload holds (`scenarios/static_composed_relay.json`), and a statechart imports a
document only for a name its own text writes, a `record:<alias>` or an `enum:<alias>`
it names without its import being refused as before. Any other expression is the one value the event
carries, whole: it is held to the rule a `<param>`'s value is (a bool, a string, an
integer, a real or an enum value, read from the machine's fields
when the send runs; anything else is refused at the attribute, naming the
`<content expr>`), and it is the event's data as the JSON the value is (`8`,
`"busy"`) and, in the request a host serves, the `content` as the text it is (`8`,
`busy`), both from the one reading. One that cannot be computed is the evaluation
that failed (§scxml-5.6.2): `error.execution` is raised and the empty string is the
content's value, so the message still goes, with `""` as its data and no content,
and the block ends after it as it does for a `<param>` (`statechart_static_host_params`,
whose `lost` is `count * 2000000000`). A machine whose only data is such a value
needs no script engine. The Interpreter's `<content expr>` that names a record is
rewritten to the object of the pairs the generated backends carry, a wide integer as
the text of its digits (`scenarios/static_send_content.json`, and
`scenarios/static_composed_content.json`, whose relay forwards a payload that holds
records and lists by `_event.data` and whose record variable holds a list, on the
six generated backends and the Interpreter), and a value is the data it is, its
expression lowered in the attribute it is written in. A `<final>`'s `<donedata><content expr>` is the same, read as the
state is entered, where no event's payload is in scope (so `_event.data` is refused
there): a record variable is the pairs of its fields
(`scenarios/static_donedata_record.json`), and any other expression is the one value
the done event carries, whole, held to the same rule — `8`, `"tally"`, or, for one that
cannot be computed, `""` with `error.execution` raised
(`scenarios/static_donedata_content_value.json`, `static_donedata_content_text.json`
and `static_donedata_content_lost.json`, on the six generated backends and the
Interpreter). A `<send>`'s
`delayexpr` is a string, the CSS2 time the delay is written in (`wait + 'ms'` for
an integer `wait`), computed from the machine's fields when the send runs and read
as a time by the one duration reader every backend shares: a value that is no
time, a bare number included, and an operation that fails are the argument error
of W3C SCXML 6.2.4, so `error.execution` is raised and the message is not sent
under some default wait. It takes no `delay` beside it. A machine that has one
must be driven with `tick()`, as one with a written delay is
(`scenarios/static_send_delay.json`, whose `advance_ms` and `advance_us` steps move
a manual clock, the last send held to the microsecond it is due; the Interpreter's
replay moves its scheduler's logical clock, and C11 replays it as the others do). The text
of a `delayexpr` is bounded by what the data model declares, as every text a
machine holds is: one whose text has no bound (a call whose callee declares none
on what it returns) is refused where it is written, as
`scxml/static-datamodel-rule`, on every backend, so a machine with no heap holds
every delay (docs/adr/0134). A Rust machine computes the delay with no heap on
either profile. `<integer> + '<unit>'`, the unit `ms` or `s` in either case
with nothing before it and only whitespace after it
(`tests/durations/count_unit.json`), is computed from the integer by checked
arithmetic with no text at all (`helpers::send::delay_of_count`), and answers
as the text it spells read by the one reader does, for every value of the
integer's type: a negative value, microseconds past the largest delay and an
operation that fails are the same argument error. Any other `delayexpr` is
written into a buffer on the stack sized as C11 sizes its join below
(`helpers::send::DelayText`, `sce_delay_text!`), a conditional one of whose
branches joins as one buffer of the larger branch, and read by the one reader;
one that joins nothing is read where it is. C11
holds a string in a bounded buffer, so it writes an expression that joins text
into one the generator sizes from what the data model declares
(`SCE_FORGE_CONCAT`, `sce/forge/wire.h`): a string variable by the capacity it
declares, a literal by its text, an integer by the digits of its type — the ten of
a `uint32`, so `wait + 'ms'` is a buffer of thirteen bytes with its terminator —
and a chain `a + b + c` is one buffer, not a join of a join. The text of each
part is the one the wire writes (a string as itself, an integer as its decimal
digits), and a buffer sized from the bounds cannot overflow, so a join never
holds a truncated text. The buffer lives as long as the block that reads it,
which is where a delay, an event name, an id and a request's source are read.
C11 refuses a join with an operand the model declares no size for, and one with a
floating-point value, a boolean or another type whose text is not the same in
every backend, as the other backends refuse the latter. A `<send>`'s
`eventexpr` is the same for the name of the event the send delivers: a string
computed from the machine's fields when the send runs, so the one `<send>`
delivers a different event once the name it reads has changed, and a name that is
empty, or that an operation fails to compute, names no event, which is the
argument error (`error.execution`, nothing sent). It takes no `event` beside it,
and needs no script engine
(`scenarios/static_send_event.json`, on the six generated backends and the
Interpreter, where C11 holds the name in a string variable). A `<send>`'s
`targetexpr` is **a computed target**: a string computed from the machine's
fields when the send runs, chosen among the routes the document declares as
`sce:targets="#_internal #_parent"` (docs/adr/0005, decision 3), because a machine
with no script engine has nothing to learn from when the send runs where it can
send. The value is compared with the entries when the send runs, and the send goes
by the entry that matches; a value in none of them is `error.communication` and
nothing is sent — whether or not the route is one the machine could send by, since
the declaration is what the send was held to. An entry is a target of the SCXML Event
I/O Processor as a written `target` is — `#_internal`, `#_parent`, `#_scxml_<session>`,
`#_<invokeid>` or `sce://scxml/<session>`; a Mesh peer (`#name`) is a service a
backend gains with its own runtime (decision 5) and is refused in the set, and so is
anything the processor cannot address (§scxml-6.2.4). The instances of an open
machine (docs/adr/0113, D2, amended) are one route, `mesh://<machine>/{instance}`:
an RFC 6570 URI template whose one variable expands to an instance id, which holds
a value that is the origin of an instance of `<machine>`, `mesh://<machine>/<id>`;
the instances are an open set, so no document can list them one by one, and one
instance's origin may also be an entry of its own. The value is commonly
`_event.origin`, a string the machine holds while it processes the event
(§scxml-5.10), so a server answers the instance that sent a request with
`<send targetexpr="_event.origin" sce:targets="mesh://phone/{instance}">`. The
Rust host core routes such a send to its Mesh router; every other backend refuses a
document that declares the route or reads `_event.origin` under `sce-static`, by its
name (`generate/unsupported-feature`). Four things are refused where
the attribute is written, as `sce:candidates` is: an entry that names no route, one
named twice (`validation/incompatible-attributes`), none at all
(`validation/empty-value`), and `sce:targets` on a send with no `targetexpr` or whose
`type` is another processor's. A `targetexpr` that declares no set is refused at the
attribute (`scxml/static-datamodel-rule`: there is no finite list to lower), and so
is one beside a `target`, since the element takes one. The attribute is read under
every data model, as `sce:candidates` is, and held to only under `sce-static`: under any
other the engine routes whatever the expression computes, so the declaration is an
audit of the routes and the document an Interpreter lowering writes, which keeps it, is
the document it was. The expression costs no script engine,
and a delayed send whose declared routes include a `#_` location other than
`#_internal` is a send waiting on another session for the saved state's purposes.
The Interpreter runs the document's own `<send>`, so its lowering rewrites the
attribute to `$SceStatic.route(<expression>, [<entries>])`: a value that is none of
the entries is the empty target, which its engine answers as it answers any address
nobody is at (`scenarios/static_send_target.json`, `fire` declaring `#_internal` and
`#_parent` and `narrow` declaring `#_parent` alone; every generated language lowers it
too, each refused by name — `a <send> with a targetexpr has no <language> lowering yet`
— until it did, and the refusal was removed from the shared walk when the last of them
did). **Rust** lowers it: the value is computed from the machine's fields,
held to the declared routes by a `matches!` over them, and routed by the one
`Engine::send_to_target` that routes a value read at run time for a script-engine
machine (`a_static_rust_send_target_is_held_to_its_declared_routes_rust.cases`); a
`no_std` build has no such routing and refuses the send by name
(`a <send> with a targetexpr has no Rust no_std lowering yet`). **Kotlin** lowers it
the same way: the value is compared with the declared routes, one that is none of
them becomes the empty target, and the one `sendToTarget` that routes a value read at
run time answers it as it answers any address nobody is at
(`a_static_kotlin_send_target_is_held_to_its_declared_routes_kotlin.cases`), and **Go**
does too, through `engine.SendToTarget` and a `switch` over the declared routes
(`a_static_go_send_target_is_held_to_its_declared_routes_go.cases`), and **Python**
compares the string with a tuple of them and routes it through `routed_to_target`
(`a_static_python_send_target_is_held_to_its_declared_routes_python.cases`). **C++**
compares the string with the declared routes and routes it through
`engine.sendToTarget`, as a machine with a script engine does; a machine that holds no
session passes the empty own-session id
(`a_static_cpp_send_target_is_held_to_its_declared_routes_ctest.cases`), and **C11**
holds the route in a buffer it fills only with an entry the value equals — a value no
entry names leaves it empty, which the one table `sce_classify_send_target` reads as an
address nobody answers at
(`a_static_c11_send_target_is_held_to_its_declared_routes_ctest.cases`). A `<send>`'s
`typeexpr` is **a computed type**, for the reason a computed target is: a string
computed from the machine's fields when the send runs, chosen among the processors the
document declares as `sce:types="http://www.w3.org/TR/scxml/#SCXMLEventProcessor
http://www.w3.org/TR/scxml/#BasicHTTPEventProcessor"` (docs/adr/0005, decision 3). The
value is compared with the entries when the send runs, and the send is delivered by the
processor the matching entry names; a value in none of them is `error.execution` and
nothing is sent — whether or not it names a processor this build serves, since the
declaration is what the send was held to. An entry is a processor every generated
language and the Interpreter deliver through, by its URI: the SCXML Event I/O Processor
and BasicHTTP. A type the host serves is chosen by a written `type`, as before. Where
the attribute is written, an entry that names no such processor, one named twice
(`validation/incompatible-attributes`), none at all (`validation/empty-value`), and
`sce:types` on a send with no `typeexpr` are refused; at the `typeexpr` itself
(`scxml/static-datamodel-rule`) so is one that declares no set, one beside a `type`,
and one beside a `targetexpr`, since a target chosen among `#_` locations is no address
for the HTTP processor the type may name. No generated language has a template of its
own for it: the walk expands the `<send>` into an `<if>` whose branches are one `<send>`
of a written `type` for each declared processor, taken when the value is that
processor's, and whose `<else>` is a `<send>` of a type nothing delivers through, which
every engine already answers with `error.execution`
(`a_computed_type_expands_to_one_send_for_each_processor_it_declares.cases`). Each
engine therefore delivers by the arm it has for a written type, and a language that
refuses a written one refuses a set that names it, and none refuses BasicHTTP. The
Interpreter runs the document's own `<send>`, so its lowering rewrites
the attribute to `$SceStatic.processor(<expression>, [<entries>])`, which throws for a
value outside the set, so the attribute cannot be evaluated and the engine raises
`error.execution` with nothing sent
(`scenarios/static_send_type.json`, on the six generated backends and the
Interpreter). A `<cancel>`'s
`sendidexpr` is the same for the id of the delayed send it removes: a string
computed from the machine's fields when the cancel runs, so the one `<cancel>`
removes another send once the id it reads has changed. An id no send holds, the
empty one included, cancels nothing and raises nothing; an id that an operation
fails to compute is the argument error, `error.execution`, and removes none. It
takes no `sendid` beside it, and needs no script engine
(`scenarios/static_cancel_expr.json`, on the six generated backends and the
Interpreter, whose `advance_ms` steps move the clock the sends wait on). The id
names a send the document wrote with an `id`, or one whose generated id an
`idlocation` handed the document (**Generated send ids** below). The value
crosses twice, as the text a form or a
host's `params` carries and as a JSON value in `_event.data`, and both are
rendered from one typed value: a bool is `true` / `false` and a JSON boolean, a
string is itself and a JSON string, an integer is its decimal digits and a JSON
number (a 64-bit one a JSON string of them, below), a real is its decimal spelling
and a JSON number. ⚠ The text of a real
is the backend's own spelling, and the two differ where one writes an exponent
(Kotlin `1.0E-5`, Rust `0.00001`): the wire helpers every `<param>` already
crosses through have always done so, and a receiver reads the text as a number.
Only the
values every backend renders alike are admitted: a bool, a string, an integer
(`int8` … `uint32` widened to `i64` / `Long`, which a `double` holds exactly; a
64-bit one as below) and a real (`float32` widened to `f64` / `Double`, exactly).
Bytes, a list and a record have no spelling yet.

**A 64-bit integer.** `int64` and `uint64` cross as the text of their digits, a
JSON string (`"9007199254740993"`, `"-5"`), and not as a JSON number: a backend
that reads a JSON number through a `double` carries one past 2^53 with its low
bits wrong and no error, while another carries it exactly — two backends giving
one document two values. As text the value reaches every engine as it was sent,
and the text of a `<param>` (a form's field, a host's `params`) is the same digits
a number would have had. A typed payload field of those widths is read from that
text, or from a JSON number whose magnitude is at most 2^53 - 1, the integers
every engine holds exactly as a number; a number past that, digits that are no
canonical whole number (`"007"`, `"-0"`, `"1.5"`, `"+3"`), a minus sign on an
unsigned field, and a value past the width are refused as a field of another type
is (`error.execution`), on every engine, so one payload gives one field wherever it
is read. A host that raises a typed event (`raise<Event>`) writes the same text
into the data beside the typed carrier, and a host that completes a typed
`<invoke>` (`sce:result`) writes it in the record it hands the generated
interface: every backend's record writes a present `int64` or `uint64` field, an
optional one included, as the digits, so a day or a total past 2^53 - 1 reaches
the machine as it was sent. The Interpreter's data model holds an
integer only where a Number holds it exactly, so a value past 2^53 - 1 is a value
inside the expressions that compute with it there (a remainder, a comparison) and
not one a variable keeps; `scenarios/static_wire_wide.json` holds the rest on every
engine. An enum value is admitted as the name
its enum document declares for it, a string and as a saved state holds one — a
variable declared `enum:<alias>`, a field of a record variable, an
`<alias>.<variant>`, or a conditional of two of them — written through the
enum's own name on each backend (Kotlin's `declaredName`, Rust's `sce_name()`,
Go's `String()`, Python's `sce_name`, C++'s `sceLogName` and C11's
`<enum>_declared_name`), so the wire carries `agenda_list` and not an
identifier a backend made of it. One read from a loop's record item has no
lowering yet and is refused with the values that have no spelling. A value read
from the payload of the event the transition is on is carried on as any other,
an enum field of it as the name its enum declares: the transition's content then
runs only for a delivery that carried the payload, as an `<assign>` that reads
it does. It is read there and nowhere else: an entry, an exit, a host-run
`<invoke>` and a `<final>`'s `<donedata>` run when no event's payload is in
scope, and a transition on an event that declares no schema has no typed
payload to read, so a read in any of them is refused, saying where the payload
is read. The same holds of a transition's `cond`: one that reads `_event.data`
on an event that declares no schema is refused, because the data of such an
event is text this data model has no type for, and the guard was once accepted
and written into the machine as the text the author wrote.
`scenarios/static_payload_relay.json` carries a payload on as the
params of a `<send>` on the six generated backends and the Interpreter.
`scenarios/static_wire_enum.json`
holds an enum value in the params of a `<send>` on the six generated backends and
the Interpreter, whose lowering leaves the name its enum declares as the variant
lowered it, and `static_donedata` one in a `<donedata>` the same way. The Interpreter's lowering
rewrites the pairs of a `<donedata>` where each is written, and finishes an
inline `<content>` to the string it spells at the place it is written —
`<content>42</content>` becomes `<content>&quot;42&quot;</content>`, which an
engine reads as the string `"42"` where it would read the first as a number —
so the done event carries what the generated backends carry. A `<content>` that
holds an element is refused by name there, since an engine reads it as a
document and the generated backends carry it as a string.

**A message is whole or not sent.** A value of a `<send>`'s `<param>` that
cannot be computed — a checked integer operation that overflows — refuses the
message whole (§scxml-6.2; docs/adr/0167, D1): `error.execution` is raised
once when the document declares it, carrying the send id, nothing is
delivered to any target, and the error ends the block the send stands in
(§scxml-4.9), on every backend and the Interpreter, whose lowering names the
event through the library's `sentComputed` over the values that can fail, one
of the send's own arguments. A receiver therefore never takes a typed event
that lacks a field. A value of an `<invoke>`'s `<param>` that cannot be
computed is the evaluation that failed (W3C SCXML 5.7.1): `error.execution` is
raised, the pair is left out and the invocation still starts, exactly as a pair
a script engine could not evaluate. A `<param>` whose `location` is empty, or names no
declared variable, names no value, which this data model knows at build time:
the build refuses it (`expression/empty`, `expression/unknown-identifier`) on
every backend and for the Interpreter, so the rule above that a value fails
when the element runs covers an `expr` alone. Under `ecmascript` such a
`<param>` keeps the recommendation's rule (§scxml-5.7): `error.execution`,
the pair ignored, and the message still sent. A literal string is folded at
build time and crosses as written.
`sce-build/tests/fixtures/host_processor/statechart_static_host_params.scxml`
holds Rust and Kotlin to it: a run that changes every variable before the send
and the invoke read them is told from a copy taken at start-up, a send whose
`<param>` overflows is told from one that went without it, and an invoke's
`<param>` that overflows from one dropped in silence. Measured 2026-10-01, a
`<param expr>` here had been typed, accepted and never lowered: the Kotlin
machine sent an empty payload, the Rust machine called a script engine it had
not been given and did not compile, and a host invoke read a copy of the
variable inside an engine that `<assign>` never wrote.

A `<donedata>` `<param>` is the same value on the same wire: the pairs that
survive are the JSON object a `<final>`'s done event carries — `done.state.<parent>`
for a final inside a state, and what the invoking parent reads as
`done.invoke.<id>` (stashed by `donedataAtFinal`) for a top-level one — written
by name, so the order the pairs were written in is not part of the answer. A pair
that cannot be computed is left out and the event is still raised, with `{}` when
no pair survived. `sce-build/tests/fixtures/static_datamodel/static_donedata.scxml`
holds Rust, Kotlin and C++ to it. Measured 2026-10-03, this one too had been judged
and accepted and never lowered: the Rust machine called a script engine it had not
been given and did not compile, and the Kotlin machine raised its done event with no
data at all, silently. C++ computes each value into a `ScriptValue` and hands the
pairs that survive to `DoneDataHelper::collectParams`, which writes the object with
the one writer `evaluateParams` uses for the pairs an engine evaluated. A
`<content expr>` has no typed form and is refused at parse, as it was.

A `<donedata>` that carries inline `<content>` in place of `<param>`s hands its done
event the text as the string it spells, finished at build time as a `<send>`'s
literal content is (the JSON string, whitespace-normalised, or the XML as written)
and copied into the event's data: `<content>42</content>` is the string `"42"` on
every backend, never the number an engine would read, and no script engine reads it.
Measured 2026-10-04, Rust, Go, Kotlin, Python and C++ generated a call to one for it,
which made `needs_script_engine` true for a machine that was to have none, and C
refused it by name. `static_donedata_content` holds every backend to it, and
`a_donedata_content_is_the_text_it_spells_and_no_engine_reads_it` reads the generated
machines.

Rust holds a string variable in a `SceString<N>`, its bound in its type
(docs/adr/0086, section 7.4), and writes one through that type's checked
constructor — `SceString::<N>::from_text(&value)?` — so a text past the bound
fails the assignment as any other failure does; a string handed to a host action
stays borrowed (`&str`). A text whose most bytes the build proves are within the
bound (a literal of that length or less, a variable or a field of no larger
bound, a join or a conditional of such) cannot fail the store, and is written
through the constructor that takes the proof, `SceString::<N>::within::<L>(&value)`,
with no `?` (docs/adr/0133). C++ holds it in an `SCE::Forge::OwnedText<N>`
(docs/adr/0086, section 7.4), written through the runtime's checked construction
(`SCE::Forge::Checked::held<OwnedText<N>>(sce_failure_, value)`), which records the
capacity failure past the bound, or, for a text proven within it, through
`SCE::Forge::Proven::held<OwnedText<N>>(value)`, which records none; it is lent to
a host as the `const std::string &` it holds. Kotlin has one `String` for both.

**Generated send ids.** A `<send>` with an `idlocation` has the machine generate
its id (§scxml-6.2.4), and the document keeps it in a variable a later `<cancel
sendidexpr>` names (`scenarios/static_send_idlocation.json`, on the six generated
backends and the Interpreter). The id is `_auto_send_` and the number of ids this
machine has generated, counted from one. The count is the machine's own, so two
sends of one machine never hold one id and a document's ids do not depend on
what ran beside it. An id belongs to one execution of the element, not to the
element: a `<send>` run twice leaves two sends waiting under two ids, and the
variable holds the latest. It is written before the send reads any other
argument, so it is there even when a later argument cannot be evaluated and the
message is discarded (`error.execution`), and the error carries it.

The place is a string variable the document declares — not a record's field, a
list's element, or what a `<foreach>` binds, which would be a copy no one reads
— and it declares an `sce:capacity` of at least 32. The id is at most 31 bytes
(`_auto_send_` and the twenty digits of the largest count), and a machine is
built with no error to raise for a write that does not fit (§scxml-4.9), so a
bound the id could exceed is refused at the attribute, not carried to run time;
32 leaves a C buffer the room of its terminator. The element takes one id, an
`id` or an `idlocation`, never both. No script engine is asked
(`needs_script_engine` is `false`); a C machine carries a count and a 32-byte
buffer for it, only when it generates an id, and asserts that `SCE_MAX_ID_LEN`
holds them.

⚠ The text is one spelling on the generated backends, but not the same count
everywhere: the Interpreter generates the id with its own generator, so a
scenario compares what a `<cancel>` removes and never the id, and Python draws
the ids of its anonymous delayed sends from the same count, so the number its
document sees can run ahead of the other backends'. The count of a Rust or Kotlin
machine is saved (`sendseq`, above), and a restored machine's `<cancel>` reaches
the send by the id the document holds
(`a_generated_send_id_survives_a_restore`, on both, over
`saved/static_send_idlocation_armed.json`).

**Child sessions.** An `<invoke type="scxml">` hands its child the values its
`<param>`s and `namelist` name (W3C SCXML 6.4.1), each to the child's variable of
the same name; a `namelist` name is the `<param name="x" expr="x"/>` it
abbreviates. Under this model a child's variable is a native field that only the
child's own code sets, so a value is accepted only where the child gives it a
field to arrive in: the child is a `sce-static` document (written inline, beside
this document under `src`, or a standard statechart under its library name, below),
declares the name as a top-level `<data>`, and declares
it as a bool, a string, an integer or a real. The value is held to that variable's
type as an `<assign>` to it would be, read from the invoking machine's fields when
the invoke executes — at the end of the macrostep that entered its state, after
the entry actions, not when the state was entered — and lowered to native code, so
it costs no script engine. A string is held to the bound the child declared for
the variable, in UTF-8 bytes, whatever it came from: past it the value fails as
any other does (below), and is left out. A name the child does not declare, a variable of
another kind, a name handed twice and a child under another data model are refused
at the `<param>` as `scxml/static-datamodel-rule`: each would be typed, accepted
and never delivered (measured 2026-10-01 on Rust and Kotlin, when no generated code
handed a parent's `<param>` to a child).

**What a send carries is held to the field that reads it**, where the build knows the
reader: the schema this document declares the event by (whatever the `<send>`'s target),
and the schema each child a `<send target="#_<id>">` is delivered to declares the event
by — a child started by the invoke of that id (inline, under `src`, a standard statechart,
or each of a hybrid invoke's candidates) that is a `sce-static` document this build read.
A `<param>` or `namelist` name the field's type cannot hold is refused at the `<param>` as
`scxml/static-datamodel-rule`, naming the reader, the field and both types: a value of an
enum, which crosses as the name its variant declares, where the field is a number or a
string; a number, a string or a bool where the field is an enum; a string, a byte string,
a bool or a real where the field is an integer; and any other value of another kind than
the field's, but for an integer where the field is a real, which holds one. An enum
value stands where the field holds a revision of the same enum (docs/adr/0044, the rule
the network holds an enum field to). The width of a number is not held here: a value past
the field's width is refused when the delivery is read, as every payload is. Such a value
never fits the schema, so every delivery of it would be refused where it arrives, the
child's state untouched and the parent told nothing. Measured 2026-10-21, before the rule:
a parent sending `<param name="value" expr="_event.data.status"/>` (a value of an enum)
to `sce:std/shared/record_list.scxml`, whose `value` is an `int64`, passed `check` on
every backend; only a literal was ever held to a schema, and only to the sender's own.

**A text is held to the bound of the field that reads it** the same way (docs/adr/0050).
A string or a byte string whose most bytes a declaration states is refused where it is
sent when that bound is past the `sce:max-size` of the field that reads it: a literal by
its own length, a string or byte-string variable by its `sce:capacity`, a field of a
record variable, of the element a list of records is indexed at, of a `<foreach>`'s
record item or of the payload by the `sce:max-size` its schema declares, a conditional
by the larger of its two values and a join by the sum of its two, each bound as the
build resolves it (`sce:limit`, so `--limit` moves the two sides together). A value
whose length no declaration states (a call) is held where it arrives, as before. The
narrowing the language offers is the assignment: the value taken into a variable whose
`sce:capacity` is the field's bound or less, which fails as `error.execution` when it
does not fit, is then sent. Measured 2026-10-21, before the rule: a parent that sent
the 96-byte `text` of a record of the list's write (now `record_op`) as the 32-byte `text` of
`record_list.edit` passed `check`, and the list refused every delivery past 32 bytes
when it read it. `sce-build/tests/a_send_is_held_to_the_schema_its_receiver_reads.rs`
holds both rules.

A child may be a statechart of the standard library, named as an import names a
standard document: `<invoke type="scxml" src="sce:std/shared/record_list.scxml">`
(docs/adr/0042). Its text is the one `sce-codegen` embeds and is never looked up
beside the parent, and a name the library does not hold is refused at the `<invoke>`,
naming the library as where it looked. The child is carried as one written inline is,
under the same synthesised name (`<parent>__sce_synth_invoke__<id>`), so every backend
generates it beside its parent as it generates an inline child, and its own imports
resolve inside the library; the `source-hash` of the parent's tree covers it and every
standard document it imports. The same statechart is generated on its own by that name
(`sce-codegen generate sce:std/shared/record_list.scxml`). A standard child has no
place in its parent's text for the Interpreter's lowering to rewrite it at, so the
lowering reads it from the library as a document of its own and writes it beside the
parent under its stem (`record_list.scxml`), rewriting the parent's `src` to that name
(`sce-codegen lower --out-dir`, §2.15).
`sce-build/tests/a_standard_document_is_imported_by_name.rs` holds this.

A standard document's `name` is the stem of its file and is its own across the whole
library, whichever directory it is in: the unit a document is written as is named for
the document on every backend, and a consumer that generates two directories of the
library into one namespace (a Swift target has none of its own) would write two units
of one name as one file. So the record a link's refusal carries is
`sce:std/link/link_refusal.scxml`, beside `sce:std/lift/refusal.scxml`. The same test
file holds it (`every_standard_document_has_a_name_no_other_has`).

A child written inline has no place of its own, so it is read from the directory of the
document whose `<content>` holds it: its `<sce:import>`s resolve as that document's do, a
library name (`sce:std/...`) from the library and any other `src` beside the document that
holds it, on every route that reads the document (`generate`, `check`, the Interpreter's
lowering). `sce-build/tests/forge_codegen_event_schema_smoke.rs` holds this on every backend.
A copy staged away from the directory its author wrote it in — the parent a build copies
into its output tree, or an inline child a run wrote to `-o` as its own document and a
later `--as-child` run reads from there — has its relative imports read from the
`--input-root` when they are not beside it: that is the directory they were written from,
and the one the `source-hash` covers. Only a run whose imports are not beside the document
reads them there; one whose imports are beside it reads them as before.

A child written inline may start children inline in turn, to any depth. Each is a machine
of the run that generates the document, written beside it in the package or module the
document's own inline children are written in (the `--parent-stem` one under `--as-child`),
and named after the machine that starts it: a child's child is
`<parent>__sce_synth_invoke__<id>__sce_synth_invoke__<id>`, where each `<id>` is the
invoke's identifier (below). The same test file holds this.

**An invoke's identifier.** Every name generated for an `<invoke>` — a child machine's
name, each backend's fields, wrappers and counters for it, a child's host operation
(`actions_for_<id>`), a typed host invoke's records and methods — is built from one
identifier derived from its id, never from the id itself (`model::invoke_identifier`).
An id written in lower snake case (words of lowercase letters followed by any digits,
joined by single underscores: `kid`, `inv_param`, `child2`) is its own identifier.
An `<invoke>` that names no id is given `_invoke_<n>`, whose identifier is `invoke_<n>`.
Any other id is escaped: `0z` and then its characters, a lowercase letter but `j` and `z`
or a digit as itself, `z` as `zz`, an uppercase letter as `zu` and the letter in lower
case, anything else (`j` among them) as `z`, its code point in hexadecimal and `z` — so
`_x` is `0zz5fzx`, `invokedChild` is `0zinvokedzuchild` and `a_0` is `0zaz5fz0`. A
candidate of a hybrid `<invoke>` has an identifier of its own, the invoke's, `0j` and its
stem's, joined by underscores (`model::invoke_candidate_identifier`: `work` with the
candidate `static_hosted_first` is `work_0j_static_hosted_first`, and its host operation
`actions_for_work_0j_static_hosted_first`); no identifier holds a digit followed by `j`,
so an invoke `a` with a candidate `b` and an invoke `a_b` are two names. Two ids of one document
never share an identifier, nor a spelling of one in any case a backend writes it in, and
an identifier is a legal part of a name in all six languages: it never begins or ends with
an underscore nor holds two together, and is always written after a fixed prefix. The
`<n>` of a generated id is numbered past every id the document's author wrote that is
`_invoke_<n>` or whose identifier is `invoke<n>` (Pascal case would spell both
`Invoke<n>`), so an author's `_invoke_0` beside an invoke with no id is not refused as a
duplicate the author never wrote. A deployment that names a carried child's machine
(SCE_MESH.md, rule 3) names it by the identifier.

A child that declares `<sce:action>`s takes the host that performs its acts when it
is built, because its first `<onentry>` can already perform an act and a host
installed afterwards would arrive one act too late. So the host has to exist when
the invocation starts, and the parent is the one that obtains it: its own host
interface gains, for each `<invoke type="scxml">` whose child declares acts, one
operation that answers the child's host (`fun actionsForWorker(): WorkerActions` in
Kotlin, `def actions_for_worker(self)` in Python, `ActionsForWorker()` in Go,
`virtual WorkerActions& actionsForWorker()` in C++, a reference to a host the answering
host owns and keeps alive past the child's end, a function pointer answering a
pointer to the child's table in C11, and in Rust an associated type bounded by the
child's own trait with the operation that answers a value of it, since the child's
machine is generic over its host and the parent's field names it
`<A as ParentActions>::ActionsForWorker`), and for
each candidate of a hybrid `<invoke>` that declares acts one of its own
(`actionsForWork0jStaticHostedFirst`, named after the candidate's identifier, above),
since each candidate is a document with acts of its own. The machine calls it each time
it builds the child — on entry of the invoking state, and on a restore, which resumes the
child of a format-2 state where it stood and starts the child of a format-1 one again
from its beginning, in a process whose host the one answered before is gone with — and
builds the child with what it returns, so a state invoked again is given a host of
its own and nothing a host kept for one child is carried into the next
(docs/adr/0005, decision 6; `static_child_host` and `static_child_host_hybrid`, driven
by `AChildIsGivenItsHostByItsParentTest` and
`AHybridCandidateIsGivenItsHostByItsParentTest` in Kotlin and by
`test_a_child_is_given_its_host_by_its_parent.py` in Python, whose machine asks a
Python host object and keeps what it answered, and by
`a_child_is_given_its_host_by_its_parent_test.go` in Go and
`AChildIsGivenItsHostByItsParentTest.cpp` in C++ and `test_static_child_host.c` in C11,
none of which has a saved state and so a restore; the C11 one adds the table that answers
NULL, which is an invocation that does not happen; and by
`a_child_is_given_its_host_by_its_parent.rs` in Rust, which restores). A parent that
declares no act of its own still takes that host, and the recording host it generates
takes one source per child, the function a test hands it (in Rust it is generic over what
each answers, and derives neither `Default` nor `Debug`), and records each question
beside the acts. An act
whose name is spelled as one of those operations, in any language's convention, is
refused where the second is written (`<sce:action name="…">` names one host method, not
two). Two children's operations are never one method: each is named after an invoke's
identifier or a candidate's (above), and no two of those share a spelling.

Every generated language does this, for a parent of either data model, and so does the
Interpreter, which has no interface to generate: its child sessions are built by the engine
that runs the parent, and the host a child takes is the one its parent's host answers to
`INativeActionHost::hostForChild(invokeId, document)`, asked each time the invocation
starts (entry and a restoration of a snapshot alike) and installed on the child before
anything of it runs. `document` is the stem of the document the child was loaded from —
the last path segment of its `src`, or of its evaluated `srcexpr`, without extension, which
tells the candidates of one hybrid `<invoke>` apart as `actionsForWork<Stem>` does on a
generated parent — and is empty for a child written inline as `<content>`. A parent with
no host, or a host that answers none (the default), leaves the child without one, and an
act it performs is `error.execution` in the child, as in any machine nobody installed a
host on. `sce-codegen lower` lowers an `<invoke>` of a child that declares acts, with the
`<sce:action>` carried as written (docs/adr/0005, decision 6;
`NativeActionRunsUnderTheInterpreterTest`, which starts a child from a document, and
`AStaticDatamodelRunsLoweredUnderTheInterpreterTest`, which runs `static_child_host` and
`static_child_host_hybrid` lowered). The code a generated parent would write otherwise
is the child's constructor called with the host left out: measured 2026-10-06, it does
not compile in Rust, Kotlin, Go or C++ and Python fails when the invoke starts, and C11
held the child as a value with no act table to give it; and measured 2026-10-07, a
parent that is not `sce-static` was not refused anywhere, since only the static lowering
asked. Each language was refused by name until it gave its host interface the operation
and replayed the fixtures, and the refusals were removed when the last of them did
(2026-10-07, the Interpreter included).

Each generated `sce-static` machine with such a variable carries the way in:
Kotlin a nested `InvokeParams` and `acceptParams`, Rust `<Machine>InvokeParams` and
`accept_params`, Go `<Machine>InvokeParams` and `AcceptParams`, C++ a nested
`InvokeParams` (a `std::optional` per variable) and `acceptParams`, each slot `null` /
`None` / empty when nothing is handed its variable (the slot of a variable declared
`optional<T>` is that backend's one optional type itself, `Option<T>`, `T?`,
`std::optional<T>`, `optional.Of[T]` or `Optional[T]`, and not a second one inside
it: see "A child's optional variable" below); C11 a `<machine>_invoke_params_t`, a slot
and a `has_` flag per variable, and `<machine>_invoked_accept`, which the invoking machine
calls between the two steps its start takes (`<machine>_invoked_begin`,
`<machine>_invoked_enter`, described with C11 below).
The invoking machine builds one from its fields and gives it to the child before
the child starts. A handed value is its variable's initial value, in place of the one
its `<data>` declares (§scxml-6.4, docs/adr/0098): `accept_params` declares the
variables again in document order, each handed one with its value and every other one
with its own initial value, so a variable declared after a handed one and initialized
from it reads the handed value. An initial value of a static variable can neither fail
nor act (one that could is refused where it is written), so the second declaration of
an unhanded variable is not observable. The parent types each value against the
variable it lands in, which a static child declares and a script-engine child does
not: that is why a static child is handed a typed object and a script-engine child is
handed every name its parent evaluated, to take what its own top-level `<data>`
declares (docs/adr/0098, "The typed `InvokeParams` of a static child"). A value that cannot be
computed — a checked integer operation that overflows — is the evaluation that
failed (W3C SCXML 5.7.1): `error.execution` is raised when the document declares
it, that one value is left out, and the child still starts. The witness is
`sce-build/tests/fixtures/static_datamodel/static_invoke_params.scxml`, driven on
Rust, Kotlin and C++ (the restore half is not, for C++ has no saved state): its
child ends only when it holds both a `<param>`'s value, read
after the entry action that changes it, and a `namelist`'s, and a child handed
nothing keeps its declared values and never ends. A string's bound has its own,
`static_invoke_string.scxml`, driven on all six backends (Rust, Kotlin, C++, Go,
Python and C11): its children hold four bytes, and one handed four ends on them
while one handed eight bytes and one handed two characters of five bytes are
left out and reported, each starting with the value its `<data>` gave it. A bound
counted in characters lets the second through, and a child that took a value past
its bound never ends.

**One document started more than once.** Several `<invoke>`s of one state may name
one document by `src`, each under an `id` of its own and each handed its own values:
the child's machine is generated once, and each invoke holds a session of it, with
the variables that session was handed and the ones it changed since. Nothing of the
child tells its sessions apart but what they were handed, so the invoking machine
tells them apart by three things it already has: the id it sends to
(`<send target="#_cam2">` reaches that session alone), the id a session ends under
(`done.invoke.cam2`), and what a session sends back, a field of the event's typed
payload that carries a value it was handed. A `sce-static` document reads an event's
payload and not who sent it, so a child that must be told from its siblings by its
own events is handed its number and sends it. A saved tree holds each session under
its invoke's id, and a restore resumes each where it stood. The witness is
`sce-build/tests/fixtures/static_datamodel/static_invoke_channels.scxml`, which
starts `static_channel.scxml` four times, each handed a camera's number: a channel
handed N ends at its (N+1)th fault, the machine lets one channel recover at a time
and keeps the others waiting, and leaving the state cancels the four and entering it
again starts four that hold nothing of the old ones. Its scenario,
`static_invoke_channels`, is replayed on Rust, Kotlin, Go, Python, Swift, C++, C11
and the Interpreter, and `static_invoke_channels_restored`, the same steps with the
tree saved and restored between them, on the seven that save. On C11 each of the four
is a struct of the parent (`sm->child_cam0` to `sm->child_cam3`), started through the
one `static_channel_invoked_begin`, so four from one state is the whole of the
default `SCE_MAX_INVOKES`.

**A child's optional variable** (docs/adr/0055, step 10). A child's top-level
`<data>` of `optional<T>` over a bool, a number or a text is handed the whole
optional value its `<param>` (or `namelist` name) computes: a value of `T` is
present, `null` is absent, and an optional variable of the invoking machine is
handed as it is; a text is held to the `sce:capacity` the child declares, and a
value past it fails as above, is left out, and the child keeps its own start. A
value not handed is the child's own start, so an absent value is no more than a
value not handed: where the child's variable starts at `null` the two are the
same state, and the slot that carries the seed is the backend's optional type
itself (`Option<T>`, `T?`, `std::optional<T>`, `optional.Of[T]`, `Optional[T]`,
and in C11 the `sce_optional_<elem>_t` the invoking machine writes into the
child's variable whole), with no second absence inside it. Where the child's
variable starts at a value (`expr="3"`), an absent value would leave it that value
and read as "not handed", so the `<param>` is refused unless its value is never
absent (a value of `T`, or `x ?? d`), naming the start and the two repairs, as
`scxml/static-datamodel-rule`. An optional enum, byte string or record, like an
enum, a byte string, a record and a list, is handed no value. The witness is
`static_invoke_optional.scxml`, driven on all seven engines: five children end on
what they hold (an optional variable of the parent handed as it is, values of `T`
lifted, `x ?? d` handed to a variable that starts at a value, a text past its bound
left out and one that fits), and the sixth, handed an absent variable and `null`,
never ends. `sce-build/tests/a_childs_optional_variable_is_handed_an_optional_value.rs`
holds the judge's rules and what each backend writes for the slot.

A child is handed its values once, when it starts: a field the machine changes
while the child runs does not reach it. A restore starts each running child again
from its beginning (§2.15, "Saving and restoring"), and a start evaluates its
arguments, so the restarted child is handed what the restored machine's fields
hold, which differs from what the first start read when a field changed while the
child ran. That is the one definition of a start, not a loss: the child's own
progress is not saved either, so a saved state carries no copy of the values it
was handed. The fixture holds it: `watcher` is handed 7, `bump` makes the field 8
while it runs, and a restored machine's new `watcher` is handed 8.

**Integer operations.** A machine receives the failures of what it runs
(SCE_FORGE.md §3.4.1): every integer operation that can fail is checked at its
own width — the operands' type, not the comparison or the variable it feeds —
and so is a call of an imported algorithm that declares `may-fail`, which is
therefore admitted here. An operation the build proves cannot fail, every value
it reads holding any value of its declared type and a condition of the same
expression narrowing what its branch reads, is not checked and raises nothing
(docs/adr/0133): `count / 2 + 1` and `n > 0 ? n - 1 : 0` on a `uint8` are
total, `count + 1` is not. A statement whose every operation and store is proven
so has no error path in any backend's code, and the internal queue bound counts
none for it. A failure never wraps and never panics; it is
`error.execution` (W3C SCXML 5.10) on the internal queue, when the document
declares that event, and in its place: an `<assign>`, `<log>`,
`<sce:append>` or host action whose expression fails does nothing; a
transition's or `<if>`/`<elseif>`'s `cond` that fails is false (W3C SCXML
5.9). A variable's initial value is computed before the machine runs, with no
session to raise in, so one that could fail is refused where it is written.
`level + 3` on a `uint8` at 253 therefore leaves `level` at 253 on every
backend — `sce-build/tests/fixtures/static_datamodel/static_overflow.scxml`
holds each backend to it. An operation that names its rule does not fail
(§3.4.1, the expression vocabulary): `wrappingAdd(ticks, 1)` on a `uint8` at
255 writes 0, `saturatingSub(fuel, 1)` at 0 writes 0, and neither raises
`error.execution` — `static_wrapping_counter.scxml` beside it holds every
engine to that.

**A call of a codec** (docs/adr/0205). A statechart may import a codec,
`<sce:import kind="codec" src="frame.scxml" as="Frame"/>`, and the record its
fields read as, `record:Frame`, is the value its decode answers and its encode
takes. A decode will stand as the whole `expr` of an `<assign>` to a variable of
`record:Frame`, and an encode as the whole `expr` of an `<assign>` to a
`bytes[N]` variable whose `N` is at least the codec's most encoded bytes; a
failure of either will raise `error.execution` and end its block, as a failed
call of an algorithm does. No backend lowers either in a statechart yet: every
call of a codec the document imports, `Frame.decode(b)` or `Frame.encode(f)`,
is refused by name where its expression is judged
(`expression/unsupported-construct`, docs/adr/0205, D7). An algorithm the
statechart calls may call one where its backend lowers the call, which Rust
does (SCE_FORGE.md §4.12, "A call of a codec"); where the call can fail the
algorithm declares `may-fail`, and its failure reaches the statechart as the
algorithm's.

**A 32-bit real.** `sce:type="float32"` holds a variable in the single-precision
type the backend has — `float` in C and C++, `Float` in Kotlin, `f32` in Rust,
`float32` in Go — and every operation on one is rounded to binary32 where it is
made, not later and not wider: `16777216 + 1` is `16777216` on every backend,
where a double makes `16777217`. An operation is made at the precision of the
place its value lands. In a `float32` slot it is a single's; in a `float64` slot
it is a double's, a narrower operand widened first, which is exact; and where no
real is expected — an operand of a comparison, a condition — it is made at the
width of the wider operand, a literal taking its partner's. A literal beside a
single is the single nearest to what is written (`0.2` is `0.2f`), and a variable's
initial value is rounded to one. A `float32` that leaves the machine — in a
`<param>`, in the saved state, read by a host — leaves as the `float64` it widens
to, exactly: the single nearest `0.1` is `0.10000000149011612`, not `0.1`.
Python and the Interpreter hold every real in a double, so the generator writes
the rounding itself (`sce_algorithm.to_f32` and `Math.fround`) around each operand
and result made as a single and around a value that lands in a `float32` slot;
C and C++ compute a `float` operation as a `float` where `FLT_EVAL_METHOD` is 0
(x86-64 with SSE, AArch64). The element of a `list<float32>` is a single like the
variable: a `float64` appended to one lands as the binary32 nearest it. A payload
field a schema declares `float32` — read into a variable, a list or a record's
field — is the binary32 nearest the number the payload carries: a JSON number is a
double wherever it is read, so every engine rounds once, from that double, and a
number past the largest single (`3.4028234663852886e38`) does not fit the field, as
an integer past its width does not, and is refused as it is. `static_real32` and
`static_record_real32` hold the seven engines to the same numbers, derived from
IEEE 754 and observed from none of them.

Under `null` or `ecmascript` an `sce:type` on `<data>` is not refused and
not a field type: with `sce:direction` and `sce:initial` it is the
statechart's typed input and output declaration that the authoring tool
(`tools/authoring`) drives a machine through. `sce-static` is the model
that makes the same attribute the variable's type.

`sce:type` is a field's type grammar — a scalar keyword or `enum:<alias>`
naming an enum the document imports — and is read with the same reader,
so a misspelled type is refused as `validation/invalid-attribute` with
the types the document could have written. A variable's `<data id>`
names a field of generated code, so it is held to the code identifier
grammar of §2.14, as a forge document's is, with one narrowing more: it
does not begin with `_`. SCXML keeps every name of that shape for the
system variables of a session (`_event`, `_sessionid`, `_name`,
`_ioprocessors`, `_x`; W3C SCXML 5.10) and has a `<data>` declare none.
An expression of the document reads `_event` and `_x` by those names on
every backend, and the Interpreter's script engine binds them, and what
it keeps beside them, in the scope a variable is held in. The id is
refused where the document is read, with the same answer for `check`,
for every `--language` and for `sce-codegen lower`, as
`validation/malformed-code-identifier` whose `expected` is `variable
identifier` (docs/adr/0213). Two variables of one machine are held to
the rule of §2.14.2: `countMax` beside `count_max` is
`validation/folded-code-identifier`. A `<data sce:kind>` declares
a kind, not a variable, and keeps its own rules.

**Optional variables** (docs/adr/0055). `sce:type="optional<T>"` (in XML
`optional&lt;T&gt;`) declares a variable that is either absent or a value of `T`:
a scalar, a value of an enum the document imports (`optional<enum:Status>`) or a
record of an event schema it imports (`optional<record:Item>`). It declares its
initial value as every variable does, `null` for absent; an optional `string` or
`bytes` declares its `sce:capacity`, the bound of the value it holds when present.
What may stand inside is that closed set, so a nested optional, a list inside one
and an alias the document does not import are refused on the `sce:type` as
`validation/invalid-attribute`, naming the set; a list holds no optional element
(`list<optional<T>>` is `validation/attribute-rule-violated`). An event schema's
field may be optional too, over a scalar or an enum the schema imports
(`optional<int64>`, `optional<enum:Status>`; an optional `string` or `bytes` field
declares its `sce:max-size`, the bound of the value it holds when present): the
field's type is the value type restricted to a scalar or an optional scalar, so a
record of the schema holds the field as optional and the payload carries it as one.
An optional field declares no `sce:quantity` (`validation/attribute-rule-violated`),
and what may stand inside is refused as a variable's is, naming the set. An
algorithm's parameter, return and local may be optional over any element a
statechart's variable holds one of ("An algorithm's optional value", below); a CBOR
or content-line codec's entry is optional by it ("A codec's entries and the format
of its document", below); every other position — a transform's, condition's,
lookup's, interpolation's or validator's slot, a positional codec's field — refuses
`optional<…>` by name as `validation/attribute-rule-violated`. The model carries
the type (`{"optional":
"int64"}` in the forge AST, on a variable, a schema's field and an algorithm's slot
alike). Each of the six generated backends and the Interpreter's lowering lowers a
statechart that declares one over a scalar or an enum, or imports a schema that does;
an optional record is lowered by the Interpreter and by each of the six generated
backends ("An optional record", below). The unit of a schema with an optional text
or enum field and an algorithm whose record holds one are generated by every backend;
an algorithm slot of an element a backend does not spell ("An algorithm's optional
value", below) is refused by name as `generate/unsupported-feature` ("an optional
value has no <language> lowering yet"). A host-run `<invoke>`'s `sce:result` may name
such a schema (the host completes with the record's JSON, `null` for an absent
field; see "Typed interface — `sce:request` / `sce:result`", above), and its
`sce:request` may not: it is refused where it is checked.

**A codec's entries and the format of its document** (docs/adr/0055, section 8;
SCE_FORGE.md §4.6.1 and §4.6.4). An entry of a CBOR (`sce:encoding="cbor"`) or
content-line (`sce:encoding="content-line"`) codec is typed as an event schema's
field is, by a scalar or an optional scalar: a bare `sce:type` is an entry a
decode refuses a map or component without, and `optional<T>` an entry that may be
absent (a content-line parameter of a repeated property is absent from each line
that exists). The model carries the type (`sce_type`, a scalar or `{"optional":
…}`) and no flag beside it. A parameter of a bare type belongs to a property of a
bare type, except on a repeated property, and an optional property takes
optional parameters (`validation/attribute-rule-violated` on the parameter's
`sce:type` otherwise). `sce:required` is no part of the grammar a document is
read in, and a document written in format 2 that carries one is refused as
`validation/attribute-rule-violated`, whose rule names the bare type and
`optional<T>` as the two spellings of what it meant. The root of such a codec
declares the format it is written in, `sce:codec-format="2"`, the only one read
and generated: a bare entry was an optional one in format 1 (`sce:required="true"`
marked a required one) and is a required one in format 2, so no document can be
told from one in the other spelling by its entries. A document with no
`sce:codec-format`, or `="1"`, is refused, never read, as
`validation/codec-format-superseded`, placed on the root (at the declaration, when
one is written, which is then the record's `actual`), whose fix, `rewrite_codec_format`,
lists the type format 2 writes for every entry: `sce:required="true"` is the bare
type, and no `sce:required`, or `="false"`, is `optional<T>`. A document that
writes `optional<T>` without declaring format 2 is refused on that entry's type,
naming the declaration; any other value of the attribute is
`validation/invalid-attribute`, naming `2`. `sce-codegen codec-format <document>`
prints the whole document in format 2, every other byte as written, so the author
replaces the document with it; a document that `check` accepts after it
generates the bytes the document in format 1 did. The refusal of format 1 is part
of the grammar and has no end: no switch, no migration flag, and a document built
for the first time years after this was decided is refused and told its rewrite as
one built the day after. A positional codec declares no format, since none of its
fields is absent by a declaration of its own (`sce:present-if` leaves one out and
no format changes it); written there, the attribute is
`validation/sce-attribute-unread`.

**A CBOR codec's list of records** (docs/adr/0085, Landing order step 3a;
SCE_FORGE.md §4.6.1). An entry of a CBOR codec may also hold a bounded list of
records, `list<record:R>[N]` or `optional<…>` over one, read by the one type
grammar (docs/adr/0086, section 1) with every named bound at the number the build
gives it: `R` names an `<sce:import kind="event-schema">` of the codec (another
alias is `validation/invalid-attribute`, naming the records it imports), a list
with no bound and a lower count past the bound are refused as in every other
position, a list of anything but a record is `validation/attribute-rule-violated`
naming the kinds an entry holds, and `sce:length` or `sce:max-size` on the entry is
`validation/attribute-rule-violated`, its bound being in its type. The model
carries the type (`sce_type`, the value type `{"list": {"record": "R"}, "max": N}`).
A record such a list holds is a map of every field of its schema keyed by the field's
id (docs/adr/0086, section 9.2), and its fields are unsigned integers, `bool`s,
texts and byte strings: a record with a field of any other type, a record of no
field, and a record whose schema no import resolves are refused before any language
renders as `generate/unsupported-feature`, naming the entry and the field. A record
is the payload type of its schema's own unit, which the codec names and does not
declare again. A lower count is a refusal of the encode (a value of fewer records),
and so is a byte string of a record, which the schema's unit holds without its
bound on the languages whose own vector holds it (C++, Kotlin, Go, Python); each is
held to `sce:encode-may-fail` as every other refusal is, on every lane, since the
codec is one document. The Rust unit holds a record's byte string in the
`SceBytes<N>` of its bound, which the read builds and whose check never refuses,
and C11's unit in the buffer of its bound beside its length, which the read fills
and the write holds to the bound. The backends
`cbor_codec::lowers_record_list` names generate such a codec, one whose list type
carries no bound refusing on encode a list past its bound and a text or byte string
of a record past its bound as `CborOutOfRange`; every other backend refuses it by
name as `generate/unsupported-feature` ("holds a list of records (...), which has no
<language> lowering yet"), and a broadcast log over one is refused on those
backends by name.

**An algorithm's optional value** (docs/adr/0055, steps 8 and 9). An algorithm's
`<sce:param>`, `<sce:return>` and `<sce:var>` take `optional<T>` over a number, a
`bool`, a text, a byte string, a value of an enum or a record, and a record it reads
or returns may have a field of one. Python, Kotlin and Go spell every element in
their optional type; Rust and C++ spell every one but a byte string, a slot declaring
no bound for the buffer it would be held in; C11 spells a number, a `bool`, a value of
an enum and a record, and a text only as the field of a record, over the buffer of the
field's `sce:max-size`, so an algorithm's own text or byte-string slot is refused by
name there; the Interpreter spells all but a byte string. A backend refuses an element
it does not spell by name where it renders the slot, the local or the record's field.
A text field of such a record is written, in an algorithm, only
from a literal or a record's text field that the build bounds by the field's
`sce:max-size`, and from `null`; the present value of a record's optional text field,
`r.f.value` where a test proves `r.f` present, is a text the build bounds by that
field's `sce:max-size`, and is written to a record's text field as a text field is
(`<sce:if cond="p.name !== null">` around `<sce:assign target="out.name"
expr="p.name.value"/>`; `p.name ?? held.name` stays refused, as a choice of two texts
is): an optional text is held to the bound of its field as a
text is. A statechart's call crosses a record's optional text as it is and its optional
value of an enum by the declared name of its variant, in a slot of an imported algorithm
as in a record's field; an optional byte string in a slot of an imported algorithm is
refused by name where the import is read, as the byte string an algorithm holds is not the
one a statechart's variable holds on every backend. A
local declares its initial value, `null` for absent (an optional record local starts
absent, and a record is put into it by its name). The body reads one
as a statechart does ("Reading an optional value", below): a test, `??`, and
`.value` where the narrowing proves it present, the statements after an early
return and an `<sce:require>` among them; an optional value is assigned whole, so
`<sce:assign target="x.value">` is `expression/unsupported-construct`. A proven
read is a value of its element to the integer arithmetic contract (SCE_FORGE.md
§3.4.1). Each backend holds the value in the type a statechart's variable of the
same element is held in — `Option<T>`, `T?`, `std::optional<T>`,
`optional.Of[T]`, `Optional[T]`, `sce_optional_<elem>_t`, and `null` or the value
on the Interpreter — so a statechart hands one to the algorithm and takes one back
as it holds it: an optional variable, `null`, or a value of `T`, lifted, where the
parameter is optional, and an optional variable assigned what an optional return
answers; a record's optional field crosses the adapter as it is. An optional value
where a parameter of `T` is declared is `expression/type-mismatch`, naming `??`
and a test. Another algorithm's body calls one with optional slots through the
same signature, and hands an optional enum or an optional record only of the enum
document or the schema the slot is of.
`sce-build/tests/an_algorithm_holds_an_optional_value.rs`,
`sce-build/tests/an_algorithm_calls_another_with_an_optional_enum_or_record.rs`,
`sce-build/tests/a_statechart_crosses_an_optional_enum_slot_of_a_call.rs` and
`scenarios/static_state_algorithm_optional.json` hold this. `null` stands only where an optional value is declared:
`<data sce:type="int64" expr="null"/>` and an `<assign>` of `null` to an `int64` are
`expression/type-mismatch`, where until 2026-10-21 they were judged fit.
`sce-build/tests/an_optional_value_is_declared_by_its_type.rs` holds this.

**Reading an optional value** (docs/adr/0055, sections 2 and 3). Where an optional
value is expected, `null` is absent and a value of `T` is present, admitted by the
rule that admits it where `T` is. `x !== null` and `x === null` test it; `x ?? d`
is its value when present and `d` (of `T`, or optional itself) when absent, with
`d` evaluated only then; `x.value` reads its value, and only where the build has
proven `x` present; equality is total (two absent values are equal, an absent one
equals no present one). An optional value where a value that is never absent is
expected, as an operand of ordering, arithmetic, a text join or a truth test, in
`len`, and as an argument of a parameter that is not optional is
`expression/type-mismatch`, naming `??` and a test; `null` beside an operand of
`===` that is never absent, and `??` on one, are too. A conditional whose branches
are of `T` and of `optional<T>` (or `null`) is of `optional<T>`. An optional value
of an enum is compared with `null` and with a value of the same enum, and its
`.value` is a value of the enum. A `<param>` of a `<send>`, a `<donedata>` and a
Mesh request carries an optional value (as JSON, `null` when absent); a carrier
that is text alone — a BasicHTTP send, a host-run `<invoke>`'s `params` — refuses
one as `scxml/static-datamodel-rule`, naming `??` (a typed `sce:request` is those
`params` read back as a record, and refuses a schema with a field that may be
absent as `validation/typed-invoke-schema`, naming `??` too), and a send of one to a field
that is not optional is refused by the rule that holds a send to its reader. A
child's optional variable takes a `<param>` of an optional value ("A child's optional
variable", under Child sessions), and a host action takes an argument that may be absent
as the parameter of its backend's own optional type ("Host actions", below).
**Proven present** is the narrowing of the ADR's section 3. A
subject is a variable, a field of a record variable, of the payload or of a
loop's record item, an algorithm's parameter or local or a field of one — never
an element read by its index or a call's value. A test proves it: within an
expression, the right operand of `a && b` where `a` is true, of `a || b` where `a`
is false, and the branches of `c ? t : e`; in executable content, an `<if>`'s
block where its `cond` is true, each `<elseif>`'s where the earlier ones are false
and its own is true, and the `<else>` where all are false; in an algorithm the
same for `<sce:if>`, `<sce:while>`'s body where its `cond` is true, the statements
after `<sce:require>`, and those after an `<sce:if>` with no `<sce:else>` whose
block returns on every path where its `cond` is false. A transition's `cond`
proves a field of its payload in its content and proves no variable there. A
fact ends at an assignment to the subject, to a path below it or above it
(whatever value it writes, a whole record or list an algorithm returns among
them), at a `<send idlocation>` naming it, and at a `<script>`, which ends them
all; a loop keeps a fact proven before it only if nothing in its body ends it.
Anywhere else a `.value` is `expression/optional-read-unproven`, placed at the
read and naming the optional value and the two repairs, a test around the read or
`??`; the record carries no `fix`, since the repair is the author's choice. An
algorithm's body is judged by the same analysis before any backend renders it.
`sce-build/tests/an_optional_value_is_tested_read_and_compared.rs` and
`sce-build/tests/a_value_is_proven_present_only_where_tested.rs` hold this.

**A union read by its tag** (docs/adr/0092, section 6.1). A value of `union:U` (a
payload field at any depth, an element of a list of unions, a `<foreach>` item, the
present value of an optional union) is read by its tag, `s.<tag>`, a value of the
tag's enum wherever it is, compared with `===` and `!==` to a variant of that enum
as the statechart imports it. A field of a case, `s.<field>`, is read where the
tests that hold there leave the subject `s` in cases that each declare the field
with one type: `s.<tag> === E.v` (or `E.v === s.<tag>`) leaves `v` where it is true
and every other case where it is false, `!==` the other way round, under the
constructs and with the invalidations of an optional value above; where `a || b`
is true, the cases either side leaves. Anywhere else the read is
`expression/union-read-unproven`, placed at the read and naming the cases that
declare the field and the test that proves one; a field no case declares is
`expression/unknown-member`, naming the tag and every case's field. An element
read at an index is no subject, so only its tag is read there: a `<foreach>`
item is one. The rule is judged where the document is read, whichever backend
lowers it; a backend whose row of "Which backend lowers a composed value" holds no
union refuses the statechart by name (`generate/unsupported-feature`). `sce-build/tests/a_union_field_is_read_only_where_its_case_is_proven.rs`
holds this.

**A union variable** (docs/adr/0092, section 6.1 item 5 and its amendment of
2026-11-07). A sum type has no default value, so `sce:type="union:Shape"` is built where
it is declared: one `<sce:set>` names the tag with a variant literal of the tag's enum
as the statechart imports it (`<sce:set name="kind" expr="Kind.circle"/>`), and one
names each field of that case's record, exactly once, as a record variable's do; an
empty case takes its tag alone, and the variable takes no `expr`. One with no
`<sce:set>`, one with an `expr`, a tag given twice or not at all, a tag that is no
variant literal, and a field after an empty case are `scxml/static-datamodel-rule`; a
field of the case missing, unknown or repeated is `validation/attribute-rule-violated`,
as for a record variable. A variable with no case to start at is
`optional<union:Shape>`, which starts at `null` and only there. A field of a case is
written where the tests leave the variable in cases that each declare it, as it is read
(`<assign location="shape.radius">` under `shape.kind === Kind.circle`), and is
`expression/union-read-unproven` elsewhere; the tag is never written alone
(`scxml/static-datamodel-rule`), since it would leave the old case's fields under the
new tag. The case changes by a whole assignment from another value of the same union
by its name (a variable, a payload field, a `<foreach>` item, the present value of an
optional one), or `null` into an optional one; any other value is
`scxml/static-datamodel-rule`. A `<sce:lift schema="Shape">` whose schema names the
union puts a text into a variable of it whole (`union:Shape` or
`optional<union:Shape>`; any other location is `validation/lift-location`), read as a
delivery's field of the union is read, its tag first, from the text's root; and an
`sce:answer` may name the union, whose answer schema is named by its tag enum's
revision, which the statechart must import the enum to know. A whole union is no
operand (`===` of two unions is `expression/unsupported-construct`, as of two records)
and stands in no place of a value type (an `<assign>` to a number, a `cond`), which is
`expression/unsupported-construct` too; a `<log>` of one is
`scxml/static-log-unloggable-value`; a `<param>`, a `namelist` name, a `<content expr>`
or a `<donedata>` that carries one is `scxml/static-datamodel-rule`, since a union
crosses only as a field of an event schema's union, which no backend lowers yet; a
parent's `<param>` seeds no child's union variable (`scxml/static-datamodel-rule`); and
a host action takes no union argument (`validation/native-action-argument`). The Rust machine holds
either in its own sum (or `Option` of it), lent to a host by reference. The Kotlin
machine holds either in its own sealed interface (or `T?` of it), immutable as its
records are: a field of a case is written by assigning the variable the next value
whole, the case's record copied with the field replaced, or, for a field several
cases share, the interface's `provenField<Field>With`. The Go machine holds either in
its own value struct (or `optional.Of` of it), an unexported tag and one unexported
member per case that holds a record, built only by the constructor of its case
(docs/adr/0092, section 7 item 4): its tag is read by `Kind()`, a case's record by
`Proven<Case>()`, and a field of a case is written in place through the pointer the
unexported `proven<Case>Place()` beside it answers. The C++ machine holds either in
its own struct (or `std::optional` of it) of one `std::variant`, an alternative struct
per case holding its record as `value` (docs/adr/0092, section 7 item 2): its tag is
read by `kind()`, from the alternative's index, a case's record by `proven<Case>()`,
and a field of a case is written in place through the reference `proven<Case>Place()`
beside it answers. The Python machine holds either in its own class (or `Optional` of
it) and one frozen dataclass per case derived from it, holding the case's record as
`value` and its tag as a `kind` its class holds (docs/adr/0092, section 7, the Python
row): its tag is read by `kind`, a case's record by `proven_<case>()`, and, immutable as
its records are, a field of a case is written by assigning the variable the next value
whole, the case's record replaced with the field, or, for a field several cases share,
by the class's `proven_field_<field>_with`. The Interpreter's lowering holds either as
the wire's own object (or `null`), its tag's key holding the declared name of the case's
variant beside the fields of the case's record (docs/adr/0092, section 7, the Interpreter
row): a member is read by its own name, a value is copied and sent as it is, and a field
of a case is written by an `<assign>` of the whole variable, written again with the field
changed by the library's `set`, as a record's field is. The C11 machine holds either in
its own struct (or the runtime's optional struct over it) of its tag and a C `union` `as`
of one member per case that holds a record (docs/adr/0092, section 7, the C11 row), built
only by the constructor of its case, which zeroes the rest of the value: its tag is read
as `.tag`, a case's record as `.as.<case>`, a field several cases share by a test of the
tag over them, and a field is written in place, a shared one through the place the
union's own function answers. A saved state holds the value as
one object, its tag beside its case's fields, read back by its tag first, and the
saved shape names the union's document and each case's record. A backend whose row
of "Which backend lowers a composed value" holds no union refuses the variable by
its own name (`generate/unsupported-feature`).
`sce-build/tests/a_union_variable_is_built_where_it_is_declared_or_starts_absent.rs`
holds this.

**An optional record** (docs/adr/0055, step 9). `sce:type="optional<record:Item>"`
declares a variable that is absent or holds a record of the event schema the
document imports as `Item`. It starts at `null`, and only there (`expr="null"`: a
record is built whole from `<sce:set>` children, which a variable that may hold none
has no use for, so any other `expr` is `scxml/static-datamodel-rule`). A whole record
is put into it by the rule a record variable takes one by: `<assign location="pick"
expr="…"/>` with a record variable, a `<foreach>`'s record item, `_event.data` when
the event's schema is the record's, the element of a list of its schema at an index
(`items[1]`), what an imported algorithm returns as a record or as an optional
record, another optional record of the same schema, or a field of a record that
holds a record or an optional record of its schema, copied whole as a list a place
holds is (`_event.data.payload` of a completion that names a record by
`sce:payload` among them, an optional record of the named schema): every place on
the way to the field is a record, and the record is the same document whatever
alias the field's own document names it by. A record of another schema, and any
other value, is refused naming what is taken, and `null` makes it absent. A
field of the record is read as `pick.value.<field>`, typed by the schema, only where
a test proves `pick` present (`pick !== null` around the read, under the constructs
above): elsewhere it is `expression/optional-read-unproven`, and a field the schema
does not declare is `expression/unknown-member`. A field is written as `<assign
location="pick.value.<field>" expr="…"/>` (in an algorithm `<sce:assign
target="pick.value.<field>"/>`), where a test proves `pick` present and nowhere else
(`expression/unsupported-construct`, "where no test proves `pick` present"); a write
of a field changes the record and not whether it is present, so a second field may be
written after the first, while an assignment to `pick` itself ends the proof. The
record is read through its fields: `pick.value` taken whole, `pick ?? d`, `pick === other`
of two optional records and an ordering are refused by name, since a record is no
operand; `pick === null` and `pick !== null` are its comparisons, and a `<log>`, a
`<param>` and a `<donedata>` carry no optional record. An algorithm's parameter,
return and local may be one, a call hands it by the name of the variable that holds it
(an optional record variable, a record lifted, or `null`) and takes one back into an
optional record variable. The Interpreter's lowering spells all of this (a record is a
plain object, absent is `null`, a field written is the object written again with the
field changed); each generated backend spells it in its own optional type over the
record's own type: Python as `Optional[T]` over the dataclass, Kotlin as `T?` over the
data class (a field written as the data class replaced by itself with that field
changed), Rust as `Option<T>` (a field read through a borrow and written in place),
C++ as `std::optional<T>`, Go as `optional.Of[T]` (a field written into a copy that is
put back) and C11 as the struct `sce_optional_record_<type>_t` of `sce/forge/optional.h`;
an algorithm's slot, local and return are held in the same type. A call hands an
optional record variable, a record variable (lifted) or `null` to an algorithm's
optional record slot, each by an adapter named by the call's state code (`o`, `v`
and `n`).
A saved state holds one as `null` or as the record, and a variable widened from
`record:Item` to `optional<record:Item>` keeps its saved shape.
`sce-build/tests/an_optional_record_is_held_read_and_written_where_proven.rs` and
`scenarios/static_optional_record.json` hold this.

**Record variables.** `sce:type="record:<alias>"` holds a variable in the
event-schema the document imports as `<alias>` — the record an algorithm's
local is held in (SCE_FORGE.md §4.12), by the same rules. It is built whole
from one `<sce:set name expr>` child per field of the schema, each given
exactly once and none the schema does not declare, and it takes no `expr`:

```xml
<sce:import kind="event-schema" src="schema_day.scxml" as="Day"/>
<datamodel>
  <data id="shown" sce:type="record:Day">
    <sce:set name="year" expr="2026"/>
    <sce:set name="month" expr="9"/>
    <sce:set name="dayOfMonth" expr="24"/>
  </data>
</datamodel>
```

A field is read as `shown.<field>`, typed as the schema types it; the
variable is closed over its fields, so any other member is
`expression/unknown-member`. It is updated a field at a time,
`<assign location="shown.<field>">`, or taken whole from another record of the
same schema by its name, `<assign location="shown" expr="chosen"/>` — a record
variable, or the record item of a `<foreach>` over a list of it — or from the
element a list of that schema holds at an index, `<assign location="shown"
expr="days[0]"/>`, or from a field of a record that holds a record of that
schema, `<assign location="shown" expr="_event.data.day"/>`, copied whole; a
field that holds an optional record may be absent, so it is taken only into an
optional record ("An optional record", above), and a record variable that would
take it is refused saying so. Nothing in an expression makes a record, so any
other value assigned to the whole record is `scxml/static-datamodel-rule` on the `expr`,
which says which names it takes.
A record whose schema holds a composition (a list, a record, a union, or an
optional value of one) is a record variable all the same, updated a field at a
time by the same `<assign>`: a field of one entry by the rule of its own type,
held to the bound its schema declares, and a field that holds a composition taken
whole from a place that holds one, `<assign location="last.tags"
expr="_event.data.tags"/>`, copied into the field's own type by the rule a list
variable takes a list by (docs/adr/0086, sections 5.1 and 6.1). A place whose
value may not fit the field is refused naming the first place where it may not,
and a value no place holds is `scxml/static-datamodel-rule` on the `expr`. It is
how such a record is filled from a payload whose schema holds a list, which is
not taken whole. Each field is written into the record the machine holds under
the variable's name. `static_record_list_fields` holds every backend to it, and
`a_record_whose_schema_holds_a_list_is_written_a_field_at_a_time.rs` the text the
generator writes for each field and the judge's refusals.
A missing field is refused on the
`sce:type` that names the record, an unknown or repeated one on its `name`,
both as `validation/attribute-rule-violated`. `<sce:set>` is its own element
because `<sce:field>` is the codec's byte-layout field.

**A payload taken whole.** The payload of the event a transition is on is a record
of its schema, and `_event.data` names it: `<assign location="shown"
expr="_event.data"/>` replaces the record in one assignment, and `<sce:append
target="seen" expr="_event.data"/>` adds it whole to a list of the same schema, with no
`<assign>` per field to keep in step with the schema. It is accepted when the
schema of the event declares the fields the record's does, each of the type it
does, in any order; one that declares other fields, or the same fields of other
types, is `scxml/static-datamodel-rule` on the `expr`, as is a transition on an
event that has no schema. A payload that does not fit its schema — a name its
enum does not declare, an integer past its width — is refused before the
transition runs, so the record is not replaced and the list not appended to, the
fields that did fit included. Every generated backend and the Interpreter replay
`scenarios/static_whole_payload.json`; Python's lift reads an integer at the width
the schema declares, as the others do, since its `int` has none to refuse a value
by. The fixture is not named `static_record_payload`: C11 names a machine's
payload struct `<machine>_<event>`, and `static_record` has an event `payload`, so
a machine of that name put both in one header.

**A text read as a record: `<sce:lift>`** (docs/adr/0087, section 2). `<sce:lift
text="said" schema="Answer" location="answer" refusal="why"/>` reads the text `said`
holds as a record of the schema imported as `Answer`, through the reader a delivery of
that schema is read by, a field a later revision added taking its default. When the
text is one, it replaces `answer` whole and `why` becomes absent; when it is not, `why`
holds a record of `sce:std/lift/refusal.scxml` (its `code`, a value of
`sce:std/lift/refusal_code.scxml`; its `path`, the strict RFC 6901 pointer to the first
place refused; its `bound`, the bound that place broke, for `tooLong`, `tooMany`,
`tooFew` and `tooDeep`) and `answer` is left as it was. The statement raises nothing, so the block it
stands in goes on, and after it `why` says which of the two happened. What each name
must be is judged where the document is read:

- `schema` is an event schema the document imports (`validation/invalid-attribute`,
  with the aliases it imports), or a union it imports (docs/adr/0092); a schema whose
  record holds a list or a record at any depth is read as any other is, by the reader
  of a delivery of its type (docs/adr/0087, Landing order item 8), into a variable of
  `optional<record:R>`, which starts absent, or of `record:R`, built where it is
  declared by definite assignment (docs/adr/0087, "Decided while landing item 8",
  decision 10): each field of one entry given by one `<sce:set>`, an optional
  composed field starting absent and a list of no lower count empty. A field with no
  value before something writes one (a union, a record, a list of a lower count above
  0) refuses the `record:R` variable by name, naming `optional<record:R>` as the
  repair, and so does a `<sce:set>` of a composed field
  (`scxml/static-datamodel-rule`). A backend whose row of "Which backend lowers a
  composed value" does not hold `records` refuses either variable by its own name
  (`generate/unsupported-feature`), and with it the lift;
- `location` is a variable of `record:R` or `optional<record:R>`, `R` the document
  `schema` names, and `refusal` another variable, of `optional<record:L>`, `L` the
  document `sce:std/lift/refusal.scxml` by whatever alias it is imported
  (`validation/lift-location`);
- `text` is the name of a `string[N]` value, a variable, a field of a record variable or
  a field of the transition's payload, present where it is read: an optional one is
  tested first (`validation/lift-text`);
- the longest pointer to a place the schema declares fits the refusal's `path`
  (`string[lift_path=256]`; `validation/lift-path-bound` names the pointer and its
  length).

Under any other data model the element is `scxml/static-datamodel-rule`.

The reader refuses before it reads a field, in this order: a text that is empty or
only whitespace (`notJson`); a container opened deeper than the deepest a value of `R`
holds (`tooDeep`, its bound that depth: 1 for a record of entries, one more for each
list and record a value of `R` holds inside another, 3 for a record of a list of
records),
decided over the text's brackets alone before the text is read as JSON, so neither the
work nor the stack of a lift grows with what a text nests; then a text that is not one
JSON object, as a delivery is refused. A `tooDeep` refusal names the container it
refused, by the index of each element and the name of each member it stands in, held
to the bound of the refusal's `path` by whole tokens: the pointer stops before the first
place it cannot write (a member with no name before its colon, a name that is no text,
or a token past the bound), so it names an enclosing place rather than a cut one. The
Interpreter's data model holds an integer only up to 2^53 - 1, so there a 64-bit field
past that is refused as `outOfRange`, and the lift still raises nothing. Every reader holds the text to RFC
8259 alone (tests/json_text/payload_refusal.json): whitespace of the four kinds between
tokens, a number in its grammar (no leading zero, no `+`, a digit on each side of `.`
and after an exponent), no raw control character in a text, no half of a UTF-16 pair
in a `\u` escape, no repeated name, and `-0` no whole number. Rust, Go, Kotlin, Python,
C++, Swift, C11 and the Interpreter lower it, and each replays
`scenarios/static_lift.json`. A lift into a record that holds a list of records is
replayed by `scenarios/static_lift_list.json` on each engine whose row holds
`records`, which is every generated backend's, the Interpreter refusing its variable
by name until its own landing.

**A text read by a grammar: `<sce:lift codec>`** (docs/adr/0163, D12). `<sce:lift
text="_event.data.text" codec="VersionText" location="version" refusal="why"/>` reads
the text by the grammar of the text codec the document imports as `VersionText` (a
codec of `sce:encoding="grammar"`), in place of the JSON of a schema; a lift names one
of `schema` and `codec`, never both (`validation/attribute-rule-violated`). What the
statement writes is as above, and each name is judged where the document is read,
with these differences:

- `codec` names a text codec the document imports (`validation/invalid-attribute`,
  with the aliases of the text codecs it imports);
- `location` is a variable of the type the codec's `sce:type` names, or of an optional
  of it, the type named in the codec's document and the variable's in this one
  (`validation/lift-location`, naming the type the codec reads);
- the scanners of the codec hold Reps's tables of a bit for each byte of the text and
  each state of a tabulated point, so check 4 of docs/adr/0163, D2 is judged at the
  bound of the text the lift reads: past `grammar_scan_table_bits` the lift is
  `grammar/scan-table-too-large`, on `text`, naming the text, its bound and the bits;
- the longest pointer to a place of the codec's type fits the refusal's `path`
  (`validation/lift-path-bound`, on `codec`).

The reader refuses at the first place it cannot read, by docs/adr/0163, D6: a stretch
of the text the grammar does not read there, or a text that ends where more is read,
is `unexpected`; a number past its type's range `outOfRange`; a text or a list past
its bound `tooLong` or `tooMany`, with the bound; a list short of its lower count
`tooFew`; a text holding U+0000 `nulInText`. `path` is the pointer to the place
being read when the read stopped (the record between two of its fields, the list
at its separator, the field or element at a token), and `offset`, the refusal
record's second revision, the byte offset in the text of the place refused; a lift by
schema and a print leave `offset` absent. The value is read into a scratch of its
type and replaces `location` whole only when the read succeeds. Rust alone holds the
reader (`sce_forge_runtime::grammar::text`, its `grammar-text` feature, Rust 1.87);
every other lane and the Interpreter refuse the machine by name on the statement
(`codegen/text-codec-not-served`). `scenarios/static_lift_version.json` replays it on
Rust. The statement reads by `read`, the entry point the codec's Rust unit prints with
the one binder of its type (docs/adr/0208), which a function of the host calls for the
same text with a workspace of its own: `<codec>::read(text, &mut workspace)`, the
workspace a `<codec>::Workspace::<{ <codec>::workspace_bytes(N) }>` for a text of up to
`N` bytes, the value a `<codec>::Value` in the types the units of the codec's imports
declare. It takes no heap, and a text longer than the workspace serves is `tooLong`.

**A text rendered from a template: `<sce:render>`** (docs/adr/0087, section 3.1,
item 6). `<sce:render template="AskDate" location="prompt">` with one `<sce:set
name="today" expr="todayText"/>` per hole renders the text template the document
imports as `AskDate` (`<sce:import kind="text-template">`, §2.1) and replaces the
string variable `prompt` whole with the text. Each value is read where the statement
stands; one that fails (a checked operation that overflows) writes nothing, raises
`error.execution` and ends the block, as an `<assign>` does. What each name must be is
judged where the document is read:

- `template` names a text template the document imports (`validation/invalid-attribute`,
  with the aliases it imports);
- `location` names a `string[N]` variable (`validation/invalid-attribute`, with the string
  variables), and `N` is at least the template's `MAX_LEN`, so a rendering is never cut
  (`validation/render-bound` names both numbers);
- each hole is given by one `<sce:set>` and no `<sce:set>` names anything else, and each
  value fits its hole (docs/adr/0086, section 5.1): a text of a bound at most the hole's
  (a variable, a field or a literal, whose bound is declared), an integer of the hole's
  own type or a literal it holds, a value of an enum the document imports from the
  document the hole's enum is (`validation/render-holes`).

Under any other data model the element is `scxml/static-datamodel-rule`. Rust, Go,
Kotlin, Python, C++, Swift and C11 call the template's unit (`render`, generated from
the template document beside the machine) with the values in the template's order, an
enum value as its declared name, and hold the text to the variable's bound as a string
assignment does; C11 renders into a buffer of `MAX_LEN + 1` bytes that lives as long as
the statement's block and copies it into the variable, so a hole may read the variable it
replaces. The Interpreter's lowering replaces the element with an `<assign>` of
`$SceStatic.render`, handed the template's parts. Rust (`sce_log_info`), C++
(`SCE_LOG_INFO`) and C11 (standard error, as `<log>` writes) log each rendering by the
template and the variable it wrote, never the text, and so do Go and Swift, through
their machine runtime's helper (`sce.LogRender`, `SceRuntime.logRender`); Kotlin and
Python have no log facility in their runtime, so they log nothing.

**The answer schema of a model's generation: `sce:answer`** (docs/adr/0087, section
4.1; docs/SCE_HOST_FEATURES.md, "Generated text"). `<invoke
type="sce-host-model-generate" sce:answer="Answer">` names the imported event schema
the host's model is asked to answer in, the one a `<sce:lift schema="Answer">` of the
completion's `text` holds the answer to. The build writes the request's
`answer_schema` from it, the schema's id `urn:sce:schema:<document name>:<revision>`
(empty without `sce:answer`), and the document does not: a `<param
name="answer_schema">` is `validation/typed-invoke-request`. Each machine declares
the table of the answer schemas its invokes name, each schema's id with its JSON
Schema and its GBNF grammar, the one place a GBNF grammar is written into a machine.
`validation/model-answer-schema` refuses the attribute on an invoke of another type,
an empty one, one naming no event schema the document imports, one naming a schema
whose payload has no grammar (an open enum among them) or whose id is past the 128
bytes of `answer_schema`, and two answer schemas of one machine under one id. Rust,
Go, Kotlin, Python, C++, Swift and C11 declare the table; the Interpreter's lowering
declares none and refuses the invoke by name (`generate/unsupported-feature`, "a
model's generation"), since the lowered document would carry neither the table nor
the `answer_schema` the build writes (docs/adr/0087, section 7.1).

**The entry of an audit append: `sce:entry`, and the marks of a schema:
`sce:sensitivity`** (docs/adr/0109, D14; docs/SCE_HOST_FEATURES.md, "Audit log").
`<invoke type="sce-host-audit-append" sce:entry="SignIn">` names the imported event
schema whose record the append writes; the `<param name="entry">` is a variable or a
field of that very record type, which crosses to the host as the record's JSON payload,
the form an event's payload is written in, and nothing else is admitted there. A field of
an event schema may carry `sce:sensitivity="secret"` (any type: never written to the log,
a marker in its place) or `sce:sensitivity="personal"` (a text or an optional text:
written as its keyed digest under the log's pseudonymisation key); the parse refuses any
other value (`validation/invalid-attribute`) and `personal` on a field of another type
(`validation/attribute-rule-violated`). The build writes the request's `sensitivity` from
the schema's marks, each a field's pointer and its mark (`/password=secret;/email=personal`),
and the document does not: a `<param name="sensitivity">` is
`validation/typed-invoke-request`. `validation/audit-entry-schema` refuses an
`sce-host-audit-append` that names no `sce:entry`, the attribute on an invoke of another
type, an empty one, one naming no event schema the document imports or a union, a schema
that holds a record or a union in a field (whose own marks the build does not carry yet),
one whose JSON may be longer than the request's `entry` holds (`audit_entry`, which
`--limit` moves) and one whose marks are longer than `sensitivity` holds. Rust and C++
serve the operation (docs/adr/0109, D0); every other lane refuses it as
`codegen/standard-host-type-not-served`. The marks hold in a `<log>` as well, on
every lane: a `<log>` of a marked value writes `sce-secret` or `sce-personal` in its
place, and a statechart of another data model that imports a marked schema is
refused (docs/adr/0109, Open question 9; "What a `<log>` shows" above).

- Amended by: ADR 0114 (D1 and D5, step 3 of its order of work):
  `<send type="sce:journal">`, `sce:valid-time`, `sce-host-journal-read` and
  `sce:from="journal"`, each with its refusals and its row in the appendix.

**A fact said into the event journal: `<send type="sce:journal">`** (docs/adr/0114,
D1 and D5). A document of a keyed pool that keeps a journal (§2.8, `journal: true`)
says a fact with `<send type="sce:journal" event="E">`, the event of an event schema
it imports, each field of the schema's record given by a `<param>` of the field's
name, typed and lowered as a send of a declared schema's event to another machine is.
The one send makes the entry, the record's deterministic CBOR (docs/adr/0101,
section 2) with the schema's event name as its id, its revision, and the valid time
the schema marks, and puts the event with the entry's data on the session's internal
queue as `<raise>` does, so the transitions that apply the fact run in the same
macrostep; `_event.origin` is empty there. The engine keeps the entries in the order
made (`EngineState::record_journal_entry`) until the host core's write of the
checkpoint that holds the state that made them takes them
(`EngineState::take_journal`) and appends them, so an entry exists exactly when that
state does; nothing of them is saved. A record that has no encoding (a list below its
lower count, a value past a bound) is `error.execution` at the send, and nothing is
said or taken. Refused on the send as `scxml/static-datamodel-rule`: the send under
any data model but `sce-static`, one that names its event by `eventexpr`, one that
writes a `target`, `targetexpr`, `typeexpr`, `delay`, `delayexpr`, `id`,
`idlocation`, `namelist` or `<content>` (an entry's stream is the session, it is made
by the macrostep that says it, and it is never cancelled), an event of no schema the
document imports, a record with no deterministic CBOR, a field the schema does not
make optional that no `<param>` gives, and a field two give. A field of an event
schema may carry `sce:valid-time="from"`, the one value (`validation/invalid-attribute`
for another): the `int64` field of the schema's first revision, one per schema, that
says when the fact holds from in the world, in milliseconds since the Unix epoch; the
mark on a field of another type, on one a later revision added, or on a second field
is `validation/attribute-rule-violated`, and an entry of a schema that marks none holds
from its recorded moment. Rust keeps the journal (docs/adr/0114, Scope); every other
lane, the Interpreter's lowering among them, and a `--no-std` Rust build refuse the
machine by name (`generate/unsupported-feature`), as does a Rust build of a document
read without its imports, whose record the build cannot describe. A generated machine
that says a fact uses the runtime's `record-cbor` feature. Only the session of a keyed
pool says facts: a document that starts locally a child (`<invoke type="scxml">`, or a
candidate of a hybrid one) that says one, itself or through a child of its own, keeps
the entries in the child's engine, which no host core's write takes, and is refused on
the `<invoke>`, on every lane, naming the child and its fact
(`generate/journal-facts-in-child`).

**A page of the event journal: `<invoke type="sce-host-journal-read">`**
(docs/adr/0114, D5; docs/SCE_HOST_FEATURES.md, section 16). A document reads the
facts of a stream a page at a time with the standard operation
`sce-host-journal-read`, naming the stream by `sce:journal="m"` (the journal of the
machine `m`: its own, or one its machine follows) or `sce:stream="s"` (an observed
stream it follows), and by `sce:entries="U"` the imported union (docs/adr/0092)
whose every case holds the record of one event schema, the facts it reads being
values of it. The request is `sce:std/host/journal_read_request.scxml`: the
document gives `key` (the session of a machine's stream, empty for an observed
one), `as_of_position` (0 reads as of the horizon when the read is made, and the
answer names the position it read as of), `valid_ms`, `after_valid_ms` and
`after_position` (the cursor; 0 reads from the first entry) and `limit`; the build
writes `stream` and `observed`, and a `<param>` of either is
`validation/typed-invoke-request`. The build derives the completion's record from
`sce:std/host/journal_read_result.scxml`: `horizon`, `as_of_position`, and
`entries`, a list of at most `journal_page` (64, which `--limit` moves) entries,
each its `position`, `recorded_ms`, `holds_ms` (when the fact holds from),
`origin` (the id another system gave it, empty for a session's, at most
`journal_origin` (256) bytes, which `--limit` moves; docs/adr/0114, D6) and
`fact`, a value of `U`; as for any payload that holds a union, the statechart imports the
enum of `U`'s tag and the schema of each record its cases hold, so the machine
holds a type for each. The host answers the page
as its deterministic CBOR, within
`journal_page_bytes` (65536), and the Rust machine opens it where the completion is
lifted (`sce_rust_runtime::journal::open_page`); a page that holds a fact no case
holds, or bytes that are no value of a case's record, makes the completion the
failure `not_a_record`. Refused on the attribute as `validation/journal-read-schema`:
`sce:journal`, `sce:stream` or `sce:entries` on an `<invoke>` of another type,
a read that names no stream, two, or one by no name (a letter, then letters,
digits, `_` or `-`), no union or one the document does not import, a union with
an empty case, two cases of one record, or a case whose record has no
deterministic CBOR, and a derived record whose alias the document imports another
record under. Where the machine is generated with its deployment, a document reads
only its own journal and those it follows (docs/adr/0114, Open question 1): a read
of a machine that is neither the machine, keeping a journal, nor one it follows,
of an observed stream it does not follow, and with a union that holds no case of a
schema the stream's facts are of is refused on the read's `sce:journal` or
`sce:stream` (`mesh/codegen-journal-read-refused`). Rust serves the read; every
other lane refuses the machine by name (`codegen/standard-host-type-not-served`).

**A record signed and sealed by name: `sce:payload`** (docs/adr/0109, D9;
docs/adr/0107, Open question 1; docs/SCE_HOST_FEATURES.md, "Signing and sealing").
`<invoke type="sce-host-cose-sign1" sce:payload="Note">` names the imported event
schema whose record the operation carries, on `sce-host-cose-sign1`,
`sce-host-cose-verify1`, `sce-host-cose-encrypt0` and `sce-host-cose-decrypt0`. On a
signing and a seal the `<param name="payload">` (`plaintext`) is a variable or a field
of that very record type, as an audit entry is, and nothing else is admitted there; the
machine writes it where the invocation starts as its deterministic CBOR (docs/adr/0101,
section 2), whose bytes are the request's byte string, and a record that has no
encoding (a list below its lower count) is `error.execution` with nothing started. On
a verification and an opening the build derives the completion's record from the
library's result, its byte string replaced by an `optional<record:...>` of the named
schema, and binds `done.invoke.<id>` to it: the machine reads `_event.data.payload`
(`plaintext`) as the record, present when the object verified (opened), and never its
bytes; bytes that are no value of the record make the completion the failure
`not_a_record`, every other field at its zero. `validation/payload-record-schema`
refuses the attribute on an invoke of another type, an empty one, one naming no event
schema the document imports (an enum or a union among them), a record whose type has no
CBOR form, one that holds a float or an open enum at any depth (whose values that are not
finite, or numbers no variant names, the codec a peer prints writes and no payload spells,
so the two writers of the record could not agree), one whose largest CBOR is past the
bound of the byte string it crosses in
(`cose_payload`, `cose_plaintext`, which `--limit` moves), and a completion record whose
derived alias (`<result alias>Of<invoke>`) the document imports another record under.
Rust and C++ read the record (docs/adr/0109, D0); every other lane, the Interpreter
included, refuses the machine by name, as `codegen/standard-host-type-not-served` while
it serves no COSE operation and as `generate/unsupported-feature` naming `sce:payload`
once it serves them without the record codec.

**The bounds of the signing and sealing records** (docs/adr/0109, D17;
docs/SCE_HOST_FEATURES.md, "Signing and sealing"). The library's records name the bound
of what a host signs (`cose_payload`, 4096), of the object signed (`cose_signed`, 4352),
of what it seals (`cose_plaintext`, 4352) and of the object sealed (`cose_sealed`, 4480),
as `mac_message` and `random_bytes` bound a keyed digest's message and a draw, and
`--limit` moves each as it moves every named bound. The table of standard types holds
two relations between them: an object takes up to 256 bytes more than the payload it
signs and up to 128 more than the plaintext it seals, so a build whose records hold a
`cose_signed` below `cose_payload` and 256, or a `cose_sealed` below `cose_plaintext`
and 128, is refused on each `<invoke>` of an operation that reads both
(`codegen/standard-host-bound-relation`, naming the two bounds, their numbers and the
least number the object's bound takes). The relation is judged on the records' bounds
as the build resolved them, so a build that moves both together, or only the object's
up, is taken. A generated machine declares each of these bounds it names as a constant
(`<Machine>Limits`, "A bound is read by its name" below), which is what a host is given
to judge a request by.

**Enum variables.** `sce:type="enum:<alias>"` holds a variable in a variant of
the enum the document imports as `<alias>` (`<sce:import kind="enum">`). It
starts at one of the variants, written as the expression `<alias>.<variant>`
(a `<data>` with no `expr` is refused like any other):

```xml
<sce:import kind="enum" src="enum_view_mode.scxml" as="ViewMode"/>
<datamodel>
  <data id="layout" sce:type="enum:ViewMode" expr="ViewMode.month" sce:direction="out"/>
</datamodel>
```

An enum value is one of five things: `<alias>.<variant>`, a variable
declared `enum:<alias>`, a conditional whose two branches are values of one
enum, the call of an imported algorithm that returns a value of one (State an
algorithm takes and gives back, below), or `<alias>.fromNumber(number)`. What it
may be used for is deliberately small: stored (`<assign>`) in a variable of its own
enum, logged, compared with `===` or `!==` to a value of that same enum, handed to
an imported algorithm whose parameter takes that same enum, and read as the number
its variant declares by `<alias>.toNumber(value)`. Anything else is
`expression/unsupported-construct` on the expression: ordering, arithmetic, an
argument of any other call or of a parameter that is not of its enum, a
comparison with a number or with another enum, a value of one enum stored in a
variable of another or in a number.

**The number a variant declares** (docs/adr/0047). `Status.toNumber(value)` is the
number the variant of `value` declares, of the enum's carrier, which then stands
wherever an integer does: kept in an `int64`, compared, sent; it is how an
application keeps an enum in a numeric field of the standard shared list
(docs/adr/0042). `Status.fromNumber(number)` is the variant that declares `number`.
A number no variant declares, one the carrier cannot hold included, is no value of
the enum: the statement fails as an overflow does — nothing is written,
`error.execution` is raised and the block ends (§scxml-4.9) — and a `<data expr>`
refuses the call at build time, since a machine that is being built has no error to
raise. Every machine that holds an enum declares the two accessors on its own type
for it, by the names and shapes of the enum document's own (`to_underlying` /
`from_underlying` on Rust, Python and, as `<T>ToUnderlying` / `<T>FromUnderlying`,
C++; `toUnderlying` / `fromUnderlying` on Kotlin; `ToUnderlying` / `<T>FromUnderlying`
on Go, whose `<T>FromUnderlying` answers the runtime's `optional.Of[<T>]`; `<doc>_number` and the `<doc>_from_number` family on C11), so a statechart and
an algorithm lower the two calls alike, and a reading that answers no variant is
turned into the failure by the runtime's `found`; the Interpreter reads the
library's table of the enum's names and numbers (`$SceStatic.number`,
`$SceStatic.variant`). `scenarios/static_enum_number.json` holds this on every engine
that runs the model, and `sce-build/tests/an_enum_is_read_as_its_number_and_back.rs`
holds the rule and each backend's lowering. Measured 2026-10-21, before the two
existed: no document could read the number, and a statechart that needed it had no
form to write. An enum value is also carried as a `<param>`, as the name its
enum document declares for it (**Params** above); a value of a loop's record
item is not, and is refused as `scxml/static-datamodel-rule` like a list or a
record. The expression typer
declines to type an enum value (its integer belongs to the enum document), so
this is the one place that holds it to where it may stand
(`forge/static_enum.rs`).

The enum must be a closed set: one that declares `sce:strict-variants="false"`
admits values no variant names, which a machine has no type to hold, and is
refused on the `sce:type` that names it as `scxml/static-datamodel-rule`. The
type is declared in the machine's own unit, as a record's is — a statechart
does not import the enum document's generated type — so the variable is the
machine's own `<Machine><Alias>Enum`, whose variants are spelled as the enum
document's own generation spells them (`enum_naming::variant_ident`: Rust
`AgendaList`, Kotlin `AGENDA_LIST`). It carries no integer: a host that needs
the enum document's value reads it by name. C11, whose constants share one
namespace, declares the type the enum document's own header declares, with the
same text under a guard both headers share
(`forge::generator::c11_enum_declaration`), and names it `<document>_enum_t`: a
program that includes a machine and an algorithm that holds a value of the same
enum declares the constants once.

**A record's enum field.** An event-schema field declared `enum:<alias>` is held
in a record as the machine's own enum type for the enum document the schema imports
(docs/adr/0054), the rule a payload's enum field keeps (above). The enum is
identified by its document, as a record is (SCE_FORGE.md §4.12): the statechart's
own import of that document, under any alias and by any path, names the field's enum,
and one with the same variants in another file is another enum, whatever alias it is
imported under. Where the statechart does not import the document, the field holds
the enum under a name made from the document's own, which the statechart's text cannot
write; that holds for a record the statechart imports and for one it holds through a
schema that imports it (docs/adr/0086, section 1, item 8, as amended 2026-12-03),
whose enum fields are read from the record document's own imports. The enum is closed, whether imported or not: a record variable or a
list of records whose field holds an enum that declares `sce:strict-variants="false"`
is refused where it is declared (`scxml/static-datamodel-rule`, "a statechart holds a
closed enum"). A list of records starts empty and names no variant, so it needs no
import of the enum; a record variable starts the field at a variant at its
`<sce:set>`, which names the enum, so a document that does not import the enum
document is refused there (`scxml/static-datamodel-rule` on the `sce:type`, "which
this document does not import"), and so is one whose only enum of that alias is
another document. The same holds for a payload taken whole, a saved state and a
record handed to an algorithm, which hold the field in the one type the machine
declares for the document. The field is judged as a variable of the enum is:
its `<sce:set>` and an `<assign location="shown.layout">` take a variant (or
another value of the enum), it is compared with `===` and `!==` to its own
enum, and it takes no number. It reads the same through a `<foreach>`'s record
item (`v.layout === ViewMode.week`), which is read and not written. A saved
record holds the field as the variant's declared name, and the saved shape
names each enum field's variants as a variable's are.
`scenarios/static_record_enum.json` holds this on every engine that runs the
model.

**A record's string field.** A record variable (or a list of records) whose
schema has a `string` field holds it within the `sce:max-size` the schema writes on
the field (`docs/adr/0005`, decision 1), as a string variable holds its
`sce:capacity`. The bound is required: a field that declares none is refused where
the record is declared, as `scxml/static-datamodel-rule`, by every backend, and no
default stands in for it. The field starts at a string literal of at most that many
UTF-8 bytes (`<sce:set name="label" expr="'a'"/>`), since the machine is built with
no error to raise. A value written to it past the bound — an `<assign
location="last.label">` of a literal, of a string variable or of a payload field
whose bound is past the field's — fails as any assignment does:
nothing is written, `error.execution` is raised and the block ends (§scxml-4.9), so
the record is left as it was. A payload taken whole into a record of its own schema
(`<assign location="last" expr="_event.data"/>`, `<sce:append target="labels"
expr="_event.data"/>`) carries texts of the record's own bounds, since a payload
whose text is past its schema's bound is refused where it is read (docs/adr/0086,
section 4.4), so its texts are copied with nothing to fail (docs/adr/0133); a saved
state that
claims a longer one is refused when read, naming the field. The bound counts UTF-8
bytes, not characters. `scenarios/static_record_string.json` holds this on every
backend: Rust, Kotlin, Go, Python, C++ and C11.

Each holds the field as the value its language holds a string in. In Rust the record
is a struct that owns a `SceString<N>` and so is `Clone` and not `Copy`, a host reads a
published one through a borrow, and a copy of one — an append, an assignment from
another record — is a clone. In Kotlin the record is the immutable data class it
already is, so a copy is the same value, and a saved string is read back through the
runtime's bounded reader. In Go the record is a struct copied by value, so a copy is
the same value too, and a saved string is read back through the runtime's bounded
reader. In Python the record is a frozen dataclass changed a field at a time by
replacement, so a copy is the same value, and a saved string is read back through the
runtime's bounded reader too. In C++ the record
is an aggregate with an `SCE::Forge::OwnedText<N>` member, its bound in its type
(docs/adr/0086, section 7.4), copied by value, written through the type's checked
construction, and a saved string is read back into that type
(`savedOwnedText<N>`). In C11 the field is a buffer of the bound, `sce_static_string_<N>_t`, the type
a string variable of that bound is held in, so the record is a struct that is still
copied by assignment: an expression reads the field as the buffer's text
(`last.label.data`), a write copies the text and its terminator into it, a record
made whole from a payload fills the buffer from the text the bound already admitted,
and a C machine is not saved. Measured 2026-10-06, before any backend held the field,
`check` had answered ok for Rust, Kotlin, Go, C++ and Python while Rust wrote
`#[derive(Clone, Copy)]` over a `String`, which does not compile (E0204); only C11
refused. The Interpreter runs the same scenario lowered
(`AStaticDatamodelRunsLoweredUnderTheInterpreterTest`, which finds scenarios by
scanning their directory), under the same bound.

An imported algorithm takes and gives back such a record and a list of them
(State an algorithm takes and gives back, below). Its own record holds the text in a
buffer of the same bound — in Rust the one text type `SceString<N>`, the very type the
machine's record holds it in, a `String` under `alloc` and a fixed `heapless::String<N>`
on the no-alloc profile, its bound hard on both, and in C11 the very
`sce_static_string_<N>_t` the record above holds it in — and the adapter copies the
field across, so the text the algorithm returns is within the bound the machine's
variable holds. What an algorithm does with the text is limited to a copy from a
literal or from a field of the same or a smaller bound, and a comparison with `===`
and `!==` (SCE_FORGE.md §4.12), so the bound cannot be passed inside the algorithm.

**A byte string.** A `bytes` variable declares the most bytes it holds with
`sce:capacity`, and a record's `bytes` field is bounded by the `sce:max-size` its
schema writes (`docs/adr/0005`, decision 2). No default stands in for either: a byte
string with no bound is refused where it is declared, as
`scxml/static-datamodel-rule`, by every backend. It starts at a literal whose text,
its escapes read (§3.4), is printable ASCII with no backslash — the one literal whose
bytes every engine spells alike (`decode_bytes_literal`) — of at most that many bytes. Measured 2026-10-06, before
any backend held one, `check` had answered ok for a `bytes` variable with no capacity
on Rust and Kotlin and for a record with a `bytes` field on Rust, Kotlin, Go, C++ and
Python, while Rust wrote `#[derive(Clone, Copy)]` over a `Vec<u8>`, which does not
compile (E0204). Each backend was refused where it had not yet lowered a place, by
name, as `generate/unsupported-feature`, and lifted the refusal in the commit that
lowered it and replayed the shared scenario; the refusal was removed from the shared
check when the last backend did (2026-10-07), so every backend holds a byte string
in every place below.

A byte string is assigned from another byte string or from a text, which stands as
the bytes of its UTF-8 (SCE_FORGE.md §3.4, "Typing convention"): a printable-ASCII
literal as the constant of its bytes, and any other text — a variable, a record's
field, a concatenation, a literal past ASCII — as the bytes the backend's text holds
(`text_as_its_bytes`: `as_bytes` in Rust, `[]byte` in Go, `encode("utf-8")` in
Python, the UTF-8 view in Swift, `toByteArray` in Kotlin, a copy of a
`std::string`'s bytes in C++, the view of a C string's bytes in C11, the library's
`textBytes` in the Interpreter). Either is held to its bound where it is written, in
bytes (past it the assignment fails as any other does: nothing is written,
`error.execution` is raised, the block ends); a byte string is compared with `===`
and `!==`, and measured by `len`. A byte string never stands as a text, since not
every byte string is UTF-8. A text handed to a parameter of a called algorithm that is
a byte string is refused, a literal included, except in an algorithm's body, which
hands the text's UTF-8 bytes. A saved state writes it as its byte-exact
Latin-1 text, each byte the character of that code point, and reads it back only as
Latin-1 text of at most the bound: a character past U+00FF is no byte and is refused,
not cut. **Rust** holds a `bytes` variable as a `SceBytes<N>`, its bound in its type
(docs/adr/0086, section 7.4), **Kotlin** as a `ByteArray`,
**Go** as a `[]byte`, **Python** as a `bytes`, **C++** as an `SCE::Forge::OwnedBytes<N>`,
its bound in its type as on Rust, and
**C11** as a buffer of the bound and the length it holds
(`scenarios/static_bytes.json`), and the **Interpreter**'s data model, which holds no
types, as the text of its bytes, one character to a byte, held to its bound by
`$SceStatic.boundedBytes`.

A record's `bytes` field, bounded by the `sce:max-size` its schema declares and written
a field at a time from a literal or from a `bytes` variable, is held by **Kotlin**,
**Rust**, **Go**, **Python**, **C++**, **C11** and, as the text of its bytes in the
object that holds it, the **Interpreter** (`scenarios/static_record_bytes.json`), in a
variable and in a list of records alike.

A transition on an event whose payload carries a `bytes` field reads it into a `bytes`
variable, into a record's field or into a whole record, held to the bound of the place
it is written to (`scenarios/static_payload_bytes.json`), and compares it in a guard. The wire spells it as
its byte-exact Latin-1 text: a byte above 0x7F is one byte, and the two bytes of its
character in the UTF-8 text; a character past U+00FF is no byte, so the payload that
carries one does not read as its schema and is refused (`error.execution`, nothing
written), whichever way the text spells it, an escape included. A replay scenario writes
a byte string in hexadecimal (§2.18, "A replay scenario"), so it states no such
character; the refusal is held on every runtime by `tests/json_text/payload_refusal.json`
("a byte string holding a character past U+00FF"). **Kotlin**, **Rust**,
**Go**, **Python**, **C++**, **C11** and the **Interpreter** hold it: the Interpreter's data
model holds a payload's byte string as the text its wire spells, one character to a byte,
and reads it through the library's `field` as it reads every field of a payload, which
refuses a value that is no text or holds a character past U+00FF.

The bound a payload's schema declares is held where the payload is read, as every bound
of its type is (docs/adr/0086, section 4.4): a byte string or a text past it refuses the
delivery whole on every engine, before any transition runs and on a route that writes
none of it (`scenarios/static_payload_bytes.json` measures a frame, and
`scenarios/static_record_string.json` takes a label into a wider variable). Each
generated lift reads the field by the reader a byte string or a text inside a
composition is read by, with the field's bound; the Interpreter reads the whole record
when it binds `_event`, before it selects a transition, through the library's `field`
with the bound in its type (`{bytes: 8}`, `{string: 8}`), and holds every guard and
content that reads the payload to the event having been let in. A payload within the
field's bound is then held to the bound of
the place it is written to, as any value is. Measured 2026-10-07 by the scenario,
the C++ payload lift had read the bytes of the UTF-8 text as the bytes of the field and
written them into a JSON string as they were, and C11 had read a character written as
itself byte by byte. Both now read the Latin-1 text (C++ through `SCE::Latin1Bytes`, which
a typed host request shares), and C++ reads a `\u` escape in a text field as the character
it names.

A Kotlin machine holds a copy of the array a host raised the event with
(`SceChecked.bounded`), so a host that kept the array and wrote into it changes nothing
of what the machine read; a Go machine does the same (`BoundedBytes`), a Rust machine
copies the borrowed bytes into the `SceBytes<N>` it writes them to, and a Python machine keeps
the host's `bytes` itself, which nothing can write into. A C11 payload holds its bytes as
an array of the schema's bound and the length beside it, which an expression reads as the
view a byte string held by the machine is read as. A Kotlin record that holds a byte string compares
and hashes by the bytes and not by the identity of the array, as a data class would
otherwise, and is handed to a host as `detached()`, a copy of each array, as is each
record of a published list. A Rust record that holds one is `Clone` and no longer `Copy`
(as one that holds a string already was), is lent to a host by reference, and is saved as
the object of its fields with the byte string as its Latin-1 text, read back only within
the bound its schema declares. A Go record keeps its fields unexported and answers each
through a reader, which for a byte string is a copy; the machine replaces a slice and
never writes into it, so a copy of a record shares it safely. A Python record is a frozen
dataclass of immutable `bytes`, so a host is handed the value itself and two records of
the same bytes are equal. A C++ record holds an `SCE::Forge::OwnedBytes<N>`, is handed to a
host by value (a copy), and a list of records is lent as a constant reference, both asserted
where the test is compiled. A C11 record holds the buffer of the bound and the length it
holds, the same type a `bytes` variable of that bound has, declared before the record and
shared by every field and variable of the bound; it is handed to a host by value and a list
of them is lent as a view, and a write to the field copies both the bytes and the length.

A Kotlin or Go machine never writes into its array
and hands a host a copy of a published one, so the bound the machine keeps cannot be
changed from outside; a Kotlin snapshot's byte string is such a copy, and two snapshots
are equal by the arrays' identity, as any `ByteArray` in a data class is. A Python
`bytes` cannot be written into, so a host is handed the value itself, and a C++ host is
lent a `const std::vector<uint8_t>&` (asserted where the test is compiled) and a C11
host a `sce_forge_bytes_view_t` over the buffer. A C11 byte string is compared by its
length and then its bytes, assigned by copying both, and held to its bound by the view
of the value, which carries its length; a comparison of two of the same length and
other bytes is a miss on every backend (`other` in the scenario). A Go, Python, C++ or
C11 machine is not saved, so its host reads the value through its accessor.

A byte string is a `<param>` of a `<send>`, of a host-run `<invoke>` and of a
`<donedata>` as it is a payload's field: its byte-exact Latin-1 text, each byte the
character of that code point, as the text a request carries and as the JSON string of
the event's data (a quote, a backslash and a control byte escaped as any string's are).
The machine that reads that event back through a typed payload holds the bytes it sent
(`scenarios/static_bytes_wire.json`, which sends a variable to itself and finishes with
it in a `<donedata>`). Every backend and the Interpreter carry it, each spelling the text in
the type it carries a string in (`StaticTarget::wire_bytes`): the Interpreter's data model
already holds it, and the C11 wire value (`sce/forge/wire.h`) holds it with its length,
since a C string is NUL-terminated and a byte string may hold a 0x00. That is also the one
place C11 differs: where a request carries a `<param>` as text, which is a C string,
a byte string that holds a 0x00 is refused and not cut short; it crosses whole as the JSON
of the event's data (`forge_wire_bytes_test.c`). A text a `<param>` supplies to a field of
bytes — of a typed request, or of the schema the sent event is declared by — crosses as
the byte string of its UTF-8 (`StaticTarget::wire_text_bytes`), each byte the character
of that code point, so the receiver reads back those bytes and not the text's characters
one to a byte; a literal past ASCII is written as the text of its UTF-8 bytes.

A saved state holds the variant by its declared name, `"agenda_list"`, which is
the same on every backend and is not the constant a backend spells for it; one
that holds a name the enum does not declare is refused when read. The saved
shape names each variable's variants, sorted, so an enum document that renamed
or added a variant refuses a state saved before it, and one that reordered or
renumbered them does not. `scenarios/static_enum.json` and `saved/static_enum.json`
hold this on every engine that lowers the model. The Interpreter's ecmascript
lowering holds an enum value as the variant's declared name, a string
(`ViewMode.month` lowers to `'month'`), so it compares, stores and logs as
the generated backends do and replays the same scenario.

**A bound is written in the type.** Every text, byte string and list states its
bound in brackets after the type it bounds, at every depth: `string[8]`,
`bytes[64]`, `list<int64>[16]` (in XML `list&lt;int64&gt;[16]`), and
`string[name_len=8]` for a bound whose number a build moves with `--limit
name_len=N` (docs/adr/0086, section 1). An event schema's field, a variable, and
an algorithm's return and local are read through that one grammar. The attributes
that stated the outermost bound before, `sce:capacity` here, `sce:max-size` and
`sce:max-count` on an event schema's field, and an algorithm's `capacity` and
`returns-max-size`, each with the `sce:limit` beside it, are read as the bracket
they are a synonym of, and reported by `check` and `generate` as
`validation/bound-attribute-superseded` with the rewrite (`move_bound_into_type`);
the run succeeds, and `--lint` refuses it. `sce-codegen bound-spelling <document>`
prints the document so rewritten. A bracket and an attribute that bound the same
type are refused as `validation/incompatible-attributes`, even when the numbers
agree. A text, byte string or list with no bound is refused at the place in the
type that lacks it, an event schema's field included; so is a bracket on a type
with no length and an optional inside an optional. An algorithm's return and
local hold their value, so a text or byte string in either states its bound
(`string[N]`, `optional<bytes[N]>`) or is refused at the type. A parameter is a
view of its argument, of any bound, and holds the argument's, so its outermost
type writes none; every bound inside it is stated. An event schema's field holds
any type of the grammar, a list, a record and an optional over either included,
and its schema unit declares it. A statechart imports such a schema and takes its
event on every target, holding the schema whole.

**A list states its lower count in its type** (docs/adr/0086, section 15):
`list<T>[M..N]` holds at least `M` and at most `N` elements, and `list<T>[N]` is
`list<T>[0..N]`. A named bound pairs with it as `[M..name=N]`; the name moves the
bound alone, and a `--limit` that puts the bound below the lower count leaves the
type no value and is refused, as a lower count past a written bound is
(`validation/lower-count-past-bound`). A string and a bytes take none, and
neither does a variable, an algorithm's slot or a list a later revision adds:
each is filled from empty, or read empty from an earlier delivery, so a lower
count there is `validation/lower-count-misplaced`, its fix the type without it.
A delivery whose list holds fewer is refused whole, `'items' holds 0 elements,
fewer than the 3 its type declares`, and a lift keeps it as `tooFew`; the answer
schema states `minItems` and its grammar leaves the shorter lists out. A copy
takes only a list whose lower count proves the place's (section 5.1); a later
revision may lower a lower count and may not raise it.

A statechart reads a composed payload as it reads a variable of the same type, at
any depth (docs/adr/0086, section 6): every place, a variable, `_event.data` or a
loop's item and the fields, elements and present values read after it
(`_event.data.items[i].tags[j]`), is typed by walking the one value type, each
record's fields in the scope of the document that declares it. An enum field so
reached (`_event.data.lines[i].color`) is a value of the enum the statechart
imports that field's enum document under, whatever alias the declaring document
gives it, and is held as a record variable's enum field is: stored in a variable
of that enum, or compared with `===` and `!==` to a value of it. `check` judges
`len(x)` of any list, an index into a list of any element, a field of a record
element, a `<foreach>` over any list the payload, a variable or an enclosing
loop's item holds, and `<assign location="kept" expr="_event.data.items"/>`, a
copy into a list variable whose type the value's fits (section 5.1); one that
may not fit is `scxml/static-datamodel-rule`, naming the first place it may not
and the narrowing, an `<sce:append>` of each element in a `<foreach>`. A
composed value (a list, a record, an optional value of either) as an operand, or
two compared, is `expression/unsupported-construct`; it is read through its
fields, elements and length, and tested against `null` where it may be absent.

The Rust backend reads a composed payload (docs/adr/0086, sections 4 and 6): its
payload struct holds each field in the machine's own type (`BoundedList<T, N>`,
`SceString<N>`, `SceBytes<N>`, `Option<T>`, the machine's record, each record it
names declared once), the lift reads each field by one runtime call per
constructor and refuses the delivery whole, naming the path, at the first value
outside its type, and `len`, an index, a field of a record element and a
`<foreach>` over a list the payload or an enclosing loop's item holds lower at
any depth. A list a place holds is taken whole into a list variable whose type
it fits, each text copied into the larger bound of the place. A `<foreach>` over
a list reached through an index, a whole copy from one, and a byte string copied
into a larger bound are refused by name on Rust, and so is every composed value
of a machine built without an allocator (`--no-std`).

The Kotlin backend reads a composed payload as the Rust backend does (docs/adr/0086,
section 7.1, the Kotlin row): its payload class holds each field in `List<T>`,
`String`, `ByteArray`, `T?` and the machine's data class, each record it names
declared once; the lift reads each field by one call of the runtime's
`EventPayload.Value` per constructor and refuses the delivery whole, naming the
path, at the first value outside its type; the inject seam writes the payload it
builds as the JSON a lift reads back, a value a host hands it held to every bound
its type declares at any depth where it is made, in the `init` of the payload class
and of each record it holds, which throws the runtime's `BoundExceeded` naming the
path (docs/adr/0086, section 5.4); and `len`, an index, a field of a record
element and a `<foreach>` over a list the payload or an enclosing loop's item holds
lower at any depth. A list a place holds is taken whole into a list variable whose
type it fits as it is: no Kotlin type carries a bound, so the two places are one
type. A payload that holds a union, at any depth, is held in the machine's own
sealed interface and read by its tag (docs/adr/0092, section 7, the Kotlin row):
the lift reads the tag first through the runtime's `Value.union` and then the
record of the case it names, and the inject seam writes the tag among the case's
fields by `EventPayload.unionJson`.

The Go backend reads a composed payload as the Rust and Kotlin backends do
(docs/adr/0086, section 7.1, the Go row): its payload struct holds each field in
`[]T`, `string`, `[]byte`, `optional.Of[T]` and the machine's struct, each record
it names declared once with a constructor, `New<Record>`, that a host builds one
by; the lift reads each field by one call of the runtime's `PayloadValue` readers
per constructor and refuses the delivery whole, naming the path, at the first value
outside its type; and `len`, an index, a field of a record element and a
`<foreach>` over a list the payload or an enclosing loop's item holds lower at any
depth. A Go struct has no constructor that could refuse a value, so the inject seam
holds what a host hands it to every bound its type declares, at any depth, before
it builds anything (docs/adr/0086, section 5.4): it answers the runtime's refusal,
naming the path (`'items/0/tags' holds 5 elements, past the 4 its type declares`),
and raises nothing; within every bound it writes the payload as the JSON a lift
reads back. A list a place holds is taken whole into a list variable whose type it
fits, as a slice of its own: no Go type carries a bound, so the two places are one
type, and the variable is appended to and emptied in place. A payload that holds a
union, at any depth, holds it in the machine's own value struct (docs/adr/0092,
section 7, the Go row, and its item 4), the shape the union's own Go unit has.

The Python backend reads a composed payload as the Rust and Kotlin backends do
(docs/adr/0086, section 7.1, the Python row): its payload class holds each field in
`list[T]`, `str`, `bytes`, `Optional[T]` and the machine's frozen record class,
each record it names declared once; the lift reads each field by the runtime's name
of its type (`ListOf`, `RecordOf`, `Text`, `Whole`, ...) and refuses the delivery
whole, naming the path, at the first value outside it; the inject seam writes the
payload it builds as the JSON a lift reads back, a value a host hands it held to
every bound and every width its type declares at any depth where it is made, in the
`__post_init__` of the payload class and of each record it holds, which raises the
runtime's `BoundError` naming the path (docs/adr/0086, section 5.4; a Python `int`
holds no width, so the width is held there too); and `len`, an index, a field of a
record element and a `<foreach>` over a list the payload or an enclosing loop's item
holds lower at any depth. A list a place holds is taken whole into a list variable
whose type it fits as a copy that shares no list with the place, since the variable
is written into in place. A payload that holds a union, at any depth, holds it in the
machine's own union class (docs/adr/0092, section 7, the Python row), one frozen
dataclass per case derived from it, the shape the union's own Python unit has.

The C++ backend reads a composed payload as the Rust and Kotlin backends do
(docs/adr/0086, section 7.1, the C++ row): its payload struct holds each field in
`SCE::Forge::OwnedList<T, N>`, `OwnedText<N>`, `OwnedBytes<N>`, `std::optional<T>`
and the machine's struct, each bound in its type (section 7.4), each record it
names declared once as plain data a host builds by position in the schema's order;
the lift reads each field by one lambda per constructor over the runtime's
`EventPayloadValue` (`readList`, `readListWithin`, `readOptional`, `readRecord`,
`readText`, ...) and refuses the delivery whole, naming the path, at the first
value outside its type; and `len`, an index, a field of a record element and a
`<foreach>` over a list the payload or an enclosing loop's item holds lower at any
depth. A host cannot build a value past a bound, since none is a value of its
type, so the inject seam, `raise<Event>`, checks only what no type holds, a list's
lower count, at any depth, before it builds anything (docs/adr/0086, section 5.4),
by the runtime's `EventPayloadBounds`: where a list states one it answers the
refusal as a `std::string` naming the path (`'items/0/tags' holds 1 elements,
fewer than the 2 its type declares`) and raises nothing, and answers an empty one
where it raised the event; where none does it returns nothing. Either way it writes
the payload as the JSON a lift reads back. A list a place holds is taken whole into
a list variable whose type it fits, each element copied into a list of the place's
bound by a widening the build proved (`widenedMap`), so the variable shares nothing
with the place. A payload that holds a union, at any depth, holds it in the machine's
own struct of one `std::variant` (docs/adr/0092, section 7, the C++ row, and its item
2), the shape the union's own C++ unit has.

The C11 backend reads a composed payload with no allocator and no closure
(docs/adr/0086, section 7.1, the C11 row): its payload struct holds each field in a
type named by its shape and declared once under a guard of that name, a list in
`{ size_t len; T data[N]; }` (`sce_static_list_uint8_2_t`,
`<machine>_record_item_list_3_t`), a text and a byte string in the buffer of their
bound (`sce_static_string_<N>_t`, `sce_static_bytes_<N>_t`), a value that may be
absent in `sce/forge/optional.h`'s struct of a flag and a value, and a record in the
machine's struct, so a list variable and a payload's list of one shape are one type.
The lift reads each field where the machine holds the payload, by one function of
the machine per type over the runtime's bounded readers (`sce/event_payload.h`),
and refuses the delivery whole at the first value outside its type, before any of
it is kept; the reason names the path (`items/2/tags/0`) in a buffer of the longest
path the type has, so it is never cut. `len`, an index, a field of a record element
and a `<foreach>` over a list the payload or an enclosing loop's item holds lower at
any depth. A text a composed value holds, at any depth, is held in the buffer of its
bound, and an expression reads it as the buffer's text, as it reads a text variable's:
a guard compares it, `len` measures it, and an `<assign>` takes it into a text
variable; a checked index read of one gives the empty text where the index is
outside its list. A byte string a composed value holds is held in the `{data, len}`
struct a byte-string variable is held in, and is read as one is. The inject seam, `<machine>_raise_<event>_typed`, writes what a host
hands it as its JSON, part by part, and holds each part to its type as it writes it:
a list past the room of its type, a text with no end in its buffer, a byte string
past its buffer and an enum value no variant names each make the seam answer false
and raise nothing (docs/adr/0086, section 5.4); the machine lifts the event from
that JSON. A list a place holds is taken whole into a list variable whose type it
fits by assignment, a C struct copying the array it holds, and into one of a larger
bound by the constructor its type declares beside it (`<list type>_of`). A payload
that holds a union, at any depth, holds it in the machine's own struct of its tag and
a C `union` of its cases' records (docs/adr/0092, section 7, the C11 row), the shape
the union's own C11 unit has, read by a function of the machine that reads its tag
first (`sce_payload_union_open`); a `<sce:lift>` reads a text into one by the same
function, its refused path written as the refusal's pointer
(`sce_payload_pointer_of_path`).

The Swift backend reads a composed payload as the Go and Python backends do
(docs/adr/0086, section 7.1, the Swift row): its payload struct holds each field in
`[T]`, `String`, `[UInt8]`, `T?` and the machine's struct, each record it names
declared once with the initializer a host builds one by; the lift reads each field by
one closure per constructor, which names the type it answers, over the runtime's
`PayloadValue` (`list`, `optional`, `record`, `text`, `bytes`, ...), builds the payload
whole once every field is read, and refuses the delivery whole, naming the path, at the
first value outside its type; and `len`, an index, a field of a record element and a
`<foreach>` over a list the payload or an enclosing loop's item holds lower at any
depth, an element read by the one checked read, which throws for an index outside the
list and gives no value in its place (docs/adr/0099). No Swift type carries a bound,
so the inject seam, `raise<Event>`, holds what a host hands it to every bound its type
declares, at any depth, before it builds anything (docs/adr/0086, section 5.4): it
throws the runtime's refusal, naming the path, and raises nothing; within every bound
it writes the payload as the JSON a lift reads back. A list a place holds is taken
whole into a list variable whose type it fits as the value it is: an array, an
optional and a struct are values in Swift, so the assignment copies them at every
depth. A payload that holds a union, at any depth, holds it in the machine's own enum,
one case per case of the union holding that case's record (docs/adr/0092, section 7,
the Swift row).

The Interpreter's lowering reads a composed payload whole at the event's door, at
any depth, and sends one by its name, as "It runs once lowered" below states.

A `<send>` of the event of a schema whose field is composed gives that field by
a `<param>` naming the place that holds the value whole (docs/adr/0086, section
5.2): a variable, a field of a record variable, or a part of the payload of the
event the transition is on, forwarded (`<param name="items"
expr="_event.data.items"/>`). `check` accepts it when the place's type fits the
field's (section 5.1), so the send checks nothing of it when it runs; one that
may not fit is `scxml/static-datamodel-rule`, naming the field, the schema that
reads it and the first place, by path, where it may not, and a value that names
no place is refused as the expression it is or by the same rule. The Rust
backend writes the value by walking its type into the `ScriptValue` its send
holds each param in, a list as an array and a record as an object, which the
runtime writes as the event's JSON, keys ascending at every depth; a place read
through an index is refused by name on Rust. The Kotlin backend writes it the same
way into the value its send holds each param in, a list as a `List`, a record as a
`Map` and an absent value as `null`, each scalar as a scalar param crosses, which
the engine writes as the event's JSON, keys ascending at every depth; a place read
through an index is refused by name on Kotlin too. The Go backend writes it into
the value its send holds each param in, a list as an `[]any`, a record as a
`map[string]any` and an absent value as `nil`, each scalar as a scalar param
crosses, which the runtime's `ScriptValueToJSON` writes as the event's JSON, keys
ascending at every depth; a place read through an index is refused by name on Go
too. The Python backend writes it as the plain value its send's `ScriptValue` is
made of, a list as a `list`, a record as a `dict` and an absent value as `None`,
each scalar as a scalar param crosses, which the runtime writes as the event's JSON,
keys ascending at every depth; a place read through an index is refused by name on
Python too. The C++ backend writes it into the `ScriptValue` its send holds each
param in, a list as a `ScriptArray`, a record as a `ScriptObject` and an absent
value as `ScriptNull`, each scalar as a scalar param crosses, which
`EventDataHelper::buildEventDataJson` writes as the event's JSON, keys ascending at
every depth; a place read through an index is refused by name on C++ too. The C11
backend has no value a composed param could be held in until it is written, so it
writes the value where its pair stands, part by part, through the wire writer
(`sce/forge/wire.h`): a list as an array, a record as an object, keys ascending at
every depth, an absent value as `null` and each scalar as a scalar param crosses. A
`<send>` a host serves (a Mesh peer's included) carries the same payload, and hands
the host each composed pair as text too: the value's JSON, read back from the payload
it was written into, so it is written once. A BasicHTTP `<send>` carries no payload,
only its form, so it writes each composed pair's JSON alone into the text the form
carries, and builds no object. A part past its room, or a list short of
its lower count, refuses the whole send with `error.execution`. A place read through
an index is refused by name on C11 too, and so is a composed value an `<invoke>`'s
`<param>`, a `<donedata>` or a `<content expr>` carries, whose writers open no pair
for one yet. The Swift backend writes the value as its JSON by walking its type
(`listJSON`, `recordJSON`, `optionalJSON`, each scalar as the `WireValue` a scalar
param crosses as), keys ascending by their bytes at every depth, and holds that text
as the `WireValue.composed` its send holds each param in; a place read through an
index is refused by name on Swift too.

**Which backend lowers a composed value** (docs/adr/0086, section 7.3). One table
decides what each backend lowers of a composed value, a row per backend
(`ComposedLowering::of`, `sce-build/src/forge/event_schema_check.rs`), and the
rows below are that table as it stands: the test
`the_accepted_subset_states_what_each_backend_lowers_of_a_composed_value`
renders each row from it and holds this list to them, so the list cannot say
what the build does not. `reads` is a statechart's read of a composed payload at
any depth, `copies` a list taken whole into a list variable, `unions` a variable
of a union and a payload that holds one, `records` a variable of
`optional<record:R>` or `record:R` whose record holds a composition, the one
starting absent and the other built where it is declared, which a `<sce:lift>` of
`R` writes whole (docs/adr/0087, Landing order item 8 and "Decided while landing
item 8", decision 10), and
`sends` a `<send>` of a composed value by its name. `ecmascript` is the
Interpreter's lowering. A backend refuses by its own name each position it does
not lower.

<!-- composed-lowering-rows: begin -->
- `rust` lowers reads, copies, unions, records, sends; refuses none

- `cpp` lowers reads, copies, unions, records, sends; refuses none

- `kotlin` lowers reads, copies, unions, records, sends; refuses none

- `go` lowers reads, copies, unions, records, sends; refuses none

- `python` lowers reads, copies, unions, records, sends; refuses none

- `c11` lowers reads, copies, unions, records, sends; refuses none

- `swift` lowers reads, copies, unions, records, sends; refuses none

- `ecmascript` lowers reads, copies, unions, records, sends; refuses none
<!-- composed-lowering-rows: end -->

The fixtures `static_composed_payload` and `static_composed_send`
(`sce-build/tests/fixtures/static_datamodel/`) name no backend; each backend
whose row reads a composed payload compiles and runs their machines in a harness
of its own, listed here (the same test holds every such backend to a line of
this list):

<!-- composed-lowering-harnesses: begin -->
- `rust`: the tree `tools/codegen/trees/rust-static-datamodel.toml` declares
  commits the generated machines, and `backends/rust/tests/tests/a_composed_payload_is_read_at_any_depth.rs`
  and `backends/rust/tests/tests/a_composed_value_is_sent_by_its_name.rs` drive
  them.

- `cpp`: `tests/CMakeLists.txt` generates the machines into
  `static_datamodel_generated_cpp_test`, and
  `tests/integration/AComposedPayloadIsReadAtAnyDepthTest.cpp` and
  `tests/integration/AComposedValueIsSentByItsNameTest.cpp` drive them.

- `kotlin`: the tree `tools/codegen/trees/kotlin-static-datamodel.toml`
  declares commits the generated machines, and `AComposedPayloadIsReadAtAnyDepthTest.kt` and
  `AComposedValueIsSentByItsNameTest.kt` under
  `backends/kotlin/tests/src/test/kotlin/com/sce/integration/` drive them.

- `go`: the tree `tools/codegen/trees/go-static-datamodel.toml` declares
  commits the generated machines,
  and `a_composed_payload_is_read_at_any_depth_test.go` and
  `a_composed_value_is_sent_by_its_name_test.go` under
  `backends/go/tests/integration/static_datamodel/` drive them.

- `python`: the tree `tools/codegen/trees/python-static-datamodel.toml`
  declares generates the machines,
  and `test_a_composed_payload_is_read_at_any_depth.py` and
  `test_a_composed_value_is_sent_by_its_name.py` under
  `backends/python/tests/integration/static_datamodel/` drive them.

- `c11`: `backends/c/tests/CMakeLists.txt` generates the machines into the
  integration directory, and `test_a_composed_payload_is_read_at_any_depth.c`,
  `test_a_composed_value_is_sent_by_its_name.c` and
  `test_a_composed_text_is_read_as_a_value.c` under
  `backends/c/tests/integration/` drive them.

- `swift`: the tree `tools/codegen/trees/swift-static-datamodel.toml`
  declares commits the generated machines, and `AComposedPayloadIsReadAtAnyDepthTests.swift` and
  `AComposedValueIsSentByItsNameTests.swift` under
  `backends/swift/tests/Tests/StaticDatamodelTests/` drive them.

- `ecmascript`: `sce-codegen lower` lowers the documents where the test runs,
  and `AComposedPayloadIsReadAtAnyDepth`,
  `AComposedPayloadOutsideItsTypeIsRefusedWhole`,
  `ARefusedComposedDeliveryRunsNoContentOfItsTransition` and
  `AComposedValueIsSentByItsName` in
  `tests/integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp`
  run them on the Interpreter.
<!-- composed-lowering-harnesses: end -->

Beside those harnesses, `scenarios/static_composed_payload.json` holds the machine of
`static_composed_payload` to one answer on every engine, replayed by the drivers every
scenario of that directory is replayed by (docs/adr/0086, section 14.2): the empty
lists, every list full at every depth, one past each bound at each depth refused whole,
a missing field, an undeclared variant, a list given as an object, an absent element, a
key a record does not declare stepped over, a delivery of the schema's first revision,
and the order of a list kept.

What no backend lowers yet is refused by name where the machine is generated, in
the one gate every route asks first (`check` with or without a backend,
`generate`), as `generate/unsupported-feature`, naming the field, the type and
the position: a variable whose type is a composition no variable lowers (a list
of texts, an optional list), a variable that names a record holding a
composition at any depth, and a `<raise>` of the event of a schema whose field
is composed, which carries no data. A read of `_event.data` on a transition
taken on such an event, a host action's argument that reads it there (which
Rust, C11 and the Interpreter lower, §2.15 "Host actions"), a `<send>` of it,
and a list taken whole into a list variable, are refused by name by each
backend that does not lower them, naming the backend, where that backend is
generated. A host-run request or result and an algorithm that name such a
record are refused where they are read. The paragraphs below name the attribute
spelling where they were written with it; the bracket states the same bound.

**String variables.** `sce:type="string"` holds text, and declares the most
UTF-8 **bytes** it ever holds with `sce:capacity`, a whole number of at least one
that fits 32 bits. The bound is required — a machine holds the same value
wherever it runs, and an engine with no heap holds it at all — and it counts
bytes, not characters: a character is one to four of them, and no backend's own
string measures that alike (a Kotlin string is UTF-16 units, a Python one is code
points), so each counts the bytes of the text it holds. A string starts at a
string literal that fits its bound, written in `expr`: the machine is built with
no error to raise, so a value that could fail to fit is refused where it is
written and not copied from another variable at run time. An `<assign>` whose
value holds more bytes than the variable's bound fails as an integer operation
that overflows does — nothing is written, `error.execution` is raised and the
block ends (W3C SCXML 4.9) — whatever the value came from: a literal, another
string variable, or a field of the event's payload.
`scenarios/static_string_capacity.json` holds this on every engine that lowers
the model: `copy` assigns a sixteen-byte `body` to a four-byte `title`, and an `é`
and a `€` (five bytes in two characters) are refused where two `é` (four bytes)
are not. The refusal is the checked helpers' own (`capacity-exceeded`), so each
backend reports it as it reports any checked failure. `len(s)` of a string is the
same count, its UTF-8 bytes, on every backend: Rust's `len`, C++'s `size` and Go's
`len` count them already, and Kotlin (`encodeToByteArray().size`), Python
(`len(s.encode("utf-8"))`), C (`strlen`) and the Interpreter (`$SceStatic.utf8Length`)
measure the encoding, so a guard that compares a text to its bound reads what the
bound counts; the same scenario's `measure` reads five for `hello` and for `é€`, and
four for `éé`. Measured 2026-10-21, before this was held, Kotlin wrote `.size` of a
`String`, which does not compile.

**List variables.** `sce:type="list<T>"` (in XML `list&lt;T&gt;`) holds a
sequence of `T`, a fixed-width number or `bool`, the elements an algorithm's
list admits on every backend (SCE_FORGE.md §4.12). A list of enum values,
`list<enum:E>`, is an algorithm's alone: no variable holds one, and it is refused
by name (`generate/unsupported-feature`). A list starts empty and takes no `expr`; it
declares the most elements it ever holds with `sce:capacity`, which is
required on a list and on a string, and refused on any other variable. Two
statements write it, both naming it by `target` as E8's does:

```xml
<data id="picked" sce:type="list&lt;uint8&gt;" sce:capacity="3"/>
...
<sce:append target="picked" expr="_event.data.dayOfMonth"/>
<sce:clear target="picked"/>
```

The appended value is judged against the element as an assignment is judged
against its variable. The bound holds on every backend: an append to a full
list appends nothing and raises `error.execution` (W3C SCXML 3.12.2) — unlike
an algorithm's list, which grows past its capacity on the heap backends,
because a machine must hold the same list wherever it runs — and, as any
element that raised does, ends the block it stands in (W3C SCXML 4.9: the
elements after it are not processed). So does an `<assign>` or a `<log>` whose
checked integer operation fails, and an `<if>` or `<elseif>` whose condition
cannot be evaluated once its chain has run. `scenarios/static_block_ends*.json`
hold this on every engine that runs the model. An expression
measures a list with the `len(…)` builtin — `len(picked) === 3` in a guard,
`len(picked)` assigned to a count — and reads one element of it by its index
(below), and reads it no other way: a list read as
a value (in an expression or a host action's argument) and a whole-list
assignment are both `expression/unsupported-construct`. A list is walked with
`<foreach>`, below, and read by the host through the snapshot.

**What an append does when its list is full** (docs/adr/0157, D4). An
`<sce:append>` may declare it, to a list variable or to a list held at a key of a
map:

```xml
<sce:import kind="enum" src="sce:std/collection/append_outcome.scxml" as="AppendOutcome"/>
...
<sce:append target="held" expr="frame" on-full="evict-oldest" limit="heldMax" outcome="appendResult"/>
```

`on-full` is `refuse` (the default), which appends nothing, `drop-newest`, which
drops the value, or `evict-oldest`, which removes as many of the oldest elements
as leave the list one fewer than its limit and appends the value. `limit`, an
integer expression read once where the append runs, is the most elements the list
holds after it; without one the list is full at its bound, and a limit outside one
to the bound appends nothing, raises `error.execution` and ends the block, whatever
the outcome. `outcome` names a variable of the standard enum
`sce:std/collection/append_outcome.scxml` (`appended`, `full`, `dropped`,
`evicted`), which the append writes what it did to, raising nothing; without one,
a full list under `refuse` raises `error.execution` and ends the block as above,
and `drop-newest` and `evict-oldest` raise nothing. The value is computed only
where it is appended, and an evicted element is not handed back. Another
`on-full`, a limit that is no integer and an outcome of another type are each
`scxml/static-datamodel-rule`; the grammar declares the three on `<sce:append>`
alone, and an algorithm's append, which fills a buffer, refuses them
(`validation/attribute-rule-violated`). The Interpreter's lowering holds such an
append, and is the reference for what it does
(`sce-build/tests/fixtures/append_policy/scenarios/`); every generated lane
refuses one by name (`generate/unsupported-feature`) until the ring an
evict-oldest append holds its list in lands on it. An append that declares
`on-full="refuse"` alone, with no limit and no outcome, is the append above, and
every lane lowers it.
A `target` that names no list is `scxml/static-datamodel-rule`, naming the
lists there are, and so is either statement under any other data model.

**Reading an element.** `picked[i]` is the element at position `i` of a list of
numbers or of `bool`s, typed as the list holds it, so it stands wherever a number
of that type does — an assignment's value, an operand, a comparison, a guard,
another index (`picked[picked[0]]`) — and `picked[len(picked) - 1]` is the last
one. The index is a whole number of any integer type (a `bool`, a string or a
real is `expression/unsupported-construct`), and only a list is indexed: a number
is not, and an element is not a list, so `picked[0][0]` is refused. An element is
read and never written: `<assign location="picked[0]">` is refused, as a whole
list is.

Over a list of records the element is no value, and a **field** of it is:
`days[cursor].dayOfMonth` is typed by the schema as `d.dayOfMonth` of a
`<foreach>` item is, and stands wherever a value of that type does — and is
checked as the element's own read is, the field taken from the element the
index names. A number, a `bool`, a string, a byte string or an enum field is read
this way, a string as a record variable's string field is (`note =
labels[0].label`, `labels[i].label === 'a'`), held to the `sce:max-size` its schema
declares and to the variable it is assigned to, a byte string as a record
variable's byte field is (`spare = frames[0].frame`, `len(frames[i].frame)`,
`frames[0].frame === 'ab'`), held to the same bound and compared by its bytes, and
an enum as a record variable's enum field is (`shown.layout = seen[0].layout`,
`seen[i].layout === ViewMode.week`): stored in a variable of its own enum, logged,
or compared with `===` and `!==` to a value of that same enum, and no more than
that. The record whole is read through a `<foreach>` item (`last = days[0]` is
`scxml/static-datamodel-rule`, as any record not named is). A field the schema
does not declare is refused, and a field is read and never written
(`<assign location="days[0].year">` is refused). An index outside the list reads
nothing for a string, a byte string or an enum as for a number: the statement is
skipped, a guard it stands in is false, and `error.execution` says so. An enum
value is no index (`xs[seen[0].layout]` is refused).

The read is checked as an integer operation is (SCE_FORGE.md §3.4.1): an index
below zero, or not below the length, is a failure — the element is not read, the
statement it stands in is skipped (a guard it stands in is false), the block ends
and `error.execution` says so. No backend reads past the end, and none reads
from the other end as a negative index does in Python. An empty list therefore
has no first element.

A length is a `uint32` (`len(x)` of a list, a string or a byte string), so
arithmetic over it is checked like any integer operation: `len(picked) - 1` of
an empty list is an unsigned underflow — a failure, as the index it would have
made is — and not the host's own length type wrapped (`usize`, `size_t`) or
read as `-1`. Beside a signed operand it is joined as any unsigned number is:
`cursor < len(picked)` with an `int32` cursor compares as signed numbers, a
negative cursor below every length, and a length stored into a narrower variable
(`small = len(picked)`, a `uint8`) is the checked narrowing every store has.
Under any other data model a length
keeps the untyped width it has, which takes that of what it meets.
`scenarios/static_list_index.json` holds all of this on every engine that runs
the model, and `scenarios/static_record_list_index.json` the field of an
indexed record.

**An element taken whole.** The element of a list of records at an index is no
value an expression holds, so it is taken whole only into a record variable of
its schema — `<assign location="last" expr="days[len(days) - 1]"/>` — and is
copied as its fields are read, one by one, each as `days[…].<field>` is: a
number, a bool, a string, a byte string or an enum, held to the bound its schema
gives it. An index outside the list fails the first read, so the record is left
as it was, `error.execution` is raised and the block ends, as it does for a
field. The index is read once for each field, so it may not name the record
being written (`last = days[last.n]` is `scxml/static-datamodel-rule`, which says
to take the index into a variable first), and an element of another schema is
refused with both schemas named. An element is not appended whole by its index:
`<sce:append expr="days[0]"/>` names a record the way no expression does.
`scenarios/static_record_list_index.json`, `static_record_bytes.json`,
`static_record_enum.json` and `static_record_string.json` hold it on every
engine.

**A list of records.** `sce:type="list&lt;record:Day&gt;"` holds records of an
imported event-schema, declared as a record variable is (a type of the
machine's own, `<Machine><Alias>Record`) and bounded and cleared as a list of
numbers is. A record is built by its `<sce:set>`s and updated a field at a
time, so nothing in an expression makes one: `<sce:append target="days"
expr="draft"/>` takes a record **by its name** — a record variable declared
`record:Day`, or the item of a `<foreach>` over a list of `Day` — and the list
holds a copy of it as it stands then. Anything else written there is
`scxml/static-datamodel-rule` on the `expr`, which says which names it takes.
A schema with an enum-typed field is held as a record variable's is (above). The host
reads a published list through the snapshot (an immutable `List<…Record>` in
Kotlin, a slice in Rust); a saved state writes it as an array of the record's
objects, and the saved shape names the record's fields.
`scenarios/static_record_list.json` holds this on every engine that runs the
model.

**A list of texts** (docs/adr/0086, section 7.3).
`sce:type="list<string[4]>[3]"` holds texts of at most the bound its
element states, in UTF-8 bytes, as a `string[4]` variable does, and is declared,
bounded, measured, read by an index, walked and cleared as a list of numbers is.
`<sce:append target="names" expr="word"/>` takes any text expression, a literal
or a text variable among them: a text past the element's bound appends nothing,
raises `error.execution` and ends its block, as an append to a full list does. An
element read by its index (`first = names[cursor]`) and the item of a
`<foreach>` over the list are texts, typed and checked as an element of a list of
numbers is, an index outside the list a failure. A saved state writes the list as
an array of its texts and reads each back held to the element's bound. The
Interpreter holds it in an array of strings, Rust in
`BoundedList<SceString<4>, 3>` and C11 in the machine's list layout over the
buffer of the element's bound (`sce_static_string_4_list_3_t`, whose reader
answers it by value); every other generated lane refuses it by name, by its
element (`generate/unsupported-feature`), until its own step. A list of texts held
at a key of a map is not held yet. `scenarios/static_list_text.json` holds this on
the Interpreter, Rust and C11.

**A list of records that hold a list** (docs/adr/0108, D13 item 1).
`sce:type="list<record:Row>[2]"` whose schema `Row` holds a list or a record, at
any depth and with no map, holds each element as the machine's own record, the type
a record variable of `Row` is held in (above) and a map holds at a key (D12 rule 9).
`<sce:append target="rows" expr="row"/>` takes a record by its name, as a list of
records of one entry does, and the list holds a copy of it as it stands then, so a
later write of `row` leaves the element as it was; `<sce:clear>` empties the list.
An element is read through its index, `rows[i].id`, `len(rows[i].locators)` and
`rows[i].locators[j]`, each index outside its list a failure, and the item of a
`<foreach>` over the list is a closed record of `Row` whose list is read as
`len(r.locators)`. A saved state writes the list as the array of its records'
objects. The Interpreter holds
it in an array of plain objects, Rust in the `BoundedList` of the machine's record
and C11 in the machine's list layout over its record
(`<machine>_record_row_list_2_t`, whose reader answers it by value); every other
generated lane refuses the variable by name (`generate/unsupported-feature`,
naming D13). `scenarios/static_record_list_rows.json` holds this on the
Interpreter, Rust and C11, and the C++ suite lists it as not yet lowered.

**A record that holds a map** (docs/adr/0108, D13 item 2). An event schema's field
may be `map<K, V>[B]` or `set<K>[B]`, outermost: `sce:type="map&lt;uint8,
uint16&gt;[2]"` on a field `subs` of the schema `Hat`. Its key is judged as a
variable's is, through every record it names (`validation/map-key-type`), and its
value is one a map holds at a key (D12). A map inside another type of the field (a
list's element, an optional value) is refused where the type is read
(`validation/map-in-wire-position`). The field's map is walked in the order its
keys were put: a field whose type names an order (`set&lt;uint16,
order:ProtocolBefore&gt;[4]`, docs/adr/0207), outermost or as the value of the
field's map, is refused by name where the schema is read
(`generate/unsupported-feature`, naming docs/adr/0207, D6), since an order is a
comparison judged where a statechart's variable or an algorithm declares the type.
A statechart's own ordered map may hold the record
(`map&lt;uint32, record:Hat, order:IdAfter&gt;[2]`). The record of such a schema has
no wire form, so its event carries no payload, and each wire use of it is refused where it is
written, by the same code, naming the field that holds the map (`subs:
map<uint8, uint16>[2]`): a transition on its event that reads `_event.data`, a
`<send>` of its event, a `<sce:lift>` into it, a codec's entry, a rule of a
grammar, a union's case, a test template's type and a test port's message that
name it at any depth. A transition on its event that reads no data is taken as on
any event. A statechart holds the record in two places, each the machine's own
record: a `record:Hat` variable, whose map and set fields start empty and are
written by no statement, and the value of a map (`map<uint32, record:Hat>[2]`),
which `<sce:put target="hats" key="k" expr="hat"/>` puts whole, a copy. The map
the record holds there is written through its place, `<sce:put
target="hats[k].subs" key="z" expr="n"/>`, `<sce:remove>` and `<sce:clear>`
alike, the outcome a statement names the inner map's and a key of the outer map
that is absent a failure before anything is written (D12 rules 2 and 3); and read
through it, `has(hats[k].subs, z)`, `hats[k].subs[z]`, `len(hats[k].subs)` and
`<foreach array="hats[k].subs">`. No list, optional value or union holds such a
record, it is no key, no deployment supplies one, and another record's schema
holds it whole or as the value of its own map; each other place is refused by name
(`generate/unsupported-feature`, naming D13) whatever the lane. The Interpreter
holds the record as the plain object whose field is the array of the map's
entries, each write through the place a `<script>` that writes the variable
again, the record written again with its field changed. Rust holds it as the
machine's own record, the field in the runtime's map of the field's key, value
and bound, typed as a map variable of the field's type is: a record variable's
map is built where the machine is built, under a seed of its own, a write
through the place borrows the map where the outer map lends the record, and a
saved state writes the field as the array of its entries. C11 holds it as the
machine's own struct, the field in the type `sce/forge/map.h` declares for the
field's key, value and bound. The record's literal leaves the field zero storage,
which is no map, and one function of the record's type (`<record>_start_maps`)
starts each map it holds under a seed drawn by the field's place in the schema: a
record variable is started by it where the machine is built, under the next seed
the machine draws for its variables, and the outer map is declared over it
(`SCE_MAP_HOLDING_DECLARE`, and `SCE_MAP_HOLDING_ORDERED_DECLARE` where the
outer map's type names its order, docs/adr/0207, D1), so the record of an entry
the map makes is started there, under the seed the map draws for what it
holds. A put of the record whole copies it with its maps, a write through the place reaches the map with
`sce_map_value_mut`, and a saved state is read into the record where it is kept,
a judge reading it into the machine's scratch. Every other generated
lane refuses a statechart that imports such a record by name
(`generate/unsupported-feature`, naming D13), until its own step. No lane writes
a unit of such a schema, since nothing of the record crosses a wire and the
machine declares the record itself: a statechart's import of the schema names no
unit, as the import of a schema that holds the record names none, so
`generate --with-imports` of the statechart writes none for it, and the schema
generated by itself, or imported by any other document, is refused by name.
`scenarios/static_map_record_map.json` holds this on the Interpreter, Rust and
C11, and the C++ suite lists it as not yet lowered.

**Iterating a list.** `<foreach array="picked" item="v" index="i">`
(W3C SCXML 4.6) walks a list variable: `array` names one the machine
declares, `item` is each element typed as the list's element, and `index`,
which may be left out, is its position from 0, a `uint32` as `len` is. Both are
the body's own: they mean nothing after the `</foreach>`, and a body's
expressions read them typed, so `total + v * (i + 1)` is a checked integer
operation like any other. Each is a name nothing in scope already means (a
variable, an enum, an imported algorithm, an enclosing loop's variable — a loop
in a loop takes names of its own), a name a declared variable's id may be (a
code identifier, §2.14, that does not begin with `_`) that no backend
reserves as a keyword, that ECMAScript does not reserve (the Interpreter holds
a loop's variable under the name written, §2.14) and that does not begin
`sce_`, which the generated code keeps for its own; anything else is
`scxml/static-datamodel-rule` on the attribute. An `array` that names no list is the same. Over a list of records the
item is a closed record of that schema: its fields are read typed as `d.dayOfMonth`
(any other member is `expression/unknown-member`), and it is appended whole to a
list of the same schema. What a loop binds is read and not written: an
`<assign>` to the item, to a field of a record item or to the index is
`expression/unsupported-construct`.

The walk is of the list as it was when the loop began (a shallow copy, as 4.6
says), so a body that appends to the list it walks adds to the machine's list
and not to the walk. A body element that fails — a checked operation that
overflows, an append to a full list — ends the loop and the block that holds
it (4.9), the same rule the elements outside a loop keep; the elements after
the `</foreach>` do not run. The loop needs no script engine: Kotlin lowers it
to a `for` over the typed `List`, Rust to a `for` over a copy of the `BoundedList`, and
the Interpreter's ecmascript keeps the document's own `<foreach>` over the
array the list is, with its body lowered as every other expression is.
`scenarios/static_foreach.json` holds this on every engine that runs the
model.

**Map and set variables.** `sce:type="map<K, T>[N]"` (in XML
`map&lt;K, T&gt;[N]`) holds at most `N` entries, each a key of `K` and a value
of `T`, no two keys equal; `sce:type="set<K>[N]"` holds at most `N` keys, a map
whose entries carry no value (docs/adr/0108, D1). A key is a fixed-width
integer, a `bool`, an enum, a text or a byte string of a stated bound, or a
record of an imported event-schema whose every field is a key, compared field
by field; any other key is `validation/map-key-type`, naming the field of a
record key that is not one. A value read here is a number, a `bool`, an enum, a
text, a byte string or a record, and (docs/adr/0108, D12) a map, a set, a list of
numbers, `bool`s or records, or a record that holds a list, below; a map of any
other value (an optional value, a union), and a map held inside another type (a
list's element, an optional value), is the language's and is
`generate/unsupported-feature` by name. A map starts empty and takes no `expr`,
as a list does, and its entries are in the order their keys were first put
(D2). A map is no operand and two maps are not compared: a map read as a value
(in an expression or a host action's argument) is
`expression/unsupported-construct`, and so is a whole-map `<assign>` from
anything but another map variable whose type it fits, which copies it whole.
**The Interpreter, Rust and C11 run a map; no other backend generates one yet**
(docs/adr/0108, D10): `check` judges a document that declares one, the
Interpreter's lowering, Rust's and C11's hold it (below), and every other
backend's `generate` refuses it as `generate/unsupported-feature`, naming the type
and that record, until the step that lands the lane. A map whose value is a map, a
set, a list or a record that holds a list is run by the Interpreter, Rust and C11
(docs/adr/0108, D12; below).

**Reading a map.** `len(m)` is the number of entries, a `uint32` as a list's
length is; `has(m, k)` is `true` when `k` is one of its keys; `m[k]` is the
value at `k`, read as an element of a list is read by its index and standing
wherever a value of its type does, and `m[k].field` a field of a record value,
typed by its schema (a field the schema does not declare is refused). The key is
judged against `K` as a value assigned to a place of that type is: a value of
its kind for a number, a `bool`, a text or a byte string, and never a value of
an enum there; a variant or a place of the key's enum for an enum key; and, for
a record key, the name of a record of its schema (a record variable, the item or
key of a `<foreach>`, the payload, or a field that holds one). Anything else is
`expression/unsupported-construct` or `expression/type-mismatch`. A key that is
absent fails the read as an index outside a list does: `error.execution` is
raised and the block ends, so a guard asks `has(m, k)` first. A set holds no
value at a key: `s[k]` is `expression/unsupported-construct`, and `has(s, k)`
asks whether it holds `k`. The value of a map of records at a key is taken whole
only into a record variable of its schema, as an element taken whole is
(`<assign location="last" expr="faces[peer]"/>`), copied field by field with
its key read once for each, so the key may not name the record being written
(`last = byId[last.id]` is `scxml/static-datamodel-rule`). An entry is written
only by the statements below, through a place held at a key where the map is
itself held at a key (below): `<assign location="m[k]">` is refused.

**Writing a map: `<sce:put>` and `<sce:remove>`.** Three statements write a map
or a set, each naming it by `target` as `<sce:append>` names a list
(docs/adr/0108, D3 and D4):

```xml
<sce:put    target="faces" key="peer" expr="face" outcome="putResult"/>
<sce:remove target="faces" key="peer" outcome="removeResult"/>
<sce:clear  target="faces"/>
<sce:put    target="seen" key="_event.data.id"/>   <!-- a set: no expr -->
```

`<sce:put>` sets the value at `key` to `expr`, putting the key last when it is
absent and replacing its value where it stands when it is present. `key` is a
scalar expression for a key of a number, a `bool`, an enum, a text or a byte
string, and the name of a record for a record key; `expr` is a scalar expression
for such a value and the name of a record for a record value, as `<sce:append>`
takes a record. A put into a map names its value and a put into a set names
none. `<sce:remove>` removes the entry at `key`; an absent key is removed by
nothing. `<sce:clear>` empties a map or a set as it empties a list. `outcome`,
when written, names a variable of the standard enum
`sce:std/collection/put_outcome.scxml` (`inserted`, `replaced`, `full`) for a
put, or `sce:std/collection/remove_outcome.scxml` (`removed`, `absent`) for a
remove, imported as any enum is: the statement writes what it did there, and a
`full` put leaves the map as it was and raises nothing, so the document branches
on it and counts it. A put with no outcome that finds the map full raises
`error.execution` and ends the block, as an append to a full list does. A limit
the machine reads at run time is the document's own variable, tested before the
put (`len(faces) < maxSessions`), and the bound in the type, readable as
`_x.limits.<name>`, is how much the map can ever hold. A `target` that names no
map or set, an `expr` on a set's put or none on a map's, an `expr` on a remove,
and an `outcome` that names no variable of the statement's standard enum are
`scxml/static-datamodel-rule`, each naming what is accepted, and so is either
statement under any other data model.

**Iterating a map.** `<foreach array="faces" item="v" sce:key="k" index="i">`
walks a map variable in the order its keys were first put, or the order its
type names (below): `item` is each
value, `sce:key` (which may be left out) its key and `index`, which may be left
out, its position from 0, a `uint32` (docs/adr/0108, D5). Over a set `item` is
each key, and `sce:key` is refused, as it is over a list. The key is held to the
rules the item and the index keep (a name a variable's id may be, which no
backend reserves, not beginning `sce_`, meaning nothing in scope, apart from
the item's and the index's names), and is read and never written; a record key or value is a
closed record of its schema, read typed and handed whole as a loop's record item
is. The walk is of the map as it was when the loop began, as a list's is, so a
body that writes the map writes the machine's map and not the walk.
`sce:key` is refused under any other data model.
`sce-build/tests/fixtures/map/map_faces.scxml` writes every read, statement
and loop above, and
`sce-build/tests/a_map_variable_is_judged_by_the_checker_and_generated_by_the_lanes_that_lower_it.rs`
holds what is accepted and each refusal.

**A map walked in the order of its keys** (docs/adr/0207). A map's or a set's
type may name, after its value or its key, the order its keys are walked in:
`map<K, T, order:KeyBefore>[N]`, `set<K, order:KeyBefore>[N]`, at any depth a
map stands at. `KeyBefore` is the alias of an algorithm the document imports
that takes exactly two keys of `K` (a text's or a byte string's parameter
holding at least the key's bound, a record of the schema the key's record is),
returns `bool`, `true` exactly when its first key is walked before its second,
and declares no `may-fail` (D2); naming it is the document's use of the import.
Any other order is `validation/map-order-comparison`, judged where the type is
declared and naming the type, the alias and what does not fit. The comparison is
a strict total order whose ties are the key's equality (D3), and the order is
part of the type: a map is taken whole only into a place of its own order. Every
read and statement of a map is the same; a `<foreach>` over it walks its
entries in its order, and `index` is the position in that order (D4). A put of
an absent key puts it at its place in the order, a key put again keeps its
place, a remove leaves the rest in their order, and the comparison is called
only by a put of an absent key into a map with room for it. **The Interpreter
runs an ordered map** (D8, "Order of work", step 3): its library puts an absent
key at the place a binary search under the comparison finds, the lowered put
handing it the function the comparison is installed as
(`$SceStatic.mapPut(m, {key: K, order: $SceStatic.algorithms.<name>}, ...)`), and
`scenarios/static_map_key_order.json` holds it to a map walked highest key
first and a set walked lowest first: puts out of order, a replace, a remove and
a put again, a full map and the walk of each. **Rust generates one** (step 4):
the runtime's map takes its order as a type parameter after its storage
(`BoundedMap<K, V, N, S, O>`, `BoundedSet<K, N, S, O>`, the put order its
default), a put of an absent key finds its place by a binary search under the
comparison, and the positions stand where the slots' links to the entry before
stood, so a map of a named order is as large as one of the put order in every
storage. The machine declares one unit type for each order its maps name
(`<Machine><Alias>Order`), whose comparison calls the generated algorithm with
the two keys, a restored saved state puts each entry, so a saved array in any
order is walked in the map's, and the Rust driver replays the same scenario. A
comparison that builds a map of its own takes the seed of that map from its
caller (docs/adr/0108, D8), which a map has none to hand where it puts a key:
Rust refuses it by name as an order. **C11 generates one** (step 5):
`sce/forge/map.h` declares an ordered map by `SCE_MAP_ORDERED_DECLARE`,
`SCE_MAP_NESTED_ORDERED_DECLARE`, `SCE_MAP_HOLDING_ORDERED_DECLARE` (a map of
records that hold maps, docs/adr/0108, D13 item 2) and
`SCE_SET_ORDERED_DECLARE`, which take the comparison of two keys as the map
holds them, and keeps the sorted positions
where the slots' links to the entry before stood, in the map that holds its
arrays and in the lent one alike. The machine's type is named by the
comparison's own function after its bound
(`sce_static_map_<key>_<value>_<bound>_by_<comparison>_t`), so a map of one
order is no map of another, and the machine's header includes the comparison's
and declares, for each type of key it orders by it, the function the map
calls (`sce_static_order_<comparison>_<key>`). A map taken whole into a place
of its order links each entry after the one before it and calls no comparison,
a restored saved state puts each entry, the C11 driver replays the same
scenario, and a comparison that takes its caller's seed is refused by name as
on Rust. `check` judges an ordered map on every route, and every other
backend's `generate` refuses it as `generate/unsupported-feature`, naming the
type and that record, until its own step: the C++ suite lists the scenario as
not yet lowered, and the
other drivers name no scenario they do not replay. **An algorithm holds one**
(D6, step 7): a parameter, a local and a return name the order by the
algorithm's own import of the comparison, which is that import's use, and each
is judged where the slot is declared by the rule a statechart's variable is
held to, under the same code. A statechart lends an ordered map only to a slot
of its order and takes one an algorithm returns only into a variable of it,
and the two orders are one when both name one comparison document, under
whatever alias each document imports it: any other pair, a map in put order on
one side among them, is refused as the map lent or returned that the variable
does not hold, the slot's order named by the statechart's alias of the
document, and a comparison the statechart does not import is refused naming
it. The Interpreter lowers an algorithm's put into such a map with the
function the algorithm's own import is installed as, and
`scenarios/static_map_key_order_lent.json` holds it to a map an algorithm
writes in place, a map one returns in another order than the one it is lent,
and a set one builds for itself. Rust generates such an algorithm
(`codegen_matrix::ALGORITHM_MAP_ORDER_BACKENDS`) and replays that scenario: its
function is generic over the order of a map it is lent and of the destination
it writes, each an order of the map's key, since the caller's map is of the
type the caller names the comparison by; a map the body builds is walked in a
unit type the algorithm's own unit declares, `<Algorithm><Alias>Order`, whose
comparison calls the algorithm the document imports under the alias, and the
unit declares that type for every order its maps name. An order whose
comparison takes its caller's seed is refused there by name, as a machine
refuses it. C11 generates one too and replays the scenario: a map it is lent
and the destination of a map it returns are reached through the address of the
caller's map, whose layout carries its comparison, so nothing of the order
stands in the function's signature; a map the body builds is held in the type
a machine names for a map of the same parts, bound and comparison,
`sce_static_set_<key>_<bound>_by_<comparison>_t`, which the algorithm's header
declares over the function its own import of the comparison is called by, under
the guards a machine's header declares the same type by; and an order whose
comparison takes its caller's seed is refused by name. A lane that lowers an
algorithm's map and is not listed refuses such an algorithm where it renders
it, and a statechart's call that lends such a map or takes one back where it
lowers it, as `generate/unsupported-feature` naming that step.
**In a generic** (docs/adr/0166) the order may be an algorithm parameter,
`set<$K, order:before>`. Naming it so is a use of the parameter, and the check
once holds the signature the parameter declares to a comparison of the key
where the generic is read: two parameters of the key's type, a `bool`
answered, no may-fail, and a stated bound that holds the key's. Each instance
imports the parameter's argument under the parameter's name, and an argument
fits the declared signature, so the order of every instance is a comparison of
its key. An order of a generic that names neither an algorithm parameter nor
an algorithm the generic imports is refused where the generic is read, under
the same code; the fit of an algorithm the generic imports is judged at each
instance, where its imports are read. A type argument that holds an ordered
map names the comparison by the importer's alias of it, as it names a record:
the instance imports that document under an alias of its own, and its identity
holds the comparison by its document, so two aliases of one comparison name
one instance and another comparison names another
(`type-param/argument-outside-class` where the alias names no algorithm).
The order is
written `order:` and an alias and nothing else; any other text after a map's
value or a set's key is refused where the type is read, as text of no type.
`sce-build/tests/a_map_order_names_a_comparison_judged_where_the_type_is_declared.rs`
holds what is accepted and each refusal.

**A map of a map, a list or a record that holds a list** (docs/adr/0108, D12).
`map<K, map<K2, V>[B2]>[B]`, `map<K, set<K2>[B2]>[B]`, `map<K, list<T>[B2]>[B]` (`T`
a number, a `bool` or a record) and `map<K, record:R>[B]` whose `R` holds a list
are judged as every map is, at any depth of a map held at a key. A statement's
`target` is then a place: the map variable followed by `[key]` steps and, where a
step reaches a record, `.field` steps (`<sce:put target="m[k]" key="k2" expr="v"/>`,
`<sce:remove target="m[k]" key="k2"/>`, `<sce:append target="m[k]" expr="e"/>`,
`<sce:append target="m[k].tags" expr="e"/>`, `<sce:clear target="m[k]"/>`). Each key
is judged as a key of the map it keys, is evaluated once before anything is written,
and may not read the variable written; a list has no index step in a target, so a map
held inside a list stays refused; a set's key carries no value to write through; and
a step that reaches a value of one entry is no map, list or set a statement writes
(each `scxml/static-datamodel-rule`). A write through the place changes the value
inside the outer entry where it stands, whole or not at all: a key that is absent
raises `error.execution` (`out-of-range`) and ends the block, and nothing is created
at it, so a document puts the entry first, guarded by `has(m, k)`.
`<sce:put target="m" key="k"/>` with no `expr`, where the value is a map, a set or a
list, puts the empty value, and replaces a present key's value with it where it
stands; an `expr` names a variable of exactly the value's type, copied whole. The
outcome of a put or a remove through a place is the inner map's: `full` says the
inner map is full. Reads compose by the type: `m[k][k2]`, `has(m[k], k2)`,
`len(m[k])`, `m[k].tags[i]`, and `<foreach array="m[k]">`, which walks the value held
at the key, a body that writes the variable along any path writing the variable and
not the walk. A map, a set or a list held at a key is no operand, and is taken whole
only into a variable of exactly its type, as is a loop's item bound to one
(`expression/unsupported-construct`). The Interpreter holds the value as the nested
array it is, the saved form `[[k, [[k2, v], ...]], ...]`, `[[k, [e1, e2]], ...]` and
`[[k, {..., "tags": [...]}], ...]`; each write through a place is a `<script>` that
writes the variable again, the library's `mapUpdate` copying the path to the root
and failing a key that is absent before anything is written; and a read of a map
held at a key is resolved by the place the author wrote before its parts are lowered,
so `m[k][k2]` is a `mapGet` of a `mapGet`. A list held at a key taken whole into a
list variable is judged and has no Interpreter lowering of the copy yet, refused by
name as every list read through an index is. The scenarios `static_map_nested.json`
(a put, a remove, `len`, `has` and a read through the place, a full inner map, a walk
of it, and a key that is absent), `static_map_list.json` (an append through the
place to a full list, `len`, a walk and a clear) and `static_map_record_list.json`
(an append to `rows[1].tags`, the record variable put left as it was) run on the
Interpreter, on C11 and on Rust; every other backend refuses a map, and the C++
suite lists them as not yet lowered. A C11 machine holds each value where the outer
map holds it: a map of maps or of sets is declared by `SCE_MAP_NESTED_DECLARE` over
the inner map's type, which starts each inner map under the seed drawn from the
outer one's, a list in the type a list variable of it is held in, and a record that
holds a list in the machine's own record (rule 9). A write through a place reaches
the value with `sce_map_value_mut`, each key read once into a local of its map's key
type; a put that names no value makes the empty one with `_put_entry`, and one that
names a variable copies it into the entry, a map by its type's `_assign`; a read of
`m[k]` is the outer map's lookup, so `m[k][k2]` fails for either key that is absent;
a walk of a place held at a key reads it once before the loop and binds a list, a map
or a record that holds one where the map holds it; and the saved form reads each
value into the entry it makes, no value of a bound passing through a frame. Rust
holds the value at a key in the runtime's map of the inner type, a list variable's
type, or the machine's own record for a record that holds a list (rule 9). A write
through a place reads each key, its own key and its value first, and then writes the
value where the outer map holds it, lent by `portable::map::value_mut`, so no outer
map is copied out and put back; a read of a map, a set or a list held at a key lends
it (`portable::map::value`); a loop over one binds the place once, in an `if let`
that raises `error.execution` and ends the block for a key that is absent; and the
empty inner map a put that names no value puts is keyed by the seed the outer map
draws for what it holds (`BoundedMap::inner_seed`, drawn under the ordinal C11's
`SCE_MAP_SEED_INNER_ORDINAL` names). A restored inner map hashes under a seed of its
own, as every map a Rust machine restores does. On both lanes a map whose value is a
map or a set is taken whole only from a map of exactly its type, and a list held at a
key holds numbers, `bool`s or records.
`linkstate_interest.json`, the table a router keeps by key expression and by peer,
holds the keys it empties in a list of texts (**A list of texts**, above), which the
Interpreter, Rust and C11 hold, and runs on those three.

**The Interpreter's map.** `sce-codegen lower` holds a map or a set as the
array of its entries in the order their keys were first put, each `[key,
value]` of a map and the key itself of a set: the form a saved state writes it
in (docs/adr/0108, D8), and the form a scenario states it in. The Interpreter's
data model carries a value across its script boundary as plain data, so an array
is what it keeps whole, as it keeps a list; a JavaScript `Map` would arrive empty.
Two keys are one key exactly when their canonical texts are one text (the
library's `keyText`): an integer is written by its digits whatever its width, a
`bool`, an enum's variant, a text and a byte string each by a tag and a body
whose end the body says (a text and a byte string by their length before their
units, so `[0x01]` and `[0x01, 0x00]` are two keys, and a separator inside a
text is no separator), and a record by its fields' texts in the order its schema
declares them. A read finds its key through a JavaScript `Map` from that text to the
entry's position, which the library keeps beside each array and never in it.
As a list is, the array is never changed in place: a `<sce:put>` and a
`<sce:remove>` that name no outcome are an `<assign>` of the whole map, a full
map's put failing as the assignment does (`error.execution`, the block ended), and
one that names an outcome is a `<script>` that writes the map and the outcome
together from the one call that computed both; `<sce:clear>` assigns the empty
array, and a map taken whole into another is the array itself. `m[k]` is the
library's `mapGet`, which fails a key that is absent as an index outside a list
fails, and `has(m, k)` its `mapHas`. A `<foreach>` over a map is the
Interpreter's own over the array as it stood when the loop began, its item bound
to each entry and read in the body as the entry's value, `sce:key` as its key,
and the attribute taken off the lowered loop. The scenarios
`static_map.json` (reads, a remove with and without an outcome, `<sce:clear>`, a
key that is absent), `static_map_full.json` (`full` as a value, and
`error.execution` for the same put with no outcome), `static_map_record.json` (a
record value, its fields, and a copy of it taken whole), `static_map_composite_key.json`
(a key of two `uint64` halves, kept apart when they are swapped),
`static_set.json` and `static_map_order.json` (a key put again keeps its place, a
key removed and put again goes last, and a walk meets the entries in that order)
run on the Interpreter, on Rust and on C11. The other generated backends refuse
their machines by name and replay none of them yet: the C++ suite lists them as
not yet lowered, and the other drivers name no scenario they do not replay.

**Rust's map.** A Rust machine holds a map in the runtime's
`BoundedMap<K, V, N>` and a set in its `BoundedSet<K, N>` (`sce_rust_runtime`,
from `sce-portable-bytes`), each key and value in the type a variable of its
type is held in, but a record and an enum, which are held in the type their
unit declares (docs/adr/0108, D6 item 4), a put crossing the machine's value
into it through `<Type>ToDocument` and a read of an entry crossing back through
`<Type>FromDocument`, field by field as a call's adapter crosses one. The unit
holds a text and a byte string the schema bounds in the types the machine holds
them in, `SceString<N>` and `SceBytes<N>` of the field's bound, so each crosses
as it is, and a record whose fields are keys, a byte string among them, is a key
of the map in its unit's type. The map is
(docs/adr/0108, D8) an array of `N` entry slots with a free
list, a doubly linked order through them, which is the order a walk, the saved
form and the snapshot follow, and an open-addressing index of twice the bound
with tombstones, so no put or remove moves an entry. A machine's map is kept in
the runtime's default storage: with `std` the slots and the index grow as the map
fills, up to the bound; without it they are inline, the bound reserved. The
storage is a parameter of the type, not a feature of the build
(`BoundedMap<K, V, N, S>`, `S` the runtime's `Inline`, `Heap`, `Linear`, `Lent`
or `LentIndexed`, docs/adr/0108, D4 "Storage"), so a host keeps a map of its own
inline, never allocating, beside a machine's map that grows; a host's map of a
small bound in `Linear` storage keeps its slots inline and no index, a lookup
comparing the key with each key the map holds, at most `N` of them, so it hashes
no key and reads no seed to find one, and answers, orders, saves and compares as
an `Inline` map does. A host's map in `Lent` or `LentIndexed` storage keeps its
slots, and the second the cells of its index too, in runs of memory the host
lends for the map's life (`BoundedMap::over`, docs/adr/0154, D1): its limit is
the run's length, at most `N` and refused past it, a put of an absent key at the
limit answers `full`, and the map value holds no slot, so a map lent none costs a
few words whatever its bound; lent `N` slots, it answers, orders, saves and
compares as an `Inline` map does. Each entry stays in its slot until it is
removed, and of a map in those two storages a host reads it as a `MapSlot`
(`put_slot`, `slot_of`, `MapCursor::slot`, `at_slot`), a number below the
limit and a generation that moves each time the slot is freed, so a number kept
for a removed entry reads nothing (docs/adr/0154, D2); the other storages keep
no generation and name no slot, their slots no larger for it, and a document
sees no slot. Amended by: ADR 0154 (accepted 2026-12-05): `MapSlot` is SCE's
one generational index, `SlotIndex`, a buffer pool's too: its number, a word
that is always zero and a 64-bit generation, 16 bytes laid out alike on every
target, and a slot whose generation would reach `SlotIndex::RETIRED` is
retired as it is freed, never taken again and counted as taken toward the
limit, so no slot is named twice by one generation. A key is a fixed sequence
of atoms (the runtime's `MapKey`,
`atoms` and `atom`, docs/adr/0108 D1 as amended 2026-11-28: an integer whatever
its width, an enum by its declared number, a `bool`, a text and a byte string by
their bytes, a record by its fields' atoms in order), compared atom by atom, and
the index hashes the atoms' canonical bytes (an integer as the 16 bytes of its
value, a `bool` as one, a text and a byte string by their length and their
bytes) with SipHash-1-3 under a
128-bit seed for each map, drawn from the operating system through `std`'s
`RandomState` where the machine is built, and handed to the machine's
constructor by its host without `std` (a host with no entropy hands a fixed
seed, and its maps can then be flooded by a peer that knows it). The seed shows
in nothing a document or a host reads. A key is found by any value that has
its atoms, so a literal, a narrower value, a text slice and a payload taken whole
each find their key. `len(m)`, `has(m, k)`, `m[k]` and `m[k].field` are calls of
the runtime's `portable::map` functions, the value at a key read through
`found`, which fails a key that is absent as an index outside a list fails; a
field is read where the map holds the value and no more of it is copied.
`<sce:put>` and `<sce:remove>` are the map's own `put` and `remove`, which answer
the outcome the statement writes as the variant of the same name, and fail a
full map's put that names none. A `<foreach>` walks the map's positions in a
loop of its own: over the map itself where nothing in its body writes the map,
and over a copy taken where the loop begins where something does (docs/adr/0108,
D6, item 3); each turn binds a number, a `bool`, an enum and a record that owns
no buffer by copy, and a text, a byte string and a record that owns one lent
where the map holds it, or cloned where a statement of the body (a `<send>`, a
host action, a `<cancel>`, a lift, a render) takes the machine whole while the
entry would be lent. The saved form and the scenarios' are the Interpreter's
array of entries, each key and value in the form its type has in a saved state,
a byte string as its Latin-1 text as a byte-string variable is; a restore
refuses a map of more entries than its bound or with a key twice, as a saved
list past its bound is refused. The snapshot lends the map whole, a
`BoundedMap` the host walks in order and reads by `get`.

**C11's map.** A C11 machine holds a map in the type `sce/forge/map.h`'s
`SCE_MAP_DECLARE` declares for its key, its value and its bound, and a set in
the one `SCE_SET_DECLARE` declares, each named by its parts and its bound as a
list is (`sce_static_map_uint32_int32_3_t`), so two variables of one shape hold
one type, whichever machine of a program declares it. A record key or value is
held in the type its schema's unit declares, `<Schema>Payload_t`, the type an
algorithm's slot holds it in (docs/adr/0108, D6 item 4), and the machine's
header includes that unit's header whether or not the machine calls an
algorithm; an enum's is its document's type, which the machine's alias names;
every other key and value is held in the type a variable of its type is held
in. A record crosses one entry at a time: `<sce:put>` builds the unit's record
from the record the machine holds by a function of the machine's
(`<machine>_record_<alias>_to_unit`), field by field as a call's record argument
is built, and puts the item or the key of a walk as it is; the value at a key
read whole, and the item or the key of a walk read whole, is the machine's own
record built from the unit's by the function back
(`<machine>_record_<alias>_of_unit`), as a call's record answer is; and a
field of either (`m[k].f`, `item.f`) is read where the map holds it. A record
key the machine holds in its own record is looked up by that record's
feed, which writes the bytes the unit's does. The algorithm is Rust's
(docs/adr/0108, D8): `N` entry slots with a free list,
a doubly linked order through them, and an open-addressing index of exactly
twice the bound with tombstones, so no put or remove moves an entry; the map is
the machine's own storage, the bound reserved (D4, "Storage"), and nothing is
allocated. A host's map may instead keep its slots in runs the host lends for
the map's life (docs/adr/0154, as accepted 2026-12-05): the map type declares
beside it `<map>_lent_t`, made by `<map>_init_over` over a run of
`<map>_lent_slot_t` and no index, a lookup comparing the key with each key the
map holds and hashing none, or by `<map>_init_over_indexed` with a run of index
cells too, twice the slots; its limit is the slots it is lent (`sce_map_limit`),
at most the bound, a limit past it, a short run or short cells refused
(`false`), and a put of an absent key at the limit answers `full`. Each entry
stays in its slot until it is removed, and a host reads it as `sce_map_slot_t`,
the C runtime's `sce_slot_index_t` (`sce/slot_index.h`), the bytes of Rust's
`SlotIndex` (`sce_map_put_slot`, `sce_map_slot_of`, `sce_map_slot_at`,
`sce_map_at_slot`); a remove and a clear move a lent slot's 64-bit generation on
and retire the slot that would reach `SCE_SLOT_GENERATION_RETIRED`. A generated
algorithm takes a lent map as any other, through its core, and a walk's copy of
one is kept in the map of its type that holds its own arrays.
The index hashes a key's canonical bytes, as Rust's does (an integer
as the 16 bytes of the 128-bit integer it is whatever its width, a `bool` as one,
a value of an enum as the unsigned number its constant carries, a text and a byte
string by their length and their bytes, a record by its fields in the order its
schema declares them), with SipHash-1-3 under a 128-bit seed for each map. C11
has no entropy source of its own, so every start of a machine that holds a map
(each `_init*`, `_init_at` and `_restore`) takes `sce_map_seed_t map_seed` as
its last argument, and the machine starts each map under a seed drawn from it in
declaration order; the generated header says that a fixed seed leaves the maps
open to a peer that knows it. A machine that starts a child that holds a map
takes a seed too, though it holds none itself, keeps it, and hands each child a
seed derived from it and the invoke's id (`sce_map_seed_of_child`, apart from
every seed of its own maps); a test component's runner hands a fixed seed it
states.
`len(m)`, `has(m, k)` and `m[k]` are the header's `sce_map_count`,
`sce_map_holds` and `sce_map_lookup`, each handed the map's address, a probe of
the key and the function that writes the probe's canonical bytes, so a value of
another width, a text and the payload taken whole each find their key; the value
at a key is read where the map holds it, and a key that is absent fails the read
`out-of-range` as an index outside a list does. `<sce:put>` and `<sce:remove>`
compute the key and the value first and then call the map type's own `put` and
`remove`, which answer the outcome the statement writes as the variant of the
same name, and fail a full map's put that names none. A `<foreach>` walks the
map's positions in its order, over the map itself where nothing in its body
writes the map and over a copy in the machine's `scratch` at the loop's depth
where something does (docs/adr/0108, D6 item 3; docs/adr/0082), binding each
item and key by copy and a text as the text of its buffer. A whole-map
`<assign>` puts the entries of one into the other's storage under its own seed.
No frame of the machine grows with a map's bound
(`no_c11_frame_grows_with_a_map_bound`). The saved form is the Interpreter's array
of entries, a byte string as its Latin-1 text; a restore refuses a map of more
entries than its bound or with a key twice. A judge that keeps nothing puts each
map's entries into a check map, the machine's scratch for `_restore` and the
host's `_saved_check_t` for `_judge`, so it finds a key held twice in one pass. A
record key or value is read at the revision its schema was saved at: the saved
shape names the map a holder of the record at each part of its entries that is
one. A host reads a published map through the type's
view `{entries, first, len}`: the array of its slots, the position of its first
entry (0 for none) and how many it holds, the entry at position `p` being
`entries[p - 1]` and its `links.next` the position of the entry after it, each
key and value of the type the map holds it in.

**A graph over a machine's tables: `<sce:graph>`** (docs/adr/0165, D1 to D3, D6
and D7). A graph is a name for the relation the build reads off two tables a
statechart already holds. It is no kind and no value: it has no storage, no
saved form and no place in the snapshot, and no expression reads it. Five
statements read it and write variables the document names:

```xml
<sce:graph id="net" nodes="routers" edges="links" tail="row.a" head="row.b"
           weight="row.weight"/>
...
<transition event="topology.changed">
  <sce:prune graph="net" roots="origin" removed="dropped"/>
  <sce:shortest-paths graph="net" roots="origin" distance="cost" parent="up"
                      first="hop" via="through"/>
</transition>
```

`<sce:graph>` is a child of `<scxml>`, and its `id` is one word (a letter or
`_`, then letters, digits or `_`) no other graph of the document has
(`graph/duplicate-graph`). `nodes` names a map or a set variable, whose keys
are the vertices, of the key type `K`; `edges` names a map or a set variable,
each of whose entries is one arc (`graph/table-not-map` for anything else).
`tail` and `head` are expressions over an entry of `edges`, of the type `K`,
which read its key as `key` and a map's value as `row`
(`graph/endpoint-type-mismatch`); a vertex that is a record is taken by its
name, as a map takes a record key ("Reading a map", above). `weight`, which
may be left out, is an expression over the entry of an unsigned integer type
(`graph/weight-not-unsigned-integer`). Each of the three is proven total where
the document is read (`graph/expression-may-fail`), since a statement that
failed halfway would leave a result half written. `symmetric="true"` reads each
entry as two arcs, one each way, of the same key and weight, and a loop as one.
`nodes` and `edges` may name one map: each entry is then a vertex and the arc
its `tail` and `head` give, as a map of parent pointers is. The graph is the
vertices and the arcs whose tail and head are both vertices: an entry with an
end that is no key of `nodes` is no arc. Two entries may give arcs of one tail
and head, told apart by their keys.

| Statement | Writes |
|---|---|
| `<sce:reach graph roots reached/>` | `reached`, a `set<K>`: the vertices a walk from the roots reaches |
| `<sce:breadth-first graph roots hops? parent? first? via?/>` | `hops`, a `map<K, uint32>`, the fewest arcs to each vertex reached; `parent` and `first`, each a `map<K, K>`; `via`, a `map<K, K_E>` |
| `<sce:shortest-paths graph roots distance? parent? first? via?/>` | `distance`, a `map<K, uint64>`, the least weight of a path to each vertex reached; `parent`, `first` and `via` as above |
| `<sce:topological-order graph roots? rank? cycle? outcome?/>` | `rank`, a `map<K, uint32>`, each vertex taken and its place in the order; `cycle`, a `list<K>`; `outcome`, a value of `sce:std/graph/order_outcome.scxml` (`acyclic`, `cyclic`) |
| `<sce:prune graph roots removed?/>` | the graph's two tables, in place; `removed`, a `uint32`, the count of the vertices it removed |

`K_E` is the type of an entry's key of `edges`. `roots` is an expression whose
value is a vertex, or the name of a `set<K>` variable
(`graph/roots-type-mismatch`); a root that is no key of `nodes` is no root, and
only `<sce:topological-order>` may leave `roots` out, to order every vertex.
The answer is a function of the tables' contents alone, whatever order their
entries were put in:

- A path's label is the sum of its arcs' weights and then the count of its
  arcs, so of two paths of one weight the one of fewer arcs is the lesser;
  `<sce:breadth-first>` reads every weight as zero. A vertex's arc in the tree
  is, among the arcs that give it its least label, the arc of the least tail
  and then of the least key of its entry: its `parent` is that arc's tail, its
  `via` that arc's key, and its `first` the vertex after the root on the walk
  of parents to it. A root has a label of zero and no parent, first or via.
  Keys are compared by the one comparison of docs/adr/0151, D2.
- A topological order takes, each time, the least vertex that has no arc from
  a vertex not yet taken. Where a cycle leaves some vertices without a place,
  `cycle` is a cycle among them, written from its least vertex in the
  direction of its arcs, and `outcome` is `cyclic`; otherwise `cycle` is empty.
- `<sce:prune>` leaves in `nodes` the vertices its roots reach and in `edges`
  the entries whose tail and head both remain, in the order they were put.
  Where one table is both, an entry is kept exactly when its key is reached.
  With no root among the vertices it empties both tables.

Each result is written whole when the statement ends: the variable is emptied
and every entry put into it in the ascending order of its keys, so its walk and
its saved form are functions of the graph too. A table, a set of roots or a
result whose type names an order ("A map walked in the order of its keys",
above) is taken as one that names none: the order a table walks its entries in
decides no answer, and a result that names an order is walked in that order,
each entry placed by its comparison as it is put (docs/adr/0165, "A table or a
result whose type names its order"). A statement cannot fail, raises
no `error.execution` and holds no error path (docs/adr/0133, D1), because the
build proves what it needs where the document is read, each by a code of its
own: a statement names a graph of the document (`graph/unknown-graph`) and at
least one result (`graph/no-result`); a result is a variable of the document
named whole, no place inside one and no name a `<foreach>` binds
(`graph/result-target`), of the type the table above says
(`graph/result-type-mismatch`), whose bound is at least that of `nodes`
(`graph/result-bound-below-nodes`), and is none of the graph's tables, no
variable its roots or the graph's expressions read, and named once
(`graph/result-aliases-input`); `<sce:shortest-paths>`
reads a graph that declares a `weight` (`graph/unweighted`); and a `distance`
stays within a `uint64`, the bound of `nodes` less one times the largest
weight the build proves (`graph/label-may-overflow`). A statement stands
wherever executable content does, a `<foreach>` included: a tree for each root
is a `<sce:shortest-paths>` inside a `<foreach>` over the roots. It is a writer
of every result it names, and `<sce:prune>` of its graph's two tables, so a
`<foreach>` over a map a statement in its body writes walks a copy
(docs/adr/0108, D6), and a view the machine holds over a result
(docs/adr/0151, D9) is built again from the result once the statement has
written it. The declaration and the statements are refused under any other
data model (`scxml/static-datamodel-rule`).

**Rust runs a graph; every other backend and the Interpreter refuse it by
name** (docs/adr/0165, D7): `check` judges a document that declares one on
every lane, Rust's `generate` lowers each statement to the library of the forge
runtime (`sce_forge_runtime::graph`), natively, on `wasm32-unknown-unknown`
and in a `no_std` build with no allocator, and every other backend's
`generate` and the Interpreter's lowering refuse it as
`generate/unsupported-feature`, naming the element. A machine keeps one working
storage for its graphs, made for the widest of them from the bounds of their
tables and never saved: a restored machine answers as the machine that was
never saved does. `sce-build/tests/fixtures/graph_machine/router_table.scxml`
writes every statement above, `router_nearest.scxml` beside it holds a view
over a result, `sce-build/tests/a_graph_is_declared_over_a_machines_tables.rs`
holds what is accepted and each refusal, and
`backends/rust/scenarios/tests/graph.rs` holds what the machines answer.

**An algorithm's map slot.** An algorithm takes a `map<K, T>` or `set<K>` slot,
a parameter that is a view of its argument and states no bound
(`<sce:param name="faces" type="map&lt;record:Zid, record:Face&gt;"/>`), and may
declare a map local and a map return, each of which states its bound
(docs/adr/0108, D5). A key and a value are held as every slot holds them, so a
map inside a map, a list or an optional value is refused by name. The body reads a
map slot with `len(m)`, `has(m, k)` and `m[k]`, judged as a statechart's map is
read (Reading a map, above), walks it with
`<sce:foreach in="faces" item="v" key="k">` in the order its keys were first put
(over a set the item is each key, and `key` is refused, as it is over any other
source), and writes a local, or a parameter declared `inout="true"`, with the
`<sce:put>`, `<sce:remove>` and `<sce:clear>` above, the same outcomes named by a
local of the standard enum. A statement of a map whose `target` names no map or
set local or `inout` parameter, a put into a map with no `expr` or into a set
with one, a remove with an `expr`, and an `outcome` that names no local of its
statement's standard enum are `validation/attribute-rule-violated`, and a write
of a parameter not declared `inout` is `algorithm/lvalue-unsupported`. `inout`
stands only on a map or a set parameter, and only on an algorithm that does not
declare `may-fail` (D6 item 2): one that does is refused as
`algorithm/inout-on-may-fail`, since a failure would leave the map half written,
and in one that does not every put names an `outcome`, since a put with none
fails on a full map. A read `m[k]` in such an algorithm is proven inside the map
where a guard holds `has(m, k)` and nothing between writes the map or the key, as
an index is proven below a length; any other is an operation the analysis cannot
prove (`algorithm/undeclared-integer-failure`). A map return declares `may-fail`
(`validation/attribute-rule-violated` otherwise). The document is judged alike
wherever it is read. The Interpreter's lowering holds an algorithm's map
("Order of work", step 7) as it holds a statechart's, the array of its entries
never changed in place: a parameter lent to be read is the caller's array, and
one declared `inout` arrives in a holder `{map, capacity}` the function reads
the array out of, holds each put to the capacity, the bound of the caller's
variable, and leaves the array it ends with in, however it returns. Rust and
C11 hold an algorithm's map in the type a machine's variable of the same parts
is held in, a record in the type its unit declares and a value of an enum in
its document's type (D6 item 4), and lend it where the caller holds it, never
copied and never crossed. Rust names `BoundedMap<K, V, N, S>` or
`BoundedSet<K, N, S>` through `sce_portable_bytes`, and a parameter, generic over
the bound its caller's variable states and the storage the caller keeps it in
(`const N0: usize`, `S0: MapStorage`), takes the map `&` to be read or `&mut`
where it is `inout`. A map the body returns is written into the caller's
destination, generic over its storage too (`SR`), and a map the body builds for
itself, and the copy a walk that writes its map takes (`to_owned_storage`), is
kept in the owned storage of the map its seed is drawn from
(`<S0 as MapStorage>::Owned`, docs/adr/0154, D3): the map's own storage where it
holds its slots, so a caller that lends an inline map has nothing allocated for
it, and the storage that holds its slots in the value where the caller's host
lends them (`Linear` for `Lent`, `Inline` for `LentIndexed`). C11 lends the address of the caller's
storage, the core every map type of `sce/forge/map.h` begins with
(`const sce_map_core_t *` for a slot read, `sce_map_core_t *` for one declared
`inout`), which views a map of any bound, a value read as the type the
algorithm names for it. `len(m)`, `has(m, k)` and `m[k]` are the runtime's reads
(`sce_portable_bytes::map`, the header's functions); in an algorithm that does
not declare `may-fail` a value at a key, proven held, records no failure (Rust
reads it by `held` and `held_cloned`, which panic on a key that is absent as a
proven index read past a list does). `<sce:put>`, `<sce:remove>` and
`<sce:clear>` write the map where it stands, an `outcome` taking the standard
enum's variant of the same name as what the runtime answered, and a put with no
outcome fails `capacity-exceeded` on a full map. `<sce:foreach in item key>`
walks the map's positions, over the map itself where nothing in its body writes
the map and over a copy taken where it begins where something does (D6 item 3),
binding one entry at a time: Rust a number and a `bool` by copy and any other
part by a clone, C11 a copy of the entry, a text as its buffer's text and a byte
string as a view of its buffer. A map return is built in the caller's
destination, a parameter after the declared ones, as a list return is, emptied
where the returned local is declared, and the call answers whether it built it
(Rust `Result<(), AlgorithmError>` and `&mut` the map of the local's bound; C11
`bool`, the address of a map of the caller's bound and seed handed with the
caller's failure record). Rust holds every other map local, and the copy a
writing walk takes, in its frame. No C11 frame holds a map's bound
(docs/adr/0082): every other map local, and the copy a writing walk takes, is a
member of the struct `<symbol>_maps_t` the algorithm declares, which the caller
holds and hands by its address after the arguments; the copy of a map the
caller lends or takes back is storage the caller hands for it, a machine's map
of the largest bound it could lend, and a machine holds this storage in its
`scratch`, beside the rest of a call's. A local of the algorithm's own is keyed
under a seed derived from the seed of a map the algorithm is lent or returns
(D8), on Rust by its number among such locals, on C11 under its name
(`sce_map_seed_of_child`). An algorithm that has neither takes its caller's
seed instead where it builds a map or calls an algorithm that takes one, which
is decided over the algorithms its calls reach as a whole (the least fixed
point: a callee is answered before its caller, and a cycle of calls adds no
map none of its algorithms builds). It takes the seed as a parameter after the
declared ones and before the storage of its maps and any destination (Rust
`sce_map_seed: MapSeed`, C11 `sce_map_seed_t sce_seed_`). A machine that calls
one hands it the seed it keeps for it, whether or not it holds a map: Rust a
seed drawn from the seed of its maps where it is built (`sce_algorithm_seed`),
C11 the seed it was started with, which such a machine takes at every start as
one that holds a map does. An algorithm that calls one hands it a seed derived
from its own, Rust by its number after its locals', C11 under the callee's
alias, and on C11 the struct of the callee's own maps, a member of its own, after
it. On Rust a text or a byte string key or value is
held in `SceString<N>` or `SceBytes<N>`, `N` the bound the slot's type states
inside it or, for a parameter that states none, the caller's, a further bound
the function is generic over (`K0`, `V0`); a put builds one from a walk's item
or key or a record's text field by a widening the compiler judges, from a
string literal by a construction it judges, and from any other value, in a body
that declares `may-fail`, by a copy that fails `capacity-exceeded` past the
bound (refused by name in any other body). A generated
backend that does not lower one yet refuses such an algorithm as
`generate/unsupported-feature`, naming the slot and that record, before any
statement of its body is lowered, and a statechart lends one a map by name, as
the next paragraph says. `sce-build/tests/fixtures/static_datamodel/algorithm_take_generation.scxml`
keeps each peer's latest generation in an `inout` map keyed by a record of two
`uint64` halves and answers a union of `taken`, `duplicate` (the last generation)
and `no_room`, and
`sce-build/tests/a_map_variable_is_judged_by_the_checker_and_generated_by_the_lanes_that_lower_it.rs`
holds what is accepted and each refusal.

**Calling an algorithm that writes a map in place: `<sce:call>`.** A statechart
lends an algorithm a map or set variable by its name, whole: the parameter is a
view of it, or, where the algorithm declares it `inout`, the map itself
(docs/adr/0108, D6 items 1, 2 and 4). An algorithm that writes a map in place is
called by a statement, never in an expression, since an expression has no effect:

```xml
<sce:call expr="TakeGeneration(resets, _event.data, generation)" location="took"/>
<sce:call expr="Forget(resets)"/>
```

`expr` is one call, written whole, of an algorithm the document imports that
writes a map in place. Each argument it writes in place is the name of a map or
set variable whose key and value are the parameter's types, whatever bound the
variable states; it is not the map a `<foreach>` around the call walks, and no
map is named twice in one call. `location`, when written, takes what the
algorithm returns by the rule an `<assign>` of that value follows (a number into
a variable it fits, a record or a union whole into a variable of the same
document); a call with no `location` drops the value, and a `location` on an
algorithm that returns nothing is refused. A call of such an algorithm in any
expression (an `<assign>`'s value, a condition, a `<param>`) is refused. Each of
these is `scxml/static-datamodel-rule`, and what the `<assign>` rule refuses is
refused in its words. The writes to the map and the store into `location`
happen together when the call returns, and nothing between them can fail, so the
statement raises nothing. The grammar declares one `<sce:call>` for this
statement and for an algorithm body's `<sce:call target args>`, and each reader
refuses the other's attributes. The `location` names a variable: a part of one
is refused as `generate/unsupported-feature` where the call is lowered. The
Interpreter lowers the call ("Order of work", step 7): a `<script>` that lends
each map written in place in a holder carrying its variable's bound, makes the
call, and then writes each variable from its holder and the answer into
`location`, all once the call has returned. Rust and C11 lower the call as a
call of the machine's adapter, each map lent where the machine holds it (Rust
`&mut` its variable to be written and `&` it to be read, the adapter generic
over each map's bound; C11 the address of the machine's own storage), which the
adapter hands on as it is: the algorithm writes the map where the machine holds
it, so nothing is written back, the adapter crosses only the call's records,
enums and union, and the statement stores the answer into `location` as an
`<assign>` of it does. A generated lane that lends no algorithm a map yet
refuses the document as `generate/unsupported-feature`,
naming that record.
`sce-build/tests/fixtures/static_datamodel/static_map_take.scxml` hands
`algorithm_take_generation.scxml` its table and branches on the union it
answers, `scenarios/static_map_take.json` replays it through a full table, and
`sce-build/tests/a_call_that_writes_a_map_in_place_is_a_statement_the_checker_judges.rs`
holds what is accepted and each refusal.

**Taking a map an algorithm returns.** A map variable takes the map or set an
imported algorithm returns whole, by an `<assign>` whose `expr` is the call
written whole, as a list variable takes a list (docs/adr/0108, D5):
`<assign location="kept" expr="AmountsAbove(amounts, least)"/>`. The variable's
key and value are the return's types, and its bound is at least the one the
return states, so it holds every map the call may build; a smaller bound is
refused naming the call, the variable and both bounds, and a map of other
entries naming what the call returns. The map a call returns is no value
anywhere else, an operand, an argument or a condition. A map return declares
`may-fail`, so the call may fail, which raises `error.execution` and leaves the
variable as it was (§scxml-4.9). The Interpreter writes the call into the
`<assign>`, whose array is the map. Rust and C11 call the machine's adapter,
which has the algorithm build the map in a destination of the return's bound,
keyed under a seed drawn from the one the machine keeps for its algorithms
(D8): Rust a map of the adapter's own, which it answers, and C11 a member of the
machine's `scratch` for the call, which the adapter starts and the algorithm
builds through its core. Only a map the call built is taken: the variable is
emptied and takes each entry in its order, under the seed it was started with.
A generated lane that lends no algorithm a map refuses the call as
`generate/unsupported-feature`, naming that record.
`sce-build/tests/fixtures/static_datamodel/static_map_returned.scxml` takes
what `algorithm_amounts_above.scxml` keeps,
`scenarios/static_map_returned.json` replays it through a call that fails, and
`sce-build/tests/a_map_an_algorithm_returns_is_taken_whole_by_a_map_variable.rs`
holds what is accepted and each refusal.

**Algorithm calls.** A `sce-static` document calls an algorithm it imports
(`<sce:import kind="algorithm" src="…" as="DaysInMonth"/>`) the way a forge
kind does, `DaysInMonth(shown.year, shown.month)`, in a guard, an assignment
or a host action's argument, judged against the signature the forge import
pass discovers — its parameters' and return's types. An algorithm whose
signature takes or returns a `list<T>` or a `record:` is not called from a
statechart unless the statechart can hand it what it takes and receive what it
returns — a host calls it, and another algorithm when its slots are records or
unions it is handed by name, or, on Rust, lists, a list parameter a view of a
list of any bound held to its element (SCE_FORGE.md §4.12, "Where a list
crosses") — and is refused where it is
called, with two exceptions: an algorithm that takes scalars only, declares `may-fail` and
returns a `list<T>` of numbers or bools (never of enum values) with a `returns-max-size` is taken
whole by an `<assign>` to a list variable (below), and an algorithm whose
records are ones the statechart imports as event-schemas is handed the
variables that hold them (State an algorithm takes and gives back, below). The import is
read where the document is parsed and refused there if its file is missing
or is not an algorithm (`import/file-not-found`, `import/kind-mismatch`,
`import/not-forge`); under any other data model an algorithm import is
`scxml/static-datamodel-rule`, as is one the document never calls — unlike a
forge kind, which drops an unnamed import, a statechart keeps no import for
later. Kotlin calls the function the algorithm's own generation emits and
imports it by the line a forge kind importing it writes
(`import com.sce.generated.<name>.*`); `sce-codegen generate` does not
generate the algorithm itself, so it is generated beside the machine.

**Calling another kind.** A transform, a condition, a lookup, an interpolation
and a validator are functions of their inputs, and a statechart imports and calls
one as it does an algorithm (docs/adr/0048): `<sce:import kind="lookup"
src="gear_ratio.scxml" as="Ratio"/>` and `Ratio(gear)` in a guard, an assignment
or a host action's argument, judged against the signature a forge kind importing
the same document calls it by — its inputs in the order the document declares
them, and its one value: a transform's output, a condition's truth value, a
lookup's or an interpolation's output, and for a validator whether its inputs are
valid, a `bool`. Each backend calls the function the document's own generation
emits, through the import line a forge kind importing it writes; a validator is
built for the call and asked once, and the call's value is the validity of what
it answers. A lookup whose miss is an error (`sce:on-miss="error"`) may fail: a
key its table does not list fails the statement as an overflow does — nothing is
written, `error.execution` is raised and the block ends — read through the
runtime's `found`, as an enum's `fromNumber` is (§3.4.1), and on C11 through the
`<function>_found` reading the machine declares beside the call. What a call
could not do as the document declares it is refused where it is imported, as
`scxml/static-datamodel-rule` naming the import and why: a transform of more than
one output, or one that reads `previous()`; a lookup whose output is a string; an
interpolation whose `sce:out-of-bounds` is not `clamp`, since the generated
function clamps on every backend; a validator with a rate-of-change rule or a
stateful import, which keeps what it read; and a slot of any other type than the
ones below. The six generated backends call them; the Interpreter refuses such a
call by name, as a construct it has no lowering for yet.

A slot is a number or a truth value, a value of an enum, or, for an input, a text
(docs/adr/0051). A value of an enum crosses by the name its variant declares: the
slot's enum is one the statechart imports from the same document and is closed, and
the call's arguments are held to it as an algorithm's are (a value of that enum and
nothing else, and the call a value of the enum it answers). The machine declares two
functions for each such enum, `<MachineEnum>ToDocument` and `<MachineEnum>FromDocument`,
the crossing an algorithm's adapter makes, and each argument and value crosses through
them; C holds the document's own type and passes it as it is. A text is handed as it
is (a Rust machine lends its `SceString<N>` as `&str`), so a validator compares the text
itself. Refused where the callee is imported: an enum the statechart does not import
from the same document, or an open one; a text output, which a call answers with no
bound; a lookup keyed by a text, which no backend's table compares alike; and a byte
string. A lookup is keyed and answers by an enum's variants, naming each by its
declared name (SCE_FORGE.md §4.3).
`scenarios/static_forge_calls.json` replays a call of each kind, and
`sce-build/tests/a_statechart_calls_the_forge_kinds_that_are_functions.rs` holds
the rule, each refusal and what each backend lowers a call to.

**A list an algorithm returns.** `<assign location="shown" expr="DayRun(first, 3)"/>`
replaces the list variable `shown` with what the imported algorithm returns, a
`list<T>` of the variable's own element (`<sce:return type="list&lt;uint8&gt;"
returns-max-size="8" may-fail="true"/>`). The call is the whole of the
expression: a returned list is no value anywhere else — not an operand, not
`len(DayRun(…))`, not an index's object, not a host action's argument, not the
value of a scalar variable — and each of those is `expression/unsupported-construct`.
The algorithm takes scalars only and declares `may-fail`, which is how a
statechart receives the failure of a list that cannot be built (an arithmetic
overflow in its body, a capacity it would pass); any other list-returning
algorithm stays a host's to call. That is not widened to an algorithm that
declares no `may-fail`: its body is not proved against an append past its
capacity or an overflow (a `max-iter` above the capacity, a product that does not
fit its slot are accepted as written), so a statechart that took its list would
take a result whose failure nobody declared. The refusal names the algorithm and
the first condition it fails — a scalar-only signature, a list of numbers or
bools, `may-fail`, `returns-max-size` — so the author is told what to declare
instead of that a list "takes what an imported algorithm returns" when this call
is exactly that.

The variable must be able to hold all the algorithm may return: `returns-max-size`
above the variable's `sce:capacity` is refused when the document is built
(`expression/unsupported-construct`, naming both numbers), because a machine holds
the same list wherever it runs and a bound that could be passed would be an overflow
later. The element types agree or the assignment is refused naming both. A call
that fails is a failed statement like any other: the list is left as it was, the
statement and the rest of its block do not run, and `error.execution` says so
(W3C SCXML 4.9).

The bound is held at run time as well, because an algorithm's list does not hold
it the same way everywhere: past its own capacity it fails on Rust and C11 and
grows on the backends whose lists are heap-backed (SCE_FORGE.md §4.12). A list
the machine would take that holds more than the variable's `sce:capacity` is that
same capacity failure on every backend — the list is not held, and `error.execution`
says so — so the machine's list is never longer than its declaration, whatever the
algorithm did. The list is taken as a copy in the machine's own form (Rust a `BoundedList`,
Kotlin an immutable `List`, C a `{len, data[bound]}` the library's view reads), never
the algorithm's own. `scenarios/static_list_assign.json` holds all of this on every
engine that runs the model, the Interpreter included, which holds the same bound
through the library its lowered document installs.

**A text or a byte string an algorithm returns.** `<assign location="key"
expr="KeyOf(raw)"/>` replaces the `string[N]` variable `key` with the text the
imported algorithm returns (`<sce:return type="string[M]"/>`), and a `bytes[N]`
variable takes a `bytes[M]` return the same way (docs/adr/0184, D1). The call is
the whole of the expression, as a returned list's is: not an operand, not a guard,
not an argument, not a `<log>`'s value, and a variable of the other kind or a
record's field does not take it; each of those is `expression/unsupported-construct`.
The variable holds every byte the call may return: `M` above `N` is refused where
the document is built, naming both. The algorithm need not declare `may-fail`: the
bound `M` is the return's type, and a call that fails, by that bound or by a failure
the algorithm declares, is a failed statement, the variable left as it was and
`error.execution` raised. A byte string parameter is handed the byte string a
variable holds, as the view the parameter takes, as a text parameter is (D2). Rust
lowers such a call: it hands the algorithm an empty `SceString<M, SceStorage>` or
`SceBytes<M, SceStorage>` in the machine's storage, which the algorithm writes, and
lends a byte string by `&` as `&[u8]`. C11 lowers a byte string returned or lent
by an algorithm the statechart calls by its own name, one with no record, list or
enum slot (docs/adr/0187, D3, `codegen_matrix::ALGORITHM_BYTES_CALL_BACKENDS`):
it hands the algorithm the `<symbol>_bytes_t` its machine holds for the call, reads
what was written as a view once the call has answered that it was, and lends a
byte string as the `sce_forge_bytes_view_t` of its buffer and its length. C++
lowers the same calls (docs/adr/0187, D3 as amended 2026-12-07): it takes the
`std::vector<std::uint8_t>` the algorithm answers (out of its `AlgorithmResult`
where it declares `may-fail`), holds it to the variable's bound as it holds any
byte string, and lends a byte string as the `SCE::Forge::Span<const std::uint8_t>`
the parameter takes, a view of the bytes where the machine holds them. Every
other backend and the Interpreter, and C11 and C++ for a text and for a call
through an adapter, refuse the document by name (`generate/unsupported-feature`,
"`KeyOf(…)`: an imported algorithm that returns a text has no kotlin lowering of
the call yet") until they lower it (`codegen_matrix::ALGORITHM_TEXT_CALL_BACKENDS`).
`sce-build/tests/a_statechart_takes_a_text_an_algorithm_returns.rs` holds the rule,
each refusal and what Rust, C11 and C++ lower the call to.
The algorithm a statechart calls may be built of others: its body appends to its
buffer, whole, the text or the byte string another algorithm returns (SCE_FORGE.md
§4.12, "A text or a byte string another algorithm returns is appended to a buffer";
docs/adr/0210). That rule is an algorithm body's, judged where the algorithm's
document is read and lowered by the backends `ALGORITHM_BUFFER_CALL_BACKENDS` lists
(Rust); the statechart's own call stands as above, the whole of an `<assign>`'s
expression, on the backends that lower it.

**A bound a deployment chooses: `sce:limit`.** The number a document writes is the
bound it is built with, and a build that has to hold more (a team's calendar on a
server, where a room on a microcontroller holds a few) cannot edit one file and
leave the other behind: a list may not be smaller than what the algorithm that
returns it may return, and the two are written in two documents. `sce:limit="name"`
beside a list's or a string's `sce:capacity`, an algorithm buffer's `capacity`, an
algorithm's `returns-max-size` or a schema field's `sce:max-size` (the text a record of
the schema holds, and an event of it carries into one) names the bound, and so does a
codec's bound attribute that writes the name in its own value, `name=N` as a type's
bracket writes it (a field's `sce:max-size="frame=1024"`, a `<sce:repeat>`'s
`max-count`, a `<sce:tlv-chain>`'s `max-depth` and each bound of a content-line
entry: the bound of a foreign frame, docs/adr/0077 section 8, which the parser
resolves once, so the codec's size and every backend read the build's number), and
`sce-codegen --limit name=N`
(repeatable; a positive whole number that fits 32 bits, the name a lower-case
letter, then lower-case letters, digits and underscores) gives it a number: every
element that carries the name takes it in place of the one it wrote, in the
machine and in every algorithm it imports, so the bounds that move together move
together, and a bound that does not carry the name does not move (an algorithm
that then returns more than its list holds is refused as it always is). The
numbers a build was given are part of what the `source-hash` of every file it
writes says, so a tree built larger does not pass for the tree built as written;
a build given none is the document as written, and its hash is the hash it
always had. The bound is still one bound on every backend a build is made for, and
a build that moves it is a different machine, which holds more: two copies of one
list that differ in it are not the same list, and a copy built with the smaller
bound refuses a write the larger one took and never catches up. A deployment
therefore gives every copy of a list the same numbers. A build of several commands
writes them once, in a limits file each command is given
(`sce-codegen --limits FILE`, the JSON object `{"v": 1, "limits": {"name": N}}` of
`schemas/sce-limits.v1.schema.json`): the commands that generate, check and judge a
document then read one list, a `--limit` beside the file is laid over the file's
number for its name, and the file is among the files a generation read
(docs/adr/0050, "Amended: a build writes its limits once"). Every backend takes a bound
of any size, limited by the memory its target has and not by a stack
(docs/adr/0082). An algorithm writes the list it returns into storage its caller
holds. A C11 machine holds the storage of its calls and of its `<foreach>` copies in
its own `scratch`, a member of the machine, so the machine grows by its largest call
and its deepest nest of loops, and no function's frame grows with a list's bound
(`no_c11_frame_grows_with_a_list_bound` compares every frame of the to-do list's
machine built at two bounds 64 times apart). The C++ backend returns a list in a
`std::vector` and the others on the heap.
`sce-build/tests/a_limit_moves_every_bound_that_names_it.rs`
holds all of this, the text of a schema's field among it
(`a_name_moves_the_text_a_schema_field_holds`) and a codec field's bound
(`a_name_moves_the_bound_of_a_codec_field_and_the_size_read_from_it`), and that the
repository's own bounds that share a name write one number.

**A bound is read by its name** (docs/adr/0050). An expression of a `sce-static`
statechart or of an algorithm reads the number a build gives a bound as
`_x.limits.<name>` (`_x` is the system variable SCXML reserves for what a platform
adds, which no document declares): `len(title) <= _x.limits.shared_typed_text`. The
read is written as the integer literal of that number where it stands, the same on
every backend and in the Interpreter's lowering, and is held to the place it lands in
as any literal is. A statechart reads the bounds it names: its variables'
`sce:capacity` and the `sce:max-size` of each field of each schema it imports, so a
parent of the standard shared list that imports `record_edit` reads
`_x.limits.shared_typed_text`; an algorithm reads its locals' `capacity`, its return's
`returns-max-size` and its records' text fields. A name nothing of the document names
is refused (`expression/unknown-member`, naming the ones it does), and so is a name two
of its elements resolve to two numbers (`expression/unsupported-construct`, naming
both): neither has one value. A generated machine declares every bound it names as a
typed constant a host reads before it hands a value over: Rust `<Machine>Limits::<NAME>`
(`u32`), Kotlin `object <Machine>Limits` (`UInt`), C++ `struct <Machine>Limits` (static
`std::uint32_t`), Go `<Machine>Limit<Name>` (`uint32`), Python `class <Machine>Limits`
(`int`), and C `<MACHINE>_LIMIT_<NAME>` (`UINT32_C`); and the unit an event schema
generates declares each field's bound (the EventSchema kind, below). One number, the
build's, is the buffer, the constant and the read, so `--limit` moves all three.
`a_statechart_reads_a_bound_by_its_name_and_a_host_reads_its_constant` and its
neighbours in the same test hold this on the six backends.

**The turn's instant: `_x.now_ms`** (docs/adr/0172, D3).

- Amended by: ADR 0172 (D3, steps 2 and 3 of its order of work).

`_x.now_ms` is a `uint64`, the reading of the machine's clock the turn opened with, in
milliseconds since that clock's origin: the instant every `<send delay>` of the turn is
measured from and every deadline of the turn is judged against. A turn is a call of the
host into the machine (the start, an event, a tick), and its clock is read once when it
opens, so `_x.now_ms` is the same in every read of one turn and never lower in a later
one. It is the platform's variable under `_x`, beside `_x.limits` and `_x.principal`,
which no document declares and no statement writes: a statement that writes a place under
`_x` is refused at the element (`scxml/static-datamodel-rule`). It is read in a guard, an expression of a statement,
a `delayexpr` and an `<sce:arg>`, so `delayexpr="(t - _x.now_ms) + 'ms'"` arms an event
that comes due at the instant `t` however late the turn ran. A variable's initial value
does not read it: the machine is built before any turn opens, and such a read is refused
at the expression (`scxml/static-datamodel-rule`). A Rust machine reads it from its
policy, which the engine hands the turn's reading as the turn opens
(`StatePolicy::open_turn`). The Interpreter reads it from the sample it takes as each
turn opens, the reading of the scheduler's clock every delay of the turn is counted from
("An input the host provides", below). A C11 machine reads it from the reading its
scheduler's clock gave as the turn opened (`begin_turn`), a clock a machine that reads it
holds whether or not it delays a send, and a C++ machine from its policy, which
`StaticExecutionEngine::beginTurn` hands the turn's reading (`openTurn`). A Go machine
reads it from its policy, which the engine's `beginTurn` hands the reading
(`OpenTurn`); a Python machine from its policy, which the engine's `_begin_turn`
hands it (`open_turn`); a Kotlin machine from the reading `StateMachineEngine.startTurn`
hands its `openTurn`; and a Swift machine from its policy, which `Engine.beginTurn`
hands it (`StatePolicy.openTurn`). No lane refuses a document that reads it.

**A value the deployment supplies: `sce:from="deployment"`** (docs/adr/0109, D12).
`<data id="limits" sce:type="record:ServerLimits" sce:from="deployment"/>` declares a
top-level variable whose value the machine's deployment gives it before it starts: a
value of any type a payload schema states (docs/adr/0087, section 1), a record, a list,
a union, an enum, an optional value or a scalar, every bound written in its type. It is
held in the type a delivery's field of its type is held in and read as one is
(docs/adr/0086, section 6.1: its length, and a `<foreach>` that walks it as the place
it is), so a list of it holds any element a payload's list holds, a text among them
(`list<string[32]>[4]`), where a list variable of the machine's own holds a number, a
`bool`, a record or, on the Interpreter, Rust and C11, a text of a bound. A map or a set, which has no wire form yet (docs/adr/0108, D7), has its key judged as any map
variable's is and is then refused, as is any other type with no payload schema (an open
enum among them), by name (`scxml/static-datamodel-rule`). The deployment is the one source `sce:from` names; the
declaration takes no `expr`, no `<sce:set>` and no in-line content, since the document
gives it no initial value, and no `sce:direction="out"`, since it is the host's input
and not the machine's output; a test component, which the test system starts with the
suite's module parameters, declares none (`scxml/static-datamodel-rule` for each).
Under any other data model the attribute is read by nothing and refused as unread. The
machine reads the value, in a guard, an expression and an initial value of a variable
declared after it, and never writes it: an `<assign>`, an `<sce:append>`, an
`<sce:clear>`, an `<sce:render>` or an `<sce:lift>` whose place is the value or inside
it, a `<send>`'s or an `<invoke>`'s `idlocation` naming it, an `<sce:put>` or an
`<sce:remove>` whose target or outcome names it, and a `<foreach>` whose item or index
names it are refused at the element as `validation/deployment-value-assigned`,
the place as written its `actual`. A child session is started by its parent, which has
no deployment value to give it, so an `<invoke>` of a child that declares one is
refused at the invoke (`scxml/static-datamodel-rule`). The value is part of the
machine's interface and not of its state: no saved state holds it, it is no line of the
saved-state shape (docs/adr/0109, Open question 3), and a restored machine is built from
the deployment's current value, so a changed configuration takes effect at the next
start. Rust and C++ build the machine from it (docs/adr/0109, D0): each declares
`<Machine>Deployment`, one member per value, whose `read` reads the JSON object of the
configuration (§2.8, `config:` and `config_file:`) by the lift's reader, each member by
the reader a delivery's field of its type is read by, a member the machine does not
declare stepped over, and answers the lift's refusal (its code, its strict RFC 6901
pointer, its bound) of the first place that is no value of its type. Every constructor
of the machine takes the `Deployment` (Rust `new(deployment)`,
`new_with_session_id(id, deployment)`; C++ `explicit <Machine>(const
<Machine>Deployment&)`), so a machine is never built on a value no deployment gave, and
a configuration that does not read leaves the host the refusal and no machine. C11 builds
it the same way (docs/adr/0109, D12 as amended 2026-12-07): the header declares
`<machine>_deployment_t`, one member per value in the type a variable of its type is
held in, and `<machine>_deployment_read(text, out, pointer, pointer_cap, bound)`, which
reads the configuration by the runtime's lift reader (`sce/event_payload.h`), each member
by the reader function a delivery's field of its type is read by, and answers NULL or the
refusal's sentence, whose code `sce_payload_refusal_code` gives, its pointer written
into `pointer` (of `<MACHINE>_DEPLOYMENT_POINTER_CAP` bytes) and its bound into
`*bound`; every `_init*` and `_restore` takes a `const <machine>_deployment_t *` after
the map seed and copies it in before any variable takes its initial value. Kotlin,
Go, Python, Swift and the Interpreter's lowering refuse the `<data>` by name
(`generate/unsupported-feature`), as does a `--no-std` Rust build, which carries no JSON
reader. `sce-build/tests/a_machine_reads_the_values_its_deployment_supplies.rs` holds
the rules, and `a_deployment_value_is_no_line_of_the_saved_shape` the shape.

**A table the deployment supplies.** A list of records under a named bound is a table a
machine is configured with (`<data id="rows" sce:type="list&lt;record:Row&gt;[i2c_rows=32]"
sce:from="deployment"/>`, the register writes that bring up the chips on a bus): it is
read as a list of records of the machine's own is, a field of the row at an index
(`rows[cursor].reg`, in an assignment, an operand and a guard), the row whole into a
record variable of its schema (`<assign location="row" expr="rows[cursor]"/>`), its
length, and a `<foreach>` over it whose item is a row (`each.wait_ms`) and whose index
reads it again (`rows[i].bits`). An index that is not below the table's length, one
computed from the length of an empty table among them, reads nothing: the statement is
skipped and its block ends, a guard is false, and `error.execution` is raised. No
statement writes the table, a row of it (`rows[cursor]`) or a field of a row
(`rows[0].reg`), each `validation/deployment-value-assigned`, and a field of a loop's
row is not written either, since a `<foreach>` binds its item to be read. The bound is
the limit the type names, which a build moves (`sce-codegen --limit i2c_rows=512`, "A
bound is written in the type" above): a `config:` that writes more rows than the build
holds is refused where the machine is generated (`mesh/deploy-config-invalid`, its
`actual` `config/rows`, saying both numbers), and a configuration file that holds more
is refused by the machine's reader where the host starts (`tooMany` at `/rows`, with the
bound), as a row that is no value of its record is, at its index (`/rows/1/reg`). The
table is held once in the machine, in the list type a variable of that type is held in,
beside the copy the host read it into; on C11 the reader fills a third on its own stack
and hands it over only when every row read, so `<machine>_deployment_read` runs on a
stack that holds the table once. `static_deployed_table.scxml` is the machine, replayed
over a table of twenty-four rows and over one of none by the Rust, C++ and C11 drivers
(`scenarios/static_deployed_table.json`, `scenarios/static_deployed_table_empty.json`),
and `sce-build/tests/a_machine_reads_the_values_its_deployment_supplies.rs` holds each
refusal and the limit.

**A value its opener gives: `sce:from="open"`** (docs/adr/0206, D1, D2 and D5).
`<data id="room" sce:type="uint32" sce:from="open" sce:range-min="1" sce:range-max="4096"/>`
declares an open value: a top-level variable whoever opens the machine gives once, before
any variable is declared, and that the machine holds unchanged for its life. It is a
`uint8`, a `uint16` or a `uint32`, its range read as an input's is (`sce:range-min`,
`sce:range-max`, each end left out at its type's own): the most is the value's build
maximum and the least the value at which the build proves what a place it bounds holds.
It takes no `expr`, no `<sce:set>`, no in-line content and no `sce:direction`, is
declared in the document's own `<datamodel>`, and a test component declares none
(`scxml/static-datamodel-rule` for each, and for a range that is no range of it). A bound
of a statechart's own variable may name it, at any depth of the type: `bytes[@room]`,
`map<uint32, bytes[@room]>[@instances]`. Every size the build computes of such a type is
computed at the build maximum. An open bound anywhere else (an event's field, a codec's
entry, an algorithm's slot, a deployment value, an input, an open value's own type), one
that names no open value of the document, and a map an `<sce:call>` writes in place whose
values hold one are `validation/open-bound-misplaced`. The machine reads the value in every
guard and expression and in the initial value of every variable, and never writes it: a
statement that writes it is `validation/open-value-assigned`, at every element
`validation/deployment-value-assigned` names. A whole list, map or set written into a
place of open bound `@n` is accepted where its own bound is `@n` or at most the least
`n` admits, and is otherwise `validation/open-bound-unproved`; a text or a byte string is
held to the open value where it is written, as one is held to a bound of the build; a
text's or a byte string's initial value is at most that least. A child session is
started by its parent, which has no storage to lend it, so an `<invoke>` of a child that
declares an open value is refused at the invoke (`scxml/static-datamodel-rule`). No lane
opens such a machine yet: every backend refuses the document by name
(`generate/unsupported-feature`, the lanes listed in `OPEN_VALUE_BACKENDS`), as does the
Interpreter's lowering (`sce-codegen lower`), and the formal model and the page refuse
it by name. `sce-build/tests/an_open_value_bounds_a_statechart_variable.rs` holds the rules.

**An input the host provides: `sce:direction="in"`** (docs/adr/0172, D1 and D2).

- Amended by: ADR 0172 (D1 and D2, steps 2 and 3 of its order of work).
- Amended by: ADR 0172 (D1a): an input's declared range.

`<data id="heard_ms" sce:type="uint64" sce:direction="in"/>` declares an input: a value
the host holds and the machine reads, a top-level variable of a fixed-width integer, `bool`
or an `enum:<alias>` the document imports. Any other type is refused as
`validation/input-type`, naming the accepted ones: a text, a byte string, a record, a list,
a map or an optional value would need a borrow from the host for the length of a turn. The
host's value is the only one it holds, so an `expr`, a `<sce:set>` or in-line content on
its `<data>` is `validation/input-initialized`; it has one source, so `sce:from` beside it,
and a test component, which the test system starts with the suite's module parameters,
declaring one, are `scxml/static-datamodel-rule`. The machine reads it and never writes
it: every statement that writes a value the deployment supplies (above), written with an
input or a place inside one, is `validation/input-assigned`, the place as written its
`actual`. A child session is started by its parent, which hands it values as `<param>`s,
so an `<invoke>` of a child that declares an input is refused at the invoke
(`scxml/static-datamodel-rule`). A turn reads each input once, when it opens, at the point where it reads the
clock, and every read of the input in the turn's macrosteps sees that value: a host action
the turn performs cannot change what the turn reads, and two guards of one turn never see
two values (D2). An input no expression of the document reads is `validation/input-unread`,
since a turn would ask the host for it for nothing, and a variable's initial value does not
read one, since the machine is built before any turn opens (`scxml/static-datamodel-rule`).
An input is part of the machine's interface and not of its state: the manifest's surface
lists it with its type (`host_inputs`), no saved state holds it, it is no line of the
saved-state shape, and a restored machine reads the host's current value at its first turn.
A Rust machine's host interface, `<Machine>Actions`, has one method per input, named as the
input is and answering a value of its type (`fn heard_ms(&self) -> u64`), which the
policy asks once per turn in `StatePolicy::open_turn`; an input whose name a host action
of the machine also takes is refused as `validation/colliding-code-identifier`. An input
and `_x.now_ms` keep no machine out of the compiled class (docs/adr/0159): the printed body
opens each turn where the engine does, from one reading of the same clock, and the policy
takes the turn's sample there (docs/adr/0168, stage 2; docs/adr/0172, D5). The
Interpreter takes the sample as each turn opens, before anything of the turn runs: its
native action host answers each input the document declares, asked by name once
(`INativeActionHost::inputValue`, an integer as `int64_t`, one past `INT64_MAX` as the
text of its digits, a `bool` and an enum's variant by its name), and the engine writes
the answers and the turn's instant into the script engine's global `$SceTurn`. The
lowering reads `_x.now_ms` as `$SceTurn.now_ms` and an input through the library's
`input`, which holds the host's answer to the input's type and fails, as an expression
that cannot be evaluated, for an input the host answered no value of; the `<data>` that
installs the library declares the document's inputs (`$SceTurnInputs`, an empty list for a
document that reads the instant alone), and an input's own `<data>` is no variable of the
lowered document. A turn is a call of the host into the machine (the start, an event, a
posted input, an ending a host reports, a stop), and a call made inside a running turn
finds the sample taken. A C11 machine's table of acts has a member per input, named as the
input is (`uint64_t (*heard_ms)(void *user_data)`), which `begin_turn` asks once as each
turn opens, into the machine's `sce_inputs`; a C++ machine's host interface has a method
per input (`virtual uint64_t heardMs() const`), which the policy asks in `openTurn`, called
by `StaticExecutionEngine::beginTurn` as the engine opens the turn. A Go machine's host
interface has a method per input (`HeardMs() uint64`), which the policy asks in
`OpenTurn`, called by the engine's `beginTurn`; a Python machine's host protocol has one
(`def heard_ms(self) -> int`), which the policy asks in `open_turn`, called by the
engine's `_begin_turn`; a Kotlin machine's host interface has one
(`fun heardMs(): ULong`), which the machine asks in `openTurn`, called by
`StateMachineEngine.startTurn`; and a Swift machine's host protocol has one
(`func heardMs() -> UInt64`), which the policy asks in `StatePolicy.openTurn`, called by
`Engine.beginTurn`. No lane refuses an input.
`sce-build/tests/a_statechart_reads_its_inputs_and_the_turns_instant.rs` holds the rules,
`backends/rust/tests/tests/a_lease_expires_one_lease_after_its_peer_was_last_heard.rs`
runs a lease re-armed lazily on a manual clock, and `scenarios/static_lease.json` runs it
on the Interpreter, Rust, C11, C++, Go, Python, Kotlin and Swift alike, the clock moved
in coarse steps.

An input may declare its range with `sce:range-min` and `sce:range-max` (D1a), the
attributes a validator's input field takes, either left out for an open end at the type's
own: `<data id="lease_ms" sce:type="uint64" sce:direction="in" sce:range-min="1000"
sce:range-max="3600000"/>`. The range is part of the input's type. A bound that is no
integer of the input's type, a `sce:range-max` below the `sce:range-min`, and a range on
an input of `bool` or an enum are `validation/input-range`, the bound as written its
`actual`; on a variable that is no input the two attributes are read by nothing and
refused as unread (`validation/sce-attribute-unread`). The interval analysis reads an input
over its range and not over its whole type, so a `delayexpr` such as
`saturatingSub(lease_ms, saturatingSub(_x.now_ms, heard_ms)) + 'ms'` is proven a time,
and its machine keeps the compiled class, when the range's most value fits the largest
delay, where over the whole `uint64` it is not. A Rust host answers such an input in the
runtime's ranged integer of its width (`fn lease_ms(&self) ->
::sce_rust_runtime::RangedU64<1000, 3600000>`), whose only constructors are `new`, which
answers no value for a number outside the range, and `of`, for a number written in the
program, which does not build outside it; the policy holds the number in the turn's
sample. A C++ host answers it in the forge runtime's `SCE::Forge::Ranged<uint64_t, 1000,
3600000>` (`sce/forge/ranged.h`), made by `from`, which answers no value outside the
range, or `of`, whose constant does not compile outside it; a C11 host in a type of the
machine's own, `<machine>_input_lease_ms_t`, made by `<machine>_input_lease_ms_from`, which
answers false outside the range, or by the macro `<MACHINE>_INPUT_LEASE_MS_OF`, whose
constant does not compile outside it. A Go host answers it in a type of the machine's
own, `<Machine>InputLeaseMs`, over the forge runtime's `ranged.Of`, made by its checked
`New<Machine>InputLeaseMs`, which answers false outside the range; a Python host in a
class of the machine's own over `sce_forge_runtime.ranged.Ranged`, whose constructor
raises `ValueError` outside the range; a Kotlin host in a value class of the machine's
own, made by its companion's `of`, which answers null outside the range; and a Swift host
in a struct of the machine's own, made by its failable `init?(_:)`, which answers nil
outside the range. Every machine holds the number in the turn's sample. `tests/integration/static_class/lease_ranged.scxml` keeps the compiled class with
its range, and `lease_unranged.scxml`, the same document without it, is printed over its
tables.

**The person behind an instance: `sce:principal`, `_x.principal` and `_x.quoted`**
(docs/adr/0116, D3 and D4).

- Amended by: ADR 0116 (D3, D4 and D10, step 4 of its order of work): a document
  reads the person an instance acts for, and every quote is refused.
- Amended by: ADR 0116 (D7, step 5 of its order of work): who did it is recorded by
  the platform. A fact a `<send type="sce:journal">` says and an entry a
  `sce-host-audit-append` appends are recorded as made for the person the macrostep
  acts for (the one the external event that began it was said for, its internal
  events included), by the Rust host core and never by the document; an audit entry
  that names `sce:principal` itself is refused. A page of `sce-host-journal-read`
  names no person: a document reads a person only of the event it is processing.
- Amended by: ADR 0116 (decision 3 of "Decided while making a person cost nothing
  where none is read", as replaced on 2026-11-28): a machine holds the person wherever
  one can be proved to it, whatever its document reads, so the platform records them.

`<scxml sce:principal="Person">` names an imported event
schema the document reads the person an instance of an open machine acts for as, and the
document reads `_x.principal`, an `optional<record:Person>` of the event being processed:
the platform's variable under `_x`, which no document declares and no sender writes. It is
present on an event an instance sent while its incarnation acts for a person, as the edge
of the server that took the event in stamped it from the delegation its store holds, and
absent on every other: an internal event, a timer, a completion, an event of an
incarnation that acts for nobody. It is read as an optional record variable is, a field of
its present value (`_x.principal.value.subject`) only where a test proves it present
(`expression/optional-read-unproven` elsewhere), and no statement writes it. The record's
fields are taken by name from a fixed list, each of its type: `issuer`, `subject`,
`method` and `instance`, texts (each of the bound the record states, as every text is),
and `proved_ms`, a `uint64`; a field not declared is not given. A person whose text is
longer than its field holds refuses the delivery whole, as one whose data does not fit its
type does (`error.execution`, docs/adr/0124, D2): the event is never run as said for
nobody, and no text is cut. A declaration under another data model, one that names no
imported event schema, a record with no field, a field none of the list names and one of
another type are refused as `validation/principal-record`. `sce:principal="required"` on a
`<transition>` is the guard `_x.principal !== null`, joined before the transition's own
condition, so an event said for nobody does not select it and the condition reads the
person where it is proven present; another value is `validation/attribute-rule-violated`,
and the attribute on a document that declares no person is `validation/principal-record`.
A machine that asks another on a person's behalf says so, `<send
sce:on-behalf="_x.principal">`, and the receiver reads a quoted person, `_x.quoted` (the
same record), and never `_x.principal`; a deployment lists which machines a machine takes
a quote from, and until one does every quote is refused where it is written, as
`validation/quote-refused` (Open question 2 of the record), and `_x.quoted` is absent on
every event. Nothing passes on by itself: a child an `<invoke autoforward="true">` forwards
the event to is told it as said for nobody, the copy being the event's and the person no
field of `_event`. The Rust host core holds the person beside the event, in the slot the
machine's policy names (`StatePolicy::Principal`, which the edge fills with
`Endpoint::receive_member_for`), wherever one can be proved to it: a machine whose document
declares `sce:principal`, and one whose document declares none where its deployment binds it
where a person is proved (§2.8), which is told the person and reads none, its acts recorded
as that person's (D7).
Every other machine, one generated with no deployment among them, holds a slot of no size,
since no person can be told to it. A saved state and a checkpoint hold none,
so a machine whose queue holds an event of a person it has not run refuses to save
(D6: it is never run as nobody's). A `no_std` Rust build and every other backend refuse the
document by name (`generate/unsupported-feature`), and so does the Interpreter's
lowering. Where the machine is generated with its deployment it is held to a binding that
proves a person (§2.8, `mesh/codegen-principal-unproved`).
`sce-build/tests/a_document_reads_the_person_an_instance_acts_for.rs` holds the rules,
`sce-build/tests/a_machine_holds_the_person_where_a_deployment_proves_one.rs` the slot a
deployment gives, and
`backends/rust/tests/tests/a_static_server_reads_the_person_an_instance_acts_for.rs` runs the
machine.

**A value held to the journal's facts: `sce:from="journal"`** (docs/adr/0114, D1).
`<data id="booked" sce:type="uint32" expr="0" sce:from="journal"/>` declares a
top-level variable whose value is a fold of the entries the session said or took in,
in their order: it takes its initial value as any variable does, and is written only
by a transition that applies a fact, one whose every event descriptor is the event of
an imported event schema named exactly (no `*`, since an entry is always a record of
a declared schema). Every statement that writes it, or a place inside it, anywhere
else (an `<onentry>`, an `<onexit>`, an initial transition, a history default, a
transition that takes no event or another event) is refused at the element as
`validation/journal-value-assigned`, naming where it stands, its `actual` the place
as written; so is an `<sce:call>` there that returns into it or hands it, a map, to
an algorithm that writes it in place. The same entries given to a fresh session give
the same value, which a scenario can check (docs/adr/0115, D15). A test component
declares none, and `sce:from` names `deployment` or `journal` and nothing else
(`scxml/static-datamodel-rule` for each). The value is part of the machine's state as
any variable is.

**State an algorithm takes and gives back.** A rule that works on what a statechart
keeps is written once, as an algorithm, and every backend runs the same one:
`AddEntry(entries, _event.data.id, _event.data.amount)` hands the algorithm the
list of records `entries` and the two numbers the event carried, and
`<assign location="entries" expr="AddEntry(…)"/>` replaces the list with what it
returns. A slot of the algorithm that is a `record:` or a `list<T>` is filled by
the **name** of a variable that holds one — a record variable, a list variable, the
item of a `<foreach>` over records, or `_event.data` for the payload of the event
the transition is on — and not by an expression that computes one
(`expression/unsupported-construct`, naming the call and what it was handed). The
other slots are scalar expressions as in any call, a text among them handed on as the
view the algorithm's own parameter takes (`&str` in Rust, `const std::string&` in
C++). A call of such an algorithm is refused for a backend, naming the slot, where the
slot is a list of texts or byte strings; until 2026-11-23 a text parameter was refused
too, under a message that named the list. A byte string parameter and a text or a byte
string the algorithm returns are taken as they are beside scalars alone (A text or a
byte string an algorithm returns, above), on the backends that lower them, and refused
by name on every other. What the algorithm returns is a
number, a text or a byte string, or a record or a list that the call hands over whole: an `<assign>` to a
variable of that record or list is the only place one is taken; it is no operand,
no field read (`Bump(total, 1).count`), no host action's argument.

The types agree or the call is refused where it is written, naming both: a record
slot takes a record of the SAME schema document the statechart imports
(SCE_FORGE.md §4.12 — the document, not the fields), a list of numbers a list of the
same element, a list of records a list of the same schema. An algorithm that returns
a list declares `may-fail` and a `returns-max-size`, and the variable it is assigned
to must be able to hold all of it (`sce:capacity` at least `returns-max-size`, naming
both numbers), as for a list of numbers above. A record is handed over only when
every field of its schema is a number, a truth value, a string the schema bounds
with `sce:max-size` or a value of an enum, the fields that copy field by field on
every backend: one with a byte string field, or with a string that declares no
bound, is refused where the algorithm is imported, naming the field. An enum field
crosses as the variant of the same declared name (A value of an enum, below). A
string field is the text held
within its bound on both sides of the call (A record's string field, above): the
algorithm's record holds it in a buffer of the same bound
(SCE_FORGE.md §4.12, "How a record holds its text"), the algorithm writes a text to a
record only from a literal that fits or from a field of the same or a smaller bound,
so what it returns is within the bound the variable it is assigned to holds it in, and
no copy back can be cut or fail. The payload of an event is the one source that is not
handed over whole when its schema holds text: a call of `Alg(_event.data)` is refused at
the call (`expression/unsupported-construct`, "the payload of the event holds text") and
the author assigns the payload to a record variable and hands the algorithm that. The
payload's text is held to its bound where the delivery is read, on every engine
(docs/adr/0086, section 4.4), so the value always fits; what does not is the Rust type
it is held in. The Rust payload struct of a schema of entries holds a text in the
engine's own text type, and an algorithm's record holds it in the field's bounded text
(`SceString<N>`, docs/adr/0086, section 7.4), so the adapter would copy it across a
conversion that can fail in its type though never in its value, and would need a second
failure channel, spelled differently in each language, in a position where a guard
cannot say what a failed call means. A record variable holds the text in the bounded
type already, and is the copy the call would have made. The refusal stands until the
payload struct holds the field's bounded text, as a composed payload's struct does,
which turns the copy into a clone on every backend. `scenarios/static_text_record.json`
runs the form the rule asks for — the payload taken into `incoming`, then handed to
`Latest`, `Holds` and, through `slots`, `Retitled`, and its text handed to `Titled`
beside `slots` and to `Filled` alone — on every engine that runs the
model, with a text of exactly the bound, one byte past it that is refused with the
state as it was, and a multi-byte text counted in bytes.

**A value of an enum.** A slot of the algorithm may be a value of an enum
(`<sce:param name="status" type="enum:Status"/>`, `<sce:return type="enum:Status"/>`),
and a record's field may hold one. The enum is identified as a record is, by its
document (SCE_FORGE.md §4.12): a slot takes a value of the enum document the statechart
imports, under whatever alias, and an enum field is held by the statechart in its own
type for the enum document the schema imports, whether or not the statechart imports
it too — for every record and not only one an algorithm is handed (A record's enum
field, above; docs/adr/0054). A value of another enum or a number
is refused where the call is written (`expression/unsupported-construct`, naming both
enums); an enum
that declares `sce:strict-variants="false"` does not cross either, since a value no
variant names has no declared name to cross by. The statechart hands over a variant,
a variable or a field of the enum, a value of the payload's enum field, or what
another call returns, and takes back a value it holds in a variable of the enum or
compares with a variant (`StatusOf(items, 1) === Status.done`) — a value of the enum
like any other.

The value crosses by the name its variant is declared with, never by its position:
the statechart holds it in its own type for the enum and the algorithm in the type the
enum document's own generation declares, and the call's adapter maps one to the other
variant for variant — a `match` in Rust, a `when` in Kotlin, a conditional per variant
in C++, a map literal in Go and a dict in Python, each listing every declared variant
on both sides, so a variant one side lacked would not build. C11 holds both in the one
type the enum document's header declares (A record's enum field, above), so the value
crosses as it is, and the Interpreter holds a value of an enum as the variant's
declared name on both sides of the call. Inside the algorithm the field is read,
compared with the enum's declared names (`e.status === Status.done`, `e.status ===
status`) and written from one, as any value of the enum.
`scenarios/static_state_algorithm_enum.json` holds this on every engine that runs the
model: a list of records whose field is a value of an enum, set (`SetStatus`, the
status taken from the payload of the event), counted by a variant the statechart names
(`CountStatus`), and read back as a value of the enum (`StatusOf`), with a variant
spelled with an underscore and declared values that are not the variants' positions.

**A union.** A slot of the algorithm may be a union (`<sce:param name="shape"
type="union:Shape"/>`, `<sce:return type="union:Shape"/>`; docs/adr/0092, section 6.1
item 7). It is identified as a record is, by its document: a slot takes a union of the
union document the statechart imports, and each case's record is the statechart's own
import of that schema, which it imports already to hold the union. A case whose record
a call does not copy (a byte string, a text with no bound) refuses the import, naming
the case. The statechart hands over the name of a variable of the union; a union that
may be absent is refused, naming the repair, which is to put its present value into a
union variable where a test proves it present; a loop's item and a payload's field are
refused as any computed argument is. What the algorithm returns is taken whole by an
`<assign>` to a variable of the same union, and only there. The call's adapter maps
the machine's own sum into the type the union's unit declares, case by case, each
case's record copied field by field as a record argument is, and maps what returns
back the same way: a `match` in Rust, a `when` in Kotlin, a `switch` with no
`default` in Swift and a `std::visit` with one call operator per alternative in C++
over every case, so a case either side gains does not build; Go's `switch` over every case, Python's `dict` of one builder per case
indexed by the tag's declared name, and C11's function of one test per case of the
declared name the leaving value's tag answers, are held to the cases by the
adapter's regeneration with the document, none of the three holding a case analysis
to every case, and a value in no case ends the run in Go and C11 (a Go `panic`, a
C11 `abort`). Rust, C++, Kotlin, Go, Swift, Python and C11 lower the call, and the
Interpreter hands the machine's union over as it is, the wire's own object on both
sides; a backend not listed in `ALGORITHM_UNION_BACKENDS` refuses the statechart by
name (`generate/unsupported-feature`, naming the call and the union) until it lowers
an algorithm over a union.

A call is a statement like any other. It reads the variables as they stand, and
nothing the algorithm does reaches the machine's state: the machine hands over a copy
of the record or list in the algorithm's own types and builds its own value from
what comes back, so an algorithm that keeps, changes or returns what it was handed
cannot leave the machine holding it. A call that fails — an overflow in the body, a
list past its capacity, or a list that does not fit the variable — is a failed
statement: the variable is left as it was, the rest of the block does not run, and
`error.execution` says so (W3C SCXML 4.9). `scenarios/static_state_algorithm.json`
holds all of this on every engine that runs the model, the Interpreter included, in
which the algorithm is called with the variable the document holds. The machine does
not copy to hand it over there: the Interpreter's records and lists are the
algorithm's own and an algorithm only reads what it is handed.

Each generated backend declares, beside the machine's other types, one function per
way the call is made (`call_<callee>__<how each argument is held>`, in Go prefixed so
the expression layer knows it answers an `Outcome`), which builds the algorithm's
records from the machine's, calls the algorithm and builds the machine's value from
what it returned, answering as the algorithm does — a result where it may fail — so
that the failure is received by the one rule every checked call is. A backend whose
data model has no such conversion refuses the document with
`generate/unsupported-feature`, naming the call.

**Code generation.** A backend lowers the model once its templates hold
the variables as fields and route every expression through the forge
expression lowerer; until then `sce-codegen` refuses the document for
that backend as `generate/unsupported-feature`, naming the backends that
do lower it. The refusal is deliberate: every backend's templates read a
`<data>` as a script-engine variable, so generating anyway would evaluate
forge-language expressions in Lua or QuickJS — a language the document
never declared. Which backends lower it is `STATIC_DATAMODEL_BACKENDS` in
`sce-build/src/generator.rs`.

Kotlin lowers it (`crate::forge::static_lowering`): each variable is a private
field of the generated machine, `v<PascalCase id>`, written only by the machine,
and a published one has a property of the author's spelling that reads it
(`val count: UInt get() = vCount`). The prefix is there because the machine
extends the engine: a field under the author's bare name would hide whatever the
engine already calls by it, and a variable named `clock` did not compile. A
published variable whose name the class already holds a property by has no such
property (`reader_names::kotlin_machine_holds_property` reads the engine and the
templates for them), nor has one whose name is the field another variable is
held in (`vCount`, and `v_count`, which folds to it: docs/adr/0213, D7, which
Swift, Python and C++ keep the same way), and is read from the snapshot's `data`
and from a saved state, which carry every published variable under the author's
name. Each
expression is lowered through
the forge expression lowerer into the slot the Kotlin templates already
render as native code — a condition as a native guard (`In(id)` as the
machine's active-state test), an `<assign>` or `<log>` value as the text the
engine-free arm pastes. A condition that reads the triggering event's typed
payload takes the payload channel's own null guard. A transition whose
content reads it runs that content only for a delivery that carried the
payload: otherwise none of it runs, checked once for the whole block because
an error stops the block (W3C SCXML 4.9). The error itself is reported once,
as `error.execution` on the internal queue, by the engine where it failed to
read the payload from the delivery — the check does not report it a second
time. A record variable is a field of an immutable data class,
`<Machine><Alias>Record`, and a field update lowers to
`shown = shown.copy(<field> = …)`. A list variable is an immutable
`List<T>` field that starts `emptyList()`; an append lowers to
`if (picked.size < N) { picked = picked + (…) } else { <error.execution> }`
and a clear to `picked = emptyList()`, so a snapshot shares the list it
publishes without copying it. The generated machine carries no script
engine. An enum variable is an `enum class <Machine><Alias>Enum` of the
machine's own unit, one constant per variant, with its saved form on the type
(`toSaved` / `fromSaved`, as a record's is).

Rust lowers it through the same walk (`StaticTarget`, one per backend: what
differs is a spelling, never a meaning). Each variable is a field of the
generated `<Machine>Policy`, `v_<snake_case id>`, initialised in `new()` in
declaration order. The prefix is there because the policy holds fields,
constructor parameters and functions of its own: a field under the author's
bare name met them, and a variable named `session_id` did not compile
(docs/adr/0213). A published one has an accessor of its name in snake_case, by
value, or as `&str` / `&[u8]` / `&[T]` for a string, bytes or list, so a host
cannot grow a list past the bound the machine keeps. A published variable
whose name the policy already has a function by
(`reader_names::rust_policy_methods` reads the templates and the runtime's
trait for them), or whose name begins `sce_`, has no such accessor and is read
from the snapshot's `data` and from a saved state, which carry every published
variable under the author's name. Each expression lands in the
slots every backend's templates read before their own spellings — a
transition's guard in `native_guard`, an `<if>`'s condition in
`native_cond`, a whole statement in `native_code`. A condition that reads the
payload is the typed guard's own shape, `matches!(sce_event_data,
<Machine>EventData::<Event>(ev) if …)` over the data the hook is handed
(docs/adr/0124), and content that reads it binds `ev` once or does not run,
as Kotlin's does. A record is a plain `Copy` struct,
`<Machine><Alias>Record`, updated in place; a list is a `BoundedList<T, N>`
(docs/adr/0086, section 7.4), whose own `push` refuses past `N`, and its append
lowers to `if picked.len() < N && picked.push(…).is_ok() { … } else {
<error.execution> }`.
A failing integer operation is received in a closure that is a `Result`, so
the statement returns out of it before it writes.

C++ lowers the model through the same walk, and refuses what it does not by name
(`CppTarget::unsupported`: `generate/unsupported-feature`, "has no C++ lowering
yet"): scalar variables, a transition's guard, `<assign>`, `<if>` /
`<elseif>`, `<log>`, `<raise>`, `<send>` / `<cancel>` — the `<param>`s of a
`<send>` are computed into `ScriptValue`s from the machine's own fields and put in
the typed map the event's JSON is built from (a value that failed refuses the
message whole, one `error.execution` carrying the send id and the block ended,
docs/adr/0167, D1), and a literal
`<content>` is the normalised text handed to the helper `<donedata>` takes with
no data model, and a BasicHTTP `<send>`'s `<param>`s are the text map the engine
hands its transport, which renders the form (docs/adr/0005, decision 4) —
`In()`, a `<sce:action>`
whose arguments are typed expressions
of the machine's variables, an event's typed payload, an enum variable, a
record variable, and a list of numbers, bools or records with `<sce:append>`,
`<sce:clear>` and `<foreach>`, a call of an imported algorithm, and the
`<param>`s of a `<final>`'s `<donedata>`, and an `<invoke type="scxml">` — the
child is one more generated machine the parent starts with its own invoke code,
after handing it the values through `acceptParams`, and an `<invoke>` the host
runs, whose `<param>`s are read from the policy's fields into the request's
`params` (as text) and `eventData` (as the pairs' JSON) when the invocation
starts — as a host-served `<send>`'s are, which carry the same two renderings.
`tests/integration/StaticHostParamsAotTest.cpp` drives
`statechart_static_host_params` and holds the value on the wire and the pair a
failed computation leaves out. A hybrid `<invoke>` (§2.13) reads the stem of the
string its `srcexpr` computes (`SCE::documentStem`) and starts the candidate it
names, handing it the values it keeps and evaluating the rest. A mesh `<invoke>` (§2.6) is lowered through the router the build
generates for the deployment (docs/adr/0005, decision 5): each `<param>` is
computed into a `ScriptValue` from the machine's own fields when the invocation
starts, and the router is handed the text of each beside the typed value; a value
that failed is reported (`error.execution`) and its pair left out, and the request
still goes (§scxml-5.7.1). Its `srcexpr` is a string computed the same way when the
invocation starts, shaped against `#<machine_name>` and looked up among the
deployment's bindings by the router (docs/adr/0005, decision 7): a name that matches
none, one of the wrong shape and one that cannot be computed are each
`error.execution` once, with nothing sent. Its `idlocation` is refused.
`tests/mesh/test_mesh_static_invoke_request.cpp` drives `brake_static_invoke` and
`tests/mesh/test_mesh_static_invoke_srcexpr.cpp` drives `brake_static_srcexpr`, both
linked without a script engine, and hold the request where the router hands it to its
link. A call is the
algorithm's own free function, `SCE::Generated::<Name>::<name>(…)`, wrapped in
`Checked::take(sce_failure_, …)` when the algorithm can fail, so a failed call
is received as any failed operation is; the machine's header includes the
algorithm's header, which is generated on its own (`sce_add_forge()` or
`sce_add_algorithm()` in CMake) and not by the machine. A list is a bounded
`std::vector<T>` the machine alone grows (a host reads it as
`const std::vector<T>&`); an append checks the room first and computes its value
into a local, so a full list or a failed value leaves it as it was and ends the
block, and a `<foreach>` walks a copy made when the loop began (`sceCopy`,
`sceIndexed`). A record is a plain struct, `<Machine><Alias>Record`, whose
fields are the schema's in the schema's order; a value is built whole by
designated initializers, a field is assigned in place after the same
check-then-write rule as any other target, and a record item of a `<foreach>` is
read field by field. An enum is a scoped enumeration
(`<Machine><Alias>Enum`, over the enum document's own carrier, each variant
holding the value the document gives it) declared in the machine's unit, with
`sceLogName(value)` answering the name the document gives a value — what a
`<log>` shows. A guard that reads `_event.data` is
the payload channel's own shape, `pendingPayloadTag_ == <Machine>PayloadTag::<Event>
&& (…)`, over the `pending<Event>Payload_` member the engine fills; content that
reads it opens with the same tag check and does not run for a delivery that
carried none, raising nothing (the engine already said `error.execution` where
it failed to read the delivery). Each variable is a member of the
generated policy, `v_<snake_case id>`, initialised where it is declared; a
published one has a reader of the author's spelling (`count()`), on the policy
and forwarded by the machine, by value or as `const std::string&`. The
machine carries no script engine (`NEEDS_SCRIPT_ENGINE = false`) and its entry
and exit methods are not `static`, because the lowered statements read and write
the members. A failing integer operation is the runtime's checked one
(`SCE::Forge::Checked`, from `<sce/forge/algorithm.h>`): it records the failure in
an `AlgorithmFailure` and answers a zero, so a statement that can fail is a
lambda called where it stands, answering whether it failed. The value is
computed into a local first and written only when it did not fail, so a failed
`<assign>` leaves its variable as it was, and the block ends (W3C SCXML 4.9). A
host call's arguments that can fail are computed into locals the same way, and
the host is called only when none of them failed; otherwise `error.execution`
is raised in the call's place and the block ends (docs/adr/0167, D4), as on
every backend: the call is a lambda answering whether it was refused.
The C++ suite replays every scenario against the generated machines, one unit per
machine made from the scenario directory (`tests/integration/static_scenarios/`),
and reads each machine back through its saved state (an event's `data` goes in as
the JSON text every other producer fills, and the machine lifts the typed fields
out of it); `tests/integration/AStaticHostIsHandedTypedValuesTest.cpp` drives
`static_host_call` and `static_host_call_arguments` with a recording host.

Go lowers the model through the same walk (`GoTarget`), and refuses what it does
not by name: scalar variables of a number, a bool or a string, an enum, a record,
and a list of numbers, bools or records with `<sce:append>`, `<sce:clear>` and
`<foreach>`; a transition's guard, `<assign>`, `<if>` / `<elseif>`, `<log>`,
`<raise>`, a `<send>` / `<cancel>`, the `<param>`s and a literal `<content>` of a
`<send>` (the text it spells, as `Python` below says), `In()`, an event's typed
payload, a call of an imported
algorithm, the `<param>`s of a `<final>`'s `<donedata>`, an `<invoke
type="scxml">` and the values it hands its child, an `<invoke>` the host runs with
its `<param>`s (read from the policy's fields into the request's `Params` and
`EventData` when the invocation starts, as a `<send>`'s are), and a `<sce:action>`
whose arguments are typed expressions of the machine's variables.
`statechart_static_host_params`, driven by `host_params_test.go`, holds the value
on the wire for both the send and the invoke, and the pair a failed computation
leaves out. A hybrid `<invoke>` (§2.13) reads the stem of the string its
`srcexpr` computes (`sce.DocumentStem`) and starts the candidate it names,
generated into the parent's package, handing it the values it keeps. A mesh `<invoke>` (§2.6) reaches the host's Mesh router as an
`<invoke>` the host serves, its `<param>`s and its `srcexpr` lowered as that one's are
(docs/adr/0005, decisions 5 and 7). Each variable is
a field of the generated policy, `v<PascalCase id>`, initialised in the
constructor; a published one has an exported reader of the author's name
(`Count()`), which answers a copy of a list. An enum is a named integer over the
enum document's own carrier, one constant per variant, with a `String` that
answers the name the document gives it; a record is a struct of the schema's
fields spelled as the author wrote them (an expression reads them so), each with
an exported reader (`Year()`) for a host. A list is a slice the machine alone
grows: an append checks the room first and computes its value into a local, so a
full list or a failed value leaves it as it was and ends the block, and a
`<foreach>` walks a copy made when the loop began. A conditional of two enum
variants or two reads is `scealgorithm.Choose`, which Go types from the values;
any other is a function literal, which has to name its result type. The machine
carries no script engine, and its package imports the
forge runtime's `algorithm` package for the checked operations. A failing
integer operation records its failure in a `sceFailure` and answers a zero, as
in C++, so a statement that can fail is a function literal called where it
stands, answering whether it failed; the value is computed into a local first and
written only when it did not fail, and `return` leaves the closure the block
runs in (W3C SCXML 4.9). A host call's arguments that can fail are computed
into locals the same way, `error.execution` is raised in the call's place, and
the block ends (docs/adr/0167, D4): the call is a function literal answering
whether it was refused.
An imported algorithm is called as the package its own generation puts it in
(`days_in_month.DaysInMonth(...)`), and the machine imports that package by the
Go module path the packages live under (`--go-module-prefix`): a Go import path
has no valid bare form, so a document that calls an algorithm without one is
refused as a configuration error (`generate/invalid-config`), as a forge kind
importing another is. A donedata `<param>` is computed into a local with the
same failure flag, and a pair whose value failed is left out of the done event's
JSON (5.7.1) while `error.execution` is raised in its place; the value crosses as
`ScriptValueToJSON` writes it (a narrow integer widened to `int64`, a real to
`float64`). A child's variable of a scalar type takes the value its parent's
`<param>` or `namelist` names through `<Machine>InvokeParams` and `AcceptParams`
(a pointer per variable, nil when nothing is handed), called before the child
initializes, so a value is read when the invoke executes and a variable nothing
hands a value to keeps the one its `<data>` gave it; a value that failed is
reported and the child still starts one value short (5.7.1). A `<send>` `<param>` is the same value on the same wire, appended
to the typed list `BuildJSONFromTypedParams` writes: a value that failed
refuses the message whole, one `error.execution` carrying the send id, nothing
delivered and the block ended (docs/adr/0167, D1), so a receiver never reads an
event whose field is missing.
The tree `tools/codegen/trees/go-static-datamodel.toml` declares commits one
package per machine the generator lowers for Go — asked of it, not listed — and
one per document those machines import, the import closure the generator walks
(`generate --with-imports`), and
`backends/go/tests/integration/static_datamodel/static_scenarios_test.go`
replays the scenarios `static_counter`, `static_counter_bound`,
`static_overflow`, `static_wrapping_counter`, `static_block_ends`, `static_payload`, `static_payload_enum`, `static_enum`,
`static_list`, `static_foreach`, `static_real`, `static_real32`, `static_block_ends_list`,
`static_record_fields`, `static_record_list`, `static_record_enum`,
`static_record_real`, `static_record_real32`, `static_record`, `sync_client`, `static_donedata` (the done event's pairs are
read back from `DonedataAtFinal`), `static_donedata_content` (its text, the same way) and `static_send_params` against them (an event's `data` goes in as the
JSON text every other producer fills; a
variable the machine keeps to itself is read by reflection, which only reads),
and drives `static_host_call` and `static_host_call_arguments` with a recording
host.

Python lowers the model through the same walk (`PythonTarget`), and refuses what
it does not by name: scalar variables, an enum, a record, and a list of numbers,
bools or records with `<sce:append>`, `<sce:clear>` and `<foreach>`; a
transition's guard, `<assign>`, `<if>` / `<elseif>`, `<log>`, `<raise>`, a
`<send>` / `<cancel>` that carry no value of the data model, `In()`, an
event's typed payload, and a call of an imported algorithm — the call is the
module's name and the algorithm's function (`days_in_month.days_in_month(…)`),
and the machine imports the module by the line a forge kind importing it writes
(`from . import days_in_month`), so a machine and the algorithms it calls are
modules of one package. A final's `<donedata>` `<param>` is lowered too: each
pair's value is native code reading the policy, written to the done event as the
JSON the runtime's `to_json_literal` gives it, and a pair whose value failed is
reported and left out while the others cross (5.7.1). A `<send>`'s `<param>` is
the same: each value is native code, the pairs are the dict the engine-evaluated
payload builds, and a value that failed refuses the message whole through
`_send_argument_error` (docs/adr/0167, D1); and transition content that reads the event's payload
opens with a check that the delivery carried one, which an unreadable delivery
did not, so it raises nothing of its own (the lift already did). An
`<invoke type="scxml">` is started by the machine's own invoke code and handed
its values by the build: each `<param>` and `namelist` name is native code read
when the invoke executes, put in a `<Machine>InvokeParams` and given to the
child's `accept_params` before it initializes (6.4.1), a value that failed is
reported and the child starts one value short (5.7.1), and the child is imported
as a module beside its parent. A `<send>`'s literal `<content>` is the text it
spells: the build finishes the event's data (the XML as written, or the string,
whitespace-normalised, that Go and Rust already wrote when no engine was there),
so a `<content>123</content>` is the string `"123"` on every backend rather than
a number on the ones that happened to carry an engine. A `<sce:action>` whose
arguments are typed expressions of the machine's variables is a call on the
machine's `<Machine>Actions` `Protocol`, each argument read when the call is made;
an argument whose computation failed (an exception, as every checked operation
is) costs the call and the rest of its block: the call stands in a `try`, the
host is not called, `error.execution` is raised in its place and `_ActionAbort`
ends the block (docs/adr/0167, D4), as on every backend. A call that reads the event's payload sits in a block that checks the
delivery carried one. An `<invoke>` the host runs reads its `<param>`s from the
policy's attributes when it starts, into the request's `params` (the payload
rendered as text) and `event_data` (its JSON), a value that failed left out and
reported (5.7.1); `test_static_host_params.py` drives `statechart_static_host_params`
and holds the value on the wire. A hybrid `<invoke>` (§2.13) reads the stem of the
string its `srcexpr` computes (`document_stem`) and starts the candidate it names,
a module beside its parent, handing it the values it keeps. A mesh `<invoke>` (§2.6) reaches the host's Mesh router as an `<invoke>` the
host serves, its `<param>`s and its `srcexpr` lowered as that one's are
(docs/adr/0005, decisions 5 and 7). Each variable is an attribute of
the generated policy, `v_<snake_case id>`, set in its constructor from the
variables declared before it; a published one has a reader of the author's name
(`count()`), which answers a copy of a list. An enum is an `IntEnum` over the
enum document's own values, with a `sce_name` that answers the name the document
gives it; a record is a frozen dataclass of the schema's fields, spelled as the
author wrote them, replaced whole when one field changes. Python's failure
channel is an exception: a checked integer operation raises `AlgorithmFailure`
in place of a value, so a statement that can fail is wrapped where it stands —
the exception stops it before it writes anything, `error.execution` is raised in
its place, and the sentinel every action block of the generated module already
catches ends the block (W3C SCXML 4.9) — and a condition that can fail is
computed through a helper that answers `false` and raises the same event
(5.9.1). The machine carries no datamodel in a script engine: the runtime still
hands every engine one session for its system variables, which is why a Python
machine is constructed with a script engine, and no lowered expression is
evaluated by it. Unlike the Rust, Kotlin and Go trees, the generated Python is
not committed (`backends/python/tests/integration/*/*_sm.py` is ignored, and in
the `static_datamodel` package every module but its marker and its test):
the tree `tools/codegen/trees/python-static-datamodel.toml` declares derives the
machines the generator lowers — asked of it, not listed — and the documents they
import, the import closure the generator walks (`generate --with-imports`), and
`scripts/gates/w3c-python.sh` materializes it before pytest, and
`backends/python/tests/integration/static_datamodel/test_static_scenarios.py`
replays the scenarios `static_counter`, `static_counter_bound`,
`static_overflow`, `static_wrapping_counter`, `static_block_ends`, `static_payload`, `static_payload_enum`, `static_enum`,
`static_list`, `static_foreach`, `static_real`, `static_real32`, `static_block_ends_list`,
`static_record_fields`, `static_record_list`, `static_record_enum`,
`static_record_real`, `static_record_real32`, `static_record`, `sync_client`, `static_send_params`, `static_donedata` (the
done event's pairs are read back from the engine's `done_data`) and `static_donedata_content` (its text,
the same way) against
them (an event's `data` goes in as the JSON text every other producer fills; a
variable the machine keeps to itself is read from its attribute, which only
reads), and `test_a_static_child_is_handed_its_params.py` drives
`static_invoke_params`, whose children are handed values once, when they start,
and `test_a_static_host_action.py` drives `static_host_call` and
`static_host_call_arguments` with a recording host.

C11 lowers the model through the same walk (`CTarget`), and refuses what it does
not by name (`generate/unsupported-feature`, "has no C11 lowering yet"):
variables of the integer types, `bool`, an enum, a string and a real of either width
(a `float`, which the wire writes as the `double` it widens to), the join
of strings and integers the data model sizes (`wait + 'ms'`), a transition's
guard, `<assign>`, `<if>` / `<elseif>`, `<log>`, `<raise>`, `In()`, `<cancel>`, an
event's typed payload of numbers, bools, strings and enums, a composed one (docs/adr/0086,
read, taken whole and sent as "Which backend lowers a composed value" states), a call of an imported
algorithm, a `<sce:action>` whose arguments are typed expressions of them, a
record whose fields are numbers, bools, reals of either width and enums, a list of integers, bools, reals
of either width or such records with its `<sce:append>`, `<sce:clear>` and `<foreach>`, the
`<param>`s of a final's `<donedata>`, a `<send>` to the machine's own event
processor or to one the host serves (`--host-processor`) with its `<param>`s or its
literal `<content>` (the text it spells, finished at build time and copied into the
event's data, as on every other backend), a BasicHTTP `<send>` with its `<param>`s
(docs/adr/0005, decision 4), an
`<invoke type="scxml">` of a child that
declares no `<sce:action>`, handed numbers, bools and strings, and an `<invoke>`
the host serves (`--host-invoker`) with its `<param>`s, a mesh `<invoke>` (§2.6),
which reaches the host's Mesh router as one of those, its `srcexpr` too (docs/adr/0005, decisions 5 and 7), and a hybrid `<invoke>`
whose candidates are `sce-static` documents (§2.13): the machine reads the stem of
the string its `srcexpr` computes (`sce_document_stem`) and starts the candidate it
names as a static child is started — begun, handed the values it keeps, entered,
driven — evaluating the arguments it keeps no variable for. An `<invoke>` or a
`<send>` of a type the host was not declared to serve, and a `namelist` name that a
`<param>` of the same `<send>` or `<invoke>` or an earlier name of the `namelist`
already names, are refused by name.
A `<param>` whose value is a 32-bit real is not refused:
the contract fixes the 64-bit form only, so it is written as the `double` it
widens to, exactly, as Rust and Kotlin write it. The pairs of a `<donedata>` or of a `<send>` are written as the JSON object
an event carries as its data, by the header-only wire writer of the forge runtime
(`sce/forge/wire.h`), in the one order every engine writes the members in —
ascending by the name's UTF-8 bytes, whatever order the document declared its
`<param>`s in (ARCHITECTURE.md, "JSON Object Key Order") — which the generator
fixes once by listing the pairs sorted, a pair a failed value leaves out leaving
the others' order as it was. A `<param>` name that repeats is one array on every
engine, its values in the order the document declares them: the generator lists a
name's pairs one after another, and the writer, which remembers the last pair,
turns the second value of a key into the array it joins (`[3,4,5]`), so a name
with one value left — the others failed to compute — is that value and not an
array of one. Where a `namelist` name stands among the `<param>`s that share it
is not an order the engines were held to, so one that a `<param>` or an earlier
name of the `namelist` already names is refused by name.
`a_c_machines_event_data_follows_the_shared_key_order.rs` holds the order to the
table the other engines' writers are held to, `unit/forge_wire_repeat_test.c`
holds the writer to that table's case and to what it cannot say, and the C-only
document `integration_resources/static_param_repeat/` holds a send, an invoke and a
`<donedata>` of the generated machine to it. A `<send>`
the host serves carries the same pairs as the text of its request's `params`, from
the one value each is written from. A `<donedata>`'s go into the `done_data` buffer the machine
holds, which a host reads through `<machine>_done_data(sm)` and a compound
final's done event is built from; a `<send>`'s into the event's own data buffer,
which every delivery of the send reads. A `<send>` with a `delay` waits in the
machine's own scheduler and is delivered when its clock reaches it: a host that
owns the clock (`<machine>_init_with_clock`, `<machine>_advance_time_ms`) has
the sends that fall due together delivered in the order they were made, and a
`<cancel>` removes the one whose id it names; `test_static_timers.c` drives
`static_timers` so. A value is a bool, a string — its `"`,
`\` and control characters escaped, its UTF-8 as it is — an integer, at the
widest of its signedness, or a 64-bit real, written as ECMAScript spells it
(ARCHITECTURE.md, "JSON Number Text"): a JSON number, `null` where it is not
finite, and `NaN` / `Infinity` / `-Infinity` where a request carries it as text.
`test_static_host_params.c` drives `statechart_static_host_params` so. A pair whose
value failed to compute refuses a `<send>`'s message whole: `error.execution`,
nothing delivered, and the `return` ends the block (docs/adr/0167, D1). An
object that does not fit the buffer is `{}` and raises it too. A string a typed payload carries is read from the buffer the machine lifts
it into, and is held to its variable's bound by the `<assign>` it lands in. A
string is a struct of the buffer its bound
declares, `sce_static_string_<capacity>_t { char data[<capacity> + 1]; }`,
declared once in the machine's header per bound and held by value in the policy:
an expression reads its `data`, so a comparison is `strcmp` over it, and an
`<assign>` is `sce_forge_bounded_string` — the value, or the empty string with a
capacity failure recorded, counted in bytes by `strlen` as every backend counts
them — received as any failing value is and then moved, terminator included, into
the buffer by `memmove`, which the value may overlap (`title = title`). A
published string's reader answers the text of its buffer, a `const char *` the
host reads and does not write. A list is a struct of its bound,
`sce_static_list_<element>_<capacity>_t { size_t len; T data[<capacity>]; }`,
declared once in the machine's header per element type and capacity and held by
value in the policy: an append writes the element into the slot at `len` and
only then counts it, so one whose element failed leaves the list as it was, and
one past the capacity appends nothing and raises `error.execution` — both end
the block the append stands in by `return`ing from its function (W3C SCXML 4.9);
`<sce:clear>` sets `len` to zero. A `<foreach>` walks a copy of the list as the
loop began, by a count of its own (4.6), so a body that appends to the list it
walks neither lengthens the walk nor reads what it has just written. A published
list's reader answers the library's borrowed view of its elements,
`sce_forge_<element>_view_t { data, len }`, which a host reads and cannot grow
past the bound. A record is a struct of its schema's fields in the schema's
order, `<machine>_record_<alias>_t`, declared in the machine's own header — the
machine's alone, so two machines that import one schema declare two — and
copied by assignment: a field is written as `<record>.<field> = …` under the
failure rules of any assignment, the variable is built whole from its
`<sce:set>`s as a compound literal, and an append or a loop takes a copy. A list
of records is the same struct of its bound over that element, published through
`<machine>_record_<alias>_view_t { data, len }`. A published record is read by
value. A record's enum field is held in the machine's own type for the enum,
declared before the record. An enum is a C `enum` of the enum document's own
values, declared in the machine's header under a guard named for the document, so
that a program including two machines which import it declares it once; its
constants carry the document's name (`<DOC>_<VARIANT>`, as the enum kind's own C
artifact spells them) and `<doc>_declared_name(value)` answers the name the
document declares, or NULL for a value no variant names. A value is compared and
assigned as any other; a `<log>` shows its value, because C has no overloading to
choose its name by. An algorithm's C artifact is a header of `static inline`
functions the machine includes (`sce-codegen generate` writes it beside the
machine's and does not include it for the machine), the function named by the
bare symbol the algorithm declares, and a call that can fail is received through
the `<name>_take` the header declares — the one spelling a forge kind calling the
same algorithm uses (`algorithm_qualified_call`). A host action is a call through the vtable the
machine is initialised with (`sm->actions.<op>(sm->actions.user_data, …)`), each
argument read when the call is made; an argument that can fail is computed into a
local of its declared type first, and the host is called only when none of them
failed — otherwise `error.execution` is raised in the call's place and the
function `return`s, which ends the block (docs/adr/0167, D4), as on every
backend.
A typed payload is read through the data of the event being processed
(`(*sm->event_data.as.<event>).<field>`, docs/adr/0124): a pointer into the
payload the machine holds, lifted from the `data` the event carries, or the
struct a host lent for the call that processes the event. A guard that reads it
is held to `event_data.tag` naming that event, inside the value it computes so that an operation over a payload that
did not arrive is not run, and content that reads it runs only for a delivery
that carried one — a delivery with none runs nothing of it, rather than reading
a zeroed buffer. Each
variable is a member of the generated `<machine>_policy_t`, `v_<snake_case id>`,
set in `_init` from the variables declared before it; a published one has a
reader, `<machine>_get_<id>(sm)`, which answers it by value, and the machine's
own variables have none. The machine carries no script engine and is linked
without one: the checked integer operations a lowered expression calls are the
forge runtime's header-only `<sce/forge/algorithm.h>`, and a failed one leaves
its record in a `sce_forge_algorithm_failure_t` local of the statement. C has no
closure and no statement expression, so what the other backends spell as an
expression that runs a statement is spelled here as the statement itself: it
computes the value into a local, and when that failed raises `error.execution`
and `return`s, which ends the block (W3C SCXML 4.9) because every block is a C
function, and writes only when it did not. A condition that can fail is the head
of its `if` — the statements that evaluate it, leaving `false` when they could
not, and `if (<verdict>)` — so the `<if>`, an `<elseif>` and a guard keep the
meaning they have everywhere (5.9.1). `In("id")` in a lowered expression is the
machine's own `<machine>_in_state(sm, <ENUMERATOR>)`, which the template writes
from the call, as it does for a guard that is only `In()`.
`backends/c/tests/integration/test_static_scalars.c` replays the scenarios
`static_counter`, `static_counter_bound`, `static_overflow`, `static_wrapping_counter`,
`static_block_ends`, `static_list`, `static_foreach`, `static_real` (a real is a
`double` field, compared as the 64 bits it is), `static_real32` (a `float` field,
widened to the `double` it is and compared the same way), `static_block_ends_list`,
`static_record_fields`, `static_record` (a guard that calls an algorithm over
two of its fields), `static_record_list`, `static_record_enum`,
`static_record_real` (a record's real field is read by a reader of its own and
compared as the 64 bits it is, after a payload carried it), `static_record_real32`
(the same with a `float` field, a payload number past the largest `float` refused),
`static_string_capacity`, `static_donedata` (the done data read through
`_done_data` and held to the pairs it states and no others), `static_donedata_content`
(the same buffer, held to the string an inline `<content>` spells), `static_send_params`
(a string carried by a `<send>` and read back through a typed payload),
`static_payload`, `static_payload_enum` (a payload's enum field, lifted from the
variant's declared name the data carries), `static_enum` (a value stated as the
name its document declares) and `sync_client` (four standard sync algorithms
called over the payload of each answer) against machines generated from the
shared fixtures, reading `scenarios/<machine>.json` itself (`static_scenario.h`,
an event's `data` included) rather than writing the expected values out a second
time, and states the two things no scenario can — a delivery that carried no
payload, and the wire writer's own escaping and its refusal of a full buffer.
`test_static_host_call.c` drives `static_host_call` and
`static_host_call_arguments` with a recording vtable, to the calls the C++ suite
states. A child session an `<invoke type="scxml">` starts is a struct the parent
holds (`sm->child_<id>`), which has no constructor to be handed values, and
`_init` enters its initial configuration at once; a `sce-static` child is started
in two steps instead — `<machine>_invoked_begin`, which gives each variable its
declared value, installs the parent's clock and, for a child that sends to its
parent, the routing `_init_with_parent` stamps, and `<machine>_invoked_enter`,
the entry walk — and the parent hands over between them each value a `<param>` or
`namelist` name, into the slot of the child's `<machine>_invoke_params_t` named for
its variable, read from the parent's fields when the invoke executes (the lowering
the other backends share, spelled as a typed local that is written only when it was
computed), and gives the record to `<machine>_invoked_accept`, which declares the
child's variables again in document order, each handed one with its value in place
of its own (docs/adr/0098). A string is bounded to the child's own bound where it is
lowered and then copied, terminator and all, into the slot's buffer, which a value
past it would have written beyond.
A value that
cannot be computed raises `error.execution` and is left out, and the child still
starts holding the value its `<data>` gave it (5.7.1). A child that declares
`<sce:action>`s is begun through a door of its own: `_invoked_begin` takes, after the
child, the table of the host that performs its acts — the pointer its parent's table
answers for it, as `const <child>_actions_t *(*actions_for_<invoke>)(void *user_data)` —
and answers whether it accepted one, refusing a NULL or incomplete table as
`_init_with_actions` does and leaving the child's storage as it was. The parent
reports a refusal as `error.execution` where the document declares one, and spawns
nothing (**Child sessions**, above; `test_static_child_host.c`). `test_static_invoke.c` drives
`static_invoke` and `static_invoke_params` live (their saved halves have no C
counterpart, since a C machine is not saved) and `static_invoke_entry`, which
sits beside the C++ suite's own fixtures and whose child reads in its `<onentry>`
what it was handed, sends its parent from there, and is handed a value that
overflows; the string fixture `static_invoke_string` is driven there too. An
`<invoke>` the host serves is written into the request when the invocation
starts, each `<param>` computed from the machine's fields into a typed local with
the failure flag every operation has: the value crosses as the text of the
request's `params` (`sce_forge_wire_text` — `true` / `false`, decimal digits, a
string as itself) and as a pair of the JSON object the request's `event_data` is
(`sce_forge_wire_pair`, which the `<donedata>` and the `<send>` use), so the
host's own copy of the pairs and the one it forwards are one value rendered twice.
A value that failed is reported and left out of both, and the invocation still
starts with the others (5.7.1); a request whose event data does not fit its buffer
starts nothing. `test_static_host_invoke.c` drives `statechart_static_host_invoke`
for the value on the wire and `static_host_invoke_overflow`, a document of this
channel kept beside its tests, for the pair a failed computation leaves out, and
`test_static_host_send.c` drives `statechart_static_delayed_host_send` for a send
the host serves: its `<param>`s are read when the send is made, the wait carries
that request (`job` 7, not the 8 the field holds when the wait ends), and the
`event_data` is the one text every engine writes, byte for byte.
`statechart_static_host_params`, which has both a send and an invoke, is the
document every channel drives, C11 included (`test_static_host_params.c`, the row
that holds a `float64` on the wire there: the text `1.5` in the request's `params`
and the JSON number `1.5` in its event data). A
`--c-symbol-prefix` build carries the prefix to every symbol a lowered
expression or a host action names — the machine's `_in_state` and
`_raise_platform_error` and their enumerators — while the payload channel's own
tag constants stay `<MACHINE>_PAYLOAD_<EVENT>`.

**What a C11 machine's core links** (docs/adr/0110).

- Amended by: ADR 0110 (D1, D2): the core is freestanding, and what is hosted is
  a seam or a unit of its own.
- Amended by: ADR 0110 (D2, amended 2026-11-27): the ownership contract's trap
  is a seam, `_sce_ownership_trap`, and no longer `assert` or `abort` chosen by
  `NDEBUG`.

A C11 machine's core (its `<machine>_sm.c`, the units of what it imports, and
the runtime headers they include) includes only the headers C11 requires of a
freestanding implementation (`<stdint.h>`, `<stddef.h>`, `<stdbool.h>`,
`<limits.h>`, `<float.h>`, `<stdarg.h>`, `<stdalign.h>`, `<stdnoreturn.h>`,
`<iso646.h>`) and calls no library function but `memcpy`, `memset`, `memmove`
and `memcmp`. Every other text routine is the runtime's own (`sce/text.h`).
`round(x)` and `floor(x)` are the forge runtime's (`sce_forge_real_round` and
`sce_forge_real_floor` in `sce/forge/algorithm.h`, in a forge kind as in a
statechart): they answer as C99's `llround` and `floor` for every value an
`int64_t` holds, and past it as a saturating conversion does, NaN as 0.
`a_c11_machines_core_reaches_only_freestanding_headers` walks the includes of
every `sce-static` fixture and of the gate's set below.

What the core does not do itself, a deployment supplies in one of two ways:

- **Seams**, functions the core declares and the deployment defines, each
  declared in the generated header of a machine that calls it:
  `_sce_clock_now_ms`; `_sce_log_write(level, label, label_len, text, text_len)`,
  which a `<log>` and the runtime's own diagnostics write through;
  `_sce_log_real(level, label, label_len, value)`, a `<log>` of a real number,
  which the seam formats; and `_sce_real_text` and `_sce_real_read`
  (`sce/real_text.h`), a real number written into an event's data and read back
  from it; and `_sce_ownership_trap(what)` (`sce/sample.h`), where a violation
  of a sample's borrow contract goes, which the delivery of a machine that takes
  a sample (`<sce:on-sample>`, stated as the requirement `ownership`) and the
  tag checks of a buffer pool under `SCE_DEBUG_OWNERSHIP` report to. The seam
  may return, and the boundary then goes on as a release build does: the
  failing pool call returns its failure and the poison fill is skipped. The
  hosted definitions are `backends/c/runtime/posix/clock.c`,
  `backends/c/runtime/posix/log.c` (to `stderr`),
  `backends/c/runtime/posix/ownership.c` (the violation to `stderr`, then
  `abort`, whether or not `NDEBUG` is defined) and the library `sce_c_text`
  (`backends/c/runtime/text/real_text.c`).
- **Units of their own**, which a deployment compiles beside the core only when
  it uses them, and which may use the hosted library: a machine's saved state
  (`<machine>_saved.c` and `<machine>_saved.h`, over the `saved_*.h` headers),
  which a deployment that does not persist leaves out; and the request reader of
  a typed host-run invocation (`sce/request_field.h`) with the HTTP client. A
  machine that runs a typed host-run `<invoke>` includes the request reader in
  its `.c`, so that machine is hosted.

The test-vector sidecar of an algorithm or a codec (`<stem>_test.h`, the rows
of its `<sce:test-vector>`) is held to the same rule, so a target runs the rows
its host does. A row that does not hold is one line through `_sce_log_write` at
the error level, labelled by the unit, with the line of the document the row
stands on and what it found (`<unit>: test_vector @SCXML L<line>: <what>`), built
by the forge runtime's `sce/forge/test_vector.h`; the program that runs a sidecar
links a definition of the seam, the host's or its own.
`a_test_vector_sidecar_reaches_only_freestanding_headers` walks a sidecar's
includes.

An event's data still crosses the core as JSON text (a `<send>`'s params, done
data, a child's events), written and read by `wire.h` and `event_payload.h` over
the freestanding headers: an integer digit by digit, a real number only through
the two real-number seams.

The gate `c11-mcu` (`scripts/gates/c11-mcu.sh`) holds this on a target. For each
machine of its set it compiles what the generator wrote for a Cortex-M4 with
`-ffreestanding -nostdlib` and links it with `-lgcc` and only the gate's memory
functions, seams and startup, so an undefined symbol names a hosted call; it
weighs `.text`, `.rodata`, `.data` and `.bss` of the machine's own objects
against `backends/c/mcu/footprint.budget`, failing a figure outside its band in
either direction; and it runs the machine's replay scenario under QEMU's
`mps2-an386`. What it measured, with the toolchain, the flags and the board, is
written to `target/c11-mcu/report.md`, which a consumer cites for its own image.

**Snapshot.** A Kotlin `sce-static` machine publishes what a host observes
as one immutable value, `snapshot: StateFlow<Snapshot>`: the full active
configuration (every active state, each `<parallel>` region included), the
published variables as a `Data` value in declaration order, and `truncated`.
A variable is published by `sce:direction="out"`; `internal`, the default,
keeps it the machine's own — a private field, in no snapshot — so what a
host is written against is what the document chose to show, and an internal
variable can be renamed without breaking it. A document that publishes
nothing snapshots its configuration and `truncated` alone. `sce:direction="in"`
is refused as `scxml/static-datamodel-rule`: it would make the variable the
host's to write, which nothing lowers. It is
published once per completed macrostep, at the W3C SCXML Appendix D point
— inner loop drained, invokes started, just before the next external event —
through the runtime hook `onMacrostepComplete`, and never between two
microsteps. A macrostep stopped at the microstep ceiling still publishes,
with `truncated` set, because the machine moves on and a host that stopped
hearing would hold a stale view.

A Rust machine offers the same value on demand, `engine.snapshot()` through
the generated `<Machine>Observe` trait: an owned `<Machine>Snapshot` of the
configuration (`get_active_states()`), the published variables as
`<Machine>Data`, and `truncated` (`Engine::last_macrostep_truncated`). Rust
needs no hook for it: a host drives the machine with `step()` / `tick()`, and
it can borrow the engine only between two of them — a macrostep boundary —
so no snapshot is ever taken between two microsteps. A host holding one keeps
what it saw, since it owns its copy.

**A page's surface.** Amended by ADR 0117, decision D7. A page is written
against a surface generated from its document, which is not a backend:
`sce-codegen surface <document> --out-dir <dir>` writes, for a
`datamodel="sce-static"` statechart, `<name>.mjs`, a JavaScript module, and
`<name>.d.mts`, its TypeScript declaration, `<name>` the stem of the
document's file. It declares the events the machine takes from outside (each
event a schema the document imports declares where a transition takes it, with
that schema's payload, and every other event a transition takes, with no data;
the platform's own are not among them), a function that raises one
(`bind(port).raise(event)`), the snapshot a host of every backend reads (every
active state, the published variables, `truncated`) and a subscription to it.
Each value is in its wire form, the one a payload schema states
(docs/adr/0086, section 3.1): a 64-bit integer is the text of its digits, a
byte string a text of one character for each byte, an absent value `null`.
No rule of the document is in it: the machine the page holds is reached
through a port the page's node gives (`MachinePort`: `raise(name, data)` with
the JSON text of the payload, `subscribe(listener)` with the JSON text of each
snapshot). A page in TypeScript that raises an event the machine does not
take, or data its payload does not hold, does not compile; a page in
JavaScript is refused at the boundary, by the payload schema the event's
schema unit declares (docs/adr/0087, section 1, the text `payload-schema`
prints), with `SurfaceRefused` and the JSON Pointer of the place, before
anything reaches the port. A document of another data model, and a published
value or a payload with no wire form (a map or a set, docs/adr/0108, D7; a
value of an open enum), are refused by name. The lane `wasm32-scenarios` holds
the surface of `static_optional` to a page that uses it right and to one
whose every wrong use must not compile, under the TypeScript
`scripts/install_typescript.sh` pins, and runs the module's refusals under
Node.

**Saving and restoring.** A host whose process can be killed saves the
machine at a macrostep boundary and restores it into a new process in place
of `initialize`: Kotlin `sm.save()` / `sm.restore(saved)` on a machine not
yet started, Rust `engine.save()` / `Engine::<P>::restore(policy, &saved)`
through the generated `<Machine>Persist` trait, Go `<Machine>Save(engine)` /
`<Machine>Restore(&policy, saved, clock)` as functions of the generated package,
Python `save(engine)` / `restore(saved)` as functions of the generated module, C++
`machine.save()` / `machine.restore(saved)` on a machine not yet started (a restore is
in place of `initialize()`), with `bindSessionId` to give the root's id.
A saved state holds every
variable, the machine's own included, the configuration, the current leaf,
what each `<history>` recorded, the delayed `<send>`s still waiting, the
`<invoke>`s whose child is running, the ones a host is running (with the request
each was started with) and the
external queue in order — only the internal queue is empty at a macrostep
boundary, so an event a host raised and has not yet driven the machine
through is part of the state, and the one event left out is an event the coupling
of a link raised, whose record names an instance no restore reopens
(docs/adr/0086, section 8, item 8) — as one JSON document (`SavedState::to_json` / `SavedState.toJson`, schema
`schemas/sce-saved-state.v1.schema.json`, a `pre-release` surface in
`SCE_WIRE_CONTRACTS.md`). That is format 1, which both backends write today; format 2
(`schemas/sce-saved-state.v2.schema.json`, "Format 2: a tree of sessions" below) also
holds the state of every running child, and replaces it backend by backend. The document is the same on every backend — keys are
the document's ids, the configuration is in document order, a 64-bit integer
is a text and a real that is not finite is `NaN` / `Infinity` / `-Infinity` —
so what one backend saved another restores; both are held to the shared
instances in `sce-build/tests/fixtures/static_datamodel/saved/`.

What a `<history>` recorded is part of the state because it decides where a
resumed machine goes: `history` is an object keyed by the history's id and
ordered by it, each value the state ids it recorded in document order — the
children of its parent for a shallow history, the atomic states below it for a
deep one (§scxml-3.10). A history that has recorded nothing is absent, so a
machine that resumes through it takes its default transition, as the saved one
would have; a document with no `<history>` writes `{}`. The field is always
present, as `external` is.

**Waiting sends.** A delayed `<send>` that has not been delivered is part of
the state too (§scxml-6.2): a saved machine that left it out would restore
into one that never delivers it. `pending` lists each in the order the machine
would deliver them — earliest first, entries due at the same moment in the
order they were sent — and an entry is one of three acts: `raise`, an event for
this session's external queue; `internal`, one for its internal queue
(`#_internal`); `host`, a request a host-served processor performs
(§scxml-6.2.5), with every field the document wrote. Each carries the send's
`sendid`, so a `<cancel>` still finds it after a restore.

An entry is saved as the moment it comes due on the host's WALL clock (`due`,
a text of milliseconds since the Unix epoch), not as a wait. A wait would start
again when the process came back, and a timer that ran out while it was dead
would be late by exactly as long as it was dead. The engine's own clock is
monotonic and has no epoch, so the host says what time it is on the wall: Rust
`save_at(wall_now_ms)` and `restore_with(policy, &saved, clock, wall_now_ms)`,
Kotlin `save(wallNowMs)` and `restore(saved, wallNowMs)`, Go `<Machine>SaveAt(engine,
wallNowMs)` and `<Machine>RestoreAt(&policy, saved, clock, wallNowMs)`, Python
`save_at(engine, wall_now_ms)` and `restore(saved, wall_now_ms=...)`, C++
`machine.saveAt(wallNowMs)` and `machine.restoreAt(saved, wallNowMs)`; the forms
without it read the system's wall clock, and a Rust build for a target that has none
(`wasm32-unknown-unknown`) does not have them. A restore arms each entry to come due
`due - wall_now_ms` after now on the machine's own clock — which is installed
before it, as before `initialize`, so that a delay armed against one clock is
not judged against another — and an entry already due when the machine comes
back is armed to come due now, behind the ones due before it, so the next tick
delivers them in the order the saved machine would have, one macrostep apart. A
host that owns time (`SceClock::Manual`, `ManualClock`) passes whatever its
notion of the wall is. The same run saves the same text on every backend of one
format, `pending` included: `static_timers.json` and `static_timers_midway.json`
in the shared instances are the text each backend writes (the format-2 texts in
`saved/`, the format-1 ones in `saved/format1/`), and each restores from them.
A `host` entry is held the same way through the machine a generator wrote:
`sce-build/tests/fixtures/host_processor/statechart_static_delayed_host_send.scxml`
and `saved/statechart_static_delayed_host_send_waiting.json` carry a host-served
send armed with `job` 7 and saved after `job` became 8, so a restore is shown to
hand the host the request the document made and not one evaluated again.

**Running invocations.** A child session an `<invoke type="scxml">` started is
part of what a machine is doing (§scxml-6.4: the invocation lives as long as its
state is active), and the process that ran it is gone. A format-1 saved state lists the
`<invoke>`s whose child is running as `invokes`, by the id the document gives
each, in document order; a restore starts each again, from the beginning of its
child, under the same id. So `done.invoke.<id>` still names the invocation the
document wrote, and a child's PROGRESS is lost: a machine saved after its child
took one of two events and restored needs that event again. The child's own
delayed `<send>`s are part of that progress, and start over with it. The
children are started after the saved external queue and the waiting sends are
restored, as entering the state starts them — deferred, then run together — so
what a child sends as it starts stands behind what was already queued, and a
child that ends as it starts raises `done.invoke` the way it would have.

"Running" is started and not ended. A child that has ended is absent from
`invokes` — its `done.invoke` is in the saved external queue, or already taken,
and the invocation is complete — so it is not started a second time; the
backends agree on that although the engine keeps an ended child until its state
exits on one and drops it at the macrostep's end on the other. A restore refuses
an id the document does not invoke, one whose state the saved configuration does
not stand in, and one named twice. The field is always present, as `pending` is:
a document with an `<invoke>` that restored from a state with no `invokes` would
stand in "working" with nobody working. `sce-build/tests/fixtures/static_datamodel/static_invoke.scxml`
and `saved/format1/static_invoke_working.json` hold it on both backends; a format-2
state holds the child itself, and `saved/static_invoke_working.json` is the tree
the Rust backend writes and resumes (format 2, below).

A hybrid `<invoke>` (§2.13) is listed the same way in format 1, by its id, and the candidate
that was running is not recorded: a restore runs the start again, which reads
`srcexpr` from the restored variables and hands every candidate the arguments'
current values, as entering the state would. So a `srcexpr` that reads a
variable changed after the child started names, after a restore, the candidate
that variable names NOW, and the child is handed the values current at the
restore and not those it was first handed — the same loss of progress a static
child has, and one the document can see. `static_invoke_hybrid_saved.scxml` and
its two candidates run all three on both backends: the same candidate again with
a changed argument, the other candidate once `srcexpr` names it, and the
unchanged arguments again, and show a child that ended not started a second
time. On Rust, which writes format 2, the same document shows the candidate that
was running resumed with the arguments it was handed, and the three cases above
run on a format-1 state of the same moment.

**Format 2: a tree of sessions.** The loss above is format 1's, and format 2
removes it (docs/adr/0045). A child that holds state worth keeping, such as a
shared record list (docs/adr/0042), would otherwise lose it on every restore, and
for good where no peer holds a copy. Format 2 is specified by
`schemas/sce-saved-state.v2.schema.json`. The Rust, Kotlin, Go, Python and C++ backends
write it and read both formats (steps 3, 4 and 5 of the ADR), and the other backends
gain a saved state in step 5. A reader that
reads format 2 keeps reading format 1, whose children it starts from the
beginning because that is all a format-1 text holds. The shared instances under
`saved/` are format 2, each root given the id `fixture-root` as a host may give
one, and the format-1 texts every backend saved before are under
`saved/format1/`, where each still restores. What follows is the format and the
restore every backend moves to.

- **What it holds.** A saved state is one root session; a session holds what a
  format-1 state holds, its `sessionid`, and in place of the list of ids each
  running child as an entry: `id` (the `<invoke>`'s id, judged as format 1 judges
  it), `start` (which start of that `<invoke>` this is in its parent, counted from
  1, the number `child_hosts` already tells a child by), `invokeid` (the id the
  child was started under, carried rather than computed again), `document` (the
  child's document, or for a hybrid `<invoke>` the candidate that was running,
  resumed whatever `srcexpr` reads now) and `session` (the child's own state, of
  the same grammar, its children included, to any depth). `invokestarts` counts the
  starts of each `<invoke>` so a start after a restore is numbered on, as `sendseq`
  is. A child's session id and a generated invoke id are derived from the tree
  alone, the same on every backend, so a saved tree is one text whatever wrote it.
  A root's id is bound when the machine is created and is never empty: the host
  gives one, held to the XML `Nmtoken` production and refused with a reason when it
  is not one, or the runtime draws a UUID version 4 in lowercase hexadecimal with
  hyphens, the one spelling on every backend. A target with no source of randomness
  (a `no_std` build, `wasm32-unknown-unknown`) takes it from the host. A restore binds
  the saved id, so the session carries on under the address its peers know
  (docs/adr/0045, "Questions the owner answered" 2). Each backend moves to this with
  its format-2 step. Rust draws the id when the policy is built (`Policy::new`) and
  takes one from the host where it builds it (`Policy::new_with_session_id`, which
  refuses an id that is not an Nmtoken and builds nothing). On
  `wasm32-unknown-unknown` and in a `no_std` build, which have no source of
  randomness the runtime reads, `new` is not compiled and `new_with_session_id`
  is the only constructor, so no machine there is built without an id; a `no_std`
  policy holds the `&'static str` its host gave, a pointer and a length (8 bytes on
  `thumbv7em-none-eabihf`). A parent builds each child under the id the tree gives
  it. A `sce-static` root on Kotlin takes the id from the host as the last constructor
  parameter, `sessionId` (an `IllegalArgumentException` for an id that is not an
  Nmtoken), and draws a UUID version 4 when it is given none. A `sce-static` root on
  C++ takes it through `bindSessionId` before it starts (`std::invalid_argument` for
  an id that is not an Nmtoken), whether or not it saves, and draws a UUID version 4
  when it is given none. A C11 root takes the
  id from the host through `<machine>_init_with_session_id`, which answers a
  `sce_start_refusal_t` (`sce/session_id.h`): an id that is empty, not an Nmtoken,
  longer than `SCE_MAX_SESSION_ID_LEN` holds or published at a location longer than
  `SCE_MAX_URI_LEN` holds is refused with its reason, before the machine's storage is
  touched, and never cut. A C11 test component's machine is started under the
  component's name. The host is responsible for the id it gives naming one session:
  a machine cannot see the other sessions of its process to compare.
- **The shape of a tree.** Each session carries the shape of its own document,
  computed as today, and is judged against the document its parent's `<invoke>`
  names there, with its own `revisions` (docs/adr/0044). A session of another shape
  refuses the restore of the whole tree, naming the session's path; it is never
  started again in place of being resumed.
- **Restore.** The whole tree is judged before anything is built. The root is
  restored as today; then each running child, in document order and depth first,
  is built as starting it would build it (its link to its parent, the clock, the
  host its parent's host answers for it) and restored in place of being
  initialized: no `<onentry>`, no `<data>`, no `<param>`, no `idlocation` write,
  nothing sent. Its Mesh router is asked of the parent's factory when the host
  registers that factory on the restored machine, before it drives it, and a
  grandchild's of the router its parent is given (docs/adr/0045, section 3). The
  restore takes no step. An event a child sent its parent and the
  parent had not taken is in the parent's `external`, and one the parent sent the
  child is in the child's; nothing is in transit between two sessions when a tree
  is saved. A child that had ended is absent, as in format 1, and a resumed child
  raises its `done.invoke` once, when it ends.
- **A reply reaches the parent within the delivery.** What a child sends
  `#_parent` while its parent drives it (its start, the parent's tick of it, and
  each event the parent delivers to it, a `<send>` made at once to
  `#_<invokeid>` or to the child's `_ioprocessors` location, or a delayed one
  coming due) is on the parent's external queue when that drive returns, and so is
  the child's `done.invoke` if the drive ended it, behind those replies. A
  `<send>` to a child that answers at once therefore has its answer taken in the
  same macrostep, ahead of anything the parent sends itself later in that block,
  and a host that drives with `step` alone sees it; before format 2 the answer
  waited for the parent's next `tick`. The standard leaves the order of events
  from two sessions open, so either is conforming (docs/adr/0045, section 3). On
  Rust today; each backend takes it with its format-2 step.
- **Sends between the sessions of a tree.** `pending` gains `parent` (a delayed
  `<send>` to `#_parent`) and `child` (one to `#_<invokeid>` of a running child), so
  a document that makes either keeps its save API. On a backend that still writes
  format 1, a save taken while such a send is waiting is refused with a reason
  naming the send (format 1 has no act for it); one taken while none is waiting
  succeeds.
- **What is not in it.** A Mesh endpoint's state (sequence counters, duplicate
  windows, ordering buffers, envelopes held for a peer) changes with the network,
  not with a session's steps, and is saved by the host core beside the tree in one
  checkpoint (SCE_MESH.md §10.11); keys and trust state are the host's
  and are never in either.
- **Which documents save.** A document saves when its own state can be held and
  every document it can start through an `<invoke type="scxml">` saves, every
  candidate included: a `sce-static` parent whose child is under another data
  model, or waits on a session outside its tree, is generated without the save
  API. This holds already for format 1, so that no machine offers a save its
  format-2 successor would have to take away.
- **Backends.** Format 2 is written and read by every generated backend once its
  step lands: Rust, Kotlin, Go, Python, C++ and C11 have. The Interpreter does not save: it does not run a `sce-static` document,
  whose typed variables are what a shape is computed from.
- **Shared instances and scenarios.** Today's instances stay and are restored by
  every backend that reads format 2; the format-2 instances, a tree with a child
  that has taken an event and a grandchild under a hybrid candidate among them,
  are added by the first backend that writes them, together with a scenario
  member that saves and restores the machine at a step.

**Format 3: an event's origin as one pair.** Format 3 is format 2's tree, but each
queued event and each waiting send of an event holds its origin the way the
processor that delivered it wrote it (docs/adr/0090, section 7;
`schemas/sce-saved-state.v3.schema.json`). It holds `origin`, which is the pair
`{"processor": ..., "address": ...}` or `null`, and `sender`, which is the id of the
session that sent the event or `null`. These replace format 2's `origin` text and
`origintype`. Both members are always written. An `internal` waiting send writes
both as `null`, because the event it delivers is internal and carries no origin.
Format 3 applies to the whole text: every text holds `"format":3`, including one
that holds no event. Every backend writes it byte for byte, in the text form the
ADR fixes, and every backend reads formats 1 and 2 too. A format-2 origin is
read by the table of that section, so the location `sce://scxml/<id>` that C11
stored and the bare id that the other backends stored are read as the same pair
and the same sender. The shared instances under `saved/` are format 3. The
format-2 reading fixtures are under `saved/format2/`, each beside the format-3
text it is read as, in `saved/format2/read_as/`. A build that reads only formats 1
and 2 refuses a format-3 text by its `format`.

**Format 4: a host-run invocation's start number.** Format 4 is format 3's tree
with the identity of each host-run invocation kept across a restore
(docs/adr/0107, D4; docs/SCE_HOST_FEATURES.md, section 1;
`schemas/sce-saved-state.v4.schema.json`). Each entry of `hostinvokes` holds
`start`, after `id`: which start of that `<invoke>` in its session it is, counted
from 1. Each session holds `hostinvokestarts`, after `hostinvokes`: for every
`<invoke>` a host runs that has started in the session, how many times, keyed by
the id in the order of its UTF-8 bytes. A running invocation's `start` is the
count of its `<invoke>`, since a state entered again cancels the earlier start
before it makes the next, and a restore refuses any other number and a count
for an `<invoke>` the document does not hand a host. A restore starts a running
invocation again under the number it had, and the request carries that number
to the host beside the session's id and the invoke's id, so a host that keeps
the first result of an operation under that identity answers the repeat with
it. A start the restored session makes takes the next number of the count. Every
backend writes format 4 and reads formats 1, 2 and 3: a host-run invocation of
one of those is read as the first start of its `<invoke>`, and the count as 1
for each one listed, since they counted none. The shared instances under
`saved/` are format 4, the format-2 reading fixtures are read as format-4 texts,
and the format-3 reading fixtures under `saved/format3/` are each read as the
shared instance of their name.

**Running host invocations.** An `<invoke>` a declared host invoker serves
(§scxml-6.4.1) is part of the state for the same reason, and what is lost with
the process that ran it is the host's side of it. A saved state lists each one
as `hostinvokes`, ordered by type and then id, with the REQUEST the host was
handed — `src`, `params` (by name; without the engine's own `_sce_deadline_ms`),
`data` (the namelist and `<param>` pairs as JSON, as the backend built them),
`content` — and `due`, the wall-clock moment its deadline comes due, or `null`
for one without a deadline. Nothing the element reads is evaluated again: the
request is what the document sent, and `job` or `label` may have changed since.

**A child session's host-run invocations** (docs/adr/0045). The set of types a
host serves is the processor's, not one session's (§scxml-6.4.1), so the invokers
a host registers on the machine it built serve every session of that machine's
tree: a parent hands them to each child it starts or resumes, and an invoker
registered later serves the children already running. Each request names the
session that made it (`session_id`: the root's id, or a child's
`<parent>.<invokeid>`), and that is how a host serves a type to part of the tree
only: it refuses the request of a session it does not serve with the response's
refusal, which the child takes as the `error.execution` of an invocation that
could not be started. There is no second registration. A host ends a child's
invocation through the machine it holds, naming the session and the token the
request carried (Rust: `complete_host_invoke_in` and `fail_host_invoke_in`); the
ending is routed down the tree by the session's id, as a send to a child session
is, and the child takes its `done.invoke` or `error.invoke` when its parent next
drives it. A child a restore resumed starts the invocations its saved session
lists again as the root does below, at the top of its own first macrostep, which
is when its parent first drives it. An ending for a session the tree does not hold, or for a start that
session is no longer running, is refused with the reason and raises nothing. A
build declares its invoke types once for the tree: a child written in place is
generated with its parent's declaration. The Mesh request invoker is not handed
on: a child's is the router its parent's factory gave it (docs/adr/0043). Rust,
Kotlin, Go and Python implement this (Kotlin: `HostInvokeRequest.sessionId`, and
`completeHostInvokeIn` and `failHostInvokeIn`, which answer `false`, raising
nothing, for a session the tree does not hold; Go: `HostInvokeRequest.SessionID`,
`CompleteHostInvokeIn` and `FailHostInvokeIn`; Python: `HostInvokeRequest.session_id`,
`complete_host_invoke_in` and `fail_host_invoke_in`, which raise `StateRefusal` for a
session the tree does not hold; C++: `HostInvokeRequest::sessionId`,
`completeHostInvokeIn` and `failHostInvokeIn`, which answer `NoSuchSession` or
`NotRunning` for a session the tree does not hold or a start it does not run); C11:
`sce_host_invoke_event_t::session_id`, `<machine>_complete_host_invoke_in` and
`<machine>_fail_host_invoke_in`, which answer `false` for a session the tree does not hold or a
start it does not run.

**What C11 does otherwise** (docs/adr/0045, step 5), the deviations a reader of its saved
state or its API meets:

- **The id a root draws.** A C11 root takes the id its host gives, as every backend's does;
  one its host gives none draws `<name>_session_<n>`, not the UUID of the other backends,
  since the runtime reads no source of randomness. A host that needs the one spelling gives
  the id. A restore binds the saved id.
- **The size of a save.** `<machine>_save` is called twice, once with no buffer to take the
  exact size of the text and once with a buffer of that size; the generator does not state a
  bound beforehand.
- **A child's turn.** A child is driven in the macrostep that started it, so an event
  forwarded to a child does not wait in the child's own queue.
- **A child's events to its parent.** An event a child sends its parent carries no `origin`
  and no `origintype`.
- **A restored machine owing a start or an interruption.** A C11 machine that has no delayed
  `<send>` has no wake-up query (`_time_until_next_scheduled_ms` is emitted with the scheduler),
  so a host steps such a machine once after a restore: that macrostep tells the document a Mesh
  request was interrupted. A machine with a scheduler answers `0` until then, as the others do.
- **Documents that do not save.** A C11 document that needs the script engine has no saved
  state, as a document under another data model has none on any backend.
- **A unit of its own.** `<machine>_save` and the restore are defined in
  `<machine>_saved.c` (docs/adr/0110, D2), which a host that saves compiles beside the
  machine; a deployment that does not persist leaves it out ("What a C11 machine's core
  links", above).

A restore does not call the host. A Rust host registers its invokers on the
engine the restore returns, so at that moment nobody could run one, and Kotlin
does the same so that the two agree: each invocation starts again at the top of
the first macrostep the host drives, where one the document entered would have
started, ahead of the saved external queue. It goes through the one start a
document's own invocation goes through, so the host receives a request with
`restarted` set (`HostInvokeRequest.restarted`; always `false` for a start the
document makes), a NEW token, and the deadline it had left — `due` less the wall
clock the restore was given. A host that kept its own record of the work under
the id may take it up; one that did not takes it as any other start, which is the
right reading. An invoker that is not registered by then is the `error.execution`
a document's own start gets, and a state that leaves before the restart began
cancels it without telling the host anything: the engine never started it.

Until that macrostep nothing is armed, but the machine is not idle: the start is
owed now. The wake-up query a host sleeps on (`Engine::time_until_next_scheduled_ms`
in Rust, `timeUntilNextScheduledMs()` in Kotlin's synchronous mode) answers `0`
for a restored machine that holds a start it has not made, so a host that drives
the machine by that answer drives it at once and does not wait for a clock that
has nothing to say yet.

`hostinvoketoken` carries the token the next start receives, and a restore carries
on from it. A token is distinct for every start within one engine (§scxml-6.4: a
cancelled process's late reply is ignored), and a restored process that counted
from 0 again would give a restarted invocation the token an earlier run already
handed to a host that may still answer with it. With the counter carried on, that
reply is stale. What it cannot cover is a token the earlier process handed out
AFTER the save, which is a fork and not a restore.

A deadline that came due while the machine was away ends the invocation without a
start: the host is not asked to begin what it would be told to stop at once, and
is told nothing — it never began it in this process — while the document receives
`error.invoke.<id>` with `_event.data` `"deadline"`, as an expiry delivers it.
`external[].hostinvoketoken` is the stamp an accepted completion carries. The
engine refuses a host `done.invoke` that has none when it is dequeued, because it
may be a cancelled run's late reply, so a completion that was accepted and is
still queued keeps its stamp across a save — written as it was, never inferred
from the event's name, since an event a host raised through the ordinary door and
the engine had yet to refuse is one the restored machine must still refuse.

"Running" is started and not ended, as above: an invocation whose completion is
already queued is absent from `hostinvokes`. One restored and saved again before
it was driven is still listed, with the same request and deadline, so repeating
the round trip never loses the work. A restore refuses an invocation the
document does not hand to a host under that `(type, id)`, one whose state the
saved configuration does not stand in, one named twice, a start number that is
not the count of its `<invoke>` (format 4), a `due` that is not a whole number of
milliseconds, and a token that is not a text of digits within a signed 64-bit
count; both fields are always present.
`sce-build/tests/fixtures/host_processor/statechart_static_host_invoke.scxml` and
`saved/statechart_static_host_invoke_running.json` hold it on both backends.

`sendseq` carries how many ids the engine has handed to a `<send>` that asked
for one, and a restore carries on from it. The id is `_auto_send_` and that
count (§scxml-6.2.4: the processor generates an id that is unique among the
sessions' ids and that a later `<cancel>` can name), counted from 1, so the
id is at most 31 bytes and a variable that stores it holds 32. A restored
engine that counted from 0 again would hand a new send the id of one still
waiting in `pending`, and a `<cancel>` of that id would cancel both. The field
is a text of digits within a signed 64-bit count and is always present, as
`hostinvoketoken` is; a state saved before the field existed is not this format.

**The configuration a state was taken in** (docs/adr/0057 §7). A machine of a
product line, one generated from a document written against a feature model, is
built for one configuration: the features its build turns on. Its saved state
records them as `features`, by name, sorted, each once (`[]` for the
configuration that turns none on), in the root and in each session of a tree
whose document is one; a machine of no product line leaves the member out, so
its text is the one it was before. A machine generated for every build of the
product line records the configuration of the build it was compiled in, and
saves the text the machine of that configuration generated alone saves. A
restore judges `features` before the shape, and refuses a state taken in
another configuration with a reason naming the features on only where it was
saved and those on only in the restoring build: a build with fewer lacks states
or data the state may hold, and one with more has data and invocations the saved
run never initialised or started, and the shape, which differs too between
builds that differ in states or variables, would name only a digest. It refuses
a state with no `features` in a machine of a product line, and one with
`features` in a machine of none. Carrying a state across configurations is a
migration, which a restore does not do. Every backend that saves records and
judges the configuration with the same refusals: Rust `saved_state::check_features`,
Kotlin `SavedState.checkFeatures`, Go `CheckSavedFeatures`, Python
`check_saved_features`, C++ `checkSavedFeatures` and C11
`sce_saved_check_features`, each called before the shape is judged. The machine
for every build is held to each build's own machine on the saved text and on the
refusal in `backends/rust/feature-conformance` (Rust),
`cpp_feature_conformance_*` (C++) and `c11_feature_conformance_*` (C11); Kotlin,
Go and Python generate one variant at a time, and each runtime's own tests hold
the member's text and its refusals.

The request's `event_data` is a JSON object whose members are written in one
order on every backend — ascending by name, whatever order the document declared
its `<param>`s in (ARCHITECTURE.md, "JSON Object Key Order") — so a host that
compares a request as bytes rather than reading it as JSON sees the same text
from any backend. The fixture declares its `<param>`s out of that order on
purpose, so a shared instance being one text shows the rule at work.

A restore runs no `<onentry>` and evaluates no `<data>` (the saved run did
both, and its host calls cannot be made twice), and it is refused, leaving
the machine as it was, for a state saved from a document of another shape, a
configuration that is not one of the document, a value its variable's type
or bound cannot hold, a waiting send that names an event the document does not
name, an invocation the document could not have been running, or a history value the document could not have
recorded: an id it does not declare or names twice, a state it does not name,
none at all, one that is not below the history's parent (or, for a shallow
history, not a child of it), a deep history's state that has children, or
states no configuration could hold at once — a compound state with two active
children, a `<parallel>` with a region missing. The last is the child arity a
whole configuration is held to, applied to the history's subtree
(`helpers::configuration::validate_history`, Kotlin `validateHistory`). The
JSON reader refuses an object that repeats a name, on both backends: one that
took the first and one that took the last would restore two machines from one
text. A save is refused for a machine that is not running and
for one whose last macrostep was `truncated`, and on Kotlin for a machine its
own coroutine drives (`start`): its macrosteps run on another thread while the
host would read it, and its queued events sit in a channel nothing can read
without taking them, so whether a save caught it at a boundary would depend on
timing. The refusal follows the mode the host chose for the run, never the
moment.

A saved state is bound to the document's SHAPE, not its source hash: a
SHA-256 the generator computes over every state with its kind and parent,
every `<history>` with its id, kind and parent, every `<invoke type="scxml">` with
its id and the state that holds it, every hybrid `<invoke>` the same under a name
of its own, every `<invoke>` a declared host invoker
serves with its type as well, and every variable with its type and bound
(`static_lowering::saved_shape`); a document with no `<history>` or `<invoke>`
hashes what it did before either was saved. A guard, an action, an initial
value or a comment changed leaves it restorable, so an app update does not
lose its users' state; a state, history or variable renamed, re-typed,
re-parented or re-bounded refuses it, unless the document declares the
migration that carries it (below). What the shape cannot see — a variable of
the same name and type whose meaning changed — the author says with a
`<sce:convert>`.

**A declared migration** (docs/adr/0109, D11). The text the shape is the
digest of is the document's SHAPE FILE: its header `sce-saved-state-shape 1`,
then one line per state (`state <id> <kind> <parent>`), history, invocation
and variable (`variable <id> <type> <bound>`), and the lines of what a
variable's type holds, each ending in a newline, in format 2's spelling, which
every state a backend writes today names. `sce-codegen shape <document>`
prints it (`-o` writes it, `--host-invoker` declares the types a host serves,
as `generate` takes them); an author commits it for each released version as
`shapes/<version>.shape`, the writer's schema of every state that version
saves (a `pre-release` surface in `SCE_WIRE_CONTRACTS.md`). A later version
declares each step from one released shape to the next, as a child of its
root, in the order of the chain:

```xml
<sce:migration from="shapes/2.shape" to="shapes/3.shape">
  <sce:rename kind="state" from="waiting" to="pending"/>
  <sce:rename kind="data" from="count" to="attempts"/>
  <sce:map-state from="legacy" to="idle"/>
  <sce:drop-data id="scratch"/>
  <sce:add-data id="limit" expr="16"/>
  <sce:convert data="due" algorithm="DueFromSeconds"/>
  <sce:drop-invoke id="poller"/>
</sce:migration>
```

`rename` carries a state, history, variable (`data`) or invocation (`invoke`)
of the old shape to one of the new, or an event a waiting send names (`event`)
to its new name; `map-state` puts a state of the new shape in place of a
removed one wherever a configuration, the current leaf or a history's record
held it, and a history declared in the removed state is let go with it;
`drop-data` lets a variable go; `add-data` gives a variable of the new shape a
constant of its type (a whole number, a real, `true` or `false`, a quoted text,
an enum's `Alias.Variant`, or `null` for an optional variable of the last
step), and in the last step a `<data>` initialiser that is such a constant
serves when `expr` is left out; `convert` gives a variable of the new shape the
algorithm the document imports under that alias, applied to the old value, an
algorithm that cannot fail, of one parameter of the old value's type, returning
the new one's (on Rust and C++ a fixed-width number or `bool`; another type is
refused by name, `generate/unsupported-feature`); `drop-invoke` lets an
invocation the new document no longer runs end without a start, and a waiting
send to its child with it. A widening needs no element: an integer to a wider
one of the same sign or an unsigned one to a wider signed one (one of 32 bits
or fewer widened to 64 is read from its number as the text a 64-bit integer is
saved as), `float32` to `float64`, a larger bound of a text, a byte string or a
list, `T` to `optional<T>`, and a record schema or an enum to a later revision,
which `upgrade` reads as it always has.

The build judges every step against its two shape files where the machine is
generated, since the shape is the build's (a host-run `<invoke>` is part of it
only where the host serves its type), and refuses: a shape file it cannot read
or whose text is no shape, `validation/migration-shape-unreadable`; steps that
do not form one chain in the order they are written, whose last `to` is the
document's own shape, or that start twice from one shape or from the
document's own, `validation/migration-chain-broken`; a step that leaves an old
state, history, invocation or variable neither kept (same name, kind and
carried parent, a type it widens to), renamed, mapped nor dropped, a new
variable neither kept, renamed nor added, or whose child names what its shape
does not hold or one name twice, `validation/migration-not-total`; and a
variable carried to a type its old one does not widen to with no conversion,
or given a conversion or a constant of another type,
`validation/migration-type-change`. Each is the document's refusal and exits
as `validation/*` does, from whichever route generated it.

The plan the build writes rides the machine's saved shape (Rust
`SavedShape::migrations`, C++ `SavedShape::migrations`), and the restore's
upgrade (`saved_state::upgrade`, `upgradeSavedState`) applies it before it
judges the shape: each step in order to a state of format 2 or later whose
shape is the step's `from` (the revised one for a state that names revisions),
leaving it at the step's `to`, so a state of the first version runs through
every step. A state whose shape no step starts from is judged and refused as
before, and a format-1 state, which names an enum by its import's alias and
so no shape file's spelling, is not migrated. The configuration the mapping
leaves is judged by the rule every restored configuration is held to. A
running child's session is its own document's to migrate. A restored machine
saves under its new shape. The Mesh endpoint sections of a checkpoint, keyed
by the deployment's machine names, are not migrated, and neither is a state of
another configuration of a product line (docs/adr/0057 §7). Rust and C++ apply
a migration; every other backend, and the Interpreter's lowering, refuses a
document that declares one by name (`generate/unsupported-feature`;
docs/adr/0109, D0). The step leaves the saved-state text as it is, so no
backend's format moves. `static_migration_1.scxml` and
`static_migration_2.scxml`, with their shape files under `shapes/`, hold this
on both backends (`a_saved_state_is_migrated_into_the_next_version.rs`,
`ASavedStateIsMigratedIntoTheNextVersionTest.cpp`).

**A value that may be absent** (docs/adr/0055, section 6). A saved state holds
an optional value as `null` where it is absent and as its present value writes
itself otherwise, in a variable, a record's field and a record of a list alike
(`null` is part of the `value` of both saved-state schemas). The shape names an
optional value by its shape type, the type its present value is: `optional<int64>`
is named as `int64` is, and an `optional<enum:Status>` with its variants as
`enum:Status` is. So a variable or a record's field widened from `T` to
`optional<T>` keeps the shape, and a state saved before the widening restores into
the widened build with every value present. What the shape no longer says, the
restore asks of each value by the restoring build's own types: a `null` is read
only where the value is optional, and anywhere else the restore is refused,
naming the variable or the record's field (`'due' is absent (null), and its type
is not optional`), so a state saved after a widening restores into a build from
before it only while every value it holds is present. Every other change of type
still moves the shape. `static_optional.scxml`, and `static_optional_unwidened.scxml`
— the same machine before the widening — hold this on Rust and Kotlin, with the
shared instances `saved/static_optional.json` and `saved/format1/static_optional.json`.

**A record schema that grew** (docs/adr/0044). A record variable's fields in the
shape are those of its schema's FIRST revision, so adding a field to the schema
a `record:` variable (or a list of records) is of, as "An event schema that
grows" describes, leaves the shape as it was, and a schema that never grew
hashes what it did before schemas had revisions. What a later revision added is
named by the state itself: a machine any of whose record schemas is past its
first revision writes `revisions`, keyed by the event each schema declares, with
the revision it was saved at and `fields`, a SHA-256 of what that revision
declares (each field whose `sce:since` is at most it, with its type and its
enum's variant names; not its default or its `since`, which a saved state does
not name). Such a state carries the REVISED shape, the digest of the shape's
text with one line more, which a reader that predates revisions does not know:
it refuses the state, as it refused any change of shape, rather than read it
without the fields it does not know. A machine whose record schemas are all in
their first revision writes the first shape and no `revisions`, the text it
wrote before.

- Amended by: ADR 0112 (D5): a record is named so wherever a state holds it — a
  record variable, an element of a list, a set or a map, a field of a record, a
  union's case, a present optional value. A record whose first revision holds
  one entry per field is named field by field; one whose first revision holds a
  list or a record by one line, the event its schema declares and its first
  revision's fields with their types; a union by its tag and each case's record
  named the same way. No line names the file a schema or a union is read from,
  so a file renamed, or a revision that adds a field of any type, leaves the
  shape as it was.

A restore (`saved_state::upgrade` in Rust, `SavedState.upgrade` in Kotlin)
takes the first shape with no `revisions` or the revised shape with them, and
refuses a revision of a schema no record variable of the machine is of, a
revision later than the machine's own (a newer build's state in an older
build), and one whose `fields` is not the machine's own digest of that revision
(two builds that disagree about what it declares). It then reads the state as
one of this machine: each record saved at an earlier revision, wherever the
state holds it, takes the `sce:default` of every field a later revision added
(a list it added reads empty, an optional field absent), and a record that already holds such a field is refused,
since its revision does not declare it. A record that holds `null` in a field a
later revision widened to `optional<T>` (`sce:optional-since`) is refused too,
naming the field, the revision it was saved at and the revision that widened it:
at that revision the field was a value of `T`, so no build wrote it absent. A
record saved at or after the widening reads `null` as absent. A record held
below a variable's value or its elements (a field of a record, a list a record
holds, a union's case) is grown by the Rust and C++ restores, which walk the
steps to it; every other lane refuses a machine that holds one whose schema
grew by name (docs/adr/0109, D0). A state saved by a build before
docs/adr/0112, under the spelling it gave a composed record or a union, is read
by the Rust and C++ restores as one of this shape, and refused by its shape on
the other lanes. An event in the saved external queue or
in a waiting send holds its data as the wire carried it, and the lift reads it
with the defaults when it is delivered. The shared fixtures
`saved/static_schema_revision*.json` are a state of `static_schema_revision`
saved at its third revision (the text every saving backend writes) and the same
machine saved by builds of its first and second revisions, one with a delivery of the
first revision still queued; each saving backend restores each. The Interpreter has no
saved state.

An enum grows the same way ("An enum that grows", in the EventSchema kind
section). The shape names the variants of an enum's first revision only — of a
variable of it, and of a record field of it — and a state whose enum is past its
first revision names it in `revisions` after the record schemas, by `enum:` and
its document — the document the import resolves to, as every reader of an enum
identifies it, not the alias it is imported under: a standard document by its
`sce:std/...` name, any other by its path relative to the directory of the
machine's own document, `.` and `..` folded, joined by `/`, so one text on every
backend and in every checkout (`enum:enum_signal_level.scxml` for the fixture
below) — with the digest of its variant names at that revision (sorted; a saved
state holds an enum by its declared name, so not the values). The shape still
spells an enum-typed variable or field by `enum:<alias>`, as it did before
revisions, so an enum that never grew hashes as it always did, and renaming an
alias changes the shape as it always has. A restore refuses
a later revision and a disagreeing digest, as for a record schema, and an enum
value held in the state (a variable, a record field, a field of each element of
a list of records) that names a variant added after the revision it was saved
at; nothing needs growing, since every earlier variant is still a variant. That
is judged on the values as saved, before a record takes its defaults, which are
this build's. `static_schema_pending.scxml` holds a record whose schema and
whose enum both grew and waits on a delayed `<send>` of that schema's event;
`saved/static_schema_pending_first.json` is it saved, armed, by a build of the
first revisions, and both backends restore it, deliver the send at its moment
with the urgency's default, and save it again naming both revisions.

A Mesh request (`<invoke type="sce:mesh-rpc">`) is saved, and is the one host-run
invocation a restore does not start again. Its one request may already have
reached its peer, which would act on it twice if it were sent again, and the router
that carried it is gone with the process that saved it; it is told from a host's
own invocation by the type SCE reserves for it, which a host may not declare. The
saved state holds it as the call it was — type, id, peer, `<param>`s and the event
data it was sent with, and no deadline, since the router owns that — and a restore
sends nothing: in the first macrostep the document receives `error.invoke.<id>`
(or the generic `error.invoke`) with `_event.invokeid` set and `_event.data` the
string `"interrupted"`, and a document that means to ask again sends a new request
from the handler. A call whose deadline had already passed is told `"deadline"`, as
any host-run invocation's is. A machine holding one is told to tick at once
(`Engine::time_until_next_scheduled_ms` answers `0`), so a host driving it by that
answer delivers the interruption instead of sleeping on an empty scheduler. The
alternative — restoring the call and sending the same request again — is not
chosen: it would need every responder to recognise a repeat and answer it once, a
contract the Mesh does not make, and a repeat that a responder did not recognise
is a second side effect.

C++ is the exception: its Mesh request goes out by the router the build generates for
the deployment (`performMeshInvoke`) and is not lowered to a host-run invocation of the
reserved type, so a machine has no record of one in flight that a saved state could
hold and a restore could report as interrupted. A document that holds a Mesh request is
generated without the save API in C++, as one that waits on a session outside its tree
is, rather than restoring into a machine that waits for a reply nobody will send.

A document that waits on a session OUTSIDE ITS TREE has state the format does
not carry: a peer on another device, or a delayed `<send>` whose target is a `#_`
location other than `#_internal`, `#_parent` and `#_<id>` of a child this
document invokes by a literal id — a session named by its id — which is
delivered through a session the state does not hold. So does a document that can
start a child of which that is true, or a child under another data model, since a
format-2 state holds each running child's own state (docs/adr/0045). Such a
machine is generated WITHOUT `save` /
`restore`, so a host finds out when it compiles rather than when a restore
drops part of the state. A `delayexpr` counts as a delay, since the time it
computes is known only when the send runs and may be one that waits; the target
is read as written, or, for a `targetexpr`, as the routes the document declares
as `sce:targets` — one of them outside the tree is a send that may wait on
another session. A send to another
session that is not delayed leaves nothing waiting, and does not take the API
away.
`sce-build/tests/a_machine_waiting_on_another_session_has_no_save_api.rs`
pins this end to end, because the generator decides it from a model the
analyzer has read, and a unit test of the lowering alone cannot see a send the
analyzer found.

**Host actions.** Under `sce-static` a `<sce:action>` argument (§2.11) is
any typed expression over the same scope, not only a bare
`_event.data.<field>`, and its type is the value's
(`InferredType::to_sce_type`; a literal no context typed is `int64` /
`float64`). An argument that reads only the datamodel is admitted where no
event is in scope — `<onentry>`, `<onexit>`, initial content — and one that
reads `_event.data` there is refused as `validation/native-action-argument`,
because no payload is in scope to type it. The host method's parameter types
are the arguments' types, and every call site of one name must agree on them
as it must under any data model.

On a transition, `_event.data` in an argument is what it is in the
transition's `cond` and content: the record of the schema the transition's
event carries, whole (docs/adr/0124, amendment of 2026-12-08, "a host action's
argument reads the record its event carries"). That is an EventSchema the
document imports, whether it holds one entry per field or a list or a record
beside them, and the record of a row of a link the document imports (§2.26),
which holds the row's handle as `link` and the framer's view as `header`. An
argument reads a number, a `bool`, a text, a byte string or an optional one of
them at any depth of it: `_event.data.seq`, `_event.data.header.msg_id`. The
record itself and a record it holds are no argument
(`validation/native-action-argument`, naming `<expr>.<field>`), and neither is
the handle whole: a handle is the record of a slot's index and its generation
(docs/adr/0111, D4), and crosses as `_event.data.link.slot`, a `uint32`, and
`_event.data.link.generation`, a `uint64`, of which the host makes its own
index (`SlotIndex::new` on Rust, `sce_slot_index` on C11). An argument that
reads `_event.data` on a transition whose event carries no schema is refused
in words that name both sources of one.

A text or a byte string of the event's data is lent to the host for the call
and copied nowhere, so the machine needs no variable to hold it. On Rust the
method takes `&str` and `&[u8]`, slices of the record the event's turn was
lent (for a link's row under the drive, of the slot the pump decoded the frame
in), and their lifetime is the call's. On C11 the member takes `const char *`
and `const uint8_t *` with its `size_t`, pointers the record the machine was
lent for the event holds, the caller's until the member returns; the record of
a link's row is made in the machine's own storage first, where the C11
coupling copies a text into a buffer of its bound and holds a byte string the
row carries as a field of its own as a view of the bytes it was decoded in
(docs/adr/0111, amendments of 2026-12-08, "the receive coupling, in C11" and
"a C11 machine is lent a row's byte string"). What a host keeps, it copies
before it returns. Rust, C11 and the Interpreter lower an argument that
reads a payload holding a composition; every other backend refuses it by name
(`generate/unsupported-feature`, "a host action's argument that reads
`_event.data` has no <backend> lowering of its <constructor> yet").
`sce-build/tests/a_host_action_is_handed_what_a_link_s_row_carries.rs` holds
this.

An argument whose computation fails — a checked operation that overflows — is
not passed: the host is not called, `error.execution` is raised in the call's
place, and the block the call stands in ends (§scxml-4.9; docs/adr/0167, D4), on
every backend and the Interpreter and wherever the call stands; inside a
`<foreach>` the walk ends with it, so the calls made are those of the passes
before. A typed payload a call reads that the delivery did not carry is an
argument that failed too, and ends the block the same way. Each generated
backend renders such a call as an expression that answers whether the call was
refused, which its dispatcher follows with the exit of the block, or — C and
Python — with the exit written in the call site.

An argument whose expression is of `optional<T>` over a number, a `bool`, a
text or a byte string (docs/adr/0055, step 10) is the host method's parameter
in the backend's own optional type over the type a present value is passed as:
`Option<T>` on Rust, with a text as `Option<&str>` and a byte string as
`Option<&[u8]>`, borrowed as an algorithm's parameter borrows them; `T?` on
Kotlin; `optional.Of[T]` on Go; `Optional[T]` on Python; `std::optional<T>` on
C++, taken by value; and on C11 the struct `sce/forge/optional.h` declares for
a number or a `bool`. The parameter is the type of an event schema's field, a
scalar or an optional scalar, and the signature names it as `optional<int32>`
against `int32`: two calls of one name that disagree on it are
`validation/native-action-signature-conflict` like any other two types, and
nothing is coerced to make them agree. An absent argument is the backend's
absent optional, a present one the value it is, and the Interpreter's host is
handed `null` for an absent one. `_event.data.<field>` of a field that may be
absent is such an argument, and `.value` of one is a value of `T` where the
`cond` of the transition proves it present (§2.15, "Proven present"). `null` as
an argument has no type, since it is typed by the optional place it stands in
and an argument stands in none (`validation/native-action-argument`); a value
of an enum or a record is no host argument, present or absent, and neither is
an optional one. C11 declares its struct for a text or a byte string over a
buffer of a bound, which a host method's parameter does not declare, so an
optional text or byte string is refused there by name
(`generate/unsupported-feature`, "an optional value has no C11 lowering yet").

**The Interpreter does not run it as written.** Generated code is what runs a
`sce-static` document (§3.2 lets a platform decide which data models it
supports). The Interpreter hands every expression to its script engine, which
evaluates it as ECMAScript, so it would give the document a meaning it does not
have: measured 2026-09-30 against the scenarios every backend replays, a
`uint8` at 253 written `level + 3` became 256 where the generated machines keep
253 and raise `error.execution`, a guard over an overflowing sum was true where
theirs is false, and an imported algorithm was an undefined name. The
Interpreter therefore refuses the value at the root, with
`scxml/unsupported-datamodel` (`actual` the value written, `fix.candidates` the
data models it runs: `null`, `ecmascript`), instead of accepting a document and
running it as something else — the counterpart of the generated side's
`generate/unsupported-feature` for a backend that cannot lower the model.
`sce-codegen check` still accepts the document; the two engines are asked
different questions.
`tests/integration/AStaticDatamodelRunsUnderTheInterpreterTest.cpp` holds it
for every `sce-static` statechart under the shared fixture directory.

**It runs once lowered.** `sce-codegen lower <document>` prints the document as
a `datamodel="ecmascript"` one, and the Interpreter runs that. The visualizer
does the same in the browser (`lower_for_interpreter` of the codegen WASM), with
the documents the page fetched from beside it — an imported algorithm or schema,
the candidates of a hybrid `<invoke>`; `sce:std/...` is built in — and draws the
structure of the document as written, since lowering changes no state or
transition. A document it cannot lower is answered with the records
`sce-codegen lower --error-format=json` writes for it, and the page shows their
messages. The
scenarios every backend replays are replayed on that pair by the
`visualizer-layout` lane (`web/visualizer/measure/scenario-replay.js`); those
that need time, a dispatcher or a host are skipped there by name and counted, and
a machine the lowering refuses with `generate/unsupported-feature` is counted as
not yet lowered, as the native Interpreter's replay counts it. Only the
document's expressions change: each is replaced, at the place the document
wrote it, with the ECMAScript the typed expression means, and every other byte
— comments, extension elements, formatting — is the author's. Each integer
operation is a call of a small library the document's first `<data>` installs
(`$SceStatic`), which computes exactly and throws for a result the operand's
type does not hold; the Interpreter's ECMAScript data model turns a throwing
statement into a skipped one and a throwing condition into a false one, each
raising `error.execution`, which is the outcome the generated backends give
the same operation. A variable is a global of the script's scope under its id,
and every other name the lowering, the library and the engine write into that
scope holds a `$`, which no id does (`$SceStatic`, `$SceTurn`, the bindings of
the functions a lowered statement is written in), so no variable is refused or
hidden for being named as one of them; the `<data>` that installs the library
takes an id the document writes nowhere, `SceStaticInstalled` unless the
document writes that (docs/adr/0213, D11). What the SCXML processor binds
there for itself begins with `_` (`_event`, `_sessionid`, `_name`,
`_ioprocessors`, `_x`), which no variable's id does (§2.15), and a word
ECMAScript reserves is no variable's id on any lane (§2.14). The objects
ECMAScript puts in the scope and the predicate `In` are read by the library
and by the lowered text only as the library was handed them: the library is a
function of the objects it reads (`Array`, `BigInt`, `Error`, `In`, `Map`,
`Math`, `Number`, `Object`, `String`, `SyntaxError`, `WeakMap`, `globalThis`,
`isFinite`, `parseInt`), called with them by the `<data>` that installs it,
which is the document's first and so runs before any variable is initialised,
and the lowered text reads the six it needs as members of the library
(`$SceStatic.Math.trunc`, `$SceStatic.String`, `$SceStatic.Number`,
`$SceStatic.BigInt`, `$SceStatic.Error`, `$SceStatic.In`). So a variable named
`Math` or `String` is a variable to the lowered text as to every generated
backend, and nothing is refused for it; a
document that reads the library and declares no `<data>` is given a
`<datamodel>` that holds the installer. What is not the lowering's is not yet
apart: the engine composes script of its own when the document runs, and reads
`JSON` (to hand a value out as its JSON text), `Array` (to ask whether a
`<foreach>` walks an array) and `Proxy` (to build `_event` where the first
event is bound) by those names, so a document that names a variable as one of
the three is lowered and is not held to what the generated backends do with it
(docs/adr/0213, "The Interpreter", the names the engine reads). An
integer is an ECMAScript Number where a Number holds it
exactly, up to ±2^53, and a BigInt where it does not, so one value is always one
JavaScript value and `===` between two integers is the comparison the document
wrote; an integer literal past 2^53 is a BigInt literal. A BigInt is a value only
inside the expressions that compute it: the Interpreter's data model holds a
Number and loses a BigInt without a word, so a 64-bit value that leaves an
expression for a variable, an event or a log goes through the library's `out`,
which fails `unrepresentable` for one — the statement is skipped and
`error.execution` is raised, as for an overflow. A 64-bit variable of a lowered
statechart therefore holds ±2^53, and what a statechart computes on the way to
it is exact. The bitwise operators and shifts are the library's, at the width of
the operation, and wrap there (SCE_FORGE.md §3.4.1); a Number's own are 32-bit
and signed. A shift by a count at or past the width is its exact result reduced
to the width, as on every generated backend, and one by a count below 0 has no
exact result: it fails `out-of-range` and `error.execution` is raised
(SCE_FORGE.md §3.4.1, "The width of a shift"). Two defects of the QuickJS the Interpreter embeds are routed round,
and both are measured against Node on the same cases: it orders a BigInt against
a Number wrongly when both are negative, so two integers one of which may be a
BigInt are ordered as BigInts, and `BigInt.asUintN` gives a negative result for
a width of 32 or 64 whose top bit is set, so a result is masked instead.

An event's data reaches the Interpreter as untyped JSON, which a generated
machine reads through the event's schema. So the lowering installs, beside the
library, a door for each event whose payload the document reads,
`$SceStatic.door(<event>, <record>)`, the record its schema declares with the
defaults of the fields a later revision added (docs/adr/0086, section 4.4). When
the Interpreter takes the event, before it selects a transition, it asks the
door, which reads every field of the record as the library's `field` reads one,
at the type the schema declares, a field a later revision added as its default
where the data lacks it (EventSchema kind, "An event schema that grows"), and
refuses what the generated machines' lift of a payload refuses: no data, a bare
value, a missing field, a value of another type, a value beyond the field's
width or bound. A delivery so refused is replaced by the one `error.execution`
that carries the refusal, as on every generated backend, so no transition is
selected for it, a field no expression reads refuses it too, and no statement of
a transition has run before the refusal. An expression that reads a field then
reads it through `field` again, at the same type. One difference stands, for a
malformed delivery only: JSON reaches the Interpreter already parsed, so `5.0`
and `5` are one value there, where the generated lift refuses the first as not a
whole number.

The data of an event whose schema holds a composed value (docs/adr/0086) is
read whole at the event's door, `$SceStatic.door(<event>, <type>, true)`, by the
descriptor of the schema's record the composed walk spells, every bound and
every lower count at every depth in it, each field as `field` reads it and a
field a later revision added read as its default where the delivery lacks it.
The door reads it when the event is taken, before any transition is selected:
a delivery outside its type is refused there whole, at the first place that is
not one, `error.execution` is taken once in its place and none of any
transition's content runs, as a generated machine, which lifts the payload when
the event is dequeued, runs none of it (docs/adr/0086, section 4.2). The door
keeps the value it read, which every expression reads through `$SceStatic.taken`,
so a delivery is walked once. A read at any depth is that value and the fields,
elements and lengths after it; a `<foreach>` walks a list it holds, a list
taken whole into a list variable is the value itself, and a `<send>` that names
a composed value carries it as its `<param>` writes it, a 64-bit integer as the
text of its digits. Its parts are walked into the data model, which holds no
integer past 2^53 - 1, so one there is refused at its pointer as `outOfRange`,
as a lift refuses it (docs/adr/0087, section 2.1), where a generated machine
whose int64 holds it reads it. The Interpreter has no typed seam a host writes a
value into: a host's value reaches it as the JSON of an event, held to its type
by the same door.

A list is an array and a record a plain object, and neither is changed in
place: `<sce:append>` becomes the `<assign>` of the list written again with the
value at its end, through the library, which throws for a full one — so nothing
is appended, `error.execution` is raised and the block ends, as on the
generated backends; `<sce:clear>` assigns `[]`; and an `<assign>` to
`record.field` assigns the whole record, written again with that field changed.
The `<data>` of a list or a record is replaced by one that holds its initial
value (an empty array, an object built from its `<sce:set>`s). Those, and
`<sce:append>` and `<sce:clear>`, are the only elements a lowered document does
not keep as the author wrote them.

An imported algorithm travels in the document: the `<data>` that installs the
library installs each algorithm the document calls as `$SceStatic.algorithms.<name>`,
and the guard or assignment that calls it calls that. Its body is lowered through
the same expression lowerer and the same typing as the generated backends', so a
name, an operand type and a checked integer operation are judged as they are for
Kotlin; a `may-fail` algorithm's failure, and a `<sce:require>` that does not
hold, are throws, and the expression that called it fails as an overflow of its
own does. An algorithm is lowered with everything it imports: the algorithms it
calls are installed beside it, once each, and the event-schemas its records come
from type its expressions as they do on every backend. A list is an array and a
record a plain object, as in a statechart, and a parameter is read-only: a
`<sce:var type="list<T>">` buffer is an array that starts empty, written again
with each `<sce:append>` and held to its `capacity` (an append past it fails
`capacity-exceeded`, as on the bounded backends; the heap backends grow instead),
a record is built whole by its `<sce:set>`s and changed a field at a time by
`<sce:assign target="r.field">`, which writes the record again, and
`<sce:foreach>` reads each element of a list in order. What is lowered of an
algorithm today is `<sce:var>`, `<sce:assign>`, `<sce:append>`, `<sce:if>`,
`<sce:while>`, `<sce:foreach>`, `<sce:require>`, `<sce:call>` and
`<sce:return>`, over scalar, list, record and `bytes` values. Bytes are an array
of numbers, a `bytes` buffer is appended to as a list is (an append of a `bytes`
value extends it), and a `<sce:const>` table is built when the algorithm is
installed, by the same evaluator every backend's is.

The pairs of a `<send>` and of a `<donedata>` are expressions the lowering
rewrites where each is written, and the text of an inline `<content>` is
finished to the string it spells (above, **Params**). A child session written
inline in an `<invoke type="scxml">` is a `sce-static` document of its own and is
lowered as one, where it stands in its parent's text: the values the `<invoke>`
hands it are lowered `<param>` expressions, and a string the child bounds is
handed through that bound (`$SceStatic.bounded`), so that a value past it fails and
is left out as on the generated backends, with an `error.execution`. A child
under another data model is left as it was written.

A child named by `src` — a file, or a statechart of the standard library
(`sce:std/...`) — has no place in its parent's text, and the Interpreter loads it
at run time from beside the invoking document. So it is lowered as a document of
its own, held to the rules an inline child is, and written beside the parent under
its stem: a file is the one the parse read the child from and typed the
`<param>`s against, `<stem>.scxml` in the parent's directory, which the generated
backends start; a standard child is read from the library, its own imports
resolving inside it. The parent's `src` is rewritten to that name where it says
another (a path into another directory, a `file:` URI, a library name), so the
lowered parent starts the lowered child. Such a parent's lowering is a set of
documents, as a hybrid one's is (below), and the walk that builds the set is one:
the children of a child named by `src` or of a candidate join it in turn, one
document reached twice is lowered once, and two documents of one stem, however
far apart in the set, are refused by name. A `src` that names a Mesh peer
(`#<name>`) names no document and is refused by name.

A hybrid `<invoke>` (§2.13) starts one of the documents its `sce:candidates`
declares, which the Interpreter loads at run time from beside the invoking
document, so its lowering is a set of documents and not one: the invoking
document and each candidate, lowered as a document of its own and written under
its stem, and the candidates of those in turn. `sce-codegen lower <document>
--out-dir <dir>` writes the set and prints one JSON line naming the files, the
document asked for first; without `--out-dir` a document of the kind is refused,
naming the option, since there is no one document to print. The `srcexpr`
becomes `$SceStatic.candidate(<the value>, [<the stems>])`, which reduces the
value to its stem by the one table every engine reads
(`tests/document_stem/document_stem.json`) and answers `<stem>.scxml`, the file
name the lowered candidate is written under; a value that names none of the
stems throws, so the attribute cannot be evaluated, `error.execution` is raised
and nothing starts, as on the generated backends. The `<param>`s and the
`namelist` go to every candidate, each keeping the names it declares, and the
Interpreter carries ONE expression in an attribute, so an argument the
candidates take as variables of different types or bounds — one candidate
bounding a string another bounds otherwise or leaves unbounded — has no single
lowering and is refused by name, as is a `namelist` name that lands in a string a
candidate bounds. Two candidates of one stem, however far apart in the set, are
refused: the stem is the name each is written under.

A construct with no lowering yet — a `bytes` literal, a top-level `<script>`, an
`<invoke>` that is not a child session (a mesh or a host-run one, or one whose
`src` names a Mesh peer) or whose `namelist` hands a child a string it bounds, a `<donedata>`
or a `<send>` whose `<content>` is an expression or holds an element — is
refused with `generate/unsupported-feature` naming it, never passed through half
lowered.
`<sce:action>` is lowered (§2.11): its `<sce:arg>` expressions are lowered as
any expression is, and the action is performed by the host installed on the
machine.
`tests/integration/AStaticDatamodelRunsLoweredUnderTheInterpreterTest.cpp`
replays the scenarios the generated backends replay
(`sce-build/tests/fixtures/static_datamodel/scenarios/*.json`, described below)
against the lowered documents, so one oracle judges the engines. The fixtures
that invoke a child are replayed there as well as run by hand: the three whose
child is written inline (`static_invoke`, `static_invoke_params`,
`static_invoke_string`) have a scenario each, and the same file also holds each of
them to what the generated backends' `a_static_child_is_handed_its_params` and its
siblings hold them to; `static_invoke_hybrid`, whose child is a candidate
document, has no scenario and is run by hand alone, from the directory
`lower --out-dir` writes. The replay asks the lowering for that set of documents
and not for one, so a machine whose hybrid `<invoke>` is lowered as three is
replayed and is not taken for one that is not lowered yet; so is `record_list_parent`,
whose child is the standard shared record list named by `src`, lowered as two
documents and replayed from its scenario. `static_child_host` and
`static_child_host_hybrid`, whose parent answers a host for each child, have a
scenario each, which states what each of those hosts was asked (`child_hosts`,
below). The same file runs the table of document stems through the library's
`candidate`.

**A scenario of a static machine.** A scenario is a JSON file in
`sce-build/tests/fixtures/static_datamodel/scenarios/` that states what a machine
holds after each event, in words no engine owns, so one file judges every engine
that runs the machine. It is not the scenario set of §2.18, which is a person's
examples of what a specification says and runs on nothing until a driver is
written for a design: a scenario of this kind belongs to a fixture of this section
and is replayed by eight drivers in seven languages, the seven generated backends and
the Interpreter. The Swift driver replays the scenarios of the machines Swift
lowers so far, which `a_static_datamodel_holds_every_variable_to_a_type` asks the
generator for rather than lists; a machine Swift refuses by name is a scenario it
does not replay yet, and a construct it gains joins them by itself. These are the
first three of the six steps of
`static_timers.json`, without its `about`:

```json
{ "machine": "static_timers",
  "steps": [
    { "note": "armed on entering `waiting`; nothing has been delivered",
      "expect": { "state": "waiting", "variables": { "trace": 0 } } },
    { "note": "500ms in: the first send is not due until 1s",
      "advance_ms": 500,
      "expect": { "state": "waiting", "variables": { "trace": 0 } } },
    { "note": "1500ms in: `inner` was delivered, once",
      "advance_ms": 1000,
      "expect": { "state": "waiting", "variables": { "trace": 1 } } } ] }
```

| Member | Of | What it says |
|---|---|---|
| `machine` | scenario | the fixture the scenario drives, by its stem, or a statechart of the standard library, by its library name without `.scxml` (`sce:std/shared/record_list`), whose machine is generated under the last segment of it; several scenarios may drive one (`static_timers_stop` drives `static_timers`), so a scenario is told by its file name |
| `about` | scenario | prose for the reader; no driver reads it |
| `router` | scenario | `false` for a machine whose host attached no link (docs/adr/0046): its driver registers no Mesh router and no factory for its children, so every send to a peer is refused where it is made, as `error.execution`; such a scenario states no `sent` and no step's `invoke`, and a driver that records sends refuses it. Absent or `true` is the recording router every other scenario has |
| `inputs` | scenario | what the machine's host holds for each of its inputs as the machine starts (docs/adr/0172, D4), by the input's name: a whole number, `true` or `false`, or an enum's variant by its declared name; the start's turn reads it. A name the machine declares no input of is refused. Rust, C11, C++, Go, Python, Kotlin, Swift and the Interpreter give their host these values; a driver that gives none refuses the scenario |
| `steps` | scenario | the steps, in order; a scenario with none judges nothing |
| `note` | step | prose, shown when the step fails |
| `event` | step | an external event, by the name the document gives it; a name no event of the machine matches (W3C SCXML 3.12.1) fails the step unless `dropped` is true |
| `invoke` | step | with `event`, the running child session the event is for, as a peer's event: the path of invoke ids that started it from the machine, joined by `/` (`peer/inner` is the child `inner` of the child `peer`). The event is handed to the router the child was given and reaches the child when the child is next driven; the child's events are not the machine's, so `dropped` is not read. A step that names no running child fails |
| `data` | step | the event's payload as JSON, from which the machine lifts the typed fields its schema names; `null` is an absent value, and stands only for a field the schema declares `optional<T>` |
| `dropped` | step | `true` when the step expects the machine to drop the event because none of its events matches the name |
| `advance_ms` | step | moves the machine's manual clock on by that many milliseconds and runs what came due |
| `advance_us` | step | the same wait written in microseconds, the unit a machine's clock counts and a delay is read to (docs/adr/0134): a step that holds a deadline to its microsecond states `199999` and then `1`. A step states its wait once, as one member or the other; both together are refused as `time-in-two-units`. Every driver moves its clock by the microseconds of either, so `"advance_ms": 5` and `"advance_us": 5000` are one step. The C11 table of the `c11-mcu` gate, whose image counts whole milliseconds, tables an `advance_us` that is a whole number of them and refuses one that is not |
| `inputs` | step | what the machine's host holds for each input it names from this step on, as the scenario's `inputs` writes it, set before the step's event or time, so every turn the step opens reads it and every later one until a step sets another (docs/adr/0172, D4); it goes with an event, with time or with neither |
| `restore` | step | `true`: before the step's event or time, the driver saves the machine, discards it, and restores it from the text on a machine built as the first was, with the driver's own registrations made on it again (docs/adr/0045). A restore is meant to change nothing a scenario can see, so every expected value is the one a run without it holds. The Rust driver runs it; a scenario that holds one drives a machine only Rust lowers until each other backend's format-2 step, and the Interpreter, which does not save, skips such a scenario and counts it |
| `expect` | step | what the machine holds after the step, below; every step has one |
| `state` | expect | the atomic state the machine is in |
| `configuration` | expect | the set of every active state, a compound or a parallel one with the atomic ones below it, by the id the document gives it; the order is not part of the answer |
| `variables` | expect | variable to value, for the variables the document publishes (`sce:direction="out"`): a number, a bool, an enum by its declared name, a string, a record as an object of its fields, a list as an array, a real written with a fraction or an exponent, and `null` for an absent value of a variable or a record's field declared `optional<T>` |
| `ended` | expect | `true` when the machine ended in a top-level `<final>`; such a machine has no saved state, so the step states nothing but `ended`, `donedata`, `host_calls`, `child_hosts` and `sent` |
| `donedata` | expect | with `ended`, the data the final's `<donedata>` left for an invoking parent, as JSON, compared as a value; `null` for a pair that carries an optional value that is absent |
| `host_calls` | expect | the calls the machine made of its host in this step, oldest first: `{"action": <the name the document gives the <sce:action>>, "args": [<each <sce:arg>, in the document's order>]}`, an argument that may be absent written `null` when it is (and only there: the replay judges a `null` against the positions the action declares `optional<T>`); the start's calls belong to the first step, a step that states none is not judged on them, and they are not carried into the next |
| `child_hosts` | expect | the hosts the machine's own host answered for its invoked children, and what each child asked of its host, in this step: one entry for each child whose host was asked for in this step or that called its host in it, oldest asked first, `{"invoke": <the id of the <invoke>>, "start": <how many children that invoke had started, this one included, from 1>, "candidate": <the stem of the document a hybrid <invoke> started, left out for an inline child>, "host_calls": [<the child's calls in this step, as `host_calls` writes them>]}`; a child asked for earlier that called nothing in this step has no entry, a step that states none is not judged on them, and they are not carried into the next. A child is told by its invoke and its start, so two entries of one step may not name the same child |
| `sent` | expect | what the machine sent its Mesh peers in this step, oldest first: `{"target": <the peer as the document writes it, "#server">, "event": <the event's name>, "data": <the event's data, as JSON>}`, `data` left out when the send carried none; the start's sends belong to the first step, a step that states none is not judged on them, and they are not carried into the next. A send a child session made through its own router carries `"invoke"` (the path of invoke ids that started it, as a step's `invoke` writes it) and `"start"` (how many children that path had started, this one included, from 1); an entry without them is the machine's own |

A step sends an event or moves time (`advance_ms` or `advance_us`) and does not do
both: the drivers do not agree on which comes first, and no scenario needs it.

`null` is an absent value (docs/adr/0055, section 4), and a scenario states it only
where the machine declares a value that may be absent: a field of the payload the
event's schema declares `optional<T>` (a delivery that lacks the key is another
thing, refused as a field of the first revision a delivery lacks is), a variable or
a record's field declared so (in a record variable, an optional record and a list's
record alike), a pair of a `<donedata>` whose value is of an optional type, and a
field of what the machine sent whose schema declares it so. `sce-codegen scenarios`
holds a scenario to that with its machine in hand (`--machine`, or a standard
statechart by its library name) and refuses a `null` anywhere else —
a variable of `int64`, a field every delivery carries, a host call's argument, the
data of an event handed to a child — as `null-not-optional`, at the place and naming
it. `scenarios/static_optional.json` is the shared scenario of an optional value:
variables, a record, a list of records and two payloads holding an optional
`int64`, `string` and value of an enum, set, cleared, tested, read where a test
proves them present under each construct that proves one, read with a default
whose evaluation would fail, compared, sent and carried by a `<donedata>`.
`scenarios/static_optional_record.json` is the shared scenario of an optional record: one
taken whole from a payload, a record variable, a list's element and an algorithm's
answer, read and written field by field under a test, and made absent again. Until
an engine lowers a construct it lists the scenario as not yet lowered with why — the
table of `sce-build/tests/a_static_datamodel_holds_every_variable_to_a_type.rs`
(`NOT_YET_LOWERED`, an engine to a line), the Rust scenario table
(`backends/rust/scenarios/src/machines.rs`) and the Interpreter's scan — and the
step of the ADR that lowers the construct on an engine takes its line off and replays
the scenario: the generated backends that do not lower an optional record list its scenario. A machine that publishes no
variable, such as `static_host_call`, is read from what it told its host, which is
why `host_calls` exists; a driver whose machine records no host refuses a step
that states it rather than pass it.

A machine that declares no act of its own may still be the host of its children:
the host of an invoked child is obtained from the machine's own host, once for each
start of the `<invoke>`, and is the child's alone (§2.15, "Child sessions"). What
such a machine did is what each child asked of the host it was given, which no
variable shows, so `child_hosts` states it, a child to an entry, told by its invoke
and its start. A driver is the machine's host, so it answers a recording host for
each child it is asked for and keeps them in the order asked. The rule is that of
`host_calls`, and a driver may not weaken it: a driver that cannot record a child
host (an engine whose parent has no way to hand one out, or a driver that did not
wire one) FAILS a step that states `child_hosts`, and never passes it unjudged. A
child run on a thread of its own, as the Interpreter's is, is read when the step has
been given time to be told, and judged on what the hosts show then.

A `<send target="#name">` leaves the machine through the Mesh router its host
registers, and each driver is its machine's host, so each registers a router that
writes the send down and delivers it to no one: `sent` holds a step to what the
machine asked to be sent, with the data as the engine serialised it for the event,
compared as a value. The peer is not there, so nothing answers. A send to
`#_internal`, to `#_parent` or to a session is the SCXML processor's own and is not
in `sent`. A machine with a peer send that is given no router has the send refused
as `error.execution` by every engine (SCE_MESH.md, Errors), the generated C++ and
the Interpreter included: the event does not come back to the machine that sent it,
which would take a peer's event for its own. Each engine's tests hold it to that
apart from the scenarios (the `a_peer_named_at_run_time_reaches_the_router` tests of
Rust, Kotlin, Python, Go and C11, and
`ASendToAMeshPeerWithNoRouterRegisteredIsErrorExecution` in each of the two C++
ones), and a scenario that says `"router": false` is replayed with no router on all
seven, which is how `record_list_offline` holds what a machine on one device with no
link keeps of its own changes.

A child session is given none of its machine's router (SCE_MESH.md, Child Sessions
in Mesh): its parent asks the factory the host registered beside the router, each
time the invocation starts, and installs what it answers on the child before the
child initializes. Each driver is the host, so each registers a factory whose routers
write a child's sends into the same list, with the `invoke` and `start` that tell the
child, and take a step's `invoke` event for the running child of that path. The rule
is that of `child_hosts`: a driver that cannot record a child (an engine with no
factory, or a driver that did not wire one) fails a step that states either member,
and never passes it unjudged. A child run in an event loop of its own, as the
Interpreter's is, is read when the step has been given time to be told.
`static_child_mesh` has the scenario: an inline child that greets `#server` as it is
entered and answers a peer's `list.ping`, and a hybrid candidate,
`static_mesh_relay`, that talks to no peer and starts a grandchild that does, whose
router is the one the candidate's router answers. A child given no router has its
peer send refused as `error.execution` in the child, with nothing falling back to its
parent's router; each engine's tests hold that apart from the scenarios
(`a_child_session_is_given_its_mesh_router_by_its_parent` on Rust, Go and Python and
its Kotlin twin, `test_static_child_mesh.c` on C11,
`AChildGivenNoMeshRouterHasItsSendRefused` on the generated C++, and
`AChildIsNotGivenItsParentsMeshRoute` on the Interpreter, whose child was built with
its parent's dispatcher and sent under its parent's name before it was given one of
its own).

**A run of several machines, one machine at a time.** The scenarios of `todo_peer`
and `sheet_peer` (`todo_peer_alice.json`, `todo_peer_bob.json`,
`todo_peer_carol.json` and the three of `sheet_peer`) are not written by hand. The
world simulation (`backends/rust/world`) runs three copies of a shared document (for
the to-do list, three people's copies, the members of one causal group; for the sheet,
two people and the hub they send to) over a network that delays and cuts what it
carries, and each copy keeps a record of every event it was given, by its host or
by a peer, in the order it took them, with what it held and what it sent after each
(`World::add_read`, `World::record_of`). That record is a scenario. A machine is a
function of the events it is given, so a backend whose machine holds and sends at
every step what the Rust one did would have stood in for it in the run, and the
seven drivers are held to that without any of the other six having to run in the
world. `a_world_run_is_what_every_backend_replays.rs` holds the committed files to
the run and writes them again when asked (`SCE_WORLD_SCENARIOS=write`); the expected
values are what the Rust engine did, and the same test holds the run to oracles that
read the network and not the copies. A machine that waits on a clock is recorded
with its waits: the world's time that moved between two events a machine took is a
step of its own (`advance_ms`, `Taken::advance_ms`), written when the machine is next
given an event or the record is read, so the three scenarios of `presence_peer`
(`presence_peer_alice.json`, `presence_peer_bob.json`, `presence_peer_server.json`)
hold the hub's delayed `presence.expire` as the wait it came due in. A wait is one
step however many times the world's time moved in it, so a delayed send whose
delivery arms another that falls due in the same wait is not replayed as the world
ran it; the machines of this world arm a delayed send from an event and none from a
delivery. A run on the Interpreter's wall clock needs every timer that changes what a
step reads half a second or more from that step, which the afternoon of
`presence_peer` is chosen to keep (a copy's own expiries are all for entries the hub's
`presence.left` has already ended, and change nothing wherever they fall). The world
reaches a hub's many copies by `World::topic`, one name a machine sends to that every
subscriber receives (`#room`), the way a Zenoh key or a DDS topic does; the copies are
lost, repeated and delayed by each subscriber's own link, and one on a link that is
down is not sent again, which a soft-state document such as `presence_peer` repairs by
its next heartbeat.

The to-do afternoon includes changes a link dropped for good, which no retry
repairs, and the copies finding them again: not by the list, which speaks the standard
list's wire (`record_list.change`, docs/adr/0085 section 1.4) and keeps no digest, but
by the Mesh core's causal route below it (`delivery: causal`), whose layers exchange
their delivered vectors on a period and when a link comes back and answer each with
the changes it lacks. A copy's record holds the changes as its layer delivered them,
once each and after what each follows, so the scenarios hold what the list did with
them and nothing of the repair; the afternoon reaches past 2051 (the first form of a
digest's key ended at 3^16 minutes) and to-dos and fields numbered in the thousands,
whose register is `id * 65536 + field` over a uint32 and a uint16, below the 2^53 the
Interpreter's integers hold. The repair itself is held by the world tests
(`a_lost_change_is_repaired_at_every_wall_time_and_field_number.rs`), and a copy
restored from an older save, which is a new incarnation of its member, by
`a_copy_restored_from_an_old_save_begins_a_new_incarnation.rs`. The Interpreter's own bound is the one limit that is not the others':
a wall time past 2^53 milliseconds (year 285,000) is not a value its statechart
variables hold, which it refuses with `error.execution` where the six backends take it.

**The standard shared record list.** `sce:std/shared/record_list.scxml` (docs/adr/0042) is
the generic part of `todo_peer`, a statechart of the standard library: the protocol of
the to-do list without its schedule and its host's time zones, its events named
`record_list.<verb>`, its schemas and its own rules under `stdlib/shared/`
(`record_change`, `record_op`, `record_edit`, `record_roster`, `register_values`
and the rest), and every bound a `sce:limit` that defaults to the to-do list's number
(`merge_entries`, `merge_values`, `merge_text`, `shared_typed_text`, `shared_roster`,
`shared_moved`, `shared_staged` and `shared_parts` for a change of several
commands, docs/adr/0046, and `shared_provisional` and `shared_undo` for the changes a copy
holds provisionally, docs/adr/0093). It names no peer: every copy sends each change of its own to
the route `#people`, one group every copy sends to and reads, which a deployment binds
to the list's delivery layer (the peer core of a host that has one, or a Mesh binding
with `delivery: causal`, docs/adr/0085), and no copy is a hub. The layer gives every
copy each change once, whole, and only after every change its author had taken in, so
the list keeps no tombstone, no digest and no settle round: it is the effect alone. No
condition reads a node number. A statechart invokes it as a
child session by its library name ("Child sessions" above) and hands it `announce`;
from then on the list tells its parent, once for each change it takes in, each register
the change moved: its count and first value in the order of the dots
(`record_list.register`) and each further value (`record_list.value`), as the register
stands when the change is whole, so a change that writes over two values and writes
its own is told once. A change is a unit (docs/adr/0046): the commands of one, each but
the last saying `more`, are judged whole, stamped once and taken in at once, and the
change travels as one message, `record_list.change`, whose `ops` is a list of records
(`record_op`, docs/adr/0086), every write-over before every write, so a copy takes it
in whole and a parent is told it once on every copy (docs/adr/0085). A list a host
started keeps `announce` false and tells no one:
`#_parent` names no session at the top level, and the send names it by an expression
among its declared `sce:targets`, so the machine keeps the entry a host starts it by.
A copy keeps a journal unless it is joined with `journal` false (`record_join` revision 2,
docs/adr/0083, docs/adr/0093): it offers each change it closes to its host on the route
`#journal` as one `record_list.made` (`record_made`: the change's author, stamp and
operations, and the host's `command`, which `record_edit` revision 3 and `record_clear`
and `record_retire` revision 2 carry), sends none of its own changes to `#people`, and
takes the change in only at the verdict its host gives, `record_list.verdict`
(`record_verdict`, a value of the enum `record_outcome` and, for a refusal, the layer's
reason): accepted and held take it in, waiting takes it in provisionally with an undo
record of what its write-overs took out (`record_provisional`, `record_undo`), and
refused takes nothing in and tells the parent `record_list.refused` with the layer's
reason, `noRoomForHistory` for a full log, or `peerRefused` when it gives none
(`record_refusal` revision 2; `record_refused` revision 2 adds `command` and
`withdrawn`). It then reports the outcome,
`record_list.closed` (`record_closed`), which it reports at once for a change it refused
itself or that named nothing. A provisional change is told to the parent as
`record_list.pending` and settled by `record_list.confirm` (told as
`record_list.confirmed`) or `record_list.withdraw`, which withdraws it and every
provisional change after it, latest first, by their undo records; a write-over taken in
after a provisional change that names a value its undo record holds strikes the value
from the record. `record_list.raise` raises the clock to the highest stamp of the copy's
own node its layer holds. A command given while an offer is outstanding, and a verdict,
a confirmation or a withdrawal that names no change the copy holds, is refused and
counted in `refusals`. A copy built again is given a stable state as
`record_list.restore` (`record_restore`: live values, each at its own dot, and the
state's clock) and every change after it as `record_list.recall` (`record_recall`:
`record_made`'s fields and `provisional`), each taken in by the path a peer's change is,
judged by no roster, and reported and sent to no one; a recalled change of the copy's
own raises its clock to the change's stamp, a change of write-overs only included.
Its scenarios name it by its library name (`"machine": "sce:std/shared/record_list"`),
which every driver, regen script, build rule and the Interpreter's scan take as they
take a fixture's stem, so no copy of the text stands in the fixture directory; the
generated machine is named by the last segment of that name. Its scenarios are written
by hand from a model of the list and are short: `record_list_person` is a person's copy
(two writes at once both kept, a write-over that drops only what its writer saw, the
room refusing past its bound, a text past what a person writes and a change of its own
while its member may only read both refused whole, and a peer's change whose author may
only read taken in as no change); `record_list_alone` is the list a host started, which
tells no parent and fails at nothing; `record_list_offline` is a copy given no Mesh
router (`"router": false`), which keeps every change it makes because what a copy does
to itself is queued before anything it sends to a peer (docs/adr/0046);
`record_list_change` is a change of several fields staged with `more` and sent as one
message, a change refused whole for a text and for naming a register twice, and a
peer's change taken in whole, the clock moved once by its stamp;
`record_list_retire` is a field emptied (`record_list.clear`) and a row retired
(`record_list.retire`), each writing over what the copy holds and nothing else, and a
write the retiring copy had not seen staying; `record_list_out_of_causal_order_is_not_given`
is a change and the one it writes over in their causal order, the one order the layer
gives; `record_list_concurrent_clears` is two changes that clear one value at once, in
both orders, told once each; `record_list_journal` is a copy that keeps a journal, each
change offered once and taken in at its verdict, accepted, held, waiting and refused
for a full log, its outcome reported, a change refused by the copy and one that names nothing reported
at once, a command and a verdict the host gave out of turn refused, and the same copy
joined again without a journal; `record_list_provisional` is a change taken in
provisionally, confirmed, and one withdrawn by its undo record after a peer's write-over
struck a value from it, two withdrawn latest first, and the room of `shared_provisional`
refusing a change past it; `record_list_raise` is the clock raised by the host's word
and not lowered by it; `record_list_recall` is a copy built again by recall, its own
changes and a peer's, a change of write-overs only raising the clock, no roster judging
a recalled change, and a change recalled provisionally then withdrawn;
`record_list_restore` is a stable state given in two parts, then the changes after its
cut; every scenario of a copy a test throws away joins it with `journal` false;
`record_list_verdict` is what a parent is told of each verdict; and `record_list_parent` is a statechart that invokes it and publishes what
it was told: a register's one value, two values written at once told as a count of 2
with the earlier dot first, a register written over value by value told as a count of
0, a write already held told nothing, the list's own change told once, a retired row told
as each of its registers holding nothing, a write its author made without seeing
the retire told as the field coming back, and each change the list refused told once as
`record_list.refused`, the command at fault, a value of the standard enum `record_command`
(an edit, a clear or a retire), and the reason, a value of the standard enum
`record_refusal` (its member may only read, the room, a text too long, a register named
twice), which has no variant for no refusal: the parent keeps the last refusal in an
`optional<record:Refused>` that starts absent and takes the payload whole, so before the
first refusal it holds none (docs/adr/0055; the enum starts at `notWriter` = 1, and its
first revision is the one the saved shape of every machine that holds it is bound to).
The model the
expected values come from was first held to every step `todo_peer` took in the world's
to-do afternoon. The world test replays that afternoon on the standard part's Rust
machine in its own process, each change one message and an edit that wrote over what
it saw as one unit, and writes no file of it. The Interpreter replays them all, the
parent with the list it names by `src` lowered beside it (§2.15).

A copy need not be a Rust machine. `World::add_external` hosts one in another
process behind the Mesh endpoint the world keeps for it, driven over a
line-delimited JSON step protocol (`sce_rust_world::external`: `start`, `raise`,
`advance`, `saved`, `restore`; the child reads no wall time and every reply is a
function of the requests before it). The Kotlin side is `backends/kotlin/world`
(`:sce-kotlin-world`), which wraps the generated `todo_peer` on a `ManualClock` and
settles it as `StaticScenarioTest.kt` does, so in
`a_kotlin_copy_shares_the_todo_list_with_rust_copies.rs` any of alice, bob and the
hub is Kotlin, the oracles that read the network judge the mix, and a Kotlin copy
is held to putting the traffic of a Rust one on the network, line for line. That
test needs a JVM and `./gradlew :sce-kotlin-world:installDist`; with neither it
skips unless `SCE_REQUIRE_TOOLS` is set. The same server hosts the standard shared
record list as the copy on a device that holds the list through the peer core of
ADR 0079: the core runs beside the machine through its C ABI, and a round's every
exchange with the relay is one more line of the protocol, which the world carries
over its own network (`a_shared_list_is_held_through_the_core_on_every_device.rs`).

A step is read after the macrostep its event started has run to quiescence, and
the first step, which may send none, after the machine has started and settled.
The generated policy says which call a machine needs (`needs_event_scheduler`):
`step` drains the queues and nothing else, and a machine with a delayed send or a
child session is driven by `tick`. The engine reports no point at which it has
settled, so a driver runs five rounds, enough for a child to take an event its
parent forwarded in one round and for its end to reach the parent in the next;
a round that finds nothing to do changes nothing. Time is virtual on the
generated backends. The Interpreter's scheduler runs on the wall clock, so it
waits the time a step names: a scenario keeps every read at least 500ms from a
due time, and the time it moves is the time the Interpreter spends on it.

What holds the scenarios to one meaning. Each driver — `static_scenarios.rs`
(Rust), `StaticScenarioTest.kt`, `static_scenarios_test.go`,
`test_static_scenarios.py`, and `test_static_scalars.c` with `static_scenario.h` —
must name every scenario of a machine its backend lowers, which
`every_scenario_is_replayed_on_every_backend_that_lowers_its_machine` asks the
generator rather than a list; the C++ build (`sce_add_static_scenario_suite` in
`tests/CMakeLists.txt`) and the Interpreter find them by scanning the directory. The Rust table `backends/rust/scenarios/src/machines.rs` is also built
for `wasm32-unknown-unknown` and run under Node and Chrome
(`scripts/gate wasm32-scenarios`). A member a driver does not know is ignored by
most and refused by the C one, so a misspelt key would pass where nothing reads
it: `sce-build/src/scenario_replay.rs` holds the members and the rules between
them, `sce-codegen scenarios` checks a file against them (§2.18, "A replay
scenario"), and `sce-build/tests/every_replay_scenario_keeps_to_its_vocabulary.rs`
holds every committed file to them and to the machine it names. A fixture a scenario cannot judge, such as what a machine
sent over a transport (`static_send_http`), has none and is held by tests of each
engine. To add a scenario, write the file, add its row to the Rust table, and
name it in each driver; a driver that does not fails the guard above.

**An algorithm on its own.** `sce-codegen lower-algorithm <document>` lowers one
`sce:kind="algorithm"` document without a statechart around it — an
`sce:std/...` name or a path — and prints one JSON line naming the symbol and the
expression that installs the library and the algorithm. It is refused as an
import of it would be, and for the same reasons. A failure throws an Error whose
`sceFailure` is the name a generated backend reports (`overflow`,
`divide-by-zero`, `precondition`, `out-of-range`, `capacity-exceeded`), so a
caller compares failures by name and not by message. A signed minimum divided by
`-1` fails `overflow` and so does its remainder, which is `0` mathematically:
SCE_FORGE.md §3.4.1 makes the pair one answer on every backend. The one name no
backend has is `unrepresentable`, for an integer the Interpreter's data model
cannot hold, which is one beyond the 2^53 a Number holds exactly handed to a
variable or an event, or a Number that is not an integer a Number holds exactly
used as an operand; inside the algorithm the integers are exact to the width of
their type. A BigInt is how the algorithm holds one beyond 2^53, so an argument
or an answer past it is a BigInt, which the differential check writes as a BigInt
literal and reads back from a marker object.
`tests/integration/AnAlgorithmRunsLoweredUnderTheInterpreterTest.cpp` holds every
algorithm fixture of the conformance catalog to the cases the six backends are
held to (`tests/forge/conformance/numerical_reference.json`). A fixture the
lowering refuses is reported with the construct it names, a case that fails
`unrepresentable` is counted and not compared, and a case a value of the
reference has no form for is not asked; each count is printed, so a comparison
that stopped being made shows as a number that fell.

An algorithm that loops over a bounded-collection import
(`<sce:foreach in="<alias>">`) is the one construct this lowering leaves out by
decision and not for want of work. A bounded-collection is run by every
generated backend, but a `sce-static` statechart has no variable of that kind,
so nothing could hand the Interpreter's copy of such an algorithm a collection
to loop over; lowering it would be code no statechart reaches. It is refused with
`generate/unsupported-feature` naming the loop and this reason
(`an_algorithm_looping_over_a_bounded_collection_is_refused_by_name`). A statechart
does not hold a bounded-collection, whose handle is an identity and not a value
(docs/adr/0108, D9 and "Alternatives rejected" 2): the table a statechart holds by
key is a map (Map and set variables, above; docs/adr/0108), and an algorithm walks
it through a map slot, `<sce:foreach in="<slot>" item="v" key="k">` (An algorithm's
map slot, below; D5).

### §2.16 A closed interface — `sce:interface="closed"`

An event-schema types the payload of the one event it names; an event no
imported schema names keeps the dynamic `_event.data` baseline with no
diagnostic (EventSchema kind, "Schemaless fallback"). That stays the
default, and it means nothing holds a statechart to the interface its owner
accepted. A statechart root may instead declare
`<scxml sce:interface="closed">`, and is then held to the event-schemas it
imports (`<sce:import kind="event-schema">`) in both directions:

| What crosses | Admitted when |
|---|---|
| an event a transition takes | a descriptor that matches an event some imported schema declares (W3C SCXML 3.12.1 matching, so `coin` admits `coin.inserted`), an event the statechart gives itself on its INTERNAL queue (a `<raise>`, or a `<send>` to `#_internal`), or a platform event (`error.*`, `done.state.*`, `done.invoke.*`); `*` declares nothing and is admitted. A `<send>` to the session itself with no `target` is NOT an event it gives itself in this sense: W3C SCXML 6.2.4 puts it on the EXTERNAL queue, the one a caller delivers to, so a caller can send the same name, and a transition that takes it is refused as `scxml/undeclared-interface-event` with the reason (`ReceivesSelfSent`). Declare the event in an imported schema, or send it to `#_internal` |
| a `<send>` out of the session | its `event` is exactly an event an imported schema declares |
| a `<send>` with `eventexpr` | never: a computed name cannot be checked, so name the event |
| a `<send>` to the session itself (no `target`/`targetexpr`/`typeexpr`, or `#_internal`, through the SCXML Event I/O Processor) | some transition takes its event — otherwise it is a message the machine sends itself and discards, which is what an output with no destination looks like |

The first event that breaks the rule is refused as
`scxml/undeclared-interface-event`, naming the state and the event, and
listing in its message every event the imported schemas declare. The only other value
of the attribute is its absence; anything else is refused as
`validation/attribute-rule-violated`. A forge root does not take it.

What the rule buys is a property, not a list: on a closed statechart that
builds, **the events a caller can deliver are the events its imported schemas
declare** (the Rust backend's `EXTERNALLY_DRIVABLE_EVENTS`, from the model's
`externally_drivable_events` in `apis/forge-ast.v1.schema.json`), plus the
platform's own. A timer or a retry the machine sends itself is the
case that broke it: sent with no `target` it travels the external queue, so it
was both "the statechart's own" to this check and a name any caller could send
to skip a wait. Measured 2026-09-30 on a retry client (three 200 ms deadlines,
each taken by a transition): with the deadlines sent without a target the
closed document was accepted and its drivable events were the two declared
inputs and `internal.deadline1..3`; with `target="#_internal"` it is accepted
and they are the two declared inputs alone. ⚠ It does not judge intent: an
owner who wants a caller able to fire the timer declares it, and the machine
then says so in that constant.

An event that carries no data is declared by a fieldless schema (EventSchema
kind, "Fieldless schema"), not left out of the interface. An imported schema
the seam could not read — missing, unreadable, or itself refused — is
reported in its own words, at its own file and row, and not as the interface
declaring nothing: a closed document is judged against schemas that read.

The default interface is open and stays it, and it is not refused. But a
statechart that imports event-schemas and does not declare its interface
closed is holding schemas that describe a boundary nothing holds it to, so the
run says so: the manifest's `open` (and the acceptance report's block B and
record) carries an `interface` line naming the imported aliases and the
repair — declare it closed, or tell the owner the boundary is open. A
statechart with no schema says nothing, since nothing tells the product it was
meant to have one, and a statechart that declares it closed says nothing
because it is. Measured 2026-09-30: a draft handed on as passing had its
`sce:interface="closed"` removed to get past a check, every import still in
place, and its answer said nothing of the change.

A closed interface does not say that a CALLER may send an event the machine
also sends itself, and the owner is the one to say it. A `<send>` to the
session with no `target` goes to the external queue (W3C SCXML 6.2.4), so an
event a transition takes and the machine sends itself that way is one a caller
can send too, and for a timer that is a way to skip the wait. Declaring it in an
imported schema is one of the two repairs the closed rule names, and it makes
the timer a listed input of the interface with nothing said about it. So the
manifest's `open` carries a `self-delivered` line for every statechart, open or
closed, naming those events (`open_matters::self_delivered_events`: literal
names, sent to itself with no `target`, taken by a transition or an
autoforwarded child, not also put on the internal queue) and the two ways
out: send each with `target="#_internal"`, or the owner says callers may. A send
to `#_internal` and a `<raise>` are the internal queue and are not listed. The
acceptance report shows it as `caller sends` and the record keeps it in
`open_at_acceptance`, so an accepted design says what a caller could do to it.
Measured 2026-09-30, fifteen drafts by a real client under a closed-interface
profile: fourteen declared a timer they send themselves as an input event, and
the answer to the owner said nothing of it.

It is judged where a statechart's imports are read, the parser's import
seam, so every entry point that parses a document from a file judges it.
The in-memory path, which reads no sibling documents and so resolves no
schema, does not judge it — as it does not judge the typed payload paths
that seam validates.

Measured 2026-09-29, before the rule existed: five drafts of one
specification whose prose left the interface open invented five
interfaces — where a price came from, what an input event was called and
what it carried — and all five wrote their outputs as `<send>`s to the
session itself. The declaration is how an interface the owner accepted
first, as its own event-schema documents, holds every later draft of the
behaviour to one boundary. No tracked document declares it, so the rule
moves no existing verdict.

### §2.17 An authoring profile — `--profile`

SCE judges a document by its grammar and by what SCXML means, and it cannot
know what its author was asked for. A statechart with no event-schema and no
`sce:interface` is a W3C conformance document, a legacy machine, or a design
about to be shown to an owner, and nothing in it says which. Reading intent
off a proxy — a recorded kind basis, an import — attributes an expectation to
a feature that means something else, so intent is stated instead, in a file
the owner keeps beside the specification:

```json
{ "record": "sce-authoring-profile", "v": 1, "name": "owner-review",
  "interface": "closed", "evidence": "anchored",
  "names": { "state": { "style": "snake" },
             "event": { "style": "snake", "tokens": { "min": 2, "max": 3 }, "prefix_free": true } },
  "guidance": ["Ask before writing."] }
```

| Field | Class | Meaning |
|---|---|---|
| `record`, `v` | | `"sce-authoring-profile"` and `1`. Read and checked before any setting, so a profile from a newer tool is refused for its version. |
| `name` | | A label a report may print. Configures nothing, and is part of the file's bytes like every other character. |
| `interface` | enforced | `"closed"`: every statechart declares `sce:interface="closed"` (§2.16). Absent: the interface is not constrained. |
| `names` | enforced | How the names a document defines are spelled, by class of name. See below. |
| `evidence` | enforced | `"anchored"`: every `<sce:evidence>` of the `<sce:kind-basis>` carries a `provenance` anchor. An unanchored one is refused as `profile/evidence-unanchored`, quoting the evidence. |
| `traceability` | enforced | `"required"`: every state and every transition claims a requirement (`sce:req`). One that claims none is refused as `profile/element-untraced`, naming it. See below. |
| `house_rules` | reported | The owner's standing answers to gaps that recur, each `{id, rule}` and, where the owner's words were kept, `quote` and `confirmation`. A draft that applies one cites it, `sce:assumed="<id>"`; every citation is listed. See below. |
| `guidance` | guidance | Instructions to whoever writes the document, handed over as written. Nothing checks them. |

Every setting belongs to one class and the schema fixes it, not the file:
**enforced** (a draft that breaks it is refused), **reported** (a departure is
listed and the owner decides) or **guidance** (handed to the author, checked by
nothing, and said so). The one reported setting is `house_rules`; a term
dictionary would be another, since which term a name stands for is a reading of
the prose that can be listed and not refused. A profile that names a setting this build does not
know, a value a setting does not take, another `record`, or a version it does
not read is refused **whole** as `cli/profile-unusable`; applying the part that
was understood would say a document was held to a profile it was not. The
record is keyed on which refusal it is, and the path the caller typed is its
`actual`. A setting that is present says something: an empty `names`, a rule
with no entry, a list with nothing in it or a range that runs backwards is
refused the same way, by the reader and by the schema.

`--profile <PATH>` is taken by `check` (one document and a document set),
`generate` and `orchestrate`, which judge the same way — `orchestrate` is the
producer a set-route `check` predicts, and `cli_orchestrate_check_parity`
holds the two flag lists together. A statechart that is valid and is not what
the profile asks for is refused, and every finding of every statechart is
listed, since the owner is deciding about the whole design: in the order the
settings are described (the interface, the names by class, the evidence). On a
set the profile is judged after `--strict-unresolved` and before `--lint`, the
order a single document asks them in, and a statechart that does not read is
left to the compile that follows. It is judged on the model as parsed, before
the analyzer, so a design the profile refuses generates nothing.

`profile/interface-not-closed` names the statechart, the profile's `name` when
it has one, and the event-schemas it imports and so describes a boundary with.

#### The `names` setting

Four classes of name are the ones a document introduces: `document` (the `name`
of the `<scxml>` root), `state` (the id of a state, parallel, final or history),
`event` (an event the document raises, sends or takes by a literal name) and
`data` (a `<data>` id). Each takes a rule with any of `style`, `max_length`,
`forbidden_words` and `required_prefix`; `event` takes in addition `tokens`
(how many dot-separated tokens, `min` and `max`), `first_tokens` (the tokens a
name may begin with) and `prefix_free`.

What a document does not choose is not judged. An event an imported
event-schema declares is a fact about the platform the schema describes, and
is taken as it is, wherever the style would have spelled it otherwise. The
platform's own events (`error.*`, `done.state.*`, `done.invoke.*`), any name
that begins with an underscore, and a descriptor that is a pattern (`door.*`,
which matches events and declares none, §3.12.1) are nobody's choice either.

A style is ASCII and is applied to one token: a state id, a data id, the
document name, or each dot-separated token of an event name. `snake` is
`door_open`, `upper_snake` `DOOR_OPEN`, `camel` `doorOpen`, `pascal`
`DoorOpen`, `kebab` `door-open` and `lower` `dooropen`. A capital letter in
`camel` and `pascal` starts a word and is followed by a lower-case letter or a
digit, so an acronym is a word (`doorHttp`, not `doorHTTP`), which is what
makes the rule decidable and also means a one-letter word after the first has
no camel or Pascal spelling. A forbidden word is compared with the words a name
is made of, without regard to case, so `door`, `Door` and `DOOR_OPEN` all
contain `door`. The respelling a style implies is in the message when the style
accepts it, and only then.

`prefix_free` is a correctness rule in the form of a naming rule. W3C SCXML
3.12.1 matches an event descriptor by token prefix, so a transition on `door`
also takes `door.open`. With the rule on, no literal event name of the
document, and no name its event-schemas declare, is a token prefix of another;
the finding is made once per pair, on the shorter name.

The four codes are `profile/name-style`, `profile/name-limit` (a forbidden word,
a length, a prefix), `profile/event-structure` (the token count or the first
token) and `profile/event-prefix-of-another`, each keyed on the class, the name
and the rule and never on the profile's label, and none carrying a `fix`: the
repair renames a definition and everything that refers to it, an edit at more
than one place that no single `fix` locates.

A spelling is the part of a naming preference a machine can hold every draft
to, and it is only that part. Which word a draft uses for a concept — `open
request`, `request.open`, `hold elapsed`, `auto close` for one clause — is a
reading of the prose, and no setting here decides it. Measured 2026-09-30, five
drafts of one door specification under a profile of spellings all kept to it,
and the number of classes the drafts fall into did not fall (the words parted
where the spellings had): a naming rule makes drafts agree on how a name is
written, not on which name.

#### The `traceability` setting

`"traceability": "required"` asks that each state and each transition of a
statechart claim a requirement (`sce:req`), so that the design says, element by
element, which sentence of the specification it is there for. An element that
claims none is refused as `profile/element-untraced`, once per element, naming
the state or the transition (its state, its event, its target) and placed where
it is written. Which id is the right one is a reading of the specification that
only its author makes, so the refusal offers no fix; `scxml_requirement_set`
(`tools/authoring`) makes the ids from the words of the specification a client
quotes.

It exists because an instruction did not do it. Measured 2026-10-01, fifteen
drafts by a real client under a closed-interface profile, the server's
instructions telling it to put each requirement's id on the element that carries
it: none did, and none named the tool that lists them, because the request asked
for a kind, a draft, a check and what is left open, and that is what it did. An
owner who wants each sentence found in the design says so here, and a draft that
ignores it is refused. Absent, nothing changes: a statechart with no `sce:req`
is as accepted as it was.

It reads states and transitions and NOT what runs inside them. A transition's
own actions do not inherit its `sce:req` (an `<onentry>`'s do), so the
acceptance report's table counts a `<cancel>` inside a claimed transition as
claiming nothing (`requirements_report.rs`, "The unclaimed block dilutes"; on one
real document its unclaimed block went from 2 to 7 with no new behaviour), and a
rule over every node would refuse a design that claims every sentence. A state
and a transition are the units that do not dilute. The rule says an element
CLAIMS a requirement and never that the claim is right: whether the id belongs
on it is what the acceptance report puts beside the sentence for the owner to
judge, and whether every requirement is claimed is `scxml_requirements` with the
specification's manifest.

#### The `house_rules` setting

A house rule is the owner's answer to a gap that recurs across specifications,
decided once: *an event a state does not mention is ignored*; *the initial
state is the first condition the specification lists*. A draft that meets such
a gap does not ask, and does not guess; it applies the rule and cites it by its
id on the element it applies to — `sce:assumed="H1"`. The product reads the
citation and nothing else about the rule, which is prose.

A citation is the owner's standing answer and not a value chosen without one,
so it is said apart: the manifest's `open` carries a `house-rule` entry (the
places, and how many times each rule was applied), the marker's record in
`unresolved` and in `sce-codegen unresolved --profile` carries `house_rule:
true`, and an acceptance record keeps the entry as `house-rule` rather than as
an assumed value. Only an `sce:assumed` counts: an `sce:unresolved` that names
a rule's id is still a question. A run given no profile cannot tell a rule's id
from any other and reports every `sce:assumed` as before. An id names one rule
(a profile that lists it twice is refused whole, since a draft citing it could
not say which it applied), and a decision of the same id in the owner's
decision record wins over a rule for its clause.

What this cannot see is a rule applied without its citation: a draft that
ignores an unmentioned event and says nothing has applied the rule silently, and
no check reads a document's behaviour against prose. It is the same limit the
decision record has, and the authoring core's `decisions` check is what licenses
a citation — it refuses an `sce:assumed` that cites neither a decision nor one of
the profile's rules.

So the manifest says what it can see about it: under a profile that holds house
rules, `profile.house_rules` is `{held, cited}`, the rules the profile holds and how
many distinct ones the run cites (a rule applied at three places is one; an id the
profile does not hold is none). `cited: 0` of `held: 3` is an explicit zero, because
a design that applied every rule and cited none reads, in the rest of the manifest,
as one that applied none, and an acceptance of it records no applied rule. Measured
2026-10-02, eight drafts under a profile of three rules all applied them and none
cited one; once the check's answer said `held 3, cited 0`, all eight cited, each on
the element the rule applies to. The product still cannot say that a citation is
RIGHT.

A forge document is judged only where a setting reaches its kind. `evidence`
reaches every kind that states a kind basis. `names` reaches an event-schema
document: the event it declares (`sce:event-name`) is a name of the `event`
class, judged by the same rule, `tokens` and `first_tokens` included, and the
ids of its fields are names of the `data` class. That is where a boundary event
is spelled once: a statechart takes the name from the schema it imports and is
not judged for it, so a rule that reached only the statechart would leave the
names an interface is made of outside the profile. The other kinds have names
of their own — a transform's outputs, a codec's fields — that no setting
judges yet. A finding in a forge document names the document and no row, since
the model keeps none for an event's name, a field or an evidence.

The manifest's optional `profile` object carries the profile's `name`, its
`sha256`, `judged` (the number of documents it was applied to: the ones it asks
something of — a statechart when some setting reaches statecharts, a forge
document when some setting reaches its kind) and `guidance` (how many
instructions it handed over, none of which was checked; omitted when there are
none). A profile of house rules and guidance alone asks nothing of any document,
so a run under it, and a run whose documents no setting reaches, report
`judged: 0` and are not read as a pass; a run given no profile omits the
object, and one that failed the profile emits no manifest. The in-memory path,
which reads no sibling documents, takes no profile. `prefix_free` is judged
over the names a statechart defines and the event-schemas it imports, so it
needs the statechart: a schema judged alone has one event and no other to be a
prefix of.

An acceptance record pins the profile beside the specification and the
decision record, under the role `profile`, and holds it to the same rules: at
most one, compared by content, and a role left out is part of the answer — a
design accepted under no profile does not answer for a request that names one,
and the reverse. `accept --profile` judges the design first and refuses a
statechart that departs from the profile, since an acceptance is the owner's
statement that this design is what they accept. `acceptance-check --profile`
asks whether the record was taken under this profile. A design is *held to* a
profile rather than authored from it, and the lapse sentences say so.

The record also keeps WHICH house rules the design applied, as `applied_rules`:
each rule the design cites (`sce:assumed="H1"` that the profile holds), with the
text the profile gave it when the design was accepted and the number of places
that cite it, sorted by id; a rule the profile holds and the design never cites is
not there, and neither is an id the profile does not hold. Optional, omitted when
empty, and refused when read if no profile is pinned for the rules to have come
from, if a rule is named twice, or at no place. It is the content a reader of the
acceptance needs without asking for the profile. And when the profile's bytes move
and it still loads, the lapse names each applied rule that moved, beside the
profile's own lapse: `house rule H1, which the design applied at 3 places, now says
"…"; it said "…" when the design was accepted`, or that it is no longer in the
profile. An edit to a rule the design never applied lapses the profile and names no
rule, and a profile that no longer loads names none either, since a rule it cannot
be read for is not said to be unchanged.

A rule may say where it came from. `quote` is the owner's own words, copied as they
were said; `confirmation` is `relayed` where a client reported that the owner said
yes to the rule as worded. The word is modest on purpose: the product was not in
the conversation, so it records a client's report and never "the owner confirmed".
A rule written into the profile by hand carries neither, and is never read as
confirmed. `confirmation` needs the `quote` (a yes says what it was a yes to), and
an empty `quote` is refused. Each applied rule in the acceptance record repeats both
(`applied_rules[].quote`, `.confirmation`, omitted when absent), so the acceptance
says on what authority the design applied it. They are recorded as the rule stood
at acceptance and are not compared afterwards: the lapse of a rule is about what it
says. The authoring server's `scxml_house_rule` makes such rules from the owner's
words and saves nothing until the client reports the owner's yes. On a local server
it can then write the profile (`out`): whole or not at all (a temporary file renamed
over the target), and over a file already there only when that file still holds the
bytes the rules were added to, so an edit made since is never overwritten. The
profile's revision is its digest, which the acceptance record already pins; no
counter is kept beside it.

#### Which acceptances a change touches

A profile is shared by every specification an owner keeps, and editing a rule raises
a question `acceptance-check` answers one record at a time. `sce-codegen
acceptance-impact RECORD... --root DIR` asks it of many: each record is rechecked
for the variant it was taken for, and the answer is one JSON line per record
(`record`, `variant`, `holds`, and `lapses`), then a summary line (`records`,
`holding`, `lapsed`, `unusable`). A lapse is data beside its sentence: `kind`
(`variant`, `manifest`, `missing`, `moved`, `added`, `unparseable`, `source`, `rule`,
`not-authored-from`), the fields of that kind under their own names, and `message`,
the sentence `acceptance-check` would have printed. For a house rule that is `id`,
`places`, `recorded` and `current` (null when the rule is gone), so a consumer finds
the designs that applied a changed rule without reading an id out of prose. A design
accepted under the profile that did not apply the changed rule still lapses as
`source`, since the file it was accepted under is other bytes; one accepted under no
profile holds. It is a report: exit 0 whenever it ran, and a record that cannot be
read is a line of its own (`unusable`, with `kind` and `detail`) that does not end
the scan. The authoring server offers it, on a local server only, as
`scxml_acceptance_impact`, which also gathers the rule lapses by rule id.

The scenario set (§2.18) is pinned the same way under the role `examples`:
`accept --scenarios` and `acceptance-check --scenarios`, at most one, compared by
content, a role left out being part of the answer. The examples whose passing
closed a requirement (`scenario-passed`, §2.19) are part of what the owner accepted
the design WITH, and a set edited afterwards is another set. The record pins the
set's bytes and says nothing of how its scenarios came out: that is a run's, on an
engine, asked again by `requirements --scenarios --trace`. A file that is no
scenario set is refused as `cli/closure-input-unusable` and not pinned; a set with
problems is a finding, not a refusal.

What a profile cannot configure: the obligation to mark a guess, W3C SCXML
semantics, the kind catalog and `<sce:kind-basis>`, and acceptance by a person.
No setting is named so that it could. The open-interface line of §2.16 stays
as it is — it says a mismatch the document itself shows, where the profile
states what the owner expects.

### §2.18 A scenario set — `sce-codegen scenarios`

Requirement closure asks whether a node claims a requirement's id, which is
evidence only for a requirement met by something existing. A requirement met by
something NOT happening has no honest answer among its outcomes, and
`needs-scenario` says what would carry it: a scenario asserting the thing does
not occur, and passing. A scenario set is the input of that column: examples of
what a specification says a machine does, in the owner's words, kept in a file
beside the specification.

```json
{ "record": "sce-scenario-set", "v": 1,
  "specification": { "doc_id": "retry-client", "rev": "1" },
  "origin": "ai-proposed",
  "interface": { "inputs": [{ "name": "RequestNeeded" }],
                 "outputs": [{ "name": "SendRequest" }] },
  "scenarios": [
    { "id": "T2-boundary",
      "quote": "If 200ms pass without a response, it sends SendRequest again.",
      "steps": [
        { "send": "RequestNeeded", "expect": { "outbound": [{ "event": "SendRequest" }] } },
        { "advance_ms": 199, "expect": { "outbound": [] } },
        { "advance_ms": 1,   "expect": { "outbound": [{ "event": "SendRequest" }] } } ] } ] }
```

A step sends one event, or lets virtual time pass, or does neither and only
observes (step 0 is judged on the initial configuration, so what the start
itself sent is part of it). What is observed is a closed list: `outbound` (every
event the machine sent to something outside itself during the step, in order;
`[]` means none), `finished`, `condition` (a state the specification names) and
`data` (a data item the specification names). Anything left out is not checked.
Time is virtual and never wall-clock.

The `interface` is the part a specification rarely supplies. It names the events
sent in, the outputs, the payload fields and their types, and the conditions and
data items an example may mention, and it is a PROPOSAL the owner accepts with
the examples. Measured on four specifications (door, connection, vending,
retry), only the retry specification named its signals; the others left the
inputs, the outputs, or both for the example to invent. An output may carry the
`via` route it leaves by; one that carries none is an output whose route nobody
has decided, and an engine cannot observe it — which is correct, because under
W3C SCXML a send to a target that cannot be reached is `error.communication`,
not a delivery.

A scenario that cannot simply run says why rather than being dropped.
`assumes` lists what the example takes as given that the specification does not
state (the condition the machine starts in). `awaiting-decision` is a question
the specification leaves open, put as an example, with the expectation written
for each answer (`decision.alternatives` names the scenarios of which one is
kept). `blocked` waits on a fact nobody has decided (`blocked_by`). A sentence
that claims something no run can show, such as "indefinitely", carries a
`bound`, and a result says it was bounded.

`sce-codegen scenarios <file> [--specification <path>]` reads a set and writes
a summary record, a record per scenario and a record per problem, one JSON
object per line. The problems are findings: the command exits 0 with them and
the summary's `usable` says whether there were any. It reports every problem at
once (`PROBLEM_CODES` in `sce-build/src/scenario_set.rs` lists them): a name used
that the interface does not declare, a payload of the wrong type or missing a
field, a status that does not agree with what the scenario carries, a runnable
scenario that asserts nothing (it would pass whatever the machine did), and,
with `--specification`, a quote that is not in the specification word for word
(runs of white space are one space; nothing else is forgiven). A file that is
not a scenario set at all (not JSON, another `record`, another `v`, a field this
build does not know) is refused as `cli/closure-input-unusable` with `what` set
to `scenario set`, and prints nothing.

`origin` is a declaration (`ai-proposed` or `owner-written`) that SCE cannot
verify and repeats in every result. This surface runs nothing and says nothing
about any design: which engine drives a machine is not part of it, and the
judgement of what an engine observed against these expectations is §2.19. The
sets shipped in `sce-build/tests/fixtures/scenario_sets/` (34 scenarios) are
held to the schema, read, counted and quoted against their specifications by
`every_set_the_product_reads_validates_against_the_wire_schema`.

**A replay scenario.** The other scenario format is the one every backend's driver
replays against a generated `sce-static` machine (§2.15, "What holds the scenarios
to one meaning"): a JSON object that names its `machine` (a fixture's stem, or a
standard statechart by its library name) and lists its `steps`, and carries no
`record`. `sce-codegen scenarios <file> [--machine <document>]` reads one and
writes a summary record (`kind: "replay-scenario"`, its `dialect`, its `machine`, its
`steps`, the document it was `checked_against` or `null`, `problems`, `usable`) and
a record per problem (`path`, a JSON pointer into the file; `code`, one of
`PROBLEM_CODES` in `sce-build/src/scenario_replay.rs`; `detail`). The problems are
findings, as a set's are, and every one is reported at once: a member no driver of
its dialect reads (a misspelt `hostcalls`), a member of the wrong kind, a step that
states its wait in both units (`advance_ms` and `advance_us`, `time-in-two-units`), a
step that sends an event and moves time in the dialect whose drivers disagree on the order,
an event's member on a step that sends none, a machine read after it ended, a send's
target that is no peer, a child stated twice, a `sent` or a step's `invoke` in a
scenario that runs its machine with no router (`"router": false`, docs/adr/0046),
whose sends nothing records. With `--machine`, or for a standard
statechart the scenario names by its library name, which is read from the library,
the names are held to the document too: the machine's stem, each event the scenario
sends the machine itself (one no event the document writes, and no transition's
descriptor, matches is dropped by every engine, so it is refused unless the step
says `"dropped": true`), each state and variable it expects, and each input it gives
the machine's host a value of (`unknown-input`).

A byte string is written `{"hex": "<digits>"}`: an even number of hexadecimal digits,
two a byte, either case read and lower case written; a text stays a JSON string, so a
reader tells the two apart with no machine in hand. Every driver reads a scenario into
the spelling the machine's wire writes, the text whose characters are the bytes' code
points, as it reads the file, and then hands a step's data to the machine and compares
what it holds with no type in hand. Digits that are not two a byte are `bytes-hex`, at
the `hex` member; with the machine in hand, a text where every type the place may hold
is a byte string is `bytes-not-hex`, naming the hex form, and hex where none of them is
`hex-not-bytes`. Until 2026-12 a scenario wrote a byte string as that Latin-1 text,
which no reader could tell from a text, and a character past U+00FF in it stated a
value no type holds; that spelling is the one `bytes-not-hex` refuses.

A scenario of a machine built from the values its deployment supplies
(`<data sce:from="deployment">`, §2.15, "A value the deployment supplies") gives them in
a top-level `deployment`: exactly the JSON a host's configuration file holds, which
every driver hands to the machine's own reader (`<Machine>Deployment::read`) and builds
the machine from, a restored one too, with that reader's refusals. It is the
configuration's own text, so a byte string in it is spelled as the configuration spells
one and not in hexadecimal. With the machine in hand, a value it declares no deployment
value of is `unknown-deployment-value`, one it declares and the scenario leaves out is
`missing-deployment-value`, one that is no value of its type, read as the configuration
file is read, is `deployment-value-type` at its place, a scenario of such a machine that
gives no `deployment` is `no-deployment`, and a `deployment` given to a machine that
reads none is `deployment-not-read`; a `deployment` that is no object is `wrong-type`.
A machine is built once, so scenarios that differ only in the deployment are one file
per deployment, each naming the machine, and no step changes it
(`scenarios/static_deployment.json`, and `scenarios/static_deployed_table.json` beside
`scenarios/static_deployed_table_empty.json`, one machine under two tables, replayed by
the Rust, C++ and C11 drivers, the backends that lower the machine). A scenario of the
standard host features (`tests/host_features/scenarios`, docs/SCE_HOST_FEATURES.md)
is its own dialect, `host-features`: its steps give the reference host directives
(`host`) and expect what the host was asked and holds (`host_invokes`, `host_state`),
and they read nothing else a machine's drivers read beyond `state` and `variables`,
`deployment` among them; a byte string in one is written in hexadecimal as in the other.
`--specification` is refused for a replay scenario and `--machine` for a set
(`cli/closure-input-unusable`). Measured 2026-10-21, before the command read one:
`sce-codegen scenarios` refused every replay scenario as "not a scenario set", SCE's
own fixtures included, so a project could check its scenarios only by running a
backend's driver. `sce-build/tests/every_replay_scenario_keeps_to_its_vocabulary.rs`
holds every committed replay scenario to its vocabulary and its machine, and the
command to both.

### §2.19 An observation trace and its judgement — `sce-codegen judge-scenarios`

A scenario set says what a machine is expected to do. What it did is observed by
a driver: a program separate from SCE that runs a design on an engine, sends the
events and lets the virtual time pass as each scenario says, and writes an
observation trace. The comparison is made here, once, so that a second driver on
a second engine only writes traces and cannot disagree with the first about what
a result means.

```json
{ "record": "sce-observation-trace", "v": 1,
  "engine": { "name": "python-lowering" },
  "observes": { "outbound": true, "finished": true, "configuration": true,
                "data": { "unavailable": "the design declares no data" } },
  "runs": [
    { "scenario": "T2-boundary",
      "observations": [
        { "outbound": [{ "event": "SendRequest" }], "finished": false, "configuration": ["waiting"] },
        { "outbound": [], "finished": false, "configuration": ["waiting"] },
        { "outbound": [{ "event": "SendRequest" }], "finished": false, "configuration": ["waiting"] } ] } ] }
```

There is one observation per step of the scenario. `outbound` lists the events
the machine sent outward DURING the step, in order, with their payload when they
have one, and is empty when there were none. `finished` and `configuration` (every
active state with its ancestors) are the state AFTER the step. `data` holds the
names the driver could read. `observes` says which of the four a driver can see
at all, and a channel that is observed is present in every observation. A run the
driver did not make says why (`refused`) instead of carrying observations.

A data name left out of an observation's `data` is a gap whatever the cause. A
driver that knows the cause says it once, at the top of the trace, in
`unreadable` (`{"count": "the generator gives it no reader"}`), and the gap for
that name ends with the driver's words. Without it the gap says only that the
name could not be read, which sends an owner to look for a fault the driver
already knew about.

A refusal says whether another machine would refuse the same run. `refused`
may carry a `cause`: `design` when what the design did made the example
unplayable (an error no state answered, an open route, a macrostep the engine
cut short, a design that would not start), `environment` when the machine that
ran it did (time, memory, a crash, a kill), `decision` when the design leaves
open a question the example needs answered. The last is judged `blocked`, not
failed and not a gap, with the decision named: it is neither the design's
defect nor a fact about the machine, and it ends when the owner answers. The
verdict and gap records repeat the cause, so a client can tell a design that
never settles from a run that was only slow. A refusal that names no cause is
reported with none, and is not read as
`design`. The trace may also name the `limits` the driver ran under (events,
instructions, seconds, bytes) and the `isolation` it was kept in; the summary
repeats both unread, so a verdict states the bound it was made under.

`sce-codegen judge-scenarios <set> <trace>` writes a summary record, a record per
scenario (`pass`, `fail`, `not-judged`, `blocked`, `awaiting-decision`), and a
record for each failed check, each gap and each problem. The comparison:
`outbound` is the same events in the same order and number, an expected payload
is a subset of what was sent, and an expected event with no payload checks none;
`finished` is equal; `condition` is a member of `configuration`; `data` is equal
as a number, text or boolean, and 3 and 3.0 are one value.

`not-judged` is not `fail`, and the judge keeps them apart on purpose. A driver
that cannot see a channel must not make a design look wrong, and must not make it
look right: a scenario that asks about a channel declared unavailable is
`not-judged` with the driver's reason, and so is one whose run was refused or
absent, or whose trace is defective (a channel declared observed and missing from
a step). A check that WAS observed and did not hold is a `fail` even when other
checks of the same scenario could not be judged: a failure is conclusive and a
gap is not. A scenario that is `blocked` or `awaiting-decision` is never judged,
whatever the trace holds. A set that has problems, or a trace that names (by
`scenario_set.sha256`) another set than the one given, judges nothing, and
the summary's `judged` is false: a verdict from either would be about nothing.

The summary carries the engine's name, the `origin` of the examples and the
digest of the set, and says what a pass means: that the machine behaved as these
examples say, on this engine, over these inputs. It does not say the design is
right, it does not say the examples are the owner's, and a scenario with a
`bound` passed only up to it. The command exits 0 with whatever it finds; a file
that is not a scenario set, or not an observation trace, is refused as
`cli/closure-input-unusable` and prints nothing.

#### The names, held to the design

A scenario set proposes the names its examples are written against (its
`interface`), and the owner accepts them with the examples. A design is drafted
separately, from the same prose, and nothing held the two to each other: measured
2026-09-29, five drafts of one specification invented five interfaces, and an
example that names a state the design calls something else FAILED, which reads as
the design misbehaving when it is two names for one thing.

So the design's half is published. `sce-codegen check` and `generate` carry
`surface` on their manifest for a single statechart (omitted for a document set,
whose union is nobody's interface): the events a caller can deliver (the §2.16
set), the events a `<send>` puts outside the session by their literal names, its
states and its data. Each is the analyzer's own fact, not a second reading of the
document; `computed_outputs` says a send names its event by expression, so the
outputs a design never sends cannot be listed, and `takes_any_input` says a
transition takes `*`. `calls` names the operations the design calls of its host,
its `<sce:action>` elements, each once (docs/adr/0190, D8); a call is not an
output, so it is listed apart and the judge compares it with nothing the
`interface` names. A driver copies the surface into the trace (`surface`, the
same shape), and the judge compares it with the set's `interface` in both
directions, as one `interface` record after the summary:

- `unserved_inputs` / `unaccepted_inputs`: an input the examples send that no event
  the design takes answers, and an event the design takes that no input names.
  Inputs match as event descriptors do (W3C SCXML 3.12.1: a transition on `coin`
  takes `coin.inserted`, and not the other way round).
- `unsent_outputs` / `unaccepted_outputs`: outputs the examples name that the
  design never sends, and events it sends that the interface does not name. A
  design with a computed send has no `unsent_outputs`, since it may send any.
- `missing_conditions` / `missing_data`: states and data items the interface names
  that the design does not have.
- `matches`: nothing differs and nothing is unknown. `checked: false` (with `why`)
  is a trace that carried no surface: no comparison was made, and silence would
  read as a match.

One verdict moves. An example that expects a `condition` the design has no state
for is `not-judged` (cause `design`), not `fail`: a state called something else is
a name, not behaviour, and the gap lists the states the design has. Everything else
is reported and changes no verdict: an output that is never sent still fails the
example that expects it, because a design that leaves it out is a defect and not a
spelling.

#### A played example closes the requirement it names

`needs-scenario` (what a `shall_not` requirement reads as, §2.18) says what would
carry a requirement met by something NOT happening: a scenario asserting it does not
occur, and passing. A
scenario names the requirements it is about (`requirements`), and the judge carries
those ids on each verdict. `sce-codegen requirements <document>... --manifest <list>
--scenarios <set> --trace <trace>` holds the list against the examples: the set is
judged HERE, from the trace, and not read from a verdict file, so a requirement is
never closed by a verdict somebody typed. The flags come as a pair and need the list.

Per requirement, over every scenario that names it:

- one scenario `fail` -> `scenario-failed`, for any requirement the document is meant
  to carry (`implemented`, `unresolved`, `missing` or `needs-scenario`), whatever the
  annotation said: a node carrying the id is a claim, a failed scenario an observation
  against it, and `node_paths` still names the nodes that claim it;
- otherwise, for a `needs-scenario` requirement, every scenario that names it `pass`
  -> `scenario-passed`;
- anything else leaves the row where it was: a scenario that is `not-judged`,
  `blocked` or `awaiting-decision` closes nothing.

Each row an example names carries `scenarios`: `scenario`, `verdict` (the judge's own
word), `bound` for a bounded pass and `reason` for a verdict that is neither a pass
nor a fail. A `scenario-evidence` record comes right after `extraction`, before the
first row: the set's `doc_id`, `rev`, `set_sha256` and `origin`, the `engine` the
driver ran on, `used` (and `why_not_used` when it was not), and `problems` for a
scenario that names a requirement the list does not hold. Without the flags there is
no such record and no row has `scenarios`.

⚠ `scenario-passed` is not `implemented`. `implemented` says a node carries the id and
nothing was run. `scenario-passed` says every example that names the requirement
passed on the engine the record names, over those inputs, and a bounded example only
up to its bound. It does not say the examples are the whole of what the requirement
means, that they are the owner's (`origin`: `ai-proposed` is the author's until the
owner confirms), or that another engine agrees.

⚠ Evidence about another specification is no evidence: a set whose `specification`
is not the list's `doc_id` and `rev`, and a set the judge did not judge (a problem in
the set, or a trace taken against another set), move nothing, and `used: false` says
why.

### Cross-kind typed binding (NL→IR Mapping Roadmap Item 2)

When a forge expression reads an imported kind's member via
`<sce:import as="alias"/>` + `alias.member`, the expression layer
judges it where it reads the expression, in every kind: a member the
import does not declare is `expression/unknown-member` (§2.2), with the
import's fields and methods as the fix. ⚠ This used to be a separate
walk over algorithm bodies only — where an import's alias is not a
value, so every reference it accepted was refused next as an
undeclared name — while a procedure, where the alias is a value, was
never walked (measured 2026-09-21). Three codes remain on this axis:

- `validation/cross-kind-field-not-found` — a statechart guard's
  `_event.data.<field>` names no field of the event schema the
  triggering event carries. Diagnostic carries a closed
  `Fix::ReplaceOneOf` set = the schema's declared fields (sorted,
  deduplicated) for `did_you_mean`-style typo repair.
- `validation/cross-kind-type-mismatch` — an event-schema field
  resolves but what the statechart compares with it or sends into it
  cannot be a value of its declared type (a literal the type cannot
  represent, an enum value wider than the enum's underlying type).
  Silent when the use site does not constrain the expected type
  (`Unknown` context). NL→IR Mapping Roadmap Item 4 also routes
  physical-quantity unit mismatches in arithmetic to this same code
  (typed payload `ValidationError::QuantityUnitMismatch`) — adding
  `<sce:param sce:quantity="celsius"/>` + `<sce:param sce:quantity="kelvin"/>`
  inputs to a Transform whose body combines them arithmetically
  triggers the code with the operator and both unit names in the
  diagnostic message.
- `validation/cross-kind-circular-dependency` — the `<sce:import>`
  graph contains a cycle. Defensive check; without it, the enrichment
  pass recurses into infinite open-file work or surfaces as an opaque
  stack-overflow at codegen.
- `validation/transform-output-cycle` — a Transform's outputs depend on
  each other in a cycle. An output MAY read a sibling output: a
  specification routinely names an intermediate value that several
  outputs consume, and the generator lowers such a read to a call of the
  sibling's own `compute_*` function, which is sound because every one
  of them is a pure function of the same parameters. A cycle is the one
  shape that lowering cannot serve — the emitted functions would call
  each other until the stack ends — so it is refused before any language
  is rendered. ⚠ Before this pair existed, a sibling read of ANY kind
  emitted an identifier the signature never bound, with exit 0. The
  reads are taken from the parsed expression, not its text: a string
  literal that spells an output's name is not a read, and neither is
  `previous(<output>)`, which reads the activation before this one and
  so cannot be part of a cycle (§3.4.1).

The `validation/cross-kind-*` codes are emitted by the statechart's
event-schema check and the physical-quantity check; the import graph's
cycle check runs on every forge compile. A forge expression's
`alias.member` never reaches them — the expression layer answers it
first.

---

### Statechart state-reference resolution

Every id an SCXML document uses to name a state must resolve to a
`<state>`, `<parallel>`, `<final>`, or `<history>` declared in that
document. Four reference positions carry the rule:

| Position | Spec | Rule |
|---|---|---|
| `<transition target>` | W3C SCXML §3.5, §3.11, §3.13 | Every whitespace-separated token resolves independently, and the tokens together are a legal state specification. A targetless transition (no `target` attribute) is not a reference. |
| `<state initial>` | W3C SCXML §3.3, §3.11 | Every token resolves to a descendant of the owning state, and the tokens together are a legal state specification. |
| `<initial>` child | W3C SCXML §3.6 | The initial element's transition target resolves; the parser folds it into the owning state's `initial`. |
| `<history>` default | W3C SCXML §3.10.2 | The default `<transition>` child is **required**, and its target resolves. |

Rejection codes:

- `validation/invalid-reference` — a token names nothing. `actual`
  carries the unresolved id and `fix.candidates` the legal set: every
  declared state for a transition target, the owning state's children
  for a compound `initial` (§3.3 restricts the initial configuration to
  descendants, so a wider list would offer illegal values).
- `validation/missing-element` — a `<history>` declares no default
  `<transition>`. This is a declaration rule, not a use rule: the child
  is required whether or not any transition names the pseudostate,
  because without it the pseudostate can never be entered. The legal
  default targets travel in `message` — SCE_ERROR_CONTRACT §3.1 has no
  add-child-element `fix` variant.
- `validation/attribute-rule-violated` — every token resolves and the
  value, taken whole, is not a **legal state specification** (W3C SCXML
  §3.11). All four positions carry the rule: no state on the list is an
  ancestor of another; every two of them meet at a `<parallel>` (a
  compound state or `<scxml>` holds one child, so two states meeting there
  cannot both be active); and an `initial` or `<history>` default names
  only descendants of the state that holds it. `expected` carries the
  rule and `actual` the value as written; no `fix` is offered, because
  which state to drop is the author's decision. The identifier normalizes
  the value's whitespace, since the C++ Interpreter holds it only as a
  list. ⚠ Before this rule every engine accepted such a value in silence —
  the reference pass asks each token alone — and what an engine does with
  one is unspecified. A state named twice is not a breach; the list is a
  set.

These rules are enforced on every path that parses a document, and both
engines carry them: the Rust producers are
`sce-build/src/scxml_references.rs` and the `<history>` arm of
`parser.rs`, and the C++ Interpreter's counterparts are
`SemanticTransitionTargetUnknown` / `SemanticInitialStateUnknown` /
`SemanticHistoryDefaultMissing` / `SemanticIllegalStateSpecification`
thrown from `SCXMLParser::validateModel`. The legal-specification
judgement on the C++ side is `SCE::Core::checkStateSpecification`
(`sce/include/core/ConfigurationHelper.h`), shared with the generated
code; `tests/parsing/fixtures/cross_producer/` holds the two producers to
one code and one identifier for it.

Why these are rejections rather than warnings: the code generators
lower a transition target to a `State` enum variant. An id that names
nothing lowers to a variant the generated enum never declares, so the
document would otherwise pass `check` with `status: ok`, pass
`generate`, and fail in the consumer's compiler.

#### A state element without an `id`

W3C SCXML §3.14: a `<state>`, `<parallel>`, `<final>` or `<history>` that
names no `id` is given one by the processor. SCE reads it as the
specification says: the element is parsed, and everything inside it is kept,
under the id `sce_anon_<element>_<position>` (made distinct from every id the
document writes itself). Nothing in the document can target that id, which
is all §3.14 asks of it; it names the state in generated code and in the
sourcemap. ⚠ Before this rule the parser skipped such an element **and
everything inside it**, with no diagnostic: a `<parallel>` written without an
`id` lost every region, the machine kept the states around it, and `check`
passed because it read the same model. Measured 2026-10-16 on a document of
140 transitions: 3 states and no events were left, and `verify` reported the
events "undeclared". Of the 1198 `.scxml` documents tracked in this
repository, none carried such an element as a state of the document.

#### An SCXML element where executable content stands

W3C SCXML §4.2: an `<onentry>`, `<onexit>`, `<transition>`, `<foreach>` or
`<finalize>` holds executable content (`<raise>`, `<if>`, `<foreach>`,
`<log>`, `<assign>`, `<script>`, `<send>`, `<cancel>`), and an `<if>` also
holds its `<elseif>` and `<else>`. An element of the SCXML namespace anywhere
else in such a body (an `<onentry>` inside a `<transition>`, a `<state>`
inside an `<onexit>`, a misspelt `<asign>`, an `<elseif>` outside an `<if>`)
is refused with `validation/unexpected-child-element` by the content-model
rule of §1 (*A child of a W3C element is one the Recommendation's content
model admits there*), before any block is read: `message` names the holding
element, the stray child and the closed set of executable content, the
position is the stray element's, and `fix.candidates` carries the nearest
spelling for a name that is no SCXML element (`<asign>`). An element of
another namespace is not SCXML's and is skipped as §4.10 leaves to the
platform, and `<sce:action>` is read. ⚠ Before this rule the stray element was
skipped with everything inside it and no diagnostic: a document that wrote
`<onentry>` inside twelve transitions, to send again in every round, ran
without any of those sends. Measured 2026-10-16 over the 1197 tracked
documents: no document carries such an element, and the only SCXML-namespace
name outside the specification's vocabulary is the `<cpp>` the C++ lowering
reads inside a `<script>`.

---

### Design-time lints are opt-in (`--lint`)

Four validators below — graph reachability, event-set exhaustiveness,
guard analysis and recording interception — **reject legal SCXML**. Each flags a document the
W3C algorithms accept and an Interpreter runs; what they assert is
design intent, not validity. They are therefore off by default and
enabled with `sce-codegen check --lint` / `generate --lint`, which call
the same `sce_build::lint_statechart` the library entry points run
(`sce-build/tests/cli_lint_parity.rs` pins the two verdicts equal).

The W3C IRP corpus is why the default is off — these are conformance
documents that build and pass:

| Document | Shape the lint flags | Why the document is correct |
|---|---|---|
| `resources/278` | `s1` unreachable | `s1` exists only to host a `<datamodel>`; the test checks that `s0` can read a variable from outside its lexical scope |
| `resources/576` | `s0` unreachable | The test proves `<scxml initial>` is honoured, which requires the document-order-first state to stay unentered |
| `resources/355` | `s1` unreachable | The test distinguishes default entry by document order; entering `s1` would be the failure |

Turn the lints on for authored documents, where an orphan region or a
sibling missing an event handler is nearly always a mistake.

The rules a document must satisfy to be lowered **at all** — reference
resolution, a resolvable `initial`, at least one state, a loadable
top-level `<script>` — are not lints and always run, on every entry
point (see [state-reference
resolution](#statechart-state-reference-resolution)).

---

### Statechart graph reachability (NL→IR Mapping Roadmap Item 3 Phase A)

Every `<state>`, `<parallel>`, and `<final>` declared in an SCXML
document must be reachable from the document's initial configuration
through the W3C SCXML §3 entry semantics:

- the document `initial` attribute (or the default-first-child fallback
  when omitted)
- compound-state initial-cascade — entering `<state initial="X">`
  enters X (and recurses)
- parallel-all-children — entering `<parallel>` enters every
  non-history child region
- transition `target` edges
- history pseudostate default-target redirection (W3C SCXML §3.10)
- ancestor entry — entering a state enters every compound ancestor
  (§3.6), and an entered ancestor is a full member of the
  configuration: its own transitions are live (§3.13 selection climbs
  the ancestor chain) and, when it is a `<parallel>`, its every region
  is entered (§3.4). A walk that marked ancestors reached without
  following their edges reported `fail` states as orphans across the
  W3C IRP suite

After the parse completes, a BFS over those edges computes the
design-time reach set. A state outside the closure is dead code —
codegen would still emit per-state surface for it, but no execution
path ever enters it. One exception, the **decision region**: a
compound `<state>` marked `sce:assumed` whose `sce:assumed-candidates`
are ids of its own child states makes a choice between readings of the
specification, `initial` being the reading taken. The other children
are the readings not taken and are entered if the choice changes
(§scxml-3.3), so each candidate joins the reach set. It is narrow: the
marker must be `assumed` (an `unresolved` question is not a reading),
and every candidate must be a direct child; a child the marker does not
list is still an orphan. A region lets a guess be written, and run
against its alternatives, with no script engine, because the logic reads
it with `In()`. Two rejection codes:

- `scxml/unreachable-state` — the orphan-state form, emitted when an
  unreachable `<state>` / `<parallel>` / `<final>` declares no
  `<transition>` children. The diagnostic carries only the state id;
  closest-match candidate lists are not surfaced because the orphan's
  id is typically correct — the topology is the bug.
- `scxml/dead-transition` — the per-transition form, emitted when an
  unreachable state contains at least one `<transition>`. The
  per-(source, target) granularity points the author at a concrete
  edge to delete or re-wire. Outranks the state-level form so each
  orphan subgraph reports its first transition rather than just the
  containing state.

Both rejection paths sit in the `scxml/*` family because reachability
is a Statechart-graph rule with no analog on the Forge-kind side
(Forge kinds carry no control-flow surface).

When the orphan has a sibling (a child of the same parent, or another
top-level state) that IS entered, both messages end with a sentence naming
that sibling and saying why: siblings are alternatives, only a `<parallel>`
parent enters all its children (§scxml-3.3, §scxml-3.4). It names the way
out for each intent: put the states under one `<parallel>` to run them side
by side (a top-level one becomes the document's initial state), or add a
transition to enter it later. The first entered sibling in document order is
named, so the message is stable. The sentence is prose in `message`
(SCE_ERROR_CONTRACT.md §1: not machine-parsed, not part of `id`); `actual`,
`fix` and the code are as before, and an orphan with no entered sibling
(everything under an unreachable parent) keeps the bare message.

---

### A document set whose member sends to a parent nobody is

`<send target="#_parent">` (W3C SCXML §6.2.4) names the session that
invoked this one. A machine started on its own has none, and every such
send raises `error.communication` at runtime — while the document is
valid SCXML and builds. Whether a parent exists is a fact about the
deployment, so a single document only PUBLISHES the need (the manifest's
`needs_parent` / `parent_sends`, SCE_ERROR_CONTRACT.md §10) and the
document SET judges it: the set compile (`orchestrate`, and `check` over
`--scxml-set`) refuses a member that sends to `#_parent` when no member
invokes it, as `scxml/parent-send-without-parent`, located on the
member's first such `<send>`.

A member counts as invoked when another member's `<invoke>` names it —
by the child name a static `<invoke src>` resolves to, or by `#<name>`
as a Mesh target. It runs with the design-time lints (the set compile
runs them on every member), because the set cannot see a member
invoked from OUTSIDE it: a host that supplies the parent itself, or a
peer in another build, looks exactly like this from inside. Two cases
are not judged, and are said to be: a set in which any member names a
child by expression (`srcexpr`), since whom it invokes is decided at
runtime; and a set compiled against a deploy topology, whose machines
may be invoked by peers the set does not contain.

A scenario driver is not a parent either, and does not pretend to be one.
It gives the machine a parent only when the interface the examples were
accepted with routes an output through `#_parent` (`via`), which is the
owner's word that there is a caller; the parent records what it is sent and
answers nothing, and the route the driver reports is the engine's own (the
SCXML Event I/O Processor), not the type the interface names. Without that
route the run stops at the first send that reaches for a parent, found by
the send and not by the `error.communication` it would raise (a machine that
finishes in the same macrostep never handles it). The reason says whose
question it is: with an open question on the send (the manifest's
`parent_sends[].decisions`) the example is BLOCKED by that decision; with
none recorded it is refused as the design's, with the two ways out named,
a route through `#_parent` or the question recorded on the send.

#### A route chosen from data the specification leaves open

A `<send>` that writes a `typeexpr` or a `targetexpr` chooses where it
goes when it runs, so the build cannot name the value, and the open
question is usually not on the send: a draft writes
`targetexpr="callerTarget"` because a send needs a target, and marks the
`<data id="callerTarget">` it reads `sce:unresolved`, because the
specification never says who the caller is. The manifest lists every such
send (`computed_routes`, SCE_ERROR_CONTRACT.md §10): the data items the
route expressions name (`reads`, found by the ECMAScript lexer, so a name
after a `.` is a property and not an item) and the ids of the questions
open on the send or on any of those items (`decisions`). A value chosen
without an answer (`sce:assumed`) is applied and is not one.

The same reading is written onto the send in the model, the type's and the
target's apart (`Action::type_decisions`, `Action::target_decisions`; the
manifest's `decisions` is their union), and a generated Python machine raises a
failure OF THE ROUTE with the questions it rests on
(`raise_internal(..., rests_on=...)`). The type and the target fail
independently, so each failure carries only the questions ITS expression rests on
(and the send's own): the `typeexpr` not evaluating, or naming a processor this
platform does not support, carries the type's; the `targetexpr` not evaluating,
producing an address this processor cannot use, evaluating to nothing, or the
delivery to it being refused or reaching nobody, carries the target's. A type
that names a variable nobody declared, beside an open target, is the draft's: an
answer about the target would not mend it (measured 2026-10-02, a merged list
laid it to the caller).
The engine holds the questions with the `error.*` event and gives them back for
the last error nothing answered (`last_unhandled_error_rests_on`). A scenario
driver reads that and calls the example BLOCKED by the decision
(`cause: decision`) instead of `not-judged` with the design as the cause: the
failure is the owner's question showing through, the same run fails the same way
on any machine, and answering the question is what unblocks it. A comparison and
a verification have no verdict word of that kind, so they say it in the clause
they already give for an error nothing answered (`lowering.stopped_run`): the
failure rested on an open decision, named, and the draft is not to be mended for
it. All three use one sentence (`lowering.route_decision_clause`).

Only the route's own failure carries the question. The same send can fail in its
event name, its delay, its namelist or its payload, and those are faults of the
draft that no answer to the route's question would mend: they are raised without
it and stay the design's, so the owner is not asked to name a caller when the
draft has to be mended. (An earlier version registered the questions when the
send began and attached them to every error the send raised; measured
2026-10-02, it blamed the open question for a missing event-name variable.)
An error another send raised, one the document answered, and a route that rests
on a plain or an assumed value are likewise not laid to a question, and stay what
every unanswered error was before: the design's. Only a question the machine
named is a decision; the driver does not guess one from the shape of the failure.

A delayed send is refused, or its target found gone, when its wait is over, long
after the generated send site returned. The questions therefore ride the
scheduler entry (`ScheduledEvent.rests_on`), handed over when the send is armed
(`send_to_target`, `schedule_host_send`) and raised with the refusal the drain
makes (`error.communication` for an invocation that ended, `error.execution` for
a host act nobody performed). A delayed send whose route rests on no question
raises its refusal without one, as an immediate one does.

---

### Statechart event-set exhaustiveness (NL→IR Mapping Roadmap Item 3 Phase B)

A compound `<state>`'s sibling children are expected to agree on
event coverage when they share a vocabulary: if children A, B, and C
all handle the `cmd.*` event family, but only A and B declare a
transition for `cmd.stop` while C does not (and the parent has no
fallthrough), the gap in C is almost always an authoring mistake.
AI-generated SCXML produces this pattern frequently — the model
emits a coherent handler set for some siblings and forgets the
others.

The validator uses a narrow heuristic to keep false positives at
zero across the W3C IRP, conformance, and downstream-consumer corpora:

- The compound parent must be a non-`<parallel>`, non-`<final>`
  `<state>` (parallel regions are orthogonal by design and do not
  participate in this check).
- The siblings under consideration are direct child `<state>` /
  `<parallel>` nodes that have at least one `<transition>`
  (`<final>` and history pseudostates excluded — they have no
  transition surface to compare). At least two such siblings must
  exist for the check to fire.
- The siblings must share **common ground**: there must exist at
  least one event matched by every transition-carrying sibling
  (W3C SCXML §5.10 prefix-match semantics apply). The "sequential
  protocol stages with disjoint event vocabularies" pattern that
  prevails in the W3C IRP suite (e.g., one stage handles
  `childToParent` only, the next stage handles `pass`/`fail`/
  `timeout` only) has no common ground and is silently accepted.
- For each event `E` in the union of literal event tokens (no
  wildcards), if at least one sibling handles `E` and at least one
  does not, and the parent itself has no transition matching `E`,
  the validator emits `scxml/non-exhaustive-event-handling`.

A sibling handles `E` when it takes `E` in every configuration it is
active in (§scxml-3.13): by a transition of its own, or, for a compound
sibling, because every child of it takes `E` (exactly one child is
active), or, for a `<parallel>` sibling, because one of its regions
does (every region is active). A compound sibling whose own transitions
miss `E` but whose every child takes it is a handler, and a
`sce:unhandled="E"` on it is refused as a contradiction.

The report is a design-time lint: asked by `--lint`, on one document
(`generate`, `check`) and on a document set (`orchestrate`, `check`
over `--document`s) alike. The library entry points ask it by default
(`ForgeCompileOptions::design_lints`). Whether an `sce:unhandled`
declaration is true is judged on every route, flag or not.

Author escape hatch: `sce:unhandled="E1 E2"` on **the child that
leaves the events unhandled** — not on the compound parent. The
declaration exempts exactly the (child, event) pairs it names.

The attribute sits on the child because that is the grain at which
the author's claim is true: "`berserk` does not handle
`combo_timeout`", not "this compound is exempt". A parent-level
opt-out (`sce:exhaustive="false"`) existed in an earlier revision
and was withdrawn — it silenced every gap under the parent,
including gaps introduced after it was written, so a sibling added
later inherited an exemption nobody had judged. A document still
carrying `sce:exhaustive` rejects via `validation/attribute-rule-violated`
rather than being ignored, because an unrecognised `sce:` attribute
is accepted and ignored and the exemption would otherwise be lost
silently.

Token rules: whitespace-separated literal event names, at least
one, each named at most once, no wildcards. Wildcards are rejected
so the declaration is checked against the literal gap set under one
matching rule rather than two.

The declaration is checked in both directions, so it cannot decay
into unverified prose:

- A state declaring an event it actually handles (directly, by
  token-prefix, or via a wildcard transition) rejects with
  `scxml/contradictory-unhandled-declaration`.
- A state declaring an event that is not a gap under its parent —
  no sibling handles it, the parent absorbs it, or the state has no
  compound parent — rejects with
  `scxml/stale-unhandled-declaration`.

Both directions are judged on **every** build, not only under
`--lint`. A declaration is a claim about the document, and a false
claim is false whether or not the operator asked for design advice —
the same reason the attribute's *shape* (wildcards, repeats, an empty
value) has always been refused unconditionally. The gap **report**
stays opt-in: "which of these compounds should an author be told
about" is the design-intent question `--lint` exists for, and
default-on would refuse the W3C IRP corpus. The two therefore sit on
opposite sides of the flag.

The common-ground precondition is **not** among those reasons, and
that is deliberate. It decides what is worth *reporting*; whether a
declaration is *true* is a fact about the document — a sibling
handles the event, this child does not — and holds whatever shape
the rest of the compound has. While the two shared one set, the one
shape a document is quiet in was also the one shape its author could
not write an intention down in: the declaration became sayable only
in the round where a later edit gave the siblings an event in common
and the report began demanding it. So the check could not be paid in
advance, and every author met it first as a rejection. Declaring a
gap under a protocol-stage compound is accepted now, and reports
nothing either way.

Repair guidance, in author preference order:

1. Add the missing `<transition event="E" ...>` to the non-handling
   sibling.
2. Add a parent-level `<transition event="E" ...>` so the event is
   absorbed by the compound state regardless of which child is
   active.
3. Declare `sce:unhandled="E"` on the non-handling child if the gap
   is genuinely intentional.

---

### Statechart guard analysis (NL→IR Mapping Roadmap Item 3 Phase C)

`<transition cond="...">` guards can be statically false (the
transition never fires) or be shadowed by an earlier unconditional
sibling (per W3C SCXML §5.10 transition selection, the first
matching transition in document order wins). Both patterns are
authoring mistakes that survive parse + reachability today.

The validator stops short of full SMT to keep the false-positive
surface at zero — it recognises only the structurally trivial
cases:

`scxml/always-false-guard` fires when the `cond` attribute matches
one of:

- The literal `false` (lowercase per W3C SCXML §B ECMAScript
  convention).
- The numeric literal `0`.
- A binary equality `N == M` where both sides parse as decimal
  numeric literals with differing values (`1==2`, `0==1`,
  `42==99`). Whitespace around `==` is tolerated.
- A binary inequality `N != M` where both sides parse as decimal
  numeric literals with equal values (`1!=1`, `0!=0`).

Language-prefixed `cond` values (`cpp:expr`, `kotlin:expr`,
`rust:expr`) remain opaque — the validator never inspects them.
Their semantics depend on the host language's expression
evaluator, which the parser cannot reason about statically without
risking false positives.

`scxml/shadowed-transition` fires when a state's `<transition>`
list contains an unconditional transition (empty `cond`, literal
`cond="true"`, or literal `cond="1"`) followed by a same-event
sibling. The shadowing transition matches every event the shadowed
one matches, so per W3C SCXML §5.10 it always wins and the later
one is dead. The validator requires literal equality of the
`event` attribute between the two transitions — token-prefix
superset cases (`event="foo"` shadowing `event="foo.bar"`) depend
on ancestor-priority rules the parser-stage walker cannot
disambiguate without running the full selection algorithm, so they
are deliberately not flagged.

Repair guidance:

1. Remove the dead transition.
2. Rewrite the guard to a satisfiable expression.
3. For shadowed transitions, reorder so the more specific transition
   precedes the unconditional one, or add a guard to the previously
   unconditional transition.

---

### Recording intercepted by an inner transition

`scxml/recording-intercepted` fires when a state's transition on an
event assigns a location (`<assign location="L">`, nested blocks
included), and a proper descendant — reached through `<state>`s only —
has a transition whose event descriptors overlap it and which does not
assign `L` itself. W3C SCXML §3.13 selection walks out from each atomic
state and takes the first enabled transition, so while that descendant
is active its transition is taken and the ancestor's recording never
runs.

The document is legal and the skip may be intended, which is why this
is a `--lint` finding. It was added on a measurement: a door lock
recorded the vehicle speed on its outer state while the unlocked state
locked itself on a fast speed update; the fast update left the recorded
speed at its previous, slow value, and the next unlock request passed
its low-speed guard at 20 km/h. The same machine with the recording in
a `<parallel>` region of its own behaved.

Not flagged: an outer `<parallel>`, or a `<parallel>` between the two
states — each region selects its own transition, and the cross-region
case turns on conflict resolution the walk does not model; an eventless
transition, which records on no event; and a descendant's transition
whose guard cannot be true where the recording's is. Two guards are
proved disjoint when the facts their `&&` operands state of one term
cannot hold of one value: `PciType(frame) === 3` beside
`PciType(frame) === 0`, `n < 8` beside `n >= 8`, `In('a')` beside
`!In('a')`. A term is a name, a member, an element or a call of terms,
read as one value in both guards; a fact is a strict `===` or `!==`
with a number, text or boolean literal, a relation with a number, or
the term read as a condition. A guard the analysis cannot read that way
(a disjunction, a loose `==`, native code) is taken as one that can
hold, so the lint still reports it.

Repair guidance:

1. Assign the location in the descendant's transition too.
2. Or move the recording into a `<parallel>` region beside the states
   that react to the event.
3. Or, when skipping the record in that state is intended, leave it —
   the lint is design advice.

---

### A message the machine sends itself and discards

`scxml/self-send-discarded` fires on a `<send>` with a literal `event`
that goes to the session itself and whose event no transition in the
document takes. W3C SCXML §6.2.4 sends a `<send>` with neither `target`
nor `targetexpr` to the session's own external queue, and `#_internal`
to its internal queue — both through the SCXML Event I/O Processor,
written or defaulted. An event no transition matches is taken off the
queue and nothing happens.

The document is legal, which is why this is a `--lint` finding. It was
added on a measurement: drafted statecharts wrote an output whose
receiver the specification did not name as `<send event="…"/>`, and the
machine announced each output to itself and threw it away, as all five
drafts of one specification did. `check --lint` accepted every one of
them.

Not flagged: a send with a `target`, `targetexpr`, `type` or `typeexpr`,
which leaves the session through the processor it names; an `eventexpr`,
whose event is known only at runtime; an event any transition takes, by
a prefix or `*` included; and an event sent to the external queue of a
session with an `<invoke autoforward="true">`, which W3C SCXML §6.4.1
forwards to the child.

A document that declares `sce:interface="closed"` (§2.16) refuses the same
send on the same reading, as `scxml/undeclared-interface-event`.

Repair guidance:

1. When the event is an output, name its receiver: the `type` of an
   Event I/O Processor the host serves (declared to the build with
   `--host-processor`), or `target="#_parent"` when the specification
   names the statechart that invokes this one — then check the two
   together, since started on its own the machine has no parent.
2. When the machine is meant to act on it, add the transition that takes
   it.

---

### A wait whose delay is not a time

`scxml/send-delay-invalid` fires on a `<send>` that writes a literal
`delay` and no `delayexpr`, when the text is not a CSS2 time. W3C SCXML
§6.2.4 makes `delay` a time, and this subset reads one grammar: surrounding
ASCII whitespace aside, a non-negative number (digits with an optional
fraction of at least one digit, or a leading `.` and digits; no sign, no
exponent) followed directly by `ms` or `s`, either case
(ARCHITECTURE.md, "Durations"). A bare number is not a time. Every backend
raises the argument error at the `<send>` instead of scheduling anything,
as the Interpreter does, so the wait the author meant to arm never starts.

The document is legal, which is why this is a `--lint` finding: the
argument error is a run-time event the conformance suite requires, and a
document that handles it is entitled to. It was added on a measurement: a
drafted statechart armed a ten-second wait as `delay="10000"`, its own
catch-all transition took the error event and answered like any other, and
the position it guarded was written at 0 ms where ten seconds were
expected. `check --lint` accepted it, and `verify` could say only where the
write was, not why.

Not flagged: a `delayexpr`, whose time is computed at run time; a `<send>`
with no `delay`; and a text the grammar reads, however it is spelled
(`500ms`, `1.5s`, `.5s`, ` 10S `).

Repair guidance: write the unit the specification gives. No repair is
named, because `10000` is ten seconds or ten thousand milliseconds and
choosing between them is the specification's to decide, not this lint's.

---

### Physical-quantity annotation (NL→IR Mapping Roadmap Item 4)

`<sce:field>` and `<data>` elements may carry an
`sce:quantity="<unit>"` attribute, optionally paired with
`sce:scale="<rational>"` and `sce:offset="<rational>"`. The triple
declares a linear `physical = raw * scale + offset` conversion in
the named opaque unit (SI base units `s` / `m` / `kg` / `A` / `K` /
`mol` / `cd` are recommended but not enforced — the unit string is
treated as an opaque equality key across operands).

The conversion is **codegen-effective** (not documentation-only):

* Codec fields carrying a quantity annotation emit a raw↔physical
  accessor pair (`<id>_phys()` / `set_<id>_phys()` per backend; or
  the language-idiomatic case-converted equivalent — `<id>Phys()`
  for Kotlin, `<Id>Phys()` for Go). The raw struct member retains
  its wire-level integer/float type; the accessor performs the
  conversion in IEEE-754 double precision.
* Transform `<data direction="in">` parameters and outputs may also
  declare a quantity. The generated `compute_*` function signature
  is unchanged (the function consumes raw, returns the body
  expression's typed result); a doc-comment block on the function
  surfaces the unit annotation for downstream readers.

`sce:scale` accepts decimal integers (`42`, `-17`), decimal
fractions (`0.5`, `-40.25`), and explicit `<num>/<denom>` ratios
(`1/100`). Scientific notation, hexadecimal, leading `+`, and zero
denominator are rejected at parse time with
`validation/attribute-rule-violated`. `sce:scale="0"` is also rejected —
a zero scale means the raw value never influences the physical
reading, which makes the annotation observably equivalent to
deleting both the scale and the unit.

`sce:scale` or `sce:offset` without `sce:quantity` is rejected
(the conversion factor needs a unit to anchor against). An empty
`sce:quantity=""` is rejected as a missing unit name.

The type system threads the quantity through expression inference:
binary arithmetic between two `Quantity`-typed operands carrying
**different** unit tags surfaces as
`validation/cross-kind-type-mismatch` via the typed
`ValidationError::QuantityUnitMismatch` payload (no new
`DiagnosticCode` slot — the validator reuses the cross-kind code
under the "type incompatibility" concept umbrella). Quantity
combined with concrete bare numeric strips the unit
(explicit-typed authorship opts out of unit checking at that
site); quantity combined with an untyped literal keeps the
annotation sticky.

ARXML COMPU-METHOD blocks map onto this layer directly: the
INTERNAL value is the raw, the PHYS value is the physical, and the
COMPU-NUMERATOR / COMPU-DENOMINATOR pair becomes
`sce:scale="<num>/<denom>"`. The widely-deployed automotive
temperature encoding `physical = raw * 0.5 - 40` Celsius for an
`int8` raw byte authors as:

```xml
<data id="raw_temp" sce:type="int8" sce:direction="in"
      sce:quantity="celsius" sce:scale="0.5" sce:offset="-40"/>
```

---

### EventSchema kind (NL→IR Mapping Roadmap Item C1 Path A)

A typed contract for the `_event.data` payload of a named SCXML
event — each schema names exactly one event and declares the typed
fields authors may read via `_event.data.<field>` in transition
`cond` attributes and write via `<send>/<param>` payloads.

**Surface forms** (DL-8' — both produce identical IR shapes):

- Top-level form (primary):
  `<scxml sce:kind="event-schema" sce:event-name="job.completed">…</scxml>`
- Inline form (sugar, deferred to F-ζ — out of scope for Path A
  α): `<sce:event-schema event-name="job.completed">…</sce:event-schema>`
  as a child of `<scxml>`. The top-level form is the only Path A
  α surface; inline lowering ships when an inline consumer
  surfaces.

**Field declaration** uses `<data id="..." sce:type="..."
sce:direction="in"/>` inside a `<datamodel>` wrapper. `sce:type`
may be any of the primitive `SceType` values (`uint8` / `uint16`
/ `uint32` / `uint64` / `int8` / `int16` / `int32` / `int64` /
`float32` / `float64` / `bool` / `string` / `bytes`) or
`enum:<enum-alias>` for an enum drawn from an imported
`sce:kind="enum"` document (Path A's 17th kind).

**Direction invariant** (DL-5'): `sce:direction` must be `in` —
the payload is the receiver's read-only view. `out` / `internal`
directions raise `validation/invalid-attribute` at parse time.

**The unit names its event and its revision.** The unit a schema generates
declares the event it types and the revision it is (`sce:revision`, 1 when the
document declares none) as typed constants, so a host that stamps what it sends
reads them rather than copying them from the document: Rust `EVENT_NAME: &str`
and `REVISION: u32` in the schema's module, Kotlin `const val EVENT_NAME: String`
and `REVISION: UInt` in its package, C++ `inline constexpr const char *EVENT_NAME`
and `std::uint32_t REVISION` in its namespace, Go `EventName string` and
`Revision uint32` in its package, Python `EVENT_NAME: Final[str]` and
`REVISION: Final[int]` in its module, and C `<SCHEMA>_EVENT_NAME` and
`<SCHEMA>_REVISION` (`UINT32_C`), named by the schema since C has no namespace.
Each field with a length adds its outermost bound, seen through `optional<…>`, as
the build resolved it (`[name=N]`, so `--limit` moves it with the buffer,
docs/adr/0050): a `string` or `bytes` its most bytes, `TEXT_MAX_SIZE` (Go
`TextMaxSize`, Swift `textMaxSize`, C `<SCHEMA>_TEXT_MAX_SIZE`), a `list` its most
elements, `ITEMS_MAX_COUNT` (Go `ItemsMaxCount`, Swift `itemsMaxCount`), a `uint32`
of the language, its comment naming the limit when one names it. Every unit adds
`DATA_MAX_LEN` (Go `DataMaxLen`, Swift `dataMaxLen`, C `<SCHEMA>_DATA_MAX_LEN`), a
`uint64`: the most bytes the event's `_event.data` JSON text takes, every list full,
every text at its bound at its longest escape and every number at its longest
spelling, `J` of the payload as a record of its fields (docs/adr/0086, section 2).
`sce-build/tests/a_schema_unit_names_its_event_revision_and_bounds.rs` holds each
spelling.

**Fieldless schema.** An event the specification says carries no data, or
does not say, is declared as one rather than left out: a closed interface
(§2.16) admits only events an imported schema declares. A schema may have no
`<data>` field only if its `<datamodel>` says why:

- `<datamodel sce:payload="none"/>` — the specification says the event carries
  no data. Nothing is left open.
- `<datamodel sce:unresolved="…" sce:unresolved-reason="…"/>` — the
  specification does not say. It is the marker every other open question
  uses: accepted, published in the manifest's `unresolved` and `open`, and
  refused by `--strict-unresolved`.
- `<datamodel sce:assumed="…" sce:assumed-reason="…"/>` — the specification
  does not say and the author chose no payload without it. The same marker
  everywhere else it appears: accepted, published in `unresolved` and `open`
  as an assumed value the owner confirms or corrects, and NOT refused by
  `--strict-unresolved`, which refuses only the question.

A `<datamodel>` with none of these and no field is refused as
`validation/empty-collection` — it reads the same as a field the author forgot
— and its message names the ways out. `sce:payload` with any value but `none`
is `validation/invalid-attribute`; `none` beside a field, or beside
`sce:unresolved` or `sce:assumed`, contradicts itself and is
`validation/incompatible-attributes`.
(`sce:payload` on a procedure `<send>` is another attribute of the same name;
schemas/sce-forge-ext.xsd says which is which.) The page writes the statement
under the head — `payload none`, or the open marker with its reason — so it
never reads as an event that carries nothing when the specification left that
open.

A fieldless schema is a build-time contract and nothing else, so no W3C
behaviour moves. No backend emits a payload struct for it (an empty `data
class` is not Kotlin, an empty `struct` is not ISO C). The machine generated
for an event it names is the machine generated with no schema at all — the
same output on all six backends but for the `source-hash` header and the source
positions — so an event delivered with data is delivered as W3C SCXML 5.10.1
has it, and none of the typed-payload machinery below exists for it. What the
build does refuse is a use that needs a field: `_event.data.<field>` in a guard
(`validation/cross-kind-field-not-found`, with no candidates to offer), a
`<param>` sent with the event (`validation/event-payload-field-unknown`), and a
record made of it — a `record:<alias>` variable or parameter, or a test
template's type or formal parameter that holds one at any depth
(`validation/attribute-rule-violated`), or a host-run `<invoke>` request or
result (`validation/typed-invoke-schema`).

**Schemaless fallback** (DL-9'): events without an imported
EventSchema retain the dynamic `_event.data` baseline — no
diagnostic, identical W3C IRP behavior. W3C built-in event
namespaces are explicitly excluded:

- `validation/event-schema-on-builtin-event` — an EventSchema
  document declares `sce:event-name` against a W3C SCXML reserved
  event prefix (`error.*`, `done.invoke.*`, `done.state.*`). The
  platform raises these events with implementation-defined
  payload shape; an authored schema cannot meaningfully constrain
  them. Repair: rename the schema's `sce:event-name` to a
  non-reserved value or delete the schema document.

**Receive-side typecheck** (DL-5'): `_event.data.<field>`
expressions in transition `cond` attributes resolve against the
imported EventSchema for the transition's event. Field-not-found
surfaces through `validation/cross-kind-field-not-found` (existing
code reused per Item 4 precedent; carries the schema's declared
field surface as `Fix::ReplaceOneOf` candidates). Comparison
type-mismatch (e.g. `_event.data.elapsed_ms === 'forty-two'`
against a `uint32` field) surfaces through
`validation/cross-kind-type-mismatch` (also reused per Item 4
precedent).

A `bytes`-typed field compares against a printable-ASCII string
literal by value (`_event.data.raw === 'ack'`). Such a guard lowers
natively on all six backends — each to its own byte-equality
primitive over the same decoded constant (Rust `== b"ack"`, C++
`== std::vector<uint8_t>{…}`, Go `string(..)== "ack"`, Kotlin
`.contentEquals("ack".toByteArray())`, Python `== b"ack"`, C11
`_len == N && memcmp(.., "ack", N) == 0`) — so no script engine is
required. The C11 payload field is a no-alloc bounded buffer
(`uint8_t[CAP]; size_t _len`) whose `CAP` comes from `sce:max-size`
(default 256). Two `bytes`-specific rejections layer on top of the
shared receive-side checks (RFC `rfc-eventschema-bytes-guard.md` §3):

- `validation/bytes-comparison-not-equality` — an ordering operator
  (`<`, `>`, `<=`, `>=`) applied to a `bytes` field. Lexicographic
  ordering of an opaque payload byte-blob is not a meaningful author
  intent; only equality (`===` / `!==`) lowers to a well-defined,
  byte-identical comparison on every backend. A distinct
  operator-domain rule, so a dedicated wire code.
- `validation/cross-kind-type-mismatch` (reused per Item 4
  precedent) — the string literal carries a backslash escape or a
  non-ASCII byte. Such a literal has no unambiguous cross-backend
  byte constant, so it is rejected as a type-category mismatch; the
  printable-ASCII boundary is a validated, forward-compatible
  literal-syntax scope (the byte carrier widens later without
  touching the wire form).

**Send-side payload typecheck** (DL-4'): a `<send event="X">` or
`<raise event="X">` (in transition `actions`, `<onentry>`, or
`<onexit>` content, including nested `<if>` / `<foreach>` bodies)
whose event name `X` resolves to an imported EventSchema has its
`<param name="F" expr="..."/>` children validated against the
schema's declared field surface. Two rejections:

- `validation/event-payload-field-unknown` — `<param name="F">`
  carries a name `F` that is not declared on the schema. The
  schema's full field surface ships as a closed
  `Fix::ReplaceOneOf` candidate set, mirroring the receive-side
  `validation/cross-kind-field-not-found` shape so `did_you_mean`-
  style typo repair surfaces identically on both sides.
- `validation/cross-kind-type-mismatch` (reused per Item 4
  precedent) — `<param expr="...">` is a primitive literal whose
  syntactic type does not unify with the schema field's declared
  `sce_type`. Non-literal expressions (variable references,
  nested computations, function calls) defer to the existing
  typed-expression pipeline at codegen time.

**Mesh cross-machine validation** (DL-7'): when `<send target="#X">`
appears on a statechart deployed to machine A and addresses
machine B (the `#X` resolves to B's machine id via the
deploy.yaml topology), the sender and receiver EventSchemas for
the send's event name must be revisions of one schema (docs/adr/0044):
every field both declare is declared alike (type, bound, quantity,
`sce:since`, `sce:default`), and every field only one declares was
added after the other's `sce:revision`; and for each enum field both
declare, the enum documents each side's schema imports for it are
revisions of one enum ("An enum that grows" below; an enum is its
document, not the alias it is read by). Two builds of one
deployment that hold two revisions of one schema, as during an upgrade,
therefore build, and exchange the event as "An event schema that grows"
says. One rejection, which carries no `actual` or `expected` (it is
located in the deploy file, which holds neither a schema's presence nor
a field; SCE_ERROR_CONTRACT.md §2.1):

- `mesh/event-schema-mismatch` — either (a) both sides declare an
  EventSchema and the two are not revisions of one schema (a field
  re-typed, removed or renamed, two schemas of one revision that
  declare different fields, two that disagree about which revision
  added a field or what its default is, or an enum field whose two
  enums part: a variant removed, renamed or re-valued, or another
  carrier or openness), (b) sender declares a schema
  while receiver does not, or (c) receiver declares a schema while
  sender does not. The `Display` form names the specific divergence
  reason — for (a) the field and both revisions — so consumers do not
  have to substring-grep the prose. Repair is two-axis (realign the
  two schemas, or declare a schema on the side that is missing it) —
  author-domain choice, no closed candidate set.

**Per-backend payload codegen** (DL-6' continuation) ships the
per-backend payload struct surface (`struct <Schema>Payload` on
C++, `pub struct <Schema>Payload` on Rust, `data class
<Schema>Payload` on Kotlin, typed struct on Go, `@dataclass` on
Python, `typedef struct { … } <Schema>Payload_t` on C11) so the
cross-backend parity gate (§6.2.6) closes in lockstep.
Enum-typed fields reference the imported Enum kind's qualified
type per backend (`SCE::Generated::<E>::<E>` on C++, `<e>::<E>`
on Rust, wildcard-import bare `<E>` on Kotlin, `<e>.<E>` on Go,
`<e>.<E>` on Python, `<E>_t` on C11) — no variant re-emission;
the Enum document remains the single source of truth.

**Which carrier the payload arrives on** — a typed payload has TWO
sources, and a natively lowered guard reads the same value from either:

- The generated per-event inject seam (`raise_<event>` on Rust and
  Python, `<Machine>Raise<Event>` on Go, `raise<Event>` on C++ and Kotlin,
  `<machine>_raise_<event>_typed` on C11) supplies the typed payload and
  the `_event.data` wire, so a document that also reads
  `_event.data.<field>` through the script engine — an `<assign>`, a
  `<log>`, an un-lowered `cond` — sees the values the guard saw.
  C11 returns `false` without enqueueing when a value or its complete JSON
  exceeds the bounded buffer, or a float is non-finite. A null payload
  uses zero values. String fields are owned through the JSON and lifted
  on dequeue, so queued events never borrow caller string storage.
- Every OTHER producer fills only the wire: `<send>` with `<param>`,
  namelist or `<content>`, an invoke forwarding an event in either
  direction, autoforward, BasicHTTP, the mesh. The typed view is then
  LIFTED out of that wire when the event is dequeued, read as
  §scxml-B-2-8-1's second rung — the same read the script engine takes
  for the same string.

⚠ Before 2026-09-22 only the first of the two existed, so the same
guard answered differently depending on which producer sent its event,
and a typed payload could not cross an invoke boundary at all.

**A payload that cannot be read as its schema** raises
`error.execution` and leaves the guard unfired. That is W3C SCXML
3.13's answer for a guard that cannot be evaluated, and — measured on
`statechart_lifted.scxml` through the script engine — what the Lua path
already answered for the same cases: an event with no data, data that
is not an object of named fields, a field the data does not name, and a
value of another type or outside the declared width. A native lowering
that answered differently would make the optimisation observable, which
is the one thing it may not be. A document that declares no
`error.execution` transition has nothing to answer with
(§scxml-3.12.2); the guard still does not fire, and a well-typed payload
the guard merely rejects is not an error at all.

⚠ `bytes` on the wire: JSON has no byte string, so a `bytes` field
rides as its byte-exact Latin-1 text and is read back the same way.
Printable ASCII — what a `bytes` guard compares — is identical under
either reading.

⚠ Rust `no_std`: `EventMetadata` carries no `data` there, and no script
engine exists whose reading this one would have to match, so the typed
payload is the whole channel and neither the wire fill nor the lift is
emitted.

#### An event schema that grows — `sce:revision`, `sce:since`, `sce:default`

The lift refuses a delivery that lacks a field of its schema (above). That is
right for a field every sender writes, and wrong for one added after some sender
was built: a host that keeps the events it sent as a durable, append-only log and
replays that log into the machine after the application is upgraded, or two
devices on different versions exchanging events, would see every older delivery
refused the day a field is added. So a schema says which revision it is, a field
a later revision added says which revision added it and what a delivery that
lacks it takes, and the lift reads that default in its place.

```xml
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="schema_revised"
       sce:event-name="reading.revised" sce:revision="3">
  <sce:import src="enum_view_mode.scxml" kind="enum" as="ViewMode"/>
  <datamodel>
    <data id="level" sce:type="uint8" sce:direction="in"/>
    <data id="layout" sce:type="enum:ViewMode" sce:direction="in"
          sce:since="2" sce:default="week"/>
    <data id="urgent" sce:type="bool" sce:direction="in"
          sce:since="3" sce:default="true"/>
  </datamodel>
</scxml>
```

**What the schema declares, and what is refused where it is read.**

- `sce:revision` on the root is a positive integer: the revision of the schema
  the document is. A document that declares none is its first revision. Any
  other value is `validation/attribute-rule-violated`.
- A field a later revision added declares `sce:since`, the revision that added
  it, an integer from 2 up to the root's revision, and `sce:default`, the value
  a delivery that lacks the field takes. A field of the first revision declares
  neither: every delivery carries it, and one that lacks it is refused exactly as
  before.
- `sce:since` outside `2..=revision` (including any `sce:since` on a schema that
  declares no revision past the first) is `validation/attribute-rule-violated`;
  `sce:since` without `sce:default` is `validation/missing-attribute`, but for an
  `optional<T>` field (below); `sce:default` without `sce:since` is
  `validation/attribute-rule-violated`, because a default is only ever read for a
  field a delivery may lack.
- An `optional<T>` field a later revision added may leave `sce:default` out
  (docs/adr/0055, section 4): a delivery written before the field existed said
  nothing about it, which is what absent means, so it reads the field absent.
  Written, the default is a value of `T`, never a spelling of absence:
  `sce:default="null"` of an `optional<int64>` is no integer and is refused as an
  unfit default is, and of an `optional<string>` it is the four-letter text.
- A later revision may widen a field from `T` to `optional<T>`, the one change of
  type a revision may make (docs/adr/0055, section 6), and says which revision
  did with `sce:optional-since`: an integer past the revision that added the
  field (its `sce:since`, or 1 for a field of the first revision) and at most
  the root's revision. At a revision before it the field is of `T`, from it on
  of `optional<T>`. A field optional from the revision that added it declares
  none.

  ```xml
  <data id="due" sce:type="optional&lt;int64&gt;" sce:direction="in"
        sce:optional-since="2"/>
  ```

  Out of that range it is `validation/attribute-rule-violated`. On a field of
  `T`, and on any other kind's `<data>`, nothing reads it, and it is refused as
  `validation/sce-attribute-unread`.
- A default is a value of its field, held to the rules a delivered value is held
  to: an integer within its width (decimal, `0x` or `0b`, as every typed numeric
  attribute reads one), a real that is finite and within its width, `true` or
  `false` for a `bool` (`validation/invalid-attribute`, naming the two), a text
  of at most the field's `sce:max-size` UTF-8 bytes when it declares one, a byte
  string of printable ASCII with no backslash within its bound, and for an enum
  one of the names its variants declare (`validation/invalid-attribute`, naming
  them). Every other unfit default is `validation/attribute-rule-violated`. An
  enum default is judged where the enum document is read: when the schema is
  compiled, and in every statechart that imports the schema.
- `sce:revision`, `sce:since` and `sce:default` mean this on an event schema only.
  On any other kind's `<data>` or root nothing reads them, and they are refused
  as `validation/sce-attribute-unread`. (`sce:default` on a lookup's mapping
  `<data>` is that kind's miss policy, as before.)
- A schema that grew is imported only by a `datamodel="sce-static"` statechart;
  under any other data model its `<sce:import>` is refused (below).

**The lift.** A field the delivery lacks and a later revision added takes its
default; a field the delivery carries is read as it came and held to its type
whether or not it declares a default (a text where a `bool` is declared is
refused); a delivery that lacks a field of the first revision is refused, as
`error.execution`, writing nothing. A delivery with no data at all lacks every
field, so it is read as one that names none: refused when the schema has a field
of the first revision, and read entirely from the defaults when every field came
later. A delivery that is not an object of named fields (a bare value) is refused
as before.

A field widened from `T` to `optional<T>` is read as the optional field it is: a
delivery written before the widening carries a value of `T`, which reads present,
and one written after it may carry `null`, which reads absent. A field of the
first revision is still carried by every delivery, widened or not, so a delivery
that lacks its key is refused: `null` is the one spelling of absence, and a
missing key says the sender's revision has no such field. An `optional<T>` field a
later revision added with no default reads absent where the delivery lacks it: the
schema's defaults hold `null` for it, which every engine reads with the reader it
reads a delivered `null` with. A receiver built before the widening reads the
field as `T`, and a newer sender's `null` is no value of it: the delivery is
refused there (`error.execution`, nothing written), as an older receiver refuses a
variant added after it. So a deployment that widens a field upgrades the machines
that receive the event before the ones that send absence; the build names the
machines that exchange it, and nothing at run time orders the upgrade.
`scenarios/static_optional_widened.json` holds all seven engines to reading an
entry of the earlier revision present, one of the later carrying `null` absent, a
reminder the later revision added with no default absent, and an entry without a
first-revision field refused.

A field the schema does not name is not read, on every engine: a newer sender's
delivery reads on an older machine, taking what the older schema names. This was
already so before revisions existed (each lift reads the fields it names and walks
past the rest, a nested object or array included), and `static_schema_revision`
now states it.

The default is spelled once, by the generator, as the JSON a delivery would carry
for the field (`forge::schema_revision::wire_of`: an integer in decimal, a 64-bit
one as the text of its digits, a real with a point or an exponent, a text, a byte
string or an enum's declared name quoted), and every engine reads it with the
reader it reads a delivered value with. The generated lifts on Rust, Kotlin, Go,
Python, C++ and C11 are handed the schema's defaults as one JSON object and read a
field the delivery lacks out of it (`PayloadFields::decode_with_defaults`,
`EventPayload.decode(data, defaults)`, `sce.LiftPayloadWithDefaults`,
`event_payload.lift(data, fields, defaults)`,
`EventPayloadFields::decode(data, defaults, out)`,
`sce_payload_decode_with_defaults`); a schema no later revision added a field to
generates the lift it always did. The Interpreter's `field` (§2.15) is handed the
default of the one field it reads as a fourth argument and reads it where the
data names no such field. `scenarios/static_schema_revision.json` holds all seven
to one answer.

**Where else a schema's fields are read, and whether the default applies.**

- A saved external queue (`SavedEvent`) holds an event's data as the wire carried
  it, and the typed view is lifted again when the event is delivered. A queue
  saved by a build of an earlier revision therefore restores, and its events take
  the defaults when they are dequeued.
- A Mesh delivery, a `<send>` with `<param>`s, an invoke forwarding an event and
  every other producer fill the data wire, which the same lift reads. The
  defaults apply to each.
- A host-run invocation's result whose schema grew is lifted the same way.
- A record a CBOR codec holds is decoded the same way (SCE_FORGE.md section
  4.6.1, "A record whose schema grew"; docs/adr/0101, section 3.6): a map a
  build of an earlier revision wrote lacks the keys of the fields a later
  revision added, and each reads its default, or the empty list for a list. An
  optional field whose key is missing reads absent there even where it
  declares a default, because the codec spells absence by leaving the key out,
  where the lift's wire spells it `null`. A map that lacks a field of the
  first revision is refused (`CborRequiredKeyMissing`).
- A `record:<alias>` variable is not a delivery. A record is built whole by its
  `<sce:set>`s or from a payload already lifted, so no running machine reads a
  default for it. A SAVED record does (§2.15, "A record schema that grew"): the
  shape names a record schema's first-revision fields, a state names the revision
  each later one was saved at, and a restore gives each record saved at an
  earlier revision the default of every field added since (docs/adr/0044). An
  algorithm's record parameter is handed a record and never reads a delivery or a
  saved state.
- `mesh/event-schema-mismatch` holds the sender's and receiver's schemas of one
  deployment to being revisions of one schema, not one schema ("Mesh
  cross-machine validation" above; docs/adr/0044): the devices of a
  deployment being upgraded run different builds. A field's `since` and default
  are part of what two schemas must declare alike, since a receiver reads that
  default for every older delivery, and so is its `sce:optional-since`. The one
  difference of type two revisions may hold is a widening: one schema declares
  `T` and the other `optional<T>` widened at a revision past the revision of the
  one that declares `T` (docs/adr/0055, section 6). A narrowing, a widening to
  the optional of another type, a schema whose own revision includes the
  widening while it declares `T`, and two builds that disagree about which
  revision widened the field are refused, the reason naming the field, the type
  each side declares it with (`int64`, `optional<int64> widened at revision 2`)
  and the two revisions.
- A schema that grew is read by a `datamodel="sce-static"` machine only. Under
  any other data model the script engine binds `_event.data` to the delivery as
  it came, so an `<assign expr="_event.data.urgent">` would read nothing for a
  field the delivery lacks while a natively lowered guard on the same event read
  its default: one document would read one event two ways, depending on the
  engine that runs it. So a statechart whose data model is not `sce-static` and
  that imports an event schema declaring `sce:revision` past 1, or any field with
  `sce:since` or `sce:default`, is refused at that `<sce:import>`, as
  `validation/attribute-rule-violated` on its `src`. A schema of one revision is
  imported under every data model, as before.

**What a revision does not make safe.** Changing a field's type, or renaming
one, is not made safe by any of this: a delivery of the earlier revision carries
a value of the old type, or under the old name, and is refused, or reads the new
name's default where the old name's value was meant. Such a change is a new field
(a new name with its own `sce:since` and default), not a revision of the old
one. The one exception is a widening from `T` to `optional<T>` declared with
`sce:optional-since` (above): every value of `T` is a value of `optional<T>` and
is written the same on the wire and in a saved state, so everything written before
the widening reads after it, as present. A record saved at a revision before the
one that widened a field holds it as a value, so a `null` there is no absence and
no build wrote it: the restore refuses it, naming the field and both revisions
(`'last.due' is null, which revision 1 of 'due.widened' holds as a value:
revision 2 widened it`), and a record saved at or after the widening reads `null`
as absent. What it does not make safe is the other
direction in time: a receiver built before the widening refuses a `null` a newer
sender writes, so its receivers are upgraded first. A narrowing, from
`optional<T>` to `T`, is refused like any other change of type. The language does
not reinterpret what a logged entry holds: a number an application once wrote to
mean "none" replays as the day it is, and turning it into absence is the
application's own migration of its log. Removing a field is not a revision either: a lift would walk past it in an
older delivery, but "revision N" would no longer name one set of fields, which
the Mesh check and a saved state both rely on (docs/adr/0044), so two machines of
one deployment whose schemas part this way are refused at the build, and a state
saved with the field is refused at the restore (its revision's digest is not the
machine's). A field that is no longer wanted stays, and its default is what an
older delivery reads.

**Cross-doc Enum literal width narrowing** (DL-5'): integer
literals compared against (receive-side) or assigned to
(send-side) an enum-typed field are narrowed against the
imported enum's declared `underlying_type`. Decimal, hex (`0x`),
binary (`0b`), and octal (`0o`) literal forms all parse, with an
optional leading `-` — the carrier may be signed
(`int8`/`int16`/`int32`/`int64` alongside the unsigned four), so a
negative sentinel is an ordinary comparison. Values outside the
carrier's range in either direction raise
`validation/cross-kind-type-mismatch` (reused per Item 4
precedent — no new wire code). The narrowing fires only when the
statechart's own `<sce:import kind="enum" as="<alias>">` resolves
the enum alias; otherwise the narrowing silent-skips
(conservative-accept default — category check still requires the
literal to be an integer).

**Strict variant membership** (F-κ): after the width narrowing
layer accepts an integer literal against an enum-typed field, the
membership layer verifies the literal's value is one of the
imported enum's declared `<sce:variant value="…"/>` set. A
comparison like `_event.data.status === 7` against an enum
declaring `{ok=0, error=1, timeout=2}` fits the underlying carrier
but is not a declared variant, and raises
`validation/enum-value-not-declared`: `actual` is the literal as
written, and `fix` is `replace_one_of` with the declared values, in
declaration order, as candidates — the closed set the contract puts
in `fix` (SCE_ERROR_CONTRACT §3.2). The message names each variant
with its value. Until 2026-11-16 this borrowed
`validation/cross-kind-type-mismatch` and carried the set as prose
in the message, where a consumer could not read it as a list.
Receive-side and send-side branches share a single membership
helper so the diagnostic shape is identical on both sites; the
width-overflow diagnostic always wins when both conditions hold
(a literal that overflows the underlying carrier is the more
fundamental violation and surfaces first).

**Opt-out for open-set vocabularies**: enum documents that declare
only a partial set of values with the expectation that wire-side
values outside the declared set are legal (open-set status
vocabularies — e.g. UDS NRC, OEM-extensible response codes) opt
out of the membership check via `sce:strict-variants="false"` on
the enum's `<scxml>` root:

```xml
<scxml sce:kind="enum" name="UdsNrc"
       sce:underlying-type="uint8"
       sce:strict-variants="false">
  <datamodel>
    <data id="variants">
      <sce:variant name="generalReject" value="16"/>
      <!-- OEM extensions accepted at runtime; declared set is partial -->
    </data>
  </datamodel>
</scxml>
```

The opt-out is owned by the declaring vocabulary (not the
consuming statechart) so the decision lives with the schema-of-
record. Width narrowing still runs regardless of this opt-out —
overflow of the declared underlying carrier remains a wire-level
violation. Default is `true` (strict): an enum that does not set
the attribute is checked as closed-set, matching the typed-
vocabulary intent of `sce:kind="enum"`.

The attribute also decides what the generated code does with a
value no variant declares, because a codec field typed by an enum
travels on the wire as that enum's carrier. A closed set refuses
such a value at decode: every runtime reports `UndeclaredEnumValue`
by its own name (docs/adr/0099, amendment of 2026-11-16). An open set's
generated type carries the value instead, so it survives a decode
and a re-encode unchanged. A holder of either kind that must be
constructed before a decode fills it starts at the first variant
the document declares, never at the carrier's zero — a closed set
does not hold a value it never declared.

**Declared names at run time.** Every backend's generated enum answers
which `<sce:variant name>` a value carries, spelled exactly as the
document spells it (`deadlineExceeded`, not the backend's identifier
`DeadlineExceeded` / `DEADLINE_EXCEEDED`), so a consumer that writes an
enum into a log line or a JSON field reads the name from the vocabulary
of record instead of keeping a second list that can drift from it:
Rust `declared_name()`, Kotlin `declaredName()`, Python
`declared_name()`, Go `DeclaredName()`, C++ `declared_name(v)` and C11
`<snake_name>_declared_name(v)`. A value no variant names has no
declared name, and each backend says so in its own absent form — Rust
`None`, Kotlin and Python `null`/`None`, Go the absent `optional.Of[string]`, C++
`nullptr`, C11 `NULL`. On Rust, Kotlin and Python that absence exists
only for an open set (`sce:strict-variants="false"`), since only an
open set's generated type can hold such a value; a closed set's
accessor returns the name unconditionally. C++, C11 and Go types hold
every carrier value whatever the set, so their accessor is always the
fallible form. The conformance harness pins the accessor against the
document's names on all six backends.

#### An enum that grows — `sce:revision`, `sce:since` (docs/adr/0044)

An enum grows as an event schema does. `sce:revision` on its root says which
revision it is (a positive integer, the first when absent), and a
`<sce:variant>` a later revision added declares `sce:since`, from 2 up to the
root's revision; a variant of the first revision declares none. Anything else is
`validation/attribute-rule-violated` on the attribute. There is no default: a
variant is a value, and nothing lacks it.

```xml
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="signal_level"
       sce:underlying-type="uint8" sce:revision="2">
  <datamodel>
    <data id="variants">
      <sce:variant name="low" value="0"/>
      <sce:variant name="high" value="1"/>
      <sce:variant name="critical" value="2" sce:since="2"/>
    </data>
  </datamodel>
</scxml>
```

Two enums are revisions of one enum when they declare one carrier and one
openness (`sce:underlying-type`, `sce:strict-variants`), every variant both
declare has one value and one `sce:since`, and every variant only one declares
was added after the other's revision. Removing, renaming or re-valuing a variant
is not a revision. The rule is the one an event schema's fields are held to,
and it applies where that one does:

- `mesh/event-schema-mismatch` holds the enum document each side's schema
  imports for an enum field to it, and names the field and the variant two
  enums part on ("Mesh cross-machine validation" above). An enum is its
  document, as every reader of an enum identifies it, never the alias one
  document imports it under.
- A saved state names the first-revision variants in its shape and an enum past
  its first revision in `revisions` (§2.15, "A record schema that grew"), so a
  state saved before a variant was added restores, and one that holds a variant
  later than the revision it was saved at is refused.
- At run time a receiver that does not declare a variant refuses a delivery that
  carries it, as `error.execution`, as it refuses any value its field cannot
  hold. Its generated type has no member for the value, and reading it as another
  variant or as a default would act on something the sender did not send. A
  deployment that adds a variant upgrades the machines that receive it before
  the ones that send it, and an open enum (`sce:strict-variants="false"`)
  carries any value of its carrier already.

### §2.20 A transition table — `sce:transition-table="emit"`

A statechart root may declare `<scxml sce:transition-table="emit">`, and the
machine generated from it then carries its own transitions as constant data in
every backend, with the `source_hash` of the run. The design says so, and not
the command line: the declaration is inside the source set the machine's
`source-hash` covers, so every way of generating the document produces the same
machine, and a header that names a hash names the table that came with it.
`docs/SCE_TRANSITION_TABLE.md` states what an entry holds and how each backend
spells it. The table is bound to that hash by `generate`, `orchestrate` and
`generate-w3c`, a document's own and an in-line child's alike: a child
(`<invoke><content><scxml sce:transition-table="emit">`) is a machine of the run
written beside its parent's, and its table is in its machine, with the hash its
machine's header carries. A route that has no hash to give it (the library
entry points, a set compile given none) refuses the document, or the document
whose in-line child declares it, with `generate/source-hash-unavailable` rather
than return the machine without the table, by the same check that refuses a
transition function there (§2.21).

Nothing in a machine reads the table. A document that does not declare it
generates byte-identical files to what it generated before the attribute
existed. The only other value of the attribute is its absence; anything else is
refused as `validation/attribute-rule-violated`. A forge root does not take it.

A run is read against the table by each runtime's transition observer
(docs/adr/0089), told each transition the engine takes by the `from` and `index`
of its row, so the rows a run took are its transition coverage, measured on the
engine that ran. The observer is a runtime surface and changes nothing in the
language: `docs/SCE_TRANSITION_TABLE.md` ("Reading a run against the table")
states how each backend spells it.

### §2.21 A transition function — `sce:transition-function="emit"`

A statechart root may declare `<scxml sce:transition-function="emit">`. The
document is then also generated as a pure function of (current state, event),
in a file beside the machine that depends on no SCE runtime or library and
compiles alone with the language's standard library:
`docs/SCE_TRANSITION_FUNCTION.md` states what the file holds and how each
backend spells it. `generate` still writes the machine. The declaration is
inside the source set the machine's `source-hash` covers, for the reason
§2.20's is, and the function carries that hash as a value.

Every way of generating the document produces the same machine and the same
function: `generate`, `orchestrate` and `generate-w3c` each write the function
beside the machine, bound to the hash their files carry, and the transition
table of §2.20 is bound on the same three routes by the same call. A root
declares the function wherever it stands: an in-line child
(`<invoke><content><scxml sce:transition-function="emit">`) is judged with the
document that holds it and generated with its own function beside its machine,
named after its stem. Each of the three routes writes an in-line child's
machine beside its parent's, at every depth, through one preparation
(`sce_build::carried_children`), so the child's machine and function are the
same files whichever route wrote them; `orchestrate` lists them in its manifest,
and refuses a set in which an in-line child's file is a file another document
of the set writes (`manifest/artifact-path-collision`). The C++ conformance
suite takes a fixture's in-line children from the fixture's own `generate`,
which writes them as it writes any document's. The library entry points compute
no hash and so refuse a document that declares the function, or whose in-line
child does, with `generate/source-hash-unavailable` naming the declaration,
the entry and `sce-codegen generate`, rather than return the machine without
it.

The boundary is stated by meaning. A document is a transition function when
every macrostep is exactly one microstep and one leaf state fixes the
configuration, so that the next configuration depends on the current leaf and
the event alone and is computed at build time by the W3C selection rule,
without simulating an engine (`sce-build/src/transition_function.rs`). What
that admits:

- `<state>`, atomic and compound, nested to any depth. A compound state enters
  its child by its `initial` attribute, by an `<initial>` element whose
  transition holds no executable content, or by its first child state in
  document order.
- `<final>` as a child of `<scxml>`. Reaching it ends the machine, and it takes
  no event.
- `<transition>` with an `event`, with or without a `target`, of either `type`:
  with nothing executed, the type changes which states are exited and entered
  and not the leaf that results.
- Event descriptors as W3C SCXML 3.12.1 defines them: a literal name, `*`, a
  prefix (`error.*`, equivalent to `error`), several separated by spaces. The
  events of the function are the literal names its transitions write, in the
  order the transitions first name them; a pattern matches those and names
  none.
- Any `datamodel` value, since nothing is evaluated; and the annotations that
  change no behaviour (`sce:req`, `sce:provenance`, `sce:transition-table`).

What it refuses, each where it is written and every one in the same run, with
the same codes and the same locations whichever route is asked: `check` and
`generate` on one document, `check` and `orchestrate` on a document set, and
`generate-w3c` for each fixture it is given. An in-line child's refusals come
with the refusals of the document that holds it, on the rows its author wrote
there. The library entry points, the in-memory ones included, refuse the same
documents and reject on the first of these records, since their result carries
one error:

- As `scxml/transition-function-rule`, with the rule the construct breaks in
  `expected`:
  - `<parallel>`: its regions are active together, so the configuration is
    more than one leaf;
  - `<history>`: entering it restores a recorded configuration;
  - executable content — `<datamodel>`/`<data>`, a top-level `<script>`, an
    `<onentry>` or `<onexit>` holding anything, a transition's content, an
    `<initial>` transition's content, `<invoke>`, `<donedata>`: it runs, and a
    function of the state and the event runs nothing (an empty `<onentry/>`
    runs nothing and is accepted);
  - a transition without an `event`: it is taken inside the macrostep, a
    second microstep;
  - `cond`: the next state then depends on data;
  - `<final>` inside a compound state: entering it raises
    `done.state.<parent>`, a second microstep;
  - a transition with several targets: only the regions of a `<parallel>` take
    several targets together.
- As `scxml/transition-function-unmatched-descriptor`: a descriptor that
  matches no event the machine names (`foo.*` where no literal `foo...` event
  is written), so its transition is never taken.
- As `scxml/transition-function-dead-end`: a state that is not a `<final>` and
  that no transition of it or of a state enclosing it takes anywhere. Under the
  function it cannot be told from a final state that was never declared
  terminal; make it a `<final>`, or give it a transition.
- As `scxml/unreachable-state` or `scxml/dead-transition`: a state no path
  reaches, a row of the function no caller can arrive at. Refused without
  `--lint` for a document that declares the function.

Each refusal is a property of the declaration and not of W3C SCXML: every such
document is legal SCXML that an Interpreter runs, and one that does not declare
the function is judged by none of this.

The function is generated for all six backends, each in a namespace of its own
beside the machine — a module, a nested namespace, a package, a package
directory, or for C a symbol prefix — so the two compile in one build unit;
`docs/SCE_TRANSITION_FUNCTION.md` names each backend's file and accessors.

### §2.22 Feature conditions — `sce:requires` (ADR 0057)

A statechart written against a feature model imports it with `<sce:import
kind="feature-model" src="…" as="…"/>` (at most one; a second is
`validation/feature-model-imported-twice`) and gates its elements with a
condition: `sce:requires="P"` on an SCXML element, `requires="P"` on an SCE
element, `P ::= NAME | all(P, …) | any(P, …)`. The grammar has no negation; a
condition that does not read is `validation/feature-condition-malformed`, and a
name the model does not declare, or a condition in a document that imports no
model, is `validation/feature-undeclared`. The model is read from the file
beside the document; a parse with no directory refuses the import
(`validation/feature-model-not-read`).

An element is present in a configuration when its own condition and those of
every element around it hold there. The elements that take a condition are
`<state>`, `<parallel>`, `<final>`, `<transition>`, `<onentry>`, `<onexit>`,
`<invoke>`, the executable content (`<raise>`, `<if>`, `<foreach>`, `<log>`,
`<assign>`, `<script>`, `<send>`, `<cancel>`, `<sce:action>`), `<data>` under
`datamodel="sce-static"`, and `<sce:import>` of any kind but `feature-model`.
Any other element is `validation/feature-gate-unsupported`. A condition that
holds wherever the conditions around it hold removes nothing and is
`validation/feature-condition-redundant`.

A `<transition target>`, `<state initial>` or `<scxml initial>` that names a
state some configuration removes while it stays is
`validation/feature-gate-escapes`. The record is placed on the attribute, carries
the state as a `referent` related site, and names the least configuration that
shows it.

`check` of a document that carries conditions, without `--features`, also holds
each distinct variant to everything the document is held to: a variant refused
by a rule the document passes is `validation/feature-variant-ill-formed`,
placed where the variant's refusal is (a variant's positions are the source's),
naming the least configuration that denotes the variant and the inner refusal's
code.

A document that carries conditions is generated by the Rust, C11, C++ and Swift
backends, without `--features`, as one output for every build, each part some
variants write under the condition of those builds (`#[cfg]` in Rust, `#if` over
the `SCE_FEATURE_` macros in C and C++, `#if` over the `SCE_FEATURE_` compilation
conditions in Swift), and the output is held build by build to each variant (ADR
0057 §9 and §10). Swift's reader is tree-sitter-swift, native code behind the
`swift-reader` feature of `sce-build` (on by default), and a build without it
generates Swift one variant at a time. Every other backend generates one variant at a
time: `generate --features a,b` reads the variant those features denote, and
without `--features` the document is `codegen/feature-selection-required`.
`check --features` judges the same variant, and `sce-codegen project --features`
prints it as a plain document, each line and column where the source has it. A
selection is held to the model: a name it does not declare is
`validation/feature-selection-undeclared`, a feature selected without one it
requires is `validation/feature-selection-incomplete` (refused, never
completed), and a selection for a document that imports no model is
`validation/feature-selection-without-model`.

Over a set of documents (`generate --with-imports --features`, `orchestrate
--features`, and `check --features` over a set) the selection is the set's,
one configuration of the build the set is generated for. Each statechart of the
set that imports a feature model reads the variant the selection denotes, the
selection held to its own model as above, and every other document of the set,
the feature model itself among them, is read as written. Two statecharts
written against two models are generated together only under a selection both
models admit: a name one model does not declare is
`validation/feature-selection-undeclared` for the statechart written against
it, never dropped for it. A selection that no statechart of the set reads is
`validation/feature-selection-without-model`, placed at the first document the
set names. `orchestrate` and `check` over a set write one variant of each
statechart on every backend, so a statechart that carries conditions in a set
given no `--features` is `codegen/feature-selection-required`.

`sce-codegen transition-table` of a document that carries conditions is the featured
transition table (ADR 0057 §7): every node of every variant, a row whose node is not
present in every variant carrying its effective condition in canonical form as
`presence`, so the rows of a variant are the rows its configuration satisfies, in order;
`transition-table --features` writes one variant's own (`docs/SCE_TRANSITION_TABLE.md`,
"A document written against a feature model"). A declared table (§2.20) in the one
output of the Rust, C11, C++ and Swift backends is each build's own variant's.

The forge AST (`--emit-ast`) and the sourcemap carry each element's two conditions in
the same canonical form: `presence`, the one it is present under, and `requires`, the
one it writes itself. A state, transition, action, `<invoke>`, `<data>` and
`<sce:import>` of the AST carries them, and so does each sourcemap symbol of a state,
a transition and an entry or exit action. An `<onentry>` or `<onexit>` is no node of
either: an action in a gated block has the block's condition in `presence`. A variant
names each transition, block and action by its position in the document, so a symbol
of `generate --features`'s map, and a marker of the output for every build, is the
document map's symbol of the same node; that map carries no condition.

### §2.23 A delayed-send queue's capacity — `sce:scheduler-capacity` (ADR 0132)

A machine keeps each `<send>` that waits (a `delay` other than none, or a
`delayexpr`) in its delayed-send queue until it comes due, a `<cancel>` names
its id, or the run ends. A bare-metal Rust machine (`generate -l rust --no-std`)
keeps that queue in a ring of fixed capacity, and a send armed on a full ring
stops the program rather than lose the transition it would have taken. The
capacity is therefore a claim about every run, and the generator makes it from
the document: the most delayed events the document can leave waiting at once
(docs/adr/0132, `sce-build/src/scheduler_bound.rs`).

A delayed send counts once each time its block runs, times the bound of each
`<foreach>` around it, and its events stop piling up when one of these holds:

- it is written in an `<onentry>` of a state (or the state's initial transition)
  and an `<onexit>` of the same state cancels its id;
- it is written in an `<onexit>` of a state and an `<onentry>` of the same state
  cancels its id;
- it is written in a transition's content and an `<onexit>` of a state the
  transition targets cancels its id;
- its state is entered once in a run: no transition can enter it again.

A `<cancel>` counts where it surely runs: it names the send's `id` as written,
it is present in every build the send is (ADR 0057), and nothing before it in
its block can end the block with an error. A send armed under the id of one
already waiting is a second event, not a replacement. The events of sends a
state's exit cancels wait only while that state is active, so they count by the
configuration in which the most wait, a compound state's children one at a time
and a `<parallel>`'s together: a session of several states, each with its own
deadline, inside a state with an overall limit leaves two waiting at most.

A document whose delayed sends this does not bound (a send no rule above
covers, one in a `<foreach>` over a list of no stated bound, in a `<history>`'s
default transition or in a `<finalize>`) declares the capacity on its
`<scxml>`: `sce:scheduler-capacity="N"`, a whole number of at least one; any
other value is `validation/attribute-rule-violated`. A bare-metal build of such
a document that declares none is `codegen/no-std-scheduler-unbounded`, located
on the send. A proven capacity is used even where one is declared. The hosted
profile's queue grows, and its policy states the same capacity
(`StatePolicy::SCHEDULER_BOUND`), which every run of a build with debug
assertions is held to.

---

### §2.24 Which entries a chain admits — `unknown-mandatory` (ADR 0173)

A `<sce:tlv-chain>` may state which entries it admits (SCE_FORGE.md §4.6.5):
`unknown-mandatory="refuse"` with `mandatory-flag="<carrier>.<flag>"`, a one-bit
flag of the carrier its `entry-id` reads, and one `<sce:known id repeat>` per
identity it knows (at most 64; `repeat` is `last`, the default, or `refuse`).
A `<sce:known>` may name a field the codec's view keeps the last entry of that
identity in, `keep="<field>"` (ADR 0180, D6).

The rest of a participant's rule is stated in the document too (ADR 0199):

- `<sce:admission-set name unknown-mandatory reserved unread-body>`, a child of
  the codec's root, names a set a read judges the chains by: `name` in a build
  feature's grammar and distinct within the document; `unknown-mandatory` is
  `refuse` (the default) or `read-past`, `reserved` is `read` (the default)
  or `refuse`, `unread-body` is `read-past` (the default) or `refuse`. A read
  is handed its set by its hook, per chain; a hook that names none reads by the
  defaults, the rule above.
- `reserved-flag="<carrier>.<flag>" reserved-value="V"` on the chain, both or
  neither, reserves the value `V` of a flag of the carrier its `entry-id`
  reads; a set that refuses it refuses such an entry first.
- `<sce:known feature="name">` knows the identity only in a build with that
  Cargo feature, spelled and read as `<sce:arm feature>` (ADR 0072).
- `<sce:known body="alias">` reads the entry's bytes after its identifier
  carrier by the imported codec `alias`, whose decode takes no input; the
  carrier is then the entry codec's first field, at byte 0, of whole bytes. A
  body that codec refuses is the entry's refusal, and the bytes it leaves unread
  are refused where the set refuses them.
- `place="by-identity"` on the chain (`list`, the default, holds its list)
  holds it in the codec's parts as `{Codec}{Chain}Placed`: a `Maybe` of the
  entry for each `<sce:known>`, named by its `keep`, in the order the document
  states them, and `forwarded`, the entries forwarded unread, at most the
  chain's `max-depth` less its places. The encode writes the placed entries in
  that order, then the forwarded ones, and sets the flag that ends the chain by
  each entry's place. A gated chain is there where its parts place an entry.
  The read is unchanged.

- **Accepted** on the Rust backend, which judges each entry in a view's read
  before the chain's hook is shown it; the eager decode reads every entry. A
  view keeps each entry `keep` names as its one scan of the chain reads it.
  The codec's module holds one `pub static ADMISSION_<NAME>` per set and one
  `pub const <CODEC>_<FIELD>_SITE` per chain. A codec with a chain placed by
  identity is written printed, whatever its build's cold codecs: no table
  writes the places.
- **Refused by name** on every other backend, and in every document that
  imports such a codec: `generate/unsupported-feature`, the `place` of the
  first chain placed by identity, else the `keep`,
  `feature` or `body` of the first `<sce:known>` that names one, else the
  chain's reserved value, else its admission, else the first
  `<sce:admission-set>`. On Rust, a chain that states admission and whose scan
  is no table (it carries a test of the entry before it, or ends on a flag of
  another carrier than its identity) is refused the same way, and so is a chain
  placed by identity that a gate group holds or whose entries say an input by a
  law.
- **Validation**: `codec/chain-admission-incomplete` (a part without the head,
  or the head without `mandatory-flag` or `entry-id`; a reserved value on a
  chain that states no admission, or one of its two attributes without the
  other; `place="by-identity"` without the head, or with a `<sce:known>` that
  names no `keep`), `codec/chain-known-id-duplicate`,
  `codec/chain-mandatory-flag-not-carrier-bit` and
  `codec/chain-known-id-outside-identity` (an identity no entry has, or one
  whose bits hold the reserved value); a malformed value is
  `validation/attribute-rule-violated` or `validation/invalid-attribute`, as
  is a `keep` that names a field of the codec, `body`, or the field another
  identity is kept in, a `reserved-flag` that names no flag of the carrier or a
  `reserved-value` past its flag, a `body` that names no codec import, one
  whose decode takes an input, or one of an entry whose carrier is not its
  first whole-byte field, an admission set's name given twice, a `place` that
  is no word it takes, a `keep` of a placed chain named `forwarded`, and a
  placed chain ended by an entry flag and not gated by `sce:present-if`, or
  knowing more identities than its `max-depth`.

---

### §2.25 The handles a host holds — `<sce:host-handle>` (ADR 0111)

A statechart names, on its `<scxml>` root, each kind of handle its host holds
of what the machine keeps for it (docs/adr/0111, D3):

```xml
<sce:host-handle kind="session" capacity="4" released="session.released"/>
<sce:host-handle kind="subscriber" capacity="64" scope="session"
                 released="subscriber.released" delivery-ended="subscriber.delivery-ended"/>
```

- `kind` (required) is an identifier: a letter, then letters, digits or `_`.
- `capacity` (required) is how many handles of the kind may be held at once, a
  whole number from 1 to 4294967295; the machine's door keeps a table of that
  many entries for the kind.
- `released` (required) is the event a handle's release posts, and
  `delivery-ended` (optional) the event the end of its delivery posts. Each is
  posted at most once per handle, with the record
  `sce:std/host/handle_end.scxml` as its data: `handle`, the handle's index
  (`sce:std/collection/slot_index.scxml`); `how`, `explicit` or `dropped`;
  and `scoped`, how many handles taken in this one ended with it.
- `scope` (optional) names the kind each handle of this kind is taken in. The
  end of a handle of the scope's kind ends every handle taken in it in the same
  step, and only its own `released` is posted.

The runtimes keep the table: Rust `sce_rust_runtime::host_handle`, C11
`sce/host_handle.h`, each over storage its caller may lend, with one atomic
word per entry.

A kind is declared under `datamodel="sce-static"`, where a handle's index and
its ends are typed values. The document imports `sce:std/collection/slot_index.scxml`
and `sce:std/host/handle_end.scxml` whether its text does or not (under the
aliases `slot_index` and `handle_end` where its text imports neither), and
each end event's data is the record `handle_end`.

A variable holds a handle's index by the type `handle:<kind>`:

```xml
<data id="sub" sce:type="handle:subscriber"/>
...
<transition event="subscribe" target="serving">
  <assign location="sub" expr="_event.data.sub"/>
</transition>
<transition event="unsubscribe" target="serving">
  <sce:handle-end handle="sub"/>
</transition>
```

- Its value is the record `slot_index`, and it starts as the index no entry is
  taken at (`slot` 0, `generation` 18446744073709551615): it takes no `expr`,
  no `sce:from`, no bound, no `<sce:set>` and no in-line content, and is no
  input. It is written whole, from another handle variable of its kind or from
  a record of the index an event carries.
- `<sce:handle-end handle="v"/>` ends, from the machine's side, the handle `v`
  names: its delivery ends, the host's value answers ended from then on, every
  handle taken in it ends with it, and the machine lets go of all of them.
  Nothing is posted, and it cannot fail; an index of an entry the machine no
  longer holds ends nothing.
- **Accepted** on the Rust and C11 backends, whose door keeps a table per kind.
  **Refused by name** on every other backend and on the Interpreter:
  `generate/unsupported-feature`. A machine that declares a kind is printed
  over its tables, never as a compiled body.

- **Validation**: a missing attribute is `validation/missing-attribute`; a
  `kind` that is no identifier or a `capacity` that is no such number is
  `validation/attribute-rule-violated`; two declarations of one kind are
  `validation/duplicate-id`; a `scope` that names no declared kind, or scopes
  that lead back to a kind already on the way, are
  `validation/host-handle-scope`. A kind under any other data model, a
  `<sce:handle-end>` under any other data model, and a handle variable with a
  value or a source of the document's, are `scxml/static-datamodel-rule`.
  `validation/host-handle-type` refuses a `handle:<kind>` of a kind the
  document does not declare; an end event that ends two kinds, a kind whose
  `released` is its `delivery-ended`, or an end event an imported schema
  already types; a `<sce:handle-end>` whose `handle` names no handle
  variable; an `<assign>` to a field of a handle variable; and an `<assign>`
  to a handle variable of one kind from a handle variable of another, or from
  `_event.data.handle` of another kind's end event.

### §2.26 The instances of a link a machine keeps — `<sce:import kind="link">` (ADR 0111)

A statechart under `datamodel="sce-static"` that imports a link keeps a table of
the link's instances, of the size the link declares:

```xml
<scxml sce:kind="link" name="session_link" ...>
  ...
  <sce:instances capacity="4"/>
  <sce:opened event="session.opened"/>
  <sce:closed event="session.closed"/>
</scxml>
```

`<sce:instances capacity>` is the table's bound, a positive number;
`<sce:opened event>` is the event the host's own open of an instance posts, and
`<sce:closed event>` the event an instance's close posts. The document imports
`sce:std/collection/slot_index.scxml`, `sce:std/link/opened.scxml`,
`sce:std/link/dial_failed.scxml` and `sce:std/link/closed.scxml` whether its
text does or not.

A variable holds a handle of an instance by the type `link:<alias>`, and the
machine asks the host to reach one locator by a dial:

```xml
<data id="peer" sce:type="link:session_link"/>
...
<invoke type="sce:link-dial" id="dial" sce:link="session_link">
  <param name="locator" expr="next_locator"/>
  <param name="_sce_deadline_ms" expr="dial_ms"/>
</invoke>
<transition event="done.invoke.dial" target="connected">
  <assign location="peer" expr="_event.data.link"/>
</transition>
<transition event="error.invoke.dial" cond="_event.data.retriable" target="backoff"/>
```

- A handle variable's value is the record `slot_index`, and it starts as the
  handle no instance has (`slot` 0, `generation` 18446744073709551615): it
  takes no `expr`, no `sce:from`, no bound, no `<sce:set>` and no in-line
  content, and is no input. It is written whole, from a handle variable of its
  link or from the `_event.data.link` of an event that carries a handle of its
  link, and from nothing else.
- A dial's `done.invoke.<id>` carries the record `opened`: the instance's
  handle (`link`), its `slot_length` and `frame_limit`, and whether its
  transport is `streamed` and `reliable`. Its `error.invoke.<id>` carries the
  record `dial_failed`: a `cause` of the enum `sce:std/link/dial_cause.scxml`
  and whether the locator is `retriable`, the deadline's failure among them
  (`deadline`, retriable). The host's own open posts the link's `opened` with
  the record `opened`, and a close posts its `closed` with the record
  `closed`.
- A dial's completion that no transition takes closes the instance and posts
  its `closed` with the reason `unclaimed`; a saved state holds each entry's
  generation and whether it was open, and a restore posts `closed` with the
  reason `restored` for each entry it held open, behind the saved queue.
- **Accepted** on the Rust and C11 backends, whose runtime keeps the table.
  **Refused by name** on every other backend, on a no_std Rust machine and on
  the Interpreter: `generate/unsupported-feature`. A machine that imports a link
  is printed over its tables, never as a compiled body.

- **Validation**: a link under any other data model, a `link:<alias>` that
  names no imported link, a handle variable with a value or a source of the
  document's, an `<assign>` to a field of a handle variable, an `<assign>` to a
  handle variable from anything but a handle of its link, and an `<assign>` of
  a link's `_event.data.link` to a variable of any other type, are
  `scxml/static-datamodel-rule`. A link that declares no `<sce:instances>` is
  `validation/missing-element` at the import; an event two kinds post, or a
  kind and a host handle's end, is `validation/duplicate-id`.
  `validation/link-dial-invoke` refuses a dial with no `id`, with no `sce:link`
  or one that names no imported link, with no `locator` or two, or that writes
  a `src`, a `srcexpr`, a `typeexpr`, an `idlocation`, a `namelist`, an
  `autoforward`, a `sce:result`, a `<content>` or a `<finalize>`; and a
  `sce:link` on an invocation of another type.

A link names the endpoints its host accepts instances on (ADR 0111, D1, as
amended 2026-12-08), and a deployment binds each name to its endpoint:

```xml
<sce:opened event="session.opened"/>
<sce:listeners>
  <sce:listener name="current"/>
  <sce:listener name="legacy"/>
</sce:listeners>
```

- The host's open of an instance names the listener it came in on, and the
  link's `opened` carries it: the fields of the record `opened` and, after
  them, `listener`, a value of an enum of the link's own with a variant for
  each name, in the order the link declares them. The text names the enum
  `<Alias>Listener`, after the alias it imports the link under:
  `_event.data.listener === SessionLinkListener.legacy`.
- A dial's `done.invoke.<id>` carries the record `opened` alone, for such a
  link as for any other: an instance the machine dialed came in on no
  listener, and a transition on its completion that reads `listener` is
  refused. A link that names no listener posts its `opened` with the record
  `opened`, as above.
- **Accepted** on the Rust and C11 backends, whose host names the listener at
  its open of an instance by the machine's own enum of them: a Rust host by
  `Engine::accept_link::<Link>(instance, listener)`, where `Engine::open_link`
  takes a link that names none, and a C11 host by one more argument of
  `<machine>_open_link_<alias>`, which answers `SCE_LINK_STALE` for a value
  the link names no listener by. **Refused by name** on every other backend,
  as every import of a link is.
- **Validation**, where the link is read, alone or through a machine that
  imports it: a `<sce:listeners>` that holds no `<sce:listener>` or more than
  256, or that stands on a link which names no `<sce:opened>`, and a name that
  is no ASCII letter followed by letters, digits and underscores, are
  `validation/attribute-rule-violated`; a name given twice, or two names a
  backend spells alike, is `validation/duplicate-id`; a `<sce:listener>` with
  no `name` is refused by the grammar. At the import, `<Alias>Listener` naming
  something the document already holds, and the event of the open typed by an
  imported event schema too, are `validation/duplicate-id`.
- **The deployment** gives each name its endpoint under the link's entry,
  `machines.<machine>.links.<link>.listeners`, where the entry of a link that
  names no listener writes one `bind`:

  ```yaml
  links:
    session_link:
      driver: lwip_tcp
      listeners:
        current: "0.0.0.0:7447"
        legacy: "0.0.0.0:7446"
  ```

  An entry that writes both `bind` and `listeners`, or neither, is
  `deploy/link-endpoint-not-exactly-one`, where the deployment is read. Where
  the deployment is held to its documents, a name the link declares with no
  endpoint is `deploy/link-listener-not-bound`, and an endpoint for a name the
  link does not declare is `deploy/link-listener-not-declared`, which offers
  the names the link declares. An endpoint's text is its driver's to read, as
  `bind`'s is: SCE reads none, and so compares no two of them.

A link that declares rows may name the event its refusals are posted as,
`<sce:refused event="session.refused"/>` (ADR 0111, D2): each frame, or value
of one, an instance received and its framer, a row's codec or every row
refused. The event is the link's own: a `<sce:refused>` on a link that
declares no `<sce:inbound>` row is `validation/attribute-rule-violated`, since
such a link decodes no frame to refuse, and one whose event a row raises, or
`<sce:opened>` or `<sce:closed>` names, is `validation/duplicate-id`, since an
event carries one record. Both are judged where the link is read, alone or
through a machine that imports it.

The refused event is an event of the machine that imports the link, as a
row's is. It carries the record `sce:std/link/link_refusal.scxml`, which the
document imports whether its text does or not, as the machine holds it:

- `link`, the handle of the instance the frame came in on;
- `path`, which codec of the link refused, or that every row did: a value of
  an enum that is the link's own, named `<Link>RefusalPath` after the alias
  the link is imported under, with a variant for each codec the link's
  refusals name, by the alias the link imports it under (the framer first,
  then each codec a row decodes by), and `noRow` for a frame no row's `when`
  holds for;
- `reason`, why, a value of `sce:std/link/refusal_reason.scxml`: `oversize`,
  `unmatched`, each failure a decode answers under the name every backend
  gives it (`needMoreBytes`, `undeclaredEnumValue`, ...), and `other`;
- `offset`, how many bytes of the frame were read, and `closes`, whether the
  refusal lost where the stream's frames start, so the instance is closed;
- `untold`, how many later refusals of the instance this record stands for
  beside its own (below), 0 of a refusal the machine's inbox took and of one
  processed under the drive;
- `header`, the framer's view where the framer read it, an `optional`; a link
  whose framer says no field has none.

```xml
<sce:import kind="link" src="link_events_audited.scxml" as="audited"/>
<sce:import kind="enum" src="sce:std/link/refusal_reason.scxml" as="refusal_reason"/>
...
<transition event="audited.refused"
            cond="_event.data.path === AuditedRefusalPath.noRow &amp;&amp; _event.data.header !== null">
  <assign location="last_msg" expr="_event.data.header.value.msg_id"/>
</transition>
<transition event="audited.refused"
            cond="_event.data.reason === refusal_reason.needMoreBytes"/>
```

No host injects the event: the link's pump hands its refusal to the machine's
coupling, `refused_<link>` under the drive and `post_refused_<link>` off it
(Rust; `<machine>_refused_<link>` and `<machine>_post_refused_<link>` in C11,
which take the link header's `<link>_refusal_t`). The C11 coupling holds a
refusal to the record before it makes one: a path the link does not declare is
answered `false` under the drive and `SCE_LINK_POST_UNFIT` off it, a codec's
status outside the failures a decode answers is the reason `other`, and an
`offset` past 32 bits is held to the largest the record's `uint32` holds. A
link imported under the name `refused_<link>` of another whose refusals are
posted is refused by name (`generate/unsupported-feature`), since its rows
would be posted through the function the other's refusals are. An event
another producer posts, a `<Link>RefusalPath` the document
already imports something under, a codec the link imports under a name
generated code spells as `noRow`, and two it spells alike (`wide_body` and
`wideBody`) are refused at the import (`validation/duplicate-id`,
`generate/invalid-config`).

A refusal is never lost (ADR 0111, D2, as amended 2026-12-08). The inbox a C11
machine is posted into is bounded (`SCE_MAX_INBOX`), and a refusal it has no
room for is not dropped: `<machine>_post_refused_<link>` makes its record in
the refusal latch of its instance, one beside each entry of the link's table
(`sce/link_latch.h`), and answers `SCE_LINK_POST_HELD`. The machine posts the
held refusal into its own inbox once a drain made room, so it is taken behind
the events posted before it and before any later event of the instance: while
a latch holds a refusal, `<machine>_post_<link>` answers a row's event of that
instance `SCE_LINK_POST_FULL`, as a full inbox does, and each later refusal of
the instance is counted into the one held and answered `SCE_LINK_POST_HELD`
too. The machine is told the count as the `untold` of the refusal held, which
stays at 16383 past it. Neither a held nor a counted refusal is counted by
`<machine>_refused_inbox_posts`. A latch stands for the instance its entry
holds: a refusal of an instance the machine has closed is discarded where the
machine takes it, held or not, takes no latch once another instance is opened
in the entry (`SCE_LINK_POST_FULL` where the inbox has no room, counted), and
one a latch still holds when the next instance is opened is let go there. An
entry whose latch a post is writing at that moment is not free yet: the open
takes another entry, or answers that the table is full. The inbox a Rust
machine's coupling posts into (`EngineInbox`) has no bound and takes every
refusal, so `untold` is always 0 there.

A link's `<sce:backpressure>` says what becomes of a row's event the machine's
inbox has no room for (ADR 0111, D2, as amended 2026-12-08). The policies are
those of a bounded inbox, the C11 machine's: the inbox a Rust machine's
coupling posts into takes every event, and the Rust link of one policy is
written as another's. Under `drop` the event is lost and counted:
`<machine>_post_<link>` answers `SCE_LINK_POST_FULL`,
`<machine>_refused_inbox_posts` counts it, and the link's pump goes on. Under
`block` nothing is lost. The C11 link's `<link>_inject_fn` answers whether its
consumer took the event, and the receive path stops at the first event it did
not take: the link keeps the frame, `<link>_link_is_blocked` answers true, and
the next pump hands that event on again before it gives the driver its tick or
asks it for more, so the frames behind it stay with the driver. What the frame
handed on before the stop, an event or a refusal, is not handed on again. The
frame of a datagram link stays with the driver, which holds its bytes until it
is asked for the next; that of a stream link stays in the slot the instance
receives into, which the host lends to the next pump as it was left. A host
that posts into a generated machine answers `inject` with whether
`<machine>_post_<link>` answered anything but `SCE_LINK_POST_FULL`, and pumps
the link again once the machine has drained; that post counts no refused post,
since the event is kept, also where it is the latch of the instance that holds
a refusal the event may not pass. Under the drive the machine processes each
event within the pump's call, so the path never stops there.

A link that declares rows and the policy `signal-event` names the event it
signals by, `<sce:backpressure event="session.lost">signal-event</sce:backpressure>`
(ADR 0111, D2, as amended 2026-12-08): the event that tells the machine how
many events of an instance its inbox had no room for. Such a link that names
none is `validation/missing-attribute`, since a signal with no event is `drop`
under another name. The attribute is the policy's own: an `event` written with
`drop` or `block`, which post none, is `validation/attribute-rule-violated`,
and so is one on a link that declares no `<sce:inbound>` row, which raises no
event an inbox could have no room for; that link's policy governs nothing, and
`signal-event` with no event is read there as any policy is. An event a row
raises, or `<sce:opened>`, `<sce:closed>` or `<sce:refused>` names, is
`validation/duplicate-id`, since an event carries one record. All are judged
where the link is read, alone or through a machine that imports it.

The event carries the record `sce:std/link/backpressure.scxml`, which the
machine holds with the handle of the instance in front: `link`, then `lost`, a
`uint32`, how many events of the instance's rows were lost in one run. A
machine that imports the link imports the record with it whether its text does
or not, and takes the event as it takes a row's:

```xml
<transition event="session.lost">
  <assign location="gaps" expr="gaps + _event.data.lost"/>
</transition>
```

Under `signal-event` the C11 machine keeps a tally beside each entry of the
link's table (`sce/link_latch.h`). An event of a row `<machine>_post_<link>`
finds no room for is lost: the post answers `SCE_LINK_POST_FULL`, the link's
pump goes on, and the event is counted in the tally of its instance, and by
`<machine>_refused_inbox_posts` no longer. The first event of a run calls the
waker the host installed. While the machine has not been told of a run, the
post of every later event of the instance answers `SCE_LINK_POST_FULL` and
counts it into the run without asking the inbox, and so does the post of an
event behind a refusal the latch of the instance holds. The machine's next
drain posts the event behind what it applied and behind the refusals its
latches held, with the count as `lost`, which stays at 65535 for a longer run:
the machine hears it after every event of the instance its inbox took before
the run and before every one it took after, so `lost` is how many are missing
between the two. A tally stands for the instance its entry holds. What it
counted of an instance the machine has closed is told no one, and is let go
where the next instance is opened in the entry; an event the inbox has no room
for of an instance whose entry was opened for another since is counted by
`<machine>_refused_inbox_posts`. Under the drive the machine processes each
event within the pump's call, so none is lost and nothing is signalled, and no
host posts the event: it has no inject entry. The inbox a Rust machine's
coupling posts into takes every event, so a Rust machine holds the event's
type and never takes it.

A link's rows (`<sce:inbound>`) are events of the machine that imports it. Each
row's event carries the record view of the value its row decodes (ADR 0102,
section 1.1): the handle of the instance it came from as `link`, the framer's
view as `header` where the row names `decode` or `each`, and each field the
value says, none the encoding derives (a count, a length, a flag). A field a
value may not hold (`sce:present-if`) is an `optional`, a nested codec a record
of its own (`<Codec>View`), and a list a list of those records. A row that
names `each="F"` raises its event once for each entry of the list `F`, carrying
the entry's fields.

```xml
<transition event="session.greeting" cond="_event.data.version !== null">
  <assign location="peer" expr="_event.data.link"/>
  <assign location="version" expr="_event.data.version.value"/>
</transition>
<transition event="session.item" cond="_event.data.header.msg_id === 3">
  <assign location="last_seq" expr="_event.data.seq"/>
</transition>
```

- A row's event has no seam of the machine's own to raise it by: the link that
  receives the frame raises it, as a link's table posts its `opened` and
  `closed`. Its `_event.data.link` is held to the rules of a handle above.
- A host action on a row's transition takes the row's fields as its arguments
  (§2.15, "Host actions"): a field of the value, a field of the framer's view,
  a text and a byte string lent for the call, and the handle as its two
  values, `_event.data.link.slot` and `_event.data.link.generation`.

  ```xml
  <transition event="session.item">
    <sce:action name="heard" effect="duty">
      <sce:arg name="seq" expr="_event.data.seq"/>
      <sce:arg name="msg_id" expr="_event.data.header.msg_id"/>
    </sce:action>
  </transition>
  ```
- **Validation** at the import: a row the link's own generation refuses (a
  codec that takes its variant's tag from its caller, a flag input the row
  binds no `<sce:input>` to or an `<sce:input>` that names none, an `each`
  that names no list or a list a value may not hold, a codec the link does not
  import, rows of one event that decode values of two codecs) is
  `generate/invalid-config`, in the link's words; a value whose record view the
  build does not hold yet (a field of an enumeration, a chain of entries, a
  list a value may not hold, a run of bytes of no bound, a codec that is not
  positional or is a variant) is `generate/unsupported-feature`; a row's event
  another link, a link's table or a host handle's end posts too, or a derived
  record whose name the document already holds, is `validation/duplicate-id`;
  and a row's event an imported event schema types too is
  `validation/link-row-typed-twice`.

A machine sends over an instance it holds by `<send type="sce:link">` (ADR
0111, D3, as amended 2026-12-08): one value of a row the link's
`<sce:outbound>` declares, encoded by the row's codec as one frame and handed
to the link's driver before the statement ends.

```xml
<transition event="ask">
  <send type="sce:link" targetexpr="peer" event="session.query.send" id="ask">
    <param name="query_id" expr="7"/>
    <param name="window" location="window"/>
  </send>
</transition>
```

- `event` names the row, and `targetexpr` the instance: a variable of the
  link's handle type, or the `_event.data.link` of a transition every event of
  which carries a handle of one link. Each field of the value the row's codec
  encodes is given once by a `<param>` that names it, and its value is held to
  the field's type, never narrowed. `id` is the `_event.sendid` a failure
  carries.
- The statement is no send of an Event I/O Processor: it queues no event,
  schedules nothing and mints no id, and the row is no event of the machine. A
  failure the link or its instance answers raises `error.communication`, and a
  machine no host serves a sender for raises `error.execution`; either ends the
  block.
- A statechart says a value of numbers and truth values. A row whose codec
  takes a flag input from its caller, holds a field its encoding derives, or
  holds a text, a byte string, an enumeration, a list, a record or a value that
  may be absent is the host's to send, and so is every row of a link that
  batches (`<sce:stages>`).
- **Rust** lowers it. The machine's type of the link, `<Machine>Link<Alias>`,
  is the link's `LinkSends`, and the host registers one sender for it
  (`engine.register_link_sender::<…>(|instance, value| …)`), which is handed
  the handle of the instance and the value, the link's own `<Link>Sent`, and
  answers what the instance's `send` answers. The statement asks the machine's
  table first, so a sender is never handed a handle the table does not hold. A
  field's value that fails as it is evaluated raises `error.execution` and
  asks no sender. The sender runs inside the macrostep: a host that pumps an
  instance under the drive holds it for the pump's call, so it answers a send
  over that same instance there as backpressure, or posts the row's event
  instead of handing it on.
- **C11** lowers it. The host registers one sender for each link the document
  sends over, `<machine>_register_link_sender_<alias>(sm, sender, user_data)`,
  which is handed the handle of the instance and the link's own
  `<link>_sent_t`, the event with its value, and answers the link's
  `<link>_send_result_t`: what `<link>_link_send(instance, sent)` answers. The
  statement asks the machine's table first, and makes the value before it
  calls, as in Rust. The link's send is called in the host's translation unit
  and never in the machine's, since a pool over its header's own storage is
  one in each translation unit. No answer of a C11 driver is `pastLimit`: a
  frame past the instance's limit is `sendFailed`.
- **Refused by name** on every other backend: `generate/unsupported-feature`.
- **Validation**, each `scxml/static-datamodel-rule`: the statement under any
  other data model; a `target`, an `eventexpr`, a `typeexpr`, a `delay`, a
  `delayexpr`, an `idlocation`, a `namelist`, a `sce:targets`, a `sce:types` or
  a `<content>`; no `event` or no `targetexpr`; a `targetexpr` that is no
  handle of a link, or the event's handle where the content is run for no
  event, for an event that carries none, or for events of two links; a link
  that batches; a row the link of the handle does not declare, or one whose
  value a statechart cannot say; a `<param>` that names no field of the value,
  a field given twice, given no value or given by none; and a value its field
  does not hold whole. An attribute removed from every `<send>` is
  `validation/removed-attribute`.

A stream carries bytes, not frames, and a link finds where each of its frames
ends one of two ways, which it states on its framer (ADR 0111, amendment of
2026-12-07). Unless it says otherwise the link writes a length of its own in
front of each frame, in the headroom its transmit pool keeps. A link that names
its framer's `length-field` frames a stream by the framer's header instead, as
a protocol whose header carries the length of the payload after it does, and
writes nothing of its own: a frame is the framer's header and as many bytes as
the field counts (`length-counts="following"`, the default), or as many bytes
as the field counts, the header among them (`length-counts="frame"`).

```xml
<sce:framer ref="stream_header_frame" length-field="payload_length"/>
```

- The header is the run of the framer's fields from its first byte each of
  fixed width and present in every frame. The length field is one of them, an
  unsigned integer of one to four whole bytes in a byte order the document
  states. A row that names a codec decodes the bytes after the header.
- A frame is held to the length of the slot the instance receives into, which
  the deployment chooses, and not to a bound of the framer: a longer frame is
  read past without being stored and refused as `oversize`, and the instance
  stays open. A slot that cannot hold a header is refused as `oversize` before
  any of the stream is read. A frame whose header the framer refuses, or whose
  length under `length-counts="frame"` is shorter than the header, leaves no
  boundary to read on from, and the instance is closed.
- A header the framer's decode cannot refuse (every field of it a number or a
  value of an open enum, or a framer that reads past its header), under
  `length-counts="following"`, never loses the boundary: the link's refusal
  then has no `closes` and the link no `is_lost`.
- Under that framing an outbound row encodes by the framer, whose bytes are a
  frame, and the transmit pool keeps no headroom.
- **Validation** where the link's imports resolve and at its generation: a
  `length-field` that names no field of the framer, a field the header does not
  place, or a field that is no unsigned integer of whole bytes is
  `link/framing-length-field`; a `length-counts` with no `length-field` is
  `validation/attribute-rule-violated`; an outbound row of another codec, or a
  headroom, is `generate/invalid-config`.

---

### §2.27 A codec's size, found without writing it — `size_of` (ADR 0200)

A positional codec has a size: the bytes its encode writes for a value, found
from the widths of its fields without writing them, and the refusal its encode
would make. It is no attribute of the document; every positional codec has it
on the backends that print it.

- **Accepted** on the Rust backend: `{Codec}Wire::size_of(src)` of every
  printed codec, the sum its write's own program adds (a VLE by the runtime's
  one `vle_width`, a codec the value holds by its own `size_of`), a constant
  where every width is fixed. A parent's encoded length, the encode's guard,
  an arm's `count_{arm}` and `measure` run it. A codec the build writes by its
  table counts its table's write; a CBOR or content-line codec counts its
  write (ADR 0200, D5).
- **Absent by name** on every other backend: C11, C++, Go, Kotlin, Python and
  Swift print no `size_of`, and their encodes count as they did. A consumer
  of one of them that needs a frame's size before writing it writes into its
  runtime's counting sink.
- **Validation**: none; nothing a document states is refused on its account.

### §2.28 A gated arm compiled under a build feature — `feature` on a field (ADR 0201)

`feature="<name>"` on `<sce:field>`, `<sce:repeat>` or `<sce:embed>` names a
build feature, in the grammar of `<sce:arm feature>` (§2.8.3), that the field
is compiled under. The fields that name it are the arm one `sce:present-if`
test holds set, beside the arm its negation holds, which every build keeps. A
build with the feature on holds both arms; a build with it off has the one,
and its decode refuses a frame whose gate selects the other.

```xml
<sce:field id="value" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref"
           sce:length-field="value_len" sce:present-if="!after_shm"/>
<sce:field id="encoding" sce:type="uint64" sce:byte="2" sce:bit-size="vle"
           sce:present-if="after_shm" feature="shm"/>
<sce:field id="slice_count" sce:type="uint64" sce:byte="3" sce:bit-size="vle"
           sce:present-if="after_shm" feature="shm"/>
<sce:repeat id="slices" type="slice" sce:byte="4" count="slice_count"
            sce:present-if="after_shm" feature="shm"/>
```

- **Accepted** on the Rust backend: the codec is printed for the build with the
  feature and for the build without it, and the two are merged under
  `#[cfg(feature = "<name>")]` and its negation (ADR 0057 §9), checked against
  each. The gate's group keeps its type and the arm every build keeps; the
  arm left out, the generics, bounds and imports its fields bring, and its
  read, write and size are under the feature. A build without it refuses a
  frame whose gate selects the arm with `CodecError::VariantArmNotBuilt`, and
  the flag input the gate is says the flag clear. The crate that compiles the
  codec declares the feature, on by default.
- **Refused by name** on C11, C++, Go, Kotlin, Python and Swift, and every
  codec or document that holds such a codec, until each backend compiles an
  arm out of a build.
- **Validation**: every other shape is refused as `codec/group-feature-shape`,
  naming the field: a field that names the feature and is not gated, or is
  gated by a negated, or-ed or chain-entry test; a field the same test gates
  that names no feature, or another; a test whose negation gates no field; a
  codec whose variant arms name a feature too, or whose variant is chosen by a
  field of the arm; and a field every build holds that reads or measures a
  field of the arm. A name outside the grammar is refused by the XSD
  (`xml/schema-validation`), and by the parser where the grammar does not run
  (`validation/attribute-rule-violated`).

## Appendix — `DiagnosticCode` index (709 codes)

This appendix is the **drift-guarded coverage target** for the
`acceptance_doc_covers_every_code` test. Every slash-path string in
`DiagnosticCode::as_str` appears in exactly one of the two tables
below, and the count in the heading is the length of
`ALL_DIAGNOSTIC_CODES`, which the same test reads. The prose
sections §1–§3 above reference a subset of these codes inline, but
the appendix is the coverage contract.

The guard matches each code against the table-row anchor
`` | `code` | ``. Reformatting the tables (extra whitespace between
`|` and the code, changing to bullet lists, wrapping across lines)
will break the anchor and fire the test — the markdown shape above
is the load-bearing format. Keep rows on a single line with exactly
one space on either side of the leading backtick-wrapped code.

### Acceptance boundary

Codes that the author can avoid by writing a better SCXML /
`deploy.yaml` / CLI invocation. Listed in pipeline-stage order.

| Code | Stage |
|---|---|
| `xml/parse` | Xml |
| `xml/schema-validation` | Xml |
| `xml/file-not-found` | Xml |
| `xml/wrong-root-element` | Xml |
| `xml/xinclude-missing-href` | Xml |
| `xml/xinclude-not-found` | Xml |
| `xml/xinclude-cycle` | Xml |
| `xml/xinclude-too-deep` | Xml |
| `xml/xinclude-malformed` | Xml |
| `xml/xinclude-unsupported` | Xml |
| `xml/template-not-found` | Xml |
| `xml/template-malformed` | Xml |
| `xml/template-missing-attribute` | Xml |
| `xml/template-missing-param` | Xml |
| `xml/template-unknown-param` | Xml |
| `xml/template-cycle` | Xml |
| `xml/template-too-deep` | Xml |
| `xml/preprocessor-not-run` | Xml |
| `validation/missing-element` | Validation |
| `validation/missing-attribute` | Validation |
| `validation/invalid-attribute` | Validation |
| `validation/attribute-rule-violated` | Validation |
| `validation/codec-format-superseded` | Validation |
| `validation/bound-attribute-superseded` | Validation |
| `validation/exactly-one-attribute` | Validation |
| `validation/send-operand-type` | Validation |
| `validation/unexpected-child-element` | Validation |
| `validation/misplaced-element` | Validation |
| `validation/unknown-sce-attribute` | Validation |
| `validation/default-covers-unknown-variant` | Validation |
| `validation/default-covers-tested-variant` | Validation |
| `validation/default-covers-not-a-value-space` | Validation |
| `validation/unsupported-kind` | Validation |
| `validation/kind-not-inline-eligible` | Validation |
| `validation/duplicate-id` | Validation |
| `validation/malformed-identifier` | Validation |
| `validation/event-name-grammar` | Validation |
| `validation/malformed-code-identifier` | Validation |
| `validation/reserved-code-identifier` | Validation |
| `validation/colliding-code-identifier` | Validation |
| `validation/folded-code-identifier` | Validation |
| `validation/duplicate-context-object` | Validation |
| `validation/reserved-context-id` | Validation |
| `validation/empty-collection` | Validation |
| `validation/count-mismatch` | Validation |
| `validation/incompatible-attributes` | Validation |
| `validation/missing-context` | Validation |
| `validation/invalid-reference` | Validation |
| `validation/invalid-direction` | Validation |
| `validation/numeric-parse` | Validation |
| `validation/empty-value` | Validation |
| `validation/singleton-violation` | Validation |
| `validation/require-either` | Validation |
| `validation/wrong-pipeline` | Validation |
| `validation/dynamic-features` | Validation |
| `validation/native-action-placement` | Validation |
| `validation/typed-invoke-schema` | Validation |
| `validation/typed-invoke-request` | Validation |
| `validation/secret-request-field-unmarked` | Validation |
| `validation/lift-location` | Validation |
| `validation/lift-text` | Validation |
| `validation/lift-path-bound` | Validation |
| `validation/print-location` | Validation |
| `validation/print-refusal` | Validation |
| `validation/lower-count-past-bound` | Validation |
| `validation/lower-count-misplaced` | Validation |
| `validation/model-answer-schema` | Validation |
| `validation/native-action-argument` | Validation |
| `validation/native-action-signature-conflict` | Validation |
| `validation/native-action-release` | Validation |
| `validation/text-template-hole` | Validation |
| `validation/text-template-fence` | Validation |
| `validation/render-holes` | Validation |
| `validation/render-bound` | Validation |
| `validation/union-cases` | Validation |
| `validation/union-tag-collision` | Validation |
| `validation/map-key-type` | Validation |
| `validation/map-order-comparison` | Validation |
| `validation/map-in-wire-position` | Validation |
| `validation/deployment-value-assigned` | Validation |
| `validation/input-assigned` | Validation |
| `validation/input-initialized` | Validation |
| `validation/input-type` | Validation |
| `validation/input-range` | Validation |
| `validation/input-unread` | Validation |
| `validation/open-value-assigned` | Validation |
| `validation/open-bound-misplaced` | Validation |
| `validation/open-bound-unproved` | Validation |
| `validation/journal-value-assigned` | Validation |
| `validation/principal-record` | Validation |
| `validation/quote-refused` | Validation |
| `validation/audit-entry-schema` | Validation |
| `validation/payload-record-schema` | Validation |
| `validation/journal-read-schema` | Validation |
| `validation/encoded-size-overflow` | Validation |
| `test-profile/datamodel` | Validation |
| `test-profile/matcher-type` | Validation |
| `test-profile/literal` | Validation |
| `test-profile/template-parameter` | Validation |
| `test-profile/template-float` | Validation |
| `test-profile/duration` | Validation |
| `test-profile/port-connection` | Validation |
| `test-profile/record-fields` | Validation |
| `test-profile/message-event-name` | Validation |
| `test-profile/port-lists` | Validation |
| `test-profile/ptc-invocation` | Validation |
| `test-profile/module-parameter` | Validation |
| `test-profile/native-code` | Validation |
| `test-profile/script-engine` | Validation |
| `test-profile/component-construct` | Validation |
| `test-profile/message-read` | Validation |
| `test-profile/send` | Validation |
| `test-profile/invoke` | Validation |
| `test-profile/branch` | Validation |
| `test-profile/done-branch` | Validation |
| `test-profile/module-parameter-written` | Validation |
| `test-profile/port-direction` | Validation |
| `test-profile/specific-template` | Validation |
| `test-profile/export-name` | Validation |
| `test-profile/trace-text` | Validation |
| `test-profile/trace-test-case` | Validation |
| `test-profile/trace-port` | Validation |
| `test-profile/trace-type` | Validation |
| `test-profile/trace-value` | Validation |
| `validation/mesh-rpc-reserved-param` | Validation |
| `validation/mesh-rpc-missing-target` | Validation |
| `validation/mesh-rpc-duplicate-target` | Validation |
| `validation/removed-attribute` | Validation |
| `validation/sce-attribute-unread` | Validation |
| `validation/unknown-scxml-attribute` | Validation |
| `validation/bytes-max-size-violation` | Validation |
| `validation/duplicate-requirement-id` | Validation |
| `validation/provenance-malformed` | Validation |
| `validation/provenance-duplicate` | Validation |
| `validation/kind-basis-malformed` | Validation |
| `validation/unresolved-placeholder` | Validation |
| `validation/cross-kind-field-not-found` | Validation |
| `validation/cross-kind-type-mismatch` | Validation |
| `validation/enum-value-not-declared` | Validation |
| `validation/cross-kind-circular-dependency` | Validation |
| `validation/transform-output-cycle` | Validation |
| `validation/enum-no-variants` | Validation |
| `validation/enum-variant-duplicate-name` | Validation |
| `validation/enum-variant-duplicate-value` | Validation |
| `validation/enum-variant-value-overflows-underlying` | Validation |
| `validation/enum-unsupported-underlying-type` | Validation |
| `validation/feature-name-invalid` | Validation |
| `validation/feature-declared-twice` | Validation |
| `validation/feature-requirement-undeclared` | Validation |
| `validation/feature-model-cycle` | Validation |
| `validation/feature-model-imported-twice` | Validation |
| `validation/feature-model-not-read` | Validation |
| `validation/feature-condition-malformed` | Validation |
| `validation/feature-undeclared` | Validation |
| `validation/feature-gate-unsupported` | Validation |
| `validation/feature-condition-redundant` | Validation |
| `validation/feature-gate-escapes` | Validation |
| `validation/feature-variant-ill-formed` | Validation |
| `validation/feature-selection-without-model` | Validation |
| `validation/feature-selection-undeclared` | Validation |
| `validation/feature-selection-incomplete` | Validation |
| `validation/event-schema-on-builtin-event` | Validation |
| `validation/event-payload-field-unknown` | Validation |
| `validation/bytes-comparison-not-equality` | Validation |
| `validation/migration-not-total` | Validation |
| `validation/migration-type-change` | Validation |
| `validation/migration-shape-unreadable` | Validation |
| `validation/migration-chain-broken` | Validation |
| `validation/host-handle-scope` | Validation |
| `validation/host-handle-type` | Validation |
| `validation/link-dial-invoke` | Validation |
| `validation/link-row-typed-twice` | Validation |
| `mesh/event-schema-mismatch` | Validation |
| `algorithm/local-shadows-param` | Validation |
| `algorithm/lvalue-unsupported` | Validation |
| `algorithm/return-missing` | Validation |
| `algorithm/foreach-source-not-iterable` | Validation |
| `algorithm/call-target-unknown` | Validation |
| `algorithm/call-target-method-unknown` | Validation |
| `algorithm/bc-mutation-forbidden` | Validation |
| `algorithm/foreach-source-bc-with-bytes-item-type` | Validation |
| `algorithm/call-arg-count-mismatch` | Validation |
| `algorithm/append-target-not-buffer` | Validation |
| `algorithm/append-type-mismatch` | Validation |
| `algorithm/undeclared-integer-failure` | Validation |
| `algorithm/append-past-capacity` | Validation |
| `algorithm/require-without-may-fail` | Validation |
| `algorithm/codec-call-without-may-fail` | Validation |
| `algorithm/inout-on-may-fail` | Validation |
| `algorithm/statement-after-else` | Validation |
| `codec/undeclared-encode-refusal` | Validation |
| `codec/encode-may-fail-without-refusal` | Validation |
| `codec/capacity-invalid` | Validation |
| `codec/list-cannot-move` | Validation |
| `grammar/empty-token` | Validation |
| `grammar/unbound-token` | Validation |
| `grammar/not-ll1` | Validation |
| `grammar/recursive-rule` | Validation |
| `grammar/terminals-overlap` | Validation |
| `grammar/scan-table-too-large` | Validation |
| `grammar/tokens-merge` | Validation |
| `grammar/canonical-spelling-not-read` | Validation |
| `grammar/read-value-not-printable` | Validation |
| `grammar/scanner-too-large` | Validation |
| `grammar/conversion-mismatch` | Validation |
| `grammar/binding-mismatch` | Validation |
| `algorithm/const-not-foldable` | Generate |
| `algorithm/const-fold-budget-exceeded` | Generate |
| `algorithm/const-yield-type-mismatch` | Generate |
| `algorithm/const-integer-failure` | Generate |
| `codec/variant-arm-unreachable` | Validation |
| `codec/variant-duplicate-default-arm` | Validation |
| `codec/variant-arm-mid-mismatch` | Validation |
| `codec/variant-arm-inner-mid-undeclared` | Validation |
| `codec/variant-dispatch-arm-tag-unmatched` | Validation |
| `codec/constraint-on-derived-element` | Validation |
| `codec/chain-admission-incomplete` | Validation |
| `codec/chain-known-id-duplicate` | Validation |
| `codec/chain-mandatory-flag-not-carrier-bit` | Validation |
| `codec/chain-known-id-outside-identity` | Validation |
| `codec/variant-no-default-arm` | Validation |
| `codec/variant-feature-on-required-arm` | Validation |
| `codec/group-feature-shape` | Validation |
| `codec/variant-default-overlay-arm-not-declared` | Validation |
| `codec/variant-dispatch-flag-not-resolved` | Validation |
| `codec/variant-dispatch-bit-width-mismatch` | Validation |
| `codec/variant-dispatch-arms-not-distinguishable-without-default` | Validation |
| `codec/variant-dispatch-flag-has-static-value` | Validation |
| `codec/variant-dispatch-carrier-after-embed` | Validation |
| `codec/flag-bind-input-not-declared` | Validation |
| `codec/flag-bind-source-not-resolved` | Validation |
| `codec/flag-bind-width-mismatch` | Validation |
| `codec/flag-input-unbound` | Validation |
| `codec/flag-bind-duplicate-input` | Validation |
| `codec/flag-bind-carrier-after-embed` | Validation |
| `codec/present-if-refs-later-field` | Validation |
| `codec/repeat-count-refs-later-field` | Validation |
| `algorithm/test-vector-unsupported-kind` | Validation |
| `codec/dma-alignment-unsatisfiable` | Validation |
| `codec/peek-byte-flag-layout-mismatch` | Validation |
| `link/framer-missing` | Validation |
| `link/link-class-unknown` | Validation |
| `link/backpressure-undeclared` | Validation |
| `link/class-unsupported-on-target` | Validation |
| `link/framing-length-field` | Validation |
| `link/pool-slot-smaller-than-framer-max` | Validation |
| `link/pool-ref-not-declared` | Validation |
| `link/framer-ref-not-declared` | Validation |
| `mem/pool-section-conflict` | Validation |
| `mem/pool-too-large` | Validation |
| `mem/inter-pool-padding-not-emitted` | Validation |
| `mem/cache-line-alignment` | Validation |
| `mem/dcache-line-size-not-power-of-two` | Validation |
| `mem/alignment-not-power-of-two` | Validation |
| `mem/slot-size-not-alignment-multiple` | Validation |
| `mem/cache-policy-unsupported-on-no-dcache-core` | Validation |
| `pool/cache-maintenance-misplaced` | Validation |
| `pool/speculative-prefetch-flag-missing` | Validation |
| `pool/cache-pre-arm-invalidate-missing-on-speculative-core` | Validation |
| `pool/sample-typestate-attributes-disabled` | Validation |
| `pool/sample-take-without-stage-pool` | Validation |
| `pool/sample-callback-signature-non-borrow` | Validation |
| `worker/shared-mutable-state` | Validation |
| `worker/link-rx-ref-unknown` | Validation |
| `worker/inbox-inline-removed` | Validation |
| `worker/inbox-ref-unknown` | Validation |
| `worker/inbox-queue-not-single-consumer` | Validation |
| `worker/scheduler-unsupported` | Validation |
| `worker/outbox-ref-unknown` | Validation |
| `worker/outbox-target-wrong-kind` | Validation |
| `worker/outbox-target-suffix-invalid` | Validation |
| `mem/reassembly-pool-variant-missing-max-fragments` | Validation |
| `mem/reassembly-pool-variant-missing-timeout` | Validation |
| `mem/reassembly-slot-size-below-declared-mtu` | Validation |
| `reassembly/max-fragments-insufficient-for-mtu` | Validation |
| `reassembly/expected-fragmentation-rate-high` | Validation |
| `reassembly/untrusted-link-binding` | Validation |
| `reassembly/trust-class-missing-on-fragmenting-link` | Validation |
| `reassembly/stage-copy-wcet-exceeds-slot-budget` | Validation |
| `reassembly/peer-id-not-zid-on-established-session` | Validation |
| `link/listener-link-not-paired-with-established-sibling` | Validation |
| `reassembly/binding-on-unpaired-listener` | Validation |
| `link/concurrent-count-exceeds-scheduler-slots` | Mesh Deploy |
| `link/per-link-budget-exceeds-tick-period` | Mesh Deploy |
| `link/inbound-event-queue-unsized` | Validation |
| `collection/ordering-sorted-requires-index-by` | Validation |
| `collection/overflow-policy-oldest-wins-requires-ordering-insertion` | Validation |
| `collection/element-type-not-a-kind` | Validation |
| `collection/index-by-field-missing` | Validation |
| `collection/ordering-sorted-index-not-orderable` | Validation |
| `collection/multi-writer-without-atomics` | Validation |
| `collection/capacity-unresolved` | Validation |
| `queue/storage-not-exactly-one` | Validation |
| `queue/allocator-progress-missing` | Validation |
| `queue/progress-unreachable` | Validation |
| `queue/participants-unresolved` | Validation |
| `queue/full-policy-not-for-storage` | Validation |
| `queue/close-not-for-storage` | Validation |
| `queue/owner-queue-in-two-contexts` | Validation |
| `queue/deploy-limit-unresolved` | Validation |
| `queue/element-type-not-a-kind` | Validation |
| `queue/intrusive-link-field-removed` | Validation |
| `queue/storage-runtime-missing` | Generate |
| `queue/progress-unreachable-on-backend` | Generate |
| `queue/atomic-width-unstated` | Generate |
| `queue/no-atomics-across-cores` | Generate |
| `queue/atomic-width-contradicts-target` | Generate |
| `queue/target-atomics-unknown` | Generate |
| `queue/wrap-bound-unstated` | Generate |
| `queue/wrap-bound-below-deploy-minimum` | Generate |
| `queue/progress-insufficient-for-isr` | Generate |
| `queue/alloc-in-isr` | Generate |
| `queue/segmented-needs-alloc` | Generate |
| `broadcast-log/element-type-not-a-kind` | Validation |
| `broadcast-log/element-size-unbounded` | Validation |
| `broadcast-log/producers-many-unsupported` | Validation |
| `broadcast-log/progress-unreachable` | Validation |
| `broadcast-log/deploy-limit-unresolved` | Validation |
| `broadcast-log/progress-unreachable-on-backend` | Generate |
| `broadcast-log/wrap-bound-unstated` | Generate |
| `broadcast-log/wrap-bound-below-deploy-minimum` | Generate |
| `broadcast-log/slots-not-a-divisor-of-the-stamp-space` | Generate |
| `broadcast-log/runtime-missing` | Generate |
| `view/result-key-not-unique` | Validation |
| `view/bound-without-order` | Validation |
| `view/cycle` | Validation |
| `view/relation-cycle-through-exclusion` | Validation |
| `view/table-without-visibility` | Validation |
| `view/viewer-mismatch` | Validation |
| `view/expression-may-fail` | Validation |
| `view/aggregate-may-overflow` | Validation |
| `view/parameter-unused` | Validation |
| `view/parameter-not-keyed` | Validation |
| `view/parameter-type-mismatch` | Validation |
| `view/page-mismatch` | Validation |
| `view/parameterized-view-read` | Validation |
| `view/backend-unsupported` | Generate |
| `view/binding-mismatch` | Validation |
| `view/assigned` | Validation |
| `graph/table-not-map` | Validation |
| `graph/endpoint-type-mismatch` | Validation |
| `graph/weight-not-unsigned-integer` | Validation |
| `graph/expression-may-fail` | Validation |
| `graph/duplicate-graph` | Validation |
| `graph/unknown-graph` | Validation |
| `graph/roots-type-mismatch` | Validation |
| `graph/result-type-mismatch` | Validation |
| `graph/result-bound-below-nodes` | Validation |
| `graph/result-target` | Validation |
| `graph/result-aliases-input` | Validation |
| `graph/no-result` | Validation |
| `graph/unweighted` | Validation |
| `graph/label-may-overflow` | Validation |
| `inductive/member-not-recursive` | Validation |
| `inductive/uninhabited` | Validation |
| `inductive/member-name-taken` | Validation |
| `inductive/bound-below-least-value` | Validation |
| `validation/seam-type-unbounded` | Validation |
| `validation/seam-name-taken` | Validation |
| `validation/seam-outcome-undeclared` | Validation |
| `validation/seam-init-success` | Validation |
| `validation/seam-call` | Validation |
| `validation/seam-below-cycle` | Validation |
| `validation/seam-modifies-undeclared` | Validation |
| `validation/seam-modifies-not-a-field` | Validation |
| `validation/seam-modifies-repeated` | Validation |
| `timer/period-below-tick-rate` | Validation |
| `timer/slot-overflow` | Mesh Deploy |
| `extern/symbol-not-in-whitelist` | Validation |
| `extern/abi-mismatch` | Validation |
| `extern/signature-mismatch` | Validation |
| `extern/ordering-unspecified` | Validation |
| `extern/target-plugin-symbol-conflict` | Validation |
| `scxml/top-level-script-unloaded` | Validation |
| `scxml/unsupported-datamodel` | Validation |
| `scxml/null-datamodel-forbids-construct` | Validation |
| `scxml/static-datamodel-rule` | Validation |
| `scxml/static-log-unloggable-value` | Validation |
| `scxml/unreachable-state` | Validation |
| `scxml/dead-transition` | Validation |
| `scxml/parent-send-without-parent` | Validation |
| `scxml/generated-name-collision` | Validation |
| `scxml/undeclared-interface-event` | Validation |
| `scxml/transition-function-rule` | Validation |
| `scxml/transition-function-dead-end` | Validation |
| `scxml/transition-function-unmatched-descriptor` | Validation |
| `profile/interface-not-closed` | Validation |
| `profile/name-style` | Validation |
| `profile/name-limit` | Validation |
| `profile/event-structure` | Validation |
| `profile/event-prefix-of-another` | Validation |
| `profile/evidence-unanchored` | Validation |
| `profile/element-untraced` | Validation |
| `scxml/non-exhaustive-event-handling` | Validation |
| `scxml/contradictory-unhandled-declaration` | Validation |
| `scxml/stale-unhandled-declaration` | Validation |
| `scxml/always-false-guard` | Validation |
| `scxml/shadowed-transition` | Validation |
| `scxml/recording-intercepted` | Validation |
| `scxml/self-send-discarded` | Validation |
| `scxml/send-delay-invalid` | Validation |
| `scxml/on-sample-invalid-parent` | Validation |
| `scxml/on-sample-link-duplicate-in-state` | Validation |
| `scxml/on-sample-event-name-conflict` | Validation |
| `scxml/on-sample-link-not-declared` | Validation |
| `scxml/on-sample-link-wrong-kind` | Validation |
| `scxml/unknown-session-role-kind` | Validation |
| `scxml/duplicate-session-role-declaration` | Validation |
| `link/deploy-role-listener-without-scxml-accept-side-role` | Validation |
| `scxml/accept-side-role-without-listener-link` | Validation |
| `link/role-listener-with-non-session-arming-trust-class` | Validation |
| `scxml/accept-side-states-without-role-declaration` | Validation |
| `reassembly/per-peer-quota-build-invariant-violated` | Validation |
| `codegen/no-std-script-not-supported` | Generate |
| `codegen/no-std-http-not-supported` | Generate |
| `codegen/no-std-fs-load-not-supported` | Generate |
| `codegen/no-std-invoke-not-supported` | Generate |
| `codegen/no-std-scheduler-unbounded` | Generate |
| `generate/source-hash-unavailable` | Generate |
| `generate/inline-child-unreturnable` | Generate |
| `generate/journal-facts-in-child` | Generate |
| `expression/empty` | Expression |
| `expression/lex` | Expression |
| `expression/unsupported-string-escape` | Expression |
| `expression/unsupported-construct` | Expression |
| `expression/unsupported-builtin` | Expression |
| `expression/unknown-identifier` | Expression |
| `expression/inline-kind-not-a-value` | Expression |
| `expression/unknown-enum-variant` | Expression |
| `expression/unknown-member` | Expression |
| `expression/member-of-non-record` | Expression |
| `expression/optional-read-unproven` | Expression |
| `expression/union-read-unproven` | Expression |
| `expression/property-not-callable` | Expression |
| `expression/namespace-not-callable` | Expression |
| `expression/namespace-not-a-value` | Expression |
| `expression/literal-not-callable` | Expression |
| `expression/strict-equality` | Expression |
| `expression/parse-mismatch` | Expression |
| `expression/unexpected-token` | Expression |
| `expression/invalid-lvalue` | Expression |
| `expression/type-coercion` | Expression |
| `expression/type-mismatch` | Expression |
| `expression/argument-count-mismatch` | Expression |
| `expression/literal-out-of-range` | Expression |
| `expression/invalid-regexp` | Expression |
| `expression/regexp-too-large` | Expression |
| `expression/go-ternary-unsupported` | Expression |
| `import/file-not-found` | Import |
| `import/kind-mismatch` | Import |
| `import/not-forge` | Import |
| `manifest/circular-dependency` | Manifest |
| `manifest/duplicate-document-name` | Manifest |
| `manifest/artifact-path-collision` | Manifest |
| `cli/unknown-language` | Cli |
| `cli/unsupported-language` | Cli |
| `cli/unknown-script-engine` | Cli |
| `cli/unsupported-script-engine` | Cli |
| `cli/missing-metadata-field` | Cli |
| `cli/not-a-directory` | Cli |
| `cli/invalid-format-option` | Cli |
| `cli/format-style-not-found` | Cli |
| `cli/formatter-unavailable` | Cli |
| `cli/format-failed` | Cli |
| `cli/invalid-suite-package` | Cli |
| `cli/generator-source-drift` | Cli |
| `cli/generator-source-unverifiable` | Cli |
| `cli/usage` | Cli |
| `cli/query-no-match` | Cli |
| `cli/closure-input-unusable` | Cli |
| `mesh/deploy-parse` | Mesh Deploy |
| `mesh/deploy-unsupported-version` | Mesh Deploy |
| `mesh/deploy-duplicate-machine` | Mesh Deploy |
| `mesh/deploy-child-entry-shape` | Mesh Deploy |
| `mesh/deploy-child-unknown-parent` | Mesh Deploy |
| `mesh/deploy-child-duplicate-site` | Mesh Deploy |
| `mesh/deploy-child-pooled-parent` | Mesh Deploy |
| `mesh/deploy-child-partitioned` | Mesh Deploy |
| `mesh/deploy-child-unknown-invoke` | Mesh Deploy |
| `mesh/deploy-child-generated-id` | Mesh Deploy |
| `mesh/deploy-child-undeclared` | Mesh Deploy |
| `mesh/deploy-invalid-ordering-timings` | Mesh Deploy |
| `mesh/deploy-invalid-dedup-window` | Mesh Deploy |
| `mesh/deploy-delivery-conflict` | Mesh Deploy |
| `mesh/deploy-invalid-custom-tcp-socket` | Mesh Deploy |
| `mesh/deploy-invalid-dds-qos` | Mesh Deploy |
| `mesh/deploy-invalid-liveliness` | Mesh Deploy |
| `mesh/deploy-invalid-server-response-deadline` | Mesh Deploy |
| `mesh/deploy-invalid-outbound-buffer` | Mesh Deploy |
| `mesh/deploy-invalid-sessions` | Mesh Deploy |
| `mesh/deploy-invalid-instances` | Mesh Deploy |
| `mesh/deploy-invalid-members` | Mesh Deploy |
| `mesh/deploy-invalid-journal` | Mesh Deploy |
| `mesh/deploy-sessions-key-not-in-request` | Mesh Deploy |
| `mesh/deploy-config-missing` | Mesh Deploy |
| `mesh/deploy-config-unknown` | Mesh Deploy |
| `mesh/deploy-config-invalid` | Mesh Deploy |
| `mesh/deploy-invalid-receipt` | Mesh Deploy |
| `mesh/deploy-receipt-without-persistence` | Mesh Deploy |
| `mesh/deploy-invalid-retry-policy` | Mesh Deploy |
| `mesh/deploy-invalid-auth-policy` | Mesh Deploy |
| `mesh/deploy-discovery-not-supported` | Mesh Deploy |
| `mesh/deploy-pool-not-supported-by-transport` | Mesh Deploy |
| `mesh/deploy-pool-missing-member-list` | Mesh Deploy |
| `mesh/deploy-pool-empty-member-list` | Mesh Deploy |
| `mesh/deploy-pool-binding-field-not-supported` | Mesh Deploy |
| `mesh/deploy-pool-dispatch-without-member` | Mesh Deploy |
| `mesh/deploy-pool-invalid-placeholder` | Mesh Deploy |
| `mesh/deploy-server-pool-not-supported` | Mesh Deploy |
| `mesh/deploy-cross-target-reply-not-supported` | Mesh Deploy |
| `mesh/deploy-invalid-reply-from` | Mesh Deploy |
| `mesh/deploy-unknown-binding-field` | Mesh Deploy |
| `mesh/deploy-stage-pool-not-declared` | Mesh Deploy |
| `mesh/deploy-stage-pool-wrong-kind` | Mesh Deploy |
| `mesh/deploy-stage-pool-transport-mismatch` | Mesh Deploy |
| `mesh/deploy-scxml-invoke-target-conflict` | Mesh Deploy |
| `mesh/deploy-partition-duplicate-name` | Mesh Deploy |
| `mesh/deploy-partition-multi-device` | Mesh Deploy |
| `mesh/deploy-partition-unit-duplicate` | Mesh Deploy |
| `mesh/deploy-partition-machine-not-listed` | Mesh Deploy |
| `mesh/deploy-partition-empty` | Mesh Deploy |
| `mesh/deploy-partition-name-not-identifier` | Mesh Deploy |
| `mesh/deploy-partition-synth-infix-collision` | Mesh Deploy |
| `mesh/deploy-partition-uncovered-unit` | Mesh Deploy |
| `mesh/deploy-partition-partial-coverage-requires-default` | Mesh Deploy |
| `mesh/deploy-partition-pool-machine` | Mesh Deploy |
| `mesh/deploy-partition-transport-binding-unsupported` | Mesh Deploy |
| `mesh/deploy-scxml-invoke-cross-device-transport` | Mesh Deploy |
| `mesh/deploy-someip-scxml-invoke-service-id-overflow` | Mesh Deploy |
| `mesh/deploy-someip-scxml-invoke-service-id-pin-out-of-range` | Mesh Deploy |
| `mesh/deploy-someip-scxml-invoke-service-id-pin-collision` | Mesh Deploy |
| `mesh/deploy-someip-liveness-service-id-overflow` | Mesh Deploy |
| `mesh/deploy-someip-liveness-service-id-pin-out-of-range` | Mesh Deploy |
| `mesh/deploy-someip-liveness-service-id-pin-collision` | Mesh Deploy |
| `mesh/deploy-someip-machine-liveness-service-id-overflow` | Mesh Deploy |
| `mesh/deploy-someip-machine-liveness-service-id-pin-out-of-range` | Mesh Deploy |
| `mesh/deploy-someip-machine-liveness-service-id-pin-collision` | Mesh Deploy |
| `mesh/deploy-partition-barrier-timeout-invalid` | Mesh Deploy |
| `mesh/partition-parallel-root-undesignated` | Mesh Deploy |
| `mesh/partition-parallel-root-ambiguous` | Mesh Deploy |
| `mesh/partition-parallel-root-not-in-machines` | Mesh Deploy |
| `mesh/partition-parallel-root-non-host` | Mesh Deploy |
| `mesh/partition-barrier-timeout-without-root` | Mesh Deploy |
| `mesh/partition-wire21-custom-tcp-unimplemented` | Mesh Deploy |
| `mesh/distributability-r1-shared-write` | Mesh Deploy |
| `mesh/distributability-r2-cross-region-transition` | Mesh Deploy |
| `mesh/deploy-platform-class-os-mismatch` | Mesh Deploy |
| `deploy/worker-stack-budget-missing` | Mesh Deploy |
| `deploy/worker-slot-budget-missing` | Mesh Deploy |
| `deploy/keepalive-jitter-budget-missing` | Mesh Deploy |
| `deploy/scheduler-incompatible-with-worker-count` | Mesh Deploy |
| `deploy/scheduler-session-runtime-not-applicable` | Mesh Deploy |
| `deploy/scheduler-worker-threads-invalid` | Mesh Deploy |
| `deploy/scheduler-rx-busy-poll-invalid` | Mesh Deploy |
| `deploy/queryable-key-invalid` | Mesh Deploy |
| `deploy/queryable-key-duplicate` | Mesh Deploy |
| `deploy/queryable-name-invalid` | Mesh Deploy |
| `deploy/queryable-reply-invalid` | Mesh Deploy |
| `deploy/queryable-document-invalid` | Mesh Deploy |
| `deploy/link-driver-unknown` | Mesh Deploy |
| `deploy/link-mtu-missing-on-fragmenting-link` | Mesh Deploy |
| `deploy/link-mtu-below-driver-floor` | Mesh Deploy |
| `deploy/link-expected-p99-exceeds-mtu` | Mesh Deploy |
| `deploy/link-burst-pps-missing-on-isr-dispatch` | Mesh Deploy |
| `deploy/link-not-declared-in-deploy` | Mesh Deploy |
| `deploy/link-not-declared-in-forge` | Mesh Deploy |
| `deploy/link-endpoint-not-exactly-one` | Mesh Deploy |
| `deploy/link-listener-not-bound` | Mesh Deploy |
| `deploy/link-listener-not-declared` | Mesh Deploy |
| `deploy/link-burst-absorption-insufficient` | Mesh Deploy |
| `deploy/link-rx-dispatch-worker-tick-on-high-burst` | Mesh Deploy |
| `deploy/link-driver-class-mismatch` | Mesh Deploy |
| `pool/stage-copy-policy-error` | Validation |
| `pool/stage-copy-accept-rejected-under-forbid` | Validation |
| `deploy/stage-copy-policy-unknown` | Mesh Deploy |
| `deploy/session-arming-quota-missing` | Mesh Deploy |
| `deploy/accept-rate-config-missing` | Mesh Deploy |
| `deploy/session-arming-fields-on-non-arming-link` | Mesh Deploy |
| `deploy/stateless-accept-required-on-untrusted-source` | Mesh Deploy |
| `deploy/stateless-accept-key-rotation-shorter-than-lifetime` | Mesh Deploy |
| `deploy/session-arming-quota-vs-peer-table-invariant-violated` | Mesh Deploy |
| `deploy/stateless-accept-extern-not-whitelisted` | Mesh Deploy |
| `mesh/external-parse` | Mesh External |
| `mesh/external-unresolved-names` | Mesh External |
| `mesh/external-ambiguous-event-group` | Mesh External |
| `mesh/external-empty-event-group` | Mesh External |
| `mesh/external-named-reference-without-config` | Mesh External |
| `mesh/external-reserved-someip-id-keys` | Mesh External |
| `mesh/external-someip-field-on-non-someip-transport` | Mesh External |
| `mesh/external-conflicting-event-schema` | Mesh External |
| `mesh/external-conflicting-event-field-kinds` | Mesh External |
| `mesh/external-empty-event-entry` | Mesh External |
| `mesh/topology-unresolved-targets` | Mesh Topology |
| `mesh/topology-machine-not-found` | Mesh Topology |
| `mesh/topology-receiver-not-declared` | Mesh Topology |
| `mesh/topology-absolute-source-path` | Mesh Topology |
| `mesh/topology-uncovered-events` | Mesh Topology |
| `mesh/topology-pattern-capability-violation` | Mesh Topology |
| `mesh/topology-missing-binding-field` | Mesh Topology |
| `mesh/topology-invalid-binding-field` | Mesh Topology |
| `mesh/topology-binding-without-authenticator` | Mesh Topology |
| `mesh/topology-event-binding-unused` | Mesh Topology |
| `mesh/topology-ordering-cannot-be-guaranteed` | Mesh Topology |
| `mesh/topology-pool-param-name-missing` | Mesh Topology |
| `mesh/topology-open-machine-named-literally` | Mesh Topology |
| `mesh/topology-subscription-source-unbound` | Mesh Topology |
| `mesh/topology-machine-lifetime-subscription-unsupported` | Mesh Topology |
| `mesh/codegen-unsupported-language` | Mesh Codegen |
| `mesh/codegen-unsupported-transport` | Mesh Codegen |
| `mesh/codegen-event-name-collision` | Mesh Codegen |
| `mesh/codegen-pool-with-rpc-client-unsupported` | Mesh Codegen |
| `mesh/codegen-host-core-unsupported` | Mesh Codegen |
| `mesh/codegen-cpp-router-unsupported` | Mesh Codegen |
| `mesh/codegen-keyed-pool-unsupported` | Mesh Codegen |
| `mesh/codegen-durable-receipt-unsupported` | Mesh Codegen |
| `mesh/codegen-open-instances-unsupported` | Mesh Codegen |
| `mesh/codegen-persistence-without-saved-state` | Mesh Codegen |
| `mesh/codegen-journal-mismatch` | Mesh Codegen |
| `mesh/codegen-principal-unproved` | Mesh Codegen |
| `mesh/codegen-journal-read-refused` | Mesh Codegen |
| `formal/no-translation` | Formal |
| `formal/property-refused` | Formal |
| `type-param/kind-not-parametric` | Validation |
| `type-param/unknown-parameter` | Validation |
| `type-param/parameter-unused` | Validation |
| `type-param/algorithm-param-contract` | Validation |
| `type-param/argument-missing` | Import |
| `type-param/argument-unknown` | Import |
| `type-param/argument-flag-in-a-set` | Cli |
| `type-param/class-not-held` | Validation |
| `type-param/argument-outside-class` | Import |
| `type-param/added-field-without-default` | Validation |
| `type-param/revision-changes-parameters` | Validation |
| `type-param/instance-as-event` | Validation |
| `type-param/argument-cycle` | Import |
| `type-param/instance-breaks-its-generic` | Validation |
| `type-param/uninstantiated` | Cli |
| `type-param/instance-name-collision` | Generate |
| `type-param/shape-arms-overlap` | Validation |
| `type-param/field-shape-unmatched` | Validation |
| `bound-expr/no-parameter` | Validation |
| `bound-expr/constant` | Validation |
| `bound-expr/not-comparable` | Validation |
| `bound-expr/value-out-of-range` | Validation |

### Diagnostic-only

I/O and infrastructure failures that the author cannot prevent by
editing the SCXML document. Consumers routing repairs should not
attempt an SCXML-level fix for these; they indicate build-environment
or SCE-internal issues.

| Code | Stage | Reason diagnostic-only |
|---|---|---|
| `xml/xinclude-read-error` | Xml | Filesystem read failure on an `<xi:include>` target |
| `xml/template-read-error` | Xml | Filesystem read failure on a `<sce:use>` template target |
| `import/read-error` | Import | Filesystem read failure on imported file |
| `manifest/io` | Manifest | Filesystem failure during manifest resolution |
| `generate/invalid-config` | Generate | SCE-internal codegen config |
| `generate/template-load` | Generate | SCE template asset load failure |
| `generate/template-render` | Generate | SCE template rendering failure |
| `generate/unsupported-feature` | Generate | SCXML construct exists in the model but the requested target language has no codegen path for it (e.g. `<invoke type="sce:mesh-rpc">` with `--lang rust`) |
| `codegen/mcu-class-kind-on-non-mcu-language` | Generate | Shell-only at PR-0; producer + matrix walker land with the algorithm kind in Phase A3. MCU-class kind authored against a non-MCU language target (SCE Protocol-Synthesis RFC §5.J.4) |
| `codegen/generic-kind-backend-emit-missing` | Generate | Shell-only at PR-0; producer lands with the matrix walker. Generic-class kind expected to emit on a backend per the parity matrix but the per-kind template is absent (SCE bug, SCE Protocol-Synthesis RFC §5.J.5) |
| `codegen/feature-selection-required` | Generate | A statechart carrying feature conditions generated with no `--features` for a backend that writes one variant at a time, or as a member of a document set (`orchestrate`, `check` over a set), which writes one variant on every backend (ADR 0057 §6) |
| `codegen/feature-lifting-mismatch` | Generate | A machine generated for every build of a product line that is not, for some build, what that build's variant generates alone, or a difference between variants no selector can stand before: a defect of the generator's merge (ADR 0057 §9) |
| `codegen/standard-host-type-not-served` | Generate | A machine that runs an `<invoke>` of a standard host type generated for a lane, or lowered for the Interpreter (`sce-codegen lower`), whose reference host does not serve it: the table of standard types names the lanes that serve each type (`docs/SCE_HOST_FEATURES.md` section 7, ADR 0107 D8) |
| `codegen/standard-host-bound-relation` | Generate | A machine that runs a standard signing or sealing operation built with bounds (`--limit`) that break a relation of the table of standard types: the bound of a signed object at least 256 bytes above its payload's, of a sealed one at least 128 above its plaintext's (`docs/SCE_HOST_FEATURES.md` section 10, ADR 0109 D17) |
| `codegen/inline-decode-codec-not-in-set` | Generate | A build that names, for its body reads to be inlined (`generate --with-imports --inline-decode-for`) or to be kept printed off its hot path (`--printed`, ADR 0180 D1), a codec that is no codec of the set being generated: the name is a build's argument, checked against the set before any document of it is generated, so a name misspelt cannot leave a hot read out of line or a codec a table; the message names the list the name was given in (ADR 0139) |
| `codegen/inline-decode-codec-ambiguous` | Generate | A build that names, for its body reads to be inlined (`generate --with-imports --inline-decode-for`) or to be kept printed off its hot path (`--printed`, ADR 0180 D1), a codec by a name that names two codecs of the set being generated: the stem of one codec's document and an alias an import gives another, or one alias two imports give two codecs. The name is checked against the set before any document of it is generated, so the hot path the build measured is not read as another codec's; the build names the codec by its document's stem (ADR 0140) |
| `codegen/text-codec-not-served` | Generate | A machine that holds a text codec, a `<sce:print>` or a `<sce:lift codec>`, generated for a lane, or lowered for the Interpreter (`sce-codegen lower`), whose runtime holds no printer of a type's JSON binding or no reader of a text by the plan of its grammar: Rust's alone holds both, and every other lane refuses the machine by name on the statement (ADR 0185 D8, ADR 0163 D12) |
| `generate/extern-not-importable` | Generate | A build that names where the unit of a document lives (`generate --extern`, a tree's `[extern]`) for a document whose unit no importer names by its path: only an enum, an event schema and an algorithm are imported by their unit's path, and a statechart or a kind an importer holds an instance of is generated with its importer. The mapping is a build's argument, refused where the build is read or at the import that names the document (ADR 0174 D3) |
| `generate/extern-unused` | Generate | A build that names where the unit of a document lives for a document no document of the build imports, at any depth: a mapping that names nothing would do nothing, and a stale one would go unseen. Refused before any document is generated (ADR 0174 D3) |
| `generate/extern-path-malformed` | Generate | A build that names, as where the unit of a document lives, a path the lane cannot spell: a Rust path that does not parse as a path to a module, a header that is not a relative path, a Go import path or a Python module path that is not one, a Kotlin package other than the one the document's unit is generated in, a Swift module that is not one identifier. Refused where it is given (ADR 0174 D3) |
| `io/filesystem` | Io | Generic filesystem failure |
| `cli/read-input` | Cli | Input file read error |
| `cli/write-output` | Cli | Output file write error |
| `cli/create-output-dir` | Cli | Output directory creation error |
| `cli/scxml-generate` | Cli | SCE-internal codegen dispatch |
| `cli/json-serialization` | Cli | SCE-internal serde failure |
| `cli/project-root-not-found` | Cli | Build-environment discovery |
| `mesh/deploy-read` | Mesh Deploy | `deploy.yaml` read error |
| `mesh/external-read` | Mesh External | External catalog read error |
| `mesh/topology-receiver-source-read` | Mesh Topology | Receiver SCXML read error |
| `mesh/topology-receiver-source-parse` | Mesh Topology | Receiver SCXML parse error (I/O-adjacent; the receiver file is not authored by the producing machine) |
| `mesh/codegen-template-read` | Mesh Codegen | Mesh template asset read |
| `mesh/codegen-template-render` | Mesh Codegen | Mesh template rendering failure |
| `mesh/io` | Mesh Io | Generic mesh codegen filesystem failure |
| `cli/acceptance-lapsed` | Cli | `sce-codegen acceptance-check` found that the manifest, the variant, a file the design was read from, authored from or held to (the profile and the scenario set among them) or a house rule it applied moved since the acceptance record was taken; not preventable by authoring SCXML (a person accepts again with `sce-codegen accept`, or reverts what moved) |
| `cli/reserved-host-type` | Cli | A host declared a `<send>` or `<invoke>` type under `sce:` (`--host-processor`, `--host-invoker`, or the same lists on the `build.rs` facade) — the prefix SCE keeps for the processors it defines itself (`sce:mesh`, `sce:mesh-rpc`), so the declaration would replace one of them with nothing on the wire saying so; not preventable by authoring SCXML (the host picks another prefix, such as `x-`) |
| `cli/requirement-closure-broken` | Cli | `sce-codegen requirement-closure` found a claim that points out of its document and does not land in the manifests given — a `delegated` destination that never took the requirement, a delegation cycle, a decomposition child that does not exist, or a destination no manifest on the command line describes; not preventable by authoring SCXML (edit the manifest, or name the missing manifest) |
| `cli/pseudo-unavailable` | Cli | `sce-codegen pseudo` was given a document carrying a construct `forge::pseudo::render` does not cover. The rendering exists so that a reviewer who approves it has approved the document, which makes it total by contract: every field of the model reaches the output. A document is therefore rendered in full or refused by name, never abbreviated — a text missing part of the document reads exactly like one missing none of it, and signing it would turn an unreviewed document into a signed one. ⚠ The refusal is per DOCUMENT, not per kind: all eighteen kinds render, and the message names the construct (an `<invoke>`, an `<sce:on-sample>` block, an `<sce:context>` object) because naming the kind alone once told an author their kind was unrendered when it was not. ⚠⚠ It says nothing about annotation: every kind claims a requirement on its root (docs/adr/0106, item G3). Not preventable by authoring (the repair is to render the construct in `forge::pseudo`) |
| `cli/diagram-unavailable` | Cli | `sce-codegen diagram` was given a document carrying something a print figure cannot say: an action the page's own action lines (`forge::pseudo::action_lines`) refuse, a character the generated font table (`diagram::metrics`) has no measured width for, or a page language the figure's phrases (`diagram::words`) do not cover. Refused rather than drawn without it, for the pseudocode's reason — a figure is read as the whole document, and one missing a part reads exactly like one missing none. ⚠ A width is never guessed: whether a figure fits its page rests on it. ⚠ Also refused: `--manifest` on a document that is not a statechart, since the checklist's rows name a statechart's boxes and table rows (the requirements of any other kind are in `acceptance-report`). Not preventable by authoring (the repair is to render the construct, measure the character, or add the phrases) |
| `cli/diagram-does-not-fit` | Cli | `sce-codegen diagram` laid a figure out at the requested minimum type size and it is larger than the page's printable area. Refused with both sizes, never shrunk: the minimum is what the reader was promised, and the prototype that shrank figures to fit kept two of five legible on A4. Figures are already flat (one container and its direct children), so there is no deeper fold to try — the message names the container. Before refusing for WIDTH, the figure is laid out with a rank wider than the page set as several consecutive ranks (boxes of one rank share no arrow, so none is redrawn; ADR 0017): a parallel of many regions is drawn in rows rather than refused, and a figure that already fitted is drawn byte for byte as before. The dataflow picture of a transform, condition, filter or validator that is too TALL for the page is set as several pictures (`dataflow`, `dataflow-2`, ..., ADR 0018). A statechart figure too TALL for the page is still refused: its drawing and the table of its transitions are one sheet. ⚠ The same code answers a table of a non-statechart kind (`fields-<n>.svg`): its columns cannot be set in the page's width at the narrowest a column is set and the table has no row-by-row alternative, or one row is taller than the page; the message then names the field table. Preventable by the invocation (a larger page or a smaller minimum) or by authoring (fewer direct children in that container, by grouping some under a compound state) |
| `cli/profile-unusable` | Cli | `--profile` (on `check`, `generate`, `orchestrate`, `accept`, `acceptance-check`) named an authoring profile that cannot be used: unreadable, not JSON, not the shape a profile has (a setting this build does not know, a value a setting does not take), another kind of file, a version this build does not read, or an empty `name`. Refused whole rather than applied in part: a profile is the owner's statement of what a design is held to, so a run that read half of it and passed a document would say the document was held to something it was not. Keyed on which refusal it is, never on the path or the reader's sentence. Not preventable by authoring SCXML (the repair is an edit to the profile file) |
| `formal/declaration` | Formal | `sce-codegen formal models` (or `proofs`) found its manifest not as the tree it describes is: a module, configuration or contracted file it does not declare, one it declares that is not there, a part no run takes out, a property no run shows can fail, a key it does not know, or a text that is no manifest (docs/adr/0146, D1); not about an SCXML document |
| `formal/verdict` | Formal | a run, a proof or a mutant a formal manifest declares answered otherwise than declared: a count of distinct states, or the depth of the search a symbolic run rests on, that moved, a violation not found or another one found, a promise kept or broken against what the run says (docs/adr/0146, D1); not about an SCXML document |
| `formal/tool-unavailable` | Formal | a formal judge could not run: the pinned TLC, Verus, the Rust release Verus runs on or Java is missing, or a tool found is not the one pinned (`sce-codegen formal install` fetches and admits each); no verdict, and not preventable by authoring. Or TLC cannot read the model of a `sce-static` machine, which writes a literal past TLC's integers, each named (docs/adr/0156, D17): Apalache is the route to a verdict on it |
| `formal/tool-out-of-memory` | Formal | a formal judge ran a tool and it ran out of the memory the judge gave it (TLC reports "Java ran out of memory", Apalache "Ran out of heap memory", or its virtual machine throws `OutOfMemoryError`), so the run ended before its search did; the record names the heap and the memory off it the tool was given (Apalache its heap alone, its solver running off the heap unbounded), and the judge is given more with `--memory`; no verdict, and not preventable by authoring |
| `formal/isolation` | Formal | `sce-codegen formal isolation` found a commit of the ranges it was given that changes what a formal check says (a promise, a property a holding run checks, what a run must answer, a contract of a proved file) beside what the check judges, or without a bullet `- Spec: <why>` in its message (docs/adr/0115, D11); not about an SCXML document (the repair is to change the check in a commit of its own, with its reason) |
| `formal/no-paths` | Formal | `sce-codegen formal paths` chose no path of a machine (it has no written transition, or no path within the exploration takes any row), or a lane replayed none of the paths of a suite it was given (docs/adr/0156, D16): a suite that runs nothing shows nothing, so it is refused rather than passed; the repair is a machine or an exploration a path can take a row in, or the lane's runs recorded |
| `formal/proof-unsound` | Formal | `sce-codegen formal theorems` found, in a module of a theorem (generated or a person's), an `OMITTED` step or proof, an `AXIOM`, or an `ASSUME` outside the module the theorem names for its assumptions, before tlapm ran (docs/adr/0179, D4); a proof that takes a formula on trust proves nothing; not about an SCXML document |
| `formal/proof-incomplete` | Formal | tlapm, run by `sce-codegen formal theorems` on a theorem's modules, left an obligation unproved: one it reports failed, one it did not attempt or finish, a proof missing or omitted, or a module it could not read; the record names each module, theorem and step (docs/adr/0179, D4); not about an SCXML document (the repair is a lemma and a hint for the cell, or a stronger invariant) |
| `formal/schedule-not-a-behaviour` | Formal | `sce-codegen formal schedules` read a simulation host's schedule through `docs/formal/sim_schedule_inbox_service.json` as an inbox history, and its door is not a behaviour of the promise `docs/formal/InboxService.tla` (docs/adr/0178, D7): no order of what its posters and its machines' steps did is a run of the promise, or what they did cannot be one run's (a poster deciding a post it did not begin, an input taken twice). A defect of the host, the generated world or the runtime that wrote it, never a verdict about the documents, and not preventable by authoring (the repair is in the host) |
| `formal/seam-harness-incomplete` | Formal | `sce-codegen formal seams` read the body of a seam after macro expansion and refused it before any harness ran, since a harness unwound to constant bounds would be no complete proof of it: it keeps state other than its fields (a `static`, `unsafe`, a field of a type the interface does not admit), holds a loop of no constant bound or a recursion, branches other than on a world call's result, calls outside its world, or is shared; the record names the body, the place and the clause (docs/adr/0170, D5); not about an SCXML document (the repair is a body that decides nothing, the decision moved into a document) |
| `formal/allowlist` | Formal | `sce-codegen formal allowlist` read a downstream checkout at the revision it pins and found a file the allowlist does not accept: a file of a generated tree whose bytes are not what the pinned generator writes, a seam's body (a declared seam implementation) that declares a function, a type or a `use` the generator's signatures do not name or calls a path the generator did not write, a shared `static` (docs/adr/0169, D13), an exemption with an empty reason, one that matches no file or one the list at `--base` does not have (the list only shrinks), or a file in a language the checker does not read; a lane it cannot read is refused whole (docs/adr/0169, D14); not about an SCXML document (the repair is the downstream checkout's: write the file again with the pinned generator, keep a body to the generator's signatures, or give the exemption its reason) |
| `forge/source-hash-mismatch` | Cli | `sce-codegen verify` detected drift between an emitted file's embedded §6.2.6 header hash and the digest of that file's input closure recomputed from its `source:` lines (ADR 0094), or found a header that names no `source:` document; not preventable by authoring SCXML (regenerate via `sce-codegen` to repair) |
| `forge/source-hash-input-uncovered` | Cli | a §6.2.6 `source-hash` cannot describe the documents it is for — a file generated from every document of a directory found that directory holding none (the header would carry the empty-input digest), or `sce-codegen verify` found a file's `source:` document under none of the roots it was given, or under more than one; an invocation-layout failure, not an authoring one (name the directory that holds the documents with `--input-root`) |
| `forge/source-hash-walk-unbounded` | Cli | the §6.2.6 source set could not be enumerated within the walk's descent ceiling — a directory symlink naming a sibling contributes under every name that reaches it, so nested levels of such links name a path count exponential in the depth; refused rather than truncated, since a digest folded over the prefix the walk reached describes a subset of the input and is unauditable in the same way the empty-input digest is. An invocation-layout failure, not an authoring one (re-point `--input-root` below the aliasing, or remove it) |
| `forge/generated-output-changed` | Cli | an `--assert-unchanged` run did all of its generation without writing and found files on disk not as that generation would leave them — holding other bytes, absent, or present though the generation would remove them. The §6.2.6 drift check done on content: it sees a hand edit, a changed template and a changed generator alike, which no header hash records. Not an authoring failure of the document — the repair is rerunning the same generation without the flag, or undoing the hand edit the comparison exposed |
| `traceability/scxml-line-range-missing` | Generate | SCE Protocol-Synthesis RFC §5.O Atomic 0 IR provenance pre-emit guard: a node eligible for SCE-MAP marker emission reaches the codegen pre-emit walker with `source_location: None`. Codegen-internal invariant — authors never see this signal in practice; the fix lives in the parser site that produced the IR node. |
| `traceability/state-id-collision` | Generate | SCE Protocol-Synthesis RFC §5.O Atomic 1 — symbol mangling collision. Two distinct IR nodes mangle to the same `<machine>__<state_path>__<artifact>` identifier (typically XInclude or `sce:template` composition importing a state fragment whose id collides with a top-level state). The repair (rename one of the two ids) is author-facing, but the wire payload also carries the two colliding `<file>:<line>` sites as candidates. |
| `traceability/symbol-name-exceeds-c-identifier-limit` | Generate | SCE Protocol-Synthesis RFC §5.O Atomic 1 — mangled symbol exceeds C99 §5.2.4.1 external-identifier limit (31 chars). Default rendering is warn (sourcemap still emits); `platform.strict_c99_identifiers: true` in deploy.yaml escalates to hard-error. Repair is to shorten any of the contributing names (machine id, state id, artifact suffix) or relax the strict flag. |
| `traceability/sourcemap-source-hash-mismatch` | Generate | SCE Protocol-Synthesis RFC §5.O Atomic 1 — sourcemap `source_hash` field drifted from the §6.2.6 header's `source-hash`. Codegen-invariant — every `sce_sourcemap.json`'s top-level `source_hash` MUST be byte-equal to the per-file header (§synth-5-O). Not preventable by authoring SCXML; regenerate via `sce-codegen generate` to repair. |
| `traceability/sce-map-attribute-stripped` | Generate | SCE Protocol-Synthesis RFC §5.O Atomic 1 — Rust SCE-MAP `#[doc]` preservation heads-up (OQ-W16 b). The dual-emit fallback (`// SCE-MAP:` line comment, default since Atomic 0c) covers the strip, so this is a warn-only signal that the `#[doc]` form was not preserved by rustdoc under the named profile / target. |
| `traceability/meta-generated-source-line-marker-missing` | Generate | SCE Protocol-Synthesis RFC §5.O Atomic 1 follow-up — codegen-internal traceability invariant: every SCE-emitted file (one carrying a §6.2.6 drift header) must contain at least one `SCE-MAP:` marker line. Fires from `forge::sourcemap::validate_emitted_files_have_markers` walking `out_dir` after every successful `cmd_generate` / `cmd_generate_w3c`. ARCHITECTURE.md "Traceability Ownership Boundary" pins the scope: external meta-generator output (protoc, bindgen, cbindgen) carries no drift header and is silently out-of-scope. Not author-preventable — fix lives in the template that lost its `sce_map_marker` macro call. |
| `mcu/driver-header-not-found` | Validation | SCE Protocol-Synthesis RFC §5.2 Round F-α — a top-level `<sce:driver href="..."/>` reference on the SCXML root cannot be resolved against `deploy.yaml`'s `platform.driver_root` (or the SCXML file's parent directory as fallback). The referenced header is the author's contract with the C11 backend: `*_sm.c` `#include`s the resolved path, so absence breaks cross-TU symbol resolution before any C compiler can speak up. Repair is author-domain — fix the `href` value, add the missing file, or set `platform.driver_root` so the relative path resolves. |
| `mcu/section-attribute-on-non-mcu-target` | Generate | SCE Protocol-Synthesis RFC §5.2 Round F-α — `platform.c11_section_attribute` is set in `deploy.yaml` but the target codegen backend is not `c11`. The section attribute injects `__attribute__((section("...")))` syntax that only the C11 backend emits; non-MCU backends (cpp / rust / kotlin / go / python) have no equivalent contract and reject the field by design (Q-Round-F-D3 lock, mirrors Q-Call-7 non-MCU pattern). Repair is multi-axis — remove the section attribute, switch the backend to `c11`, or split deploy configurations per target. |
| `mcu/section-attribute-name-invalid` | Generate | SCE Protocol-Synthesis RFC §5.2 — `platform.c11_section_attribute.class` names a section the C11 emitter cannot place verbatim into a string literal. The name reaches two nested string contexts (a plain C string in `__attribute__((section("...")))`, and a string inside a string in `_Pragma("location=\"...\"")` on IAR), so a quote or backslash would terminate one of them. Accepted characters are letters, digits, `.`, `_`, `$` and `-`; the name must be non-empty. Repair is a rename in `deploy.yaml` and in the linker script that places the section. |

---

## Maintenance

- When a new `DiagnosticCode` variant is added, the compile-time
  guard `all_diagnostic_codes_is_exhaustive` fires first (in
  `sce-build/src/forge/diagnostic.rs`). Add the variant to
  `ALL_DIAGNOSTIC_CODES`, then place its slash-path in exactly one
  of the two appendix tables and move the count in the appendix
  heading. The `acceptance_doc_covers_every_code` runtime check will
  otherwise fail with the specific missing code name, or with the
  heading it expected.
- If a code's *classification* changes (boundary ↔ diagnostic-only),
  move the row between tables. `acceptance_doc_covers_every_code`
  asserts exactly one appendix row per code, so duplication or
  deletion during the move is caught.
- When §1 / §2 / §3 prose gains a new construct, link it from the
  relevant appendix row's "Section" column so reviewers can trace
  prose ↔ code coverage. Inline prose mentions are not guarded; only
  the appendix substring is.
- Accurate reflection of partial realization is explicit policy: if a
  §1/§2/§3 feature is in flight, state its status (see §2.5
  communication patterns / §2.6 mesh-rpc). Do not under- or
  over-claim.
