// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! docs/adr/0225, D1, D3 and D7, fifth amendment: each admission the chains of
//! a generated set state, and each rule they are scanned by, is printed once,
//! an entry of the tables of the set's chains its module of shared bodies
//! prints (`SetChains`), named by the digest of its value, whatever chains
//! state it alike, whatever codec their entries are of and whatever each
//! admits. The rule of each chain's site is a constant of its codec's module
//! that names the places of its scan, of its admission and of the runs of
//! places its view keeps and notes the entries by in those tables, beside its
//! own site. Every chain of a document generated alone names the tables of its
//! own codec's chains.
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
//! A chain that reads a body by a codec reads it by the bodies of the set,
//! one type its module of shared bodies prints for every chain of the set over
//! an entry one of whose chains reads a body, which its site's rule names; its
//! admission holds where the numbers of the codecs each rank's body is read by
//! start, and where an entry's body starts (docs/adr/0225, D7, amendment of
//! 2026-12-20 and fifth amendment), so chains that read alike state one
//! admission, printed once in the set's tables whatever alias each document
//! imports the body's codec under, and every chain over the entry,
//! those that read no body among them, is walked by one instance of the
//! runtime's walker.

use crate::common;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::shared_set;
use sce_build::forge::body_reads::{BodyReadSites, ColdCodecs, HotCodecs, InlineDecode};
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

/// The tables of the chains of a set, as a chain's module names them
/// (docs/adr/0225, D7, fifth amendment).
const SET_CHAINS: &str = "super::shared_bodies::SetChains";

/// The names of the entries of the table `table` (`SCAN`, `ADMIT` or
/// `PLACES`) of the set's tables the code `code` names, each once, in the
/// order it first names them: the table's name and the 16 digits of the
/// digest that follow it.
fn named(code: &str, table: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for after in code.split(&format!("{SET_CHAINS}::{table}_")).skip(1) {
        let name = format!("{table}_{}", after.get(..16).unwrap_or(after));
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The one entry of the table `table` of the set's tables the code of
/// `name` names.
fn one_named(code: &str, table: &str, name: &str) -> String {
    let names = named(code, table);
    assert_eq!(
        names.len(),
        1,
        "{name} names other than one {table} of its set's tables:\n{code}"
    );
    names[0].clone()
}

/// A set prints each admission and each rule its chains state once, in the
/// tables of its chains in its module of shared bodies: the two chains that
/// state one admission name one entry of it, the chain that states another
/// names another, and all three name the one rule they state; each chain's
/// site rule names those places beside its own site, and the view that keeps
/// entries names the run of slots the shared admission makes. No codec's
/// module prints a scan, an admission or tables of its own, and no chain
/// declares a judge of its own (docs/adr/0225, D1, D2, D3 and D7, fifth
/// amendment).
///
/// Turns red where `ChainTableSet::add` of `chain_tables.rs` holds a value
/// twice, where `ChainTableEntry::name` takes a part of the chain's site (its
/// kept fields, its name) or what the chain admits into a scan's name, where
/// `rust_chain_named` of `generator.rs` hands a codec of a set the tables
/// of its own, where `chain_site_rule_item` of `rust_view.rs` names another
/// entry or site, or where `ChainNotes::judge` declares a judge of the
/// view's own.
#[test]
fn a_set_prints_one_admission_for_the_chains_that_state_it_alike() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &documents(&CHAINS), true);
    let module = shared_set::flat(&codes.shared);
    assert_eq!(
        module.matches("ChainScanTable::new(").count(),
        1,
        "the rule of the set is printed once:\n{module}"
    );
    assert_eq!(
        module.matches("ChainAdmit::new(").count(),
        2,
        "the set's tables do not hold its two admissions, each once:\n{module}"
    );
    for name in [
        ENTRY,
        "codec_twin_keeping",
        "codec_twin_bare",
        "codec_other",
    ] {
        let code = flat(&codes, name);
        assert!(
            !code.contains("ChainScanTable::new(")
                && !code.contains("ChainAdmit::new(")
                && !code.contains("ChainTables for"),
            "{name} prints a rule, an admission or tables of its own:\n{code}"
        );
    }
    let keeping = flat(&codes, "codec_twin_keeping");
    let scan = one_named(&keeping, "SCAN", "codec_twin_keeping");
    let shared = one_named(&keeping, "ADMIT", "codec_twin_keeping");
    for (twin, own) in [
        ("codec_twin_keeping", "CODEC_TWIN_KEEPING_EXTENSIONS"),
        ("codec_twin_bare", "CODEC_TWIN_BARE_EXTENSIONS"),
    ] {
        let code = flat(&codes, twin);
        assert!(
            code.contains(&format!(
                "ChainSiteRule::new({own}_SITE, {SET_CHAINS}::{scan}, \
                 ::sce_forge_runtime::codec::AdmitsReading::new({SET_CHAINS}::{shared})"
            )),
            "{twin} does not scan by the rule and the admission its set shares, at its own site:\n{code}"
        );
        assert!(
            !code.contains(&format!("{own}_ADMIT"))
                && !code.contains(&format!("{own}_RULES"))
                && !code.contains(&format!("{own}_SCAN")),
            "{twin} names an admission or a scan table of its own:\n{code}"
        );
    }
    let slots =
        format!("&Self::ADMITS[Self::{shared} as usize].kept_by_rank::<2>(&[(0x1, 0), (0x2, 1)]),");
    assert!(
        module.contains(&slots),
        "the set's tables do not hold the slots by the shared admission (`{slots}`):\n{module}"
    );
    for keep in [
        format!(
            "::sce_forge_runtime::codec::AdmitsReading::new({SET_CHAINS}::{shared})\
             .placing({SET_CHAINS}::PLACES_"
        ),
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
    let admits = named(&other, "ADMIT");
    assert!(
        other.contains(&format!(
            "ChainSiteRule::new(CODEC_OTHER_EXTENSIONS_SITE, {SET_CHAINS}::{scan}, \
             ::sce_forge_runtime::codec::AdmitsReading::new({SET_CHAINS}::ADMIT_"
        )) && admits.len() == 1
            && admits[0] != shared,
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

/// An admission one chain of the set states is an entry of the set's tables
/// as one two chains state is, so every chain of the set names one type of
/// tables; and a document generated alone, a set of one, shares nothing: its
/// codec prints the tables of its own chains, which its chains name
/// (docs/adr/0225, D7, fifth amendment).
///
/// Turns red where `BodyReadSites::holds_chain_tables` of `body_reads.rs`
/// holds a codec generated alone to its set's tables, or where
/// `rust_chain_named` of `generator.rs` leaves an admission one chain
/// states out of them.
#[test]
fn an_admission_one_chain_states_is_printed_with_its_chain() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let once = documents(&[CHAINS[0], CHAINS[2]]);
    let codes = generated(dir.path(), &once, true);
    let module = shared_set::flat(&codes.shared);
    assert_eq!(
        module.matches("ChainAdmit::new(").count(),
        2,
        "the set's tables do not hold the admission each chain states:\n{module}"
    );
    let keeping = flat(&codes, "codec_twin_keeping");
    assert!(
        named(&keeping, "ADMIT").len() == 1 && !keeping.contains("ChainAdmit::new("),
        "codec_twin_keeping does not judge by its set's tables:\n{keeping}"
    );
    let alone = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(alone.path(), &documents(&CHAINS), false);
    assert!(
        codes.shared.is_empty(),
        "a document generated alone shares an item:\n{}",
        codes.shared
    );
    for twin in ["codec_twin_keeping", "codec_twin_bare"] {
        let code = flat(&codes, twin);
        let tables = format!(
            "{}Chains",
            sce_build::filters::to_pascal_case(twin.to_string())
        );
        assert!(
            code.contains(&format!("pub struct {tables};"))
                && code.contains(&format!("ChainTables for {tables} {{"))
                && code.contains("ChainAdmit::new(")
                && code.contains(&format!(
                    "::sce_forge_runtime::codec::AdmitsReading::new({tables}::ADMIT_"
                ))
                && !code.contains("shared_bodies"),
            "{twin}, generated alone, does not print the tables of its own chains:\n{code}"
        );
    }
}

/// The lines a program prints that is the modules `modules`, each by its name
/// and its code, and `main`, which reads the frames of its codecs and prints
/// a verdict of each by `verdict`: compiled with `rustc` in `build`, a
/// folder of the caller's own, and run.
fn probe(build: &Path, modules: &[(&str, &str)], main: &str) -> Vec<String> {
    probe_with(build, modules, main, &[])
}

/// [`probe`], the program built with the features `features` on, as Cargo
/// hands `rustc` a package's features.
fn probe_with(
    build: &Path,
    modules: &[(&str, &str)],
    main: &str,
    features: &[&str],
) -> Vec<String> {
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
        .args(
            features
                .iter()
                .flat_map(|feature| ["--cfg".to_string(), format!("feature=\"{feature}\"")]),
        )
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
/// Turns red where `chain_tables.rs.jinja2` prints the set's tables where a
/// sibling module cannot name them, or where `ChainScanPlan::context` writes a known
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
/// and each view keeping the entry of 0x2, whose body no codec reads, so its
/// view is read by its table where its build makes tables (docs/adr/0180, D6,
/// amendment of 2026-12-22).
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
            r#"<sce:known id="0x1" mandatory="false" body="{alias}"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse" keep="kept_two"/>"#
        );
        set.push((
            name.to_string(),
            chain_codec_importing(name, &imports, &known),
        ));
    }
    set
}

/// docs/adr/0180, D6, amendment of 2026-12-22, and docs/adr/0225, D7: a view
/// that keeps the body of 0x1, which its document reads by [`BODY`], holds the
/// body's view, read once where the walk reads the body; a reader whose set
/// reads that body by another codec, the unit, reads it by the set's codec
/// for the set's judgement and again by the document's for the field, which is
/// none where the document's codec refuses the body the set admits; and an
/// observer's read, which reads no body, keeps none. Generated alone and as a
/// set, the codec compiles, every warning denied where its set shares its
/// bodies, and reads so.
///
/// Turns red where the runtime's `judge_entry_body` reads such a body no
/// second time, keeps what the set's codec read, or refuses the frame where the
/// document's codec refuses; where `numbered_bodies_item` of `rust_view.rs`
/// prints the arm of a codec a view keeps a body as the view of as one that
/// keeps nothing; or where the runtime's `body_step_keeping` keeps a body for
/// an observer.
#[test]
fn a_kept_body_a_set_reads_by_another_codec_is_read_again_by_the_documents() {
    if !shared_set::rustc_present() {
        return;
    }
    const UNIT: &str = "codec_zenoh_ext_unit";
    const KEEPS: &str = "codec_keeps_its_body";
    let mut set = documents(&[]);
    for codec in [BODY, UNIT] {
        let text = std::fs::read_to_string(resources().join(format!("{codec}.scxml")))
            .expect("the body's codec is a fixture of the tree");
        set.push((codec.to_string(), text));
    }
    set.push((
        KEEPS.to_string(),
        chain_codec_importing(
            KEEPS,
            &format!(
                r#"<sce:import src="{BODY}.scxml" kind="codec" as="zint_body"/>
  <sce:import src="{UNIT}.scxml" kind="codec" as="unit_body"/>
  <sce:admission-set name="other">
    <sce:body chain="extensions" id="0x1" codec="unit_body"/>
  </sce:admission-set>"#
            ),
            r#"<sce:known id="0x1" mandatory="false" body="zint_body" keep="kept_one"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse"/>"#,
        ),
    ));
    for as_a_set in [false, true] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let codes = generated(dir.path(), &set, as_a_set);
        let code = shared_set::flat(codes.code(KEEPS));
        // The bodies of the set state the place of the kept body, and the
        // bodies of the codec's own where its set is its document alone.
        let (bodies, place) = if as_a_set {
            (shared_set::flat(&codes.shared), format!("{SET_BODIES}Kept"))
        } else {
            (code.clone(), "CodecKeepsItsBodyBodiesKept".to_string())
        };
        for said in [
            "pub kept_one: ::sce_forge_runtime::codec::Maybe<super::codec_zenoh_ext_zint::"
                .to_string(),
            format!(
                "let mut _bodies_extensions = \
                 [(0x1, {place}::CodecZenohExtZint(&mut _out.kept_one))];"
            ),
            ".keeping_bodies(::sce_forge_runtime::codec::KeptBodies::new(&mut _bodies_extensions))"
                .to_string(),
        ] {
            assert!(
                code.contains(&said),
                "as a set {as_a_set}: {KEEPS} does not print `{said}`:\n{code}"
            );
        }
        // Its view is read into the place that keeps it, which the arm is
        // handed (docs/adr/0225, D7, eleventh amendment).
        let kept_arm = format!(
            "=> ::sce_forge_runtime::codec::judge_body_in_place::<{BODY_WALK}>( reader, \
             match place {{ Some({}::CodecZenohExtZint(at)) => Some(&mut **at), _ => None, }}, \
             |reader, view| <<{BODY_WALK} as ::sce_forge_runtime::codec::ListWalk<0>>\
             ::Entry<'f>>::read_into_with(reader, view, &mut ()), ),",
            // The type is printed where its sum is, so it names it alone.
            place.rsplit("::").next().expect("a path ends in a name"),
        );
        assert!(
            bodies.contains(&kept_arm),
            "as a set {as_a_set}: the bodies do not print `{kept_arm}`:\n{bodies}"
        );
        if as_a_set {
            if let Err(refusal) = shared_set::compile_alone(
                &dir.path().join(KEEPS),
                &codes,
                &[ENTRY, BODY, UNIT, KEEPS],
            ) {
                panic!("{KEEPS} does not compile beside its set's bodies:\n{refusal}");
            }
        }
        // The kind byte, an entry of 0x1 whose body is one ZInt, the trailer;
        // the same frame with a body no ZInt is, a byte that says another
        // follows where none does.
        let printed = probe(
            &dir.path().join("build"),
            &codes.modules(),
            r#"
use codec_keeps_its_body::{CodecKeepsItsBodyView, ADMISSION_OTHER};

fn kept(mut cursor: SceCursor<'_>) -> String {
    match CodecKeepsItsBodyView::decode(&mut cursor) {
        Ok(view) => format!("{:?}", view.kept_one.as_option().map(|zint| zint.value)),
        Err(e) => format!("{e:?}"),
    }
}

fn main() {
    let read = [0x00u8, 0x01, 0x05, 0x07];
    let malformed = [0x00u8, 0x01, 0x80, 0x07];
    println!("document {}", kept(SceCursor::new(&read)));
    println!("document {}", kept(SceCursor::new(&malformed)));
    println!("other {}", kept(SceCursor::new(&read).admitting(&ADMISSION_OTHER)));
    println!("other {}", kept(SceCursor::new(&malformed).admitting(&ADMISSION_OTHER)));
    println!("observer {}", kept(SceCursor::new(&read).observing()));
}
"#,
        );
        assert_eq!(
            printed,
            [
                "document Some(5)",
                "document ChainEntryRefused",
                "other Some(5)",
                "other None",
                "observer None",
            ],
            "as a set {as_a_set}"
        );
    }
}

