// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The reference host of the standard host features (docs/SCE_HOST_FEATURES.md).
//!
//! A [`ReferenceHost`] is the whole of the features' semantics as one
//! object: it is told the start of an operation (its `type`, the identity of
//! the invocation and the request's text parameters) and answers with an
//! [`Outcome`] — a completion, a failure, a refusal, or nothing yet. It knows
//! no engine, so the same object serves a generated machine through [`serve`],
//! a test, or another embedding.
//!
//! Time comes from a [`ClockSource`], the network from a [`Transport`] and
//! random bytes from a [`RandomSource`], all the embedding's to supply; the
//! keys of signing and sealing it configures as [`CoseKeys`], the keys the
//! host generates and derives are kept by a [`Keyring`] over a key store it
//! may supply, the bearer tokens it issues are kept, as their digests, in a
//! [`CredentialStore`] it may supply, and the values of the key-value feature
//! are kept in the [`KvStore`] it was built with
//! ([`ReferenceHost::with_kv_store`]), and the credentials its outbound
//! exchanges present are configured as [`OutboundCredential`]s, their secrets
//! kept in an [`OutboundCredentialStore`] it may supply: the host's semantics
//! are fixed and what it reads is not, which is what lets a scenario judge it.
//!
//! A transport that reaches the network for a server checks where each request
//! goes against a [`destination::DestinationPolicy`] (docs/adr/0109, D4): the
//! network transport of the `sce-rust-host-http` crate is built with one.
//!
//! A host given a metrics port ([`ReferenceHost::set_metrics`], docs/adr/0109,
//! D16) reports how long each start took to answer and each failure code by
//! the operation's type, and each entry appended to the audit log.
//!
//! A start is begun under whatever lock the embedding holds the host behind
//! ([`ReferenceHost::begin_for`]) and is answered there, but for a password's
//! hash and verification (docs/adr/0183, D7): those are a [`password::Work`]
//! that owns what it computes with, so [`serve`] lets the host's lock go before
//! it finishes them, and a hash of tens of MiB holds up no other session.

pub mod audit;
mod blobs;
mod bounds;
mod clock;
pub mod cose;
pub mod credentials;
pub mod destination;
mod exchange;
mod form;
pub mod generation;
mod http;
pub mod journal;
pub mod keys;
mod kv;
mod model;
mod notify;
mod outbound;
pub mod password;
mod seam_calls;
mod serve;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use sce_rust_metrics::{Counter, Histogram, HostFailure, HostOperation, Metrics};
use sce_rust_runtime::{BlobRef, SessionBlobs};

pub use audit::{AuditStreams, Personal, StreamPolicy};
pub use blobs::{HostBlobs, BLOB_PUT, BLOB_READ, BLOB_RELEASE};
pub use bounds::NamedBounds;
pub use clock::{ClockSource, Reading, ScriptedClock, SystemClock, Zone};
pub use cose::{CoseKeys, NonceSource, ReservedKeyId, SystemNonces, TrustedKey};
pub use exchange::{CallIdentity, ExchangePolicy, Exchanged, HTTP_EXCHANGE, RETRY_MAX};
pub use http::{
    Answer, BodyEnded, HttpRequest, HttpResponse, RequestBody, ResponseBody, Transport,
    TransportFailure,
};
pub use model::{
    ExhaustiveProvider, GenerateRequest, Generation, ModelProvider, OutcomeClass, ScriptedAnswer,
    ScriptedProvider, ANSWER_MAX_BYTES, TEMPERATURE_MAX_MILLI,
};
pub use outbound::{
    keep_credential_provisioned, provision_credential, CredentialKind, OutboundCredential, Secret,
    TokenEndpoint, CLAIM_MS, CREDENTIAL_NAME_MAX,
};
pub use sce_rust_crypto::audit::{AuditError, Verdict as AuditVerdict};
pub use sce_rust_crypto::keyring::KeyError;
pub use sce_rust_crypto::keyring::Keyring;
pub use sce_rust_crypto::random::{RandomSource, ScriptedRandom, SystemRandom};
pub use sce_rust_runtime::AnswerSchema;
pub use sce_rust_session_store::{
    AuditStore, CredentialStore, ExchangeStore, Failure as StoreFailure, JournalStore, KvStore,
    MemoryCredentials, MemoryStore, OutboundCredentialStore, Tenure, TokenRow, TokenStore,
};
pub use seam_calls::{SeamCallQueue, SeamCallThreads};
pub use serve::{serve, serve_under, Shared};

/// The operation that generates a text (docs/SCE_HOST_FEATURES.md, section 6).
pub const MODEL_GENERATE: &str = "sce-host-model-generate";

/// The request of an operation as the engine hands it to a host: each
/// `<param>` by name, as text. A 64-bit integer is its decimal digits.
pub type Params = BTreeMap<String, String>;

/// The identity of a host-run invocation (docs/SCE_HOST_FEATURES.md, section
/// 1, "Identity"): the session that started it, the incarnation of that
/// session's root, the `<invoke>`'s id, and which start of that `<invoke>` in
/// that session it is. A restore starts a running invocation again under the
/// identity it had, so two starts with one identity are one operation asked
/// twice.
#[derive(Debug, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Invocation {
    /// The id of the session that started it (`_sessionid`).
    pub session_id: String,
    /// The incarnation of the session's root (ADR 0150, D6): 16 bytes drawn
    /// when the root was created, kept by a restore and drawn anew for a
    /// session made again under the same id. `None` for a session restored
    /// from a saved state that held none, which keeps the identity it was
    /// started under, the other three alone.
    pub incarnation: Option<[u8; 16]>,
    /// The `<invoke>`'s id, which its completion names.
    pub id: String,
    /// Which start of the `<invoke>` in the session it is, counted from 1.
    pub start: u64,
}

impl Invocation {
    /// The identity of start `start` of the `<invoke>` `id` in the session
    /// `session_id`, a session that holds no incarnation.
    pub fn new(session_id: &str, id: &str, start: u64) -> Self {
        Self {
            session_id: session_id.to_string(),
            incarnation: None,
            id: id.to_string(),
            start,
        }
    }

    /// This identity, of the incarnation `incarnation` of its session's root.
    #[must_use]
    pub fn incarnated(self, incarnation: [u8; 16]) -> Self {
        Self {
            incarnation: Some(incarnation),
            ..self
        }
    }

