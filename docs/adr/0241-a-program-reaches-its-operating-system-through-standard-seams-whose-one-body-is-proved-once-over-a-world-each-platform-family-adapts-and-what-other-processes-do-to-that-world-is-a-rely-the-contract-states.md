# ADR 0241 — A program reaches its operating system through standard seams whose one body is proved once over a world each platform family adapts, and what other processes do to that world is a rely the contract states

- Status: Accepted (2026-12-21) by the main session under the owner's standing rule for this line of records (the most
  long-term correct structure, textbook in its academic foundations, cost ignored), after three reviews the same day,
  each of whose changes is taken: an independent review of the first draft (section "Review"), SCE's verdict on the
  second, which accepted its basis and asked for eight changes (section "Verdict"), and SCE's review of the third
  (section "Second verdict").
- Date: 2026-12-21
- Requested by: a downstream consumer, a launcher that runs another interactive program under one of several
  configurations, supervises it, and starts it again under another when it ends on a limit. Its decisions are to be
  documents judged by TLA+, the rest seams that decide nothing (ADR 0156 D1). It runs on Linux and is to run on macOS
  and Windows without a second set of documents.
- Depends on: ADR 0212 order step 6 (the model of a call that takes or answers a value that may be absent, a byte
  string that may be absent among them, or a list: order step 0 here); ADR 0170 (D1, D2, D4, D5, D7, D8; "the frame
  is stated"; "a seam takes a value that may be absent and a list of a count"); ADR 0169 D10 and D11; ADR 0084;
  ADR 0197 D1 and order step 4; ADR 0214 D6 and its family of sessions; ADR 0178 D6; ADR 0238 D3.
- Amends, as the steps below land (each amended document gains an "Amended by: ADR 0241" line):
  - ADR 0170: a world-state field may be the environment's, under a rely condition with the guarantee derived from
    the operations (D3); an operation may be called by the world, and its completion raises an event (D4). Each
    reaches the four readers ADR 0170 names for the frame: the contract module, the harness's world, the simulated
    world and the services of the document's model;
  - ADR 0214 D6: a world a seam declares shareable, which the deployment shares among members, is one copy in the
    product (D9);
  - ADR 0197 order step 4: the history checker judges histories against any sequential specification module (D7).

## Context

### What the tree holds

- **One seam over the operating system.** `sce:std/clock/monotonic_clock.scxml`. Its body
  (`backends/c/runtime/seams/monotonic_clock.c`) is portable; only its world adapter
  (`backends/c/runtime/posix/clock.c`) is POSIX. No Windows world adapter exists.
- **The other standard seams** are `credential`, `identity`, `password`, `cose_verify`, `mac`,
  `random_source`, `generation`, `link_tx` and `link_lend`. None starts a process, reads a file a person edits, or
  reads a key. A key-value store (`kv_get`, `kv_put_if`, `kv_delete`, `kv_next_key`), a journal and HTTP are host
  features with request and result records, not seams.
- **A desktop program built on SCE writes these by hand**, and the judge lists each as a premise (ADR 0238 D3).
- **The types of a seam** (docs/SCE_SEAMS.md section 2.2): a handle stands only as a world call's parameter or result;
  a record only as an operation's result; `optional<T>` and `list<T>[N]` are admitted, and the model of a call that
  takes or answers either is refused (ADR 0212 order step 6).
- **No construct states interference.** A world-state field outside an operation's frame keeps its value (ADR 0170,
  "the frame is stated"), and a contract module has no action of the environment.