/// docs/adr/0225, D7, seventeenth amendment: one document generated in two sets
/// that number the codecs of their bodies differently has one site for its
/// chain in both, and the place of a set's codec among those of either is
/// another codec's in the other. Each reads by its own set as the set says; a
/// read of one handed the set of the other refuses the entry by name, whether
/// the view keeps the body or not, and no codec reads the body.
///
/// A set written by hand is of no generation. One that names no body reads
/// every chain of both by its document's codec, as the document's own set does,
/// whether a cursor carries it or the read names it as its admission: the set
/// here refuses the bytes a body leaves unread, which the other codec would.
///
/// Turns red where `codecs_numbered_from` of the runtime answers one number for
/// every list of codecs, which reads the body by whichever codec stands at the
/// place there, where `SetBody::number_among` answers a number of another list
/// as a body that names no codec, where `ChainAdmit::known_body` refuses under a
/// set that names no body, or where `admission_set_items` of
/// `rust_view.rs` makes the set's body of other bodies than the chain's.
#[test]
fn a_set_of_another_generation_is_refused_and_not_read_by_its_number() {
    if !shared_set::rustc_present() {
        return;
    }
    const UNIT: &str = "codec_zenoh_ext_unit";
    // Named before every other codec, so a generation that holds it numbers
    // the codecs after it one higher.
    const FIRST: &str = "codec_a_first_body";
    let imports = format!(
        r#"<sce:import src="{BODY}.scxml" kind="codec" as="zint_body"/>
  <sce:import src="{UNIT}.scxml" kind="codec" as="unit_body"/>
  <sce:admission-set name="other">
    <sce:body chain="extensions" id="0x1" codec="unit_body"/>
  </sce:admission-set>"#
    );
    let mut fewer = documents(&[]);
    for codec in [BODY, UNIT] {
        let text = std::fs::read_to_string(resources().join(format!("{codec}.scxml")))
            .expect("the body's codec is a fixture of the tree");
        fewer.push((codec.to_string(), text));
    }
    for (name, keep) in [("codec_asks", ""), ("codec_keeps", r#" keep="kept_one""#)] {
        fewer.push((
            name.to_string(),
            chain_codec_importing(
                name,
                &imports,
                &format!(r#"<sce:known id="0x1" mandatory="false" body="zint_body"{keep}/>"#),
            ),
        ));
    }
    let mut more = fewer.clone();
    more.push((
        FIRST.to_string(),
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{FIRST}">
  <datamodel>
    <sce:field id="value" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
        ),
    ));
    more.push((
        "codec_reads_first".to_string(),
        chain_codec_importing(
            "codec_reads_first",
            &format!(r#"<sce:import src="{FIRST}.scxml" kind="codec" as="first_body"/>"#),
            r#"<sce:known id="0x1" mandatory="false" body="first_body"/>"#,
        ),
    ));
    let dir = tempfile::tempdir().expect("a scratch folder");
    let generation = |name: &str, set: &[(String, String)]| {
        let folder = dir.path().join(name);
        std::fs::create_dir_all(&folder).expect("a folder of the generation");
        let mut text = String::new();
        for (module, code) in generated(&folder, set, true).modules() {
            writeln!(text, "pub mod {module} {{\n{code}\n}}").expect("write a module");
        }
        text
    };
    let (fewer, more) = (generation("fewer", &fewer), generation("more", &more));
    // The codec the set names, the unit, stands at the place 0 of the one and
    // 1 of the other.
    let numbers = |text: &str, codecs: &[&str]| {
        let named: Vec<String> = codecs.iter().map(|codec| format!("\"{codec}\"")).collect();
        let list = format!("constCODECS:&'static[&'staticstr]=&[{}", named.join(","));
        text.split_whitespace().collect::<String>().contains(&list)
    };
    assert!(numbers(&fewer, &[UNIT, BODY]), "{fewer}");
    assert!(numbers(&more, &[FIRST, UNIT, BODY]), "{more}");
    // The kind byte, an entry of 0x1 whose body is one ZInt, the trailer: the
    // unit reads none of the body, and either codec admits it.
    let printed = probe(
        &dir.path().join("build"),
        &[("fewer", &fewer), ("more", &more)],
        r#"
use ::sce_forge_runtime::codec::{AdmissionSet, ByDocument, BySet, ReservedRule};

const FRAME: [u8; 4] = [0x00, 0x01, 0x05, 0x07];

static BY_HAND: AdmissionSet = AdmissionSet {
    refuse_unknown_mandatory: true,
    refuse_unknown: true,
    reserved: ReservedRule::Refuse,
    refuse_unread_body: true,
    bodies: &[],
};

macro_rules! read {
    ($view:ty, $set:expr) => {{
        let mut cursor = SceCursor::new(&FRAME).admitting($set);
        let read = verdict(<$view>::decode(&mut cursor));
        format!("{read} {:?}", cursor.refused().map(|refused| refused.1.why))
    }};
}

macro_rules! read_by {
    ($view:ty, $admission:expr) => {{
        let mut cursor = SceCursor::new(&FRAME);
        let read = cursor.read_frame_by($admission, &mut (), |reader, hook| {
            <$view>::read_with(reader, hook)
        });
        let read = verdict(read);
        format!("{read} {:?}", cursor.refused().map(|refused| refused.1.why))
    }};
}

macro_rules! by_hand {
    ($($view:ty),* $(,)?) => {
        $(
            println!("by hand {}", read!($view, &BY_HAND));
            println!("by hand {}", read_by!($view, BySet(&BY_HAND)));
            println!("by document {}", read_by!($view, ByDocument));
        )*
    };
}

fn main() {
    println!(
        "{}",
        fewer::codec_asks::ADMISSION_OTHER.bodies[0].site
            == more::codec_asks::ADMISSION_OTHER.bodies[0].site
    );
    println!("own {}", read!(fewer::codec_asks::CodecAsksView, &fewer::codec_asks::ADMISSION_OTHER));
    println!("own {}", read!(more::codec_asks::CodecAsksView, &more::codec_asks::ADMISSION_OTHER));
    println!("own {}", read!(fewer::codec_keeps::CodecKeepsView, &fewer::codec_keeps::ADMISSION_OTHER));
    println!("asks {}", read!(fewer::codec_asks::CodecAsksView, &more::codec_asks::ADMISSION_OTHER));
    println!("asks {}", read!(more::codec_asks::CodecAsksView, &fewer::codec_asks::ADMISSION_OTHER));
    println!("keeps {}", read!(fewer::codec_keeps::CodecKeepsView, &more::codec_keeps::ADMISSION_OTHER));
    println!("keeps {}", read!(more::codec_keeps::CodecKeepsView, &fewer::codec_keeps::ADMISSION_OTHER));
    by_hand!(
        fewer::codec_asks::CodecAsksView,
        fewer::codec_keeps::CodecKeepsView,
        more::codec_asks::CodecAsksView,
        more::codec_keeps::CodecKeepsView,
        more::codec_reads_first::CodecReadsFirstView,
    );
}
"#,
    );
    let refused = "ChainEntryRefused Some(ForeignSetBody)";
    let mut expected = vec![
        "true".to_string(),
        "own ok None".to_string(),
        "own ok None".to_string(),
        "own ok None".to_string(),
        format!("asks {refused}"),
        format!("asks {refused}"),
        format!("keeps {refused}"),
        format!("keeps {refused}"),
    ];
    for _chain in 0..5 {
        expected.extend(["by hand", "by hand", "by document"].map(|by| format!("{by} ok None")));
    }
    assert_eq!(printed, expected);
}

/// The walk of [`BODY`], at which each chain's bodies read the body of 0x1.
const BODY_WALK: &str = "super::codec_zenoh_ext_zint::CodecZenohExtZintWalk";

/// The judgement of a body by [`BODY`] alone, the arm of the codec of the
/// number 0 in the bodies of the chains that read it, which reads it at the
/// walk of the codec and at nothing of a hook (docs/adr/0225, D7, amendment of
/// 2026-12-20 and fifth amendment).
fn body_arm() -> String {
    format!("0 => ::sce_forge_runtime::codec::judge_known_body::<{BODY_WALK}>(reader),")
}

/// The read of a body by [`BODY`] for a hook that looks at it, the codec of
/// the number 0: the same read, its view shown to the hook.
fn shown_arm() -> String {
    format!(
        "0 => ::sce_forge_runtime::codec::read_known_body::<{BODY_WALK}>(body, refuse_unread) \
         .map(|view| ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body)),"
    )
}

/// The bodies of the chains of a set, as a chain's module names them
/// (docs/adr/0225, D7, fifth amendment).
const SET_BODIES: &str = "super::shared_bodies::SetBodies";

/// The end of an admission whose chain reads the body of each rank by the
/// codec of the number the table of its bodies holds for it from the place
/// `at`, each entry's body starting at its byte 1 (`ChainAdmit::reading`,
/// docs/adr/0225, D7, amendments of 2026-12-20 and fifth amendment), as the
/// tables of a set's chains print it, an entry of their admissions.
fn reading_at(at: u16) -> String {
    format!(").reading({at}, 1),")
}

/// The table of the numbers `numbers` of the bodies of chains
/// (`ChainBodies::NUMBERS`, docs/adr/0225, D7, amendments of 2026-12-20),
/// as the type that reads them prints it.
fn table_of(numbers: &str) -> String {
    format!("const NUMBERS: &'static [u8] = &[{numbers}];")
}

/// The number of no codec, as a table of bodies' numbers prints it.
const NO_BODY: &str = "::sce_forge_runtime::codec::NO_PLACE";

/// A set whose two chains state one admission and read a body by a codec
/// prints the admission once, in the tables of the set's chains, though each
/// document imports the codec under another alias; each chain judges and
/// keeps by it there, reads its body by the bodies the set's module of shared
/// bodies prints, which the rule of its site names, at the numbers their table
/// holds from the place the admission holds, and prints no admission, rules,
/// numbers or bodies of its own (docs/adr/0225, D1 and D7, amendments of
/// 2026-12-20 and fifth amendment). Generated alone, each chain's codec prints
/// the tables of its own chains, its admission holding the place 0, and its
/// codec's bodies, whose table is its numbers. Shared or not, the body is judged by the runtime's one judgement
/// of a known body at the walk of its codec, and read for a hook that looks at
/// it by the runtime's one read there, which no function of a module wraps
/// (docs/adr/0199, D4).
///
/// Turns red where `rust_chain_named` of `generator.rs` holds the alias a
/// document imports a body's codec under in the admission's expression, where
/// the macro `chain_admit_new` leaves the place or the body's start out of
/// the admission, where `numbered_bodies_item` prints no table of the numbers,
/// where `chain_bodies` prints bodies of the codec's own in a set, or where
/// `numbered_bodies_item` reads the body by anything but the runtime's
/// `judge_known_body` and `read_known_body` at the body codec's walk.
#[test]
fn a_set_prints_one_admission_for_the_chains_that_read_a_body_alike() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = shared_set::generated(dir.path(), &reading_documents(), true);
    let module = shared_set::flat(&set.shared);
    for (value, what) in [
        ("ChainAdmit::new(", "admission"),
        ("ChainScanTable::new(", "rule"),
    ] {
        assert_eq!(
            module.matches(value).count(),
            1,
            "the set's tables do not print the one {what} of the two chains:\n{module}"
        );
    }
    let first = shared_set::flat(set.code(READING[0].0));
    let rule = one_named(&first, "SCAN", READING[0].0);
    let shared = one_named(&first, "ADMIT", READING[0].0);
    let entry = shared_set::flat(set.code(ENTRY));
    for arm in [body_arm(), shown_arm()] {
        assert_eq!(
            module.matches(&arm).count(),
            1,
            "the module of shared bodies does not read the body once for the set (`{arm}`):\n{module}"
        );
    }
    assert_eq!(
        module.matches(&reading_at(0)).count(),
        1,
        "the shared admission does not hold the place of its numbers:\n{module}"
    );
    assert_eq!(
        module.matches(&table_of(&format!("0, {NO_BODY}"))).count(),
        1,
        "the set's bodies do not hold the number of the codec of 0x1:\n{module}"
    );
    assert!(
        !entry.contains("Bodies {}")
            && !entry.contains("const NUMBERS")
            && !entry.contains("ChainAdmit::new("),
        "the entry codec's module prints bodies or an admission beside its set's:\n{entry}"
    );
    for (name, _) in READING {
        let code = shared_set::flat(set.code(name));
        let own = name.to_ascii_uppercase();
        let said = format!(
            "ChainSiteRule::new({own}_EXTENSIONS_SITE, {SET_CHAINS}::{rule}, \
             ::sce_forge_runtime::codec::AdmitsReading::new({SET_CHAINS}::{shared})"
        );
        assert!(
            code.contains(&said),
            "{name} does not print `{said}`:\n{code}"
        );
        assert!(
            !code.contains("ChainAdmit::new(")
                && !code.contains(&format!("{own}_EXTENSIONS_RULES"))
                && !code.contains("_extensions_body_0x1")
                && !code.contains("Bodies {}")
                && !code.contains(&body_arm())
                && !code.contains(".reading(")
                && !code.contains("const NUMBERS")
                && !code.contains("_BODIES: &[u8]"),
            "{name} prints an admission, rules, bodies, numbers or a read of its own:\n{code}"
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
        let pascal = sce_build::filters::to_pascal_case(name.to_string());
        let bodies = format!("{pascal}Bodies");
        assert!(
            code.contains(&format!("ChainTables for {pascal}Chains {{"))
                && code.contains(&reading_at(0))
                && code.contains(&table_of(&format!("0, {NO_BODY}")))
                && code.contains(&format!("pub enum {bodies} {{}}"))
                && code.contains(&body_arm())
                && code.contains(&shown_arm())
                && !code.contains("_extensions_body_0x1")
                && !code.contains("shared_bodies"),
            "{name}, generated alone, does not print its own admission and bodies:\n{code}"
        );
    }
}

/// Each chain that shares an admission and reads a body compiles, every
/// warning denied, beside the module of shared bodies, the entry codec and the
/// body's codec alone, and the module compiles where no chain of the set does
/// (docs/adr/0225, D6 and D7, amendment of 2026-12-20).
///
/// Turns red where `chain_tables.rs.jinja2` prints the set's tables where a
/// sibling module cannot name them, where `numbered_bodies_item` of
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
        set.shared.contains("ChainAdmit::new("),
        "the set's tables hold no admission:\n{}",
        set.shared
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

/// The chains of a set over [`ENTRY`] that state one admission and read the
/// body of 0x1 by the codec of one number are judged by one admission, printed
/// once, in the tables of the set's chains; a chain that states the same identities
/// and reads the body of 0x1 by another codec reads by another number, so its
/// admission is another, its own (docs/adr/0225, D1 and D7, amendments of
/// 2026-12-20 and fifth amendment). The numbers are one table of the set's
/// bodies, each distinct run once, end to end in their order, printed once, in
/// the set's module of shared bodies: the unit's run first, then the ZInt's,
/// which the two chains that read by it share; each admission holds where its
/// run starts, a number, so no admission and no other module holds numbers,
/// and the set compiles.
///
/// Turns red where `rust_chain_named` of `generator.rs` leaves the place of
/// the numbers out of the admission's expression, so the chain that reads by
/// the other codec names the shared admission; where `SetChainBodies::count` leaves a
/// chain's run out of the table or holds one twice; where an admission holds
/// another place than its run's (`NumberedBodies::place_of`); or where a
/// module other than the set's module of shared bodies prints numbers.
#[test]
fn an_admission_and_the_numbers_it_holds_are_printed_once() {
    const UNIT: &str = "codec_zenoh_ext_unit";
    const BY_UNIT: &str = "codec_reads_by_unit";
    let mut documents = reading_documents();
    documents.push((
        UNIT.to_string(),
        std::fs::read_to_string(resources().join(format!("{UNIT}.scxml")))
            .expect("the body's codec is a fixture of the tree"),
    ));
    documents.push((
        BY_UNIT.to_string(),
        chain_codec_importing(
            BY_UNIT,
            &format!(r#"<sce:import src="{UNIT}.scxml" kind="codec" as="unit_body"/>"#),
            r#"<sce:known id="0x1" mandatory="false" body="unit_body"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse" keep="kept_two"/>"#,
        ),
    ));
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = shared_set::generated(dir.path(), &documents, true);
    let module = shared_set::flat(&set.shared);
    assert_eq!(
        module.matches("ChainAdmit::new(").count(),
        2,
        "the set's tables print other than one admission for each run:\n{module}"
    );
    // The codecs are numbered by their documents' names: the unit's 0, the
    // ZInt's 1. The runs are laid in their order: the unit's at 0, the ZInt's
    // at 2.
    let table = table_of(&format!("0, {NO_BODY}, 1, {NO_BODY}"));
    let by_zint = reading_at(2);
    let by_unit = reading_at(0);
    let modules: Vec<(String, String)> = set
        .modules()
        .into_iter()
        .map(|(name, code)| (name.to_string(), shared_set::flat(code)))
        .collect();
    let printed: Vec<&str> = modules
        .iter()
        .filter(|(_, code)| code.contains(&by_zint) || code.contains(&by_unit))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        printed,
        [sce_build::forge::shared_bodies::MODULE],
        "an admission that holds numbers is printed elsewhere than in the set's tables"
    );
    assert_eq!(module.matches(&by_zint).count(), 1, "{module}");
    assert_eq!(module.matches(&by_unit).count(), 1, "{module}");
    assert_eq!(
        module.matches(&table).count(),
        1,
        "the set's bodies do not hold each run once:\n{module}"
    );
    let first = shared_set::flat(set.code(READING[0].0));
    let shared = one_named(&first, "ADMIT", READING[0].0);
    for (name, _) in READING {
        let code = shared_set::flat(set.code(name));
        assert!(
            code.contains(&format!(
                "::sce_forge_runtime::codec::AdmitsReading::new({SET_CHAINS}::{shared})"
            )),
            "{name} does not admit by the admission its set shares:\n{code}"
        );
    }
    let unit = shared_set::flat(set.code(BY_UNIT));
    let own = one_named(&unit, "ADMIT", BY_UNIT);
    assert_ne!(
        own, shared,
        "{BY_UNIT}, whose numbers no other chain holds, judges by the admission of the \
         chains that read by the ZInt:\n{unit}"
    );
    for (name, code) in &modules {
        assert!(
            !code.contains("_BODIES: &[u8]")
                && !code.contains(".reading(&[")
                && (name == sce_build::forge::shared_bodies::MODULE
                    || (!code.contains("const NUMBERS") && !code.contains(".reading("))),
            "{name} prints numbers elsewhere than the set's table:\n{code}"
        );
    }
    if !shared_set::rustc_present() {
        return;
    }
    let all = [ENTRY, BODY, UNIT, READING[0].0, READING[1].0, BY_UNIT];
    if let Err(refusal) = shared_set::compile_alone(&dir.path().join("all"), &set, &all) {
        panic!("the set does not compile:\n{refusal}");
    }
}

/// The build feature the body below is read under.
const BODY_FEATURE: &str = "bodies-gated";

/// A set whose one chain over [`ENTRY`] reads the body of 0x1 by the empty
/// codec `codec_zenoh_ext_unit` in every build, and the body of 0x2, an
/// identity it knows only in a build with [`BODY_FEATURE`], by [`BODY`],
/// which no document imports for anything else: a consumer compiles the
/// module of [`BODY`] only in that build.
fn gated_body_documents() -> Vec<(String, String)> {
    let mut set = documents(&[]);
    for codec in [BODY, "codec_zenoh_ext_unit"] {
        let text = std::fs::read_to_string(resources().join(format!("{codec}.scxml")))
            .expect("the body's codec is a fixture of the tree");
        set.push((codec.to_string(), text));
    }
    let name = "codec_reads_gated";
    set.push((
        name.to_string(),
        chain_codec_importing(
            name,
            &format!(
                r#"<sce:import src="codec_zenoh_ext_unit.scxml" kind="codec" as="unit_body"/>
  <sce:import src="{BODY}.scxml" kind="codec" as="gated_body"/>"#
            ),
            &format!(
                r#"<sce:known id="0x1" mandatory="false" body="unit_body"/>
      <sce:known id="0x2" mandatory="false" feature="{BODY_FEATURE}" body="gated_body"/>"#
            ),
        ),
    ));
    set
}

/// The bodies of the chains of a set name the module of each codec they read
/// a body by only in the builds that read it: the arms of [`BODY`], read for
/// an identity known only with [`BODY_FEATURE`], and the trait that asks a
/// hook for its view and says whether the hook looks at it, are under that
/// feature's cfg, the unit's under none, and a build without the feature
/// says the hook looks at no view of [`BODY`] (docs/adr/0225, D7, amendment
/// of 2026-12-20 and fifth amendment). So the set compiles with the
/// feature off and the module of [`BODY`] left out, as a consumer that
/// gates that module under the feature compiles it, and with the feature on
/// and the module in; and each build reads a frame of both identities, the
/// one with the feature showing the hook both bodies, the other the body of
/// 0x1 alone.
///
/// Turns red where `numbered_bodies_item` of `rust_view.rs` prints the arm of
/// a codec read in some builds, or a bound on its view, without the cfg of
/// those builds, or where `NumberedBodies::add` of `shared_chain_bodies.rs`
/// reads a codec whose identities are all known under a feature in every
/// build.
#[test]
fn a_body_read_under_a_feature_is_named_only_in_the_builds_that_read_it() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = shared_set::generated(dir.path(), &gated_body_documents(), true);
    let cfg = format!("#[cfg(feature = \"{BODY_FEATURE}\")]");
    let entry = set.shared.as_str();
    let flat_entry = shared_set::flat(entry);
    for said in [
        format!(
            "{cfg} 1 => ::sce_forge_runtime::codec::judge_known_body::<{BODY_WALK}>(reader),"
        ),
        format!(
            "{cfg} 1 => ::sce_forge_runtime::codec::read_known_body::<{BODY_WALK}>(body, \
             refuse_unread) .map(|view| ::sce_forge_runtime::codec::show_body(reader, hook, \
             entry_of, &view, body)),"
        ),
        "#[cfg(not(feature = \"bodies-gated\"))] #[allow(dead_code)] pub trait SetBodiesHook1<'f> { \
         #[doc = \"Whether the hook looks at the view: no build without the feature reads it.\"] \
         const SHOWS_VIEW: bool = false; }"
            .to_string(),
        "|| <H as SetBodiesHook1<'f>>::SHOWS_VIEW;".to_string(),
        "_ => false, } } } impl<'f, H: ?Sized + SetBodiesHook<'f>>".to_string(),
        "#[allow(unused_variables)] #[inline(always)] fn read<'n>(".to_string(),
    ] {
        assert!(
            flat_entry.contains(&said),
            "the module of shared bodies does not print `{said}`:\n{entry}"
        );
    }
    let unit_arm =
        "0 => ::sce_forge_runtime::codec::judge_known_body::<super::codec_zenoh_ext_unit::\
         CodecZenohExtUnitWalk>(reader),";
    let at = flat_entry.find(unit_arm).unwrap_or_else(|| {
        panic!("the module of shared bodies reads no body by the unit:\n{entry}")
    });
    assert!(
        !flat_entry[..at].trim_end().ends_with(")]"),
        "the unit, read in every build, is read under a cfg:\n{entry}"
    );
    // Every line that names the module of the body's codec is under the
    // feature, an `#[allow(..)]` between them aside.
    let lines: Vec<&str> = entry.lines().map(str::trim).collect();
    let mut gated = 0usize;
    for (at, line) in lines.iter().enumerate() {
        if !line.contains(&format!("super::{BODY}::")) || line.starts_with("//") {
            continue;
        }
        let attribute = lines[..at]
            .iter()
            .rev()
            .find(|before| !before.starts_with("#[allow("))
            .copied()
            .unwrap_or_default();
        assert_eq!(
            attribute, cfg,
            "a line of the module of shared bodies names the module of {BODY} in a build \
             that does not compile it:\n{line}"
        );
        gated += 1;
    }
    // The two arms, and the trait that asks for the view and its impl.
    assert!(
        gated >= 4,
        "only {gated} line(s) name the module of {BODY}:\n{entry}"
    );
    if !shared_set::rustc_present() {
        return;
    }
    let gated_chain = "codec_reads_gated";
    let unit = "codec_zenoh_ext_unit";
    if let Err(refusal) =
        shared_set::compile_alone(&dir.path().join("off"), &set, &[ENTRY, unit, gated_chain])
    {
        panic!("the set does not compile with the feature off and {BODY} left out:\n{refusal}");
    }
    if let Err(refusal) = shared_set::compile_alone_with(
        &dir.path().join("on"),
        &set,
        &[ENTRY, unit, BODY, gated_chain],
        &[BODY_FEATURE],
    ) {
        panic!("the set does not compile with the feature on:\n{refusal}");
    }
    // Each build reads the frame: the one with the feature shows the hook the
    // body of 0x2 beside that of 0x1, and the one without reads 0x2 past as
    // an identity it does not know, its body read by no codec.
    let modules = set.modules();
    for (build, features, shown) in [
        ("run_on", &[BODY_FEATURE][..], "ok [1, 2]"),
        ("run_off", &[][..], "ok [1]"),
    ] {
        let modules: Vec<(&str, &str)> = modules
            .iter()
            .copied()
            .filter(|(name, _)| !features.is_empty() || *name != BODY)
            .collect();
        let printed = probe_with(&dir.path().join(build), &modules, GATED_BODY_MAIN, features);
        assert_eq!(printed, [shown], "{build}");
    }
}

/// The read of [`gated_body_documents`]'s chain of a frame that holds an
/// entry of 0x1, whose body is one byte the unit reads none of, and one of
/// 0x2, whose body is one ZInt, by a hook that notes the identity of each body
/// it is shown.
const GATED_BODY_MAIN: &str = r#"
use ::sce_forge_runtime::codec::{BodyHook, ChainHook, ChainSite, EntryRefused};

type EntryView = codec_chain_admit_entry::CodecChainAdmitEntryView;

/// The identities whose bodies the read showed, in order.
struct Bodies(Vec<u64>);

impl<'f, B: ?Sized> BodyHook<'f, B> for Bodies {
    const SHOWS: bool = true;

    fn body(&mut self, _site: ChainSite, id: u64, _body: &B, _bytes: &'f [u8]) -> Result<(), EntryRefused> {
        self.0.push(id);
        Ok(())
    }
}

impl<'f> ChainHook<'f, EntryView> for Bodies {
    fn entry(&mut self, _site: ChainSite, _entry: &EntryView, _bytes: &'f [u8]) -> Result<(), EntryRefused> {
        Ok(())
    }
}

fn main() {
    let read = [0x00u8, 0x81, 0x2A, 0x02, 0x3B, 0x07];
    let mut bodies = Bodies(Vec::new());
    let mut view = codec_reads_gated::CodecReadsGatedView::new();
    let read = verdict(codec_reads_gated::CodecReadsGatedView::decode_with(
        &mut SceCursor::new(&read),
        &mut view,
        &mut bodies,
    ));
    println!("{read} {:?}", bodies.0);
}
"#;

/// A set whose one chain that reads a body, over [`ENTRY`], keeps the body of
/// 0x1, an identity it knows in every build, as [`BODY`]'s view, and whose
/// codec no document of the set names but the arm of a variant that is compiled
/// with [`BODY_FEATURE`]: a build without the feature reads no body of the chain
/// for the set, and a consumer may compile the chain's module all the same. The
/// arm every build compiles holds a chain of its own, so the variant borrows
/// from the frame in both builds (docs/adr/0072).
fn kept_body_of_a_gated_module() -> Vec<(String, String)> {
    let mut set = documents(&[]);
    let body = std::fs::read_to_string(resources().join(format!("{BODY}.scxml")))
        .expect("the body's codec is a fixture of the tree");
    set.push((BODY.to_string(), body));
    set.push((
        EVERY_ARM.to_string(),
        arm_codec(
            EVERY_ARM,
            "0x01",
            "",
            r#"<sce:known id="0x1" mandatory="false"/>"#,
        ),
    ));
    set.push((
        KEEPS_GATED.to_string(),
        arm_codec(
            KEEPS_GATED,
            "0x02",
            &format!(r#"<sce:import src="{BODY}.scxml" kind="codec" as="zint_body"/>"#),
            r#"<sce:known id="0x1" mandatory="false" body="zint_body" keep="kept_one"/>"#,
        ),
    ));
    set.push((
        CARRIER.to_string(),
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{CARRIER}">
  <sce:import src="{EVERY_ARM}.scxml" kind="codec" as="{EVERY_ARM}"/>
  <sce:import src="{KEEPS_GATED}.scxml" kind="codec" as="{KEEPS_GATED}"/>
  <datamodel>
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="2"/>
      </sce:peek-byte>
      <sce:arm value="0x01" type="{EVERY_ARM}" default="true"/>
      <sce:arm value="0x02" type="{KEEPS_GATED}" feature="{BODY_FEATURE}"/>
      <sce:default type="{EVERY_ARM}"/>
    </sce:variant>
  </datamodel>
</scxml>"#
        ),
    ));
    set
}

/// [`chain_codec_importing`], its first byte the flags of a header that states
/// the tag `tag` an arm of [`CARRIER`] selects the codec by.
fn arm_codec(name: &str, tag: &str, imports: &str, known: &str) -> String {
    let kind = r#"<sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>"#;
    let document = chain_codec_importing(name, imports, known);
    assert!(document.contains(kind), "the kind byte of {document}");
    document.replace(
        kind,
        &format!(
            r#"<sce:flags id="header" sce:type="uint8" sce:byte="0" sce:bit-size="8">
      <sce:flag name="kind" bit="0" width="2" value="{tag}"/>
    </sce:flags>"#
        ),
    )
}

/// The arm of [`CARRIER`] every build compiles.
const EVERY_ARM: &str = "codec_of_every_build";

/// The codec of [`kept_body_of_a_gated_module`] whose view keeps a body.
const KEEPS_GATED: &str = "codec_keeps_under_a_gate";

/// The variant whose gated arm alone names [`KEEPS_GATED`].
const CARRIER: &str = "codec_carries_a_gated_keep";

/// A view that keeps a body shows it to the hook in the builds the set's
/// bodies read its codec in and no other, and keeps it in every build: the
/// hook of the bodies asks for the body's view only in the former
/// (`numbered_bodies_item` of `rust_view.rs`), and the module that keeps the
/// body may be compiled in the latter, as a consumer that names it in every
/// build compiles it. So the set compiles whole with the feature off as with
/// it on, and each build keeps the body of one frame, the one with the feature
/// showing it to the hook (docs/adr/0180, D6, amendment of 2026-12-22;
/// docs/adr/0225, D7).
///
/// The bodies the chain's rule names are the set's in the build the set reads
/// the body in, so its chain is walked by the walk of every chain of the set,
/// and a type of its module's own in the other alone
/// (`gated_keeps_item`, docs/adr/0180, D6, amendment of 2026-12-25).
///
/// Turns red where `gated_keeps_item` of `rust_view.rs` shows the view under no
/// condition, which does not compile with the feature off, where the condition
/// covers the keep and not the show alone, or where the chain reads by a type
/// of its own in the build its set reads the body in.
#[test]
fn a_kept_body_is_shown_only_in_the_builds_its_set_reads_it_in() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = shared_set::generated(dir.path(), &kept_body_of_a_gated_module(), true);
    let code = shared_set::flat(set.code(KEEPS_GATED));
    for said in [
        format!(
            "#[cfg(feature = \"{BODY_FEATURE}\")] #[allow(dead_code)] pub type \
             CodecKeepsUnderAGateExtensionsBodies = {SET_BODIES};"
        ),
        format!(
            "#[cfg(not(feature = \"{BODY_FEATURE}\"))] #[allow(dead_code)] pub enum \
             CodecKeepsUnderAGateExtensionsBodies {{}}"
        ),
        "::AdmitsReading<super::shared_bodies::SetChains, CodecKeepsUnderAGateExtensionsBodies>"
            .to_string(),
    ] {
        assert!(
            code.contains(&said),
            "{KEEPS_GATED} does not print `{said}`:\n{code}"
        );
    }
    if !shared_set::rustc_present() {
        return;
    }
    let all = [ENTRY, BODY, EVERY_ARM, KEEPS_GATED, CARRIER];
    for (build, features, shown) in [
        ("off", &[][..], "Some(5) []"),
        ("on", &[BODY_FEATURE][..], "Some(5) [1]"),
    ] {
        if let Err(refusal) =
            shared_set::compile_alone_with(&dir.path().join(build), &set, &all, features)
        {
            panic!("the set does not compile with the feature {build}:\n{refusal}");
        }
        let printed = probe_with(
            &dir.path().join(format!("run_{build}")),
            &set.modules(),
            KEPT_UNDER_A_GATE_MAIN,
            features,
        );
        assert_eq!(printed, [shown], "the feature {build}");
    }
}

