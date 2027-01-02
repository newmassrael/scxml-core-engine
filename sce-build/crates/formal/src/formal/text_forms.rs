// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The texts each normal form of a text, and each test of one, a document
//! applies is applied to, and what it answers of each (docs/adr/0156, D17,
//! amended 2026-12-09).
//!
//! The model computes no normal form of its own. The build computes each by
//! the function a Rust machine calls ([`NormalForm::of`]) over every text the
//! form can be applied to, and the module holds the answers as a table, a
//! function from those texts and the empty text to what the form answers of
//! each, which an application of the form reads: the build's computation of
//! the form is the model's, as the automaton of a regular expression is the
//! build's (`RegexpTest`).
//!
//! The texts are found by reading, with no regard to order, where each
//! operand's value can come from: a literal; a join, each text of every part
//! after each text of the part before it; either side of a choice; a text held
//! to a bound, those within it; a normal form of a text, its answer of each; a
//! place of the document, every value each write of it computes (its `expr` or
//! `<sce:set>` where it is declared and every `<assign>` to it or to a record
//! around it), each value the exploration names for a place the deployment
//! supplies or a `<sce:lift>` reads into, and each value a lift through a text
//! codec reads a text the exploration names as; a field of an event's data,
//! each value the exploration names for an event from outside, each value a
//! send of the document to its own queues gives it, each value a send of
//! another party gives it, a member of the machine's product, a child its
//! model composes or the parent of one, read in that party's document as its
//! own operands are ([`Parties`]), and the empty text the data of another
//! event is read as; a parameter of an algorithm, the texts of the argument
//! each call hands it; and a local of one, every value each statement of its
//! body writes it. Anything else is refused by name: a place the host, the
//! journal, whoever opens the machine, a lift the model holds no choice for or
//! a statement other than an `<assign>` and a lift writes; the refusal a lift
//! writes; the data of an event another session sends where no document of it
//! is read, a party whose document has no model sends, a call of a seam
//! answers or the platform gives; a variable a walk binds; a value read from
//! itself, in one document or across parties; the text of an integer that is
//! no literal; and more texts than [`TEXTS_HELD`].

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value as Json;

use crate::forge::model::ExploredValues;
use crate::forge::normal_form::{Formed, NormalForm};

use super::static_terms::{self, Computation};

/// The most texts the table of one form holds, and the most a set of texts
/// read on the way to one holds: past it the form is refused by this name,
/// rather than a module written whose tables no checker reads in time.
pub const TEXTS_HELD: usize = 4096;

/// A set of texts, each once, in order.
pub type Texts = BTreeSet<String>;

/// A write of a place of the document: the place, the `<data>` and the field
/// of each record below it; the value written; and the event the write runs
/// on, where it stands on a transition of one.
#[derive(Debug, Clone)]
pub struct Written {
    pub path: Vec<String>,
    pub value: Computation,
    pub trigger: Option<String>,
}

/// Where a send of a document takes its event (docs/adr/0214, D1, D5 and the
/// amendment of 2026-12-09, S17): the session's own queues, by no target,
/// `#_internal` or the session's own id; the session's journal, which raises
/// the fact on its internal queue too; out of the session, to the target by
/// the processor as the send writes them; or to an instance of the open
/// machine `machine`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SentTo {
    Here,
    Journal,
    Out { to: String, via: String },
    Instance { machine: String },
}

impl SentTo {
    /// Whether the session itself takes the event a send that goes so
    /// gives: one to its own queues, and a fact said into its journal (D5).
    fn here(&self) -> bool {
        matches!(self, SentTo::Here | SentTo::Journal)
    }
}

/// A field of the data of an event a send of the document gives: the event,
/// the field, the value, the event the send runs on, and where the send
/// takes the event.
#[derive(Debug, Clone)]
pub struct SentField {
    pub event: String,
    pub field: String,
    pub value: Computation,
    pub trigger: Option<String>,
    pub to: SentTo,
}

/// An expression of the document that applies a form or calls an algorithm
/// ([`Computation::reaches_forms`]): what it computes, the event it is read
/// on, and its text, which a refusal names.
#[derive(Debug, Clone)]
pub struct Site {
    pub value: Computation,
    pub trigger: Option<String>,
    pub text: String,
}

/// What an algorithm's body applies and writes, read where a call hands it
/// its arguments: its name, its parameters in order, each write of a local
/// (the local, and the field of a record local where it writes one), each
/// local a walk binds, whose values are not traced, and each computation of
/// the body that applies a form or calls an algorithm.
#[derive(Debug, Clone, Default)]
pub struct Summary {
    pub name: String,
    pub params: Vec<String>,
    pub writes: Vec<(Vec<String>, Computation)>,
    pub untraced: BTreeSet<String>,
    pub uses: Vec<Computation>,
}

/// The summary of each algorithm, by the operator its body is written as.
pub type Summaries = BTreeMap<String, Summary>;

/// What the build gathers of a document while it translates it, and of what
/// the environment gives it: each expression that applies a form or calls an
/// algorithm, each write of a place, each field a send gives; each place no
/// `<assign>` alone writes, by its path, with what else writes it; each value
/// the exploration names, of a place the deployment supplies by the place and
/// of the data of an event from outside by the event; each value a lift may
/// read into a place, by the place; why the data of each event another party
/// gives is not traced; the algorithms' summaries; and every text the build
/// knows the document may hold, with whether it joins a text that is no
/// literal, which the ids of every party stay apart from ([`Parties`]).
#[derive(Debug, Default)]
pub struct Gathered {
    pub sites: Vec<Site>,
    pub writes: Vec<Written>,
    pub sent: Vec<SentField>,
    pub untraced: BTreeMap<Vec<String>, String>,
    pub given: BTreeMap<String, Vec<Json>>,
    pub outside: BTreeMap<String, Vec<Json>>,
    /// Each value a `<sce:lift>` the model holds a choice for may read into
    /// its variable, in the saved form: each value the exploration names for
    /// the variable, and each a lift through a text codec reads a text the
    /// exploration names as (docs/adr/0163, D15).
    pub lifted: BTreeMap<String, Vec<Json>>,
    pub foreign: BTreeMap<String, &'static str>,
    pub summaries: Summaries,
    pub texts: Texts,
    pub joins: bool,
}

impl Gathered {
    /// Takes the values the exploration names for the data of each event
    /// from outside, `payloads`, and for each value the deployment supplies,
    /// `deployed`, in the saved form, and each text one holds at any depth,
    /// a text the document may hold.
    pub fn take_named(&mut self, payloads: &[ExploredValues], deployed: &[ExploredValues]) {
        let read = |named: &ExploredValues| -> Vec<Json> {
            named
                .values
                .iter()
                .filter_map(|written| serde_json::from_str(written).ok())
                .collect()
        };
        for named in payloads {
            let values = read(named);
            values
                .iter()
                .for_each(|value| texts_in(value, &mut self.texts));
            self.outside
                .entry(named.name.clone())
                .or_default()
                .extend(values);
        }
        for named in deployed {
            let values = read(named);
            values
                .iter()
                .for_each(|value| texts_in(value, &mut self.texts));
            self.given
                .entry(named.name.clone())
                .or_default()
                .extend(values);
        }
    }
}

