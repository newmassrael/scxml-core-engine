// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a document is refused for under an authoring profile
//! (`authoring_profile`), and what a profile file is refused for: the
//! errors, the words of the settings they name, and the sentences they are
//! reported in. The list of refusals names them beside its own; the profile that
//! raises them is read above it.
//!
//! Each sentence names the profile, says what the profile asks for and what the
//! document did, and gives the two ways out: change the document, or use a
//! profile that asks something else. The second is not a courtesy. Which
//! spelling a design is held to is the owner's decision and never the
//! author's, so a sentence that offered only the first would read as though
//! the profile were the language.

use serde::Deserialize;

/// Why a profile cannot be used. The wire `kind` of `cli/profile-unusable`:
/// SCE determines it, unlike the parser's own sentence, so it can key a
/// record without a platform's spelling of an error in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileFault {
    /// The file could not be read.
    Unreadable,
    /// The text is not JSON.
    NotJson,
    /// JSON, and not the shape a profile has: a setting this build does not
    /// know, a value a setting does not take, or a missing field.
    InvalidShape,
    /// JSON of another kind of file.
    WrongRecord,
    /// A version this build does not read.
    UnsupportedVersion,
    /// A `name` with nothing in it.
    EmptyName,
}

impl ProfileFault {
    /// The spelling on the wire.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unreadable => "unreadable",
            Self::NotJson => "not-json",
            Self::InvalidShape => "invalid-shape",
            Self::WrongRecord => "wrong-record",
            Self::UnsupportedVersion => "unsupported-version",
            Self::EmptyName => "empty-name",
        }
    }
}

/// A finding the profile makes about a document: the document is valid, and
/// it is not what the profile asks for.
#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
    /// The profile requires `sce:interface="closed"`, and the statechart does
    /// not declare it.
    #[error("{}", interface_not_closed_message(profile.as_deref(), imports))]
    InterfaceNotClosed {
        /// The profile's `name`, when it has one.
        profile: Option<String>,
        /// The statechart's model name (its file stem), so two statecharts
        /// that break one profile are two findings.
        machine: String,
        /// The event-schemas the statechart imports and so describes a
        /// boundary with, which nothing then holds it to.
        imports: Vec<String>,
    },
    /// A name is not spelled in the style the profile asks its class for.
    #[error("{}", name_style(profile.as_deref(), *class, name, part, *style, respelled.as_deref()))]
    NameStyle {
        /// The profile's `name`, when it has one.
        profile: Option<String>,
        /// Which class of name.
        class: NameClass,
        /// The name as the document writes it.
        name: String,
        /// The token of the name that is not in the style: the name itself,
        /// unless the class is `event`, whose tokens are judged one by one.
        part: String,
        /// The style the class is asked for.
        style: Style,
        /// The name respelled in that style, when the style accepts a
        /// respelling of it.
        respelled: Option<String>,
    },
    /// A name breaks a limit the profile sets its class: a word it may not be
    /// made of, a length, or a prefix.
    #[error("{}", name_limit(profile.as_deref(), *class, name, limit))]
    NameLimit {
        /// The profile's `name`, when it has one.
        profile: Option<String>,
        /// Which class of name.
        class: NameClass,
        /// The name as the document writes it.
        name: String,
        /// Which limit, and how the name breaks it.
        limit: NameLimit,
    },
    /// The structure of an event name is not what the profile asks for.
    #[error("{}", event_structure(profile.as_deref(), name, problem))]
    EventStructure {
        /// The profile's `name`, when it has one.
        profile: Option<String>,
        /// The event name as the document writes it.
        name: String,
        /// What is wrong with its structure.
        problem: EventProblem,
    },
    /// An event name is a token prefix of another, so a descriptor on the
    /// shorter one also matches the longer (§scxml-3.12.1).
    #[error("{}", event_prefix(profile.as_deref(), prefix, longer))]
    EventPrefixOfAnother {
        /// The profile's `name`, when it has one.
        profile: Option<String>,
        /// The shorter name.
        prefix: String,
        /// The name it is a token prefix of.
        longer: String,
    },
    /// An `<sce:evidence>` of the document's kind basis names no anchor in the
    /// specification.
    #[error("{}", evidence_unanchored(profile.as_deref(), evidence))]
    EvidenceUnanchored {
        /// The profile's `name`, when it has one.
        profile: Option<String>,
        /// What the evidence says, as the author wrote it.
        evidence: String,
    },
    /// A state or a transition claims no requirement (`sce:req`), so nothing
    /// says which sentence of the specification it is there for.
    #[error("{}", element_untraced(profile.as_deref(), element))]
    ElementUntraced {
        /// The profile's `name`, when it has one.
        profile: Option<String>,
        /// The element, as the model names it: `state idle`, or the transition
        /// with its event and target.
        element: String,
    },
}

