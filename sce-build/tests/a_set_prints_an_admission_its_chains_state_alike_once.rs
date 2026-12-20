// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0225, D1 and D3: an admission two chains or more of a generated set
//! state alike over one entry codec is printed once, in the entry codec's
//! module, named by the digest of its value; and the rule two chains or more of
//! the set are scanned by is printed once, in the set's module of shared bodies,
//! whatever codec their entries are of and whatever each admits (amendment of
//! 2026-12-17). Each such chain's scan names the rule there beside the admission
//! it states and its own site, and its keep names the admission. A chain whose
//! admission or rule no other chain of its set states, and every chain of a
//! document generated alone, prints its own.
//!
//! The set is written to a scratch folder: the entry codec of the tree's
//! fixtures (`codec_chain_admit_entry`) and chains over it, two of which state
//! one admission, one keeping entries and one not, and one of which states
//! another. Its sites are counted as a build counts them
//! ([`shared_set::generated`]), and each document is generated with its
//! view and the set's count, as `generate --with-imports --views` generates it.
//! The set is then compiled with `rustc` and read, so the admission printed in
//! one module judges the chains of the others.
//!
//! A chain that reads a body by a codec states the admission a chain that
//! reads none does: the body is read by a type of the chain's own module, its
//! bodies, which its site's rule names beside the admission (docs/adr/0225,
//! D7, amendment of 2026-12-20), so the admission is printed once in the entry
//! codec's module as well, whatever alias each document imports the body's
//! codec under.

mod common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::shared_set;
use sce_build::forge::body_reads::{ColdCodecs, InlineDecode};
use sce_build::ForgeCompileOptions;

/// The tree's fixtures, where the entry codec is.
fn resources() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/forge/resources")
}

/// The entry codec every chain of the set reads its entries by: `ext_id` at
/// bits 0 to 3 of its header, the mark `M` at bit 4 and the flag `Z` that
/// says another entry follows at bit 7, then one byte of value.
const ENTRY: &str = "codec_chain_admit_entry";

/// The chains of the set, each by its codec's name and the identities it
/// knows: the first two state one admission, the first keeping entries and the
/// second keeping none, which is no part of what it admits; the third states
/// another.
const CHAINS: [(&str, &str); 3] = [
    (
        "codec_twin_keeping",
        r#"<sce:known id="0x1" mandatory="false" keep="ext_one"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse" keep="ext_two"/>"#,
    ),
    (
        "codec_twin_bare",
        r#"<sce:known id="0x1" mandatory="false"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse"/>"#,
    ),
    (
        "codec_other",
        r#"<sce:known id="0x1" mandatory="false" keep="ext_one"/>
      <sce:known id="0x3" mandatory="false"/>"#,
    ),
];

/// A codec named `name` of a kind byte, a chain of the entry codec that knows
/// the identities `known` and refuses an unknown one marked mandatory, and a
/// trailer byte.
fn chain_codec(name: &str, known: &str) -> String {
    chain_codec_importing(name, "", known)
}

/// [`chain_codec`], its document importing `imports` besides the entry codec.
fn chain_codec_importing(name: &str, imports: &str, known: &str) -> String {
    format!(
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{name}">
  <sce:import src="{ENTRY}.scxml" kind="codec" as="{ENTRY}"/>
  {imports}
  <datamodel>
    <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
    <sce:tlv-chain id="extensions" type="{ENTRY}" sce:byte="1"
                   max-depth="4" terminate-on="entry-flag" entry-flag-name="Z"
                   entry-id="header" entry-id-except="header.Z"
                   unknown-mandatory="refuse" mandatory-flag="header.M">
      {known}
    </sce:tlv-chain>
    <sce:field id="trailer" sce:type="uint8" sce:byte="2" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
    )
}

/// The documents of a set of the entry codec and the chains `chains`, each by
/// its codec's name and its text.
fn documents(chains: &[(&str, &str)]) -> Vec<(String, String)> {
    let entry = std::fs::read_to_string(resources().join(format!("{ENTRY}.scxml")))
        .expect("the entry codec is a fixture of the tree");
    std::iter::once((ENTRY.to_string(), entry))
        .chain(
            chains
                .iter()
                .map(|(name, known)| (name.to_string(), chain_codec(name, known))),
        )
        .collect()
}