/// Takes into `texts` each text `value`, in the saved form, holds at any
/// depth.
fn texts_in(value: &Json, texts: &mut Texts) {
    match value {
        Json::String(text) => {
            texts.insert(text.clone());
        }
        Json::Array(items) => items.iter().for_each(|item| texts_in(item, texts)),
        Json::Object(fields) => fields.values().for_each(|field| texts_in(field, texts)),
        Json::Null | Json::Bool(_) | Json::Number(_) => {}
    }
}

/// A party of the sessions a machine's model is judged with, as the tables
/// of the normal forms read it (docs/adr/0214, D6 and the amendment of
/// 2026-12-09, S20): a member of a product, a family of sessions being one,
/// or a child a session's model composes. How a refusal names it ("the
/// member `gate`"); what the build gathered of its document written with
/// nothing given, and whether that writing gave a model, without which the
/// party's sends are not known; and each way another party's sends come to
/// it.
#[derive(Debug)]
pub struct Party {
    pub name: String,
    pub gathered: Gathered,
    pub modelled: bool,
    pub senders: BTreeSet<Sender>,
}

/// The sends of the party at `party` among the parties that go `to`, each of
/// whose events comes to the party that holds it among its senders.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Sender {
    pub party: usize,
    pub to: SentTo,
}

/// The parties a machine's model is judged with, every text one of them may
/// hold, and whether one joins a text that is no literal. A text one holds
/// may come to another, over a wire, off a journal, in a change of a group or
/// between a session and its child, so the ids each generates stay apart from
/// each (docs/adr/0156, D17).
#[derive(Debug)]
pub struct Parties {
    pub parties: Vec<Party>,
    pub texts: Texts,
    pub joins: bool,
}

impl Parties {
    /// The parties `parties`, with every text each holds: those the build
    /// knows of its document, and each text a table of a normal form it
    /// applies answers, read over the parties.
    pub fn new(parties: Vec<Party>) -> Self {
        let mut all = Parties {
            parties,
            texts: Texts::new(),
            joins: false,
        };
        let mut texts = Texts::new();
        let mut joins = false;
        for (at, party) in all.parties.iter().enumerate() {
            let gathered = &party.gathered;
            texts.extend(gathered.texts.iter().cloned());
            joins |= gathered.joins;
            let mut reader = Reader::new(gathered).within(Among { parties: &all, at });
            for site in &gathered.sites {
                // A form whose texts are not known is refused where the
                // party's module is written; what the others answer is held
                // all the same.
                let _ = reader.applied(&site.value, &Scope::document(site.trigger.as_deref()));
            }
            texts.extend(written(&reader.tables(), "", false).1);
        }
        all.texts = texts;
        all.joins = joins;
        all
    }
}

/// The parties a machine's model is judged with, and which of them the
/// document written is.
#[derive(Debug, Clone, Copy)]
pub struct Among<'p> {
    pub(crate) parties: &'p Parties,
    pub(crate) at: usize,
}

impl<'p> Among<'p> {
    /// Each send of a party that gives the party at `to` the event `event`,
    /// with the place of the party that sends it; or the name of a sender
    /// whose document has no model, whose sends are not known.
    fn sends_to(self, to: usize, event: &str) -> Result<Vec<(usize, &'p SentField)>, &'p str> {
        let parties = &self.parties.parties;
        let mut sends = Vec::new();
        let Some(receiver) = parties.get(to) else {
            return Ok(sends);
        };
        for sender in &receiver.senders {
            let from = &parties[sender.party];
            if !from.modelled {
                return Err(from.name.as_str());
            }
            sends.extend(
                from.gathered
                    .sent
                    .iter()
                    .filter(|sent| sent.to == sender.to && sent.event == event)
                    .map(|sent| (sender.party, sent)),
            );
        }
        Ok(sends)
    }
}

/// Where a computation is read: in a document, on the event of its
/// transition where it stands on one, the document written or the party at
/// `party` among those it is judged with; or in the body of an algorithm a
/// call enters, with the arguments the call hands it, read where the call is.
#[derive(Debug, Clone, Copy)]
pub enum Scope<'s> {
    Document {
        party: Option<usize>,
        trigger: Option<&'s str>,
    },
    Algorithm {
        summary: &'s Summary,
        args: &'s [Computation],
        caller: &'s Scope<'s>,
    },
}

impl<'s> Scope<'s> {
    /// In the document written, on the event `trigger`.
    pub fn document(trigger: Option<&'s str>) -> Self {
        Scope::Document {
            party: None,
            trigger,
        }
    }
}

/// Reads the texts each form is applied to ([`Self::applied`]), each place
/// of a document read once: of the document written, and of each party that
/// sends it an event (docs/adr/0214, D6 and the amendment of 2026-12-09,
/// S20).
pub struct Reader<'g> {
    gathered: &'g Gathered,
    among: Option<Among<'g>>,
    known: BTreeMap<(Option<usize>, Vec<String>), Texts>,
    /// What is being read, outermost first: a value read again while it is
    /// is written from itself.
    reading: Vec<String>,
    tables: BTreeMap<NormalForm, Texts>,
    /// The texts `regexp` is applied to (docs/adr/0149, D3).
    regexps: Texts,
}

impl<'g> Reader<'g> {
    pub fn new(gathered: &'g Gathered) -> Self {
        Self {
            gathered,
            among: None,
            known: BTreeMap::new(),
            reading: Vec::new(),
            tables: BTreeMap::new(),
            regexps: Texts::new(),
        }
    }

    /// The reader of the document written as the party `among` names: the
    /// data of an event another party sends it is each value the sender's
    /// sends of it can give, read in the sender's document as its own are.
    pub fn within(mut self, among: Among<'g>) -> Self {
        self.among = Some(among);
        self
    }

    /// The party at `at` as a scope names it: none for the document
    /// written, whose places and events are read once whoever reads them.
    fn party(&self, at: usize) -> Option<usize> {
        (self.among.map(|among| among.at) != Some(at)).then_some(at)
    }