- **Nothing the world does reaches a seam's contract.** Every operation is called by a machine; what the platform
  reports by itself (a child's end, a key) has no form a harness proves.
- **The turn's instant is monotonic.** `_x.now_ms` (ADR 0172) is measured from the origin of the clock a machine
  runs on, not a calendar time.

### What a consumer needs of its platform

| Need | Linux | macOS | Windows |
|---|---|---|---|
| start an interactive child, learn that it ended or stopped | `posix_spawn`, a pidfd, `waitid` | `posix_spawn`, kqueue `EVFILT_PROC` | `CreateProcessW` into a Job Object |
| ask a child to end, end it | `kill` on its process group | the same | `CTRL_BREAK_EVENT` to its group, `TerminateJobObject` |
| tell whether another process is alive and the same | `/proc/<pid>/stat` start time, the boot id | `proc_pidinfo` `pbi_start_tvsec` | `OpenProcess`, `GetProcessTimes` |
| read and replace a record other instances also replace | OFD locks, `fsync`, `rename` | `flock`, `F_FULLFSYNC`, `rename` | `LockFileEx`, `FlushFileBuffers`, `MoveFileExW` |
| read a file another program writes, of any size | `pread` | `pread` | `ReadFile` with an offset |
| list a directory | `readdir` | `readdir` | `FindFirstFileW` |
| make one path stand for another | `symlink` | `symlink` | a symbolic link (a privilege or developer mode), a hard link |
| read keys one at a time, learn of a resize | `termios`, `SIGWINCH` | the same | `ENABLE_VIRTUAL_TERMINAL_INPUT`, `WINDOW_BUFFER_SIZE_EVENT` |
| learn that it is asked to end | `SIGHUP`, `SIGTERM` | the same | `CTRL_CLOSE_EVENT`, `CTRL_BREAK_EVENT` |
| the calendar time | `clock_gettime(CLOCK_REALTIME)` | the same | `GetSystemTimePreciseAsFileTime` |
| the memory available | `/proc/meminfo` | `host_statistics64` | `GlobalMemoryStatusEx` |

Reading the environment another process started with (Windows has no supported interface) and replacing the process
image (`exec`; Windows has none) have no form on every family, and no seam gives them.

## What the textbooks say

- **Information hiding.** Parnas (CACM 1972): the platform family is a decision likely to change.
- **Abstraction function and representation invariant.** Hoare (Acta Informatica 1972); Liskov and Guttag (2000),
  chapter 5: the harness of ADR 0170 D4 proves that a body's steps map to its contract's.
- **Rely and guarantee.** Jones (TOPLAS 1983); Xu, de Roever and He (FAC 1997): a component that shares state is
  specified by a rely condition, a reflexive and transitive relation every step of its environment keeps, and a
  guarantee its own steps keep; composition discharges each rely by the others' guarantees.
- **Input actions.** Lynch and Tuttle, "An Introduction to Input/Output Automata" (CWI Quarterly 1989): what the
  environment does to a component is an input action of the component, always enabled, and its effect is part of the
  component's specification. What the platform reports is that, an operation the world calls.
- **Optimistic concurrency.** Kung and Robinson, "On Optimistic Methods for Concurrency Control" (TODS 1981):
  a writer reads a version, decides, and writes only if the version is unchanged; nothing is held between the read
  and the write. Herlihy, "Wait-Free Synchronization" (TOPLAS 1991): compare-and-swap is universal.
- **Crash consistency.** Pillai et al., "All File Systems Are Not Created Equal" (OSDI 2014), and its tool ALICE,
  which explores the states a crash can leave: a replaced file survives a crash only with a flush of the new file
  before the rename and of the directory after it.
- **Process identity.** Stevens and Rago, *APUE*, 3rd ed., section 8.2: a pid is reused.
- **Job control.** POSIX.1-2024, XBD 11.1.4 and XSH `tcsetpgrp`; the GNU C Library manual, "Implementing a Job
  Control Shell": a shell puts each job in a process group of its own, gives the terminal to the job in the
  foreground, ignores `SIGTTOU` to take it back, and learns of a stopped job from `waitpid`.
- **Data independence.** Wolper (POPL 1986): a program that only holds, compares and hands on a value behaves the
  same whatever the value, so one name stands for all.
- **Signal safety.** POSIX.1-2024, XSH 2.4.3: a handler calls only async-signal-safe functions.

## Decision

### D0. The model holds a value that may be absent and a list before any of these seams lands

ADR 0212 order step 6 (the model of a call that takes or answers `optional<T>`, an `optional<bytes[N]>` among them,
or `list<T>[N]`) is order step 0 of this record. With it goes the refusal at a call site of a byte string that may
be absent, in either direction (ADR 0170, "Amended 2026-12-08: a seam takes a value that may be absent and a list of
a count", item 7), which that step lifts too. The seams use both types where they are the truth (a record that
may not exist, the arguments of a program), and nothing stands in for either.

### D1. One body per seam, generic over its world; one world adapter per platform family

Each seam is one Rust body over `W: <Seam>World` (ADR 0170 D2), with no `cfg`, proved once by its harness. Below
it stands one world adapter per family (Linux, macOS, Windows), the trusted code of ADR 0170 D7, listed with the
platform calls it makes. One body is one per lane, and this record has one lane (D11).

### D2. Nine standard seams under `sce:std/os/`, each instance holding one thing, and the host's clock as a seam

One state, one seam (docs/SCE_SEAMS.md section 1). An instance holds one child, one open file, one listing or one
terminal mode; a program that needs two makes two instances. A handle of the world stays in the body's fields.

| Seam | Abstract state | Operations a machine calls | Operations the world calls (D4) |
|---|---|---|---|
| `process` | `running`, `stopped`, the child's identity | `start(program, arguments, environment, directory)`, `ask_to_end(how)`, `end()`, `foreground()`, `stop_self()` | `ended(code, signal)`, `stopped()`, `continued()` |
| `process_identity` | none | `own()`, `of(pid)`, `state(pid, start, boot)`, `parent(pid, start, boot)` | none |
| `store` | none (D3) | `get(name)`, `put_if(name, bytes, version)`, `delete_if(name, version)`, `next_name(after)` | none |
| `file` | `open`, `writing` | `open(path)`, `read_at(offset)`, `close()`, `create(path)`, `append(bytes)`, `commit()`, `stat(path)`, `copy(from, to)`, `make_directory(path)` | none |
| `listing` | `open` | `open(directory)`, `next()`, `close()` | none |
| `alias` | none | `make(target, name)`, `resolve(name)` | none |
| `terminal` | `raw` | `raw_enter()`, `raw_leave()`, `size()`, `write(bytes)`, `identity()` | `input(bytes)`, `resized()` |
| `own_process` | none | `argument(index)`, `environment(name)`, `directory()` | `end_requested(how)` |
| `host_resources` | none | `memory_available()`, `processors()` | none |

- An identity crosses a call as three scalars (`pid: uint32`, `start: uint64`, `boot: string[36]`). `of` and
  `parent` answer a record of the three.
- `process.start` takes `arguments` and `environment` as `list<string[N]>[M]`, the second of `NAME=value` texts.
  The search of `PATH` is an algorithm of `sce:std/os/` whose each step asks `file.stat`; the quoting of a Windows
  command line is the adapter's, by the Microsoft C runtime's documented rule, and a premise.
- `file.read_at(offset)` answers at most a constant number of bytes, `bytes[N]`, empty at the end; a file of any size
  is read by a machine's loop of calls, each of which the harness unwinds to a constant bound (ADR 0170 D5 clause 2).
  `create`, `append` and `commit` write a file whole the same way, `commit` making it the file at its path with
  the flushes of D7. `copy` is one world call, and no byte of it crosses the seam.
- `store.get` and `listing.next` answer `optional<...>` (D0).
- **The calendar time is the host feature `sce-host-clock-now`**, whose result already carries it (`utc_ms`). No
  second contract is written for the same reading: the feature gains its standard seam, `sce:std/host/clock_now`, as
  docs/SCE_SEAMS.md section 3.6 gives the seven host features theirs, with one operation that answers its result
  record. Its contract states that two readings may go back (a clock set by a person or by NTP), so a document that
  compares calendar times is judged with a clock that goes back. A document that needs order uses `monotonic_clock`
  or `_x.now_ms`. The world adapters of D1 give its world on each family.
- A name a platform holds that is no UTF-8 text (an unpaired surrogate on Windows, bytes that are no UTF-8 on POSIX)
  is the declared refusal `not_unicode` of every operation that takes or answers one.

### D3. A world-state field may be the environment's, under a rely condition; the guarantee is derived

ADR 0170 gains `<sce:rely field="..." cond="..."/>` in a seam's world. Its condition is a relation over the old and
new values of the fields of that world that have a `<sce:rely>`: one rely may read another such field, as the
store's `content` reads its `version`. The environment's step is the conjunction of every rely of the world, taken
at once: before every operation those fields may take any values that keep all of them.

- **The judge checks the conjunction is reflexive and transitive** (a stutter of the environment is admitted, and
  two steps of it are one), and refuses one that is not (`formal/seam-rely-not-closed`, with a pair of states that
  breaks it). It is judged by Apalache over the fields' whole types, not by enumeration, since a `uint64` field has
  no enumeration; where the solver gives no answer within the bound ADR 0221 declares for Z3's work, the verdict is
  "holds within" the exploration's values, with that bound named. So a havoc constrained by the relation is the
  environment's every behaviour, not one step.
- **The guarantee is derived, not written.** It is the union, over the seam's operations, of the relation each
  operation's frame and postconditions state over the shared fields. The judge writes it into the contract module as
  `Guarantee`, where a product reads it (D9).
- **The four readers.** The contract module gains an action `Rely` of the environment; the harness's world havocs
  the field under the relation before each world call; the simulated world chooses a step of the relation from its
  seed; the document's model gives the services of a machine's model the same action.

The store states its sharing so, as the host's key-value store states its put (`kv_put_if`, with the version a key
must still have, `0` for one that must be absent):

