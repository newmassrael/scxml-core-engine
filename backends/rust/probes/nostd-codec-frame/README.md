# nostd-codec-frame

The stack frame of a codec's lent `decode_into`, and of a reply's encode from a value and from a byte string its
sender walks, on `thumbv7em-none-eabihf`, read on a stable toolchain.

`scripts/codec_frame_probe.sh` stages the committed goldens of four codecs and every module they reach (the codecs
they hold, the set's shared bodies and the codecs those read) from `tests/forge/expected/` into `src/`, declares them
in `src/staged_modules.rs`, builds this staticlib at a bare-metal client's profile (`opt-level = "s"`,
`lto`), disassembles it, and reads each entry point's frame from its prologue with
`tools/mcu_stack/worst_case_stack.py`. It prints, for each entry point, its own frame, the worst-case stack below
it and each frame on that chain, and refuses a frame that is not shorter than one inline list of the codec. The
length of a list is this crate's number: `SCE_CODEC_FRAME_<SHAPE>_LIST` is a symbol that many bytes long, read with
`nm --print-size`.

| entry point | codec | shape |
|---|---|---|
| `sce_codec_frame_chain_decode_into` | `codec_chain_has_envelope` | a chain whose kinds decide the arm (docs/adr/0065 §6 R6b) |
| `sce_codec_frame_placed_decode_into` | `codec_chain_has_marker` | a bare entry's chain placed at its kind (R6a) |
| `sce_codec_frame_paired_decode_into` | `codec_repeat_unconditional_count` | two lists of one count (R5) |
| `sce_codec_frame_reply_decode_into` | `codec_zenoh_response` | a lent reply decode: a variant whose arm holds a body with a chain and a variant |
| `sce_codec_frame_reply_encode` | `codec_zenoh_response` | the encode of that value, read by reference into a `SliceSink` |
| `sce_codec_frame_reply_walked_encode` | `codec_zenoh_ext_entry` | the encode of an extension entry of a reply whose byte body its sender walks (`FrameRun::walked` over a chain of chunks, docs/adr/0204), by the byte-body arm's own entry into a `SliceSink` |
| `sce_codec_frame_maybe_fill` | `codec_zenoh_response` | an empty gated chain of one entry or more installed where none is held (`Maybe::get_or_insert_with(Unfilled::unfilled)`), as a read installs one before it fills it |
| `sce_codec_frame_maybe_insert` | `codec_zenoh_response` | a gated list replaced by an empty one (`Maybe::insert`), as a projection writes one |
| `sce_codec_frame_maybe_set` | `codec_zenoh_response` | the same through `Maybe::set` |

