# ADR 0177 — A tensor graph is a document whose meaning is one exact integer function, fixed by the TOSA integer profile, and every backend is held to that function bit for bit

- Status: Proposed (2026-12-02) under the owner's standing rule (the most long-term correct structure, textbook in its
  foundations, cost ignored; decided, not asked). Q1, a licence question, was the owner's and is answered in
  "Answers (2026-12-02)".
- Built 2026-12-09: step 3's reference evaluator for the first operator set, without its Verus specification and the
  run of the TOSA reference model ("Order of work", step 3).
- Built 2026-12-09: step 4, the grammar, the parser, the forge AST's document, the codes and the kind catalog's
  entry, amended as step 4 records ("Order of work", step 4).
- Built 2026-12-09: step 5 over the default domain of D7, every value of each input's data type, without
  `<sce:requires>` and without the obligations' rows in ADR 0169's manifest ("Order of work", step 5).
- Built 2026-12-09: D7's `<sce:requires>` as per-element intervals, without linear constraints, and the list of
  each operator's obligations that ADR 0169's manifest reads ("Order of work", step 5, "Built since").
- Built 2026-12-09: step 6, the Rust lowering with D7's check at the function's entry, its fixture in the numerical
  harness and the amendments of `SCE_FORGE.md` ("Order of work", step 6); since, the six other lanes and the rows of
  ADR 0169's manifest ("Order of work", step 6, "Built since").
- Built 2026-12-09: step 7's elementwise operators of PRO-INT, its reductions, CAST, TABLE, REVERSE, TRANSPOSE,
  SLICE, PAD, TILE and CONCAT, with CONST_SHAPE, GATHER, SCATTER, AVG_POOL2D, MAX_POOL2D, CONV2D, CONV3D,
  DEPTHWISE_CONV2D, TRANSPOSE_CONV2D and RESIZE: every operator of PRO-INT but CUSTOM ("Order of work", step 7).
- Date: 2026-12-02
- Written for: the owner's request of 2026-12-02 to represent a trained neural network exactly in SCE, to read what
  it decides, and to compress it mathematically, starting with the admission of the kind.
- Amends, each on the landing that moves it:
  - `SCE_FORGE.md` §10, Axis 1: the row "ML inference operator graph | borderline" becomes the record of this
    admission, and an "Application" entry is added beside the others (D1);
  - `SCE_FORGE.md` §3.2 (a document-level kind, inline-eligible when it keeps no state, D8) and §8 (a row of the kind
    summary);
  - `docs/SCE_ACCEPTED_SUBSET.md`: a section for the kind and the appendix rows of its codes (D10);
  - `apis/forge-ast.v1.schema.json`, `pre-release` in `SCE_WIRE_CONTRACTS.md`, changed additively (D5).
- Related: ADR 0091 (an external tool SCE did not write judges SCE's output), ADR 0115 (the levels of formal
  judgement; level 6 is a function's contract proved by Verus), ADR 0118 (a document's cost from its plan, proposed),
  ADR 0133 (a statement is total exactly where the build proves it), ADR 0162 (an exact number type admitted with a
  Verus-proved crate, Rust first), ADR 0166 (a document's parameters), ADR 0169 (every document carries the proof
  obligations its generator derives), ADR 0174 (an input referenced by its path and held to its digest, proposed).

## Context

Read from the tree at `bbbcdc205f6`.

- **The kind catalog already names the case and leaves it open.** `SCE_FORGE.md` §10, Axis 1 lists "ML inference
  operator graph" as **borderline**: "Computation is deterministic, but operator catalogs are vendor-dependent (cuDNN,
  Metal Performance Shaders) — would require closed-set guarantees". The same axis excludes "approximate computation
  (anything that admits 'within tolerance' rather than byte-exact equality)". §10 also fixes the procedure: a
  candidate is admitted only on 3 of 3 axes, and the default for a borderline case is "reject and document the gating
  condition". This record supplies the closed set and the exact semantics the row asks for.
- **The nearest kinds are scalar.** `transform` (§4.2) computes one expression per output field; `interpolation`
  (§4.9) holds a table of values and calls a runtime template that is piecewise linear over a grid; `filter` (§4.8)
  keeps a window. None has a tensor type or an operator graph, and the type grammar (§3.3) holds scalars, `list<T>`,
  records, maps, unions and, since ADR 0162, decimals.
- **The repository already holds every judge this kind needs, for other kinds.** The cross-language numerical harness
  (§6.6) holds every backend to one oracle; ADR 0091 holds SCE's output to a tool SCE did not write; ADR 0115 level 6
  proves a function's contract in Verus (twelve modules in `docs/formal/proofs.json`, the decimal arithmetic of ADR
  0162 among them); ADR 0133 makes a statement total only where the build proves it; ADR 0169 makes every proof
  obligation a document's own, discharged under a content-addressed cache.
