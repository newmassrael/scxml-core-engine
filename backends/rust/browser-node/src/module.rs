// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The classes the page's script holds through wasm-bindgen: `Client`, [`BrowserClient`];
//! `Transfer`, [`BrowserTransfer`], which `Client` makes; and `Machine`, a [`PageMachine`] of any
//! document.

use core::mem::MaybeUninit;
use std::sync::Once;

use sce_rust_mesh::https::browser::{numbered, BrowserClient, BrowserError, BrowserTransfer};
use sce_rust_mesh::page::{Page, PageError, PageMachine};
use sce_rust_mesh::peers::Machine as PeerTable;
use sce_rust_runtime::saved_state::PersistentPolicy;
use sce_rust_runtime::Engine;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn error(message: &str);
}

/// A panic on this target prints nowhere unless something writes it, and stops the module: its
/// message is the whole of why, so it goes to the page's console.
fn report_panics() {
    static HOOK: Once = Once::new();
    HOOK.call_once(|| std::panic::set_hook(Box::new(|info| error(&info.to_string()))));
}

fn refused(why: BrowserError) -> JsError {
    JsError::new(&why.to_string())
}

/// The client core of a browser node. Each method gives it one input and answers the effects of
/// the step as JSON (`sce_rust_mesh::https::browser`).
#[wasm_bindgen]
pub struct Client {
    inner: BrowserClient,
}

#[wasm_bindgen]
impl Client {
    /// A client with `settings` (JSON) whose backoffs are spread from `seed` (32 random bytes).
    #[wasm_bindgen(constructor)]
    pub fn new(settings: &str, seed: &[u8]) -> Result<Client, JsError> {
        report_panics();
        BrowserClient::start(settings, seed)
            .map(|inner| Client { inner })
            .map_err(refused)
    }

    /// `envelope` with the number `number` the page's store gave it within the incarnation it
    /// holds (docs/formal/BrowserNode.tla, `PAccept`), or `undefined` for one of a pattern the
    /// binding does not number. A number that is not a whole number from 1 to 2^53 - 1 is
    /// refused, as is what is no envelope.
    pub fn numbered(envelope: &[u8], number: f64) -> Result<Option<Vec<u8>>, JsError> {
        const MAX_SAFE: f64 = 9_007_199_254_740_991.0;
        if !(1.0..=MAX_SAFE).contains(&number) || number.fract() != 0.0 {
            return Err(refused(BrowserError::Input(format!(
                "the number {number} is not a whole number from 1 to 2^53 - 1"
            ))));
        }
        // The check above holds the number to what a u64 holds exactly.
        numbered(envelope, number as u64).map_err(refused)
    }

    /// An upload, whose bytes are counted first (docs/adr/0153, D6).
    pub fn uploading() -> Transfer {
        Transfer::of(BrowserTransfer::upload())
    }

    /// A download of the blob `reference` (JSON) names.
    pub fn downloading(reference: &str) -> Result<Transfer, JsError> {
        BrowserTransfer::download(reference)
            .map(Transfer::of)
            .map_err(refused)
    }

    /// The end of the node's hold of `handle`.
    pub fn releasing(handle: &str) -> Transfer {
        Transfer::of(BrowserTransfer::release(handle))
    }

    /// The last value of the freshness step the server gave, for a transfer to sign; `undefined`
    /// for none.
    pub fn fresh(&self) -> Option<String> {
        self.inner.fresh()
    }

    /// The `keyid` the node's requests are signed under.
    #[wasm_bindgen(js_name = keyId)]
    pub fn key_id(&self) -> String {
        self.inner.key_id()
    }

    pub fn started(&mut self) -> String {
        self.inner.started()
    }

    pub fn transmitted(&mut self, envelope: &[u8]) -> String {
        self.inner.transmitted(envelope)
    }

    pub fn drawn(&mut self, lane: &str, random: &[u8], moment_ms: f64) -> Result<String, JsError> {
        self.inner.drawn(lane, random, moment_ms).map_err(refused)
    }

    pub fn signed(&mut self, lane: &str, signature: &[u8]) -> Result<String, JsError> {
        self.inner.signed(lane, signature).map_err(refused)
    }

    pub fn answered(
        &mut self,
        lane: &str,
        status: u16,
        headers: &str,
        body: &[u8],
    ) -> Result<String, JsError> {
        self.inner
            .answered(lane, status, headers, body)
            .map_err(refused)
    }

    pub fn failed(&mut self, lane: &str, kind: &str, words: &str) -> Result<String, JsError> {
        self.inner.failed(lane, kind, words).map_err(refused)
    }

    pub fn woken(&mut self, lane: &str) -> Result<String, JsError> {
        self.inner.woken(lane).map_err(refused)
    }

    pub fn kept(&mut self, lane: &str, kept: &str) -> Result<String, JsError> {
        self.inner.kept(lane, kept).map_err(refused)
    }

    /// Ask for an offer a proof of a person is made for, by the join of `nonce` (docs/adr/0117, the
    /// amendment of 2026-12-27).
    #[wasm_bindgen(js_name = signIn)]
    pub fn sign_in(&mut self, nonce: &str, fresh: bool) -> Result<String, JsError> {
        self.inner.sign_in(nonce, fresh).map_err(refused)
    }

    /// Give the proof made for the offer of `incarnation`.
    pub fn prove(
        &mut self,
        incarnation: &str,
        proof: &[u8],
        moment_ms: f64,
    ) -> Result<String, JsError> {
        self.inner
            .prove(incarnation, proof, moment_ms)
            .map_err(refused)
    }

