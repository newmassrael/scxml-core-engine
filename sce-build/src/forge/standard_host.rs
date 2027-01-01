// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The standard host features' invoke types (docs/SCE_HOST_FEATURES.md).
//!
//! A standard host feature is a closed set of host-run `<invoke>` types, each
//! with the request and result records the standard library defines for it
//! (`sce:std/host/...`). This table is where a type and its records are tied
//! together, so a document cannot name the type and bring a record of its own
//! to it: the host that serves the type reads the request the library
//! describes, and a machine that read some other result would be reading what
//! no standard host answers.
//!
//! Three things follow from a type being standard:
//!
//! - **It is served without a declaration.** The host of every lane that
//!   serves the type serves it, so a build needs no `--host-invoker` for it
//!   ([`types_used_by`], read by
//!   [`crate::host_processor_analyzer::declare_host_surfaces`]).
//! - **Its interface is the library's** ([`validate`]): `sce:request` and
//!   `sce:result` are imported from `sce:std/host/...` by name, and an
//!   operation the table says takes no request takes no argument at all.
//! - **It is served on the lanes the table names** ([`refuse_unserved`],
//!   docs/adr/0107, D8): a build for a lane whose reference host does not
//!   serve the type refuses a machine that runs it, naming the lanes that do.
//!   A lane is a backend `-l` names or the Interpreter ([`HostLane`]), whose
//!   build is the document `sce-codegen lower` writes. That every lane serves
//!   every type stays the goal; it is not a precondition of adding one.

use std::path::Path;

use crate::forge::error::{
    ForgeError, GenerateError, Located, NotServed, SourceLocation, ValidationError,
};
use crate::forge::model::{ForgeKind, SceType};
use crate::host_processor_analyzer::HOST_INVOKE_DEADLINE_PARAM;
use crate::language::Language;
use crate::model::{Invoke, SCXMLModel, UnsupportedInvokeInfo};

/// A lane a standard host operation is served on: a row of the table of
/// reference hosts and drivers (docs/SCE_HOST_FEATURES.md, section 8). Each
/// generated backend is one, its machine written by `generate` for the
/// backend `-l` names; the Interpreter is one more, its machine the document
/// `sce-codegen lower` writes and its host the C++ reference host registered
/// on the `StateMachine`. A build for either refuses a machine that runs an
/// operation the lane's reference host does not serve (docs/adr/0107, D8).
///
/// The Interpreter's lane is its own and not the C++ one: the operations the
/// C++ host serves only once the embedding adds a feature to it (the COSE
/// operations, on libsodium) are served on the generated C++ machine, whose
/// driver adds it, and not on the Interpreter, whose driver does not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostLane {
    /// The machine a backend generates.
    Generated(Language),
    /// The document lowered for the Interpreter
    /// (`forge::static_js::lower_file_set`).
    Interpreter,
}

impl HostLane {
    /// Every lane, in the order an entry of the table names its lanes and a
    /// refusal reads them: the backends in the order of [`Language::ALL`],
    /// then the Interpreter.
    pub fn all() -> impl Iterator<Item = HostLane> {
        Language::ALL
            .iter()
            .map(|&language| HostLane::Generated(language))
            .chain(std::iter::once(HostLane::Interpreter))
    }

    /// The name a refusal gives the lane: a backend's wire name, as `-l`
    /// spells it, or `interpreter`.
    pub const fn wire_name(self) -> &'static str {
        match self {
            HostLane::Generated(language) => {
                crate::forge::codegen_matrix::language_wire_name(language)
            }
            HostLane::Interpreter => "interpreter",
        }
    }
}

/// One standard host operation: the `<invoke type>` that names it, the
/// library documents of its records, by their name under `sce:std/host/`
/// without the extension, and the lanes that serve it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StandardHostType {
    /// The `type` of the `<invoke>`.
    pub invoke_type: &'static str,
    /// The request record, or `None` for an operation that takes no argument.
    pub request: Option<&'static str>,
    /// The result record the completion carries.
    pub result: &'static str,
    /// The lanes whose reference host serves the operation
    /// (docs/SCE_HOST_FEATURES.md, section 8), in the order of
    /// [`HostLane::all`]. A build for a lane not listed refuses a machine that
    /// runs the operation ([`refuse_unserved`]). A lane joins the list in the
    /// change that lands its reference host's support for the operation and
    /// its driver's scenarios.
    pub served_by: &'static [HostLane],
    /// Whether the host answers the operation by a key its key ring draws and
    /// keeps (docs/SCE_HOST_FEATURES.md, section 13): one it generates,
    /// derives, imports or retires, one it signs the audit log by, or one it
    /// makes an access token or an idempotency key by. A server gives its
    /// host a key ring over its store for any such operation, since a key
    /// kept in memory ends with the process that drew it, and the next one
    /// would answer the same operation by another.
    pub by_key_ring: bool,
}

/// The lanes whose reference host serves every operation of the clock, the
/// key-value store, notifications, HTTP and generated text
/// (docs/SCE_HOST_FEATURES.md, sections 2 to 6): every lane today, each with
/// the reference host and driver section 8 lists, the Interpreter's included.
/// Written out rather than taken from [`HostLane::all`], so that a backend
/// added to [`Language`] is refused these operations until its reference host
/// serves them: a lane joins this list in the change that lands that host and
/// its scenarios, and in no other change. An operation added later names its
/// own lanes (docs/adr/0107, D8).
///
/// The Interpreter's host serves a model's generation too; the lowering
/// refuses that operation for a reason of its own, that the lowered document
/// carries no answer schema (docs/adr/0087, section 7.1).
pub const EVERY_REFERENCE_HOST: &[HostLane] = &[
    HostLane::Generated(Language::Rust),
    HostLane::Generated(Language::Cpp),
    HostLane::Generated(Language::Kotlin),
    HostLane::Generated(Language::Go),
    HostLane::Generated(Language::Python),
    HostLane::Generated(Language::C11),
    HostLane::Generated(Language::Swift),
    HostLane::Interpreter,
];

/// The lanes whose reference host serves signing and sealing, random bytes,
/// keyed digests, keys, credentials and the audit log (docs/SCE_HOST_FEATURES.md,
/// sections 10 to 15; docs/adr/0107, D7; docs/adr/0109, D0, D3, D5 to D7 and
/// D14): Rust on the RustCrypto crates and C++ on libsodium. Every other lane is a later step,
/// which adds the lane here in the change that lands its host and its driver's
/// replay of the scenario.
pub const COSE_REFERENCE_HOSTS: &[HostLane] = &[
    HostLane::Generated(Language::Rust),
    HostLane::Generated(Language::Cpp),
];

/// The lanes whose reference host serves a password's hash and its
/// verification (docs/SCE_HOST_FEATURES.md, section 17; docs/adr/0183, D1):
/// Rust, the server's host core, on RustCrypto's Argon2id. A password is
/// hashed and verified where the server holds it, so no other lane serves
/// them yet; a lane joins this list in the change that lands its host and the
/// test that holds it, and until then a build for it refuses a machine that
/// asks for either by name.
pub const PASSWORD_REFERENCE_HOSTS: &[HostLane] = &[HostLane::Generated(Language::Rust)];