    /// What the build gathered of the document of the party `party`: the
    /// document written where none.
    fn doc(&self, party: Option<usize>) -> &'g Gathered {
        match (party, self.among) {
            (Some(at), Some(among)) => &among.parties.parties[at].gathered,
            _ => self.gathered,
        }
    }

    /// The words a refusal names a place of the document of the party
    /// `party` by after the place: none for the document written.
    fn whose(&self, party: Option<usize>) -> String {
        match (party, self.among) {
            (Some(at), Some(among)) => format!(" of {}", among.parties.parties[at].name),
            _ => String::new(),
        }
    }

    /// The texts each form is applied to, by the form.
    pub fn tables(self) -> BTreeMap<NormalForm, Texts> {
        self.tables
    }

    /// The texts `regexp` is applied to (docs/adr/0149, D3), which the table of
    /// the build's check of it answers of ([`written_regexps`]).
    pub fn regexps(&self) -> &Texts {
        &self.regexps
    }

    /// Takes each text each form `value` applies, read in `scope`, is applied
    /// to, and each one a form a call of an algorithm in it applies is; or
    /// why one is not known.
    pub fn applied(&mut self, value: &Computation, scope: &Scope<'_>) -> Result<(), String> {
        match value {
            Computation::NormalForm { form, of } => {
                let texts = self
                    .texts(of, scope)
                    .map_err(|why| format!("`{}` of {why}", form.name()))?;
                let table = self.tables.entry(*form).or_default();
                table.extend(texts);
                held(table).map_err(|why| format!("`{}` of {why}", form.name()))?;
            }
            Computation::RegexpMade(of) => {
                let texts = self
                    .texts(of, scope)
                    .map_err(|why| format!("`regexp` of {why}"))?;
                self.regexps.extend(texts);
                held(&self.regexps).map_err(|why| format!("`regexp` of {why}"))?;
            }
            Computation::Call { operator, args, .. } => {
                let gathered = self.gathered;
                if let Some(summary) = gathered.summaries.get(operator) {
                    let inner = Scope::Algorithm {
                        summary,
                        args,
                        caller: scope,
                    };
                    for used in &summary.uses {
                        self.applied(used, &inner)?;
                    }
                }
            }
            _ => {}
        }
        for part in value.parts() {
            self.applied(part, scope)?;
        }
        Ok(())
    }

    /// Every text `value` can be, read in `scope`.
    fn texts(&mut self, value: &Computation, scope: &Scope<'_>) -> Result<Texts, String> {
        match value {
            Computation::Text(text) => Ok(Texts::from([text.clone()])),
            Computation::Absent => Ok(Texts::new()),
            Computation::Present(inner) | Computation::Value(inner) => self.texts(inner, scope),
            Computation::Join(parts) => {
                let mut joined = Texts::from([String::new()]);
                for part in parts {
                    let after = self.texts(part, scope)?;
                    if joined.len().saturating_mul(after.len()) > TEXTS_HELD {
                        return Err(past_held());
                    }
                    joined = joined
                        .iter()
                        .flat_map(|before| after.iter().map(move |tail| format!("{before}{tail}")))
                        .collect();
                }
                Ok(joined)
            }
            Computation::IntegerText(inner) => match &**inner {
                Computation::Integer(n) => Ok(Texts::from([n.to_string()])),
                _ => Err(
                    "the text of an integer that is no literal, whose texts the build holds no \
                     finite set of"
                        .to_string(),
                ),
            },
            Computation::CoefficientText(..) => Err(
                "the text of a decimal that is no literal, whose texts the build holds no \
                 finite set of"
                    .to_string(),
            ),
            Computation::Choose(_, yes, no) => {
                let mut texts = self.texts(yes, scope)?;
                texts.extend(self.texts(no, scope)?);
                held(&texts)?;
                Ok(texts)
            }
            // A text past the bound fails where it is stored, and is never
            // applied to.
            Computation::StoreText(bound, inner) => Ok(self
                .texts(inner, scope)?
                .into_iter()
                .filter(|text| u32::try_from(text.len()).is_ok_and(|n| n <= *bound))
                .collect()),
            Computation::NormalForm { form, of } => self
                .texts(of, scope)?
                .iter()
                .map(|text| match form.of(text) {
                    Formed::Text(formed) => Ok(formed),
                    Formed::Truth(_) => Err(format!("`{}`, which answers no text", form.name())),
                })
                .collect(),
            // A text that is no regular expression fails where it is made, and
            // is never applied to.
            Computation::RegexpMade(of) => Ok(self
                .texts(of, scope)?
                .into_iter()
                .filter(|text| regexp_refused(text).is_none())
                .collect()),
            _ => self.read(value, scope),
        }
    }

    /// Every text `value`, a read of a place, of the data of an event or of a
    /// parameter or a local of an algorithm, or a field of a record so read or
    /// built, can be, read in `scope`.
    fn read(&mut self, value: &Computation, scope: &Scope<'_>) -> Result<Texts, String> {
        let mut fields: Vec<String> = Vec::new();
        let mut at = value;
        loop {
            match at {
                Computation::Field(inner, field) => {
                    fields.push(field.clone());
                    at = inner;
                }
                Computation::CaseField { union, field, .. } => {
                    fields.push(field.clone());
                    at = union;
                }
                Computation::Value(inner) | Computation::Present(inner) => at = inner,
                _ => break,
            }
        }
        fields.reverse();
        match at {
            Computation::Data(id) => match *scope {
                Scope::Document { party, .. } => self.place(party, path(id, fields)),
                Scope::Algorithm {
                    summary,
                    args,
                    caller,
                } => match summary.params.iter().position(|param| param == id) {
                    Some(index) => match args.get(index) {
                        Some(arg) => self.texts(&projected(arg, &fields), caller),
                        None => Err(format!(
                            "the parameter `{id}` of the algorithm `{}`, which a call hands \
                             no argument",
                            summary.name
                        )),
                    },
                    None => self.local(summary, scope, path(id, fields)),
                },
            },
            Computation::Payload { field, .. } => {
                let mut path = vec![field.clone()];
                path.extend(fields);
                self.event(scope, path)
            }
            Computation::PayloadRecord(_) => self.event(scope, fields),
            // An absent value holds no text at any field below it.
            Computation::Absent => Ok(Texts::new()),
            // A choice of two records, the field of either.
            Computation::Choose(_, yes, no) => {
                let mut texts = self.texts(&projected(yes, &fields), scope)?;
                texts.extend(self.texts(&projected(no, &fields), scope)?);
                held(&texts)?;
                Ok(texts)
            }
            Computation::Record(entries) => match fields.split_first() {
                Some((first, rest)) => match entries.iter().find(|(name, _)| name == first) {
                    Some((_, entry)) => self.texts(&projected(entry, rest), scope),
                    None => Err(format!("the field `{first}` of a record that holds none")),
                },
                None => Err(untraced(at)),
            },
            // A union in a case that declares no such field holds no text
            // there: a run reads the field only where a test proves the union
            // in a case that declares it.
            Computation::Case { fields: cases, .. } => match fields.split_first() {
                Some((first, rest)) => match cases.iter().flatten().find(|(name, _)| name == first)
                {
                    Some((_, entry)) => self.texts(&projected(entry, rest), scope),
                    None => Ok(Texts::new()),
                },
                None => Err(untraced(at)),
            },
            _ => Err(untraced(at)),
        }
    }

    /// Every text the place `path` of the document of the party `party` can
    /// hold: each value each write of it, or of a record around it, computes,
    /// each value the exploration names for it, and each value a lift may
    /// read into it.
    fn place(&mut self, party: Option<usize>, path: Vec<String>) -> Result<Texts, String> {
        let at = (party, path);
        if let Some(known) = self.known.get(&at) {
            return Ok(known.clone());
        }
        let path = &at.1;
        let name = format!("`{}`{}", path.join("."), self.whose(party));
        let gathered = self.doc(party);
        if let Some((_, why)) = gathered
            .untraced
            .iter()
            .find(|(untraced, _)| path.starts_with(untraced))
        {
            return Err(format!("{name}, {why}"));
        }
        let key = format!("the place {name}");
        let texts = self.entered(key, &name, |reader| {
            let mut texts = Texts::new();
            for write in gathered
                .writes
                .iter()
                .filter(|write| path.starts_with(&write.path))
            {
                let scope = Scope::Document {
                    party,
                    trigger: write.trigger.as_deref(),
                };
                let value = projected(&write.value, &path[write.path.len()..]);
                texts.extend(reader.texts(&value, &scope)?);
                held(&texts)?;
            }
            let root = &path[0];
            for value in [&gathered.given, &gathered.lifted]
                .into_iter()
                .filter_map(|named| named.get(root))
                .flatten()
            {
                named_texts(value, &path[1..], &mut texts)?;
            }
            Ok(texts)
        })?;
        self.known.insert(at, texts.clone());
        Ok(texts)
    }

    /// Every text the field `path` of the data of the event `scope` is read
    /// on can be: the empty text the data of another event a transition on it
    /// reads it as, each value the exploration names for it where it comes
    /// from outside, each value a send of the document to its own queues
    /// gives it, and each value a send of another party gives it, read in the
    /// sender's document (docs/adr/0214, D6 and the amendment of 2026-12-09,
    /// S20). A party whose document has no model may send it, and its texts
    /// are then not known.
    fn event(&mut self, scope: &Scope<'_>, path: Vec<String>) -> Result<Texts, String> {
        let Scope::Document { party, trigger } = *scope else {
            return Err("the data of an event, which no algorithm reads".to_string());
        };
        let Some(event) = trigger else {
            return Ok(Texts::new());
        };
        let name = format!(
            "the data `{}` of the event `{event}`{}",
            path.join("."),
            self.whose(party)
        );
        if matches!(event.split('.').next(), Some("done" | "error")) {
            return Err(format!("{name}, which the platform gives"));
        }
        let gathered = self.doc(party);
        if let Some(why) = gathered.foreign.get(event) {
            return Err(format!("{name}, {why}"));
        }
        let peers = match self.among {
            Some(among) => among
                .sends_to(party.unwrap_or(among.at), event)
                .map_err(|sender| {
                    format!(
                        "{name}, which {sender} may send, whose document has no model written \
                         with nothing given"
                    )
                })?,
            None => Vec::new(),
        };
        let peers: Vec<(Option<usize>, &SentField)> = peers
            .into_iter()
            .map(|(from, sent)| (self.party(from), sent))
            .collect();
        let key = format!("the event {name}");
        self.entered(key, &name, |reader| {
            let mut texts = Texts::from([String::new()]);
            for value in gathered.outside.get(event).into_iter().flatten() {
                named_texts(value, &path, &mut texts)?;
            }
            let own = gathered
                .sent
                .iter()
                .filter(|sent| sent.to.here())
                .map(|sent| (party, sent));
            for (from, sent) in own.chain(peers) {
                if sent.event != event || path.first() != Some(&sent.field) {
                    continue;
                }
                let scope = Scope::Document {
                    party: from,
                    trigger: sent.trigger.as_deref(),
                };
                let value = projected(&sent.value, &path[1..]);
                texts.extend(reader.texts(&value, &scope)?);
                held(&texts)?;
            }
            Ok(texts)
        })
    }

    /// Every text the local `path` of the body `summary` summarises, read in
    /// `scope`, can hold: each value each statement that writes it, or the
    /// record local around it, computes, read in the same call.
    fn local(
        &mut self,
        summary: &Summary,
        scope: &Scope<'_>,
        path: Vec<String>,
    ) -> Result<Texts, String> {
        let name = format!("`{}` of the algorithm `{}`", path.join("."), summary.name);
        if path
            .first()
            .is_some_and(|local| summary.untraced.contains(local))
        {
            return Err(format!(
                "{name}, a variable a walk binds, whose texts the build does not trace"
            ));
        }
        let key = format!("the local {name}");
        self.entered(key, &name, |reader| {
            let mut texts = Texts::new();
            for (written, value) in summary
                .writes
                .iter()
                .filter(|(written, _)| path.starts_with(written))
            {
                let value = projected(value, &path[written.len()..]);
                texts.extend(reader.texts(&value, scope)?);
                held(&texts)?;
            }
            Ok(texts)
        })
    }

    /// What `read` reads, with `key` among what is being read: a value read
    /// again while it is, named `name`, is written from itself, and its texts
    /// are not known.
    fn entered(
        &mut self,
        key: String,
        name: &str,
        read: impl FnOnce(&mut Self) -> Result<Texts, String>,
    ) -> Result<Texts, String> {
        if self.reading.contains(&key) {
            return Err(format!(
                "{name}, written from a value read from itself, whose texts the build holds no \
                 finite set of"
            ));
        }
        self.reading.push(key);
        let read = read(self);
        self.reading.pop();
        read
    }
}

