// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// build.rs for the scenario replay: the `datamodel="sce-static"` machines it
// replays are the tree `rust-static-datamodel`
// (tools/codegen/trees/rust-static-datamodel.toml), a build output
// (docs/adr/0097) written into OUT_DIR by its declared actions, through this
// machine's action cache, and mounted by src/integration.rs from the
// declaration this script writes. This crate alone has the tree written: the
// tests of sce-rust-tests, the runner programs of sce-rust-suite-runners and
// the world simulation run the machines compiled here.
//
// This script is the generator of each action it runs
// (`sce_gen_commands::action::build_script`), and it names to Cargo every file a
// generation read, so a fixture or a template changed reruns it.

use sce_gen_commands::action::build_script::{
    materialize_trees, serve_generator_runs, write_module_declarations,
};

/// The directory of the tree, under the checkout's root, whose modules
/// src/integration.rs mounts: `static_datamodel`; `static_datamodel_ap`, the
/// same machines generated for a machine of `platform.class: ap`, which hold
/// their collections on the heap (docs/adr/0086, section 16.3) and which a
/// host on an application processor runs, the world simulation among them; and
/// `static_datamodel_large`, the signing and sealing machine built with its
/// records' bounds moved (docs/adr/0109, D17), and the machine that holds a
/// view with a viewer, built with the `max_viewers` it keeps (docs/adr/0151,
/// D8). Beside them the machines that answer the requests for the pages of a
/// view (docs/adr/0194, D7), each in a module of its own, since they share the
/// names of their records, and `message_text`, the messages of a deployment's
/// catalogs (docs/adr/0158, D5).
const MOUNTED: &str = "backends/rust/scenarios/src/integration";

/// The modules the replay names, each a directory the tree places in
/// [`MOUNTED`].
const MODULES: [&str; 8] = [
    "message_text",
    "readable_by_kind",
    "readable_by_members",
    "readable_by_person",
    "readable_view",
    "static_datamodel",
    "static_datamodel_ap",
    "static_datamodel_large",
];

fn main() {
    // First: a run of this process as the generator of an action is that
    // action and nothing else.
    serve_generator_runs();
    // The level the machines are compiled at, which the stack test reads: it
    // judges the build whose frames hold every temporary (docs/adr/0175, D7).
    let opt_level = std::env::var("OPT_LEVEL")
        .unwrap_or_else(|e| panic!("Cargo names the optimisation level of a build: {e}"));
    println!("cargo:rustc-env=SCE_SCENARIOS_OPT_LEVEL={opt_level}");
    let trees = materialize_trees(&["rust-static-datamodel"])
        .unwrap_or_else(|e| panic!("the machines of sce-rust-scenarios are not written: {e}"));
    let modules = trees.modules_in(MOUNTED);
    for module in MODULES {
        assert!(
            modules.iter().any(|m| m.name == module),
            "the tree placed no {module} module in {MOUNTED}"
        );
    }
    write_module_declarations("static_datamodel.rs", &modules)
        .unwrap_or_else(|e| panic!("the declaration of static_datamodel is not written: {e}"));
}
