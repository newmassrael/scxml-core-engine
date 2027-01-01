// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Every capability one backend has, every other backend has too, or the
// difference is written down here with the reason.
//
// The owner's requirement for the Swift backend (2026-10-20) was the same
// structure as the other six, no single-source-of-truth violation, and a
// judgement by structure rather than by results. A conformance suite judges
// results: it can be green for a backend that never learnt a capability,
// because nothing asked it to. This check asks. For each backend it derives a
// row of capabilities from the registries that already decide them — the kind
// matrix, the static data model roster, the CLI routes, the script-engine
// seam, the Mesh rosters, the conformance harness tree, the blocks a backend's
// templates render a declared output with — and holds every row to the union
// of all of them.
//
// Nothing here restates a registry. A capability is read from the code that
// decides it; the only thing written by hand is `ACCEPTED`, the record of
// which backend lacks which capability and why, and that record is checked in
// both directions: a gap with no entry is refused, and an entry for a gap that
// has closed is refused as stale, so the record cannot drift from the tree.
//
// A capability a registry names and no backend holds is no gap between two
// backends, so the comparison leaves it out, and `HELD_BY_NONE` records each,
// checked both ways too. Without it a reading that found no backend would drop
// a capability every backend holds from the union with nothing turning red: no
// entry of `ACCEPTED` names such a capability.
//
// Two registries answer "not applicable" themselves, with the reason in the
// answer, and those answers are taken as they stand rather than copied into
// `ACCEPTED`: the kind matrix's MCU class (a link, a buffer pool or a worker
// exists only where the machine is a microcontroller program) and the W3C
// suite's identity (a backend whose emitted tests never name their suite has
// no name to set).
//
// A backend added to `Language::ALL` joins every row at once. Each capability
// it does not have yet is then a red until an entry says so, which makes its
// entries in `ACCEPTED` the list of what is left; the `NotYet` ones close as
// it gains the capability and the stale check removes them as they do.
//
// Outside the generator it reads the integration channel table
// (`common::integration_channels`, the one `integration_stem_registration`
// holds the drivers to) and the gate registry (`gate_registry.py --mapping`).
// What it does not read yet: the shared fixtures each runtime reads, which is
// a question of what a runtime's tests load and is judged by changing a
// fixture and watching the runtime's test go red, not by reading a table.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use common::integration_channels::Channel;

use sce_build::cli_language::LanguageRoute;
use sce_build::conformance::harness_layout;
use sce_build::forge::codegen_matrix::{lookup, EmitOutcome};
use sce_build::forge::model::ForgeKind;
use sce_build::forge::{cbor_codec, content_line_codec};
use sce_build::generator::LanguageTemplates;
use sce_build::generator::{lowers_static_datamodel, Language, ScriptEngineTarget};
use sce_build::mesh::codegen::has_mesh_emitter;
use sce_build::mesh::transport::{host_core_languages, known_names};
use sce_build::template_registry::{embedded_templates_for, SUPPORTED_LANGUAGES};
use sce_build::w3c_suite::{SuiteIdentity, SuiteIdentityError};

/// Lower bound on the capabilities derived: a derivation that stopped
/// reading a registry would shrink every row alike and leave the comparison
/// passing on less.
const MIN_FACTS: usize = 40;

/// How a backend stands to one capability.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Holding {
    Holds,
    Lacks,
    /// A registry says the capability does not apply to this backend, and why.
    NotApplicable(String),
}

/// One capability and how every backend stands to it.
struct Fact {
    name: String,
    holdings: Vec<(Language, Holding)>,
}

fn fact(name: impl Into<String>, holding: impl Fn(Language) -> Holding) -> Fact {
    Fact {
        name: name.into(),
        holdings: Language::ALL.iter().map(|&l| (l, holding(l))).collect(),
    }
}

fn holds_if(yes: bool) -> Holding {
    if yes {
        Holding::Holds
    } else {
        Holding::Lacks
    }
}