/// The place `id` and the fields below it.
fn path(id: &str, fields: Vec<String>) -> Vec<String> {
    let mut path = vec![id.to_string()];
    path.extend(fields);
    path
}

/// The field `fields` reach in `value`, read as a field of a record is.
fn projected(value: &Computation, fields: &[String]) -> Computation {
    fields.iter().fold(value.clone(), |inner, field| {
        Computation::Field(Box::new(inner), field.clone())
    })
}

/// Why the texts of `value` are not traced, by what it is.
fn untraced(value: &Computation) -> String {
    let what = match value {
        Computation::Call { .. } => "a value an algorithm answers",
        Computation::Local { .. } => "a variable a `<foreach>` binds",
        Computation::ElementAt(..) => "an element of a list",
        Computation::ValueAt(..) => "the value of a map at a key",
        Computation::JsonMember { .. } => "the text of a member of a JSON object of no schema",
        _ => "a value computed otherwise than of texts",
    };
    format!("{what}, whose texts the build does not trace")
}

/// Why a set of texts is refused past [`TEXTS_HELD`].
fn past_held() -> String {
    format!("more than {TEXTS_HELD} texts, past what the build tables")
}

/// Nothing where `texts` holds no more than [`TEXTS_HELD`].
fn held(texts: &Texts) -> Result<(), String> {
    if texts.len() > TEXTS_HELD {
        Err(past_held())
    } else {
        Ok(())
    }
}

/// Takes into `texts` the text at the field `path` reaches in `value`, a value
/// the exploration names in the saved form: none where the field is absent.
fn named_texts(value: &Json, path: &[String], texts: &mut Texts) -> Result<(), String> {
    let mut at = value;
    for field in path {
        match at.get(field) {
            Some(inner) => at = inner,
            None => return Ok(()),
        }
    }
    match at {
        Json::String(text) => {
            texts.insert(text.clone());
            held(texts)
        }
        Json::Null => Ok(()),
        _ => Err(format!(
            "`{}`, which the exploration names a value that is no text of",
            path.join(".")
        )),
    }
}

