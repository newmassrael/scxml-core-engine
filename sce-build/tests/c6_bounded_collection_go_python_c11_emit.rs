//! Bounded-collection Go + Python + C11 template emit
//! integration tests.
//!
//! Per SCE Protocol-Synthesis RFC §synth-5-L lines 2557-2672, this suite covers
//! the Go, Python, and C11 backends for `<scxml
//! sce:kind="bounded-collection">`, entirely closing the §synth-5-L
//! 6-backend codegen matrix. All three backends reuse the
//! [`BoundedCollectionResolution`] resolution bundle threaded by
//! the orchestrator, swapping the abstract
//! `index_by_field_sce_type` for their per-language type string at
//! render time via the lifted `go_type` / `python_type` / `c_type`
//! helpers.
//!
//! Test strategy mirrors the Rust / Cpp+Kotlin suites: emit-shape
//! grep against spec-locked
//! invariants is cheaper than standing up `go vet` / `python -c` /
//! `gcc` and catches the template-layer regressions that matter for
//! codegen correctness.
//!
//! Locked per-backend shapes (textbook recommendations):
//!   - Go: `ForEach(fn func(T))` callback + a struct Handle with the
//!     fields `Slot` and `Generation`.
//!   - Python: frozen `@dataclass(slots=True)` Handle + `Optional
//!     [Handle]` overflow return.
//!   - C11: `<snake>_foreach(self, fn, user)` callback iteration.
//!
//! Every backend's Handle is SCE's one generational index (docs/adr/0154
//! as accepted): the slot's number and its 64-bit generation, laid out
//! as the C11 `sce_slot_index_t` where the language lays it out, and a
//! slot whose generation would reach the retired one is retired.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::tempdir;

use sce_build::compile_scxml_with_imports;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::ForgeCompileOptions;

const GO_PREFIX: &str = "github.com/acme/project/generated";

fn template_dir(lang: Language) -> PathBuf {
    sce_build::find_template_dir_for(lang)
}

fn write_doc(dir: &Path, basename: &str, content: &str) -> PathBuf {
    let path = dir.join(basename);
    fs::write(&path, content).expect("write doc");
    path
}

fn codec_doc(name: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}" version="1.0">
  <datamodel>
    <sce:field id="key_expr_id" sce:type="uint32" sce:byte="0" sce:bit-size="32"/>
    <sce:field id="callback_id" sce:type="uint32" sce:byte="4" sce:bit-size="32"/>
  </datamodel>
</scxml>"##
    )
}

fn bc_doc(name: &str, element_type: &str, capacity: u32, extras: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="bounded-collection" name="{name}" version="1.0">
  <sce:element-type>{element_type}</sce:element-type>
  <sce:capacity const="{capacity}"/>{extras}
</scxml>"##
    )
}

fn options_for(lang: Language) -> ForgeCompileOptions {
    // Go BC's element-type cross-package import requires
    // `go_module_prefix`; the C11 + Python paths are self-contained
    // (relative-package import for Python, sibling `#include` for
    // C11). Set unconditionally so the same `options_for` helper
    // works across all three backends.
    let mut opts = ForgeCompileOptions::default();
    if matches!(lang, Language::Go) {
        opts.go_module_prefix = Some(GO_PREFIX.to_string());
    }
    opts
}

fn compile_pair_for(
    lang: Language,
    bc_xml: &str,
    codec_xml: &str,
    codec_basename: &str,
    bc_basename: &str,
) -> String {
    let dir = tempdir().expect("tempdir");
    let codec = write_doc(dir.path(), codec_basename, codec_xml);
    let bc = write_doc(dir.path(), bc_basename, bc_xml);
    let outputs = compile_scxml_with_imports(
        &[],
        &[codec.as_path(), bc.as_path()],
        &template_dir(lang),
        lang,
        &options_for(lang),
        None,
    )
    .expect("orchestrator codegen succeeds");
    let bc_output = outputs
        .iter()
        .find(|(name, _)| name == bc_basename)
        .unwrap_or_else(|| {
            panic!(
                "BC output not present; got entries: {:?}",
                outputs.iter().map(|(n, _)| n).collect::<Vec<_>>()
            )
        });
    bc_output
        .1
        .files
        .iter()
        .map(|(_, content)| content.clone())
        .collect::<Vec<_>>()
        .join("\n\n")
}

// ═══════════════════════════════════════════════════════════════
// ── C11 backend ────────────────────────────────────────────────
// ═══════════════════════════════════════════════════════════════