/// The Rust of each document of `set` and the module of the set's shared
/// bodies ([`shared_set::generated`]).
fn generated(dir: &Path, set: &[(String, String)], as_a_set: bool) -> shared_set::GeneratedSet {
    shared_set::generated(dir, set, as_a_set)
}

/// The code of the document named `name` of `set`, its whitespace read as one
/// space.
fn flat(set: &shared_set::GeneratedSet, name: &str) -> String {
    shared_set::flat(set.code(name))
}

/// The names of the admissions the entry codec's module `entry` prints.
fn shared_names(entry: &str) -> Vec<String> {
    shared_of(entry, "CHAIN_ADMIT_")
}

/// The names of the `static`s the entry codec's module `entry` prints for its
/// set whose names start with `prefix`.
fn shared_of(entry: &str, prefix: &str) -> Vec<String> {
    entry
        .split("pub(super) static ")
        .skip(1)
        .filter_map(|after| after.split(':').next())
        .filter(|name| name.starts_with(prefix))
        .map(str::to_string)
        .collect()
}

/// A set whose two chains state one admission prints it once, in the entry
/// codec's module, and the one rule all three chains state once, in its module
/// of shared bodies; each chain scans by that rule, handed the admission it
/// states and its own site, and keeps by the admission; the chain that states
/// another admission prints its own and names the same rule, and no chain
/// declares a judge of its own (docs/adr/0225, D2 and D3).
///
/// Turns red where `SetAdmissions::count` of `shared_admissions.rs` or
/// `SetScans::count` of `shared_scans.rs` counts a chain under another entry
/// or not at all, where `SharedAdmission::of` or `ChainScanPlan::shared` takes
/// a part of the chain's site (its kept fields, its name) into the value, where
/// `ChainScanPlan::shared` takes what the chain admits into the rule, where
/// `codec.rs.jinja2` prints a shared chain's own `static`, where
/// `tlv_chain_decode_stmt` hands the shared rule another admission or site, or where
/// `ChainNotes::judge` of `rust_view.rs` declares a judge of the view's own.
#[test]
fn a_set_prints_one_admission_for_the_chains_that_state_it_alike() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(&CHAINS), true);
    let entry = flat(&codes, ENTRY);
    let names = shared_names(&entry);
    assert_eq!(
        names.len(),
        1,
        "the entry codec prints one admission for its set:\n{entry}"
    );
    let shared = format!("super::{ENTRY}::{}", names[0]);
    let module = shared_set::flat(&codes.shared);
    let scans = shared_of(&module, "CHAIN_SCAN_");
    assert_eq!(
        scans.len(),
        1,
        "the module of shared bodies prints one rule for the set:\n{module}"
    );
    assert_eq!(
        module.matches("ChainScanTable::new(").count(),
        1,
        "the rule of the set is printed once:\n{module}"
    );
    for name in [
        ENTRY,
        "codec_twin_keeping",
        "codec_twin_bare",
        "codec_other",
    ] {
        let code = flat(&codes, name);
        assert!(
            !code.contains("ChainScanTable::new("),
            "{name} prints a rule its set shares:\n{code}"
        );
    }
    for (twin, own) in [
        ("codec_twin_keeping", "CODEC_TWIN_KEEPING_EXTENSIONS"),
        ("codec_twin_bare", "CODEC_TWIN_BARE_EXTENSIONS"),
    ] {
        let code = flat(&codes, twin);
        assert!(
            code.contains(&format!(
                "ChainSiteRule::new(&{own}_SITE, &super::shared_bodies::{}, &{shared},",
                scans[0]
            )),
            "{twin} does not scan by the rule and the admission its set shares, at its own site:\n{code}"
        );
        assert!(
            !code.contains(&format!("static {own}_ADMIT"))
                && !code.contains(&format!("const {own}_RULES"))
                && !code.contains(&format!("&{own}_ADMIT"))
                && !code.contains(&format!("static {own}_SCAN")),
            "{twin} prints an admission or a scan table of its own:\n{code}"
        );
    }
    let keeping = flat(&codes, "codec_twin_keeping");
    for keep in [
        format!("&{shared}, &const {{ {shared}.kept_by_rank::<2>(&[(0x1, 0), (0x2, 1)]) }}, &[]);"),
        "::sce_forge_runtime::codec::Kept::new([]).keeping(&mut _slots_extensions)\
         .heading(&mut _first);"
            .to_string(),
    ] {
        assert!(
            keeping.contains(&keep),
            "codec_twin_keeping does not keep by the admission its set shares (`{keep}`):\n{keeping}"
        );
    }
    let other = flat(&codes, "codec_other");
    assert!(
        other.contains(
            "static CODEC_OTHER_EXTENSIONS_ADMIT: ::sce_forge_runtime::codec::ChainAdmit ="
        ) && other.contains(&format!(
            "ChainSiteRule::new(&CODEC_OTHER_EXTENSIONS_SITE, &super::shared_bodies::{}, \
             &CODEC_OTHER_EXTENSIONS_ADMIT,",
            scans[0]
        )) && !other.contains("CHAIN_ADMIT_"),
        "codec_other, whose admission no other chain states, does not judge by its own and \
         scan by the rule its set shares:\n{other}"
    );
    // A chain that keeps entries keeps them by its scan, by the shared
    // admission's ranks; each chain keeps its first entry in the keep it
    // hands the walk (docs/adr/0225, D2, amendment of 2026-12-17, and D7).
    let bare = flat(&codes, "codec_twin_bare");
    let first = "::sce_forge_runtime::codec::Kept::new([]).heading(&mut _first);";
    assert!(
        bare.contains(first),
        "codec_twin_bare does not keep its first entry by the runtime's keep:\n{bare}"
    );
    for (name, _) in CHAINS {
        let code = flat(&codes, name);
        assert!(
            !code.contains("struct Noted") && !code.contains("Judge<"),
            "{name} declares a judge of its own:\n{code}"
        );
    }
}