/// The definition of the table of each form of `tables`, in a module whose
/// definitions are named `prefix` and carry their types where `typed`: the
/// function from each text it is applied to, and the empty text, to what the
/// form answers of it, as the build computes it ([`NormalForm::of`]). And
/// every text a table answers, which the module holds.
pub fn written(tables: &BTreeMap<NormalForm, Texts>, prefix: &str, typed: bool) -> (String, Texts) {
    let mut text = String::new();
    let mut answers = Texts::new();
    let arg = format!("{prefix}TextFormArg");
    for (form, applied) in tables {
        let mut domain = applied.clone();
        domain.insert(String::new());
        let mut points = Vec::with_capacity(domain.len());
        let mut arms = Vec::with_capacity(domain.len());
        for of in &domain {
            let answer = match form.of(of) {
                Formed::Text(formed) => {
                    let printed = static_terms::code_points(&formed);
                    answers.insert(formed);
                    printed
                }
                Formed::Truth(truth) => String::from(if truth { "TRUE" } else { "FALSE" }),
            };
            let point = static_terms::code_points(of);
            arms.push(format!("{arg} = {point} -> {answer}"));
            points.push(point);
        }
        let answer_type = if form.answers_text() {
            static_terms::TEXT_TYPE
        } else {
            "Bool"
        };
        text.push_str(&format!(
            "\\* What `{}` answers of each text the document applies it to, computed\n\
             \\* by the build by the Rust lane's own function (docs/adr/0156, D17).\n",
            form.name()
        ));
        if typed {
            text.push_str(&format!(
                "\\* @type: {} -> {answer_type};\n",
                static_terms::TEXT_TYPE
            ));
        }
        text.push_str(&format!(
            "{} ==\n    [{arg} \\in {{{}}} |->\n        CASE {}]\n\n",
            static_terms::form_table(prefix, *form),
            points.join(", "),
            arms.join("\n          [] ")
        ));
    }
    (text, answers)
}

/// The failure `regexp(t)` answers of `text` (docs/adr/0149, D3), by the check
/// every lane's decode of a field of the type runs, held to the build's
/// `regexp_nfa_states`: `invalid-regexp` where RFC 9485's grammar stops in it,
/// `regexp-too-large` where its automaton has more states, and none where it is
/// a regular expression. Its bytes are within the bound the build proved of the
/// text, so no store of them is checked here.
pub fn regexp_refused(text: &str) -> Option<&'static str> {
    let states = crate::forge::regexp_literal::nfa_state_bound() as usize;
    // A frame for each byte: as many as the text has is always enough.
    let mut frames = vec![sce_rust_regexp::Frame::VACANT; text.len()];
    match sce_rust_regexp::check(text, states, &mut frames) {
        Ok(_) => None,
        Err(sce_rust_regexp::Error::TooLarge { .. }) => Some("regexp-too-large"),
        Err(_) => Some("invalid-regexp"),
    }
}

/// The definition of the table of the build's check of `regexp(t)` over the
/// texts `regexps` (docs/adr/0149, D3), in a module whose definitions are named
/// `prefix` and carry their types where `typed`: the function from each text it
/// is applied to, and the empty text, to the failure it answers of it, the empty
/// name where it answers none ([`regexp_refused`]). Nothing where `regexp` is
/// applied to no text.
pub fn written_regexps(regexps: &Texts, prefix: &str, typed: bool) -> String {
    if regexps.is_empty() {
        return String::new();
    }
    let arg = format!("{prefix}RegexpMadeArg");
    let mut domain = regexps.clone();
    domain.insert(String::new());
    let mut points = Vec::with_capacity(domain.len());
    let mut arms = Vec::with_capacity(domain.len());
    for of in &domain {
        let point = static_terms::code_points(of);
        let failure = regexp_refused(of).unwrap_or("");
        arms.push(format!("{arg} = {point} -> \"{failure}\""));
        points.push(point);
    }
    let mut text = String::from(
        "\\* What `regexp` fails of each text the document makes a regular expression\n\
         \\* of, the empty name where it fails nothing, computed by the build by the\n\
         \\* check every lane's decode of the type runs (docs/adr/0149, D3).\n",
    );
    if typed {
        text.push_str(&format!("\\* @type: {} -> Str;\n", static_terms::TEXT_TYPE));
    }
    text.push_str(&format!(
        "{} ==\n    [{arg} \\in {{{}}} |->\n        CASE {}]\n\n",
        static_terms::regexp_table(prefix),
        points.join(", "),
        arms.join("\n          [] ")
    ));
    text
}

#[cfg(test)]
mod tests {
    use super::super::document_model::Held;
    use super::*;

    fn text(text: &str) -> Computation {
        Computation::Text(text.to_string())
    }

    fn data(id: &str) -> Computation {
        Computation::Data(id.to_string())
    }

    fn formed(form: NormalForm, of: Computation) -> Computation {
        Computation::NormalForm {
            form,
            of: Box::new(of),
        }
    }

    fn texts(all: &[&str]) -> Texts {
        all.iter().map(|text| text.to_string()).collect()
    }

    fn written_at(path: &[&str], value: Computation, trigger: Option<&str>) -> Written {
        Written {
            path: path.iter().map(|step| step.to_string()).collect(),
            value,
            trigger: trigger.map(str::to_string),
        }
    }

