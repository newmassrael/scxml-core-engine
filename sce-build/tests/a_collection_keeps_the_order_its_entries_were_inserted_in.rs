// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A bounded collection keeps the order its entries were inserted in (RFC
//! section synth-5-L, and docs/adr/0154, item 7 of its amendment on acceptance):
//! under `ordering="insertion"` it is walked in that order, whatever its overflow
//! policy, and under `oldest-wins` an overflow evicts the entry inserted longest
//! ago and still held, whatever slot it sits in. Under
//! `sorted-by(index-by)` it is walked in ascending order of its index field,
//! and entries of equal keys in the order they were inserted in.
//!
//! Each backend once took the order of the slots for both. Into two slots, the
//! third insert evicted the first and took slot 0, and the fourth then evicted
//! slot 0 again, the third, keeping the second; an entry put in a slot a remove
//! freed was evicted before the older entry beside it, and walked before the
//! entries inserted ahead of it. The tables now keep their entries' insertion
//! order as an intrusive doubly linked list over the slots, walk it head to tail
//! and evict its head. A sorted table walked its slots too; it now links each
//! entry into the same list after the last entry whose key is not above its own.
//!
//! The same five documents are generated for C11, C++, Go, Kotlin and Python
//! and RUN where the toolchain is present. The eviction drivers hold the
//! `oldest-wins` tables to:
//!
//! * four inserts into two slots leave the third and the fourth;
//! * after a remove and an insert into the freed slot, an overflow evicts the
//!   entry that was already there;
//! * over three slots, with the middle entry removed and its slot taken again,
//!   the overflows evict the first and then the third, not the newer entry in
//!   the lower slot.
//!
//! The walk drivers hold a `reject` table to: after inserts a, b and c, a
//! remove of a and an insert of d into a's slot, the walk is b, c, d, and so is
//! the backend's own iteration.
//!
//! The sort drivers hold a `sorted-by(index-by)` table to: after inserts of the
//! keys 3, 1 and 2 the walk is 1, 2, 3; a second 2 is walked after the first;
//! and after a remove of 1 and an insert of 0 into its slot the backend's own
//! iteration visits 0, 2, 2, 3.
//!
//! Rust runs the same scenarios in `c6_bounded_collection_rust_emit` (its probe crate)
//! and Swift in its `BoundedCollectionUnitTests`. An entry is told apart by its
//! handle: an evicted entry's handle reads nothing.

use crate::common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use tempfile::{tempdir, TempDir};

use sce_build::compile_scxml_with_imports;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::toolchain;
use sce_build::ForgeCompileOptions;

const GO_PREFIX: &str = "github.com/acme/project/generated";

/// The element the tables hold: a codec of one 32-bit field.
const ENTRY: &str = r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="aged_entry" version="1.0">
  <datamodel>
    <sce:field id="callback_id" sce:type="uint32" sce:byte="0" sce:bit-size="32"/>
  </datamodel>
</scxml>"##;

/// A table of `capacity` slots over `aged_entry`, ordered by insertion, that
/// answers an insert into a full table by `on_overflow`.
fn table_doc(name: &str, capacity: u32, on_overflow: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="bounded-collection" name="{name}" version="1.0">
  <sce:element-type>aged_entry</sce:element-type>
  <sce:capacity const="{capacity}"/>
  <sce:ordering>insertion</sce:ordering>
  <sce:on-overflow>{on_overflow}</sce:on-overflow>
</scxml>"##
    )
}

/// A table of `capacity` slots over `aged_entry`, sorted by its `callback_id`,
/// that refuses an insert into a full table.
fn sorted_table_doc(name: &str, capacity: u32) -> String {
    format!(
        r##"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       sce:kind="bounded-collection" name="{name}" version="1.0">
  <sce:element-type>aged_entry</sce:element-type>
  <sce:capacity const="{capacity}"/>
  <sce:index-by field="callback_id"/>
  <sce:ordering>sorted-by(index-by)</sce:ordering>
  <sce:on-overflow>reject</sce:on-overflow>
</scxml>"##
    )
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .canonicalize()
        .expect("canonicalize repo root")
}

/// The entry codec, the `oldest-wins` tables of two slots and of three, the
/// `reject` table of three and the sorted table of four, generated together
/// for `lang`.
fn generate(lang: Language) -> (TempDir, Vec<(String, GeneratedOutput)>) {
    let dir = tempdir().expect("tempdir");
    let write = |name: &str, content: &str| -> PathBuf {
        let path = dir.path().join(name);
        fs::write(&path, content).expect("write document");
        path
    };
    let entry = write("aged_entry.scxml", ENTRY);
    let pair = write(
        "pair_table.scxml",
        &table_doc("pair_table", 2, "oldest-wins"),
    );
    let trio = write(
        "trio_table.scxml",
        &table_doc("trio_table", 3, "oldest-wins"),
    );
    let walk = write("walk_table.scxml", &table_doc("walk_table", 3, "reject"));
    let sorted = write("sorted_table.scxml", &sorted_table_doc("sorted_table", 4));
    let mut options = ForgeCompileOptions::default();
    if matches!(lang, Language::Go) {
        options.go_module_prefix = Some(GO_PREFIX.to_string());
    }
    let outputs = compile_scxml_with_imports(
        &[],
        &[
            entry.as_path(),
            pair.as_path(),
            trio.as_path(),
            walk.as_path(),
            sorted.as_path(),
        ],
        &sce_build::find_template_dir_for(lang),
        lang,
        &options,
        None,
    )
    .expect("orchestrator codegen succeeds");
    (dir, outputs)
}

/// Every generated file, as its name and its text.
fn files(outputs: &[(String, GeneratedOutput)]) -> impl Iterator<Item = (&str, &str)> {
    outputs.iter().flat_map(|(_, generated)| {
        generated
            .files
            .iter()
            .map(|(name, content)| (name.as_str(), content.as_str()))
    })
}

/// The name and text of the generated file that holds `needle`.
fn file_holding<'a>(outputs: &'a [(String, GeneratedOutput)], needle: &str) -> (&'a str, &'a str) {
    files(outputs)
        .find(|(_, content)| content.contains(needle))
        .unwrap_or_else(|| panic!("no generated file holds `{needle}`"))
}

