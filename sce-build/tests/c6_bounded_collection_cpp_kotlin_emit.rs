//! Bounded-collection Cpp + Kotlin template emit
//! integration tests.
//!
//! Per SCE Protocol-Synthesis RFC §synth-5-L lines 2557-2672, this suite covers
//! the Cpp + Kotlin backends for `<scxml sce:kind=
//! "bounded-collection">`. Both backends reuse the
//! [`BoundedCollectionResolution`] resolution bundle threaded by
//! the orchestrator, swapping the abstract
//! `index_by_field_sce_type` for their per-language type string at
//! render time via the existing `cpp_type` / `kotlin_type` helpers.
//!
//! Test strategy follows `c6_bounded_collection_gamma2.rs`:
//! emit-shape grep against spec-locked emit invariants is cheaper
//! than standing up `g++` / `kotlinc` and catches the template-
//! layer regressions that matter for codegen correctness.

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::tempdir;

use sce_build::compile_scxml_with_imports;
use sce_build::generator::Language;
use sce_build::ForgeCompileOptions;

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
        &ForgeCompileOptions::default(),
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
// ── Cpp backend ────────────────────────────────────────────────
// ═══════════════════════════════════════════════════════════════

#[test]
fn cpp_happy_compile_const_no_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::Cpp,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // Header guard + namespace.
    assert!(code.contains("#ifndef SCE_FORGE_LOCAL_SUB_TABLE_H"));
    assert!(code.contains("namespace SCE::Generated::LocalSubTable {"));

    // Element-type cross-doc include (spec line 2583-2584).
    assert!(code.contains("#include \"subscription_entry.h\""));
    assert!(code.contains(
        "using SubscriptionEntryType = ::SCE::Generated::SubscriptionEntry::SubscriptionEntry;"
    ));

    // Capacity literal (spec line 2600-2602).
    assert!(code.contains("inline constexpr std::size_t CAPACITY = 8;"));

    // POD Handle struct: SCE's one generational index, laid out as the
    // C11 `sce_slot_index_t` (docs/adr/0154 as accepted).
    assert!(code.contains("struct LocalSubTableHandle {"));
    assert!(code.contains(
        "    std::uint32_t slot;\n    std::uint32_t reserved;\n    std::uint64_t generation;"
    ));
    assert!(code.contains("static_assert(sizeof(LocalSubTableHandle) == 16,"));
    assert!(code.contains("static_assert(offsetof(LocalSubTableHandle, generation) == 8,"));
    assert!(code.contains(
        "inline constexpr std::uint64_t GENERATION_RETIRED = std::numeric_limits<std::uint64_t>::max();"
    ));
    assert!(!code.contains("SLOT_BITS") && !code.contains("GEN_MASK"));

    // std::array + std::bitset (spec line 2593-2594).
    assert!(code.contains("std::array<SubscriptionEntryType, CAPACITY> slots_{};"));
    assert!(code.contains("std::bitset<CAPACITY> bitmap_;"));
    assert!(code.contains("std::array<std::uint64_t, CAPACITY> generation_{};"));

    // Operations contract (spec lines 2626-2636).
    assert!(code.contains("LocalSubTableInsertResult insert(const SubscriptionEntryType& elem)"));
    assert!(code.contains("bool remove(LocalSubTableHandle handle)"));
    assert!(
        code.contains("std::optional<SubscriptionEntryType> get(LocalSubTableHandle handle) const")
    );
    assert!(code.contains("static constexpr std::size_t capacity() noexcept"));
    assert!(code.contains("std::size_t len() const noexcept"));

    // No find_by_index method (no <sce:index-by>).
    assert!(
        !code.contains("find_by_index("),
        "no <sce:index-by> means no find_by_index method emit"
    );

    // Iterator emit per spec line 2633 — begin()/end() pair.
    assert!(code.contains("class const_iterator {"));
    assert!(code.contains("const_iterator begin() const"));
    assert!(code.contains("const_iterator end() const"));
}