/// The read by [`KEEPS_GATED`] of a frame of one entry of 0x1 whose body is one
/// ZInt: what the view keeps, and the identities whose bodies the hook is shown.
const KEPT_UNDER_A_GATE_MAIN: &str = r#"
use ::sce_forge_runtime::codec::{BodyHook, ChainHook, ChainSite, EntryRefused};
use codec_keeps_under_a_gate::CodecKeepsUnderAGateView;

type EntryView = codec_chain_admit_entry::CodecChainAdmitEntryView;

/// The identities whose bodies the read showed, in order.
struct Bodies(Vec<u64>);

impl<'f, B: ?Sized> BodyHook<'f, B> for Bodies {
    const SHOWS: bool = true;

    fn body(&mut self, _site: ChainSite, id: u64, _body: &B, _bytes: &'f [u8]) -> Result<(), EntryRefused> {
        self.0.push(id);
        Ok(())
    }
}

impl<'f> ChainHook<'f, EntryView> for Bodies {
    fn entry(&mut self, _site: ChainSite, _entry: &EntryView, _bytes: &'f [u8]) -> Result<(), EntryRefused> {
        Ok(())
    }
}

fn main() {
    let read = [0x02u8, 0x01, 0x05, 0x07];
    let mut bodies = Bodies(Vec::new());
    let mut view = CodecKeepsUnderAGateView::new();
    CodecKeepsUnderAGateView::decode_with(&mut SceCursor::new(&read), &mut view, &mut bodies)
        .expect("the frame is whole");
    println!("{:?} {:?}", view.kept_one.as_option().map(|zint| zint.value), bodies.0);
}
"#;