/// The first word after `keyword ` at the start of a line of `source`.
fn declared(source: &str, keyword: &str) -> String {
    source
        .lines()
        .find_map(|line| line.strip_prefix(keyword))
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or_else(|| panic!("no line opens with `{keyword}`"))
        .trim_end_matches(';')
        .to_string()
}

/// Run `command`, fail with what it said if it fails, and return what it printed.
fn run(command: &mut Command, what: &str) -> String {
    let output = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap_or_else(|e| panic!("run {what}: {e}"));
    assert!(
        output.status.success(),
        "{what} failed\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    String::from_utf8_lossy(&output.stdout).trim().to_string()
}

/// Write every generated file into `dir`, but those `skip` names.
fn lay_out(outputs: &[(String, GeneratedOutput)], dir: &Path, skip: impl Fn(&str) -> bool) {
    fs::create_dir_all(dir).expect("create the output folder");
    for (name, content) in files(outputs) {
        if !skip(name) {
            fs::write(dir.join(name), content).unwrap_or_else(|e| panic!("write {name}: {e}"));
        }
    }
}

const C_DRIVER: &str = r#"#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "pair_table.h"
#include "trio_table.h"

static void expect_that(bool ok, const char *what) {
    if (!ok) {
        fprintf(stderr, "FAIL: %s\n", what);
        exit(1);
    }
}

static aged_entry_t blank_entry(void) {
    aged_entry_t blank;
    memset(&blank, 0, sizeof blank);
    return blank;
}

static pair_table_handle_t put_pair(pair_table_t *table) {
    const aged_entry_t blank = blank_entry();
    const pair_table_insert_result_t result = pair_table_insert(table, &blank);
    expect_that(result.ok, "oldest-wins never refuses");
    return result.handle;
}

static trio_table_handle_t put_trio(trio_table_t *table) {
    const aged_entry_t blank = blank_entry();
    const trio_table_insert_result_t result = trio_table_insert(table, &blank);
    expect_that(result.ok, "oldest-wins never refuses");
    return result.handle;
}

int main(void) {
    {
        pair_table_t table;
        pair_table_init(&table);
        pair_table_handle_t h[4];
        for (unsigned i = 0u; i < 4u; ++i) {
            h[i] = put_pair(&table);
        }
        expect_that(pair_table_get(&table, h[0]) == NULL, "the third insert evicts the first");
        expect_that(pair_table_get(&table, h[1]) == NULL, "the fourth insert evicts the second");
        expect_that(pair_table_get(&table, h[2]) != NULL && pair_table_get(&table, h[3]) != NULL,
                    "the third and the fourth are held");
        expect_that(pair_table_len(&table) == 2u, "two entries are held");
    }
    {
        pair_table_t table;
        pair_table_init(&table);
        const pair_table_handle_t a = put_pair(&table);
        const pair_table_handle_t b = put_pair(&table);
        expect_that(pair_table_remove(&table, a), "a is removed");
        const pair_table_handle_t c = put_pair(&table);
        expect_that(c.slot == a.slot, "c takes the slot a freed");
        const pair_table_handle_t d = put_pair(&table);
        expect_that(pair_table_get(&table, b) == NULL, "b, the oldest entry held, is evicted");
        expect_that(d.slot == b.slot, "d takes the slot b held");
        expect_that(pair_table_get(&table, c) != NULL && pair_table_get(&table, d) != NULL, "c and d are held");
    }
    {
        trio_table_t table;
        trio_table_init(&table);
        const trio_table_handle_t a = put_trio(&table);
        const trio_table_handle_t b = put_trio(&table);
        const trio_table_handle_t c = put_trio(&table);
        expect_that(trio_table_remove(&table, b), "b is removed");
        const trio_table_handle_t d = put_trio(&table);
        expect_that(d.slot == b.slot, "d takes the slot b freed");
        const trio_table_handle_t e = put_trio(&table);
        expect_that(trio_table_get(&table, a) == NULL, "a, the oldest, is evicted");
        const trio_table_handle_t f = put_trio(&table);
        expect_that(trio_table_get(&table, c) == NULL, "c is older than d, though d sits in a lower slot");
        expect_that(trio_table_get(&table, d) != NULL && trio_table_get(&table, e) != NULL &&
                        trio_table_get(&table, f) != NULL,
                    "d, e and f are held");
        expect_that(trio_table_len(&table) == 3u, "three entries are held");
    }
    puts("ok");
    return 0;
}
"#;

/// What `driver` prints, built against the generated C11 headers and run, or `None`
/// when no C compiler is on PATH and `test` is skipped.
fn c11_prints(driver: &str, test: &str) -> Option<String> {
    let (dir, outputs) = generate(Language::C11);
    let Some(cc) = toolchain::locate_any(&["gcc", "cc"]) else {
        toolchain::skipped(&format!("{test}: gcc/cc not on PATH"));
        return None;
    };
    let out = dir.path().join("c_out");
    lay_out(&outputs, &out, |name| !name.ends_with(".h"));
    fs::write(out.join("main.c"), driver).expect("write the driver");
    let root = repo_root();
    run(
        Command::new(&cc)
            .args(["-std=c11", "-Wall", "-Wextra", "-Werror", "-Wpedantic"])
            .args(["-Wconversion", "-Wsign-conversion", "-Wshadow"])
            .arg("-I")
            .arg(&out)
            .arg("-I")
            .arg(root.join("backends/c/forge-runtime/include"))
            .arg("-I")
            .arg(root.join("backends/c/runtime/include"))
            .arg(out.join("main.c"))
            .arg("-o")
            .arg(out.join("probe")),
        "the C11 compile",
    );
    Some(run(&mut Command::new(out.join("probe")), "the C11 probe"))
}

#[test]
fn the_c11_collection_evicts_the_entry_inserted_longest_ago() {
    if let Some(printed) = c11_prints(
        C_DRIVER,
        "the_c11_collection_evicts_the_entry_inserted_longest_ago",
    ) {
        assert_eq!(printed, "ok");
    }
}

const C_WALK_DRIVER: &str = r#"#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "walk_table.h"

static void expect_that(bool ok, const char *what) {
    if (!ok) {
        fprintf(stderr, "FAIL: %s\n", what);
        exit(1);
    }
}

static walk_table_handle_t put(walk_table_t *table, uint32_t id) {
    aged_entry_t entry;
    memset(&entry, 0, sizeof entry);
    entry.callback_id = id;
    const walk_table_insert_result_t result = walk_table_insert(table, &entry);
    expect_that(result.ok, "a free slot is left");
    return result.handle;
}

typedef struct {
    uint32_t ids[WALK_TABLE_CAPACITY];
    uint32_t count;
} seen_t;

static void note(const aged_entry_t *entry, void *user) {
    seen_t *seen = (seen_t *)user;
    if (seen->count < WALK_TABLE_CAPACITY) {
        seen->ids[seen->count] = entry->callback_id;
    }
    ++seen->count;
}

int main(void) {
    walk_table_t table;
    walk_table_init(&table);
    const walk_table_handle_t a = put(&table, 1u);
    const walk_table_handle_t b = put(&table, 2u);
    const walk_table_handle_t c = put(&table, 3u);
    expect_that(walk_table_remove(&table, a), "a is removed");
    const walk_table_handle_t d = put(&table, 4u);
    expect_that(d.slot == a.slot, "d takes the slot a freed");
    uint32_t slot = walk_table_first_slot(&table);
    expect_that(slot == b.slot, "the walk starts at b");
    slot = walk_table_next_slot(&table, slot);
    expect_that(slot == c.slot, "c follows b");
    slot = walk_table_next_slot(&table, slot);
    expect_that(slot == d.slot, "d follows c, though its slot is the lowest");
    expect_that(walk_table_next_slot(&table, slot) == WALK_TABLE_CAPACITY, "the walk ends at d");
    seen_t seen;
    memset(&seen, 0, sizeof seen);
    walk_table_foreach(&table, note, &seen);
    expect_that(seen.count == 3u && seen.ids[0] == 2u && seen.ids[1] == 3u && seen.ids[2] == 4u,
                "foreach visits b, c and d in that order");
    puts("ok");
    return 0;
}
"#;

#[test]
fn the_c11_collection_walks_its_entries_in_insertion_order() {
    if let Some(printed) = c11_prints(
        C_WALK_DRIVER,
        "the_c11_collection_walks_its_entries_in_insertion_order",
    ) {
        assert_eq!(printed, "ok");
    }
}

const C_SORT_DRIVER: &str = r#"#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "sorted_table.h"

static void expect_that(bool ok, const char *what) {
    if (!ok) {
        fprintf(stderr, "FAIL: %s\n", what);
        exit(1);
    }
}

static sorted_table_handle_t put(sorted_table_t *table, uint32_t key) {
    aged_entry_t entry;
    memset(&entry, 0, sizeof entry);
    entry.callback_id = key;
    const sorted_table_insert_result_t result = sorted_table_insert(table, &entry);
    expect_that(result.ok, "a free slot is left");
    return result.handle;
}

/* Whether the walk of `table` visits the `count` slots of `slots` in order and no other. */
static bool walks(const sorted_table_t *table, const uint32_t *slots, uint32_t count) {
    uint32_t slot = sorted_table_first_slot(table);
    for (uint32_t i = 0u; i < count; ++i) {
        if (slot != slots[i]) {
            return false;
        }
        slot = sorted_table_next_slot(table, slot);
    }
    return slot == SORTED_TABLE_CAPACITY;
}

typedef struct {
    uint32_t keys[SORTED_TABLE_CAPACITY];
    uint32_t count;
} seen_t;

static void note(const aged_entry_t *entry, void *user) {
    seen_t *seen = (seen_t *)user;
    if (seen->count < SORTED_TABLE_CAPACITY) {
        seen->keys[seen->count] = entry->callback_id;
    }
    ++seen->count;
}

int main(void) {
    sorted_table_t table;
    sorted_table_init(&table);
    const sorted_table_handle_t three = put(&table, 3u);
    const sorted_table_handle_t one = put(&table, 1u);
    const sorted_table_handle_t two = put(&table, 2u);
    const uint32_t ascending[3] = {one.slot, two.slot, three.slot};
    expect_that(walks(&table, ascending, 3u), "the walk is 1, 2, 3");
    const sorted_table_handle_t second_two = put(&table, 2u);
    const uint32_t with_tie[4] = {one.slot, two.slot, second_two.slot, three.slot};
    expect_that(walks(&table, with_tie, 4u), "an equal key comes after the entries of that key inserted before it");
    expect_that(sorted_table_remove(&table, one), "1 is removed");
    const sorted_table_handle_t zero = put(&table, 0u);
    expect_that(zero.slot == one.slot, "0 takes the slot 1 freed");
    seen_t seen;
    memset(&seen, 0, sizeof seen);
    sorted_table_foreach(&table, note, &seen);
    expect_that(seen.count == 4u && seen.keys[0] == 0u && seen.keys[1] == 2u && seen.keys[2] == 2u &&
                    seen.keys[3] == 3u,
                "foreach visits 0, 2, 2 and 3 in that order");
    puts("ok");
    return 0;
}
"#;

#[test]
fn the_c11_collection_walks_sorted_by_its_key() {
    if let Some(printed) = c11_prints(C_SORT_DRIVER, "the_c11_collection_walks_sorted_by_its_key") {
        assert_eq!(printed, "ok");
    }
}

const CPP_DRIVER: &str = r#"#include <cstdio>
#include <cstdlib>

#include "pair_table.h"
#include "trio_table.h"

namespace {

void expect_that(bool ok, const char* what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %s\n", what);
        std::exit(1);
    }
}

template <typename Table>
auto put(Table& table) {
    const auto result = table.insert(typename Table::value_type{});
    expect_that(result.is_ok(), "oldest-wins never refuses");
    return result.handle;
}

}  // namespace

