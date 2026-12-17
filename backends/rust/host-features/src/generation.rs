// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The world of the standard seam `sce:std/model/generation.scxml`
//! (docs/adr/0239): the host's configuration of its providers, the checkers
//! of the schemas it names, and the record of every call, behind the world
//! calls the seam declares.
//!
//! [`GenerationHost`] answers each world call by the seam's name
//! ([`admit`](GenerationHost::admit), [`send`](GenerationHost::send),
//! [`model`](GenerationHost::model), [`model_version`](GenerationHost::model_version),
//! [`answer`](GenerationHost::answer), [`check`](GenerationHost::check)), so a
//! body of the seam's world is one line a call over it. It knows no generated
//! code: a deployment's world implements the generated trait by handing each
//! call here.
//!
//! A provider is a row of the configuration ([`ProviderConfig`]) and the
//! adapter that speaks its protocol ([`GenerationProvider`]). The adapter is
//! handed the credential's handle and never a secret: the transport that sends
//! resolves the handle, to the provider's origin only (docs/adr/0150, D5). No
//! adapter here reaches a network; [`ScriptedGenerationProvider`] answers what
//! a test wrote.
//!
//! What leaves is the input, the text of a value of the input schema the call
//! names, and nothing else; an input schema with a field marked
//! [`FieldMark::Secret`] sends nothing. Every call is recorded
//! ([`CallRecord`]) with the names of the fields that left and never their
//! values.

use std::collections::{BTreeMap, VecDeque};

use crate::{ANSWER_MAX_BYTES, TEMPERATURE_MAX_MILLI};

/// The bound of `provider`, in bytes.
pub const PROVIDER_MAX_BYTES: usize = 64;
/// The bound of `instruction` (`model_prompt`), in bytes.
pub const INSTRUCTION_MAX_BYTES: usize = 8192;
/// The bound of `input` (`model_input`), in bytes.
pub const INPUT_MAX_BYTES: usize = 16384;
/// The bound of a schema's id, in bytes.
pub const SCHEMA_ID_MAX_BYTES: usize = 128;
/// The bound of `model`, in bytes.
pub const MODEL_MAX_BYTES: usize = 128;
/// The bound of `model_version`, in bytes.
pub const MODEL_VERSION_MAX_BYTES: usize = 64;
/// The most milliseconds a call may wait: ten minutes.
pub const WITHIN_MAX_MS: u32 = 600_000;

/// What became of a generation: `sce:std/model/generation_outcome.scxml`,
/// variant for variant and value for value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum GenerationOutcome {
    InvalidArgument = 0,
    UnknownProvider = 1,
    Busy = 2,
    TooLarge = 3,
    TimedOut = 4,
    ProviderUnreachable = 5,
    ProviderRefused = 6,
    SchemaNotMet = 7,
    Answered = 8,
}

impl GenerationOutcome {
    /// Every variant, in the order of the document.
    pub const ALL: [GenerationOutcome; 9] = [
        GenerationOutcome::InvalidArgument,
        GenerationOutcome::UnknownProvider,
        GenerationOutcome::Busy,
        GenerationOutcome::TooLarge,
        GenerationOutcome::TimedOut,
        GenerationOutcome::ProviderUnreachable,
        GenerationOutcome::ProviderRefused,
        GenerationOutcome::SchemaNotMet,
        GenerationOutcome::Answered,
    ];

    /// The variant's name in the document.
    pub fn name(self) -> &'static str {
        match self {
            GenerationOutcome::InvalidArgument => "invalid_argument",
            GenerationOutcome::UnknownProvider => "unknown_provider",
            GenerationOutcome::Busy => "busy",
            GenerationOutcome::TooLarge => "too_large",
            GenerationOutcome::TimedOut => "timed_out",
            GenerationOutcome::ProviderUnreachable => "provider_unreachable",
            GenerationOutcome::ProviderRefused => "provider_refused",
            GenerationOutcome::SchemaNotMet => "schema_not_met",
            GenerationOutcome::Answered => "answered",
        }
    }
}

/// The mark a field of an input schema carries (docs/adr/0109, D14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldMark {
    /// No mark.
    Plain,
    /// `sce:sensitivity="personal"`: it may leave where the document's input
    /// schema holds it, and the record of the call names it.
    Personal,
    /// `sce:sensitivity="secret"`: it never leaves, so a schema that holds one
    /// sends nothing.
    Secret,
}

/// Whether a text is a value of a schema: the reading of one schema, which
/// the build writes from the schema document (docs/adr/0239, order step 6)
/// and a deployment registers until then.
pub type SchemaChecker = Box<dyn Fn(&str) -> bool + Send>;