/// The chains of a set over [`ENTRY`] that read bodies by two codecs: the
/// first reads the body of 0x1 by [`BODY`], the second the body of 0x2 by the
/// empty codec `codec_zenoh_ext_unit`, each by its codec's name.
const BY_TWO_CODECS: [&str; 2] = ["codec_reads_zint", "codec_reads_unit"];

/// A chain of the set of [`documents_by_two_codecs`] that states an admission
/// over [`ENTRY`] and reads no body.
const READS_NONE: &str = "codec_reads_none";

/// The documents of a set of the entry codec, the two codecs bodies are read
/// by, the chains [`BY_TWO_CODECS`] and the chain [`READS_NONE`], each by its
/// codec's name and its text.
fn documents_by_two_codecs() -> Vec<(String, String)> {
    let mut set = documents(&[]);
    for codec in [BODY, "codec_zenoh_ext_unit"] {
        let text = std::fs::read_to_string(resources().join(format!("{codec}.scxml")))
            .expect("the body's codec is a fixture of the tree");
        set.push((codec.to_string(), text));
    }
    let [zint, unit] = BY_TWO_CODECS;
    set.push((
        zint.to_string(),
        chain_codec_importing(
            zint,
            &format!(r#"<sce:import src="{BODY}.scxml" kind="codec" as="zint_body"/>"#),
            r#"<sce:known id="0x1" mandatory="false" body="zint_body"/>
      <sce:known id="0x2" mandatory="false"/>"#,
        ),
    ));
    set.push((
        unit.to_string(),
        chain_codec_importing(
            unit,
            r#"<sce:import src="codec_zenoh_ext_unit.scxml" kind="codec" as="unit_body"/>"#,
            r#"<sce:known id="0x1" mandatory="false"/>
      <sce:known id="0x2" mandatory="false" body="unit_body"/>"#,
        ),
    ));
    set.push((
        READS_NONE.to_string(),
        chain_codec(
            READS_NONE,
            r#"<sce:known id="0x1" mandatory="false"/>
      <sce:known id="0x2" mandatory="false"/>"#,
        ),
    ));
    set
}

/// The chains of a set over one entry codec, those that read bodies by other
/// codecs and of other identities and one that reads none, are walked by one
/// instance of the runtime's walker (docs/adr/0225, D7, amendment of
/// 2026-12-20 and fifth amendment): the set's module of shared bodies prints
/// one type of the bodies of them all, numbering each codec once by its
/// document's name, and each chain's site rule admits by that type, the
/// number of the codec each rank's body is read by held in the type's table
/// and where it starts in the chain's admission, and no place in the
/// admission of the chain that reads none; no module prints bodies or numbers
/// of its own beside it. Compiled, the walk each chain's read hands its hook
/// is instantiated at one walk and one admission type for all three, and each
/// reads its frame.
///
/// Turns red where `chain_bodies` of `rust_view.rs` names a type of the
/// codec's own module for a chain whose set prints its bodies, or `()` for a
/// chain over an entry another chain reads a body of, where
/// `SetChainBodies::count` of `shared_chain_bodies.rs` leaves a chain's codec
/// out of the bodies of the set, where `NumberedBodies` numbers a
/// codec by another order, where `NumberedBodies::table` lays a run of
/// numbers that numbers a rank by another codec, or where
/// `ChainBodiesPlan::admission_reading` holds another place than the run's.
#[test]
fn the_chains_over_one_entry_that_read_bodies_are_walked_at_one_type() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = shared_set::generated(dir.path(), &documents_by_two_codecs(), true);
    let module = shared_set::flat(&set.shared);
    assert_eq!(
        module.matches("Bodies {}").count(),
        1,
        "the module of shared bodies prints one type of bodies:\n{module}"
    );
    for said in [
        "pub enum SetBodies {}".to_string(),
        // The zint chain's run, then the unit chain's, in their order.
        table_of(&format!("1, {NO_BODY}, {NO_BODY}, 0")),
        "const CODECS: &'static [&'static str] = &[\"codec_zenoh_ext_unit\", \
         \"codec_zenoh_ext_zint\"];"
            .to_string(),
        format!("1 => ::sce_forge_runtime::codec::judge_known_body::<{BODY_WALK}>(reader),"),
        "0 => ::sce_forge_runtime::codec::judge_known_body::<super::codec_zenoh_ext_unit::\
         CodecZenohExtUnitWalk>(reader),"
            .to_string(),
    ] {
        assert!(
            module.contains(&said),
            "the module of shared bodies does not print `{said}`:\n{module}"
        );
    }
    for (name, at) in [
        (BY_TWO_CODECS[0], Some(0)),
        (BY_TWO_CODECS[1], Some(2)),
        (READS_NONE, None),
    ] {
        let code = shared_set::flat(set.code(name));
        let own = name.to_ascii_uppercase();
        for said in [
            format!(
                "const {own}_EXTENSIONS_SITE_RULE: ::sce_forge_runtime::codec::ChainSiteRule<\
                 ::sce_forge_runtime::codec::AdmitsReading<{SET_CHAINS}, {SET_BODIES}>> ="
            ),
            format!("::sce_forge_runtime::codec::AdmitsReading::new({SET_CHAINS}::ADMIT_"),
            format!("{SET_BODIES}Hook<'f>"),
        ] {
            assert!(
                code.contains(&said),
                "{name} does not print `{said}`:\n{code}"
            );
        }
        // The admission the chain names, an entry of the set's tables, holds
        // the place of its run where it reads a body, and none where not.
        let admit = one_named(&code, "ADMIT", name);
        let held = module
            .split(&format!("pub const {admit}: u16 = "))
            .nth(1)
            .and_then(|after| after.split(';').next())
            .and_then(|place| place.trim().parse::<usize>().ok())
            .unwrap_or_else(|| panic!("the set's tables hold no {admit}:\n{module}"));
        let admissions = module
            .split("const ADMITS: &'static [::sce_forge_runtime::codec::ChainAdmit] = &[")
            .nth(1)
            .and_then(|after| after.split("]; const PLACES").next())
            .unwrap_or_else(|| panic!("the set's tables hold no admissions:\n{module}"));
        let value = admissions
            .split("::sce_forge_runtime::codec::ChainAdmit::new(")
            .nth(held + 1)
            .unwrap_or_else(|| panic!("the set's tables hold no admission at {held}:\n{module}"));
        match at {
            Some(at) => assert!(
                value.contains(&reading_at(at)),
                "{name}'s admission does not hold the place {at}: {value}"
            ),
            None => assert!(
                !value.contains(".reading("),
                "{name}, which reads no body, holds a place: {value}"
            ),
        }
        assert!(
            !code.contains("Bodies {}")
                && !code.contains("ChainAdmit::new(")
                && !code.contains("read_known_body")
                && !code.contains("const NUMBERS")
                && !code.contains("_BODIES: &[u8]"),
            "{name} prints bodies or numbers of its own:\n{code}"
        );
    }
    if !shared_set::rustc_present() {
        return;
    }
    let modules: Vec<(&str, &str)> = set.modules();
    // The kind byte, an entry of 0x1 with Z set whose body is one ZInt, an
    // entry of 0x2 whose body the empty codec reads nothing of, the trailer.
    let printed = probe(
        &dir.path().join("build"),
        &modules,
        &[
            WALKS,
            r#"
fn main() {
    let read = [0x00u8, 0x81, 0x2A, 0x02, 0xBB, 0x07];
    let mut walks = Walks(Vec::new());
    let mut zint = codec_reads_zint::CodecReadsZintView::new();
    println!(
        "zint {}",
        verdict(codec_reads_zint::CodecReadsZintView::decode_with(
            &mut SceCursor::new(&read),
            &mut zint,
            &mut walks,
        ))
    );
    let mut unit = codec_reads_unit::CodecReadsUnitView::new();
    println!(
        "unit {}",
        verdict(codec_reads_unit::CodecReadsUnitView::decode_with(
            &mut SceCursor::new(&read),
            &mut unit,
            &mut walks,
        ))
    );
    let mut none = codec_reads_none::CodecReadsNoneView::new();
    println!(
        "none {}",
        verdict(codec_reads_none::CodecReadsNoneView::decode_with(
            &mut SceCursor::new(&read),
            &mut none,
            &mut walks,
        ))
    );
    let mut instances = walks.0.clone();
    instances.dedup();
    println!("walks {} instances {}", walks.0.len(), instances.len());
    println!(
        "{}",
        instances
            .iter()
            .all(|(instance, _)| instance.contains("shared_bodies::SetBodies"))
    );
}
"#,
        ]
        .concat(),
    );
    assert_eq!(
        printed,
        [
            "zint ok",
            "unit ok",
            "none ok",
            "walks 3 instances 1",
            "true"
        ],
        "the three chains are walked at other types"
    );
}

