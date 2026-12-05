//! Bounded-collection Rust template emit integration tests.
//!
//! Per SCE Protocol-Synthesis RFC §synth-5-L lines 2557-2672, this suite covers
//! the Rust backend emit for `<scxml sce:kind="bounded-
//! collection">`. The template emits a slot table over
//! `Vec<Option<T>>` (std) / `heapless::Vec<Option<T>, N>` (no_std),
//! a `[u64; CAPACITY]` generation array, a `[u32; (CAPACITY+31)/32]`
//! occupancy bitmap, and the operations contract from spec lines
//! 2626-2636 (`insert` / `remove` / `get` / `find_by_index` /
//! `iter` / `len` / `capacity`). Handle is SCE's one generational
//! index, `sce_forge_runtime::portable::SlotIndex` (docs/adr/0154): a
//! slot whose generation would reach `SlotIndex::RETIRED` is retired.
//!
//! Test strategy follows the existing `rust_golden_syn_gate`
//! precedent in `forge_conformance.rs`: parse the emitted Rust
//! through `syn::parse_file` to confirm syntactic validity, then
//! grep for emit-shape invariants. This is cheaper than standing
//! up rustc and catches the template-layer regressions that matter
//! for codegen correctness.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use tempfile::tempdir;

use sce_build::compile_forge_with_deploy;
use sce_build::compile_scxml_with_imports;
use sce_build::generator::Language;
use sce_build::mesh::deploy::parse_deploy_str;
use sce_build::DocumentLabel;
use sce_build::ForgeCompileOptions;

fn template_dir() -> PathBuf {
    sce_build::find_template_dir_for(Language::Rust)
}

fn write_doc(dir: &Path, basename: &str, content: &str) -> PathBuf {
    let path = dir.join(basename);
    fs::write(&path, content).expect("write doc");
    path
}

/// Two-field codec used as element-type. The `key_expr_id: uint32`
/// field is the index-by target in the `with_index_by` scenarios.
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

/// Bounded-collection doc builder. The `extras` slot lets each test
/// inject `<sce:index-by>` / `<sce:on-overflow>` / `<sce:ordering>` /
/// `<sce:concurrency>` lines without rebuilding the full XML.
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

/// Compile a codec + BC pair through `compile_scxml_with_imports`
/// and return the generated Rust source for the BC. Panics on any
/// validator or codegen failure.
fn compile_pair(bc_xml: &str, codec_xml: &str, codec_basename: &str, bc_basename: &str) -> String {
    let dir = tempdir().expect("tempdir");
    let codec = write_doc(dir.path(), codec_basename, codec_xml);
    let bc = write_doc(dir.path(), bc_basename, bc_xml);
    let outputs = compile_scxml_with_imports(
        &[],
        &[codec.as_path(), bc.as_path()],
        &template_dir(),
        Language::Rust,
        &ForgeCompileOptions::default(),
        None,
    )
    .expect("orchestrator codegen succeeds");

    // Find the BC's emission by filename.
    let bc_output = outputs
        .iter()
        .find(|(name, _)| name == bc_basename)
        .unwrap_or_else(|| {
            panic!(
                "BC output not present; got entries: {:?}",
                outputs.iter().map(|(n, _)| n).collect::<Vec<_>>()
            )
        });
    // GeneratedOutput.files is a `Vec<(String, String)>`; the BC
    // template emits a single file. Pull its body verbatim.
    let body = bc_output
        .1
        .files
        .iter()
        .map(|(_, content)| content.clone())
        .collect::<Vec<_>>()
        .join("\n\n");
    body
}

fn assert_parses(label: &str, code: &str) {
    if let Err(e) = syn::parse_file(code) {
        panic!("{label}: emit does not parse as Rust: {e}\n--- code ---\n{code}");
    }
}

// ─── 1. happy_compile_const_no_index_by ─────────────────────────────