/// A schema an input is a value of: its id, its fields with their marks, and
/// its checker.
pub struct InputSchema {
    pub id: String,
    pub fields: Vec<(String, FieldMark)>,
    pub checker: SchemaChecker,
}

impl InputSchema {
    /// Whether a field of the schema is marked secret.
    fn holds_a_secret(&self) -> bool {
        self.fields
            .iter()
            .any(|(_, mark)| *mark == FieldMark::Secret)
    }
}

/// A provider as the host's configuration names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderConfig {
    /// The id a document names it by.
    pub id: String,
    /// The model the host asks of it.
    pub model: String,
    /// The version of the model the configuration expects, answered where the
    /// provider names none.
    pub model_version: String,
    /// The handle of its credential (docs/adr/0150, D5), resolved by the
    /// transport when it sends; empty for a provider that takes none.
    pub credential: String,
    /// The most bytes of input it takes.
    pub input_max_bytes: usize,
}

/// What a provider is asked: the call's parameters, the model of the
/// provider's configuration and the handle of its credential.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProviderRequest<'a> {
    pub model: &'a str,
    pub credential: &'a str,
    pub instruction: &'a str,
    pub input: &'a str,
    pub input_schema: &'a str,
    pub answer_schema: &'a str,
    pub max_tokens: u32,
    pub temperature_milli: u16,
    pub within_ms: u32,
}

/// How a provider declined to answer, in the closed set of the seam: its
/// adapter maps the provider's own words onto these (docs/adr/0239, D3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProviderRefusal {
    Busy,
    TooLarge,
    TimedOut,
    Unreachable,
    Refused,
}

impl ProviderRefusal {
    /// The outcome of the seam it is.
    pub fn outcome(self) -> GenerationOutcome {
        match self {
            ProviderRefusal::Busy => GenerationOutcome::Busy,
            ProviderRefusal::TooLarge => GenerationOutcome::TooLarge,
            ProviderRefusal::TimedOut => GenerationOutcome::TimedOut,
            ProviderRefusal::Unreachable => GenerationOutcome::ProviderUnreachable,
            ProviderRefusal::Refused => GenerationOutcome::ProviderRefused,
        }
    }
}

/// What a provider made of a request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProviderAnswer {
    /// Its text, and the version of the model it says answered, if it says.
    Answered {
        text: String,
        model_version: Option<String>,
    },
    /// One refusal.
    Refused(ProviderRefusal),
}

/// The adapter of a provider's protocol: one exchange, its text or one
/// refusal. An adapter of a real provider speaks over the exchange of
/// docs/adr/0150; none here does.
pub trait GenerationProvider: Send {
    fn generate(&mut self, request: &ProviderRequest<'_>) -> ProviderAnswer;
}

/// A request as a scripted provider received it, owned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReceivedRequest {
    pub model: String,
    pub credential: String,
    pub instruction: String,
    pub input: String,
    pub input_schema: String,
    pub answer_schema: String,
    pub max_tokens: u32,
    pub temperature_milli: u16,
    pub within_ms: u32,
}

/// A provider that answers what it was told, one answer a request, in order,
/// and keeps every request it received. With nothing left to answer it is
/// unreachable. It reaches no network.
#[derive(Debug, Clone, Default)]
pub struct ScriptedGenerationProvider {
    pub answers: VecDeque<ProviderAnswer>,
    pub received: Vec<ReceivedRequest>,
}

impl ScriptedGenerationProvider {
    /// A provider that gives `answers`, in order.
    pub fn new(answers: impl IntoIterator<Item = ProviderAnswer>) -> Self {
        Self {
            answers: answers.into_iter().collect(),
            received: Vec::new(),
        }
    }
}

impl GenerationProvider for ScriptedGenerationProvider {
    fn generate(&mut self, request: &ProviderRequest<'_>) -> ProviderAnswer {
        self.received.push(ReceivedRequest {
            model: request.model.to_string(),
            credential: request.credential.to_string(),
            instruction: request.instruction.to_string(),
            input: request.input.to_string(),
            input_schema: request.input_schema.to_string(),
            answer_schema: request.answer_schema.to_string(),
            max_tokens: request.max_tokens,
            temperature_milli: request.temperature_milli,
            within_ms: request.within_ms,
        });
        self.answers
            .pop_front()
            .unwrap_or(ProviderAnswer::Refused(ProviderRefusal::Unreachable))
    }
}