/// An admission one chain of the set states is its own, though the set holds
/// other chains of the entry codec; and a document generated alone, a set of
/// one, shares nothing.
///
/// Turns red where `SetAdmissions::shared_of` of `shared_admissions.rs`
/// shares an admission one chain states, or where the generator names a shared
/// admission its set did not count.
#[test]
fn an_admission_one_chain_states_is_printed_with_its_chain() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let once = documents(&[CHAINS[0], CHAINS[2]]);
    let codes = generated(dir.path(), &once, true);
    assert_eq!(
        shared_names(&flat(&codes, ENTRY)),
        Vec::<String>::new(),
        "an admission one chain states is shared"
    );
    assert!(flat(&codes, "codec_twin_keeping").contains(
        "static CODEC_TWIN_KEEPING_EXTENSIONS_ADMIT: ::sce_forge_runtime::codec::ChainAdmit ="
    ));
    let alone = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(alone.path(), &documents(&CHAINS), false);
    assert_eq!(shared_names(&flat(&codes, ENTRY)), Vec::<String>::new());
    assert!(
        codes.shared.is_empty(),
        "a document generated alone shares an item:\n{}",
        codes.shared
    );
    for (twin, admit) in [
        ("codec_twin_keeping", "CODEC_TWIN_KEEPING_EXTENSIONS_ADMIT"),
        ("codec_twin_bare", "CODEC_TWIN_BARE_EXTENSIONS_ADMIT"),
    ] {
        let code = flat(&codes, twin);
        assert!(
            code.contains(&format!("static {admit}: "))
                && !code.contains("CHAIN_ADMIT_")
                && !code.contains("CHAIN_SCAN_"),
            "{twin}, generated alone, does not print its own admission:\n{code}"
        );
    }
}