/// A hook over chains of [`ENTRY`] that records what the walk of each is
/// instantiated at and walks it as the runtime does: the walk of its entries,
/// its admission, and the type of the keep its view hands it.
const WALKS: &str = r#"
use ::sce_forge_runtime::codec::{
    walk_chain_with, Admits, ChainBodiesShown, ChainHook, ChainSite, ChainSiteRule,
    EntryCarriers, EntryRefused, HoldsFirst, Judge, KeepsOf, Kept, ListWalk, ListWalkWith,
    SceReader,
};

type EntryView = codec_chain_admit_entry::CodecChainAdmitEntryView;

/// The walk, the admission and the keep each chain's walk is instantiated at.
struct Walks(Vec<(&'static str, &'static str)>);

/// The name of the type of `_value`.
fn type_of<T: ?Sized>(_value: &T) -> &'static str {
    core::any::type_name::<T>()
}

impl<'f, B: ?Sized> ::sce_forge_runtime::codec::BodyHook<'f, B> for Walks {
    const SHOWS: bool = false;
}

impl<'f> ChainHook<'f, EntryView> for Walks {
    fn entry(&mut self, _site: ChainSite, _entry: &EntryView, _bytes: &'f [u8]) -> Result<(), EntryRefused> {
        Ok(())
    }

    fn walk<W, A, const K: usize>(
        &mut self,
        reader: &mut SceReader<'f>,
        rule: ChainSiteRule<A>,
        keep: &mut Kept<
            '_,
            EntryView,
            K,
            impl Judge<EntryView>,
            impl HoldsFirst<EntryView>,
            KeepsOf<'_, 'f, A>,
        >,
    ) -> u32
    where
        Self: Sized,
        EntryView: Sized + Clone + EntryCarriers,
        W: ListWalkWith<'f, Self, K> + ListWalk<K, Entry<'f> = EntryView>,
        A: Admits,
        A::Bodies: ChainBodiesShown<'f, Self>,
    {
        self.0.push((core::any::type_name::<(W, A)>(), type_of(keep)));
        walk_chain_with::<W, Self, A, K>(reader, self, rule, keep)
    }
}

"#;

/// The codec of one byte, `mark`, another codec than [`BODY`] a view of
/// [`documents_keeping_bodies`] keeps a body as the view of.
const BYTE_BODY: &str = "codec_byte_body";

/// The documents of a set of the entry codec whose views keep different
/// bodies: `codec_keeps_zint` the body of 0x1 as the view of [`BODY`],
/// `codec_keeps_byte` the body of 0x2 as the view of [`BYTE_BODY`], and
/// [`READS_NONE`] none.
fn documents_keeping_bodies() -> Vec<(String, String)> {
    let mut set = documents(&[]);
    let zint = std::fs::read_to_string(resources().join(format!("{BODY}.scxml")))
        .expect("the body's codec is a fixture of the tree");
    set.push((BODY.to_string(), zint));
    set.push((
        BYTE_BODY.to_string(),
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{BYTE_BODY}">
  <datamodel>
    <sce:field id="mark" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
  </datamodel>
</scxml>"#
        ),
    ));
    for (name, codec, known) in [
        (
            "codec_keeps_zint",
            BODY,
            r#"<sce:known id="0x1" mandatory="false" body="body" keep="kept"/>
      <sce:known id="0x2" mandatory="false"/>"#,
        ),
        (
            "codec_keeps_byte",
            BYTE_BODY,
            r#"<sce:known id="0x1" mandatory="false"/>
      <sce:known id="0x2" mandatory="false" body="body" keep="kept"/>"#,
        ),
    ] {
        set.push((
            name.to_string(),
            chain_codec_importing(
                name,
                &format!(r#"<sce:import src="{codec}.scxml" kind="codec" as="body"/>"#),
                known,
            ),
        ));
    }
    set.push((
        READS_NONE.to_string(),
        chain_codec(
            READS_NONE,
            r#"<sce:known id="0x1" mandatory="false"/>
      <sce:known id="0x2" mandatory="false"/>"#,
        ),
    ));
    set
}

