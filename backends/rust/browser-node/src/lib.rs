// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The WebAssembly module of a browser node (docs/adr/0117, D2): the HTTPS binding's client
//! core, behind the half of the browser shell that runs in the module
//! (`sce_rust_mesh::https::browser`), exported to the page's script as the class `Client`; one
//! transfer of a blob (docs/adr/0153, D6), exported as the class `Transfer`; and the machine the
//! page hosts, behind the port the node serves it by (`sce_rust_mesh::page`, D11), exported as the
//! class `Machine`.
//!
//! Every method of `Client` is one of `BrowserClient`'s, every method of `Transfer` one of
//! `BrowserTransfer`'s and every method of `Machine` one of `PageMachine`'s, and answers what it does: the effects of the step, as the JSON those modules
//! document. A refusal is thrown as a JavaScript `Error` whose message says why. The page's
//! script that carries the effects out is `js/node.mjs`.
//!
//! A `Machine` is of one document: an application's module is a crate that depends on this one
//! and exports a function that makes its machine with `host`, over the generated machine and
//! the peer table of its deployment.
//!
//! Only the wasm32 build exports anything; on any other target this crate is empty, and the
//! module's halves are built and tested where they are written, in `sce-rust-mesh` under the
//! feature `browser`.

#[cfg(target_arch = "wasm32")]
mod module;

#[cfg(target_arch = "wasm32")]
pub use module::{host, Machine};