- **A public specification of exactly this exists.** The Tensor Operator Set Architecture, TOSA 1.1.0 (Arm, published
  at <https://arm.github.io/tosa-specification/releases/v1.1.0/>), defines a closed set of tensor operators, their
  argument checks and their arithmetic in pseudocode, in two profiles:
  - **PRO-INT** ("Integer operations, primarily 8- and 32-bit values", status Complete). Its compliance (TOSA 1.1.0,
    1.11.2) requires that "individual integer operations within the graph must match exactly", and graph compliance
    (1.11.1) requires, for a graph whose result is `tosa_valid`, an `exact_tensor_match` of every output.
  - **PRO-FP** ("FP16 and FP32 operations", Complete). Its compliance (1.11.3) requires that "individual
    floating-point operations within the graph must meet the accuracy bounds defined in each operator definition",
    that is, a tolerance in units of the last place.
  - Extensions of PRO-INT with status Complete: EXT-INT16, EXT-INT4 (4-bit weights), EXT-DOUBLEROUND. Experimental,
    with "backwards compatibility not guaranteed": EXT-INT64, EXT-VARIABLE, EXT-CONTROLFLOW, EXT-DYNAMIC, EXT-SHAPE,
    EXT-INEXACTROUND and four operator extensions (ARGMIN, AVGPOOL2D-V2, MATMUL-T, MAXPOOL2D-V2).
  - A graph executed on given inputs has one of three results (1.11.1): `tosa_valid` (defined), `tosa_error` (an
    illegal graph) or `tosa_unpredictable` (a `REQUIRE` failed; the implementation may return anything).
- **The specification's licence is not an open-source licence.** The "TOSA Specification License" allows the text to
  be disseminated with a copy of the licence, and grants a royalty-free licence to design and sell products, "on
  condition that you agree" and "conditional on implementing the Specification in products in its entirety", not
  extending "to any portion or function of a product that is not itself fully compliant with the Specification".
  That bears on an implementation of a subset of it (Q1).

## The textbook structure

1. **Meaning first** (denotational semantics, Scott and Strachey). A document denotes a mathematical object, here a
   total function from input tensors to output tensors; every backend is an implementation of that function and is
   judged against it, never against another backend. This is how SCE already treats a statechart: the W3C
   Recommendation is the meaning, Appendix D the algorithm, each engine an implementation held to it.
2. **An external normative specification, mirrored and cited.** The statechart side cites the W3C Recommendation
   through a ledger (`docs/spec/scxml`); the tensor side cites TOSA the same way. A specification the project did
   not write is the closed set Axis 1 asks for, and its pseudocode is the meaning SCE implements.
3. **Exactness is a property of the number system, chosen once.** Integer arithmetic of fixed width with a defined
   rounding is exact and associative where it does not overflow; binary floating point is neither. PRO-INT is
   therefore the profile whose compliance is bit-exact, and the only one Axis 1 admits.
4. **Over the integer profile every question about one graph is decidable.** A PRO-INT graph over a bounded input
   domain is a function on a finite set, expressible in quantifier-free bit-vector arithmetic, so every property of
   it is decidable. Where every multiplication has a constant operand (a `CONV2D` or `MATMUL` whose weights are
   `CONST`) and every division is by a constant (`RESCALE`), the graph is moreover definable in Presburger
   arithmetic: on each region where its comparisons (`CLAMP`, `MAXIMUM`, `ARGMAX`) take fixed branches it is a
   quasi-affine map over a Z-polyhedron, the object of the polyhedral model (integer sets and maps, Verdoolaege's
   isl; counting by Barvinok's algorithm). Later records build the explanation, verification and compression of a
   graph on this fact; this record fixes the semantics that makes it true.
5. **Total where proved** (ADR 0133). A `tosa_unpredictable` result is a partial function; a document admitted by
   the build has none reachable on its declared input domain, and the build proves it or refuses the document.

## Decision

### D1. The kind `tensor-graph` is admitted, 3 of 3

| Axis | Pass/Fail | Reason |
|---|---|---|
| Domain alignment | PASS | The operator set is TOSA's, closed and vendor-neutral (D3), and its semantics is PRO-INT's, whose compliance is bit-exact (D2). Nothing in the contract is "within tolerance" and nothing is per-vendor: a vendor's accelerator is one more implementation held to the same function. |
| Futamura projection compatibility | PASS | The graph, every shape, every weight and every quantization parameter are known at build time; only the input tensors are runtime. It is the strongest case among the kinds: the whole computation is specialisable. |
| Cross-domain reuse | PASS | Sensor pipelines (anomaly and event detection), robotics control (a learned policy or controller), embedded telemetry (keyword spotting, classification at the sensor), game networking and simulation (agent policies), and signal processing that is not learned at all (a fixed integer convolution is a filter bank). "ML inference" and "robotics control" are both in §10's reference domains. |

The name is `tensor-graph` because it names what the document is, TOSA's "operator graph" (TOSA 1.1.0, 2.2) over
tensors, as `broadcast-log` names its sequential specification. `network` is refused as a name because SCE's
vocabulary already uses it for networking (`link`, Mesh, network protocols); `neural-network` because the kind
holds any integer tensor program, learned or not.

### D2. A tensor graph denotes one total function over the PRO-INT semantics

- The meaning of a document is the function TOSA's `tosa_execute_graph` computes for it, for the operators and data
  types of PRO-INT and of the Complete extensions EXT-INT16, EXT-INT4 and EXT-DOUBLEROUND, at TOSA level "No level"
  (TOSA 1.1.0, 1.8).
- An implementation conforms when, for every input in the document's declared domain (D7), its outputs are an
  `exact_tensor_match` of that function's. This is TOSA's own compliance condition, read for every input of the
  domain rather than for a sample.
- **The function is total on the domain.** For every input in the domain the result is `tosa_valid`: no `REQUIRE`
  fails and no `ERROR_IF` holds. The build derives one proof obligation per `REQUIRE` and per `ERROR_IF` of every
  operator instance (ADR 0169) and discharges it over the domain; a document with an obligation it cannot discharge
  is refused (`tensor-graph/unpredictable-reachable`, with a witness input when one is found), as ADR 0133 refuses a
  statement it cannot prove total. An accumulator that could leave its width is such an obligation.
- **PRO-FP is not admitted.** Its compliance is a tolerance (TOSA 1.1.0, 1.11.3), which Axis 1 excludes; a document
  that declares it, or names a floating-point data type, is refused (`tensor-graph/profile-not-admitted`). A model
  trained in floating point enters SCE quantized to PRO-INT by a host-side tool; the relation between the two is a
  later record's (Order of work, step 9). The gating condition for revisiting: a floating-point semantics of TOSA's
  own whose compliance is exact (an operation order and a rounding fixed for every operator, with tolerance zero).
- **Experimental extensions are not admitted**, each refused by name (`tensor-graph/extension-not-admitted`):
  a contract whose author does not guarantee its compatibility cannot be the meaning of a document SCE keeps. The
  gating condition: the extension's status becoming Complete in a TOSA release the ledger mirrors (D3).

### D3. TOSA is mirrored as a ledger and cited as `§tosa-<id>`

- A Mnemosyne workspace `docs/spec/tosa` mirrors TOSA 1.1.0, pinned by URL, tag (`v1.1.0`) and the SHA-256 of the
  fetched release, as `docs/spec/scxml` pins the W3C Recommendation; the licence travels with the mirror, as the
  licence requires of any dissemination.
- The workspace owns the namespace `tosa`. Code that implements an operator cites its section in the token form
  (for `RESCALE`, the token of TOSA 1.1.0 section 2.13.2), bound to the section with `add_section_binding`; the ledger gate then holds every
  cite to a section that exists and every normative section to an implementation, as it does for `§scxml-`.
- A new TOSA release is a new pin, moved deliberately: the conformance of every admitted operator is judged again
  against it before the pin moves.

### D4. The accepted set grows toward all of PRO-INT, and the end state is a compliant implementation

- `docs/SCE_ACCEPTED_SUBSET.md` lists the operators the build lowers; every other TOSA operator is refused by name
  (`tensor-graph/operator-not-admitted`, its fix the admitted candidates), never lowered approximately.
- The first set is what a quantized multilayer perceptron needs: `CONST`, `MATMUL`, `ADD`, `RESCALE`, `CLAMP`,
  `RESHAPE`, `ARGMAX`, `IDENTITY`. Convolution, pooling, `TABLE`, `GATHER` and the rest follow, operator by
  operator, each with its conformance fixtures.
- **The end state is every operator and data type of PRO-INT and its Complete extensions**, so that SCE is a
  PRO-INT-compliant implementation in TOSA's own sense (1.11.2) and passes TOSA's conformance tests.
- **The kind claims conformance, and enters a release, only at that end state** (Q1's answer). Until every operator
  and data type of PRO-INT and its Complete extensions passes TOSA's conformance tests, it is developed on main
  operator by operator and described as in development wherever it is listed; nothing says it conforms. TOSA defines
  an implementation as one that implements at least one profile (1.7), so a claim made before then would be false
  by TOSA's own definition, whatever the licence says.

### D5. The document form

A tensor graph is a document of its own, `<scxml sce:kind="tensor-graph">`:

- **Inputs and outputs** are `<data>` elements with `sce:direction`, typed `sce:type="tensor"` with
  `sce:dtype` (a PRO-INT data type), `sce:shape` (static) and, where the type is quantized, its zero point.
- **The graph** is one `<sce:graph>` of `<sce:op>` elements in static single assignment form: each op names its
  TOSA operator, its inputs by the names of earlier values, its attributes by TOSA's attribute names, and defines one
  value (or a tuple, where TOSA's operator does). A name defined twice (`tensor-graph/value-redefined`), a use before
  definition or a cycle (`tensor-graph/graph-not-acyclic`) and a shape TOSA's `ERROR_IF` rejects
  (`tensor-graph/shape-mismatch`) are refused when the document is read. Shapes are static: EXT-DYNAMIC and
  EXT-SHAPE are experimental and refused by D2.
- **Constants** (`CONST` tensors: weights, biases, multipliers, shifts, tables) are written in the document as text,
  as `interpolation` writes its table, or referenced by path with the SHA-256 of the file's bytes, which the compiler
  compares, in the manner of ADR 0174; a mismatch is `tensor-graph/constant-digest-mismatch`. The file's byte layout
  is TOSA's tensor layout for the declared type and shape, so nothing is reinterpreted.
- The forge AST gains the kind's nodes additively (`apis/forge-ast.v1.schema.json`, `pre-release`).

### D6. Memory between activations is the holder of `previous(x)`, not TOSA's variables

A tensor graph that keeps state between activations (a recurrent cell, a running feature) does so with the
mechanism `transform` already defines (`SCE_FORGE.md` §4.2): an input or output declared with `sce:initial` is read
one activation ago through `previous(x)`, kept by a holder beside the function. The function itself stays pure, so
D2's totality and every later analysis are of a function, and the state is a Mealy machine's state with the function
as its transition. TOSA's variable operators (EXT-VARIABLE) are experimental and refused by D2.

### D7. Every input has a declared domain, and the domain is part of the meaning

- Each input declares the set of values it may take: by default the whole range of its data type, narrowed by
  `<sce:requires>` to per-element intervals or linear constraints over the elements.
- The domain is what D2's totality is proved over, and what every later analysis (regions, verification,
  compression) is relative to. A value outside it is not silently computed: the generated function checks the domain
  at its entry, totally, and reports a refusal the caller must handle, as an integer operation that leaves its width
  fails by name (`SCE_FORGE.md` §3.4.1).

### D8. A tensor graph without memory is inline-eligible

A document that declares no `previous` keeps no state between calls, so it may be declared in place on a `<data>`
of a statechart, as `transform`, `lookup`, `condition` and `codec` may (§3.2). One that keeps memory is
declared as a document of its own and imported, and in place is refused with the existing
`validation/kind-not-inline-eligible`.

### D9. Three judges, none of which is another backend

1. **The cross-language numerical harness** (§6.6): every admitted operator has fixtures, and every backend that
   lowers the kind is held to one oracle.
2. **The TOSA reference model**, a tool SCE did not write, as ADR 0091 holds the test profile to a TTCN-3 tool: the
   oracle of (1) is checked against it, and every conformance fixture is run through it.
3. **A proof of the reference evaluator.** The kind's Rust reference evaluator (a `no_std` crate) is proved in
   Verus against a specification transcribed from TOSA's pseudocode, operator by operator (ADR 0115 level 6, as ADR
   0162 proves `sce-decimal`); the transcription cites each `§tosa-` section it restates.

The kind is built on Rust first, under the owner's scope rule of 2026-11-22; every other backend refuses it by name
(`codegen/generic-kind-backend-emit-missing`) until it lowers it and passes (1).

### D10. The codes

A new family `tensor-graph/`, each code added to `DiagnosticCode` with its row in the appendix of
`docs/SCE_ACCEPTED_SUBSET.md` (`acceptance_doc_covers_every_code`) under `SCE_ERROR_CONTRACT.md`:

| Code | When |
|---|---|
| `tensor-graph/profile-not-admitted` | PRO-FP, or a floating-point data type (D2) |
| `tensor-graph/extension-not-admitted` | an experimental extension (D2) |
| `tensor-graph/operator-not-admitted` | a TOSA operator outside the accepted set (D4) |
| `tensor-graph/value-redefined` | a value name defined twice (D5) |
| `tensor-graph/graph-not-acyclic` | a use before definition, or a cycle (D5) |
| `tensor-graph/shape-mismatch` | an operator's `ERROR_IF` on shapes or attributes holds (D5) |
| `tensor-graph/constant-digest-mismatch` | a referenced constant's bytes do not hash to the declared digest (D5) |
| `tensor-graph/unpredictable-reachable` | a `REQUIRE` or `ERROR_IF` obligation is not discharged over the domain (D2) |

## Not in scope

Each of these is a later record, built on D2's semantics and named in "Order of work":

- reading a graph's decisions: the path of an input, its region and quasi-affine map, the atlas of all regions;
- contracts over a graph (safety, monotonicity, robustness, relations between two graphs) and their certificates;
- compression: rewrites proved exact over PRO-INT, rewrites exact on the declared domain, constant-weight
  specialisation, and the approximate transforms whose relation to the original is proved;
- backends beyond the language lanes: SIMD, GPU, accelerators with a public instruction set, export to a vendor's
  compiler with on-device comparison, hardware description;
- the composition of a tensor graph with a supervising statechart, and the placement rule that keeps the two on
  separate hardware;
- quantization of a floating-point model, and names for directions in a graph's activations (an approximate layer).

## Consequences

- SCE gains a kind whose meaning it did not have to invent and cannot drift from: TOSA's pseudocode is the
  specification, the reference model a second judge, and the ledger holds every cite to a section that exists.
- Every backend of the kind computes the same bits on every input of the domain, and that is a proved property of
  the reference evaluator plus a tested property of each lowering, not an observation.
- A graph SCE accepts is total on its domain; an overflow or a failed `REQUIRE` is found when the document is built,
  with a witness, never at run time.
- The decidability of D2's semantics is what makes the later records possible: exact explanation, exact verification
  and exact compression are questions over a finite, integer function.
- Floating-point models are not documents until quantized. That is the price of Axis 1 and it is paid deliberately.
- The kind adds a ledger, a crate, a family of codes and a section of the accepted subset; the build's own size grows
  by an operator's pseudocode for each operator admitted.

## Alternatives rejected

- **An operator set SCE writes itself.** It would be a second semantics with no external judge, and no accelerator's
  compiler would read it. Axis 1's "closed set" would be closed by fiat rather than by a specification others
  implement.
- **ONNX as the semantics.** ONNX defines its quantized operators, but no compliance condition that makes an integer
  graph's outputs bit-exact across implementations. It stays an import format.
- **TensorFlow Lite as the semantics.** Its integer behaviour is defined by its reference kernels, an implementation,
  not a specification, and moves with its releases. It stays an import format.
- **PRO-FP, or IEEE 754 with a fixed order of operations.** The first is a tolerance by TOSA's definition; the second
  would be an SCE semantics no external specification states, which is the first alternative again.
- **Extending `transform` with tensor types.** A transform is one scalar expression per output; a graph of tensor
  operators with shape rules and per-operator obligations is a different abstract data type, and serving both would
  need the bolt-on validator §10 names as a category error, as `queue` was not extended into `broadcast-log`.
- **A graph as a statechart, one state per activation pattern.** The number of patterns is exponential in the
  number of comparisons; the patterns are a derived object of the function (a later record's atlas), not the
  document's form.
- **The names `network` and `neural-network`** (D1).

## Order of work

1. This record.
2. The ledger `docs/spec/tosa` (D3): the mirror of 1.1.0 with its licence, its sections imported, its namespace and
   gates.
3. The reference evaluator crate and its Verus specification, for the first operator set (D4, D9.3), with the TOSA
   reference model run over its fixtures (D9.2).
   - Built 2026-12-09: the crate, `backends/rust/tensor-graph-reference` (`sce-tensor-graph-reference`, `no_std` with
     `alloc`, no dependency). It computes CONST, IDENTITY, RESHAPE, ADD, CLAMP, MATMUL, RESCALE and ARGMAX as their
     operation functions define them, over `bool_t`, `i4_t` (EXT-INT4), `i8_t`, `i16_t` and `i48_t` (EXT-INT16) and
     `i32_t`, with `DOUBLE_ROUND` (EXT-DOUBLEROUND); each element is held as the signed reading of its bits. An
     operator returns its output or the condition that does not hold, named as the specification writes it: an
     argument its table does not admit, an `ERROR_IF` that holds or a `LEVEL_CHECK` that fails at "No level", each
     of which makes the graph invalid, or a `REQUIRE` that fails, which makes the result unpredictable (D2). A
     condition the operation function states inside its loop and that reads no element is judged once before the
     first element, so a tensor of no element is held to it too. The sources are the first tree the `tosa` ledger
     enrols, each `§tosa-` cite bound to the section it implements. Its test,
     `backends/rust/tensor-graph-reference/tests/the_first_operators_compute_what_tosa_defines.rs`, holds each operator
     to values worked by hand from the pseudocode and each refusal to its condition.
   - Not built: the Verus specification (D9.3), and the run of the TOSA reference model over the fixtures (D9.2).
   - RESCALE with `output_unsigned` follows the specification's text, which is the norm: `apply_clip_u<i32_t>` reads
     the 32-bit result unsigned, so a negative result clips to the most value of the output
     (`a_negative_result_read_unsigned_clips_to_the_most_unsigned_value`). The reference model may clamp it to 0;
     the run of D9.2 holds the two against each other.
4. The grammar: `sce-forge-ext.xsd`, the parser, the AST export, the codes and their acceptance rows, the kind
   catalog's entry with an example document (D5, D10).
   - Built 2026-12-09: `ForgeKind::TensorGraph` and `TensorGraphModel`, read by
     `sce-build/src/forge/parser/tensor_graph.rs` and checked by `sce-build/src/forge/tensor_graph.rs`, which holds
     each operator to its check in the reference evaluator of step 3 (a check reads its arguments' types, its
     attributes and its compile-time constants, never an element of an input), builds each constant from its text or
     from its file's bytes held to their digest, and places a refusal at its `<sce:op>`. The grammar's
     `sce:tosa-profile`, `sce:dtype` and `sce:shape` and the element `op`; the forge AST's `tensor-graph`
     document, added to `apis/forge-ast.v1.schema.json` additively (D5); the kind catalog's entry and
     `sce-build/kind-examples/tensor-graph.scxml`. Its test,
     `sce-build/tests/a_tensor_graph_is_held_to_tosa_integer_profile.rs`, holds each code to a document that earns it.
   - Amended in building it:
     - The operators are children of the root, not of one `<sce:graph>`: that name is ADR 0165's global element in the
       grammar, of another content, and XSD 1.0 holds one declaration of a global name.
     - The profile is written on the root, `sce:tosa-profile="PRO-INT"`, so that PRO-FP is refused by what the document
       says and not by an inference from its types.
     - The extensions are not declared: they are read from the types the operators are of and from the rounding modes
       (Table 7 and each operator's Supported Data Types), and carried on the model as `extensions`.
     - A ninth code, `tensor-graph/argument-not-constant`: an argument TOSA's table marks as a compile-time constant
       (a zero point, a multiplier, a shift) that names a value no CONST defines. It is decided where the document is
       read, as `graph-not-acyclic` is, and no `ERROR_IF` states it.
     - Every other condition of an operator's check, its argument table, an `ERROR_IF` or a `LEVEL_CHECK`, is
       `tensor-graph/shape-mismatch`, its message the condition as the specification writes it; a graph output of
       another type or shape than the value it names is too.
     - Until step 6, every backend refuses a tensor graph by name with `generate/unsupported-feature`, as an inductive
       document is refused (ADR 0164, D13), and `codegen_matrix::TENSOR_GRAPH_BACKENDS` is empty; D9's
       `codegen/generic-kind-backend-emit-missing` is the refusal of a kind a backend's template should hold, which no
       backend's does yet.
   - Not built here: the zero point of a quantized port (TOSA carries a zero point as a compile-time constant input of
     the operator that reads it, so a port's quantization belongs with the record of step 8);
     `tensor-graph/unpredictable-reachable` (step 5, which derives the obligations it reports, built since); inline eligibility
     (D8), which waits for `previous(x)` (D6) to say which graphs keep memory, so a tensor graph is a document of its
     own until then; and a tuple output.
5. The obligations of D2 derived per operator instance and discharged over D7's domain (ADR 0169).
   - Built 2026-12-09: every `ERROR_IF` of the first operator set reads only types, attributes and compile-time
     constants, so step 4's check discharges it; what is left are the `REQUIRE`s an operation function states over
     the elements (a sum, a difference and a partial sum of an accumulator in its type, a scale's multiplier, shift
     and value, an index of ARGMAX in `i32_t`). Each is discharged by interval abstract interpretation (Cousot and
     Cousot, 1977) in the reference evaluator, `sce_tensor_graph_reference::bounds`: the bounds of every value the
     graph computes, operator by operator, held per element along the dimensions where a CONST makes them vary
     and once along every other. Where a helper is monotone and its `REQUIRE` convex, the helper itself is
     evaluated at an interval's ends, so the bounds and the evaluator share one arithmetic. The analysis is sound
     and not complete: an operator whose `REQUIRE` it does not show to hold is refused
     (`tensor-graph/unpredictable-reachable`, placed at its `<sce:op>`), with a witness where one of the inputs
     whose every element is an extreme of its type (the least, the most, 0 or -1) fails it on the reference
     evaluator. `sce-build/src/forge/tensor_graph.rs` runs it after each operator's check; its tests,
     `backends/rust/tensor-graph-reference/tests/the_bounds_of_a_value_hold_every_element_it_takes.rs` (worked
     intervals, and every element each operator computes on inputs drawn from the domain within its bounds) and
     the three of `sce-build/tests/a_tensor_graph_is_held_to_tosa_integer_profile.rs` on the domain.
   - Not built here:
     - D7's `<sce:requires>`, the narrowing of an input's domain to intervals or linear constraints (intervals
       built since, below). Until it lands the domain is every value of each input's type, so a graph whose totality needs a narrower domain (an
       `i32_t` input added to a bias) is refused; a linear constraint asks for more than intervals (the polyhedra
       of D2's fourth point), an interval does not.
     - The obligations' rows in `sce-codegen formal obligations` (ADR 0169, D5): the manifest lists the totality
       of a statechart as underived until its order step 4 counts it, and a tensor graph's join it then; the
       build discharges them now, as the interval analysis discharges a statechart's.
     - The Verus proof of the analysis's soundness, which belongs with D9.3's proof of the evaluator.
   - The export fixture of step 4, `tests/forge/resources/tensor_graph_ast_export_min.scxml`, added an `i32_t`
     input to a bias, which may leave `i32_t`; its input is now `i8_t`, widened by a RESCALE before the bias.
   - Built since, 2026-12-09:
     - D7's `<sce:requires least most>`, one child of an input's `<data>` at most: each bound one integer of the
       input's type that every element takes, or one per element in row-major order, both included, a bound not
       written the type's own. The parser refuses a bound that is no value of the type, a list of another length,
       an element whose least is above its most, a second `<sce:requires>` and one on an output
       (`validation/attribute-rule-violated`); `TensorPort::requires` carries it, and the forge AST gains it
       additively. The interval analysis starts each input from its domain
       (`sce_tensor_graph_reference::bounds::Bounds::within`), and a witness sets each element to the least or the
       most its own domain gives it, or to 0 or -1 where every element's domain holds it.
     - The obligations of D2 each operator carries, `sce_build::forge::tensor_graph::obligations`: a
       `well-formed` one for every operator (ADR 0169, D2.1), which its check discharges, and a `total` one for
       each whose operation function states a `REQUIRE` (D2.2), which the interval analysis discharges, each
       named by its `<sce:op>` and its value. This is the input ADR 0169's manifest reads; the manifest's rows
       for a tensor graph are not added here (step 6 names them).
     - Not built: a linear constraint over the elements, which needs the polyhedra of D2's fourth point rather
       than intervals; and the check of the domain at the entry of a generated function, which belongs with the
       lowering of step 6 (built since, step 6).
6. The Rust lowering, its fixtures in the numerical harness, and the amendments of `SCE_FORGE.md` §3.2, §8 and §10.
   - Built 2026-12-09: `sce_build::forge::tensor_graph::lowering` and `forge/rust/tensor_graph.rs.jinja2` lower a graph
     the build admits to one function of its inputs, each a reference to a fixed-size array of the integer type its
     elements are held in (`bool` for `bool_t`, `i8` for `i4_t` and `i8_t`, `i16`, `i32`, `i64` for `i48_t`),
     whose outputs are one struct of such arrays (`RustDeriveCategory::TensorGraphOutputs`). A CONST is a `static`
     and every other value a local built element by element, each argument read at the offset its operator reads it
     at, written out from the shapes; a value no graph output reads is not printed. Since step 5 proved that no
     `REQUIRE` fails on the domain, each operator is printed as what it computes there: a sum, a product and a scale
     each in a type it cannot leave, and a clip. The constants are the ones the check built
     (`tensor_graph::checked`), carried to the lane by `ForgeCompileOptions::tensor_graph` where the document's
     directory is known; a route that compiles the document's text alone is refused by name.
   - D7's check at the entry: where an element of an input has a domain narrower than the values of the type it is
     held in (its `<sce:requires>` narrows it, or it is an `i4_t` or an `i48_t`), the function checks each input at
     its entry and returns `AlgorithmError::Precondition` for one outside its domain, the failure an algorithm reports
     for an input outside its domain (`SCE_FORGE.md` §3.4.1); such a document depends on the forge runtime
     (`RuntimeDep::ForgeRuntime`), and one that checks nothing on no runtime.
   - The numerical harness: the fixture `tensor_graph_mlp` (`tests/forge/resources/tensor_graph_mlp.scxml`), a layer
     of every operator of the first set with a per-channel `DOUBLE_ROUND` scale, a narrowed domain and an unsigned
     output, its oracle under `tensor_graphs` of `numerical_reference.json`, and the Rust fragment
     (`kinds/tensor-graph.rs.jinja2`) that holds the function to it bit for bit. Every case of the oracle is held to
     the reference evaluator (`tensor_graph::evaluate_graph`) by
     `sce-build/tests/a_tensor_graph_is_held_to_tosa_integer_profile.rs`, so the oracle is the evaluator's.
   - The other six lanes, built since 2026-12-09, one commit each: C11, C++, Go, Kotlin, Python and Swift print the
     same lowering, each with its template `forge/<lane>/tensor_graph.<ext>.jinja2` and its harness fragment
     `conformance/kinds/tensor-graph.<ext>.jinja2`, which holds the function to the oracle of `tensor_graph_mlp`.
     - One lowering decides what every lane prints: `tensor_graph::lowering::Unit`, the graph's parameters, its
       statics, the steps that compute each value read (fill, copy, sum, clip, product, index of the greatest,
       scale), the check of the domain at the entry and the outputs. Every integer a step computes with, the
       multiplier, shift and rounding term of a scale, the clip of an unsigned result and the offset each argument is
       read at, is computed there once from the constants; a template only spells it in its language.
     - Each element is held in the language's integer type of its width. A lane whose array type does not state its
       length checks it at the entry by its own failure for a misuse (Kotlin's `require`, Swift's `precondition`,
       Python's `ValueError`); C11 declares it in the parameter's type. An input outside the domain is the forge
       runtime's `precondition` failure in each.
     - A local is never spelled as a name the lane's body calls bare (`len` and `range` in Python, `precondition`
       in Swift): it is shifted off it, and a graph whose function is spelled as one is refused by name.
   - `codegen_matrix::TENSOR_GRAPH_BACKENDS` lists every backend, and the refusal of a lane that does not lower a
     graph (`tensor_graph::NOT_GENERATED`) is retired with its last caller. The Interpreter runs no forge document.
   - `SCE_FORGE.md`: §3.2 lists the kind among the document-level kinds and among those not yet inline-eligible
     (D8), §8 gains its row, and §10's Axis 1 row and an "Application" entry record the admission (D1).
   - The generator's witness covers `sce-tensor-graph-reference`, whose checks and interval analysis decide which
     graph the generator admits, so a change to them moves the generator's digest.
   - Not built: the run of the TOSA reference model over the fixture (D9.2) and the Verus proof (D9.3).
   - Built since, 2026-12-09: the rows of ADR 0169's manifest. `sce-codegen formal obligations` lists a tensor graph
     read at the build's limits as follows (`formal::obligations`).
     - Its entry under `documents` is `{document, kind: "tensor-graph", source_hash}`, with no `model`.
     - One obligation for each that `tensor_graph::obligations` returns, in its order (document order, the
       `well-formed` one of an operator before its `total` one): `kind` the `ObligationKind::name`,
       `node` `/scxml/sce:op[@output='<output>']`, which names the operator while the document keeps it since
       a value is defined once, `name` `<kind>:<document>:<node>`, `statement` the `Obligation::statement`,
       and `dischargers` the list `ObligationKind::dischargers` gives, `["operator-check"]` or
       `["interval-analysis"]`.
     - Its `inputs` are `{document, generator}`: the document's source hash, which holds each CONST file's
       digest, and the generator's digest, since the evaluator that discharges it is the generator's own code. Its
       `key` is `KeyInputs::obligation(kind)` fed `statement`, `node`, `document`, `features` and
       `generator`, in that order; no limit of a statechart's queue and no pinned model checker is an input.
     - `tensor_graph_mlp` has 27: a `well-formed` one for each of its 20 operators, and a `total` one for its
       MATMUL, its two ADDs, its two RESCALEs, its CLAMP and its ARGMAX.
     - `schemas/sce-obligations.v1.schema.json` admits the kinds `well-formed` and `total`, the dischargers
       `operator-check` and `interval-analysis`, and the inputs of a graph's obligation beside a statechart's
       (pre-release, so the change needs no version), and ties each kind to its dischargers and its inputs;
       `UNDERIVED` keeps both kinds for a statechart, its reason narrowed to it; and
       `formal::obligations::listing` counts a graph's obligations by its operators in place of "no obligation is
       derived yet". Every row is discharged when the document is read: the manifest is derived only after
       `tensor_graph::check` admits the graph, and a graph it refuses leaves with the check's own diagnostic, so
       a set's account is whole (ADR 0169, D5).
7. The remaining PRO-INT operators, one at a time, toward D4's end state, which is the release (D4).
   - Built 2026-12-09: the elementwise operators of PRO-INT, the binary ones (ARITHMETIC_RIGHT_SHIFT, BITWISE_AND,
     BITWISE_OR, BITWISE_XOR, INTDIV, LOGICAL_AND, LOGICAL_LEFT_SHIFT, LOGICAL_RIGHT_SHIFT, LOGICAL_OR, LOGICAL_XOR,
     MAXIMUM, MINIMUM, MUL, SUB), the unary ones (ABS, BITWISE_NOT, CLZ, LOGICAL_NOT, NEGATE), SELECT and the
     comparisons (EQUAL, GREATER, GREATER_EQUAL), in every mode PRO-INT gives them, ADD among them.
     - The reference evaluator computes them as one family, `sce_tensor_graph_reference::Elementwise`: an operator
       and the attribute or compile-time constants it reads (ARITHMETIC_RIGHT_SHIFT's `round`, MUL's `shift`,
       NEGATE's zero points), checked in the order the specification states its conditions (the argument table, the
       constants, the rank, the broadcast shape, NEGATE's zero points, the size) and computed element by element at
       each input's broadcast index. A `REQUIRE` over the constants alone (MUL's shift from 0 to 63, and 0 unless
       the product is of `i32_t`) is judged before the first element. ADD's `add` and `check_add` are this family's.
     - The interval analysis holds each `REQUIRE` an element may fail (a divisor that may be 0, a quotient or a
       difference that may leave its type, a shift outside the type's width, a shifted product of `i32_t` outside
       it, a magnitude of the least value) to the bounds, from the corners of the inputs' intervals where the
       operation is monotone in each input with the other held, and bounds a bitwise result by its operands' signs.
     - The lowering's step is `Compute::Elementwise`, its `Operation` decided once: MUL's product of `i32_t`
       truncated at shift 0 and rounded by its shift above it (a shift of 63 split so the sum stays in 64 bits),
       NEGATE's zero points and clip. Each lane computes on its arguments widened to 64 bits, writes a right shift of
       a value that may be negative as the floor where its language leaves it to the implementation, a quotient
       rounded toward zero where its division floors, and the low bits a truncating operation keeps as the two's
       complement of the type.
     - The numerical harness holds every lane to `tensor_graph_elementwise`
       (`tests/forge/resources/tensor_graph_elementwise.scxml`), every operator of the family at least once.
   - Built 2026-12-09: the reductions of PRO-INT (REDUCE_ALL, REDUCE_ANY, REDUCE_MAX, REDUCE_MIN, REDUCE_SUM) and
     CAST between its integer types and `bool_t`. REDUCE_PRODUCT has no integer mode and is not of the profile.
     - The reference evaluator computes a reduction as `sce_tensor_graph_reference::Reduction` names it, checked in
       the order the specification states its conditions (the argument table, the rank, `axis`, the output's
       extent 1 along it and the input's along every other, the size), and CAST as `cast`, the pairs of types its
       table gives PRO-INT and `input_unsigned` only for an integer input.
     - The interval analysis folds the intervals along the axis from the value the accumulator starts at, each fold
       monotone in both arguments, so REDUCE_SUM's `apply_add_s` is held to the sums of the leasts and of the
       mosts; CAST converts each interval, a truncation that crosses a window of the narrower type giving every value
       of it.
     - The lowering's step for a reduction is `Compute::Reduce`, a loop along the axis at `i` that folds from the
       value the type starts at, a `Fill` of that value where the axis has no element; CAST is an elementwise step
       of one argument whose `Conversion` is decided once (a truncation, a sign or a zero extension, to or from
       `bool_t`).
     - The numerical harness holds every lane to `tensor_graph_reduce_cast`
       (`tests/forge/resources/tensor_graph_reduce_cast.scxml`), every reduction and every kind of conversion at
       least once.
   - Built 2026-12-09: TABLE, in PRO-INT's `i8_t` mode and EXT-INT16's `i16_t` one (`apply_lookup_s`).
     - The table is a compile-time constant, and its length is `TABLE_SIZE`, a `REQUIRE` over it alone that the
       check judges. `apply_lookup_s` requires the slope between the two entries an element reads to be a value
       of `i16_t`; the interval analysis holds it on each segment of the table the input's interval reaches, and
       bounds the result by the values at the ends of each reached run of a segment, on which it is linear.
     - The lowering's step is `Compute::Table`: the entry at `t` of the table, a constant of the unit, and for
       `i16_t` the next at `u`; each lane writes the entry's shift by 7 as a product by 128, an entry being
       possibly negative.
     - The numerical harness holds every lane to `tensor_graph_table` (`tests/forge/resources/tensor_graph_table.scxml`).
   - Built 2026-12-09: REVERSE and TRANSPOSE, the data layout operators that move one tensor's elements without a
     `shape_t` argument.
     - TRANSPOSE's `perms`, an attribute tensor of `i32_t`, is written as a list, `perms="[1, 0]"`, and read as
       `TensorArgumentValue::Integers`, an additive change of the forge AST (pre-release, D5).
     - The interval analysis moves the intervals with the elements.
     - The lowering's step is `Compute::Rearrange`, the input's element at the offset the element's index reads. A
       transposition is the input's strides permuted; a reversal is a `Part` marked `reversed`, the index's
       distance from the axis's last index, kept apart from the dimensions that merge.
     - The numerical harness holds every lane to `tensor_graph_layout` (`tests/forge/resources/tensor_graph_layout.scxml`).
   - Built 2026-12-09: SLICE, PAD, TILE and CONCAT, the data layout operators that read a `shape_t` argument or a
     list of inputs, and CONST_SHAPE, which defines a `shape_t`.
     - `shape_t` is a type of the graph's values, a list of `tensor_size_t` (the whole of `i64` at
       `MAX_LOG2_SIZE` 63), written as a CONST_SHAPE's text. TOSA makes each `shape_t` argument a compile-time
       constant, so a graph's input or output is never of `shape_t` (`sce:dtype` refused by its rule), and a
       `start`, `size`, `padding` or `multiples` that names a value no CONST_SHAPE defines is
       `tensor-graph/argument-not-constant`, whose message now names the operator that should define it.
     - CONCAT's `input1`, a `tensor_list_t`, is written as a list of names, `input1="[x, y]"`, each defined above
       it, and read as `TensorArgumentValue::Values`, an additive change of the forge AST (pre-release, D5).
     - Each check states the specification's conditions in its order, the levels `MAX_RANK` and
       `MAX_TENSOR_LIST_SIZE` among them; the interval analysis moves the intervals with the elements, PAD's
       constant where it pads.
     - The lowering's step for SLICE and TILE is `Compute::Rearrange`, a slice's `Read` carrying the offset of the
       block's first element as its `base`, a tiling's coordinates taken modulo the input's extents. PAD is
       `Compute::Pad`, the input read where each padded coordinate is of it (`Within`), and CONCAT is
       `Compute::Concat`, the first input whose coordinates along the axis hold the element's; both move the read
       back by what comes before the input. No `shape_t` is printed: each is read where the lowering is decided.
     - RESHAPE still takes its output's shape from the output's declared shape, not from TOSA 1.1's `shape`
       argument of `shape_t`; the two are the same function, and reading the argument is a later change.
     - The numerical harness holds every lane to `tensor_graph_shape` (`tests/forge/resources/tensor_graph_shape.scxml`).
   - Built 2026-12-09: GATHER and SCATTER, the first operators that read an element of a variable input as an index.
     - `row_count`, a compile-time constant the argument table marks optional, may be left out and is 1 then:
       `admission::Argument` states whether an argument is optional, the parser leaves an optional one out of the
       model where the document does, and the check reads 1.
     - Whether an index reads rows of the value, and whether SCATTER writes a row twice, are `REQUIRE`s over the
       elements; the interval analysis holds each index's interval to the rows at both ends, and the rows two indices
       of a batch can write to be apart for every value of each. A graph whose indices may meet is refused
       (`tensor-graph/unpredictable-reachable`): the domain of each index of `<sce:requires>` can keep them apart,
       as a CONST of the indices does.
     - The lowering's step for GATHER is `Compute::Gather`, the element of the row its index gives, the index read
       at `k`. SCATTER is `Compute::Scatter`, read element by element as every other step is: the element of
       `values_in`, or of the one row of its batch whose index writes the element's row, which the check showed is
       at most one.
     - The numerical harness holds every lane to `tensor_graph_gather` (`tests/forge/resources/tensor_graph_gather.scxml`).
   - Built 2026-12-09: AVG_POOL2D and MAX_POOL2D, the first operators that fold a window of their input.
     - `kernel`, `stride` and `pad` are lists of `i32_t` attributes, read as TRANSPOSE's `perms` is; `acc_type` is
       not an argument a graph writes, the accumulator of PRO-INT being `i32_t`.
     - A window that reaches into the padding holds only the elements of the input it covers, at least one since no
       padding reaches a kernel; AVG_POOL2D divides each window's sum by that number with `reciprocal_scale` and
       `apply_scale_32`, so windows of one output may divide by different numbers.
     - AVG_POOL2D's sum is a `REQUIRE` of `i32_t`; the interval analysis bounds it by the window's elements and
       refuses a window whose sum may leave the type (`tensor-graph/unpredictable-reachable`). MAX_POOL2D states no
       `REQUIRE`.
     - The lowering's step is `Compute::Pool`: the window's rows and columns of the padded input, each kept where
       it is of the input, and the fold, the greatest or the sum scaled by the multiplier, rounding term and shift
       `reciprocal_scale` gives each window's number, picked by the window's place where they differ.
     - The numerical harness holds every lane to `tensor_graph_pool` (`tests/forge/resources/tensor_graph_pool.scxml`).
   - Built 2026-12-09: CONV2D, CONV3D, DEPTHWISE_CONV2D and TRANSPOSE_CONV2D, the operators that sum a window of
     their input by a weight.
     - `pad` (TRANSPOSE_CONV2D's `out_pad`), `stride` and `dilation` are lists of `i32_t` attributes;
       `acc_type` is not an argument a graph writes, the accumulator being the mode's `out_t`, and `local_bound`
       is not one either, its integer result being the same function. A mode is the input's type and the weight's:
       a weight of `i4_t` asks EXT-INT4, an input of `i16_t` EXT-INT16.
     - A tap whose coordinate is outside the input adds nothing, as TOSA's integer result is exact; TRANSPOSE_CONV2D
       reads the input spread `stride` apart under the window turned around, `out_pad` below 0 dropping the
       outputs before the input's first element.
     - Each partial sum and the bias's sum are a `REQUIRE` of `acc_t`; the interval analysis bounds them by the
       window's products and refuses a window whose sum may leave the type (`tensor-graph/unpredictable-reachable`).
     - The lowering's step is `Compute::Conv`: one loop over the taps of each element's window, the weight's
       spatial coordinates and then its input channel, each spatial coordinate read on the padded input, or for
       TRANSPOSE_CONV2D on the input spread from an origin that is a multiple of the stride, and kept where it is
       of the input.
     - The numerical harness holds every lane to `tensor_graph_conv` (`tests/forge/resources/tensor_graph_conv.scxml`).
   - Built 2026-12-09: RESIZE, the last operator of PRO-INT this step admits; CUSTOM, whose operation the
     implementation defines, is outside the kind (D4), and VARIABLE, VARIABLE_READ, VARIABLE_WRITE and DIM need an
     experimental extension (D2).
     - `scale`, `offset` and `border` are `shape_t` arguments, the outputs of a CONST_SHAPE; `mode` is a
       `resize_mode_t` attribute, `NEAREST_NEIGHBOR` or `BILINEAR`, which the forge AST keeps as `resize_mode`
       beside `rounding_mode`, additively (D5). A mode is the input's type and the output's: an input of `i16_t`
       asks EXT-INT16.
     - Each output coordinate is sampled at `oy * scale_y_d + offset_y` in units of `1 / scale_y_n` of the input's
       rows, and the same of its columns; the coordinate before it and after it are held to the input. A BILINEAR
       result is in units of `scale_y_n * scale_x_n`, every weight at least 0, so its bounds are the weighted sums
       of the bounds of the four elements it reads and it asks no `REQUIRE`.
     - The lowering's step is `Compute::Resize`: each sample moved by a whole unit, and by half of one for
       NEAREST_NEIGHBOR, so that its quotient is one past the input's coordinate and every lane divides an unsigned
       value; the quotient is held at 0 only where the offset can place a sample before the first row, and at the
       input's last only where the extents can place one past it.
     - The numerical harness holds every lane to `tensor_graph_resize`
       (`tests/forge/resources/tensor_graph_resize.scxml`).
8. Later records, in dependency order: reading a graph's decisions; contracts and certificates; compression;
   further backends; composition with a supervising statechart; quantization and its refinement record.

## Answers (2026-12-02)

- **Q1.** The TOSA Specification License grants its rights "conditional on implementing the Specification in products
  in its entirety", not extending to a portion "not itself fully compliant", and SCE builds PRO-INT one operator at a
  time. Asked to choose, the owner took the recommendation that the condition does not stop the work: development
  proceeds in public on main, and the end state of D4 is the condition of a claim and of a release.
  - The licence's first grant is to "use and copy the Specification solely for the purpose of designing and having
    designed products that fully complies with the Specification". Building the operator set toward full PRO-INT
    compliance is that designing.
  - What the licence protects is Arm's intellectual property embodied in the Specification. SCE copies no text of it
    into code; the code it writes computes the arithmetic the pseudocode defines. The mirror of D3 is a dissemination
    the licence allows with a copy of the licence.
  - Implementations of part of TOSA are published in the open, Arm's among them (the TOSA dialect and its lowerings
    in LLVM).
  - This reading of the licence is the main session's, not counsel's; the owner accepted it as the basis of the work.
  - D4 records the answer: the kind claims conformance and enters a release only when PRO-INT is complete and passes
    TOSA's conformance tests.

## Sources

- TOSA 1.1.0 specification, Arm: <https://arm.github.io/tosa-specification/releases/v1.1.0/> (1.7 Profiles, 1.8
  Levels, 1.11 Compliance, 1.13 Integer Behavior, 2.2 Operator Graphs, Appendix B profile tables, the TOSA
  Specification License).
- D. Scott and C. Strachey, "Toward a Mathematical Semantics for Computer Languages", 1971.
- M. Presburger, "Über die Vollständigkeit eines gewissen Systems der Arithmetik ganzer Zahlen", 1929.
- S. Verdoolaege, "isl: An Integer Set Library for the Polyhedral Model", ICMS 2010.
- A. Barvinok, "A polynomial time algorithm for counting integral points in polyhedra when the dimension is fixed",
  Mathematics of Operations Research, 1994.
- A. Lattuada et al., "Verus: Verifying Rust Programs using Linear Ghost Types", OOPSLA 2023.