int main() {
    using Pair = @PAIR@;
    using Trio = @TRIO@;
    {
        Pair table;
        const auto h0 = put(table);
        const auto h1 = put(table);
        const auto h2 = put(table);
        const auto h3 = put(table);
        expect_that(!table.get(h0).has_value(), "the third insert evicts the first");
        expect_that(!table.get(h1).has_value(), "the fourth insert evicts the second");
        expect_that(table.get(h2).has_value() && table.get(h3).has_value(), "the third and the fourth are held");
        expect_that(table.len() == 2, "two entries are held");
    }
    {
        Pair table;
        const auto a = put(table);
        const auto b = put(table);
        expect_that(table.remove(a), "a is removed");
        const auto c = put(table);
        expect_that(c.slot == a.slot, "c takes the slot a freed");
        const auto d = put(table);
        expect_that(!table.get(b).has_value(), "b, the oldest entry held, is evicted");
        expect_that(d.slot == b.slot, "d takes the slot b held");
        expect_that(table.get(c).has_value() && table.get(d).has_value(), "c and d are held");
    }
    {
        Trio table;
        const auto a = put(table);
        const auto b = put(table);
        const auto c = put(table);
        expect_that(table.remove(b), "b is removed");
        const auto d = put(table);
        expect_that(d.slot == b.slot, "d takes the slot b freed");
        const auto e = put(table);
        expect_that(!table.get(a).has_value(), "a, the oldest, is evicted");
        const auto f = put(table);
        expect_that(!table.get(c).has_value(), "c is older than d, though d sits in a lower slot");
        expect_that(table.get(d).has_value() && table.get(e).has_value() && table.get(f).has_value(),
                    "d, e and f are held");
        expect_that(table.len() == 3, "three entries are held");
    }
    std::puts("ok");
    return 0;
}
"#;