#[test]
fn happy_compile_const_no_index_by() {
    // CompileConst capacity + no index-by + default policies.
    // Verifies the baseline emit shape: Handle struct, OverflowError
    // struct, insert/remove/get/iter/len/capacity methods, the
    // element-type import, and the bitmap/generation arrays.
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair(
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert_parses("happy_compile_const_no_index_by", &code);

    // Element-type import (spec lines 2583-2584).
    assert!(
        code.contains("use super::subscription_entry::SubscriptionEntry;"),
        "expected `use super::subscription_entry::SubscriptionEntry;` in emit; got:\n{code}"
    );

    // CAPACITY const carries the schema value.
    assert!(
        code.contains("pub const CAPACITY: usize = 8;"),
        "expected `pub const CAPACITY: usize = 8;` in emit"
    );

    // Handle: SCE's one generational index.
    assert!(
        code.contains("pub type LocalSubTableHandle = ::sce_forge_runtime::portable::SlotIndex;")
    );

    // Operations contract (spec lines 2626-2636).
    assert!(code.contains(
        "pub fn insert(&mut self, elem: SubscriptionEntry) -> \
         Result<LocalSubTableHandle, LocalSubTableOverflowError>"
    ));
    assert!(code.contains("pub fn remove(&mut self, handle: LocalSubTableHandle) -> bool"));
    assert!(code
        .contains("pub fn get(&self, handle: LocalSubTableHandle) -> Option<&SubscriptionEntry>"));
    assert!(code.contains("pub fn iter(&self) -> impl Iterator<Item = &SubscriptionEntry>"));
    assert!(code.contains("pub fn len(&self) -> usize"));
    assert!(code.contains("pub const fn capacity() -> usize"));

    // No find_by_index method (the comment in the file header
    // mentions the method by name as part of the operations contract
    // docstring — only the `pub fn find_by_index` definition needs
    // to be absent under no index-by).
    assert!(
        !code.contains("pub fn find_by_index"),
        "no <sce:index-by> means no `pub fn find_by_index` method emit"
    );

    // cfg-conditional backing storage (spec line 2588), keyed on the
    // consuming crate's ADDITIVE `std` feature (docs/adr/0053): the heap
    // backing is what `std` adds, and the heapless one is its absence. A
    // `no_std` feature that removed the heap is the shape a unified Cargo
    // build cannot hold, so its spelling must not come back.
    assert!(code.contains(
        "#[cfg(feature = \"std\")]\ntype LocalSubTableBacking = ::std::vec::Vec<Option<SubscriptionEntry>>;"
    ));
    assert!(code.contains(
        "#[cfg(not(feature = \"std\"))]\ntype LocalSubTableBacking = ::sce_forge_runtime::heapless::Vec"
    ));
    assert!(
        !code.contains("feature = \"no_std\""),
        "the emitted collection must not read a subtracting `no_std` feature"
    );
    assert!(code.contains("::std::vec::Vec<Option<SubscriptionEntry>>"));
    // Reached through the runtime's re-export, not as `::heapless`. This
    // alias is private and no public signature exposes a heapless type, so
    // naming the crate directly would oblige every consumer to declare a
    // dependency for code they never wrote. Asserted in the full form
    // because the bare `::heapless::Vec<…>` spelling is a substring of the
    // re-exported one — a check for the short form passes either way and
    // would not notice the regression.
    assert!(
        code.contains("::sce_forge_runtime::heapless::Vec<Option<SubscriptionEntry>, CAPACITY>")
    );

    // Generation array + occupancy bitmap.
    assert!(code.contains("generation: [u64; CAPACITY]"));
    assert!(code.contains("bitmap: [u32; BITMAP_WORDS]"));
    assert!(code.contains("const BITMAP_WORDS: usize = (CAPACITY + 31) / 32;"));
}

// ─── 2. happy_compile_const_with_index_by ─────────────────────────────

#[test]
fn happy_compile_const_with_index_by() {
    // CompileConst + <sce:index-by field="key_expr_id"/>. Verifies
    // that find_by_index emits with the resolved Rust type (`u32`
    // from the codec's `key_expr_id: uint32` field).
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        16,
        "\n  <sce:index-by field=\"key_expr_id\"/>",
    );
    let code = compile_pair(
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert_parses("happy_compile_const_with_index_by", &code);

    // find_by_index emits with `&u32` (spec line 2632 + codec field
    // type resolved by orchestrator).
    assert!(
        code.contains("pub fn find_by_index(&self, key: &u32) -> Option<LocalSubTableHandle>"),
        "expected typed find_by_index over &u32; got:\n{code}"
    );

    // The field name appears in the comparison body.
    assert!(
        code.contains("&elem.key_expr_id == key"),
        "expected `&elem.key_expr_id == key` comparison body"
    );
}

// ─── 3. capacity_const_matches_schema ─────────────────────────────────

#[test]
fn capacity_const_matches_schema() {
    // Two different `<sce:capacity const="N">` values must lower to
    // distinct `CAPACITY: usize = N` literals in two different emits.
    for n in [1u32, 7, 64, 1024] {
        let codec = codec_doc("subscription_entry");
        let bc = bc_doc("local_sub_table", "subscription_entry", n, "");
        let code = compile_pair(
            &bc,
            &codec,
            "subscription_entry.scxml",
            "local_sub_table.scxml",
        );
        assert_parses(&format!("capacity_const_matches_schema_n={n}"), &code);
        let needle = format!("pub const CAPACITY: usize = {n};");
        assert!(
            code.contains(&needle),
            "expected `{needle}` for capacity={n}; got:\n{code}"
        );
    }
}

// ─── 4. overflow_reject_emits_err_return ──────────────────────────────

#[test]
fn overflow_reject_emits_err_return() {
    // `<sce:on-overflow>reject</sce:on-overflow>`: insert's full-table
    // arm must end in `Err(...OverflowError)` — no eviction code.
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>reject</sce:on-overflow>",
    );
    let code = compile_pair(
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert_parses("overflow_reject_emits_err_return", &code);
    assert!(
        code.contains("Err(LocalSubTableOverflowError)"),
        "reject policy must emit `Err(...OverflowError)`; got:\n{code}"
    );
    // The default ordering is `insertion`, so the table keeps its insertion
    // order and walks it (docs/adr/0154, item 7 of its amendment), but a
    // reject table evicts nothing.
    assert!(
        code.contains("order: ::sce_forge_runtime::portable::SlotOrder<CAPACITY>,"),
        "an insertion-ordered table keeps its insertion order under any policy; got:\n{code}"
    );
    assert!(
        code.contains("        self.order.after(slot).map(|next| next as u32)\n"),
        "an insertion-ordered table walks its insertion order; got:\n{code}"
    );
    assert!(
        code.contains("        self.order.push_last(slot);\n"),
        "an insertion-ordered table links each entry after the last; got:\n{code}"
    );
    assert!(
        !code.contains("while let Some(oldest) = self.order.first()"),
        "reject policy must NOT evict"
    );
}

// ─── 4b. sorted_ordering_links_each_entry_by_its_key ──────────────────

#[test]
fn sorted_ordering_links_each_entry_by_its_key() {
    // Under `sorted-by(index-by)` the table keeps its entries in the
    // ascending order of the index field, ties in insertion order, in the
    // same runtime list an insertion-ordered table keeps, and walks that
    // list (docs/adr/0154, item 7 of its amendment).
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:index-by field=\"key_expr_id\"/>\n  <sce:ordering>sorted-by(index-by)</sce:ordering>",
    );
    let code = compile_pair(
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert_parses("sorted_ordering_links_each_entry_by_its_key", &code);
    assert!(
        code.contains("order: ::sce_forge_runtime::portable::SlotOrder<CAPACITY>,"),
        "a sorted table keeps its order in the runtime's list; got:\n{code}"
    );
    assert!(
        code.contains(
            "        let key = |at: usize| slots[at].as_ref().map(|elem| elem.key_expr_id);\n"
        ) && code.contains("        self.order.insert_ordered(slot, |other| key(other) <= own);\n"),
        "a sorted table links an entry after every entry whose key is not above its own; got:\n{code}"
    );
    assert!(
        !code.contains("self.order.push_last(slot)"),
        "a sorted table does not link by insertion; got:\n{code}"
    );
    assert!(
        code.contains("        self.order.after(slot).map(|next| next as u32)\n"),
        "a sorted table walks its list; got:\n{code}"
    );
    assert!(code.contains("pub fn walk(&self) -> impl Iterator<Item = u32> + '_"));
}

/// The enumeration the enum-keyed sorted table is keyed by: a closed set of
/// `uint8` values that does not start at zero.
const SESSION_STATE_ENUM: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="enum_session_state" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="defaultSession" value="1"/>
      <sce:variant name="programming" value="2"/>
      <sce:variant name="safetySystem" value="64"/>
    </data>
  </datamodel>
</scxml>"##;

/// A codec of one field, `key`, declared by `field`, which `imports` may
/// bring a type into scope for.
fn keyed_codec_doc(name: &str, imports: &str, field: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}" version="1.0">{imports}
  <datamodel>
    {field}
  </datamodel>
</scxml>"##
    )
}