/// The lines a program prints that is the modules `modules`, each by its name
/// and its code, and `main`, which reads the frames of its codecs and prints
/// a verdict of each by `verdict`: compiled with `rustc` in `build`, a
/// folder of the caller's own, and run.
fn probe(build: &Path, modules: &[(&str, &str)], main: &str) -> Vec<String> {
    let mut program = String::new();
    for (name, code) in modules {
        writeln!(
            program,
            "#[allow(dead_code, unused_imports)]\nmod {name} {{\n{code}\n}}"
        )
        .expect("write a module");
    }
    program.push_str(
        r#"
use ::sce_forge_runtime::codec::SceCursor;

fn verdict<T, E: core::fmt::Debug>(read: Result<T, E>) -> String {
    match read {
        Ok(_) => "ok".to_string(),
        Err(e) => format!("{e:?}"),
    }
}
"#,
    );
    program.push_str(main);
    std::fs::create_dir_all(build).expect("a build folder");
    std::fs::write(build.join("main.rs"), program).expect("write the program");
    let compiled = Command::new("rustc")
        .args(["--edition", "2021", "main.rs", "-o", "probe"])
        .args(common::rust_runtime::rustc_flags(&build.join("runtime")))
        .current_dir(build)
        .output()
        .expect("run rustc");
    assert!(
        compiled.status.success(),
        "the set does not compile:\n{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let ran = Command::new(build.join("probe"))
        .output()
        .expect("run the probe");
    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8_lossy(&ran.stdout)
        .lines()
        .map(str::to_string)
        .collect()
}

/// The set compiles, and the admission printed once judges both chains that
/// share it as each would judge by its own: a second entry of 0x2 refuses the
/// frame of either, and is read past by the chain that does not know 0x2; the
/// chain that keeps entries keeps them by it.
///
/// Turns red where `codec.rs.jinja2` prints the shared `static` where a sibling
/// module cannot name it, or where `SharedAdmission::context` writes a known
/// identity, its repeat rule or a span other than the chain's own.
#[test]
fn the_chains_that_share_an_admission_are_judged_by_it() {
    if !shared_set::rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(&CHAINS), true);
    let modules: Vec<(&str, &str)> = codes.modules();
    // The kind byte, an entry of 0x1 with Z set, an entry of 0x2, the trailer;
    // and the same frame with a second entry of 0x2 in place of the first.
    let printed = probe(
        &dir.path().join("build"),
        &modules,
        r#"
fn main() {
    let kept = [0x00u8, 0x81, 0xAA, 0x02, 0xBB, 0x07];
    let repeated = [0x00u8, 0x82, 0x01, 0x02, 0x02, 0x07];
    let view = codec_twin_keeping::CodecTwinKeepingView::decode(&mut SceCursor::new(&kept))
        .expect("the keeping twin reads the frame");
    println!("kept {} {}", view.ext_one.is_some(), view.ext_two.is_some());
    println!(
        "keeping {}",
        verdict(codec_twin_keeping::CodecTwinKeepingView::decode(&mut SceCursor::new(&repeated)))
    );
    println!(
        "bare {}",
        verdict(codec_twin_bare::CodecTwinBareView::decode(&mut SceCursor::new(&repeated)))
    );
    println!(
        "other {}",
        verdict(codec_other::CodecOtherView::decode(&mut SceCursor::new(&repeated)))
    );
}
"#,
    );
    assert_eq!(
        printed,
        [
            "kept true true",
            "keeping ChainEntryRefused",
            "bare ChainEntryRefused",
            "other ok",
        ]
    );
}

/// The codec of the tree's fixtures the bodies below are read by: one VLE value,
/// whose decode takes no input.
const BODY: &str = "codec_zenoh_ext_zint";

/// The chains of a set whose two chains state one admission and read the body
/// of 0x1 by [`BODY`], each document importing it under an alias of its own,
/// and each view keeping the entry of 0x1.
const READING: [(&str, &str); 2] = [
    ("codec_reads_a", "zint_body"),
    ("codec_reads_b", "ext_zint"),
];