/// [`ProfileError::InterfaceNotClosed`]'s message.
fn interface_not_closed_message(profile: Option<&str>, imports: &[String]) -> String {
    let subject = subject(profile);
    let described = if imports.is_empty() {
        String::new()
    } else {
        format!(
            "; it imports event-schema(s) ({}) that describe a boundary nothing holds it to",
            imports.join(", ")
        )
    };
    format!(
        "{subject} requires sce:interface=\"closed\" on a statechart, and this one does not \
         declare it{described} — declare it closed on the root <scxml> and give every event it \
         takes or sends an event-schema, or use a profile that does not require it: which \
         boundary a design is held to is the owner's decision"
    )
}

/// A spelling convention for one token of a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// `door_open`.
    Snake,
    /// `DOOR_OPEN`.
    UpperSnake,
    /// `doorOpen`.
    Camel,
    /// `DoorOpen`.
    Pascal,
    /// `door-open`.
    Kebab,
    /// `dooropen`.
    Lower,
}

impl Style {
    /// How the style is written in a sentence.
    pub const fn spelled(self) -> &'static str {
        match self {
            Style::Snake => "snake_case",
            Style::UpperSnake => "UPPER_SNAKE_CASE",
            Style::Camel => "camelCase",
            Style::Pascal => "PascalCase",
            Style::Kebab => "kebab-case",
            Style::Lower => "lowercase",
        }
    }

    /// The wire spelling, as the schema names it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Style::Snake => "snake",
            Style::UpperSnake => "upper_snake",
            Style::Camel => "camel",
            Style::Pascal => "pascal",
            Style::Kebab => "kebab",
            Style::Lower => "lower",
        }
    }

    /// Whether `token` is spelled in this style.
    pub fn accepts(self, token: &str) -> bool {
        match self {
            Style::Lower => {
                starts_with(token, |c| c.is_ascii_lowercase()) && token.chars().all(lower_digit)
            }
            Style::Snake => {
                starts_with(token, |c| c.is_ascii_lowercase()) && separated(token, '_', lower_digit)
            }
            Style::Kebab => {
                starts_with(token, |c| c.is_ascii_lowercase()) && separated(token, '-', lower_digit)
            }
            Style::UpperSnake => {
                starts_with(token, |c| c.is_ascii_uppercase()) && separated(token, '_', upper_digit)
            }
            Style::Camel => starts_with(token, |c| c.is_ascii_lowercase()) && capitalised(token),
            Style::Pascal => starts_with(token, |c| c.is_ascii_uppercase()) && capitalised(token),
        }
    }

    /// `words` spelled in this style.
    pub fn spell(self, words: &[String]) -> String {
        let capital = |word: &str| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        };
        match self {
            Style::Snake => words.join("_"),
            Style::UpperSnake => words
                .iter()
                .map(|w| w.to_ascii_uppercase())
                .collect::<Vec<_>>()
                .join("_"),
            Style::Kebab => words.join("-"),
            Style::Lower => words.concat(),
            Style::Pascal => words.iter().map(|w| capital(w)).collect(),
            Style::Camel => words
                .iter()
                .enumerate()
                .map(|(at, w)| if at == 0 { w.clone() } else { capital(w) })
                .collect(),
        }
    }

    /// `token` respelled in this style, when the respelling is one the style
    /// accepts. `None` for a token with no ASCII word in it, or one whose
    /// first word begins with a digit, which no style here accepts.
    pub fn respell(self, token: &str) -> Option<String> {
        let spelled = self.spell(&words_of(token));
        (!spelled.is_empty() && self.accepts(&spelled)).then_some(spelled)
    }
}

fn starts_with(token: &str, first: impl Fn(char) -> bool) -> bool {
    token.chars().next().is_some_and(first)
}

fn lower_digit(c: char) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

fn upper_digit(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit()
}

/// `token` is words made of `word` characters, joined by single `separator`s.
fn separated(token: &str, separator: char, word: impl Fn(char) -> bool + Copy) -> bool {
    token
        .split(separator)
        .all(|part| !part.is_empty() && part.chars().all(word))
}

