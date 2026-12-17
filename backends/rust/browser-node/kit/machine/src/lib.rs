// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The browser node's kit of the whole chain a page is written against (docs/adr/0117, D11): a
//! page, the surface its document generates, the port its node serves, the node, and a server.
//!
//! * [`machines`]: the machines of `documents/`, generated into OUT_DIR by the build script:
//!   `kit_page`, the machine the page hosts, an instance of the open machine [`peers::VIEWER`],
//!   and `kit_server`, the machine the server serves, [`peers::KIT`].
//! * [`peers`]: the peer table of each side, the deployment's.
//! * On wasm32, the module a page loads: the browser node's classes, and `kitMachine`, which
//!   makes the machine of `kit_page` its node hosts (`sce_rust_browser_node::host`).
//! * On the host, the binary `sce-browser-node-kit-server` (`src/server.rs`): `kit` as a keyed
//!   pool of one session behind the binding's server, which the kit's case of the chain runs
//!   against (`kit/kit.mjs`).

pub mod machines;
pub mod peers;

#[cfg(target_arch = "wasm32")]
mod module;
