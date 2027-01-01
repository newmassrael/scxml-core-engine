// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The named bounds of the records a host judges a request and its answer by
//! (docs/SCE_HOST_FEATURES.md, sections 5, 10 to 12 and 18; docs/adr/0109,
//! D17; docs/adr/0150, D1), and of what a network transport reads of a response.
//!
//! Each is a bound the library's records name (`bytes[cose_payload=4096]`),
//! which a build moves with `sce-codegen --limit name=N`. The machine a build
//! writes declares each bound it names as a constant of the number the build
//! resolved it to (`<Machine>Limits::COSE_PAYLOAD`; docs/SCE_ACCEPTED_SUBSET.md,
//! "A bound is read by its name"); a host is given those numbers
//! ([`crate::ReferenceHost::set_named_bounds`]), so the request it accepts and
//! the answer it gives are the ones the machine's records hold. A host given
//! none holds the library's numbers ([`NamedBounds::LIBRARY`]), the bounds of
//! a build given no limit.

/// The numbers of the named bounds a host serves its operations at, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NamedBounds {
    /// `cose_payload`: what `sce-host-cose-sign1` signs and
    /// `sce-host-cose-verify1` answers.
    pub cose_payload: usize,
    /// `cose_signed`: the object `sce-host-cose-sign1` makes and
    /// `sce-host-cose-verify1` reads.
    pub cose_signed: usize,
    /// `cose_plaintext`: what `sce-host-cose-encrypt0` seals and
    /// `sce-host-cose-decrypt0` answers.
    pub cose_plaintext: usize,
    /// `cose_sealed`: the object `sce-host-cose-encrypt0` makes and
    /// `sce-host-cose-decrypt0` reads.
    pub cose_sealed: usize,
    /// `mac_message`: the message `sce-host-mac` tags and
    /// `sce-host-mac-verify` verifies.
    pub mac_message: usize,
    /// `random_bytes`: the most bytes `sce-host-random-bytes` draws.
    pub random_bytes: usize,
    /// `journal_page`: the most entries `sce-host-journal-read` answers in a
    /// page (docs/adr/0114, D5).
    pub journal_page: usize,
    /// `journal_page_bytes`: the most bytes the deterministic CBOR of a page
    /// `sce-host-journal-read` answers holds.
    pub journal_page_bytes: usize,
    /// `journal_origin`: the most bytes the origin id of an entry of a page
    /// `sce-host-journal-read` answers holds (docs/adr/0114, D6, amended
    /// 2026-12-02).
    pub journal_origin: usize,
    /// `http_url`: the URL `sce-host-http-fetch` sends its request to
    /// (docs/adr/0150, D1).
    pub http_url: usize,
    /// `http_request_headers`: the header lines of its request.
    pub http_request_headers: usize,
    /// `http_request_body`: the body of its request.
    pub http_request_body: usize,
    /// `http_response_headers`: the header lines of the answer it gives.
    pub http_response_headers: usize,
    /// `http_response_body`: the body of the answer it gives, which is the
    /// most of a body a network transport reads into a record.
    pub http_response_body: usize,
    /// `http_response_head`: the most of a response's head, its status line
    /// and every field with its framing, a network transport reads. No record
    /// names it; the build holds `http_response_headers` to at most it, since
    /// the answer's header lines are made from the head (docs/adr/0150, D1).
    pub http_response_head: usize,
    /// `http_stream_body`: the most bytes of a response's body
    /// `sce-host-http-exchange` streams into a blob (docs/adr/0150, D1 and D3).
    pub http_stream_body: usize,
    /// `http_form`: the JSON of the record `sce-host-http-exchange` sends the
    /// fields of as a form (docs/adr/0150, D4).
    pub http_form: usize,
    /// `blob_put`: the bytes `sce-host-blob-put` keeps as a blob (docs/adr/0150,
    /// D2).
    pub blob_put: usize,
    /// `blob_read`: the most bytes of a blob `sce-host-blob-read` answers.
    pub blob_read: usize,
}

impl NamedBounds {
    /// The numbers the library's records write, which a build given no limit
    /// keeps.
    pub const LIBRARY: Self = Self {
        cose_payload: 4096,
        cose_signed: 4352,
        cose_plaintext: 4352,
        cose_sealed: 4480,
        mac_message: 4096,
        random_bytes: 256,
        journal_page: 64,
        journal_page_bytes: 65536,
        journal_origin: 256,
        http_url: 2048,
        http_request_headers: 2048,
        http_request_body: 16384,
        http_response_headers: 4096,
        http_response_body: 16384,
        http_response_head: 65536,
        http_stream_body: 67_108_864,
        http_form: 16384,
        blob_put: 16384,
        blob_read: 16384,
    };
}

impl Default for NamedBounds {
    fn default() -> Self {
        Self::LIBRARY
    }
}