/// Camel and Pascal case: a run of lower-case letters and digits, then any
/// number of words each a capital followed by at least one lower-case letter
/// or digit. The leading run of a Pascal token is empty, and its first capital
/// begins the first word.
fn capitalised(token: &str) -> bool {
    let mut chars = token.chars().peekable();
    while chars.peek().is_some_and(|c| lower_digit(*c)) {
        chars.next();
    }
    while let Some(capital) = chars.next() {
        if !capital.is_ascii_uppercase() || !chars.peek().is_some_and(|c| lower_digit(*c)) {
            return false;
        }
        while chars.peek().is_some_and(|c| lower_digit(*c)) {
            chars.next();
        }
    }
    true
}

/// The words `token` is made of, lower-cased: split at every character that is
/// not an ASCII letter or digit, where a lower-case letter or a digit meets a
/// capital, and inside a run of capitals before the last one that begins a
/// lower-case word (`HTTPServer` is `http` and `server`).
pub fn words_of(token: &str) -> Vec<String> {
    let chars: Vec<char> = token.chars().collect();
    let mut words = Vec::new();
    let mut current = String::new();
    for (at, &c) in chars.iter().enumerate() {
        if !c.is_ascii_alphanumeric() {
            if !current.is_empty() {
                words.push(std::mem::take(&mut current));
            }
            continue;
        }
        let boundary = at > 0
            && !current.is_empty()
            && c.is_ascii_uppercase()
            && (lower_digit(chars[at - 1])
                || (chars[at - 1].is_ascii_uppercase()
                    && chars.get(at + 1).is_some_and(|n| n.is_ascii_lowercase())));
        if boundary {
            words.push(std::mem::take(&mut current));
        }
        current.push(c.to_ascii_lowercase());
    }
    if !current.is_empty() {
        words.push(current);
    }
    words
}

/// A class of name a document defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NameClass {
    /// The `name` of the `<scxml>` root.
    Document,
    /// The id of a state, parallel, final or history.
    State,
    /// An event the document raises, sends or takes by a literal name.
    Event,
    /// A `<data>` id.
    Data,
}

impl NameClass {
    /// The class as the schema names it, and as a record keys on it.
    pub const fn as_str(self) -> &'static str {
        match self {
            NameClass::Document => "document",
            NameClass::State => "state",
            NameClass::Event => "event",
            NameClass::Data => "data",
        }
    }

    /// One of the class, in a sentence.
    pub const fn singular(self) -> &'static str {
        match self {
            NameClass::Document => "document name",
            NameClass::State => "state id",
            NameClass::Event => "event name",
            NameClass::Data => "data id",
        }
    }

    /// The class in the plural, in a sentence.
    pub const fn plural(self) -> &'static str {
        match self {
            NameClass::Document => "document names",
            NameClass::State => "state ids",
            NameClass::Event => "event names",
            NameClass::Data => "data ids",
        }
    }
}

/// What a name of a class is held to besides its style.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NameLimit {
    /// It is made of a word the profile forbids; every such word is listed.
    ForbiddenWords(Vec<String>),
    /// It is longer than the profile allows.
    TooLong { max: usize, actual: usize },
    /// It does not begin with what the profile requires.
    MissingPrefix(String),
}

impl NameLimit {
    /// Which limit, for a record's key.
    pub const fn kind(&self) -> &'static str {
        match self {
            NameLimit::ForbiddenWords(_) => "forbidden-word",
            NameLimit::TooLong { .. } => "length",
            NameLimit::MissingPrefix(_) => "prefix",
        }
    }
}

/// What is wrong with the structure of an event name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EventProblem {
    /// Fewer dot-separated tokens than the profile asks for.
    TooFewTokens { min: usize, actual: usize },
    /// More dot-separated tokens than the profile allows.
    TooManyTokens { max: usize, actual: usize },
    /// It begins with a token the profile does not list.
    FirstToken {
        allowed: Vec<String>,
        actual: String,
    },
}

impl EventProblem {
    /// Which problem, for a record's key.
    pub const fn kind(&self) -> &'static str {
        match self {
            EventProblem::TooFewTokens { .. } => "tokens-min",
            EventProblem::TooManyTokens { .. } => "tokens-max",
            EventProblem::FirstToken { .. } => "first-token",
        }
    }
}

/// How a sentence names the profile.
pub(super) fn subject(profile: Option<&str>) -> String {
    match profile {
        Some(name) => format!("the authoring profile '{name}'"),
        None => "the authoring profile it was given".to_string(),
    }
}