#[test]
fn cpp_happy_compile_const_with_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        16,
        "\n  <sce:index-by field=\"key_expr_id\"/>",
    );
    let code = compile_pair_for(
        Language::Cpp,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // find_by_index emits with const-ref uint32_t key (spec line
    // 2632 + cpp_type(SceType::Uint32) = "uint32_t").
    assert!(
        code.contains(
            "std::optional<LocalSubTableHandle> find_by_index(const uint32_t& key) const"
        ),
        "expected typed find_by_index over const uint32_t&; got:\n{code}"
    );
    // The element is printed from its plan (docs/adr/0081 step 4), so the
    // comparison body reads the index field through its accessor.
    assert!(
        code.contains("slots_[slot].key_expr_id() == key"),
        "expected `slots_[slot].key_expr_id() == key` comparison body; got:\n{code}"
    );
}

#[test]
fn cpp_overflow_reject_emits_err_return() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>reject</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::Cpp,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // Err path: InsertResult { false, ... , OverflowError{} }
    assert!(
        code.contains("LocalSubTableInsertResult{") && code.contains("false,"),
        "reject policy must emit InsertResult{{ false, ..., OverflowError{{}} }}; got:\n{code}"
    );
    // The default ordering is `insertion`, so the table keeps its insertion
    // order and walks it (docs/adr/0154, item 7 of its amendment), but a
    // reject table evicts nothing.
    assert!(
        code.contains("        link_after(slot, order_tail_);\n")
            && code.contains("        unlink(slot);\n"),
        "an insertion-ordered table keeps its insertion order under any policy; got:\n{code}"
    );
    assert!(
        code.contains("        const std::uint32_t next = order_next_[slot];\n"),
        "an insertion-ordered table walks its insertion order; got:\n{code}"
    );
    assert!(
        !code.contains("vacate(order_head_);"),
        "reject policy must NOT evict"
    );
}

#[test]
fn cpp_sorted_ordering_links_each_entry_by_its_key() {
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
        Language::Cpp,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert!(
        code.contains("        link_by_key(slot);\n")
            && !code.contains("        link_after(slot, order_tail_);\n"),
        "a sorted table links an entry by its key, not after the last; got:\n{code}"
    );
    assert!(
        code.contains("        const auto key = slots_[slot].key_expr_id();\n")
            && code.contains(
                "        while (after != ORDER_NONE && key < slots_[after].key_expr_id()) {\n            after = order_prev_[after];\n"
            ),
        "a sorted table links an entry after every entry whose key is not above its own; got:\n{code}"
    );
    assert!(
        code.contains("        const std::uint32_t next = order_next_[slot];\n"),
        "a sorted table walks its list; got:\n{code}"
    );
}

#[test]
fn cpp_overflow_oldest_wins_evicts() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>oldest-wins</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::Cpp,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // The entries' insertion order is an intrusive doubly linked list over
    // the slots: an insert links at the tail, a vacate unlinks, and an
    // overflow evicts the head (docs/adr/0154, item 7 of its amendment).
    assert!(
        code.contains("void link_after(std::size_t slot, std::uint32_t after)")
            && code.contains("void unlink(std::size_t slot)"),
        "oldest-wins must emit the insertion-order helpers; got:\n{code}"
    );
    assert!(
        code.contains("        link_after(slot, order_tail_);\n")
            && code.contains("        unlink(slot);\n"),
        "insert must link its slot and vacate unlink it; got:\n{code}"
    );
    assert!(
        code.contains(
            "while (slot == CAPACITY && order_head_ != ORDER_NONE) {\n            vacate(order_head_);"
        ),
        "oldest-wins must evict the head of the insertion order; got:\n{code}"
    );
}

#[test]
fn cpp_use_after_remove_branches_present() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::Cpp,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    let needle = "if (generation_[slot] != handle.generation) ";
    let occurrences = code.matches(needle).count();
    assert!(
        occurrences >= 2,
        "expected generation check in both remove() and get() (>= 2); found {occurrences}"
    );
    // remove() moves the slot's generation on, to the retired one at the
    // last, and an insert never takes a retired slot.
    assert!(code.contains("generation_[slot] = next_generation(generation_[slot]);"));
    assert!(code.contains(
        "return generation == GENERATION_RETIRED ? GENERATION_RETIRED : generation + 1;"
    ));
    assert!(code.contains(
        "if (!bitmap_.test(slot) && generation_[slot] != GENERATION_RETIRED) return slot;"
    ));
}