/// The lanes whose reference host imports a MAC key a document hands it
/// (docs/SCE_HOST_FEATURES.md, section 13; docs/adr/0193, D7): Rust, the
/// server's host core, whose key ring keeps an imported key under the
/// algorithm it names, HMAC-SHA-256 or HMAC-SHA-1. A shared key of a second
/// factor is verified where the server holds it, so no other lane serves the
/// import yet; a lane joins this list in the change that lands its host's
/// import, its HMAC-SHA-1 and the test that holds them, and until then a build
/// for it refuses a machine that imports a key by name.
pub const KEY_IMPORT_REFERENCE_HOSTS: &[HostLane] = &[HostLane::Generated(Language::Rust)];

/// The lanes whose reference host serves an outbound HTTP exchange that is
/// retried under its invocation's key (docs/SCE_HOST_FEATURES.md, section 5;
/// docs/adr/0150, D3, D6 and D7): Rust, the server's host core, whose store
/// keeps the request a repeat sends. `sce-host-http-fetch` keeps its contract on
/// every lane; a lane joins this list in the change that lands its host's
/// exchange, its kept requests and the test that holds them, and until then a
/// build for it refuses a machine that runs an exchange by name.
pub const HTTP_EXCHANGE_REFERENCE_HOSTS: &[HostLane] = &[HostLane::Generated(Language::Rust)];

/// The type of that exchange.
pub const HTTP_EXCHANGE: &str = "sce-host-http-exchange";

/// The type that keeps bytes a machine made as a blob (docs/adr/0150, D2).
pub const BLOB_PUT: &str = "sce-host-blob-put";

/// The field of an exchange's request that has the body of the response streamed into a
/// blob (docs/adr/0150, D3).
pub const RESPONSE_TO_BLOB: &str = "response_to_blob";

/// The directory of the standard library the records live in.
const LIBRARY_DIRECTORY: &str = "sce:std/host/";

/// Every standard host operation. The type names are one spelling in this
/// table, the document that specifies them and the reference hosts, and a
/// test holds this table to the library and the specification. Each names
/// the lanes that serve it: those of sections 2 to 6 every lane
/// ([`EVERY_REFERENCE_HOST`]), signing and sealing, random bytes, keyed
/// digests, keys, credentials and the audit log Rust and C++
/// ([`COSE_REFERENCE_HOSTS`]), a password's hash and verification Rust
/// ([`PASSWORD_REFERENCE_HOSTS`]), a key's import Rust
/// ([`KEY_IMPORT_REFERENCE_HOSTS`]), an outbound HTTP exchange retried under
/// its invocation's key Rust ([`HTTP_EXCHANGE_REFERENCE_HOSTS`]), and the blobs of
/// a session the lanes that hold a reference to one
/// ([`crate::forge::blob_ref::BLOB_LANES`]).
pub const TYPES: &[StandardHostType] = &[
    StandardHostType {
        invoke_type: "sce-host-clock-now",
        request: None,
        result: "clock_now_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-clock-zone",
        request: None,
        result: "clock_zone_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-kv-get",
        request: Some("kv_get_request"),
        result: "kv_get_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-kv-put",
        request: Some("kv_put_request"),
        result: "kv_put_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-kv-put-if",
        request: Some("kv_put_if_request"),
        result: "kv_put_if_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-kv-delete",
        request: Some("kv_delete_request"),
        result: "kv_delete_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-kv-next-key",
        request: Some("kv_next_key_request"),
        result: "kv_next_key_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-notify-permission",
        request: None,
        result: "notify_permission_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-notify-request-permission",
        request: None,
        result: "notify_permission_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-notify-post",
        request: Some("notify_post_request"),
        result: "notify_post_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-notify-cancel",
        request: Some("notify_cancel_request"),
        result: "notify_cancel_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-http-fetch",
        request: Some("http_fetch_request"),
        result: "http_fetch_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: crate::forge::model_answer::MODEL_GENERATE,
        request: Some("model_generate_request"),
        result: "model_generate_result",
        served_by: EVERY_REFERENCE_HOST,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-cose-sign1",
        request: Some("cose_sign1_request"),
        result: "cose_sign1_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-cose-verify1",
        request: Some("cose_verify1_request"),
        result: "cose_verify1_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-cose-encrypt0",
        request: Some("cose_encrypt0_request"),
        result: "cose_encrypt0_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-cose-decrypt0",
        request: Some("cose_decrypt0_request"),
        result: "cose_decrypt0_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-key-derive",
        request: Some("key_derive_request"),
        result: "key_derive_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: true,
    },
    StandardHostType {
        invoke_type: "sce-host-random-bytes",
        request: Some("random_bytes_request"),
        result: "random_bytes_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-mac",
        request: Some("mac_request"),
        result: "mac_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-mac-verify",
        request: Some("mac_verify_request"),
        result: "mac_verify_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-key-generate",
        request: Some("key_generate_request"),
        result: "key_generate_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: true,
    },
    StandardHostType {
        invoke_type: "sce-host-key-public",
        request: Some("key_public_request"),
        result: "key_public_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: true,
    },
    StandardHostType {
        invoke_type: "sce-host-key-retire",
        request: Some("key_retire_request"),
        result: "key_retire_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: true,
    },
    StandardHostType {
        invoke_type: "sce-host-credential-issue",
        request: Some("credential_issue_request"),
        result: "credential_issue_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: true,
    },
    StandardHostType {
        invoke_type: "sce-host-credential-revoke",
        request: Some("credential_revoke_request"),
        result: "credential_revoke_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: crate::forge::audit_entry::AUDIT_APPEND,
        request: Some("audit_append_request"),
        result: "audit_append_result",
        served_by: COSE_REFERENCE_HOSTS,
        by_key_ring: true,
    },
    StandardHostType {
        invoke_type: crate::forge::journal::JOURNAL_READ,
        request: Some("journal_read_request"),
        result: "journal_read_result",
        served_by: crate::forge::journal::JOURNAL_LANES,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-password-hash",
        request: Some("password_hash_request"),
        result: "password_hash_result",
        served_by: PASSWORD_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-password-verify",
        request: Some("password_verify_request"),
        result: "password_verify_result",
        served_by: PASSWORD_REFERENCE_HOSTS,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-key-import",
        request: Some("key_import_request"),
        result: "key_import_result",
        served_by: KEY_IMPORT_REFERENCE_HOSTS,
        by_key_ring: true,
    },
    StandardHostType {
        invoke_type: HTTP_EXCHANGE,
        request: Some("http_exchange_request"),
        result: "http_exchange_result",
        served_by: HTTP_EXCHANGE_REFERENCE_HOSTS,
        by_key_ring: true,
    },
    StandardHostType {
        invoke_type: BLOB_PUT,
        request: Some("blob_put_request"),
        result: "blob_put_result",
        served_by: crate::forge::blob_ref::BLOB_LANES,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-blob-read",
        request: Some("blob_read_request"),
        result: "blob_read_result",
        served_by: crate::forge::blob_ref::BLOB_LANES,
        by_key_ring: false,
    },
    StandardHostType {
        invoke_type: "sce-host-blob-release",
        request: Some("blob_release_request"),
        result: "blob_release_result",
        served_by: crate::forge::blob_ref::BLOB_LANES,
        by_key_ring: false,
    },
];