/// The parameters of one call of `generate`, as the world calls `admit` and
/// `send` take them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GenerationCall<'a> {
    pub provider: &'a str,
    pub instruction: &'a str,
    pub input: &'a str,
    pub input_schema: &'a str,
    pub answer_schema: &'a str,
    pub max_tokens: u32,
    pub temperature_milli: u16,
    pub within_ms: u32,
}

impl GenerationCall<'_> {
    /// Whether the call keeps every bound of the seam's parameters: each text
    /// named by a name within its bound, a count of tokens, a temperature of
    /// at most 2000 thousandths, and a wait of one millisecond to ten minutes.
    pub fn within_bounds(&self) -> bool {
        let named = |text: &str, max: usize| !text.is_empty() && text.len() <= max;
        named(self.provider, PROVIDER_MAX_BYTES)
            && named(self.instruction, INSTRUCTION_MAX_BYTES)
            && named(self.input, INPUT_MAX_BYTES)
            && named(self.input_schema, SCHEMA_ID_MAX_BYTES)
            && named(self.answer_schema, SCHEMA_ID_MAX_BYTES)
            && self.max_tokens != 0
            && u32::from(self.temperature_milli) <= TEMPERATURE_MAX_MILLI
            && (1..=WITHIN_MAX_MS).contains(&self.within_ms)
    }
}

/// The record of one call: what left, for whom, and what became of it. It
/// holds the names of the fields that left and no value of the input, no
/// text of the answer and no credential.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallRecord {
    pub provider: String,
    pub model: String,
    pub model_version: String,
    pub input_schema: String,
    /// The fields of the input that left, by name, sorted; empty when
    /// nothing was sent.
    pub fields: Vec<String>,
    pub sent: bool,
    pub outcome: GenerationOutcome,
}

/// A provider of the configuration with its adapter.
struct Provider {
    config: ProviderConfig,
    adapter: Box<dyn GenerationProvider>,
}

/// The world of `sce:std/model/generation.scxml`.
#[derive(Default)]
pub struct GenerationHost {
    providers: BTreeMap<String, Provider>,
    input_schemas: BTreeMap<String, InputSchema>,
    answer_schemas: BTreeMap<String, SchemaChecker>,
    /// The fields of the call admitted and not yet sent.
    admitted: Option<Vec<String>>,
    /// The provider's text that awaits its check.
    pending: Option<String>,
    model: String,
    model_version: String,
    log: Vec<CallRecord>,
}

impl GenerationHost {
    /// A host of no provider and no schema.
    pub fn new() -> Self {
        Self::default()
    }

    /// Configure a provider, replacing one of the same id.
    pub fn configure(&mut self, config: ProviderConfig, adapter: Box<dyn GenerationProvider>) {
        self.providers
            .insert(config.id.clone(), Provider { config, adapter });
    }

    /// Hold an input schema, replacing one of the same id.
    pub fn hold_input_schema(&mut self, schema: InputSchema) {
        self.input_schemas.insert(schema.id.clone(), schema);
    }

    /// Hold the checker of an answer schema, replacing one of the same id.
    pub fn hold_answer_schema(&mut self, id: impl Into<String>, checker: SchemaChecker) {
        self.answer_schemas.insert(id.into(), checker);
    }

    /// The record of every call, in the order made.
    pub fn log(&self) -> &[CallRecord] {
        &self.log
    }

    /// The world call `admit`: whether the call may be sent. It judges, in
    /// order, the bounds of the parameters, the provider, the two schemas, the
    /// marks of the input schema's fields, the input as a value of its
    /// schema, and the size of the input the provider takes; a refusal is
    /// recorded, sent nothing, and leaves nothing admitted.
    pub fn admit(&mut self, call: &GenerationCall<'_>) -> GenerationOutcome {
        self.admitted = None;
        let judged = self.judge(call);
        match judged {
            Ok(fields) => {
                self.admitted = Some(fields);
                GenerationOutcome::Answered
            }
            Err(outcome) => {
                self.log.push(CallRecord {
                    provider: call.provider.to_string(),
                    model: String::new(),
                    model_version: String::new(),
                    input_schema: call.input_schema.to_string(),
                    fields: Vec::new(),
                    sent: false,
                    outcome,
                });
                outcome
            }
        }
    }

