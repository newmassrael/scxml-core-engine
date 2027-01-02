# SCE Forge: Extended SCXML Kind System for Multi-Pattern Code Generation

## 1. Vision

### Problem

W3C SCXML is a state machine language. The scxml-core-engine generates multi-language code from SCXML statecharts. But real-world systems require more than state machines:

- Value conversion formulas (sensor raw → physical value)
- Byte-level encode/decode (CAN frames, UDS messages)
- Lookup tables, interpolation maps, signal filters
- Sequential procedures with retry logic
- Threshold monitoring with hysteresis
- Periodic task scheduling

Today, these patterns are hand-coded per language. There is no single source of truth, no codegen, and no way to guarantee identical behavior across C++/Kotlin/Go/Python/Rust.

### Solution

SCE Forge extends SCXML with a **kind system** — the `sce:kind` attribute on the `<scxml>` root element declares what pattern the document represents. The codegen reads this attribute and selects the appropriate generation template.

```
Author writes:               SCE Forge generates:
  SCXML with sce:kind          C++ header
                               Kotlin file
                               Python module
                               Rust module
                               All from one source of truth
```

### Core Principle

**One SCXML, all languages.** Extended SCXML is the single source of truth for any codegen-able pattern — not just state machines. The kind system makes SCXML a **universal intermediate representation** for multi-language code generation.

### Positioning

SCE Forge does not change what SCXML is. It extends what SCXML can represent.

```
W3C SCXML         = state machines only
SCE Forge          = state machines + transforms + codecs + procedures + ...
scxml-core-engine  = codegen for all of the above
```

Value SCE Forge adds:

- **Single source of truth** — one SCXML generates all target languages
- **Beyond state machines** — 10 additional kinds covering common embedded/automotive patterns
- **Multi-language codegen** — deterministic, identical logic across C++/Kotlin/Rust/Go/Python
- **W3C compatible** — Extended SCXML is valid W3C SCXML with `sce:` namespace extensions
- **Human-readable** — every kind is editable, diffable, version-controllable

---

## 2. Architecture

### Layer Diagram

```
+-------------------------------------------------------------------+
|                    Extended SCXML (input)                          |
|        hand-authored, tool-generated, or any other source         |
+===================================================================+
|                                                                   |
|  +-------------------------------------------------------------+ |
|  |            sce:kind System                                   | |
|  |                                                              | |
|  |  +------------+  +----------+  +----------------------+     | |
|  |  | Statechart |  | Data     |  | sce: extension       |     | |
|  |  | (W3C std)  |  | Model    |  | namespace            |     | |
|  |  +------------+  +----------+  +----------------------+     | |
|  |                                                              | |
|  |  Document kinds:                                             | |
|  |    statechart | transform | lookup | condition               | |
|  |    procedure  | codec | validator | filter                   | |
|  |    interpolation | timer | observer                         | |
|  |  Inline kinds (within statechart):                           | |
|  |    condition | lookup | codec | transform                    | |
|  +-------------------------------+------------------------------+ |
|                                  |                                |
|  +-------------------------------v------------------------------+ |
|  |              sce-build (codegen)                              | |
|  |                                                               | |
|  |  +------+ +--------+ +------+ +--------+ +------+            | |
|  |  | C++  | | Kotlin | |  Go  | | Python | | Rust |            | |
|  |  +------+ +--------+ +------+ +--------+ +------+            | |
|  +-------------------------------------------------------------+ |
|                                                                   |
+-------------------------------------------------------------------+
```

### Dependency Rule

- Extended SCXML is valid W3C SCXML + custom `sce:` namespace extensions
- Standard SCXML parsers can read the files (ignoring `sce:` attributes)
- Codegen reads `sce:kind` to select the appropriate generation template
- Generated code depends on **two** runtime libraries, both statically linked at build time:
  1. `sce_runtime` — statechart execution runtime (existing, used by `sce:kind="statechart"` output)
  2. `sce_forge_runtime` — header-only / inline-able algorithm and interface library for non-statechart kinds (see §2.1)
- Neither runtime introduces any dynamic (shared-object) dependency at load time
- How SCXML files are authored (manually, by tools, etc.) is outside this specification

### 2.1 Runtime Library Policy

SCE Forge generated code may depend on **runtime libraries**, subject to two non-negotiable constraints rooted in embedded deployment requirements.

**C1. Static linking only.** Generated code must not incur any dynamic (shared-object) dependency at load time. All runtime helpers must resolve at link time, so the output remains deployable on embedded targets that have no dynamic linker (FreeRTOS, Zephyr, bare-metal, automotive ECUs).

**C2. No stateful global services.** Runtime libraries must not introduce hidden global state, threads, allocators, or I/O. Each generated unit controls its own lifecycle. The runtime provides only pure functions, class templates, and abstract interface declarations. Allocation, scheduling, and I/O are user concerns, injected via interfaces (see HAL pattern below).

Within those constraints, the following **are explicitly permitted and preferred**:

- **Header-only template libraries** (`sce_forge_runtime`) for shared algorithms — linear/bilinear interpolation, moving average, low-pass, debounce, hysteresis tracking. One algorithm, one implementation per language, instantiated at compile time with the SCXML-derived configuration.
- **Abstract interface declarations** (HAL pattern) that the user implements to inject platform services. Example: `SCE::Forge::ITimer` declares `startPeriodic`/`startOneShot`/`cancel`; the platform implementation (POSIX, FreeRTOS, Zephyr, etc.) is a user-supplied subclass injected by reference. Generated code holds an `ITimer&` member, never owns the timer object. This is the textbook Dependency Inversion Principle applied at the language boundary.
- **C-style callback signatures** (`void(*)(void* ctx)` plus a `void* ctx` argument) for any callback the runtime invokes. This avoids `std::function`-style type erasure (which can heap-allocate) and maps 1:1 to native RTOS APIs (`pthread_create`, `xTimerCreate`, `k_timer_init`). Generated code uses static member functions as trampolines to bridge into instance methods.
- **Generic tagged types** parameterized by user-declared domains (e.g., `SCE::Forge::Event<MyDomain>`) for cross-unit composition while preserving type safety.

**What stays per-file generated:**

- Configuration data: axis breakpoints, lookup tables, constant arrays.
- Parsed expressions: codegen output of `expr`, `sce:enter`, `sce:leave`, etc.
- Kind-specific type names and method signatures derived from the SCXML document (`struct InjectionMap { ... }`).
- Trampoline static methods that bind a runtime callback to a generated instance method.

**What moves to the runtime library:**

- Any algorithm whose body is identical across SCXML inputs of the same kind (the bilinear formula, the moving-average update loop, the hysteresis state transition, the threshold debounce sequence).
- Any interface that the platform implements exactly once per deployment (`ITimer`, future `IClock`, etc.).

**Rationale.** Static linking is a *deployment* constraint. Per-file inlining of algorithms is an *implementation* choice that was previously conflated with the deployment constraint. Separating the two eliminates N-way duplication of numerical code (5 languages × multiple kinds × multiple variants), establishes a single source of truth for behavior, and enables cross-file composition patterns (domain-tagged events, shared HAL interfaces) that per-file types cannot support. The constraints C1/C2 ensure the embedded suitability that originally motivated the inlining is preserved.

**Packaging.** `sce_forge_runtime` ships as five parallel implementations, one per target language. All implementations are bit-identical in numerical behavior (enforced by cross-language conformance tests on the same SCXML inputs):

| Language | Form | Linking |
|----------|------|---------|
| C++ | header-only templates in `sce/forge/*.h` | CMake `INTERFACE` library `SCE::sce_forge_runtime`, exported and installed with the Core tier and linked by `sce_core`, so every SCE tier carries it |
| Rust | `#[inline]` functions and traits in `sce-forge-runtime` crate | cargo dependency |
| Kotlin | `commonMain` inline functions and interfaces | Gradle module |
| Go | pure-Go package `github.com/sce/forge-runtime` | Go module |
| Python | pure-Python module `sce_forge_runtime` | pip package |

### Relationship to Existing SCE Architecture

SCE Forge extends the existing codegen pipeline within sce-build:

```
scxml-core-engine  (existing — SCXML → C++/Kotlin/Go/Python/Rust)
   |
sce-build          (existing — Rust codegen CLI)
   |
sce-build + kinds  (NEW — kind-specific templates alongside statechart)
```

No new binary or project is introduced. `sce-build` gains new templates for each `sce:kind`. The existing statechart codegen is unchanged.

---

## 3. Extended SCXML: The `sce:` Namespace

### 3.1 W3C Compliance

The W3C SCXML 1.0 Recommendation does not say what a conforming processor does
with foreign-namespace nodes. What it does provide:

| Where | What it says | Normative? |
|---|---|---|
| Appendix G.7 *Custom Action Elements* | shows custom elements in another namespace (a CCXML `<ccxml:accept>`) as the intended shape for an extension | informative |
| §4.10 *Extensibility of Executable Content* | implementations MAY provide additional executable content; it MUST NOT cause transitions | normative |
| Appendix A.2 *Conforming Processors* | on a document "containing non-SCXML elements or attributes which are proprietary, or defined in a non-SCXML namespace, **its behavior is undefined**" | normative |

So `sce:` is the shape the Recommendation anticipates for an extension, and it
keeps SCE's names from colliding with W3C ones. It is **not** a guarantee that
other tools ignore those nodes — A.2 leaves that undefined. What IS guaranteed
is SCE's own policy, in the table below.

⚠ **An earlier revision of this paragraph cited "W3C SCXML Section 3.1" as
explicitly allowing foreign namespaces. Both halves were wrong.** §3.1 of the
Recommendation is *Introduction*, it is informative, and it is about basic state
machine notation — it says nothing about namespaces; and A.2 makes the processor
behavior undefined rather than allowed. Re-derive against the Recommendation
rather than trusting a sentence here: a snapshot is committed at
`tools/mnemosyne-adoption/spec-snapshot/scxml-REC-20150901.html`.

```xml
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="statechart"
       initial="defaultSession">
  <!-- Standard W3C SCXML content -->
  <!-- sce: attributes carry no W3C meaning; what a non-SCE tool does
       with them is undefined by the Recommendation (A.2) -->
</scxml>
```

#### Foreign Namespace Policy (non-`sce:` extensions)

SCE accepts foreign-namespace elements and attributes (other than `sce:`). The Recommendation leaves processor behavior undefined here (Appendix A.2), so what follows is SCE's own choice rather than a spec requirement. It is split across stages and documented so downstream tooling can rely on it:

| Stage | Behavior on foreign-namespace nodes |
|-------|-------------------------------------|
| XSD validation (`schemas/sce-forge.xsd`) | **Preserve.** `<xs:any namespace="##any" processContents="lax">` and `<xs:anyAttribute namespace="##other" processContents="lax"/>` mean foreign nodes pass schema validation untouched, no diagnostic raised. |
| SCXML → IR parsing | **Drop.** Both engines apply the same policy. The AOT pipeline (`sce-build/src/parser.rs`) filters via the `is_scxml_ns` predicate on the `scxml_child` / `scxml_children` helpers; the C++ Interpreter (`sce/src/parsing/ParsingCommon.cpp::isScxmlNamespace`) filters via the `findChildElements` / `findFirstChildElement` indirection. A foreign-NS element is dropped whether its local name is novel (`<framework:widget>`) or collides with a W3C name (`<framework:onentry>`). Lenient on a missing root `xmlns` declaration for legacy fixtures. |
| Forge kind parsing (`sce-build/src/forge/parser.rs`) | **Drop.** Kind-bound parsers explicitly filter children to `Some(SCE_NAMESPACE)` when scanning for kind-specific content. |

**Implication for downstream consumers**: a foreign-namespace annotation survives XSD validation without raising a diagnostic, but does **not** appear in `SCXMLModel` or `ForgeDocument`. Downstream frameworks that want to consume framework-specific annotations on SCXML nodes must read them out of the source document themselves; SCE does not preserve them in its IR.

This shape is **current behavior**, not a stability commitment. The pre-1.0 policy for the parser/IR surface lives in `ARCHITECTURE.md` → "Stability and Library Use".

### 3.2 The `sce:kind` Attribute

`sce:kind` operates at two levels: **document-level** (on `<scxml>` root) and **inline** (on `<data>` elements within a statechart). The distinction drives codegen architecture.

#### Document-Level Kind

Declared on the `<scxml>` root element. The entire file is a single kind. Produces an independent codegen unit.

```xml
<scxml sce:kind="statechart">    <!-- State machine (default, existing) -->
<scxml sce:kind="transform">     <!-- Mathematical formula / conversion -->
<scxml sce:kind="lookup">        <!-- Discrete value mapping -->
<scxml sce:kind="condition">     <!-- Boolean decision (also usable inline) -->
<scxml sce:kind="procedure">     <!-- Sequential procedure with branching -->
<scxml sce:kind="codec">         <!-- Byte-level encode/decode -->
<scxml sce:kind="validator">     <!-- Range/plausibility/integrity check -->
<scxml sce:kind="filter">        <!-- Signal filtering (moving avg, debounce) -->
<scxml sce:kind="interpolation"> <!-- 1D/2D table interpolation -->
<scxml sce:kind="timer">         <!-- One periodic timer (no one-shot; see 4.10) -->
<scxml sce:kind="observer">      <!-- Threshold monitoring with hysteresis -->
<scxml sce:kind="properties">    <!-- What one machine promises (docs/adr/0115, D15) -->
<scxml sce:kind="exploration">   <!-- The values a search of it is made over -->
<scxml sce:kind="view">          <!-- A read model: a query over keyed tables, per viewer (docs/adr/0151) -->
<scxml sce:kind="tensor-graph">  <!-- One exact integer function: TOSA's integer operator graph (docs/adr/0177) -->
<scxml sce:kind="message-catalog"> <!-- The texts of one message set in one language (docs/adr/0158) -->
```

#### Inline Kind

A kind declared IN PLACE, on a `<data>` element inside a `sce:kind="statechart"` document. **The `<data>` element takes the role the `<scxml>` root takes in a document of its own**: its content is a standalone kind's content, read by the same parsers, checked by the same validators, and rendered by the same templates. The artifact is a sibling of the statechart's, named `<machine>_<data id>`.

**Only a kind that keeps no state between calls** may be declared this way — transform, lookup, condition, codec. A kind with persistent state or a runtime dependency has nowhere to keep it inside a datamodel, and is rejected as `validation/kind-not-inline-eligible`, as is a value no kind goes by.

```xml
<!-- Inline-eligible (stateless): -->
<data id="engineStatus" sce:kind="lookup">...</data>
<data id="canProgram" sce:kind="condition">...</data>
<data id="response" sce:kind="codec">...</data>
<data id="temperature" sce:kind="transform">...</data>

<!-- NOT inline-eligible: procedure, filter, validator, timer, observer,
     algorithm, link, worker, buffer-pool, bounded-collection, queue,
     broadcast-log, enum, event-schema, tensor-graph, message-catalog → declared as their own documents and imported. -->
```

A `tensor-graph` keeps no state today, and is declared as a document of its own all the same: a graph without memory becomes inline-eligible when a graph's memory, `previous(x)`, is declared, which says which graphs keep it (docs/adr/0177, D6 and D8).

**Inline transform example** — the body is exactly what the standalone document's `<datamodel>` would carry:

```xml
<scxml sce:kind="statechart" initial="idle" name="climate">
  <datamodel>
    <data id="temperature" sce:kind="transform">
      <datamodel>
        <data id="rawTemp" sce:type="uint16" sce:direction="in"/>
        <data id="celsius" sce:type="float64" sce:direction="out"
              expr="rawTemp * 0.1 - 40.0"/>
      </datamodel>
    </data>
  </datamodel>

  <state id="idle">
    <transition event="overheated" target="overheating"/>
  </state>
  <state id="overheating">...</state>
</scxml>
```

The host can call the sibling transform and deliver `overheated` when its result exceeds the threshold. Declaring a kind in place does not register a script-engine function or a datamodel value: automatic calls from guards and actions remain a separate integration requirement.

The generated sibling is the transform `climate_temperature`, in whatever shape the target language gives a transform — the same shape `climate_temperature.scxml` would have produced as a file.

⚠ **This replaced a second grammar, and the replacement is why `sce:input` / `sce:input-type` are gone.** Until 2026-09-22 an inline kind was read by a parser of its own: a transform named its single input with `sce:input`, a lookup with `sce:input`, and neither admitted `<sce:import>`, `<sce:cycle>` or more than one input — while the same four kinds, written as documents, used `sce:direction="in"` and admitted all of it. Two grammars for one kind system is what made "inline" a dialect rather than a place.

#### Codegen Discovery Order

```
1. Read <scxml sce:kind="...">  → select document-level template
2. If kind == "statechart":
   a. Scan <data sce:kind="..."> elements → generate sibling Forge artifacts
   b. Scan <invoke> elements → resolve references to standalone kind files
   c. Generate the statechart artifact alongside those siblings
3. If kind != "statechart":
   a. Generate standalone codegen unit (function, struct, or class)
```

### 3.3 Common Extension Attributes

```xml
sce:type="uint8 | uint16 | uint32 | uint64 | int8 | int16 | int32 | int64 | float32 | float64 | bool | string | bytes"
sce:type="decimal(<digits>, <fraction digits>)"  <!-- a number held exactly, 1 to 38 digits: below -->
sce:type="enum:<alias>"          <!-- a value of an imported sce:kind="enum" document: §4.2 (a transform input), §4.6 (a codec entry), §4.12 (an algorithm's parameter, return or local, written type="enum:<alias>") -->
sce:direction="in | out | internal"
sce:unit="celsius | rpm | ms | percent | ..."   <!-- documentation only, no codegen effect -->
sce:default-endian="big | little | native"  <!-- document-level default, big if omitted -->
sce:length="<integer>"          <!-- codec input: expected frame length in bytes (validation hint) -->
sce:bit-offset="<integer>"      <!-- codec field: bit offset within the byte, default 0 if omitted -->
```

#### Cross-Language Type Mapping

All kind templates use this canonical mapping. It is defined once; templates reference it, never define their own.

| sce:type | C++ | Kotlin | Python | Rust | Go |
|----------|-----|--------|--------|------|----|
| `uint8` | `uint8_t` | `UByte` | `int` | `u8` | `uint8` |
| `uint16` | `uint16_t` | `UShort` | `int` | `u16` | `uint16` |
| `uint32` | `uint32_t` | `UInt` | `int` | `u32` | `uint32` |
| `uint64` | `uint64_t` | `ULong` | `int` | `u64` | `uint64` |
| `int8` | `int8_t` | `Byte` | `int` | `i8` | `int8` |
| `int16` | `int16_t` | `Short` | `int` | `i16` | `int16` |
| `int32` | `int32_t` | `Int` | `int` | `i32` | `int32` |
| `int64` | `int64_t` | `Long` | `int` | `i64` | `int64` |
| `float32` | `float` | `Float` | `float` | `f32` | `float32` |
| `float64` | `double` | `Double` | `float` | `f64` | `float64` |
| `bool` | `bool` | `Boolean` | `bool` | `bool` | `bool` |
| `string` | `std::string` | `String` | `str` | `String` | `string` |
| `bytes` | `std::vector<uint8_t>` | `ByteArray` | `bytes` | `Vec<u8>` | `[]byte` |
| `decimal(P, S)` | refused | refused | refused | `sce_forge_runtime::portable::decimal::Decimal32<P, S>`, `Decimal64` or `Decimal128` | refused |

**A decimal** (docs/adr/0162, D1 and D12). `decimal(P, S)` holds a number of at most `P` digits, `S` of them after the point, `P` from 1 to 38 and `S` from 0 to `P`, exactly: the integer of its digits, in the 4, 8 or 16 bytes `P` needs. Rust alone serves it: every other backend, C11 and Swift among them, and the Interpreter refuse a document that holds one by name. Where one may stand, its operations and its spellings are docs/SCE_ACCEPTED_SUBSET.md §2.15 and §3.4.1.

### 3.4 Expression Language

In standard W3C SCXML, `expr` attributes are evaluated at runtime by a datamodel processor. In Extended SCXML for SCE Forge, **`expr` is an AOT codegen input, not a runtime evaluation target**. The codegen parses `expr` and generates equivalent target-language code.

#### Grammar: ECMAScript Expression Subset

W3C SCXML's normative datamodel is ECMAScript (ECMA-262). SCE Forge reuses the same grammar — expressions in `expr` attributes follow **ECMAScript expression syntax** as defined in ECMA-262. The codegen parses these expressions into an **Abstract Syntax Tree (AST)** and emits equivalent target-language code via per-language emitters.

**Supported** — any ECMAScript expression that has a direct, stateless mapping to all target languages (C++/Kotlin/Rust/Go/Python):

| ECMA-262 Production | Syntax | Examples |
|---------------------|--------|---------|
| ArithmeticExpression | `+`, `-`, `*`, `/`, `%` | `raw * 0.1 - 40.0` |
| ComparisonExpression | `===`, `!==`, `<`, `>`, `<=`, `>=` | `rpm > 8000` |
| LogicalExpression | `&&`, `\|\|`, `!` | `engineStop && ignOn` |
| BitwiseExpression | `&`, `\|`, `^`, `~` | `raw & 0x0F` |
| ShiftExpression | `<<`, `>>`, `>>>` | `(raw[1] >> 4) & 0x0F` |
| ConditionalExpression | `? :` | `status === 'OK' ? 1 : 0` |
| MemberExpression | `.field`, `[index]` | `writeResult.result`, `data[0]` |
| CallExpression | `func(args)`, `obj.method(args)` | `computeKey(seed)` |
| Literal | number, string, boolean, null | `0x03`, `'STOP'`, `true` |
| GroupingExpression | `(expr)` | `(a + b) * c` |
| UnaryExpression | `-`, `+`, `!`, `~` | `-offset`, `!valid` |

**Not supported** — ECMAScript constructs that require runtime semantics and cannot be statically transpiled:

| Rejected Construct | Reason |
|-------------------|--------|
| `new`, `delete`, `typeof`, `instanceof` | Object system / runtime type info |
| Arrow functions, closures `() => {}` | Capture semantics not transpilable |
| `this`, prototype chain | Runtime object model |
| `eval`, `Function()` | Dynamic code execution |
| `async`/`await`, generators, `yield` | Concurrency model |
| Regular expression literals `/pattern/` | Engine-specific implementation |
| Template literals `` `${x}` `` | Runtime string interpolation |
| Destructuring `{a, b} = obj` | Runtime pattern matching |
| Spread/rest `...args` | Runtime collection operations |
| Optional chaining `?.`, nullish coalescing `??` | Runtime null semantics |

Rejected constructs cause a **build-time error** with the specific unsupported syntax highlighted.

**How deep an expression nests.** 256 levels at most: each parenthesis, operand of a unary operator, arm of a conditional and index is a level, and so is each operator of a chain, since `a + b + c` is a sum that holds a sum. One level more is refused as `expression/too-deep`; a longer chain is written as groups in parentheses (`docs/SCE_ACCEPTED_SUBSET.md` §3.10).

**A member's name is an IdentifierName.** The name after `.` is read as ES5 §11.2.1 reads it, an IdentifierName, which takes a reserved word too (ES5 §7.6): `Operation.delete` reads the variant `delete` of the enum `Operation` and is no `delete` operator. The words above are refused only where they stand as a construct, where an expression may begin. Each backend spells such a variant in a case or with a prefix none of its keywords takes (`Delete` in Rust and C++, `DELETE` in Kotlin and Python, `OperationDelete` in Go, `OPERATION_DELETE` in C); a variant whose spelling a backend reserves (`class` is Swift's `class`) is refused where the enum declares it, for every backend at once (docs/SCE_ACCEPTED_SUBSET.md §2.14). Conformance: `an_algorithm_reads_a_variant_a_reserved_word_names`.

**Equality convention**: `===` (strict equality) is used per ECMAScript convention. Codegen maps it to language-appropriate equality (`==` in C++/Kotlin/Go/Python/Rust). `==` (loose equality) is not permitted in Extended SCXML to avoid type coercion ambiguity. If the parser encounters `==`, it must emit a **build-time error**: `"Loose equality '==' is not permitted in Extended SCXML. Use '===' (strict equality) instead."` This avoids silent type coercion bugs and guides authors toward the correct syntax.

**Typing convention**: the same rule holds for values. An expression's value lands in a place whose type the document declares — an output, a local, a returned value, a condition, a parameter — and stands there only if it is of that kind: a `bool` is not a number, a number is not a `bool`, and a string is not a number (a string does stand as `bytes`, as the bytes of its UTF-8, held to the bound of the place, but for a parameter of a seam, whose call converts nothing between a text and a byte string and where a quoted literal alone stands for either (ADR 0170, the amendment for a call that carries a byte string and a text); `bytes` never stand as a string, since not every byte string is UTF-8 text). A number stands where another number type is declared when every backend makes the same value of it: an integer as any integer width, wrapped to it, or as a real; a real as a real of either width. Inside an algorithm body the integer contract (§3.4.1) replaces the wrap: an integer stored where a narrower integer type is declared must fit it. A real where an integer is declared is a **build-time error** (`expression/type-mismatch`), because the backends round it differently and disagree on an out-of-range value; `round(x)` or `floor(x)` says which the document means. A decimal and a real never stand for each other, and a decimal stands only where no fewer fraction digits are declared (an integer, where it has none): `quantize`, `roundingMul`, `roundingDiv` and `toDecimal` name the rounding of anything else, and a decimal literal is read from its text (docs/adr/0162; docs/SCE_ACCEPTED_SUBSET.md §3.4.1). A call passes as many arguments as its callee has parameters (`expression/argument-count-mismatch`), each held to its parameter's type the same way. An integer literal takes the type of the place it lands in, of the operand it meets, or of the parameter it is passed to, and must fit it: `300` where a `uint8` is declared is a **build-time error** (`expression/literal-out-of-range`) — a literal is the author's own value, so it is not wrapped as a computed one is. A leading minus is part of the literal: `-128` fits an `int8`. An integer operation none of whose operands has a declared type — `65536 * 65536`, `~0`, a shift of a literal (§3.4.1, "The width of a shift") — is typed the same way, by the place it lands in or the operand it meets, and its literals take that type with it: every backend writes them in it (`65536u64 * 65536u64` in Rust, `UINT64_C(65536)` in C, `65536uL` in Kotlin), where the language would otherwise compute the operation in its own default integer and overflow at 32 bits.

**String concatenation.** As in ECMAScript (ECMA-262 13.15.3), `+` is a concatenation as soon as one operand is a string, whatever the other is: `'E' + (7300 + n)` is a string, never a sum, and `(flag ? 'A' : 'B') + n` is one too. The two branches of a `? :` that are both strings (or both booleans) are of that type. An **integer** joined to a string becomes its decimal digits, with a leading `-` for a negative, the same text in every backend (C++ `std::to_string`, Kotlin `.toString()`, Rust `format!`, Go `strconv.FormatInt` / `FormatUint`, Python `str`), and a **decimal** its canonical text, as many fraction digits as its scale (docs/adr/0162, D9). Any other operand is a **build-time error** that names the construct and the operand (a floating-point value, a boolean, `null`, a byte array, a list, a record, a quantity, a value of unknown type): its text is not the same in every language, so a document writes the conversion it means. The C backend holds a string in a bounded buffer, so a `sce-static` statechart's concatenation, whose text is read where it is computed (a delay, an event name, an id, a request's source), is written into a buffer sized from what the data model declares — the capacity of a string variable, the text of a literal, the digits of an integer's type (docs/SCE_ACCEPTED_SUBSET.md §2.15); a forge kind's expression, whose string may be returned or kept, and one with an operand the model declares no size for, are refused, and the refusal says why. Before this was decided, C and C++ wrote `"E" + (7300 + n)` as written, which adds to a pointer and reads another string's bytes; Rust and Go refused it at compile time; Python raised `TypeError` at the first call; Kotlin alone concatenated. Conformance: `a_string_and_a_number_concatenate_in_every_backend` generates the document for every backend, and runs it in each whose toolchain is present.

**The normal forms of a text** (docs/adr/0149, D5; docs/adr/0188). `nfc(t)` and `nfkc(t)` answer the NFC and the NFKC of a `string` by the Unicode data `unicode/pin.toml` names; `is_nfc(t)`, `is_nfkc(t)` and `is_stabilized(t)` answer whether it is in either form, and whether none of its code points is unassigned at the pin, a noncharacter excepted. The NFC of a `string[B]` is held in `3B` bytes, a bound the Unicode Stability Policy keeps; its NFKC in `11B`, the largest growth of a text under NFKC at the pin, which `unicode/pin.toml` records as `nfkc_growth` and the pin's conformance data holds. A normal form of a text with no bound is refused. The Rust lane writes a normal form into storage of that bound through `sce-rust-regexp` and asserts, when the unit is compiled, that the runtime holds the pinned version; every other lane and the Interpreter refuse the five by name (docs/SCE_ACCEPTED_SUBSET.md §3.4.1). Amended by: ADR 0188 (D1, D2, D5 and D6).

**A member of a JSON object of no schema** (docs/adr/0163, "Amendment (2026-12-25)", A3 and A6). `member(v, 'name')` answers the canonical text of the member of that name at the first level of a value of `json_object[B, depth D, members K]`, an `optional<string[B]>`: `null` where there is none, the text `null` where its value is JSON's null. The name is a string literal, and the call never fails. A string literal compared with that text by `===` or `!==` is the canonical text of a JSON value, a string's with its quotes (`'"open"'`), or is refused, since the comparison would never hold. Two values of the type are equal by `===` exactly when they say the same thing, a number by its exact decimal value and an object whatever the order of its members, whatever the bounds of each. An `sce-static` statechart holds the type on the lanes that serve it (docs/SCE_ACCEPTED_SUBSET.md §2.15 and §3.4.1).

#### 3.4.1 Division and Remainder

ECMAScript has one number type, so `a / b` is always real division and `a % b` is always the remainder of truncated division. Extended SCXML is typed, and the result a document receives depends on where the value lands:

| Context | `a / b` | `a % b` |
|---|---|---|
| Float context (the value flows into a `float32`/`float64` output, operand or parameter) | Real division, even when both operands are integers: `7 / 2` is `3.5` | Not specified — see below |
| Integer context (both operands integer-typed, result stays integer) | **Truncated toward zero** — ECMAScript `Math.trunc(a / b)`: `-7 / 2` is `-3`, `7 / -2` is `-3` | **Sign of the dividend** — ECMAScript `%`: `-7 % 3` is `-1`, `7 % -3` is `1` |

In integer context `a === (a / b) * b + a % b` holds for every non-zero `b` on every backend.

This is what C99, C++11, Rust, Go and Kotlin compute natively for integers, so their emitters write `/` and `%`. Python's `/` is true division and its `//` and `%` round toward −∞, so the Python emitter lowers integer-context `/` and `%` explicitly; `//` alone would agree only while the operands share a sign. In float context the C family divides in floating point only when an operand is already floating, so C and C++ widen the left operand when both are integral. Conformance: `transform_int_div`, `transform_int_rem` (negative and mixed-sign cases) in `tests/forge/conformance/`.

**Not yet specified**: `%` on floating operands (Go's `%` does not accept them and C/C++ need `fmod`).

**Single-precision reals.** A `float32` is a binary32, and an operation on one is rounded to binary32 where it is made. The operation is made at the precision of the place its value lands: a single for a `float32` slot, a double for a `float64` one (a narrower operand widened first, which is exact), and, where no real is expected, the width of the wider operand, a literal taking its partner's. A `float32` that crosses a boundary — a wire `<param>`, a saved state — is the `float64` it widens to, exactly. A payload field a schema declares `float32` is the binary32 nearest the number the payload carries: a JSON number is a double wherever it is read, so it is rounded once from that double, and a number past the largest single does not fit the field and is refused, as an integer past its width is. Backends with a single of their own (C, C++, Kotlin, Rust, Go) compute it natively and the emitters write the literal as one (`0.2f`); Python and ECMAScript hold every real in a double, so the generator writes the rounding (`sce_algorithm.to_f32`, `Math.fround`) around each operand and result made as a single. The literal is written as a single for every kind (a forge procedure's `voltage >= 11.5` is `11.5f` in C, C++ and Kotlin), and the rounding for Python and ECMAScript is applied to every kind too: a Python module that rounds names the runtime that does (`import sce_forge_runtime.algorithm as sce_algorithm`), added once where the module is complete. `static_real32` holds a `datamodel="sce-static"` document to it on every engine (docs/SCE_ACCEPTED_SUBSET.md §2.15, "A 32-bit real"), and the conformance fixtures `transform_single_sum` and `algorithm_single_sum` hold a forge kind's expression to it in the six languages' harnesses — `16777216 + 1` is `16777216`, where a double makes `16777217` — and the algorithm, which the Interpreter runs lowered, there as well.

**The integer arithmetic contract.** The result of an integer `/` or `%` by zero, a signed `MIN / -1`, an overflow of `+`, `-`, `*` or unary `-` past the declared width, and an integer stored where a narrower integer type is declared — a local, a record field, a list element, the returned value or a call's argument — that the narrower type cannot hold, a read `xs[i]` whose index is below 0 or not below the collection's length, and a shift by a count below 0 ("The width of a shift" below), are not values: the backends do not agree on them (C/C++ leave them undefined, Rust panics in debug builds, Go and Kotlin wrap or throw, Python's integers do not overflow), so no backend may produce one. A failure is an abrupt completion: it has no value, the expression around it evaluates nothing after it, a statement it stops has no effect, and nothing stands in for it in the language, since no type has a zero (docs/adr/0099). An algorithm either proves that none of its integer operations can reach them, or says that it can fail:

```xml
<sce:signature>
  <sce:param name="prev" type="uint32"/>
  <sce:return type="uint32" may-fail="true"/>
</sce:signature>
```

`may-fail` is an `xs:boolean` on the signature's `<sce:return>`, refused on a body's `<sce:return>` (the signature is the one place a caller reads). The page renders it as a trailing clause: `algorithm tick(prev: uint32) -> uint32 may-fail`. A `may-fail` algorithm checks every integer operation the analysis below does not prove and hands a failure to its caller in place of a value, through the target's own failure channel.

The proof is an interval analysis over the body: each integer value's range, narrowed by the conditions that guard it, with loops widened to their declared type and re-narrowed by their conditions. `a && b` judges `b` only where `a` held and `a || b` only where it did not, and `x & m` with either side non-negative lies between 0 and that side, and `x >> c` with both non-negative between the least `x` shifted by the most `c` and the most `x` shifted by the least (the high word of a `uint64` length, `bits >> 32`, fits a `uint32`). **An index** is proven when its range is at least 0 and it is known below its collection's length: a build-time array's declared length bounds it by range alone (`CRC16_TABLE[crc & 0xFF]`); any other length, by the bounds on differences the analysis keeps beside the ranges, `x - y <= c` for `x` and `y` each 0, a name or the length of a text, a `bytes` or a `list<T>` (a zone, kept closed as each bound is added; docs/adr/0187, D5 and its amendment of 2026-12-07). A comparison whose sides are each a name, a length or a literal, plus a constant, adds its bound where it holds and its negation's where it fails, written either way round: `i < len(a)` proves `a[i]`; `len(frame) > 1`, `1 < len(frame)` or `len(frame) >= 2` proves `frame[1]` in the branch it guards, and so does an early return under `len(frame) < 2` past it; `i + 1 < len(a)` proves `a[i + 1]`; `a && b` holds where both held, `a || b` fails where both failed, `!` swaps the two, and `len(a) !== 0` makes `len(a)` at least 1. Bounds chain: `n = len(data)` then `q < n` holds `q` below the length, `k < q` with `q <= len(data)` holds `k` below it, `len(a) === len(b)` carries an index below one length to the other, and `t - 16` is below a length `t` is at most; `len(xs) > k` proves `xs[k]`, not `xs[k + 1]`. A store of a name plus a constant (`q = q + 1`) moves the bounds on it, and any other store ends them, and with them whatever was proven of a place inside the stored value (`kept.value` of an optional `kept`, a field of a record); an append of one element moves the buffer's length by one, so a schedule that appends `w[t]` each round reads `w[t - 16]` proven; any other append ends the bounds above the length, a buffer declared again holds 0, and a map written in place, by a statement or by a call it is handed to, forgets its length and every key a guard showed it held. Past a guard, `len(x)` itself is read at the bound the guard proves, so `len(frame) - 2` under `len(frame) >= 2` cannot overflow. A conditional `c ? a : b` is judged branch by branch, each under the narrowing its side of `c` gives — so `y >= 0 ? y : y - 399` subtracts from a negative `y` alone — and its value is the union of the two. A quotient by a divisor of one sign keeps the bound its operands give it (`x / 400` of an `int32` stays within `int32 / 400`). A divisor excluded from zero by a `!== 0` guard is known non-zero. One fact is contractual rather than derived — **the length contract**: `len(x)` is at most `2^32 − 1` on every backend, so an index held below a length by `i < len(a)` steps safely in `uint32`.

A `may-fail` algorithm checks every integer `+ - * / %` and unary `-` it computes that the analysis does not prove, at the operation's own width — so `op - 7` on a `uint8` fails before its value widens into an `int32` local — and every store of an integer whose type can hold a value the place's type cannot (an `int64` into an `int32`, any signed value into an unsigned place) and whose value the analysis does not prove fits, which fails `overflow` when the value does not fit. **What the analysis proves keeps its proven form** whether or not the algorithm declares `may-fail`: an operation, an index read, a store or a shift's count proven in a `may-fail` body is written as it is in a body that declares none (Rust through the forge runtime's `algorithm::proven`, every other backend as its operator, its index or its conversion), since it cannot fail and a check of it would never fire. A Rust index read is the one exception (amended 2026-12-09): a `may-fail` body reads every index, proven or not, through the checked `algorithm::at` and `at_ref`, whose test of the bound is the one the proven read makes, so that a broken proof is the caller's `out-of-range` and never a stop of the program. `may-fail` changes only what an operation the analysis cannot prove answers: a failure handed to the caller, where a body that declares none is refused. Held by `sce-build/tests/a_may_fail_algorithm_keeps_what_the_analysis_proves.rs`. A store whose type fits the place (a `uint8` into an `int32`) is never checked, and a literal that does not fit is a build-time error, as everywhere. In an algorithm that does not declare `may-fail` the analysis must prove each such store fits — the range, not the type, decides, so `(days % 7 + 11) % 7` stores into a `uint8` from an `int64`. An operation in float context (the table above) divides as reals and is not checked. The failures have one name on every backend: `overflow` (a signed `MIN / -1` or `MIN % -1` included), `divide-by-zero`, `capacity-exceeded` for a buffer append past its capacity, for a text stored in a local past the bound of the local's type ("A text local is held to its bound", below) and for a text returned past the bound of the return's, the one failure an algorithm answers without declaring `may-fail` (§4.12, "A text an algorithm returns"), `precondition` for an input outside the algorithm's domain, and `out-of-range` for an index read below 0 or not below its collection's length — which a `may-fail` body checks on every read the analysis does not prove inside it, so no backend reads past the end, panics, or (Python) reads a negative index from the end — and for a shift by a count below 0, which a `may-fail` body checks wherever neither the count's type nor the analysis proves it at least 0, and for a code point appended to a text buffer that is no Unicode scalar value (§4.12, "text-buffer-build"). A call of a codec the algorithm imports that fails is `codec`, on the backends that lower the call (§4.12, "A call of a codec"): the failure carries the codec's own. A text made a regular expression by `regexp(t)` that is no I-Regexp is `invalid-regexp`, and one whose automaton has more states than the build's `regexp_nfa_states` is `regexp-too-large` (docs/adr/0149, D3), on the backends that lower the call.

**Preconditions.** `<sce:require cond="..."/>` is a statement of a `may-fail` algorithm's body: the body goes on only where `cond` holds, and fails `precondition` where it does not — so an input the algorithm has no answer for (a month 13, a 2026-02-29) is refused rather than answered with a value that reads as one. `cond` is computed as an `<sce:if>`'s is, a failure in it returned first. After it the analysis knows `cond`, as it knows an `<sce:if>`'s in the branch it guards: `<sce:require cond="month >= 1 &amp;&amp; month <= 12"/>` bounds `month` for every statement below it. Only a `may-fail` algorithm has a failure to hand its caller, so a precondition anywhere else is refused (`algorithm/require-without-may-fail`), and a build-time fold refuses one as it refuses a call. The standard documents `sce:std/time/days_in_month.scxml` and `days_from_civil.scxml` are its first users.

**A text local is held to its bound.** A local of `string[N]`, `optional<string[N]>` or `optional<bytes[N]>` holds at most `N` bytes, and the proofs read it so: `len(held)` of a `string[16]` fits a `uint8`, and a call it is handed to is judged by 16. So each value put in one whole, by its `init` or by an `<sce:assign>`, is proven within the bound or held to it when the body runs. The analysis proves it from the bound of what the value reads (a parameter, another local, a field of a record, an element of a list of texts, the return of a call), from a literal's length in UTF-8 bytes, and from a guard on the length (`len(tag) <= 16`, whatever bound `tag` states or none), and through a conditional, each arm read where its test took it, through `??`, and through a concatenation, whose operands add. A value it does not prove fails `capacity-exceeded` in an algorithm that declares `may-fail`, on every backend and in the Interpreter, counted as `len` counts it: right after the store, or, where the local is held in place and has no room past its bound (C++, docs/adr/0086, section 16.12), at the store itself, and is refused in one that does not (`algorithm/value-past-bound`, naming the value, the local, its bound and the most bytes the value can hold). An optional text or byte string an algorithm **returns** is read by every caller at the return's bound, and no backend checks it: a value returned there is proven within the bound or refused whatever the algorithm declares, and a `may-fail` algorithm that cannot prove one stores it in a local of the return's type, which holds it, and returns that. Everything else a body holds text or bytes in has a rule of its own: a `string[N]` or `bytes[N]` buffer and a list that of its appends (§4.12), a `regexp[N]` the call `regexp(t)` that makes it, and a record's text field that of the text written to it (§4.12, "Records"). Held by `sce-build/tests/a_text_local_is_held_to_its_bound_where_the_body_stores_it.rs`; conformance: `algorithm_text_local`.

| Backend | Failure channel |
|---|---|
| Rust | `Result<T, sce_forge_runtime::algorithm::AlgorithmError>`; each operation is `sce_forge_runtime::algorithm::<op>::<width>(…)?` |
| Kotlin | `com.sce.forge.runtime.AlgorithmResult<T>` (`Ok(value)` / `Failed(error)`); each operation is a `SceChecked.<op>(…)` overload for its width, which throws `AlgorithmFailure`, caught at the function's own boundary so the caller only ever reads a value. An append past the bound of a list, a byte string or a text throws `capacity-exceeded` through `SceChecked.roomFor`, `addAll`, `addText` or `addCodePoint`, as on every backend (§4.12) |
| C++ | `SCE::Forge::AlgorithmResult<T>` (`ok()` / `value()` / `error()`), no exceptions. Each operation is `SCE::Forge::Checked::<op><width>(sce_failure_, …)`, which records a failure in the body's `AlgorithmFailure` and yields 0 without executing anything the language leaves undefined; every statement is followed by a return of a recorded failure, and every `if` / `while` condition is computed before the branch it decides. An append to a list or a byte buffer past its bound records `capacity-exceeded` through `SCE::Forge::Checked::append`, `appendAll`, `appendText` or `appendCodePoint`, as on Rust and C11 (§4.12), and a text stored past the bound of its place through `SCE::Forge::Checked::assign`, where it is stored |
| C11 | The function answers `bool`, whether it wrote its value, and takes the caller's `sce_forge_algorithm_failure_t *` last, in which it records why it did not (`sce_forge_algorithm_error_t`); the value is written through the `T *SCE_RESTRICT sce_out_` the caller hands it after the arguments, which no argument overlaps (`SCE_RESTRICT` is `restrict` in C and `__restrict` in C++, `sce/portability.h`), or into the caller's destination for a list, a byte string or a text, whose failure is `SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED` when an append overflows or a text returned whole holds more than its bound (docs/adr/0175, D11; docs/adr/0184, D1). A call that answers `false` leaves the place as its caller handed it: the value is computed and its failure read before the place takes it, and a record, a union or an optional record returned whole by an expression that can fail is refused, since no local holds one on its way. The whole call of an algorithm that returns one hands the call that place, so an argument of the call that can fail is computed first, into a local of its parameter's type, and its failure read before the call is made; what the call can fail of after that is the callee's own failure, which leaves the place as it was handed too. Each operation is `sce_forge_checked_<op>_<i|u><bits>(&sce_failure_, …)`, recorded and returned as on C++ |
| Go | `(value, error)` through named results `(sceValue T, sceErr error)`; the error is an `algorithm.Error` whose `Error()` is the contract name. Each operation is `scealgorithm.<Op><Int|Uint><bits>(&sceFailure, …)`, recorded and returned as on C++, and never a panic — a Go integer division by zero panics, so it is refused before it runs |
| Python | Raises `sce_forge_runtime.algorithm.AlgorithmFailure` (its `error.contract_name` names the failure) in place of a value — the exception is Python's failure channel, and it reaches the caller by itself. Each operation is `sce_algorithm.<I\|U><bits>.<op>(…)`, which computes exactly and holds the result to its width: Python's integers never overflow, so without it an `int32` would silently become a wider number |
| Swift | A function `throws(AlgorithmError)` (`SceForgeRuntime`), whose `contractName` names the failure. Each operation is `(try Checked.<op>(…))`, generic in the width it is called at, which throws in place of a value, as Rust's `?` returns; a short-circuit whose right operand can fail is the runtime's `Checked.and`, `Checked.or` or `Checked.coalesce`, which keep the failure's type. Nothing is recorded and no value of any type stands where an operation failed (docs/adr/0099) |

The backends fall in two families (docs/adr/0099, section 2). Rust, Swift, Kotlin, Python and the Interpreter carry a failure in the language's own effect (`?`, `try`, `throw`, `raise`), and no value exists where it happened. C11, C++ and Go have no failure channel in an expression they can use, so they pass the failure as state: a recorded failure checked after each operation that can record one, beside a value that is the language's own default of the type (`{0}`, `T{}`, Go's zero value), never one the generator names, computed into a local and never committed.

A backend lowers `may-fail` in the commit that teaches it the checked lowering; until then it refuses the algorithm (`generate/unsupported-feature`), because an unchecked body behind a signature that promises a failure is the silent disagreement this contract exists to remove. **Calls.** An algorithm that declares `may-fail` itself may call one, in an expression or with `<sce:call>`: the call's value is the callee's, and the callee's failure becomes the caller's, unrenamed, before the next statement runs — through the same channel as its own checked arithmetic (Rust `?`; C++ `SCE::Forge::Checked::take(sce_failure_, …)`; C11 the callee header's `<symbol>_take(&sce_failure_, …)` for a number, a `bool` or a value of an enum, and the call itself, handed the place its statement names, for a record, an optional record or a union (docs/adr/0175, D11); Go `scealgorithm.Take[T](&sceFailure)(…)`; Kotlin `SceChecked.take(…)`, thrown to the caller's own boundary; Python the exception itself; Swift `(try <callee>(…))`). A condition that calls one is computed before the branch it decides. A `datamodel="sce-static"` statechart receives failures too, as `error.execution` in place of the statement or condition they stopped (SCE Accepted Subset §2.15), so it may call one and checks its own integer operations the same way, but for an operation the build proves cannot fail when every value it reads holds any value of its declared type, which it prints as a body that declares no `may-fail` prints a proven one and which raises nothing (docs/adr/0133). Everywhere else — an algorithm that does not declare `may-fail`, any other statechart, another kind — the call is refused where it is written: nothing there could pass the failure on, and no guard of the caller's can bound what another algorithm does. A `list<T>` algorithm is called by a host, and by another algorithm's body on the backends that hand a list across (§4.12, "Where a list crosses"); a record algorithm is called by a host or another algorithm's body (§4.12), `may-fail` or not. Conformance: `algorithm_checked_arith`, `algorithm_checked_call`, `algorithm_checked_index`, `algorithm_checked_narrow`, `algorithm_shift_count_checked`, `algorithm_text_local`, `algorithm_hlc_tick` and `algorithm_weekly_expand` in `tests/forge/conformance/`, whose cases may name a failure (`"fails"`) in place of a value.

**Enforced.** An algorithm that does not declare `may-fail` is refused at the first integer operation the analysis cannot prove safe (`algorithm/undeclared-integer-failure`, placed at the operation as written), once, before any backend renders — so every backend and `check` refuse the same documents. Two repairs are right and the record proposes neither: declare `may-fail`, or guard the operation so a condition bounds it (`<sce:if cond="prev < 4294967295">` around `prev + 1`). The analysis reads guards on the values an operation computes from — a loop condition bounds its counter inside the body and, narrowed back after widening, after the loop too — but not relations between two values: `q - p` under `q >= p` is not proven, and `algorithm_cobs_encode` counts its run instead of subtracting for that reason. A body with an expression the validator refuses (an undeclared name, a literal its type cannot hold) is not judged; that expression's own refusal is the one reported. An algorithm that returns `bytes` and does not declare `may-fail` is refused the same way, once, at the first append the analysis does not prove within its buffer's bound, once its integer operations are proven (`algorithm/append-past-capacity`; byte-buffer-build, §4.12), and so is any algorithm that does not declare `may-fail` at the first append to a list it does not prove within the list's bound, whatever it returns, the bound being part of the list's type ("Bounded list", §4.12). Last, a text, or an optional text or byte string, stored whole in a place whose bound the analysis does not prove it within is refused at the value as written (`algorithm/value-past-bound`, "A text local is held to its bound", above), an optional value a `may-fail` algorithm returns among them.

**A proven operation in Rust.** Rust prints each integer operation and index read the analysis proved, in an algorithm that does not declare `may-fail`, through `sce_forge_runtime::algorithm::proven` (`add`, `sub`, `mul`, `div`, `rem`, `neg`, each in the module of its width as `proven::u32::add(q, 1)`; `at` and `at_ref` for a read, the index read as an `i128`, `proven::at(&xs, i as i128)`; `shl` and `shr` for a shift by a count that is not a literal and that the analysis proved below the width, the count as the `u32` number of places, as `proven::i32::shl(s, n as u32)`) rather than as the operator or the index it stands for, so the crate a generated file is compiled in holds no operator and no index of its own: a crate that denies `clippy::arithmetic_side_effects` and `clippy::indexing_slicing` with the rest of `sce_build::rust_lint_policy::PANIC_FREE_LINTS` compiles the file with no `allow`. An operation that is checked is the function of the same name in `algorithm::checked` (`checked::u32::add(sum, bonus)?`, `checked::u8::narrow(n as i128)?`, `checked::at(&data, i as i128)?`). Each is one monomorphic `const fn` for each width, so an algorithm evaluated at build calls the same function a call at run time does ("Evaluated at build" in section 4.12; docs/adr/0231, D2). Each function computes what the operator does, so nothing changes meaning: an arithmetic one is the operator itself, which a build that checks overflow checks as it did, and a read panics past the end as the index did, from one cold site in the runtime for every read. Either is reached only where the proof is wrong. That stop is the answer of a body that has no failure to return: a `may-fail` body reads no index through `proven` (above), so a crate whose every algorithm that reads an index declares `may-fail` holds no stop for a read. Such a file names the runtime (`// Runtime: sce_forge_runtime`). The other backends print the operator. `a_rust_algorithm_is_clean_under_the_panic_free_lints` holds every Rust algorithm golden to those lints. A shift whose count is not proven below the width is printed as the standard library's total shift ("The width of a shift" below), which holds no operator either.

**At build time.** A `<sce:const>` folded at build time follows the same contract, with the values it actually meets rather than a proof: each expression of the fold is typed as the emitters type it, an integer operation that overflows its width or divides as the contract forbids refuses the build (`algorithm/const-integer-failure`, on the `<sce:const>` row, naming the operation and the operands it met — `i * 2` at `128 * 2`), and a value is stored in a local, an element or the iter variable only if its type holds it. A build-time value has no caller to hand a failure to, so `may-fail` does not apply to it. Bitwise operations and shifts wrap at their width, which is what a CRC table's shifted-out bits rely on; a shift by a count at or past the width folds to its reduced exact result, and one by a count below 0 refuses the build (`algorithm/const-integer-failure`, `1 << (i - 1)` at `1 << -1`). Conformance: `algorithm_const_integer_failure`.

**The width of a shift.** Bitwise operations, and shifts by a count at least 0, never fail, here or at runtime, and wrap at their width. The width of `&`, `|` and `^` is their operands' joined type. The width of `<<`, `>>` and `>>>` is the type of the left operand alone: the count says how far to shift, an integer of any width, and does not widen what it shifts, as it does not in any backend's own shift; every backend writes the count at its own type (Kotlin, whose shifts take an `Int`, as an `Int`). A literal left operand has no width of its own, so the shift takes the type of the place it is stored into or of the operand it meets, as an operation of literals does (§3.4, "Typing convention"): `prev | (1 << m)` with a `uint64` `prev` and a `uint8` `m` shifts a `uint64` 1, written `1u64 << m` in Rust, `UINT64_C(1) << m` in C, `std::uint64_t{1} << m` in C++, `uint64(1) << m` in Go, `1uL shl m.toInt()` in Kotlin and `UInt64(1) << m` in Swift, and reduced to 64 bits in Python. A shift of an operand narrower than 32 bits wraps at that width too, whatever the place it lands in: C, C++ and Kotlin make it in a 32-bit integer, so the generator converts it back to its type where it is made (`(uint8_t)(x << 4)`, `(x.toInt() shl 4).toUByte()`), makes a signed one in the unsigned type of its width (`(int16_t)((uint16_t)(h) << 8)`: a left shift of a negative value is undefined in C and C++), and converts a `~` of a narrow operand back the same way. Python writes each reduction as one parenthesised operand, so it binds as one value under `>>`, `+` or a comparison. A shift of a literal, or a `~` of one, that nothing gives a width — compared with another literal, an index, a real — is a **build-time error** (`expression/type-mismatch`, at the operand that has no type), since its value depends on the width it would otherwise be guessed at. A shift's value at the width W of its left operand is its exact result reduced to W, as every wrapping operation of this section is. For a count n at least 0, `x << n` is x * 2^n reduced to W, so a count at or past W gives 0; `x >> n` is the floor of x / 2^n, so a count at or past W gives 0 for a non-negative x and -1 for a negative signed one; `x >>> n` is the floor of u / 2^n for u the W-bit unsigned pattern of x, so a count at or past W gives 0. These never fail, and every backend gives the same value. A count below 0 has no exact result and is not a value: it fails `out-of-range` and belongs to the integer arithmetic contract above. An algorithm that does not declare `may-fail` proves every shift's count at least 0 — a count of an unsigned type by its type, a signed one by a guard the analysis reads — or is refused at the shift (`algorithm/undeclared-integer-failure`, "`x << k` can shift by a count below 0 (int32)"); a `may-fail` algorithm checks every count neither its type nor the analysis proves at least 0 and fails through its backend's failure channel; a build-time fold refuses it; a `datamodel="sce-static"` statechart raises `error.execution` for it. Outside those bodies — a transform and the other kinds that have no failure channel (§6.5) — a count below 0 is the caller's to rule out, as a divisor of 0 is there: the generator prints the total shift without a check, so its value is not specified (C, C++, Rust and Kotlin shift by more than the width, Go panics, Python raises, Swift shifts the other way). Why this rule: the section already defines a wrapping operation as its exact result reduced to its width; Go, Swift and Python compute exactly this natively, and the Interpreter's library (`$SceStatic.<type>.shl`, `shr`, `ushr`) already did; defining the value keeps the promise that a shift never fails, and only the count that has no exact result fails. A count the build knows is at least 0 and below W — a literal, or one the analysis proved — is printed as the language's own operator, with the conversions above; but a `>>>` of a signed value, which no C-family, Rust, Go or Python operator shifts logically. Every other shift is printed as the language's total shift: the operator itself in Go and Swift, whose shifts are total already, and Python's `>>`; `checked_shl` and `checked_shr` of the standard library in Rust; the forge runtime's `Wrapping::shl`, `shr` and `ushr` in C++, `sce_forge_wrapping_shl_<width>` and the rest in C, `SceWrapping.shl` in Kotlin and `sce_algorithm.<width>.wrapping_shl` and `wrapping_ushr` in Python — and, where a count below 0 is checked, the runtime's checked shift beside the other checked helpers (`sce_forge_runtime::algorithm::shl`, `SCE::Forge::Checked::shl`, `sce_forge_checked_shl_<width>`, `scealgorithm.Shl<Width>`, `SceChecked.shl`, `sce_algorithm.<width>.shl`, `Checked.shl`). Read from the emitters on 2026-11-23, before this rule: a count at or past the width was undefined in C and C++, panicked in a Rust debug build and was taken modulo the width in a release one and in Kotlin, and was the exact result in Go, Swift, Python and the Interpreter. Read from the emitters on 2026-11-19, before the rule on the left operand's width: the shift took the count's type, so `prev | (1 << m)` shifted a `uint8` in Python and the Interpreter, which lost the bit from `m = 8`; a 32-bit integer in Rust, C, C++ and Kotlin, which set the wrong bits from `m = 31` and panicked in a Rust debug build from `m = 32`; and in Swift `UInt64(1 << m)`, a literal its type checker typed. Go alone shifted a `uint64`, by Go's own rule for an untyped constant. Conformance: `algorithm_literal_shift` (`|`, `^`, `&`, `~` and `>>` over a literal, and a shift of literals alone), `algorithm_literal_arith` (`+`, `-` and `*` of operations of literals, checked, and a reduced shift under `>>` and `+`) `algorithm_narrow_shift` (a `uint8` and an `int16` shifted and complemented into an `int64`, and shifted back right before they are stored), `algorithm_shift_count` (a `uint8`, `int16`, `uint32`, `int32`, `uint64` and `int64` shifted by a `uint8` count one below, at and past each width, `>>` of a negative value past the width giving -1 and `>>>` past it 0, and a shift a guard proves below the width) and `algorithm_shift_count_checked` (a `may-fail` algorithm whose `int32` count below 0 fails `out-of-range`).

**A decimal** (docs/adr/0162, D3 to D5) keeps the same contract over the integer of its digits, on Rust. `+`, `-` and `*` are exact, and one whose result may have more than 38 digits is checked, and fails `overflow`; so does a store into a place of fewer integer digits. `quantize`, `roundingMul` and `roundingDiv` round once, as their mode names, and are checked the same way where their result may have more than 38 digits; `roundingDiv` by zero fails `divide-by-zero`, and `toDecimal` of a NaN or an infinity `precondition`. What the types or the analysis prove is not checked, and an algorithm that declares no `may-fail` is refused at the first of these neither proves (`algorithm/undeclared-integer-failure`). `/` and `%` are refused on a decimal (`expression/decimal-rounding-undeclared`), since the document has not said how they round.

#### 3.4.2 Wrapping, saturating, max and min operations

`+ - *` and unary `-` are the checked operations of §3.4.1: their result is the mathematical integer, and one past the declared width is not a value. A document that means arithmetic modulo the width (a tick counter that wraps, a hash) or held to its bounds (a level, a remaining time) names that rule at the operation, with eight names of the expression vocabulary (docs/adr/0063):

| Name | Value, for `T` of width `W` holding `[m, M]` |
|---|---|
| `wrappingAdd(a, b)`, `wrappingSub(a, b)`, `wrappingMul(a, b)`, `wrappingNeg(a)` | the exact result `e` reduced modulo 2^W into `[m, M]`: the `r` with `r ≡ e (mod 2^W)` (two's complement for a signed `T`) |
| `saturatingAdd(a, b)`, `saturatingSub(a, b)`, `saturatingMul(a, b)`, `saturatingNeg(a)` | `max(m, min(M, e))` |

Each is total: it never fails, in a `may-fail` body or anywhere else, so an algorithm built from them returns a plain value (`wrappingSub(now, last) >= timeout` is a `bool` on every backend). Its operands are evaluated as written, so `wrappingAdd(a + 1, b)` checks `a + 1` by §3.4.1 and wraps the sum. Division and remainder have no such form: `a / 0` has no exact result to reduce, so it would still fail.

**Typing.** The operation's type `T` is its operands' one type: two operands of declared types have the same width and signedness, a literal operand takes the other's type and must fit it (`wrappingAdd(u, -1)` on an unsigned `u` is `expression/literal-out-of-range`; write `wrappingSub(u, 1)`), and an operation whose operands are literals alone has no width, which is its modulus, so it is refused. A real, a decimal, a `bool`, a string, a byte string, an enum, a record, a list, a quantity or an optional value not proven present is not an operand. `saturatingNeg` takes a signed `T`, since of an unsigned value it is always 0. A wrong number of operands is `expression/argument-count-mismatch` at the name; every other refusal is `expression/type-mismatch` at the operand. The rules are judged once, before any backend renders.

**Proof and fold.** The interval analysis of §3.4.1 gives each a transfer that is exact where it can be: a saturating value is its operands' exact range clamped to `T`, and a wrapping value is the exact range moved by one multiple of 2^W when the whole range lies in one window, and the whole type otherwise. `saturatingSub(x, 200) + 200` on a `uint8` is therefore proven, and `wrappingSub(x, 10) - 246` is proven only where a guard keeps `x <= 3`. A `<sce:const>` folds each to its definition, so a table can be built from wrapping products (`wrappingMul(i, 2654435761)`). Saturation does not associate, so no pass reorders a chain of them.

**Lowering.** Rust writes the standard library's own operation (`u32::wrapping_sub(a, b)`, a `const fn`); every other backend calls the forge runtime's function for the width, named beside its checked one (C11 `sce_forge_wrapping_sub_u32`, C++ `SCE::Forge::Wrapping::sub`, Go `scealgorithm.WrappingSubUint32`, Kotlin `SceWrapping.sub`, Python `sce_algorithm.U32.wrapping_sub`, Swift `Wrapping.sub`, the Interpreter `$SceStatic.U32.wrappingSub`, and `Saturating` / `saturating` for the other rule), because C promotes narrow types to `int` and leaves a signed overflow undefined, Kotlin computes narrow types in `Int`, and Python's integers do not overflow.

**`max` and `min`** (amended 2026-11-29). Two more names of the vocabulary, `max(a, b)` and `min(a, b)`, are the greater and the lesser of two values of one integer type `T`. The order of `T` is total, so each is defined on every pair, its value is one of its operands, it never leaves `T` and no rule brings it there; it never fails, in a `may-fail` body or anywhere else, and each operand is evaluated once, as written. A remaining time held at least 1 is `max(saturatingSub(timeout_ms, spent_ms), 1)`, a `uint32` where both are. The typing is the operations' above: `T` is the operands' one declared type and a literal takes it and must fit it; two declared types (a `uint8` and a `uint32`, an `int32` and a `uint32`) and an operand that is not an integer are `expression/type-mismatch` at the operand, naming the other type; operands that are literals alone have no type to be compared in and are refused the same way; a wrong number of operands is `expression/argument-count-mismatch` at the name. The interval analysis gives each the image of its operands' ranges, corner by corner (`[max(lo_a, lo_b), max(hi_a, hi_b)]`, and the same for `min`), which is exact, so `max(saturatingSub(t, s), 1) - 1` is proven; a `<sce:const>` folds each to its definition. Each backend writes the language's own operation where it has one of one type, and the forge runtime's elsewhere: Rust `u32::max(a, b)` (`Ord::max` at the operation's type, a call, so a crate under the panic-free lints reads no operator), Go's `max` and `min` (go1.21; every generated module states a later `go` line), Python's `max` and `min`, Kotlin `kotlin.comparisons.maxOf` and `minOf`, Swift `Swift.max` and `Swift.min`, C++ `SCE::Forge::Lattice::max<std::uint32_t>(a, b)` (`std::max` at the one type, in the integer header every template that holds an expression already includes off the text), C11 `sce_forge_lattice_max_u32(a, b)` (a function per width: no C11 expression evaluates each operand once and names the greater, and a macro evaluates the one it chooses twice), and the Interpreter `$SceStatic.U32.max(a, b)`, which compares exactly, since a 64-bit value past the safe integers is a BigInt that `Math.max` refuses. A local an author names `max` or `min` is spelled off the builtin where the backend calls one (Go, Python). No formal model reads them: the document model of docs/adr/0115 refuses a `sce-static` document, the only statechart that provides the vocabulary. Conformance: `algorithm_lattice_u8` to `algorithm_lattice_i64` (each type's bounds, their neighbours and the values whose order turns over at the other signedness) and `algorithm_remaining_wait` in `tests/forge/conformance/`.

#### Transpiler Architecture

The expression transpiler uses a proper **AST-based pipeline**, not regex string replacement. This is necessary because target languages have different operator precedence rules — naive text substitution produces incorrect code for complex expressions.

```
Source text ("(raw >> 4) & 0x0F")
  │
  ├── Tokenize    → [Ident("raw"), Shr, Number("4"), Amp, Number("0x0F")]
  ├── Parse       → Binary(BitAnd, Binary(Shr, Ident("raw"), 4), 0x0F)
  │                  (recursive descent, ECMAScript precedence)
  └── Emit        → per-language code with correct parenthesization
        ├── C++:    raw >> 4 & 0x0F     (>> > & in C++, no parens needed)
        ├── Kotlin: raw shr 4 and 0x0F  (shr = and in Kotlin, left-assoc OK)
        ├── Rust:   raw >> 4 & 0x0F
        └── Python: raw >> 4 & 0x0F
```

**Operator precedence** (highest to lowest, matching ECMA-262):

| Level | Operators | ECMAScript |
|-------|-----------|------------|
| 12 | `- + ! ~` (prefix) | Unary |
| 11 | `* / %` | Multiplicative |
| 10 | `+ -` | Additive |
| 9 | `<< >> >>>` | Shift |
| 8 | `< > <= >=` | Relational |
| 7 | `=== !==` | Equality |
| 6 | `&` | Bitwise AND |
| 5 | `^` | Bitwise XOR |
| 4 | `\|` | Bitwise OR |
| 3 | `&&` | Logical AND |
| 2 | `\|\|` | Logical OR |
| 1 | `? :` | Conditional |

**Per-language precedence handling**: Each target language has its own precedence function. The emitter adds parentheses wherever the target language would parse the expression differently from the AST's intended semantics.

| Language | Precedence difference from ECMAScript | Emitter behavior |
|----------|---------------------------------------|------------------|
| C++, Rust, Go | None — same relative ordering | Uses ECMAScript precedence directly |
| Kotlin | Bitwise ops (`and`, `or`, `xor`, `shl`, `shr`) are infix functions sharing **one** precedence level, higher than comparison | Inserts parens for right-child infix with equal precedence |
| Python | Bitwise ops have **higher** precedence than comparison (opposite of ECMAScript for `&` vs `==`) | Inserts parens around comparison children of bitwise parents |

This ensures that `a & (b === c)` (ECMAScript semantics: equality before bitwise AND) generates correct code in all languages, even where the target would otherwise parse it differently.

#### Kind Reference Resolution

An inline declaration produces a sibling artifact with the standalone kind's
API. The host imports that artifact and calls its functions or codec methods.
The declaration does not currently register its id with the statechart's
script engine. Expressions such as `securityResponse.decode(_event.data)`
therefore require a separate host binding; automatic guard/action lowering
for these names remains a separate integration requirement.

#### External Function References

Function calls that do not match any `<data>` id (e.g., `computeKey(seed)`) are treated as **user-provided functions**. Codegen generates a forward declaration; the user supplies the implementation.

```cpp
// Generated: forward declaration
extern std::vector<uint8_t> computeKey(const std::vector<uint8_t>& seed);

// User provides: implementation
std::vector<uint8_t> computeKey(const std::vector<uint8_t>& seed) {
    // application-specific key derivation
}
```

#### AOT-Only Constraint

**Extended SCXML kinds (`sce:kind` != "statechart") are AOT-only** — they are not supported by the Interpreter engine. Only the standard statechart kind runs on both Interpreter and AOT.

### 3.5 Namespace URI

The namespace URI `http://sce.dev/ext` is the unified SCE extension namespace, shared with SCE Mesh. Both SCE Forge (kind system) and SCE Mesh (distributed runtime) use the same `sce:` prefix and URI. A permanent URI will be assigned if the extension is proposed as a formal standard. Implementations must match on the URI string, not resolve it as a URL.

### 3.6 Extension Attribute Classification

The `sce:` namespace contains attributes from two distinct subsystems. Each attribute has a clear owner that determines when and how it is processed:

| Attribute | Owner | Processing Time | Purpose |
|-----------|-------|----------------|---------|
| `sce:kind` | SCE Forge | Build-time (codegen) | Selects generation template |
| `sce:type`, `sce:direction` | SCE Forge | Build-time (codegen) | Type mapping, I/O direction |
| `sce:byte`, `sce:bit-offset`, `sce:bit-size` | SCE Forge | Build-time (codegen) | Codec field layout |
| `sce:service`, `sce:subfunc`, `sce:addr`, `sce:payload` | SCE Forge | Build-time (codegen) | Procedure `<send>` hints |
| `sce:unit`, `sce:default-endian` | SCE Forge | Build-time (codegen) | Documentation, endianness |
| `sce:range-min`, `sce:range-max` | SCE Forge | Build-time (codegen) | Validator range bounds |
| `sce:max-delta`, `sce:sample-interval` | SCE Forge | Build-time (codegen) | Validator rate-of-change |
| `sce:plausibility` | SCE Forge | Build-time (codegen) | Validator cross-field check |
| `sce:filter`, `sce:window`, `sce:alpha` | SCE Forge | Build-time (codegen) | Filter type and parameters |
| `sce:trust` | SCE Forge | Build-time (codegen) | A text-template text hole: trusted, or untrusted and fenced (docs/adr/0087) |
| `sce:interpolation`, `sce:out-of-bounds` | SCE Forge | Build-time (codegen) | Interpolation method |
| `sce:axis-{id}` | SCE Forge | Build-time (codegen) | Interpolation axis points |
| `<sce:period>`, `<sce:fire-event>` (bodies); `<sce:reset-on event>`, `<sce:cancel-on state-exit>` | SCE Forge | Build-time (codegen) | Timer schedule and lifecycle (§4.10 — elements, not attributes) |
| `sce:monitor`, `sce:enter`, `sce:leave` | SCE Forge | Build-time (codegen) | Observer threshold |
| `sce:event-domain` | SCE Forge | Build-time (codegen) | Observer cross-file event namespace (§4.11) |
| `sce:on-enter`, `sce:on-leave` | SCE Forge | Build-time (codegen) | Observer threshold callback names |
| `sce:qos` | SCE Mesh | Runtime (transport) | Delivery guarantee |
| `sce:deadline` | SCE Mesh | Runtime (transport) | Maximum delivery latency |
| `sce:priority` | SCE Mesh | Runtime (transport) | Scheduling priority |

**Rule**: A single `<send>` element may carry attributes from both owners. SCE Forge processes its attributes at build time to generate the send logic. SCE Mesh processes its attributes at runtime to select transport QoS. Neither subsystem reads the other's attributes.

```xml
<!-- Both Forge and Mesh attributes on the same <send> -->
<send sce:service="SecurityAccess" sce:subfunc="0x01"
      sce:qos="reliable" sce:deadline="5ms"/>
<!--   ^^^^^^^ Forge (codegen)  ^^^^^^^ Mesh (runtime) -->
```

### 3.7 Type parameters

Decided by [ADR 0166](docs/adr/0166-a-document-may-take-types-and-bounds-as-parameters-checked-once-under-their-classes-and-each-import-generates-the-document-its-arguments-make.md) (D1 to D10), which is the reference; this section states the rules a document is held to. Built so far: the grammar, the declarations, the arguments and the command line's flags (step 2 of the record's order of work), with `kind-not-parametric`, `unknown-parameter`, `parameter-unused`, `algorithm-param-contract`, `argument-missing`, `argument-unknown` and `argument-flag-in-a-set`; the check once of D4 (step 3); and the elaboration of D5 (step 4), which reads an import of a generic given every argument as the instance they make, with `argument-cycle` and `instance-breaks-its-generic`. Until step 5 generates the unit of an instance, that unit is refused by name where it would be generated (`generate/unsupported-feature`). ADR 0192 is built beside it: a bound written as an expression of the bound parameters (below), and the bound an algorithm's parameter states of what it takes (§4.12).

**Who declares.** A document declares its parameters as the first children of its `<scxml>` root, before its imports. Four kinds take them, those whose every slot is of the one type grammar (ADR 0086 §1) and that keep no state between two calls: `algorithm`, `event-schema`, `union` and a `codec` of `sce:encoding="cbor"`. Every other kind, a statechart and a `view` among them, refuses a declaration (`type-param/kind-not-parametric`).

| Element | Declares | Used as |
|---|---|---|
| `<sce:type-param name="E" of="key entry"/>` | a type, ranging over the bounded types that hold every class `of=` names (every type where `of` is absent) | `$E` wherever the grammar takes a type |
| `<sce:bound-param name="N" min="1"/>` | a bound of at least `min` (1 where absent) and at most 2^32-1 | `[$N]`, `[J..$N]` with `J <= min`, an expression of the bound parameters (`[(4 * $N + 2) / 3]`), and `_x.limits.$N` |
| `<sce:algorithm-param name="before">` holding a `<sce:signature>` | an algorithm of that signature; an `algorithm` document's alone, and it carries no contract (`type-param/algorithm-param-contract`) | called by its name, as an imported algorithm's alias is |

Each name is unique among the document's parameters, and each parameter is named by some slot, type or call of its document (`type-param/parameter-unused`); an algorithm parameter is named too by the type of a map or a set that takes it as its order (docs/adr/0207, D1). A `$P` that names no parameter of the document, or one of another sort, is `type-param/unknown-parameter`. The sigil keeps a parameter apart from a scalar keyword, an alias and a limit name, and the template expander reads `{$name}` alone, so `$E` is no template token.

**A bound may be an expression of the bound parameters** (ADR 0192, D1): `string[(4 * $N + 2) / 3]` is the base64url text of `N` bytes, wherever the generic writes a type and in an `<sce:bound-arg bound>` it passes its own import. The grammar is `term { "+" term }`, a term `factor { ("*" | "/") factor }`, a factor a natural, `$name` or a parenthesised expression; `/` rounds down and divides by a positive natural written in digits, and there is no subtraction and no limit name, so every expression is non-decreasing in each parameter. A lower count stands only beside a number, a limit or one parameter alone, and a divisor of any other form is refused at the type (`validation/attribute-rule-violated`). An expression in a document that declares no bound parameter is `bound-expr/no-parameter`, one that names no parameter is a number written as one (`bound-expr/constant`), and one that names a parameter the document does not declare is `type-param/unknown-parameter`. An expression is held in its normal form, a sum of products sorted with their coefficients, which is how it is compared, printed, carried by the forge-AST and named in an instance's identity. The check once decides two bounds by their forms (D2): a value fits a place where the forms are equal, where the place's is the value's plus a natural, or where the value is a number at most the place's least value; anything else it is asked to decide is `bound-expr/not-comparable` (`(2 * $N) / 2` and `$N` are one function of two forms), and a bound argument is held to its parameter's `min` by its least value. An instance writes each expression as its value at its arguments, computed in 64-bit unsigned arithmetic (D4); a value of 0 or past 2^32 - 1 is no bound, and the instance is refused as a number, `bound-expr/value-out-of-range`, on the generic's line.

**The classes** a type parameter's `of=` names are a closed list, each a structural predicate the build decides of every type, so an argument holds a class in one way and every class is coherent. An unknown class is `validation/invalid-attribute`.

| Class | Holds of | Grants in the generic | Implies |
|---|---|---|---|
| `present` | a type that is not an `optional` at its top | `optional<$T>` | |
| `wire` | a type that holds no map and no set at any depth | an event schema's field, a CBOR entry, a type inside another type of an algorithm's slot | |
| `key` | an integer, `bool`, an enum, a bounded text, or a flat record of these | `===` and `!==` with ADR 0108 D1's equality; a map's key, a set's element | `present`, `wire` |
| `entry` | a fixed-width number, `bool`, an enum or a bounded text | a field of a record an algorithm names | `present`, `wire` |
| `scalar` | a fixed-width number, `bool` or an enum | a local initialised or assigned whole; the element of a list an algorithm holds | `entry`, `fixed` |
| `fixed` | a fixed-width number, `bool`, an enum, a record or a union | a view of `$T` stands where a value of `$T` stands | `present`, `wire` |
| `record` | a record type, an instance of a parametric schema included | a union's case; the element of a list of records an algorithm holds | `fixed` |
| `product` | a record type, an instance of a parametric schema included | its fields, read by `<sce:fields>` and given by `<sce:build>` (ADR 0209, D2 and D4) | `record` |
| `cbor` | a type that holds no map and no set at any depth | to be imported a CBOR codec at | `wire` |
| `integer` | the eight integer types | the integer operations and literals; `_x.types.$W.bits`, `.min`, `.max` | `key`, `scalar` |
| `unsigned` | `uint8` to `uint64` | as `integer` | `integer` |
| `signed` | `int8` to `int64` | as `integer` | `integer` |
| `float` | `float32` and `float64` | the operations and literals of a float; `_x.types.$W.bits` | `scalar` |

Nothing else is granted: a value of a parameter's type is reached only through a class it holds, an algorithm parameter whose signature names its type, or a CBOR codec imported under `cbor`. A value a body returns where its signature returns `$T` needs one of `fixed`, `entry` or `key`: an algorithm returns a byte string or a list only as the buffer its body builds (§4.12), a body builds none of `$T`, and each of the three says `$T` is neither at its top.

**A record's fields** are decided by [ADR 0209](docs/adr/0209-a-generic-walks-the-fields-of-a-record-its-parameter-names-branches-on-each-fields-type-by-arms-judged-apart-and-each-instance-is-the-statements-its-record-makes.md). `product` is `record`'s predicate under a grant of another kind: a generic over `record` moves a record and cannot tell its fields, and one over `product` computes from them, by the static statements below. A static statement is one an instance decides and no lane meets: an instance of a generic that holds one is the statements its record makes ("An instance writes the statements its record makes", below), which each lane lowers as it lowers the same statements written by hand.

```xml
<sce:fields of="value" item="f" field-type="F">
  <sce:shape of="$F">
    <sce:when type="$W">
      <sce:type-param name="W" of="unsigned"/>
      <sce:assign target="total" expr="total + _x.types.$W.bits / 8"/>
    </sce:when>
    <sce:when type="bool">
      <sce:assign target="total" expr="total + 1"/>
    </sce:when>
    <sce:when type="list&lt;$E&gt;">
      <sce:type-param name="E" of="product"/>
      <sce:import kind="algorithm" src="record_size.scxml" as="elementSize">
        <sce:type-arg name="R" type="$E"/>
      </sce:import>
      <sce:foreach item="e" in="f">
        <sce:var name="size" type="uint64" init="elementSize(e)"/>
        <sce:assign target="total" expr="total + size"/>
      </sce:foreach>
    </sce:when>
  </sce:shape>
</sce:fields>
```

| Element | Stands | Holds |
|---|---|---|
| `<sce:fields of item field-type>`, a walk | in an algorithm's body at any depth of the ordinary statements, and in no other static statement | statements, and shapes over its field type; at least one statement |
| `<sce:shape of="$F">` | in the body of a walk outside every arm, or as the one child of a build | `<sce:when>` arms and nothing else; at least one |
| `<sce:when type="PATTERN">`, an arm | in a shape | its variables (`<sce:type-param>`, `<sce:bound-param>`), then its imports, then its statements |
| `<sce:build name type="$R" field-type>` | in an algorithm's body, and in no other static statement | one shape and nothing else |
| `<sce:give expr>` | at the top level of an arm of a build's shape | nothing |

A rule of form broken is `validation/attribute-rule-violated` at the element that breaks it, with the rule; a child a shape does not take is `validation/unexpected-child-element`, and a walk or a shape that holds nothing `validation/empty-collection`.

- **A walk reads a view.** `of` names a parameter of the signature declared `$R`, `R` a type parameter of the document that holds `product`; a local, a field and an expression are no subject. `item` names the field's value and `field-type` its type; each is declared once in the document, among its values and among its parameters. The item is read only inside an arm of a shape over the walk's field type, where its type is known, and the field type stands only as the `of` of such a shape.
- **A shape chooses the arm whose pattern the field's type has.** `of` is the field type of the walk or the build the shape stands in. An arm's variables are its own: declared as its first children, each new to the document and each written in the arm's pattern, and named by the arm's statements and imports as a document names its parameters (a use in another arm is `type-param/unknown-parameter`). An arm declares no algorithm parameter.
- **A pattern** is a type of the one grammar written over the arm's variables: `$W`, a scalar keyword, a decimal, `string`, `bytes`, `optional<P>`, `list<P>`. A bracket is absent, which takes any bound, or a number, or one bound variable of the arm alone (`[$B]`); it states no lower count and no expression. A pattern names no document (a record, a union or an enum is taken by a variable whose classes it holds), no parameter of the document, no map and no set.
- **An arm's imports** follow its declarations and pass arguments written in the arm's variables and the document's parameters; this is how a field's type becomes a type argument, the same generic at `$E` for a nested record among them. An arm's alias is none of the document's (`validation/duplicate-id`), and an arm's import holds no `<sce:variant-dispatch>` and no `<sce:flag-bind>`.
- **Coherence.** No type has the patterns of two arms of one shape (`type-param/shape-arms-overlap`, at the second arm, the first a related site). It is decided by the patterns alone: a variable stands for the forms its classes admit (`unsigned` the four unsigned widths, `product` a record, no class every form), two patterns of one constructor overlap where their parts do, and a bound overlaps another unless both are numbers and differ. There is no order among arms and no arm of last resort.
- **A build makes a record by its fields.** `type` is `$R`, `R` of `product`, and `name` is declared once in the document. Each arm of its shape holds exactly one `<sce:give expr>`, at the arm's top level, so every field is given exactly once by the shape of the statement. Inside the build `name` is not read; after it `name` is a value of `$R`.

**Checked form by form.** A generic that holds a static statement is checked once as its forms are: the skeleton, the document with every shape left out, and one form per arm, the arm's statements in place with its variables and imports among the document's, the walk's item a parameter of the pattern's type (one that states the bound of a list or an optional value read as of any length, as a parameter reads its argument, §4.12) that states no bound of its own, since it stands for a field whose bound the record's schema states and each instance is judged at (`algorithm/param-unbounded` holds the signature a call is held to, where the generic itself is read), a give a local of the pattern's type, and a build's record a parameter of `$R`. Each form is read and judged as a generic is and keeps every node on its row, so a refusal of a form is the generic's, on the generic's line: `type-param/class-not-held` for an operation no class of the arm's variable grants, `type-param/argument-outside-class` for an argument an arm's import passes, where the generic's imports are read. A parameter is used where any form names it (`type-param/parameter-unused` is judged of the whole document). A parameter a walk reads or a build gives meets neither condition of data independence (ADR 0166, D7).

**An instance writes the statements its record makes** (ADR 0209, D6). Where an instance of a generic that holds a static statement is made, the schema of the record each walked or built parameter is given is read, and each walk and each build is written, on its row, as its body once for each field in the order the schema declares them: each shape as the statements of the one arm the field's type has, under what the arm's variables stand for (`_x.types.$W.bits` at a `uint32` field is `32`, `$E` at `list<record:Item>[4]` the record `Item`, a bound variable the number the field states); the walk's item as the read of the field (`value.id`); each local and each loop's item and key the copy declares under a prefix of the copy's own (`walk0_0_3_text_rest`: the walk's place in the document, then the field's in the schema), so no two copies share a name; and a build's `<sce:give>` as a local of the field's type, the record built from those locals by one `<sce:set>` for each field after the last. A pattern's absent bracket takes a field of any bound; a number takes a field that states that number, and `[$B]` one that states any, each only where the field states no lower count and no open bound. Each document a field's type names is imported by the instance from its identity, as an argument's document is, and an arm's import is the instance's, written once: the copies that import one document at the same arguments share one import. Every node of the generic keeps its row, and what the instance holds is the base language, so a lane lowers it or refuses it by the name it has for the same statements in a written document (a record that holds a list is an algorithm's parameter on Rust alone, §4.12).

- **Totality.** A field whose type has the pattern of no arm refuses the instance: `type-param/field-shape-unmatched`, at the shape, naming the generic, the record, the field, its type and the patterns the arms take, reached from the import. The refusal is the instance's own and keeps its code (it is not `type-param/instance-breaks-its-generic`): the generic is right about every type its arms name, and the record is the importer's.
- **The instances end** (D8). An arm's import of the document that holds it passes each type parameter one parameter or one variable of the arm alone (`type="$E"`), or a type that names neither, and each bound parameter one alone or a number: an argument that wraps a name (`list<$E>`, `$N + 1`) is `validation/attribute-rule-violated` at the import. No other import of an arm names a document that reaches the generic again, through imports of documents or of arms (`validation/cross-kind-circular-dependency`, naming the documents on the way). Both are held where an instance is made, of every arm, whichever arms the record takes. An instance that imports itself, its generic at its own arguments, is refused where it is made by the same code. An instance that imports another instance of its generic is another document: the walk of a document's imports takes each import an instance adds by the identity of the document it names, and every other import by its file.

Held by `sce-build/tests/a_generic_walks_the_fields_of_a_record_its_parameter_names.rs`, which also compiles the Rust units of a writer, a counter and a reader of a record's bytes (`sce-build/tests/fixtures/field_walk/`), each at its record, and holds what they answer to a model of the bytes.

**An import passes the arguments.**

```xml
<sce:import kind="algorithm" src="orset_union.scxml" as="tagsUnion">
  <sce:type-arg name="E" type="string[tag_text=32]"/>
  <sce:bound-arg name="N" bound="tags_max=256"/>
</sce:import>
```

Every parameter has exactly one argument at every import, written in the importer's names (its aliases, its named limits, and its own parameters where it is generic): `<sce:type-arg name type>`, `<sce:bound-arg name bound>` (a number, a named limit, a bound parameter, or an expression of the importer's bound parameters) and `<sce:algorithm-arg name ref>` (the alias of an imported algorithm, or an algorithm parameter). A parameter without an argument is `type-param/argument-missing`; an argument that names no parameter, or any argument on an import of a document that declares none, is `type-param/argument-unknown`; an argument outside its parameter's classes, a bound below its `min` and an algorithm whose signature does not fit are `type-param/argument-outside-class`; arguments of one document's imports that name one another's aliases in a cycle are `type-param/argument-cycle`. An argument is never inferred and has no default, and is given at an import, never in a type (`record:Entry<uint64>` is no type).

**An instance is its generic and its arguments**, each argument canonical (a record, a union and an enum by its document's identity, a bound by its number): two imports at equal canonical arguments name one type and one unit, and an instance fits only an instance of the same generic at equal arguments. An instance of a parametric schema is a record and no event's schema (`type-param/instance-as-event`); in a saved state it is named by its family's event and its arguments (`merge.orset_entry<string[32]>`), and a revision of a generic keeps its parameters (`type-param/revision-changes-parameters`) and adds a field whose type holds a parameter only where a reader takes its default without a literal (`type-param/added-field-without-default`).

**Checked once, generated per instance.** A generic is checked where it is read, its parameters abstract, a rule met at a parameter only where its classes entail the rule's condition (`type-param/class-not-held`), a numeric class at each of its members. Each instance is then made by substituting its arguments into the generic's tree, judged again by every check a written document is, and generated as that written document on every backend and the Interpreter, with no type erased and no type at run time; an instance refused by a rule the check once covers is `type-param/instance-breaks-its-generic`. A generic alone generates nothing (`type-param/uninstantiated`); `--type-arg NAME=TYPE`, `--bound-arg NAME=BOUND` and `--algorithm-arg NAME=DOCUMENT` bind the root document's parameters, and are refused in a set (`type-param/argument-flag-in-a-set`). An instance's unit is named by the generic's name and an injective encoding of its arguments; two that agree in their significant initial characters after shortening are `type-param/instance-name-collision`.

---

## 4. Kind Specifications

### 4.1 statechart (Existing)

The existing W3C SCXML statechart. No changes to current codegen.

```xml
<scxml sce:kind="statechart" initial="defaultSession">
  <!-- datamodel omitted for brevity; engineStop and ignOn are <data> elements of type bool -->
  <state id="defaultSession">
    <transition event="SID_0x10_0x02"
                cond="engineStop &amp;&amp; ignOn"
                target="programmingSession"/>
    <transition event="SID_0x10_0x03"
                target="extendedSession"/>
  </state>
  <state id="programmingSession">...</state>
  <state id="extendedSession">...</state>
</scxml>
```

**Codegen**: Existing state machine class generation (unchanged).

### 4.2 transform

Mathematical formula. Input → computation → output. Every output is a
pure function; the one way a transform remembers anything is
`previous(x)`, below, and even then the memory is kept beside the
functions, not inside them.

```xml
<scxml sce:kind="transform">
  <datamodel>
    <data id="raw" sce:type="uint16" sce:direction="in"/>
    <data id="temperature" sce:type="float64" sce:direction="out"
          expr="raw * 0.1 - 40.0" sce:unit="celsius"/>
  </datamodel>
</scxml>
```

**Codegen** (C++):
```cpp
inline double computeTemperature(uint16_t raw) {
    return raw * 0.1 - 40.0;
}
```

**Codegen** (Rust):
```rust
#[inline]
pub fn compute_temperature(raw: u16) -> f64 {
    raw as f64 * 0.1 - 40.0
}
```

**An enum-typed input.** An input may be `sce:type="enum:<alias>"`, where `<alias>` is the `as` of an
`<sce:import kind="enum" src="…"/>` of the document. An expression names a variant as
`<alias>.<variant>`, and the generated function takes the generated enum type, so a comparison reads
as the variant's name and not as its number. The caller passes a value of the enum type.

```xml
<scxml sce:kind="transform">
  <sce:import kind="enum" src="detail_set.scxml" as="Detail"/>
  <datamodel>
    <data id="detailSet" sce:type="enum:Detail" sce:direction="in"/>
    <data id="variant" sce:type="int64" sce:direction="out"
          expr="detailSet === Detail.AUTO ? 1 : detailSet === Detail.SELECT2 ? 2 : 0"/>
  </datamodel>
</scxml>
```

**Codegen** (C++):
```cpp
inline int64_t computeVariant(SCE::Generated::DetailSet::DetailSet detailSet) {
    return detailSet == SCE::Generated::DetailSet::DetailSet::AUTO      ? 1
           : detailSet == SCE::Generated::DetailSet::DetailSet::SELECT2 ? 2
                                                                        : 0;
}
```

**`previous(x)` — the value of a field one activation ago.** `x` is an
input or output of the same document, and it must declare `sce:initial`,
which is what `previous(x)` reads on the first activation. A read through
`previous()` is not a dependency, so `count = previous(count) + step` is
legal where `count = count + step` is a cycle:

```xml
<scxml sce:kind="transform">
  <datamodel>
    <data id="step" sce:type="int32" sce:direction="in"/>
    <data id="count" sce:type="int32" sce:direction="out" sce:initial="0"
          expr="previous(count) + step"/>
  </datamodel>
</scxml>
```

Each output function takes the kept value as one more parameter, and a
**holder** keeps it between activations: `update` computes every output
from this activation's inputs and the kept values, and only then replaces
each kept value.

**Codegen** (C++):
```cpp
inline int32_t computeCount(int32_t step, int32_t previous_count) {
    return previous_count + step;
}

struct CounterOutputs {
    int32_t count;
};

class Counter {
public:
    Counter() {
        reset();
    }

    void reset() {
        previous_count_ = 0;
    }

    CounterOutputs update(int32_t step) {
        const int32_t count = computeCount(step, previous_count_);
        previous_count_ = count;
        return CounterOutputs{count};
    }

private:
    int32_t previous_count_{};
};
```

The holder's names on every backend, and the cells no backend lowers yet,
are in [SCE_ACCEPTED_SUBSET.md §3.4.1](docs/SCE_ACCEPTED_SUBSET.md).

### 4.3 lookup

Discrete value mapping. Enumerated input → enumerated output. A `sce:default` attribute specifies the fallback when input matches no entry. If `sce:default` is omitted, the first `<sce:entry>`'s value is used as the default (in the example below, `"STOP"` from key `0x00`). Codegen emits a comment documenting the implicit default to make the behavior visible in generated code.

**Dual-strategy codegen.** sce-build selects between two code-generation strategies based on the declared output type:

| Strategy | Trigger | Output shape | Runtime helper |
|----------|---------|--------------|----------------|
| **Enum dispatch** | `sce:type="string"` output | Generated enum + `switch`/`when`/`match` mapping key → enum variant | None — fully inlined |
| **Parallel arrays** | Numeric output (`uint*`/`int*`/`float*`) | `const KEYS[N]` + `const VALUES[N]` literals, linear search | `sce_forge_runtime::lookup::lookup<K,V,N>` helper |

The enum path is used when the output values are symbolic (state names, status codes, etc.) — the generated enum gives callers type-safe access. The parallel-array path is used when output values are numeric magnitudes that would not benefit from enumeration (e.g. a unit-scale lookup returning `f64` metres-per-unit).

**`on_miss` policy.** The conformance manifest declares an orthogonal miss-handling policy, implemented in every per-language fragment:

- **`on_miss = "error"`** — generated function returns the language's optional type (`Option<V>`, `std::optional<V>`, `optional.Of[V]` of the Go forge runtime's `optional` package, `V?`, `Optional[V]`). Fixtures must hit a key on every input (happy-path only). Callers are expected to `.unwrap()` / `.expect()` / `?: error()` at the call site.
- **`on_miss = "default"`** — generated function returns the raw value with a fallback supplied by `sce:default`. Fixtures may include miss inputs that exercise the fallback path.

Policy selection is independent of output type, so the four combinations (`string|numeric` × `error|default`) are all valid codegen targets.

**Keyed and answering by an enum.** The input and the output may each be `enum:<alias>`, a value of
an imported enum document. The table then names each key and value, and `sce:default`, by the
variant's declared name — never by the number it declares — and each backend writes the variant's
own reference into the table the numeric strategy builds, so a table and the enum cannot disagree.
A name the enum does not declare is refused where the lookup is generated, naming the entry
(docs/adr/0051):

```xml
<scxml sce:kind="lookup" name="weight_of">
  <sce:import kind="enum" src="status.scxml" as="Status"/>
  <sce:import kind="enum" src="level.scxml" as="Level"/>
  <datamodel>
    <data id="status" sce:type="enum:Status" sce:direction="in"/>
    <data id="weight" sce:type="enum:Level" sce:direction="out"/>
    <data id="mapping" sce:on-miss="error">
      <sce:entry key="open" value="light"/>
      <sce:entry key="held" value="heavy"/>
    </data>
  </datamodel>
</scxml>
```

```xml
<scxml sce:kind="lookup">
  <datamodel>
    <data id="engSta" sce:type="uint8" sce:direction="in"/>
    <data id="status" sce:type="string" sce:direction="out"/>
    <data id="mapping" sce:default="STOP">
      <sce:entry key="0x00" value="STOP"/>
      <sce:entry key="0x01" value="STOP"/>
      <sce:entry key="0x02" value="STOP"/>
      <sce:entry key="0x03" value="RUNNING"/>
      <sce:entry key="0x07" value="FAULT"/>
    </data>
  </datamodel>
</scxml>
```

**Codegen** (C++):
```cpp
enum class EngineStatus { STOP, RUNNING, FAULT };

inline EngineStatus lookupEngineStatus(uint8_t engSta) {
    switch (engSta) {
        case 0x00: case 0x01: case 0x02: return EngineStatus::STOP;
        case 0x03: return EngineStatus::RUNNING;
        case 0x07: return EngineStatus::FAULT;
        default:   return EngineStatus::STOP;
    }
}
```

**Codegen** (Kotlin):
```kotlin
enum class EngineStatus { STOP, RUNNING, FAULT }

fun lookupEngineStatus(engSta: UByte): EngineStatus = when (engSta.toInt()) {
    0x00, 0x01, 0x02 -> EngineStatus.STOP
    0x03 -> EngineStatus.RUNNING
    0x07 -> EngineStatus.FAULT
    else -> EngineStatus.STOP
}
```

**Codegen** (Rust):
```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EngineStatus { Stop, Running, Fault }

#[inline]
pub fn lookup_engine_status(eng_sta: u8) -> EngineStatus {
    match eng_sta {
        0x00..=0x02 => EngineStatus::Stop,
        0x03 => EngineStatus::Running,
        0x07 => EngineStatus::Fault,
        _ => EngineStatus::Stop,
    }
}
```

Language mapping conventions: C++ uses PascalCase enums + camelCase functions, Kotlin uses PascalCase enums + camelCase functions, Rust uses PascalCase enums + snake_case functions. These conventions are consistent across all kinds.

**Range pattern optimization**: Codegen may collapse consecutive keys with the same value into range patterns (e.g., Rust `0x00..=0x02`). This optimization is only applied when keys are numerically consecutive with no gaps. Non-consecutive keys (e.g., `0x00`, `0x02` without `0x01`) must remain as individual match arms to avoid unintended matching.

### 4.4 condition

Named boolean guard expression, reusable across multiple transitions. Supports both **standalone** (shared across statecharts) and **inline** (within a single statechart) usage. For simple single-use guards, inline is preferred; for guards shared by multiple statecharts, standalone avoids duplication.

**Standalone** (shared across statecharts):
```xml
<scxml sce:kind="condition">
  <datamodel>
    <data id="engineStatus" sce:type="string" sce:direction="in"/>
    <data id="ignition" sce:type="bool" sce:direction="in"/>
    <data id="canEnterProgramming" sce:type="bool" sce:direction="out"
          expr="engineStatus === 'STOP' &amp;&amp; ignition === true"/>
  </datamodel>
</scxml>
```

**Inline** (within a statechart's `<datamodel>`):
```xml
<data id="canEnterProgramming" sce:kind="condition">
  <datamodel>
    <data id="engineStatus" sce:type="string" sce:direction="in"/>
    <data id="ignition" sce:type="bool" sce:direction="in"/>
    <data id="allowed" sce:type="bool" sce:direction="out"
          expr="engineStatus === 'STOP' &amp;&amp; ignition === true"/>
  </datamodel>
</data>
```

This emits a condition sibling named `<machine>_canEnterProgramming`.
The host supplies its inputs through the generated condition API. Using
`canEnterProgramming` directly as a transition guard is not an automatic
binding; see **Kind Reference Resolution** above.

### 4.5 procedure

**Domain attributes**: `sce:service` and `sce:subfunc` on `<send>` are codegen hints — sce-build maps them to method calls on the runtime's `DiagClient` interface (e.g., `client.send(ecuAddr, SecurityAccess{0x01})`). They are opaque strings to the SCXML parser; their interpretation is defined by the codegen template.

**Send operands**: `sce:payload` is **bytes** — a codec's `encode_to_vec()`, or a `bytes` field. Every runtime types the service request's payload as a wire blob, and a scalar has no payload meaning without an endianness and a width, which is the decision a codec makes. A payload naming a declared field that is not `bytes` is refused as `validation/send-operand-type`, on the attribute's own line; an expression whose type the parse cannot establish is left to the generator. `sce:addr` is an **integer**, sent in decimal, or a **string**, sent as written — the service request's address is text in every runtime, and those are the two types all six backends spell alike (a boolean is `True` in Python and `1` through C++'s `std::to_string`; a float takes each language's own digits). The generator decides the form once, from the expression's type, and refuses an address of any other type, or of a type the document does not establish, with the same code on the attribute's line.

**Note**: procedure uses `<state>` elements internally but is semantically **run-to-completion** — it always reaches a `<final>` state and holds no persistent state across invocations. This distinguishes it from statechart, which is long-lived and driven by external events.

Sequential procedure with branching, retry, and error handling.

```xml
<scxml sce:kind="procedure" initial="sendTesterPresent">
  <datamodel>
    <data id="ecuAddr" sce:type="uint32" sce:direction="in"/>
    <data id="seed" sce:type="bytes" sce:direction="internal"/>
    <data id="maxRetries" expr="3" sce:type="int32" sce:direction="internal"/>
    <data id="retryCount" expr="0" sce:type="int32" sce:direction="internal"/>
  </datamodel>

  <state id="sendTesterPresent">
    <onentry>
      <send sce:service="TesterPresent" sce:addr="ecuAddr"/>
    </onentry>
    <transition event="ok" target="requestSeed"/>
    <transition event="fail" target="error"/>
  </state>

  <state id="requestSeed">
    <onentry>
      <send sce:service="SecurityAccess" sce:subfunc="0x01"/>
    </onentry>
    <transition event="ok" target="sendKey">
      <assign location="seed" expr="_event.data"/>
    </transition>
    <transition event="fail" target="retry"/>
  </state>

  <state id="sendKey">
    <onentry>
      <send sce:service="SecurityAccess" sce:subfunc="0x02"
            sce:payload="computeKey(seed)"/>
    </onentry>
    <transition event="ok" target="done"/>
    <transition event="fail" target="retry"/>
  </state>

  <state id="retry">
    <transition cond="retryCount &lt; maxRetries" target="requestSeed">
      <assign location="retryCount" expr="retryCount + 1"/>
    </transition>
    <transition cond="retryCount &gt;= maxRetries" target="error"/>
  </state>

  <final id="done">
    <donedata><param name="result" expr="'success'"/></donedata>
  </final>
  <final id="error">
    <donedata><param name="result" expr="'failure'"/></donedata>
  </final>
</scxml>
```

**Codegen**: procedure produces **two outputs** to support both `<invoke>` and direct invocation:

**Primary output** — state machine class (compatible with W3C `<invoke>`):
```cpp
// securityAccess_sm.h — invocable as child state machine
class SecurityAccessSM : public SCE::StateMachine {
    uint32_t v_ecu_addr;
    std::vector<uint8_t> v_seed;
    int v_retry_count = 0;
    static constexpr int MAX_RETRIES = 3;

    void onEvent(const Event& e) override {
        switch (state_) {
        case State::SendTesterPresent:
            // ... state machine transitions matching SCXML ...
        }
    }
public:
    enum class FinalResult { SUCCESS, FAILURE };
    // Result accessible after reaching <final>
};
```

**Convenience wrapper** — synchronous run-to-completion function:
```cpp
// securityAccess.h — for direct invocation without <invoke>
inline SecurityAccessSM::FinalResult
executeSecurityAccess(DiagClient& client, uint32_t ecuAddr) {
    SecurityAccessSM sm{ecuAddr};
    return sm.runToCompletion(client);  // blocks until <final> reached
}
```

The state machine class is the canonical output. The wrapper is a thin convenience layer. When invoked via `<invoke type="scxml">`, the runtime uses the state machine class directly.

`runToCompletion()` is a method on `ProcedureStateMachine`, a standalone base class/trait provided in each language's forge runtime package. It creates an internal event loop, drives the state machine until a `<final>` state is reached, and returns the result. This is a **blocking call** intended for test harnesses, CLI tools, and non-real-time contexts. In RTOS/embedded environments, use `<invoke>` instead — the procedure runs as an async child state machine with no blocking.

`ProcedureStateMachine` is separate from the W3C statechart engine (`StaticExecutionEngine` / `StateMachineEngine`). It is a lightweight execution loop for run-to-completion procedures only. Generated code extends this base class (Kotlin/Python) or implements the `ProcedurePolicy` trait/interface (Rust/Go), providing the state-specific logic as abstract method implementations.

**L1 vs L2 codegen.** sce-build generates procedure code at two levels, chosen per fixture:

| Level | Template | When selected | Generated shape |
|-------|----------|---------------|-----------------|
| **L1** (guard-only) | `procedure.{lang}.jinja2` | Pure linear/diamond flow with boolean guards and no `<send>` actions | Monolithic `execute(args…) -> ProcedureResult { completed, final_state }` free function — no engine, no event loop, straight-line dispatch on guard expressions |
| **L2** (event-driven) | `procedure_l2.{lang}.jinja2` | Procedure uses `<send>` to issue service calls and transitions on matching events | Full state-machine class that integrates with `StaticExecutionEngine` (C++) / `ProcedureStateMachine` (Kotlin/Python) / `ProcedurePolicy` trait (Rust) / interface (Go) and drives service handlers through a shared event loop |

L1 is used by `procedure_linear`, `procedure_diamond`, and `procedure_startup_check` conformance fixtures; L2 is used by `procedure_security_access` and `procedure_with_sends` goldens. The choice is made by the parser based on whether the procedure contains `<send>` or `_event`-dependent transitions — users do not select it explicitly. Both levels produce an identical call-site contract: `execute(args…) -> ProcedureResult`.

**Cross-language runtime packages.** `ProcedureStateMachine`, `ProcedureServiceHandler`, and the service-result types are shipped as part of each language's `sce_forge_runtime` package (see §2.1). Every language matches the same public surface:

- **C++**: `sce/forge/ProcedureStateMachine.h` + `ProcedureServiceTypes.h` (header-only, `INTERFACE` library)
- **Rust**: `sce_forge_runtime::procedure::{ProcedureStateMachine, ProcedurePolicy}` (trait-based)
- **Kotlin**: `com.sce.forge.runtime.procedure.ProcedureStateMachine` (abstract class in `commonMain`)
- **Go**: `github.com/newmassrael/sce-forge-runtime/procedure` (interface-based)
- **Python**: `sce_forge_runtime.procedure` (ABC)

### 4.6 codec

Byte-level encode/decode. Bit position, size, endianness.

**Element syntax rule**: Standalone codec (document-level `sce:kind="codec"`) defines fields as `<data>` elements with `sce:byte`/`sce:bit-size` attributes. Inline codec (within a statechart's `<datamodel>`) defines fields as `<sce:field>` child elements under the parent `<data>` element. This distinction is mandatory — using `<sce:field>` in standalone or `<data>` in inline is an error.

**Endianness**: default is `big` (automotive CAN/UDS convention). Override per-field with `sce:endian="little"` or per-document with `sce:default-endian="little"` on the `<scxml>` root.

**`sce:bit-size` values**: a number of bits, from 1 to the width of the field's type, whole bytes (`8`, `16`,
`24`) or not (`3`, `12`; where they lie is below), or one of:

| Value | Meaning | Required attributes |
|-------|---------|-------------------|
| `tail` | Remaining bytes from `sce:byte` to end of frame | `sce:max-size` (the most bytes the field holds) |
| `length-ref` | Size determined by another field's value | `sce:length-field="<field-id>"`, `sce:max-size` (the most bytes the field holds) |
| `vle` | The canonical Zenoh ZInt (`uint16`, `uint32`, `uint64`), matching `zenoh` / `zenoh-pico` | none |
| `quic-varint` | The QUIC variable-length integer of RFC 9000 §16 (`uint8`, `uint16`, `uint32`, `uint64`) | none |

A `vle` field is a ZInt64 on the wire whatever its type, and its type bounds the value, not the encoding
(SCE Protocol-Synthesis RFC Appendix B). A decode reads one ZInt as upstream Zenoh reads every one: up to eight
bytes of seven data bits and a continuation flag, then, if the chain reaches it, a ninth of eight data bits, so 1
to 9 bytes at every width. It then refuses a value past the type (`VleWidthOverflow`, `codec/vle-width-overflow`):
a `uint16` field reads `81 80 80 00` (the value 1 in four bytes) as 1 and refuses `80 80 04` (65536), and never
refuses a value for the length of its encoding. An encode writes the minimal encoding, at most 3 bytes for a
`uint16`, 5 for a `uint32` and 9 for a `uint64`; that bounds what an encode writes and sizes its buffer, not what a
decode reads.

A `quic-varint` field (docs/adr/0198) is one to eight bytes: the two highest bits of the first byte name a length of
1, 2, 4 or 8 bytes, and the rest of those bytes hold the value, most significant first, so a value holds at most
62 bits. A decode reads every length, a longer one than the value needs included (`40 25` is 37, as `25` is),
refuses a value past the type (`VleWidthOverflow`, `codec/vle-width-overflow`) and answers an input that ends
inside the integer with `NeedMoreBytes`. An encode writes the shortest length: one byte below 2^6, two below 2^14,
four below 2^30 and eight from there, so at most 2 bytes for a `uint8`, 4 for a `uint16` and 8 for a `uint32` or a
`uint64`. A `uint8`, `uint16` or `uint32` field's write is total; a `uint64` value past 2^62 - 1 has no encoding,
and the encode refuses it with `VleWidthOverflow` before it writes a byte, which its codec states (below). A
`quic-varint` stands wherever a `vle` may: a plain field, the `sce:length-field` of a `length-ref` field, the
count of an `<sce:repeat>`, the `sce:length-from` of an `<sce:embed>` and a variant's `tag`. Any other
`sce:type` is refused as `validation/attribute-rule-violated`, as for `vle`.

A `tail` or `length-ref` field without `sce:max-size`, and a `<sce:repeat>` without `max-count`, are refused as
`validation/missing-attribute` (docs/adr/0077 §5): the bound is the codec's to state.

**A bound a deployment chooses** (docs/adr/0077 §8). A codec's bound attribute may name the limit it is, in its own
value, in the form a type's bracket writes a named bound (`bytes[frame_max=64]`): `sce:max-size="frame=1024"` on a
field, `max-count="items_max=8"` on a `<sce:repeat>`, `max-depth="depth_max=4"` on a `<sce:tlv-chain>`, and each
of a content-line entry's `sce:max-size`, `sce:max-count` and `sce:max-values` (§4.6.4) apart. A bare number is the
unnamed form. The number after `=` is the bound of a build that gives the name no number, and
`sce-codegen --limit <name>=N`, or a build script's `Generation::limit`, gives it another, as it gives one to a
list's capacity (docs/SCE_ACCEPTED_SUBSET.md, "A bound a deployment chooses"). The name holds to the bracket's
grammar (a letter or `_` first, then letters, digits, `_`, `-` and `.`) and the number is at least one and fits
32 bits; anything else after an `=` is refused as `validation/attribute-rule-violated` on the attribute. The parser
resolves the name once, so the codec's model holds the build's number: every rule that judges a bound judges that
number, and the codec's largest size, its totality and every backend read it. The name is kept beside the number,
in the AST (`max_size_limit`, `max_count_limit`, `max_depth_limit`, `max_values_limit`) and on the review page,
written as the document writes it (`max-size frame=1024`). A payload sized by the largest block a deployment sends
is written once, with its default, and moved per deployment:

```xml
<sce:field id="payload_len" sce:type="uint32" sce:byte="0" sce:bit-size="32"/>
<sce:field id="payload" sce:type="bytes" sce:byte="4" sce:bit-size="length-ref"
           sce:length-field="payload_len" sce:max-size="frame=1024"/>
<!-- 1024 bytes as written; sce-codegen --limit frame=262148 builds it at 262148 -->
```

**A bound the crate that compiles the tree fixes** (docs/adr/0222). Where one generated tree is compiled into
crates that need different numbers, a positional codec declares the limit with `<sce:build-limit name="..."/>`, a
child of its root, once per name: each `tail` or `length-ref` byte string or text whose `sce:max-size` names it
is then bounded by the constant `super::limits::<NAME>` (the name in upper case) of a module `limits` the crate
holds beside the tree's modules, the number after `=` its default. The codec's module writes the defaults in
`pub mod build_limits`, so a `limits` that keeps them is `pub use super::<codec>::build_limits::*;` and one that
moves a limit states its constant beside the glob. The crate may give a value from 1 to what the field's length
field carries, at most `u32::MAX`; a build that gives another does not compile, the limit, the field and the codec
named. Every decode compares the length it reads with the constant in `u64`, before converting it, and refuses a
length past it as `LengthOutOfRange`; storage without a deployment capacity is held at the constant, and the
codec's `MAX_ENCODED_BYTES` adds it. Every analysis proves its facts at the largest value the crate may give, so
they hold at every value; what needs the codec's largest frame as a number (a codec that holds it, a length that
counts it, a broadcast log's slot) is refused by name. The name is a limit's name (a lower-case letter, then
lower-case letters, digits and `_`), named by at least one such field, never by a `max-count` or a `max-depth`,
and every field that names it writes one default. Rust lowers it; every other backend refuses the codec as
`generate/unsupported-feature`, naming the field and the limit. A tree that declares no limit is unchanged.

```xml
<sce:build-limit name="schema_max"/>
<datamodel>
  <sce:field id="schema_len" sce:type="uint64" sce:byte="1" sce:bit-size="vle"/>
  <sce:field id="schema" sce:type="string" sce:byte="2" sce:bit-size="length-ref"
             sce:length-field="schema_len" sce:max-size="schema_max=255"/>
</datamodel>
<!-- a crate's limits.rs: pub const SCHEMA_MAX: usize = 4_294_967_295; -->
```

**Where a fixed field's bits lie** (docs/adr/0095). A field of `sce:bit-size` `N` at `sce:byte` `B` with
`sce:bit-offset` `O` (0 when absent) and byte order `E` (its `sce:endian`, else the codec's
`sce:default-endian`, else big; `native` reads as big) spans the `W = ⌈(O + N) / 8⌉` bytes from `B` on. Those
bytes, read as one unsigned integer in order `E`, are the field's word, and its value is bits `O` to `O + N` of
the word, counted from the least significant bit: a 12-bit big-endian field at byte 1, bit offset 4, holding
`0xABC` is the word `0xABC0`, the bytes `AB C0`. A positional layout writes its fixed bytes from 0 to the end of
its last fixed field, each byte the or of the bits each field holds in it; a byte no field holds is written zero,
is ignored by the decode, and counts in the frame's size.

A field holds a value of its type, which may have more bits than the field (`N` below the width of the integer
type, or of an enum's carrier). The value is the number of its `N` bits in that type: zero-extended where the type
is unsigned, and where it is signed their two's complement, sign-extended from bit `N - 1`. An `int16` of
`sce:bit-size="8"` holding the byte `FE` is -2; an `int32` of 24 bits holding `FE EE 90` is -70000; a `uint16` of 8
bits holding `C8` is 200. The encode writes those `N` bits. Every backend reads and writes a field so, in a frame
laid out by byte and in one read field by field.

A value outside what `N` bits hold (`0` to `2^N - 1` unsigned, `-2^(N-1)` to `2^(N-1) - 1` signed) is no value of
the field, a width being its bound (docs/adr/0077), and every backend refuses it before the first byte is written: the
low `N` bits of it are another number, which the decode would read back (docs/adr/0095, amendment of 2026-12-25).
Python refuses a number where the value is made (`BoundedInt`); on every other backend, whose value holds the field in
its type, and on Python for an open enum, whose class takes every number of its carrier, the encode refuses it with
`ValueOutOfRange`. So a codec whose value presents such a field declares `sce:encode-may-fail="true"`: an integer or
a `<sce:flags>` carrier of fewer bits than its type, or a field of an open enum of fewer bits than its carrier. Three
kinds of field owe no declaration. A field of a closed enum presents no number past its variants'; a variant, of an
open enum too, whose number the field's bits do not hold is refused where the field is declared
(`validation/attribute-rule-violated` on its `sce:bit-size`). A field the document fixes, and a number the encode
derives, are presented by no value: a length or a count is held to the `N` bits by every backend and refused past
them (`LengthOutOfRange`, docs/adr/0065 §5). Giving the field the type of its bits, where its bits are those of a
type, leaves the encode total. C11, Go, Kotlin and Swift make the test in the encode they print from the codec's plan
(docs/adr/0081), and refuse by name (`generate/unsupported-feature`) a codec that owes it and whose plan they do not
lower.

What is read off the whole of the field is a number of the `N` bits too: a variant's tag, whose arms and refusals lie
in them and cover them, and an `entry-id`, for which a `<sce:known>`, a `has` or a `previous-entry-id` names one of
them (docs/adr/0100 §2.1).

The parser refuses as `validation/attribute-rule-violated`, on the field:

- a word wider than 64 bits (`O + N > 64`);
- more bits than the field's type holds;
- a field that is not whole (`O = 0` and `N` a multiple of 8) whose type is not an unsigned integer or an enum whose
  carrier (`sce:underlying-type`) is unsigned: the field holds an unsigned number of its bits, and an enum's value
  is the variant that declares its carrier's number, which a signed carrier would need a sign for (an enum's
  carrier is judged once the codec's imports are resolved, before any language is rendered);
- in a positional layout, two fields that hold the same bit of the frame;
- in a streamed layout, which writes each field in turn in bytes of its own, a field that is not whole.

`tail` example:
```xml
<sce:field id="payload" sce:byte="2" sce:bit-size="tail" sce:max-size="255"/>
<!-- bytes 2 through end of frame, max 255 bytes -->
```

`length-ref` example:
```xml
<sce:field id="dataLen" sce:byte="1" sce:bit-size="8"/>
<sce:field id="data" sce:byte="2" sce:bit-size="length-ref"
           sce:length-field="dataLen" sce:max-size="255"/>
<!-- data length is determined by the value of dataLen field (in bytes) -->
```

`length-ref` rules:
- `sce:length-field` names the field the length is read from, and is part of the size: a `length-ref` field that
  names none is refused as `validation/missing-attribute`, by `validate`, `check` and `generate` alike, and
  `sce:length-field` beside any other `sce:bit-size` as `validation/attribute-rule-violated`
- Referenced field must be declared **before** the variable-length field in the same codec
- Length value is interpreted as **byte count**
- `sce:max-size` is the most bytes the field holds

`sce:length-from` example, on an embedded codec (`<sce:embed>`):
```xml
<sce:field id="ext_size" sce:type="uint64" sce:byte="0" sce:bit-size="vle"/>
<sce:embed id="ts" type="codec_zenoh_timestamp" sce:byte="1" sce:length-from="ext_size"/>
<!-- ts is read from as many bytes as ext_size says, and need not take all of them -->
```

`sce:length-from` names an integer field declared before the embed that every frame carries: one gated by
`sce:present-if` is refused (`validation/attribute-rule-violated`), since an absent length bounds nothing.

The field holds every frame of the embedded codec where it holds that codec's largest frame: each of its fields at
its full width, a gated one as if it were there, the widest arm of a variant, a byte string, a text and a list at
its bound, and each codec it holds in turn. The encode then refuses nothing at the field. A field narrower than the
largest frame, by the bits its `sce:bit-size` states and not by its type, or a body whose codec has none (a `tail`
with no `sce:max-size`), leaves the encode refusing a body past the field (`LengthOutOfRange`), and the refusal names
the number of bytes, or the field of the body that states no bound (docs/adr/0065 §6 R9).

**What the encode derives** (docs/adr/0058 §1). The field a `length-ref` names (`sce:length-field`), the count
of a `<sce:repeat count=>`, and the field an embed is bounded by (`sce:length-from`), which is the length of
the embedded codec's frame, are derived: the encode computes each from what it measures and does not take it
from the value, as the encoding rules of ASN.1 compute a length. A value presents none of them. Where all that
a number measures is gated and a gate leaves it out, the wire still carries the number and a decode reads it,
so the value states it there: the number is the side of the gate's group where the content is not
(docs/adr/0065 §6 R4b), or, where no group holds it, an optional value the encode refuses beside content that
says another (`InconsistentSource`). An element is derived by declarations of one kind: several lists of one
count are held to agree, and a document in which declarations of two kinds name one element is refused for every
language (`codec/constraint-on-derived-element`, naming both). Such are a number that is a length and a count, a flag
derived by itself in a `<sce:flags>` carrier that a length or a count names whole, a flag that a
`<sce:variant-dispatch>` names and a `sce:present-if` reads by itself, and a dispatched flag that is the
variant's own tag or, at an embed, one that the tag covers. The Rust and C++ encodes are printed from the encode
plan and derive every such number (docs/adr/0081 §3). The Go, Kotlin, Python, C11 and Swift encodes write the field as the
value holds it until each prints the plan, so a value given to them holds the number its content says.

**A declared bound is part of the field's type** (docs/adr/0077). A field's lengths are the declared
`sce:max-size` intersected with what its length field can say after its `sce:length-arith`; a
`<sce:repeat>`'s counts are its `max-count` intersected with what its count field can say. Every
backend's decode compares the length or count the frame says with that bound in the type it was read in,
before it narrows it to a host length, slices or allocates, and refuses one outside it: a byte or text
length with `LengthOutOfRange`, a list's count (or an entry past it in a list read to the end of the
frame) with `TooManyElements`. The bound is judged before the frame's own length, so such a frame is
refused and never reported as `NeedMoreBytes`, which keeps the one meaning "the frame is shorter than
its own lengths say". Every backend's decode answers the kind that refused the frame, from one vocabulary
of kinds (docs/adr/0099, amendment of 2026-11-16): Rust's `Result`, a C11 status, Go's `error`, the
`Decoded` of C++ and Kotlin, a Python `CodecError` raised, and a Swift typed throw.

**Whether the encode can refuse a value — `sce:encode-may-fail`** (docs/adr/0065). An encode is total when every value a source can present (docs/adr/0058 §1) has a frame. It refuses a value at these places:

- a byte or text length past a length field narrower than 64 bits, or past 2^62 - 1 in a `uint64` `quic-varint` one, or empty where the wire holds the length less one (`sce:length-arith`);
- the encoded length of a body (`sce:length-from`) in a field that does not hold the largest frame of the body's codec, or of a body whose codec has no largest frame (docs/adr/0065 §6 R9);
- a value past 2^62 - 1 in a `uint64` `quic-varint` field the value presents or states (docs/adr/0198);
- a gated field whose presence disagrees with a gate the encoder cannot derive (a flag a parent passes in that the value does not say, `a.X || b.Y`, `<chain>.has(..)`);
- the tag the `<sce:default>` arm of a body holds past the bits of the flag the codec dispatches that body on, where the body takes its tag from its caller and the flag lies outside the codec's own tag (`LengthOutOfRange`, docs/adr/0100 §1.2, amendment of 2026-12-26);
- a number the bits of its field do not hold: an integer, a carrier of flags or an open enum's number in a field of fewer bits than its type (`ValueOutOfRange`, docs/adr/0095, amendment of 2026-12-25);
- a held codec that says one of its flag inputs, and is handed it from elsewhere: a flag bound to every entry of a list or a chain, the parent's own input, or an input a chain supplies from the entry before;
- two lists that share one count with different lengths;
- a CBOR entry past its `sce:max-size` or other than its `sce:length`;
- a content-line value its line cannot carry;
- an element whose value reads to the end of the frame before another read: an entry of a list or a chain read to the end of the frame where another entry or a read follows it, or a body no length bounds (`sce:length-from`) where a read follows it (`ReadToEndNotLast`, docs/adr/0102, amendment of 2026-12-22), since its octets would decode to another value. Every backend tests it by the `reads_to_end` of the element's codec, printed for every codec a value of which may read to the end (`{Codec}Wire::reads_to_end(src)` on Rust, `{codec}_reads_to_end` on C11, which answers `SCE_FORGE_CODEC_READ_TO_END_NOT_LAST`); a backend that keeps the template's encode for such a codec, or would read the element off a group, refuses it by name (`generate/unsupported-feature`);
- a codec it holds refusing.

A codec states which kind it is on its root:

- absent or `false`, the encode is total;
- `sce:encode-may-fail="true"`, it can refuse.

**A flag input the value says** (docs/adr/0065 §6 R4a). A codec's value says one of its flag inputs when exactly one thing in it does: one field it presents gated on the input alone (`I` or `!I`), one embedded body, always there, that it hands the input on to and whose codec says it, or a variant, every arm of which it hands the input on to and whose codec says it, a value holding one arm. A variant that hands the input to some arms only says it too (R4e): `{Codec}::input_{i}(src)` is then an `Option`, `None` from an arm that does not read it. A length or a count gated with its content follows the content. The decode still takes such an input from the parent, which reads the bit before it reaches the codec. The Rust encode takes no argument for it, `{Codec}::input_{i}(src)` returns it, and the gate is not a refusal. A parent derives a carrier flag it binds to such an input from the body, or from the arm of its variant that binds it, where that body says the input in every one of its values; where it says it in some of its values only (R4e), the flag is the bit the value presents, held to what the body says where it says it, and the encode refuses a value whose flag says otherwise (`PresentIfMismatch`); where no body or arm that binds it is there, the carrier keeps the bit the value presents. A Rust broadcast log stores such a flag as its element says it, and `publish` does not take it. The other backends hand every input to the encode until each takes the source interface.

**Fields one gate decides** (docs/adr/0065 §6 R4b). The presented fields gated on one flag-input one bit wide, or on one one-bit flag of the codec's own carrier, form a group when there are two or more of them; a length stated while its content is absent belongs to the side where the content is not, when all of its content is on one side of that one gate. A stated length whose content is under two gates, or on both sides of one, belongs to no group: the value presents it alone, stating it where all of its content is absent and saying nothing of it where some is there, and the encode refuses a stated length beside content that says another (`InconsistentSource`). On Rust a group of one side is a struct `{Codec}{Gate}` a value holds or not (`Option`), and a group of two sides is an enum of that name with a side `{Gate}` for while the gate holds and `Not{Gate}` for while it does not. Each form holds the group in one field named after the gate, and the source trait presents it by one accessor; the encode derives the gate from the side. An element whose type differs between the forms (text, bytes, a list, a body) is a type parameter of the group. A disjunction `a.X || b.Y` of one-bit flags of the codec's own carrier that no other gate reads is a group too (§6 R4c): an arm for each assignment of the flags that satisfies it, named after the flags it holds set (`WantsA`, `WantsAWantsB`), each holding every field the gate gates, held as an `Option` that is `None` under the one assignment that does not satisfy it; the flags are derived from the arm. The C++ codec printed from its plan holds a group as one element too: a group of one side as its arm's class, held where the gate is on that side, and a sum as a `std::variant` of its arms' classes, held in a `std::optional` where the gates allow no arm (docs/adr/0081 step 4). A list a group holds whose entries say an input it hands them is held to its law in each arm that holds it, as it is held alone (§6 R8): a flag of the carrier bound to every entry is the list's start where the value holds an arm that holds the list, and the bit the value presents where it holds another arm or none. An input of the codec's own bound to every entry is said by that start likewise, and by nothing where the value holds another arm or none (§6 R4e): `{Codec}::input_{i}(src)` is an `Option` read off the group's accessor, since a list a group holds has no accessor of its own. Such a list that a gate decides and that shares its count with a list always there (§6 R5) is held to its law in the one `Aligned` of the two the arm holds, which counts it as the list it holds. The list always there of such two, where its own entries say an input it hands them, is held to its law in every arm, the first of the `Aligned` where the arm holds both and alone in the other: a flag of the carrier bound to its entries is its start whichever arm the value holds. The other backends hold the fields one by one.

The build holds the statement to the places it finds, once, before any backend renders. A codec that states it is total and refuses somewhere is `codec/undeclared-encode-refusal`, at the first such place, with what the value can say there. A codec that states `true` and refuses nowhere is `codec/encode-may-fail-without-refusal`. A conversion that cannot fail is not a refusal: a length into a 64-bit field other than a `quic-varint`, a count bounded by its list's `sce:max-count` into a field that holds the bound, the encoded length of a body into a field that holds the largest frame of the body's codec, a known arm's tag, and the tag of the codec's own default arm, which the arm holds as a value inside the bits the tag is read from and outside every arm's tag (docs/adr/0065 §6 R3).

**How often a frame is exchanged — `sce:frequency`** (docs/adr/0137, amendment of 2026-12-13). A codec states on its root how often a frame of it crosses a link: `per-message` (the default) is a codec carried with the messages of a link; `per-link` one exchanged a bounded number of times over the life of a link, as its opening, its handshake or its closing. Any other value is `validation/invalid-attribute`. It is a fact of the protocol, not of a build, and it moves no byte, no refusal and no text: it places code. Each Rust entry point that reads a whole frame of a `per-link` codec (the value's `decode` and `decode_into`, the view's `decode`, `decode_into` and `decode_with`, a grammar codec's `read`) is `#[cold]` and `#[inline(never)]`, so a receiver that reads it among the messages of a link holds a call and not a copy of its read. The body reads a parent calls are placed by their sites as before (docs/adr/0137 §1).

**What the Rust writer reads a value from — `sce:source`** (docs/adr/0232). A positional codec states on its root what its Rust writer reads a value from: `in-place` reads the consumer's own value where it lies in every build; `parts` (the default) does so where the build prints the codec, and where the build reads the codec by its table, which states the layout of the codec's own forms, reads the parts a consumer's value is read into first (`{Codec}Parts::of`, docs/adr/0180 D5). For a codec its build prints (docs/adr/0171, amendment of 2026-12-17) `{Codec}Source` (and `{Codec}EnvelopeSource` beside a variant's arm) is the unsealed trait every form of the value is written through, `{Codec}Form` its hidden other name: a consumer's type implements its accessors, the trait provides the write, `{Codec}Wire::write_printed` of the value, which reads each accessor once and builds no parts, and `{Codec}Wire::size_of` counts the same program. The entry of each arm (`encode_{arm}`, docs/adr/0171) takes a source of the fields beside the arm and a source of the arm's body. A chain whose parts are placed by identity (docs/adr/0199 D7) is a source of its own, `{Codec}{Chain}Source`: an accessor per known identity, named by its `keep`, that returns the entry or none, `forwarded`, and the provided walk `entries`, which `{Codec}{Chain}Placed` implements as one source among others. An `in-place` codec holds only `in-place` codecs and is never a table. It moves no byte of the wire. A codec of another encoding states `parts` alone; any other value is `validation/invalid-attribute`. Backends other than Rust refuse an `in-place` codec by name (`has no <Lang> lowering yet`).

On Rust, a total codec's encode returns only its sink's error:

- `encode`, `{Codec}Parts::encode` and `{Codec}Wire::encode_form` return `Result<(), K::Error>`;
- `encode_to_vec` returns `Vec<u8>`;
- `measure` returns the witness itself.

The error of `VecSink` and `CountSink` is `core::convert::Infallible`, so the compiler, not a comment, proves that the frame is written. A codec that can refuse returns `CodecError`, which a sink's error joins (`where CodecError: From<K::Error>`). A sink outside the runtime names its error (`type Error = CodecError;`). A default arm holds its tag as `{Codec}UnknownTag`, whose `new(tag)` returns `None` for a tag past the bits it is read from or one an arm names, and whose `get()` returns the tag; a decode builds one for each tag that reaches the default arm. It implements the runtime's `UnknownTag`, which states the set as a `TagSpace`, and `Target::from_unknown(tag)` converts another codec's unknown tag whose set is inside the target's (every tag the source can hold is one the target admits), with the inclusion checked where the call is compiled. A value's tag is read from the arm it holds: `{Codec}VariantForm::tag()` returns the value the document gives a known arm and the tag a default arm holds, and `{Codec}::tag_of(src)` reads it from any form of the value through the interface. The encode writes its tag from the same table, and it is the tag a caller hands the decode of a variant whose wire form carries none. A list is no refusal: a list of at most its `sce:max-count`, or a chain of at most its `max-depth`, is the runtime's `Bounded<L, MAX>`, which `Bounded::new` checks once and an array or a `BoundedList<T, N, S>` within the bound becomes with no check. The source interface of a codec its build prints returns a list as a walk of its entries' sources, `BoundedIter<impl ExactSizeIterator<Item = impl {Entry}Source> + Clone, MAX>`, and that of a codec read by its table as the parts hold it, `Bounded<FrameSlice<'_, {Entry}Parts>, MAX>`; each carries the entries' count, and `{Codec}Parts`, the owned form and the view hold `Bounded` lists (docs/adr/0180, D5). A chain closed by an entry flag is one entry or more (§4.6.2), so its list is `Bounded<L, MAX, 1>` (the fewest, `MIN`, is 0 for every other list and is not written): `new` refuses an empty list, an array converts where it holds one entry or more, the builder holds `Bounded<BoundedList<E, N, Inline>, N, 1>` whose default is one default entry and which a decode fills where it sits (`Bounded::refill`), and the view of such a chain that is always present holds `NonEmptyListView`, the first entry and the list after it. The other backends keep their encode, their list refusal, and a default arm's tag as a number, until each takes the source interface (docs/adr/0058 §6).

`sce-build/src/forge/codec_totality.rs` is the one statement of where an encode refuses. The Rust encode writes a refusal only where it names one, and the generator stops if the two disagree. `sce-build/tests/codec_totality.rs` holds every codec document in the tree to its statement.

**The tag of a caller-tag variant's value**: a `<sce:variant>` with no `tag=` has no tag on its wire; the caller gives the tag of the arm to `decode`, after the flag inputs, as a parent codec that embeds it does. Such a parent names the flag of its own carrier that holds the tag, `<sce:variant-dispatch flag="carrier.flag"/>` on the import: its encode derives the flag from the arm the body holds, a known arm's tag and the catch-all's the tag it holds, which it refuses past the flag's bits (`LengthOutOfRange`, docs/adr/0100 §1.2; a codec that dispatches a body with a `<sce:default>` arm on a flag of fewer than eight bits outside its own tag states `sce:encode-may-fail="true"`), and leaves it the bit the value presents where a gate leaves the body out; its decode hands the body what it read there. The tag of a value of such a variant is the declared tag value of the arm it holds, or, when it holds the catch-all (`<sce:default>`) arm, the unknown tag that arm holds. Kotlin, Python, Go, C11 and C++ answer it from the value, so a caller that keeps a value need not keep the tag it was decoded under:

| Backend | Accessor |
|---|---|
| Kotlin | `val tag: UByte` of the codec's data class |
| Python | `def tag(self) -> int` of the codec's dataclass, which raises `ValueError` where `body.kind` names no arm |
| Go | `func (s *Codec) Tag() byte`, which panics for a value holding no arm, as the zero value of the struct does |
| C11 | `static inline uint8_t <codec>_tag(const <codec>_t *self)`, which returns 0 for a `kind` that decode never writes |
| C++ | `[[nodiscard]] std::uint8_t tag() const noexcept` |

Each reads the literal the decode matches on, from the same per-arm table of the generator, so the accessor and the decode cannot name different tags, and each backend keeps the catch-all's tag with its body, so none has a tag it cannot return. An arm under a build feature is a case of the C and C++ accessors inside the guard of its own macro, as it is in the encode. A variant with a tag field of its own has no accessor: its tag is a field of the value.

**A tag that leaves flags out — `tag-except`** (docs/adr/0100 §1.1): `<sce:variant tag="header" tag-except="header.Z">` dispatches on the whole field `header` with the bits of the flags `tag-except` names cleared. The attribute has the grammar of `entry-id-except` (§4.6.2), a whitespace-separated list of `<field>.<flag>`, each a flag of the field `tag` names, and is read and resolved by the same function, so the bits are read from the field's own flag layout and never written a second time. `tag` names a whole field of the codec that is a `<sce:flags>` carrier: not a flag of one, not a peek byte, not absent (a caller's tag). The discriminant is `header & ~E`, `E` the bits of the excepted flags, and its domain is the values of the carrier's width with every bit of `E` clear, `2^(w - |E|)` of them; a variant without `<sce:default>` covers that domain (`codec/variant-arm-unreachable`). An arm's `value`, the `default="true"` arm's included, has no bit of `E` set: one that does is `validation/attribute-rule-violated`, naming the value without the bit. A flag the field lacks, a malformed list, a flag listed twice and a list that leaves no bit are refused as `entry-id-except` refuses them. Each flag of the carrier the tag covers, every bit of it inside the discriminant, is derived from the arm (docs/adr/0058 §1): a known arm writes its value into those bits and the default arm the tag it holds, so no value presents a covered flag, and `value=` on one is `validation/attribute-rule-violated` (the arm states its bits), as it is on a flag of a carrier that is a length, a count or an encoded length whole, which what it measures states. A gate on a covered flag (`sce:present-if="header.M"`) is a check of the gate against the tag, which the encode refuses as `PresentIfMismatch`, and not a second derivation of the flag. An excepted flag keeps its role: the flag a chain ends on (`entry-flag-name`) is one the tag leaves out, so an entry's identity does not depend on where in the chain it stands, and a chain that ends on a flag its entry codec's tag covers is `codec/constraint-on-derived-element`, naming the tag as the other declaration. `sce-build/src/forge/codec_constraints.rs` states the partition (the mask, the domain, the named arms, the tags the default arm is admitted with, the covered flags); every reader asks it. A variant without the attribute dispatches on its whole field, and its model and its AST are unchanged; its tag covers every flag of that field, each of which is the arm's as above, so a gate on one is a check and a chain does not end on one. Rust, C++, C11, Go, Kotlin and Python print the construct; C++ and C11 hold a default arm's tag as a number, as they hold every variant's (they do not print docs/adr/0065 R3), so their encode writes only the bits the tag covers and a tag that sets an excepted bit is not written whole. Go, Kotlin and C11 print it only in the encode they print from a codec's plan, and refuse by name a codec that holds it and whose plan holds a form their printer does not lower. Swift refuses it by name (`generate/unsupported-feature`) until its step of docs/adr/0100. A codec or a document that imports such a codec, as a body, an arm, the default arm or the entry of a list or a chain, at any depth, is refused on that backend in one sentence naming the import and the refusal it carries, and the conformance schedule reads the same answer.

**A dispatch on an import holds wherever the import is used** (docs/adr/0100 §1.2): `<sce:variant-dispatch flag="carrier.flag"/>` on an `<sce:import>` applies to every use of the import in the importing codec: an `<sce:embed>`, an `<sce:arm>` and the `<sce:default>`. Two uses that need different flags import the same document under two aliases. One validator judges every use with the codes an embed has: the carrier and the flag exist (`codec/variant-dispatch-flag-not-resolved`), the flag declares no `value=` (`codec/variant-dispatch-flag-has-static-value`), its width holds the body's arms (`codec/variant-dispatch-bit-width-mismatch`), its bits hold the `value` of each arm and the `mask` and `value` of each refusal of a body whose tag its caller supplies (`validation/attribute-rule-violated`), the carrier precedes an embed that uses it (`codec/variant-dispatch-carrier-after-embed`; a variant is the codec's suffix, so every carrier precedes an arm), and a body whose tag its caller supplies, with no dispatch and no `default="true"` arm, is `codec/variant-dispatch-arms-not-distinguishable-without-default` at an arm as at an embed. A dispatched flag outside the variant's own tag is derived as an embed's is: the encode sets it from the arm the body holds, masked to the flag's bits, or from the tag the body's catch-all holds, which it refuses past those bits (`LengthOutOfRange`, §4.6 `sce:encode-may-fail`). A dispatched flag inside the tag (`header.enc` under `tag="header" tag-except="header.Z"`) is the tag's, not a second derivation: the decode hands the body `(header >> bit) & mask`, and the encode derives nothing from the body. That body is one whose tag its caller supplies: one that reads a tag of its own (`tag=` on its `<sce:variant>`) is refused at such a use (`validation/attribute-rule-violated`), since a known arm holds the one arm of its body and no tag of it, and a frame of the default arm would hold two tags that can disagree. At a known arm the tag is a constant, so the body's arm is known at build and the arm's body is that one arm's type; a value of those bits that names no arm of the body, which has no catch-all, is `codec/variant-dispatch-arm-tag-unmatched`. At the default arm the arm's value is the pair of its tag and its body, built by one checked constructor that refuses a body whose arm the tag's bits do not name: the tag of the arm the body holds is compared whole, so a body of the tag 7 is refused beside two bits that are 3; the body covers every value the flag takes in a tag the default arm is admitted with, or the use is `codec/variant-dispatch-arm-tag-unmatched`. Rust, C++, C11, Go, Kotlin and Python print a dispatch at an arm and at the default; each holds the default arm's pair in its idiom for a refinement (docs/adr/0081 §1.2): C++ as the class template `{Codec}DefaultArm<B>`, made only by its `make(tag, body)`, which answers `std::nullopt` for a tag an arm names or one that sets an excepted bit, and for a body whose arm the tag's bits do not name; C11 by `{codec}_default_arm_make`, which answers `SCE_FORGE_CODEC_INCONSISTENT_SOURCE`; Go by `Make{Codec}VariantDefault`, which answers `false`; Kotlin by the companion `of`, which answers `null`; Python by the `DefaultPair` constructor, which raises `ValueError`. Swift refuses it by name (`generate/unsupported-feature`), as it refuses an arm whose body takes its caller's tag. A codec or a document that imports one is refused with it, as above.

**A refusal — `<sce:refuse>`** (docs/adr/0100 §2): `<sce:refuse mask="M" value="V" [feature="name"]/>`, zero or more inside a `<sce:variant>` after its `<sce:arm>` children and before its `<sce:default>`, on every kind of tag, refuses the tags `t` with `t & M == V` that no arm names. `M` and `V` lie inside the tag's bits and set no bit `tag-except` leaves out (`validation/attribute-rule-violated`), and a variant states at most 256 of them. A refusal that covers no tag outside the arms, a `V` with a bit outside `M` among them, is `codec/variant-refuse-unreachable`. A decode reads the tag and takes, in order: the arm that names it, or `VariantArmNotBuilt` where the arm's feature is off; the first refusal in force that covers it, which refuses the frame with `TagRefused` and the ordinal of that refusal among the variant's `<sce:refuse>` children in document order, from 0; otherwise the `<sce:default>`. A refusal is in force in every build where it names no feature, and where its feature is on where it names one (docs/adr/0072): a participant keeps the default build and refuses those tags, and an analyzer that turns the feature off receives them in its `<sce:default>`, from the same document. Exhaustiveness is a partition: without a `<sce:default>` the arms and the refusals that name no feature cover the tag's domain (`codec/variant-arm-unreachable`, naming a tag they leave and, where a refusal under a feature covers it, the build that leaves it); with one, where they already cover it, the default reaches no tag (`codec/variant-default-unreachable`). No value holds a refused tag: the tag of the default arm (docs/adr/0065 R3) leaves out every tag a refusal in force covers, so on Rust `{Codec}UnknownTag::new` answers `None` for one and its `TagSpace` is one constant per build, and a refused tag is no refusal of the encode. Rust prints the construct: each refusal is a match arm under its feature's `#[cfg]`, the error is `CodecError::TagRefused`, the ordinal is `refused_rule()` of the cursor, the reader or the records the frame was read from, and `{Codec}::REFUSALS` states the rules `(mask, value)` by ordinal. Every other backend refuses a codec that states a refusal by name (`generate/unsupported-feature`) until its step of docs/adr/0100, and a document that imports one, at any depth, is refused on that backend in one sentence naming the import.

**A list ended by lookahead — `until="unmatched"`** (docs/adr/0100 §5): `<sce:repeat id="messages" type="message" until="unmatched" max-count="N"/>` reads elements while the next byte is one its element takes. `until` takes the one value `unmatched` and excludes `count` and `until-eof`, and `max-count` is required. The element is an imported codec of no field of its own whose `<sce:variant>` dispatches on a peek-byte flag and has no `<sce:default>` (`codec/repeat-until-unmatched-element` otherwise). Before each element the decode peeks one byte, consuming nothing: at the end of the scope the list ends; where an arm of the element names the byte's tag the element is read, and past `max-count` it is refused with `TooManyElements` before it is read; where a refusal of the element in force covers the tag the frame is refused with `TagRefused`, a malformed element and not the start of what follows; otherwise the list ends before that byte, which is left for what follows. The list may be empty, and its view walks with the same rule. The element's own decode answers a tag no arm names and no refusal covers with `TagUnmatched`, having consumed nothing, the one outcome the list reads as its end; it reaches a host only through a direct call of that codec's decode. A variant on a peek byte with no `<sce:default>` is judged where it is used, not in its own document: as an embed, an arm or the default arm, the element of a counted or `until-eof` list, or a chain's entry, a tag its arms and its refusals that name no feature leave is `codec/variant-arm-unreachable` there, naming the use; as the element of such a list it is not judged. The build checks that the bytes an element can begin with (those whose tag its arms name or its refusals cover) and the bytes that can begin what follows the list are disjoint where what follows is known: a field whose first byte the document fixes, the codec's own variant on a peek byte after its last field, or, where the list is the last field of a codec with no variant, the next element of the codec that imports it, judged there. An overlap is `codec/repeat-until-unmatched-ambiguous`, naming the tags in both; where what follows is not known nothing is judged. Rust prints the construct; every other backend refuses it by name until its step of docs/adr/0100, and a document that imports such a codec is refused on that backend in one sentence naming the import.

**A fixed value — `fixed`** (docs/adr/0100 §3): `fixed="0x1D"` on a `<sce:flag>`, or `sce:fixed="0x1D"` on a whole field (a `<data>` or a `<sce:field>`), states the one value every frame holds in the element, written in decimal or `0x` hex. The field's type is an unsigned integer or an enum, and its `sce:bit-size` a number of bits or `vle`. The encode writes the value; the decode reads the element and refuses a frame that holds any other with `FixedValueMismatch`. A `vle` field is compared by its value, so a padded encoding of the fixed value is read as any padded `vle` is. The element has no member on any backend, in the value, its builder, its view, its owned mirror, its parts or its source: it is a derived element (docs/adr/0058 §1), derived from the declaration alone, and neither a refusal nor a check of the encode. The value fits the element's width (a flag's `width`, a field's bits, the type of a `vle` field), and the value of a field of an enum is the number of one of the enum's variants. A value past the width, a value no variant declares, and `sce:fixed` on a field of another type or size, on a `<sce:flags>` carrier (its flags are fixed one by one), on a flag of a `<sce:peek-byte>` (the byte is the arm's body's), beside `sce:quantity` (a physical accessor reads a member) or beside `sce:present-if` (the member a value holds a gated field in says whether the frame holds it, and a fixed field has no member) are `validation/attribute-rule-violated`. `fixed` and `value=` on one flag are two statements of one constant and are refused with the same code; `value=` keeps its meaning: it seeds the default instance, and no decode holds a frame to it. No predicate reads a fixed flag, whose truth would be a constant of the document: a `sce:present-if` that names one is `codec/constraint-on-derived-element`, naming the `fixed` as the other declaration. An element another declaration derives takes no fixed value, and is refused with the same code, naming both declarations: a field a `sce:length-field`, a `count=` or a `sce:length-from` names, a variant's tag, a flag the tag covers (every flag of a carrier that is the tag whole; a flag `tag-except` leaves out keeps its role and may be fixed), a flag a `<sce:variant-dispatch>` names, and, judged where a chain imports its entry codec, the flag of the entry the chain ends on (`entry-flag-name`) and what the chain tells its entries apart by (`entry-id`): a field the entry fixes, a flag it fixes, or a carrier that holds a fixed flag the chain does not leave out of the identifier (`entry-id-except`). In the body a peek-byte parent's arm names, `fixed` on the flag the peek reads states the constant `codec/variant-arm-inner-mid-undeclared` asks for, and `codec/variant-arm-mid-mismatch` holds it equal to the arm's tag as it holds `value=`. The Rust backend prints a fixed value: the decode holds the frame to it where it reads the element (a carrier's fixed flags in one comparison, a field of an enum by its number, so a number no variant declares is `FixedValueMismatch` as any other), the encode writes it whatever its source presents, a default instance holds the fixed bits of a carrier, and the enum of a fixed field is named by the unit only where another field holds a value of it. The C11 backend prints one in a codec it prints from its plan (docs/adr/0081): the decode answers `SCE_FORGE_CODEC_FIXED_VALUE_MISMATCH` where it reads the element, the encode writes the value whatever its source presents, `<CODEC>_DEFAULT_INIT` holds the fixed bits of a carrier, a field fixed whole is no member of the struct and no function of the source's table, and a codec whose every field is fixed holds the placeholder member a codec of no field holds; a codec whose plan the C11 printer does not lower is refused by name, the fixed element and the form named, since the template's encode reads every field off a member. The C++ backend prints one in every codec: the decode answers `CodecError::FixedValueMismatch` where it reads the element, the encode writes the value whatever its source presents, a value made by default holds the fixed bits of a carrier, and a field fixed whole is no element of the value and none a source presents. The Go backend prints one in a codec it prints from its plan: the decode returns `codec.ErrFixedValueMismatch` where it reads the element, the encode writes the value whatever its source presents (the zero value's fixed bits among them), `New<Codec>()` holds the fixed bits of a carrier, a field fixed whole is no field of the struct and no method of the source, the file does not import an enum only its fixed fields name, and a codec whose plan the Go printer does not lower is refused by name as on C11. The Kotlin backend prints one in a codec it prints from its plan: the decode answers `Decoded.Refused(CodecError.FixedValueMismatch)` where it reads the element, `encodeSource` writes the value whatever its source presents, a value made by default holds the fixed bits of a carrier, a field fixed whole is no property of the data class and none of the source interface, a value whose every field is fixed is a plain class of which every instance is equal, the file does not import the package of an enum only its fixed fields name, and a codec whose plan the Kotlin printer does not lower is refused by name as on C11. The Python backend prints one in every codec, each being printed from its plan: the decode raises `FixedValueMismatch` where it reads the element, `encode_source` writes the value whatever its source presents, a value made by default holds the fixed bits of a carrier, a field fixed whole is no field of the dataclass and no property of the source's `Protocol`, a value whose every field is fixed is a dataclass of no field, and the module imports neither the module of an enum only its fixed fields name nor an error its decode does not raise. The Swift backend prints one in a codec it prints from its plan: the decode throws `CodecError.fixedValueMismatch` where it reads the element, `encodeSource` writes the value whatever its source presents, a value made by default holds the fixed bits of a carrier, a field fixed whole is no property of the struct and no requirement of the source protocol, a fixed flag is no property of the struct, and a codec whose plan the Swift printer does not lower is refused by name as on C11.

**A value constraint — `sce:range` and `sce:nonzero`** (docs/adr/0100 §6): `sce:range="min..max"` on an integer field, a `<sce:flags>` carrier included, of any `sce:bit-size`, states the values a frame may hold in it. Both ends are inclusive and either may be left out (`1..` is at least 1, `..100` at most 100); each is an integer in decimal, `0x` or `0b`, negative on a signed type. `sce:nonzero="true"` on a byte string whose `sce:bit-size` is `tail` or `length-ref` states that it has a byte that is not zero, so an all-zero and an empty value are refused. A malformed range, a least end past the most, an end outside the values the field holds (its type's, narrowed to its bits, a ZInt's width or a QUIC integer's 62 bits), a range that admits every one of them, `sce:range` on an enum (its set is closed already), a `bool`, a real, a text or a byte string, beside `sce:fixed` or on a carrier one of whose flags is fixed, and `sce:nonzero` on any other field are `validation/attribute-rule-violated`, and a rule on an element another declaration derives (a length, a count, a gate flag, a tag) is `codec/constraint-on-derived-element`. A codec that states a rule declares `sce:encode-may-fail="true"`. The decode refuses a frame that breaks a rule with `ValueOutOfRange` or `BytesAllZero` where it reads the element, and the encode refuses such a value before its first byte, by the test the decode makes; an end that is the least or the most value of the element's type is left out of the test, and an end a range of a field of fewer bits than its type leaves open is the end of its bits in the encode (docs/adr/0095, amendment of 2026-12-25). The Rust backend prints both rules, of a gated element where the frame holds it (`CodecError::ValueOutOfRange`, `CodecError::BytesAllZero`, the runtime's `codec::all_zero`). The C11 backend prints them in a codec it prints from its plan (docs/adr/0081): the decode answers `SCE_FORGE_CODEC_VALUE_OUT_OF_RANGE` or `SCE_FORGE_CODEC_BYTES_ALL_ZERO`, a byte string judged by `sce_forge_all_zero` off the frame's bytes before they are lent, copied or held, and the encode over a source answers the same; a codec whose plan the C11 printer does not lower, and a rule of an element a gate decides or a group holds, are refused by name, the field and the form named. Every other backend refuses a codec that states either by name (`generate/unsupported-feature`) until its step of docs/adr/0100; a codec or a document that imports one is refused with it, as above.

**A text to the end of its frame** (docs/adr/0099, amendment of 2026-12-17): a field of `sce:type="string"` is measured by a length before it (`sce:bit-size="length-ref"`) or is the rest of its frame (`sce:bit-size="tail"`), within its `sce:max-size`; a text of a number of bits or a `vle` is `validation/attribute-rule-violated`. A text to the end of its frame is bounded by what reads it, a parent that embeds its codec by `sce:length-from` among them. The decode holds its bytes to UTF-8 and refuses them with `InvalidUtf8` where they are not, as it refuses a text of a stated length, and the encode writes its UTF-8 and nothing after it. The Rust and the C11 backend print one (`SCE_FORGE_CODEC_INVALID_UTF8` on C11, judged before the bytes are copied); every other backend refuses a codec that holds one by name (`generate/unsupported-feature`), and a codec or a document that imports one with it.

**`sce:max-size` and the Rust owned form**: `sce:max-size` is the field's bound on the wire (above) and sizes the encode buffer and the inline capacity of that field. The Rust borrowed view is a zero-copy `&[u8]` / `&str` that a decode has held to the bound. The lifetime-free owned mirror is `{Codec}Owned<S>`, parameterised by a storage profile rather than fixed at build-configuration time: `{Codec}Owned<Heap>` holds growable containers, `{Codec}Owned<Inline>` holds each field inline at its bound and never allocates, and **both exist in the same binary**. A profile answers field by field: each variable field has a generated tag, `{Codec}{Field}Field`, a profile implements `HoldsList<Tag>`, `HoldsStr<Tag>` or `HoldsBytes<Tag>` for it, and `{Codec}Storage` is the one trait that asks for all of a codec's, its children's included. No capacity is in the generated tree (docs/adr/0077 §7). Bare `{Codec}Owned` is `DefaultStorage` — `Heap` where an allocator is available, `Inline` on the heap-free tier — so a heap-capable program can still pin a real-time value to storage that is guaranteed not to allocate, and a `list`- or `embed`-bearing codec has an owned form on the MCU tier as well (the mirror carries no `alloc` gate). `try_into_owned_in::<S>()` picks the profile at a decode boundary and `try_into_owned()` takes the default; a decoded value is already within its bound (decode refused a longer one, docs/adr/0077), so the projection of one cannot fail on either profile; a profile that holds less than a value raises `CodecError::CapacityExceeded`, and on `Heap` the copy cannot fail. `transcode_in::<D>()` moves a value between profiles as a checked projection — a value that does not fit the destination is rejected, never truncated. A hand-assembled builder names the profile once, on the binding or the enclosing return type (`let v: {Codec}Owned = {Codec}Owned { .. }`), because an associated container type cannot be run backwards to recover `S` from a value; each field's `N` then infers from the field type via the profile's ctor (`SceBytes::from_slice(&v)?` on the default profile) rather than being hardcoded.

**Filling a value in place — `decode_into` and `try_as_borrowed_into` (Rust)**: a bounded list (`<sce:repeat>`, `<sce:tlv-chain>`) is a `BoundedList<T, N, Inline>` in the borrowed view, and a list held inline moves by copying its whole declared capacity, not its length. A `decode` that returns its value therefore copies the declared maximum at every hop on the way up — the struct literal, `Ok(..)`, a variant wrapper, the caller's binding — and a projection that returns a borrowed view does the same. Every Rust codec offers `X::decode_into(cursor, &mut out, <flag inputs>, <tag>)`, which takes the arguments `decode` takes after the cursor and builds each list, embedded body and variant arm in the field of `out` where it will live, and every owned mirror offers `try_as_borrowed_into(&self, &mut out)` (`as_borrowed_into` where the projection cannot fail), which does the same from the owned side. `decode` and `try_as_borrowed` remain, as wrappers over them, and cost one move of the result. On `Err`, `out` holds what was filled so far and is not to be read; on success every field of `out` is overwritten and each list is cleared first, so a destination can be reused. Measured on the Zenoh request codecs for `thumbv7em-none-eabihf` at `opt-level = "s"`, `Request::decode` made 15 copy calls of up to 1439 bytes and `Request::decode_into` makes 2 of 22 bytes; the owned→borrowed projection of a response went from about 3.9 KB of list and body copies to none beyond one entry at a time. A caller on a path where the copy shows holds the destination itself and calls the `_into` form. A sender that holds an owned value does not need the projection at all: every owned mirror has `encode(&self, w, <flag inputs>)` and `encode_to_vec`, which write the bytes straight from the owned fields, the bytes `try_as_borrowed` followed by the borrowed `encode` writes. It is the same emission as the borrowed form (one skeleton, and only the reads that go through a storage container differ), and it refuses what the projection refused: a list longer than the borrowed view declares raises `CodecError::TooManyElements`, so its `encode_to_vec` is fallible for a codec holding a bounded list. Measured on the Zenoh request codecs for `thumbv7em-none-eabihf` at `opt-level = "s"`, sending a request through the projection by value reaches 4.1 KB of copy sites and a 3.5 KB stack frame, through `try_as_borrowed_into` 0.5 KB and 1.8 KB, and through the owned `encode` none and no frame of its own.

**Reading a frame without a record that grows with its lists — `generate --views` (Rust)**: `decode_into` removes the copies of a decode, not the size of its result: a `{Codec}<'a>` holds each bounded list as a `BoundedList<T, N, Inline>`, so it is as large as its lists can be whatever the wire held, and a path that keeps many of them, or only reads a few fields, pays for the maximum each time. With `--views` every Rust codec also gets a `{Codec}View`, additive beside `{Codec}` (the type, `decode`, `decode_into` and the owned mirror are unchanged, and without the option no byte of the output moves). A view holds a scalar, a string or a bytes field as the codec does, an embedded body or a variant arm as its own view, and a bounded list as a `ListView<'a, W, K>`: the frame from the list's first entry on, the entry count, and the `K` flag inputs a walk starts with, `W` being a marker type the generator writes for the list (`{Codec}{Field}Walk`, a `ListWalk` that says how an entry is read), so the list holds no function and is covariant in `'a`: a view decoded from a buffer that lives long can be lent for a shorter time. `ListView` offers `len()`, `iter()` and `get(i)`; each walk decodes the entries again, and `get(i)` walks from the start, so a reader that reads a list twice pays twice. `XView::decode(cursor, <flag inputs>, <tag>)` and `decode_into` take the arguments `decode` takes and are built by one scan that decodes every entry once to check it: the frames `decode` accepts a view accepts, and every other frame gets the same error (`TooManyElements`, a chain cut short or run past its depth, an undeclared enum value), so a walk afterwards cannot fail. Fields gated on `<chain>.has(..)` are decided in that scan. A codec with no list, embedded body or variant has nothing a view would hold differently, so `{Codec}View` is an alias of it, which lets a parent name the view of a body without knowing which kind it is. Like `--owned-origin` the option is a property of a set of documents: a parent's view names the view of each codec it lists, embeds or dispatches to, so every document of the set is generated with it. Measured on a 64-bit host: the Zenoh request codec is 672 bytes and its view 240, the response 472 and 200, a chain bounded at 8 entries 208 and 48. Writing stays on the builder form: `{Codec}` is what a sender fills and encodes. A view converts into it in place, `XView::into_builder(&self, &mut out)`, which builds each embedded body, variant arm and list entry in the destination where it lives (a codec with an alias view gets the same method, so a parent calls it on any body), and `XView::encode(&self, w, <flag inputs>)` writes the canonical wire straight from the view, walking each list, with the refusals `{Codec}::encode` has. It does not copy the span the view was decoded from, so a frame `decode` accepted in a non-canonical form is not passed on as it came. `docs/adr/0049` holds the reasoning and the measurements on `thumbv7em-none-eabihf`.

**Reading a frame through one reader — `SceReader` (Rust)**: a Rust decode reads its frame through a `SceReader` that `SceCursor::read_frame` makes where the cursor stands. Every read is total: where the frame cannot give what a read asks, the read returns the zero of its type (an array of zeros for `take_array::<N>`, so an index of a constant below `N` still has no bounds check) and records the refusal; the first refusal recorded is the frame's, and every read after it is a no-op that consumes nothing. A body therefore has no `?` and no early return, a nested body (`read_into`, `read`) returns nothing to its parent, and `decode_into` answers the reader's verdict once: `Ok` for the frames a decode that returns at its first refusal accepts, the same first error for every other, the same bytes consumed on success. A loop the frame counts tests the failure at its head, so a refused frame costs what the code is, not what the frame says. A value past a capacity is noted in the reader and the reads go on; the verdict is `CapacityExceeded` only where nothing was refused. The cursor moves past a frame read whole (on `Ok` and on `CapacityExceeded`) and stays where it was on any other refusal. A view is built once, as a value, from what its reads return, so no arm of a view holds a default body before its body is read; a `ListView` walk reads each entry with the same total read, inlined, and tests the reader once an entry. The eager form installs an arm or makes an optional list present only where its destination does not hold it already. `docs/adr/0128` holds the reasoning.

**A peeked variant read by its dispatch** (docs/adr/0202): a codec that is one variant dispatching on a peeked byte (`<sce:peek-byte>`), with no field of its own and no input, whose every arm and catch-all is the body of another codec read with no input, is read by its dispatch as well as by its decode. The dispatch peeks the frame's first byte, reads the body of the arm its tag names from where the frame starts, as the decode reads it, and hands it to the visitor's method of that arm, whose answer is the dispatch's; no value of every arm is made. Each method is `visit` and the name the arm's body is imported as, spelled as the language spells a method (`visit_codec_zenoh_push`, `VisitCodecZenohPush`, `visitCodecZenohPush`); the catch-all's is `other`, handed the tag no arm names (in the type of such tags where the backend's value holds one) and the catch-all's body. Rust reads views (`{Codec}View::dispatch(cursor, visitor)`, and `dispatch_with(cursor, hook, visitor)`, which reads the arm with the chain hook and hands the method the hook too, and `dispatch_by(admission, cursor, hook, visitor)`, which reads it by an admission the caller names as a type, `ByDocument` or `BySet`, whatever set the cursor carries, and hands the method the hook as a `JudgedBy` of it), so only the arm's view is on the stack; C++ has `dispatch(cursor, visitor)` over a template visitor answering `Decoded<typename Visitor::Out>`, C11 `{codec}_dispatch(cursor, visitor, ctx)` over a `{codec}_visitor_t` table of functions, Go `Dispatch{Codec}[R]`, Kotlin `{Codec}.dispatch(cursor, visitor): Decoded<R>`, Python `{Codec}.dispatch(cursor, visitor)`, Swift `{Codec}.dispatch(&cursor, &visitor)`. The cursor moves past the frame only where the arm's body was read whole; a refused frame is handed to no method and leaves the cursor where it starts. An arm under a build feature (docs/adr/0072) is a method of the builds that hold it, and in a build without it a frame of its tag is handed to `unbuilt` with its first byte, nothing of it read, which refuses it with `variant-arm-not-built` unless the visitor answers for it (a provided method in Rust and Swift, a member a C table may leave `NULL`). `sce-build/crates/emit/src/forge/generator/arm_dispatch.rs` decides which codecs are read so, and names the methods, for every backend. Held by `sce-build/tests/a_peeked_variants_read_is_its_dispatch.rs`, and run in Rust by the `dispatch` modules of `forge_source_round_trip` and `forge_feature_gated_arm` in both builds of the feature.

**Sharing the buffer a value was decoded from — `generate --owned-origin` (Rust)**: `try_into_owned_in` builds each byte and text container from a borrowed slice alone, so it can only copy; a host that receives a frame into shared storage (a reference-counted buffer, an arena slot) and wants the decoded message to *share* the frame has nowhere to say so. The option adds a second projection to each borrowed codec's owned mirror, `try_into_owned_in_origin::<S>(&origin)`, for a profile that implements `OriginStorage` (`type Origin: ?Sized`, and nothing else) beside its `Holds*` impls. The projection hands the slice **and** the origin it was decoded from to the container the profile holds that field in, and the container builds itself: `FromOrigin<O>::from_origin(&origin, &[u8])` for a byte container, `FromOriginStr<O>::from_origin_str(&origin, &str)` for a text one. A container that shares refers back to the origin however it chooses, and `forge-runtime`'s `subrange_of(base, sub)` answers "where in the buffer is this slice" for it; a container that copies says so in one line, with `copy_from_origin` or `copy_str_from_origin`. Since a profile answers `HoldsBytes<Tag>` / `HoldsStr<Tag>` tag by tag, one profile can share a frame-sized payload and copy a short piece of metadata beside it: what the projection asks for each field is `OriginBytes<Tag>` / `OriginStr<Tag>`, which every profile whose container for that tag has such a constructor answers (a blanket impl; a profile does not implement them), and the generator bundles them per codec in a `{Codec}Origin` trait declared with the projection, beside `{Codec}Storage`, holding each embedded, repeated or dispatched codec's `{Inner}Origin` as `{Codec}From<'f>` holds its `{Inner}From<'f>`. A profile's origin type is best its own: the orphan rule then admits `impl FromOrigin<MyFrame> for GrowBytes`, which a runtime container needs to be held by it. Nothing about the sharing is this crate's: it is `no_std`, takes no position on reference counting, and ships no profile that uses an origin — the profile, and so the `Arc` or the arena, is the consumer's. `Heap` and `Inline` implement nothing new, and `Inline` has no origin to refer to. There is no copying default: no container builds itself from an origin unless its impl says how, so a profile that forgot to choose for a field is a compile error at the projection, not a projection that reports success while sharing nothing (docs/adr/0077 §7, amendment of 2026-11-15). What a slice that is *not* part of the origin should do — a default field is the empty slice, a test passes a literal — is the container's to decide (copy, or `CodecError`), and a container must not assume.

The option is off by default and, off, leaves every generated byte as it was; on, it only **appends** the projection (the property is tested across the whole codec corpus). It is a property of a set of documents: a projection calls the same projection on the codecs it embeds, repeats or dispatches to, so each of them is generated with the option, and a document that was not fails in the host compiler of the generated parent, not in the generator, which sees one document at a time. An owned value does not remember its origin, so `transcode_in` between profiles still copies.

```xml
<scxml sce:kind="codec" sce:encode-may-fail="true" sce:default-endian="big">
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in" sce:length="8"/>
    <data id="serviceId" sce:type="uint8" sce:direction="out"
          sce:byte="0" sce:bit-offset="0" sce:bit-size="8"/>
    <data id="dtcSeverity" sce:type="uint8" sce:direction="out"
          sce:byte="1" sce:bit-offset="4" sce:bit-size="4"/>
    <data id="dtcStatus" sce:type="uint8" sce:direction="out"
          sce:byte="1" sce:bit-offset="0" sce:bit-size="4"/>
    <data id="dtcCode" sce:type="uint32" sce:direction="out"
          sce:byte="2" sce:bit-size="24"/>  <!-- sce:bit-offset defaults to 0; inherits big endian from document default -->
  </datamodel>
</scxml>
```

**Codegen** (C++):
```cpp
struct DtcResponse {
    uint8_t  serviceId;
    uint8_t  dtcSeverity;
    uint8_t  dtcStatus;
    uint32_t dtcCode;

    // decode: a truncated frame is refused as NeedMoreBytes
    static Decoded<DtcResponse> decode(const uint8_t* raw, size_t len) {
        if (len < 5) return CodecError::NeedMoreBytes;
        return DtcResponse{
            .serviceId   = raw[0],
            .dtcSeverity = (raw[1] >> 4) & 0x0F,
            .dtcStatus   = raw[1] & 0x0F,
            .dtcCode     = (raw[2] << 16) | (raw[3] << 8) | raw[4]
        };
    }

    // encode: the serialized bytes, or none of a value past the bits of a field
    std::optional<std::vector<uint8_t>> encode() const {
        if (dtcSeverity > 15 || dtcStatus > 15 || dtcCode > 0xFFFFFF) return std::nullopt;
        return std::vector<uint8_t>{
            serviceId,
            static_cast<uint8_t>((dtcSeverity << 4) | (dtcStatus & 0x0F)),
            static_cast<uint8_t>((dtcCode >> 16) & 0xFF),
            static_cast<uint8_t>((dtcCode >> 8) & 0xFF),
            static_cast<uint8_t>(dtcCode & 0xFF)
        };
    }
};
```

#### 4.6.1 `sce:encoding="cbor"` — one CBOR map

A codec whose root carries `sce:encoding="cbor"` writes one CBOR map
(RFC 8949) instead of fields at byte positions. Each entry is a `<data>`
element of its `<datamodel>` keyed by `sce:key`:

```xml
<scxml sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="envelope">
  <datamodel>
    <data id="raw"     sce:type="bytes"  sce:direction="in"/>
    <data id="id"      sce:type="bytes"  sce:key="0" sce:length="16" sce:direction="out"/>
    <data id="source"  sce:type="string" sce:key="1" sce:max-size="262144" sce:direction="out"/>
    <data id="pattern" sce:type="enum:PatternKind" sce:key="3" sce:direction="out"/>
    <data id="deadline" sce:type="optional&lt;uint64&gt;" sce:key="12" sce:direction="out"/>
  </datamodel>
</scxml>
```

| Attribute | Meaning |
|---|---|
| `sce:codec-format` | The format the document is written in, on its root: `2`, the only one read (below). |
| `sce:key` | The entry's map key, `0`–`255`: one byte of the map up to `23`, and two past it. Unique within the codec. |
| `sce:type` | Any type of the one type grammar (docs/adr/0101, section 1; docs/adr/0086 section 1 with docs/adr/0092's `union:<alias>`), at any depth, every bound in the type: a text with no bound, at any depth, is refused (`validation/attribute-rule-violated`). Rust prints an entry of every type, and C++ of every type but a decimal (docs/adr/0101, Landing order steps 4a and 4b, and "A decimal", below). The other backends print an unsigned integer (`uint8`–`uint64`), `bool`, `string[N]` (a CBOR text string), `bytes[N]` (a byte string), `enum:<alias>` (the integer of its declared number, major type 1 below zero, checked against the enum's declared values) and a bounded list of records `list<record:R>[N]` (below), or `optional<T>` over one of them; an entry of any other type is read and judged, and each of them refuses its codec by name (`generate/unsupported-feature`, naming the entry and the type) until its printer lowers it (docs/adr/0101, section 5.4). A bare type is an entry a decode of a map without this key refuses; `optional<T>` is an entry that may be absent, in every language (docs/adr/0055, section 8). |
| `sce:length` | On a `bytes` or `optional<bytes>` entry that writes no bracket: the exact length, which is also its bound (`bytes[L]`); any other length is refused on decode and on encode. Beside a bracket it is `validation/incompatible-attributes`. |
| `sce:max-size` | On a top-level `string` or `bytes`: the legacy spelling of the bracket on its type (docs/adr/0101, section 1.3), read as that bracket with the `sce:limit` beside it and reported as `validation/bound-attribute-superseded`; `sce-codegen bound-spelling` moves it into the type. Not with `sce:length`, nor beside a bracket. |

**Codec format.** A CBOR or content-line codec document says on its root which
spelling of absence it is written in, `sce:codec-format="2"` (docs/adr/0055,
section 8). Format 2 is the only one read and generated: a bare `sce:type` is an
entry that must be present and `optional<T>` one that may be absent, and
`sce:required` is no part of it (written there, it is
`validation/attribute-rule-violated`, which names the two spellings of what it
meant). Format 1, the spelling the codecs had before, left `sce:required="true"`
on an entry that must be present and nothing on one that may be absent, the
reverse of every other place a type is written; a codec of bare types only was a
codec of optional entries there and of required entries here, so no document can
be told from one in the other spelling by its entries. A document that declares no
`sce:codec-format`, or `="1"`, is therefore refused, never read, as
`validation/codec-format-superseded` on its root: the record's fix is the
document's own rewrite, the `sce:type` of every entry (`sce:required="true"`
becomes the bare type, and no `sce:required`, or `="false"`, becomes
`optional<T>`). `sce-codegen codec-format <document>` prints the document so
rewritten and leaves every other byte as written. Any other value is
`validation/invalid-attribute`, naming `2`. The refusal of format 1 is part of the
grammar and has no end: a document written years ago and built for the first time
today is refused and told its rewrite, as one built the day after. A positional
codec declares no format, since none of its fields is absent by a declaration of
its own (a field is left out by `sce:present-if`); written there, the attribute is
`validation/sce-attribute-unread`.

**A list of records.** An entry may hold a bounded list of records
(docs/adr/0085, Landing order step 3a): `sce:type="list&lt;record:R&gt;[N]"`,
or `optional<…>` over one, read by the one type grammar of docs/adr/0086, so
its bound is written in its type (`[N]`, `[name=N]` with a limit name, or a lower
count `[M..N]`), a list with no bound is refused as every unbounded type is, and
`R` names an `<sce:import kind="event-schema">` of the codec. `sce:length` and
`sce:max-size` are refused on it. On the wire it is a definite-length array of
at most `N` items, each one CBOR map of every field of `R`, keyed by the field's
id as a text string and written in the order RFC 8949 §4.2.1 sorts the keys'
encodings (a shorter key first), each value as docs/adr/0086 section 9.2 writes
its type. That order is decided once, in the codec's encode plan, a tree over
each entry's type (`CborPlan`, docs/adr/0101 §5.1), and every backend prints
it as planned. A decode refuses an array past `N` items or below the lower count, an
item that is no map, a key of a record given twice and a field absent, each as
`CborOutOfRange`, `CborWrongType`, `CborDuplicateKey` or `CborRequiredKeyMissing`, and skips a key
of a record its schema does not declare. A record of no field, and one whose
schema no import resolves, are refused by name (`generate/unsupported-feature`)
before any language renders. A backend that does not print every type writes a
record a list holds as a map of unsigned integers, `bool`s, texts and byte
strings, each bounded by its type, and refuses one with a field of any other
type by name, the field named. The size the build counts for the entry is
`C(list<record:R>[N])` of the size calculus (docs/adr/0086, section 2.1): the
array's head and `N` times the record's largest map. A list with a lower count
makes the encode refusable (a value of fewer records), so its codec declares
`sce:encode-may-fail="true"`.

A record is the payload type the event schema's own unit declares
(`<Schema>Payload`), the one type every algorithm that holds the record names
too: the codec brings the schema's unit into scope as it brings an enum's, reads
and writes the record's map by functions of its own scope, and declares no record
type of its own, so the schema is generated beside the codec. That unit holds a
text and a byte string in the bounded types of their bounds on Rust and C++, and
in the language's own string and vector, which carry no bound, on Kotlin, Go,
Python and Swift: a record with a byte string makes the encode refusable
(a byte string past its bound), so its codec declares `sce:encode-may-fail="true"`
as for a lower count, one document for every language. C11's unit holds a byte string in the buffer of its bound
beside its length (`sce_static_bytes_<N>_t`), which a list the codec holds by
value owns: the read fills both and the write refuses a length past the bound.

Rust generates the list: each in `BoundedList<<schema>::<Schema>Payload, N>`
(docs/adr/0086, section 7.4), which holds no more than `N` on every profile, so a
list past its bound cannot be made and the encode refuses nothing for its count.
The source interface lends the list by reference, and the owned mirror holds it as
the view does.

Rust prints every entry from the codec's plan (docs/adr/0101, Landing order step
4a): a signed integer as `i8`–`i64` and a float as `f32` or `f64`, each read
within its type; a list as `BoundedList<T, N>` of its element's type, an absent
element of `list<optional<T>>` written as `null`; a record as its schema's
payload type and a union as the type of its union's unit (section 5.3). Each
record and union document the codec reaches is read, written and, where a value
of it can be refused, checked by one function of the codec's module named for
the document (`decode_record_<document>`, `encode_union_<document>`,
`check_record_<document>`), shared wherever it is met, and the module brings in
every document those functions name (`use super::<document>;`). A value inside
a list is held in the bounded types of a composition (docs/adr/0086, section
7.1), so the encode refuses only a list below its lower count and a byte string
a record's field holds past its bound. A map that requires a record or a union
has no value by default, and so no `new` and no `Default`. The corpus's
`codec_cbor_composed` (`tests/forge/conformance/codec_cbor_composed/`) holds the
printer to its cases, its variant encodings and its rejects
(`backends/rust/forge-conformance/tests/forge_cbor_composed.rs`).

C++ prints every entry from the codec's plan as Rust does (docs/adr/0101,
Landing order step 4b): a signed integer as `int8_t`–`int64_t` and a float as
`float` or `double`, each read within its type and presented by value; a list, a
record and a union held in the type a schema unit holds it in (section 5.3) and
lent by `const` reference: a list as `::SCE::Forge::OwnedList<T, N, Heap>` of its
element's type and the storage its elements lie in (docs/adr/0086, section
16.12), an absent element of `list<optional<T>>` a `std::optional`
written as `null`, a record as its schema's `<Schema>Payload` and a union as the
struct of its union's unit, inside a `std::optional` where the entry may be
absent. A text or a byte string entry keeps its view within its bound (`Text<N>`,
`Bytes<N>`). Each record and union document the codec reaches is read, written
and, where a value of it can be refused, checked by one static function of the
codec's `Composites` struct named for the document (`decode_record_<document>`,
`encode_union_<document>`, `check_record_<document>`), shared wherever it is met;
the header of each document the codec imports includes those of the documents it
names. A value inside a list is held in the bounded types of a composition
(docs/adr/0086, section 7.4), and a record's text and byte string in the
`OwnedText` and `OwnedBytes` of their bounds, all in the storage `Heap`, the one
a codec's record names its schema's payload in
(`<Schema>Payload<::SCE::Forge::Heap>`, docs/adr/0086, section 16.12), so the
encode refuses only a list below its lower count, before the first byte; the
check of a record's byte string, which its document's totality names on every
lane, finds none past its bound. The corpus's `codec_cbor_composed` holds the printer to its
cases, its variant encodings and its rejects
(`backends/cpp/forge-runtime/tests/conformance/cbor_composed_generated_test.cpp`).

A backend whose language's list, string and byte array carry no bound generates
the list in its own list of the schema's payload, read and written by functions
private to the codec, and its encode refuses a count past the bound or below the
lower count, and a text or byte string of a record past its bound, with
`CborOutOfRange`, as it refuses a text entry past its `sce:max-size`. The
reference's types hold those upper bounds, so they are no refusal the codec
declares; a lower count is, on every backend alike:

- Kotlin: `List<<Schema>Payload>`, the functions private members of the codec's
  companion object.
- Swift: `[<Schema>Payload]`, the functions private static members of the codec's
  struct; a refused read throws as Rust's returns (`cborOutOfRange`,
  `cborMalformed`, `cborRequiredKeyMissing`).
- C11: `struct { uint32_t len; <Schema>Payload_t items[N]; }` in the codec's
  struct (with `bool present` first where the entry may be absent), each text of
  a record the buffer of its bound ended by its terminator, the functions
  `static inline` in the header, prefixed with the codec's name. A read refuses a
  text that carries the terminator's byte, as an optional text entry's does, and
  a write a text whose buffer holds no terminator at its bound; the array holds
  `N` items, so what is refused is a `len` past `N`. `<NAME>_MAX_BYTES` counts
  each list at its bound.
- Go: `[]<schema>.<Schema>Payload`, the functions unexported in the codec's
  package and named for the codec; a refused read returns Rust's error
  (`ErrCborOutOfRange`, `ErrCborWrongType`, `ErrCborDuplicateKey`,
  `ErrCborRequiredKeyMissing`).
- Python: `list[<schema>.<Schema>Payload]`, the functions private static methods
  of the codec's class; a write refuses a record's number past its width too, a
  Python `int` holding none, as it refuses an entry's.

Every backend generates the list. `cbor_codec::lowers_record_list` keeps one arm
per backend: a backend it does not name refuses such a codec by name, and a
broadcast log over one with it.

**A decimal.** An entry may be a `decimal(P, S)` (docs/adr/0162, D8), or hold one at
any depth of its type, on Rust, the lane that serves one: it is held, presented and
read by value in the type of `sce_forge_runtime::portable::decimal` its digits need.
Its one form is the decimal fraction of RFC 8949 §3.4.4, `4([-S, c])` over its
coefficient `c`: 2.50 as a `decimal(9, 2)` is `c4 82 21 18 fa`. A coefficient past 64
bits is a bignum of tag 2 or 3 with no leading zero byte. The exponent is written
though the type fixes it, so a reader that holds no schema reads the number. A decode
reads every decimal fraction whose value is a value of the type, whatever exponent,
head or leading zero bytes its sender chose, and rounds none: a value with a fraction
digit past `S`, one of more digits than `P` and a mantissa past 128 bits in two's
complement are `CborOutOfRange`, and any other item (a number, a text, another tag, an
exponent that is no plain integer) is `CborWrongType`. An encode refuses no decimal.
Every other backend refuses the codec by name, naming the lanes that serve one
(`generate/unsupported-feature`), a decimal reached through a record or a union of
another document included. The corpus's `codec_cbor_decimal`
(`tests/forge/conformance/codec_cbor_decimal/`) holds the printer to its cases, its
variant encodings and its rejects
(`backends/rust/forge-conformance/tests/forge_cbor_decimal.rs`).

**Wire rules.** Encode writes a definite-length map of the entries present,
in ascending key order, every head in its shortest form (RFC 8949 §4.2.1,
deterministic encoding) — so two backends given the same value write the
same bytes. Decode takes the keys in any order and skips a key the codec
does not declare, its value included (nested maps and arrays too, to a
nesting depth of 16). Decode accepts a head that is not in its shortest form:
what it reads is the value, and a sender that wrote it longer said the same
thing. It names each refusal by the class RFC 8949 §1.2 puts it in
(docs/adr/0101 §3.3): an item that is not well-formed, or of indefinite
length, which the codec's profile of definite lengths does not hold, is
`CborMalformed`; an item of a major type, a simple value or a tag its place
does not take (a key that is not an unsigned integer, a record's key that is
not a text, a value of another CBOR type than its entry declares, `null`
under an optional entry's key, a tagged item where no decimal stands) is
`CborWrongType`; a declared key given twice is `CborDuplicateKey`; a required key that is absent is
`CborRequiredKeyMissing`; a value its width cannot hold is `CborOutOfRange`;
and an exact-length byte string of another length is `CborWrongLength`.

**A record whose schema grew.** A record a CBOR codec holds is read as every
reader of a delivery reads an event schema that grew (docs/adr/0044;
docs/SCE_ACCEPTED_SUBSET.md, "An event schema that grows"): a map a build of
an earlier revision wrote lacks the keys of the fields a later revision
added, and a decode built at the later revision reads it. Where a record's map
lacks a field's key:

- a field a later revision added (`sce:since`) that declares `sce:default`
  reads its default, and a list a later revision added, which declares none,
  reads the empty list, as the lift reads a delivery that lacks the field;
- an optional field reads absent, at every revision. A codec spells absence by
  leaving the key out (docs/adr/0101, sections 2.1 and 2.5), so a writer of the
  later revision whose field is absent and a writer of an earlier revision
  that never had the field write the same map, and a default the field
  declares is not read here: reading it would read the first writer's absence
  as a value. The lift, whose wire spells absence `null`, reads that default
  where a delivery lacks the key; this is the one place the lift and a CBOR
  decode part, and every reader of a CBOR map, the record codec below among
  them, reads an absent optional field as absent;
- a field of the first revision that is not optional is refused as
  `CborRequiredKeyMissing`: every writer of every revision writes it.

The generator spells each default once, as its deterministic CBOR, in the
codec's plan (`CborField::default`), and every backend's decode reads those
bytes with the reader of the field's own value, so a default is held to every
rule a written value is held to and there is no second reader of it, as the
lift reads its defaults with the reader of a delivery. A record a COSE
operation of the standard host signs, verifies, seals or opens by name
(`sce:payload`, docs/adr/0109, D9) is read by the runtimes' record codec
(`sce_rust_runtime::record_cbor`, `common/RecordCbor.h`) from the description
the build hands it (`payload_record::describe`), and that description carries,
for each field, the same bytes, made by the same function
(`encode_plan::lacked_value`) the plan's are: the hexadecimal text of them for
a field a later revision added, `null` for every other field. The record
codec reads them with the reader of the field's own value and refuses a
description whose default is no value of its field or is followed by a byte,
so a record the machine of an earlier revision signed verifies, at the later
revision, to the record the printed codec of the same schema reads from the
same bytes, and one that lacks a field of the first revision is no record
(`not_a_record`). The record codec is no second reader: it reads one set of
bytes by one rule. Every backend that
lowers the record applies the rule: Rust and C++ for a record at any depth,
and Go, Kotlin, Python, C11 and Swift for a record a list holds (docs/adr/0085,
Landing order step 3a). The encode writes every field of the reader's
revision, a defaulted field under its key. None of this departs from the one
deterministic form of docs/adr/0101: that form is what an encode writes, and
a decode is variation-tolerant within the profile (section 3); the map of a
record of an earlier revision is that revision's deterministic form, valid
and well-formed, and what the decode reads from it is a value of its own
revision. The corpus's `codec_cbor_composed` holds Rust and C++ to the rule:
a variant of a record of its first revision read with its defaults and
written again with each default under its key, and a reject of one that lacks
its field of the first revision. The codec's own map has no revisions:
`sce:revision`, `sce:since` and `sce:default` are read on an event schema
only, so an entry a codec gains after its first peers were built is an
`optional<T>` entry, which a map of an older writer leaves absent.

The runtimes of Rust, Go, Swift and C11 hold the items the rest of
docs/adr/0101 builds on, each with its tests (`cbor_runtime_test` on C11,
the module's tests on Rust, `cbor_test.go`, `CborTests.swift`): a signed
integer, major type 0 or, below zero, major type 1, read within its type's
range; a float written in the shortest of half, single and double precision
that holds it exactly, a NaN as `f9 7e 00`, and read in any precision that
holds the value, a `float32` refusing a double no single is exactly as
`CborOutOfRange`; and a union's head, a map of one entry keyed by its case's
variant name, refused as `CborUnionEntries` when it holds no entry or more
than one and as `CborUnknownVariant` when its key names no case. A
generated codec reads and writes a signed integer as a value of an enum whose
carrier is signed; none reads a float or a union from these yet.

**Refused on a CBOR codec** — each is a position, and a map has none:
`sce:byte`, `sce:bit-offset`, `sce:bit-size`, `sce:endian`,
`sce:default-endian`, `sce:length-field`, `sce:length-arith`,
`sce:present-if`, `sce:dma-burst-align`, and the `<sce:field>`,
`<sce:flags>`, `<sce:repeat>`, `<sce:tlv-chain>`, `<sce:embed>`,
`<sce:variant>`, `<sce:flag-inputs>` and `<sce:test-vector>` elements.

An indefinite-length item is refused as malformed; the hand-written Mesh
envelope codec never writes one.

**Generation.** Rust generates a CBOR codec: a struct of the entries (an
optional one as `Option<T>`, `string` and `bytes` as views of the input),
`decode(&mut SceCursor)` — which moves the cursor only when the whole map
decoded — `encode(&mut impl SceSink)` and `encode_to_vec()`, every CBOR item
read and written by the runtime's `sce_forge_runtime::cbor`. A Rust map with a
string or a byte string borrows the buffer it was read from (`Name<'a>`), and,
since every one of them states its bound (a bracket, `sce:max-size`, or the
`sce:length` of an exact byte string), it also has the owned mirror
`{Name}Owned<S>` of a positional codec: each such entry is held in what the storage profile answers for its tag,
which on `Inline` is its bound, `try_into_owned_in::<S>()` copies them (a profile
that holds less refuses with `CodecError::CapacityExceeded`), `as_borrowed`, `transcode_in`, `encode` and `encode_to_vec` are the positional
mirror's, and the mirror implements the codec's source interface so that it is
written as the view is. With `generate --owned-origin` the mirror also has
`try_into_owned_in_origin::<S>(&origin)`, as every other Rust owned mirror does:
a string is built by what the profile answers for its tag,
`OriginStr<Tag>::str_from`, and a byte string by `OriginBytes<Tag>::bytes_from`,
each at its bound, through the `{Name}Origin` trait declared beside it, and the option appends it after
the rest of the module without changing a byte of the output without it. A
string or byte string that states no bound is refused at its type (docs/adr/0101,
section 1.3), so no map lacks a mirror for that reason, and a map of scalars
borrows nothing; a queue, a bounded collection or a broadcast log over an element stores
the mirror, at the inline profile, where it exists. The refusals are
typed: `CborMalformed`, `CborWrongType`, `CborDuplicateKey`,
`CborRequiredKeyMissing`, `CborWrongLength`, `CborTooDeep`, `CborOutOfRange`,
and the existing `InvalidUtf8` /
`UndeclaredEnumValue`. Kotlin generates the same codec as a data class (an
optional entry nullable, `bytes` a `ByteArray`), `encode(SceSink):
CodecError?`, `encodeToByteArray(): ByteArray?` and `decode(SceCursor)`,
which answers a `Decoded`, refused with the kind that refused the map
(docs/adr/0099, amendment of 2026-11-16), and leaves the cursor where it was
on a refusal; `com.sce.forge.runtime.Cbor` holds its items.
C++ generates a struct of owned values (an optional entry `std::optional<T>`,
`string` a `std::string`, `bytes` a `std::vector<uint8_t>`), a static
`decode(SceCursor&)` that reads a copy of the cursor and assigns it back only
when the whole map decoded, `encode(SceSink&)` and `encode_to_vec()`, which
answers `std::nullopt` when encode refuses; a decode answers a
`::SCE::Forge::Decoded`, refused with the kind that refused the map, and
encode's refusals are `CodecError::CborOutOfRange` and `CborWrongLength`. `sce/forge/cbor.h` holds its items, rule for rule the
Rust runtime's (`cbor_runtime_test`). Go generates a struct of owned values
whose optional entries are `optional.Of[T]` of the Go forge runtime — the type a
statechart's `optional<T>` variable is, so an absent byte string and a present
empty one stay two values and a value read from the map is taken whole by such a
variable — with `Decode<Name>(*codec.SceCursor)`, which
moves the cursor only when the whole map decoded, `Encode(codec.SceSink)` and
`EncodeToBytes() ([]byte, error)`; its refusals are the typed
`codec.ErrCborMalformed`, `ErrCborWrongType`, `ErrCborDuplicateKey`,
`ErrCborRequiredKeyMissing`, `ErrCborWrongLength`, `ErrCborTooDeep` and
`ErrCborOutOfRange`, and `codec/cbor.go` holds its items.
Python generates a dataclass (an optional entry `Optional[T] = None`) whose
`decode(cursor)` raises the `CodecError` subclass that refused the map, with
the cursor returned to where it was (`SceCursor.mark` / `reset`), and whose `encode` / `encode_to_bytes` raise
`sce_forge_runtime.cbor.CborOutOfRange` or `CborWrongLength` for a value past
its bound, an integer past its declared width among them: a Python `int`
carries no width of its own. `sce_forge_runtime.cbor` holds its items.
An enum is the integer of its declared number, major type 1 below zero
(docs/adr/0101 §2.1), so an enum whose carrier is signed writes and reads a
negative number on every backend, and its encode refuses no value of it.
The backends are held to the same bytes and the same refusals by one oracle —
the conformance harness's `codec_cbor_map` round-trip cases, whose absent
optional entries are JSON `null`, and its reject vectors. Rust and Kotlin are
also held to the hand-written C++ Mesh codec's golden envelope
(`forge_cbor_codec`, `CborCodecTest`); the generated C++ codec's own hold to
it arrives with the commit that replaces the hand-written one.

C11 generates a struct with no allocation: a text or byte string of a bare type
is a fixed array the size of its `sce:max-size` (or `sce:length`) beside a
`<name>_len`, and an `optional<T>` entry is the `sce_optional_<elem>_t` of its
element (`sce/c/forge/optional.h`, docs/adr/0055), present when its `present`
member is true and holding its value in `value` — the one struct a statechart's
variable of the same type is held in, so a value read from a codec is taken
whole by one. An optional text is the buffer of its bound ended by its
terminator, with no length beside it (`sce_static_string_<N>_t`), and an
optional byte string that buffer and its length (`sce_static_bytes_<N>_t`);
as a C string cannot hold the byte it ends at, a decode of an optional text that
carries a U+0000 refuses with `SCE_FORGE_CODEC_CBOR_OUT_OF_RANGE`, as a value
that does not fit its entry. `<name>_decode(cursor, out)` returns the status and moves the cursor only when
the whole map decoded, writing through `out` — never into a local copy, since
a struct whose strings are declared large does not fit a stack — so `*out`
holds no value to read after any status but `SCE_FORGE_CODEC_OK`, as a
positional C11 decode; `<name>_encode` and `<name>_encode_to_buf` beside
`<NAME>_MAX_BYTES`, the most the map encodes to: `C` of the codec
(docs/adr/0101 §4.1), each number at the longest head its type takes (a
`uint8` two bytes, a closed enum its longest declared number), each text, byte
string and list at its bound, the deployment's capacity where it gives one, so
the largest value encodes to exactly that many bytes, and a broadcast log's slot
over the codec is sized by the same `C`. Its refusals are the statuses
`SCE_FORGE_CODEC_CBOR_MALFORMED`, `_REQUIRED_KEY_MISSING`, `_WRONG_LENGTH`,
`_TOO_DEEP` and `_OUT_OF_RANGE`, and `sce/c/forge/cbor.h` holds its items, the
skip walking a fixed stack rather than recursing.

Every backend generates a CBOR codec. What still refuses one, by name
(`generate/unsupported-feature`), is a document C11 cannot hold: a text or
byte string entry with neither `sce:max-size` nor `sce:length`, which has no
fixed array to live in — every other backend's string grows. The generator's
refusal and the conformance harness's schedule read one answer
(`cbor_codec::refusal`), so a fixture runs exactly where it generates.

#### 4.6.2 A field gated on the entries of a chain — `<chain>.has(<value>)`

A message can lay a field out one way when an entry of a given kind is in an
earlier `<sce:tlv-chain>` and another way when it is not, with no bit in any
header saying which. `sce:present-if` reads the chain directly:

```xml
<sce:tlv-chain id="extensions" type="entry" sce:byte="1" max-depth="4"
               terminate-on="entry-flag"
               entry-flag-name="more" entry-id="header.kind"/>
<sce:field id="payload_len" sce:type="uint64" sce:byte="2" sce:bit-size="vle"
           sce:present-if="!extensions.has(0x2)"/>
<sce:repeat id="slices" type="slice" sce:byte="3" count="slice_count"
            max-count="4" sce:present-if="extensions.has(0x2)"/>
```

`<chain>.has(<value>)` is true when an entry the chain decoded has the
identifier `value` (decimal, `0x` or `0b`). It is an atom of the gate's
formula (below) and reads wherever a flag predicate reads. A chain that is
itself gated off holds no entries, so `has` is false for it.

**A gate is a formula** (docs/adr/0100 §1.3). `sce:present-if` takes a
boolean algebra over the flags, the inputs and the chains the codec reads:

```
predicate  := disjunct ( "||" disjunct )*
disjunct   := unary ( "&&" unary )*
unary      := "!" unary | primary
primary    := "(" predicate ")" | comparison | atom
comparison := operand ( "==" | "!=" ) integer
atom       := carrier "." flag | input | chain ".has(" integer ")"
operand    := carrier "." flag | input
```

`!` binds tightest, then a comparison, then `&&`, then `||`; integers are
decimal, `0x` or `0b`, and whitespace between tokens is not significant. A
string that is no sentence of the grammar is
`validation/attribute-rule-violated`, naming why. A flag or an input is a
truth value only where it is one bit wide: a wider one is read only through a
comparison, a one-bit one never through one (one spelling for one test), and
the constant of a comparison fits the operand's width; each is
`codec/predicate-operand-width`, naming the operand and its width. Every gate
written before the formula, a disjunction of clauses each negated or not, is a
sentence of it with the truth table it had
(`sce-build/tests/an_existing_predicate_denotes_what_it_did.rs`).
Two gates are the same gate, as the co-gating of a gated list and its count
or a gated field and its length asks, where they hold for the same values of
what they read, however they are written. On encode, `c.f` and `!c.f` derive
the flag from the presence; a formula, not one clause, whose atoms are two or
more one-bit flags of the codec's own carriers that no other gate reads and
that compares nothing is a group with an arm for each assignment of the flags
that satisfies it (docs/adr/0065 §6 R4c, widened), and an arm of no field for
each assignment that does not where there is more than one, so the flags are
derived from the arm; every other formula is a check, which the encode refuses
as `PresentIfMismatch`. Every backend prints the disjunctions of clauses it
printed before; a codec that holds any other formula is refused by name on
every backend (`generate/unsupported-feature`, naming the field and the
formula) until that backend's step of docs/adr/0100, and so is a codec or a
document that imports one.

**The chain says where an entry keeps its identifier.** `entry-id` is the
grammar of `sce:length-field` for a value inside another field:
`<carrier>.<flag>` names a multi-bit flag of the entry codec's flags carrier,
and a bare name one of its unsigned integer fields (on the wire whatever the
entry holds, so not itself gated). A chain some predicate reads must declare
it. It is judged where the import is resolved, because the entry codec is
another document: the flag or field must exist, a flag must be multi-bit, and
every value a predicate looks for must fit the identifier's width — a value it
cannot hold makes the predicate false for every message.

**An identifier can leave flags out of its field.** A field that is itself a
flags carrier is one byte of several parts, and not all of them tell a kind.
When a chain ends on a flag of its entries (`terminate-on="entry-flag"`), that
continuation flag is set on every entry but the last, so the byte that holds
the identifier is a different value for the same kind depending on where in the
chain the entry stands. `entry-id-except` names the flags the identifier does
not include:

```xml
<sce:tlv-chain id="extensions" type="entry" sce:byte="1" max-depth="4"
               terminate-on="entry-flag"
               entry-flag-name="Z"
               entry-id="header" entry-id-except="header.Z"/>
<sce:field id="payload_len" sce:type="uint64" sce:byte="2" sce:bit-size="vle"
           sce:present-if="!extensions.has(0x12)"/>
```

The identifier is the field with those bits cleared, so `has(0x12)` is true for
an entry whose header is `0x12` and for one whose header is `0x92`, and
`!has(0x12)` is true for an entry that shares the low bits but not the rest —
a different kind. `entry-id` names the whole field (`header`, not
`header.ext_id`), and `entry-id-except` is a whitespace-separated list of
`<field>.<flag>`, each a flag of that same field. Which bits the flags occupy is
read from the entry codec's own layout, so the mask is not written a second time
and cannot disagree with the flags. Two refusals are specific to it: a flag the
field does not declare, and a value a predicate looks for that has one of the
left-out bits set (the refusal names the bit and the value without it). A chain
without the attribute reads its identifier whole, and its generated code is
unchanged.

`!(<a>.has(<v>) || <a>.has(<w>))` reads, as `!<a>.has(<v>) && !<a>.has(<w>)`
does, as a formula; a group that lists several spellings of one identifier is
what `entry-id-except` is for.

**Decode and encode read the same predicate.** The decoder binds one boolean
per identifier a predicate looks for, right after the chain, and each gated
field tests it. The encoder binds the same booleans from the value it is
encoding and, before writing the first byte, checks that every gated field is
given exactly when its predicate holds. A message whose chain says "slices
follow" and whose payload is a plain byte string is two descriptions of one
wire; it is refused (`CodecError::PresentIfMismatch` on Rust and C++,
`CodecError.PresentIfMismatch` on Kotlin, `codec.ErrPresentIfMismatch` on Go,
`PresentIfMismatch` raised on Python), and the sink is untouched. The facades
that returned bytes outright (`encode_to_vec` and kin) return a `Result`, an
`optional`, a `([]byte, error)` or `null` for a codec such a predicate gates,
and are unchanged for every other codec.

The same check is made for every gate the encoder cannot derive a flag from,
not only a chain's: a flag input the caller supplies, a disjunction or another
formula no group derives, a comparison of a flag wider than one bit. A field
gated on one flag of a carrier field of the codec
is not checked, because the carrier is a field of the value being encoded and
the encoder is given it as it is.

C11 holds a gated field in the optional value of its element, so it makes the
same check and refuses with `SCE_FORGE_CODEC_PRESENT_IF_MISMATCH`.

**A chain closed by an entry flag holds an entry.** Every entry of such a chain
but the last has the flag set, so the chain is one entry or more, gated or not.
Every backend's decode reads its first entry whatever follows the place the
chain starts, and a frame that ends before that entry is short, as one that
ends after an entry whose flag is set is: the decode fails as it fails on any
frame cut short. A chain that ends with the frame stops where the frame ends
and may hold none (docs/adr/0065 §6 R7).

A chain that ends only when the frame does (`terminate-on` not `entry-flag`)
leaves nothing after it to gate, so `entry-id` on one is refused — unless it has
an `<sce:entry-flag-bind>` (§4.6.3) or states which entries it admits (§4.6.5),
each of which reads the identifier and needs no field after the chain.

#### 4.6.3 An entry codec that takes a flag

A chain applies one entry codec to every entry, and a `<sce:repeat>` applies one
element codec to every element. That codec can declare `<sce:flag-inputs>` the
way the body of an `<sce:embed>` does, and the parent binds each one where it
imports the codec:

```xml
<sce:import src="entry.scxml" kind="codec" as="entry">
  <sce:flag-bind input="wide" source="head.W"/>
</sce:import>
<sce:flags id="head" sce:type="uint8" sce:byte="0" sce:bit-size="8">
  <sce:flag name="W" bit="0"/>
</sce:flags>
<sce:tlv-chain id="entries" type="entry" sce:byte="1" max-depth="4"
               terminate-on="entry-flag"
               entry-flag-name="Z"/>
```

`source` is a flag of a carrier of the parent (`head.W`) or, as a bare name, a
flag-input the parent was itself given. The generated code hands the bound
value to the entry at every decode and every encode, on every backend, and the
entry lays itself out by it (`sce:present-if="wide"` and `"!wide"` in the entry).
A chain and a repeat, plain or gated, hand it alike. Every flag-input an entry
codec declares must be bound (`codec/flag-input-unbound`), and a carrier the
bind names has to be declared before the first field that consumes the import —
the decoder reads the carrier byte before it reaches the entries
(`codec/flag-bind-carrier-after-embed`, which also covers a repeat and a chain).

A value bound at the import is one value for the whole chain or repeat: every
entry is handed the same flag.

**An input wider than one bit** (docs/adr/0100 §1.4).
`<sce:flag-input name="enc" width="2"/>`: `width` is 1 to 64, and any other is
`validation/attribute-rule-violated`. The input is a parameter of the decode and
the encode of the smallest unsigned type that holds the width, its value its low
`width` bits. The parent binds it as it binds a one-bit one, to a flag of a
carrier of the parent or a flag-input of the parent of the same width
(`codec/flag-bind-width-mismatch`). A gate reads a wider input only through a
comparison (`sce:present-if="enc == 2"`, section 4.6.2), and a value says one
only through a body or an arm that it is handed to and that says it, never
through a gate. An `<sce:entry-flag-bind>` binds only a one-bit input, adjacency
being a truth value, and is `validation/attribute-rule-violated` on a wider one.
Every backend refuses a codec that declares a wider input by name
(`generate/unsupported-feature`) until its step of docs/adr/0100, and so a
codec or a document that imports one.

**An input that depends on the entry before.** Some wires lay an entry out by
what came just before it: an extension that is only a marker, and the extension
after it, whose body is not the one it has without the marker. No carrier the
parent has read says so; only the chain, while it reads, can know. The chain
supplies such an input itself, with a child element:

```xml
<sce:tlv-chain id="entries" type="entry" sce:byte="1" max-depth="4"
               terminate-on="entry-flag"
               entry-flag-name="Z" entry-id="header.ext_id">
  <sce:entry-flag-bind input="after_marker" previous-entry-id="0x4"/>
</sce:tlv-chain>
```

`after_marker` is a flag-input of the entry codec (`sce:present-if="after_marker"`
and `"!after_marker"` in the entry, as for any other). It is 1 for an entry whose
immediately preceding entry has the identifier `0x4` — the identifier the chain's
`entry-id` names, with the flags `entry-id-except` leaves out left out — and 0 for
every other entry, the first included. It is adjacency and not membership: the
entry two places after the marker is not after it. The generated decoder rewrites
the value from each entry it has just read, and the encoder walks the same values
over the entries it writes.

An input has one source: the `<sce:flag-bind>` on the import, or an
`<sce:entry-flag-bind>` of the chain, never both, and the same input twice is
refused; both kinds can be used for different inputs of one entry codec. The
chain must declare `entry-id`, whose width the value has to fit and whose
left-out bits it cannot carry, which is what makes a value no entry can have a
refusal and not a bind that is never 1. A chain that ends only with the frame
(`terminate-on` not `entry-flag`) may declare `entry-id` when it has such a bind:
the bind reads the identifier, and it needs no field after the chain. An input
that only the chain supplies is unbound for any other consumer of the same entry
codec — an embed, a repeat, another chain, a variant arm — and is refused there
as `codec/flag-input-unbound`.

#### 4.6.4 `sce:encoding="content-line"` — one RFC 5545 component

A codec whose root carries `sce:encoding="content-line"` reads and writes one
component of RFC 5545 content lines instead of fields at byte positions
(`docs/adr/0010`). The root names the component, and each entry is a `<data>`
of its `<datamodel>` that names a property:

```xml
<scxml sce:kind="codec" sce:encoding="content-line" sce:codec-format="2" sce:component="VEVENT" name="event">
  <datamodel>
    <data id="raw"         sce:type="bytes"  sce:direction="in"/>
    <data id="uid"         sce:type="string" sce:property="UID"     sce:max-size="256"/>
    <data id="summary"     sce:type="optional&lt;string&gt;" sce:property="SUMMARY" sce:value="text" sce:max-size="512"/>
    <data id="dtstart"     sce:type="string" sce:property="DTSTART" sce:max-size="32"/>
    <data id="dtstartTzid" sce:type="optional&lt;string&gt;" sce:property="DTSTART" sce:param="TZID" sce:max-size="64"/>
    <data id="rrule"       sce:type="optional&lt;string&gt;" sce:property="RRULE" sce:max-size="256"/>
    <data id="exdate"      sce:type="optional&lt;string&gt;" sce:property="EXDATE" sce:max-count="64" sce:max-size="32"/>
  </datamodel>
</scxml>
```

| Attribute | Meaning |
|---|---|
| `sce:codec-format` (root) | The format the document is written in: `2`, the only one read (below). |
| `sce:component` (root) | The name between `BEGIN:` and `END:`. Letters, digits and hyphens. |
| `sce:property` | The property the entry reads and writes. Matched case-insensitively on decode, written as declared. Letters, digits and hyphens. |
| `sce:type` | `string`, an integer (`uint8`–`uint64`, `int8`–`int64`), `bool` (`TRUE`/`FALSE`) or `enum:<alias>`, or `optional<T>` over one of them. A parameter is a `string` or an `enum:<alias>`, or `optional<T>` of one. A bare type is an entry a decode of a component without the property, or whose property lacks the parameter, refuses; `optional<T>` is an entry that may be absent, in every language, and for a parameter of a repeated property, absent from each line that exists (docs/adr/0055, section 8). A parameter of a bare type belongs to a property of a bare type, except on a repeated property, where it is required of each line that exists. An enum entry is written and read by the text its variant declares (`docs/adr/0015`; below), and takes none of a string's `sce:max-size`, `sce:value="text"`, `sce:separator` and `sce:max-values`. |
| `sce:value="text"` | On a `string` value: an RFC 5545 TEXT, so `\\`, `\;`, `\,` and `\n` are escapes on both sides. Without it the value is carried as written — a date-time, an `RRULE` and a URI are not TEXT. |
| `sce:param` | The entry is the named parameter of the property `sce:property` names, not its value. It follows the entry of that property. On a repeated property it is a field of the record each line becomes, optional or required per line (`docs/adr/0014`). |
| `sce:max-size` | On a `string`: the most bytes it holds, after unescaping, where the protocol states one. Without it the text is as long as its sender writes it (docs/adr/0077 §7). Written as a number, or as `name=N` where a deployment moves it (§4.6, "A bound a deployment chooses"). |
| `sce:repeated="true"` | On a `string` or enum value: the property may occur on several lines of a component, and the entry is a list of them in line order, or of line records when the property declares a parameter or a separator (`docs/adr/0014`). |
| `sce:max-count` | Beside `sce:repeated="true"`, at least 2: the most lines of the property a component holds, where the protocol states one. Written alone it is refused, naming `sce:repeated`. Written as `sce:max-size` is. |
| `sce:separator` | On a `string` value: `,` or `;`, the character that cuts the value of one line into a list of values. Not on a parameter, an integer or a `bool`. (`docs/adr/0014`) |
| `sce:max-values` | With `sce:separator`, at least 2: the most values one line holds, where the protocol states one. `sce:max-count` counts lines and this counts the values of one; neither stands for the other. Written as `sce:max-size` is. |

A bound the protocol states is the language: past it a line is refused on every
backend (`line-too-long`, `line-too-many`). Where it states none, a backend whose
texts and lists grow holds what the sender wrote, and C11, which holds each in
an array, holds it at the capacity a deployment gives it, and refuses the codec
at generation where the deployment gives none, naming the entry and the
declaration it lacks.

**Wire rules.** These are written once, here, and every backend's runtime
implements exactly them; the conformance corpus holds each to the same bytes.

*Encode.* The codec writes `BEGIN:<component>`, then the entries that are present
in declaration order, then `END:<component>`, every line ending in CRLF. An entry
that is not present is not written (an optional entry that is absent, a list with
no value); a list writes one line per value, in order. A property's line is its
name, each present parameter as `;<name>=<value>` in declaration order, `:` and
the value. A parameter that is present while its property is not has no line to
stand on and is refused (`line-required-missing`).

- *Values.* A `bool` is `TRUE` or `FALSE`; an integer is its decimal digits with a
  leading `-` when negative and no `+`; a `string` is written as it is, or, for
  `sce:value="text"`, with `\` written `\\`, `;` as `\;`, `,` as `\,` and a line
  feed as `\n`. A value longer than its `sce:max-size` is refused
  (`line-too-long`) before it is written; a list longer than its `sce:max-count`
  is refused (`line-too-many`).
- *No control character.* A value holds no control character — U+0000–U+0008,
  U+000A–U+001F and U+007F — except that a TEXT writes its line feed as `\n`; a
  string that held a line break would write a second property, so it is refused
  (`line-bad-value`). A parameter value holds no `"` for the same reason: it is
  refused (`line-bad-value`) rather than written between quotes it would end.
- *Parameters.* A parameter value that holds `:`, `;` or `,` is written between
  double quotes; any other is written as it is.
- *Folding.* A physical line is at most 75 octets. The writer cuts a line before
  the *unit* that would take it past 75 octets, and writes CRLF and one space
  there; the space counts toward the next line's 75. A unit is one UTF-8
  character, or the two octets a TEXT escape writes for one, so a cut never
  splits a character or an escape.

*Decode.* A line ends in CRLF or LF. A line that starts with a space or a tab
continues the line before it: the line break and that one character are removed
(unfolded) wherever the sender cut. Decode skips lines up to the first
`BEGIN:<component>` (the name and the component are compared without regard to
case), so a `VCALENDAR` around it is no concern of the codec's, and reads to the
matching `END:<component>`. The cursor ends after that line.

- *A line* is a name of letters, digits and hyphens, then `;` and parameters or
  `:` and the value. A line of the component with no name, or no `;` or `:` after
  it, is refused (`line-malformed`). Properties are matched to entries without
  regard to case.
- *Nested components.* A `BEGIN:` line opens a component the codec does not read
  (`VALARM`); its lines are skipped, unread, through its `END:`. An `END:` that is
  not this component's, at the top level, is refused (`line-malformed`).
- *Truncation.* An input that ends before the `END:<component>` line, or before
  `BEGIN:<component>`, is `need-more-bytes`. A last line with no line break counts
  only if it is that `END:` line; any other is cut short.
- *Properties the codec does not declare* are skipped after their name and are not
  judged any further.
- *Parameters of a declared property.* Each is `;<name>=<value>`: a value is a
  quoted string (no `"` inside) or text up to `;`, `:`, `,` or `"`; anything else
  — no `=`, an unterminated quote, text after the closing quote — is
  `line-malformed`. A parameter an entry declares holds one value: a second,
  after a `,`, is `line-bad-value`; the same parameter twice in one line is
  `line-too-many`. A parameter no entry declares is skipped.
- *Values.* A `string` is the unfolded text to the end of the line, unescaped
  for `sce:value="text"` — `\\`, `\;`, `\,`, `\n` and `\N` are the escapes, and
  an unescaped `;` or `,` is read as itself. A value holds no control character
  but a tab (`line-bad-value`), is valid UTF-8 once unescaped (`line-bad-value`),
  and is at most `sce:max-size` octets then (`line-too-long`). A `\` followed by
  any other character, or ending the value, is `line-bad-escape`. A `bool` is
  `TRUE` or `FALSE` in either case; an integer is an optional `+` or `-` and
  digits, in the range of its type, a `-` only on a signed type
  (`line-bad-value` otherwise).
- *Counts.* A property of a single-valued entry that occurs twice, and a list past
  its `sce:max-count`, are `line-too-many`. The check is made on the property's
  line before its parameters and its value are read.
- *Required.* After `END:<component>`, a required property that never appeared, or
  a required parameter of a property that did, is `line-required-missing`.

Decode raises the first failure in line order; an input that breaks two rules is
refused for the one met first.

*Line records and lists of values (`docs/adr/0014`).* A repeated property that
declares a parameter reads each of its lines into a record of that line, holding
the parameters the line carries and its value; a parameter is optional or
required per line (a required parameter of a repeated property needs no required
property: it is required of each line that exists), and a line that lacks a
required one is `line-required-missing`, raised at that line once its parameters
are read and before its value is. A parameter is read as a single-valued
property's is: a declared one is kept, an undeclared one is skipped, a declared
one holds one value and appears once. With `sce:separator` the value of a line is
a list: it is cut at the separator **before** it is unescaped, and for a TEXT a
separator preceded by `\` is part of the value (`a\,b,c` is the two values `a,b`
and `c`), while any other value has no escape and every separator cuts. The parts
are judged left to right and the first failure is the line's: a part past
`sce:max-values` is `line-too-many`, an empty one (`a,,b`, `,a`, `a,`, a value of
nothing) is `line-bad-value`, and any other is unescaped and held to
`sce:max-size`. Encode writes a record's present parameters in declaration order,
then `:` and its values joined by the separator with no space; a TEXT value writes
its escapes as it always does, so a value that holds the separator is escaped and
is still one value on the way back, while a value that is not a TEXT has no
escape, so one that holds the separator, and any empty value of a list, is
`line-bad-value`. A record with no value, and a required list with none, is
`line-required-missing`. An entry with no parameter declared and no separator
keeps the shape it had, a list of values.

| Failure | Wire name | Raised for |
|---|---|---|
| `NeedMoreBytes` | `need-more-bytes` | the input ends before the component does |
| `LineMalformed` | `line-malformed` | a line, a parameter or an `END:` the grammar above does not admit |
| `LineRequiredMissing` | `line-required-missing` | a required property or parameter absent; on encode, a parameter given without its property |
| `LineTooMany` | `line-too-many` | a repeated single-valued property or parameter, or a list past `sce:max-count` |
| `LineTooLong` | `line-too-long` | a value past `sce:max-size` |
| `LineBadEscape` | `line-bad-escape` | a TEXT escape other than `\\`, `\;`, `\,`, `\n`, `\N` |
| `LineBadValue` | `line-bad-value` | a control character, invalid UTF-8, an integer or `bool` the entry cannot hold, a parameter of more values than one, a `"` in a parameter value |

A component decoded and encoded again does not carry the properties the codec
does not declare: `.ics` here is an import and export format, not a store.

**Refused on a content-line codec** — each is a position or belongs to another
encoding: `sce:byte`, `sce:bit-offset`, `sce:bit-size`, `sce:endian`,
`sce:default-endian`, `sce:length-field`, `sce:length-arith`, `sce:present-if`,
`sce:dma-burst-align`, `sce:key`, `sce:length`, and the `<sce:field>`,
`<sce:flags>`, `<sce:repeat>`, `<sce:tlv-chain>`, `<sce:embed>`, `<sce:variant>`,
`<sce:flag-inputs>` and `<sce:test-vector>` elements. Two entries of one property,
two parameters of one name on a property, a parameter with no entry of its property
before it, a `sce:separator` other than `,` or `;`, `sce:max-values` without a
separator, a `sce:max-values` below 2, `sce:max-count` without
`sce:repeated="true"`, and a `sce:separator` on a parameter, an integer or a
`bool`.

**Generation.** Rust generates a content-line codec as `{Codec}In<S>`, generic over
the storage profile `S` (docs/adr/0077 §7): each text, list of lines, line of
values and line record is held in what `S` answers for its tag, and optional
entries are `Option`. `{Codec}` is `{Codec}In<DefaultStorage>` where `Inline`
holds every entry, that is where each has its bound; at `Inline` a text is held
at its `sce:max-size` and a list at its `sce:max-count` or `sce:max-values`, so
neither direction allocates, and at `Heap` they grow. A value is unescaped as it
is read, so the struct borrows nothing from its input. Decode
and encode call the runtime's `sce_forge_runtime::content_line` (the reader, the
writer and every rule of the section above) and spell none of the grammar.

Kotlin generates it as a data class: a `String`, a `MutableList<String>` for a
list, `null` for an absent optional entry, and the runtime's `ContentLineReader`
and `ContentLineWriter` for the grammar. Its decode answers a `Decoded`, refused
with the `CodecError` of the rule that refused, and the cursor is left where it
was.

C++ generates it as a struct of `std::string`, `std::vector<std::string>` for a
list and `std::optional` for an absent optional entry, over
`sce/forge/content_line.h`. Its decode answers a `Decoded`, refused with the
`CodecError` of the rule that refused, and leaves the cursor where it was; each
read of the runtime's `Reader` and `Property` answers its own `Decoded`. An
encode refusal is a
`CodecError` (`LineTooMany`, `LineTooLong`, `LineBadValue`,
`LineRequiredMissing`); a value that is not UTF-8 is refused on encode as the
decode would refuse it.

Go generates it as a struct of `string`, `[]string` for a list and `optional.Of[T]`
for an entry or parameter that may be absent, over `codec.ContentLineReader` and
`codec.ContentLineWriter`. Its decode returns the typed error of the rule that
refused (`codec.ErrLineMalformed`, `ErrLineRequiredMissing`, `ErrLineTooMany`,
`ErrLineTooLong`, `ErrLineBadEscape`, `ErrLineBadValue`, or `ErrNeedMoreBytes`),
unwrapped, and leaves the cursor where it was.

Python generates it as a dataclass of `str`, `List[str]` for a list and `None`
for an absent optional entry, over `sce_forge_runtime.content_line`. Its decode
raises the `CodecError` subclass of the rule that refused (`LineMalformed`,
`LineRequiredMissing`, `LineTooMany`, `LineTooLong`, `LineBadEscape`,
`LineBadValue`, or `NeedMoreBytes`) and leaves the cursor where it was; its encode raises
the typed error of the rule (`LineTooLong`, `LineBadValue`, ...), and holds an
integer to its declared width, which a Python `int` does not carry itself.

C11 generates it over `sce/c/forge/content_line.h`, with no allocation: a string is
a `char` array of what this node holds of it beside its length, a list an array of
them beside a count (`<name>_count`), and an optional entry or parameter the
`sce_optional_<elem>_t` of its element (`sce/c/forge/optional.h`, docs/adr/0055),
present when its `present` member is true and holding its value in `value`, a
text as the buffer of what it holds ended by its terminator. What a node holds is
the capacity the deployment gives each container in its `codecs:` block, by the id
a Rust profile's tag is named by (`<id>`, `<id>_value`, `<id>_values`), or the bound
where it gives none; a container with neither is refused at generation, naming it
(docs/adr/0077 §7). Decode answers the status of the rule that refused
(`SCE_FORGE_CODEC_LINE_MALFORMED`, `_REQUIRED_MISSING`, `_TOO_MANY`, `_TOO_LONG`,
`_BAD_ESCAPE`, `_BAD_VALUE`, or `_NEED_MORE_BYTES`) and leaves the cursor where it
was. A component inside every bound and past what is held is read whole, and is
`SCE_FORGE_CODEC_CAPACITY_EXCEEDED` only when no rule refuses it, as Rust answers
`CapacityExceeded`. `<NAME>_MAX_BYTES` is the most a component encodes to at what
is held, folds and escapes included, so a buffer of that size never overflows.

A codec that gives a line a record or a list of values (a repeated property that
declares a parameter, or a `sce:separator`) is generated by every backend
against the same vectors (`docs/adr/0014`). A record is a type of its own,
`<Codec><Entry>Line` (`<codec>_<entry>_line_t` in C11), holding the parameters
of the line and its `value`, or its `values` for a separator; a required entry of
any list shape needs at least one line.

**An enum entry** (`sce:type="enum:<alias>"`, `docs/adr/0015`) is a closed
vocabulary written and read by the text its variant declares, as a property's
value, a repeated property's value or a parameter. The text of a variant is the
`sce:text` of its `<sce:variant name="needsAction" value="0" sce:text="NEEDS-ACTION"/>`
in the enum document, else its declared name; it is the ASCII letters, digits
and `-` of an RFC 5545 `iana-token` and unique in its enum under ASCII case
folding, which the enum document holds for an explicit `sce:text` and the codec
holds for every variant it reads by name. The enum's `sce:underlying-type` is
unsigned: the codec holds a variant's number beside its text without a sign, so an
entry of an enum whose type is signed is refused at the entry
(`validation/attribute-rule-violated`), on every backend. Decode matches the value, once its quotes are
taken off, against the texts ASCII case-insensitively and gives the variant of
the first; a text no variant declares, or a value longer than the longest text,
is `line-bad-value`, and so it is for an open enum (`sce:strict-variants="false"`),
because a carrier that no text names has no wire form. Encode writes the text as
the enum declares it, case included, and a value of an open enum that no variant
declares is `line-bad-value`. The field is the enum's own type and a required
entry starts at the first declared variant, as a CBOR enum field does. No
backend's enum type carries the text: the codec carries a table of the texts and
the carrier values they stand for, and takes the variant through the enum's own
`from_underlying`. Every backend's runtime matches the text on read and writes
it from the same table, and a backend that holds its codec in fixed storage (Rust,
C11) reads the value into a buffer one byte longer than the longest text, so a
value that fills it is longer than every text and names no variant. A C11 struct
is zero-initialised, so a required enum entry there starts at the carrier's zero,
which a closed enum may not declare; a decode fills it, and it is the one place the
starting value is not the first variant.

Every backend generates it, and the generator's refusal and the conformance
harness's schedule read one answer (`content_line_codec::refusal`). The vectors
every backend is held to (`codec_content_line_event` in
`numerical_reference.json`) are written by an independent model of this page
(`tests/forge/conformance/content_line_model.py`).

#### 4.6.5 Which entries a chain admits — `unknown-mandatory`

A protocol's extension chain often says, per entry, whether its reader must
understand it: an entry its reader does not know is skipped where it is not so
marked, and refuses the whole message where it is. The chain states that rule
once, as data (docs/adr/0173 decision 5):

```xml
<sce:tlv-chain id="extensions" type="entry" sce:byte="1" max-depth="4"
               terminate-on="entry-flag" entry-flag-name="Z"
               entry-id="header" entry-id-except="header.Z"
               unknown-mandatory="refuse" mandatory-flag="header.M">
  <sce:known id="0x1" mandatory="false"/>
  <sce:known id="0x2" mandatory="true" repeat="refuse"/>
</sce:tlv-chain>
```

`mandatory-flag="<carrier>.<flag>"` names a one-bit flag of the carrier
`entry-id` reads, the bit that marks an entry mandatory. Each `<sce:known>`
names an identity the chain knows (at most 64): `id`, its `entry-id`
(§4.6.2) with the mandatory flag clear (decimal, `0x` or `0b`), and
`mandatory`, required, the mark its entries bear, as an extension's
declaration states its number and whether it is mandatory. The identity the
chain knows is the two together, whole, as the wire carries it
(docs/adr/0199, amendment of 2026-12-10): an entry whose mandatory flag is not
the one its identity states is an entry of an identity the chain does not
know. `repeat` says what a second entry of it does: `repeat="last"` (the
default) shows every occurrence in chain order, so a hook that keeps by
identity holds the last; `repeat="refuse"` refuses the frame at the second
occurrence. An entry of an identity the chain does not know is refused where
it is marked mandatory and read past where it is not.

**One statement.** `unknown-mandatory="refuse"` is the head; it states
`mandatory-flag` and `entry-id`, and `mandatory-flag` and `<sce:known>` are its
parts, stated with it or not at all (`codec/chain-admission-incomplete`). A
`<sce:known>` without `mandatory` is `validation/missing-attribute`. An
identity named twice is `codec/chain-known-id-duplicate`. Where the import is
resolved: a `mandatory-flag` that is no one-bit flag of the identity's carrier
is `codec/chain-mandatory-flag-not-carrier-bit`, and a known identity with a
bit outside the identity, or with the mandatory flag set, is
`codec/chain-known-id-outside-identity`. A chain that ends with the frame may
declare `entry-id` for its admission alone.

**Who judges it.** The rule is a participant's of the traffic. A Rust view's
read judges each entry before its chain hook is shown it (docs/adr/0130), in
the chain's scan table (`ChainAdmit` beside the `ChainScanTable`): an unknown
mandatory entry or a refused repeat is the frame's verdict,
`CodecError::ChainEntryRefused`; an unknown entry not marked mandatory is read
past, counted in the list as the walk yields it, and not shown. The read's
cursor carries the set its chains are judged by (docs/adr/0229, D2): the
document's own where it names none, another by `SceCursor::admitting`, and none
for an observer of the traffic, `SceCursor::observing`, whose hook is shown
every entry. The entry refused is the cursor's to answer,
`SceCursor::refused`. The eager
decode reads what the peer sent, every entry, as an observer does. Only the
Rust backend shows a chain's entries to a hook, so every other backend refuses
a codec that states admission, and every document that imports one, by name
(`generate/unsupported-feature`). The Rust backend refuses one whose scan reads
no table (a chain that carries a test of the entry before it, or whose end flag
is of another carrier than its identity) by name as well.

### 4.7 validator

Range check, rate-of-change detection, plausibility verification. Validator has minimal internal state (previous values for rate-of-change).

**Kind boundary**: condition produces a single boolean with no explanation. Validator produces a result with a failure reason, supports multiple rule types (range, rate-of-change, plausibility), and may hold state for rate-of-change tracking. Use `condition` for simple guards; use `validator` when the caller needs to know *why* validation failed.

Validation rules are expressed as `sce:` attributes on `<data>` elements — each rule is co-located with the field it validates:

```xml
<scxml sce:kind="validator">
  <datamodel>
    <data id="rpm" sce:type="uint16" sce:direction="in"
          sce:range-min="0" sce:range-max="8000"
          sce:max-delta="500" sce:sample-interval="100ms"/>
    <data id="engineState" sce:type="string" sce:direction="in"/>
    <data id="valid" sce:type="bool" sce:direction="out"
          sce:plausibility="rpm === 0 || engineState !== 'STOP'"/>
  </datamodel>
</scxml>
```

- `sce:range-min`, `sce:range-max` — bounds check on the input field. Either or both may be omitted (open-ended range).
- `sce:max-delta` — rate-of-change threshold per call
- `sce:sample-interval` — documents expected call frequency (codegen does not time-scale)
- `sce:plausibility` — cross-field boolean expression on the output `<data>` element

**Codegen** (C++):
```cpp
struct RpmValidator {
    uint16_t prevRpm_ = 0;

    struct ValidationResult {
        bool valid;
        std::string reason;
    };

    ValidationResult validate(uint16_t rpm, const std::string& engineState) {
        if (rpm > 8000)
            return {false, "rpm_out_of_range"};
        uint16_t delta = (rpm > prevRpm_) ? (rpm - prevRpm_) : (prevRpm_ - rpm);
        if (delta > 500)
            return {false, "rpm_rate_of_change_exceeded"};
        if (!(rpm == 0 || engineState != "STOP"))
            return {false, "plausibility_failed"};
        prevRpm_ = rpm;
        return {true, ""};
    }
};
```

**State-update rule**: the internal sample memory (`prevRpm_` above) advances **only on a successful validation**. Every failure case leaves `prevRpm_` unchanged so the next call still compares against the last *valid* sample. This is verified by the stateful oracle sequences in the cross-language conformance harness (see §6.6): a failing step implicitly asserts that the following step sees the previous `prevRpm_`.

**Per-field rate-of-change memory**: when multiple input fields carry `sce:max-delta`, each gets its own previous-value slot, and all slots update atomically on a successful validation — if any field fails, no field advances. `validator_signed_roc` in the conformance catalog exercises this with a two-field `(speed, altitude)` sequence.

**Return struct layout**: every forge validator currently returns `ValidationResult { valid: bool, reason: string }`. The shape is declared per-fixture in the conformance manifest as a `StructField` list, so adding a new return field (e.g. a severity level) is purely a catalog change — the per-language fragment iterates the declared fields and generates per-field assertions without hard-coding names.

### 4.8 filter

Signal filtering — moving average, low-pass, debounce. Filter configuration is expressed as `sce:` attributes on the output `<data>` element.

**Filter types**: `moving-average`, `low-pass`, `debounce`

**Moving average** — sliding window average:
```xml
<scxml sce:kind="filter">
  <datamodel>
    <data id="rawTemp" sce:type="float64" sce:direction="in"/>
    <data id="filtered" sce:type="float64" sce:direction="out"
          sce:filter="moving-average" sce:window="5"/>
  </datamodel>
</scxml>
```

**Low-pass** — exponential smoothing (alpha = smoothing factor, 0..1):
```xml
<scxml sce:kind="filter">
  <datamodel>
    <data id="rawSignal" sce:type="float64" sce:direction="in"/>
    <data id="smoothed" sce:type="float64" sce:direction="out"
          sce:filter="low-pass" sce:alpha="0.1"/>
  </datamodel>
</scxml>
```

**Debounce** — value must be stable for N consecutive samples:
```xml
<scxml sce:kind="filter">
  <datamodel>
    <data id="rawButton" sce:type="bool" sce:direction="in"/>
    <data id="stable" sce:type="bool" sce:direction="out"
          sce:filter="debounce" sce:window="3"/>
  </datamodel>
</scxml>
```

**Codegen** (C++, moving-average) — the filter algorithm comes from `sce_forge_runtime`. The generated file only binds the configuration (window size, type) and exposes the kind-specific method signature:

```cpp
#include <sce/forge/filter.h>

struct TempFilter {
    SCE::Forge::MovingAverage<double, 5> impl_;

    double update(double rawTemp) { return impl_.update(rawTemp); }
    void reset()                  { impl_.reset(); }
};
```

The class templates `MovingAverage<T, Window>`, `LowPass<T>`, and `Debounce<T, Window>` are header-only and live in `sce_forge_runtime`. Per-file generated content is limited to the wrapper struct name and the input/output type — the algorithm body itself is shared. See §2.1 for the runtime library policy.

### 4.9 interpolation

1D/2D table interpolation with axis definitions. Axis breakpoints are `sce:axis-{input_id}` attributes on the output `<data>` element; the table values are the element's text content (row-major for 2D).

**Interpolation methods**: `linear` (1D), `bilinear` (2D)
**Out-of-bounds**: `clamp` (default) | `extrapolate` | `error`

**1D example** (single axis):
```xml
<scxml sce:kind="interpolation">
  <datamodel>
    <data id="rpm" sce:type="uint16" sce:direction="in"/>
    <data id="torqueLimit" sce:type="float64" sce:direction="out"
          sce:interpolation="linear" sce:out-of-bounds="clamp"
          sce:axis-rpm="800 1200 2000 3000 4000 6000">
      120.0 145.0 200.0 230.0 210.0 180.0
    </data>
  </datamodel>
</scxml>
```

**2D example** (two axes, row-major values):
```xml
<scxml sce:kind="interpolation">
  <datamodel>
    <data id="rpm" sce:type="uint16" sce:direction="in"/>
    <data id="load" sce:type="uint8" sce:direction="in"/>
    <!-- Values are row-major: first axis (rpm) = rows, second axis (load) = columns -->
    <data id="injectionTime" sce:type="float64" sce:direction="out"
          sce:interpolation="bilinear" sce:out-of-bounds="clamp"
          sce:axis-rpm="800 1200 2000 3000 4000 6000"
          sce:axis-load="10 25 50 75 100">
      2.1 3.0 4.5 5.8 7.0
      2.5 3.5 5.0 6.5 8.0
      3.0 4.2 6.0 7.8 9.5
      3.5 5.0 7.0 9.0 11.0
      3.8 5.5 7.5 9.5 12.0
      4.0 5.8 8.0 10.0 12.5
    </data>
  </datamodel>
</scxml>
```

- `sce:axis-{id}` — axis breakpoints (space-separated), where `{id}` matches an input `<data>` id
- Text content — interpolation values (space/newline separated)
- Axis order determines row-major interpretation: first `sce:axis-*` = rows, second = columns

**Codegen** (C++):
```cpp
#include <sce/forge/interpolation.h>

struct InjectionMap {
    static constexpr double AXIS_RPM[]   = {800, 1200, 2000, 3000, 4000, 6000};
    static constexpr double AXIS_LOAD[]  = {10, 25, 50, 75, 100};
    static constexpr double VALUES[6][5] = { /* ... */ };

    static double lookup(uint16_t rpm, uint8_t load) {
        return SCE::Forge::bilinear(AXIS_RPM, AXIS_LOAD, VALUES,
                                    static_cast<double>(rpm),
                                    static_cast<double>(load));
    }
};
```

The `linear<N>` and `bilinear<Rows, Cols>` function templates are header-only and provided by `sce_forge_runtime`. Per-file generated content is limited to the configuration arrays (axes, values) and the kind-specific `lookup()` signature derived from input/output `<data>` declarations. See §2.1.

### 4.10 timer

**One** periodic timer per document, with an optional event-driven reset and an optional state-exit cancel. The period and the fired event are element *bodies*; the two lifecycle hooks are elements with one attribute each. This kind declares no `<datamodel>` and no `<data>`.

> **Naming note**: This kind is named `timer`, not `scheduler`, to avoid collision with SCE Mesh's `IScheduler` interface. `IScheduler` controls *how and when state machines process events* (tick-based vs event-driven execution model). The `timer` kind generates *periodic task timing logic* — a different abstraction level.

```xml
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="timer" name="TesterPresent" version="1.0">
  <sce:period>2s</sce:period>
  <sce:fire-event>TesterPresent</sce:fire-event>
  <sce:reset-on event="DiagRequestSent"/>
  <sce:cancel-on state-exit="SessionActive"/>
</scxml>
```

- `<sce:period>` — **required** body text. An integer and a unit suffix, one of `us` / `ms` / `s` / `m` (`700ms`, `2s`). Stored in microseconds. A period shorter than the target machine's `scheduler.tick_period_us` is refused (`timer/period-below-tick-rate`), because the cooperative scheduler dispatches at most one timer per tick.
- `<sce:fire-event>` — **required** body text. The event fired on every expiry.
- `<sce:reset-on event="..."/>` — optional. Emits a hook that cancels and restarts.
- `<sce:cancel-on state-exit="..."/>` — optional. Emits a hook that cancels.

⚠ **Periodic is the only schedule this kind has.** There is no one-shot, so a deadline — *"if no reply arrives within 700 ms, warn"* — needs `<sce:cancel-on>` to be expressible at all:

- **With a state whose exit ends the window**, a deadline IS a `timer` document. Arm it on entry, and `<sce:cancel-on state-exit="..."/>` closes the window on the way out — whether the work finished early or the fired event itself drove the exit. The second expiry stays periodic but becomes unreachable, so exactly zero or one fire is observed.
- **Without such a state**, it is not. A bare 700 ms `timer` fires every 700 ms forever. Express that deadline as a delayed `<send>` in a `statechart` document, which is the kind that owns an event scheduler, and `<cancel>` it when the reply arrives.

⚠ The host owes the wiring either way: `start()` is the only entry that arms the timer, and the hooks below do nothing until something calls them.

⚠⚠ `SCE::Forge::ITimer` below does declare `startOneShot`, and this section used to document `sce:timer="timeout"` and `sce:timer="delayed"` as one-shot types that reached it. **No template calls it and no document can select it** — measured 2026-09-17, `startOneShot` occurs in the C++ and Kotlin runtime headers and nowhere else in the tree. The attributes that section described (`sce:timer`, `sce:interval`, `sce:duration`, `sce:delay`, `sce:event`, `sce:on-timeout`) were never read by the parser and were deleted from `schemas/sce-forge-ext.xsd` on the same date; a document written to that shape is refused with `timer kind requires a <sce:period> element`.

**Codegen** (C++) — follows the HAL pattern from §2.1: the generated class takes `ITimer&` by constructor injection, never owns it, and bridges back to the handler through a static trampoline. The handler is a template parameter, not a base class — duck typing, so a missing `fire...()` is a compile error at instantiation. Transcribed from the document above:

```cpp
namespace SCE::Generated::TesterPresent {

constexpr std::uint64_t kPeriodUs = 2000000ULL;
constexpr std::uint32_t kPeriodMs = 2000U;
constexpr const char *kResetOnEvent = "DiagRequestSent";
constexpr const char *kCancelOnStateExit = "SessionActive";

template <typename Handler> class TesterPresent {
public:
    TesterPresent(Handler &handler, SCE::Forge::ITimer &timer) : handler_(handler), timer_(timer) {}

    /// Start the periodic timer at compile-time `kPeriodMs`.
    void start() { timer_.startPeriodic(kPeriodMs, &onTesterPresent, this); }

    /// Cancel the timer. Idempotent per `SCE::Forge::ITimer` contract.
    void cancel() { timer_.cancel(); }

    /// `<sce:reset-on event="DiagRequestSent"/>` consumer hook —
    /// wire into the host SCXML transition body for this event.
    void onResetDiagRequestSent() { cancel(); start(); }

    /// `<sce:cancel-on state-exit="SessionActive"/>` consumer hook —
    /// wire into the host SCXML `<onexit>` for state `SessionActive`.
    void onCancelSessionActiveExit() { cancel(); }

private:
    Handler &handler_;
    SCE::Forge::ITimer &timer_;

    static void onTesterPresent(void *ctx) {
        static_cast<TesterPresent *>(ctx)->handler_.fireTesterPresent();
    }
};

}  // namespace SCE::Generated::TesterPresent
```

The period is a compile-time constant, so retuning it is a document edit and a regeneration, never a runtime argument. `start()` is the only entry that arms the timer, and both hooks route through `cancel()`.

The corresponding interface in `sce_forge_runtime` — note that `startOneShot` is part of the runtime contract a host must implement, but no generated code calls it (see the second warning above):

```cpp
namespace SCE::Forge {
    using TimerCallback = void(*)(void* ctx);

    class ITimer {
    public:
        virtual ~ITimer() = default;
        virtual void startPeriodic(uint32_t intervalMs, TimerCallback cb, void* ctx) = 0;
        virtual void startOneShot(uint32_t delayMs,    TimerCallback cb, void* ctx) = 0;
        virtual void cancel() = 0;
    };
}
```

> **Runtime dependency**: The `SCE::Forge::ITimer` interface is declared once in `sce_forge_runtime` (header-only). The user supplies a concrete implementation (POSIX `timer_create`, FreeRTOS `xTimerCreate`, Zephyr `k_timer`, std::thread, etc.) and injects it into the generated struct's constructor. The C-style `void(*)(void*)` + `void* ctx` callback shape avoids `std::function` heap allocation and maps 1:1 to native RTOS timer APIs. This is the textbook Hardware Abstraction Layer pattern; see §2.1 for the runtime library policy.

### 4.11 observer

Threshold monitoring with hysteresis. Each threshold monitor is a `<data>` element with `sce:monitor` attributes defining enter/leave conditions and event names.

```xml
<scxml sce:kind="observer" sce:event-domain="VehicleAlerts">
  <datamodel>
    <data id="coolantTemp" sce:type="float64" sce:direction="in"/>
    <data id="warning" sce:monitor="threshold"
          sce:enter="coolantTemp &gt; 110.0"
          sce:leave="coolantTemp &lt; 100.0"
          sce:on-enter="emitWarning" sce:on-leave="clearWarning"/>
    <data id="critical" sce:monitor="threshold"
          sce:enter="coolantTemp &gt; 120.0"
          sce:leave="coolantTemp &lt; 105.0"
          sce:on-enter="emergencyShutdown"/>
  </datamodel>
</scxml>
```

- `sce:monitor` — monitor type (currently `threshold`; future: `rate`, `pattern`)
- `sce:enter` — condition expression for entering the active state (hysteresis high)
- `sce:leave` — condition expression for leaving the active state (hysteresis low)
- `sce:on-enter` — event name emitted when entering active state
- `sce:on-leave` — event name emitted when leaving active state (optional)
- `sce:event-domain` — optional, declared on `<scxml>` root; see Event Domain Model below

#### Event Domain Model

Observer events typically participate in cross-file composition: a statechart reacts to events emitted by one or more observer files, an observer may share its event vocabulary with sibling observers monitoring the same physical subsystem, etc. To make events type-safe across files without forcing a single monolithic enum, observers use the **domain-tagged event** pattern.

**With explicit domain (recommended for any composition use case):**

- Declare a domain on the `<scxml>` root: `sce:event-domain="VehicleAlerts"`
- All observers (and statecharts) referencing the same domain share a common event type: `SCE::Forge::Event<VehicleAlerts>`
- `VehicleAlerts` is a user-meaningful tag type, generated once per domain by whichever translation unit `#include`s `<sce/forge/observer.h>` and declares the domain via the `SCE_FORGE_EVENT_DOMAIN` macro
- Event names derived from `sce:on-enter` / `sce:on-leave` are aggregated across all files in the domain into a single typed enumeration
- Generated observer code emits `SCE::Forge::EventQueue<VehicleAlerts>` from `update()`; downstream consumers (statecharts, other observers) receive the same type and dispatch on it

**Without a domain:**

- The observer falls back to a file-local enum (`FileName::Event`) and **cannot** be composed with other observers or referenced from other generated files
- Permitted for self-contained diagnostics where the event vocabulary never crosses a file boundary
- Composition-heavy projects should always declare a domain

**Codegen** (C++) — uses `ThresholdState` and `EventQueue<D>` from `sce_forge_runtime`; only the configuration (thresholds, event tags) and the `update()` signature are per-file generated:

```cpp
#include <sce/forge/observer.h>

// Domain tag — declared once per domain in the consuming statechart, or in a shared header.
// Example:
//     struct VehicleAlerts {
//         enum Tag { EMIT_WARNING, CLEAR_WARNING, EMERGENCY_SHUTDOWN /* aggregated across domain */ };
//     };

class CoolantMonitor {
public:
    SCE::Forge::EventQueue<VehicleAlerts> update(double coolantTemp) {
        SCE::Forge::EventQueue<VehicleAlerts> events;

        if      (warning_.enterIf(coolantTemp > 110.0)) events.push(VehicleAlerts::EMIT_WARNING);
        else if (warning_.leaveIf(coolantTemp < 100.0)) events.push(VehicleAlerts::CLEAR_WARNING);

        if      (critical_.enterIf(coolantTemp > 120.0)) events.push(VehicleAlerts::EMERGENCY_SHUTDOWN);
        else                                              critical_.leaveIf(coolantTemp < 105.0);

        return events;
    }

private:
    SCE::Forge::ThresholdState warning_;   // hysteresis bookkeeping (one bool, header-only)
    SCE::Forge::ThresholdState critical_;
};
```

`SCE::Forge::ThresholdState` (a `bool` wrapper exposing `enterIf`/`leaveIf`), `SCE::Forge::EventQueue<D>` (a fixed-capacity queue parameterized by domain), and the `Event<D>` tagged type all live in `sce_forge_runtime`. The hysteresis state-transition logic exists in exactly one place per language; the generated file contains only the per-monitor thresholds and the per-domain event tags. See §2.1.

### 4.12 algorithm

A pure synchronous function — bounded loops, language-native locals, no I/O, no allocation on the no-alloc profile. An `<sce:signature>` declares the parameters and return type; an `<sce:body>` holds the statement list (`<sce:var>`, `<sce:assign>`, `<sce:append>`, `<sce:if>`/`<sce:else>`, `<sce:while>`, `<sce:foreach>`, `<sce:return>`, `<sce:call>`). The kind's full surface is specified by SCE Protocol-Synthesis RFC §synth-5-A; this section documents the SCE-owned **byte-buffer-build** primitive.

**Every loop is bounded, and so is every value it walks** (docs/adr/0169, D2). A `<sce:foreach>` makes at most the rounds the collection it walks holds, and a `<sce:while>` states the most passes it makes in `max-iter`: a number, a term of named limits and numbers (`max-iter="merge_values=512"`, or one pass past it, `max-iter="merge_values=512 + 1"`), or in a generic an expression of its bound parameters (`max-iter="($N + 4) / 5"`, docs/adr/0192, D1). A term is written as a budget's is (below), with `+`, `*`, `max(...)` and parentheses over numbers and limits written `name=N` (docs/adr/0118, D2; docs/adr/0169, the amendment of 2026-12-22): its value at the build's limits is the number of passes, so the loop moves with every bound that names the limit (`--limit merge_values=1024` makes the second 1025), and the loop's cost is a term of the limit. What a term does not hold is refused on `max-iter` naming why (`validation/attribute-rule-violated`): a subtraction and a division, since a term is non-decreasing in each limit; any other operation (`min(...)`); a limit with no number or with two; a name `--limit` cannot give; a term of numbers alone, which is written as its number; and a term whose value at the build's limits does not fit 32 bits. A loop that states none is refused where it is read, on its `cond` (`algorithm/while-unbounded`, with the attribute to add as the fix). A parameter of a text, a byte string, a list, a map or a set, an optional one among them, states the most its argument holds in its type's outermost bracket (below, "The bound is the type's"), and one that states none is refused at its type (`algorithm/param-unbounded`): so the most passes of every loop and the most work of every call are a number the build knows. The generated code does not stop a loop at its `max-iter`; the formal model reads it as the most passes, and fails the loop where its condition still holds past it.

**Every call and every macrostep is held to a budget of ticks** (docs/adr/0169, D2 item 5). What a call of an algorithm costs is a term of the bounds its document states, counted in ticks: one for each statement run and one for each operator or read of an expression, and for a built-in operation that walks its operand (a comparison of two texts, a key looked for among the keys of a map, an append, a store of a text, a test, a normal form or a member read by a function of the vocabulary) what its contract in `OPERATION_COSTS` (`sce-build/src/forge/intrinsic_registry.rs`) declares over the operand's bound. A statement that writes a value whole into another place, a put, an append, a `<sce:return>` or a `<send>` that carries it among them, costs each cell the value holds at its bound (docs/adr/0223, D5): a byte of a text, a number of a list. A sequence costs the sum of its statements, an `<sce:if>` its condition and its larger branch, a `<sce:foreach>` the bound of what it walks times one round, a `<sce:while>` its `max-iter` passes and one test more, and a call the callee's term read at the lengths of its arguments. The term's value at the build's limits is held to the budget the signature declares, `<sce:budget ticks="N"/>` after the parameters, the return and the postconditions, or to the default of a call, 2^24 ticks; a body past it is refused on every lane and in the Interpreter (`obligation/cost-over-budget`, at `validation`), the term, the value of each bound it reads and its value in all in the message. A macrostep of a statechart is held the same way: it costs at most the microsteps the bound of its internal queue admits times what one microstep may cost, held to the budget its root declares, `<sce:budget ticks="N"/>` as a child of `<scxml>`, or to the default of a macrostep, 2^26 ticks, and to the `reaction_budget_ticks:` of the deployment that places it, refused where the machine is generated (at `generate` where the deployment's budget is the one passed). A term that reads a length with no value at the build is not judged: that the length is bounded is the obligation of the paragraph above. A budget a document declares over such a term, or over a macrostep whose length the bound of its internal queue does not bound, would bind nothing, and is refused (`obligation/budget-over-unbounded-cost`, at `validation`), why the cost has no value in the message. A budget is a positive number, or a term of named limits written as a type's bracket writes one, `name=N`, joined by `+` and `*` with parentheses (`ticks="8 * frame_max=64 * frame_max=64 + 4096"`): its value is read at the build's limits, so a build that moves `frame_max` moves the budget with every bound that names it. A generic algorithm's budget may also name its bound parameters as a bound of it does (`ticks="8 * $N + 16"`, docs/adr/0192): each instance writes it as its number at its arguments, and a generic that imports nothing and takes no type or algorithm parameter is compared with it once, where it is read: where every arm of its term, each length a parameter bounds read as that parameter's expression, is at most the budget coefficient by coefficient, every instance is within its budget, and where neither the term nor the budget reads a parameter, a term past the budget is refused at the generic with no instance. Every other generic is judged on each instance, as the document it is generated as. A budget is waived only where the document says so and why, `<sce:exempt obligation="cost" reason="..."/>` beside it in the signature, or as a child of `<scxml>` for a macrostep, with `answers="..."` naming the record or the open debt that answers it where one does (docs/adr/0169, D4): an exemption with no reason is refused (`obligation/exemption-without-reason`), as is one of well-formedness, totality, termination or a bound (`well-formed`, `total`, `ends`, `bounded`), of a machine's inductive invariant or of a seam's contract (`obligation/exemption-not-exemptible`), and one that waives nothing, a kind no obligation is derived of or a cost within its budget or with no value at the build (`obligation/exemption-matches-nothing`), so a stale one cannot outlive its cause. A deployment's `reaction_budget_ticks` is the deployment's and no exemption of the document waives it. `sce-codegen formal obligations` lists every exemption with its reason.

**A leaf function is a hint to inline, in Rust.** Rust writes an algorithm's function `#[inline]` when it is a leaf, as it writes the free functions of a transform, a condition and a lookup: the hint C11's `static inline` and C++'s `inline` give the same function, which lets a caller in another crate, or in another codegen unit of its own crate, inline it and leaves whether to the compiler. Without it a `pub fn` is compiled once, kept as a symbol and called however small it is, so a decision a host moved from its own code into an algorithm (a `match` over a closed enum, called from one place) grew the host's `.text`. It is never `#[inline(always)]`: a body the compiler judges too large stays a call.

A leaf is a function that calls no function a document generates. An algorithm whose body calls an algorithm it imports (by an expression `km(a, b)` or a `<sce:call target="km">`), or any other function a document generates that it imports, is written without the hint; so is a transform's output that reads a sibling output (a read lowered to a call of the sibling's function) or calls an imported function, and a condition that calls one. A lookup's function is always a leaf. Hinting a caller lets every crate that calls it copy it, and with it the callees inlined into it: the callees keep the hint, and whether the caller is inlined is the compiler's own judgement, as it is for any `pub fn` of another crate. C11 and C++ are unchanged: their `static inline` and `inline` also say where a function in a header is defined, which a caller needs whatever the hint does.

**Whether a function is a leaf is a fact of its document.** It is read from the document and what it imports, and from nothing of the set the document is generated in, so a unit is written with the same bytes by every generation that reaches it: alone, by `generate --with-imports` from any of the documents that reach it, by `orchestrate` and by a deploy (docs/SCE_CODEGEN_DETERMINISM.md). A leaf another document of its set calls carries the hint as well. From 2026-11-28 to 2026-12-05 it did not: the hint was written only on a leaf no document of its set imported, read from the walk that found the set, which saved 161 bytes of a release library whose caller was in the leaf's own crate (the hinted leaves were inlined into it either way and only moved its register allocation, 403 instructions to 435). Which documents import a leaf is a property of the set, not of the leaf, and the same leaf came out with the hint from a generation rooted at it and without it from one that reached it through an import, so a build that generated one tree in several runs refused the file two of them wrote apart (measured 2026-12-05). Those 161 bytes are the price of a unit that is a function of its document. Rust has no hint a call site gives, so the choice cannot move to the caller either.

**An `<sce:else>` contains its branch.** The statements of an `<sce:if>` before its `<sce:else>` are the then branch, and the statements inside the `<sce:else>` are the else branch: `<sce:if cond="…">S1<sce:else>S2</sce:else></sce:if>`. The `<sce:else>` is the last child of its `<sce:if>`, and a statement written after it is refused (`algorithm/statement-after-else`, placed on the statement, with the `<sce:else>` as a `must-follow` site). SCXML's `<else/>` separates the branches instead, and a document that wrote `<sce:else/>` that way was read with the else branch's statements in the then branch and an empty else until 2026-11-23.

#### Byte-buffer-build

Some transforms are runtime, data-dependent `bytes -> bytes` functions whose output length depends on the input values (framing, escaping, run-length encodings). They are not fixed-shape codecs. Byte-buffer-build expresses them with three primitives — a bounded growable output buffer, a forward-only append, and a `bytes` return, fallible where it declares `may-fail` — and **no index writes** (`buf[i] = x` remains rejected; a byte buffer is built forward-only).

- **`<sce:var name="out" type="bytes" capacity="N"/>`** — a growable byte buffer. It is seeded **empty** (no `init=`; a stray `init` on a bytes local is rejected) and filled only via `<sce:append>`. `capacity` is the fixed upper bound, in bytes, and is **required** on a bytes local (and forbidden on a scalar local).
- **`<sce:append target="out" expr="..."/>`** — append to a bytes buffer. The expression's **static type** selects the operation: a `uint8` value pushes one byte, a `bytes` value extends the buffer, and a `string` value extends it by its UTF-8 bytes, the bytes `len` of the text counts, so a body frames a text by its length and its bytes as it frames a byte string (docs/adr/0187, D1). A wider integer is rejected rather than silently truncated — narrow it to a `uint8` first.
- **`<sce:return type="bytes" returns-max-size="N"/>`** — a `bytes` return requires `returns-max-size`, the output buffer's fixed capacity on the no-alloc profile (mirrors `<sce:helper returns-max-size>`).

**The bound is the type's.** Each bound above is written in the type it bounds, the way every value type of the language states its bound (docs/adr/0086, section 1): `<sce:var name="out" type="bytes[64]"/>` and `<sce:return type="bytes[64]"/>`, `list&lt;int64&gt;[16]` for a list, and `bytes[frame_max=64]` for a bound a build moves by name. `capacity` and `returns-max-size`, with the `sce:limit` beside them, are the spelling the bound had before, read as the bracket they are a synonym of and reported as `validation/bound-attribute-superseded` with the rewrite; both on one slot are refused (`validation/incompatible-attributes`). A return or a local holds its value, so a text or byte string in it states its bound too (`<sce:var name="label" type="string[16]" init="''"/>`, `<sce:return type="optional&lt;string[16]&gt;"/>`), or is refused at the type, naming it. A parameter is a view of its argument and holds the argument's bound, and every bound inside its type is stated. A parameter of `string`, `bytes`, a list, a map or a set, an optional one among them, states the most its argument holds at its outermost type (ADR 0192, D3; ADR 0169, D2.4): `<sce:param name="data" type="bytes[256]"/>` and `<sce:param name="xs" type="list&lt;uint16&gt;[64]"/>` are still passed as views, and each call hands such a parameter only an argument whose bound the build knows to be at most the one it states, in an expression, a `<sce:call>` and a statechart's call alike, refused otherwise (`expression/type-mismatch`, and `expression/unsupported-construct` for a list, a map or a set a statechart lends by its variable); the range analysis reads `len(data)` as at most 256 (§3.4.1). A parameter that states none is refused at its type, naming it (`algorithm/param-unbounded`). `sce-codegen param-bounds` lists, for each such parameter of a set of documents, the least bound every call of the set fits, read where the cost of each call is read; it proposes and writes nothing (docs/adr/0169, the amendment of 2026-12-17). An algorithm handed to a generic whose parameter states a bound fits a declared signature only where that signature's parameter states a bound that fits it (`type-param/argument-outside-class`). A record's `string` field's `sce:max-size` below is its schema's `string[N]` the same way, and a schema's text or byte string that states no bound is refused where the schema is read, at its type.

**Reading it back.** The body may read what it has appended so far — `len(out)` and `out[i]`, a byte, checked as a `bytes` parameter's index is (`algorithm_bytes_squeeze` compares each input byte with `out[len(out) - 1]`). The buffer is the algorithm's own storage, not a `bytes` value: C11 reads the destination's `bytes` through its pointer (`(*out).bytes`), Kotlin `SceByteBuf.getUByte`, and anything else that would take it as a value — comparing it, passing it, iterating it — is refused (`expression/unsupported-construct`). It is returned by name.

**Scope (v2).** An algorithm that builds a buffer returns one: its **output**, the buffer every `<sce:return>` names, declared with the return's own type and `capacity == returns-max-size`. Beside it the body may declare any number of **working buffers**, each a `list<T>` (below) held to its own declared bound, which the body builds, reads back and walks and never returns. A byte buffer is only ever the output. An output buffer of bytes or of text also takes, whole, the byte string or the text another algorithm returns ("A text or a byte string another algorithm returns is appended to a buffer", below; docs/adr/0210). An algorithm that returns no buffer holds working lists alone (docs/adr/0082, section 8): a list local is an ordinary bounded local, declared with its bound, built by `<sce:append>` or taken whole from a call that returns a list ("Where a list crosses", below), and read as an argument, by `<sce:foreach>`, by index and by `len`; the rules of the output bind only the buffer the signature returns. The validator rejects a byte or text buffer in an algorithm that does not return its type, a `<sce:return>` of a list in an algorithm that returns none, an output whose type is not the return's, a capacity that disagrees with `returns-max-size`, a second bytes buffer, a `<sce:return>` that names a buffer other than the output, and a `<sce:foreach>` that appends to the buffer it walks.

v1 took exactly one buffer, the output. It was the first consumer's shape (a framing transform builds its frame and nothing else), not a property of any backend: the growable backends already held every buffer as a local, and Rust and C11 held the one buffer in the caller's destination. The first standard document that needed two, `sce:std/mesh/causal_cut` (the members a copy has heard from, and the stable cut), was refused on every backend, so v2 keeps the output where v1 had it and holds a working buffer the way each backend holds a local of its kind: in the body's own storage, of the destination's type, on Rust, and on C11, where no frame of a function holds a list (docs/adr/0082, section 2), in the `<symbol>_work_t` its caller hands after the destination (section 7), never in the destination, which a caller keeps and carries after the call. Its overflow leaves through the channel the output's does. A body that returns no buffer has no output to share that channel with, so v2 first refused any buffer in one; but a working list is held to its own bound as every list is (below), proven within it in an algorithm that declares no `may-fail`, which then has no failure to hand on, and failed `capacity-exceeded` through the return of one that does. So such a body holds working lists (docs/adr/0082, section 8), on C11 in the `<symbol>_work_t` its caller hands after the parameters that take a value and before the place its value is written through.

**Overflow is a declared failure or a proven impossibility**, never silent truncation. A `bytes` return that does not declare `may-fail` is infallible: the range analysis of §3.4.1 tracks each buffer's length as a term of its zone, grows it by what each append adds (one byte for a `uint8`, a byte string's or a text's length in bytes as far as it is proven, and for a call appended whole at most the bound its callee states: the `M` of an imported algorithm that returns `bytes[M]` or `string[M]`, the most bytes the encode of an imported codec writes), and proves every append of the body keeps the buffer within its bound, on every path, from the guards that reach it (`while len(out) < 8`, or a difference such as `len(out) - taken <= 1` kept by a loop whose counter moves with the buffer), and from the rounds a `<sce:foreach>` makes: at most the elements its source holds, by the facts or its declared bound, each adding at most what one round adds on any path through its body (a walk of eight words appending four bytes each reaches 32). An append it cannot prove so is refused at generation, naming the append, the buffer, its bound and the length the analysis found it can reach (`algorithm/append-past-capacity`); the author declares `may-fail` or guards the append. A loop's `max-iter` bounds no append: the generated code does not stop at it, so the proof reads only what a guard holds. A `may-fail` algorithm surfaces a full byte buffer as its capacity failure on every backend, whose one rule is that a buffer holds at most its bound: on Rust, C11 and C++ by the buffer, and on Go, Kotlin, Python and Swift, whose buffers could grow past it, by the append, which hands the runtime the bound. A text buffer surfaces it whether or not the algorithm declares `may-fail`, as every algorithm that returns a text does ("text-buffer-build", below), and a list is held to its bound the same way ("Bounded list", below):

| Backend | Output buffer | Append overflow | Return shape |
|---------|---------------|-----------------|--------------|
| Rust | the caller's `&mut SceBytes<N, SceStorage>`, the last parameter, named as the buffer is, its storage a type parameter the call infers from the destination (`backends/rust/portable-bytes`: `BoundedList<u8, N, S>`, the `N` bytes in the value at `Inline`, grown and never past `N` at `Heap`, which the `alloc` feature adds; `N` a hard bound on both, docs/adr/0082 and docs/adr/0086 sections 7.4 and 16.3), `clear()` then `reserve(N)` | `?` on `push` / `extend_from_slice` in the body, `<symbol>_into` → `AlgorithmError::CapacityExceeded` in a `may-fail` algorithm, otherwise the `CapacityExceeded` of the room the body was handed; `<symbol>` of an algorithm that declares no `may-fail`, whose every append is proven of the whole destination, reads that answer through `sce_forge_runtime::algorithm::proven::appended`, which panics only where the proof is broken | `Result<(), AlgorithmError>` when it declares `may-fail`; otherwise `()`, nothing (`<symbol>_into` answers `Result<(), CapacityExceeded>`) |
| C11 | the caller's `<symbol>_bytes_t { uint8_t bytes[N]; size_t len; } *`, after the declared parameters and named as the buffer is (no malloc; docs/adr/0082) | bounds-check returns `false` past `N`, recording the capacity failure in the caller's record, in a `may-fail` algorithm; otherwise every append is proven and its overflow branch is `SCE_UNREACHED()` (`sce/portability.h`) | `bool`, whether it was written, and the caller's `sce_forge_algorithm_failure_t *`, last, when it declares `may-fail`; otherwise `void` |
| C++ | `::SCE::Forge::OwnedBytes<N, ::SCE::Forge::Inline>` (`sce/forge/bounded.h`), a local that holds the `N` bytes in itself and allocates nothing (docs/adr/0086, section 16.12) | `SCE::Forge::Checked::append` (a byte), `appendAll` (a byte string) or `appendText` (a text's bytes) records `CapacityExceeded` in a `may-fail` algorithm, with nothing of the append made; in one that declares none every append is proven and written through `SCE::Forge::Proven`, whose functions of the same names stop the program only where the proof is broken | the same type, in an `AlgorithmResult` when it declares `may-fail` |
| Go | `make([]byte, 0, N)` | `scealgorithm.Append` (a byte) or `AppendBytes` (a byte string, a text's bytes) records `CapacityExceeded` in a `may-fail` algorithm, with nothing of the append made; in one that declares none every append is proven and is Go's own `append` | `[]byte`, beside an `error` when it declares `may-fail` |
| Python | `bytearray` | `sce_algorithm.append`, `append_bytes` or `append_text` raises it so; a proven append is the `bytearray`'s own | `bytes` |
| Kotlin | `SceByteBuf(N)` (`ByteArray`-backed, `sce_forge_runtime`) | `SceChecked.roomFor`, `addAll` or `addText` throws it so; a proven append is the buffer's own | `ByteArray`, in an `AlgorithmResult` when it declares `may-fail` |
| Swift | `var out: [UInt8] = []`, `reserveCapacity(N)` | `Checked.append`, `appendBytes` or `appendText` throws it so; a proven append is the array's own | `[UInt8]`, `throws(AlgorithmError)` when it declares `may-fail` |

**`capacity` reaches every backend**, as the container's fixed size on the bounded ones (Rust, C11, C++) and as the initial allocation on the growable ones, and on Rust, where the destination is held `Heap`, as the one reservation the algorithm makes in it (`reserve(N)`, a no-op in a destination held `Inline` and in one that already has the room). The author declared a byte count; spending it is what keeps a buffer whose contents stay within the declared bound to a single allocation, and the codec kind pre-sizes for the same reason. On a growable backend the pre-sizing is an allocation hint and holds nothing: the bound is held by the append the table names, or by the proof where the algorithm declares no `may-fail`.

The C11 append **returns at** the overflow rather than flagging and running on, the output's and a working buffer's alike: the function answers `false`, and what the caller may read of its destination after a failure is not specified; what the early return removes is the scan that continues after a bound that can no longer pass. Rust reaches the same place through `?`, whose error is the `AlgorithmError` that absorbs the capacity failure, for every buffer of the body. Neither has a failure to answer its caller in an algorithm that declares no `may-fail`: there every append was proven within its buffer before any code was written, so the C11 function returns `void` and the Rust `<symbol>` returns nothing. The Rust body keeps its `?` all the same. It is `<symbol>_into` (below), which writes the room its caller hands it, and an `<sce:append>` of a call hands it what a buffer has left, which may be less than the bound the proof is of: an append past that room is the capacity failure of the caller that made the room, never a broken proof. `<symbol>` hands the body the whole destination, where the proof holds, and reads its answer as proven.

Rust imports `SceBytes` from the shared `backends/rust/portable-bytes` crate — the same owned-bytes type the codec kind uses — and Kotlin imports `SceByteBuf` from `sce_forge_runtime`, so a `bytes`-returning algorithm is no longer self-contained on those two backends (it carries that one dependency, by design: SSOT over self-containment). Kotlin needs it for a reason worth naming: the stdlib's growable byte container is `MutableList<Byte>`, which holds each byte as a boxed reference in an `Object[]` and is walked again at `toByteArray()`. A `ByteArray`-backed buffer is what a declared byte count actually asks for.

**A text an algorithm returns is written into its caller's storage on Rust** (docs/adr/0184, D1). An algorithm that returns `string[M]` takes the caller's `&mut SceString<M, SceStorage>` as its last parameter, `sce_text_out`, its storage a type parameter the call infers from the destination, and answers `Result<(), CapacityExceeded>` (`Result<(), AlgorithmError>` when it declares `may-fail`), the shape a `may-fail` byte string return has. Each `<sce:return expr="..."/>` writes the text whole (`SceString::assign_str`), refused past `M` with the destination as it was, and answers that it was written, so no heap holds the text on its way out. A host calls it as `let mut out = SceString::<M, Inline>::new(); f(args, &mut out)?;`. The function is one call of `<symbol>_into`, which holds the body and writes the value into the part of a collection its caller hands it, a `&mut Destination<'_, u8, SCE_ROOM, SceStorage>` of `sce_portable_bytes` for a byte string and a `&mut TextDestination<'_, SCE_ROOM, SceStorage>` for a text, here the whole of the caller's value (`out.destination()`; docs/adr/0210, D8). Another algorithm's body hands `<symbol>_into` the room a buffer it declares has left, where it appends the call whole (the next paragraph). A document that is no algorithm, a transform or a validator, declares no buffer, so on Rust its call of an algorithm that returns a text or a byte string is refused by that return (`expression/unsupported-construct`, "on Rust an algorithm's body alone hands it one"). A Rust statechart's `<assign>` of such a call hands it an empty `SceString<M, SceStorage>` (`SceBytes<M, SceStorage>` for a byte string) in the machine's storage and stores what the call wrote into the variable, whose bound the checker holds to at least `M` (docs/adr/0184, D1; docs/SCE_ACCEPTED_SUBSET.md §2.15). A C11 statechart takes a byte string so from an algorithm it calls by its own name: the call is handed the `<symbol>_bytes_t` the machine holds for it in its scratch, its `false` is the failure of that bound, and the variable copies the view of what was written once nothing failed; a byte string parameter is lent as the `sce_forge_bytes_view_t` of the variable's buffer and length (docs/adr/0187, D3). C++ returns the text by value, held in place and in a result: `SCE::Forge::AlgorithmResult<::SCE::Forge::OwnedText<M, ::SCE::Forge::Inline>>` whether or not the algorithm declares `may-fail`, `CapacityExceeded` where the text does not lie within `M` bytes of well-formed UTF-8 (docs/adr/0086, section 16.12), as Rust answers one. C11 writes it into its caller's storage as Rust does, whichever way the body makes it: the function takes the caller's `<symbol>_text_t *` (`{ char text[M + 1]; size_t len; }`) after its parameters, `sce_out_` where no buffer of the body names it, writes a text returned whole through the runtime's `sce_forge_algorithm_text_assign`, terminated, and answers `bool`: `false` is the capacity failure, with the destination as it was, and a `may-fail` algorithm records why in its caller's record. Go, Kotlin, Python and Swift return the text by value through the channel a `may-fail` algorithm has there (§3.4.1), whether or not the algorithm declares it: `(string, error)`, `AlgorithmResult<String>`, a raised `AlgorithmFailure`, `throws(AlgorithmError)`. The runtime holds a text returned whole to `M` where it is returned (`scealgorithm.Bounded`, `SceChecked.bounded`, `sce_algorithm.bounded`, `Checked.bounded`), and one that holds more is `capacity-exceeded` (docs/adr/0184, the amendment of 2026-12-26); the Interpreter holds it the same way (`$SceStatic.bounded`). No document that is no algorithm has a way out for that failure, so on C++, Go, Kotlin, Python and Swift too its call of an algorithm that returns a text is refused by that return (`expression/unsupported-construct`), and one that returns a byte string, whose every append is proven where the algorithm declares no `may-fail`, is called as before; on C11 both are refused, as on Rust, since no such document holds the destination either is written into. The statecharts of the last four refuse such a call by name, as C11 refuses a text and a call through an adapter. Held by `sce-build/tests/a_text_an_algorithm_returns_is_held_to_its_bound.rs`.

**A text or a byte string another algorithm returns is appended to a buffer** (docs/adr/0210). In an algorithm's body, `Callee(a, b)`, with `Callee` an imported algorithm that returns `bytes[M]` or `string[M]`, is the value the callee builds from its arguments, and it stands in one place: the whole `expr` of an `<sce:append>` whose target is a buffer the body declares, `<sce:append target="out" expr="Callee(a, b)"/>`. A byte string is appended to a byte buffer; a text is appended to a text buffer, and to a byte buffer as its UTF-8 bytes, as a text is appended there from anywhere (docs/adr/0187, D1). The arguments are evaluated once each, left to right, before the callee runs, and what the callee builds follows what the buffer held. So a serializer is written as its parts: the bytes of a record are one append per field, each field's bytes the value of the algorithm that writes a field of its type. Anywhere else the call is refused where it is written (`expression/unsupported-construct`, naming the callee, what it returns and the one place the call stands): an operand (`len(Callee(x))`, `Callee(x) === 'a'`, `Callee(x)[0]`), an argument of another call, a condition, the `init` of a local, the value of an `<sce:assign>` or of an `<sce:return>`, the element appended to a `list<T>`, and the statement `<sce:call>`, which would drop the value where it is made. A body that needs the value to read it has nowhere to hold it yet: a byte buffer and a text buffer are the output alone ("Scope (v2)", above). A byte string a call returns is no text, so its append to a text buffer is `algorithm/append-type-mismatch`, as any byte string's is; a call that hands other than the count of arguments its callee declares is `algorithm/call-arg-count-mismatch`; and a callee that declares `may-fail` is called only from a body that declares it, where its failure is the body's own (§3.4.1). The append keeps its capacity rule. A callee builds at most `M` bytes wherever it writes, and the buffer holds at most its declared bound, so on the backends that hold a bound in the value the room a callee is handed is the smaller of `M` and what the buffer has left: a value past it is the caller's capacity failure, through the channel every algorithm that returns a buffer has, and a caller does not tell a callee that passed its own bound from a buffer that ran out of room. The proof of a body that declares no `may-fail` (above) reads a call as adding at most `M`, whatever room the call is handed, the bound riding with the import (`ImportContext::returned_buffer`): a body whose appends stay within its buffer by those bounds is proven and its function answers nothing, and one they can carry past it is refused (`algorithm/append-past-capacity`) until it declares `may-fail`, where the capacity rule is what runs. Three calls of a callee that returns `bytes[8]` are proven in a buffer of 24 bytes and refused in one of 10, though each writes four. A generic is called as its instance (docs/adr/0166, D5), whose bound is the one its return evaluates to at the import's arguments (docs/adr/0192): `<sce:append target="out" expr="Text(name)"/>`, with `Text` an instance at `M = 12` of a generic that returns `bytes[$M + 10]`, appends at most 22 bytes. The call is judged once, where the document is read, on every route (`sce-build/src/forge/buffer_call.rs`); a backend lowers it only where `codegen_matrix::ALGORITHM_BUFFER_CALL_BACKENDS` lists it, and every other, and the Interpreter, refuses the algorithm by name (`generate/unsupported-feature`) at its first call, naming the callee and the backends that lower one. Rust is listed, and holds no value between the callee and the buffer: `callee::callee_into(a, b, &mut out.tail(M))?;` hands the callee's body the room the buffer has left (`out.text_tail(M)` where a text is written into a byte buffer), a `Destination` that owns no storage and writes through the buffer's own, in `Inline` and in `Heap` and with the `alloc` feature off, so a callee's bytes are written once, where they stay, and no frame holds `M` bytes on the way. C11, C++, Go, Kotlin, Python, Swift and the Interpreter each join in the change that gives it its lowering and a test that runs it (docs/adr/0210, D7). Held by `sce-build/tests/an_algorithm_appends_the_text_or_bytes_another_algorithm_returns.rs`, which compiles and runs the Rust of a frame built of its parts, in both storages, and of a record written by the instances of two generics, and compiles the first as a `#![no_std]` crate with the `alloc` feature off.

**A text is built forward in a text buffer: text-buffer-build** (docs/adr/0184, D3). `<sce:var name="out" type="string[M]"/>`, a text local that states no `init`, is a text buffer: empty, filled only by `<sce:append>`, and the algorithm's output under the rules of byte-buffer-build above (a return of `string[M]` of its bound, every `<sce:return>` naming it, one text buffer, no `<sce:assign>` to it, whole or at an index, refused at its `target`). An append takes a value by its static type: a text appends its UTF-8 bytes whole; an unsigned integer of at most 32 bits appends the code point it names, encoded as UTF-8 (one to four bytes); anything else is `algorithm/append-type-mismatch`, whose `expected` is `string`, `uint8`, `uint16` and `uint32`. A code point that is no Unicode scalar value, a surrogate or one past U+10FFFF, fails `out-of-range`: a `may-fail` algorithm checks every code point it appends, and one that does not declare `may-fail` is refused unless the range analysis proves each a scalar value (`algorithm/undeclared-integer-failure`, "can append a code point that is no Unicode scalar value"), as it proves an index in bounds. So what the buffer holds is UTF-8, each append a whole text or one encoded scalar value. An append past `M` bytes is the buffer's capacity failure. `len(out)` reads the bytes appended so far; the buffer is no text value, and is compared, passed, indexed and walked nowhere. Rust builds the text in the caller's destination itself, the `&mut SceString<M, SceStorage>` a text return is written into, a parameter of the buffer's own name, `clear()` where the body declares it: a text appends by `try_push_str`, a code point by `try_push_char` of `char::from_u32`, failing `AlgorithmError::OutOfRange` in a `may-fail` body and, in one the analysis proved, falling back on `char::REPLACEMENT_CHARACTER`, a branch the proof leaves unreached (Rust has no conversion that takes the proof), and a return answers `Ok(())`. C11 builds it in the caller's destination too, the `<symbol>_text_t` (`{ char text[M + 1]; size_t len; }`) behind a pointer of the buffer's name, terminated after every append, through the runtime's `sce_forge_algorithm_text_append` family, which appends whole or not at all; the function answers `bool`, and a `may-fail` body records its failure (`sce_forge_checked_text_append_code_point`) in the caller's. C++ builds it in an `::SCE::Forge::OwnedText<M, ::SCE::Forge::Inline>` of the body's own (`sce/forge/bounded.h`), which holds the `M` bytes in itself: `SCE::Forge::Checked::appendText` appends a text and `appendCodePoint` a code point, whole or not at all, each recording the failure the statement after it returns, and the function answers the text in an `AlgorithmResult`, a `may-fail` algorithm's or not. Go (`[]byte`), Kotlin (`SceByteBuf`), Python (`bytearray`) and Swift (`[UInt8]`) build it in the buffer each builds a byte string in and return the text its bytes are, through the channel every algorithm that returns a text has there ("A text an algorithm returns", above). That buffer could grow past `M`, so the runtime of each is handed `M` with each append and makes it whole or not at all: a text by `AppendBytes`, `SceChecked.addText`, `append_text` or `Checked.appendText`, a code point by `AppendCodePoint`, `SceChecked.addCodePoint`, `append_code_point` or `Checked.appendCodePoint`, which fails `out-of-range` for one that is no scalar value and `capacity-exceeded` past `M`; a body that declares no `may-fail` proved its code point one, so there the second is the only failure. The Interpreter holds the buffer as the string it builds, each append held to `M` UTF-8 bytes whole or not at all (`$SceStatic.appendText`, `appendCodePoint`, `appendScalar`). Every backend is listed in `codegen_matrix::ALGORITHM_TEXT_BUFFER_BACKENDS`, and none refuses such an algorithm. Held by `sce-build/tests/an_algorithm_builds_a_text_forward_in_a_bounded_buffer.rs`. **Executed in the numerical conformance harness** by `algorithm_text_buffer` (`tests/forge/resources`), a `may-fail` body that appends a text, a code point of each UTF-8 length and a mark while `len` reads fewer than five bytes, and fails `out-of-range` at each edge of the surrogates and past U+10FFFF: every backend and the Interpreter run its cases. The standard library's byte-to-text encodings are generic over the bound of the byte string they take (docs/adr/0192, D5; the paragraph "A byte string's text at any bound" below): `sce:std/text/base64url`, `sce:std/text/hex` and `sce:std/text/base32` each build the text of N bytes in a text buffer of the return's bound, proved and declaring no failure; the harness generates no instance, so it holds none of them, and `sce-build/tests/a_byte_string_is_written_as_text_by_a_generic_over_its_bound.rs` compiles and runs their instances. `sce-build/tests/a_byte_string_is_written_as_base64url_and_hex_text.rs` takes a 32-byte tag's text into a Rust statechart's variable through the instances at N = 32.


**A text is read byte by byte** (docs/adr/0166, "Decided while building", the items of ADR 0192 D5). In an algorithm, `text[i]` of a `string` value is the `uint8` at `i` of its UTF-8, the bytes `len(text)` counts (docs/adr/0187, D1), as an index of a `bytes` value is the byte at `i`: the text is read through the byte view it is handed to a `bytes` parameter as, so an index below 0 or not below `len(text)` is `out-of-range` in a `may-fail` body and must be proved inside the text in any other (`i < n` with `n = len(text)` proves it, as it proves a read of a byte string). A byte of a text, not a character: a decoder of a text reads its bytes, and a character outside ASCII is the bytes of its UTF-8. A statechart's text is indexed nowhere. The lanes that read a byte of a text are `ALGORITHM_TEXT_BYTE_READ_BACKENDS` (`sce-build/src/forge/codegen_matrix.rs`; Rust, through `str::as_bytes`); every other lane and the Interpreter refuse the read by name where its expression is lowered (`codegen/text-facility-not-served`, "a byte of a text read at an index, on the kotlin lane"), since a text there is no array of its UTF-8 bytes. Conformance: `sce-build/tests/an_algorithm_reads_a_text_byte_by_byte.rs`.

**A byte string's text at any bound** (docs/adr/0192, D5; docs/adr/0166, "Decided while building"). The standard library writes a byte string as text, and reads one back, by documents generic over the bound of what they take: `sce:std/text/base64url` (RFC 4648 section 5, no padding), `sce:std/text/hex` (lower case) and `sce:std/text/base32` (RFC 4648 section 6, no padding) take `bytes[$N]` and return `string[(4 * $N + 2) / 3]`, `string[2 * $N]` and `string[(8 * $N + 4) / 5]`, the text of N bytes, each proved and declaring no failure; `sce:std/text/base64url_bytes` takes `string[$M]`, `min="2"`, and returns `bytes[(3 * $M) / 4]`, declaring `may-fail`: a character outside the alphabet, a length of 1 modulo 4 and a last character whose bits past the last byte are not zero fail `precondition`. An import names the bound (`<sce:bound-arg name="N" bound="32"/>`) and calls the instance; Rust generates it, and every other lane refuses its unit by name (docs/adr/0166, step 5). Held by `sce-build/tests/a_byte_string_is_written_as_text_by_a_generic_over_its_bound.rs`, which runs the instances at the least bound, one in between and a 32-byte tag's against RFC 4648 section 10 and a model of its own, and by `every_standard_algorithm_generates_on_every_algorithm_backend.rs`, which walks each standard generic at the least value of each bound parameter.
**Every backend's emit is executed** against the COBS reference vectors below, not merely compiled and byte-compared (`forge_{cpp,c11,go,python,kotlin,rust}_algorithm_cobs_encode_runtime`). A golden records whatever the generator last emitted, so a lowering defect that survives a golden refresh is recorded as the expected answer rather than caught; the run gates are what decide correctness. The C11 gate additionally drives an input past `returns-max-size` and asserts the call answers `false`, which is the one place the fallible-overflow contract above is observed rather than asserted.

#### Example — COBS encode

[Consistent Overhead Byte Stuffing](https://en.wikipedia.org/wiki/Consistent_Overhead_Byte_Stuffing) is the canonical byte-buffer-build transform: split the input into groups of up to 254 non-zero bytes (terminated by a zero byte, the 254-byte limit, or end-of-input) and emit `(group_length + 1)` followed by the group's bytes. Two forward scan pointers over the read-only input and a single append-only output buffer suffice — see `tests/forge/resources/algorithm_cobs_encode.scxml`. Reference vectors: `[] -> 01`, `00 -> 01 01`, `11 22 00 33 -> 03 11 22 02 33`, `11 00 00 -> 02 11 01 01`.

#### Rejections

| Code | Stage | Condition |
|------|-------|-----------|
| `validation/missing-attribute` | Validation | bytes buffer without `capacity`; bytes return without `returns-max-size` |
| `validation/invalid-attribute` | Validation | `capacity != returns-max-size` (the one legal value is the candidate) |
| `validation/attribute-rule-violated` | Validation | `capacity` on a scalar local |
| `validation/incompatible-attributes` | Validation | a buffer in an algorithm that returns no buffer, or an output of another type than the return (at the buffer's `name`); a second bytes buffer (at its `name`); a `<sce:return>` of a buffer other than the output (at its `expr`); a `<sce:foreach>` whose body appends to the buffer it walks (at its `in`); an `<sce:assign>` to a text buffer (at its `target`) |
| `algorithm/append-target-not-buffer` | Validation | `<sce:append target>` is not a declared bytes buffer |
| `algorithm/append-type-mismatch` | Validation | `<sce:append expr>` is none of `uint8`, `bytes` and `string`; to a text buffer, neither a text nor an unsigned integer of at most 32 bits |
| `algorithm/undeclared-integer-failure` | Validation | a code point appended to a text buffer that the analysis does not prove a Unicode scalar value, in an algorithm that does not declare `may-fail` |
| `algorithm/append-past-capacity` | Validation | an append to a buffer the algorithm returns as `bytes`, or an append to a list (its output or a working list, whatever it returns), that the analysis does not prove within the buffer's bound, in an algorithm that does not declare `may-fail` (at the append's `expr`) |

#### Bounded list — `list<T>`

Some algorithms produce a data-dependent number of *numbers* rather than bytes — the occurrences of a recurrence rule inside a window, the indices that match a predicate. `list<T>` is byte-buffer-build over a fixed-width element: the same three primitives and the same scope, with `T` in place of a byte, and one overflow contract held on every backend (below). A `list<T>` is also the one working buffer: a body may build any number of them beside its output.

- **`T`** is a fixed-width number or `bool`: `uint8`…`uint64`, `int8`…`int64`, `float32`, `float64`, `bool`; or a value of an enum, `enum:<alias>`, where the backend lowers one ("A list of enum values", below). A `string` or `bytes` element is refused — an element with a length of its own gives a bounded list no fixed size to declare. In XML the type is written `type="list&lt;int64&gt;"`.
- **`<sce:var name="out" type="list<int64>" capacity="N"/>`** — starts empty, takes `capacity` and no `init`, exactly as a bytes buffer does.
- **`<sce:append target="out" expr="..."/>`** — pushes one element. The value is lowered into the element's slot by the same rule as a typed assignment: an integer slot takes an integer, a real slot any number, and a wrong-kind value is refused with the code an assignment would get.
- **`<sce:return type="list<int64>" returns-max-size="N"/>`** — required, and equal to the buffer's `capacity`. The buffer's type must equal the return type.
- **Read back** what it has appended so far: `len(out)` and `out[i]`, typed and checked exactly as a list parameter's are (`out-of-range` below 0 or at or past the length in a `may-fail` body, a proof otherwise) — the queue of a breadth-first walk is the buffer it builds (`sce:std/acl/acl_membership`). A `<sce:foreach>` walks it as it walks a list parameter, the item typed as the element, in a loop whose body does not append to it at any depth: the loop walks the elements the buffer holds when it starts, since an append inside it would move the end it walks to (refused at the loop's `in`). Nothing else reads it as a whole, and an element of a list of records is read through a foreach item, or by a field at an index (`seen[i].hi`, "Lists of records" below), and copied whole only into a record local of its record. C11 reads the destination's `items` through its pointer (`(*out).items`) and a working buffer's from the work its caller hands (`sce_work_->seen.items`), Kotlin one `SceListBuf` reader per element type (`getUInt`, `getLong`, …, since every element shares a 64-bit slot, and a loop reads each element through the same reader), the other backends their buffer as they read a parameter.

| Backend | Buffer | Append overflow | Return shape |
|---------|--------|-----------------|--------------|
| Rust | the caller's `&mut BoundedList<T, N, SceStorage>`, the last parameter, named as the buffer is, its storage a type parameter the call infers from the destination (`backends/rust/portable-bytes`; the `N` elements in the value at `Inline`, grown and never past `N` at `Heap`; docs/adr/0082 and docs/adr/0086 section 16.3), `clear()` then `reserve(N)` | `?` → `AlgorithmError::CapacityExceeded` in a `may-fail` algorithm; in one that declares none every append is proven of the whole destination and read through `sce_forge_runtime::algorithm::proven::appended`, which panics only where the proof is broken | `Result<(), AlgorithmError>` when it declares `may-fail`; otherwise `()`, nothing |
| C11 | the caller's `<symbol>_list_t { T items[N]; size_t len; } *`, after the declared parameters and named as the buffer is (docs/adr/0082) | returns `false`, recording the capacity failure in the caller's record, in a `may-fail` algorithm; in one that declares none the branch past the bound is `SCE_UNREACHED()` (`sce/portability.h`), which the proof leaves unreached | `bool`, whether it was written, and the caller's `sce_forge_algorithm_failure_t *`, last, when it declares `may-fail`; otherwise `void` |
| C++ | `::SCE::Forge::OwnedList<T, N, ::SCE::Forge::Inline>` (`sce/forge/bounded.h`), a local that holds its `N` elements in itself and allocates nothing (docs/adr/0086, section 16.12) | `SCE::Forge::Checked::append(sce_failure_, out, e)` records `CapacityExceeded` in a `may-fail` algorithm; in one that declares none every append is proven and written `SCE::Forge::Proven::append(out, e)`, which stops the program only where the proof is broken | the same type, in an `AlgorithmResult` when it declares `may-fail` |
| Go | `make([]T, 0, N)` | `scealgorithm.Append(&sceFailure, out, N, e)` records `CapacityExceeded` in a `may-fail` algorithm | `[]T`, beside an `error` when it declares `may-fail` |
| Python | `list` | `sce_algorithm.append(out, N, e)` raises `CAPACITY_EXCEEDED` in a `may-fail` algorithm | `list[T]` |
| Kotlin | `SceListBuf(N)` (`sce_forge_runtime`, `Long` slots) | `out.add(SceChecked.roomFor(out.size, N, e))` throws `CapacityExceeded` in a `may-fail` algorithm | the element's primitive array — `LongArray`, `IntArray`, …, `UIntArray`, `DoubleArray`, `BooleanArray`, in an `AlgorithmResult` when it declares `may-fail` |
| Swift | `var out: [T] = []`, `reserveCapacity(N)` | `try Checked.append(&out, N, e)` throws `.capacityExceeded` in a `may-fail` algorithm | `[T]`, `throws(AlgorithmError)` when it declares `may-fail` |

**A list's bound is part of its type**, so the same document gives the same answer on every backend: an append that would hold one element past the bound fails `capacity-exceeded` at that append, on the bounded backends by the list they hold and on the growable ones by the check their append is written with, the element computed first so a failure of the element is the one the append reports. In an algorithm that does not declare `may-fail` no such check is written, because none can fail: every append to a list, its output and each working list alike and whatever the algorithm returns, is proven within the list's bound by the analysis of the byte buffer above, or the algorithm is refused at it (`algorithm/append-past-capacity`); the author declares `may-fail`, guards the append, or states the bound of the list a parameter takes ("Where a list crosses", below), from which a walk over it is bounded. The list rule is `int_ranges::list_appends_are_proven`, the one answer the analysis and every backend's append read. An algorithm that returns a list and declares no `may-fail` has every append of its body proven, those to a byte or a text buffer included, as one that returns a byte string has (`int_ranges::appends_are_proven`), so it has no failure to hand on: Rust's function states no return and C11's returns `void`, each writing the caller's destination whole, and every other backend returns the list itself.

A **working buffer** (v2) is held where each backend holds a local, and on C11 in storage its caller hands for the call alone, with the output's container and the output's overflow contract:

| Backend | Working `list<T>` of capacity `N` | Append overflow |
|---------|-----------------------------------|-----------------|
| Rust | a local `BoundedList::<T, N, SceStorage>::with_capacity(N)`, in the destination's storage, or in the `Inline` storage a body that writes into no destination declares, `mut` where the body appends to it | as the output's: `?` → the function's `CapacityExceeded` (or `AlgorithmError`), or `proven::appended` in an algorithm that declares no `may-fail` and returns a list or no buffer |
| C11 | a member `struct { T items[N]; size_t len; } <name>;` of `<symbol>_work_t`, which the function takes as `<symbol>_work_t *sce_work_` after its destination and before its failure record, or, where it writes into no destination, after the parameters that take a value and before the place its value is written through, so the function's frame and its destination hold no working list (docs/adr/0082, sections 7 and 8); its `len` set to 0 where it is declared. A body that builds no working list and calls no algorithm that holds one declares no such type and takes no such parameter | as the output's: returns `false`, or `SCE_UNREACHED()` where every append is proven |
| C++, Go, Python, Kotlin, Swift | the output's container, declared as the output is | the output's checked append, against `N`, in a `may-fail` algorithm |

A body that returns no buffer holds its working lists so, and imports their type where nothing else does: Rust `BoundedList`, Kotlin `SceListBuf`. A C11 body that calls an algorithm that holds a `<symbol>_work_t`, by an expression or with `<sce:call>`, holds that work as a member `struct { <callee>_work_t work; } sce_call_<alias>;` of its own and hands it after the call's arguments, so it holds work itself, however deep the calls go; a machine holds it in its `scratch` or in the adapter's storage (docs/adr/0082, section 8). Executed in the numerical conformance harness by `algorithm_list_local_distinct` (`tests/forge/resources`), whose distinct values are built in a `list<int32>[8]` beside an `int64` return, and held by `sce-build/tests/an_algorithm_reads_a_list_it_does_not_return.rs` and `sce-build/tests/a_c11_machine_hands_an_algorithm_the_work_it_holds.rs`.

`SceBytes<N, S>` is `BoundedList<u8, N, S>` under another name — one bounded-buffer type in the Rust runtime, not two. Kotlin's `SceListBuf` holds every element in a 64-bit slot and converts once at the return, so one buffer class serves every `T` without boxing.

**Where a list crosses.** A `list<T>` is something an algorithm builds and hands to its host, or takes from it, and, on the backends that lend one, hands to another algorithm or takes from one:

- a `list<T>` **parameter** is a read-only view of the caller's elements, never copied: Rust `&[T]`, C++ `SCE::Forge::Span<const T>` (`sce/forge/span.h`, one type at C++17 and C++20, docs/adr/0059), C11 the runtime's `sce_forge_<T>_view_t` (`{const T *data; size_t len}`, `sce/c/forge/list_view.h`, the byte view's shape), Go `[]T`, Kotlin the element's primitive array, Python `list[T]`. The body reads it by `xs[i]`, `len(xs)` and `<sce:foreach in="xs">` (the item typed as the element); it is never an assignment or append target, as no parameter is (`algorithm/lvalue-unsupported`). Conformance: `algorithm_list_param_sum`, whose cases include an empty list. A parameter alone also holds a **list of texts**, `list<string[N]>[M]` (docs/adr/0223, D6): each element is the caller's text, read as a `string` parameter is (an element at an index and a loop's item are texts of the element's bound), handed as Rust `&[&str]`, C++ `SCE::Forge::Span<const std::string>`, C11 `sce_forge_text_view_t` (`{const char *const *data; size_t len}`, each element NUL-terminated), Go `[]string`, Kotlin `List<String>`, Python `list[str]` and Swift `[String]`; a return, a local and a list of byte strings hold none, refused by name as before (`generate/unsupported-feature`). Conformance: `algorithm_code_bits`, whose cases include an empty list, a text at its element's bound and one of several UTF-8 bytes;
- an algorithm whose signature takes or returns a list is **called from another algorithm** on the backends `ALGORITHM_LIST_CALL_BACKENDS` lists (`sce-build/src/forge/codegen_matrix.rs`; every algorithm backend, and the Interpreter's lowering). A list parameter is lent, by the place that holds it, a list parameter or a list local of the caller or the list field of a record parameter (`order.lines`, Records below), in an expression or with `<sce:call>`. The parameter is a view of its argument and states the most elements it holds (docs/adr/0169, D2.4); the argument is held to it by its bound, which is at most the parameter's (`expression/type-mismatch`), and by its element, which fits the parameter's (docs/adr/0086, section 5.1): a number of the same type, a record of one schema document, an enum of the same values, a union of one document. Anything else (a call that answers a list, an element, a list of another element) is refused at the argument (`expression/unsupported-construct`), by the judge every route runs before it renders the body. Rust lends a list parameter as the slice it is and a list local or a record's list field as the slice of the elements it holds (`xs.as_slice()`); C11 a list local as the view of the items its caller's storage holds for it; Kotlin a list local of numbers or `bool`s as the primitive array its `SceListBuf` copies out, and one of records as the `List` it is; C++, Go, Python and Swift a list local as the container it is. A list the callee returns is taken whole by an `<sce:assign>` to a list local whose type it fits (`<sce:assign target="tail" expr="Tail(xs)"/>`), its element the local's and its `returns-max-size` at most the local's bound, in a body that returns that list, another or none (docs/adr/0082, section 8): the callee declares `may-fail`, the one shape in which a list that cannot be built is returned, and so does the caller, which passes that failure on. The call is made before the local is written, so a local lent to it is read as it was. Rust hands the callee a destination of the callee's own type and copies it into the local, and C11 the destination its caller's `<symbol>_work_t` holds for the call beside the callee's own `<symbol>_work_t` (docs/adr/0082, section 7), copied into the local where the call built it; neither copy can pass the local's bound. C++ copies the answer's elements into the local, which holds them in itself, where the call built the list (`SCE::Forge::Checked::takeInto`), Go, Python and Swift give the local the list the call answers, its failure passed on as each passes a call's, and Kotlin empties its buffer and appends each element; the Interpreter's lowering gives the local the array the call answers, and the model of the body (docs/adr/0156, D17) the answer of the operator the callee is written as. A call of a list-returning algorithm anywhere else, a `<sce:call>` statement included, is refused naming its return. Held by `sce-build/tests/an_algorithm_calls_another_with_a_list.rs`;
- a `<sce:test-vector>` on a list-returning algorithm is refused where the document is read: no test-vector literal writes a list (Test vectors, below).

**A decimal — `decimal(P, S)`** (docs/adr/0162). A parameter, a local and a return may hold a decimal, or an `optional<decimal(P, S)>`, on Rust alone (`DECIMAL_BACKENDS`): the type `sce_forge_runtime::portable::decimal` gives it, a value of 4, 8 or 16 bytes passed and copied whole. Its operations are of §3.4.1 and docs/SCE_ACCEPTED_SUBSET.md §3.4.1: a value is brought to the type of the place it meets, and each step is proved by its types, by a guard or by the range analysis, over the coefficients of its operands, or is checked where it runs in an algorithm that declares `may-fail`; one that nothing proves in an algorithm that does not is `algorithm/undeclared-integer-failure`. An argument of another decimal type, and an integer, is brought to the parameter's. A `<sce:const>` may be a decimal, folded by the arithmetic the runtime runs and judged as a value of the type is wherever one is written; a `<sce:fold>` computes with none. A list, a map and a set of decimals, a test vector of one and an algorithm evaluated at build that holds one are refused by name.

**A list of enum values — `list<enum:<alias>>`.** A parameter, a buffer local and a return may hold the values of an enum the algorithm imports (`type="list&lt;enum:Status&gt;[8]"`), under the rules of this section: the same bound, the same append, the same reads by `len(xs)`, `xs[i]` and `<sce:foreach>`, the same calls ("Where a list crosses"). An element, at an index and as a loop's item, is a value of its enum and of nothing else ("An enum value in a body", below): it stands where a value of that enum is declared, is compared with `===` and `!==` to a value of the same enum, and is read as its number by `<alias>.toNumber(xs[i])`; an ordering, an arithmetic operation, a comparison with a number or a text, and an append of a number, of a text or of a value of another enum are refused at the value (`expression/unsupported-construct`), judged once before any backend renders (`forge::static_enum::check_algorithm`). A backend lowers such a list in the step that lists it in `ALGORITHM_ENUM_LIST_BACKENDS` (`sce-build/src/forge/codegen_matrix.rs`); Rust is listed, and holds each element in the type the enum's own document generates, a `Copy` type whether the enum is closed or open (`&[status::Status]`, `BoundedList<status::Status, N, SceStorage>`). Every other backend refuses the algorithm by name (`generate/unsupported-feature`) where it renders it, naming the list, after the body was judged as it is on every backend. The Interpreter's lowering holds the list as the array of its elements' declared names. A `sce-static` statechart holds no list of enum values in a variable, so a call of a statechart neither hands an algorithm one nor takes one from it. Held by `sce-build/tests/an_algorithm_holds_a_list_of_enum_values.rs`.

**Executed on every backend**: `tests/forge/resources/algorithm_weekly_expand.scxml` runs in the numerical conformance harness (`fixtures.json` output `{"list_of": "i64"}`), compared by length and element. Its cases include an empty result, one that fills the buffer to its declared capacity exactly, 366 days, and one that asks for a 367th, which fails `capacity-exceeded` on every backend; `sce:std/mesh/causal_cut` fails the same way at a 65th distinct member, one past its working list of members.

#### Records — `record:<alias>`

A value that is several numbers at once — a clock stamp of wall time, counter and node, a span of start and end — is one parameter, one local and one return rather than several. Its type is the struct an imported **event-schema** document declares, named by the import's alias the way `enum:<alias>` names an enum:

```xml
<sce:import kind="event-schema" src="event_schema_hlc.scxml" as="Hlc"/>
<sce:signature>
  <sce:param name="prev" type="record:Hlc"/>
  <sce:param name="now" type="int64"/>
  <sce:return type="record:Hlc"/>
</sce:signature>
<sce:body>
  <sce:var name="next" type="record:Hlc">
    <sce:set name="wallTime" expr="now &gt; prev.wallTime ? now : prev.wallTime"/>
    <sce:set name="counter" expr="0"/>
    <sce:set name="nodeId" expr="prev.nodeId"/>
  </sce:var>
  <sce:if cond="next.wallTime === prev.wallTime">
    <sce:assign target="next.counter" expr="prev.counter + 1"/>
  </sce:if>
  <sce:return expr="next"/>
</sce:body>
```

- **The schema's fields are fixed-width numbers, `bool`, `enum:` or a bounded `string`.** A `string` field is held in a buffer of the `sce:max-size` the schema writes on it, in UTF-8 bytes, and the bound is required: a schema whose `string` field declares none is refused as a record type (`validation/attribute-rule-violated`, at the `type` that names the record), because the buffer has no size to be declared at. A `bytes` field is refused too — a body has no operation to apply to one.
- **Read** a field with `r.<field id>`. It is typed as the schema types it, and each backend spells it the way the payload struct was emitted — Rust `snake_case`, Go `PascalCase`, the id as written elsewhere — from the one rule both use.
- **A string field has one write, one comparison and one loan.** Its text is written from a string literal that fits the bound, from the string field of another record whose bound is the same or smaller, by `<sce:set name="text" expr="x.text"/>` or `<sce:assign target="r.text" expr="x.text"/>`, or from the present value of another record's `optional<string>` field whose bound is the same or smaller, `x.text.value`, where a test proves it present (`<sce:if cond="x.text !== null">` around the write, docs/adr/0055; a read no test proves is refused as `expression/optional-read-unproven`, and `x.text` itself, which may be absent, where a `string` is expected); it is compared with `===` and `!==`, to another string operand or to a literal; and it is lent whole to a `string` parameter of a call, in an expression (`f(r.text)`) or with `<sce:call>`, as the backend reads it in a comparison (`r.text.as_str()` in Rust, the buffer's `data` in C), where the parameter reads it, held to the bound the parameter states as every argument is. A copy into a field with a smaller bound than its source is refused where it is written (`expression/type-mismatch`, at the value), never cut, and a literal is counted by the bytes between its quotes, before an escape is read, which is never fewer than the string it spells. Anything else a body could do with the text — concatenation, an index, a length, a condition, a return, a local initialised from it, a text joined to it and then handed to a parameter — is refused at the field (`expression/unsupported-construct`), and so is a write from any value but those three, a choice (`?:`) and a default (`x.text ?? y.text`) among them: v1 has no operation whose result has a bound the validator can read, and an overlay of a present value on another is the test around the write.
- **Pass** a record by value on every backend but C11: a record of numbers is plain data, and one that holds text is a value too, held as the table below says. C11 lends it by a const pointer (`const <Pascal>Payload_t *r`, read as `(*r).<field>`) and writes a record it returns through the pointer its caller hands it after the arguments (`<Pascal>Payload_t *SCE_RESTRICT sce_out_`), so a record of a large text is in no frame of the chain of calls (docs/adr/0175, D11); no argument overlaps that place, since the algorithm writes it part by part, its bytes zeroed first, while it still reads its arguments, and a header that declares it says so above the function: a host hands a place of its own, and a generated caller whose argument reads the place it assigns is refused (`codegen/c11-wide-assignment-aliases-argument`); a caller that keeps none of it, a call made for nothing but its failure, hands `NULL` for the pointer, and the algorithm writes nothing there. A record parameter is read-only, like every parameter. Rust does not copy a record that holds text — it is not `Copy` — so a call passes it a clone, a list takes a clone, and a `foreach` item is a borrow of the element that is cloned where it is stored or returned.
- **Build** a record local whole: one `<sce:set name expr>` per schema field, each exactly once and no other. There is no record literal, so the local takes no `init` — except the value of a call: `<sce:var name="d" type="record:CivilDate" init="civil(days)"/>` takes the record an imported algorithm returns, and has no `<sce:set>` then. That `init` and a record's `<sce:return>` (below) are the places a record-returning call stands, and the `init` the one place the element of a list of the record's own read whole at an index stands (`init="xs[i]"`, "Lists of records" below). (`<sce:set>`, not `<sce:field>`: that is the codec's byte-layout field. A `sce-static` statechart's record variable is built the same way — SCE Accepted Subset §2.15.)
- **Update** it one field at a time, `<sce:assign target="r.<field>">`. Assigning a whole record (`target="r"`) is refused. Kotlin's data-class fields are `val`, so there the update lowers to `r = r.copy(<field> = …)`.
- **Return** a record parameter or local of the return's schema, by name, or the whole call of an imported algorithm that returns a record of that schema, `<sce:return expr="kept(page)"/>`, whose value is the return's: C11 hands the call the place its own caller handed it, which the call writes (docs/adr/0175, D11), and every other backend returns the value the call answers. An `optional<record:R>` local starts absent (`init="null"`) or takes whole the optional record a call answers (`init="picked(page)"`), which C11 writes where the local stands.
| Backend | Record type | Built as |
|---------|-------------|----------|
| Rust | `<schema>::<Pascal>Payload` | struct literal, `let mut` when a field is updated |
| C11 | `<Pascal>Payload_t` | designated initializer |
| C++ | `SCE::Generated::<Pascal>::<Pascal>Payload`, with `<::SCE::Forge::Inline>` where the record holds a text, a byte string or a list, which an algorithm holds in the value itself (docs/adr/0086, section 16.12) | aggregate initializer by position, each value beside its field's name as a comment (`T{/*value=*/v, /*fault=*/f}`, docs/adr/0059) |
| Go | `<schema>.<Pascal>Payload` | composite literal |
| Python | `<schema>.<Pascal>Payload` | keyword arguments |
| Kotlin | `<Pascal>Payload` | named arguments; field updates through `copy` |

The fields are written in the SCHEMA's order whatever order the author gave them — which C's designated initializers and C++'s positional ones (the order the payload struct declares) require, and which keeps every backend's statement in one order.

**How a record holds its text.** The bound is the schema's `sce:max-size` on every backend and the type the field is held in differs only where the language's own string cannot be a bounded buffer:

| Backend | A `string` field of bound N | Written from a literal | Written from a field | Compared |
|---------|-----------------------------|------------------------|----------------------|----------|
| Rust | `sce_portable_bytes::SceString<N, SceStorage>`, the storage a type parameter of the record its holder chooses: the `N` bytes in the value at `Inline`, grown and never past `N` at `Heap`, `N` a hard bound on both (docs/adr/0086, sections 7.4 and 16.3) | `sce_text!(N, SceStorage, "…")`, which compares the literal's length with `N` at build time | `SceString::<N, SceStorage>::widened(&x.text)`, where a source bound past `N` is a build error | `a.text.as_str() == b.text.as_str()` |
| C11 | `sce_static_string_<N>_t` — `{ char data[N + 1]; }`, the type a `sce-static` statechart holds the same text in, declared under one guard by the event-schema header and the machine's, so a record is still copied by assignment | `sce_static_string_<N>_of("…")` | `sce_static_string_<N>_of(x.text.data)` | `strcmp(a.text.data, b.text.data) == 0` |
| C++ | `SCE::Forge::OwnedText<N, SceStorage>` (`sce/forge/bounded.h`), the storage a type parameter of the record its holder chooses, as on Rust: an algorithm names it `Inline`, the `N` bytes in the value, and a codec or a test component `Heap`, a `std::string` that never passes `N`; `N` a hard bound on both (docs/adr/0086, sections 7.4 and 16.12) | `OwnedText<N, Inline>::literal("…")`, whose length a `static_assert` compares with `N` at build time | `OwnedText<N, Inline>(x.text)`, a widening that does not compile where the source bound is past `N` | `==` |
| Go | `string` | the literal | `x.Text` | `==` |
| Python | `str` | the literal | `x.text` | `==` |
| Kotlin | `String` | the literal | `x.text` | `==` |

The Interpreter holds the text in the string of its engine and holds each write to the field's bound with the runtime's `bounded` check, so a text past the bound fails there as it is refused where the generated backends are written. A host that builds a record out of text it has not judged goes through the fallible `SceString::<N, S>::from_text` (Rust, `CapacityExceeded` past `N`) or checks the length itself; the generated body only ever writes a text it has proved to fit.

The Rust form is held to the no-alloc profile by the build: `scripts/check_noalloc_codec.sh` compiles the generated `sce:std/text` documents (the schema and the three algorithms over it) as a `#![no_std]` crate with the `alloc` feature off, where `Heap` does not exist and a record's text and the list an algorithm builds are held `Inline` (`SceString<N, Inline>`, `BoundedList<T, N, Inline>`), so neither reaches an allocator. A statechart hands such an algorithm a record by the name of a variable and never the payload of the event that carries the text (SCE Accepted Subset §2.15, "State an algorithm takes and gives back"): the payload's text is held to its bound where the delivery is read (docs/adr/0086, section 4.4), but the Rust payload struct of a schema of entries holds it in the engine's own text type, where the algorithm's record holds `SceString<N, S>`, so the adapter's copy would be a conversion that can fail in its type though never in its value, a second failure channel in each language. A record variable holds the bounded text already; the refusal stands until the payload struct holds it too, as a composed payload's struct does.

**Calls between algorithms.** An algorithm with a record — and no list — in its signature is called by a host and by another algorithm's body, in an expression or with `<sce:call>`; so is one whose parameter is a union, handed by name a union of the same document, and one whose return is a union is called by a host and a statechart alone (Unions, below). A record type is its schema DOCUMENT: two imports of one file under different aliases (or by relative path and by `sce:std/…`) name one type, and two schemas that agree field for field but live in two files are two types. So a record argument is admitted only where the caller's record and the callee's parameter come from the same document, and anything else is refused at the argument (`expression/type-mismatch`, naming each schema and its file). A record is passed whole by its name, as an argument; used as any other operand — compared, added, a condition — it is refused (`expression/unsupported-construct`). An algorithm that returns a text or a byte string is called by another algorithm's body only where its value is appended to a buffer ("A text or a byte string another algorithm returns is appended to a buffer", above). Another kind does not call a record algorithm (refused at the call, as a list algorithm is), and a `list<T>` slot crosses an algorithm's storage between a host, a `sce-static` statechart and the algorithm, and between two algorithms where a backend lends it ("Where a list crosses", above).

**A call of a codec** (docs/adr/0205). An algorithm that imports a codec, `<sce:import kind="codec" src="frame.scxml" as="Frame"/>`, calls its decode and its encode: `Frame.decode(b)` reads the whole of the byte string `b` into a `record:Frame`, the codec's fields read as a record, and `Frame.encode(f)` writes such a record as the codec's bytes. A decode stands only as the whole `init` of a record local of its own codec's record, `<sce:var name="f" type="record:Frame" init="Frame.decode(b)"/>`, and an encode only as the whole value appended to a byte buffer, `<sce:append target="out" expr="Frame.encode(f)"/>`, judged as any append of a byte string is, its bytes at most the codec's largest frame (docs/adr/0065 §6 R9), and bounded by nothing where the codec has none; anywhere else either is `expression/unsupported-construct`, and so is a third call of a codec. A decode can always fail, and an encode can fail where its codec declares `sce:encode-may-fail` (section 4.6): a call that can fail stands only in an algorithm that declares `<sce:return may-fail="true">`, its failure the algorithm's failure `codec`, and in one that does not it is refused at the call as `algorithm/codec-call-without-may-fail`. The call is judged once, where the document is read, on every route (`sce-build/src/forge/codec_call.rs`); a backend lowers it only where `CODEC_CALL_BACKENDS` lists it, and every other, and the Interpreter, refuses the algorithm by name (`generate/unsupported-feature`) at its first call. The value `record:Frame` is a type of the algorithm's scope, a parameter's and a local's alike, whether or not the body calls the codec; a backend that does not hold it in an algorithm refuses the algorithm by name where it renders the record. The argument of an encode is the name of a parameter or a local of `record:Frame`, a record being no value of an expression; anything else is `expression/unsupported-construct` at the argument, on every route. Rust lowers the call (`CODEC_CALL_BACKENDS`; docs/adr/0205, D7, step 2). The record is held in the type the codec's own unit declares, which the algorithm's unit names by the import line of the codec (`use super::frame::Frame;`): a local is the body's own, a parameter is lent by reference (`f: &Frame`), since the type is not `Copy` and a parameter is never written, and an algorithm that returns the parameter returns a clone of it. A decode is `sce_forge_runtime::algorithm::decode_whole(b, Frame::decode)?`, which holds the unit's `decode` to the whole byte string and fails `codec` with `CodecError::UnreadBytes` for octets left after the frame. An encode is written through the byte buffer as the encode's sink (`BufferSink`), after what the buffer holds, so the frame is written once, where it is kept; a write past the buffer's bound is `capacity-exceeded`, and the encode of a codec that declares `sce:encode-may-fail` goes through `append_encoded`, which answers `codec` for a value the codec refuses and `capacity-exceeded` for the buffer's refusal. The failure is `AlgorithmError::Codec`, carrying the codec's `CodecError`, and a `sce-static` machine that calls the algorithm receives it as it receives any failure of an algorithm. Rust holds the value of a positional codec whose every field is a number or a `bool` (of a fixed size, a `vle` or a `quic-varint`), with no variant, no flag input and no field under `sce:present-if`, and holds it whole, as a parameter, a local or the return: the value of any other codec, and a value held as a part of another (the element of a list, an optional value, a key or a value of a map), is refused by name (`generate/unsupported-feature`), naming what keeps it out (`codec_call::held_value`). An algorithm that calls a codec is no leaf, and carries no `#[inline]` hint. Held by `sce-build/tests/an_algorithm_calls_the_decode_and_encode_of_a_codec_it_imports.rs`, which compiles the generated units and runs a program of them.

**A record that holds a list.** A schema one of whose fields is a list of numbers, `bool`s or records (`list<uint16>[8]`, `list<record:Grant>[64]`), every other field one entry, is a record an algorithm takes as a parameter on the backends `ALGORITHM_LISTED_RECORD_BACKENDS` lists (`sce-build/src/forge/codegen_matrix.rs`; Rust), lent by reference in the type the schema's unit declares (`order: &order::OrderPayload`, the list a `BoundedList<u16, 8>` whose bound is part of its type, docs/adr/0086, section 7.4), and read, never written: a list field is read by `len(order.lines)`, `order.lines[i]` and `<sce:foreach in="order.lines">`, as a list parameter is, and lent whole to another algorithm's list parameter; a list of records is read by `len` and the item of a `<sce:foreach>`, never at an index (a list parameter of records is, by a field: "Lists of records" below), its item a record of the algorithm's own import of the element's schema, matched by the schema document and not by the alias the schema that holds the list gives it, so an algorithm that imports no such schema is refused at the parameter (`generate/unsupported-feature`), naming the field and the schema; the record itself is handed whole to another algorithm's parameter of the same schema. Such a record is no local, no return, no element of a list, no optional value and no part of a map: each would hold or build one, which no backend lowers yet, and each is refused by name (`generate/unsupported-feature`), naming the field. A schema whose list holds texts or optional values, or which holds a record or an optional value over either, is refused where an algorithm names it, naming the field, on every backend; on a backend not listed, a record that holds a list is refused so too, naming the backends that hold one (docs/adr/0086, section 7.3). Held by `sce-build/tests/an_algorithm_calls_another_with_a_list.rs` and `sce-build/tests/an_algorithm_reads_a_record_that_holds_a_list_of_records.rs`. A `datamodel="sce-static"` statechart calls an algorithm whose slots are records or lists, handing it the variable that holds each by name and taking a returned record or list whole into a variable of its type (SCE Accepted Subset §2.15, "State an algorithm takes and gives back"); the record type is the schema document here too, so the statechart and the algorithm import the one document. An enum is identified the same way, by its document: a record's `enum:` field, and a slot of the algorithm that is a value of an enum, cross between the machine's own type for the enum and the type the enum document declares as the variant of the same declared name, mapped variant for variant by the call's adapter (SCE Accepted Subset §2.15, "A value of an enum").

**An enum value in a body.** A value of an enum stands only where a value of that enum is declared, and a number never does — the rule a `sce-static` statechart's expressions keep (SCE Accepted Subset §2.15, "Enum variables"): a parameter, a local, a record field or a parameter of a callee declared `enum:<alias>` takes `<alias>.<variant>` or another value of that enum, and an algorithm that returns `enum:<alias>` returns one; a value of an enum is compared with `===` and `!==` to a value of the same enum and is no operand, no condition and no number. An enum slot of a callee is the enum DOCUMENT it names, as a record slot is, so a value crosses a call only to the document the caller holds it as. Anything else is `expression/unsupported-construct` at the value, judged once before any backend renders (`forge::static_enum::check_algorithm`). Measured 2026-10-21, before the rule: an algorithm returning its `enum:` parameter as `int64`, or its `int64` parameter as an enum, passed `check` on all six backends, and the Rust it generated did not compile. The number a variant declares is read by `<alias>.toNumber(value)` and turned back into the variant by `<alias>.fromNumber(number)` (docs/adr/0047, SCE Accepted Subset §3.4.1): the first anywhere, the second, which fails `out-of-range` for a number no variant of a closed enum declares, only in a body that declares `may-fail`. Each is lowered to the enum document's own accessor (`to_underlying` / `from_underlying` and their spellings on each backend), and C reads a number through a `<enum>_from_number` family the algorithm declares beside the enum, the text a machine that holds the enum declares under the same guard. A value of an enum is narrowed by its tests as a union's tag is (docs/adr/0092, "Amendment (2026-12-14): an enum value is narrowed as a tag is"): `k === E.v` or `E.v === k` of a parameter, a local or a record field `k` proves `k` holds `v` where it is true and not `v` where it is false, `!==` the other way, and `||` joins the variants of its two sides. A chain of tests, each block returning, that names every variant of a closed enum leaves no variant after it, so the body needs no `<sce:return>` there and every backend closes it with its statement that the point is not reached ("The end of a body no path reaches", under "Unions" below; `sce-build/src/forge/algorithm_end.rs`); a chain that leaves a variant, one the enum gains later among them, is refused with `algorithm/return-missing` at the condition of its last test. An open enum (`sce:strict-variants="false"`) holds every number of its underlying type, so its body still ends in a `<sce:return>`. Held by the `algorithm_kind_corners` tests of each lane's `a_<lane>_algorithm_narrows_a_union_by_its_tag.rs`, over `sce-build/tests/fixtures/union/algorithm_kind_corners.scxml` and `algorithm_kind_corners_missing.scxml`.

**Executed on every backend**: `algorithm_hlc_compare` (two record parameters) and `algorithm_hlc_tick` (record parameter, record local, field update, record return) run in the numerical conformance harness, and so do two standard documents that call one another's records: `sce:std/merge/hlc_text` (a record local taken from `civil_from_days`, a `may-fail` callee) and `sce:std/merge/lww_classify` (`hlc_compare` called on each item of a `list<record>`). A record argument or output is written in the manifest as `{"record": "<event-schema fixture>"}`, and its fields are read from that schema document when the harness renders — never written beside it, so the harness cannot disagree with the struct the generator emits. A record that holds text runs there too, over the standard documents of `sce:std/text`: `text_slot_latest` (record parameters and return, a text compared with `!==` and copied between records), `text_slot_retitled` (a `list<record>` in and out, a text written from a literal into a record built from another's, a `may-fail` list of text-bearing records filled to its capacity) and `text_slot_holds` (a list and a record in, two texts compared), over the schema `text_slot`; each case's texts include one of exactly the bound. A record whose field is a value of an enum runs there too: `algorithm_task_phase_reopened` (a record in and out, the field compared with a declared name and written from one) and `algorithm_task_phase_advance` (a `may-fail` list of records in and out, the field compared with `===` and `!==`, copied into a record local and written from a declared name), over `event_schema_task`, whose `phase` is a value of `enum_task_phase`. The cases write the field as the name its variant declares, and each harness builds the field from that name and compares it as its enum; the enum is an enum fixture of the same manifest, which the field's `enum_document` names when the harness renders.

#### Lists of records — `list<record:<alias>>`

A list's element may be a record: `type="list&lt;record:Entry&gt;"`. It is the product of the two rules above, and adds none of its own — the element is held to the record rule (fixed-width fields and bounded text), and the list to the list rule (a read-only parameter view, a `capacity`-bounded buffer returned by name or worked in beside the output, the same overflow contract, host-only calls).

- **Read** an element through a name: the item of `<sce:foreach item="e" in="xs">`, typed as the record, whose fields read as `e.<field>`. Or read one field of the element at an index, `xs[i].<field>`, of a list parameter or a list local of records (a working list or the output): the field is typed as the schema types it, and read as the same field of a record the body names (`r.<field>`) is, under `<list>[].<field>` whatever the index is, and the index read is the integer arithmetic contract's (§3.4.1) as a list of numbers' is, one rule for every list — `out-of-range` where it runs in a `may-fail` body unless the analysis proves it inside, refused (`algorithm/undeclared-integer-failure`) in any other unless it proves it (`i < len(xs)`, `len(xs) > 0` for `xs[0]`). Every backend reads the element as it reads any element of that list (Rust `at_ref` or `proven::at_ref`, C11 the view's `data` or the buffer's `items`, C++ `SCE::Forge::Checked::at`, Go `scealgorithm.At`/`AtU`, Kotlin `SceChecked.at` over the `List` or the `ArrayList`, Python `sce_algorithm.at`, Swift `Checked.at`, the Interpreter its library's `at`) and the field as it reads a loop item's, in the spelling it reads that field of a record by; the formal model reads it as the field of the sequence's element (`ElementAt`), in the representation a record's field has. So a value of an enum is a value of its enum ("An enum value in a body"); a field that may be absent is tested (`xs[i].due === null`) and read with a default (`xs[i].due ?? 0`), and its `.value` is read nowhere, since an element read at an index is no subject a test proves present (`expression/optional-read-unproven`); and a text has a record's text's reads ("A string field has one write, one comparison and one loan" above): an operand of `===` and `!==`, lent whole to `len`, to a `string` parameter and to an `<sce:append>`, and copied whole into another record's text field under its bound, each in the backend's read-only text (Rust `.as_str()`, C11 the buffer's `data`, read inside the checked conditional, which gives the empty text where the index fails). A record's schema holds no `bytes` field ("The schema's fields are fixed-width numbers, `bool`, `enum:` or a bounded `string`" above), so no byte string is read at an index. A field the element's schema does not declare is refused, naming the read. The element whole, `xs[i]`, stands in one place: the `init` of a record local of the list's own record, `<sce:var name="e" type="record:Pair" init="pairs[i]"/>`, in a body that declares `may-fail` — the element bound before it is read, as a union local binds one (docs/adr/0099, section 5.2). It is read by the checked read of its index, which fails `out-of-range` before the local holds anything, and copied as each backend copies a record it holds: Rust clones the element its read lends (`at_ref(&pairs, i)?.clone()`), Python takes the runtime's copy (`sce_algorithm.copied`) of the payload object a field write would otherwise write through into the list, C11 copies the struct (the filler beside a recorded failure the struct's zero), and C++, Go, Kotlin, Swift and the Interpreter take the value as they read it, a value or an object no write reaches. A copy into a local of another record, in a body that declares no failure, or anywhere else — an operand, an argument, a value appended or returned — is refused (`expression/unsupported-construct`): a record is handed on by a name, and no backend lends the element its checked read reads as a place (C11's read is a conditional, a value with no address). A list of records a record holds (below) is not read at an index. Held by `sce-build/tests/an_algorithm_reads_a_field_of_an_element_at_an_index.rs`.
- **Append** a record parameter, local or foreach item of the element's schema, by name: `<sce:append target="out" expr="e"/>`. Anything else is refused (`expression/unsupported-construct`).
- A **foreach item** — over any list, scalar or record — is read-only, as the parameter it is an element of is (`algorithm/lvalue-unsupported`).
- A `sce-static` **statechart variable** may itself be a list of records (`sce:type="list&lt;record:Day&gt;"`, bounded by `sce:capacity`): the machine takes a record into it by name and a host reads it through the snapshot. That is the machine's rule and not this kind's; [SCE_ACCEPTED_SUBSET.md §2.15](docs/SCE_ACCEPTED_SUBSET.md) states it.

| Backend | Parameter | Buffer / return |
|---------|-----------|-----------------|
| Rust | `&[R]` | `BoundedList<R, N, SceStorage>` — a plain-data schema's payload is `Copy`; one that holds text is `Clone` only, so its `foreach` borrows each element and an append or a return of a borrowed element clones it |
| C11 | `<Pascal>Payload_view_t` `{const R *data; size_t len}`, declared beside the algorithm under a guard (the record's header serves every kind, and a view is an algorithm's shape) | `<symbol>_result_t { R items[N]; … }` |
| C++ | `SCE::Forge::Span<const R>` (`sce/forge/span.h`), `R` a payload that holds a text, a byte string or a list named in the value itself (`<Schema>Payload<::SCE::Forge::Inline>`) | `SCE::Forge::OwnedList<R, N, ::SCE::Forge::Inline>` |
| Go | `[]R` | `[]R` |
| Python | `list[R]` | `list[R]` |
| Kotlin | `List<R>` | `ArrayList<R>(N)`, returned as `List<R>` — `SceListBuf` holds 64-bit slots, not objects |

**Executed on every backend**: the observed-remove set of `sce:std/merge` (`orset_union`, `orset_live`, `orset_observed`, `orset_contains`), the grid of last-writer-wins registers (`lww_write`, over `lww_cell`, whose cell holds a number or a formula) and what a grid shows once its formulas are worked out (`sheet_settle`, `sheet_show` and the arithmetic `sheet_apply`, over `sheet_shown` and `sheet_value`; a trail of `list<int64>` is how the buffer an algorithm returns carries its work from one document to the next), the replicated growable array a grid keeps its row and column order in (`rga_insert`, `rga_holds`, `rga_remove`, over `rga_node` and `rga_gone`), the values a multi-value register keeps beside the dots of its writes (`mv_value_holds`, `mv_value_keep`, `mv_value_drop`, over `mv_value`, whose record holds bounded text) and the Mesh duplicate-suppression window, receiver ordering buffer, outbound buffer and retry rules of `sce:std/mesh` (`dedup_holds`, `dedup_admit`, `ordering_drain`, `ordering_hold`, `ordering_prune`, `ordering_gap_end`, `outbound_sends_now`, `outbound_overflows`, `outbound_stale`, `retry_exhausted`, `retry_next_backoff`, `retry_jittered`) and the stable cut of a causal route (`causal_cut`, over `causal_known` and `causal_entry`, which builds working lists of the members it has heard from, of the member bit of each entry it is given, of the authors the first member names, and of the authors in the cut beside the positions of their first entries, beside the cut it returns, and walks each) run in the numerical conformance harness — list-of-record parameters, a record parameter beside them, nested foreach items, record appends, list-of-record returns, a `may-fail` list-of-record return and a working list of records. The manifest writes the element as `{"list_of": {"record": "<event-schema fixture>"}}`, its fields derived from the schema as a record's are.

**Executed on every backend, with no reference to run**: the undo planner of `sce:std/merge` — `field_version_compare` (which of two field writes came later), `undo_field_plan` (one verdict per field a batch wrote, with the value to restore) and `undo_set_readds` (the removed elements an undo adds back to an observed-remove set) — runs in the same harness, over the `field_version` and `undo_step` records. No implementation of it exists to run, so its cases come from an independent model in `tests/forge/conformance/gen_cases.py`, and six laws of the plan are checked on the model's answers before any case is written: an undone batch reads as undone, the plan does not depend on the order of the history, it names each field the batch wrote once and no other, it restores the value the field held before the batch's earliest write, it never undoes a field someone else wrote after the batch, and a removed element comes back once and only if the set does not hold it.

**Proven against a reference implementation**: some standard documents define behaviour an existing implementation already has, and their cases are not written by hand — `tools/reference-oracles/` runs the reference's own code (pinned, never re-implemented) and prints them. The merkle digest of `sce:std/merge` (`merkle_insert`, `merkle_prune`, `merkle_diff`, over a `list<record:merkle_node>` kept in ascending (depth, prefix), whose key is 30 base-3 digits, every minute of a signed 64-bit millisecond clock, where the reference's is the minute as it is written: the oracle prints the reference's 16-level digests with the 14 leading-zero nodes put in front, and the minutes past 3^16 the reference cannot write are `deviation:` cases; `merkle_change_hash`, the hash a digest holds for one change of an observed-remove set, has no reference and its cases come from an independent model whose law is that no part of a change goes unmixed) and `hlc_within_drift` and `hlc_text` (the stamp's canonical text) against Actual Budget's `packages/crdt`, and `lww_classify` (whether a replica applies a last-writer-wins write) against that package's stamp order with its sync server's three-way rule transcribed — the one case not run as the reference's own function, which reads its answer from a database; `sce:std/hash/murmur3_32` against `murmurhash` 2.0.1; `sce:std/hash/sha256` (FIPS 180-4) against Python's `hashlib` through `tests/forge/conformance/gen_cases.py`, its FIPS 180-2 and NIST CAVP vectors each checked against the digest the standard publishes (docs/adr/0187, D4); `sce:std/sync/changes_since` (RFC 6578 changes since a sync token, with a low-water mark) and `sce:std/http/precondition` (RFC 9110 §13.2.2) against sabre/dav; `sce:std/rate/gcra_admit` (a generic cell rate limiter) against Signal-Server's token-bucket script; the per-device mailbox of `sce:std/sync` (`mailbox_assign`, `mailbox_insert`, `mailbox_page`, `mailbox_ack`) against Signal-Server's queue scripts; the access rules of `sce:std/acl` (`acl_membership`, `acl_granted`) against sabre/dav's DAVACL plugin; and a sync client's failure classification (`sce:std/sync/sync_failure`, `sync_retry_at`) against DAVx⁵'s own classifier, compiled from its checkout. Three documents have no reference that runs: `changes_apply` (applying a batch of changes in log order, which the two clients measured do not), `sync_delete_outcome` and `sync_upload_outcome` (DAVx⁵'s catch clauses, which need Android) — their cases are the document's definition or written from the source as read, and say so. Where the reference is wrong the document fixes it, and the case says `deviation:` and records what the reference answered — a fix evidenced by the reference, not asserted (`tools/reference-oracles/README.md`).

#### Unions — `union:<alias>`

A parameter, the return and a local may be of `union:<alias>`, a union the algorithm imports with `<sce:import kind="union">` (docs/adr/0092, Landing order step 5). It is read as a statechart's union is: its tag (`shape.kind`) anywhere, a value of the tag's enum; a field of a case (`shape.radius`) where a test of the tag that holds there leaves cases that each declare it with one type, else `expression/union-read-unproven`. The tests are the ones a value that may be absent is proven by (an `<sce:if>` and its `<sce:else>`, `&&`, `||`, `!`, `? :`, `<sce:require>`, `<sce:while>` and an `<sce:if>` whose block returns), and an assignment of the union ends what they proved.

- **A local** is built whole, as a record local is: one `<sce:set>` names the tag with a variant literal of its enum (`expr="ShapeKind.circle"`; anything else is `expression/unsupported-construct`, the build must know the case to know the fields), and one names each field of that case's record exactly once. The algorithm imports that record, whose type a backend names where it builds the case. Or it is copied whole from the element of a list of its union at an index, `init="shapes[at]"` (docs/adr/0099, section 5.2), in a `may-fail` body only: the element is read by the checked read of its index, so an index outside the list fails `out-of-range` and the local holds nothing. It takes no `capacity`, never both an `init` and `<sce:set>`s, and it is not written afterwards.
- **A list of unions**, `list<union:<alias>>`, is a parameter, a buffer local and a return (docs/adr/0099, "Still open" item 2), held in the containers a list of records is. It is read by `len`, walked by an `<sce:foreach>` whose item is a union a test of its tag narrows as it narrows a parameter, and read at an index only whole, by a union local copied from the element: an element at an index is no narrowing subject, so `shapes[at].kind` and `shapes[at].radius` are refused naming that repair. A union is appended to one by the name of the parameter, local or loop item that holds it, of the list's own union document.
- **A return** of a union is a union parameter or local of that union, by name.
- **A call of another algorithm** hands a union parameter or local, by name, as the argument of a parameter of `union:<alias>` of the same union document, compared by the document's identity as a record argument's schema is (docs/adr/0092, "Decided while handing a union from one algorithm to another"), in an expression (`ResolveDate(today, expression)`) and with `<sce:call>`. A union of another document, and an argument that is no name of a union (a number, a conditional, a call that answers a union), are refused there, naming the document the parameter takes (`expression/unsupported-construct`), by the judge every backend's route runs before it renders the body. Every backend passes the union in the type its unit declares on both sides: Rust hands a clone, since its union is no `Copy` type and the caller may read its own afterwards, C11 lends it by a const pointer, its address or the pointer the caller was lent it by (docs/adr/0175, D11), and every other backend hands the name as it is, by value. An algorithm whose return is a union is called by a host and a statechart alone: no place of an algorithm takes whole a union a call answers, and another algorithm's call of it is refused naming its return. Nowhere else does a union stand whole: it is no operand, no argument of a parameter of another type and no value of another place.
- **The end of a body no path reaches.** A body that ends in a chain of tests of a union's tag, each block returning, needs no `<sce:return>` after it once every case was named: no case is left there, so no path reaches the end. A case the tag's enum later gains is left there, the path reaches the end again, and the body is refused with `algorithm/return-missing` at the condition of its last test until it returns that case. The tag is one value of an enum among others: a chain of tests of any value of a closed enum ends the body so ("An enum value in a body" above), and a body that tests no such value still ends in a `<sce:return>`.
- **What a case holds.** Every case's record holds entries only, as a record parameter's does; a union one of whose cases holds a list, a record or a union is refused by name. A union inside an optional value, and a union another algorithm's call answers, are not held yet and are refused by name.
- **A statechart's call.** A statechart hands a union to an algorithm by the name of a variable of the same union document and takes one back whole into such a variable, as it does a record (docs/SCE_ACCEPTED_SUBSET.md section 2.15, "A union"; docs/adr/0092, section 6.1 item 7): the call's adapter maps the machine's own sum into the union unit's type case by case, each case's record copied as a record argument is, and maps what returns back the same way.

| Backend | `union:U` | A read of case `c`'s field `f` | A local built in case `c` | The end no path reaches |
|---------|-----------|--------------------------------|---------------------------|-------------------------|
| Rust | the union unit's enum, by value | `sce_forge_runtime::union_case::proven(u.as_c()).f`, the runtime's one read over the unit's total view `as_c() -> Option<&R>`; a field several cases leave, a `match` over them, read through the same `proven` where the tests leave some case out | `U::C(R { f: … })`, or `U::C` for an empty case | `unreachable!(…)` |
| Kotlin | the union unit's sealed interface | `u.provenC().f`; a field several cases leave, a `when` over them | `val u: U = U.C(R(f = …))`, or `U.C` for an empty case | `throw IllegalStateException(…)` |
| C++ | the union unit's struct of one `std::variant`, by value | `u.provenC().f`; a field several cases leave, a lambda that takes each case left apart by `std::get_if` | `const U u = U{U::C{R{…}}};`, or `U{U::C{}}` for an empty case | `std::abort();` |
| Go | the union unit's value struct | `u.ProvenC().F`; a field several cases leave, a function literal whose `switch` takes them apart | `u := UC(R{F: …})`, or `UC()` for an empty case | `panic(…)` |
| Swift | the union unit's enum, by value | `u.provenC.f`; a field several cases leave, a closure called where it is written whose `switch` takes each case apart | `let u: U = U.c(RPayload(f: …))`, or `U.c` for an empty case | `preconditionFailure(…)` |
| Python | the union unit's class, which every case's frozen dataclass derives from | `u.proven_c().f`; a field several cases leave, `u.value.f`, the attribute each case's record is held in | `u = UC(R(f=…))`, or `UC()` for an empty case | `raise AssertionError(…)` |
| C11 | the union unit's struct of its tag and a C `union` `as`, a parameter lent by a const pointer and a return written through the caller's (docs/adr/0175, D11) | `u.as.c.f`; a field several cases leave, a conditional over `u.tag` whose last arm is the last case left | `const u_t u = u_case_c((RPayload_t){ .f = … });`, or `u_case_c()` for an empty case | `abort();` |
| Interpreter | the plain object of its wire form, the tag beside the case's fields | `u.f`, whichever cases are left | `var u = {'kind': 'c', 'f': …};`, or the tag alone for an empty case | `throw new Error(…);` |

Every generated backend is listed in `ALGORITHM_UNION_BACKENDS` (`sce-build/src/forge/codegen_matrix.rs`). A backend that is not refuses an algorithm that holds a union by name (`generate/unsupported-feature`) where it renders it, after the body was judged as it is on every backend, and a statechart that calls one where it renders the statechart. The Interpreter's lowering (`sce-build/crates/emit/src/forge/static_js_algorithm.rs`) judges the body as every backend's route does before it lowers it, so `sce-codegen lower-algorithm` and a statechart's call run there; a statechart hands an algorithm its union and takes one back as it is, with no adapter between, since the machine's union and the algorithm's are one object, the wire's own. `sce-build/tests/a_rust_algorithm_narrows_a_union_by_its_tag.rs`, `a_kotlin_algorithm_narrows_a_union_by_its_tag.rs`, `a_go_algorithm_narrows_a_union_by_its_tag.rs`, `a_cpp_algorithm_narrows_a_union_by_its_tag.rs`, `a_swift_algorithm_narrows_a_union_by_its_tag.rs`, `a_python_algorithm_narrows_a_union_by_its_tag.rs`, `a_c11_algorithm_narrows_a_union_by_its_tag.rs` and `an_interpreter_algorithm_narrows_a_union_by_its_tag.rs` hold the eight lowerings and the refusals, `tests/integration/AnAlgorithmRunsLoweredUnderTheInterpreterTest.cpp` runs the Interpreter's, and `a_union_crosses_a_statechart_call_case_by_case.rs` and `an_interpreter_machine_reads_a_union_payload_by_its_tag.rs` hold the statechart's call; `an_algorithm_hands_a_union_to_another_by_its_name.rs` holds one algorithm's call of another on every backend and the Interpreter (`algorithm_shape_extent_at_least_one.scxml`, and `algorithm_date_handed_as_shape.scxml` refused), and `every_standard_algorithm_generates_on_every_algorithm_backend.rs` an algorithm that hands `sce:std/time/resolve_date` its date expression; the Swift lowering and the call are also compiled and run by `AnAlgorithmNarrowsAUnionByItsTagTests.swift` and `AUnionCrossesAStatechartCallTests.swift` of the Swift package. The fixtures are `algorithm_shape_extent.scxml`, `algorithm_shape_grown.scxml` and `statechart_shape_crossing.scxml` under `sce-build/tests/fixtures/union/`.

**Executed on every backend**: `sce:std/time/resolve_date` takes `union:DateExpression` (`sce:std/time/date_expression.scxml`, docs/adr/0092 section 10) and runs in the numerical conformance harness on every generated backend and the Interpreter. The manifest writes the argument as `{"union": "<union fixture>"}`, the oracle as the wire object (the tag beside its case's fields), and each case's identifier, record and fields are derived from the union's document as a record's fields are; the union and every case's record are fixtures of their own (kind `union`, and `event-schema`), since a backend's unit of the union names them as siblings. A union fixture's oracle entry holds one value of each case, which each harness builds and reads the tag of. `sce:std/time/resolve_date_at` takes a `list<union:DateExpression>` and a position, copies the expression there whole and hands it to `resolve_date`; the manifest writes the argument as `{"list_of": {"union": "<union fixture>"}}`, each element the union's wire object, and its cases fail `out-of-range` for a position past the list. A list of unions is an argument only: no fixture answers one. `sce-build/tests/an_algorithm_reads_a_list_of_unions_through_a_bound_element.rs` holds the judge, and the fixtures `algorithm_shape_at.scxml`, `algorithm_shapes_widest.scxml` and `algorithm_shapes_kept.scxml` each backend's lowering.

#### Maps and sets — `map<K, T>` and `set<K>`

A parameter, a local and a return may be a `map<K, T>` or a `set<K>` of the one type grammar (docs/adr/0108, D1 and D5): a parameter is a view of its argument and states the most entries it holds, which a map lent to it is held to (docs/adr/0169, D2.4), a local and a return state theirs, and a key and a value are held as every slot holds them, so no map stands inside another type of a slot. The body reads one with `len(m)`, `has(m, k)` and `m[k]`, walks it with `<sce:foreach in="m" item="v" key="k">` in the order its keys were first put (a set's item is each key, and binds no `key`), and writes a local with `<sce:put target key expr outcome>`, `<sce:remove target key outcome>` and `<sce:clear target>`, the statements a statechart's map variable is written by (SCE Accepted Subset §2.15, "Writing a map"), each `outcome` a local of `sce:std/collection/put_outcome.scxml` or `sce:std/collection/remove_outcome.scxml`. A map or a set whose type names the comparison its keys are walked in, `map<K, T, order:KeyBefore>` (docs/adr/0207, D1 and D6), stands in a parameter, a local and a return: `KeyBefore` is the alias of an algorithm this document imports, judged a comparison of the key where the slot is declared (`validation/map-order-comparison`, SCE Accepted Subset §2.15, "A map walked in the order of its keys"), the walk is in that order, and a put of an absent key places it by the comparison. A statechart lends such a map only to a slot whose order names the same comparison document as its variable's. A backend lowers one in the step that lists it in `ALGORITHM_MAP_ORDER_BACKENDS` (`sce-build/src/forge/codegen_matrix.rs`, that record's "Order of work", step 7); the Interpreter does, Rust and C11 are listed, and every backend not listed refuses the algorithm by name (`generate/unsupported-feature`) where it renders it. A Rust function is generic over the order of a map it is lent and of the destination of a map it returns (`O0: ::sce_portable_bytes::MapOrder<K>`, `OR` for the destination's), the caller's as the bound and the storage are, and holds a map it builds in a unit type its own unit declares, `<Algorithm><Alias>Order`, whose `before` calls the imported comparison; a caller that is no statechart builds the map it lends in that type (`sce-build/src/forge/rust_algorithm_map.rs`). A C11 function reaches a map it is lent and its destination through the address of the caller's map (`sce_map_core_t *`), whose layout carries the comparison, and holds a map it builds in the type its header declares over the imported comparison's function, `sce_static_map_<key>_<value>_<bound>_by_<comparison>_t`, the type a machine holds a variable of the same parts and order in. In a generic the order may be an algorithm parameter (`set<$K, order:before>`, docs/adr/0166, D2): naming it so is a use of the parameter, the check once holds the parameter's declared signature to a comparison of the key (`validation/map-order-comparison` on the generic's own line), and each instance imports the argument under the parameter's name, so the instance's order is that algorithm. A type argument that holds an ordered map names its comparison by the importer's alias, which the instance imports under an alias of its own and its identity holds by the comparison's document.

- **`<sce:param name="resets" type="map&lt;record:Zid, uint64&gt;[64]" inout="true"/>`** — a map or a set the algorithm writes in place, each write seen by the caller when the call returns (D6 item 2). `inout` stands only on a map or a set parameter, and only on an algorithm that does not declare `may-fail`: a failure would leave the map half written, so one that does is refused as `algorithm/inout-on-may-fail`. In an algorithm that does not, every `<sce:put>` names an `outcome`, since a put with none fails on a full map, and a read `m[k]` is proven inside the map where a guard holds `has(m, k)` and nothing between writes the map or the key. Every other parameter is a read-only view, and a write of one is `algorithm/lvalue-unsupported`.
- **A map return** declares `may-fail`, as a list a statechart takes does, and the variable it is assigned to holds its bound.
- **A loop** walks the map itself where its body writes the map at no depth, and a copy of it as it was when the loop began only where the body writes it (D6 item 3).

`sce-build/tests/fixtures/static_datamodel/algorithm_take_generation.scxml` keeps the latest generation of each peer in an `inout` map keyed by a record of two `uint64` halves and answers a union of `taken`, `duplicate` (the last generation) and `no_room`. A backend lowers an algorithm's map in the step that lists it in `ALGORITHM_MAP_BACKENDS` (`sce-build/src/forge/codegen_matrix.rs`, docs/adr/0108 "Order of work" step 7); Rust and C11 are listed. Rust lends a map by `&` or `&mut` the caller's and holds a map local and a walk's copy in the frame; C11 reaches every map through an address in its caller's storage: a map lent, a map returned, and a map local or a walk's copy held where the caller holds a call's storage. On both, an algorithm with no map it is lent or returns takes its caller's seed where it builds a map or calls an algorithm that takes one (docs/SCE_ACCEPTED_SUBSET.md §2.15). Every other backend refuses such an algorithm by name (`generate/unsupported-feature`) where it renders it, after the body was judged as it is on every backend.

**Executed in the numerical conformance harness** on each backend `ALGORITHM_MAP_BACKENDS` lists and on the Interpreter (docs/adr/0108, "Order of work" step 7b): `take_generation`, and `any_above` (`sce-build/tests/fixtures/static_datamodel/algorithm_any_above.scxml`), which only reads the map it is lent. The manifest writes a map argument as `{"map": {"key": <part>, "value": <part>}, "capacity": N}`, with `"inout": true` where the algorithm writes it in place, each part an integer, a `bool` or `{"record": "<event-schema fixture>"}`, and `N` the bound of the map each harness builds; the oracle writes the map in its saved form (D8), the array of its entries in the map's order, each `[key, value]`, a 64-bit integer as the text of its digits, and states under `after` the map each `inout` slot is left holding. An answer of a union is written `{"union": "<union fixture>"}` and compared with the oracle's wire object. A backend that lowers no algorithm's map leaves such a fixture out of its harness by that list (`conformance::lang_supports_fixture`).

#### A graph over an algorithm's tables — `<sce:graph>`

An algorithm's body may declare a graph over two of its own tables and search it with the five statements a statechart searches one with (docs/adr/0165, D1 to D3, and its amendment of 2026-12-22; SCE Accepted Subset §2.15, "A graph over a machine's tables", holds the meaning, the results and the codes). `<sce:graph id nodes edges tail head weight? symmetric?>` is a statement of `<sce:body>` at its top level, before the first statement that names it, and holds no value; `nodes` and `edges` each name a parameter or a local that is a map or a set whose type states its bound as a number or a limit, and a vertex is a number, a `bool` or a text. `<sce:reach>`, `<sce:breadth-first>`, `<sce:shortest-paths>`, `<sce:topological-order>` and `<sce:prune>` stand wherever a statement does, each writing locals of the body whole: a parameter is never a result (`graph/result-target`), and a `<sce:prune>` writes its tables, each a local or an `inout` parameter. The answer is a function of the tables' contents alone, and a statement cannot fail, since what it reads is proven total where the document is read; a walk whose body holds one copies the map it walks. A statement costs the library's term over the bounds of its tables, the ranking of each by a heapsort and the search's `V + A` with the heap of the weighted and of the ordering search, held in the algorithm's budget (docs/adr/0169, D2 item 5), so a bound that names a limit moves the cost with it.

The backends of `GRAPH_BACKENDS` (`sce-build/src/forge/codegen_matrix.rs`), Rust, lower it: each statement is the one Rust spelling a machine's statement has, inside a block that holds the working storage made for the bounds of the graph's tables, gone when the statement ends, so the function's signature does not change and it allocates nothing. Every other backend, and the Interpreter's lowering, refuses the algorithm by the name of the statement or the graph (`generate/unsupported-feature`, docs/adr/0165, D7), before anything of the maps it reads is asked. **Executed in the numerical conformance harness** on each backend `GRAPH_BACKENDS` lists: `reports_above` (`sce-build/tests/fixtures/static_datamodel/algorithm_reports_above.scxml`), whether one person is above another over reporting lines, a reach over the graph from each person to the one they report to; every other backend leaves it out of its harness by that list (`conformance::lang_supports_fixture`).

#### Evaluated at build — `evaluated-at-build`

An algorithm whose `<sce:signature evaluated-at-build="true">` states it is evaluated where its caller is built as well as where it runs (docs/adr/0231). The Rust backend declares it a `pub const fn`, so a constant of its caller, `const TABLE: u32 = build_checksum(&DATA);`, calls the same function a call at run time does and is the value that call answers. Every other backend prints it as it prints any algorithm, and a document that says nothing is evaluated where it runs alone.

What a constant evaluates is what the body may hold, and each other construct is refused by name (`generate/unsupported-feature` for a statement, a parameter, a return or an import, `expression/unsupported-construct` for an expression; docs/adr/0231, D5):

- it takes, holds and returns numbers, `bool`s, values of an enum and records whose fields are those, and reads the byte strings, texts and lists of those its caller lends;
- it walks a byte string or a list a parameter lends, with `<sce:foreach>`, and loops with `<sce:while>`;
- it calls only algorithms evaluated at build, and imports nothing else but enums and event schemas;
- it holds no buffer, no `<sce:append>`, no value that may be absent, no union, no map or set, no codec, no bounded collection and no record that holds a text or a list; it compares texts, byte strings and records with nothing; it joins no text, tests no text, rounds no real, takes no `max` or `min` and shifts by no count the analysis has not proven below the width; and its build counts no ticks.

Its body is written as a constant evaluates it (docs/adr/0231, D4): a failure of a `may-fail` body is handed on by the `match` `?` stands for, a walk takes the first element of the slice by its own pattern and keeps the rest, and two values of an enum are compared by the numbers they carry (`to_underlying`). Its integer operations are the runtime's `checked` and `proven` functions every Rust algorithm calls (section 3.4.1), so an overflow a constant meets is the failure the call meets at run time; a constant that takes the value of a failed call, or a proven fact found broken, is a compile error. Held by `sce-build/tests/an_algorithm_evaluated_at_build_is_a_const_fn.rs`, which builds a program whose constants call the algorithms and runs it.

#### Test vectors — `<sce:test-vector>`

A row of an algorithm's own reference: the arguments it is handed and the value it returns, written after the body and run by each backend's sidecar as tests of its own, beside the unit the algorithm generates.

```xml
<sce:test-vector hex="11220033" value="0311220233"/>
<sce:test-vector value="K-A."><sce:given param="cp" value="65"/></sce:test-vector>
```

- **Arguments.** One `<sce:given param="..." value="..."/>` per parameter, in any order, each parameter given once; or, for an algorithm whose one parameter is a byte string, the `hex` attribute alone. A `<sce:given>` that names no parameter or names one twice is refused at its `param`, a parameter given nothing is refused naming the `<sce:given>` it lacks (`validation/missing-element`), and `hex` beside a `<sce:given>`, or against any other signature, is refused at `hex`.
- **Literals.** Each argument and `value`, the expected return, are read by the type their slot declares: `true` / `false` for a `bool`, an integer literal of the type's range for a number, the attribute as written for a text (no NUL), and hex for a byte string (empty for an empty one). A text or a byte string is held to the bound its type states.
- **What no row writes.** A float is computed in each backend's own precision and a row compares exactly, a value of an enum is named by a variant its own document declares, and a list, a record, a union, an optional, a map, a set and a decimal are no one literal: each is refused at the literal, with the reason. An algorithm that holds a map or a set, or imports a bounded collection, takes more than its declared parameters, so its rows are refused. Every refusal is `validation/attribute-rule-violated`, raised where the document is read, so `check` reports it; such an algorithm is checked through the conformance harness instead.
- **What the sidecar calls.** The call any caller makes: a text or a byte string the algorithm returns is written into a destination the row holds where the unit takes one (Rust's `Inline` `SceString` / `SceBytes`, C11's `<symbol>_bytes_t` and the `<symbol>_text_t` of a text built in a text buffer) and compared by its contents; a `may-fail` algorithm's failure fails the row. Rust's sidecar `<unit>_test.rs` is a module of its own beside the unit, which a crate declares `#[cfg(test)] mod <unit>_test;`; C11 and C++ write `<unit>_test.h`, Go `<unit>_test.go` in the unit's package, Python `<unit>_test.py`, Kotlin `<Unit>TestVectors.kt`.

`algorithm_crc16`, `algorithm_cobs_encode`, `algorithm_bytes_squeeze`, `algorithm_text_buffer`, `algorithm_bytes_equal` and `algorithm_tick_elapsed` (`tests/forge/resources`) state rows of every form, and `algorithm_declared_test_vectors_execute` runs each document's Rust rows.

### 4.13 view

Amended by: ADR 0151 (D1, D2, D3, D5, D6, D8, D11 and D12; steps 2, 3, 5 and 8 of its order of work): the kind, its reader, its plan, its refusals, its reference evaluator, the Rust lane's circuit, and its relations and viewers there. ADR 0194 (D1 to D5, D9 and D11; steps 2 and 3 of its order of work): its parameters, its pages and their refusals; and its amendment of 2026-12-27 (A2): a viewer of one of several kinds.

A read model: a relational query over a machine's bounded keyed tables, read where the document is read into one typed plan, maintained by each change of the tables (ADR 0151 D4), and, for a view with a viewer, computed for each viewer only from the rows that viewer may read. A view is a document of its own and is not inline-eligible; a machine holds its value as a variable (ADR 0151 D9; `docs/SCE_ACCEPTED_SUBSET.md` §2.15).

```xml
<scxml sce:kind="view" name="board">
  <sce:import kind="event-schema" src="task.scxml" as="Task"/>
  <sce:import kind="event-schema" src="project.scxml" as="Project"/>
  <sce:import kind="event-schema" src="person.scxml" as="Person"/>
  <sce:import kind="event-schema" src="task_line.scxml" as="TaskLine"/>
  <sce:import kind="event-schema" src="board_row.scxml" as="BoardRow"/>
  <sce:import kind="view" src="access.scxml" as="Access"/>
  <sce:viewer of="person"/>
  <sce:table name="tasks" type="map&lt;uint64, record:Task&gt;[tasks_max=10000]">
    <sce:visible relations="Access" relation="viewer" object="row.project" at="row.relations_at"/>
  </sce:table>
  <sce:table name="projects" type="map&lt;uint64, record:Project&gt;[projects_max=500]">
    <sce:visible relations="Access" relation="viewer" object="key" at="row.relations_at"/>
  </sce:table>
  <sce:table name="people" type="map&lt;uint64, record:Person&gt;[people_max=2000]" public="true"/>
  <sce:query>
    <sce:from table="tasks" as="t"/>
    <sce:join table="projects" as="p" on="p.key === t.row.project"/>
    <sce:join table="people" as="a" on="a.key === t.row.assignee" kind="left"/>
    <sce:where cond="t.row.open"/>
    <sce:group by="p.key">
      <sce:field name="project" expr="p.key"/>
      <sce:field name="title" expr="p.row.title"/>
      <sce:count name="open"/>
      <sce:nest name="next" row="record:TaskLine" order="t.row.due asc" bound="per_project=5">
        <sce:field name="title" expr="t.row.title"/>
        <sce:field name="assignee" expr="a.row.name"/>
      </sce:nest>
    </sce:group>
    <sce:order by="open desc"/>
  </sce:query>
  <sce:result type="record:BoardRow" key="project" bound="board_rows=200"/>
</scxml>
```

**The document.** At most one `<sce:viewer of>`, `person` or `instance`, or `<sce:viewer of="principal" kinds>`, a principal of one of the kinds `kinds` names (ADR 0194, the amendment of 2026-12-27, A2): each is the `subject_type` of the tuples that name one, separated by spaces, each once, and none of them is `everyone`. A viewer of a kind is that kind and its identity, so the license 7 is never the user 7, each counts once in `max_viewers`, and two views name one viewer where they name the same kinds, in whatever order. One `<sce:table name>` per input table, of a `type` that is a `map<K, V>[B]` (a row is `key` and `row`) or a `set<K>[B]` (a row is `key`), or of another `view` it imports (a row is a record of that view's result, ADR 0151 D3). Each table of a type says who may read a row: `<sce:visible relations relation object>`, the relation a viewer must stand in to the object `object` names (an expression over the row's `key` and `row`), derived by the document of relations imported as `relations`, and, with `at`, the row's unsigned field that holds the position of the relations' stream its writer read (ADR 0151 D6; a row whose position the relations have not been followed to is visible to no viewer); or `public="true"`. A table of a view reads that view's rows as its viewer reads them. Then one `<sce:query>` and one `<sce:result type key bound>`, or one `<sce:relation>` per relation (below).

**The operators** (ADR 0151 D1), in the order they apply: one `<sce:from table as>`; any number of `<sce:join table as on kind>` (`inner`, the default, or `left`, whose right side's names are then each of an optional type) and `<sce:where cond>`; one `<sce:group by>`, whose `by` lists the expressions the rows are grouped by, of `<sce:field name expr>` (a value the `by` determines), `<sce:count name>`, `<sce:sum name expr>`, `<sce:min name expr>`, `<sce:max name expr>` and `<sce:nest name row order bound>` (the group's rows, each a record of `row` of its `<sce:field>`s, cut at `bound` by its order, and the count of them all), or one `<sce:select>` of `<sce:field name expr>`; and at most one `<sce:order by>`, its keys separated by commas, each followed by `asc` or `desc` or neither (ascending) and, on a key that may be absent, by `absent first` or `absent last`. A nest's column is of a record of the result's own scope that declares exactly `rows`, a `list<record:R>[B]` of the nest's row record at its bound, and `total`, an unsigned integer that holds the group's largest count: the record ADR 0151 D2 generates for a nest. A `sum` of integers is held in an integer field that holds every sum the group's largest count reaches; a `sum` of a floating type is kept exactly in a long accumulator (Kulisch and Miranker) whose width the build computes from the column's format and the group's largest count, and is rounded once into a floating field; a `sum` of a `decimal(P, S)` is exact, the sum of the coefficients, held in a field of a decimal type of `S` fraction digits or more that holds every sum the group's largest count reaches (ADR 0162 D11); `min`, `max` and an order take every type, and a field that holds one value of a `min` or a `max` is of a type that holds every one. Every expression is SCE's expression language (§3.4) over the names in scope, an equality written `===`, typed in a closed scope, and proven total by the rule of ADR 0133: a view has no `error.execution` to raise. The columns of the group or the select are the fields of the result's record, every one of them.

**The plan** (`sce-build/src/forge/view`). The build reads the document, and every view it imports, into a `ViewPlan`: plain data, a list of operators each reading only operators before it, that the reference evaluator, the translator of the model and the lane's circuit each take whole. Each table is read by a scan, and the scan by the filter of its table alone, the semi-join with the objects the viewer may read its rows by (ADR 0151 D6); `ViewPlan::verify` refuses a plan in which any other operator reads a scan, so a plan that would read a row before its filter is not one the build makes. The key of each operator's rows is inferred by functional dependency (D2): a table's key; a join's pair of keys, or the left side's alone where the join equates the right side's key with a value of the left; the columns of a group that give its `by`. Every order is by the one total comparison of ADR 0151 D2 each type has: an integer by its number, `false` before `true`, a floating number by IEEE 754-2019 totalOrder, a decimal by the number it denotes, whatever its scale, so a join of two scales meets the rows of one number (ADR 0162 D2), a text by its code points with no collation and bytes as unsigned bytes (a prefix first), an enum in its declared order, a record by its fields in order, a list by its elements, and an absent value before every present one, so first under `asc` and last under `desc` unless the key says `absent first` or `absent last`. The result's order is the keys written, completed by the result's key, and a nest's by the key of the rows it holds, so no two rows are tied; the result and a nest are cut by their order at their bound, and each carries `total`, whose width the plan states from the largest count its terms allow. A plan of a view with a viewer is lifted over every viewer at once (D6): every operator from a filter on carries the viewer as the column `_viewer`, a join of two that carry it is on equal viewers as well as on its own columns, and every group, order, nest and the result have it as the first column of their key; `ViewPlan::verify` refuses a plan that joins, groups or orders the rows of two viewers together. Every count of rows is a term of the bounds the document names (D8): a join on a key holds its left side's rows, any other join their product, and the plan states each part of what the view holds between two changes as such a term.

**A document of relations** (ADR 0151 D5) reads one `set<record:Tuple>[B]` whose record declares `object_type`, `object_id`, `relation`, `subject_type`, `subject_id` and `subject_relation` (a text, empty for a principal), and holds one `<sce:relation name object>` per relation, Zanzibar's namespace rewrites: its children `<sce:direct subjects everyone>` (the subjects of its tuples, a set of principals expanded through the `object#relation` sets `subjects` names; and, where `everyone="true"`, every principal there is, of a tuple whose `subject_type` is `everyone`, its `subject_id` zero or empty and its `subject_relation` empty (ADR 0194, the amendment of 2026-12-27, A3): any other relation takes nothing from such a tuple), `<sce:computed relation>` (another relation of the same object), `<sce:through relation then>` (the relation `then` of each object the tuples of `relation` name) and `<sce:all>` (an intersection) are united, less what one `<sce:but-not>` derives. The build reads them as rules of Datalog and evaluates them in strata, each after every relation it excludes. A relation a tuple may say everyone stands in, by its own `everyone="true"` or through a term that reads one, is read as a member of a union alone: under `<sce:all>`, and on either side of `<sce:but-not>`, it is `generate/unsupported-feature`. A view read by pages whose every operator reads one row at a time (no group, left join or cut) keeps the rows of everyone, and of a table declared `public`, once and not for each viewer, and a page is the merge of those and the viewer's; such a view is a table of no other view.

**Parameters and pages** (ADR 0194, D1 to D5 and D9; steps 2 and 3 of its order of work). A view may declare, after its imports and its viewer and before its tables, the values a read supplies: `<sce:param name type>`, each named once, of the one type grammar, and used as `$name` in a `<sce:where>`. A parameter stands once, in a top-level conjunct (of `&&`) of a where, as a *lookup* `col === $p` or as a *seek bound* `col OP $p` (`<`, `<=`, `>`, `>=`), either side, of a column of a relation in scope of the parameter's type; a seek bound's column is the result's *seek column*, the first column the order names that no lookup fixes, which a select field `expr` or a group's `by` carries unchanged. The build takes each such conjunct out of its where, so no expression of the plan names a parameter (`ViewPlan::verify` refuses one that does), and keeps every binding's rows at once, keyed by them: each operator after a lookup's selection carries its column as `_param_<name>`, a group holding it in its `by` after the viewer, and the order and the result's key begin with those columns after the viewer, in the order the parameters are declared (D3). A view with parameters is read by pages, and declares, after its result, `<sce:page type="record:P" after="record:A">`: `A` declares exactly the *seek key*, the columns the order names (each order term then names a column of the result) and then the result key's columns it does not, each of its type in the result; `P` declares exactly `rows`, a `list<record:R>[B]` of the result's record at its bound, `total`, an unsigned integer that holds the result's rows, and `next`, an `optional<record:A>`. The plan of a view read by pages ends at its order, uncut: the arrangement a read seeks in (D5). A conjunct `contains(col, $p)` (the amendment of 2026-12-31) is the third form a parameter stands in: `col` is a `json_object` that is never absent and `$p` one of at most 8 members and no deeper, and a row is kept where its object has every member of `$p` at its first level, by name and by canonical text, so `{}` keeps every row. The build carries the column as `_param_<name>` and keys nothing by it, a view has one such conjunct, and no `<sce:group>` follows it. The page then states `examines="N"`, the most rows a read looks at, a bound by name like any other, and its record declares `rows` and `next` and no `total`. A read looks at the shortest of the lists of the rows that have one member asked for, of two as short the one of the first member by its name, shows those of it that have every member, and stops at `min(limit, bound)` rows shown, at `examines` looked at or at the end of the list; `next` is the seek key of the last row looked at where the list goes on. So a page may be short of rows and have a `next`, and an absent `next` alone ends a walk. On Rust the circuit keeps, beside the rows of every binding, an ordered list of them for each member some row has, each row held once and shared by its lists, and a change costs one descent for each member a row loses, gains or keeps; `sce-codegen view eval` answers such a page as well. A parameter may state who may name a value of it, by one `<sce:visible relations relation/>` within it (the amendment of 2026-12-27, A4), where the view has a viewer and the parameter is of the type of a tuple's object: the relation is asked of the value once a read, no row carries it, and a viewer that does not stand in it is answered as of a value nothing is of, in content and in work. A page (D4) is the rows of the binding whose seek key is after `after` in the order, the first `min(limit, bound)` of them, found by a descent in the order and never by a count of rows to skip; `total` is the count of the binding's rows, and `next` the seek key of the last row read where a row follows it, absent otherwise, so a limit of 0 reads the count alone. The reference evaluator answers a page by the query with the values in place, and by the arrangement, every binding's rows at once (T3); `sce-codegen view eval DOCUMENT TABLES --param NAME=JSON --after JSON --page-limit N` prints it. T3 and T4 (a walk, each read after the `next` of the one before, reads each row its changes do not move exactly once) are proved by Verus over `backends/rust/formal-spec/view.rs` (`docs/formal/README.md`). On Rust the circuit of such a view keeps every binding's rows in an ordered, counted arrangement and reads a page by descents in it (ADR 0194, D5), and a machine that holds the view hands its host a page by `<Machine>Observe::view_<name>(&params, after, limit)`, after the viewer's hold where the view has a viewer (D6).

**Refusals** (ADR 0151 D12; ADR 0194 D11) the document alone decides, each by its code: `view/result-key-not-unique` (a result key the build does not infer), `view/bound-without-order` (a bound the rows may reach and no order), `view/cycle` (a view that reads itself), `view/relation-cycle-through-exclusion`, `view/table-without-visibility`, `view/viewer-mismatch` (a view with no viewer that names a relation, or that reads a view with one; a view that reads a view of another viewer), `view/expression-may-fail` and `view/aggregate-may-overflow` (a count, an integer or a decimal sum or a nest's `total` its field's type may not hold, from the column's type and the group's largest count), `view/parameter-unused` (a parameter no expression names), `view/parameter-not-keyed` (a parameter in no top-level conjunct, in two, in a bound of another column than the seek column, in a second `contains` or one of a column that may be absent or before a group, or of a document of relations), `view/parameter-type-mismatch` (a parameter of another type than its column takes), `view/page-mismatch` (parameters with no page, an order term that names no column of the result, a page or an `after` record of another shape, and an `examines` without a `contains` or a `contains` without one) and `view/parameterized-view-read` (a view that reads a view with parameters as a table); a page of a view that states no order is `view/bound-without-order`. The refusals that need the machine or the deployment (`view/binding-mismatch`, `view/visibility-without-position`, `view/assigned` and `view/filtered-table-flows-out`) are made in the steps that read them. Rust is the lane (ADR 0151 D11): a view with no viewer is printed as the circuit that maintains it (`sce-build/src/forge/view/rust.rs`), over the operators of `sce_forge_runtime::view_maintenance` (the runtime's `view-maintenance` feature, which turns on `alloc`), and held to the reference evaluator after every change by `backends/rust/generator-judged/tests/judged/forge_view.rs`; a view with a viewer is printed lifted over the viewers it keeps, its filters reading a document of relations, which is a unit of its own evaluated by strata and maintained by DRed (ADR 0151, step 8), and a machine keeps it for at most `max_viewers` viewers a host holds, a bound the build gives (`--limit max_viewers=N`), a viewer of one of several kinds held as `<View>Viewer::of(kind, id)`; and on every other backend and the Interpreter a valid view is refused by name (`view/backend-unsupported`). `sce-build/tests/a_view_document_is_read_into_one_plan.rs` holds the board above read into one plan, each refusal, a floating sum and order, the absent terms, and a plan with its filter after a join, or with a join of two viewers on its own columns alone, refused by `verify`; `sce-build/tests/a_view_parameter_keys_the_arrangement_it_keeps.rs` holds the view of ADR 0194 D4 and a group whose lookup column is not in its `by` read into plans that begin with the parameter column, each refusal of its parameters and pages, and a plan that names a parameter or does not carry a lookup's column refused by `verify`; `sce-build/tests/a_page_is_a_seek_in_the_total_order.rs` holds the evaluator's pages to D4. A deployment whose `subscribable:` names a variable that holds a view with parameters is refused where the machine is generated with it (`view/parameterized-view-subscribed`, ADR 0194 D10).

**A page over the wire** (ADR 0194, D7 and its amendment of 2026-12-27). A deployment lists a view with a page `readable:`, with the request it is asked for by, and the host of the machine answers that request itself, between two macrosteps: the request's schema declares the view's parameters, `after` and `limit`, the answer is the page's record, and the document takes no transition on either. A view with a viewer is answered for who the server itself knows the asking instance as, the instance, the person it acts for, or that person as one of `kinds` by the issuer that vouches for them, and never for one the request names. What does not fit is `view/readable-mismatch` (`docs/SCE_ACCEPTED_SUBSET.md` §2.8; how it is written and what a client is told: `docs/SCE_SERVER_DEPLOY.md` §2.9).

---

## 5. Kind Composition

Kinds are not isolated. In real specifications, state machines reference lookups, procedures invoke codecs, and guards depend on conditions. The composition model uses SCXML's existing `<datamodel>` and `<cond>` mechanisms.

### 5.1 Composition Rules

```
statechart ──→ references all other kinds (guard, action, onentry)
    ├──→ lookup     (inline: guard references lookup result)
    ├──→ condition  (inline: guard uses named condition)
    ├──→ codec      (inline: onentry encodes, transition decodes)
    ├──→ transform  (inline: guard/action uses computed value)
    ├──→ procedure  (standalone: invoked via W3C <invoke>)
    ├──→ validator  (standalone: called in guard)
    ├──→ observer   (standalone: events feed into statechart)
    └──→ filter     (standalone: filtered values used in guards)

Other compositions:
    procedure ──→ codec (encode request, decode response)
    observer  ──→ filter (monitor filtered values)
    validator ──→ transform (validate after conversion)
```

### 5.2 Procedure Invocation via W3C `<invoke>`

Procedures are invoked using the standard W3C `<invoke>` element, not a custom `sce:invoke`. This preserves W3C compatibility and reuses the existing invoke codegen infrastructure. The procedure SCXML is a standalone file; `<invoke>` runs it asynchronously as a child state machine.

```xml
<!-- Standard W3C invoke — procedure runs as child, reports done.invoke when finished -->
<state id="unlocking">
  <invoke type="scxml" src="securityAccess.scxml" id="securityProc">
    <param name="ecuAddr" expr="ecuAddr"/>
    <finalize>
      <assign location="unlockResult" expr="_event.data.result"/>
    </finalize>
  </invoke>
  <transition event="done.invoke.securityProc"
              cond="unlockResult === 'success'"
              target="securityUnlocked"/>
  <transition event="done.invoke.securityProc"
              cond="unlockResult === 'failure'"
              target="securityLocked"/>
</state>
```

The procedure SCXML reaches a `<final>` state with `<donedata>` containing the result, which generates the standard W3C `done.invoke` event with the result accessible via `_event.data`.

### 5.3 Composition Example

The following design sketch combines statechart (document-level), lookup +
condition + codec (inline), and procedure (standalone via invoke). Its direct
inline-kind calls and the hand-written C++ illustration below describe the
intended host integration, not code currently emitted by the generator.
The declaration syntax emits sibling artifacts; guard/action binding remains
subject to **Kind Reference Resolution** above.

```xml
<scxml xmlns:sce="http://sce.dev/ext"
       sce:kind="statechart" initial="defaultSession">

  <datamodel>
    <!-- Inline lookup: external signal ENG_EngSta → engine status.
         The body is the standalone lookup's body: an input, an output,
         and the table. -->
    <data id="engineStatus" sce:kind="lookup">
      <datamodel>
        <data id="ENG_EngSta" sce:type="uint8" sce:direction="in"/>
        <data id="status" sce:type="string" sce:direction="out"
              sce:default="STOP"/>
      </datamodel>
      <sce:entry key="0x00" value="STOP"/>
      <sce:entry key="0x03" value="RUNNING"/>
      <sce:entry key="0x07" value="FAULT"/>
    </data>

    <!-- Inline condition: named composite guard -->
    <data id="canEnterProgramming" sce:kind="condition">
      <datamodel>
        <data id="engineState" sce:type="string" sce:direction="in"/>
        <data id="ignition" sce:type="bool" sce:direction="in"/>
        <data id="allowed" sce:type="bool" sce:direction="out"
              expr="engineState === 'STOP' &amp;&amp; ignition === true"/>
      </datamodel>
    </data>

    <!-- Inline codec: response parser -->
    <data id="securityResponse" sce:kind="codec">
      <datamodel>
        <sce:field id="result" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
        <sce:field id="seed" sce:type="uint32" sce:byte="1" sce:bit-size="32"
                   sce:endian="big"/>
      </datamodel>
    </data>

    <!-- Inline codec: write request encoder -->
    <data id="writeDataRequest" sce:kind="codec">
      <datamodel>
        <sce:field id="did" sce:type="uint16" sce:byte="0" sce:bit-size="16"
                   sce:endian="big"/>
        <sce:field id="payload" sce:type="bytes" sce:byte="2"
                   sce:bit-size="tail" sce:max-size="255"/>
      </datamodel>
    </data>

    <data id="writeData" sce:type="bytes" sce:direction="in"/>
  </datamodel>

  <!-- Statechart uses inline kinds in guards and actions -->
  <state id="defaultSession">
    <transition event="SID_0x10_0x02"
                cond="canEnterProgramming"
                target="programmingSession"/>
  </state>

  <state id="extendedSession" initial="securityLocked">
    <state id="securityLocked">
      <transition event="requestUnlock" target="unlocking"/>
    </state>

    <!-- Procedure invoked via standard W3C <invoke> -->
    <state id="unlocking">
      <invoke type="scxml" src="securityAccess.scxml" id="securityProc">
        <param name="ecuAddr" expr="ecuAddr"/>
        <finalize>
          <assign location="unlockResult" expr="_event.data.result"/>
        </finalize>
      </invoke>
      <transition event="done.invoke.securityProc"
                  cond="unlockResult === 'success'"
                  target="securityUnlocked"/>
      <transition event="done.invoke.securityProc"
                  cond="unlockResult === 'failure'"
                  target="securityLocked"/>
    </state>

    <state id="securityUnlocked">
      <transition event="SID_0x2E"
                  cond="engineStatus === 'STOP' &amp;&amp; ignition"
                  target="writing"/>
    </state>

    <state id="writing">
      <onentry>
        <send event="SID_0x2E">
          <param name="payload" expr="writeDataRequest.encode(0xF190, writeData)"/>
        </send>
      </onentry>
      <transition event="response">
        <!-- expr uses data id directly; codegen maps to generated type -->
        <assign location="writeResult"
                expr="securityResponse.decode(_event.data)"/>
      </transition>
      <transition cond="writeResult.result === 0x00" target="writeSuccess"/>
      <transition cond="writeResult.result !== 0x00" target="writeFailed"/>
    </state>
  </state>
</scxml>
```

### 5.4 Resolution Rules

**Shared references**: When two statecharts reference the same standalone lookup, the lookup is generated once as an independent header. Both statecharts `#include` it. No duplication.

**Name isolation**: Standalone kinds generate code in a namespace derived from their filename (`SCE::Generated::<filename>`). Inline kinds generate code in the parent statechart's namespace. No collision possible.

**Circular composition**: Prohibited at the static reference level. Build-time analysis detects cycles and reports an error. Note: event-based communication is not a cycle — observer emits events that a statechart receives via its event queue. This is asynchronous decoupling, not a reference cycle.

**The standard library**: an `<sce:import src>` that begins `sce:std/` names a document of SCE's standard algorithm library — general-purpose algorithms written once, under the repository's `stdlib/`, so every consumer imports the same implementation rather than writing its own per language:

```xml
<sce:import kind="algorithm" src="sce:std/time/days_from_civil.scxml" as="civil"/>
```

The library holds statecharts as well as algorithms and schemas: `sce:std/shared/record_list.scxml` is one copy of a shared list of records (docs/adr/0042), which a statechart invokes as a child session by the same kind of name (`<invoke type="scxml" src="sce:std/shared/record_list.scxml">`, docs/SCE_ACCEPTED_SUBSET.md, "Child sessions") and `sce-codegen generate` generates by it. The library is embedded in `sce-codegen` and is never looked up on disk: a search path would let two machines resolve one name to two documents. Which version of a standard document a machine was generated against is therefore decided by the generator that generated it, and the `stdlib/` tree is part of that generator's source witness (`sce-codegen verify-generator`). A build that generates the importing document lists the standard document in its input set by the same name, the way it lists a sibling file. A relative `src` inside a standard document resolves inside the library. A name the library does not hold is refused as a missing import, naming the library as where it looked. A standard document's name keeps its meaning once published; a changed meaning is a new name.

**Generating a design with what it imports**: `sce-codegen generate` generates the one document it is given; an imported forge kind is a unit of its own, which the importer's code names by package and does not contain. `generate --with-imports` generates the documents named and every document they reach, each once, in one run:

```bash
sce-codegen generate src/door.scxml --with-imports -l kotlin \
    --kotlin-package-prefix com.acme.door --output-dir build/generated/kotlin
sce-codegen generate src/door.scxml --with-imports -l go \
    --go-module-prefix example.com/acme/door/generated --output-dir generated
sce-codegen generate src/door.scxml --with-imports -l rust --output-dir src/generated
```

What a run reaches: every `<sce:import>`, transitively (a relative `src` beside the document that imports it, an `sce:std/...` name from the library this generator embeds, and an import a standard document makes inside the library); every child an `<invoke type="scxml" src="...">` names by its file (the `<stem>.scxml` beside the statechart, as its own generation reads it; a file that is not there is refused at the `<invoke>`) and every document a hybrid `<invoke>` declares in `sce:candidates`, each generated as that statechart's child into its package, as `generate --as-child --parent-stem` generates one; and what a standard statechart started by `<invoke src="sce:std/...">` imports (the child itself is generated in-line with its parent, as always). Several documents may be named; one reached twice is generated once. Each is generated exactly as `generate` generates it alone, with the same flags, below `--output-dir`, which is the root of the tree, at the directory its package requires:

| Language | A forge kind | A statechart |
|---|---|---|
| Kotlin | `com/sce/generated/<snake>/`, the package `import com.sce.generated.<snake>.*` names, whatever the machine's prefix | its package: `--kotlin-package-prefix` (default `com.sce.generated`) and the stem, one directory per segment |
| Go | `<snake>/`, imported as `<--go-module-prefix>/<snake>` (so the prefix names the module path of the output root) | `<snake of the stem>/` |
| Rust, Python, C++, C11 | the root, beside the others (`use super::<snake>`, `from . import <snake>`, `#include "<snake>.h"`) | the root |

`<snake>` is the document's own name (an algorithm's `name=` when it sets one), snake-cased, not its file's. The directories come from the generator's own rule for the import line, so a tree it writes is one its import lines resolve in. `--assert-unchanged` compares the whole tree (a build's drift check), and `--plan` lists every file of it (what a build declares as outputs), and `--write-deps` writes one depfile for the run (its target the first file written, its prerequisites every document and template any member read, less every file any member wrote). `--input-root` roots the source hash of the project's own documents; a standard document keeps the library's. The flags that describe one document's output (`--as-child`, `--parent-stem`, `--emit-ast`) are refused with it, and so is `--deploy`: a deployment is a set's question, which `orchestrate --deploy --with-imports` answers for the same documents (below).

A reference that names no document is refused before anything is written, where the reference is written, as the importing document's own generation would refuse it. Every refusal raised while generating a document the run reached carries the references that brought it in, as related sites of role `reached-from` (SCE_ERROR_CONTRACT.md §2.4), the document named on the command line first, so an import three documents down is reported with the route to it. The run prints one manifest, as a document set does: every file written, no `document_kind`, and the facts a set answers as a union.

`orchestrate --document` (and `--scxml`, `--forge`) takes a standard document by its library name too, read as `generate` reads one.

**A document set with what it imports**: `orchestrate` compiles the documents it is given as one set (the cross-document registry, and with `--deploy` the deploy's validators and per-machine files), and takes nothing they import unless it is named. `orchestrate --with-imports` grows the set by every document its documents reach, found by the same walk as `generate --with-imports`, so a deployment's statechart is given without the forge documents it imports, the standard library's among them:

```bash
sce-codegen orchestrate --document src/door.scxml --with-imports \
    --deploy deploy.yaml -l rust --output-dir src/generated
```

Each reached document is a member of the set as a named one is: every flag of the run (`--deploy`, `--target-machine`, `--emit-ast-dir`, `--go-module-prefix`, `--strict-unresolved`, `--profile`, ...) applies to it, its files are written into `--output-dir` beside the others, as every member's are, and `--write-deps` names it. A document named and reached, or named twice, is one member (without the flag, a document named twice is two members declaring one name, `manifest/duplicate-document-name`). A refusal raised in a reached document carries the references that brought it in as `reached-from` sites, as in `generate --with-imports`. A child a statechart of the set starts by its file, or declares in `sce:candidates`, is refused as `cli/usage`: a set generates each member as a machine of its own and no child into its parent's package, which `generate --with-imports` does. `check --with-imports` over a document set (`--scxml`, `--forge`, `--document` or `--deploy`) grows the set by the same walk and reaches the verdict this run would; on a lone document the flag is refused, since a lone document is checked against `generate --with-imports` whatever the flags: `check <document>` walks the closure of its imports as that run walks it and judges every document it reaches as that run generates it, each with the run's flags, a child as a child and an instance as its generic given its arguments, so a refusal of a reached document's own generation (an algorithm body the build refuses, say) is the check's, with the same record and the same `reached-from` route, and a check that passes is a generation that nothing in the closure refuses.

`--features` on any of these runs (`generate --with-imports`, `orchestrate`, `check` over a set) is the set's selection (ADR 0057 §6): each statechart that imports a feature model is generated as the variant it denotes, the selection held to its own model, and every other document, the feature model itself among them, as written. A selection no statechart of the set reads is refused as `validation/feature-selection-without-model`. Without `--features`, `generate --with-imports` generates a statechart that carries conditions as `generate` does (for every build on a backend that keeps the variability), while `orchestrate` and `check` over a set refuse it as `codegen/feature-selection-required` on every backend, since a set writes one variant of it.

### 5.5 Generated Code (Composition)

The codegen produces inline helpers from inline kinds and references standalone kinds. The statechart orchestrates both.

```cpp
namespace SCE::Generated::DiagSession {

// From inline lookup kind
enum class EngineStatus { STOP, RUNNING, FAULT };
inline EngineStatus lookupEngineStatus(uint8_t engSta) { /* ... */ }

// From inline codec kind
struct SecurityResponse {
    uint8_t result;
    uint32_t seed;
    static SecurityResponse decode(const uint8_t* raw) { /* ... */ }
};

// From inline condition kind
inline bool canEnterProgramming(EngineStatus es, bool ign) {
    return es == EngineStatus::STOP && ign;
}

// Standalone procedure is in its own header:
// #include "securityAccess_sm.h" (generated from securityAccess.scxml)

// From statechart kind — orchestrates all above
class DiagSession : public SCE::StateMachine {
    EngineStatus engineStatus_ = EngineStatus::STOP;
    bool ignition_ = false;

    void onEvent(const Event& e) override {
        switch (state_) {
        case State::DefaultSession:
            if (e.id == SID_0x10_0x02 &&
                canEnterProgramming(engineStatus_, ignition_))
                transition(State::ProgrammingSession);
            break;
        case State::Unlocking:
            // W3C <invoke> — procedure runs as child state machine
            // done.invoke event arrives when procedure reaches <final>
            if (e.name == "done.invoke.securityProc") {
                auto result = e.data<std::string>("result");
                transition(result == "success"
                    ? State::SecurityUnlocked : State::SecurityLocked);
            }
            break;
        case State::Writing: {
            auto resp = SecurityResponse::decode(e.data());
            transition(resp.result == 0x00
                ? State::WriteSuccess : State::WriteFailed);
            break;
        }
        }
    }

    void updateInputs(uint8_t engSta, bool ign) {
        engineStatus_ = lookupEngineStatus(engSta);
        ignition_ = ign;
    }
};

}
```

### 5.6 Policy as data

A limit, a window or a mode that a product changes without a release is data, and the logic that reads it is a document compiled once. The composition below carries such a *policy* from where it is decided to the machine that reads it. It is a pattern and not a library: SCE has no reflection over a record's fields, so a policy's schema, its rules and its layering are written for each policy, and what this section fixes is the shape and what each step is held to.

| Step | Kind | What it does | What holds it |
|------|------|--------------|---------------|
| Shape | `event-schema` with `enum:` fields | Names the policy: fixed-width integers, `bool` and `enum:` values (§4.12). | A `sce-static` machine takes the record as the whole payload of one event. A payload that does not fit — an enum name the document does not declare, an integer past its width — is refused as a whole and writes nothing, not even the fields that did fit: the scenarios `static_whole_payload` and `static_payload_enum`, replayed by every backend. |
| Rules between fields | `validator` | One document per rule. The inputs are the record's fields spread out as scalars and `enum:` values, and the rule is the document's one `sce:plausibility` (§4.7). | `forge_{rust,cpp,c11,go,python,kotlin}_enum_validator_runtime` hold all six backends to one table, including that a field's range is checked before the rule between fields. The same rule over a flag in place of the enum runs in the numerical conformance harness (§6.6) on all six backends. |
| Layers | `algorithm` over `record:` | `(base, over, mask) → record`: field *i* comes from `over` when bit *i* of `mask` is set and from `base` otherwise. A field may follow a rule of its own instead; the held example lets the stricter of two modes win whatever the mask says. | `forge_{rust,cpp,c11,go,python,kotlin}_enum_record_layer_runtime`, again one table for six backends. The same layering over a flag in place of the enum runs in the harness, with cases from an independent model. |
| Reception | `statechart` (`sce-static`) | Holds the finished record in a record variable and reads its fields in guards. | The same scenarios. |

The pattern asks the host for three steps, in this order:

1. Collect the layers and fold them with the layering algorithm, from the weakest to the strongest.
2. Spread the result of each fold into each rule's validator, and not only the layers: two layers that each pass a rule can fold into one that does not, as a strict base with a limit does under a layer that sets the limit to zero. When one fails, the previous record stays and nothing is sent.
3. Send the finished record as the payload of one event.

The host takes steps 1 and 2 and not the machine. A validator is a document a host calls, and a statechart hands an algorithm a record only when every field of its schema is a number, a `bool` or bounded text (SCE Accepted Subset §2.15, "State an algorithm takes and gives back"), which a policy with an `enum:` field is not. That is also why the machine promises only what its schema gives it, a record that fits: the rules between fields are held before the event, by the validators.

#### Reference example

One policy is written out in `tests/forge/resources/`, in two forms. `policy_settings` is the policy as an owner writes it, with an `enum:` field; the numerical conformance harness (§6.6) has no canonical type for an enum field, so what it holds is the same shape with the mode as a `bool`, `policy_scalar_settings`. Each form is a schema, one rule between fields and a layering algorithm, written over the schema as the table above says.

| Document | Kind | What it is | Where it runs |
|----------|------|------------|---------------|
| `policy_mode`, `policy_settings` | `enum`, `event-schema` | A mode (`relaxed`, `strict`), and the record of that mode, a `uint16` limit in days, a `uint32` burst and a `bool` lock. | The scenarios of the Shape row, and the two groups of per-language tests below. |
| `policy_strict_needs_limit` | `validator` | A strict policy has a limit of at least one day; the limit is also held to 0 to 365. | `forge_{rust,cpp,c11,go,python,kotlin}_enum_validator_runtime`. |
| `policy_layer` | `algorithm` | `(base, over, mask) → record`; the stricter mode wins, the limit, burst and lock follow bits 0, 1 and 2. | `forge_{rust,cpp,c11,go,python,kotlin}_enum_record_layer_runtime`. |
| `policy_scalar_settings` | `event-schema` | The record with `strict` as a `bool`. | The numerical conformance harness, as the record of the two fixtures below. |
| `policy_scalar_rule` | `validator` | The rule of `policy_strict_needs_limit` over the flag. | The harness, on all six backends: nine cases by hand and generated cases from the model. |
| `policy_scalar_layer` | `algorithm` | The layering of `policy_layer` over the flag: `strict` is set when either layer sets it. | The harness, on all six backends: nine cases by hand and generated cases from the model, with masks that set bits no field has and the widest `uint64`. |

The harness cases come from an independent model in `tests/forge/conformance/gen_cases.py`, which also checks, before any case is written, what the two documents claim about themselves: a policy layered over itself is itself, a field whose bit is clear stays the base's and one whose bit is set is the over's, a layer never loosens `strict`, folding under one mask does not depend on how it is grouped, a bit that names no field changes nothing, and the rule accepts exactly a limit in range that is not zero for a strict policy.

A policy of an owner's own is these documents rewritten over its fields: the schema, a validator for each rule between fields, and a layering algorithm whose head names the field each mask bit stands for. Nothing of the reference example is imported.

What this does not do. It is not an expression language: a policy is values, and the behaviour that reads them is compiled, so a rule the documents cannot say is a change to a document. It is not a library either, and there is no layering that takes any record: an algorithm names each field it layers, SCE has no way to read a record's fields without naming them, and a generic version would need a reflection that the six backends do not share (C11 and Rust have none at run time), so one document would no longer mean one thing on all six. A `mask` carries 64 fields, so a larger policy is split into groups. A validator document holds one `sce:plausibility`, so n rules between fields are n documents. And an `enum:` value reaches a payload only by its declared name.

---

## 6. Code Generation Architecture

### 6.1 Runtime Dependency Matrix

This matrix records, for each kind, which of the two runtime libraries (defined in §2.1) the generated code links against. All kinds remain header-only at the generated-file level — i.e. no `.cpp` is emitted — but most include `sce_forge_runtime` headers for shared algorithms or HAL interfaces.

| Kind | Needs `sce_forge_runtime` | Needs `sce_runtime` | Notes |
|------|---------------------------|---------------------|-------|
| transform | No | No | Pure inline expression — transpiled ECMAScript body |
| lookup (enum dispatch) | No | No | Inline `switch`/`when`/`match` for string-valued outputs |
| lookup (parallel arrays) | Yes (`sce/forge/lookup.h`) | No | `lookup<K,V,N>` helper for numeric-valued outputs |
| condition | No | No | Pure inline boolean expression |
| codec | No | No | Pure inline byte packing/unpacking — no shared helper |
| validator | No | No | Range / ROC / plausibility logic emitted inline per fixture; no shared helper |
| filter | Yes (`sce/forge/filter.h`) | No | `MovingAverage<T,N>`, `LowPass<T>`, `Debounce<T,N>` templates |
| interpolation | Yes (`sce/forge/interpolation.h`) | No | `linear<N>`, `bilinear<R,C>` function templates |
| timer | Yes (`sce/forge/timer.h`) | No | `ITimer` interface (HAL pattern, see §4.10) |
| observer | Yes (`sce/forge/observer.h`) | No | `ThresholdState`, `EventQueue<D>`, `Event<D>` |
| algorithm (scalar return) | No | No | Pure inline function body — locals and bounded loops only |
| algorithm (`bytes` return) | Kotlin only (`SceByteBuf`) | No | Byte-buffer-build (§4.12). C++/Go/Python/C11 use a stdlib or emitted container; Rust takes `SceBytes` from the separate leaf crate `sce-portable-bytes`, not from `sce_forge_runtime` |
| procedure (L1) | No | No | Linear/diamond flow — pure function, no runtime types |
| procedure (L2) | Yes (`sce/forge/ProcedureStateMachine.h`, `ProcedureServiceTypes.h`) | No | Event-driven procedure extends `ProcedureStateMachine` / implements `ProcedurePolicy` trait |
| statechart | No | Yes (existing: `EventQueue`, `ActionHandler`, ...) | Existing W3C statechart runtime |

The two runtime libraries are independent: `sce_forge_runtime` has no dependency on `sce_runtime`, and a deployment that only generates `transform` / `condition` / `codec` / `validator` / enum-dispatch `lookup` / L1 `procedure` kinds links neither. Both libraries satisfy the static-linking and no-stateful-globals constraints from §2.1; `sce_forge_runtime` ships as header-only / inline-function packages across all five target languages (CMake `INTERFACE`, cargo crate, Gradle `commonMain`, Go module, pip package).

**Important**: `codec` and `validator` deliberately stay outside `sce_forge_runtime`. Each codec struct has a unique byte layout and each validator has a unique combination of range/ROC/plausibility rules; factoring them into shared templates would require type erasure or heavy metaprogramming that would violate the "no stateful globals" and "no heap allocation" constraints. The per-file inline approach keeps both kinds zero-cost on embedded targets.

### 6.2 Expression Transpiler

The expression transpiler (`sce-build/src/forge/expr.rs`) is an AST-based pipeline shared by all kind generators. It is the single point responsible for converting ECMAScript expressions to target-language code.

```
sce-build/src/forge/
  expr.rs          — tokenizer, parser, AST, per-language emitters
  model.rs         — ForgeKind data structures (Transform, Lookup, Condition, Codec)
  parser.rs        — SCXML parsing, sce:kind attribute extraction
sce-build/crates/emit/src/forge/
  generator.rs     — language-specific code generation, calls expr::transpile()
```

**Public API** (used by `generator.rs`):

```rust
// Transpile an ECMAScript expression to the target language.
pub fn transpile(expr: &str, target: ExprTarget) -> Result<String, String>;
```

The generator calls `expr::transpile()` for every `expr` and `cond` attribute in the SCXML source. The transpiler handles all language-specific differences (operator syntax, precedence, string quoting) so generators only deal with structural code emission.

### 6.3 Template Structure

New kind templates are added to `sce-build` (Rust + minijinja), which is the single source of truth for code generation. Templates in `tools/codegen/templates/` are shared with the `sce-build` binary.

```
tools/codegen/templates/forge/
  cpp/
    transform.h.jinja2
    lookup.h.jinja2
    condition.h.jinja2
    procedure.h.jinja2        (L1: guard-only)
    procedure_l2.h.jinja2     (L2: event-driven, StaticExecutionEngine)
    codec.h.jinja2
    validator.h.jinja2
    filter.h.jinja2
    interpolation.h.jinja2
    timer.h.jinja2
    observer.h.jinja2
    conformance/              (cross-language conformance harness — see §6.6)
      harness.cpp.jinja2      (scaffold, kind-agnostic)
      kinds/
        codec.cpp.jinja2
        condition.cpp.jinja2
        filter.cpp.jinja2
        interpolation.cpp.jinja2
        lookup.cpp.jinja2
        observer.cpp.jinja2
        procedure.cpp.jinja2
        transform.cpp.jinja2
        validator.cpp.jinja2
  kotlin/
    ...                       (same kinds as cpp, .kt.jinja2, plus conformance/)
  rust/
    ...                       (same kinds as cpp, .rs.jinja2, plus conformance/)
  go/
    ...                       (same kinds as cpp, .go.jinja2, plus conformance/)
  python/
    ...                       (same kinds as cpp, .py.jinja2, plus conformance/)
```

Product templates render generated library code (one file per SCXML input). Conformance templates render the single cross-language numerical conformance harness for that language (one scaffold + one fragment per kind), documented in §6.6.

### 6.4 Codegen Dispatch

```
SCXML input
  │
  ├─ Parse XML (existing parser)
  ├─ Read sce:kind attribute (absent → default "statechart")
  │
  ├─ kind == "statechart"    → existing codegen pipeline (unchanged)
  │   └─ Scan <data sce:kind="..."> → generate inline helpers
  │
  ├─ kind == "transform"     → transform template
  ├─ kind == "lookup"        → lookup template
  ├─ kind == "condition"     → condition template (standalone bool function)
  ├─ kind == "procedure"     → procedure template (SM class + convenience wrapper)
  ├─ kind == "codec"         → codec template
  ├─ kind == "validator"     → validator template
  ├─ kind == "filter"        → filter template
  ├─ kind == "interpolation" → interpolation template
  ├─ kind == "timer"         → timer template
  └─ kind == "observer"      → observer template

```

### 6.5 Error Model

Error handling varies by kind — this is intentional, as each kind has a different failure domain:

| Kind | Error Model | Rationale |
|------|-------------|-----------|
| transform | No error — pure computation | Division by zero etc. is caller's input validation responsibility |
| lookup | Default value on miss | `sce:default` attribute; no key match is expected, not exceptional |
| condition | No error — pure boolean | Always returns true or false |
| codec | `std::optional` / nullable return | Truncated frames are common in automotive; caller must check |
| validator | Result struct with reason | Validation is expected to fail; reason is part of the value |
| filter | No error — always produces output | Partial window returns partial average |
| interpolation | Depends on `sce:out-of-bounds` | `clamp`: no error, `error`: optional return |
| procedure | Result enum (success/failure) | Communicated via `<donedata>` on `<final>` |
| timer | No error — timer management | Invalid timing is a codegen-time error, not runtime |
| observer | No error — threshold evaluation | Always produces (possibly empty) event list |

### 6.6 Cross-Language Numerical Conformance Harness

The "Cross-language equivalence verification" requirement from §9 (Overall Success Definition) is enforced at build/test time by an automated harness that takes a single fixture catalog and runs byte-identical numerical assertions across every target language. This subsection documents the harness architecture — product code generators do not participate in it, only the shared test infrastructure.

**Single source of truth — two files:**

| File | Purpose | Schema owner |
|------|---------|--------------|
| `tests/forge/conformance/fixtures.json` | Fixture catalog: name, kind, ref-section, argument types, output shape | `sce-build/crates/emit/src/conformance.rs::Manifest` |
| `tests/forge/conformance/numerical_reference.json` | Oracle: per-fixture expected values (pure-function cases, filter/observer/validator sequences, codec round-trip pairs) | Hand-computed, validated against Rust goldens |

Both files are consumed by all five per-language harnesses. When any language drifts, the mismatch surfaces as a test failure in the wrong language's generated harness — there is no golden file per language to go stale. The editor-only JSON schema at `tests/forge/conformance/fixtures.schema.json` mirrors the manifest types for IDE integration; runtime validation is performed by `Manifest::validate` only.

**Schema drift guard (automated).** `fixtures.schema.json` is no longer hand-maintained. `sce-build/crates/emit/src/conformance.rs` derives `schemars::JsonSchema` on every manifest type under `#[cfg_attr(test, derive(...))]`, and a dedicated test (`conformance::tests::schema_drift_guard`) re-derives the schema on every run and fails with a diff if the checked-in file has drifted from the Rust types. To refresh after a type change:

```sh
UPDATE_EXPECT=1 cargo test -p sce-gen-emit schema_drift_guard
```

The reviewer inspects the regenerated schema and commits alongside the type change that triggered it. This replaces a prior pattern where schema updates could be silently forgotten for an entire session — a failure mode that actually happened once during the validator kind rollout.

**Tagged `FixtureSpec` enum.** Every manifest entry is deserialized into a Rust tagged enum keyed on the `kind` discriminator:

```rust
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum FixtureSpec {
    Interpolation  { args: Vec<CanonicalType>, output: ScalarOutput },
    Transform      { args: Vec<CanonicalType>, output: Option<ScalarOutput>,
                     compound_outputs: Vec<CompoundOutput> },
    Condition      { function: String, args: Vec<CanonicalType>, output: ScalarOutput },
    Filter         { input: CanonicalType, output: ScalarOutput },
    Observer       { input: CanonicalType, event_tags: Vec<String> },
    Procedure      { args: Vec<CanonicalType> },
    Lookup         { args: Vec<CanonicalType>, output: ScalarOutput,
                     on_miss: LookupMissPolicy, function: Option<String> },
    Validator      { args: Vec<CanonicalType>, output: Vec<StructField> },
    Codec          { fields: Vec<StructField> },
}
```

The tag + `#[serde(flatten)]` pairing means fixtures.json keeps its flat on-disk layout (`{name, kind, ref_section, args, output, ...}`) while the Rust type system enforces which fields each kind requires — adding a new kind is a single variant + a single `Manifest::validate` arm + a per-language fragment, never a change to the JSON parser.

**`StructField` compound output.** `validator` and `codec` both return multi-field aggregates. Both kinds declare the aggregate shape as an ordered list of `StructField { name, type, compare }` entries, and every per-language fragment iterates the list to emit per-field literal extraction and per-field assertions. A new multi-field kind (future) can reuse the same schema without touching five fragment templates.

**`MissPolicy` — orthogonal policy enum.** `LookupMissPolicy` (`error` / `default`) is modelled as an independent enum rather than flag booleans. Future kinds with byte-order (`little`/`big`) or out-of-bounds (`clamp`/`error`/`extrapolate`) choices will follow the same pattern: one variant per policy, validate-time rejection of illegal combinations, per-language fragments branching on the enum.

**Reference oracle layout.**

```
numerical_reference.json
  ├── pure_functions   { fixture → { cases: [{args, expected, note}] } }
  ├── stateful_filters { fixture → { sequence: [{input, expected, note}] } }
  ├── observers        { fixture → { sequence: [{input, expected_events, note}] } }
  ├── validators       { fixture → { sequence: [{args, expected: {valid, reason}, note}] } }
  └── codecs           { fixture → { cases: [{decoded: {...}, encoded: [bytes], note}] } }
```

Each per-language fragment dispatches on `f.ref_section` to read the correct top-level key, so drift between fixtures.json and the reference is caught at test time rather than silently reading from the wrong map.

**`HarnessLayout` — single source for per-language filesystem layout.**

```rust
pub struct HarnessLayout {
    pub output_filename:   &'static str,  // e.g. "numerical_conformance.rs"
    pub template_subdir:   &'static str,  // e.g. "forge/rust/conformance"
    pub template_filename: &'static str,  // e.g. "harness.rs.jinja2"
}
```

Every consumer (the `sce-codegen generate-conformance` subcommand, each language's build system) goes through `harness_layout(Language)` so adding a language is one match arm in one function instead of three siblings drifting out of sync.

**Per-language harness rendering pipeline.**

```
fixtures.json ─┐
                ├─→ Manifest::load + validate
               ─┘         │
                          │  (per language)
                          ▼
              render_harness(manifest, lang, template_base, resource_dir)
                          │
                          │  1. load scaffold (harness.<lang>.jinja2)
                          │  2. load all kind fragments (kinds/<kind>.<lang>.jinja2)
                          │  3. derive lookup function names by parsing <data sce:direction="out">
                          │     id in each lookup fixture's SCXML (single source of truth)
                          │  4. {% include "kinds/{{ f.kind }}.<ext>.jinja2" %} inside the
                          │     per-fixture test body loop
                          ▼
              numerical_conformance.rs / conformance_generated.py /
              numerical_conformance_test.go / NumericalConformanceTest.kt /
              numerical_conformance_test.cpp
```

The scaffold is kind-agnostic — adding a new kind is one new fragment file per language, zero scaffold edits. The scaffold's only kind-specific concern is import generation for struct-returning kinds (interpolation / filter / observer / validator / codec → `use fixtures::<name>::<PascalName>`), which is a conditional `{% if %}` over the fixture list.

**Per-language literal formatters.** `sce-build/crates/emit/src/forge/generator.rs` exposes `rust_literal` / `cpp_literal` / `go_literal` / `kotlin_literal` / `python_literal` helpers that turn any `SceType` + value pair into native-syntax literal text. Fragments call these via Jinja2 filters so the same manifest entry generates `0.1_f64` in Rust, `0.1` in C++, `0.1` in Go, `0.1` in Kotlin, and `0.1` in Python without duplicating the formatting logic in every template.

**Go kind-specific `Step` types.** Go's `encoding/json` requires static types at unmarshal time, so the Go harness declares one `Step` struct per sequence-based kind (`filterStep`, `observerStep`, `validatorStep`, `codecCase`) and one accessor function per kind (`filterSteps`, `observerSteps`, `validatorSteps`, `codecCases`). Each accessor asserts the manifest's `ref_section` matches the hard-wired expectation for that kind, so a fixture tagged with the wrong section fails loudly at test time rather than silently reading the wrong map.

**Auto-rebuild `sce-codegen`.** Each language's harness generation step is preceded by a `cargo build --bin sce-codegen --features cli -p sce-build` invocation guarded by a `cargo-on-PATH` check:

- **Local development**: cargo is available → release binary is rebuilt from the current sce-build sources. `cargo` incremental makes this a near-instant no-op when nothing has changed.
- **CI**: cargo is absent (pre-built artifact downloaded from build-codegen job) → check fails, pre-built binary is used as-is.

The auto-rebuild eliminates the "stale binary foot-gun" where schema changes in `conformance.rs` would otherwise be silently ignored by per-language harnesses invoking an outdated binary. Applies to all four cross-language callers: Go `generate.sh`, Python `conftest.py`, C++ `tests/conformance/CMakeLists.txt`, Kotlin Gradle `build.gradle.kts`. The Rust harness is built by `sce-forge-runtime-rust`'s own `build.rs`, so its rebuild is implicit in the cargo dependency graph.

**How to add a fixture.**

1. Author `tests/forge/resources/<name>.scxml`.
2. Add an entry to `tests/forge/conformance/fixtures.json` declaring `kind`, `ref_section`, and kind-specific fields.
3. Add an oracle entry under the matching section of `tests/forge/conformance/numerical_reference.json`.
4. Run any language's conformance test — every language's harness regenerates and runs the new fixture.

No per-language test code is hand-written.

**How to add a kind.**

1. Extend `FixtureSpec` in `sce-build/crates/emit/src/conformance.rs` with a new variant + `kind_str()` arm.
2. Add a `Manifest::validate` arm if the variant has cross-field invariants.
3. Add a new `ref_section` entry in `numerical_reference.json` if the oracle shape differs from existing kinds.
4. Write five fragment templates (`kinds/<kind>.{rs,cpp,go,kt,py}.jinja2`).
5. If the kind returns a struct type (interpolation / filter / observer / validator / codec), add it to the import conditional in the Rust and Kotlin scaffolds.
6. If the kind is sequence-based (like filter / observer / validator / codec), add a Go `<kind>Spec` + `<kind>Step`/`<kind>Case` type and `<kind>Steps`/`<kind>Cases` accessor to the Go scaffold with the `ref_section` drift check.

**How to add a language.**

1. Add a `Language` variant in `sce-build/crates/emit/src/generator.rs`.
2. Add a `harness_layout(Language)` arm in `conformance.rs`.
3. Write the per-language conformance scaffold (`harness.<ext>.jinja2`) and per-kind fragment files.
4. Add per-language entries to `cpp_type` / `go_type` / `kt_type` / `rust_type` + `*_literal` formatters in `conformance.rs` and `generator.rs`.
5. Wire the language's build system to invoke `sce-codegen generate-conformance` and include the auto-rebuild hook (cargo-on-PATH guard).

---

## 7. Roadmap

### Phase 1: Foundation (Complete)

Core kind support and codegen templates for the most common patterns.

- ~~`sce:kind` attribute parsing in sce-build~~ **Done**
- ~~Document-level codegen templates for: `transform`, `lookup`, `condition`, `codec`~~ **Done** (all five languages)
- ~~Inline kind support in statechart template: `condition`, `lookup`, `codec`, `transform`~~ **Done**
- ~~Schema validation (XSD) for Extended SCXML~~ **Done**: `schemas/sce-forge.xsd` (W3C SCXML namespace wrapper) imports `schemas/sce-forge-ext.xsd` (the `sce:` extension declarations) and validates every forge document at the start of `parse_forge_with_imports`. Bad enum values, malformed `sce:bit-size`, missing required `<sce:field>`/`<sce:entry>`/`<sce:import>` attributes are rejected with line/column info before any kind-specific parsing runs. Validator implementation lives in `sce-build/src/forge/xsd_validator.rs` and uses the `libxml` crate (libxml2 FFI). The two-file split is mandated by XSD 1.0 (one targetNamespace per file) — the entry-point file lives in the W3C SCXML namespace so libxml2 has a root element to begin validation, while the extension file owns the `sce:` namespace declarations. Build dependency added: `libxml2-dev` (Debian/Ubuntu) / `libxml2` (Homebrew/vcpkg). The dependency is host-side only — generated code never links libxml2, so the embedded constraints in §2.1 are unaffected.
- ~~C++, Kotlin, Rust codegen output (header-only / single-file generation)~~ **Done** (plus Go and Python; see Phase 2)
- ~~Kind conformance test suite: reference SCXML + expected codegen output per kind~~ **Done** (161 product-golden tests across all kinds and all five languages, see §9)
- ~~Architecture decision for cross-file kind references~~ **Done**: `compile_forge_with_imports` in sce-build handles `<sce:import>`-driven composition; the product-golden suite exercises it end-to-end via `crossfile_procedure_codec` and `crossfile_validator_transform` fixtures (5 languages × 2 fixtures = 10 golden tests).

### Phase 2: Procedural + Multi-Language (Complete)

Sequential logic support and multi-language code generation.

- ~~Codegen templates for: `procedure`, `validator`~~ **Done**: procedure (L1 guard-only + L2 event-driven) and validator for all 5 languages.
- ~~`SCE::Forge::ProcedureStateMachine` base class in sce_runtime~~ **Done**: Per-language runtime packages (C++ header, Rust trait, Kotlin abstract class, Go interface, Python ABC) with shared event loop and service types (see §4.5 "Cross-language runtime packages").
- ~~Cross-file kind composition~~ **Done at the product level**: standalone kinds referencing other standalone kinds via `<sce:import>` generate correct code for all 5 languages; 10 crossfile goldens pass. **Pending**: exposing cross-file composition to the cross-language *numerical* conformance harness (§6.6) — the harness currently runs one SCXML per fixture, so `crossfile_procedure_codec` / `crossfile_validator_transform` are not yet part of the 25-fixture numerical catalog. Extending `render_harness` to accept multi-file fixture groups is tracked as a Phase 2 residual.
- ~~Go, Python codegen templates for all Phase 1+2 kinds~~ **Done**: All Phase 1+2 kinds generate for all 5 languages.

### Phase 3: Signal Processing + Advanced Kinds (Complete)

Embedded/automotive signal processing patterns.

- ~~Codegen templates for: `filter`, `interpolation`, `timer`, `observer`~~ **Done** (all five languages)
- ~~`sce_forge_runtime` library — shared algorithms and HAL interfaces~~ **Done**: shipped as one package per language (`sce/forge/*.h`, `sce-forge-runtime` crate, Kotlin `commonMain`, Go module, `sce_forge_runtime` pip package). Contents:
  - **Pure algorithms**: `linear<N>`, `bilinear<R,C>`, `MovingAverage<T,N>`, `LowPass<T>`, `Debounce<T,W>`, `ThresholdState`, parallel-array `lookup<K,V,N>`.
  - **Typed queues and events**: `EventQueue<D>`, `Event<D>` (domain-tagged — see §4.11).
  - **HAL interfaces**: `ITimer` (timer kind, §4.10); user supplies the platform implementation.
  - **Procedure base**: `ProcedureStateMachine` + `ProcedureServiceHandler`/`ProcedureServiceTypes` (§4.5).
- User-supplied platform implementations of HAL interfaces (POSIX, FreeRTOS, Zephyr, etc.) — out of scope for `sce_forge_runtime` itself.

**Phase 3 exit criteria — satisfied**: All 11 kinds generate compilable code for all 5 target languages (C++/Kotlin/Rust/Go/Python). Both test suites are green: 161 product-golden tests (one per language × kind × fixture, exact-text comparison of generated files) and 25 cross-language numerical conformance tests (byte-identical numerical assertions against a shared oracle, covering 22 of 28 planned fixtures — the remaining 6 are crossfile composition (2), codec sub-variants deferred to future sessions, and timer fixtures excluded from the cross-language harness because the timer kind depends on a platform-supplied `ITimer` mock that is out of scope for the numerical harness).

### Phase 4: SCE Mesh Integration + Ecosystem

Integration with SCE Mesh distributed runtime and tooling.

- **codec → ISerializer bridge**: Forge `codec` kinds generate encode/decode structs. SCE Mesh's `ISerializer` wraps these generated structs to provide event serialization for transport. When a `codec` kind exists for an event payload type, the build tool generates an `ISerializer` adapter instead of requiring a separate `events.yaml` declaration. This makes the codec SCXML the single source of truth for both local parsing and remote serialization.
- **procedure → remote invoke**: Forge `procedure` kinds generate `SCE::StateMachine`-compatible classes. SCE Mesh's remote `<invoke>` (Section 9) executes these across device boundaries unchanged. No additional codegen required — the procedure class is the same whether invoked locally or remotely.
- **observer → EventRouter**: Forge `observer` kinds generate threshold events. SCE Mesh's `EventRouter` routes these events to remote state machines via the configured `ITransport`. The observer kind remains transport-agnostic; routing is determined by `deploy.yaml`.
- VS Code extension for Extended SCXML editing with kind-aware autocomplete
- Unified XSD schema covering both Forge and Mesh `sce:` attributes

---

## 8. Kind Summary

For an author choosing a kind, the table below is not the place to look:
it covers the first eleven kinds, the view and the tensor graph, and describes their implementation. The
author-facing catalog of every kind — what each is for, the evidence a
specification offers for it, what separates it from its neighbours, and an
example document the product accepts — is `sce-codegen kinds`
(`schemas/sce-kind-catalog.v1.schema.json`), produced from one exhaustive
table in `sce-build/src/forge/kind_catalog.rs` and read by the authoring
MCP's `scxml_kinds`.

| Kind | State | Runtime Dep | Scope | Cross-lang conformance | Status |
|------|-------|-------------|-------|------------------------|--------|
| statechart | Persistent (N states) | `sce_runtime` (W3C engine) | Document | — (existing engine) | Existing |
| transform | None | None | Document or Inline | 3 fixtures | Done |
| lookup | None | None (enum dispatch) / `sce_forge_runtime::lookup` (numeric) | Document or Inline | 3 fixtures | Done |
| condition | None | None | Document or Inline | 3 fixtures | Done |
| codec | None | None — inline per-file | Document or Inline | 3 fixtures | Done |
| procedure (L1) | Transient (run-to-completion) | None | Document | 3 fixtures | Done |
| procedure (L2) | Transient (run-to-completion) | `sce_forge_runtime::procedure` | Document | (via L2 goldens) | Done |
| validator | Per-field prev-value memory; atomic update on success | None — inline per-file | Document | 4 fixtures | Done |
| filter | Internal (buffer / EMA state) | `sce_forge_runtime::filter` | Document | 3 fixtures | Done |
| interpolation | None | `sce_forge_runtime::interpolation` | Document | 2 fixtures | Done |
| timer | Internal (timers) | `sce_forge_runtime::ITimer` HAL | Document | — (platform mock out of scope for numerical harness) | Done (product golden only) |
| observer | Internal (hysteresis flags) | `sce_forge_runtime::observer` | Document | 1 fixture | Done |
| view | Derived (each operator's integrated state, rebuilt on restore, never saved) | `sce_forge_runtime::view_maintenance` | Document | `backends/rust/generator-judged/tests/judged/forge_view.rs`, held to the reference evaluator | Rust: a view maintained by its circuit, one with a viewer lifted over the viewers a host holds, at most `max_viewers`; refused by name on every other backend and the Interpreter (ADR 0151 D11) |
| tensor-graph | None (one function of its inputs) | None, or the forge runtime's algorithm failure (`precondition`) where an input's domain is narrower than the type that holds it and the function checks it at its entry | Document | 10 fixtures (every backend; the oracle is the reference evaluator's, `sce-tensor-graph-reference`) | In development toward TOSA's whole integer profile (ADR 0177 D4): every backend lowers every operator of PRO-INT but CUSTOM, each printing the one lowering (ADR 0177 D9); the kind claims conformance only once it passes TOSA's conformance tests |
| message-catalog | None (the texts of a message set) | `sce_forge_runtime::message_text` | Document | — (Rust alone generates it; its checks are held by `sce-build/tests/a_catalog_that_misses_a_case_or_mistypes_an_argument_fails_generation.rs` and `sce-build/tests/a_language_a_deployment_supports_reaches_a_catalog_of_every_message_set.rs`) | In development (ADR 0158): read and checked on every backend, generated by Rust as the units of a deployment's message sets, refused by name by every other backend |

Cross-language numerical conformance counts refer to the `tests/forge/conformance/fixtures.json` catalog; each fixture runs against every language harness via the shared oracle in `numerical_reference.json` (§6.6). Product-golden counts (§9) are larger because they include per-language exact-text comparisons and the cross-file composition fixtures not yet exposed to the numerical harness.

---

## 9. Success Criteria

### Phase 1 Exit Criteria

- [x] `sce:kind` attribute parsed and dispatched by sce-build
- [x] Codegen templates for `transform`, `lookup`, `condition`, `codec` produce compilable C++/Kotlin/Rust/Go/Python output
- [x] Inline kind support generates helper functions/types within statechart
- [x] XSD schema validates Extended SCXML documents — `schemas/sce-forge.xsd` (W3C SCXML wrapper) + `schemas/sce-forge-ext.xsd` (extension declarations) wired into `parse_forge_with_imports` via `forge::xsd_validator`. Validates 33 fixture files at parse time; rejects bad enum/union/required-attribute violations with line/column info. End-to-end coverage: 5 unit tests in `xsd_validator::tests` + the existing 161 product goldens running through the validated parse path.
- [x] Kind conformance test suite — **two complementary suites, both green**:
  - **Product-golden suite**: one test per golden of `tests/forge/expected/`, comparing generated output text against it (all 11 kinds × 5 languages + C11 + crossfile composition + timer/observer scaffolds). One test failure pinpoints the exact `.rs`/`.h`/`.go`/`.kt`/`.py` file and byte offset that drifted. Run via `cargo test -p sce-forge-goldens --test forge_goldens`; that what is generated compiles is held by `cargo test -p sce-build --features cli --test forge_conformance`.
  - **Cross-language numerical conformance suite**: 25 tests per language (5 × 25 = 125 total test executions) comparing runtime-computed values against a shared numerical oracle. Exercises 22 of 28 planned fixtures across 9 kinds (see §6.6). Run via `cargo test --test numerical_conformance` (Rust), `go test ./conformance/...` (Go), `python3 -m unittest test_numerical_conformance` (Python), `ctest` in the conformance CMake project (C++), and `./gradlew :sce-forge-runtime-kotlin:jvmTest` (Kotlin).

### Overall Success Definition

**An engineer writes an Extended SCXML file with `sce:kind`. sce-build generates working C++/Kotlin/Rust/Go/Python code (all 11 kinds complete for all 5 languages). All languages produce identical behavior from the same SCXML source.**

The measure is: **one SCXML source generates correct, compilable code for all target languages**, with behavior equivalence verified at two levels of granularity:

1. **Textual equivalence** (product-golden suite): the generator is deterministic and its output is byte-stable under `cargo test` on every supported language — a change to any template immediately surfaces as a failing golden.
2. **Behavioural equivalence** (cross-language numerical conformance, §6.6): the same set of input values, fed through each language's compiled output, produces byte-identical numerical results. The oracle is hand-computed from the Rust reference implementation and checked in once; drift in any language surfaces as a harness-test failure in that language alone.

**Known residuals** (tracked for future sessions, not blockers for overall success):

- Cross-file composition exposed to the numerical conformance harness (§7.2 pending item, 2 fixtures).
- 3 `forge::expr::tests` failures in `sce-build` (`cpp_float_context_leaves_literal_alone`, `go_untyped_literal_not_promoted_in_float_context`, `python_float_context_leaves_literal_alone`) — known gap in float-literal non-promotion for three of the five languages; the generated code for every currently-supported fixture is unaffected, but the test failures remain as a reminder that the typed expression pipeline is not 100% complete (see `sce-build/src/forge/expr.rs`).
- Timer fixtures excluded from the numerical harness because they require a platform `ITimer` mock that is outside the harness's scope.

---

## 10. Kind Catalog Admission Test

As external consumers request new ForgeKind variants, the catalog's coherence depends on disciplined admission. This section formalizes the three-axis test that a candidate ForgeKind must pass before lifting into the catalog. The test was extracted from the 2026-05-15 GPU pipeline codegen request from a downstream GUI consumer, which failed all three axes.

A candidate kind is admitted **only when all three axes hold**. Failure on any single axis is rejection — the rule is 3-of-3, not 2-of-3.

### Axis 1: Domain alignment

The kind must operate within SCE's primary domain: **deterministic data layout + concurrency primitives + executable state, emitted at build time, behaviorally identical across all language backends**.

This domain excludes:
- Graphics resource lifecycle (GPU API state machines, driver-bound resource transitions).
- Approximate computation (anything that admits "within tolerance" rather than byte-exact equality).
- Anything where the abstraction unit is vendor-dependent (per-driver behavior differences are part of the contract).

| Example | Domain-aligned? | Reasoning |
|---|---|---|
| `link` (byte-stream I/O endpoint) | YES | Deterministic framer + driver-agnostic stream abstraction |
| `buffer-pool` (SRAM-placed DMA slot table) | YES | Deterministic memory layout; lifecycle FSM is closed-form |
| `worker` (inbox-based SPSC task) | YES | Deterministic concurrency primitive; semantics identical across backends |
| GPU pipeline (Vulkan/Metal/DX12 render pass) | NO | Graphics resource lifecycle; driver-bound semantics; pixel parity is "within tolerance" not byte-exact |
| ML inference operator graph, as `tensor-graph` | YES (since 2026-12-02) | Borderline until a closed set was named: the operator catalogs of cuDNN or Metal Performance Shaders are vendor-dependent. TOSA 1.1.0's integer profile is a closed, vendor-neutral operator set whose compliance is bit-exact, and is the meaning of the kind; its floating-point profile, a tolerance, stays excluded (ADR 0177 D1, D2) |

### Axis 2: Futamura projection compatibility

The kind's behavior must be expressible as **build-time code generation given build-time-known inputs**. Per-frame / per-request dynamic dispatch that depends on runtime-only data is not Futamura-projectable in any useful sense — generating code that handles all possible runtime states is equivalent to writing an interpreter, which defeats the purpose.

Practical test: write a sample SCXML for the candidate kind and identify what is known at sce-build time vs at downstream-runtime. If the runtime-only portion dominates (>50% of the actual behavior is dynamic dispatch on runtime data), the kind fails this axis.

| Example | Futamura-compatible? | Reasoning |
|---|---|---|
| `codec` (wire encode/decode) | YES | Field offsets + types known at build time; runtime input is just the byte stream |
| `transform` (pure computation) | YES | All operations expressible from build-time-known formula |
| `procedure` (sequential steps) | YES | Step sequence known at build; runtime branches on declared conditions |
| GPU per-frame render loop | NO | Scene composition (mesh list, material assignment, transforms) is runtime-only; codegen cannot specialize without knowing the scene |
| Network request routing with regex | borderline | Static routes Futamura-compatible; dynamic regex matching is not — split atomic |

### Axis 3: Cross-domain reuse

The kind must serve **at least three independent application domains** drawn from SCE's plausible consumer set. Single-domain kinds expand the catalog without expanding its utility — they belong in a consumer-side library, not in Forge.

The count is of **domains the kind's contract serves**, not of consumers that have asked. A kind that one consumer has requested is admitted when its contract is domain-neutral (it names nothing of that consumer) and serves three or more of the domains below; a kind whose contract is shaped by its one consumer is a single-domain kind and fails (owner decision, 2026-10-28).

Reference domains (non-exhaustive): embedded telemetry, network protocols, game networking, GUI / scene state, MMORPG data plane, sensor pipelines, build / CI systems, ML inference, robotics control.

| Example | Cross-domain reuse | Reasoning |
|---|---|---|
| `buffer-pool` | 4+ domains | zenoh wire buffer + GPU asset pool + game packet pool + sensor ring buffer |
| `worker` | 5+ domains | zenoh receiver + GUI render thread + game tick scheduler + DMA task + ML inference worker |
| `link` | 3+ domains | network endpoint + sensor stream + zenoh transport |
| GPU pipeline | 1.5 domains | graphics + (some) GPGPU compute — vertical, not cross-domain |
| Vulkan-specific descriptor heap | 1 domain | graphics-only; not generalizable |

### Application: 2026-05-15 GPU pipeline request from a downstream GUI consumer

The request was: "add a ForgeKind variant for GPU pipeline (Vulkan/Metal/DX12/WebGPU 4-backend native emit)".

Result:

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | FAIL | Graphics resource lifecycle is outside SCE's deterministic data/concurrency domain; pixel parity is approximate |
| Futamura projection compatibility | FAIL | Per-frame draw call sequence is runtime-data-bound (scene composition, frustum culling, LOD, batching, resource state) — not codegen-able |
| Cross-domain reuse | FAIL | ~1.5 domains (graphics + partial GPGPU); does not reach the 3-domain threshold |

Failed 3-of-3 axes; rejected. Counter-proposal: that consumer uses existing kinds (`codec` for UBO/vertex/PSO layout, `buffer-pool` for GPU resource pools, `worker` for render thread) and that consumer's own thin RHI layer handles the per-frame dispatch and driver call sequence. Approved on the consumer's side, in a record held outside this repository.

### Application: 2026-09-30 `queue` (bounded, unbounded and no-alloc)

The request, from the owner, was a kind for queues that hand elements between execution contexts: bounded and unbounded, both usable on the no-alloc profile. The full design is SCE Protocol-Synthesis RFC §synth-5-P.

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | PASS | A concurrency primitive, named in the domain definition above; its observable contract (FIFO order, capacity, failure reasons) is byte-identical across backends, and its progress guarantee is declared per backend and checked rather than assumed |
| Futamura projection compatibility | PASS | Element type, producer and consumer cardinality, storage mode, capacity and required progress are all build-time; only occupancy is runtime, as with `bounded-collection` |
| Cross-domain reuse | PASS | ISR-to-task hand-off, network receive, logging, audio, game tick, and SCE Mesh's own inter-machine transport |

Passed 3-of-3 axes; admitted. Two alternatives were ruled out before admission. Extending `bounded-collection` was rejected because its invariants (a slot table addressed by handles, with insert/remove/get) are not a FIFO's, and serving both would need the bolt-on validator that marks a category error. Keeping the queue inside `worker` was rejected because the tree already carried four queue implementations with four contracts (two worker templates, `EventQueueBridge`, `ShmChannel`), and none could be named by a document. Its first consumer is its own verification suite (owner decision, 2026-09-30); `worker` and SCE Mesh migrate onto it afterwards.

*Amended 2026-11-29 by ADR 0086 section 16, accepted under the owner's delegation of that day.* No collection is unbounded. The `unbounded` queue this admission names reads "grown to a declared bound": every queue states its `capacity`, `<sce:segmented>` is withdrawn, and whether its slots are fixed or grown as it fills is the deployment's (`machines.<m>.queues.<queue>.storage`). An intrusive queue states its capacity too. The admission's three axes are unchanged.

### Application: 2026-10-28 `broadcast-log` (a bounded log read by cursors its readers own)

The request, from a downstream consumer, was an overflow policy for the `queue` kind (`sce:on-full="overwrite-oldest"`) and a way to read how many entries were overwritten. The design is ADR 0062, and its place in the Protocol-Synthesis RFC is §synth-5-S.

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | PASS | A concurrency primitive of the same family as `queue`; its observable contract (sequence, window, `Lagged`) is byte-identical across backends and its progress guarantee is declared per backend and checked, not assumed |
| Futamura projection compatibility | PASS | Element type, producer cardinality, retention, stamp width and required progress are build-time; only `head` and the slot contents are runtime |
| Cross-domain reuse | PASS | Embedded telemetry and sensor pipelines (an interrupt handler publishes, several tasks each read every sample), network protocols and observability (several diagnostic readers follow a session's events), game networking (a late joiner or replay reader resumes from the oldest retained tick), robotics control (a sensor stream read by a controller, a logger and a safety monitor, none able to slow the sensor) |

Passed 3-of-3 axes; admitted. The flag on `queue` was ruled out before admission: a queue consumes (each element goes to one reader), and a full queue refuses the writer, so "overwrite the oldest of a consumed queue" would make the consumer's end a location the producer also writes, which destroys the property that makes the Lamport row wait-free on loads and stores alone. What the request describes, a ring every reader reads in full at its own pace, with loss reported to the reader that suffered it, is a different abstract data type: a bounded log. The kind's name fixes its sequential specification, and `ring`, `journal` and `stream` each name something else (storage, durability, an unbounded flow). Only `producers` `one` is offered: with several producers a claimed but unpublished sequence number is a hole readers can neither return nor skip (ADR 0062 §8). The Axis 3 count above is of domains the contract serves, as the owner decided on 2026-10-28, not of consumers that have asked.

### Application: 2026-11-06 the test profile (`test-template`, `test-port-type`, `test-component`, `test-configuration`, `test-case`, `test-suite`)

The request, from the owner, was a test profile whose documents have TTCN-3's semantics and whose TTCN-3 export is executed by a TTCN-3 tool SCE did not write. The design is ADR 0091; the semantics and the document forms are `docs/SCE_TEST_PROFILE.md`. The six kinds are judged together, because none of them is usable without the others: a test case needs a configuration, a configuration needs components and port types, and a component needs templates.

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | PASS | Executable state (a test component is a statechart) over deterministic data (templates match values of event-schema types). One input trace has one run (`docs/SCE_TEST_PROFILE.md` §3), so the verdicts are byte-identical across backends and against the TTCN-3 tool |
| Futamura projection compatibility | PASS | Port types, templates, the configuration, the components' statecharts and the suite's order are all build-time; only the messages received and the instants they arrive at are runtime |
| Cross-domain reuse | PASS | A message-based test system serves every domain whose behaviour is a protocol: network protocols, embedded telemetry, sensor pipelines, game networking, robotics control. TTCN-3 itself is used across telecommunications, automotive, IoT and transport conformance testing |

Passed 3-of-3 axes; admitted. Three alternatives were ruled out (ADR 0091, alternatives A to G): TTCN-3 as an eighth backend, which would make a test a program of one language rather than a document; tests written directly in TTCN-3 outside SCE, which would leave SCE's own runtimes untested by them; and the present conventions (native conditions, verdicts in `<donedata>`), which no tool other than SCE can execute. The kinds carry the prefix `test-` so that their names cannot collide with `timer`, `text-template` or `<sce:template>` (ADR 0091 answer 5).

### Application: 2026-11-28 `view` (a relational query over a machine's bounded tables, maintained by each change)

The request, from a downstream consumer, was read models: tables a server keeps, joined, grouped and ordered, published per person, with what each person is shown computed only from rows that person may read. The design is ADR 0151, accepted by the owner on 2026-11-28.

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | PASS | Deterministic data and executable state: a view is a function of bounded keyed tables, its result a typed value whose bytes are one deterministic CBOR form (ADR 0101), equal on every lane and equal whether maintained or recomputed |
| Futamura projection compatibility | PASS | The tables' types and bounds, the operators, the keys, the order, the relations and the result's type are build-time; only the rows are runtime. The plan is compiled to one maintenance circuit per view, and nothing is interpreted at run time |
| Cross-domain reuse | PASS | GUI and scene state (a list a screen shows, grouped and ordered, per person), game networking (a player's area of interest is a viewer's relations; a leaderboard is a group and an order), network protocols (a routing or interest table joined with its peers), embedded telemetry and sensor pipelines (aggregates over a table of readings, maintained per reading), build and CI systems (the status of each target joined with its dependencies) |

Passed 3-of-3 axes; admitted. Two alternatives were ruled out before admission: an `algorithm` per query, which has no plan the build can read, so neither incremental maintenance nor the viewer's noninterference can be had of it; and a flag on `bounded-collection`, whose slot table addressed by handles is not a relation. The viewer filter is part of the kind and not a second facility beside it (ADR 0151 D6), and a query written at run time is refused by the second axis.

### Application: 2026-11-29 `inductive` (recursive records and unions declared together, a value a tree of bounded nodes)

The request, from a downstream consumer, was recursive data: trees, nested expressions, a trie of key paths with wildcard chunks, a configuration document's value tree. The design is ADR 0164, accepted on 2026-11-29 by the main session the owner delegated the decision to, after an independent review.

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | PASS | Deterministic data layout: a value is a finite term of at most its bound of nodes, whose bytes are one deterministic CBOR form (ADR 0101), equal on every lane whatever slots hold it, and its storage is one arena of slots the build sizes from a named bound |
| Futamura projection compatibility | PASS | The members, their fields, the bounds, the slot layout, the size of the largest value and the recursion of every function over the type are build-time; only the shape and contents of a value are runtime. A function over a tree is compiled to one loop over an explicit stack, and nothing is interpreted at run time |
| Cross-domain reuse | PASS | Network protocols (a trie of key paths matched against patterns with wildcards, a schema language's syntax tree, a message's dissected fields), GUI and scene state (a widget tree, a scene graph without sharing), robotics control (a behaviour tree), embedded telemetry and configuration (a configuration document's value tree), build and CI systems (the expression tree of a build rule's condition), game networking (a quadtree of an area of interest) |

Passed 3-of-3 axes; admitted. Four alternatives were ruled out before admission: a self reference on a codec's field (SCE Protocol-Synthesis RFC §synth-5-H's sketch), which serves self-recursion only and inside a codec only; cycles of imports between event-schema and union documents, which would make the import graph's order partial and leave a group with no owning document and no lineage; a flag on `bounded-collection`, whose slots are addressed by handles where a member's nodes are reached only through their parent; and a kind per shape (a `tree` kind, a `trie` kind), each one shape of the one construct admitted. The kind declares types and keeps no state, but it is not inline-eligible: it is declared as a document and imported, one member at a time (ADR 0164 D1).

### Application: 2026-12-02 `seam` (the boundary below which code is written by hand, declared as its operations, abstract state, world and contracts)

The request, from a downstream consumer, was ten seams of its own, each a driver, a host function or an adapter that other code relies on without reading it, with a contract in one line each. The design is ADR 0170, accepted on 2026-11-29 by the main session under the owner's standing rule for that line of records, after an independent review; the decisions its order step 2 needed are its amendment of 2026-12-02.

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | PASS | Deterministic interfaces and executable state: a seam's operations are functions of its abstract state, their parameters and the world below it, every type bounded, so its contract module is a finite transition system and each body is proved against the contract by a bounded checker whose proof the seam's thinness makes complete |
| Futamura projection compatibility | PASS | The operations, their types, the abstract state, the world's calls and handles and every contract are build-time; the interface of each lane and the contract module are generated from them, and only the hand-written body and the values it is called with are runtime. No contract is executed |
| Cross-domain reuse | PASS | Network protocols (a link driver's transmit and receive), embedded telemetry and robotics control (a board's clock, counter or actuator driver), build and CI systems (a host function a build calls), GUI and scene state (an adapter to a platform's drawing library), game networking (a socket adapter a session sends through) |

Passed 3-of-3 axes; admitted. No existing declaration could carry the contract: a host operation's signature is inferred from its call sites and a link driver is a kind name and a hand-written trait (ADR 0170, Context). Three alternatives were ruled out before admission (ADR 0170, "Alternatives rejected"): stubbing the world's functions, which needs the path and signature of functions the document does not state; a contract written beside the body in the implementation's language, which gives one contract a text on each lane; and the completeness condition as a review checklist, which is read once where a program that refuses a body keeps it. The interface is generated for Rust and C11, the languages of the checkers that prove a body (Kani, CBMC); every other backend reads and checks a seam and refuses to generate it by name (ADR 0170 D2).

### Application: 2026-12-02 `tensor-graph` (one exact integer function, written as TOSA's operator graph)

The request, the owner's, was to represent a trained neural network exactly, to read what it decides and to compress it mathematically, starting with the admission of the kind. The row of Axis 1 above had left an operator graph borderline for want of a closed set; ADR 0177 names one, TOSA 1.1.0's integer profile (PRO-INT), and fixes its semantics as the meaning of the document.

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | PASS | The operator set is TOSA's, closed and vendor-neutral, and its semantics is PRO-INT's, whose compliance is bit-exact: nothing in the contract is "within tolerance" and nothing is per vendor. A vendor's accelerator is one more implementation held to the same function |
| Futamura projection compatibility | PASS | The graph, every shape, every weight and every quantization parameter are build-time; only the input tensors are runtime. The whole computation is specialisable |
| Cross-domain reuse | PASS | Sensor pipelines (anomaly and event detection), robotics control (a learned policy or controller), embedded telemetry (keyword spotting, classification at the sensor), game networking and simulation (the policy of a simulated player), and signal processing that is not learned at all (a fixed integer convolution is a filter bank) |

Passed 3-of-3 axes; admitted. Six alternatives were ruled out before admission (ADR 0177, "Alternatives rejected"): an operator set SCE writes itself, which would be a semantics with no external judge; ONNX and TensorFlow Lite as the semantics, neither of which states a bit-exact compliance condition for an integer graph; TOSA's floating-point profile, a tolerance by its own definition; `transform` extended with tensor types, one scalar expression per output where a graph needs shape rules and per-operator obligations; and a graph as a statechart of its activation patterns, which are exponential in its comparisons. A graph the build admits is total on its declared input domain (ADR 0177 D2, D7). The kind is in development: every backend lowers the first operator set and the elementwise operators of PRO-INT, and it claims conformance to TOSA only when every operator and data type of PRO-INT and its Complete extensions passes TOSA's conformance tests (ADR 0177 D4).

### Application: 2026-11-28 `message-catalog` (the texts of one message set in one language, each checked against the arguments its message carries)

The request, from a downstream consumer, was sentences for people in several languages that change their words with a count and write a number, a date and a time as each language does, without a language in the machine that raises them. The design is ADR 0158, accepted on 2026-11-28 by the main session the owner delegated the decision to, after an independent review; this table was written when the kind landed.

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | PASS | Deterministic data: a message is a text of MessageFormat 2, held to a message set whose cases and argument types are closed, and what it formats to is a function of its arguments, the language and the zone over Unicode and CLDR data pinned by version and digest, equal byte for byte wherever it is generated |
| Futamura projection compatibility | PASS | The messages, their variants, their functions and options and the language are build-time, and so is every check of them; only the arguments are runtime. A message is compiled to the code that writes it, and no message is parsed at run time |
| Cross-domain reuse | PASS | GUI and scene state (every sentence a screen shows), game networking and the data plane of an online world (notices of a server each player reads in their own language), embedded telemetry (the alarms of a device with a display), build and CI systems (the diagnostics and reports a person reads) |

Passed 3-of-3 axes; admitted. The alternatives ruled out are ADR 0158's ("Alternatives rejected"), `text-template` extended with plurals and number formats the first of them: its contract is that no locale enters. The kind is in development: a catalog is read and checked on every backend, Rust generates the catalogs of a deployment that states its languages, and every other backend refuses to generate one by name.

### When admission is borderline

If a candidate fails one axis but passes two, the candidate is rejected from the Forge catalog and reconsidered as either:
- A consumer-side library (lives in the requesting consumer's repository, not in SCE).
- A scoped extension to an existing kind (e.g., `codec` gaining a layout-mode attribute extends the kind's reach without admitting a new kind).
- A future RFC under a clearly named gating condition (e.g., "if N independent domains surface the same need, revisit").

The default is **reject and document the gating condition**, not "provisionally accept and revisit". Provisional acceptance creates carve-outs that are hard to revoke; documented gating creates re-entry on objective evidence.

### Related

- The 2026-05-15 audit trail of the first admission-test application is held outside this repository, with the consumer it concerns.
- `feedback_extend_forge_before_new_framework.md` (memory) — prior rule: exhaust existing kinds before proposing new kinds; complementary to this admission test.
- `feedback_no_carveouts.md` (memory) — discipline against provisional / consumer-specific carve-outs.