/// The standard operation `invoke_type` names, if it names one.
pub fn lookup(invoke_type: &str) -> Option<&'static StandardHostType> {
    TYPES.iter().find(|t| t.invoke_type == invoke_type)
}

/// A standard host operation a standard seam states (docs/adr/0170, the
/// amendment of 2026-12-07): the seam's document and the operation that takes
/// the operation's request as its parameters, at the same names, types and
/// bounds, and answers the record of its result in which the text
/// [`ERROR_FIELD`] gives way to the enumeration [`OUTCOME_FIELD`]. The
/// variant `success` is a completion whose `error` is empty; the variant
/// [`REFUSAL_CODE`] is the refusal, `error.execution` with nothing started
/// (docs/SCE_HOST_FEATURES.md, section 1); and every other variant is the
/// failure whose `error` is the variant's name. A formal model reads an
/// invocation of the operation as the call of the seam's operation
/// (docs/adr/0170, the amendment of 2026-12-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StandardSeam {
    /// The `type` of the `<invoke>`, an operation of [`TYPES`].
    pub invoke_type: &'static str,
    /// The seam's document, `sce:std/...`.
    pub seam: &'static str,
    /// The seam's operation.
    pub operation: &'static str,
    /// The variant of the outcome a completion with an empty `error` is.
    pub success: &'static str,
}

/// The field of every standard result record that holds the code of a
/// failure, empty on a completion (docs/SCE_HOST_FEATURES.md, section 1).
pub const ERROR_FIELD: &str = "error";

/// The field of the record a standard seam's operation answers that holds
/// its outcome, in place of [`ERROR_FIELD`].
pub const OUTCOME_FIELD: &str = "outcome";

/// The reason of a refusal (docs/SCE_HOST_FEATURES.md, section 1), and the
/// variant of a standard seam's outcome that stands for it.
pub const REFUSAL_CODE: &str = "invalid_argument";

/// The standard host operations a standard seam states, in the order of
/// [`TYPES`] (docs/adr/0170, the amendment of 2026-12-07, item 1). A test
/// holds each to the seam's document and the library's records.
pub const SEAMS: &[StandardSeam] = &[
    StandardSeam {
        invoke_type: "sce-host-cose-verify1",
        seam: "sce:std/crypto/cose_verify.scxml",
        operation: "verify1",
        success: "verified",
    },
    StandardSeam {
        invoke_type: "sce-host-random-bytes",
        seam: "sce:std/crypto/random_source.scxml",
        operation: "draw",
        success: "drawn",
    },
    StandardSeam {
        invoke_type: "sce-host-mac",
        seam: "sce:std/crypto/mac.scxml",
        operation: "tag",
        success: "tagged",
    },
    StandardSeam {
        invoke_type: "sce-host-credential-issue",
        seam: "sce:std/auth/credential.scxml",
        operation: "issue",
        success: "done",
    },
    StandardSeam {
        invoke_type: "sce-host-credential-revoke",
        seam: "sce:std/auth/credential.scxml",
        operation: "revoke",
        success: "done",
    },
    StandardSeam {
        invoke_type: "sce-host-password-hash",
        seam: "sce:std/auth/password.scxml",
        operation: "hash",
        success: "hashed",
    },
    StandardSeam {
        invoke_type: "sce-host-password-verify",
        seam: "sce:std/auth/password.scxml",
        operation: "verify",
        success: "checked",
    },
];

/// The standard seam that states the operation `invoke_type` names, if one
/// does.
pub fn standard_seam(invoke_type: &str) -> Option<&'static StandardSeam> {
    SEAMS.iter().find(|seam| seam.invoke_type == invoke_type)
}

/// A relation between two named bounds an operation is served at
/// (docs/adr/0109, D17; docs/adr/0150, D1): the bound of the object a host
/// makes of a value, or reads a value out of, is at least the value's bound and
/// the most bytes the object adds to it, and at most a ceiling where one is
/// stated. A build moves each bound with `--limit`; one that moved the value's
/// and not the object's would hand a host a value whose object no record of the
/// operation holds, or a transport that refuses what the record holds, so a
/// machine that runs the operation is refused where it is written
/// ([`refuse_broken_bound_relations`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoundRelation {
    /// The named bound of the value: what the operation signs or seals, or
    /// what the answer's record holds.
    pub content: &'static str,
    /// The named bound of the object the value is made into or read out of:
    /// a record's ([`BoundRelation::operations`]) or a transport's
    /// ([`TRANSPORT_BOUNDS`]).
    pub object: &'static str,
    /// The most bytes the object adds to what it holds, rounded up: for a
    /// signed or sealed object its tag, its headers with a key id at its
    /// bound, the head of the content's byte string, and the signature or the
    /// authentication tag; none for a transport, which reads what the record
    /// holds.
    pub overhead: u32,
    /// The most the object's bound may be, where the object has a ceiling of
    /// its own: none for a record's.
    pub ceiling: Option<u32>,
    /// Why the object's bound is at least the value's, as the refusal says it.
    pub reason: &'static str,
    /// The operations served at both bounds, in the order of [`TYPES`]: each
    /// writes the content's bound in its request or its result, and the
    /// object's in the other record or in [`TRANSPORT_BOUNDS`].
    pub operations: &'static [&'static str],
}

impl BoundRelation {
    /// The least bound of the object for a content bound of `content`.
    pub fn least_object(&self, content: u32) -> u64 {
        u64::from(content) + u64::from(self.overhead)
    }

    /// Whether an object bound of `object` holds the object of every content a
    /// bound of `content` admits, under the ceiling where there is one.
    pub fn holds(&self, content: u32, object: u32) -> bool {
        u64::from(object) >= self.least_object(content)
            && self.ceiling.is_none_or(|ceiling| object <= ceiling)
    }
}

/// A named bound of what a host's network transport reads of a response
/// (docs/adr/0150, D1), whether or not a record of the operation writes it too,
/// as an exchange's result writes the bound of a body streamed into a blob. A machine that runs one of [`TransportBound::operations`]
/// declares it among its bounds, at the number the build resolves for it, so
/// the host it runs beside builds its transport at that number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportBound {
    /// The bound's name, which `--limit` moves.
    pub name: &'static str,
    /// The number a build given no limit keeps.
    pub library: u32,
    /// The operations whose transport reads to it, in the order of [`TYPES`].
    pub operations: &'static [&'static str],
}