/// The documents of a set of the entry codec, [`BODY`] and the chains
/// [`READING`], each by its codec's name and its text.
fn reading_documents() -> Vec<(String, String)> {
    let body = std::fs::read_to_string(resources().join(format!("{BODY}.scxml")))
        .expect("the body's codec is a fixture of the tree");
    let mut set = documents(&[]);
    set.push((BODY.to_string(), body));
    for (name, alias) in READING {
        let imports = format!(r#"<sce:import src="{BODY}.scxml" kind="codec" as="{alias}"/>"#);
        let known = format!(
            r#"<sce:known id="0x1" mandatory="false" body="{alias}" keep="kept_one"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse"/>"#
        );
        set.push((
            name.to_string(),
            chain_codec_importing(name, &imports, &known),
        ));
    }
    set
}

/// The walk of [`BODY`], at which each chain's bodies read the body of 0x1.
const BODY_WALK: &str = "super::codec_zenoh_ext_zint::CodecZenohExtZintWalk";

/// The read of the body of 0x1 by [`BODY`], the one arm of each chain's
/// bodies (docs/adr/0225, D7, amendment of 2026-12-20).
fn body_arm() -> String {
    format!(
        "0 => ::sce_forge_runtime::codec::read_known_body::<{BODY_WALK}, H>(reader, hook, set, \
         (site, 0x1), (entry, 1)),"
    )
}

/// A set whose two chains state one admission and read a body by a codec
/// prints the admission once, in the entry codec's module, though each
/// document imports the codec under another alias; each chain judges and
/// keeps by it there, reads its body by bodies of its own module that the rule
/// of its site names beside the admission, and prints no admission or rules of
/// its own (docs/adr/0225, D1 and D7, amendment of 2026-12-20). Generated
/// alone, each chain prints its own admission. Shared or not, the body is read
/// by the runtime's one read of a known body at the walk of its codec, which no
/// function of a module wraps (docs/adr/0199, D4).
///
/// Turns red where `SharedAdmission::of` of `shared_admissions.rs` holds a
/// part of the chain's bodies, where `SharedAdmission::path` names the
/// admission outside the entry codec's module, where `chain_site_rule_item`
/// of `rust_view.rs` admits by the bare admission, or where
/// `chain_bodies_item` reads the body by anything but the runtime's
/// `read_known_body` at the body codec's walk.
#[test]
fn a_set_prints_one_admission_for_the_chains_that_read_a_body_alike() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = shared_set::generated(dir.path(), &reading_documents(), true);
    let module = shared_set::flat(&set.shared);
    assert!(
        shared_of(&module, "CHAIN_ADMIT_").is_empty(),
        "the module of shared bodies prints an admission:\n{module}"
    );
    let rules = shared_of(&module, "CHAIN_SCAN_");
    assert_eq!(
        rules.len(),
        1,
        "the module of shared bodies prints the one rule of the two chains:\n{module}"
    );
    let names = shared_names(&shared_set::flat(set.code(ENTRY)));
    assert_eq!(
        names.len(),
        1,
        "the entry codec's module prints one admission for the set"
    );
    let shared = format!("super::{ENTRY}::{}", names[0]);
    for (name, _) in READING {
        let code = shared_set::flat(set.code(name));
        let own = name.to_ascii_uppercase();
        let bodies = format!(
            "{}ExtensionsBodies",
            sce_build::filters::to_pascal_case(name.to_string())
        );
        for said in [
            format!(
                "ChainSiteRule::new(&{own}_EXTENSIONS_SITE, &super::shared_bodies::{}, \
                 ::sce_forge_runtime::codec::AdmitsReading::new(&{shared}),",
                rules[0]
            ),
            format!("pub enum {bodies} {{}}"),
            body_arm(),
        ] {
            assert!(
                code.contains(&said),
                "{name} does not print `{said}`:\n{code}"
            );
        }
        assert!(
            !code.contains(&format!("static {own}_EXTENSIONS_ADMIT"))
                && !code.contains(&format!("const {own}_EXTENSIONS_RULES"))
                && !code.contains("_extensions_body_0x1"),
            "{name} prints an admission, rules or a read of its own:\n{code}"
        );
    }
    let alone = tempfile::tempdir().expect("a scratch folder");
    let set = shared_set::generated(alone.path(), &reading_documents(), false);
    assert!(
        set.shared.is_empty(),
        "a document generated alone shares an item"
    );
    for (name, _) in READING {
        let code = shared_set::flat(set.code(name));
        let own = name.to_ascii_uppercase();
        assert!(
            code.contains(&format!("static {own}_EXTENSIONS_ADMIT: "))
                && code.contains(&body_arm())
                && !code.contains("_extensions_body_0x1")
                && !code.contains("CHAIN_ADMIT_"),
            "{name}, generated alone, does not print its own admission:\n{code}"
        );
    }
}

/// Each chain that shares an admission and reads a body compiles, every
/// warning denied, beside the module of shared bodies, the entry codec and the
/// body's codec alone, and the module compiles where no chain of the set does
/// (docs/adr/0225, D6 and D7, amendment of 2026-12-20).
///
/// Turns red where the macro `shared_admission` prints the admission where a
/// sibling module cannot name it, where `chain_bodies_item` of
/// `rust_view.rs` prints bodies that do not compile beside the hook trait
/// `hook_item` prints, or where an item a build may not call is not allowed
/// to be unused.
#[test]
fn each_chain_that_shares_an_admission_reading_a_body_compiles_beside_it_alone() {
    if !shared_set::rustc_present() {
        return;
    }
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = shared_set::generated(dir.path(), &reading_documents(), true);
    assert!(
        set.code(ENTRY).contains("CHAIN_ADMIT_"),
        "the set shares no admission:\n{}",
        set.code(ENTRY)
    );
    for (name, _) in READING {
        if let Err(refusal) =
            shared_set::compile_alone(&dir.path().join(name), &set, &[ENTRY, BODY, name])
        {
            panic!("{name} does not compile beside the shared admission alone:\n{refusal}");
        }
    }
    if let Err(refusal) = shared_set::compile_alone(&dir.path().join("none"), &set, &[ENTRY, BODY])
    {
        panic!("the module of shared bodies does not compile without its chains:\n{refusal}");
    }
}