/// What `driver` prints, built against the generated C++ headers and run, or `None`
/// when no C++ compiler is on PATH and `test` is skipped.
fn cpp_prints(driver: &str, test: &str) -> Option<String> {
    let (dir, outputs) = generate(Language::Cpp);
    let Some(cxx) = toolchain::locate_any(&["g++", "clang++"]) else {
        toolchain::skipped(&format!("{test}: g++/clang++ not on PATH"));
        return None;
    };
    // The class each table header declares, in the namespace it opens.
    let class_in = |class: &str| {
        let (_, source) = file_holding(&outputs, &format!("class {class} {{"));
        format!("{}::{class}", declared(source, "namespace "))
    };
    let driver = driver
        .replace("@PAIR@", &class_in("PairTable"))
        .replace("@TRIO@", &class_in("TrioTable"))
        .replace("@WALK@", &class_in("WalkTable"))
        .replace("@SORTED@", &class_in("SortedTable"));
    let out = dir.path().join("cpp_out");
    lay_out(&outputs, &out, |name| !name.ends_with(".h"));
    fs::write(out.join("main.cpp"), driver).expect("write the driver");
    run(
        Command::new(&cxx)
            .args(["-std=c++17", "-Wall", "-Wextra", "-Werror"])
            .arg("-I")
            .arg(repo_root().join("backends/cpp/forge-runtime/include"))
            .arg("-I")
            .arg(&out)
            .arg(out.join("main.cpp"))
            .arg("-o")
            .arg(out.join("probe")),
        "the C++ compile",
    );
    Some(run(&mut Command::new(out.join("probe")), "the C++ probe"))
}

#[test]
fn the_cpp_collection_evicts_the_entry_inserted_longest_ago() {
    if let Some(printed) = cpp_prints(
        CPP_DRIVER,
        "the_cpp_collection_evicts_the_entry_inserted_longest_ago",
    ) {
        assert_eq!(printed, "ok");
    }
}

const CPP_WALK_DRIVER: &str = r#"#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <vector>

#include "walk_table.h"

namespace {

void expect_that(bool ok, const char* what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %s\n", what);
        std::exit(1);
    }
}

template <typename Table>
auto put(Table& table) {
    const auto result = table.insert(typename Table::value_type{});
    expect_that(result.is_ok(), "a free slot is left");
    return result.handle;
}

}  // namespace

int main() {
    using Walk = @WALK@;
    Walk table;
    const auto a = put(table);
    const auto b = put(table);
    const auto c = put(table);
    expect_that(table.remove(a), "a is removed");
    const auto d = put(table);
    expect_that(d.slot == a.slot, "d takes the slot a freed");
    std::vector<std::uint32_t> walked;
    for (auto slot = table.first_slot(); slot.has_value(); slot = table.next_slot(*slot)) {
        walked.push_back(*slot);
    }
    expect_that(walked == std::vector<std::uint32_t>{b.slot, c.slot, d.slot}, "the walk is b, c, d");
    std::size_t visited = 0;
    for (const auto& entry : table) {
        static_cast<void>(entry);
        ++visited;
    }
    expect_that(visited == 3, "iteration visits the three entries");
    std::puts("ok");
    return 0;
}
"#;

#[test]
fn the_cpp_collection_walks_its_entries_in_insertion_order() {
    if let Some(printed) = cpp_prints(
        CPP_WALK_DRIVER,
        "the_cpp_collection_walks_its_entries_in_insertion_order",
    ) {
        assert_eq!(printed, "ok");
    }
}

const CPP_SORT_DRIVER: &str = r#"#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <vector>

#include "sorted_table.h"

namespace {

void expect_that(bool ok, const char* what) {
    if (!ok) {
        std::fprintf(stderr, "FAIL: %s\n", what);
        std::exit(1);
    }
}

template <typename Table>
auto put(Table& table, std::uint32_t key) {
    const auto result = table.insert(typename Table::value_type(key));
    expect_that(result.is_ok(), "a free slot is left");
    return result.handle;
}

template <typename Table>
std::vector<std::uint32_t> walk(const Table& table) {
    std::vector<std::uint32_t> walked;
    for (auto slot = table.first_slot(); slot.has_value(); slot = table.next_slot(*slot)) {
        walked.push_back(*slot);
    }
    return walked;
}

}  // namespace