    /// What `admit` judges: the names of the fields the input would send, or
    /// the refusal.
    fn judge(&self, call: &GenerationCall<'_>) -> Result<Vec<String>, GenerationOutcome> {
        if !call.within_bounds() {
            return Err(GenerationOutcome::InvalidArgument);
        }
        let provider = self
            .providers
            .get(call.provider)
            .ok_or(GenerationOutcome::UnknownProvider)?;
        let schema = self
            .input_schemas
            .get(call.input_schema)
            .ok_or(GenerationOutcome::InvalidArgument)?;
        if !self.answer_schemas.contains_key(call.answer_schema)
            || schema.holds_a_secret()
            || !(schema.checker)(call.input)
        {
            return Err(GenerationOutcome::InvalidArgument);
        }
        let fields = fields_of(call.input, schema).ok_or(GenerationOutcome::InvalidArgument)?;
        if call.input.len() > provider.config.input_max_bytes {
            return Err(GenerationOutcome::TooLarge);
        }
        Ok(fields)
    }

    /// The world call `send`: hand the admitted input to the provider and
    /// answer what it did. A call not admitted first sends nothing and is
    /// `invalid_argument`; the seam's body never makes one.
    pub fn send(&mut self, call: &GenerationCall<'_>) -> GenerationOutcome {
        let Some(fields) = self.admitted.take() else {
            return GenerationOutcome::InvalidArgument;
        };
        self.pending = None;
        let Some(provider) = self.providers.get_mut(call.provider) else {
            return GenerationOutcome::InvalidArgument;
        };
        let request = ProviderRequest {
            model: &provider.config.model,
            credential: &provider.config.credential,
            instruction: call.instruction,
            input: call.input,
            input_schema: call.input_schema,
            answer_schema: call.answer_schema,
            max_tokens: call.max_tokens,
            temperature_milli: call.temperature_milli,
            within_ms: call.within_ms,
        };
        let answer = provider.adapter.generate(&request);
        self.model = held(&provider.config.model, MODEL_MAX_BYTES);
        let (outcome, version) = match answer {
            ProviderAnswer::Answered {
                text,
                model_version,
            } => {
                let version =
                    model_version.unwrap_or_else(|| provider.config.model_version.clone());
                if text.len() > ANSWER_MAX_BYTES {
                    (GenerationOutcome::TooLarge, version)
                } else {
                    self.pending = Some(text);
                    (GenerationOutcome::Answered, version)
                }
            }
            ProviderAnswer::Refused(refusal) => {
                (refusal.outcome(), provider.config.model_version.clone())
            }
        };
        self.model_version = held(&version, MODEL_VERSION_MAX_BYTES);
        self.log.push(CallRecord {
            provider: call.provider.to_string(),
            model: self.model.clone(),
            model_version: self.model_version.clone(),
            input_schema: call.input_schema.to_string(),
            fields,
            sent: true,
            outcome,
        });
        outcome
    }

    /// The world call `model`: the model the last send asked for.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// The world call `model_version`: the version of the model that
    /// answered the last send.
    pub fn model_version(&self) -> &str {
        &self.model_version
    }

    /// The world call `answer`: the provider's text that awaits its check,
    /// empty when none does.
    pub fn answer(&self) -> &str {
        self.pending.as_deref().unwrap_or("")
    }

    /// The world call `check`: whether `candidate` is a non-empty value of
    /// the answer schema `schema`. A text that holds U+0000 is a value of none,
    /// whatever its checker says: no text of a document holds it (docs/adr/0087,
    /// section 2.3), so a machine would refuse the completion that carried it.
    /// It ends the wait of the pending answer, and a text found no value of its
    /// schema makes the call's record `schema_not_met`.
    pub fn check(&mut self, schema: &str, candidate: &str) -> bool {
        self.pending = None;
        let conformed = !candidate.is_empty()
            && !candidate.contains('\0')
            && self
                .answer_schemas
                .get(schema)
                .is_some_and(|checker| checker(candidate));
        if !conformed {
            if let Some(last) = self.log.last_mut() {
                if last.outcome == GenerationOutcome::Answered {
                    last.outcome = GenerationOutcome::SchemaNotMet;
                }
            }
        }
        conformed
    }
}

/// The names of the members of `input`, a JSON object, each a field of
/// `schema`, sorted; `None` for an input that is no object or that holds a
/// member the schema does not declare.
fn fields_of(input: &str, schema: &InputSchema) -> Option<Vec<String>> {
    let serde_json::Value::Object(members) = serde_json::from_str(input).ok()? else {
        return None;
    };
    let mut fields = Vec::with_capacity(members.len());
    for name in members.keys() {
        if !schema.fields.iter().any(|(field, _)| field == name) {
            return None;
        }
        fields.push(name.clone());
    }
    fields.sort();
    Some(fields)
}

/// `text` as a document holds it: cut at its first U+0000, which no text holds
/// (docs/adr/0087, section 2.3), and at the last character boundary within
/// `max` bytes.
fn held(text: &str, max: usize) -> String {
    let text = text.split('\0').next().unwrap_or("");
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}