// ═══════════════════════════════════════════════════════════════
// ── Kotlin backend ─────────────────────────────────────────────
// ═══════════════════════════════════════════════════════════════

#[test]
fn kotlin_happy_compile_const_no_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::Kotlin,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // Package + cross-doc import.
    assert!(code.contains("package com.sce.generated.local_sub_table"));
    assert!(code.contains("import com.sce.generated.subscription_entry.SubscriptionEntry"));

    // Capacity literal.
    assert!(code.contains("const val CAPACITY: Int = 8"));

    // Handle: SCE's one generational index, the slot's number and its
    // 64-bit generation (docs/adr/0154 as accepted).
    assert!(code.contains("data class LocalSubTableHandle(val slot: UInt, val generation: ULong)"));
    assert!(code.contains("const val GENERATION_RETIRED: ULong = ULong.MAX_VALUE"));
    assert!(!code.contains("SLOT_BITS") && !code.contains("GEN_MASK"));

    // Spec line 2595: Array<T?>(N) + BooleanArray(N) + LongArray(N).
    assert!(code.contains("private val slots: Array<SubscriptionEntry?> = arrayOfNulls(CAPACITY)"));
    assert!(code.contains("private val occupied: BooleanArray = BooleanArray(CAPACITY)"));
    assert!(code.contains("private val generation: LongArray = LongArray(CAPACITY)"));

    // Iterable<T> conformance (spec line 2633).
    assert!(code.contains("class LocalSubTable : Iterable<SubscriptionEntry>"));
    assert!(code.contains("override fun iterator(): Iterator<SubscriptionEntry>"));

    // Operations contract.
    assert!(code.contains("fun insert(elem: SubscriptionEntry): LocalSubTableInsertResult"));
    assert!(code.contains("fun remove(handle: LocalSubTableHandle): Boolean"));
    assert!(code.contains("fun get(handle: LocalSubTableHandle): SubscriptionEntry?"));
    assert!(code.contains("fun capacity(): Int = CAPACITY"));
    assert!(code.contains("fun len(): Int = count"));

    // No findByIndex method (no <sce:index-by>).
    assert!(
        !code.contains("fun findByIndex("),
        "no <sce:index-by> means no findByIndex method emit"
    );
}

#[test]
fn kotlin_happy_compile_const_with_index_by() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        16,
        "\n  <sce:index-by field=\"key_expr_id\"/>",
    );
    let code = compile_pair_for(
        Language::Kotlin,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // findByIndex with `UInt` key (kotlin_type(SceType::Uint32) = "UInt").
    assert!(
        code.contains("fun findByIndex(key: UInt): LocalSubTableHandle?"),
        "expected findByIndex(key: UInt); got:\n{code}"
    );
    assert!(
        code.contains("elem.key_expr_id == key"),
        "expected `elem.key_expr_id == key` comparison body"
    );
}