int main() {
    using Sorted = @SORTED@;
    Sorted table;
    const auto three = put(table, 3u);
    const auto one = put(table, 1u);
    const auto two = put(table, 2u);
    expect_that(walk(table) == std::vector<std::uint32_t>{one.slot, two.slot, three.slot}, "the walk is 1, 2, 3");
    const auto second_two = put(table, 2u);
    expect_that(walk(table) == std::vector<std::uint32_t>{one.slot, two.slot, second_two.slot, three.slot},
                "an equal key comes after the entries of that key inserted before it");
    expect_that(table.remove(one), "1 is removed");
    const auto zero = put(table, 0u);
    expect_that(zero.slot == one.slot, "0 takes the slot 1 freed");
    std::vector<std::uint32_t> keys;
    for (const auto& entry : table) {
        keys.push_back(entry.callback_id());
    }
    expect_that(keys == std::vector<std::uint32_t>{0u, 2u, 2u, 3u}, "iteration visits 0, 2, 2 and 3 in that order");
    std::puts("ok");
    return 0;
}
"#;

#[test]
fn the_cpp_collection_walks_sorted_by_its_key() {
    if let Some(printed) = cpp_prints(
        CPP_SORT_DRIVER,
        "the_cpp_collection_walks_sorted_by_its_key",
    ) {
        assert_eq!(printed, "ok");
    }
}

const GO_DRIVER: &str = r#"package main

import (
	"fmt"
	"os"

	pair "@PREFIX@/@PAIR@"
	trio "@PREFIX@/@TRIO@"
)

func expectThat(ok bool, what string) {
	if !ok {
		fmt.Fprintln(os.Stderr, "FAIL:", what)
		os.Exit(1)
	}
}

// put inserts the element's zero value through insert and returns its handle.
func put[E any, H any](insert func(E) (H, error)) H {
	var blank E
	handle, err := insert(blank)
	expectThat(err == nil, "oldest-wins never refuses")
	return handle
}

// held is whether get finds what handle names.
func held[E any, H any](get func(H) (*E, bool), handle H) bool {
	_, ok := get(handle)
	return ok
}

func main() {
	{
		table := pair.NewPairTable()
		var h [4]pair.PairTableHandle
		for i := range h {
			h[i] = put(table.Insert)
		}
		expectThat(!held(table.Get, h[0]), "the third insert evicts the first")
		expectThat(!held(table.Get, h[1]), "the fourth insert evicts the second")
		expectThat(held(table.Get, h[2]) && held(table.Get, h[3]), "the third and the fourth are held")
		expectThat(table.Len() == 2, "two entries are held")
	}
	{
		table := pair.NewPairTable()
		a := put(table.Insert)
		b := put(table.Insert)
		expectThat(table.Remove(a), "a is removed")
		c := put(table.Insert)
		expectThat(c.Slot == a.Slot, "c takes the slot a freed")
		d := put(table.Insert)
		expectThat(!held(table.Get, b), "b, the oldest entry held, is evicted")
		expectThat(d.Slot == b.Slot, "d takes the slot b held")
		expectThat(held(table.Get, c) && held(table.Get, d), "c and d are held")
	}
	{
		table := trio.NewTrioTable()
		a := put(table.Insert)
		b := put(table.Insert)
		c := put(table.Insert)
		expectThat(table.Remove(b), "b is removed")
		d := put(table.Insert)
		expectThat(d.Slot == b.Slot, "d takes the slot b freed")
		e := put(table.Insert)
		expectThat(!held(table.Get, a), "a, the oldest, is evicted")
		f := put(table.Insert)
		expectThat(!held(table.Get, c), "c is older than d, though d sits in a lower slot")
		expectThat(held(table.Get, d) && held(table.Get, e) && held(table.Get, f), "d, e and f are held")
		expectThat(table.Len() == 3, "three entries are held")
	}
	fmt.Println("ok")
}
"#;

/// What `driver` prints, run as the main package of a module over the generated packages, or `None`
/// when go is not on PATH and `test` is skipped.
fn go_prints(driver: &str, test: &str) -> Option<String> {
    let (dir, outputs) = generate(Language::Go);
    let Some(go) = toolchain::locate("go") else {
        toolchain::skipped(&format!("{test}: go not on PATH"));
        return None;
    };
    // One package per folder, named by its file, under the module's prefix; the
    // element codec imports the Go runtime, which the module replaces with the
    // tree's own.
    let out = dir.path().join("go_out");
    fs::create_dir_all(&out).expect("create the module folder");
    fs::write(
        out.join("go.mod"),
        format!(
            "module {GO_PREFIX}\n\n\
             go 1.23.0\n\n\
             require github.com/newmassrael/sce-forge-runtime v0.0.0\n\n\
             replace github.com/newmassrael/sce-forge-runtime => {}\n",
            repo_root()
                .join("backends/go/forge-runtime")
                .to_string_lossy(),
        ),
    )
    .expect("write go.mod");
    for (name, content) in files(&outputs) {
        let base = name.strip_suffix(".go").expect("a Go file");
        let package = base.strip_suffix("_test").unwrap_or(base);
        let folder = out.join(package);
        fs::create_dir_all(&folder).expect("create the package folder");
        fs::write(folder.join(name), content).unwrap_or_else(|e| panic!("write {name}: {e}"));
    }
    let package_of = |type_decl: &str| {
        let (name, _) = file_holding(&outputs, type_decl);
        name.strip_suffix(".go").expect("a Go file").to_string()
    };
    let driver = driver
        .replace("@PREFIX@", GO_PREFIX)
        .replace("@PAIR@", &package_of("type PairTable struct"))
        .replace("@TRIO@", &package_of("type TrioTable struct"))
        .replace("@WALK@", &package_of("type WalkTable struct"))
        .replace("@SORTED@", &package_of("type SortedTable struct"))
        .replace("@ENTRY@", &package_of("type AgedEntry struct"));
    fs::write(out.join("main.go"), driver).expect("write the driver");
    Some(run(
        Command::new(&go)
            .args(["run", "."])
            .current_dir(&out)
            .env("GOFLAGS", "-mod=mod"),
        "go run",
    ))
}

#[test]
fn the_go_collection_evicts_the_entry_inserted_longest_ago() {
    if let Some(printed) = go_prints(
        GO_DRIVER,
        "the_go_collection_evicts_the_entry_inserted_longest_ago",
    ) {
        assert_eq!(printed, "ok");
    }
}