#[test]
fn c11_happy_compile_const_no_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::C11,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // Header guard + sibling include (spec line 2583-2584).
    assert!(code.contains("#ifndef SCE_FORGE_LOCAL_SUB_TABLE_H"));
    assert!(code.contains("#include \"subscription_entry.h\""));

    // Capacity literal + drift guard (spec line 2592 + 2600-2602).
    assert!(code.contains("#define LOCAL_SUB_TABLE_CAPACITY ((uint32_t)8)"));
    // Spelled `SCE_STATIC_ASSERT`, not `_Static_assert`: this header
    // opens `extern "C"` and so claims to be consumable from C++, where
    // `_Static_assert` is not a keyword. The macro (`sce/portability.h`)
    // lowers to `static_assert` there and `_Static_assert` in C11.
    assert!(code.contains("#include <sce/portability.h>"));
    assert!(code.contains("SCE_STATIC_ASSERT(8u < UINT32_MAX,"));

    // Handle: SCE's one generational index (`sce/slot_index.h`).
    assert!(code.contains("#include <sce/slot_index.h>"));
    assert!(code.contains("typedef sce_slot_index_t local_sub_table_handle_t;"));
    assert!(!code.contains("SLOT_BITS") && !code.contains("GEN_MASK"));

    // Storage shape per spec lines 2590-2592 verbatim. The element-
    // type reference uses the codec's emitted typedef
    // `<element_snake>_t` (C7-lowering 2026-05-13 foundation fix —
    // pre-C7-lowering the BC C11 template referenced `<element_pascal>`
    // which has no codec-side typedef, making gcc compilation fail
    // silently under the text-only foundation tests).
    assert!(code
        .contains("typedef struct {\n    subscription_entry_t slots[LOCAL_SUB_TABLE_CAPACITY];"));
    assert!(code.contains("uint64_t generation[LOCAL_SUB_TABLE_CAPACITY];"));
    assert!(code.contains("uint32_t bitmap[LOCAL_SUB_TABLE_BITMAP_WORDS];"));
    // The table holds the order it is walked in after its count, under
    // every ordering (docs/adr/0154, item 7 of its amendment).
    assert!(code.contains(
        "uint32_t count;\n    sce_slot_order_link_t order_link[LOCAL_SUB_TABLE_CAPACITY];\n    sce_slot_order_t order;\n} local_sub_table_t;"
    ));

    // Operations contract (spec line 2592 snake_case API).
    assert!(code.contains("static inline local_sub_table_insert_result_t local_sub_table_insert("));
    assert!(code.contains("static inline bool local_sub_table_remove("));
    assert!(code.contains("static inline const subscription_entry_t *local_sub_table_get("));
    assert!(code.contains("static inline uint32_t local_sub_table_len("));
    assert!(code.contains("static inline uint32_t local_sub_table_capacity("));

    // C11 iteration shape: callback iteration.
    assert!(code.contains("static inline void local_sub_table_foreach("));
    assert!(code.contains("void (*fn)(const subscription_entry_t *elem, void *user),"));

    // No find_by_index without <sce:index-by>.
    assert!(
        !code.contains("local_sub_table_find_by_index("),
        "no <sce:index-by> means no _find_by_index emit"
    );
}

#[test]
fn c11_happy_compile_const_with_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        16,
        "\n  <sce:index-by field=\"key_expr_id\"/>",
    );
    let code = compile_pair_for(
        Language::C11,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // find_by_index emits with uint32_t key (c_type(Uint32) = "uint32_t").
    assert!(
        code.contains("static inline local_sub_table_insert_result_t local_sub_table_find_by_index(\n    const local_sub_table_t *self,\n    uint32_t key)"),
        "expected typed _find_by_index over uint32_t key; got:\n{code}"
    );
    // Snake-case field reference matches C11 codec emit.
    assert!(
        code.contains("self->slots[slot].key_expr_id == key"),
        "expected `slots[slot].key_expr_id == key` comparison body"
    );
}