/// An element the Kotlin backend prints from its plan holds a byte string and a
/// text in the value class of its bound (docs/adr/0081 §2), so `findByIndex`
/// reads the index out of it: a byte string by its content, as a `ByteArray`'s
/// `==` compares identity, and a text as its `String`.
///
/// Turns red where `kotlin_index_by_match` compares the element's field with
/// `==` whatever its type, or where the orchestrator stops threading
/// `element_kotlin_printed` into the collection's resolution.
#[test]
fn kotlin_index_by_reads_a_printed_elements_text_or_bytes_out_of_its_class() {
    let codec = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="named_entry" version="1.0">
  <datamodel>
    <data id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="payload" sce:type="bytes" sce:byte="1" sce:bit-size="length-ref" sce:length-field="len" sce:max-size="32"/>
  </datamodel>
</scxml>"##;
    let bc = bc_doc(
        "named_table",
        "named_entry",
        8,
        "\n  <sce:index-by field=\"payload\"/>",
    );
    let code = compile_pair_for(
        Language::Kotlin,
        &bc,
        codec,
        "named_entry.scxml",
        "named_table.scxml",
    );
    assert!(
        code.contains("fun findByIndex(key: ByteArray): NamedTableHandle?"),
        "expected findByIndex(key: ByteArray); got:\n{code}"
    );
    assert!(
        code.contains("if (elem.payload.bytes.contentEquals(key)) {"),
        "expected the index read out of the element's class by content; got:\n{code}"
    );

    let codec = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="labelled_entry" version="1.0">
  <datamodel>
    <data id="len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <data id="label" sce:type="string" sce:byte="1" sce:bit-size="length-ref" sce:length-field="len" sce:max-size="16"/>
  </datamodel>
</scxml>"##;
    let bc = bc_doc(
        "labelled_table",
        "labelled_entry",
        8,
        "\n  <sce:index-by field=\"label\"/>",
    );
    let code = compile_pair_for(
        Language::Kotlin,
        &bc,
        codec,
        "labelled_entry.scxml",
        "labelled_table.scxml",
    );
    assert!(
        code.contains("if (elem.label.text == key) {"),
        "expected the index read out of the element's class as its text; got:\n{code}"
    );
}

#[test]
fn kotlin_overflow_reject_emits_err_return() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>reject</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::Kotlin,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert!(
        code.contains("return LocalSubTableInsertResult.Err"),
        "reject policy must return InsertResult.Err; got:\n{code}"
    );
    // The default ordering is `insertion`, so the table keeps its insertion
    // order and walks it (docs/adr/0154, item 7 of its amendment), but a
    // reject table evicts nothing.
    assert!(
        code.contains("        linkAfter(freeSlot, orderTail)\n")
            && code.contains("        unlink(slotIdx)\n"),
        "an insertion-ordered table keeps its insertion order under any policy; got:\n{code}"
    );
    assert!(
        code.contains("        val next = orderNext[slot.toInt()]\n"),
        "an insertion-ordered table walks its insertion order; got:\n{code}"
    );
    assert!(
        !code.contains("vacate(orderHead)"),
        "reject policy must NOT evict"
    );
}

#[test]
fn kotlin_sorted_ordering_links_each_entry_by_its_key() {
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
        Language::Kotlin,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert!(
        code.contains("        linkByKey(freeSlot)\n")
            && !code.contains("        linkAfter(freeSlot, orderTail)\n"),
        "a sorted table links an entry by its key, not after the last; got:\n{code}"
    );
    assert!(
        code.contains("        val key = slots[slotIdx]!!.key_expr_id\n")
            && code.contains(
                "        while (after != NO_SLOT && key < slots[after]!!.key_expr_id) after = orderPrev[after]\n"
            ),
        "a sorted table links an entry after every entry whose key is not above its own; got:\n{code}"
    );
    assert!(
        code.contains("        val next = orderNext[slot.toInt()]\n"),
        "a sorted table walks its list; got:\n{code}"
    );
}

#[test]
fn kotlin_overflow_oldest_wins_evicts() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>oldest-wins</sce:on-overflow>",
    );
    let code = compile_pair_for(
        Language::Kotlin,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    // The entries' insertion order is an intrusive doubly linked list over
    // the slots (docs/adr/0154, item 7 of its amendment).
    assert!(
        code.contains("private fun linkAfter(slotIdx: Int, after: Int)")
            && code.contains("private fun unlink(slotIdx: Int)"),
        "oldest-wins must emit the insertion-order helpers; got:\n{code}"
    );
    assert!(
        code.contains("        linkAfter(freeSlot, orderTail)\n")
            && code.contains("        unlink(slotIdx)\n"),
        "insert must link its slot and vacate unlink it; got:\n{code}"
    );
    assert!(
        code.contains(
            "while (freeSlot < 0 && orderHead != NO_SLOT) {\n            vacate(orderHead)"
        ),
        "oldest-wins must evict the head of the insertion order; got:\n{code}"
    );
}