    /// The identity as a store keeps a first result under it.
    pub fn identity(&self) -> sce_rust_session_store::Identity<'_> {
        sce_rust_session_store::Identity {
            session: &self.session_id,
            incarnation: self.incarnation.as_ref(),
            invoke: &self.id,
            start: self.start,
        }
    }
}

/// Every operation type of the standard host features, in the order the
/// specification lists them.
pub const TYPES: [&str; 35] = [
    "sce-host-clock-now",
    "sce-host-clock-zone",
    "sce-host-kv-get",
    "sce-host-kv-put",
    "sce-host-kv-put-if",
    "sce-host-kv-delete",
    "sce-host-kv-next-key",
    "sce-host-notify-permission",
    "sce-host-notify-request-permission",
    "sce-host-notify-post",
    "sce-host-notify-cancel",
    "sce-host-http-fetch",
    exchange::HTTP_EXCHANGE,
    MODEL_GENERATE,
    cose::SIGN1,
    cose::VERIFY1,
    cose::ENCRYPT0,
    cose::DECRYPT0,
    cose::KEY_DERIVE,
    keys::RANDOM_BYTES,
    keys::MAC,
    keys::MAC_VERIFY,
    keys::KEY_GENERATE,
    keys::KEY_PUBLIC,
    keys::KEY_RETIRE,
    credentials::CREDENTIAL_ISSUE,
    credentials::CREDENTIAL_REVOKE,
    audit::AUDIT_APPEND,
    journal::JOURNAL_READ,
    password::PASSWORD_HASH,
    password::PASSWORD_VERIFY,
    keys::KEY_IMPORT,
    blobs::BLOB_PUT,
    blobs::BLOB_READ,
    blobs::BLOB_RELEASE,
];

/// The fields of each request the library marks `sce:sensitivity="secret"`
/// (`sce:std/host/*_request.scxml`), by operation: what the host records of a
/// start as `sce-secret` (`ReferenceHost::take_starts`), so that it keeps none
/// of them past the start (docs/adr/0183, D8; docs/adr/0193, D6).
const SECRET_FIELDS: [(&str, &[&str]); 4] = [
    (cose::KEY_DERIVE, &["secret"]),
    (password::PASSWORD_HASH, &["password"]),
    (password::PASSWORD_VERIFY, &["password", "hash"]),
    (keys::KEY_IMPORT, &["material"]),
];

/// `params` as the host records a start of `operation`: each field
/// `SECRET_FIELDS` names for it as `sce-secret`, every other as given.
fn recorded(operation: &str, params: &Params) -> Params {
    let mut recorded = params.clone();
    if let Some((_, fields)) = SECRET_FIELDS.iter().find(|(of, _)| *of == operation) {
        for name in *fields {
            if let Some(value) = recorded.get_mut(*name) {
                *value = audit::SECRET_MARKER.to_string();
            }
        }
    }
    recorded
}

/// How a start reaches the host: as the first start of its invocation, or as
/// the start a restore makes again of an invocation that was running when its
/// session was saved (`restarted`, SCE Accepted Subset §2.15). Not a member of
/// the identity: both name one invocation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asked {
    /// The start the engine made when the `<invoke>`'s state was entered.
    First,
    /// The start a restore made again, with `restarted` set.
    Restarted,
}

/// How a start reaches the host ([`Asked`]), and the milliseconds its
/// invocation's `_sce_deadline_ms` left it when it started
/// (`sce_rust_runtime::HostInvokeRequest::deadline_ms`), `None` for no
/// deadline: what an operation that waits within its run reads its bound from
/// (docs/adr/0150, D6). `tenure` is the holding of the session that makes it,
/// `None` for a session no lease is held on: what the host keeps for the
/// invocation is kept in it. `blobs` are those of the session, `None` for one
/// whose references pass no door (`sce_rust_runtime::HostInvokeRequest::blobs`).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ask<'a> {
    pub(crate) asked: Asked,
    pub(crate) deadline_ms: Option<u64>,
    pub(crate) tenure: Option<&'a Tenure>,
    pub(crate) blobs: Option<&'a SessionBlobs>,
}

impl Ask<'_> {
    /// A first start with no deadline, of a session no lease is held on.
    pub(crate) const FIRST: Self = Ask {
        asked: Asked::First,
        deadline_ms: None,
        tenure: None,
        blobs: None,
    };
}

/// What a host answers a start with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The operation ended: the result record, as the JSON a completion
    /// carries. A failure is such a record whose `error` is a code of the
    /// operation's closed set (`failure`); the machine reads it as a field.
    Done(String),
    /// The host would not start it; the reason, as the JSON `error.execution`
    /// carries.
    Refuse(&'static str),
    /// The host has started it and answers later, or never.
    Hold,
}

/// What a start comes to under the host's lock ([`ReferenceHost::begin_for`]):
/// its answer, or a password's hash or verification, which is computed after
/// the lock is let go (docs/adr/0183, D7).
pub enum Begun {
    /// The start is answered.
    Answered(Outcome),
    /// The start is a hash or a verification still to compute.
    Started(password::Work),
}

impl Begun {
    /// The start's answer: the one it was given, or the one its work computes.
    pub fn finish(self) -> Outcome {
        match self {
            Begun::Answered(outcome) => outcome,
            Begun::Started(work) => work.finish(),
        }
    }
}

/// The refusal the specification gives an argument the operation does not
/// accept.
pub(crate) const INVALID_ARGUMENT: &str = r#"{"reason":"invalid_argument"}"#;