#[test]
fn c11_overflow_reject_emits_err_return() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>reject</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::C11,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // Reject path: r.ok = false; r.handle = sce_slot_index_none(); return r;
    assert!(
        code.contains("r.ok = false;\n        r.handle = sce_slot_index_none();"),
        "reject policy must name no slot and set ok=false; got:\n{code}"
    );
    // The default ordering is `insertion`, so the table keeps its insertion
    // order and walks it (docs/adr/0154, item 7 of its amendment), but a
    // reject table evicts nothing.
    assert!(
        code.contains("sce_slot_order_push_last(&self->order, self->order_link, slot);")
            && code.contains("sce_slot_order_unlink(&self->order, self->order_link, slot);"),
        "an insertion-ordered table keeps its insertion order under any policy; got:\n{code}"
    );
    assert!(
        code.contains("    const uint32_t next = sce_slot_order_after(self->order_link, slot);\n"),
        "an insertion-ordered table walks its insertion order; got:\n{code}"
    );
    assert!(
        !code.contains("local_sub_table_vacate_(self, oldest);"),
        "reject policy must NOT evict"
    );
    // No eviction code path.
    assert!(
        !code.contains("self->generation[0] = (self->generation[0] + 1u)"),
        "reject policy must NOT emit slot-0 generation bump (oldest-wins only)"
    );
}

#[test]
fn c11_sorted_ordering_links_each_entry_by_its_key() {
    // Under `sorted-by(index-by)` the table keeps its entries in the
    // ascending order of the index field, ties in insertion order, in the
    // runtime's `sce/slot_order.h` list an insertion-ordered table keeps,
    // and walks that list (docs/adr/0154, item 7 of its amendment).
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:index-by field=\"key_expr_id\"/>\n  <sce:ordering>sorted-by(index-by)</sce:ordering>",
    );
    let code = compile_pair_for(
        Language::C11,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert!(
        code.contains(
            "    sce_slot_order_insert_ordered(&self->order, self->order_link, slot,\n                                  local_sub_table_key_stays_before_, self);\n"
        ) && !code.contains("sce_slot_order_push_last("),
        "a sorted table links an entry by its key, not after the last; got:\n{code}"
    );
    assert!(
        code.contains(
            "    return !(self->slots[slot].key_expr_id < self->slots[other].key_expr_id);\n"
        ),
        "a sorted table links an entry after every entry whose key is not above its own; got:\n{code}"
    );
    assert!(
        code.contains("    const uint32_t next = sce_slot_order_after(self->order_link, slot);\n"),
        "a sorted table walks its list; got:\n{code}"
    );
}

#[test]
fn c11_overflow_oldest_wins_evicts() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>oldest-wins</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::C11,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // The entries' insertion order is the C11 runtime's
    // `sce/slot_order.h` over links the table holds: an insert links
    // at the tail, a vacate unlinks, and an overflow evicts the head
    // (docs/adr/0154, item 7 of its amendment).
    assert!(
        code.contains("#include <sce/slot_order.h>")
            && code.contains("sce_slot_order_link_t order_link[LOCAL_SUB_TABLE_CAPACITY];")
            && code.contains("sce_slot_order_init(&self->order, self->order_link,"),
        "oldest-wins must hold and initialise an insertion order; got:\n{code}"
    );
    assert!(
        code.contains("sce_slot_order_push_last(&self->order, self->order_link, slot);")
            && code.contains("sce_slot_order_unlink(&self->order, self->order_link, slot);"),
        "take must link its slot and vacate unlink it; got:\n{code}"
    );
    assert!(
        code.contains("uint32_t oldest = sce_slot_order_first(&self->order);"),
        "oldest-wins must evict the head of the insertion order; got:\n{code}"
    );
    assert!(
        code.contains("local_sub_table_vacate_(self, oldest);"),
        "oldest-wins must evict the oldest entry; got:\n{code}"
    );
}

#[test]
fn c11_use_after_remove_branches_present() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::C11,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    let needle = "if (self->generation[slot] != handle.generation) return";
    let occurrences = code.matches(needle).count();
    assert!(
        occurrences >= 2,
        "expected generation check in both _remove() and _get() (>= 2); found {occurrences}"
    );
    // remove() moves the slot's generation on, to the retired one at the
    // last, and an insert never takes a retired slot.
    assert!(
        code.contains("self->generation[slot] = sce_slot_generation_next(self->generation[slot]);")
    );
    assert!(code.contains("&& !sce_slot_generation_retired(self->generation[slot])) {"));
}

// ═══════════════════════════════════════════════════════════════
// ── Go backend ─────────────────────────────────────────────────
// ═══════════════════════════════════════════════════════════════