/// Every capability, read from the registry that decides it.
fn derived_facts() -> Vec<Fact> {
    let mut facts = Vec::new();

    // The kind matrix: which Forge kinds each backend emits.
    for name in ForgeKind::ALL_ATTR_NAMES {
        let kind = ForgeKind::from_attr(name).expect("every attribute name parses");
        facts.push(fact(format!("forge kind `{name}`"), |l| {
            match lookup(kind, l) {
                EmitOutcome::Emit => Holding::Holds,
                // A declaration writes no file anywhere, so every backend
                // serves it alike.
                EmitOutcome::Declaration => Holding::Holds,
                EmitOutcome::TemplateMissing => Holding::Lacks,
                // A valid kind whose runtime row has landed on no backend yet:
                // every backend lacks it alike, and refuses it by its own code.
                EmitOutcome::RuntimeMissing => Holding::Lacks,
                EmitOutcome::McuClassOnNonMcuLanguage => Holding::NotApplicable(
                    "an MCU-class kind on a backend that is not an MCU target (codegen_matrix)"
                        .to_string(),
                ),
            }
        }));
    }

    facts.push(fact("sce-static data model", |l| {
        holds_if(lowers_static_datamodel(l))
    }));
    facts.push(fact("may-fail algorithm bodies", |l| {
        holds_if(sce_build::forge::generator::lowers_may_fail(l))
    }));
    facts.push(fact("embedded template registry", |l| {
        holds_if(SUPPORTED_LANGUAGES.contains(&l))
    }));
    facts.push(fact("CBOR codec", |l| holds_if(cbor_codec::lowers(l))));
    facts.push(fact("content-line codec", |l| {
        holds_if(content_line_codec::lowers(l))
    }));
    facts.push(fact("save and restore", |l| {
        holds_if(l.writes_saved_state())
    }));

    // The numerical conformance harness: its scaffold, and the kind
    // fragments under it, from the tree the generator renders.
    let tree: BTreeSet<&str> = embedded_templates_for(Language::Cpp)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    facts.push(fact("numerical conformance harness", |l| {
        let layout = harness_layout(l);
        holds_if(
            tree.contains(
                format!("{}/{}", layout.template_subdir, layout.template_filename).as_str(),
            ),
        )
    }));
    let fragments_of = |l: Language| -> BTreeSet<String> {
        let prefix = format!("{}/kinds/", harness_layout(l).template_subdir);
        tree.iter()
            .filter_map(|name| name.strip_prefix(prefix.as_str()))
            .map(|rest| rest.split('.').next().unwrap_or(rest).to_string())
            .collect()
    };
    let every_fragment: BTreeSet<String> = Language::ALL
        .iter()
        .flat_map(|&l| fragments_of(l))
        .collect();
    for fragment in every_fragment {
        facts.push(fact(format!("conformance fragment `{fragment}`"), |l| {
            holds_if(fragments_of(l).contains(&fragment))
        }));
    }

    // What a statechart declares of its own output (SCE Accepted Subset §2.20,
    // §2.21): a backend writes it when one of its own templates holds the block
    // that renders it, which is marked where it begins
    // (`the_emitted_transition_table_equals_the_export`,
    // `the_emitted_transition_function_equals_the_producer`). A backend's own
    // templates are the ones under the directory it owns, or, for the one that
    // owns none, the ones at the root of the tree.
    let owns = |l: Language, name: &str| match l.template_owned_subdir() {
        Some(subdir) => name
            .strip_prefix(subdir)
            .is_some_and(|rest| rest.starts_with('/')),
        None => !name.contains('/'),
    };
    for (label, marker) in [
        (
            "declared transition table",
            "emitted-transition-table:begin",
        ),
        ("declared transition function", "transition-function:begin"),
    ] {
        facts.push(fact(label, |l| {
            holds_if(
                embedded_templates_for(Language::Cpp)
                    .into_iter()
                    .any(|(name, text)| owns(l, name) && text.contains(marker)),
            )
        }));
    }

    // The CLI: which subcommands serve each backend.
    for &route in LanguageRoute::ALL {
        facts.push(fact(format!("`{}` route", route.subcommand()), |l| {
            holds_if(route.serves(l))
        }));
    }

    // The script-engine seam: which engines a backend's artifact can run on.
    for &target in ScriptEngineTarget::ALL {
        facts.push(fact(
            format!("artifact for the {} engine", target.wire_name()),
            |l| holds_if(l.supports_script_engine_target(target)),
        ));
    }

    // Mesh: an emitter for a deploy build, and a host core per transport.
    facts.push(fact("Mesh emitter", |l| holds_if(has_mesh_emitter(l))));
    for transport in known_names() {
        facts.push(fact(format!("host Mesh core over `{transport}`"), |l| {
            holds_if(host_core_languages(transport).contains(&l))
        }));
    }

    // The standalone W3C suite: whether the emitted tests name a suite.
    facts.push(fact(
        "named W3C suite",
        |l| match SuiteIdentity::for_language(l) {
            Ok(_) => Holding::Holds,
            Err(SuiteIdentityError::NotApplicable { reason, .. }) => {
                Holding::NotApplicable(reason.to_string())
            }
            Err(other) => panic!(
                "{l:?}: the suite identity answered with neither a name nor a reason: {other:?}"
            ),
        },
    ));

    // The integration channels: whether a backend has one. That a channel
    // drives every stem it does not declare it cannot host is
    // `integration_stem_registration`'s check over the same table; what it
    // cannot see is a backend with no channel at all, which is what this asks.
    facts.push(fact("integration channel", |l| {
        holds_if(Channel::ALL.iter().any(|c| c.language() == Some(l)))
    }));

    // The lanes: a gate per backend in each family, named
    // `<family>-<canonical name>`, which is the one rule the registry's slugs
    // follow (the C11 forge gate was `forge-c` until 2026-10-20). The hook and
    // the CI job run the same gate, so a backend without one in a family has
    // that family judged nowhere it can be run before a push.
    let slugs = gate_slugs();
    for (family, label) in [
        ("w3c", "W3C gate"),
        ("forge", "Forge conformance gate"),
        ("ecma262-lowered", "ECMA-262 lowered-artifact gate"),
    ] {
        facts.push(fact(label, |l| {
            holds_if(slugs.contains(&format!("{family}-{}", l.canonical_name())))
        }));
    }

    facts
}