/// The standard host features' semantics, over a clock and a transport.
pub struct ReferenceHost<T: Transport> {
    pub(crate) clock: Box<dyn ClockSource + Send>,
    pub(crate) transport: T,
    /// The store of the key-value feature, the first result of each put-if by
    /// the identity of its invocation with it: the one the host was built with
    /// (docs/adr/0109, D13).
    pub(crate) kv: Arc<dyn KvStore>,
    /// The most keys the key-value store holds, set by the embedding; `None`
    /// for no bound.
    pub(crate) quota: Option<u64>,
    pub(crate) notifications: notify::Notifications,
    /// Failures to inject: the operation type to the code it fails with.
    pub(crate) faults: BTreeMap<String, String>,
    /// The invocations held and not yet answered, by id.
    pub(crate) held: Vec<String>,
    /// The invocations the host was told to stop, in the order told.
    pub(crate) cancelled: Vec<String>,
    /// The highest monotonic reading answered, which no answer goes below.
    pub(crate) monotonic_floor: i64,
    /// Every start the host was given, refused ones included, until taken.
    pub(crate) starts: Vec<Start>,
    /// Where a generation's text comes from: a scripted provider until the
    /// embedding gives another.
    pub(crate) provider: Box<dyn ModelProvider + Send>,
    /// The machine's table of answer schemas, which a generation's
    /// `answer_schema` is resolved through.
    pub(crate) answer_schemas: Vec<AnswerSchema>,
    /// The keys of signing, sealing and tagging the embedding configured.
    pub(crate) cose: cose::Keys,
    /// The keys the host generated and derived, in the key store it was given:
    /// in memory until the embedding gives another.
    pub(crate) keyring: Keyring,
    /// Where random bytes, a generated key and its id, the naming key of
    /// derived keys and each seal's nonce come from: the operating system
    /// until the embedding gives another.
    pub(crate) random: Box<dyn RandomSource + Send>,
    /// Where each seal's nonce comes from when the embedding gave a source of
    /// its own; none draws it from `random`.
    pub(crate) nonces: Option<Box<dyn NonceSource + Send>>,
    /// The pins and the bearer tokens the host keeps, each as its digest: in
    /// memory until the embedding gives another (docs/SCE_HOST_FEATURES.md,
    /// section 14).
    pub(crate) credentials: Arc<dyn CredentialStore>,
    /// The audit log the host appends to (docs/SCE_HOST_FEATURES.md, section
    /// 15): in memory until the embedding gives another.
    pub(crate) audit: Arc<dyn AuditStore>,
    /// The streams the host keeps, each with its policy; an append to another
    /// fails `unknown_stream`.
    pub(crate) audit_streams: audit::AuditStreams,
    /// The event journal the host reads pages of (docs/SCE_HOST_FEATURES.md,
    /// section 16; docs/adr/0114, D5): in memory, and empty, until the
    /// embedding gives the store its sessions keep their facts in.
    pub(crate) journal: Arc<dyn JournalStore>,
    /// The numbers of the named bounds of the records the host judges a
    /// request and its answer by: the library's until the embedding gives
    /// its build's (docs/adr/0109, D17).
    pub(crate) bounds: NamedBounds,
    /// What the host reports to (docs/adr/0109, D16): none until the
    /// embedding gives one.
    pub(crate) metrics: Option<Arc<dyn Metrics>>,
    /// What a password's hash costs and how many are computed at once, with
    /// the count of those in flight (docs/SCE_HOST_FEATURES.md, section 17):
    /// [`password::PasswordPolicy::STANDARD`] until the embedding gives another.
    pub(crate) passwords: password::Passwords,
    /// The requests of outbound exchanges, each kept under its invocation's
    /// identity before it is first sent (docs/adr/0150, D6): in memory until
    /// the embedding gives the store its sessions keep their checkpoints in.
    pub(crate) exchanges: Arc<dyn ExchangeStore>,
    /// What the deployment states of the servers its exchanges reach; a host
    /// given none does not serve `sce-host-http-exchange`.
    pub(crate) exchange_policy: Option<ExchangePolicy>,
    /// The secrets of the credentials its exchanges present, with the access
    /// tokens it obtained and the generation each refresh is written over
    /// (docs/adr/0150, D5): in memory until the embedding gives the store the
    /// processes that share its credentials share.
    pub(crate) outbound: Arc<dyn OutboundCredentialStore>,
    /// The credentials the deployment configured, by name; an exchange that
    /// names another fails `credential_refused`.
    pub(crate) outbound_credentials: BTreeMap<String, OutboundCredential>,
    /// The blobs of the store its sessions are kept in, and how much of them one
    /// session may have (docs/SCE_HOST_FEATURES.md, section 18): a host given none
    /// serves no operation of them, and streams no body of an exchange.
    pub(crate) blobs: Option<blobs::Served>,
}

/// A start the host was given: the operation, the invocation's id, the
/// session that started it, which start of its `<invoke>` it is, and the
/// request's parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub operation: String,
    pub id: String,
    pub session_id: String,
    pub start: u64,
    pub params: Params,
}

impl<T: Transport> ReferenceHost<T> {
    /// A host reading `clock` and carrying HTTP over `transport`, with an empty
    /// key-value store in memory, nothing posted, the notification permission
    /// undetermined, and no key. A host that stops forgets what its store held.
    pub fn new(clock: Box<dyn ClockSource + Send>, transport: T) -> Self {
        Self::with_kv_store(clock, transport, Arc::new(MemoryStore::new()))
    }

    /// [`Self::new`], with `store` as its key-value store: the store the
    /// program opened, durable when it is one (the session store's SQLite file,
    /// `sce_rust_session_store::SqliteStore`), in which the host keeps each
    /// put-if's first result with its write (docs/SCE_HOST_FEATURES.md
    /// section 3; docs/adr/0109, D13).
    pub fn with_kv_store(
        clock: Box<dyn ClockSource + Send>,
        transport: T,
        store: Arc<dyn KvStore>,
    ) -> Self {
        Self {
            clock,
            transport,
            kv: store,
            quota: None,
            notifications: notify::Notifications::default(),
            faults: BTreeMap::new(),
            held: Vec::new(),
            cancelled: Vec::new(),
            monotonic_floor: i64::MIN,
            starts: Vec::new(),
            provider: Box::new(ScriptedProvider::default()),
            answer_schemas: Vec::new(),
            cose: cose::Keys::default(),
            keyring: Keyring::in_memory(),
            random: Box::new(SystemRandom),
            nonces: None,
            credentials: Arc::new(MemoryCredentials::new()),
            audit: Arc::new(MemoryStore::new()),
            audit_streams: audit::AuditStreams::new(),
            journal: Arc::new(MemoryStore::new()),
            bounds: NamedBounds::LIBRARY,
            metrics: None,
            passwords: password::Passwords::default(),
            exchanges: Arc::new(MemoryStore::new()),
            exchange_policy: None,
            outbound: Arc::new(MemoryStore::new()),
            outbound_credentials: BTreeMap::new(),
            blobs: None,
        }
    }