    const DOCUMENT: Scope<'static> = Scope::Document {
        party: None,
        trigger: None,
    };

    /// docs/adr/0149, D3: `regexp` is applied to each text a place holds, and
    /// its table answers each with the failure the build's check finds of it,
    /// the empty name where it finds none; a text that fails is no value a
    /// form after it is applied to. Turns red if a text is left out of the
    /// table, a failure is named otherwise, or a text that fails is kept.
    #[test]
    fn the_table_of_regexp_answers_each_text_with_the_failure_the_check_finds() {
        let gathered = Gathered {
            writes: vec![
                written_at(&["r"], text("a+"), None),
                written_at(&["r"], text("(a"), Some("go")),
            ],
            ..Gathered::default()
        };
        let mut reader = Reader::new(&gathered);
        let made = Computation::RegexpMade(Box::new(data("r")));
        reader.applied(&made, &DOCUMENT).expect("the texts of `r`");
        reader
            .applied(&formed(NormalForm::Nfkc, made.clone()), &DOCUMENT)
            .expect("the texts `regexp` answers of `r`");
        assert_eq!(reader.regexps(), &texts(&["(a", "a+"]));
        let regexps = reader.regexps().clone();
        assert_eq!(
            reader.tables().get(&NormalForm::Nfkc),
            Some(&texts(&["a+"]))
        );
        let module = written_regexps(&regexps, "Doc", true);
        for expected in [
            "\\* @type: Seq(Int) -> Str;\nDocRegexpMade ==\n    [DocRegexpMadeArg \\in \
             {<<>>, <<40, 97>>, <<97, 43>>} |->",
            "DocRegexpMadeArg = <<>> -> \"\"",
            "DocRegexpMadeArg = <<40, 97>> -> \"invalid-regexp\"",
            "DocRegexpMadeArg = <<97, 43>> -> \"\"",
        ] {
            assert!(module.contains(expected), "no `{expected}` in {module}");
        }
        assert_eq!(written_regexps(&Texts::new(), "Doc", true), "");
        let past = "a".repeat(crate::forge::regexp_literal::nfa_state_bound() as usize);
        assert_eq!(regexp_refused(&past), Some("regexp-too-large"));
        assert_eq!(regexp_refused("a+(b|c)"), None);
    }

    /// A place holds each text each write of it computes: a literal, either
    /// side of a choice, a field of a record written whole, and a join held
    /// to a bound, those within it; the table holds them all with the empty
    /// text, each answered as the build computes it. Turns red if a write is
    /// left out, a text past its bound is kept, or a table is written
    /// otherwise.
    #[test]
    fn a_place_holds_every_text_each_write_of_it_computes() {
        let gathered = Gathered {
            writes: vec![
                written_at(&["t"], text("a"), None),
                written_at(
                    &["t"],
                    Computation::Choose(
                        Box::new(Computation::Boolean(true)),
                        Box::new(text("\u{FB01}")),
                        Box::new(text("b")),
                    ),
                    Some("go"),
                ),
                written_at(
                    &["r"],
                    Computation::Record(vec![("f".to_string(), text("c"))]),
                    None,
                ),
                written_at(
                    &["r", "f"],
                    Computation::StoreText(
                        2,
                        Box::new(Computation::Join(vec![data("t"), text("x")])),
                    ),
                    None,
                ),
            ],
            ..Gathered::default()
        };
        let mut reader = Reader::new(&gathered);
        reader
            .applied(&formed(NormalForm::Nfkc, data("t")), &DOCUMENT)
            .expect("the texts of `t`");
        let field = Computation::Field(Box::new(data("r")), "f".to_string());
        reader
            .applied(&formed(NormalForm::Nfkc, field), &DOCUMENT)
            .expect("the texts of `r.f`");
        let tables = reader.tables();
        assert_eq!(
            tables.get(&NormalForm::Nfkc),
            Some(&texts(&["a", "b", "\u{FB01}", "c", "ax", "bx"]))
        );
        let (module, answers) = written(&tables, "Doc", true);
        for expected in [
            "\\* @type: Seq(Int) -> Seq(Int);\nDocTextForm_nfkc ==\n    [DocTextFormArg \\in \
             {<<>>, <<97>>, <<97, 120>>, <<98>>, <<98, 120>>, <<99>>, <<64257>>} |->\n        \
             CASE DocTextFormArg = <<>> -> <<>>\n          [] DocTextFormArg = <<97>> -> <<97>>",
            "[] DocTextFormArg = <<64257>> -> <<102, 105>>]",
        ] {
            assert!(
                module.contains(expected),
                "missing {expected:?} in\n{module}"
            );
        }
        assert_eq!(answers, texts(&["", "a", "ax", "b", "bx", "c", "fi"]));
    }

    /// The data of an event is each value the exploration names for it, each
    /// value a send of the document to its own queues or a fact it says into
    /// its journal gives it, and the empty text the data of another event is
    /// read as; a field of the record read whole is read alike. Turns red if a
    /// source is left out, an absent value is read as a text, or a send out of
    /// the session or to an instance of an open machine is read as one the
    /// session takes (`SentTo::here`).
    #[test]
    fn the_data_of_an_event_is_each_value_named_or_sent() {
        let gathered = Gathered {
            outside: BTreeMap::from([(
                "text.given".to_string(),
                vec![
                    serde_json::json!({"text": "\u{FB01}"}),
                    serde_json::json!({"text": null}),
                ],
            )]),
            sent: vec![
                sent_of("text.given", text("s"), None, SentTo::Here),
                sent_of("text.given", text("j"), None, SentTo::Journal),
                sent_of("text.given", text("o"), None, out("#peer")),
                sent_of(
                    "text.given",
                    text("i"),
                    None,
                    SentTo::Instance {
                        machine: "peer".to_string(),
                    },
                ),
            ],
            ..Gathered::default()
        };
        let on = Scope::document(Some("text.given"));
        let mut reader = Reader::new(&gathered);
        let payload = Computation::Payload {
            record: "r".to_string(),
            field: "text".to_string(),
        };
        reader
            .applied(&formed(NormalForm::IsStabilized, payload), &on)
            .expect("the data of `text.given`");
        let whole = Computation::Field(
            Box::new(Computation::PayloadRecord("r".to_string())),
            "text".to_string(),
        );
        reader
            .applied(&formed(NormalForm::IsNfc, whole), &on)
            .expect("the data of `text.given`");
        let tables = reader.tables();
        let expected = texts(&["", "\u{FB01}", "j", "s"]);
        assert_eq!(tables.get(&NormalForm::IsStabilized), Some(&expected));
        assert_eq!(tables.get(&NormalForm::IsNfc), Some(&expected));
        let (module, answers) = written(&tables, "Doc", false);
        assert!(!module.contains("@type"), "{module}");
        assert!(
            module.contains("DocTextFormArg = <<64257>> -> TRUE"),
            "{module}"
        );
        assert!(answers.is_empty(), "{answers:?}");
    }

    /// A place a lift reads into holds each value named for it, beside each
    /// value its writes compute; a field read through an absent value holds
    /// no text, a choice of two records the field of either, and a union the
    /// field of each case that declares it. Turns red if the values a lift
    /// reads are left out, or an absent value, a choice or a union in another
    /// case is refused.
    #[test]
    fn a_place_holds_each_value_a_lift_reads_into_it() {
        let record = |of: &str| Computation::Record(vec![("f".to_string(), text(of))]);
        let gathered = Gathered {
            writes: vec![
                written_at(&["answer"], Computation::Absent, None),
                written_at(
                    &["r"],
                    Computation::Choose(
                        Box::new(Computation::Boolean(true)),
                        Box::new(record("x")),
                        Box::new(record("y")),
                    ),
                    None,
                ),
                written_at(
                    &["u"],
                    Computation::Case {
                        variant: "none".to_string(),
                        fields: None,
                    },
                    None,
                ),
                written_at(
                    &["u"],
                    Computation::Case {
                        variant: "some".to_string(),
                        fields: Some(vec![("g".to_string(), text("z"))]),
                    },
                    Some("go"),
                ),
            ],
            lifted: BTreeMap::from([(
                "answer".to_string(),
                vec![
                    serde_json::json!({"title": "\u{FB01}", "note": null}),
                    serde_json::json!({"title": "b", "note": "n"}),
                ],
            )]),
            ..Gathered::default()
        };
        let mut reader = Reader::new(&gathered);
        let title = Computation::Field(
            Box::new(Computation::Value(Box::new(data("answer")))),
            "title".to_string(),
        );
        let field = Computation::Field(Box::new(data("r")), "f".to_string());
        let case = Computation::CaseField {
            union: Box::new(data("u")),
            cases: vec!["some".to_string()],
            field: "g".to_string(),
        };
        for value in [title, field, case] {
            reader
                .applied(&formed(NormalForm::Nfkc, value), &DOCUMENT)
                .expect("the texts of a place");
        }
        assert_eq!(
            reader.tables().get(&NormalForm::Nfkc),
            Some(&texts(&["\u{FB01}", "b", "x", "y", "z"]))
        );
    }

    /// The party named `name`, of `gathered`, whose document has a model,
    /// that takes each event the sends `senders` names give.
    fn party(name: &str, gathered: Gathered, senders: &[Sender]) -> Party {
        Party {
            name: name.to_string(),
            gathered,
            modelled: true,
            senders: senders.iter().cloned().collect(),
        }
    }

    /// A send of the event `event` whose field `text` is `value`, on the
    /// event `trigger`, that goes `to`.
    fn sent_of(event: &str, value: Computation, trigger: Option<&str>, to: SentTo) -> SentField {
        SentField {
            event: event.to_string(),
            field: "text".to_string(),
            value,
            trigger: trigger.map(str::to_string),
            to,
        }
    }

    /// Out of the session to `to` by the SCXML Event I/O Processor.
    fn out(to: &str) -> SentTo {
        SentTo::Out {
            to: to.to_string(),
            via: String::new(),
        }
    }

    /// The sends of the party at `party` that go `to`.
    fn from(party: usize, to: SentTo) -> Sender {
        Sender { party, to }
    }

    /// The field `text` of the data of the event a transition takes.
    fn payload() -> Computation {
        Computation::Payload {
            record: "r".to_string(),
            field: "text".to_string(),
        }
    }

    /// The texts `nfkc` of the field `text` of the data of the event
    /// `event` is applied to, read as the party at `at` of `parties`; or why
    /// they are not known.
    fn nfkc_among(parties: &Parties, at: usize, event: &str) -> Result<Texts, String> {
        let mut reader = Reader::new(&parties.parties[at].gathered).within(Among { parties, at });
        reader.applied(
            &formed(NormalForm::Nfkc, payload()),
            &Scope::document(Some(event)),
        )?;
        Ok(reader
            .tables()
            .remove(&NormalForm::Nfkc)
            .unwrap_or_default())
    }

    /// docs/adr/0214, D6 and docs/adr/0156, D17, amended 2026-12-09: in a
    /// product, the data of an event another member sends a member is each
    /// text the sender's sends of it to that member can give, read in the
    /// sender's document as its own places are, and a text the sender holds
    /// no finite set of is refused by why; the parties hold every text a
    /// party holds and each a table answers, and whether one joins. Turns
    /// red if the sender's sends are not read (`Among::sends_to`), a send to
    /// another member or to the sender's own queues is read, a sender's
    /// place is read in the receiver's document (`Reader::doc`), or a
    /// party's texts are left out of the parties (`Parties::new`).
    #[test]
    fn the_data_a_member_sends_another_is_each_text_the_sender_s_sends_give() {
        let gate = Gathered {
            writes: vec![
                written_at(&["t"], text("x"), None),
                written_at(&["t"], text("y"), Some("go")),
            ],
            sent: vec![
                sent_of(
                    "keeper.name",
                    Computation::Join(vec![data("t"), text("!")]),
                    None,
                    out("#keeper"),
                ),
                sent_of("keeper.name", text("z"), None, out("#other")),
                sent_of("keeper.name", text("w"), None, SentTo::Here),
                sent_of(
                    "keeper.count",
                    Computation::IntegerText(Box::new(data("n"))),
                    None,
                    out("#keeper"),
                ),
            ],
            texts: texts(&["x", "y", "!"]),
            joins: true,
            ..Gathered::default()
        };
        let keeper = Gathered {
            writes: vec![written_at(&["t"], text("q"), None)],
            sites: vec![Site {
                value: formed(NormalForm::Nfkc, payload()),
                trigger: Some("keeper.name".to_string()),
                text: "nfkc(_event.data.text)".to_string(),
            }],
            ..Gathered::default()
        };
        let parties = Parties::new(vec![
            party("the member `gate`", gate, &[]),
            party("the member `keeper`", keeper, &[from(0, out("#keeper"))]),
        ]);
        assert_eq!(
            nfkc_among(&parties, 1, "keeper.name"),
            Ok(texts(&["", "x!", "y!"]))
        );
        assert_eq!(
            nfkc_among(&parties, 1, "keeper.count"),
            Err(
                "`nfkc` of the text of an integer that is no literal, whose texts the build \
                 holds no finite set of"
                    .to_string()
            )
        );
        assert!(parties.joins);
        assert!(
            ["x", "y", "!", "x!", "y!"]
                .iter()
                .all(|text| parties.texts.contains(*text)),
            "{:?}",
            parties.texts
        );
    }

    /// docs/adr/0214, D5, D6 and the amendment of 2026-12-09, S17 and S20:
    /// each way a send goes gives the data of its event to the party it
    /// reaches and to no other: a send to an instance of an open machine and
    /// a fact said into a journal to the member that holds the instances or
    /// follows the journal, a change in a causal group to a member of its
    /// view, a send to `#_<id>` to the child, and one to `#_parent` to the
    /// parent; and a fact to the session that says it too. Turns red if a
    /// sender's sends are read whatever way they go (`Among::sends_to`), or
    /// a fact is not the session's own (`SentTo::here`).
    #[test]
    fn each_way_a_send_goes_gives_its_data_to_the_party_it_reaches() {
        let pool = SentTo::Instance {
            machine: "pool".to_string(),
        };
        let hub = Gathered {
            sent: vec![
                sent_of("e", text("inst"), None, pool.clone()),
                sent_of("e", text("fact"), None, SentTo::Journal),
                sent_of("e", text("down"), None, out("#_kid")),
                sent_of("e", text("change"), None, out("#view")),
                sent_of("e", text("stray"), None, out("#other")),
            ],
            ..Gathered::default()
        };
        let kid = Gathered {
            sent: vec![sent_of("e", text("up"), None, out("#_parent"))],
            ..Gathered::default()
        };
        let parties = Parties::new(vec![
            party("the member `hub`", hub, &[from(2, out("#_parent"))]),
            party(
                "the member `pool`",
                Gathered::default(),
                &[from(0, pool), from(0, SentTo::Journal)],
            ),
            party(
                "the child `kid` of the member `hub`",
                kid,
                &[from(0, out("#_kid"))],
            ),
            party(
                "the member `reader`",
                Gathered::default(),
                &[from(0, out("#view"))],
            ),
        ]);
        assert_eq!(nfkc_among(&parties, 0, "e"), Ok(texts(&["", "fact", "up"])));
        assert_eq!(
            nfkc_among(&parties, 1, "e"),
            Ok(texts(&["", "fact", "inst"]))
        );
        assert_eq!(nfkc_among(&parties, 2, "e"), Ok(texts(&["", "down"])));
        assert_eq!(nfkc_among(&parties, 3, "e"), Ok(texts(&["", "change"])));
    }

    /// docs/adr/0214, D6 and docs/adr/0156, D17, amended 2026-12-09: two
    /// members each of which sends the other a text made of what the other
    /// sent it hold no finite set of texts, refused where the reading comes
    /// back to the event it began at. Turns red if the reading of another
    /// party's event is not among what is being read (`Reader::entered`), or
    /// the document written is read under a second name when a party reads
    /// it (`Reader::party`).
    #[test]
    fn texts_two_members_make_of_each_other_s_are_refused_by_why() {
        let a = Gathered {
            sent: vec![sent_of("to.b", payload(), Some("to.a"), out("#b"))],
            ..Gathered::default()
        };
        let b = Gathered {
            sent: vec![sent_of(
                "to.a",
                Computation::Join(vec![payload(), text("a")]),
                Some("to.b"),
                out("#a"),
            )],
            ..Gathered::default()
        };
        let parties = Parties::new(vec![
            party("the member `a`", a, &[from(1, out("#a"))]),
            party("the member `b`", b, &[from(0, out("#b"))]),
        ]);
        assert_eq!(
            nfkc_among(&parties, 1, "to.b"),
            Err(
                "`nfkc` of the data `text` of the event `to.b`, written from a value read from \
                 itself, whose texts the build holds no finite set of"
                    .to_string()
            )
        );
    }

    /// docs/adr/0156, D17, amended 2026-12-09: the data of an event a party
    /// whose document has no model may send is not known, and is refused by
    /// the event and the party. Turns red if the sends of such a party are
    /// read as none (`Among::sends_to`).
    #[test]
    fn a_sender_whose_document_has_no_model_is_refused_by_name() {
        let parties = Parties::new(vec![
            party(
                "the member `m`",
                Gathered::default(),
                &[from(1, out("#_parent"))],
            ),
            Party {
                name: "the child `kid` of the member `m`".to_string(),
                gathered: Gathered::default(),
                modelled: false,
                senders: BTreeSet::new(),
            },
        ]);
        assert_eq!(
            nfkc_among(&parties, 0, "kid.said"),
            Err(
                "`nfkc` of the data `text` of the event `kid.said`, which the child `kid` of the \
                 member `m` may send, whose document has no model written with nothing given"
                    .to_string()
            )
        );
    }

    /// A parameter of an algorithm is read as each argument each call hands
    /// it, where the call is read, and a local as each value the body writes
    /// it in the same call; a variable a walk binds is refused. Turns red if
    /// a call's argument is read in the algorithm's scope, a local's write is
    /// left out, or a walk's variable is let through.
    #[test]
    fn a_parameter_is_each_argument_and_a_local_each_write() {
        let summary = Summary {
            name: "stable".to_string(),
            params: vec!["p".to_string()],
            writes: vec![(
                vec!["l".to_string()],
                Computation::Join(vec![data("p"), text("!")]),
            )],
            untraced: BTreeSet::from(["item".to_string()]),
            uses: vec![
                Computation::Not(Box::new(formed(NormalForm::IsStabilized, data("p")))),
                formed(NormalForm::Nfkc, data("l")),
            ],
        };
        let walked = Summary {
            name: "walked".to_string(),
            uses: vec![formed(NormalForm::Nfkc, data("item"))],
            untraced: BTreeSet::from(["item".to_string()]),
            ..Summary::default()
        };
        let gathered = Gathered {
            writes: vec![written_at(&["next"], text("q"), None)],
            summaries: Summaries::from([
                ("DocAlgorithm_stable".to_string(), summary),
                ("DocAlgorithm_walked".to_string(), walked),
            ]),
            ..Gathered::default()
        };
        let call = |operator: &str, arg: Computation| Computation::Call {
            operator: operator.to_string(),
            args: vec![arg],
            returns: Held::Boolean,
        };
        let mut reader = Reader::new(&gathered);
        reader
            .applied(&call("DocAlgorithm_stable", data("next")), &DOCUMENT)
            .expect("the texts of `next`");
        reader
            .applied(&call("DocAlgorithm_stable", text("r")), &DOCUMENT)
            .expect("a literal");
        assert_eq!(
            reader.applied(&call("DocAlgorithm_walked", text("r")), &DOCUMENT),
            Err(
                "`nfkc` of `item` of the algorithm `walked`, a variable a walk binds, whose \
                 texts the build does not trace"
                    .to_string()
            )
        );
        let tables = reader.tables();
        assert_eq!(
            tables.get(&NormalForm::IsStabilized),
            Some(&texts(&["q", "r"]))
        );
        assert_eq!(tables.get(&NormalForm::Nfkc), Some(&texts(&["q!", "r!"])));
    }

    /// Texts the build holds no finite set of are refused by why: a value
    /// read from itself, a place another party writes, the text of an
    /// integer that is no literal, the data of an event a member of the
    /// product sends or the platform gives, and more texts than
    /// [`TEXTS_HELD`]. Turns red if one is let through, or named otherwise.
    #[test]
    fn texts_the_build_cannot_list_are_refused_by_why() {
        let many: Vec<Json> = (0..65).map(|n| Json::String(n.to_string())).collect();
        let gathered = Gathered {
            writes: vec![written_at(
                &["t"],
                Computation::Join(vec![data("t"), text("a")]),
                None,
            )],
            untraced: BTreeMap::from([(
                vec!["h".to_string()],
                "an input the host gives".to_string(),
            )]),
            given: BTreeMap::from([("many".to_string(), many)]),
            foreign: BTreeMap::from([(
                "peer.text".to_string(),
                "which a member of the product sends",
            )]),
            ..Gathered::default()
        };
        let why = |value: Computation, trigger: Option<&str>| {
            Reader::new(&gathered)
                .applied(&formed(NormalForm::Nfkc, value), &Scope::document(trigger))
                .expect_err("texts the build cannot list")
        };
        let payload = || Computation::Payload {
            record: "r".to_string(),
            field: "text".to_string(),
        };
        assert_eq!(
            why(data("t"), None),
            "`nfkc` of `t`, written from a value read from itself, whose texts the build \
             holds no finite set of"
        );
        assert_eq!(
            why(
                Computation::Field(Box::new(data("h")), "f".to_string()),
                None
            ),
            "`nfkc` of `h.f`, an input the host gives"
        );
        assert_eq!(
            why(Computation::IntegerText(Box::new(data("n"))), None),
            "`nfkc` of the text of an integer that is no literal, whose texts the build holds \
             no finite set of"
        );
        assert_eq!(
            why(payload(), Some("peer.text")),
            "`nfkc` of the data `text` of the event `peer.text`, which a member of the product \
             sends"
        );
        assert_eq!(
            why(payload(), Some("done.state.a")),
            "`nfkc` of the data `text` of the event `done.state.a`, which the platform gives"
        );
        assert_eq!(
            why(Computation::Join(vec![data("many"), data("many")]), None),
            format!("`nfkc` of more than {TEXTS_HELD} texts, past what the build tables")
        );
    }
}