/// docs/adr/0225, D7, amendment of 2026-12-25: the chains of a set whose views
/// keep different bodies as their views, and one whose view keeps none, are
/// walked by one instance of the runtime's walker: the set's bodies state one
/// sum of the places its views keep bodies in, a variant for each codec, and
/// the read of each view hands the walk of its hook a keep of that one type,
/// each its own identities and places as data. Compiled, the walk each read
/// hands its hook is instantiated at one walk, one admission and one keep for
/// all three, and each view keeps its own body and no other.
///
/// Turns red where `numbered_bodies_item` of `rust_view.rs` states a sum of a
/// chain and not of the set, where `ChainNotes::kept_slots` names a place by
/// another codec or identity, where the keep of a view that keeps a body is of
/// another type than the keep of one that keeps another or none, which made an
/// instance of the walker for each such chain, or where the set's count of its
/// bodies (`NumberedBodies::keeps_by_value`) says another read of a view kept
/// than its codec's model does.
#[test]
fn the_chains_whose_views_keep_different_bodies_are_walked_by_one_instance() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let set = shared_set::generated(dir.path(), &documents_keeping_bodies(), true);
    let module = shared_set::flat(&set.shared);
    for said in [
        "pub enum SetBodiesKept<'n, 'f: 'n> { /// A body read by `codec_byte_body`. CodecByteBody(",
        "/// A body read by `codec_zenoh_ext_zint`. CodecZenohExtZint(",
        "type Keeps<'n, 'f: 'n> = ::sce_forge_runtime::codec::KeptBodies<'n, SetBodiesKept<'n, 'f>>;",
        // The view of a codec laid out by position is a value, stored whole
        // where it is kept; the other is read where it stands.
        "::judge_kept_body::<super::codec_byte_body::CodecByteBodyWalk>( reader, match place { \
         Some(SetBodiesKept::CodecByteBody(at)) => Some(&mut **at), _ => None, }, ),",
        "::judge_body_in_place::<super::codec_zenoh_ext_zint::CodecZenohExtZintWalk>( reader, \
         match place { Some(SetBodiesKept::CodecZenohExtZint(at)) => Some(&mut **at), \
         _ => None, }, |reader, view|",
    ] {
        assert!(
            module.contains(said),
            "the module of shared bodies does not print `{said}`:\n{module}"
        );
    }
    for (name, place) in [
        (
            "codec_keeps_zint",
            "(0x1, super::shared_bodies::SetBodiesKept::CodecZenohExtZint(&mut _out.kept))",
        ),
        (
            "codec_keeps_byte",
            "(0x2, super::shared_bodies::SetBodiesKept::CodecByteBody(&mut _out.kept))",
        ),
    ] {
        let code = shared_set::flat(set.code(name));
        let said = format!("let mut _bodies_extensions = [{place}];");
        assert!(
            code.contains(&said) && !code.contains("BodiesKept<'n"),
            "{name} does not print `{said}`, or prints a sum of its own:\n{code}"
        );
    }
    let none = shared_set::flat(set.code(READS_NONE));
    assert!(
        !none.contains(".keeping_bodies("),
        "{READS_NONE}, which keeps no body, hands its walk one:\n{none}"
    );
    if !shared_set::rustc_present() {
        return;
    }
    // The kind byte, an entry of 0x1 with Z set and the byte 0x2A, an entry of
    // 0x2 and the byte 0xBB, the trailer.
    let printed = probe(
        &dir.path().join("build"),
        &set.modules(),
        &[
            WALKS,
            r#"
fn main() {
    let read = [0x00u8, 0x81, 0x2A, 0x02, 0xBB, 0x07];
    let mut walks = Walks(Vec::new());
    let mut zint = codec_keeps_zint::CodecKeepsZintView::new();
    let answered = verdict(codec_keeps_zint::CodecKeepsZintView::decode_with(
        &mut SceCursor::new(&read),
        &mut zint,
        &mut walks,
    ));
    println!("zint {answered} {:?}", zint.kept.as_option().map(|body| body.value));
    let mut byte = codec_keeps_byte::CodecKeepsByteView::new();
    let answered = verdict(codec_keeps_byte::CodecKeepsByteView::decode_with(
        &mut SceCursor::new(&read),
        &mut byte,
        &mut walks,
    ));
    println!("byte {answered} {:?}", byte.kept.as_option().map(|body| body.mark));
    let mut none = codec_reads_none::CodecReadsNoneView::new();
    let answered = verdict(codec_reads_none::CodecReadsNoneView::decode_with(
        &mut SceCursor::new(&read),
        &mut none,
        &mut walks,
    ));
    println!("none {answered}");
    let mut instances = walks.0.clone();
    instances.dedup();
    println!("walks {} instances {}", walks.0.len(), instances.len());
}
"#,
        ]
        .concat(),
    );
    assert_eq!(
        printed,
        [
            "zint ok Some(42)",
            "byte ok Some(187)",
            "none ok",
            "walks 3 instances 1",
        ],
        "a view that keeps a body is walked at other types than its set's others"
    );
}

/// What a build says of the codecs whose chain `extensions` a test reads: the
/// one thing of the four that reads the last entry of a chain at its site is
/// its name (docs/adr/0225, D7, eleventh and fifteenth amendments).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said {
    /// Nothing: no codec of the set is on its hot path.
    Nothing,
    /// Each codec is read on the hot path.
    Hot,
    /// No codec is on the hot path, and the last entry of each one's chain is
    /// read in place.
    ItsChain,
    /// Each codec is read on the hot path and the last entry of its chain read
    /// in place.
    HotAndItsChain,
}

impl Said {
    /// What a build may say, each.
    const EACH: [Self; 4] = [
        Self::HotAndItsChain,
        Self::ItsChain,
        Self::Hot,
        Self::Nothing,
    ];

    /// Whether the build reads each codec on its hot path.
    fn hot(self) -> bool {
        match self {
            Self::Hot | Self::HotAndItsChain => true,
            Self::Nothing | Self::ItsChain => false,
        }
    }

    /// Whether the build names each codec's chain (`--inline-chain`).
    fn names_the_chain(self) -> bool {
        match self {
            Self::ItsChain | Self::HotAndItsChain => true,
            Self::Nothing | Self::Hot => false,
        }
    }

    /// The lists of the set `sites` a build that says this of `codecs` gives.
    fn lists(self, sites: &BodyReadSites, codecs: &[(&str, &str)]) -> HotCodecs {
        let named = |said: bool, name: fn(&str) -> String| -> Vec<String> {
            codecs
                .iter()
                .filter(|_| said)
                .map(|(codec, _)| name(codec))
                .collect()
        };
        sites
            .hot_codecs(named(self.hot(), str::to_string))
            .and_then(|lists| {
                let chains = named(self.names_the_chain(), |codec| {
                    format!("{codec}.extensions")
                });
                sites.inline_chains(lists, chains)
            })
            .unwrap_or_else(|e| panic!("the chains are of codecs of the set: {e:?}"))
    }
}