#[test]
fn go_happy_compile_const_no_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::Go,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // Package + cross-package element-type import (qualified path).
    assert!(code.contains("package local_sub_table"));
    assert!(code.contains(&format!("\"{GO_PREFIX}/subscription_entry\"")));

    // Capacity literal.
    assert!(code.contains("const LocalSubTableCapacity = 8"));
    assert!(code.contains("const _ = uint32(8 + 1)"));

    // Go Handle shape: SCE's one generational index, laid out as the C11
    // `sce_slot_index_t`.
    assert!(code.contains(
        "type LocalSubTableHandle struct {\n\tSlot       uint32\n\t_          uint32\n\tGeneration uint64\n}"
    ));
    assert!(code.contains(
        "func NewLocalSubTableHandle(slot uint32, generation uint64) LocalSubTableHandle {"
    ));
    assert!(code.contains("const LocalSubTableGenerationRetired uint64 = math.MaxUint64"));
    assert!(!code.contains("LocalSubTableSlotBits") && !code.contains("LocalSubTableGenMask"));

    // Storage shape per spec line 2596.
    assert!(code.contains("slots      [LocalSubTableCapacity]subscription_entry.SubscriptionEntry"));
    assert!(code.contains("generation [LocalSubTableCapacity]uint64"));
    assert!(code.contains("occupied   [LocalSubTableCapacity]bool"));
    assert!(code.contains("count      int"));

    // Operations contract.
    assert!(code.contains(
        "func (t *LocalSubTable) Insert(elem subscription_entry.SubscriptionEntry) (LocalSubTableHandle, error) {"
    ));
    assert!(code.contains("func (t *LocalSubTable) Remove(handle LocalSubTableHandle) bool {"));
    assert!(code.contains(
        "func (t *LocalSubTable) Get(handle LocalSubTableHandle) (*subscription_entry.SubscriptionEntry, bool) {"
    ));
    assert!(code.contains("func (t *LocalSubTable) Len() int {"));
    assert!(code.contains("func (t *LocalSubTable) Capacity() int {"));

    // Go iteration shape: ForEach callback.
    assert!(code.contains(
        "func (t *LocalSubTable) ForEach(fn func(subscription_entry.SubscriptionEntry)) {"
    ));

    // No FindByIndex without <sce:index-by>.
    assert!(
        !code.contains("func (t *LocalSubTable) FindByIndex("),
        "no <sce:index-by> means no FindByIndex emit"
    );
}

#[test]
fn go_happy_compile_const_with_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        16,
        "\n  <sce:index-by field=\"key_expr_id\"/>",
    );
    let code = compile_pair_for(
        Language::Go,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // FindByIndex with uint32 key (go_type(Uint32) = "uint32").
    assert!(
        code.contains(
            "func (t *LocalSubTable) FindByIndex(key uint32) (LocalSubTableHandle, bool) {"
        ),
        "expected FindByIndex(key: uint32); got:\n{code}"
    );
    // The element is printed from its plan (docs/adr/0081 step 4), so the
    // comparison body reads the index field through its PascalCase method.
    assert!(
        code.contains("t.slots[slot].KeyExprId() == key"),
        "expected `t.slots[slot].KeyExprId() == key` comparison body; got:\n{code}"
    );
}

#[test]
fn go_overflow_reject_emits_err_return() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>reject</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::Go,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // Sentinel error declared + reject path returns it.
    assert!(code.contains(
        "var ErrLocalSubTableOverflow = errors.New(\n\t\"local_sub_table: capacity 4 exhausted\")"
    ));
    assert!(
        code.contains("return LocalSubTableHandleNone, ErrLocalSubTableOverflow"),
        "reject policy must return (HandleNone, Err...Overflow); got:\n{code}"
    );
    // The default ordering is `insertion`, so the table keeps its insertion
    // order and walks it (docs/adr/0154, item 7 of its amendment), but a
    // reject table evicts nothing.
    assert!(
        code.contains("\tt.linkAfter(slot, t.orderTail)\n") && code.contains("\tt.unlink(slot)\n"),
        "an insertion-ordered table keeps its insertion order under any policy; got:\n{code}"
    );
    assert!(
        code.contains("\tnext := t.orderNext[slot]\n"),
        "an insertion-ordered table walks its insertion order; got:\n{code}"
    );
    assert!(
        !code.contains("t.vacate(oldest)"),
        "reject policy must NOT evict"
    );
}