/// A name that is not spelled in the style its class asks for.
pub(super) fn name_style(
    profile: Option<&str>,
    class: NameClass,
    name: &str,
    part: &str,
    style: Style,
    respelled: Option<&str>,
) -> String {
    let whole = if part == name {
        format!("the {} '{name}'", class.singular())
    } else {
        format!("the token '{part}' of the {} '{name}'", class.singular())
    };
    let spelling = match respelled {
        Some(better) => format!(" ({} would spell it '{better}')", style.spelled()),
        None => String::new(),
    };
    format!(
        "{} spells {} in {}, and {whole} is not{spelling} — rename it, and everything that \
         refers to it, or use a profile that spells {} another way",
        subject(profile),
        class.plural(),
        style.spelled(),
        class.plural()
    )
}

/// A name that breaks a limit of its class.
pub(super) fn name_limit(
    profile: Option<&str>,
    class: NameClass,
    name: &str,
    limit: &NameLimit,
) -> String {
    let (asks, did) = match limit {
        NameLimit::ForbiddenWords(words) => {
            let quoted: Vec<String> = words.iter().map(|w| format!("'{w}'")).collect();
            (
                format!(
                    "keeps the {} {} out of {}",
                    if words.len() == 1 { "word" } else { "words" },
                    quoted.join(", "),
                    class.plural()
                ),
                format!(
                    "the {} '{name}' is made of {}",
                    class.singular(),
                    if words.len() == 1 { "it" } else { "them" }
                ),
            )
        }
        NameLimit::TooLong { max, actual } => (
            format!("allows {} at most {max} characters", class.plural()),
            format!("the {} '{name}' has {actual}", class.singular()),
        ),
        NameLimit::MissingPrefix(prefix) => (
            format!(
                "requires every {} to begin with '{prefix}'",
                class.singular()
            ),
            format!("the {} '{name}' does not", class.singular()),
        ),
    };
    format!(
        "{} {asks}, and {did} — choose another name for it, or use a profile that asks \
         something else of {}",
        subject(profile),
        class.plural()
    )
}

/// An event name whose structure is not what the profile asks for.
pub(super) fn event_structure(profile: Option<&str>, name: &str, problem: &EventProblem) -> String {
    let (asks, did) = match problem {
        EventProblem::TooFewTokens { min, actual } => (
            format!("asks an event name for at least {min} dot-separated token(s)"),
            format!("'{name}' has {actual}"),
        ),
        EventProblem::TooManyTokens { max, actual } => (
            format!("allows an event name at most {max} dot-separated token(s)"),
            format!("'{name}' has {actual}"),
        ),
        EventProblem::FirstToken { allowed, actual } => (
            format!("begins an event name with one of {}", allowed.join(", ")),
            format!("'{name}' begins with '{actual}'"),
        ),
    };
    format!(
        "{} {asks}, and {did} — rename the event, and everything that raises, sends or takes \
         it, or use a profile that asks something else of event names",
        subject(profile)
    )
}

/// An event name that is a token prefix of another.
pub(super) fn event_prefix(profile: Option<&str>, prefix: &str, longer: &str) -> String {
    format!(
        "{} keeps an event name from being a token prefix of another, and '{prefix}' is one of \
         '{longer}' — W3C SCXML 3.12.1 matches an event descriptor by token prefix, so a \
         transition on '{prefix}' also takes '{longer}'; rename one of them, or use a profile \
         that does not ask for it",
        subject(profile)
    )
}

/// An `<sce:evidence>` that names no anchor in the specification.
pub(super) fn evidence_unanchored(profile: Option<&str>, evidence: &str) -> String {
    let shown: String = evidence.chars().take(60).collect();
    let ellipsis = if evidence.chars().count() > 60 {
        "..."
    } else {
        ""
    };
    format!(
        "{} requires every <sce:evidence> to name where the specification states what it cites, \
         and this one does not: '{shown}{ellipsis}' — add the anchor in the sce:provenance form, \
         or use a profile that does not ask for one",
        subject(profile)
    )
}

/// A state or transition that claims no requirement.
pub(super) fn element_untraced(profile: Option<&str>, element: &str) -> String {
    format!(
        "{} requires every state and transition to claim a requirement of the specification, \
         and {element} claims none: put the id of the requirement it is there for on it \
         (sce:req=\"R3\"; scxml_requirement_set makes the ids from the specification's own \
         words), or use a profile that does not ask for traceability",
        subject(profile)
    )
}