    /// Report what the host does to `metrics` from here on (docs/adr/0109,
    /// D16): how long each start of an operation took to answer and the
    /// failure code of each that failed or was refused, by its type, and each
    /// entry appended to the audit log. A host given none reports nothing and
    /// reads no answer for it.
    pub fn set_metrics(&mut self, metrics: Arc<dyn Metrics>) {
        self.metrics = Some(metrics);
    }

    /// Append audit entries to `store` from here on: the store the program
    /// opened, durable when it is one (the session store's SQLite file), which
    /// keeps every row before the append answers (docs/SCE_HOST_FEATURES.md
    /// section 15). What the store held before is no longer the host's.
    pub fn set_audit_store(&mut self, store: Arc<dyn AuditStore>) {
        self.audit = store;
    }

    /// Keep the streams `streams` names, each with its policy, from here on, in
    /// place of those kept before; an append to another stream fails
    /// `unknown_stream`.
    pub fn set_audit_streams(&mut self, streams: audit::AuditStreams) {
        self.audit_streams = streams;
    }

    /// Read pages of the event journal from `store` from here on: the store the
    /// program opened, which the keyed pool's sessions append their facts to
    /// (docs/adr/0114, D1), durable when it is one (the session store's SQLite
    /// file, sealed under `Sealed` on a server). A host given none reads an
    /// empty journal.
    pub fn set_journal_store(&mut self, store: Arc<dyn JournalStore>) {
        self.journal = store;
    }

    /// The audit log the host appends to, which a reader verifies
    /// (`sce_rust_crypto::audit::verify`).
    pub fn audit_store(&self) -> &Arc<dyn AuditStore> {
        &self.audit
    }

    /// The public key of the host's audit key, which a reader of its log
    /// verifies the checkpoints under: [`KeyError::Unknown`] until the host
    /// signed a first checkpoint, which draws the key.
    pub fn audit_public_key(&self) -> Result<[u8; 32], KeyError> {
        self.keyring
            .public_key(sce_rust_crypto::keyring::AUDIT_SIGNING_KEY_ID)
    }

    /// What a reader finds `stream` of the host's audit log to be, under the
    /// host's audit key (`sce_rust_crypto::audit::verify`). Before the host
    /// signed a first checkpoint it holds no audit key, and a stream with no
    /// checkpoint is held to its chain alone.
    pub fn audit_verify(&self, stream: &str) -> Result<AuditVerdict, StoreFailure> {
        let public_key = self.audit_public_key().unwrap_or([0; 32]);
        sce_rust_crypto::audit::verify(self.audit.as_ref(), stream, &public_key)
    }

    /// Sign the head of every stream the host keeps unless a checkpoint is kept
    /// at it, at `now_ms`: what a host does at its orderly stop, so a
    /// truncation of the rows after the last periodic checkpoint is told.
    /// Answers each stream it signed, with the sequence.
    pub fn audit_stop(&mut self, now_ms: u64) -> Result<Vec<(String, u64)>, AuditError> {
        let mut writer = sce_rust_crypto::audit::Writer {
            store: &*self.audit,
            keyring: &self.keyring,
            random: &mut *self.random,
            now_ms,
        };
        let mut signed = Vec::new();
        for stream in self.audit_streams.keys() {
            if let Some(sequence) = writer.checkpoint_head(stream)? {
                signed.push((stream.clone(), sequence));
            }
        }
        Ok(signed)
    }

    /// Delete, from every stream the host keeps, the segments older than the
    /// stream's `retain_days` before `now_ms`, each through a checkpoint that
    /// anchors what remains; answers how many rows it deleted.
    pub fn audit_retain(&self, now_ms: u64) -> Result<u64, StoreFailure> {
        const DAY_MS: u64 = 86_400_000;
        let mut deleted = 0u64;
        for (stream, policy) in &self.audit_streams {
            let before =
                now_ms.saturating_sub(u64::from(policy.retain_days).saturating_mul(DAY_MS));
            deleted = deleted.saturating_add(sce_rust_crypto::audit::retain(
                self.audit.as_ref(),
                stream,
                before,
            )?);
        }
        Ok(deleted)
    }

    /// Keep the tokens the host issues, and revoke tokens and pins, in `store`
    /// from here on: the credential store the program opened, which its `https`
    /// server's authenticator reads too (docs/SCE_HOST_FEATURES.md section 14).
    /// What the store held before is no longer the host's.
    pub fn set_credentials(&mut self, store: Arc<dyn CredentialStore>) {
        self.credentials = store;
    }

    /// Sign, seal, tag and verify with `keys` from here on, in place of the
    /// keys configured before. The keys the host generated and derived are
    /// kept, under the ids it gave them; a key configured under an id of their
    /// namespace (`generated:`, `derived:`) is refused.
    pub fn set_cose_keys(&mut self, keys: CoseKeys) -> Result<(), ReservedKeyId> {
        self.cose.configure(keys)
    }

    /// Keep the keys the host generates and derives in `keyring` from here on:
    /// a key store the program opened, with the key-encryption key it holds
    /// (docs/SCE_HOST_FEATURES.md section 13). The keys of the key ring held
    /// before are no longer the host's.
    pub fn set_keyring(&mut self, keyring: Keyring) {
        self.keyring = keyring;
    }

    /// Draw random bytes, keys, key ids, the naming key of derived keys and,
    /// unless a nonce source was given, the nonce of each seal from `source`
    /// from here on, in place of the operating system's random source. A
    /// source that is not random gives known keys and nonces: it is for a test
    /// that holds the host to its bytes.
    pub fn set_random_source(&mut self, source: Box<dyn RandomSource + Send>) {
        self.random = source;
    }

    /// Draw the nonce of each seal from `source` from here on, in place of the
    /// host's random source. A source that gives one nonce twice under one key
    /// gives both plaintexts away: one that is not random is for a test that
    /// holds a seal to its bytes.
    pub fn set_nonce_source(&mut self, source: Box<dyn NonceSource + Send>) {
        self.nonces = Some(source);
    }

    /// Generate texts with `provider` from here on.
    pub fn set_model_provider(&mut self, provider: Box<dyn ModelProvider + Send>) {
        self.provider = provider;
    }