/// The most bytes of one blob (docs/adr/0153, D7), the ceiling of
/// `http_stream_body`.
pub const BLOB_MAX_BYTES: u32 = 1 << 30;

/// The bounds of a response a network transport reads (docs/adr/0150, D1):
/// `http_response_head`, the most of a head, its status line and every field
/// with its framing; and `http_stream_body`, the most of a body it streams.
/// The most of a body read into a record is the record's own bound,
/// `http_response_body`.
pub const TRANSPORT_BOUNDS: &[TransportBound] = &[
    TransportBound {
        name: "http_response_head",
        library: 65536,
        operations: &["sce-host-http-fetch", HTTP_EXCHANGE],
    },
    TransportBound {
        name: "http_stream_body",
        library: 67_108_864,
        operations: &["sce-host-http-fetch", HTTP_EXCHANGE],
    },
];

/// The transport's bounds a machine that runs `invoke_types` is served at,
/// each with the number this build resolves for it ([`crate::limits::resolve`]),
/// in the order of [`TRANSPORT_BOUNDS`]: the bounds besides its records' a
/// machine declares.
pub fn transport_bounds_of<'t>(
    invoke_types: impl IntoIterator<Item = &'t str> + Clone,
) -> Vec<(&'static str, u32)> {
    TRANSPORT_BOUNDS
        .iter()
        .filter(|bound| {
            invoke_types
                .clone()
                .into_iter()
                .any(|invoke_type| bound.operations.contains(&invoke_type))
        })
        .map(|bound| {
            (
                bound.name,
                crate::limits::resolve(bound.name, bound.library),
            )
        })
        .collect()
}

/// The relations the table of standard types holds between the named bounds it
/// is served at (docs/adr/0109, D17; docs/adr/0150, D1), at the library's
/// numbers 4096 and 4352 for a signature, 4352 and 4480 for a seal, 4096 and
/// 65536 for the header lines of a response and its head, and 16384 and
/// 67108864 for the body of a response read into a record and one streamed:
///
/// - a `COSE_Sign1` (RFC 9052 section 4.2) adds at most 146 bytes to its
///   payload: its tag and array heads, a protected header of the algorithm and
///   a key id of 64 bytes, an empty unprotected one, the payload's head and a
///   signature of 64 bytes with its head; the bound is 256 above;
/// - a `COSE_Encrypt0` (section 5.2) adds at most 110 to its plaintext: its
///   tag and array heads, a protected header of the algorithm, an unprotected
///   one of a key id of 64 bytes and a nonce of 12, the ciphertext's head and
///   a tag of 16; the bound is 128 above;
/// - the header lines of a response's record are made from its head, which
///   the transport reads whole first, so a head bound below the lines' would
///   refuse a response whose lines the record holds;
/// - a body read into a record is read by the transport that streams one, so
///   the record's bound is at most the streamed one, which is at most the
///   largest blob (docs/adr/0153, D7).
pub const BOUND_RELATIONS: &[BoundRelation] = &[
    BoundRelation {
        content: "cose_payload",
        object: "cose_signed",
        overhead: 256,
        ceiling: None,
        reason: "a signed object takes up to 256 bytes more than its payload",
        operations: &["sce-host-cose-sign1", "sce-host-cose-verify1"],
    },
    BoundRelation {
        content: "cose_plaintext",
        object: "cose_sealed",
        overhead: 128,
        ceiling: None,
        reason: "a sealed object takes up to 128 bytes more than its plaintext",
        operations: &["sce-host-cose-encrypt0", "sce-host-cose-decrypt0"],
    },
    BoundRelation {
        content: "http_response_headers",
        object: "http_response_head",
        overhead: 0,
        ceiling: None,
        reason: "the header lines of a response are made from its head, which the transport \
                 reads whole",
        operations: &["sce-host-http-fetch", HTTP_EXCHANGE],
    },
    BoundRelation {
        content: "http_response_body",
        object: "http_stream_body",
        overhead: 0,
        ceiling: Some(BLOB_MAX_BYTES),
        reason: "a body read into a record is read by the transport that streams one, and \
                 no more than the largest blob is streamed",
        operations: &["sce-host-http-fetch", HTTP_EXCHANGE],
    },
];

/// The fields of `invoke_type`'s request that the build writes and a document
/// does not: the answer schema of a model's generation, written from
/// `sce:answer` (docs/adr/0087, section 4.1, item 2), and the marks of an
/// audit entry's schema, written from `sce:entry` (docs/adr/0109, D14), and the
/// parts of a form, written from `sce:form` (docs/adr/0150, D4), and the
/// stream a page of the event journal is read from, written from `sce:journal`
/// or `sce:stream` (docs/adr/0114, D5). Empty for every other type, standard or
/// not.
pub fn written_by_build(invoke_type: &str) -> &'static [&'static str] {
    if invoke_type == crate::forge::model_answer::MODEL_GENERATE {
        &[crate::forge::model_answer::ANSWER_SCHEMA_FIELD]
    } else if invoke_type == crate::forge::audit_entry::AUDIT_APPEND {
        &[crate::forge::audit_entry::SENSITIVITY_FIELD]
    } else if invoke_type == HTTP_EXCHANGE {
        &[crate::forge::http_form::PARTS_FIELD]
    } else if invoke_type == crate::forge::journal::JOURNAL_READ {
        crate::forge::journal::READ_FIELDS_BY_BUILD
    } else {
        &[]
    }
}

/// The path of the library document `name` — `sce:std/host/<name>.scxml`.
pub fn document(name: &str) -> String {
    format!("{LIBRARY_DIRECTORY}{name}.scxml")
}

/// The host-run `<invoke>`s of `model`, in document order.
pub fn host_invokes(model: &SCXMLModel) -> impl Iterator<Item = &UnsupportedInvokeInfo> {
    let mut states: Vec<_> = model.states.values().collect();
    states.sort_by_key(|s| s.document_order);
    states
        .into_iter()
        .flat_map(|s| s.invokes.iter())
        .filter_map(|invoke| match invoke {
            Invoke::Unsupported(info) => Some(info),
            _ => None,
        })
}

/// The standard types `model` runs an `<invoke>` of, each once, in the order
/// the document first names it. These are served with no declaration.
pub fn types_used_by(model: &SCXMLModel) -> Vec<String> {
    let mut used: Vec<String> = Vec::new();
    for info in host_invokes(model) {
        if lookup(&info.invoke_type).is_some() && !used.contains(&info.invoke_type) {
            used.push(info.invoke_type.clone());
        }
    }
    used
}

/// The entry of `table` that names `invoke_type` and does not list `lane`
/// among the lanes that serve it, if there is one: the decision
/// [`refuse_unserved`] takes for each `<invoke>`, against the table it is
/// given. A type `table` does not name is no standard type, and is `None`.
pub fn unserved<'t>(
    invoke_type: &str,
    lane: HostLane,
    table: &'t [StandardHostType],
) -> Option<&'t StandardHostType> {
    table
        .iter()
        .find(|standard| standard.invoke_type == invoke_type)
        .filter(|standard| !standard.served_by.contains(&lane))
}