#[test]
fn go_sorted_ordering_links_each_entry_by_its_key() {
    // Under `sorted-by(index-by)` the table keeps its entries in the
    // ascending order of the index field, ties in insertion order, in the
    // list an insertion-ordered table keeps, and walks that list
    // (docs/adr/0154, item 7 of its amendment).
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:index-by field=\"key_expr_id\"/>\n  <sce:ordering>sorted-by(index-by)</sce:ordering>",
    );
    let code = compile_pair_for(
        Language::Go,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert!(
        code.contains("\tt.linkByKey(slot)\n")
            && !code.contains("\tt.linkAfter(slot, t.orderTail)\n"),
        "a sorted table links an entry by its key, not after the last; got:\n{code}"
    );
    assert!(
        code.contains("\tkey := t.slots[slot].KeyExprId()\n")
            && code.contains(
                "\tfor after != 0 && key < t.slots[after-1].KeyExprId() {\n\t\tafter = t.orderPrev[after-1]\n"
            ),
        "a sorted table links an entry after every entry whose key is not above its own; got:\n{code}"
    );
    assert!(
        code.contains("\tnext := t.orderNext[slot]\n"),
        "a sorted table walks its list; got:\n{code}"
    );
}

#[test]
fn go_overflow_oldest_wins_evicts() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>oldest-wins</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::Go,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert!(
        code.contains("oldest := t.oldestSlot()") && code.contains("t.vacate(oldest)"),
        "oldest-wins must evict the head of the insertion order; got:\n{code}"
    );
    // The entries' insertion order is an intrusive doubly linked list over
    // the slots (docs/adr/0154, item 7 of its amendment).
    assert!(
        code.contains("\tt.linkAfter(slot, t.orderTail)\n") && code.contains("\tt.unlink(slot)\n"),
        "Insert must link its slot and vacate unlink it; got:\n{code}"
    );
    // The slot an eviction frees is taken, with a nil error.
    assert!(
        code.contains("return NewLocalSubTableHandle(uint32(slot), t.generation[slot]), nil"),
        "oldest-wins must return a fresh handle with nil error"
    );
}

#[test]
fn go_use_after_remove_branches_present() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::Go,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    let needle = "if t.generation[slot] != handle.Generation {";
    let occurrences = code.matches(needle).count();
    assert!(
        occurrences >= 2,
        "expected generation check in both Remove() and Get() (>= 2); found {occurrences}"
    );
    // A freed slot's generation moves on and stops at the retired one, and
    // an insert never takes a retired slot.
    assert!(code.contains(
        "if t.generation[slot] != LocalSubTableGenerationRetired {\n\t\tt.generation[slot]++"
    ));
    assert!(code.contains(
        "if !t.occupied[slot] && t.generation[slot] != LocalSubTableGenerationRetired {"
    ));
}

#[test]
fn go_missing_module_prefix_errors() {
    // BC's Go render requires `go_module_prefix` for the element-type
    // cross-package import. Missing prefix must surface InvalidConfig
    // (parity with `validate_options` for the `<sce:import>` path).
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");

    let dir = tempdir().expect("tempdir");
    let codec_path = write_doc(dir.path(), "subscription_entry.scxml", &codec);
    let bc_path = write_doc(dir.path(), "local_sub_table.scxml", &bc);

    let result = compile_scxml_with_imports(
        &[],
        &[codec_path.as_path(), bc_path.as_path()],
        &template_dir(Language::Go),
        Language::Go,
        &ForgeCompileOptions::default(), // no go_module_prefix
        None,
    );
    let err = match result {
        Ok(_) => panic!("Go BC without go_module_prefix must error"),
        Err(e) => e,
    };

    let msg = format!("{err}");
    assert!(
        msg.contains("go_module_prefix"),
        "error must name the missing field; got: {msg}"
    );
    assert!(
        msg.contains("bounded-collection 'local_sub_table'"),
        "error must name the offending BC; got: {msg}"
    );
}

// ═══════════════════════════════════════════════════════════════
// ── Python backend ─────────────────────────────────────────────
// ═══════════════════════════════════════════════════════════════