    /// Resolve a generation's `answer_schema` through `schemas`, the table of
    /// the machine this host serves (its generated `ANSWER_SCHEMAS`). A request
    /// that names an id the table does not hold is refused.
    pub fn set_answer_schemas(&mut self, schemas: &[AnswerSchema]) {
        self.answer_schemas = schemas.to_vec();
    }

    /// Judge requests and answers by `bounds` from here on: the numbers the
    /// build of the machine this host serves gave the records' named bounds,
    /// which the machine declares as `<Machine>Limits` (docs/adr/0109, D17;
    /// docs/adr/0150, D1). A request past one is refused, a verification or an
    /// opening whose payload or plaintext is past one answers as one that does
    /// not verify or open, and a response past one fails `response_too_large`.
    /// A host given none holds [`NamedBounds::LIBRARY`].
    pub fn set_named_bounds(&mut self, bounds: NamedBounds) {
        self.bounds = bounds;
    }

    /// Hash and verify passwords under `policy` from here on: the cost a hash
    /// is made at, the most a stored hash may ask, and how many are computed at
    /// once (docs/adr/0183, D3, D5 and D6). The hashes in flight keep the
    /// policy they began under, and count against the new bound until they end.
    pub fn set_password_policy(&mut self, policy: password::PasswordPolicy) {
        self.passwords.policy = policy;
    }

    /// The starts the host was given since this was last called, oldest first.
    /// Each field of a start its request marks secret (a password, a hash, a
    /// derivation's secret, a key's material to import) is recorded as
    /// `sce-secret`.
    pub fn take_starts(&mut self) -> Vec<Start> {
        std::mem::take(&mut self.starts)
    }

    /// The transport, for an embedding that scripts or reads it.
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Inject failures: each operation type named fails `unavailable` or with
    /// the code it maps to, once the request has been accepted. An empty map
    /// ends them.
    pub fn set_faults(&mut self, faults: BTreeMap<String, String>) {
        self.faults = faults;
    }

    /// Bound the store to `keys` keys; a write of a new key past it fails
    /// `quota_exceeded`.
    pub fn set_quota(&mut self, keys: usize) {
        self.quota = Some(u64::try_from(keys).unwrap_or(u64::MAX));
    }

    /// The notification permission, as the platform says it:
    /// `granted`, `denied` or `undetermined`.
    pub fn set_permission(&mut self, state: &str) {
        self.notifications.permission = state.to_string();
    }

    /// What the user chooses when asked: `granted`, `denied`, or `none` for a
    /// host with no user to ask.
    pub fn set_user_decision(&mut self, decision: &str) {
        self.notifications.user_decision = decision.to_string();
    }

    /// The store's keys and values, in key order, or why the store could not
    /// list them.
    pub fn store_entries(&self) -> Result<Vec<(String, String)>, StoreFailure> {
        kv::entries(self.kv.as_ref())
    }

    /// The key-value store the host was built with.
    pub fn kv_store(&self) -> &Arc<dyn KvStore> {
        &self.kv
    }

    /// The ids of the waiting notifications, in the order posted.
    pub fn waiting(&self) -> Vec<String> {
        self.notifications
            .waiting
            .iter()
            .map(|n| n.id.clone())
            .collect()
    }

    /// The ids of the shown notifications, in the order posted.
    pub fn shown(&self) -> Vec<String> {
        self.notifications
            .shown
            .iter()
            .map(|n| n.id.clone())
            .collect()
    }

    /// The invocations the host was told to stop, in the order told.
    pub fn cancelled(&self) -> &[String] {
        &self.cancelled
    }

    /// Serve `sce-host-http-exchange` under `policy` from here on (docs/adr/0150,
    /// D6): the time the servers its exchanges reach keep an idempotency key,
    /// which the deployment states and a host does not guess, and the spread
    /// of each wait. A host given none does not serve the operation.
    pub fn set_exchange_policy(&mut self, policy: ExchangePolicy) {
        self.exchange_policy = Some(policy);
    }

    /// Keep the request of each outbound exchange in `store` from here on: the
    /// store the program keeps its sessions' checkpoints in, so that a restore
    /// finds a request wherever it finds the checkpoint (docs/adr/0150, D6). For
    /// a session a pool holds in a [`Tenure`], a request is kept until the write
    /// that keeps the end of its exchange (its amendment of 2026-12-27), and for
    /// any other until its session is removed.
    pub fn set_exchange_store(&mut self, store: Arc<dyn ExchangeStore>) {
        self.exchanges = store;
    }

    /// Serve the operations on blobs, and stream the bodies of exchanges from them
    /// and into them, over `blobs` from here on (docs/SCE_HOST_FEATURES.md, section
    /// 18; docs/adr/0150, D2 and D3). Their store is the one its exchanges are kept
    /// in ([`Self::set_exchange_store`]): a result is kept there with the grant of
    /// the blob it names, in one write. `blob_bytes` is the most bytes the blobs of
    /// one session may have together, each counted once: the deployment's number,
    /// which has no default.
    pub fn set_blobs(&mut self, blobs: Arc<HostBlobs>, blob_bytes: u64) {
        self.blobs = Some(blobs::Served::new(blobs, blob_bytes));
    }

    /// Present `credentials` to the servers of `sce-host-http-exchange` from
    /// here on, each by its name, in place of those configured before
    /// (docs/adr/0150, D5). Their secrets are in the outbound credential store
    /// ([`Self::set_outbound_credential_store`], [`provision_credential`],
    /// [`keep_credential_provisioned`]).
    pub fn set_outbound_credentials(
        &mut self,
        credentials: impl IntoIterator<Item = OutboundCredential>,
    ) {
        self.outbound_credentials = credentials
            .into_iter()
            .map(|credential| (credential.name().to_string(), credential))
            .collect();
    }

    /// Keep the secrets of the outbound credentials in `store` from here on:
    /// one every process that presents them shares, so that a refresh token
    /// is redeemed once among them, sealed at rest
    /// (`sce_rust_crypto::sealed::Sealed`; docs/adr/0150, D5).
    pub fn set_outbound_credential_store(&mut self, store: Arc<dyn OutboundCredentialStore>) {
        self.outbound = store;
    }