/// The set of [`reading_documents`] as a build that names its hot roots and
/// makes tables of its cold codecs generates it (docs/adr/0180, D1 and D3):
/// each chain's codec read on the hot path where `hot`, printed beside the
/// layout of its view, which it states for a table that holds it; and a table
/// of its value's layout, its view read by that table, where not.
fn reading_by_tables(dir: &Path, hot: bool) -> shared_set::GeneratedSet {
    shared_set::generated_with(dir, &reading_documents(), |sites| {
        let roots: Vec<&str> = if hot {
            READING.iter().map(|(name, _)| *name).collect()
        } else {
            Vec::new()
        };
        let lists = sites
            .hot_codecs(roots)
            .unwrap_or_else(|e| panic!("the chains are codecs of the set: {e:?}"));
        ForgeCompileOptions {
            views: true,
            inline_decode: InlineDecode::Codecs(lists),
            body_reads: sites,
            cold_codecs: ColdCodecs::Tables,
            ..ForgeCompileOptions::default()
        }
    })
}

/// The layout of a view whose chain shares its rule and an admission, and
/// reads a body, scans by that one rule and is judged by that one admission,
/// whether the view is printed beside its layout or read by it: its row names
/// the admission in the entry codec's module, and no table of the codec states
/// a rule, an admission or rules of its own; the body is read by the chain's
/// bodies, which the hook trait the table is handed reads it by
/// (docs/adr/0225, D7, amendment of 2026-12-20). The set compiles, and each
/// chain admits, keeps and refuses by it.
///
/// Turns red where `lower_view` of `rust_table.rs` names the table's own
/// `LAYOUT_<CHAIN>_ADMIT` for a chain whose set shares its admission, where
/// `lower`, `lower_parts` or `lower_view` names a `LAYOUT_<CHAIN>_SCAN` for one
/// whose set shares its rule, where `forge_rust_table.jinja2` prints rules of
/// its own, or where the generator hands the table no admission the view
/// names.
#[test]
fn a_view_s_layout_judges_by_the_admission_its_set_shares() {
    for hot in [true, false] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = reading_by_tables(dir.path(), hot);
        let module = shared_set::flat(&set.shared);
        let names = shared_names(&shared_set::flat(set.code(ENTRY)));
        assert_eq!(
            names.len(),
            1,
            "hot {hot}: the entry codec's module prints one admission"
        );
        let shared = format!("super::{ENTRY}::{}", names[0]);
        for (name, _) in READING {
            let code = shared_set::flat(set.code(name));
            let rules = shared_of(&module, "CHAIN_SCAN_");
            assert_eq!(rules.len(), 1, "hot {hot}: one rule of the set:\n{module}");
            for said in [
                "::sce_forge_runtime::table::TableType for ".to_string(),
                format!(
                    "Form::Chain {{ scan: &super::shared_bodies::{}, site: ",
                    rules[0]
                ),
                format!("admit: Some(&{shared}), kept: Some(Self::LAYOUT_EXTENSIONS_KEPT),"),
                body_arm(),
            ] {
                assert!(
                    code.contains(&said),
                    "hot {hot}: {name} does not print `{said}`:\n{code}"
                );
            }
            for unsaid in [
                "LAYOUT_EXTENSIONS_ADMIT",
                "LAYOUT_EXTENSIONS_RULES",
                "LAYOUT_EXTENSIONS_SCAN",
                "_extensions_body_0x1",
            ] {
                assert!(
                    !code.contains(unsaid),
                    "hot {hot}: {name} names `{unsaid}`:\n{code}"
                );
            }
        }
        if !shared_set::rustc_present() {
            continue;
        }
        let modules: Vec<(&str, &str)> = set.modules();
        // The kind byte, an entry of 0x1 with Z set whose body is one ZInt, an
        // entry of 0x2, the trailer; and a frame with a second entry of 0x2.
        let printed = probe(
            &dir.path().join("build"),
            &modules,
            r#"
fn main() {
    let read = [0x00u8, 0x81, 0x2A, 0x02, 0xBB, 0x07];
    let repeated = [0x00u8, 0x82, 0x01, 0x02, 0x02, 0x07];
    let a = codec_reads_a::CodecReadsAView::decode(&mut SceCursor::new(&read))
        .expect("codec_reads_a reads the frame");
    println!("a {}", a.kept_one.is_some());
    println!(
        "a {}",
        verdict(codec_reads_a::CodecReadsAView::decode(&mut SceCursor::new(&repeated)))
    );
    let b = codec_reads_b::CodecReadsBView::decode(&mut SceCursor::new(&read))
        .expect("codec_reads_b reads the frame");
    println!("b {}", b.kept_one.is_some());
    println!(
        "b {}",
        verdict(codec_reads_b::CodecReadsBView::decode(&mut SceCursor::new(&repeated)))
    );
}
"#,
        );
        assert_eq!(
            printed,
            [
                "a true",
                "a ChainEntryRefused",
                "b true",
                "b ChainEntryRefused",
            ],
            "hot {hot}"
        );
    }
}