#[test]
fn python_happy_compile_const_no_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::Python,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // Relative-package element-type import.
    assert!(code.contains("from .subscription_entry import SubscriptionEntry"));

    // Capacity literal + drift guard.
    assert!(code.contains("CAPACITY: int = 8"));
    assert!(code.contains("assert CAPACITY < 0xFFFF_FFFF,"));

    // Python Handle shape: frozen @dataclass(slots=True) over SCE's one
    // generational index, the slot's number and its 64-bit generation.
    assert!(code.contains("@dataclasses.dataclass(frozen=True, slots=True)"));
    assert!(code.contains("class LocalSubTableHandle:"));
    assert!(code.contains("    slot: int\n    generation: int"));
    assert!(code.contains("_GENERATION_RETIRED: int = 0xFFFF_FFFF_FFFF_FFFF"));
    assert!(!code.contains("raw: int") && !code.contains("_GEN_MASK"));

    // Class scaffolding.
    assert!(code.contains("class LocalSubTable:"));
    // The table holds the order it is walked in too, under every ordering
    // (docs/adr/0154, item 7 of its amendment).
    assert!(code.contains(
        "    __slots__ = (\n        \"_slots\",\n        \"_generation\",\n        \"_occupied\",\n        \"_count\",\n        \"_order_prev\",\n        \"_order_next\",\n        \"_order_head\",\n        \"_order_tail\",\n    )"
    ));

    // Python overflow emit: Optional[Handle] (None on reject).
    assert!(code
        .contains("def insert(self, elem: SubscriptionEntry) -> Optional[LocalSubTableHandle]:"));
    assert!(code.contains("def remove(self, handle: LocalSubTableHandle) -> bool:"));
    assert!(
        code.contains("def get(self, handle: LocalSubTableHandle) -> Optional[SubscriptionEntry]:")
    );
    assert!(code.contains("def __iter__(self) -> Iterator[SubscriptionEntry]:"));
    assert!(code.contains("def for_each(self, fn: Callable[[SubscriptionEntry], None]) -> None:"));

    // No find_by_index without <sce:index-by>.
    assert!(
        !code.contains("def find_by_index("),
        "no <sce:index-by> means no find_by_index emit"
    );
}

#[test]
fn python_happy_compile_const_with_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        16,
        "\n  <sce:index-by field=\"key_expr_id\"/>",
    );
    let code = compile_pair_for(
        Language::Python,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // find_by_index with int key (python_type(Uint32) = "int").
    assert!(
        code.contains("def find_by_index(self, key: int) -> Optional[LocalSubTableHandle]:"),
        "expected find_by_index(key: int); got:\n{code}"
    );
    // Snake_case field reference (matches Python codec's snake_case emit).
    assert!(
        code.contains("elem.key_expr_id == key"),
        "expected `elem.key_expr_id == key` comparison body"
    );
}

#[test]
fn python_overflow_reject_returns_none() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>reject</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::Python,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // Reject path: `return None`.
    assert!(
        code.contains("return None"),
        "reject policy must `return None`; got:\n{code}"
    );
    // The default ordering is `insertion`, so the table keeps its insertion
    // order and walks it (docs/adr/0154, item 7 of its amendment), but a
    // reject table evicts nothing.
    assert!(
        code.contains("        self._link_after(slot, self._order_tail)\n")
            && code.contains("        self._unlink(slot)\n"),
        "an insertion-ordered table keeps its insertion order under any policy; got:\n{code}"
    );
    assert!(
        code.contains("        after = self._order_next[slot]\n"),
        "an insertion-ordered table walks its insertion order; got:\n{code}"
    );
    assert!(
        !code.contains("self._vacate(self._order_head)"),
        "reject policy must NOT evict"
    );
}

#[test]
fn python_sorted_ordering_links_each_entry_by_its_key() {
    // Under `sorted-by(index-by)` the table keeps its entries in the
    // ascending order of the index field, ties in insertion order, in the
    // list an insertion-ordered table keeps, and walks that list
    // (docs/adr/0154, item 7 of its amendment).
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:index-by field=\"key_expr_id\"/>\n  <sce:ordering>sorted-by(index-by)</sce:ordering>",
    );
    let code = compile_pair_for(
        Language::Python,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert!(
        code.contains("        self._link_by_key(slot)\n")
            && !code.contains("        self._link_after(slot, self._order_tail)\n"),
        "a sorted table links an entry by its key, not after the last; got:\n{code}"
    );
    assert!(
        code.contains("        key = self._slots[slot].key_expr_id\n")
            && code.contains(
                "        while after != _NO_SLOT and key < self._slots[after].key_expr_id:\n            after = self._order_prev[after]\n"
            ),
        "a sorted table links an entry after every entry whose key is not above its own; got:\n{code}"
    );
    assert!(
        code.contains("        after = self._order_next[slot]\n"),
        "a sorted table walks its list; got:\n{code}"
    );
}

#[test]
fn python_overflow_oldest_wins_evicts() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>oldest-wins</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::Python,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // The entries' insertion order is an intrusive doubly linked list over
    // the slots (docs/adr/0154, item 7 of its amendment).
    assert!(
        code.contains("        self._link_after(slot, self._order_tail)\n")
            && code.contains("        self._unlink(slot)\n"),
        "insert must link its slot and _vacate unlink it; got:\n{code}"
    );
    assert!(
        code.contains(
            "while slot is None and self._order_head != _NO_SLOT:\n            self._vacate(self._order_head)"
        ),
        "oldest-wins must evict the head of the insertion order; got:\n{code}"
    );
}

