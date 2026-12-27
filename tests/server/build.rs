// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// build.rs for the server suite: the machines its in-process scenarios pool and
// the server programs its other scenarios run are the tree `rust-server-suite`
// (tools/codegen/trees/rust-server-suite.toml), a build output (docs/adr/0097)
// written into OUT_DIR by its declared actions, through this machine's action
// cache, and mounted by src/machines.rs and src/servers.rs from the
// declarations this script writes.
//
// This script is the generator of each action it runs
// (`sce_gen_commands::action::build_script`), and it names to Cargo every file a
// generation read, so a document, a deployment or a template changed reruns it.

use sce_gen_commands::action::build_script::{
    materialize_trees, serve_generator_runs, write_module_declarations,
};

/// The directory, under the checkout's root, the tree places the module of the
/// machines in, and the one it places a directory for each server program in.
const MACHINES: &str = "tests/server/src";
const SERVERS: &str = "tests/server/src/servers";

fn main() {
    // First: a run of this process as the generator of an action is that
    // action and nothing else.
    serve_generator_runs();
    let trees = materialize_trees(&["rust-server-suite"])
        .unwrap_or_else(|e| panic!("what sce-server-suite serves is not written: {e}"));
    let machines = trees.modules_in(MACHINES);
    assert!(
        machines.iter().any(|module| module.name == "generated"),
        "the tree placed no generated module in {MACHINES}"
    );
    let servers = trees.modules_in(SERVERS);
    assert!(
        !servers.is_empty(),
        "the tree placed no server program in {SERVERS}"
    );
    for (declaration, modules) in [("generated.rs", &machines), ("servers.rs", &servers)] {
        write_module_declarations(declaration, modules)
            .unwrap_or_else(|e| panic!("the declarations of {declaration} are not written: {e}"));
    }
}