- `version` and `content` of the name a call names have `<sce:rely field="version" cond="version >= old(version)"/>`
  and `<sce:rely field="content" cond="version === old(version) ==> content === old(content)"/>`: another process
  may write the record, and every write moves its version.
- **A name's version never goes back, across a delete too.** `delete_if` removes the record and keeps its version,
  in a counter of the store that outlives the record (the adapter keeps it beside the store's lock), so a `put_if`
  after a delete answers a version above every one the name had and no reader that holds an old version can write
  over a record that was deleted and made again (the ABA problem). The rely above states it, and a body that reuses a
  version breaks the contract.
- `put_if(name, bytes, version)` answers `written` with the new version, `conflict`, or `busy`; `delete_if` the
  same; `get` answers the record or `busy`. `busy` is the declared failure of a world call that could not take the
  store's lock within the constant bound the adapter waits, or that the platform refused for sharing (D7). A lock left
  by a process that crashed is the platform's to release (D7), and no world call waits on it past that bound.
  The comparison of the versions is inside one world call, which is no branch of the body (ADR 0170 D5 clause 3 reads
  the body's branches), as ADR 0212's `claim` checks a flow inside one. The atomicity of that world call is the
  adapter's premise (D7). A document reads with `get`, decides, writes with `put_if`, and on `conflict` reads
  again: the decision is the document's, and nothing is held between its steps (Kung and Robinson 1981).
- A store's names stand for one by data independence (Wolper 1986), so the contract and a product are judged over one
  name, and the verdict says so as a bound.
- `store` follows the shape of the host's key-value features (a read, a write that names the version the record must
  still have, a listing by name), and differs from them where they differ from each other's needs: the host has an
  unconditional `kv_delete`, its `kv_next_key` takes a prefix, and its version is a `string[20]` of digits, where
  the store deletes only under a version, lists every name, and holds its version as a `uint64`. A document's way of
  deciding is the same over either.

### D4. An operation may be called by the world, and its completion raises an event

ADR 0170 gains `caller="world"` on `<sce:operation>`, with `<sce:raises event="..." schema="..."/>` inside it. Such
an operation is an input action (Lynch and Tuttle 1989): it has its `require`, `modifies` and `ensure` like any
operation, and the harness proves its body against them.

- **It runs on the engine's thread, never on the adapter's.** When the platform reports, the adapter posts the call
  through the door of ADR 0084, to the session the seam instance was opened for. The engine takes it from its inbox
  in its own turn, runs the body's operation there, and raises the event, with the operation's result as its data.
  So one context, the engine's, calls every operation of the body, and the body is no shared seam (ADR 0170 D5
  clause 5). The generated entry goes through the door and the body, never around them.