/// [`refuse_unserved`] against `table`: the first `<invoke>` of `model`, in
/// document order, of a type `table` says `lane` does not serve is refused
/// as `codegen/standard-host-type-not-served`, naming the invoke, its type,
/// the lane and the lanes that serve it.
pub fn refuse_unserved_in(
    model: &SCXMLModel,
    lane: HostLane,
    table: &[StandardHostType],
) -> Result<(), GenerateError> {
    for info in host_invokes(model) {
        if let Some(standard) = unserved(&info.invoke_type, lane, table) {
            return Err(GenerateError::CodegenStandardHostTypeNotServed {
                what: NotServed::Operation {
                    invoke_id: info.base.invoke_id.clone(),
                    invoke_type: standard.invoke_type,
                },
                lane,
                served_by: standard.served_by,
                at: info.base.source_location.clone(),
            });
        }
    }
    Ok(())
}

/// Refuse `model` for `lane` when it runs an `<invoke>` of a standard type
/// whose entry in [`TYPES`] does not list that lane (docs/adr/0107, D8). Asked
/// where a machine is written for a lane: for a backend where its artifacts
/// are emitted (`emit_model_artifacts`), for the Interpreter where
/// each document of a set is lowered
/// (`forge::static_js::lower_file_set`); the parse that runs
/// [`validate`] does not know the lane.
pub fn refuse_unserved(model: &SCXMLModel, lane: HostLane) -> Result<(), GenerateError> {
    refuse_unserved_in(model, lane, TYPES)
}

/// The lanes whose build reads an enum field of a typed host-run request
/// (SCE Accepted Subset §2.12; docs/adr/0109, D0 and step 4 of its order of
/// work): Rust and C++, whose request records hold the field in the machine's
/// own enum and whose adapters read it back by the name it crosses as. Every
/// other lane refuses such a request by name ([`refuse_enum_request_fields`]);
/// a lane joins this list in the change that lands that reading on it.
pub const ENUM_REQUEST_FIELD_LANES: &[HostLane] = &[
    HostLane::Generated(Language::Rust),
    HostLane::Generated(Language::Cpp),
];

/// Refuse `model` for `lane` when the lane is not one of
/// [`ENUM_REQUEST_FIELD_LANES`] and a host-run `<invoke>` of `model` names a
/// request record with an enum field: the first such `<invoke>`, in document
/// order, as `generate/unsupported-feature`, naming the invoke, the field, the
/// lane and the lanes that read one (docs/adr/0109, D0). Asked where
/// [`refuse_unserved`] is, so a standard type a lane does not serve is refused
/// as that first; this refuses a request of any other type, a document's own.
pub fn refuse_enum_request_fields(model: &SCXMLModel, lane: HostLane) -> Result<(), GenerateError> {
    if ENUM_REQUEST_FIELD_LANES.contains(&lane) {
        return Ok(());
    }
    let records = model.given_records();
    // The request of a call of a seam is the build's own record of the
    // operation's parameters, which no host reads: the machine makes the call
    // itself, on a lane that calls a seam, and a lane that calls none refuses
    // the machine at the seam's import ([`crate::forge::seam_call::refuse_unserved`]).
    for info in host_invokes(model).filter(|info| info.seam_call.is_none()) {
        let Some(request) = records.get(info.request_record()) else {
            continue;
        };
        let Some(field) = request
            .fields
            .iter()
            .find(|f| matches!(f.sce_type.present_type(), SceType::Enum(_)))
        else {
            continue;
        };
        let readers: Vec<&str> = ENUM_REQUEST_FIELD_LANES
            .iter()
            .map(|reader| reader.wire_name())
            .collect();
        return Err(GenerateError::unsupported_at(
            format!(
                "<invoke id=\"{}\"> names the request record '{}', whose field '{}' is {}: the {} \
                 lane does not read an enum field of a typed host-run request; it is read on {}",
                info.base.invoke_id,
                info.request_record(),
                field.id,
                field.sce_type.as_attr(),
                lane.wire_name(),
                readers.join(", ")
            ),
            info.request_schema_at
                .clone()
                .or_else(|| info.base.source_location.clone()),
        ));
    }
    Ok(())
}

/// Refuse `model` for `lane` when the lane serves no decimal
/// ([`crate::forge::codegen_matrix::DECIMAL_BACKENDS`]) and the `sce:result` of a
/// host-run `<invoke>` holds one: the first such `<invoke>`, in document order, as
/// `generate/unsupported-feature`, naming the invoke, the field, its type and the
/// lanes that serve one (docs/adr/0162, D9 and D12). Asked where
/// [`refuse_enum_request_fields`] is, and for its reason.
pub fn refuse_decimal_results(model: &SCXMLModel, lane: HostLane) -> Result<(), GenerateError> {
    use crate::forge::codegen_matrix::DECIMAL_BACKENDS;
    use crate::forge::value_type::{decimal_unserved, decimal_unserved_on};
    for info in host_invokes(model) {
        let Some((field, decimal)) =
            crate::forge::typed_invoke::first_decimal_of_result(model, info)
        else {
            continue;
        };
        let ty = decimal.to_string();
        let why = match lane {
            HostLane::Generated(language) if DECIMAL_BACKENDS.contains(&language) => continue,
            HostLane::Generated(language) => decimal_unserved_on(&ty, language),
            HostLane::Interpreter => decimal_unserved(&ty, "the Interpreter"),
        };
        return Err(GenerateError::unsupported_at(
            format!(
                "<invoke id=\"{}\"> names the result record '{}', whose field '{field}' holds a \
                 decimal: {why}",
                info.base.invoke_id, info.result_schema
            ),
            info.result_schema_at
                .clone()
                .or_else(|| info.base.source_location.clone()),
        ));
    }
    Ok(())
}