#[test]
fn python_use_after_remove_branches_present() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::Python,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    let needle = "if self._generation[slot] != handle.generation:";
    let occurrences = code.matches(needle).count();
    assert!(
        occurrences >= 2,
        "expected generation check in both remove() and get() (>= 2); found {occurrences}"
    );
    // A freed slot's generation moves on and stops at the retired one, and
    // an insert never takes a retired slot.
    assert!(code.contains(
        "if self._generation[slot] != _GENERATION_RETIRED:\n            self._generation[slot] += 1"
    ));
    assert!(code.contains(
        "if not self._occupied[slot] and self._generation[slot] != _GENERATION_RETIRED:"
    ));
}

// ═══════════════════════════════════════════════════════════════
// ── Cross-backend invariants (matrix-closure drift guards) ─────
// ═══════════════════════════════════════════════════════════════

#[test]
fn capacity_literal_sweep_all_six_backends() {
    // CompileConst N → CAPACITY emit literal for every backend.
    // The γ chain closure means all 6 backends emit; this is the
    // canonical drift guard that catches per-backend template
    // regressions in the capacity-substitution path.
    for n in [1u32, 8, 64, 1024] {
        let codec = codec_doc("subscription_entry");
        let bc = bc_doc("local_sub_table", "subscription_entry", n, "");

        let rust = compile_pair_for(
            Language::Rust,
            &bc,
            &codec,
            "subscription_entry.scxml",
            "local_sub_table.scxml",
        );
        assert!(
            rust.contains(&format!("pub const CAPACITY: usize = {n};")),
            "rust CAPACITY literal {n}: not in emit\n{rust}"
        );

        let cpp = compile_pair_for(
            Language::Cpp,
            &bc,
            &codec,
            "subscription_entry.scxml",
            "local_sub_table.scxml",
        );
        assert!(
            cpp.contains(&format!("inline constexpr std::size_t CAPACITY = {n};")),
            "cpp CAPACITY literal {n}: not in emit\n{cpp}"
        );

        let kt = compile_pair_for(
            Language::Kotlin,
            &bc,
            &codec,
            "subscription_entry.scxml",
            "local_sub_table.scxml",
        );
        assert!(
            kt.contains(&format!("const val CAPACITY: Int = {n}")),
            "kotlin CAPACITY literal {n}: not in emit\n{kt}"
        );

        let go = compile_pair_for(
            Language::Go,
            &bc,
            &codec,
            "subscription_entry.scxml",
            "local_sub_table.scxml",
        );
        assert!(
            go.contains(&format!("const LocalSubTableCapacity = {n}")),
            "go CAPACITY literal {n}: not in emit\n{go}"
        );

        let py = compile_pair_for(
            Language::Python,
            &bc,
            &codec,
            "subscription_entry.scxml",
            "local_sub_table.scxml",
        );
        assert!(
            py.contains(&format!("CAPACITY: int = {n}")),
            "python CAPACITY literal {n}: not in emit\n{py}"
        );

        let c11 = compile_pair_for(
            Language::C11,
            &bc,
            &codec,
            "subscription_entry.scxml",
            "local_sub_table.scxml",
        );
        assert!(
            c11.contains(&format!("#define LOCAL_SUB_TABLE_CAPACITY ((uint32_t){n})")),
            "c11 CAPACITY literal {n}: not in emit\n{c11}"
        );
    }
}