- **Its `require` is an assumption about the environment** (Abadi and Lamport 1995), not a precondition a caller
  keeps: an input action is always enabled in the automaton, and the `require` names the inputs the contract is
  stated for.

- `process.ended` requires `running`, sets `running` and `stopped` false, and raises `os.process.ended`.
  `stopped` and `continued` raise `os.process.stopped` and `os.process.continued`. `terminal.input` raises
  `os.terminal.input` (decoding a key is a codec), `terminal.resized` `os.terminal.resized`,
  `own_process.end_requested` `os.end_requested` (`hangup` or `terminate`).
- That the environment keeps that assumption is a premise of the adapter, listed by the judge (ADR 0238 D3). The
  engine checks the `require` as a checked caller does (ADR 0170 D8) before it runs the operation, and a call that
  breaks it is reported to the contract observer and raises nothing.
- Each adapter learns of the platform's reports on a thread of its own, which only posts to the door: Linux a pidfd
  and `signalfd`, macOS `kqueue` (`EVFILT_PROC`, `EVFILT_SIGNAL`), Windows a wait on the process handle and the
  console control handler, which runs on a thread the system makes. On Windows `CTRL_CLOSE_EVENT` ends the process
  a few seconds after the handler is called; that bound is a premise the judge lists.
- A family that never reports an event never calls its operation, and the contract admits that: `stopped` is never
  called on Windows. A document that handles `os.process.stopped` is judged with it and without it. No grammar names a
  platform.