The three group shapes decode at `Lent<'static>`, whose lists are `Inline` at the bound each document states. A
response's chains have no bound in the protocol, so `Inline` holds none, and the reply is decoded and encoded at
`Lent<'static, Kit>`: `Kit` is this crate's deployment, which holds each of the three extension chains it reaches
(the response's, a reply's and an error's) inline at 16 entries. The reply's arm holds a list as long as the
response's own, so a frame that holds the arm or the whole value is refused by `SCE_CODEC_FRAME_REPLY_LIST`. The
value is the caller's in both reply entry points, behind a pointer, so the frames hold only what the code keeps
(docs/adr/0077 §7, note of 2026-11-05).

An encode writes a byte string from a run its sender may walk, through a `&dyn RunWalk`, a call the disassembly
names no callee for. The runtime makes that call in one function, `sce_forge_runtime::bounded::write_walked`, one
for every sink, and the script states what it reaches to the reader (`--dyn`): every `RunWalk::each` of the image,
from each, through the walk's callback (`OnBytes`, docs/adr/0204, amendment of 2026-12-22), the one function that
calls the closure of `write_walked` that writes a slice, and from that function or that closure the one slot of the sink's
presentation it writes the slice through (`<ErasedSink<K> as ByteSink>::put_bytes`, docs/adr/0228). This crate's `Chained`, a chain of `Chunk`s, is the walker of the
image, so both encodes are read to a worst-case stack with no allowance for an unknown callee, and
`sce_codec_frame_reply_walked_encode` is the path that runs through it (docs/adr/0204, decision 8). Its frames are
held below `SCE_CODEC_FRAME_REPLY_LIST`, the list of the reply the entry is one of.

One more, `sce_codec_frame_cold_run_count`, writes the same chain of chunks through the write of a run a cold body
makes (`cold::put_run`) into a `CountSink`, a second sink type a walked run is written into. It is read for the
image's symbols, not its stack (docs/adr/0228): the script holds that a walked run's slices are written by one
function for both sinks (`bounded::write_walked`), each sink presented by one function of its own
(`bounded::write_walked_into`, two, the reading's control), that the cold write of a run is one function for its
one sink, and that no sink's write of a QUIC variable-length integer or of a fixed-width integer is in the image, no
codec of its set writing one.

One more, `sce_codec_frame_table_encode`, writes a value by its table through the one encoder of every table
(`table::write`, docs/adr/0180 D3) into a `SliceSink`: a ZInt and a QUIC variable-length integer, the table stated
in this crate as generated code states a codec's. It too is read for the image's symbols. The encoder presents its
sink by the one-slot face and encodes each number where it writes it (docs/adr/0228), so the image that writes a
table and a QUIC field still holds no sink's write of a QUIC variable-length integer, and holds the encoding of one
(`codec::encode_quic_varint`) once. The encoder is one body that holds the write of every form for every table, so
a set whose tables hold no QUIC field holds the same.

Four more read the views of the bodies set (docs/adr/0225, D7, fourth amendment of 2026-12-20), each through its
`decode_with` handed one hook, `Lender`, which is shown each entry and lent the view of each body a codec reads by
one `BodyHook` for every view:

| entry point | codec | chain |
|---|---|---|
| `sce_codec_frame_bodies_one_reading_decode` | `codec_bodies_one_reading` | over `codec_bodies_entry_one`, the body of 0x1 read by `codec_bodies_byte` |
| `sce_codec_frame_bodies_one_plain_decode` | `codec_bodies_one_plain` | over `codec_bodies_entry_one`, no body read |
| `sce_codec_frame_bodies_two_reading_decode` | `codec_bodies_two_reading` | over `codec_bodies_entry_two`, the body of 0x2 read by `codec_bodies_word` |
| `sce_codec_frame_bodies_two_plain_decode` | `codec_bodies_two_plain` | over `codec_bodies_entry_two`, no body read |

They are read for the image's symbols. Every chain over an entry codec that states an admission admits by the
set's bodies, whether it reads a body or none, so the script holds the image to two instances of the runtime's
walker over those entries for the hook (`chain::walk_chain_with`, one for each entry codec), one judgement of an
admission (`ChainAdmit::admit_judged`, generic over nothing) and one read of a body out of the walk
(`chain::read_entry_body`, for the set's bodies and the hook), and prints the bytes of the walks and the judgements,
as `nm --print-size` reads them. The patterns are written from the runtime's source paths and read the v0 names the
other symbol patterns read.

Two more read the chains that read a body handed `Quiet`, a hook whose `BodyHook`s are all empty, as a consumer's
are (docs/adr/0225, D7, fifth amendment of 2026-12-20):

| entry point | codec | chain |
|---|---|---|
| `sce_codec_frame_bodies_one_quiet_decode` | `codec_bodies_one_reading` | over `codec_bodies_entry_one`, the body of 0x1 judged by `codec_bodies_byte` |
| `sce_codec_frame_bodies_two_quiet_decode` | `codec_bodies_two_reading` | over `codec_bodies_entry_two`, the body of 0x2 judged by `codec_bodies_word` |

The script holds the image to two more walks, one for each entry codec over `Quiet`, one judgement of a body no
hook looks at (`chain::judge_entry_body`, for the set's bodies, generic over no hook), and no read of a body generic
over `Quiet`: no `read_entry_body`, `show_body` or `ChainBodiesShown` instance over it and no `BodyHook` method of
it. The read over `Lender` is the control that the reading finds such an instance where there is one.

Two more read the same chains by the document's own set, an admission the read names as a type (`ByDocument`,
`SceCursor::read_frame_by`, docs/adr/0225, D7, ninth amendment), handed `Documented`, a hook as empty as `Quiet`:

| entry point | codec | chain |
|---|---|---|
| `sce_codec_frame_bodies_one_by_document_decode` | `codec_bodies_one_reading` | over `codec_bodies_entry_one`, walked by the straight read |
| `sce_codec_frame_bodies_two_by_document_decode` | `codec_bodies_two_reading` | over `codec_bodies_entry_two`, walked by the straight read |

The script holds the image to two instances of the straight read out of line over `Documented`
(`chain::walk_chain_by_document`, one for each entry codec) and to no instance of the walker over it, and follows
each entry point's calls (`worst_case_stack.py --refuse-callee`): neither may reach `chain::walk_chain_with` or
`ChainAdmit::admit_judged`. The two reads handed `Quiet`, whose hook names no admission and so walks by the walker,
are the control that the reading finds both where they are reached.

Sixteen more read the chains of the walks set (`sce_codec_frame_walks_*_decode`, docs/adr/0225, D7, fifth amendment
of 2026-12-20), the shapes a consumer's chains take, each handed `Observer`, which stores what each entry says and
whose `BodyHook`s are empty: twelve chains over `codec_walks_entry` and four over `codec_walks_handed_entry`. Two of
the twelve (`codec_walks_one_b`, `codec_walks_one_c`) keep the body of the stamp as its view, one
(`codec_walks_one_h`) the body of the origin, and the others none. The script holds the twelve to one instance of the
walker, as it would be for a set none of whose views keeps a body: which bodies a view keeps, and where, is data its
read hands the walk, of one type for the set (D7, amendment of 2026-12-25). A type of each view's asks for one more
instance for each chain that keeps a body.

The four are handed an input, so the walk of each is a type of its chain and each asks for an instance. The image holds
two of them, one for the three chains that state an admission and one for the chain that states none. The three have
equal code, which the compiler folds; the instrument is a static library, so no linker does. The script holds the
sixteen to three instances in all, which says that no walk of the three differs from another, and not that they are one
by their types.

Four more read one chain that knows one identity (docs/adr/0173, decision 4, amendment of 2026-12-25), the shape a
message's one extension it may leave out takes, its entry kept and its body read by a codec of the set. No golden holds
a site its build reads in place, so this crate states the chain as generated code states a set's, over the walks set's
entry codec and the set's bodies:

| entry point | read by | site |
|---|---|---|
| `sce_codec_frame_sole_walked_decode` | the hook's own walk, the walker's | read out of line |
| `sce_codec_frame_sole_by_document_decode` | `ByDocument` | read out of line |
| `sce_codec_frame_sole_last_decode` | `ByDocument` | its last entry read in place (`SoleLast`), as a chain its build names (`--inline-chain`, D7, fifteenth amendment), any other frame out of line |
| `sce_codec_frame_sole_straight_decode` | `ByDocument` | its loop held in place (`Straight`) |

The script prints the four with their bytes among the walks, and their disassembly where it is asked for, and holds
that the last three reach no walker and no judgement of a set, which the first reaches, and that the last reaches no
straight read out of line (`chain::walk_chain_by_document`), which the second reaches.

Two more read one message of many chains (docs/adr/0225, D7, eleventh amendment), the shape a consumer's image takes:
`codec_walks_message` (`documents/`), one dispatch over eight codecs of the walks set, each with a chain and a table of
identities of its own. Two of the codecs are on the build's hot path, a third has the last entry of its chain read in
place, and five are cold (`documents/message.lists`). No golden is generated with a build's lists, so the script generates this set
into `src/message/`, by the generator of the checkout's sources (`scripts/lib/sce_codegen.sh`), and `--at` does not
reach it:

| entry point | read by |
|---|---|
| `sce_codec_frame_message_walked_decode` | the hook's own walk, the walker's |
| `sce_codec_frame_message_by_document_decode` | `ByDocument` |

Both are handed `MessageObserver`, and the functions made for each are told apart by its name and by `JudgedBy`, which
wraps it in the second. The script holds, at both profiles:

- one walk out of line in each read, `chain::walk_chain_with` in the first and `chain::walk_chain_by_document` in the
  second, which holds no walker, and one judgement of a body for the set;
- the functions of the second read larger than those of the first by at most one walk out of line for each chain the
  build names, whose one last entry read in place is one turn of it. A loop held at a site stands past that;
- the bytes of the second read's functions, of its walk and of the judgement of a body to the figures of
  `message.budget`, in both directions. What every site of a chain pays alike stands in both reads, so no relation
  between them shows it. A figure not measured yet reads `unmeasured`: the script prints the lines to pin and fails.

The script builds the crate a second time at the profile a consumer builds its x86_64 image at (`[profile.consumer]`:
fat LTO at opt-level 3) for `x86_64-unknown-linux-gnu`, reads it for the same instances, and prints at both profiles
the bytes of the walks, of the judgements and of the read of a body, and the image's bytes by section (`text`,
`rodata`, `data.rel.ro`, `data`, `bss`, from the section headers of the objects the build optimized, the
compiler's builtins left out). It holds the data of the chains' site rules to none at both: a rule is a constant of
its site and its places in its set's tables, and a static named as a rule, a scan or an admission of its own was,
is refused by name.

It reads every walk out of line of that image for its loop too (docs/adr/0225, D7, thirteenth amendment). Each turn of
a walk calls the judgement of an entry once (`ChainAdmit::admit_judged`, in the walker) or the rank of one once
(`ChainAdmit::rank_counted`, in the straight read), so a walk that calls it at more places than one holds a copy of its
loop, and is refused. The compiler makes such a copy where a test in the loop is true in its first turn alone. It is
read off the relocations of the disassembly, and trusted only where some walk of each kind is read to make its call.

Two more entry points are read for the calls they reach, not for their frames:

| entry point | codec | profile |
|---|---|---|
| `sce_codec_frame_chain_try_into_owned` | `codec_chain_has_envelope` | `Owner`, this crate's deployment: every list at 4 entries, every byte string at 16 bytes |
| `sce_codec_frame_paired_try_into_owned` | `codec_repeat_unconditional_count` | `Inline` |

Each takes a lent value into an owned one, which drains a list where it stands and, where an entry does not fit, stops and
drops the entries it did not reach. A drain whose drop indexes its slots puts the bounds-check panic in every such
projection (docs/adr/0180, D2), so the script refuses a projection that reaches `core::panicking::panic_bounds_check`
or a slice's index failure (`worst_case_stack.py --refuse-callee`). It trusts that reading only once it has found the
call in `sce_codec_frame_control_index`, which indexes a slice its caller gives the length of. The chain codec's owned
value is held at `Owner` because `Inline` holds an extension's byte body at the bound the protocol states, which no
32-bit target has room for.

One more calls an algorithm, `sce_codec_frame_algorithm_bytes_equal`, the committed `algorithm_bytes_equal` golden,
whose loop reads two slices at an index the interval analysis proved below their lengths. Like every entry point it may
reach no panic (docs/adr/0219, D5), and it may reach no stop of the runtime (`sce_forge_runtime::stop::`), the call a
proven read's bounds test makes where it stays: the generated Rust compares the index with each slice's own `usize`
length, so the release build removes the test wherever it copies the read, and whether it copies it is the
optimization level's to decide (D4 as amended, D7). The script trusts that reading only once it has found the stop in
`sce_codec_frame_control_proven_read`, which reads a slice by `proven::at` at an index nothing in the call bounds.

The `nostd-mcu` gate runs it. `scripts/codec_frame_probe.sh --at <rev>` stages the goldens committed at `<rev>`
instead and prints their frames without refusing, which records the shape an earlier commit took against the
runtime of the tree.