    /// Whether the host serves `operation`: a standard type, and, for
    /// `sce-host-http-exchange`, a host given its policy
    /// ([`Self::set_exchange_policy`]), and for an operation on blobs one given
    /// them ([`Self::set_blobs`]).
    pub fn serves(&self, operation: &str) -> bool {
        TYPES.contains(&operation)
            && match operation {
                exchange::HTTP_EXCHANGE => self.exchange_policy.is_some(),
                of_blobs if blobs::OPERATIONS.contains(&of_blobs) => self.blobs.is_some(),
                _ => true,
            }
    }

    /// Start the operation `operation` of `invocation` with `params`.
    ///
    /// `None` for a type the host does not serve ([`Self::serves`]): it serves
    /// none of it. Otherwise the arguments are judged first (a refusal
    /// starts nothing), then a failure the embedding injected, then the
    /// operation itself.
    ///
    /// A put-if whose invocation was answered before is answered with that first
    /// result, a failure included, and changes nothing: the engine starts a
    /// running invocation again under the same identity when it restores a
    /// state saved before the answer was taken (docs/adr/0107, D4), and the
    /// write it asked for was made once. The store keeps the first result in
    /// the transaction of the write (docs/adr/0109, D13), so a durable store
    /// answers it after the host's process stopped, whether it stopped before
    /// or after the answer left.
    pub fn start(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
    ) -> Option<Outcome> {
        self.start_for(operation, invocation, params, None)
    }

    /// [`Self::start`] for the start a restore makes of an invocation that was
    /// running when its session was saved (`restarted`, SCE Accepted Subset
    /// §2.15): the same invocation asked a second time, which the process that
    /// saved the session may already have carried out. An exchange of
    /// `sce-host-http-fetch` whose method is `POST` or `PATCH` is not sent
    /// again and completes `outcome_unknown`; every other start is answered as
    /// [`Self::start`] answers it (docs/adr/0150, D6).
    pub fn restart(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
    ) -> Option<Outcome> {
        let ask = Ask {
            asked: Asked::Restarted,
            ..Ask::FIRST
        };
        Some(
            self.begin_as(operation, invocation, params, None, ask)?
                .finish(),
        )
    }

    /// [`Self::start`] for an invocation whose `_sce_deadline_ms` left it
    /// `deadline_ms` when it started: an exchange makes no wait that would end
    /// past it (docs/adr/0150, D6).
    pub fn start_within(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
        deadline_ms: u64,
    ) -> Option<Outcome> {
        let ask = Ask {
            deadline_ms: Some(deadline_ms),
            ..Ask::FIRST
        };
        Some(
            self.begin_as(operation, invocation, params, None, ask)?
                .finish(),
        )
    }

    /// [`Self::start`] for an invocation of a session whose blobs are `blobs`: what
    /// the engine hands its invoker as `HostInvokeRequest::blobs`.
    pub fn start_holding(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
        blobs: &SessionBlobs,
    ) -> Option<Outcome> {
        let ask = Ask {
            blobs: Some(blobs),
            ..Ask::FIRST
        };
        Some(
            self.begin_as(operation, invocation, params, None, ask)?
                .finish(),
        )
    }

    /// The exchange of `params`, the fields of a request of
    /// `sce-host-http-exchange`, that the world of a seam makes for `call`, the
    /// call its engine handed it (docs/adr/0243, D1): refused, kept, keyed,
    /// sent again and answered as one a document starts
    /// (docs/SCE_HOST_FEATURES.md, section 5), under the identity of the call.
    /// For a call made for the entry of a journal (D6) every start of the call
    /// for the entry is one operation: it sends the request the first kept,
    /// whatever `params` states now, under one key, until the session leaves the
    /// entry. `deadline_ms` is what the call may wait within, the exchange
    /// making no wait that would end past it.
    ///
    /// `tenure` is the holding of the session that makes the call, which its
    /// pool hands the factory of its machine (docs/adr/0150, the amendment of
    /// 2026-12-27): the request is kept under the session's lease, and a call
    /// whose session another process took over completes `unavailable` and is
    /// not sent. `None` is for a session no lease is held on.
    ///
    /// [`Exchanged::of`] reads the answer for the world. `None` for a host
    /// given no policy ([`Self::set_exchange_policy`]), which serves no
    /// exchange. A transport that has not answered is [`Outcome::Hold`]: one
    /// that serves worlds answers every exchange.
    pub fn exchange_for(
        &mut self,
        call: &CallIdentity,
        tenure: Option<&Tenure>,
        params: &Params,
        deadline_ms: Option<u64>,
    ) -> Option<Outcome> {
        if !self.serves(HTTP_EXCHANGE) {
            return None;
        }
        let began = Instant::now();
        let id = call.named();
        let outcome = if exchange::refuses(params, &self.bounds, &self.outbound_credentials) {
            Outcome::Refuse(INVALID_ARGUMENT)
        } else if let Some(code) = self.faults.get(HTTP_EXCHANGE) {
            sce_rust_runtime::sce_log_info!("{HTTP_EXCHANGE} {id}: fails {code}, injected");
            failure(HTTP_EXCHANGE, code)
        } else {
            let ask = Ask {
                deadline_ms,
                tenure,
                ..Ask::FIRST
            };
            exchange::perform(self, &call.operation(), &id, params, ask)
        };
        report_to(self.metrics.as_ref(), HTTP_EXCHANGE, &outcome, began);
        Some(outcome)
    }

    /// [`Self::start`] for an invocation started in a run made for `acting`, the
    /// person the engine lends its invoker as it starts it
    /// (`EngineState::register_invoker_for`, docs/adr/0116, D7), or for nobody:
    /// an operation that records who did what, the audit log's append, records
    /// its work as done for them.
    pub fn start_for(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
        acting: Option<&sce_rust_runtime::Principal>,
    ) -> Option<Outcome> {
        Some(
            self.begin_for(operation, invocation, params, acting)?
                .finish(),
        )
    }

    /// [`Self::start`] as far as the host's state takes it: the answer of
    /// every start but a password's hash or verification that passed its
    /// judgement, which is the [`password::Work`] its [`Begun::finish`]
    /// computes, apart from the host (docs/adr/0183, D7). An embedding that
    /// holds the host behind a lock begins under it and finishes after it lets
    /// it go, as [`serve`] does.
    pub fn begin(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
    ) -> Option<Begun> {
        self.begin_for(operation, invocation, params, None)
    }

