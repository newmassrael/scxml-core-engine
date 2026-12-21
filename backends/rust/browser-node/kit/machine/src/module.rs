// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The kit's page module: what an application's module is (docs/adr/0117, D11), the browser
//! node's classes and the constructor of the one machine its page hosts.

use sce_rust_browser_node::{host, Machine};
use wasm_bindgen::prelude::*;

use crate::machines::generated::kit_page_sm::KitPagePolicy;
use crate::peers::VIEWER;

/// The machine of `kit_page.scxml` the node hosts, an instance of [`VIEWER`]: made with the
/// node's `settings` (JSON), its ids drawn from `seed` (32 random bytes), started at the page's
/// `now_ms` (`Date.now()`). Refused, as a JavaScript `Error` that says why, as
/// `sce_rust_mesh::page::Page::start` refuses it.
#[wasm_bindgen(js_name = kitMachine)]
pub fn kit_machine(settings: &str, seed: &[u8], now_ms: f64) -> Result<Machine, JsError> {
    host::<KitPagePolicy>(
        &VIEWER,
        settings,
        seed,
        now_ms,
        |slot, session_id, incarnation| {
            KitPagePolicy::new_with_identity_in_place(slot, session_id, incarnation)
                .map_err(|refusal| refusal.to_string())
        },
        |_| {},
    )
}