/// Generate for Rust a table of four slots over the codec `codec_xml`, sorted
/// by its `key`, beside the enumeration a key of an enum's type imports.
fn compile_sorted_by_key(codec_xml: &str) -> Result<String, String> {
    let dir = tempdir().expect("tempdir");
    let states = write_doc(dir.path(), "enum_session_state.scxml", SESSION_STATE_ENUM);
    let codec = write_doc(dir.path(), "keyed_entry.scxml", codec_xml);
    let bc = write_doc(
        dir.path(),
        "keyed_table.scxml",
        &bc_doc(
            "keyed_table",
            "keyed_entry",
            4,
            "\n  <sce:index-by field=\"key\"/>\n  <sce:ordering>sorted-by(index-by)</sce:ordering>",
        ),
    );
    let outputs = compile_scxml_with_imports(
        &[],
        &[states.as_path(), codec.as_path(), bc.as_path()],
        &template_dir(),
        Language::Rust,
        &ForgeCompileOptions::default(),
        None,
    )
    .map_err(|e| e.error.to_string())?;
    let (_, table) = outputs
        .iter()
        .find(|(name, _)| name == "keyed_table.scxml")
        .expect("the table's output is present");
    Ok(table
        .files
        .iter()
        .map(|(_, content)| content.as_str())
        .collect::<Vec<_>>()
        .join("\n\n"))
}

// ─── 4c. sorted_ordering_over_an_enum_compares_its_underlying_value ───

#[test]
fn sorted_ordering_over_an_enum_compares_its_underlying_value() {
    // A Rust enum's derives promise no order, so a table sorted by a key of
    // an enum's type compares the key's underlying value (docs/adr/0154,
    // item 7 of its amendment).
    let codec = keyed_codec_doc(
        "keyed_entry",
        "\n  <sce:import src=\"enum_session_state.scxml\" kind=\"enum\" as=\"enum_session_state\"/>",
        r#"<sce:field id="key" sce:type="enum:enum_session_state" sce:byte="0" sce:bit-size="8"/>"#,
    );
    let code = compile_sorted_by_key(&codec).expect("a table sorted by an enum's value generates");
    assert_parses(
        "sorted_ordering_over_an_enum_compares_its_underlying_value",
        &code,
    );
    assert!(
        code.contains(
            "        let key = |at: usize| slots[at].as_ref().map(|elem| elem.key.to_underlying());\n"
        ),
        "a table sorted by an enum compares its underlying value; got:\n{code}"
    );
}

// ─── 4d. sorted_ordering_over_a_float_is_refused ──────────────────────

#[test]
fn sorted_ordering_over_a_float_is_refused() {
    // A float has no order every backend reads alike (a NaN), so a table
    // sorted by one is refused by name before any backend renders it
    // (`collection/ordering-sorted-index-not-orderable`, docs/adr/0154,
    // item 7 of its amendment).
    let codec = keyed_codec_doc(
        "keyed_entry",
        "",
        r#"<sce:field id="key" sce:type="float32" sce:byte="0" sce:bit-size="32"/>"#,
    );
    let error = compile_sorted_by_key(&codec).expect_err("a table sorted by a float is refused");
    assert!(
        error.contains("bounded-collection 'keyed_table'")
            && error.contains("a field of type `float32` on element-type 'keyed_entry'")
            && error.contains("so the field is an integer or an enumeration"),
        "the refusal names the table and the key's type; got: {error}"
    );
}

// ─── 5. overflow_oldest_wins_evicts ────────────────────────────────────