#[test]
fn procedure_element_type_all_six_backends() {
    // Procedure element-type with a `uint64` internal field exercises
    // SceType::Uint64 → per-language type dispatch via the shared
    // resolver's abstract SceType plumbing. All 6 backends must
    // surface a `find_by_index`-style API typed against the resolved
    // u64 column.
    let procedure = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="procedure" name="frame_record" version="1.0" initial="run">
  <datamodel>
    <data id="serial" sce:type="uint32" sce:direction="in"/>
    <data id="checksum" sce:type="uint64" sce:direction="internal" expr="0"/>
  </datamodel>
  <state id="run">
    <transition target="done"/>
  </state>
  <final id="done"/>
</scxml>"##;
    let bc = bc_doc(
        "reassembly_table",
        "frame_record",
        4,
        "\n  <sce:index-by field=\"checksum\"/>",
    );

    let dir = tempdir().expect("tempdir");
    let proc_path = write_doc(dir.path(), "frame_record.scxml", procedure);
    let bc_path = write_doc(dir.path(), "reassembly_table.scxml", &bc);

    let extract_bc = |outputs: &[(String, GeneratedOutput)]| -> String {
        outputs
            .iter()
            .find(|(name, _)| name == "reassembly_table.scxml")
            .expect("BC output present")
            .1
            .files
            .iter()
            .map(|(_, c)| c.clone())
            .collect::<Vec<_>>()
            .join("\n\n")
    };

    // C11: const local_sub_table_t *self, uint64_t key.
    let c11_outputs = compile_scxml_with_imports(
        &[],
        &[proc_path.as_path(), bc_path.as_path()],
        &template_dir(Language::C11),
        Language::C11,
        &options_for(Language::C11),
        None,
    )
    .expect("c11 codegen");
    let c11_body = extract_bc(&c11_outputs);
    assert!(c11_body.contains("#include \"frame_record.h\""));
    assert!(c11_body.contains(
        "static inline reassembly_table_insert_result_t reassembly_table_find_by_index(\n    const reassembly_table_t *self,\n    uint64_t key)"
    ));

    // Go: FindByIndex(key uint64).
    let go_outputs = compile_scxml_with_imports(
        &[],
        &[proc_path.as_path(), bc_path.as_path()],
        &template_dir(Language::Go),
        Language::Go,
        &options_for(Language::Go),
        None,
    )
    .expect("go codegen");
    let go_body = extract_bc(&go_outputs);
    assert!(go_body.contains(&format!("\"{GO_PREFIX}/frame_record\"")));
    assert!(go_body.contains(
        "func (t *ReassemblyTable) FindByIndex(key uint64) (ReassemblyTableHandle, bool) {"
    ));

    // Python: find_by_index(self, key: int).
    let py_outputs = compile_scxml_with_imports(
        &[],
        &[proc_path.as_path(), bc_path.as_path()],
        &template_dir(Language::Python),
        Language::Python,
        &options_for(Language::Python),
        None,
    )
    .expect("python codegen");
    let py_body = extract_bc(&py_outputs);
    assert!(py_body.contains("from .frame_record import FrameRecord"));
    assert!(
        py_body.contains("def find_by_index(self, key: int) -> Optional[ReassemblyTableHandle]:")
    );

    // Cpp (γ3 sanity): const uint64_t& key.
    let cpp_outputs = compile_scxml_with_imports(
        &[],
        &[proc_path.as_path(), bc_path.as_path()],
        &template_dir(Language::Cpp),
        Language::Cpp,
        &options_for(Language::Cpp),
        None,
    )
    .expect("cpp codegen");
    let cpp_body = extract_bc(&cpp_outputs);
    assert!(cpp_body
        .contains("std::optional<ReassemblyTableHandle> find_by_index(const uint64_t& key) const"));

    // Kotlin (γ3 sanity): findByIndex(key: ULong).
    let kt_outputs = compile_scxml_with_imports(
        &[],
        &[proc_path.as_path(), bc_path.as_path()],
        &template_dir(Language::Kotlin),
        Language::Kotlin,
        &options_for(Language::Kotlin),
        None,
    )
    .expect("kotlin codegen");
    let kt_body = extract_bc(&kt_outputs);
    assert!(kt_body.contains("fun findByIndex(key: ULong): ReassemblyTableHandle?"));

    // Rust (γ2 sanity): fn find_by_index(&self, key: u64).
    let rust_outputs = compile_scxml_with_imports(
        &[],
        &[proc_path.as_path(), bc_path.as_path()],
        &template_dir(Language::Rust),
        Language::Rust,
        &options_for(Language::Rust),
        None,
    )
    .expect("rust codegen");
    let rust_body = extract_bc(&rust_outputs);
    assert!(rust_body.contains("pub fn find_by_index(&self, key: &u64)"));
}

#[test]
fn template_ships_matrix_fully_closed() {
    // γ chain closure drift guard. After γ4, all 6 backends emit
    // for `ForgeKind::BoundedCollection` — the `template_ships`
    // matrix is fully closed. A regression that flips any backend
    // back to `false` would fail this guard before any emit fixture
    // catches the broken-template fallout.
    use sce_build::forge::codegen_matrix::{emitting, lookup, EmitOutcome};
    use sce_build::forge::model::ForgeKind;
    // Every backend that emits a machine emits a bounded collection; one that
    // emits nothing yet is held to the refusal instead
    // (`a_backend_with_no_emitter_is_refused`).
    for lang in emitting(ForgeKind::Statechart) {
        assert_eq!(
            lookup(ForgeKind::BoundedCollection, lang),
            EmitOutcome::Emit,
            "BoundedCollection must emit on {:?} after γ chain closure",
            lang
        );
    }
}
