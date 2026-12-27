// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// build.rs for the Mesh core of Rust hosts: the tree `mesh-rust`
// (tools/codegen/trees/mesh-rust.toml) is a build output (docs/adr/0097),
// written into OUT_DIR by its declared actions, through this machine's action
// cache, and declared as modules from what was placed:
//
//   - `generated`: the standard Mesh documents (`sce:std/mesh`), the modules
//     of src/lib.rs's `generated`;
//   - `generated_rate`: the standard rate limiter (`sce:std/rate`), those of
//     its `generated_rate`;
//   - `peers`: the loopback server's peer table, the module
//     examples/wss_peer.rs builds its router from.
//
// This script is the generator of each action it runs
// (`sce_gen_commands::action::build_script`), and it names to Cargo every file a
// generation read, so a standard document or a template changed reruns it. It
// runs on the host, so a build for a browser or a device takes it as any other.

use sce_gen_commands::action::build_script::{
    materialize_trees, serve_generator_runs, write_module_declarations,
};

/// Each file of declarations the crate includes, and the directory, under the
/// checkout's root, whose placed modules it declares.
const DECLARATIONS: &[(&str, &str)] = &[
    ("generated.rs", "backends/rust/mesh/src/generated"),
    ("generated_rate.rs", "backends/rust/mesh/src/generated_rate"),
    ("peers.rs", "backends/rust/mesh/examples/generated"),
];

fn main() {
    // First: a run of this process as the generator of an action is that
    // action and nothing else.
    serve_generator_runs();
    let trees = materialize_trees(&["mesh-rust"])
        .unwrap_or_else(|e| panic!("the standard Mesh documents are not written: {e}"));
    for (file, dir) in DECLARATIONS {
        let modules = trees.modules_in(dir);
        assert!(
            !modules.is_empty(),
            "the tree placed no module in {dir}, which {file} declares"
        );
        write_module_declarations(file, &modules)
            .unwrap_or_else(|e| panic!("the declarations of {dir} are not written: {e}"));
    }
}