/// The set of [`reading_documents`] as a build that names its hot roots and
/// makes tables of its cold codecs generates it (docs/adr/0180, D1 and D3):
/// each chain's codec as `said`, one read on the hot path printed beside the
/// layout of its view, which it states for a table that holds it; and one off
/// it a table of its value's layout, its view read by that table.
fn reading_by_tables(dir: &Path, said: Said) -> shared_set::GeneratedSet {
    shared_set::generated_with(dir, &reading_documents(), |sites| {
        let lists = said.lists(&sites, &READING);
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
/// both by their places in the tables of the set's chains (docs/adr/0225, D7,
/// fifth amendment), and no table of the codec states a rule, an admission or
/// rules of its own; the body is read by the bodies
/// the set's module of shared bodies prints, which the hook trait the table is
/// handed reads it by at the numbers their table holds from the place the
/// shared admission holds (docs/adr/0225, D7, amendments of 2026-12-20 and
/// fifth amendment). The set compiles, and each chain admits, keeps and
/// refuses by it.
///
/// Turns red where `lower_view` of `rust_table.rs` names the table's own
/// `LAYOUT_<CHAIN>_ADMIT` for a chain the set's tables hold, where `lower`,
/// `lower_parts` or `lower_view` names a `LAYOUT_<CHAIN>_SCAN` for one, where
/// `forge_rust_table.jinja2` prints rules of its own, or where the generator
/// hands the table no admission the view names (`SetShares` of
/// `generator.rs`).
#[test]
fn a_view_s_layout_judges_by_the_admission_its_set_shares() {
    for (hot, said) in [(true, Said::Hot), (false, Said::Nothing)] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = reading_by_tables(dir.path(), said);
        let module = shared_set::flat(&set.shared);
        assert_eq!(
            module.matches("ChainAdmit::new(").count(),
            1,
            "hot {hot}: the set's tables print other than one admission:\n{module}"
        );
        let first = shared_set::flat(set.code(READING[0].0));
        let rule = one_named(&first, "SCAN", READING[0].0);
        let shared = one_named(&first, "ADMIT", READING[0].0);
        assert!(
            module.contains(&body_arm()) && module.contains(&shown_arm()),
            "hot {hot}: the module of shared bodies reads no body for the set"
        );
        assert_eq!(
            module.matches(&reading_at(0)).count(),
            1,
            "hot {hot}: the shared admission does not hold the place of its numbers:\n{module}"
        );
        assert_eq!(
            module.matches(&table_of(&format!("0, {NO_BODY}"))).count(),
            1,
            "hot {hot}: the set's bodies do not hold the number of the codec of 0x1:\n{module}"
        );
        assert_eq!(
            module.matches("ChainScanTable::new(").count(),
            1,
            "hot {hot}: one rule of the set:\n{module}"
        );
        for (name, _) in READING {
            let code = shared_set::flat(set.code(name));
            for said in [
                "::sce_forge_runtime::table::TableType for ".to_string(),
                format!(
                    "Form::Chain {{ scan: &<{SET_CHAINS} as ::sce_forge_runtime::codec::ChainTables>\
                     ::SCANS[{SET_CHAINS}::{rule} as usize], site: "
                ),
                format!(
                    "admit: Some(&<{SET_CHAINS} as ::sce_forge_runtime::codec::ChainTables>\
                     ::ADMITS[{SET_CHAINS}::{shared} as usize]), \
                     kept: Some(Self::LAYOUT_EXTENSIONS_KEPT),"
                ),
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
                "_BODIES: &[u8]",
                ".reading(",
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
    println!("a {}", a.kept_two.is_some());
    println!(
        "a {}",
        verdict(codec_reads_a::CodecReadsAView::decode(&mut SceCursor::new(&repeated)))
    );
    let b = codec_reads_b::CodecReadsBView::decode(&mut SceCursor::new(&read))
        .expect("codec_reads_b reads the frame");
    println!("b {}", b.kept_two.is_some());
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

/// docs/adr/0225, D7, ninth and eleventh amendment: a chain no build names, of
/// a codec on the hot path or off it, says nothing of a read in place in the
/// rule of its site, so a read by the document's own set walks it by the
/// straight read's one instance out of line, which answers what the walker
/// answers. Twenty thousand frames of each view, drawn
/// from a fixed generator over the bytes its entries are made of, are read by
/// the document's own set as a type (`ByDocument`), by that set named at run
/// time (`BySet`), whose read is the walker's, and by a cursor that names no
/// set: each frame gives one view, one verdict and one refused entry every way.
///
/// Turns red where `generator.rs` hands `ChainSiteRule` of `rust_view.rs`
/// whether the codec is hot in the place of the name of its chain, or where the
/// runtime's straight read out of line answers a frame otherwise than its
/// walker.
#[test]
fn a_chain_no_build_names_is_read_straight_out_of_line_and_answers_what_its_walker_answers() {
    for said in [Said::Hot, Said::Nothing] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let set = reading_by_tables(dir.path(), said);
        for (name, _) in READING {
            let code = shared_set::flat(set.code(name));
            for unsaid in ["SoleLast", "--inline-chain"] {
                assert!(
                    !code.contains(unsaid),
                    "{said:?}: {name} names `{unsaid}`:\n{code}"
                );
            }
        }
        if !shared_set::rustc_present() {
            continue;
        }
        let modules: Vec<(&str, &str)> = set.modules();
        let printed = probe(
            &dir.path().join("build"),
            &modules,
            r#"
use ::sce_forge_runtime::codec::{Admission, AdmissionSet, ByDocument, BySet};

/// Read `frame` as `codec_reads_a` by `admission`, a type of the read: the
/// view and the verdict, and the refused entry, as text.
fn reads_a<S: Admission>(frame: &[u8], admission: S) -> String {
    let mut cursor = SceCursor::new(frame);
    let read = cursor.read_frame_by(admission, &mut (), |reader, hook| {
        codec_reads_a::CodecReadsAView::read_with(reader, hook)
    });
    format!("{read:?} {:?}", cursor.refused())
}

/// [`reads_a`] of `codec_reads_b`.
fn reads_b<S: Admission>(frame: &[u8], admission: S) -> String {
    let mut cursor = SceCursor::new(frame);
    let read = cursor.read_frame_by(admission, &mut (), |reader, hook| {
        codec_reads_b::CodecReadsBView::read_with(reader, hook)
    });
    format!("{read:?} {:?}", cursor.refused())
}

fn main() {
    let alphabet = [
        0x00u8, 0x01, 0x02, 0x03, 0x07, 0x11, 0x2A, 0x81, 0x82, 0x83, 0x91, 0x92, 0xBB, 0xFF,
    ];
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let (mut frames, mut differ, mut read, mut refused) = (0u32, 0u32, 0u32, 0u32);
    for _ in 0..20000 {
        let len = 1 + (next() % 8) as usize;
        let mut frame = vec![0x00u8];
        for _ in 0..len {
            frame.push(alphabet[(next() % alphabet.len() as u64) as usize]);
        }
        let mut plain = SceCursor::new(&frame);
        let a = codec_reads_a::CodecReadsAView::decode(&mut plain);
        let by_cursor = format!("{a:?} {:?}", plain.refused());
        let straight = reads_a(&frame, ByDocument);
        let walked = reads_a(&frame, BySet(&AdmissionSet::DOCUMENT));
        frames += 1;
        differ += u32::from(straight != by_cursor || walked != by_cursor);
        let mut plain = SceCursor::new(&frame);
        let b = codec_reads_b::CodecReadsBView::decode(&mut plain);
        let by_cursor = format!("{b:?} {:?}", plain.refused());
        let straight = reads_b(&frame, ByDocument);
        let walked = reads_b(&frame, BySet(&AdmissionSet::DOCUMENT));
        frames += 1;
        differ += u32::from(straight != by_cursor || walked != by_cursor);
        for said in [verdict(a), verdict(b)] {
            read += u32::from(said == "ok");
            refused += u32::from(said == "ChainEntryRefused");
        }
    }
    println!("frames {frames} differ {differ}");
    println!("read {} refused {}", read > 0, refused > 0);
}
"#,
        );
        assert_eq!(
            printed,
            ["frames 40000 differ 0", "read true refused true"],
            "{said:?}"
        );
    }
}

/// The chains of a set each of which states one identity: the first keeps the
/// body of it, which [`BODY`] reads; the second marks its identity mandatory
/// (0x11 on the wire), reads the body and refuses a second entry of it; the
/// third keeps the entry and reads no body. Each by its codec's name and what
/// it knows, the alias `zint_body` its document's name for [`BODY`].
const SOLE: [(&str, &str); 3] = [
    (
        "codec_sole_keeps_body",
        r#"<sce:known id="0x1" mandatory="false" body="zint_body" keep="kept_one"/>"#,
    ),
    (
        "codec_sole_marked",
        r#"<sce:known id="0x1" mandatory="true" repeat="refuse" body="zint_body"/>"#,
    ),
    (
        "codec_sole_keeps_entry",
        r#"<sce:known id="0x1" mandatory="false" keep="ext_one"/>"#,
    ),
];

/// docs/adr/0173, decision 4, amendment of 2026-12-25, and docs/adr/0225, D7,
/// fifteenth amendment: a chain whose document states one identity, read by the
/// document's own set, answers what its walker answers, whether its build names
/// the chain, so its site reads the one last entry in place and hands any other
/// frame to the straight read, or not, so the straight read reads every one; on
/// the hot path, where the entry is read by its form held in place, or off it.
/// Each of the three chains of [`SOLE`] is read by a cursor of the document's set, by that set
/// as a type (`ByDocument`) and by it named at run time (`BySet`), with a hook
/// that is shown every entry and every body: one view, one verdict, one
/// refused entry with its chain, and one run of the hook's calls, every way.
/// The frames are the empty one, the kind byte with nothing after it, with
/// every head alone, with every head of the identities the chains know and
/// every byte of a body, with every other head and four bytes of a body, each
/// of these again with one byte more, a trailer or the head of another entry,
/// and frames of two entries.
///
/// Turns red where the runtime's `ChainAdmit::sole` answers another identity
/// than the one the document states, where `ChainAdmit::rank_held` answers a
/// rank of another entry, where `RuleScan::close` leaves a chain unjudged that
/// its frame cuts short, where `SoleLast::begins` takes a frame whose first
/// entry is another or not the last, or `read_sole_last` judges, reads, shows or
/// keeps the entry otherwise than the walk does, where the read of the entry held
/// in place reads other than its entry point, or where the generator prints
/// `SoleLast` for a site no build names or leaves it out of a named one.
#[test]
fn a_chain_of_one_identity_read_every_way_answers_what_its_walker_answers() {
    let mut set = documents(&[]);
    set.push((
        BODY.to_string(),
        std::fs::read_to_string(resources().join(format!("{BODY}.scxml")))
            .expect("the body's codec is a fixture of the tree"),
    ));
    for (name, known) in SOLE {
        let imports = if known.contains("zint_body") {
            format!(r#"<sce:import src="{BODY}.scxml" kind="codec" as="zint_body"/>"#)
        } else {
            String::new()
        };
        set.push((
            name.to_string(),
            chain_codec_importing(name, &imports, known),
        ));
    }
    for build in Said::EACH {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let codes = shared_set::generated_with(dir.path(), &set, |sites| {
            let lists = build.lists(&sites, &SOLE);
            ForgeCompileOptions {
                views: true,
                inline_decode: InlineDecode::Codecs(lists),
                body_reads: sites,
                cold_codecs: ColdCodecs::Printed,
                ..ForgeCompileOptions::default()
            }
        });
        for (name, _) in SOLE {
            let code = shared_set::flat(codes.code(name));
            for said in [
                "::sce_forge_runtime::codec::SoleLast<",
                "::sce_forge_runtime::codec::SoleLast::new(",
                "read in place (`--inline-chain`)",
            ] {
                assert_eq!(
                    code.contains(said),
                    build.names_the_chain(),
                    "{build:?}: {name} and `{said}`:\n{code}"
                );
            }
        }
        // The entry read in place is read by its walk's read in place, which is
        // the entry's form held in place where the build prints one.
        let entry = shared_set::flat(codes.code("codec_chain_admit_entry"));
        assert_eq!(
            entry.contains("fn read_into_in_place("),
            build.hot(),
            "{build:?}: the walk of the entry:\n{entry}"
        );
        if !shared_set::rustc_present() {
            continue;
        }
        let printed = probe(
            &dir.path().join("build"),
            &codes.modules(),
            r#"
use ::sce_forge_runtime::codec::{
    AdmissionSet, BodyHook, ByDocument, BySet, ChainHook, ChainSite, EntryRefused,
};

type EntryView = codec_chain_admit_entry::CodecChainAdmitEntryView;

/// What a hook is shown, in the order it is shown it: each entry and each
/// body, with its chain and its bytes, as text.
struct Shown(Vec<String>);

impl<'f> ChainHook<'f, EntryView> for Shown {
    fn entry(&mut self, site: ChainSite, entry: &EntryView, bytes: &'f [u8]) -> Result<(), EntryRefused> {
        self.0.push(format!("entry {site:?} {entry:?} {bytes:02x?}"));
        Ok(())
    }
}

impl<'f, B: ?Sized> BodyHook<'f, B> for Shown {
    const SHOWS: bool = true;

    fn body(&mut self, site: ChainSite, id: u64, _body: &B, bytes: &'f [u8]) -> Result<(), EntryRefused> {
        self.0.push(format!("body {site:?} {id:#x} {} {bytes:02x?}", core::any::type_name::<B>()));
        Ok(())
    }
}

/// The function `$name` that reads a frame as the view `$view` of the module
/// `$module`: what a cursor of the document's set answers, what the set as a
/// type answers and what the set named at run time answers, each the verdict,
/// the view, the refused entry and what the hook was shown.
macro_rules! reads {
    ($name:ident, $module:ident, $view:ident) => {
        fn $name(frame: &[u8]) -> [String; 3] {
            let by_cursor = {
                let (mut view, mut shown) = ($module::$view::new(), Shown(Vec::new()));
                let mut cursor = SceCursor::new(frame);
                let read = $module::$view::decode_with(&mut cursor, &mut view, &mut shown);
                format!("{read:?} {view:?} {:?} {:?}", cursor.refused(), shown.0)
            };
            let straight = {
                let (mut view, mut shown) = ($module::$view::new(), Shown(Vec::new()));
                let mut cursor = SceCursor::new(frame);
                let read = cursor.read_frame_by(ByDocument, &mut shown, |reader, hook| {
                    $module::$view::read_into_with(reader, &mut view, hook)
                });
                format!("{read:?} {view:?} {:?} {:?}", cursor.refused(), shown.0)
            };
            let walked = {
                let (mut view, mut shown) = ($module::$view::new(), Shown(Vec::new()));
                let mut cursor = SceCursor::new(frame);
                let read = cursor.read_frame_by(BySet(&AdmissionSet::DOCUMENT), &mut shown, |reader, hook| {
                    $module::$view::read_into_with(reader, &mut view, hook)
                });
                format!("{read:?} {view:?} {:?} {:?}", cursor.refused(), shown.0)
            };
            [by_cursor, straight, walked]
        }
    };
}

reads!(keeps_body, codec_sole_keeps_body, CodecSoleKeepsBodyView);
reads!(marked, codec_sole_marked, CodecSoleMarkedView);
reads!(keeps_entry, codec_sole_keeps_entry, CodecSoleKeepsEntryView);

fn frames() -> Vec<Vec<u8>> {
    let more = [0x00u8, 0x01, 0x11, 0x81, 0x91, 0x02, 0x12, 0xFF];
    let mut frames = vec![vec![], vec![0x00u8]];
    for head in 0..=255u8 {
        frames.push(vec![0x00, head]);
        let known = matches!(head & 0x7F, 0x01 | 0x11);
        for value in 0..=255u8 {
            if !known && !matches!(value, 0x00 | 0x2A | 0x80 | 0xFF) {
                continue;
            }
            frames.push(vec![0x00, head, value]);
            for byte in more {
                frames.push(vec![0x00, head, value, byte]);
            }
        }
        for first in [0x81u8, 0x91, 0x82] {
            for value in [0x05u8, 0x80] {
                frames.push(vec![0x00, first, 0x05, head, value]);
                frames.push(vec![0x00, first, 0x05, head, value, 0x07]);
            }
        }
    }
    frames
}

fn main() {
    let frames = frames();
    let codecs: [(&str, fn(&[u8]) -> [String; 3]); 3] = [
        ("keeps_body", keeps_body),
        ("marked", marked),
        ("keeps_entry", keeps_entry),
    ];
    for (name, reads) in codecs {
        let (mut differ, mut whole, mut refused, mut shown) = (0u32, 0u32, 0u32, 0u32);
        for frame in &frames {
            let [by_cursor, straight, walked] = reads(frame);
            differ += u32::from(straight != by_cursor || walked != by_cursor);
            whole += u32::from(by_cursor.starts_with("Ok"));
            refused += u32::from(by_cursor.starts_with("Err(ChainEntryRefused)"));
            shown += u32::from(by_cursor.contains("entry ChainSite"));
        }
        println!(
            "{name} frames {} differ {differ} whole {} refused {} shown {}",
            frames.len(),
            whole > 0,
            refused > 0,
            shown > 0,
        );
    }
}
"#,
        );
        let said =
            |name: &str| format!("{name} frames 21618 differ 0 whole true refused true shown true");
        assert_eq!(
            printed,
            [said("keeps_body"), said("marked"), said("keeps_entry")],
            "{build:?}"
        );
    }
}

/// The arms of [`DISPATCHED`], each a codec of a header that states its tag and
/// of a chain: by its name, the tag, and the identities its chain knows. The
/// second reads the body of its identity by [`BODY`].
const DISPATCHED_ARMS: [(&str, &str, &str); 2] = [
    (
        "codec_dispatched_first",
        "0x01",
        r#"<sce:known id="0x1" mandatory="false" keep="ext_one"/>
      <sce:known id="0x2" mandatory="false" repeat="refuse"/>"#,
    ),
    (
        "codec_dispatched_second",
        "0x02",
        r#"<sce:known id="0x1" mandatory="true" repeat="refuse" body="zint_body"/>"#,
    ),
];

/// The codec whose frame is the body of the arm its first byte names and
/// nothing else, so it is read by its dispatch (docs/adr/0202).
const DISPATCHED: &str = "codec_dispatched";

/// docs/adr/0202, amendment of 2026-12-25: a frame dispatched by an admission
/// its caller names (`dispatch_by`) is visited as one dispatched with the hook
/// from a cursor of the set the admission states (`dispatch_with`): the answer
/// of the arm's method or the refusal, where the cursor stands, the entry
/// refused with its chain, what the hook was shown and how many frames the
/// visitor was handed are one text both ways, whatever set the cursor carries,
/// which it carries again after the read. One visitor, generic over its hook,
/// serves both. An entry of an identity its chain does not know, not marked
/// mandatory, is admitted by the document and refused by the set the cursor
/// carries (`AdmissionSet::refusing_unknown`): `dispatch_with` refuses its
/// frame from that cursor, and `dispatch_by` by the document's own set reads
/// it. The method is handed the hook of the type a read of one frame by the
/// same admission shows (`read_frame_by`).
///
/// The frames are the empty one and, for each value of the two bits of the
/// tag, every frame of up to two entries over ten heads and three bodies, cut
/// short where its chain or its trailer would start and whole, each read with a
/// hook that admits every entry and with one that refuses the value 0x05.
///
/// Turns red where the generated `dispatch_by` reads by the cursor's set, where
/// the runtime's `judged_by` leaves the cursor the admission's set or drops the
/// entry a frame's admission refused, or where the visitor is handed the
/// caller's hook itself.
#[test]
fn a_frame_dispatched_by_an_admission_is_visited_as_one_dispatched_with_the_hook() {
    let mut set = documents(&[]);
    set.push((
        BODY.to_string(),
        std::fs::read_to_string(resources().join(format!("{BODY}.scxml")))
            .expect("the body's codec is a fixture of the tree"),
    ));
    for (name, tag, known) in DISPATCHED_ARMS {
        let imports = if known.contains("zint_body") {
            format!(r#"<sce:import src="{BODY}.scxml" kind="codec" as="zint_body"/>"#)
        } else {
            String::new()
        };
        set.push((name.to_string(), arm_codec(name, tag, &imports, known)));
    }
    let [(first, ..), (second, ..)] = DISPATCHED_ARMS;
    set.push((
        DISPATCHED.to_string(),
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="big" name="{DISPATCHED}">
  <sce:import src="{first}.scxml" kind="codec" as="{first}"/>
  <sce:import src="{second}.scxml" kind="codec" as="{second}"/>
  <datamodel>
    <sce:variant tag="peek.kind">
      <sce:peek-byte id="peek" sce:type="uint8">
        <sce:flag name="kind" bit="0" width="2"/>
      </sce:peek-byte>
      <sce:arm value="0x01" type="{first}" default="true"/>
      <sce:arm value="0x02" type="{second}"/>
      <sce:default type="{first}"/>
    </sce:variant>
  </datamodel>
</scxml>"#
        ),
    ));
    let dir = tempfile::tempdir().expect("a scratch folder");
    let codes = generated(dir.path(), &set, true);
    if !shared_set::rustc_present() {
        return;
    }
    let printed = probe(
        &dir.path().join("build"),
        &codes.modules(),
        r#"
use ::sce_forge_runtime::codec::{
    Admission, AdmissionSet, BodyHook, ByDocument, BySet, ChainHook, ChainSite, CodecError,
    EntryRefused,
};
use codec_dispatched::{CodecDispatchedUnknownTag, CodecDispatchedView, CodecDispatchedVisitor};
use codec_dispatched_first::CodecDispatchedFirstView;
use codec_dispatched_second::CodecDispatchedSecondView;

type EntryView = codec_chain_admit_entry::CodecChainAdmitEntryView;

/// The document's set, refusing besides every entry of an identity its chain
/// does not know.
static CLOSED: AdmissionSet = AdmissionSet::DOCUMENT.refusing_unknown();

/// What a hook is shown, in the order it is shown it, as text. It refuses an
/// entry whose value, its second byte, is `refuse`.
struct Shown {
    items: Vec<String>,
    refuse: Option<u8>,
}

impl Shown {
    fn refusing(refuse: Option<u8>) -> Self {
        Self { items: Vec::new(), refuse }
    }
}

impl<'f> ChainHook<'f, EntryView> for Shown {
    fn entry(&mut self, site: ChainSite, entry: &EntryView, bytes: &'f [u8]) -> Result<(), EntryRefused> {
        self.items.push(format!("entry {site:?} {entry:?} {bytes:02x?}"));
        if self.refuse.is_some_and(|refused| bytes.get(1) == Some(&refused)) {
            Err(EntryRefused)
        } else {
            Ok(())
        }
    }
}

impl<'f, B: ?Sized> BodyHook<'f, B> for Shown {
    const SHOWS: bool = true;

    fn body(&mut self, site: ChainSite, id: u64, _body: &B, bytes: &'f [u8]) -> Result<(), EntryRefused> {
        self.items.push(format!("body {site:?} {id:#x} {bytes:02x?}"));
        Ok(())
    }
}

/// A visitor that answers each view it is handed as text, and keeps how many it
/// was handed and the type of the hook beside the last.
#[derive(Default)]
struct Named {
    handed: u32,
    hook: &'static str,
}

impl<'f, H> CodecDispatchedVisitor<'f, H> for Named {
    type Out = String;

    fn visit_codec_dispatched_first(&mut self, view: CodecDispatchedFirstView<'f>, hook: &mut H) -> String {
        self.handed += 1;
        self.hook = type_of(&*hook);
        format!("first {view:?}")
    }

    fn visit_codec_dispatched_second(&mut self, view: CodecDispatchedSecondView<'f>, hook: &mut H) -> String {
        self.handed += 1;
        self.hook = type_of(&*hook);
        format!("second {view:?}")
    }

    fn other(&mut self, tag: CodecDispatchedUnknownTag, view: CodecDispatchedFirstView<'f>, hook: &mut H) -> String {
        self.handed += 1;
        self.hook = type_of(&*hook);
        format!("other {} {view:?}", tag.get())
    }
}

fn type_of<T: ?Sized>(_value: &T) -> &'static str {
    core::any::type_name::<T>()
}

/// What a dispatch of one frame tells: its answer, what the cursor leaves, the
/// entry refused, what the hook was shown and how many views the visitor was
/// handed.
fn told(answer: Result<String, CodecError>, cursor: &SceCursor<'_>, shown: &Shown, visitor: &Named) -> String {
    format!(
        "{answer:?} left {} refused {:?} shown {:?} handed {}",
        cursor.remaining(),
        cursor.refused(),
        shown.items,
        visitor.handed,
    )
}

/// `frame` dispatched with the hook, from a cursor that carries `set`.
fn with(set: &'static AdmissionSet, frame: &[u8], refuse: Option<u8>) -> String {
    let (mut shown, mut visitor) = (Shown::refusing(refuse), Named::default());
    let mut cursor = SceCursor::new(frame).admitting(set);
    let answer = CodecDispatchedView::dispatch_with(&mut cursor, &mut shown, &mut visitor);
    told(answer, &cursor, &shown, &visitor)
}

/// `frame` dispatched by `admission`, from a cursor that carries `carried` and
/// carries it again after the read.
fn by<S: Admission>(admission: S, carried: &'static AdmissionSet, frame: &[u8], refuse: Option<u8>) -> String {
    let (mut shown, mut visitor) = (Shown::refusing(refuse), Named::default());
    let mut cursor = SceCursor::new(frame).admitting(carried);
    let answer = CodecDispatchedView::dispatch_by(admission, &mut cursor, &mut shown, &mut visitor);
    assert_eq!(cursor.admission(), Some(carried), "{frame:02x?}");
    told(answer, &cursor, &shown, &visitor)
}

fn frames() -> Vec<Vec<u8>> {
    let heads = [0x01u8, 0x02, 0x05, 0x11, 0x12, 0x81, 0x82, 0x85, 0x91, 0xFF];
    let bodies = [0x05u8, 0x2A, 0x80];
    let mut frames = vec![vec![]];
    for kind in 0..4u8 {
        frames.push(vec![kind]);
        for head in heads {
            frames.push(vec![kind, head]);
            for body in bodies {
                frames.push(vec![kind, head, body]);
                frames.push(vec![kind, head, body, 0x07]);
                for next in heads {
                    for last in bodies {
                        frames.push(vec![kind, head, body, next, last]);
                        frames.push(vec![kind, head, body, next, last, 0x07]);
                    }
                }
            }
        }
    }
    frames
}

fn main() {
    let (mut read, mut differ, mut told_apart) = (0u32, 0u32, 0u32);
    let mut arms = [false; 3];
    for frame in frames() {
        for refuse in [None, Some(0x05)] {
            read += 1;
            let document = with(&AdmissionSet::DOCUMENT, &frame, refuse);
            let closed = with(&CLOSED, &frame, refuse);
            differ += u32::from(
                by(ByDocument, &CLOSED, &frame, refuse) != document
                    || by(BySet(&AdmissionSet::DOCUMENT), &CLOSED, &frame, refuse) != document
                    || by(BySet(&CLOSED), &AdmissionSet::DOCUMENT, &frame, refuse) != closed,
            );
            told_apart += u32::from(
                document.starts_with("Ok") && closed.starts_with("Err(ChainEntryRefused)"),
            );
            for (seen, arm) in arms.iter_mut().zip(["first", "second", "other"]) {
                *seen |= document.starts_with(&format!("Ok(\"{arm} "));
            }
        }
    }
    println!("read {read} differ {differ} arms {arms:?} told apart {}", told_apart > 0);
    // One frame of the first arm: the type of the hook its method is handed,
    // and of the hook a read of the same frame by the same admission shows.
    let frame = [0x01u8, 0x01, 0x05, 0x07];
    let (mut shown, mut visitor) = (Shown::refusing(None), Named::default());
    CodecDispatchedView::dispatch_by(ByDocument, &mut SceCursor::new(&frame), &mut shown, &mut visitor)
        .expect("the frame is whole");
    let site = SceCursor::new(&frame)
        .read_frame_by(ByDocument, &mut shown, |reader, hook| {
            CodecDispatchedFirstView::read_with(reader, hook);
            type_of(&*hook)
        })
        .expect("the frame is whole");
    println!("one hook type {}", visitor.hook == site && site.contains("JudgedBy"));
}
"#,
    );
    assert_eq!(
        printed,
        [
            "read 14970 differ 0 arms [true, true, true] told apart true",
            "one hook type true",
        ],
    );
}

/// Chains over two entry codecs that state one rule name one entry of the
/// set's tables for it: a rule is bits of a number and a place among an
/// entry's fields, and no part of it is the codec whose fields they are
/// (docs/adr/0225, D3, amendment of 2026-12-17, and D7, fifth amendment). The
/// set compiles with one of the chains left out of it, since the module the
/// rule is printed in is no codec's, and each chain reads its frame by it.
///
/// Turns red where `ChainTableEntry::name` of `chain_tables.rs` names a rule
/// by the entry codec of its chain, or where `rust_chain_tables` of
/// `generator.rs` prints it in a codec's module.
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
    assert_eq!(
        module.matches("ChainScanTable::new(").count(),
        1,
        "one rule of the two chains:\n{module}"
    );
    let scan = one_named(
        &flat(&codes, "codec_twin_keeping"),
        "SCAN",
        "codec_twin_keeping",
    );
    for name in ["codec_twin_keeping", "codec_over_twin"] {
        let code = flat(&codes, name);
        let own = name.to_ascii_uppercase();
        assert!(
            code.contains(&format!(
                "ChainSiteRule::new({own}_EXTENSIONS_SITE, {SET_CHAINS}::{scan}, \
                 ::sce_forge_runtime::codec::AdmitsReading::new({SET_CHAINS}::ADMIT_"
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