const GO_WALK_DRIVER: &str = r#"package main

import (
	"fmt"
	"os"

	walk "@PREFIX@/@WALK@"
)

func expectThat(ok bool, what string) {
	if !ok {
		fmt.Fprintln(os.Stderr, "FAIL:", what)
		os.Exit(1)
	}
}

// put inserts the element's zero value through insert and returns its handle.
func put[E any, H any](insert func(E) (H, error)) H {
	var blank E
	handle, err := insert(blank)
	expectThat(err == nil, "a free slot is left")
	return handle
}

// visits counts the entries forEach hands out.
func visits[E any](forEach func(func(E))) int {
	count := 0
	forEach(func(E) { count++ })
	return count
}

func main() {
	table := walk.NewWalkTable()
	a := put(table.Insert)
	b := put(table.Insert)
	c := put(table.Insert)
	expectThat(table.Remove(a), "a is removed")
	d := put(table.Insert)
	expectThat(d.Slot == a.Slot, "d takes the slot a freed")
	var walked []uint32
	for slot, ok := table.FirstSlot(); ok; slot, ok = table.NextSlot(slot) {
		walked = append(walked, slot)
	}
	expectThat(len(walked) == 3 && walked[0] == b.Slot && walked[1] == c.Slot && walked[2] == d.Slot,
		"the walk is b, c, d")
	expectThat(visits(table.ForEach) == 3, "ForEach visits the three entries")
	fmt.Println("ok")
}
"#;

#[test]
fn the_go_collection_walks_its_entries_in_insertion_order() {
    if let Some(printed) = go_prints(
        GO_WALK_DRIVER,
        "the_go_collection_walks_its_entries_in_insertion_order",
    ) {
        assert_eq!(printed, "ok");
    }
}

const GO_SORT_DRIVER: &str = r#"package main

import (
	"fmt"
	"os"
	"slices"

	entry "@PREFIX@/@ENTRY@"
	sorted "@PREFIX@/@SORTED@"
)

func expectThat(ok bool, what string) {
	if !ok {
		fmt.Fprintln(os.Stderr, "FAIL:", what)
		os.Exit(1)
	}
}

func put(table *sorted.SortedTable, key uint32) sorted.SortedTableHandle {
	handle, err := table.Insert(entry.MakeAgedEntry(key))
	expectThat(err == nil, "a free slot is left")
	return handle
}

func walk(table *sorted.SortedTable) []uint32 {
	var walked []uint32
	for slot, ok := table.FirstSlot(); ok; slot, ok = table.NextSlot(slot) {
		walked = append(walked, slot)
	}
	return walked
}

func main() {
	table := sorted.NewSortedTable()
	three := put(table, 3)
	one := put(table, 1)
	two := put(table, 2)
	expectThat(slices.Equal(walk(table), []uint32{one.Slot, two.Slot, three.Slot}), "the walk is 1, 2, 3")
	secondTwo := put(table, 2)
	expectThat(slices.Equal(walk(table), []uint32{one.Slot, two.Slot, secondTwo.Slot, three.Slot}),
		"an equal key comes after the entries of that key inserted before it")
	expectThat(table.Remove(one), "1 is removed")
	zero := put(table, 0)
	expectThat(zero.Slot == one.Slot, "0 takes the slot 1 freed")
	var keys []uint32
	table.ForEach(func(e entry.AgedEntry) { keys = append(keys, e.CallbackId()) })
	expectThat(slices.Equal(keys, []uint32{0, 2, 2, 3}), "ForEach visits 0, 2, 2 and 3 in that order")
	fmt.Println("ok")
}
"#;

#[test]
fn the_go_collection_walks_sorted_by_its_key() {
    if let Some(printed) = go_prints(GO_SORT_DRIVER, "the_go_collection_walks_sorted_by_its_key") {
        assert_eq!(printed, "ok");
    }
}

const KOTLIN_DRIVER: &str = r#"import @PAIR@.PairTable
import @PAIR@.PairTableHandle
import @PAIR@.PairTableInsertResult
import @TRIO@.TrioTable
import @TRIO@.TrioTableHandle
import @TRIO@.TrioTableInsertResult
import @ENTRY@.AgedEntry
import kotlin.system.exitProcess

fun expectThat(ok: Boolean, what: String) {
    if (!ok) {
        System.err.println("FAIL: $what")
        exitProcess(1)
    }
}

fun put(table: PairTable): PairTableHandle {
    val result = table.insert(AgedEntry())
    expectThat(result is PairTableInsertResult.Ok, "oldest-wins never refuses")
    return (result as PairTableInsertResult.Ok).handle
}

fun put(table: TrioTable): TrioTableHandle {
    val result = table.insert(AgedEntry())
    expectThat(result is TrioTableInsertResult.Ok, "oldest-wins never refuses")
    return (result as TrioTableInsertResult.Ok).handle
}

fun main() {
    run {
        val table = PairTable()
        val h = List(4) { put(table) }
        expectThat(table.get(h[0]) == null, "the third insert evicts the first")
        expectThat(table.get(h[1]) == null, "the fourth insert evicts the second")
        expectThat(table.get(h[2]) != null && table.get(h[3]) != null, "the third and the fourth are held")
        expectThat(table.len() == 2, "two entries are held")
    }
    run {
        val table = PairTable()
        val a = put(table)
        val b = put(table)
        expectThat(table.remove(a), "a is removed")
        val c = put(table)
        expectThat(c.slot == a.slot, "c takes the slot a freed")
        val d = put(table)
        expectThat(table.get(b) == null, "b, the oldest entry held, is evicted")
        expectThat(d.slot == b.slot, "d takes the slot b held")
        expectThat(table.get(c) != null && table.get(d) != null, "c and d are held")
    }
    run {
        val table = TrioTable()
        val a = put(table)
        val b = put(table)
        val c = put(table)
        expectThat(table.remove(b), "b is removed")
        val d = put(table)
        expectThat(d.slot == b.slot, "d takes the slot b freed")
        val e = put(table)
        expectThat(table.get(a) == null, "a, the oldest, is evicted")
        val f = put(table)
        expectThat(table.get(c) == null, "c is older than d, though d sits in a lower slot")
        expectThat(table.get(d) != null && table.get(e) != null && table.get(f) != null, "d, e and f are held")
        expectThat(table.len() == 3, "three entries are held")
    }
    println("ok")
}
"#;