#[test]
fn kotlin_use_after_remove_branches_present() {
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair_for(
        Language::Kotlin,
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    let needle = "if (generationOf(slotIdx) != handle.generation)";
    let occurrences = code.matches(needle).count();
    assert!(
        occurrences >= 2,
        "expected generation check in both remove() and get() (>= 2); found {occurrences}"
    );
    // A freed slot's generation moves on and stops at the retired one, and
    // an insert never takes a retired slot.
    assert!(
        code.contains("if (gen != GENERATION_RETIRED) generation[slotIdx] = (gen + 1uL).toLong()")
    );
    assert!(code.contains(
        "if (!occupied[slotIdx] && generationOf(slotIdx) != GENERATION_RETIRED) return slotIdx"
    ));
}

// ═══════════════════════════════════════════════════════════════
// ── Cross-backend invariants ───────────────────────────────────
// ═══════════════════════════════════════════════════════════════

#[test]
fn capacity_literal_sweep_all_backends() {
    // CompileConst N → CAPACITY emit literal for every backend that
    // ships a γ-stage template. Sweep includes edge values (1) and
    // common bounded-collection sizes (8, 64, 1024).
    for n in [1u32, 8, 64, 1024] {
        let codec = codec_doc("subscription_entry");
        let bc = bc_doc("local_sub_table", "subscription_entry", n, "");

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
    }
}

#[test]
fn cpp_kotlin_element_type_procedure_emits() {
    // Procedure element-type with a `ulong` internal field exercises
    // SceType::Uint64 → cpp_type "uint64_t" / kotlin_type "ULong"
    // dispatch via the shared resolver's abstract SceType plumbing.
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

    // Cpp emit: `find_by_index(const uint64_t& key)`.
    let cpp_outputs = compile_scxml_with_imports(
        &[],
        &[proc_path.as_path(), bc_path.as_path()],
        &template_dir(Language::Cpp),
        Language::Cpp,
        &ForgeCompileOptions::default(),
        None,
    )
    .expect("cpp orchestrator codegen succeeds");
    let cpp_body = cpp_outputs
        .iter()
        .find(|(name, _)| name == "reassembly_table.scxml")
        .expect("cpp BC output present")
        .1
        .files
        .iter()
        .map(|(_, c)| c.clone())
        .collect::<Vec<_>>()
        .join("\n\n");
    assert!(cpp_body.contains("#include \"frame_record.h\""));
    assert!(cpp_body
        .contains("std::optional<ReassemblyTableHandle> find_by_index(const uint64_t& key) const"));

    // Kotlin emit: `findByIndex(key: ULong)`.
    let kt_outputs = compile_scxml_with_imports(
        &[],
        &[proc_path.as_path(), bc_path.as_path()],
        &template_dir(Language::Kotlin),
        Language::Kotlin,
        &ForgeCompileOptions::default(),
        None,
    )
    .expect("kotlin orchestrator codegen succeeds");
    let kt_body = kt_outputs
        .iter()
        .find(|(name, _)| name == "reassembly_table.scxml")
        .expect("kotlin BC output present")
        .1
        .files
        .iter()
        .map(|(_, c)| c.clone())
        .collect::<Vec<_>>()
        .join("\n\n");
    assert!(kt_body.contains("import com.sce.generated.frame_record.FrameRecord"));
    assert!(kt_body.contains("fun findByIndex(key: ULong): ReassemblyTableHandle?"));
}

// `template_ships_matrix_flips` (the γ3-stage drift guard) was
// superseded by `template_ships_matrix_fully_closed` in
// `c6_bounded_collection_gamma4.rs` after γ4 closed the matrix —
// all 6 backends now emit, so a per-backend split assertion in the
// γ3 file would assert `TemplateMissing` for Go/Python/C11 and fail.
// The γ4 successor asserts the closed state (all 6 = Emit), which
// is the only invariant worth pinning post-γ4.
