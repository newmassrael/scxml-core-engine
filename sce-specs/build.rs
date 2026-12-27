// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// build.rs for the specs crate: the machines that hold the rules of its records
// (a generation request, ADR 0016; an import proposal, ADR 0037) are the tree
// `specs` (tools/codegen/trees/specs.toml), a build output (docs/adr/0097)
// written into OUT_DIR by its declared actions, through this machine's action
// cache. Each record's module under src/ includes the declaration of its own
// machine, which this script writes from what was placed.
//
// This script is the generator of each action it runs
// (`sce_gen_commands::action::build_script`), and it names to Cargo every file a
// generation read, so a document of machines/ or a template changed reruns it.

use sce_gen_commands::action::build_script::{
    materialize_trees, serve_generator_runs, write_module_declarations,
};

/// Each file of declarations a module of the crate includes, and the
/// directory, under the checkout's root, whose placed machine it declares.
const DECLARATIONS: &[(&str, &str)] = &[
    ("request_life.rs", "sce-specs/src/request_life/generated"),
    ("import_life.rs", "sce-specs/src/import_life/generated"),
];

fn main() {
    // First: a run of this process as the generator of an action is that
    // action and nothing else.
    serve_generator_runs();
    let trees = materialize_trees(&["specs"])
        .unwrap_or_else(|e| panic!("the machines of sce-specs are not written: {e}"));
    for (file, dir) in DECLARATIONS {
        let modules = trees.modules_in(dir);
        assert!(
            !modules.is_empty(),
            "the tree placed no machine in {dir}, which {file} declares"
        );
        write_module_declarations(file, &modules)
            .unwrap_or_else(|e| panic!("the declaration of {dir} is not written: {e}"));
    }
}