/// What `driver` prints, compiled with the generated sources and run, or `None`
/// when kotlinc or java is not on PATH and `test` is skipped.
fn kotlin_prints(driver: &str, test: &str) -> Option<String> {
    let (dir, outputs) = generate(Language::Kotlin);
    let Some(kotlinc) = toolchain::locate("kotlinc") else {
        toolchain::skipped(&format!("{test}: kotlinc not on PATH"));
        return None;
    };
    let Some(java) = toolchain::locate("java") else {
        toolchain::skipped(&format!("{test}: java not on PATH"));
        return None;
    };
    let package_of = |declaration: &str| {
        let (_, source) = file_holding(&outputs, declaration);
        declared(source, "package ")
    };
    let driver = driver
        .replace("@PAIR@", &package_of("class PairTable :"))
        .replace("@TRIO@", &package_of("class TrioTable :"))
        .replace("@WALK@", &package_of("class WalkTable :"))
        .replace("@SORTED@", &package_of("class SortedTable :"))
        .replace("@ENTRY@", &package_of("class AgedEntry("));
    // A `*TestVectors.kt` sidecar needs the kotlin-test dependency, which no
    // driver here asks for.
    let out = dir.path().join("kt_out");
    lay_out(&outputs, &out, |name| name.ends_with("TestVectors.kt"));
    fs::write(out.join("Main.kt"), driver).expect("write the driver");
    let mut sources: Vec<PathBuf> = files(&outputs)
        .map(|(name, _)| name)
        .filter(|name| !name.ends_with("TestVectors.kt"))
        .map(|name| out.join(name))
        .collect();
    sources.push(out.join("Main.kt"));
    sources.extend(common::kotlin::forge_runtime_sources());
    run(
        common::kotlin::kotlinc(&kotlinc)
            .args(&sources)
            .args(["-include-runtime", "-d"])
            .arg(out.join("probe.jar")),
        "kotlinc",
    );
    Some(run(
        Command::new(&java)
            .arg("-cp")
            .arg(out.join("probe.jar"))
            .arg("MainKt"),
        "the Kotlin probe",
    ))
}

#[test]
fn the_kotlin_collection_evicts_the_entry_inserted_longest_ago() {
    if let Some(printed) = kotlin_prints(
        KOTLIN_DRIVER,
        "the_kotlin_collection_evicts_the_entry_inserted_longest_ago",
    ) {
        assert_eq!(printed, "ok");
    }
}

const KOTLIN_WALK_DRIVER: &str = r#"import @WALK@.WalkTable
import @WALK@.WalkTableHandle
import @WALK@.WalkTableInsertResult
import @ENTRY@.AgedEntry
import kotlin.system.exitProcess

fun expectThat(ok: Boolean, what: String) {
    if (!ok) {
        System.err.println("FAIL: $what")
        exitProcess(1)
    }
}

fun put(table: WalkTable): WalkTableHandle {
    val result = table.insert(AgedEntry())
    expectThat(result is WalkTableInsertResult.Ok, "a free slot is left")
    return (result as WalkTableInsertResult.Ok).handle
}

fun main() {
    val table = WalkTable()
    val a = put(table)
    val b = put(table)
    val c = put(table)
    expectThat(table.remove(a), "a is removed")
    val d = put(table)
    expectThat(d.slot == a.slot, "d takes the slot a freed")
    expectThat(table.walk().toList() == listOf(b.slot, c.slot, d.slot), "the walk is b, c, d")
    expectThat(table.count() == 3, "iteration visits the three entries")
    println("ok")
}
"#;

#[test]
fn the_kotlin_collection_walks_its_entries_in_insertion_order() {
    if let Some(printed) = kotlin_prints(
        KOTLIN_WALK_DRIVER,
        "the_kotlin_collection_walks_its_entries_in_insertion_order",
    ) {
        assert_eq!(printed, "ok");
    }
}

const KOTLIN_SORT_DRIVER: &str = r#"import @SORTED@.SortedTable
import @SORTED@.SortedTableHandle
import @SORTED@.SortedTableInsertResult
import @ENTRY@.AgedEntry
import kotlin.system.exitProcess

fun expectThat(ok: Boolean, what: String) {
    if (!ok) {
        System.err.println("FAIL: $what")
        exitProcess(1)
    }
}

fun put(table: SortedTable, key: UInt): SortedTableHandle {
    val result = table.insert(AgedEntry(callback_id = key))
    expectThat(result is SortedTableInsertResult.Ok, "a free slot is left")
    return (result as SortedTableInsertResult.Ok).handle
}

fun main() {
    val table = SortedTable()
    val three = put(table, 3u)
    val one = put(table, 1u)
    val two = put(table, 2u)
    expectThat(table.walk().toList() == listOf(one.slot, two.slot, three.slot), "the walk is 1, 2, 3")
    val secondTwo = put(table, 2u)
    expectThat(
        table.walk().toList() == listOf(one.slot, two.slot, secondTwo.slot, three.slot),
        "an equal key comes after the entries of that key inserted before it",
    )
    expectThat(table.remove(one), "1 is removed")
    val zero = put(table, 0u)
    expectThat(zero.slot == one.slot, "0 takes the slot 1 freed")
    expectThat(table.map { it.callback_id } == listOf(0u, 2u, 2u, 3u), "iteration visits 0, 2, 2 and 3 in that order")
    println("ok")
}
"#;

#[test]
fn the_kotlin_collection_walks_sorted_by_its_key() {
    if let Some(printed) = kotlin_prints(
        KOTLIN_SORT_DRIVER,
        "the_kotlin_collection_walks_sorted_by_its_key",
    ) {
        assert_eq!(printed, "ok");
    }
}