/// The facts some backend holds, which [`judge`] compares, and those none does,
/// which no backend is behind on and [`HELD_BY_NONE`] records.
fn by_holder(facts: Vec<Fact>) -> (Vec<Fact>, Vec<Fact>) {
    facts
        .into_iter()
        .partition(|f| f.holdings.iter().any(|(_, h)| *h == Holding::Holds))
}

/// Every gate slug, asked of the registry rather than scraped from it: its
/// source also carries the self-test's synthetic tables, which a scraper
/// would read as gates.
fn gate_slugs() -> BTreeSet<String> {
    let root = common::repository::root();
    let out = Command::new("python3")
        .arg(root.join("tools/git-hooks/gate_registry.py"))
        .arg("--mapping")
        .arg("--repo-root")
        .arg(&root)
        .output()
        .expect("run gate_registry.py --mapping");
    assert!(
        out.status.success(),
        "gate_registry.py --mapping failed: {out:?}"
    );
    let table: serde_json::Map<String, serde_json::Value> =
        serde_json::from_slice(&out.stdout).expect("--mapping prints a JSON object");
    table.keys().cloned().collect()
}

/// Why a backend lacks a capability.
#[derive(Debug, Clone, Copy)]
enum Why {
    /// The design gives this backend another way, or none, on purpose.
    Design(&'static str),
    /// Not built for this backend; an entry that closes when it is.
    NotYet(&'static str),
}

/// Every capability a backend lacks, with the reason. The one hand-written
/// table in this file, and checked both ways against the derived rows.
const ACCEPTED: &[(Language, &str, Why)] = &[
    // The CLI routes (cli_language.rs, `LanguageRoute::exclusion_reason`).
    (
        Language::C11,
        "`generate-w3c` route",
        Why::NotYet("no C11 W3C statechart emitter exists yet; the C11 W3C lane runs hand-authored drivers through CMake"),
    ),
    // The script-engine seam (docs/SCE_LUA_TRANSLATION_SEAM.md).
    (
        Language::Rust,
        "artifact for the ecmascript engine",
        Why::Design("it lowers ECMAScript to Lua at build time, and the Lua is the only artifact"),
    ),
    (
        Language::Go,
        "artifact for the ecmascript engine",
        Why::Design("it lowers ECMAScript to Lua at build time, and the Lua is the only artifact"),
    ),
    (
        Language::Python,
        "artifact for the ecmascript engine",
        Why::Design("it lowers ECMAScript to Lua at build time, and the Lua is the only artifact"),
    ),
    (
        Language::C11,
        "artifact for the ecmascript engine",
        Why::Design("it lowers ECMAScript to Lua at build time, and the Lua is the only artifact"),
    ),
    // The lowered-artifact lane exists for the two backends that can be asked
    // for either engine; the others always lower, and their engines' own tests
    // read the ECMA-262 semantics corpus (tests/ecmascript/).
    (
        Language::Rust,
        "ECMA-262 lowered-artifact gate",
        Why::Design("it always lowers at build time; its Lua engine's tests read the ECMA-262 semantics corpus"),
    ),
    (
        Language::Go,
        "ECMA-262 lowered-artifact gate",
        Why::Design("it always lowers at build time; its Lua engine's tests read the ECMA-262 semantics corpus"),
    ),
    (
        Language::Python,
        "ECMA-262 lowered-artifact gate",
        Why::Design("it always lowers at build time; its Lua engine's tests read the ECMA-262 semantics corpus"),
    ),
    (
        Language::C11,
        "ECMA-262 lowered-artifact gate",
        Why::Design("it always lowers at build time; its Lua engine's tests read the ECMA-262 semantics corpus"),
    ),
    // Mesh (SCE_MESH.md §mesh-19, §mesh-20).
    (
        Language::Go,
        "Mesh emitter",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::Python,
        "Mesh emitter",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::C11,
        "Mesh emitter",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::Cpp,
        "host Mesh core over `wss`",
        Why::Design("C++ routes Mesh through its generated TransportRouter, not a host core"),
    ),
    (
        Language::Go,
        "host Mesh core over `wss`",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::Python,
        "host Mesh core over `wss`",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::C11,
        "host Mesh core over `wss`",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::Cpp,
        "host Mesh core over `zenoh_inbox`",
        Why::Design("C++ routes Mesh through its generated TransportRouter, not a host core"),
    ),
    (
        Language::Kotlin,
        "host Mesh core over `zenoh_inbox`",
        Why::NotYet("the Kotlin core has no Zenoh client adapter (SCE_MESH.md §mesh-20.4)"),
    ),
    (
        Language::Go,
        "host Mesh core over `zenoh_inbox`",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::Python,
        "host Mesh core over `zenoh_inbox`",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::C11,
        "host Mesh core over `zenoh_inbox`",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    // docs/adr/0107, D2: the `https` binding lands on the Rust host core first;
    // C++ carries its client as an arm of the generated router.
    (
        Language::Cpp,
        "host Mesh core over `https`",
        Why::Design("C++ routes Mesh through its generated TransportRouter, not a host core"),
    ),
    (
        Language::Kotlin,
        "host Mesh core over `https`",
        Why::NotYet("the Kotlin core gains the https client in a later step of docs/adr/0107"),
    ),
    (
        Language::Swift,
        "host Mesh core over `https`",
        Why::NotYet("the Swift core gains the https client in a later step of docs/adr/0107"),
    ),
    (
        Language::Go,
        "host Mesh core over `https`",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::Python,
        "host Mesh core over `https`",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    (
        Language::C11,
        "host Mesh core over `https`",
        Why::NotYet("no host Mesh core for this backend; the E5 extension opened Rust and Kotlin"),
    ),
    // The interface of a seam (docs/adr/0170, D2 and the amendment of its order
    // step 2, item 9): generated for the languages of the checkers that prove a
    // seam's body, and read, checked and refused by name everywhere else.
    (Language::Cpp, "forge kind `seam`", Why::Design(SEAM_LANES)),
    (Language::Kotlin, "forge kind `seam`", Why::Design(SEAM_LANES)),
    (Language::Go, "forge kind `seam`", Why::Design(SEAM_LANES)),
    (Language::Python, "forge kind `seam`", Why::Design(SEAM_LANES)),
    (Language::Swift, "forge kind `seam`", Why::Design(SEAM_LANES)),
    // A view (docs/adr/0151, D11): lowered by the lane of `VIEW_BACKENDS`.
    (Language::C11, "forge kind `view`", Why::Design(VIEW_LANE)),
    (Language::Cpp, "forge kind `view`", Why::Design(VIEW_LANE)),
    (Language::Go, "forge kind `view`", Why::Design(VIEW_LANE)),
    (Language::Kotlin, "forge kind `view`", Why::Design(VIEW_LANE)),
    (Language::Python, "forge kind `view`", Why::Design(VIEW_LANE)),
    (Language::Swift, "forge kind `view`", Why::Design(VIEW_LANE)),
    // The texts of a message set (docs/adr/0158, D8): written by the lane of `TEXT_LANE`.
    (Language::C11, "forge kind `message-catalog`", Why::Design(TEXT_LANE)),
    (Language::Cpp, "forge kind `message-catalog`", Why::Design(TEXT_LANE)),
    (Language::Go, "forge kind `message-catalog`", Why::Design(TEXT_LANE)),
    (Language::Kotlin, "forge kind `message-catalog`", Why::Design(TEXT_LANE)),
    (Language::Python, "forge kind `message-catalog`", Why::Design(TEXT_LANE)),
    (Language::Swift, "forge kind `message-catalog`", Why::Design(TEXT_LANE)),
    // The store binding (docs/adr/0182): the Rust host core's alone.
    (Language::C11, "host Mesh core over `store`", Why::Design(STORE_CORE)),
    (Language::Cpp, "host Mesh core over `store`", Why::Design(STORE_CORE)),
    (Language::Go, "host Mesh core over `store`", Why::Design(STORE_CORE)),
    (Language::Kotlin, "host Mesh core over `store`", Why::Design(STORE_CORE)),
    (Language::Python, "host Mesh core over `store`", Why::Design(STORE_CORE)),
    (Language::Swift, "host Mesh core over `store`", Why::Design(STORE_CORE)),
    // The HTTP API binding (docs/adr/0238, step 8): the Rust host core's alone.
    (Language::C11, "host Mesh core over `http_api`", Why::Design(HTTP_API_CORE)),
    (Language::Cpp, "host Mesh core over `http_api`", Why::Design(HTTP_API_CORE)),
    (Language::Go, "host Mesh core over `http_api`", Why::Design(HTTP_API_CORE)),
    (Language::Kotlin, "host Mesh core over `http_api`", Why::Design(HTTP_API_CORE)),
    (Language::Python, "host Mesh core over `http_api`", Why::Design(HTTP_API_CORE)),
    (Language::Swift, "host Mesh core over `http_api`", Why::Design(HTTP_API_CORE)),
    // Swift, which is decided at every site that decides per backend and writes a
    // statechart in part. Every entry below closes as its emitter grows, and the
    // stale check removes it then; the list is what is left of the backend.
    //
    // The CLI routes that write files serve the backends that write something.
    // The kind matrix.
    (Language::Swift, "forge kind `statechart`", Why::NotYet(SWIFT_NO_EMITTER)),
    (Language::Swift, "forge kind `transform`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `lookup`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `condition`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `procedure`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `validator`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `filter`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `interpolation`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `timer`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `observer`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `algorithm`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `bounded-collection`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `enum`", Why::NotYet(SWIFT_NO_FORGE)),
    (Language::Swift, "forge kind `event-schema`", Why::NotYet(SWIFT_NO_FORGE)),
    (
        Language::Swift,
        "forge kind `queue`",
        Why::NotYet("a queue needs the 64-bit compare-and-swap rows and a ThreadSanitizer lane, which are built after the other kinds"),
    ),
    (
        Language::Swift,
        "forge kind `broadcast-log`",
        Why::NotYet("Swift writes the broadcast log in part (`codegen_matrix::ships_in_part`): over the elements its codec lowers, a frame of fixed-width integers, on the 64-bit row; an element of any other codec shape and a target with no 64-bit atomic are refused by name"),
    ),
    // What the emitters carry, once they exist.
    (Language::Swift, "sce-static data model", Why::NotYet(SWIFT_STATIC_IN_PART)),
    // The script engine. Swift lowers a guard and a `<data>` initialiser to Lua (so it is entered
    // beside the other lowering backends above, as Design); the gate that reads the lowered
    // artifact is not built for it yet.
    (
        Language::Swift,
        "artifact for the ecmascript engine",
        Why::Design("it lowers ECMAScript to Lua at build time, and the Lua is the only artifact"),
    ),
    // The gates, which run what an emitter writes.
];

/// Every capability a registry names and no backend holds, with the reason:
/// the other hand-written table, checked both ways against the derived rows.
const HELD_BY_NONE: &[(&str, &str)] = &[
    (
        "forge kind `inductive`",
        "an inductive document is read and checked on every backend, and none lowers one yet \
         (`codegen_matrix::INDUCTIVE_BACKENDS`, docs/adr/0164, D13)",
    ),
    ("host Mesh core over `local`", ROUTER_TRANSPORT),
    ("host Mesh core over `shm`", ROUTER_TRANSPORT),
    ("host Mesh core over `someip`", ROUTER_TRANSPORT),
    ("host Mesh core over `zenoh_keyexpr`", ROUTER_TRANSPORT),
    ("host Mesh core over `custom_tcp`", ROUTER_TRANSPORT),
    ("host Mesh core over `dds`", ROUTER_TRANSPORT),
    ("host Mesh core over `can`", ROUTER_TRANSPORT),
];

/// A transport only the C++ router serves (`mesh::transport::host_core_languages`).
const ROUTER_TRANSPORT: &str =
    "the generated C++ TransportRouter serves this transport, and no host core carries it";

/// Swift writes a statechart in part, so what reads a whole one does not exist for it.
const SWIFT_NO_EMITTER: &str =
    "Swift writes a statechart in part, a datamodel null one, a sce-static one or an ecmascript \
     one, and refuses by name what it does not lower yet \
     (`generator::reject_swift_unsupported_features`); its W3C suite is written by `generate-w3c` \
     for the `simple` harness and held by the `w3c-swift` gate, its integration fixtures are \
     written by the `swift-integration` tree for the stems it lowers, and the whole statechart is \
     built after them";

/// Swift lowers a sce-static machine in part and refuses the rest by name
/// (`generator::lowers_static_datamodel_in_part`).
const SWIFT_STATIC_IN_PART: &str =
    "Swift lowers the variables, payloads, enums, records, lists, optionals, sends to its own \
     queues, its parent, the children it invoked, a URL, a Mesh peer and a host-served \
     processor, child sessions (each given the Mesh router its parent chose), host-run invokes, \
     Mesh requests and host actions of a sce-static machine; a BasicHTTP send with a body or an \
     event an expression computes, an invoke of a Mesh peer's session, an invoke whose child a \
     contentexpr computes, a child that states a duty or runs a script engine, and an invoke \
     with an idlocation or a finalize are refused by name";

/// A seam's interface is generated for two lanes alone (`codegen_matrix::SEAM_BACKENDS`).
const SEAM_LANES: &str =
    "the interface of a seam is generated for Rust and C11, the languages of the checkers that \
     prove its bodies (Kani, CBMC); every other backend reads and checks a seam and refuses to \
     generate it by name (docs/adr/0170, D2)";

/// A view is lowered by one lane alone (`codegen_matrix::VIEW_BACKENDS`).
const VIEW_LANE: &str =
    "a view is lowered by the Rust lane alone, with the operators of its forge runtime; every \
     other backend, and the Interpreter, reads and checks a view and refuses it by name \
     (view/backend-unsupported, docs/adr/0151, D11)";

/// A message is written as text by one lane alone (docs/adr/0158, D8).
const TEXT_LANE: &str =
    "a person reads a message where the Rust lane shows it, native or wasm32, so Rust alone writes \
     the texts of a message set from its catalogs; every other backend reads and checks a catalog \
     and refuses to generate it by name, and raises the message as any other value \
     (docs/adr/0158, D8)";

/// The store binding is carried by one host core (`mesh::transport::host_core_languages`).
const STORE_CORE: &str =
    "the store binding is carried by the Rust host core, the one core that keeps a keyed pool; \
     every other backend refuses it as mesh/codegen-unsupported-transport (docs/adr/0182)";

/// The HTTP API binding is carried by one host core (`mesh::transport::host_core_languages`).
const HTTP_API_CORE: &str =
    "the HTTP API binding is a server's, and the Rust host core is the one a server is generated \
     on: a request is a run of a keyed pool, answered once the write of it is durable; every other \
     backend refuses the binding as mesh/codegen-unsupported-transport (docs/adr/0238, step 8)";

/// Swift writes the Forge kinds in part (`codegen_matrix::ships_in_part`).
const SWIFT_NO_FORGE: &str =
    "Swift writes each Forge kind in part and refuses the rest of it by name (`has no Swift lowering \
     yet`, from the kind's own `*_unlowered` check); a kind leaves this list when it has no refusal \
     left and `ships_in_part` no longer names it";

/// What the comparison found: gaps with no entry, and entries whose gap is
/// not there.
#[derive(Debug, Default, PartialEq, Eq)]
struct Verdict {
    undeclared: Vec<String>,
    stale: Vec<String>,
}

fn judge(facts: &[Fact], accepted: &[(Language, &str, Why)]) -> Verdict {
    let mut verdict = Verdict::default();
    let standing: BTreeMap<(String, &str), &Holding> = facts
        .iter()
        .flat_map(|f| {
            f.holdings
                .iter()
                .map(move |(l, h)| ((f.name.clone(), l.canonical_name()), h))
        })
        .collect();
    let declared: BTreeSet<(String, &str)> = accepted
        .iter()
        .map(|(l, name, _)| (name.to_string(), l.canonical_name()))
        .collect();
    for ((name, backend), holding) in &standing {
        if **holding == Holding::Lacks && !declared.contains(&(name.clone(), *backend)) {
            verdict.undeclared.push(format!("{backend} lacks {name}"));
        }
    }
    for (l, name, why) in accepted {
        let key = (name.to_string(), l.canonical_name());
        match standing.get(&key) {
            Some(Holding::Lacks) => {}
            Some(other) => verdict.stale.push(format!(
                "{} is recorded as lacking {name} ({why:?}) but it is {other:?}",
                l.canonical_name()
            )),
            None => verdict.stale.push(format!(
                "{} is recorded as lacking {name} ({why:?}), which is not a capability any \
                 registry derives",
                l.canonical_name()
            )),
        }
    }
    verdict
}

/// The comparison refuses a gap with no entry and an entry with no gap, and
/// passes an entry that matches: without this the two checks below could pass
/// by comparing nothing.
#[test]
fn the_comparison_refuses_an_undeclared_gap_and_a_stale_entry() {
    let facts = vec![
        fact("a", |l| holds_if(l != Language::Go)),
        fact("b", |l| holds_if(l != Language::Python)),
        fact("c", |_| Holding::Holds),
    ];
    let accepted = [
        (Language::Go, "a", Why::NotYet("x")),
        (Language::Rust, "c", Why::NotYet("y")),
        (Language::Kotlin, "d", Why::Design("z")),
    ];
    let verdict = judge(&facts, &accepted);
    assert_eq!(verdict.undeclared, ["python lacks b"]);
    assert_eq!(verdict.stale.len(), 2, "{verdict:#?}");
    assert!(verdict.stale[0].starts_with("rust is recorded as lacking c"));
    assert!(verdict.stale[1].contains("not a capability any registry derives"));
}

/// Every capability a backend lacks is one `ACCEPTED` records, with a reason.
#[test]
fn every_capability_a_backend_lacks_is_recorded_with_its_reason() {
    let (facts, _) = by_holder(derived_facts());
    assert!(
        facts.len() >= MIN_FACTS,
        "only {} capabilities were derived, so a registry has stopped being read",
        facts.len()
    );
    let verdict = judge(&facts, ACCEPTED);
    assert!(
        verdict.undeclared.is_empty(),
        "{} capability gap(s) are not recorded. Either the backend should have it (build it), or \
         the difference is accepted: add an entry to ACCEPTED saying why, as Design when the \
         design gives the backend another way on purpose and NotYet when it is simply not built:\n  {}",
        verdict.undeclared.len(),
        verdict.undeclared.join("\n  ")
    );
}

/// Every entry says why: an accepted difference with no reason is one nobody
/// can judge when the backend is revisited.
#[test]
fn every_recorded_gap_says_why() {
    for (language, name, why) in ACCEPTED {
        let (Why::Design(reason) | Why::NotYet(reason)) = why;
        assert!(
            reason.split_whitespace().count() >= 4,
            "{} lacking {name} carries no reason a reader can act on: {reason:?}",
            language.canonical_name()
        );
    }
}

/// No entry in `ACCEPTED` outlives its gap.
#[test]
fn no_recorded_gap_has_closed() {
    let (facts, _) = by_holder(derived_facts());
    let verdict = judge(&facts, ACCEPTED);
    assert!(
        verdict.stale.is_empty(),
        "{} entr(y/ies) in ACCEPTED no longer describe the tree. A NotYet entry whose backend \
         gained the capability is removed, which is the point of it; any other is corrected:\n  {}",
        verdict.stale.len(),
        verdict.stale.join("\n  ")
    );
}

/// Every capability a registry names and no backend holds is one `HELD_BY_NONE`
/// records, with a reason, and each it records is one no backend holds. A
/// reading that finds no backend where every backend holds the capability is
/// seen here and nowhere else.
#[test]
fn every_capability_no_backend_holds_is_recorded_with_its_reason() {
    let (_, unheld) = by_holder(derived_facts());
    let found: BTreeSet<&str> = unheld.iter().map(|f| f.name.as_str()).collect();
    let recorded: BTreeSet<&str> = HELD_BY_NONE.iter().map(|(name, _)| *name).collect();
    let unrecorded: Vec<&&str> = found.difference(&recorded).collect();
    assert!(
        unrecorded.is_empty(),
        "no backend holds {unrecorded:?}. Either the reading of the registry that decides it \
         finds no backend any more (mend the reading), or none is meant to hold it yet: add an \
         entry to HELD_BY_NONE saying why"
    );
    let gained: Vec<&&str> = recorded.difference(&found).collect();
    assert!(
        gained.is_empty(),
        "HELD_BY_NONE records {gained:?}, which a backend holds or no registry derives: remove \
         each, and record in ACCEPTED the backends that lack it"
    );
    for (name, why) in HELD_BY_NONE {
        assert!(
            why.split_whitespace().count() >= 4,
            "{name} is held by no backend for no reason a reader can act on: {why:?}"
        );
    }
}