### D5. A child is a job of a job-control shell

The `process` seam follows the rules of a job-control shell, on every family that has job control:

- `start` puts the child in a process group of its own and makes that group the terminal's foreground group. The
  program ignores `SIGTTOU`, so it can take the terminal back while in the background. The terminal's interrupt and
  quit go to the foreground group, the child's, and not to the program.
- When the child stops (`waitid` with `WSTOPPED`), the adapter calls `stopped()`; the program takes the terminal
  back. The document decides what follows: `stop_self()` stops the program with `SIGTSTP` so its own shell sees
  the job stop, and when the program is continued the adapter calls `continued()`, after which `foreground()`
  gives the terminal to the child's group again and continues it with `SIGCONT`.
- When the child ends, the adapter calls `ended(code, signal)`, and the program takes the terminal back.
- `ask_to_end(how)` sends `SIGHUP` or `SIGTERM` to the child's group, `end()` `SIGKILL`; the time between is a
  timer of the document.
- On Windows, which has no job control, the child is created in a new console process group inside a Job Object
  created with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`, the process created suspended and resumed after it is assigned.
  The program ignores `CTRL_C_EVENT` while the child runs, since the console delivers it to every process attached.
  `ask_to_end` sends `CTRL_BREAK_EVENT` to the group, `end()` calls `TerminateJobObject`. `stopped` and
  `continued` are never called.
- A child outlives the program on POSIX unless the program ends it. The contract states that, the weaker of the two,
  and a document that must not leave a child ends it on `os.end_requested`.

### D6. A process is named by its pid, its start and its boot

- `state(pid, start, boot)` answers `alive`, `ended` or `unknown` (`OpenProcess` refused, `/proc` unreadable). A
  zombie is `ended`. Two identities the seam answered are equal only if they name one process.
- Linux: field 22 of `/proc/<pid>/stat`, read after the last `)`, and `/proc/sys/kernel/random/boot_id`. macOS:
  `pbi_start_tvsec` and `pbi_start_tvusec` of `proc_pidinfo(PROC_PIDTBSDINFO)`, and `kern.bootsessionuuid`, which
  does not move when the clock is set as `kern.boottime` does. Windows: the creation time of `GetProcessTimes`, and
  the kernel's boot counter `BootId` (`HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Memory
  Management\PrefetchParameters`), which counts boots and is not derived from a clock. It is not documented by
  Microsoft, so its stability is a premise the judge lists; a boot time computed from the tick count is not used, as
  it moves with every reading.
- `parent` answers the parent the platform recorded, which may not be the parent any more.
- The program's own child is named exactly by its `process` instance (a pidfd, a process handle), never by `state`.

### D7. What the world calls keep is a premise of each adapter, named and tested

| Premise | Linux | macOS | Windows |
|---|---|---|---|
| `put_if` compares and writes in one step | an OFD lock (`F_OFD_SETLK`) on the store's lock file across the comparison and the write | `flock` | `LockFileEx` |
| a lock ends with the process that held it | at the last close | at the last close | at the handle's close or the process's end, at a time the documentation does not bound |
| a write leaves the record or the file whole, old or new, after a crash | temporary file, `fsync`, `rename`, `fsync` of the directory | the same with `F_FULLFSYNC` | temporary file, `FlushFileBuffers`, `MoveFileExW` with `MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH` |
| `get` sees a record whole | `rename` is atomic for the name | the same | `MoveFileExW` on one volume; a reader that opened the file without `FILE_SHARE_DELETE` makes the rename fail, which `put_if` answers `busy` |
| a name's version outlives its record | the counter file beside the lock, written under it | the same | the same |
| the adapter calls a world operation only where its `require` holds | D4 | D4 | D4 |

The store's temporary and lock files carry a reserved suffix that `next_name` never answers. Whether a listing sees a
name added or removed while it runs is unspecified (POSIX `readdir`), and the contract says so.

These stay premises, each with test evidence, and are never verdicts:

- **Atomicity of `put_if`** is tested by the history checker of ADR 0197 order step 4, generalised to judge a
  history against any sequential specification module, and given the store's world specification, written for it:
  processes run random `get`, `put_if` and `delete_if` on one name, and the history must be linearizable to it.
- **A record whole after a crash** is not a property of a history. It is tested by exploring the states a crash can
  leave after each write, as ALICE does (Pillai et al. 2014), on each family's file systems named by the test.

### D8. The terminal's raw mode is the seam's state, restored by every end the program's code sees

`raw_enter` saves the mode in a field of the body and sets `raw`; `raw_leave` restores it. A program ended by
`SIGKILL`, `abort` or a signal left at its default action runs no code, so the terminal is restored only on the
ends the program sees, `os.end_requested` among them. The judge lists that as a premise.

### D9. A world a seam declares shareable is one copy in the product of the members the deployment names

- **The seam declares that its world may be shared**, as ADR 0197 D1 has a seam declare the contexts its contract
  admits: `<sce:world shareable="true">`, admitted only where every field another instance could change has a
  `<sce:rely>` (`validation/seam-world-shareable`).
- **The deployment says where it is shared**: `seams.<name>.world.shared_by: [<member>, ...]` names the members whose
  instances run over one world (one store directory, one terminal). The name is the deployment's, as a placement is.
- **In the product** (ADR 0214 D6), members that share a world are composed over one copy of its fields, and each
  member's every step is checked, as an action property, to keep every other member's rely (Jones 1983). A record is
  judged over one name (D3, data independence).
- **Any number of instances** is ADR 0214's family of sessions over the shared world, written anew for it.

This is not a shared seam of ADR 0197: each member holds its own seam instance, called from one context, and what is
shared is the world below the seams.

### D10. What a consumer does not do, and how the build holds it

A consumer calls no platform function for these states outside the adapters, and reads no store's files directly.
ADR 0238 holds the first: a seam reaches a machine only through its generated interface, and ADR 0169 D14's checker
admits no hand-written code beside the declared bodies. The second is a premise of D7.

### D11. One lane, Rust

The seams are generated for Rust alone, by the owner's decision of 2026-12-21 ("구현은 rust only로", the
implementation in Rust only). Every other lane refuses the documents by name, as ADR 0212 D10 refuses the lanes it
does not generate; a lane is added by a record of its own when a consumer needs it.

### D12. Diagnostics

Each lands with its fixture in SCE_ERROR_CONTRACT.md section 5.1 and in the appendix of docs/SCE_ACCEPTED_SUBSET.md:

- `validation/seam-rely`: a `<sce:rely>` that names no world-state field, names one twice, or whose condition
  reads anything but the fields of its world that have a `<sce:rely>` and their `old` values;
- `formal/seam-rely-not-closed`: the conjunction of a world's relies is not reflexive or not transitive (D3);
- `validation/seam-world-operation`: an operation with `caller="world"` that has a result a machine would read, or
  no `<sce:raises>`, or a `<sce:raises>` on an operation a machine calls (D4);
- `validation/seam-world-shareable`: a `<sce:world shareable="true">` with a field another instance could change
  and no `<sce:rely>` for it (D9);
- `seam/world-not-shareable` (stage `generate`, where the deployment is read, as ADR 0197 D1's `seam/not-shared`):
  a deployment's `seams.<name>.world.shared_by` on a seam whose world is not declared shareable;
- `seam/world-member-unknown` (the same stage): a `shared_by` that names no member of the deployment, or one member
  twice.

## Consequences

- A program's documents are judged once, and each body is proved once. The families differ in their adapters, which
  are the trusted base and are named.
- A consumer that uses only these seams writes no seam body.
- Interference is stated and closed under the environment's steps, so a model no longer concludes that a shared file
  keeps its value between two calls, and a product discharges each member's rely by the others' guarantees.
- What the platform reports by itself is an operation with a contract, proved like any other, and reaches a machine
  as an event only through the body.

## Alternatives rejected

- **A body per family under `cfg`.** It contradicts ADR 0170 D2 and proves the same decisions three times.
- **A lock held across the document's steps.** It is correct, but a process that stalls holding it stops every
  other, and the lock's state would be a seam's state the document must release on every path. A version compared in
  one world call holds nothing between steps, and matches the host's key-value store.
- **The adapter posting events straight through the door, with an assumption over the seam's state.** The body's
  state would change without a step of the body, so the harness's induction over the abstraction would not hold,
  and `<sce:assume>` is an element of a properties document, not of a seam.
- **A file read whole by one operation.** Its loop has no constant bound, so the harness cannot unwind it.
- **The rules of `system()` for the child.** They suit a command run to completion; an interactive child that the
  person may stop needs a job-control shell's.
- **A `platform` attribute on `<sce:import>`.** `<sce:import>` already takes `requires` (ADR 0057), and no
  exploration has a platform constant. A behaviour one family lacks is an operation the world never calls.
- **A POSIX layer on Windows** (Cygwin, MSYS2). The premises of D7 would rest on its emulation.
- **`std::process::Command` and `std::fs` as bodies.** They search `PATH`, quote Windows arguments and choose a
  shell for a batch file: decisions no harness reads.
- **`_x.now_ms` for calendar time.** It is monotonic from a clock's origin (ADR 0172), not the calendar.
- **A `wall_clock` seam of its own.** It would set a second contract over the reading `sce-host-clock-now` already
  gives (`utc_ms`); the feature's standard seam is that contract.

## Order of work

Each step lands with a test that fails without it. The order is SCE's (its verdict of 2026-12-21).

0. ADR 0212 order step 6 (SCE).
1. This record lands after SCE's review.
2. ADR 0170's `<sce:rely>` with the derived guarantee (D3) and the world's operations with `<sce:raises>` (D4),
   reaching the four readers, with the diagnostics of D12, each with a fixture, a golden record and the mutants that
   show it judges.
3. The documents of D2, their records and enumerations, the `PATH` algorithm, `sce:std/host/clock_now`, the bodies
   and their harnesses (SCE);
   the Linux adapters (the consumer may draft them); the premises of D4 to D8 in the judge's list.
4. The simulated worlds (ADR 0178 D6), and a worked example under the simulation host: a supervisor that starts a
   child, learns of its end and of its stop, asks it to end and starts it again.
5. ADR 0214 D6's shared world (D9), with a product of two members of the example over one store.
6. The generalised history checker and the store's world specification, and the crash-state exploration of D7.
7. The macOS and Windows adapters, and a Windows build machine in `bx.toml` for the lane.

## Open questions

1. **The terminal's identity.** POSIX gives a device name and the time it was given to its terminal; Windows
   Terminal gives `WT_SESSION` and a bare console gives nothing stable. `identity()` answers `optional`.
2. **Hard links on Windows for an alias of a file.** A writer that replaces the file by rename breaks the link.

## Review

An independent review of the first draft found it could not land; each amendment was taken in the second: identities
as scalars, a listing and a mode as the seam's state; no record standing in for an absent value; no map in an
abstract state; a construct for interference; one body over its world; the platform's events named; termination by
group; the identity sources; the store's premises; the terminal's restoration; non-UTF-8 names; the tree's standard
seams; the citations; what a consumer must not do.

## Verdict

SCE judged the second draft (2026-12-21, at `16a920d`): its basis accepted, eight changes asked before it lands,
each taken here:

- (a) events posted around the body broke the harness's induction: D4, operations the world calls;
- (b) `<sce:assume>` belongs to a properties document: D4, the adapter's premise;
- (c) the rely had no guarantee and no check of closure: D3;
- (d) the reason given against compare-and-replace was wrong: D3 takes it, the comparison inside one world call;
- (e) an absent byte string does not cross a call yet: D0;
- (f) a whole-file read cannot be unwound: D2, `read_at` and a written file in parts;
- (g) `system()` and job control were mixed: D5, job control;
- (h) ADR 0212 D10 was cited as a precedent of Rust alone: D11.

And: the diagnostics in the error contract and the accepted subset (D12); no overlap with ADR 0197 (D9's last
paragraph); a wall-clock seam, and the memory moved to `host_resources` (D2); a world declared shareable and shared
by the deployment, one name by data independence, the rely kept as an action property, the family of sessions (D9);
the history checker generalised, and a crash tested by exploring its states (D7).

## Second verdict

SCE reviewed the third draft (2026-12-21, at `16a920d`): three changes block it, three more go in the same edit,
after which it is accepted. Each is taken here:

- the world's operations ran on the adapter's thread, so two contexts called one body: D4, posted through the door
  and run on the engine's thread;
- the content's rely read the version, which D12 refused, and was transitive only with the version's: D3, relies
  that read each other's fields and a closure judged over their conjunction, with a name's version kept across a
  delete and `busy` a declared failure;
- a wall clock duplicated `sce-host-clock-now`: D2, the feature's standard seam;
- the boot identifiers: D6;
- the `require` of an input action is an assumption about the environment: D4;
- the call site's refusal of an absent byte string is lifted with the model's: D0.

And: the closure judged by Apalache over whole types, or bounded and named (D3); the refusals of a deployment's
`shared_by` (D12); the store follows the shape of the host's key-value features rather than their contract (D3).

## Sources

- D. L. Parnas, "On the Criteria To Be Used in Decomposing Systems into Modules", CACM 15(12), 1972.
- C. A. R. Hoare, "Proof of Correctness of Data Representations", Acta Informatica 1(4), 1972.
- B. Liskov and J. Guttag, *Program Development in Java*, Addison-Wesley, 2000.
- C. B. Jones, "Tentative Steps Toward a Development Method for Interfering Programs", TOPLAS 5(4), 1983.
- Q. Xu, W.-P. de Roever and J. He, "The Rely-Guarantee Method for Verifying Shared Variable Concurrent Programs",
  Formal Aspects of Computing 9(2), 1997.
- N. A. Lynch and M. R. Tuttle, "An Introduction to Input/Output Automata", CWI Quarterly 2(3), 1989.
- H. T. Kung and J. T. Robinson, "On Optimistic Methods for Concurrency Control", TODS 6(2), 1981.
- M. Herlihy, "Wait-Free Synchronization", TOPLAS 13(1), 1991.
- M. P. Herlihy and J. M. Wing, "Linearizability: A Correctness Condition for Concurrent Objects", TOPLAS 12(3), 1990.
- T. S. Pillai et al., "All File Systems Are Not Created Equal: On the Complexity of Crafting Crash-Consistent
  Applications", OSDI 2014.
- P. Wolper, "Expressing Interesting Properties of Programs in Propositional Temporal Logic", POPL 1986.
- W. R. Stevens and S. A. Rago, *Advanced Programming in the UNIX Environment*, 3rd ed., 2013.
- The GNU C Library Reference Manual, "Implementing a Job Control Shell".
- IEEE Std 1003.1-2024 (POSIX.1).
- Microsoft, Win32 API documentation: Processes and Threads, Job Objects, File Management, Console.