    /// [`Self::begin`] for an invocation started in a run made for `acting`,
    /// as [`Self::start_for`] is.
    pub fn begin_for(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
        acting: Option<&sce_rust_runtime::Principal>,
    ) -> Option<Begun> {
        self.begin_as(operation, invocation, params, acting, Ask::FIRST)
    }

    /// [`Self::begin_for`] for a start asked as `ask` says: a first start, or
    /// the start a restore makes again ([`Self::restart`]), within the
    /// deadline it carries.
    pub(crate) fn begin_as(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
        acting: Option<&sce_rust_runtime::Principal>,
        ask: Ask<'_>,
    ) -> Option<Begun> {
        if !self.serves(operation) {
            return None;
        }
        let began = Instant::now();
        let begun = self.answer(operation, invocation, params, acting, ask, began);
        if let Begun::Answered(outcome) = &begun {
            report_to(self.metrics.as_ref(), operation, outcome, began);
        }
        Some(begun)
    }

    /// The answer to a start of `operation`, a standard type, as [`Self::start`]
    /// describes it, or the work a password's start computes after it.
    fn answer(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
        acting: Option<&sce_rust_runtime::Principal>,
        ask: Ask<'_>,
        began: Instant,
    ) -> Begun {
        let id = invocation.id.as_str();
        self.starts.push(Start {
            operation: operation.to_string(),
            id: id.to_string(),
            session_id: invocation.session_id.clone(),
            start: invocation.start,
            params: recorded(operation, params),
        });
        if operation == kv::PUT_IF {
            if let Some(first) = kv::first(self, invocation) {
                sce_rust_runtime::sce_log_info!(
                    "{operation} {id}: start {} of session {} repeated, answered as first",
                    invocation.start,
                    invocation.session_id
                );
                return Begun::Answered(first);
            }
        }
        self.perform(operation, invocation, params, acting, ask, began)
    }

    /// The operation itself, as [`Self::start`] describes it, for a start that is
    /// not a repeat.
    fn perform(
        &mut self,
        operation: &str,
        invocation: &Invocation,
        params: &Params,
        acting: Option<&sce_rust_runtime::Principal>,
        ask: Ask<'_>,
        began: Instant,
    ) -> Begun {
        let id = invocation.id.as_str();
        let argument = |name: &str| params.get(name).map(String::as_str).unwrap_or("");
        let refused = match operation {
            "sce-host-kv-get" | "sce-host-kv-delete" => !kv::valid_key(argument("key")),
            "sce-host-kv-put" => !kv::valid_key(argument("key")),
            "sce-host-kv-put-if" => {
                !kv::valid_key(argument("key")) || !kv::valid_version(argument("expected_version"))
            }
            "sce-host-notify-post" | "sce-host-notify-cancel" => argument("id").is_empty(),
            "sce-host-http-fetch" => !http::acceptable(
                argument("method"),
                argument("url"),
                argument("headers"),
                argument("body"),
                &self.bounds,
            ),
            exchange::HTTP_EXCHANGE => {
                exchange::refuses(params, &self.bounds, &self.outbound_credentials)
            }
            MODEL_GENERATE => model::refuses(&self.answer_schemas, id, params),
            signing_or_sealing if cose::OPERATIONS.contains(&signing_or_sealing) => {
                cose::refuses(signing_or_sealing, params, &self.bounds)
            }
            of_keys if keys::OPERATIONS.contains(&of_keys) => {
                keys::refuses(of_keys, params, &self.bounds)
            }
            of_credentials if credentials::OPERATIONS.contains(&of_credentials) => {
                credentials::refuses(of_credentials, params)
            }
            audit::AUDIT_APPEND => audit::refuses(params),
            journal::JOURNAL_READ => journal::refuses(params, &self.bounds),
            of_passwords if password::OPERATIONS.contains(&of_passwords) => {
                password::refuses(params)
            }
            of_blobs if blobs::OPERATIONS.contains(&of_blobs) => {
                blobs::refuses(of_blobs, params, &self.bounds)
            }
            _ => false,
        };
        if refused {
            return Begun::Answered(Outcome::Refuse(INVALID_ARGUMENT));
        }
        if let Some(code) = self.faults.get(operation) {
            sce_rust_runtime::sce_log_info!("{operation} {id}: fails {code}, injected");
            // A put-if's failure is its first result too, which a repeat is
            // answered with (docs/SCE_HOST_FEATURES.md section 3).
            if operation == kv::PUT_IF {
                return Begun::Answered(kv::keep_failure(self, invocation, code));
            }
            return Begun::Answered(failure(operation, code));
        }
        if password::OPERATIONS.contains(&operation) {
            return password::begin(self, operation, invocation, params, began);
        }
        Begun::Answered(match operation {
            "sce-host-clock-now" => clock::now(self),
            "sce-host-clock-zone" => clock::zone(self),
            "sce-host-kv-get" => kv::get(self, argument("key")),
            "sce-host-kv-put" => kv::put(self, argument("key"), argument("value")),
            kv::PUT_IF => kv::put_if(
                self,
                invocation,
                argument("key"),
                argument("value"),
                argument("expected_version"),
            ),
            "sce-host-kv-delete" => kv::delete(self, argument("key")),
            "sce-host-kv-next-key" => kv::next_key(self, argument("after"), argument("prefix")),
            "sce-host-notify-permission" => notify::permission(self),
            "sce-host-notify-request-permission" => notify::request_permission(self),
            "sce-host-notify-post" => notify::post(
                self,
                argument("id"),
                argument("title"),
                argument("body"),
                argument("at_ms"),
            ),
            "sce-host-notify-cancel" => notify::cancel(self, argument("id")),
            "sce-host-http-fetch" => http::fetch(
                self,
                id,
                argument("method"),
                argument("url"),
                argument("headers"),
                argument("body"),
                ask.asked,
            ),
            exchange::HTTP_EXCHANGE => {
                let identity = invocation.identity().into();
                exchange::perform(self, &identity, id, params, ask)
            }
            MODEL_GENERATE => model::generate(self, id, params),
            signing_or_sealing if cose::OPERATIONS.contains(&signing_or_sealing) => {
                cose::perform(self, signing_or_sealing, params)
            }
            of_keys if keys::OPERATIONS.contains(&of_keys) => {
                keys::perform(self, of_keys, invocation, params)
            }
            of_credentials if credentials::OPERATIONS.contains(&of_credentials) => {
                credentials::perform(self, of_credentials, invocation, params)
            }
            audit::AUDIT_APPEND => audit::perform(self, invocation, params, acting),
            journal::JOURNAL_READ => journal::perform(self, params),
            of_blobs if blobs::OPERATIONS.contains(&of_blobs) => {
                blobs::perform(self, of_blobs, invocation, params, ask)
            }
            _ => unreachable!("the type was checked against TYPES"),
        })
    }