/// Refuse `model` when a host-run `<invoke>` of an operation a relation of
/// [`BOUND_RELATIONS`] names is served at bounds that, as this build resolved
/// them, break it: the first such `<invoke>`, in document order, as
/// `codegen/standard-host-bound-relation`, naming the two bounds, their
/// numbers and the number that repairs it (docs/adr/0109, D17; docs/adr/0150,
/// D1). A record's numbers are its own, so the relation is judged on what the
/// machine is written with, whatever `--limit` gave; a transport's bound is
/// the number the build resolves for it ([`TRANSPORT_BOUNDS`]). A record that
/// names neither bound is passed over: [`validate`] holds a standard type to
/// the library's records, which name both. Asked where [`refuse_unserved`] is,
/// and after it, since a lane that serves no signing has no bound to judge.
pub fn refuse_broken_bound_relations(model: &SCXMLModel) -> Result<(), GenerateError> {
    let records = model.given_records();
    for info in host_invokes(model) {
        for relation in BOUND_RELATIONS {
            let Some(invoke_type) = relation
                .operations
                .iter()
                .copied()
                .find(|operation| *operation == info.invoke_type)
            else {
                continue;
            };
            // The bound the build resolved for the field of the request or the
            // result that names `limit`, or for the transport's bound of that
            // name the operation is served at.
            let bound = |limit: &str| {
                [&info.request_schema, &info.result_schema]
                    .into_iter()
                    .filter_map(|alias| records.get(alias))
                    .flat_map(|record| record.fields.iter())
                    .find(|field| field.limit.as_deref() == Some(limit))
                    .and_then(|field| field.max_size)
                    .or_else(|| {
                        transport_bounds_of([invoke_type])
                            .into_iter()
                            .find(|(name, _)| *name == limit)
                            .map(|(_, number)| number)
                    })
            };
            let (Some(content), Some(object)) = (bound(relation.content), bound(relation.object))
            else {
                continue;
            };
            if !relation.holds(content, object) {
                return Err(GenerateError::CodegenStandardHostBoundRelation {
                    invoke_id: info.base.invoke_id.clone(),
                    invoke_type,
                    relation,
                    content,
                    object,
                    at: info.base.source_location.clone(),
                });
            }
        }
    }
    Ok(())
}

/// Hold every `<invoke>` of a standard type to the interface the library gives
/// it. Run where a typed host-run invoke's aliases are resolved, after
/// [`crate::forge::typed_invoke::validate`], so an alias read here names an
/// import.
pub fn validate(model: &SCXMLModel, diag_label: &str) -> Result<(), Located<ForgeError>> {
    for info in host_invokes(model) {
        let Some(standard) = lookup(&info.invoke_type) else {
            continue;
        };
        let schema = |attr: &str,
                      alias: &str,
                      at: &Option<SourceLocation>,
                      expected: Option<&str>|
         -> Result<(), Located<ForgeError>> {
            let refuse = |detail: String| {
                located(
                    at.as_ref().or(info.base.source_location.as_ref()),
                    diag_label,
                    ValidationError::TypedInvokeSchema {
                        invoke_id: info.base.invoke_id.clone(),
                        attr: attr.to_string(),
                        alias: alias.to_string(),
                        detail,
                    },
                )
            };
            let Some(expected) = expected else {
                return if alias.is_empty() {
                    Ok(())
                } else {
                    Err(refuse(format!(
                        "{} takes no request, so it names no record",
                        standard.invoke_type
                    )))
                };
            };
            let path = document(expected);
            if alias.is_empty() {
                return Err(refuse(format!(
                    "{} is a standard host type, whose {attr} is the record {path}: import it \
                     with <sce:import kind=\"event-schema\" src=\"{path}\" as=\"…\"/> and name \
                     its alias",
                    standard.invoke_type
                )));
            }
            let from_library = model.forge_imports.iter().any(|import| {
                import.alias == alias
                    && matches!(import.kind, ForgeKind::EventSchema)
                    && crate::forge::stdlib::identity(Path::new(&import.src)) == path
            });
            if from_library {
                Ok(())
            } else {
                Err(refuse(format!(
                    "{} is a standard host type, whose {attr} is the record {path}, and this \
                     alias names another document",
                    standard.invoke_type
                )))
            }
        };
        schema(
            "result",
            &info.result_schema,
            &info.result_schema_at,
            Some(standard.result),
        )?;
        schema(
            "request",
            &info.request_schema,
            &info.request_schema_at,
            standard.request,
        )?;
        if standard.request.is_none() {
            let arguments = info
                .base
                .params
                .iter()
                .find(|p| p.name != HOST_INVOKE_DEADLINE_PARAM);
            let refuse = |at: &Option<SourceLocation>, detail: String, observed: &str| {
                located(
                    at.as_ref().or(info.base.source_location.as_ref()),
                    diag_label,
                    ValidationError::TypedInvokeRequest {
                        invoke_id: info.base.invoke_id.clone(),
                        alias: String::new(),
                        detail,
                        observed: observed.to_string(),
                    },
                )
            };
            if let Some(param) = arguments {
                return Err(refuse(
                    &param.source_location,
                    format!(
                        "{} takes no argument, and <param name=\"{}\"> would be one",
                        standard.invoke_type, param.name
                    ),
                    &param.name,
                ));
            }
            for (present, what) in [
                (!info.namelist.is_empty(), "namelist"),
                (
                    !info.content.is_empty() || !info.contentexpr.is_empty(),
                    "<content>",
                ),
            ] {
                if present {
                    return Err(refuse(
                        &None,
                        format!(
                            "{} takes no argument, so {what} cannot be given",
                            standard.invoke_type
                        ),
                        what,
                    ));
                }
            }
        }
    }
    Ok(())
}