#[test]
fn overflow_oldest_wins_evicts() {
    // `<sce:on-overflow>oldest-wins</sce:on-overflow>` combined with
    // the default `<sce:ordering>insertion`. insert's full-table arm
    // must evict the head of the table's insertion order, the runtime's
    // `SlotOrder` (docs/adr/0154, item 7 of its amendment), moving
    // its slot's generation on, and take the slot it frees; it answers
    // `Err` only after the evictions, when every slot is retired.
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc(
        "local_sub_table",
        "subscription_entry",
        4,
        "\n  <sce:on-overflow>oldest-wins</sce:on-overflow>",
    );
    let code = compile_pair(
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert_parses("overflow_oldest_wins_evicts", &code);
    assert!(
        code.contains("order: ::sce_forge_runtime::portable::SlotOrder<CAPACITY>,"),
        "oldest-wins must hold the runtime's insertion order; got:\n{code}"
    );
    assert!(
        code.contains("        self.order.push_last(slot);\n")
            && code.contains("        self.order.unlink(slot);\n"),
        "take must link its slot and vacate unlink it; got:\n{code}"
    );
    let insert_start = code
        .find("pub fn insert")
        .expect("insert method must exist");
    let insert_end = insert_start
        + code[insert_start..]
            .find("    pub fn remove")
            .expect("remove method must follow insert");
    let insert_body = &code[insert_start..insert_end];
    let evict = insert_body
        .find("while let Some(oldest) = self.order.first() {\n            self.vacate(oldest);")
        .unwrap_or_else(|| panic!("oldest-wins must evict the oldest entry; got:\n{insert_body}"));
    // The table refuses only once no entry is left to evict, which is a
    // table whose every slot is retired.
    let refuse = insert_body
        .find("Err(LocalSubTableOverflowError)")
        .expect("insert() refuses a table whose every slot is retired");
    assert!(
        evict < refuse,
        "oldest-wins insert() must evict before it refuses; got:\n{insert_body}"
    );
}

// ─── 6. handle_is_sces_one_slot_index ───────────────────────────────

#[test]
fn handle_is_sces_one_slot_index() {
    // The Handle is SCE's one generational index (docs/adr/0154 as
    // accepted): an alias of the runtime's `SlotIndex`, a 64-bit
    // generation per slot, and no packing of the collection's own.
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair(
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert_parses("handle_is_sces_one_slot_index", &code);
    assert!(
        code.contains("pub type LocalSubTableHandle = ::sce_forge_runtime::portable::SlotIndex;")
    );
    assert!(code.contains("generation: [u64; CAPACITY]"));
    assert!(code.contains("CAPACITY < u32::MAX as usize"));
    for packed in [
        "SLOT_BITS",
        "GEN_BITS",
        "SLOT_MASK",
        "GEN_MASK",
        "pub struct LocalSubTableHandle",
    ] {
        assert!(
            !code.contains(packed),
            "the collection must not pack a handle of its own (`{packed}`); got:\n{code}"
        );
    }
}

// ─── 7. use_after_remove_branches_present ──────────────────────────────

#[test]
fn use_after_remove_branches_present() {
    // The generation check must appear in both `remove` and `get`
    // (spec lines 2630-2631 + 2638-2639). This is the use-after-
    // remove invariant — a stale handle whose generation no longer
    // matches the slot's current generation must return false /
    // None.
    let codec = codec_doc("subscription_entry");
    let bc = bc_doc("local_sub_table", "subscription_entry", 8, "");
    let code = compile_pair(
        &bc,
        &codec,
        "subscription_entry.scxml",
        "local_sub_table.scxml",
    );

    assert_parses("use_after_remove_branches_present", &code);
    let needle = "if self.generation[slot] != handle.generation {";
    let occurrences = code.matches(needle).count();
    assert!(
        occurrences >= 2,
        "expected generation check in both remove() and get() (>= 2 occurrences); \
         found {occurrences}\n--- code ---\n{code}"
    );
    // remove moves the slot's generation on, to the retired one at the
    // last, and an insert never takes a retired slot.
    assert!(code.contains(
        "self.generation[slot] = LocalSubTableHandle::next_generation(self.generation[slot]);"
    ));
    assert!(code.contains("if !LocalSubTableHandle::is_retired(self.generation[slot]) {"));
}

// ─── 8. deploy_key_resolves_into_emit ───────────────────────────────────

#[test]
fn deploy_key_resolves_into_emit() {
    // `<sce:capacity source="deploy" key="machines.<m>.limits.<k>"/>`
    // routes through compile_forge_with_deploy. γ1 validates the
    // limit exists; γ2 populates the resolved value into options;
    // the render layer lowers it to `CAPACITY: usize = <value>`.
    let bc = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="bounded-collection" name="local_sub_table" version="1.0">
  <sce:element-type>subscription_entry</sce:element-type>
  <sce:capacity source="deploy" key="machines.mcu_node.limits.local_subscriptions"/>
</scxml>"##;
    let deploy_yaml = r##"
version: "1.0"
topology:
  ecu1:
    machines:
      mcu_node:
        source: mcu_node.scxml
        limits:
          local_subscriptions: 42
"##;
    let deploy = parse_deploy_str(deploy_yaml).expect("deploy parses");
    let out = compile_forge_with_deploy(
        bc,
        DocumentLabel::symmetric("local_sub_table"),
        Language::Rust,
        Some(&deploy),
        Some("mcu_node"),
    );
    let output = match out {
        Ok(o) => o,
        Err(e) => panic!("deploy-key BC must emit cleanly; got: {:?}", e.error),
    };
    let body = output
        .files
        .iter()
        .map(|(_, c)| c.clone())
        .collect::<Vec<_>>()
        .join("\n\n");
    assert_parses("deploy_key_resolves_into_emit", &body);
    assert!(
        body.contains("pub const CAPACITY: usize = 42;"),
        "expected resolved capacity `= 42` in emit; got:\n{body}"
    );
}

// ─── 9. element_type_procedure_emits ────────────────────────────────────

#[test]
fn element_type_procedure_emits() {
    // `<sce:element-type>` resolving to a procedure (not a codec)
    // still emits the `use super::<snake>::<Pascal>;` import; the
    // index-by field type comes from the procedure's inputs /
    // internals slice.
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
    let outputs = compile_scxml_with_imports(
        &[],
        &[proc_path.as_path(), bc_path.as_path()],
        &template_dir(),
        Language::Rust,
        &ForgeCompileOptions::default(),
        None,
    )
    .expect("orchestrator codegen succeeds");
    let bc_output = outputs
        .iter()
        .find(|(name, _)| name == "reassembly_table.scxml")
        .expect("BC output present");
    let body = bc_output
        .1
        .files
        .iter()
        .map(|(_, c)| c.clone())
        .collect::<Vec<_>>()
        .join("\n\n");

    assert_parses("element_type_procedure_emits", &body);
    assert!(body.contains("use super::frame_record::FrameRecord;"));
    // checksum is `uint64` → emitted as `&u64`.
    assert!(
        body.contains("pub fn find_by_index(&self, key: &u64) -> Option<ReassemblyTableHandle>"),
        "expected typed find_by_index over &u64 (from procedure's internal field); got:\n{body}"
    );
}

// ─── Retirement, run on a real compiler ─────────────────────────────

/// What a table's test appended to its generated module reads: its private
/// generation array is placed at the last generation directly, as 2^64 - 1
/// removes would leave it.
const RETIRE_ON_REMOVE: &str = r#"
#[cfg(test)]
mod retirement {
    use super::*;

    /// A slot whose generation would reach the retired one is retired by
    /// the remove that would move it there: never taken again, and counted
    /// as taken toward the capacity. A wrap to 0 would take it again, and a
    /// handle of generation 0 would read the entry that took it.
    #[test]
    fn a_slot_at_its_last_generation_is_retired_by_its_remove() {
        let mut table = LocalSubTable::new();
        table.generation[0] = LocalSubTableHandle::RETIRED - 1;
        let last = table.insert(SubscriptionEntry::default()).expect("a slot at its last generation is taken");
        assert_eq!((last.slot, last.generation), (0, LocalSubTableHandle::RETIRED - 1));
        assert!(table.remove(last));
        assert_eq!(table.generation[0], LocalSubTableHandle::RETIRED, "retired, not wrapped to 0");
        assert!(table.get(last).is_none());
        let next = table.insert(SubscriptionEntry::default()).expect("a free slot is left");
        assert_eq!(next.slot, 1, "an insert skips the retired slot");
        assert!(table.get(LocalSubTableHandle::new(0, 0)).is_none());
        assert!(!table.remove(LocalSubTableHandle::new(0, LocalSubTableHandle::RETIRED)));
        for _ in 2..CAPACITY {
            table.insert(SubscriptionEntry::default()).expect("every slot but the retired one is taken");
        }
        assert_eq!(table.len(), CAPACITY - 1);
        assert!(table.insert(SubscriptionEntry::default()).is_err(), "the retired slot counts as taken");
    }
}
"#;

/// The same, for an eviction under `oldest-wins`: an eviction that retires its slot
/// evicts the next oldest, and only a table whose every slot is retired refuses.
const RETIRE_ON_EVICTION: &str = r#"
#[cfg(test)]
mod retirement {
    use super::*;

    #[test]
    fn an_eviction_that_retires_its_slot_evicts_the_next_oldest() {
        let mut table = RecentSubTable::new();
        table.generation[0] = RecentSubTableHandle::RETIRED - 1;
        let first = table.insert(SubscriptionEntry::default()).expect("first");
        let second = table.insert(SubscriptionEntry::default()).expect("second");
        assert_eq!((first.slot, second.slot), (0, 1));
        let third = table.insert(SubscriptionEntry::default()).expect("oldest-wins evicts");
        assert_eq!(table.generation[0], RecentSubTableHandle::RETIRED, "the first eviction retires slot 0");
        assert_eq!((third.slot, third.generation), (1, 1), "the next oldest gives its slot");
        assert!(table.get(first).is_none() && table.get(second).is_none());
        assert_eq!(table.len(), 1);
        // The last slot at its last generation: its eviction leaves no slot.
        table.generation[1] = RecentSubTableHandle::RETIRED - 1;
        assert!(table.insert(SubscriptionEntry::default()).is_err(), "every slot is retired");
        assert_eq!(table.len(), 0);
    }
}
"#;

/// The order `oldest-wins` evicts by (docs/adr/0154, item 7 of its amendment): the
/// entry inserted longest ago and still held, whatever slot it sits in. Evicting
/// the lowest occupied slot instead keeps the first insert into two slots and
/// evicts the third, and evicts an entry put in a slot a remove freed before the
/// older entry beside it.
const ORDER_OF_TWO: &str = r#"
#[cfg(test)]
mod insertion_order {
    use super::*;

    fn insert(table: &mut RecentSubTable) -> RecentSubTableHandle {
        table.insert(SubscriptionEntry::default()).expect("oldest-wins never refuses")
    }

    #[test]
    fn four_inserts_into_two_slots_leave_the_last_two() {
        let mut table = RecentSubTable::new();
        let handles = [(); 4].map(|()| insert(&mut table));
        assert!(table.get(handles[0]).is_none(), "the first is evicted by the third");
        assert!(table.get(handles[1]).is_none(), "the second is evicted by the fourth");
        assert!(table.get(handles[2]).is_some() && table.get(handles[3]).is_some());
        assert_eq!(table.len(), 2);
    }

    #[test]
    fn an_overflow_after_a_remove_evicts_the_oldest_entry_still_held() {
        let mut table = RecentSubTable::new();
        let a = insert(&mut table);
        let b = insert(&mut table);
        assert!(table.remove(a));
        let c = insert(&mut table);
        assert_eq!(c.slot, a.slot, "c takes the slot a freed");
        let d = insert(&mut table);
        assert!(table.get(b).is_none(), "b is the oldest entry held, so it is evicted");
        assert_eq!(d.slot, b.slot);
        assert!(table.get(c).is_some() && table.get(d).is_some());
    }
}
"#;

/// The order a table under `ordering="insertion"` is walked in (docs/adr/0154,
/// item 7 of its amendment): the order its entries were inserted in, whatever
/// the overflow policy, so an entry put in a slot a remove freed is walked
/// last, though its slot is the lowest. A walk of the slots visits it first.
const WALK_IN_INSERTION_ORDER: &str = r#"
#[cfg(test)]
mod walk {
    use super::*;

    fn insert(table: &mut LocalSubTable) -> LocalSubTableHandle {
        table.insert(SubscriptionEntry::default()).expect("a free slot is left")
    }

    #[test]
    fn an_entry_in_a_reused_slot_is_walked_where_it_was_inserted() {
        let mut table = LocalSubTable::new();
        let a = insert(&mut table);
        let b = insert(&mut table);
        let c = insert(&mut table);
        assert!(table.remove(a));
        let d = insert(&mut table);
        assert_eq!(d.slot, a.slot, "d takes the slot a freed");
        let mut walk = table.walk();
        assert_eq!(walk.next(), Some(b.slot));
        assert_eq!(walk.next(), Some(c.slot));
        assert_eq!(walk.next(), Some(d.slot));
        assert_eq!(walk.next(), None);
        assert_eq!(table.iter().count(), 3);
    }
}
"#;

/// The order a table under `sorted-by(index-by)` is walked in (docs/adr/0154,
/// item 7 of its amendment): the ascending order of its index field, and an
/// entry of a key already held after the entries of that key inserted before
/// it. A walk in insertion order visits 3 first; a walk of the slots does too.
const WALK_SORTED_BY_KEY: &str = r#"
#[cfg(test)]
mod sorted_walk {
    use super::*;

    fn insert(table: &mut SortedSubTable, key: u32) -> SortedSubTableHandle {
        table
            .insert(SubscriptionEntry { key_expr_id: key, ..SubscriptionEntry::default() })
            .expect("a free slot is left")
    }

    fn keys(table: &SortedSubTable) -> Vec<u32> {
        table.iter().map(|entry| entry.key_expr_id).collect()
    }

    #[test]
    fn a_sorted_table_walks_its_entries_in_ascending_order_of_the_key() {
        let mut table = SortedSubTable::new();
        let three = insert(&mut table, 3);
        let one = insert(&mut table, 1);
        let two = insert(&mut table, 2);
        assert_eq!(keys(&table), [1, 2, 3]);
        assert_eq!(table.walk().collect::<Vec<_>>(), [one.slot, two.slot, three.slot]);
        let second_two = insert(&mut table, 2);
        assert_eq!(
            table.walk().collect::<Vec<_>>(),
            [one.slot, two.slot, second_two.slot, three.slot],
            "an equal key comes after the entries of that key inserted before it"
        );
        assert!(table.remove(one));
        let zero = insert(&mut table, 0);
        assert_eq!(zero.slot, one.slot, "the freed slot is taken");
        assert_eq!(keys(&table), [0, 2, 2, 3]);
    }
}
"#;

/// The same over three slots, with an entry removed between two others.
const ORDER_OF_THREE: &str = r#"
#[cfg(test)]
mod insertion_order {
    use super::*;

    fn insert(table: &mut WindowSubTable) -> WindowSubTableHandle {
        table.insert(SubscriptionEntry::default()).expect("oldest-wins never refuses")
    }

    #[test]
    fn a_remove_in_the_middle_leaves_the_others_in_their_order() {
        let mut table = WindowSubTable::new();
        let a = insert(&mut table);
        let b = insert(&mut table);
        let c = insert(&mut table);
        assert!(table.remove(b));
        let d = insert(&mut table);
        assert_eq!(d.slot, b.slot, "d takes the slot b freed");
        let e = insert(&mut table);
        assert!(table.get(a).is_none(), "a is the oldest");
        let f = insert(&mut table);
        assert!(table.get(c).is_none(), "c is older than d, though d sits in a lower slot");
        assert!(table.get(d).is_some() && table.get(e).is_some() && table.get(f).is_some());
        assert_eq!(table.len(), 3);
    }
}
"#;

/// The retirement rule of SCE's one generational index (docs/adr/0154 as
/// accepted) and the order `oldest-wins` evicts by, on the generated collection
/// itself: tests appended to each table's module run under `cargo test`, for a
/// remove under `reject`, for an eviction under `oldest-wins`, for the
/// entry an overflow evicts over two slots and over three, and for the order a
/// table is walked in, by insertion and sorted by its key. A text grep cannot see that a retired slot is skipped,
/// which entry is the oldest or where a walk goes; this build does.
#[test]
fn a_retired_slot_is_never_taken_again_on_a_real_compiler() {
    let dir = tempdir().expect("tempdir");
    let codec = write_doc(
        dir.path(),
        "subscription_entry.scxml",
        &codec_doc("subscription_entry"),
    );
    let reject = write_doc(
        dir.path(),
        "local_sub_table.scxml",
        &bc_doc("local_sub_table", "subscription_entry", 4, ""),
    );
    let oldest_wins = write_doc(
        dir.path(),
        "recent_sub_table.scxml",
        &bc_doc(
            "recent_sub_table",
            "subscription_entry",
            2,
            "\n  <sce:on-overflow>oldest-wins</sce:on-overflow>",
        ),
    );
    let window = write_doc(
        dir.path(),
        "window_sub_table.scxml",
        &bc_doc(
            "window_sub_table",
            "subscription_entry",
            3,
            "\n  <sce:on-overflow>oldest-wins</sce:on-overflow>",
        ),
    );
    let sorted = write_doc(
        dir.path(),
        "sorted_sub_table.scxml",
        &bc_doc(
            "sorted_sub_table",
            "subscription_entry",
            4,
            "\n  <sce:index-by field=\"key_expr_id\"/>\n  <sce:ordering>sorted-by(index-by)</sce:ordering>",
        ),
    );
    let outputs = compile_scxml_with_imports(
        &[],
        &[
            codec.as_path(),
            reject.as_path(),
            oldest_wins.as_path(),
            window.as_path(),
            sorted.as_path(),
        ],
        &template_dir(),
        Language::Rust,
        &ForgeCompileOptions::default(),
        None,
    )
    .expect("orchestrator codegen succeeds");

    let crate_dir = dir.path().join("bc_retirement");
    let src_dir = crate_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create src dir");
    let mut modules = Vec::new();
    for (_doc, generated) in &outputs {
        for (filename, content) in &generated.files {
            let probes: &[&str] = match filename.as_str() {
                "local_sub_table.rs" => &[RETIRE_ON_REMOVE, WALK_IN_INSERTION_ORDER],
                "recent_sub_table.rs" => &[RETIRE_ON_EVICTION, ORDER_OF_TWO],
                "window_sub_table.rs" => &[ORDER_OF_THREE],
                "sorted_sub_table.rs" => &[WALK_SORTED_BY_KEY],
                _ => &[],
            };
            fs::write(
                src_dir.join(filename),
                format!("{content}{}", probes.concat()),
            )
            .unwrap_or_else(|e| panic!("write {filename}: {e}"));
            if let Some(stem) = filename.strip_suffix(".rs") {
                if !stem.ends_with("_test") {
                    modules.push(stem.to_string());
                }
            }
        }
    }
    for table in [
        "local_sub_table",
        "recent_sub_table",
        "window_sub_table",
        "sorted_sub_table",
    ] {
        assert!(
            modules.iter().any(|m| m == table),
            "the {table} module must be generated; got {modules:?}"
        );
    }
    let lib_rs: String = modules.iter().map(|m| format!("pub mod {m};\n")).collect();
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write lib.rs");

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf();
    let runtime_path = repo_root.join("backends/rust/forge-runtime");
    fs::write(
        crate_dir.join("Cargo.toml"),
        format!(
            "[package]\n\
             name = \"bc_retirement_gate\"\n\
             version = \"0.0.0\"\n\
             edition = \"2021\"\n\
             \n\
             [lib]\n\
             path = \"src/lib.rs\"\n\
             \n\
             [features]\n\
             std = []\n\
             \n\
             [dependencies]\n\
             sce-forge-runtime = {{ path = {runtime:?} }}\n\
             \n\
             [workspace]\n",
            runtime = runtime_path.to_string_lossy(),
        ),
    )
    .expect("write Cargo.toml");

    let target_dir = dir.path().join("target");
    let run = common::run_cargo_offline_first(|| {
        let mut cmd = std::process::Command::new("cargo");
        cmd.arg("test")
            .arg("--manifest-path")
            .arg(crate_dir.join("Cargo.toml"))
            .env("CARGO_TARGET_DIR", &target_dir);
        cmd
    });
    let output = run.output;
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        output.status.success(),
        "the retirement tests of the generated collections failed\nstdout: {stdout}\nstderr: {}",
        String::from_utf8_lossy(&output.stderr),
    );
    for test in [
        "a_slot_at_its_last_generation_is_retired_by_its_remove",
        "an_eviction_that_retires_its_slot_evicts_the_next_oldest",
        "four_inserts_into_two_slots_leave_the_last_two",
        "an_overflow_after_a_remove_evicts_the_oldest_entry_still_held",
        "a_remove_in_the_middle_leaves_the_others_in_their_order",
        "an_entry_in_a_reused_slot_is_walked_where_it_was_inserted",
        "a_sorted_table_walks_its_entries_in_ascending_order_of_the_key",
    ] {
        assert!(
            stdout.contains(&format!("{test} ... ok")),
            "{test} must have run and passed; stdout: {stdout}"
        );
    }
}

// ─── Element storage profile ────────────────────────────────────────
//
// A bounded collection promises fixed capacity and no allocation. That
// promise has to reach the *elements*, not just the slot table: storing
// default-profile mirrors would leave every element's text, bytes and nested
// lists on the heap in an `alloc` build, so the container would allocate per
// insert while advertising that it does not. The emit therefore pins the
// element's owned mirror to the non-allocating storage profile.
//
// Pinning that profile is also what admits a *composite* element — one whose
// fields include embedded bodies or bounded lists — because the profile
// resolves those containers inline too. Before the storage parameter existed
// such a mirror was `#[cfg(feature = "alloc")]` and had no no-alloc form to
// store at all.

/// A body codec carrying a bounded string, so codecs that embed or list it
/// are borrowed and get an owned mirror. Its type holds the string within its
/// bound of 16, which its `uint8` length carries, so its encode refuses nothing
/// (docs/adr/0077 §3).
fn borrowed_body_doc(name: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}" version="1.0">
  <datamodel>
    <sce:field id="hop_len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="hop" sce:type="string" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="hop_len" sce:max-size="16"/>
  </datamodel>
</scxml>"##
    )
}