    /// The host is told to stop invocation `id`, because its state exited or its
    /// deadline passed. What it held for it is dropped.
    pub fn cancel(&mut self, id: &str) {
        self.held.retain(|held| held != id);
        self.cancelled.push(id.to_string());
    }
}

/// Report to `metrics` what the start of `operation`, begun at `began`, came
/// to (docs/adr/0109, D16): how long it took to answer, and the code of a
/// failure or a refusal. A start the host holds is answered later or never,
/// and is not measured; a password's start is measured when its work ends.
pub(crate) fn report_to(
    metrics: Option<&Arc<dyn Metrics>>,
    operation: &str,
    outcome: &Outcome,
    began: Instant,
) {
    let (Some(metrics), Some(measured)) = (metrics, HostOperation::of(operation)) else {
        return;
    };
    let code = match outcome {
        Outcome::Hold => return,
        Outcome::Refuse(reason) => Some(member_text(reason, "reason").unwrap_or_default()),
        Outcome::Done(data) => member_text(data, "error").filter(|code| !code.is_empty()),
    };
    metrics.observe(
        Histogram::HostOperationDuration {
            operation: measured,
        },
        began.elapsed().as_secs_f64(),
    );
    if let Some(code) = code {
        metrics.count(
            Counter::HostOperationFailures {
                operation: measured,
                code: HostFailure::of(&code),
            },
            1,
        );
    }
}

/// The text member `name` of the JSON object `json`: a failure's `error` in a
/// result record, or a refusal's `reason`. `None` when `json` is no object, or
/// the member is no text.
fn member_text(json: &str, name: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(json)
        .ok()?
        .get(name)?
        .as_str()
        .map(str::to_string)
}

/// A result record as the JSON a completion carries, its `error` empty. A
/// 64-bit integer is written as the text of its digits, as a payload's reader
/// takes it.
pub(crate) fn record(fields: serde_json::Value) -> Outcome {
    let mut object = serde_json::Map::new();
    object.insert(
        "error".to_string(),
        serde_json::Value::String(String::new()),
    );
    if let serde_json::Value::Object(fields) = fields {
        object.extend(fields);
    }
    Outcome::Done(serde_json::Value::Object(object).to_string())
}

/// The failure `code` of `operation`: its result record with the fields at their
/// zero and `error` the code, so a machine reads the failure as a typed field.
pub(crate) fn failure(operation: &str, code: &str) -> Outcome {
    let zero = match operation {
        "sce-host-clock-now" => serde_json::json!({ "utc_ms": "0", "monotonic_ms": "0" }),
        "sce-host-clock-zone" => serde_json::json!({ "zone_id": "", "utc_offset_s": 0 }),
        "sce-host-kv-get" => serde_json::json!({ "found": false, "value": "", "version": "0" }),
        "sce-host-kv-put" => serde_json::json!({ "replaced": false }),
        "sce-host-kv-put-if" => serde_json::json!({ "written": false, "version": "0" }),
        "sce-host-kv-delete" | "sce-host-notify-cancel" => serde_json::json!({ "existed": false }),
        "sce-host-kv-next-key" => serde_json::json!({ "found": false, "key": "" }),
        "sce-host-notify-permission" | "sce-host-notify-request-permission" => {
            serde_json::json!({ "state": "" })
        }
        "sce-host-notify-post" => serde_json::json!({ "status": "" }),
        "sce-host-http-fetch" => serde_json::json!({ "status": 0, "headers": "", "body": "" }),
        exchange::HTTP_EXCHANGE => exchange::zero(0),
        MODEL_GENERATE => serde_json::json!({
            "text": "",
            "constrained": false,
            "model": "",
            "prompt_tokens": 0,
            "answer_tokens": 0,
            "finish": "",
        }),
        cose::SIGN1 | cose::ENCRYPT0 => serde_json::json!({ "cose": "" }),
        cose::VERIFY1 => serde_json::json!({ "valid": false, "key_id": "", "payload": "" }),
        cose::DECRYPT0 => serde_json::json!({ "opened": false, "plaintext": "" }),
        cose::KEY_DERIVE | keys::KEY_GENERATE | keys::KEY_IMPORT => {
            serde_json::json!({ "key_id": "" })
        }
        keys::RANDOM_BYTES => serde_json::json!({ "bytes": "" }),
        keys::MAC => serde_json::json!({ "tag": "" }),
        keys::MAC_VERIFY => serde_json::json!({ "valid": false }),
        keys::KEY_PUBLIC => serde_json::json!({ "cose_key": "" }),
        keys::KEY_RETIRE => serde_json::json!({ "retired": false }),
        credentials::CREDENTIAL_ISSUE => serde_json::json!({ "token": "" }),
        credentials::CREDENTIAL_REVOKE => serde_json::json!({ "revoked": 0 }),
        audit::AUDIT_APPEND => serde_json::json!({ "sequence": "0" }),
        journal::JOURNAL_READ => {
            serde_json::json!({ "horizon": "0", "as_of_position": "0", "entries": "" })
        }
        password::PASSWORD_HASH => serde_json::json!({ "hash": "" }),
        password::PASSWORD_VERIFY => serde_json::json!({ "valid": false, "rehash": false }),
        blobs::BLOB_PUT => serde_json::json!({ "blob": blobs::field(&BlobRef::default()) }),
        blobs::BLOB_READ => serde_json::json!({ "bytes": "" }),
        blobs::BLOB_RELEASE => serde_json::json!({ "released": false }),
        other => unreachable!("`{other}` is not a standard host operation"),
    };
    let Outcome::Done(text) = record(zero) else {
        unreachable!("a record is a completion")
    };
    let mut object: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&text).expect("a record is JSON");
    object.insert(
        "error".to_string(),
        serde_json::Value::String(code.to_string()),
    );
    Outcome::Done(serde_json::Value::Object(object).to_string())
}