/// Chains over two entry codecs that state one rule name one `static` of it: a
/// rule is bits of a number and a place among an entry's fields, and no part of
/// it is the codec whose fields they are (docs/adr/0225, D3, amendment of
/// 2026-12-17). The set compiles with one of the chains left out of it, since
/// the module the rule is printed in is no codec's, and each chain reads its
/// frame by it.
///
/// Turns red where `SetScans::count` of `shared_scans.rs` counts a rule under
/// the entry codec of its chain, or where `rust_chain_scans` of `generator.rs`
/// prints it in a codec's module.
#[test]
fn chains_over_two_entry_codecs_name_one_rule() {
    const TWIN_ENTRY: &str = "codec_chain_admit_entry_twin";
    let mut set = documents(&[CHAINS[0]]);
    let twin_entry = set[0].1.replace(
        &format!("name=\"{ENTRY}\""),
        &format!("name=\"{TWIN_ENTRY}\""),
    );
    assert_ne!(twin_entry, set[0].1, "the entry's twin is named for itself");
    set.push((TWIN_ENTRY.to_string(), twin_entry));
    set.push((
        "codec_over_twin".to_string(),
        chain_codec("codec_over_twin", CHAINS[2].1).replace(ENTRY, TWIN_ENTRY),
    ));
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &set, true);
    let module = shared_set::flat(&codes.shared);
    let scans = shared_of(&module, "CHAIN_SCAN_");
    assert_eq!(scans.len(), 1, "one rule of the two chains:\n{module}");
    for name in ["codec_twin_keeping", "codec_over_twin"] {
        let code = flat(&codes, name);
        let own = name.to_ascii_uppercase();
        assert!(
            code.contains(&format!(
                "ChainSiteRule::new(&{own}_EXTENSIONS_SITE, &super::shared_bodies::{}, \
                 &{own}_EXTENSIONS_ADMIT,",
                scans[0]
            )),
            "{name} does not scan by the one rule:\n{code}"
        );
    }
    if !shared_set::rustc_present() {
        return;
    }
    for (alone, entry) in [
        ("codec_twin_keeping", ENTRY),
        ("codec_over_twin", TWIN_ENTRY),
    ] {
        if let Err(refusal) =
            shared_set::compile_alone(&dir.path().join(alone), &codes, &[entry, alone])
        {
            panic!("{alone} does not compile beside the shared rule alone:\n{refusal}");
        }
    }
    let printed = probe(
        &dir.path().join("build"),
        &codes.modules(),
        r#"
fn main() {
    let read = [0x00u8, 0x81, 0xAA, 0x02, 0xBB, 0x07];
    let repeated = [0x00u8, 0x82, 0x01, 0x02, 0x02, 0x07];
    for frame in [&read, &repeated] {
        println!(
            "{} {}",
            verdict(codec_twin_keeping::CodecTwinKeepingView::decode(&mut SceCursor::new(frame))),
            verdict(codec_over_twin::CodecOverTwinView::decode(&mut SceCursor::new(frame)))
        );
    }
}
"#,
    );
    assert_eq!(printed, ["ok ok", "ChainEntryRefused ok"]);
}