/// A body codec with fixed-width fields only — no owned mirror is emitted for
/// it, nor for a codec that merely lists it.
fn fixed_body_doc(name: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}" version="1.0">
  <datamodel>
    <sce:field id="metric" sce:type="uint16" sce:byte="0" sce:bit-size="16"/>
  </datamodel>
</scxml>"##
    )
}

/// An element codec whose only complex field is a bounded list of `body`. The list
/// holds no more entries than its `max-count` (docs/adr/0065 §6 R2), so its encode
/// refuses exactly when `body`'s does, and no body here refuses: each holds its
/// text within its bound (docs/adr/0077 §3).
fn list_element_doc(name: &str, body: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}" version="1.0">
  <sce:import src="{body}.scxml" kind="codec" as="{body}"/>
  <datamodel>
    <sce:field id="hop_count" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:repeat id="hops" type="{body}" sce:byte="1"
                count="hop_count" max-count="4"/>
  </datamodel>
</scxml>"##
    )
}

/// Compile an element codec, its body codec and a BC over the element,
/// returning the BC's generated Rust source.
fn compile_triple(body_xml: &str, element_xml: &str, bc_xml: &str) -> String {
    let dir = tempdir().expect("tempdir");
    let body = write_doc(dir.path(), "route_body.scxml", body_xml);
    let element = write_doc(dir.path(), "route_entry.scxml", element_xml);
    let bc = write_doc(dir.path(), "route_table.scxml", bc_xml);
    let outputs = compile_scxml_with_imports(
        &[],
        &[body.as_path(), element.as_path(), bc.as_path()],
        &template_dir(),
        Language::Rust,
        &ForgeCompileOptions::default(),
        None,
    )
    .expect("orchestrator codegen succeeds");
    outputs
        .iter()
        .find(|(name, _)| name == "route_table.scxml")
        .expect("BC output present")
        .1
        .files
        .iter()
        .map(|(_, content)| content.clone())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A composite element — its fields include a bounded list of a borrowed body
/// — is stored as its owned mirror at the non-allocating profile. The `use`
/// brings in the bare name (a path cannot carry generic arguments) while every
/// storage site names the profile.
#[test]
fn composite_element_is_stored_as_the_inline_owned_mirror() {
    let code = compile_triple(
        &borrowed_body_doc("route_body"),
        &list_element_doc("route_entry", "route_body"),
        &bc_doc("route_table", "route_entry", 4, ""),
    );
    assert_parses("composite element BC", &code);
    assert!(
        code.contains("use super::route_entry::RouteEntryOwned;"),
        "the mirror must be imported by bare name; got:\n{code}"
    );
    assert!(
        code.contains("RouteEntryOwned<::sce_forge_runtime::codec::Inline>"),
        "the element must be stored at the non-allocating profile; got:\n{code}"
    );
    assert!(
        !code.contains("elem: RouteEntryOwned,"),
        "no storage site may fall back to the build's default profile;\n{code}"
    );
}

/// An element whose list holds *fixed-width* bodies takes a storage profile all
/// the same: what holds a list is a deployment's to say whatever the entries are
/// (docs/adr/0077 §7), so the codec's owned form exists and the collection names
/// it at the profile that does not allocate.
///
/// The storage decision reads the predicate the codec emit uses, so the two
/// cannot disagree about whether that form exists.
#[test]
fn list_of_fixed_width_bodies_is_stored_as_its_owned_form() {
    let code = compile_triple(
        &fixed_body_doc("route_body"),
        &list_element_doc("route_entry", "route_body"),
        &bc_doc("route_table", "route_entry", 4, ""),
    );
    assert_parses("fixed-body list BC", &code);
    assert!(
        code.contains("use super::route_entry::RouteEntryOwned;"),
        "an element that holds a list is held as its owned form; got:\n{code}"
    );
    assert!(
        code.contains("RouteEntryOwned<::sce_forge_runtime::codec::Inline>"),
        "the collection pins the profile that does not allocate; got:\n{code}"
    );
}

/// The same pinning applies to the flat bounded-string element the earlier
/// bounded-collection work shipped: it was already stored as a mirror, but at
/// the build's default profile, which allocates per element under `alloc`.
#[test]
fn bounded_string_element_is_stored_at_the_inline_profile() {
    let codec = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="pattern_entry" version="1.0">
  <datamodel>
    <sce:field id="pattern_len" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:field id="pattern" sce:type="string" sce:byte="1" sce:bit-size="length-ref"
               sce:length-field="pattern_len" sce:max-size="32"/>
  </datamodel>
</scxml>"##;
    let code = compile_pair(
        &bc_doc("pattern_table", "pattern_entry", 8, ""),
        codec,
        "pattern_entry.scxml",
        "pattern_table.scxml",
    );
    assert_parses("bounded-string element BC", &code);
    assert!(
        code.contains("PatternEntryOwned<::sce_forge_runtime::codec::Inline>"),
        "a bounded collection must not hold heap-backed elements; got:\n{code}"
    );
}

/// A CBOR map with a bounded string decodes it to a view of the buffer, so it
/// borrows, and its codec generates an owned mirror (`{Name}Owned<S>`) for exactly
/// that case. The collection stores the mirror at the non-allocating profile, as it
/// does a positional codec's: the type it names is the type the codec generated.
#[test]
fn cbor_element_with_a_bounded_string_is_stored_as_the_inline_owned_mirror() {
    let codec = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:encoding="cbor" sce:codec-format="2" name="note_entry" version="1.0">
  <datamodel>
    <data id="raw" sce:type="bytes" sce:direction="in"/>
    <data id="note" sce:type="string" sce:key="1" sce:max-size="32" sce:direction="out"/>
  </datamodel>
</scxml>"##;
    let code = compile_pair(
        &bc_doc("note_table", "note_entry", 8, ""),
        codec,
        "note_entry.scxml",
        "note_table.scxml",
    );
    assert_parses("CBOR string element BC", &code);
    assert!(
        code.contains("use super::note_entry::NoteEntryOwned;"),
        "the mirror the codec generates must be imported by bare name; got:\n{code}"
    );
    assert!(
        code.contains("NoteEntryOwned<::sce_forge_runtime::codec::Inline>"),
        "a bounded collection must not hold heap-backed elements; got:\n{code}"
    );
}

/// The consumer claim, on a real compiler: a bounded collection of *composite*
/// elements builds with no allocator in reach.
///
/// Parsing the emit cannot show this — the question is whether the element's
/// nested list and bounded string resolve to inline containers once
/// monomorphised. The crate is built with default features, so neither the
/// runtime nor the generated code has `alloc`, and a single reachable `Vec` /
/// `String` is a hard error. Before the storage profile existed the mirror for
/// such an element was `#[cfg(feature = "alloc")]`, so this crate had no
/// element type to name at all.
#[test]
fn composite_element_bounded_collection_builds_without_an_allocator() {
    let dir = tempdir().expect("tempdir");
    let body = write_doc(
        dir.path(),
        "route_body.scxml",
        &borrowed_body_doc("route_body"),
    );
    let element = write_doc(
        dir.path(),
        "route_entry.scxml",
        &list_element_doc("route_entry", "route_body"),
    );
    let bc = write_doc(
        dir.path(),
        "route_table.scxml",
        &bc_doc("route_table", "route_entry", 4, ""),
    );
    let outputs = compile_scxml_with_imports(
        &[],
        &[body.as_path(), element.as_path(), bc.as_path()],
        &template_dir(),
        Language::Rust,
        &ForgeCompileOptions::default(),
        None,
    )
    .expect("orchestrator codegen succeeds");

    let crate_dir = dir.path().join("bc_no_alloc");
    let src_dir = crate_dir.join("src");
    fs::create_dir_all(&src_dir).expect("create src dir");
    let mut modules = Vec::new();
    for (_doc, generated) in &outputs {
        for (filename, content) in &generated.files {
            fs::write(src_dir.join(filename), content)
                .unwrap_or_else(|e| panic!("write {filename}: {e}"));
            if let Some(stem) = filename.strip_suffix(".rs") {
                if !stem.ends_with("_test") {
                    modules.push(stem.to_string());
                }
            }
        }
    }
    // Exercise the container so the element type is monomorphised rather than
    // merely declared: inserting and reading back is where a stray heap
    // container in the element would surface.
    modules.push("probe".to_string());
    fs::write(
        src_dir.join("probe.rs"),
        "use crate::route_table::RouteTable;\n\
         use crate::route_entry::RouteEntryOwned;\n\
         use sce_forge_runtime::codec::Inline;\n\
         \n\
         pub fn insert_and_read(\n    \
             table: &mut RouteTable,\n    \
             entry: RouteEntryOwned<Inline>,\n\
         ) -> Option<u8> {\n    \
             let handle = table.insert(entry).ok()?;\n    \
             table.get(handle).map(|e| e.hop_count)\n\
         }\n",
    )
    .expect("write probe.rs");
    let lib_rs: String = std::iter::once("#![no_std]\n".to_string())
        .chain(modules.iter().map(|m| format!("pub mod {m};\n")))
        .collect();
    fs::write(src_dir.join("lib.rs"), lib_rs).expect("write lib.rs");

    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
        .to_path_buf();
    let runtime_path = repo_root.join("backends/rust/forge-runtime");
    fs::write(
        crate_dir.join("Cargo.toml"),
        format!(
            "[package]\n\
             name = \"bc_no_alloc_gate\"\n\
             version = \"0.0.0\"\n\
             edition = \"2021\"\n\
             \n\
             [lib]\n\
             path = \"src/lib.rs\"\n\
             \n\
             # The emitted collection's storage feature, declared and left\n\
             # off: it only adds the heap, and a bare-metal crate asks for\n\
             # none (docs/adr/0053), which is the build this probe is.\n\
             [features]\n\
             std = []\n\
             \n\
             # One entry, deliberately. The emitted collection stores its\n\
             # slots in a heapless vector, and this crate declaring heapless\n\
             # too is what kept the template free to name `::heapless`\n\
             # directly — a dependency no consumer manifest was ever told\n\
             # about. With the backing reached through the runtime's\n\
             # re-export, a second line here would restore that blind spot.\n\
             [dependencies]\n\
             sce-forge-runtime = {{ path = {runtime:?} }}\n\
             \n\
             [workspace]\n",
            runtime = runtime_path.to_string_lossy(),
        ),
    )
    .expect("write Cargo.toml");

    // Offline first — see `common::run_cargo_offline_first`: this probe crate
    // has no lock file, so cargo would reach the registry index on every run
    // even when the local cache already answers.
    let target_dir = dir.path().join("target");
    let run = common::run_cargo_offline_first(|| {
        let mut cmd = std::process::Command::new("cargo");
        cmd.arg("build")
            .arg("--manifest-path")
            .arg(crate_dir.join("Cargo.toml"))
            .env("CARGO_TARGET_DIR", &target_dir);
        cmd
    });
    let output = run.output;
    assert!(
        output.status.success(),
        "no-alloc build of a bounded collection over a composite element failed\nstderr: {}",
        String::from_utf8_lossy(&output.stderr),
    );
}

// The probe crate used to re-derive the workspace's pinned `heapless`
// version so its own dependency line could not drift onto a different one.
// It no longer has that line: the emitted backing reaches heapless through
// `sce_forge_runtime::heapless`, so the single pin the runtime carries is
// the only one in play and there is nothing left to keep in step.