fn located(
    at: Option<&SourceLocation>,
    diag_label: &str,
    error: ValidationError,
) -> Located<ForgeError> {
    Located::new(
        error.into(),
        diag_label,
        at.and_then(|l| l.line),
        at.and_then(|l| l.col),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::SCXMLParser;

    /// A table in which the one operation is served by two lanes, as an
    /// operation added after the first features is (docs/adr/0107, D8).
    const PARTLY_SERVED: &[StandardHostType] = &[StandardHostType {
        invoke_type: "x-probe-op",
        request: None,
        result: "probe_result",
        served_by: &[
            HostLane::Generated(Language::Rust),
            HostLane::Generated(Language::Cpp),
        ],
        by_key_ring: false,
    }];

    /// The lanes of [`PARTLY_SERVED`]'s operation and of signing and sealing.
    const RUST_AND_CPP: [HostLane; 2] = [
        HostLane::Generated(Language::Rust),
        HostLane::Generated(Language::Cpp),
    ];

    /// A machine that runs a type the table does not name, then the table's
    /// operation, on rows 3 and 4.
    fn machine() -> SCXMLModel {
        SCXMLParser::new()
            .parse_string(
                r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" version="1.0" initial="s">
  <state id="s">
    <invoke type="x-other" id="other"/>
    <invoke type="x-probe-op" id="op"/>
  </state>
</scxml>"#,
                "probe",
            )
            .expect("the probe parses")
    }

    #[test]
    fn a_lane_the_table_does_not_list_is_unserved() {
        let go = HostLane::Generated(Language::Go);
        let entry = unserved("x-probe-op", go, PARTLY_SERVED)
            .expect("go is not among the lanes that serve the operation");
        assert_eq!(entry.invoke_type, "x-probe-op");
        assert!(unserved("x-probe-op", HostLane::Interpreter, PARTLY_SERVED).is_some());
        for lane in RUST_AND_CPP {
            assert!(unserved("x-probe-op", lane, PARTLY_SERVED).is_none());
        }
        assert!(
            unserved("x-other", go, PARTLY_SERVED).is_none(),
            "a type the table does not name is no standard type, and is never refused here"
        );
    }

    #[test]
    fn a_machine_that_runs_an_unserved_type_is_refused_naming_the_lanes_that_serve_it() {
        let refused =
            refuse_unserved_in(&machine(), HostLane::Generated(Language::Go), PARTLY_SERVED)
                .expect_err("go does not serve x-probe-op, and the machine was not refused");
        assert_eq!(
            refused.to_string(),
            "<invoke id=\"op\"> runs the standard host type 'x-probe-op', which the go lane \
             does not serve: it is served on rust, cpp"
        );
        let GenerateError::CodegenStandardHostTypeNotServed {
            what,
            lane,
            served_by,
            at,
        } = refused
        else {
            panic!("the machine was refused as another error");
        };
        assert_eq!(
            what,
            NotServed::Operation {
                invoke_id: "op".into(),
                invoke_type: "x-probe-op",
            }
        );
        assert_eq!(lane, HostLane::Generated(Language::Go));
        assert_eq!(served_by, &RUST_AND_CPP[..]);
        assert_eq!(
            at.and_then(|at| at.line),
            Some(4),
            "the refusal is placed on the <invoke> that runs the type"
        );
    }

    /// The Interpreter is a lane of the table as a backend is, and a lowering
    /// for it is refused by the name `interpreter`.
    #[test]
    fn a_machine_lowered_for_the_interpreter_is_refused_a_type_it_does_not_serve() {
        let refused = refuse_unserved_in(&machine(), HostLane::Interpreter, PARTLY_SERVED)
            .expect_err("the Interpreter does not serve x-probe-op, and was not refused");
        assert_eq!(
            refused.to_string(),
            "<invoke id=\"op\"> runs the standard host type 'x-probe-op', which the \
             interpreter lane does not serve: it is served on rust, cpp"
        );
    }

    #[test]
    fn every_lane_is_named_once_backends_first_then_the_interpreter() {
        let names: Vec<&str> = HostLane::all().map(HostLane::wire_name).collect();
        let backends: Vec<&str> = Language::ALL
            .iter()
            .map(|&language| crate::forge::codegen_matrix::language_wire_name(language))
            .collect();
        assert_eq!(names[..backends.len()], backends[..]);
        assert_eq!(names[backends.len()..], ["interpreter"]);
        let distinct: std::collections::BTreeSet<&str> = names.iter().copied().collect();
        assert_eq!(
            distinct.len(),
            names.len(),
            "a lane is named twice: {names:?}"
        );
    }

    #[test]
    fn a_machine_is_generated_for_a_lane_that_serves_what_it_runs() {
        for lane in RUST_AND_CPP {
            assert!(
                refuse_unserved_in(&machine(), lane, PARTLY_SERVED).is_ok(),
                "{lane:?} serves x-probe-op and was refused"
            );
        }
    }

    /// Every operation of [`EVERY_REFERENCE_HOST`] is served on every lane, so
    /// the refusal refuses none of them. A backend added to [`Language`] reds
    /// this until it is decided: [`EVERY_REFERENCE_HOST`] gains it in the
    /// change that lands its reference host, and not before.
    #[test]
    fn the_standard_table_refuses_no_operation_of_every_reference_host_on_any_lane() {
        let mut judged = 0;
        for standard in TYPES
            .iter()
            .filter(|standard| standard.served_by == EVERY_REFERENCE_HOST)
        {
            for lane in HostLane::all() {
                assert!(
                    unserved(standard.invoke_type, lane, TYPES).is_none(),
                    "{} is not served on {lane:?}",
                    standard.invoke_type
                );
                judged += 1;
            }
        }
        assert!(
            judged >= 12 * HostLane::all().count(),
            "judged {judged} pairs of an operation and a lane: a test that read none would pass"
        );
    }

    /// Signing and sealing, random bytes, keyed digests and keys are served by
    /// the Rust and C++ reference hosts and refused on every other lane, naming
    /// those two (docs/adr/0107, D7, D8; docs/adr/0109, D0).
    #[test]
    fn signing_and_sealing_are_served_on_rust_and_cpp_and_refused_elsewhere() {
        let cose: Vec<&StandardHostType> = TYPES
            .iter()
            .filter(|standard| standard.served_by == COSE_REFERENCE_HOSTS)
            .collect();
        let names: Vec<&str> = cose.iter().map(|standard| standard.invoke_type).collect();
        assert_eq!(
            names,
            [
                "sce-host-cose-sign1",
                "sce-host-cose-verify1",
                "sce-host-cose-encrypt0",
                "sce-host-cose-decrypt0",
                "sce-host-key-derive",
                "sce-host-random-bytes",
                "sce-host-mac",
                "sce-host-mac-verify",
                "sce-host-key-generate",
                "sce-host-key-public",
                "sce-host-key-retire",
                "sce-host-credential-issue",
                "sce-host-credential-revoke",
                "sce-host-audit-append",
            ]
        );
        for standard in cose {
            for lane in HostLane::all() {
                let refused = unserved(standard.invoke_type, lane, TYPES);
                if RUST_AND_CPP.contains(&lane) {
                    assert!(
                        refused.is_none(),
                        "{} is refused on {lane:?}",
                        standard.invoke_type
                    );
                } else {
                    assert_eq!(
                        refused.map(|entry| entry.served_by),
                        Some(&RUST_AND_CPP[..]),
                        "{} is served on {lane:?}",
                        standard.invoke_type
                    );
                }
            }
        }
    }

    /// docs/adr/0109, D17: an object's bound holds the object of every content
    /// its relation admits at the library's numbers and above, and one byte
    /// short of that does not, with no number wrapping past 32 bits.
    /// docs/adr/0150, D1: the header lines of a response hold under a head of
    /// their own size, and a body read into a record under a streamed one that
    /// is no larger than the largest blob.
    #[test]
    fn a_relation_holds_at_its_overhead_and_not_a_byte_below() {
        let [signed, sealed, headers, body] = BOUND_RELATIONS else {
            panic!(
                "the table holds the relations of a signature, of a seal, of a response's \
                 header lines and of its body"
            );
        };
        assert!(signed.holds(4096, 4352) && sealed.holds(4352, 4480));
        assert!(signed.holds(8192, 8448) && sealed.holds(8448, 8576));
        assert!(!signed.holds(4096, 4351) && !sealed.holds(4352, 4479));
        assert!(!signed.holds(8192, 4352), "a payload moved alone");
        assert!(!signed.holds(u32::MAX, u32::MAX), "no sum wraps");
        assert_eq!(signed.least_object(u32::MAX), u64::from(u32::MAX) + 256);
        assert!(headers.holds(4096, 65536) && headers.holds(65536, 65536));
        assert!(!headers.holds(65537, 65536));
        assert!(body.holds(16384, 67_108_864) && body.holds(BLOB_MAX_BYTES, BLOB_MAX_BYTES));
        assert!(!body.holds(16385, 16384));
        assert!(!body.holds(16384, BLOB_MAX_BYTES + 1), "past the ceiling");
    }

    /// Each relation names operations of the table, none twice. One whose
    /// object is a bound of the transport names the operations that transport
    /// serves; any other is a relation of signing or sealing, served where
    /// those are, and no two of them name one operation.
    #[test]
    fn each_relation_names_operations_of_the_table_its_object_is_a_bound_of() {
        let mut signing: Vec<&str> = Vec::new();
        let mut transported = 0;
        for relation in BOUND_RELATIONS {
            assert_ne!(relation.content, relation.object);
            for (at, &operation) in relation.operations.iter().enumerate() {
                assert!(
                    lookup(operation).is_some(),
                    "{operation} is no operation of the table"
                );
                assert!(
                    !relation.operations[..at].contains(&operation),
                    "{operation} is named twice"
                );
            }
            let transport = TRANSPORT_BOUNDS
                .iter()
                .find(|bound| bound.name == relation.object);
            if let Some(transport) = transport {
                assert_eq!(
                    relation.operations, transport.operations,
                    "{}",
                    relation.object
                );
                transported += 1;
                continue;
            }
            for &operation in relation.operations {
                let standard = lookup(operation).expect("an operation of the table");
                assert_eq!(standard.served_by, COSE_REFERENCE_HOSTS, "{operation}");
                assert!(!signing.contains(&operation), "{operation} is named twice");
                signing.push(operation);
            }
        }
        assert_eq!(signing.len(), 4, "sign, verify, seal and open: {signing:?}");
        assert_eq!(
            transported,
            TRANSPORT_BOUNDS.len(),
            "each bound of the transport"
        );
    }

    /// Each entry lists at least one lane, each once, in the order of
    /// [`HostLane::all`], which is the order a refusal names them in.
    #[test]
    fn each_operation_names_its_lanes_once_in_the_order_of_every_lane() {
        for standard in TYPES.iter().chain(PARTLY_SERVED) {
            assert!(
                !standard.served_by.is_empty(),
                "{} is served on no lane",
                standard.invoke_type
            );
            let positions: Vec<usize> = standard
                .served_by
                .iter()
                .map(|lane| {
                    HostLane::all()
                        .position(|every| every == *lane)
                        .expect("a lane of HostLane::all")
                })
                .collect();
            assert!(
                positions.windows(2).all(|pair| pair[0] < pair[1]),
                "{} names its lanes out of order or twice: {:?}",
                standard.invoke_type,
                standard.served_by
            );
        }
    }

    /// The fields of the library's record `name` (`sce:std/host/<name>.scxml`),
    /// each with its type as the document writes it.
    fn library_fields(name: &str) -> Vec<(String, String)> {
        let import = crate::forge::model::ForgeImport::written(
            ForgeKind::EventSchema,
            &document(name),
            name,
        );
        let parsed = crate::forge::import_source::parse_quietly(Path::new(""), &import)
            .unwrap_or_else(|| panic!("{name} is no record of the library"));
        let crate::forge::model::ForgeDocument::EventSchema(schema) = parsed.document else {
            panic!("{name} is no event schema");
        };
        schema
            .fields
            .iter()
            .map(|field| (field.id.clone(), field.sce_type.to_string()))
            .collect()
    }

    /// docs/adr/0170, the amendments of 2026-12-07 (item 1) and 2026-12-09:
    /// each standard seam states an operation of the table, its parameters
    /// the request's fields and its record the result's, `outcome` in place
    /// of `error`, with the variants a model reads a completion, the refusal
    /// and each failure by, every failure's name a code `error` holds.
    /// Turns red if an entry names an operation its seam does not declare or a
    /// variant its outcome lacks, or the seam and the library's records drift
    /// apart.
    #[test]
    fn each_standard_seam_states_its_operation_as_the_library_records_it() {
        for standard in SEAMS {
            let named = standard.invoke_type;
            let typed = lookup(named).unwrap_or_else(|| panic!("{named} is no type of the table"));
            let seam = crate::forge::seam_call::read_standard(standard.seam, "probe", "probe")
                .unwrap_or_else(|error| panic!("{}: {error:?}", standard.seam));
            let operation = seam
                .seam
                .operations
                .iter()
                .find(|operation| operation.name == standard.operation)
                .unwrap_or_else(|| panic!("{} declares no {}", standard.seam, standard.operation));
            let params: Vec<(String, String)> = operation
                .params
                .iter()
                .map(|param| (param.name.clone(), param.sce_type.to_string()))
                .collect();
            let request = typed.request.map(library_fields).unwrap_or_default();
            assert_eq!(
                params, request,
                "{named}: the parameters are not the request"
            );
            let alias = operation
                .result
                .as_ref()
                .and_then(crate::forge::model::SeamType::record_alias)
                .unwrap_or_else(|| panic!("{named}: the operation answers no record"));
            let record = seam
                .records
                .get(alias)
                .unwrap_or_else(|| panic!("{named}: the record {alias} was not read"));
            let answered: Vec<(String, String)> = record
                .fields
                .iter()
                .filter(|(field, _)| field != OUTCOME_FIELD)
                .map(|(field, ty)| (field.clone(), ty.to_string()))
                .collect();
            let result = library_fields(typed.result);
            let carried: Vec<(String, String)> = result
                .iter()
                .filter(|(field, _)| field != ERROR_FIELD)
                .cloned()
                .collect();
            assert_eq!(answered, carried, "{named}: the record is not the result");
            let outcome = record
                .fields
                .iter()
                .find_map(|(field, ty)| match ty {
                    crate::forge::value_type::ValueType::Scalar(SceType::Enum(reference))
                        if field == OUTCOME_FIELD =>
                    {
                        Some(reference.alias.as_str())
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{named}: the record holds no outcome"));
            let variants: Vec<&str> = seam
                .enums
                .get(outcome)
                .unwrap_or_else(|| panic!("{named}: the outcome {outcome} was not read"))
                .model
                .variants
                .iter()
                .map(|variant| variant.name.as_str())
                .collect();
            for variant in [standard.success, REFUSAL_CODE] {
                assert!(
                    variants.contains(&variant),
                    "{named}: the outcome has no {variant}: {variants:?}"
                );
            }
            assert!(
                result
                    .iter()
                    .any(|(field, ty)| field == ERROR_FIELD && ty == "string[24]"),
                "{named}: the result holds no error of 24 bytes: {result:?}"
            );
            for variant in variants {
                assert!(
                    variant.len() <= 24,
                    "{named}: the code {variant} is longer than error holds"
                );
            }
        }
        let types: Vec<&str> = SEAMS.iter().map(|standard| standard.invoke_type).collect();
        assert_eq!(
            types,
            [
                "sce-host-cose-verify1",
                "sce-host-random-bytes",
                "sce-host-mac",
                "sce-host-credential-issue",
                "sce-host-credential-revoke",
                "sce-host-password-hash",
                "sce-host-password-verify",
            ]
        );
        assert_eq!(standard_seam("sce-host-mac"), Some(&SEAMS[2]));
        assert_eq!(standard_seam("sce-host-mac-verify"), None);
    }
}
