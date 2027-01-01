# ADR 0236 — Generated C++ and every header it includes hold one rule set named by construct, the save API is a unit a deployment includes, and a gate holds every file to it on three toolchains

- Status: Accepted (2026-12-16), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked. The acceptance below was fixed before anything was changed.
- Requested by: a downstream consumer, 2026-12-16. It analysed the C++ SCE generates for two of its machines, and every
  SCE header those include, with GCC 8.3 and libc++ and with GCC 9 and libstdc++ at `-std=c++17`, under a coding
  standard it does not name, and asked for no finding at all.
- Amends: ADR 0059 (what a C++ consumer compiles: decision 7's gate is joined by the gate of D6, and the interface is
  held to the rule set of D1); ADR 0045 (where a C++ machine's save API is declared and where it is defined, D3);
  ADR 0110 D2 (a saved state is a unit a deployment that persists compiles: the C++ lane now holds it as the C11 lane
  does, D3).
- Related: ADR 0233 (D3: the three toolchains a C++ machine is held on, whose images the gate of D6 runs in), ADR 0086
  section 7.4 (a bounded text and a bounded byte string are each one type), ADR 0156 D17 and ADR 0147 D3 (the trace
  port and the inbox port, the two build switches a machine has), ADR 0174 (a unit imported by several machines is
  generated once and named by its path).
- Amended: 2026-12-26 (D6: three gates in place of one, an image of the rule set's own, the order they land in, and one
  table of which gate holds which class).
- Amended: 2026-12-26 (D1: a deployment may name a variable or a payload that grows, within its bound; ADR 0086 section
  16.12 holds the storage of C++ values, the refusal of a payload past the stack, and the count of what it refuses).
- Amended: 2026-12-28 (D6: `cpp-rule-set` lands before its baseline, and its first run fails and makes it;
  `cpp-rule-set-cases` stays with hosted CI).
- Amended: 2027-01-01 (D2: the headers of the C11 runtime that C++ includes are held, and how a header that is also
  C11 holds the rules; ADR 0064 decision 8 and ADR 0242 have C++ read the engine's headers).

## Context

The consumer's findings, unique by class, file and line, were 2,504: 395 in the generated machines' own files, 233 in
the generated test headers (`*_test.h`) and 1,876 in the SCE headers the machines include. It re-measures each commit
it is given. Its rule set is unnamed; each finding names a construct, and the classes are the constructs (table of
D1). Most of the runtime findings are in headers a machine that never saves its state and runs no script engine
still includes: `saved/SavedState.h` (339), `saved/SavedJson.h` (159), `saved/SavedEngine.h` (82),
`saved/SavedValues.h` (60), and `scripting/` with `common/ScriptValueJson.h` (about 80). The rest is spread
over the engine, the payload lift, the queues and the text routines.

Three facts made this so.

- **Saving is not a unit on the C++ lane.** A C11 machine's save and restore are a unit a deployment that persists
  compiles and one that does not never builds (ADR 0110, D2). A C++ machine declares and defines its save API in its
  own header, and every record and enum it holds carries its saved form beside its type, so every deployment compiles
  the saved-state headers and the JSON model under them.
- **A machine with no script engine includes the script engine's interface.** The machine's `setScriptEngine`, kept
  so a generic caller can hand any machine an engine, names `IScriptEngine` through its header, and the text a
  `<param>` is sent as is spelled by a function of `scripting/`.
- **No rule set holds what SCE prints.** ADR 0059 decision 7 compiles every public header and the generated corpora
  at C++17 and C++20 with `-Werror` and the default warnings. Nothing holds the constructs a safety-critical
  consumer's analyser counts: the implicit promotion of a narrow unsigned operand, a literal without `U`, a
  comparison in a `&&` chain without parentheses, `#pragma once`, a C array, a static local, a function-like macro.

## Decision

### D1. The rule set is SCE's own, named by construct

A file the rule set holds contains none of the constructs below. Each is named by what it is, so the rule set reads
without the consumer's standard, and each says how it is held: by the printer that writes generated code (P), by a
rewrite of a runtime header (R), and in every case by the gate of D6, through a compiler flag (F), a clang-tidy
check (T) or a construct query (Q, D6 item 3).

| Construct (finding class) | The rule | Held by |
|---|---|---|
| dynamic allocation | Nothing is allocated once a machine is built: a text, a byte string or a list a document bounds is held in the fixed-capacity type of its bound (ADR 0086 section 7.4); an event's payload and an algorithm's result included. What a deployment names `grown` may allocate, and never past its bound (ADR 0086 section 16.12) | P, R; the allocation count of D6 item 4 |
| missing parentheses | Every operand of `&&`, `||` and of a bitwise or shift operator that is itself a binary operation is parenthesised | P, R; T `readability-math-missing-parentheses`, Q |
| char used as number | A `char` is a character: compared with a character literal or converted to `unsigned char` before arithmetic | R; Q |
| pragma | No `#pragma` | P, R; Q (text) |
| no include guard | Each header is one include guard: its `#ifndef` is the first line that is not a comment and its `#endif` the last line, so only the comments that open the file (the generation banner, the licence) stand outside it | P, R; Q (text) |
| non-fixed-width integer | An integer is one of `std::int8_t` to `std::uint64_t`, `std::size_t` or `std::ptrdiff_t`; never `int`, `unsigned`, `long` or `short` by name | P, R; T `google-runtime-int`, Q |
| discarded return value | A non-void call's value is used or cast to `void` with the reason beside it; `std::fprintf` and kin are not called at all | P, R; T `bugprone-unused-return-value`, Q |
| use after move | No object is read after it is moved from, a false finding included: the code is written so no move precedes a read | P, R; T `bugprone-use-after-move` |
| irregular for loop | A `for` loop has one counter, declared, tested and stepped in its head; an endless loop is `while (true)` | P, R; Q |
| literal without U | An integer literal in an unsigned context carries `U` (`UL`, `ULL` for wider) | P, R; Q |
| duplicate definition | One definition of each entity in a program: a unit several machines import is generated once (ADR 0174) and guarded by its identity, not by its path | P; Q |
| signedness or category change, implicit narrowing, signed bitwise operand | No implicit integral conversion that changes width or signedness: each narrow operand is cast to the type the operation is done in, the result is cast to its destination, and a bitwise operand is unsigned | P, R; F `-Wconversion -Wsign-conversion`, T `hicpp-signed-bitwise`, `cppcoreguidelines-narrowing-conversions`, Q |
| special member signature, special members incomplete, reference return not ref-qualified | A class declares all five special members or none, and a class that holds values only declares none (the rule of zero, below); an assignment operator and a member returning a reference to the object's state are `&`-qualified | P, R; T `cppcoreguidelines-special-member-functions`, Q |
| name hiding | No declaration hides another of an enclosing scope or class, a member of a nested class included | P, R; F `-Wshadow`, Q |
| c array | A fixed sequence is `std::array` | P, R; T `cppcoreguidelines-avoid-c-arrays` |
| static local | No variable of a function has static storage; a constant is a `constexpr` at namespace or class scope | P, R; Q |
| c-style cast | No C-style or functional cast | P, R; F `-Wold-style-cast`, T `cppcoreguidelines-pro-type-cstyle-cast` |
| cstdio, cstring, ctype, string-to-number and memory functions | None of `<cstdio>`, `<cstring>`, `<cctype>`, and no `atoi`, `strtod` or kin: SCE's own text routines replace them | R; T `portability-restrict-system-includes`, Q |
| if chain without else | An `if` ... `else if` chain ends in `else` | P, R; T `hicpp-multiway-paths-covered` (`WarnOnMissingElse`) |
| recursion | No function calls itself, directly or through others; a walk of a nested value is a loop over an explicit stack of bounded depth | R; T `misc-no-recursion` |
| function-like macro | No function-like macro; a build switch is an object-like macro tested by `#if` | P, R; T `cppcoreguidelines-macro-usage` |
| lambda without a parameter list, implicit lambda capture | A lambda writes `()` and names each capture | P, R; Q |
| base not initialized | A constructor names each base in its initializer list | P, R; Q |
| missing const | A member function that changes no member is `const` | P, R; T `readability-make-member-function-const` |
| include after code | No `#include` after a declaration; a file is never included into a class body: a policy's methods are written in its class body, so a machine is its header and its saved unit | P; Q (text) |
| linkage specification, global namespace declaration, global variable | Nothing is declared in the global namespace; no namespace-scope variable is mutable | P, R; T `cppcoreguidelines-avoid-non-const-global-variables`, Q |
| the rest of the measured classes (array-to-pointer decay, forwarding without `std::forward`, manual memory management, union, conversion to or from `bool`, comma operator, unused function, parameter or type, commented-out code, body not compound, uninitialised variable, range-for over a temporary, floating-point equality, member binary operator, raw `new` and `delete`, initializer-list constructor, implicit conversion member, block-scope declaration, assignment result used, dead store, invariant condition, mixed member access, smart pointer from a raw pointer) | Each is written out of the file it was found in | R; T `cppcoreguidelines-pro-bounds-array-to-pointer-decay`, `cppcoreguidelines-missing-std-forward`, `cppcoreguidelines-owning-memory`, `cppcoreguidelines-pro-type-union-access`, `readability-implicit-bool-conversion`, `bugprone-assignment-in-if-condition`, `misc-unused-parameters`, `readability-braces-around-statements`, `cppcoreguidelines-init-variables`, `google-explicit-constructor`, `clang-analyzer-deadcode.DeadStores`, `bugprone-branch-clone`, Q |

A finding the analyser makes on code that holds the rule (it read a move that does not happen, a definition that is
one) is first written away: the code is changed so the construct the analyser misreads is not there. Only a line no
rewrite can clear is reported back to the consumer with its file, its line and why.

**"All five or none" is read as the rule of zero.** A record, a payload and every other generated class that holds
values only declares no special member: it is copied, moved and destroyed as its members are, and a record stays an
aggregate, which the generated code and a host build by aggregate initialisation. The consumer's analyser counts the
members the compiler declares implicitly and reports such a class as declaring some of the five and not the others;
that count is the finding this reading answers (the special member signature and special members incomplete
findings). It is reported back to the consumer with this paragraph rather than written away: declaring all five would
make a record no aggregate (a class with a user-declared constructor is none from C++20 on), every site that builds one
by its members would change, and the class would hold the same values. A class that declares one special member, an
engine or a runtime type that owns a resource, declares all five.

### D2. What the rule set holds

- Every file the generator writes for a C++ statechart or a forge kind: a machine's `_sm.h`, which holds its
  policy's methods, and its saved unit (D3), each imported unit's header, and each generated test header
  (`*_test.h`), which a consumer's test build compiles with the rest.
- Every header under `sce/include/`, `backends/cpp/forge-runtime/include/` and `backends/c/runtime/include/` that
  any of those files includes, directly or through another (the third by the amendment of 2027-01-01). The closure is the compiler's (`-MM` of each generated file), not a list kept by
  hand, so a new include widens it in the same commit.
- Nothing else: an SCE source file a consumer never compiles (the interpreter, the CLI) is held by ADR 0059 alone.

### D3. A C++ machine's save API is a unit of its own, which a deployment that persists includes

Every C++ statechart writes `<stem>_sm_saved.h` beside `<stem>_sm.h`. A machine that has a save API (ADR 0045: one
whose tree a saved state can hold) declares its members in its own header and defines them in the saved unit, which
includes the machine's header, the saved unit of each child it starts and `saved/SavedEngine.h` with the saved-state
headers under it:

- the machine's `saveAt`, `save`, `judge`, `restoreAt` and `restore`, and its policy's `savedVariables` and its
  children's saving and resuming (`savedChildren`, `resumeChildren`, `judgeChild`, `invokeStarts`);
- `savedShape()` and the migrations it carries;
- the saved form of each record, enum, union and map the machine declares (`<Type>ToSaved`, `<Type>FromSaved`): the
  C++ target saves apart, as the C11 target does (`StaticTarget::saves_apart`).

The machine's own header names `SCE::Saved` only by declarations of the types its members take and return, so it
includes no `saved/` header and no JSON model. Two things it does use were held under `saved/` and are not saved
state: the session id (`_sessionid`, ADR 0045), which every session has whether or not it is saved, is
`SCE::SessionId` in `common/SessionId.h`; and the data a traced step says a delivery carried, which the JSON model
reads and writes again, is `core/TraceData.h`, which the header includes under the trace port's switch and whose
`saidData` its policy's `traceEventData` calls, so `core/TracePort.h` reads no JSON.

What the machine itself calls is never a saved-unit function, since an inline function a unit uses is defined in that
unit and a unit that runs the machine need not include the saved unit. With the trace port set (ADR 0156, D17), the
engine asks the policy's `traceDatamodel` for the variables after each step, written as a saved state writes them, so
under the port's switch the header defines `traceDatamodel`, `savedVariables` and the saved forms of the machine's
types and includes `saved/SavedValues.h`; the saved unit defines `savedVariables` and the saved forms only with the
port off. One template text renders `savedVariables` in both places, so the two definitions are one. A machine without a save API writes a saved unit that includes its
header and declares nothing, so a host includes the saved unit of every machine it saves, by one rule, and a build
plans the same two files for every machine.

A host that saves or restores includes `<stem>_sm_saved.h`; one that does neither does not, and compiles no
saved-state code unless it sets the trace port. A call of the save API without the unit is refused by the link, naming the
member, as a C11 deployment's is (ADR 0110, D2). The save API's names, its arguments and the state it writes do not
change; only where it is defined does. It is not a switch: both programs are built, the core alone by every test that
does not save and the core with its saved unit by every test that does.

A test component reads its module parameters with the saved readers (docs/SCE_TEST_PROFILE.md section 11.5); its
header includes the saved-value readers it uses and the saved forms of its types, as a C11 test component's does
(`reads_module_parameters` in the generator, which both targets ask).

### D4. A machine that runs no script engine reaches no `scripting/` header

A machine whose datamodel runs no engine names `SCE::IScriptEngine` by a declaration: `setScriptEngine` stays on
every machine, so a generic caller hands any machine an engine without detecting the member, and the caller that has
an engine includes its interface. The text a value is sent as by a `<param>` or a host-run `<invoke>` is
`SCE::ValueText::of` in `common/ValueText.h`, which `ScriptResultUtils::valueText` calls, so the one spelling
has one definition and a static machine reaches it without `scripting/`. In the same way the data of a done event
and of a `<send>`'s `<content>` made from values the machine holds is `SCE::DoneDataValues` in
`common/DoneDataValues.h`, the base of `DoneDataHelper`, which adds the evaluation through an engine; and
`NamelistHelper`, which reads locations through an engine, is included only by a machine that runs one.

### D5. The printer holds the rule set where it writes

The C++ printers (`sce-build/src/forge/generator/`, `forge/static_lowering.rs`, `forge/composed_lowering/cpp.rs`)
and the templates (`tools/codegen/templates/`) write the rule set's constructs and no other. Where a construct
depends on a type the generator knows (D1's operand casts, a literal's `U`, the type an integer is held in), the
generator writes it from the type, not from the text of the document. The rules the printer holds are tested where
they are printed, by the generator's own tests, so a lane that does not run the gate still holds them.

### D6. The gate holds every file of D2 to D1 on the three toolchains of ADR 0233

`scripts/gates/cpp-rule-set.sh`, mirrored by the workflow `cpp-rule-set.yml`, runs in the three images of ADR 0233
D3 (GCC 8.3 with libstdc++, GCC 9, clang with libc++) and does four things for the corpus:

1. **Generate.** The corpus is the C++ statecharts of `sce-build/tests/fixtures/static_datamodel/` whose scenarios
   the C++ lane replays, and the forge kinds they import. Each is generated with its saved unit.
2. **Compile.** Each generated file and each header of D2 is compiled alone, as ADR 0059's gate pairs a header with
   the flags of a unit that reaches it, at `-std=c++17 -Wall -Wextra -Wpedantic -Werror -Wconversion
   -Wsign-conversion -Wold-style-cast -Wshadow -Wcast-qual -Wundef`, and the clang image adds `-stdlib=libc++`. The
   header with its saved unit and without it are two subjects.
3. **Query.** In the clang image, clang-tidy runs the checks of D1 over every subject, and clang-query runs the
   construct queries for the classes no check names (a matcher per class, kept in
   `tools/cpp-rule-set/queries/`, each with a case that must match and one that must not, run first so a matcher
   that never matches cannot end in a quiet green). The text classes (a `#pragma`, a guard, an include after code)
   are read from the files.
4. **Count allocations.** Each corpus machine's scenario runs against a global `operator new` that counts the calls
   made after the machine is built. A count above zero fails and names the scenario step.

A finding fails the gate and names the file, the line, the class of D1 and the check that found it. Until the last
step of the order of work, the gate reads `tools/cpp-rule-set/baseline.tsv`, the findings still owed, by file and
class: a finding not in it fails, and a line of it no run finds fails too, so the baseline can only shrink. The last
step deletes it.

The gate does not duplicate ADR 0233's: that gate compiles and runs the link machines on the three toolchains at the
default warnings; this one holds the corpus to the rule set, on the same compilers.

### Amendment of 2026-12-26 to D6: three gates, an image of its own, and who holds which class

D6 is one script that runs in three images. It is three gates, since what each class needs to be judged is not alike: a
text class needs no compiler, a query needs its two cases and no corpus, and the rest needs the corpus generated and
each of its files compiled three times.

| Gate | What it judges | What it needs | When it is asked |
|---|---|---|---|
| `cpp-rule-set-text` | The text classes (a `#pragma`, a guard, an include after code) in every tracked header of D2 | Python | at a landing and at a submission |
| `cpp-rule-set-cases` | Each construct query and each clang-tidy check against the case it must match and the one it must not | the image | by hosted CI, after a landing |
| `cpp-rule-set` | Items 1 to 4 of D6 over the corpus | the image, the generator | by hosted CI, after a landing |

- **The image is the rule set's own**, `tools/ci-images/cpp-rule-set`, and one image holds the three toolchains of ADR
  0233 D3 where D6 says three: GCC 8.3 and GCC 9 with libstdc++, clang 19 with libc++, and clang-tidy and clang-query of
  clang's release. The gates' host image (ADR 0145, D4) holds the same compilers and neither reader. Its address is in
  the environment of every gate that runs in it, so two packages added there would have each of them judged anew. The
  image stands in a directory of its own and not beside the tool, since it is addressed by every file of its directory
  (ADR 0215) and the tool's baseline changes with each step.
- **The order they land in.** An image is published by the push that lands a gate which names it, and a judgment that
  finds none published builds it where it runs. So the first landing brings the image and `cpp-rule-set-cases`, declared
  `ci_only`: no landing asks for the image before it is published. It stays so once it is (amendment of 2026-12-28).
- **One table says which gate holds a class.** `tools/cpp-rule-set` names every class of D1 once, with its one gate and
  the flag, the check or the query that finds it. `cpp-rule-set-text` holds `baseline.tsv` to the text classes both
  ways, a finding it does not list and a line nothing finds, and `cpp-rule-set` holds it so to the rest. A line of a
  class the table does not name fails both gates, so no line stands that nobody reads. A line is a file, a class and
  how many, so a second finding beside one still owed fails as the first of its class does.
- **Which headers the text gate reads.** D2's closure is the compiler's over the generated files, and no generated
  statechart is tracked, so a gate that compiles nothing has neither. It reads what prints them: each header of D2's two
  directories that a template or a printer of the generator names, and what those include, whatever conditional the
  include stands under. That is no less than a compiler reaches in any one generated file, and it is no list kept by
  hand. On the tree of this amendment it is 172 of 318 headers, among them every one the consumer named. The C++ goldens
  of the forge kinds are read with them.
- **A header is guarded by the name its path gives it.** It is `SCE_CPP_` and the words of the path below the include
  directory (`core/AOTEventQueue.h` is `SCE_CPP_CORE_AOT_EVENT_QUEUE_H`), so no two are equal, and the text gate
  holds the name as it holds the guard. No guard the generator prints begins so. Those go on with a name a document
  chose, and a runtime header guarded by `SCE_FORGE_QUEUE_H` would be read as empty beside the header of a document
  named `queue`. A header the generator writes keeps the guard of its unit.
- **A template that prints C++ is read for a `#pragma`,** since no tracked file shows one a statechart prints. Two still
  printed `#pragma once`, the header of a link and the router of a mesh deployment, and the corpus reaches neither.
- **The text of a generated file is `cpp-rule-set`'s to read,** by the same reader, since the file exists only where the
  corpus is generated. No line of the baseline stands for one, so a finding there fails.
- **A chain of one logical operator is one operation.** `a && b && c` has one reading, so the missing-parentheses class
  asks parentheses of the terms between its operators and not of `a && b`, which the grammar makes an operand of the
  second. None of the consumer's 206 findings of the class is such an operand, on 30 lines that hold a chain. A chain of
  a bitwise operator is asked for them as D1 says.
- **What the corpus does not reach is counted, not assumed.** The consumer analysed two machines of its own, and the
  corpus is the machines of `sce-build/tests/fixtures/static_datamodel/`. When the first baseline is made, its classes
  are compared with the consumer's findings, by class and by SCE header, and the counts are written here. A class the
  consumer found in a header of D2 and the baseline does not hold is a query that does not see it or a machine the
  corpus lacks, and which of the two is said before the gate is called whole.
- **The corpus is the lane's own.** The gate configures the C++ test tree with the one family that replays the
  scenarios, runs its generation rules and reads what they wrote, so the corpus follows the lane and no list of machines
  is kept here. The build graph names those files, not the directory, since a kept tree also holds the header of a
  document that is gone.
- **A warning is read and is not made an error.** `-Werror` would end a file at its first finding, and the baseline
  counts them. A warning that finds a class of D1 is a finding of it; one that finds none (`-Wcast-qual`, `-Wundef`, the
  rest of `-Wall`) fails the gate, as `-Werror` would, and no baseline holds it.
- **clang-tidy and clang-query read the widest files.** A header stands whole in the syntax tree of a file that includes
  it, with what that machine makes of its templates, so the two read the generated files no other generated file
  includes, and report on every file of D2 those hold. Each file is still compiled alone, three times.
- **A finding is a line, and for an allocation a step.** Three compilers give one construct columns of their own. A
  scenario's line of the baseline is how many of its steps allocate, not how many allocations they make, which a
  standard library decides by the length of the text it holds in place.
- **What is counted is the machine's.** The count runs from the machine's start to its last step, while the replay is
  inside a call into it. The host's records of what it was asked are the test's, and building a machine, saving it and
  restoring it come before or beside its run. The suite is built once, with the image's own compiler.
- **Each check has its cases, as each query has.** clang-tidy ignores a name it does not know, so a misspelt check would
  find nothing for ever. Where a check says more than D1 asks (an object-like macro, a `switch` with no default), its
  message says which finding is the class's.
- **Commented-out code has no reader.** The three findings the consumer has of it are a signature quoted in prose, a
  file path and a list in parentheses, and a rule on how a comment line ends would find 92 lines of prose in SCE's
  headers. It is held by review, and those three are reported back as D1 says.

### Amendment of 2026-12-28 to D6: the first run is red, and its baseline is the next commit

`cpp-rule-set` runs on hosted CI alone and after a landing, and its baseline is written by a run and by nobody's hand.
So it lands before any baseline can exist. Its first run judges everything and fails: each finding is one no line owes.
It says so in words a reader of the lane sees, that nothing was compared and which commit is owed, and it keeps the
baseline it made beside what it found. That file is committed as it is, and the next run compares.

- **What the first run holds all the same** is all that no baseline takes away: that the corpus is generated and read,
  that each scenario replays and is counted, that the readers' own cases pass, and that no warning outside the table
  and no text class stands in a generated file. Each fails by its own line, before and after the baseline.
- **A finding is told at its line of the generated file.** An action of a generated file stands under a line directive
  that names its document, so every compiler and both of clang's readers tell what they find there by the document. The
  first run ended on such a place, and a warning at one was left out without a word. The gate reads a copy of the
  generated headers whose line directives are empty lines, and a finding at a file that is not there fails.
- **Considered.** *A run that reports and does not judge until the baseline is there.* It would be green over findings
  nobody has read, nothing would end that state, and a corpus that is not read at all would look the same. *A baseline
  that says nothing is owed*, as the file does today, is the red run without the sentence.
- **`cpp-rule-set-cases` stays with hosted CI.** The text of 2026-12-26 made it a landing's gate once its image was
  published. It takes some 20 seconds, by an estimate, but in an image no other gate of a landing uses, which each build
  machine would fetch and keep for a change of the tool or of a query. A landing asks what is fast on every machine it
  may run on (ADR 0196). What a wrong query costs is one more commit: `cpp-rule-set-cases.yml` runs on the push that
  brings it.

### Amendment of 2027-01-01 to D2: a header that is also C11

A C++ machine reads the one engine through the headers of the C11 runtime (`sce/engine/tables.h`, `engine.h` and the
procedures), and a machine with links or a byte pool reads the table of a link's instances and the lent view
(`sce/link_table.h`, `sce/lent_bytes.h` and what they include). D2 named the two C++ include directories, so none of
these was held, and a consumer that counts every header of its build found them. They are held as every other runtime
header is, by both gates: the directory is one of the include roots the text gate and the corpus gate read.

Such a header is one file that a C11 compiler and a C++ compiler each read. The rules are written for C++, so they
hold what the C++ compiler reads, and the C11 reading keeps what C11 needs. Where the two languages spell a thing
differently, the header spells it twice, under `__cplusplus`:

- **Names.** In C++ every declaration of the engine stands in `SCE::Engine`, with no language linkage and no name in
  the global namespace. C has no namespace and keeps its names.
- **Conversions.** A conversion is a function (`sce_u8`, `sce_u16`, `sce_u32`): in C++ a template of the type it
  converts from, which converts with `static_cast`; in C a `static inline` function. No cast stands in a shared line.
- **Constants and enumerations.** C keeps a macro, which a static initializer needs to be a constant expression. C++
  has the same name as an `inline constexpr` object or a scoped enumeration, or a macro whose expansion is a
  `static_cast`.
- **Rows.** The macros that write a row are C's alone and stand in `sce/engine/rows.h`, which C++ refuses with
  `#error`; C++ has `constexpr` functions of the same names, so the rows a generator prints read the same in both.
- **A file's parts.** A header that C++ reads in parts includes them above every declaration, and what the parts
  share is a header of its own (`procedures_shared.h`), so no include follows code.

What the C compiler alone reads is held by the C11 lane (its warnings, its goldens and its cases), not by this rule
set. No class is set aside for a header because it is C11:

- **Owed, not exempted.** The headers of links and of the byte pool (`link_table.h`, `slot_index.h`,
  `lent_bytes.h`, `text.h`, `mem.h`, `contract.h` and the `portability.h` they include) are held from this
  amendment and are not yet rewritten. The text gate's classes stand at zero in them; what the corpus gate finds
  there is a line of its baseline, and step 7 of the order of work rewrites one header at a time.
- **The guard's name.** A header of the C11 runtime keeps the guard name its C consumers have, not one of its path:
  D1 asks for one guard, and that is held.

## Order of work

1. This ADR.
2. D3 and D4: the saved unit, and no `saved/` and no `scripting/` header for a machine without a save API and an
   engine. Acceptance 1 is met here, by the runtime headers it names (`common/SessionId.h`, `core/TraceData.h`,
   `common/ValueText.h`, `common/DoneDataValues.h`), not deferred to the runtime steps (7).
3. D5 for the generated production files: the guard, the casts and suffixes, the parentheses, the final `else`, the
   names of nested members, `std::array`, no static local, the base initializers, `const`, and the policy's
   methods written in its class body, so a machine is its header and its saved unit. The special members are held
   by the rule of zero (D1).
4. D5 for the generated test headers. A C++ test-vector sidecar is a function template of
   `SCE::Generated::TestVectors` that hands each failed row to its caller's report and writes no text, so it holds the
   rule set as a production header does.
5. One definition of each unit several machines import: a statechart's generation names the units it imports as
   generated elsewhere (the statechart `--extern`, the open item of ADR 0174), so a deployment that generates its
   machines apart generates and defines each shared unit once. This closes the duplicate definition class. The
   C++ lane takes the mapping for a statechart (ADR 0174, the landing of 2026-12-17); every other lane's statechart
   refuses it by name.
6. The gate (D6) with its baseline.
7. One step per runtime header of D2, largest first by the consumer's count, each shrinking the baseline; the last
   deletes it. The first adds the fixed-capacity type of a bounded text, byte string and list, a runtime header and
   so an embed input, and in the same step the generator holds in it an event's payload, an algorithm's result and
   the lists the policy answers the engine with, which closes the dynamic allocation class in the generated files: the
   runtime first, the generator after. A generated construct that names a runtime header's API changes in the step of
   that header: the function-like macro `AOT_DEBUG` with `core/LogMacros.h`, whose macro it wraps, and the C array
   `HOST_INVOKE_IDS` with `static/StaticExecutionEngine.h`, which reads it as a pointer and a count.

Each step keeps behaviour: every existing test describes the same behaviour after it as before.

## Consequences

- A host that saves a C++ machine includes `<stem>_sm_saved.h`. That is a change a C++ consumer makes
  (docs/SCE_CODEC_CONSUMER_MIGRATION.md).
- A deployment that never saves compiles none of the saved-state headers and none of the JSON model under them, as a
  C11 deployment that does not persist links none of its saved unit.
- No C++ statechart writes `<stem>_sm.inl`: a build that lists the generated files by hand drops it
  (docs/SCE_CODEC_CONSUMER_MIGRATION.md).
- Generated C++ is longer where it casts and parenthesises; it computes the same values.
- A runtime header that held a recursive walk, a C library routine or a heap container is rewritten, one per step,
  each with the tests that held it.

## Acceptance

Fixed before any change:

1. A machine generated with no save API and no script engine, and its host that does not save, compile with no
   `saved/` and no `scripting/` header in the include closure (`-MM`).
2. A host that saves, includes the saved unit and runs every saved-state test of the C++ lane to the same result as
   before.
3. The consumer's re-measurement of each step's commit finds no finding of a class that step closes, in the files it
   names.
4. The gate of D6 passes with an empty baseline on the three toolchains.

## Alternatives considered

- **A generator option that leaves the save API out.** Two programs from one document, one of which no test builds
  unless the option is given; the unit a deployment does not include is never compiled in the first place (ADR 0110,
  D2).
- **A preprocessor switch around the save API.** The same two programs, chosen in the consumer's build, which ADR
  0110 D2 refuses for the same reason.
- **Suppress the findings in the consumer's analyser.** The consumer asked for none; a suppression is a claim no
  build checks.
- **Name the consumer's standard and test against its tool.** The tool is the consumer's and is not run here; the
  constructs are SCE's to state, and the open checks and queries hold them on every commit.