const PYTHON_DRIVER: &str = r#"from probepkg.@PAIR@ import PairTable
from probepkg.@TRIO@ import TrioTable
from probepkg.@ENTRY@ import AgedEntry


def expect_that(ok, what):
    if not ok:
        raise SystemExit("FAIL: " + what)


def put(table):
    handle = table.insert(AgedEntry(callback_id=0))
    expect_that(handle is not None, "oldest-wins never refuses")
    return handle


table = PairTable()
h = [put(table) for _ in range(4)]
expect_that(table.get(h[0]) is None, "the third insert evicts the first")
expect_that(table.get(h[1]) is None, "the fourth insert evicts the second")
expect_that(table.get(h[2]) is not None and table.get(h[3]) is not None, "the third and the fourth are held")
expect_that(len(table) == 2, "two entries are held")

table = PairTable()
a = put(table)
b = put(table)
expect_that(table.remove(a), "a is removed")
c = put(table)
expect_that(c.slot == a.slot, "c takes the slot a freed")
d = put(table)
expect_that(table.get(b) is None, "b, the oldest entry held, is evicted")
expect_that(d.slot == b.slot, "d takes the slot b held")
expect_that(table.get(c) is not None and table.get(d) is not None, "c and d are held")

table = TrioTable()
a = put(table)
b = put(table)
c = put(table)
expect_that(table.remove(b), "b is removed")
d = put(table)
expect_that(d.slot == b.slot, "d takes the slot b freed")
e = put(table)
expect_that(table.get(a) is None, "a, the oldest, is evicted")
f = put(table)
expect_that(table.get(c) is None, "c is older than d, though d sits in a lower slot")
expect_that(all(table.get(x) is not None for x in (d, e, f)), "d, e and f are held")
expect_that(len(table) == 3, "three entries are held")
print("ok")
"#;

/// What `driver` prints, run over the generated package, or `None`
/// when no Python is on PATH and `test` is skipped.
fn python_prints(driver: &str, test: &str) -> Option<String> {
    let (dir, outputs) = generate(Language::Python);
    let Some(python) = toolchain::locate_any(&["python3", "python"]) else {
        toolchain::skipped(&format!("{test}: python3 not on PATH"));
        return None;
    };
    let module_of = |declaration: &str| {
        let (name, _) = file_holding(&outputs, declaration);
        name.strip_suffix(".py")
            .expect("a Python module")
            .to_string()
    };
    let driver = driver
        .replace("@PAIR@", &module_of("class PairTable:"))
        .replace("@TRIO@", &module_of("class TrioTable:"))
        .replace("@WALK@", &module_of("class WalkTable:"))
        .replace("@SORTED@", &module_of("class SortedTable:"))
        .replace("@ENTRY@", &module_of("class AgedEntry"));
    // One package holds every module; the codec imports the runtime package,
    // which PYTHONPATH supplies.
    let out = dir.path().join("py_out");
    let package = out.join("probepkg");
    lay_out(&outputs, &package, |name| name.ends_with("_test.py"));
    fs::write(package.join("__init__.py"), "").expect("write __init__.py");
    Some(run(
        Command::new(&python)
            .arg("-c")
            .arg(driver)
            .current_dir(&out)
            .env(
                "PYTHONPATH",
                repo_root().join("backends/python/forge-runtime"),
            ),
        "the Python probe",
    ))
}

#[test]
fn the_python_collection_evicts_the_entry_inserted_longest_ago() {
    if let Some(printed) = python_prints(
        PYTHON_DRIVER,
        "the_python_collection_evicts_the_entry_inserted_longest_ago",
    ) {
        assert_eq!(printed, "ok");
    }
}

const PYTHON_WALK_DRIVER: &str = r#"from probepkg.@WALK@ import WalkTable
from probepkg.@ENTRY@ import AgedEntry


def expect_that(ok, what):
    if not ok:
        raise SystemExit("FAIL: " + what)


def put(table, callback_id):
    handle = table.insert(AgedEntry(callback_id=callback_id))
    expect_that(handle is not None, "a free slot is left")
    return handle


table = WalkTable()
a = put(table, 1)
b = put(table, 2)
c = put(table, 3)
expect_that(table.remove(a), "a is removed")
d = put(table, 4)
expect_that(d.slot == a.slot, "d takes the slot a freed")
expect_that(list(table.walk()) == [b.slot, c.slot, d.slot], "the walk is b, c, d")
expect_that([entry.callback_id for entry in table] == [2, 3, 4], "iteration visits b, c and d in that order")
print("ok")
"#;

#[test]
fn the_python_collection_walks_its_entries_in_insertion_order() {
    if let Some(printed) = python_prints(
        PYTHON_WALK_DRIVER,
        "the_python_collection_walks_its_entries_in_insertion_order",
    ) {
        assert_eq!(printed, "ok");
    }
}

const PYTHON_SORT_DRIVER: &str = r#"from probepkg.@SORTED@ import SortedTable
from probepkg.@ENTRY@ import AgedEntry


def expect_that(ok, what):
    if not ok:
        raise SystemExit("FAIL: " + what)


def put(table, key):
    handle = table.insert(AgedEntry(callback_id=key))
    expect_that(handle is not None, "a free slot is left")
    return handle


table = SortedTable()
three = put(table, 3)
one = put(table, 1)
two = put(table, 2)
expect_that(list(table.walk()) == [one.slot, two.slot, three.slot], "the walk is 1, 2, 3")
second_two = put(table, 2)
expect_that(
    list(table.walk()) == [one.slot, two.slot, second_two.slot, three.slot],
    "an equal key comes after the entries of that key inserted before it",
)
expect_that(table.remove(one), "1 is removed")
zero = put(table, 0)
expect_that(zero.slot == one.slot, "0 takes the slot 1 freed")
expect_that([entry.callback_id for entry in table] == [0, 2, 2, 3], "iteration visits 0, 2, 2 and 3 in that order")
print("ok")
"#;

#[test]
fn the_python_collection_walks_sorted_by_its_key() {
    if let Some(printed) = python_prints(
        PYTHON_SORT_DRIVER,
        "the_python_collection_walks_sorted_by_its_key",
    ) {
        assert_eq!(printed, "ok");
    }
}