    /// The person's time is over by the page's clock.
    pub fn lapsed(&mut self) -> String {
        self.inner.lapsed()
    }

    /// Give up `incarnations`, which the page's store let go of, at the server.
    pub fn leave(&mut self, incarnations: &str) -> Result<String, JsError> {
        self.inner.leave(incarnations).map_err(refused)
    }

    pub fn subscribe(
        &mut self,
        value: &str,
        session_key: Option<String>,
        ends: bool,
    ) -> Result<String, JsError> {
        self.inner
            .subscribe(value, session_key, ends)
            .map_err(refused)
    }

    pub fn received(&self) -> String {
        self.inner.received()
    }

    pub fn held(&mut self, received: &str) -> Result<String, JsError> {
        self.inner.held(received).map_err(refused)
    }

    pub fn stop(&mut self) -> String {
        self.inner.stop()
    }

    pub fn stopped(&self) -> bool {
        self.inner.stopped()
    }
}

/// One transfer of a blob, which any page of the node makes, whether or not it speaks for it
/// (docs/adr/0153, D6). Each method but `counted` and `at` answers what the page is asked next, or what
/// the transfer came to, as JSON (`sce_rust_mesh::https::browser::BrowserTransfer`).
#[wasm_bindgen]
pub struct Transfer {
    inner: BrowserTransfer,
}

impl Transfer {
    fn of(inner: BrowserTransfer) -> Self {
        report_panics();
        Transfer { inner }
    }
}

#[wasm_bindgen]
impl Transfer {
    /// Count `bytes`, the next of those to upload.
    pub fn counted(&mut self, bytes: &[u8]) {
        self.inner.counted(bytes);
    }

    /// How many bytes of a download are taken. A blob has at most 2^30, which a number holds.
    pub fn at(&self) -> f64 {
        self.inner.at() as f64
    }

    pub fn begin(&mut self, settings: &str, fresh: Option<String>) -> Result<String, JsError> {
        self.inner.begin(settings, fresh).map_err(refused)
    }

    pub fn drawn(&mut self, random: &[u8], moment_ms: f64) -> Result<String, JsError> {
        self.inner.drawn(random, moment_ms).map_err(refused)
    }

    pub fn signed(&mut self, signature: &[u8]) -> Result<String, JsError> {
        self.inner.signed(signature).map_err(refused)
    }

    pub fn answered(&mut self, status: u16, headers: &str) -> Result<String, JsError> {
        self.inner.answered(status, headers).map_err(refused)
    }

    pub fn take(&mut self, bytes: &[u8]) -> Result<String, JsError> {
        self.inner.take(bytes).map_err(refused)
    }

    pub fn ended(&mut self) -> Result<String, JsError> {
        self.inner.ended().map_err(refused)
    }
}

fn page_refused(why: PageError) -> JsError {
    JsError::new(&why.to_string())
}

/// The wall clock's reading the page gave, in milliseconds since the Unix epoch: `Date.now()`,
/// a whole number. One below zero, or none, reads as the epoch.
fn wall_ms(now_ms: f64) -> u64 {
    if now_ms.is_finite() && now_ms > 0.0 {
        // A float cast to an integer saturates: a reading past u64 is u64's last.
        now_ms as u64
    } else {
        0
    }
}

/// The machine a page's node hosts (docs/adr/0117, D11), of the document its application's module
/// made it of ([`host`]). Each method gives it one input and answers the effects of the step as
/// JSON (`sce_rust_mesh::page`).
#[wasm_bindgen]
pub struct Machine {
    inner: Box<dyn PageMachine>,
}

/// The machine of `P`'s document, for an application's module to export: bound as `table`, the
/// peer table of its deployment, binds it, built around the policy `build` writes under the session
/// id and the incarnation it is given and served by the operations `register` registers, with the node's `settings`
/// (JSON), its ids drawn from `seed` (32 random bytes) and started at the page's `now_ms`
/// (`Date.now()`). Refused, as a JavaScript `Error` that says why, as `Page::start` refuses it.
pub fn host<P: PersistentPolicy + 'static>(
    table: &'static PeerTable,
    settings: &str,
    seed: &[u8],
    now_ms: f64,
    build: impl for<'s> FnOnce(
        &'s mut MaybeUninit<P>,
        &str,
        sce_rust_runtime::helpers::session_id::Incarnation,
    ) -> Result<&'s mut P, String>,
    register: impl FnOnce(&mut Engine<P>),
) -> Result<Machine, JsError> {
    report_panics();
    let seed: [u8; 32] = seed
        .try_into()
        .map_err(|_| JsError::new("the seed is not 32 bytes"))?;
    Page::start(table, settings, seed, build, register, wall_ms(now_ms))
        .map(|page| Machine {
            inner: Box::new(page),
        })
        .map_err(page_refused)
}

#[wasm_bindgen]
impl Machine {
    /// Raise the event `name` with `data`, its JSON text, as the page's surface hands it.
    pub fn raise(&mut self, name: &str, data: &str, now_ms: f64) -> String {
        self.inner.raise(name, data, wall_ms(now_ms))
    }

    /// What the node told, `tell`, an object of the JSON its client core tells.
    pub fn told(&mut self, tell: &str, now_ms: f64) -> Result<String, JsError> {
        self.inner.told(tell, wall_ms(now_ms)).map_err(page_refused)
    }

    /// The page's timer came due, or the machine was just made.
    pub fn woken(&mut self, now_ms: f64) -> String {
        self.inner.woken(wall_ms(now_ms))
    }

    /// What the machine publishes now, as the surface's `Snapshot` reads it.
    pub fn snapshot(&self) -> String {
        self.inner.snapshot()
    }
}
