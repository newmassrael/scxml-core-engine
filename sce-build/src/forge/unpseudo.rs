// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Reading a pseudocode rendering back into the IR.
//!
//! [`crate::forge::pseudo`] writes it; this reads it. The pair exists
//! to answer one question — *is the text a reviewer approved the same
//! document the compiler consumes* — and nothing else consumes this
//! module's output.
//!
//! # Why this produces a MODEL and not SCXML
//!
//! `rfc-pseudocode-review-surface.md` §13 left this open: whether the
//! reverse direction must write `b.scxml` or may stop at the IR. It
//! stops at the IR, and the cheaper answer is also the more correct
//! one.
//!
//! What has to be established is that the pseudocode and the document
//! say the same thing. Comparing `model(pseudo)` against
//! `model(scxml)` establishes exactly that. Writing `b.scxml` in
//! between adds a second artefact to the chain whose own fidelity would
//! then need its own proof — a longer chain proving the same claim. The
//! consumers that genuinely want SCXML text (the visualizer's own
//! `DOMParser` walk, the XSD, the W3C suite) read the AUTHORED
//! document, never a regenerated one, so none of them is served by it
//! either.
//!
//! # ⚠ This parser only has to accept what the renderer emits
//!
//! Not text a human typed, not a typo, not an unusual indent. That
//! relaxation is what makes the direction affordable at all: there are
//! no diagnostics to design, no recovery, and no stable public grammar
//! to keep. A line it does not recognise is an error, and the error is
//! for the pair's own test to read, not for an author.
//!
//! The grammar is the module comment of [`crate::forge::pseudo`]. Where
//! the two disagree, that one is right and this one is the defect.

use crate::comment_text;
use crate::forge::iteration_bound::IterationBound;
use crate::forge::model::{
    AlgorithmConst, AlgorithmConstType, AlgorithmModel, AlgorithmParam, AlgorithmSignature,
    AlgorithmStmt, AlgorithmValueType, BackpressurePolicy, BitSize, BoundedCollectionModel,
    BufferPoolModel, BufferPoolVariant, CachePolicy, CallArg, CborEntry, CodecEncoding, CodecField,
    CodecFrequency, CodecModel, CodecSource, CodecTestVector, CodecVariant, ContentLineEntry,
    ContentLineModel, ContractClause, CountRef, DecodedField, DecodedFieldValue, DecodedValue,
    Endian, FlagDef, FlagInput, FoldBody, GrammarCase, GrammarLiteral, GrammarModel, GrammarPart,
    GrammarRead, GrammarRule, GrammarToken, GrammarTokenValue, PeekByteSpec, PoolSharing,
    PresentIfAtom, PresentIfComparison, PresentIfOp, PresentIfPredicate, PresentIfScope,
    ProcedureAssign, ProcedureDoneParam, ProcedureHelper, ProcedureModel, ProcedureSendAction,
    ProcedureState, ProcedureTransition, TestVector, TestVectorArg, TestVectorValue, TlvAdmission,
    TlvEntryFlagBind, TlvEntryId, TlvKnown, TlvRepeat, TlvTerminateStrategy, ValueRange,
    VariantArm, VariantRefusal,
};
use crate::forge::model::{
    CapacitySource, CollectionOrdering, ConcurrencyMode, ConditionModel, Direction, EntryType,
    EnumModel, EnumVariant, EventSchemaModel, FilterModel, FilterType, ForgeDocument, ForgeField,
    FramerLength, InboxConfig, InterpolationAxis, InterpolationMethod, InterpolationModel,
    LengthCounts, LinkClass, LinkInboundEvent, LinkModel, LinkOutboundEvent, LinkRowInput,
    LinkTransmit, LookupEntry, LookupModel, MissPolicy, ObserverModel, OutOfBounds, OverflowPolicy,
    RangeRule, RateOfChangeRule, ReassemblyConfig, SceType, SchemaField, ThresholdMonitor,
    TimerModel, TransformModel, ValidatorModel, ValidatorRules, WorkerModel,
};
use crate::forge::value_type::{Bound, ValueType};
use crate::provenance::RequirementId;

/// Why a rendering could not be read back.
///
/// Carries the line so a failing round trip names where the two halves
/// disagree; nothing else reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// 1-based line number in the rendering.
    pub line: usize,
    /// What was wrong, in the pair's own terms.
    pub why: String,
}

/// `ty` with the bound a page writes as its own clause (`cap <n>`,
/// `returns-max <n>`, with `limit <name>`) folded back into it as the bracket
/// on its outermost text, byte string or list (docs/adr/0086, section 1.2):
/// the inverse of the renderer, which writes a slot's shape and its bound
/// apart.
fn with_page_bound(
    ty: AlgorithmValueType,
    max: Option<u32>,
    limit: Option<String>,
    line: usize,
) -> Result<AlgorithmValueType, ParseError> {
    let Some(max) = max else {
        return Ok(ty);
    };
    let shape = ty.as_attr();
    // A slot's bound states no lower count (docs/adr/0086, section 15.7).
    ty.with_outer_bound(crate::forge::value_type::Bound {
        max,
        limit,
        min: 0,
        expr: None,
        open: None,
    })
    .map_err(|_| ParseError {
        line,
        why: format!("`{shape}` has no length for a bound of {max} to bound"),
    })
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.why)
    }
}

/// One rendered line: how deep it sits and what it says.
struct Line<'a> {
    number: usize,
    depth: usize,
    text: &'a str,
}

fn lines_of(input: &str) -> Vec<Line<'_>> {
    input
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, l)| {
            let indent = l.len() - l.trim_start().len();
            Line {
                number: i + 1,
                // Two spaces per level, which is what `Out::line`
                // writes. An odd indent cannot occur in the renderer's
                // output, so it is not a case this parser handles.
                depth: indent / 2,
                text: l.trim_start(),
            }
        })
        .collect()
}

/// Split a body into each top-level line and the lines nested under it.
///
/// The tree the nested kinds need, built once here rather than by each
/// parser counting indents for itself. A line's children are the run
/// that follows it at a greater depth; the run ends at the next line
/// back at its own depth or shallower.
fn group<'a>(body: &[&'a Line<'a>]) -> Vec<(&'a Line<'a>, Vec<&'a Line<'a>>)> {
    let mut out: Vec<(&Line<'_>, Vec<&Line<'_>>)> = Vec::new();
    let Some(top) = body.first().map(|l| l.depth) else {
        return out;
    };
    let mut i = 0;
    while i < body.len() {
        let head = body[i];
        let mut kids = Vec::new();
        i += 1;
        while i < body.len() && body[i].depth > top {
            kids.push(body[i]);
            i += 1;
        }
        out.push((head, kids));
    }
    out
}

/// Author text, with the renderer's escaping undone.
fn undo(s: &str, line: usize) -> Result<String, ParseError> {
    comment_text::decode(s).ok_or_else(|| ParseError {
        line,
        why: format!("`{s}` is not text this renderer could have written"),
    })
}

/// A node's traceability family as read back — the reader's half of
/// the renderer's `Out::traceability`, which states the line shapes.
#[derive(Default)]
struct Traced {
    req: Vec<RequirementId>,
    provenance: Vec<crate::provenance::SpecProvenance>,
    unresolved: Vec<crate::provenance::UnresolvedMarker>,
}

/// Read `l`, with the lines nested under it, as one traceability line;
/// `false` when it is not one.
///
/// ⚠ A line `<word> = <expr>` is an assignment to a variable of that
/// name, never an annotation: the renderer refuses an annotation value
/// that begins with `=` so that this test is exact rather than a guess.
fn read_traceability(l: &Line<'_>, sub: &[&Line<'_>], t: &mut Traced) -> Result<bool, ParseError> {
    let Some((word, value)) = l.text.split_once(' ') else {
        return Ok(false);
    };
    if value.is_empty() || value.starts_with('=') {
        return Ok(false);
    }
    let kind = match word {
        "req" | "provenance" => {
            if let Some(extra) = sub.first() {
                return Err(ParseError {
                    line: extra.number,
                    why: format!("a `{word}` line holds nothing under it"),
                });
            }
            let value = undo(value, l.number)?;
            if word == "req" {
                t.req.push(RequirementId(value));
            } else {
                t.provenance.push(
                    crate::provenance::SpecProvenance::parse_compact(&value).ok_or_else(|| {
                        ParseError {
                            line: l.number,
                            why: format!("`{value}` is not a provenance anchor"),
                        }
                    })?,
                );
            }
            return Ok(true);
        }
        "unresolved" => crate::provenance::MarkerKind::Unresolved,
        "assumed" => crate::provenance::MarkerKind::Assumed,
        _ => return Ok(false),
    };
    let mut marker = crate::provenance::UnresolvedMarker {
        id: undo(value, l.number)?,
        kind,
        ..Default::default()
    };
    for k in sub {
        if let Some(reason) = k.text.strip_prefix("reason ") {
            marker.reason = Some(undo(reason, k.number)?);
        } else if let Some(candidates) = k.text.strip_prefix("candidates ") {
            marker.candidates = undo_each(candidates, k.number)?;
        } else {
            return Err(ParseError {
                line: k.number,
                why: format!("`{}` is not a marker line", k.text),
            });
        }
    }
    t.unresolved.push(marker);
    Ok(true)
}

/// The traceability lines that open `kids`, and the lines after them —
/// for a node whose family the renderer writes first under its head.
fn split_traceability<'a>(
    kids: &[&'a Line<'a>],
) -> Result<(Traced, Vec<&'a Line<'a>>), ParseError> {
    let mut traced = Traced::default();
    let mut rest = Vec::new();
    let mut leading = true;
    for (l, sub) in group(kids) {
        if leading && read_traceability(l, &sub, &mut traced)? {
            continue;
        }
        leading = false;
        rest.push(l);
        rest.extend(sub);
    }
    Ok((traced, rest))
}

/// One word of a clause, as `crate::forge::pseudo::word` wrote it.
///
/// The escaped space is undone BEFORE `undo`, and it has to be that way
/// round: `comment_text::decode` refuses `\x20`, so running it first
/// would reject every value this layer encoded. The order is
/// unambiguous because a literal backslash in the author's text reaches
/// the output as `\x5C`, so the four characters `\x20` there can only
/// be the escape the renderer wrote.
fn undo_word(s: &str, line: usize) -> Result<String, ParseError> {
    undo(&s.replace(crate::forge::pseudo::WORD_SPACE, " "), line)
}

/// Read a rendering back into a document.
///
/// Covers the kinds the round-trip gate exercises today; a head this
/// module does not know is an error rather than a guess, for the same
/// reason the renderer refuses rather than abbreviates.
pub fn parse(input: &str) -> Result<ForgeDocument, ParseError> {
    let lines = lines_of(input);

    // The readers below go a call deeper for each line a line stands under,
    // and no document renders one deeper than its elements may nest.
    if let Some(l) = lines.iter().find(|l| l.depth > crate::nesting::DEEPEST) {
        return Err(ParseError {
            line: l.number,
            why: crate::nesting::too_deep("the lines nest"),
        });
    }

    // A derived line came from a deployment, not from a document, so
    // there is no document to read this text back into. Refused here,
    // before any kind's parser runs, because the alternative — dropping
    // the lines and reading the rest — would let a round trip report
    // that it had verified a text part of which it never looked at.
    // `crate::forge::pseudo::DEPLOYMENT_SIGIL` is the one spelling.
    if let Some(l) = lines
        .iter()
        .find(|l| l.text.split_whitespace().next() == Some(crate::forge::pseudo::DEPLOYMENT_SIGIL))
    {
        return Err(ParseError {
            line: l.number,
            why: format!(
                "`{}` starts a line a deployment wrote, and a deployment is not \
                 part of any document — read back the rendering made without one",
                crate::forge::pseudo::DEPLOYMENT_SIGIL
            ),
        });
    }

    let head = lines.first().ok_or_else(|| ParseError {
        line: 0,
        why: "empty rendering".to_string(),
    })?;
    let keyword = head.text.split_whitespace().next().unwrap_or("");
    let body: Vec<&Line<'_>> = lines.iter().skip(1).collect();

    // Indentation carries the structure, so it is checked rather than
    // ignored: a line that drifted a level is a disagreement between
    // the two halves, and this is the only place that can see it.
    if head.depth != 0 {
        return Err(ParseError {
            line: head.number,
            why: "a head must sit at depth 0".to_string(),
        });
    }
    // A line may go one level deeper than the one before it and no
    // more. That is weaker than "every body line sits at depth 1" —
    // which was true while every kind read here was flat — and it is
    // the invariant that survives the nested kinds: a jump of two means
    // the two halves disagree about structure, and nothing else can see
    // it.
    let mut previous = 0usize;
    for l in &body {
        if l.depth > previous + 1 || l.depth == 0 {
            return Err(ParseError {
                line: l.number,
                why: format!("depth {} cannot follow depth {previous}", l.depth),
            });
        }
        previous = l.depth;
    }

    match keyword {
        "condition" => parse_condition(head, &body).map(ForgeDocument::Condition),
        "timer" => parse_timer(head).map(ForgeDocument::Timer),
        "enum" => parse_enum(head, &body).map(ForgeDocument::Enum),
        "transform" => parse_transform(head, &body).map(ForgeDocument::Transform),
        "event-schema" => parse_event_schema(head, &body).map(ForgeDocument::EventSchema),
        "lookup" => parse_lookup(head, &body).map(ForgeDocument::Lookup),
        "validator" => parse_validator(head, &body).map(ForgeDocument::Validator),
        "filter" => parse_filter(head, &body).map(ForgeDocument::Filter),
        "interpolation" => parse_interpolation(head, &body).map(ForgeDocument::Interpolation),
        "bounded-collection" => {
            parse_bounded_collection(head).map(ForgeDocument::BoundedCollection)
        }
        "worker" => parse_worker(head).map(ForgeDocument::Worker),
        "buffer-pool" => parse_buffer_pool(head, &body).map(ForgeDocument::BufferPool),
        "link" => parse_link(head, &body).map(ForgeDocument::Link),
        "observer" => parse_observer(head, &body).map(ForgeDocument::Observer),
        "algorithm" => parse_algorithm(head, &body).map(ForgeDocument::Algorithm),
        "procedure" => parse_procedure(head, &body).map(ForgeDocument::Procedure),
        "codec" => parse_codec(head, &body).map(ForgeDocument::Codec),
        "machine" => parse_statechart(head, &body).map(|m| ForgeDocument::Statechart(Box::new(m))),
        other => Err(ParseError {
            line: head.number,
            why: format!("`{other}` is not a kind this reader covers yet"),
        }),
    }
}

/// `transform <name>` with `in`/`out` fields, split by their keyword.
///
/// The direction is read from the line rather than from position,
/// which is the same choice the renderer made when it printed the
/// keyword instead of relying on which list the field came out of.
fn parse_transform(head: &Line<'_>, body: &[&Line<'_>]) -> Result<TransformModel, ParseError> {
    let mut m = TransformModel {
        name: head_name(head)?,
        inputs: Vec::new(),
        outputs: Vec::new(),
        source_location: None,
    };
    for l in body {
        let f = parse_field(l)?;
        match f.direction {
            Direction::Out => m.outputs.push(f),
            _ => m.inputs.push(f),
        }
    }
    Ok(m)
}

/// `event-schema <name> event <event>`, then what it says about having no
/// field (`payload none`, and the datamodel's open markers), then the fields.
///
/// The renderer writes the first two under the head, ahead of every field,
/// so they are read from that leading run only: a `payload none` after a
/// field is not a line the renderer wrote. A `revision <n>` line, when the
/// document declares one, is written first of all.
fn parse_event_schema(head: &Line<'_>, body: &[&Line<'_>]) -> Result<EventSchemaModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    if w.get(2) != Some(&"event") {
        return Err(ParseError {
            line: head.number,
            why: "an event-schema head needs `event <name>`".to_string(),
        });
    }
    let mut payload_none = false;
    let mut revision: Option<u32> = None;
    let mut traced = Traced::default();
    let mut fields: Vec<SchemaField> = Vec::new();
    let mut leading = true;
    for (l, sub) in group(body) {
        if leading {
            if let Some(rest) = l.text.strip_prefix("revision ") {
                if revision.is_some() || payload_none || !sub.is_empty() {
                    return Err(ParseError {
                        line: l.number,
                        why: "a `revision` line is written once, first, and holds nothing \
                              under it"
                            .to_string(),
                    });
                }
                revision = Some(rest.trim().parse().map_err(|_| ParseError {
                    line: l.number,
                    why: format!("`{rest}` is not a revision this renderer could have written"),
                })?);
                continue;
            }
            if l.text == "payload none" {
                if let Some(extra) = sub.first() {
                    return Err(ParseError {
                        line: extra.number,
                        why: "a `payload none` line holds nothing under it".to_string(),
                    });
                }
                payload_none = true;
                continue;
            }
            if read_traceability(l, &sub, &mut traced)? {
                continue;
            }
        }
        leading = false;
        if let Some(extra) = sub.first() {
            return Err(ParseError {
                line: extra.number,
                why: "a field line holds nothing under it".to_string(),
            });
        }
        fields.push(parse_schema_field(l)?);
    }
    // An event-schema's model has no place for a requirement or a provenance
    // anchor, so a line naming one is not something `render` wrote — refused
    // rather than dropped. The document's own claims are its root's
    // (`ParsedForge::requirements`), written on a page beside the kind basis
    // by `pseudo::with_root_claims`, which `render` does not write either.
    if !traced.req.is_empty() || !traced.provenance.is_empty() {
        return Err(ParseError {
            line: head.number,
            why: "an event-schema takes no `req` or `provenance` line".to_string(),
        });
    }
    Ok(EventSchemaModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        event_name: undo(w.get(3).copied().unwrap_or(""), head.number)?,
        fields,
        payload_none,
        datamodel_markers: traced.unresolved,
        revision,
        source_location: None,
    })
}

/// `lookup <name>` with the input field, the output field, the entries
/// and the miss policy.
fn parse_lookup(head: &Line<'_>, body: &[&Line<'_>]) -> Result<LookupModel, ParseError> {
    let mut fields: Vec<ForgeField> = Vec::new();
    let mut entries: Vec<LookupEntry> = Vec::new();
    let mut miss: Option<MissPolicy> = None;

    for l in body {
        if let Some(rest) = l.text.strip_prefix("miss ") {
            miss = Some(match rest.strip_prefix("default ") {
                Some(v) => MissPolicy::Default(undo(v, l.number)?),
                None if rest == "error" => MissPolicy::Error,
                None => {
                    return Err(ParseError {
                        line: l.number,
                        why: format!("`miss {rest}` is not a miss policy"),
                    })
                }
            });
        } else if let Some((key, rest)) = l.text.split_once(" -> ") {
            let (value, reqs) = match rest.split_once(" req ") {
                Some((v, r)) => (v, r.split_whitespace().collect::<Vec<_>>()),
                None => (rest, Vec::new()),
            };
            entries.push(LookupEntry {
                key: undo(key, l.number)?,
                value: undo(value, l.number)?,
                requirements: reqs
                    .into_iter()
                    .map(|r| undo(r, l.number).map(RequirementId))
                    .collect::<Result<_, _>>()?,
            });
        } else {
            fields.push(parse_field(l)?);
        }
    }

    if fields.len() != 2 {
        return Err(ParseError {
            line: head.number,
            why: format!(
                "a lookup needs an input and an output; found {}",
                fields.len()
            ),
        });
    }
    let miss_policy = miss.ok_or_else(|| ParseError {
        line: head.number,
        why: "a lookup needs a miss policy".to_string(),
    })?;
    let mut it = fields.into_iter();
    Ok(LookupModel {
        name: head_name(head)?,
        input: it.next().expect("two fields"),
        output: it.next().expect("two fields"),
        entries,
        miss_policy,
        source_location: None,
    })
}

/// `validator <name>` with fields and the three rule shapes.
fn parse_validator(head: &Line<'_>, body: &[&Line<'_>]) -> Result<ValidatorModel, ParseError> {
    let mut m = ValidatorModel {
        name: head_name(head)?,
        inputs: Vec::new(),
        rules: ValidatorRules {
            ranges: Vec::new(),
            rate_of_changes: Vec::new(),
            plausibility: None,
            plausibility_spelling: None,
        },
        source_location: None,
    };
    for l in body {
        let w: Vec<&str> = l.text.split_whitespace().collect();
        match w.first().copied() {
            Some("range") => {
                let id = undo(w.get(1).copied().unwrap_or(""), l.number)?;
                // A bound is read as the page spells it — the author's
                // spelling — and valued by its field's type, as the parser
                // values it, so `0x00` reads back as the model's `0` and
                // keeps `0x00` for the next rendering.
                let field_type = m
                    .inputs
                    .iter()
                    .find(|f| f.id == id)
                    .map(|f| f.sce_type.clone());
                let bound = |at: usize| -> Result<(String, String), ParseError> {
                    let spelling = undo(w.get(at).copied().unwrap_or(""), l.number)?;
                    let value = match &field_type {
                        Some(ty) => ty
                            .numeric_literal(&spelling)
                            .map(crate::forge::model::NumericLiteral::to_source)
                            .map_err(|rule| ParseError {
                                line: l.number,
                                why: format!("range bound `{spelling}` is not {rule}"),
                            })?,
                        None => spelling.clone(),
                    };
                    Ok((value, spelling))
                };
                let mut r = RangeRule {
                    id,
                    min: None,
                    max: None,
                    min_text: String::new(),
                    max_text: String::new(),
                };
                let mut i = 2;
                while i < w.len() {
                    match w[i] {
                        "min" => {
                            let (value, spelling) = bound(i + 1)?;
                            r.min = Some(value);
                            r.min_text = spelling;
                        }
                        "max" => {
                            let (value, spelling) = bound(i + 1)?;
                            r.max = Some(value);
                            r.max_text = spelling;
                        }
                        other => {
                            return Err(ParseError {
                                line: l.number,
                                why: format!("`{other}` is not a range clause"),
                            })
                        }
                    }
                    i += 2;
                }
                m.rules.ranges.push(r);
            }
            Some("rate") => {
                let interval = w
                    .get(5)
                    .and_then(|v| v.strip_suffix("ms"))
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| ParseError {
                        line: l.number,
                        why: "a rate needs `interval <n>ms`".to_string(),
                    })?;
                m.rules.rate_of_changes.push(RateOfChangeRule {
                    id: undo(w.get(1).copied().unwrap_or(""), l.number)?,
                    max_delta: undo(w.get(3).copied().unwrap_or(""), l.number)?,
                    sample_interval_ms: interval,
                });
            }
            Some("plausibility") => {
                let rest = l.text.strip_prefix("plausibility ").unwrap_or("");
                m.rules.plausibility = Some(undo(rest, l.number)?);
            }
            _ => m.inputs.push(parse_field(l)?),
        }
    }
    Ok(m)
}

/// `<keyword> <name>` — the shape every head starts with.
fn head_name(head: &Line<'_>) -> Result<String, ParseError> {
    let rest = head
        .text
        .split_once(' ')
        .map(|(_, r)| r)
        .ok_or_else(|| ParseError {
            line: head.number,
            why: "a head with no name".to_string(),
        })?;
    undo(rest.split_whitespace().next().unwrap_or(""), head.number)
}

/// A rational as [`Rational`](crate::forge::quantity::Rational)'s own
/// `Display` writes it: `n` when the denominator is one, else `n/d`.
///
/// The fields are private, so the way back is `Rational::new`, which
/// also re-canonicalises — a value that reduces differently than it was
/// written comes back as the same rational, which is what the model
/// holds anyway.
fn rational(s: &str, line: usize) -> Result<crate::forge::quantity::Rational, ParseError> {
    let bad = || ParseError {
        line,
        why: format!("`{s}` is not a rational this renderer could have written"),
    };
    let (num, denom) = match s.split_once('/') {
        Some((n, d)) => (
            n.parse::<i64>().map_err(|_| bad())?,
            d.parse::<i64>().map_err(|_| bad())?,
        ),
        None => (s.parse::<i64>().map_err(|_| bad())?, 1),
    };
    crate::forge::quantity::Rational::new(num, denom).ok_or_else(bad)
}

/// `(in|out|internal) <id>: <type> <clause>...`
fn parse_field(line: &Line<'_>) -> Result<ForgeField, ParseError> {
    parse_typed_field(line, SceType::from_attr)
}

/// [`parse_field`] for a field of an event schema, whose type is any type of
/// the one type grammar, every bound inside it (docs/adr/0086), written as one
/// word as the renderer writes it.
///
/// A field of a link's handle type is written `link:<alias>` (docs/adr/0111,
/// amendment of 2026-12-14) and read back as the record it is held in, under
/// the alias a schema that imports no record of a handle holds it by
/// ([`crate::forge::link_handle::slot_index_alias`]): a page writes no import.
fn parse_schema_field(line: &Line<'_>) -> Result<SchemaField, ParseError> {
    let (type_word, _) = split_type_word(after_words(line.text, 2));
    let link = type_word
        .strip_prefix(crate::model::LINK_TYPE_PREFIX)
        .map(str::to_string);
    let mut field = parse_typed_field(line, |word| match &link {
        Some(_) => Some(ValueType::Record {
            alias: crate::forge::link_handle::slot_index_alias(std::iter::empty::<(
                &str,
                &str,
                &str,
            )>()),
        }),
        None => crate::forge::value_type::WrittenType::read(word)
            .ok()?
            .bounded()
            .ok(),
    })?;
    field.link = link;
    Ok(field)
}

/// A field line, its type read by `read_type`.
fn parse_typed_field<T>(
    line: &Line<'_>,
    read_type: impl FnOnce(&str) -> Option<T>,
) -> Result<ForgeField<T>, ParseError> {
    let mut words = line.text.split_whitespace();
    let dir = match words.next() {
        Some("in") => Direction::In,
        Some("out") => Direction::Out,
        Some("internal") => Direction::Internal,
        _ => {
            return Err(ParseError {
                line: line.number,
                why: "a field must start with in / out / internal".to_string(),
            })
        }
    };
    let id = words
        .next()
        .and_then(|w| w.strip_suffix(':'))
        .ok_or_else(|| ParseError {
            line: line.number,
            why: "a field needs `<id>:`".to_string(),
        })?;
    // The type ends at the first space outside its brackets
    // ([`split_type_word`]): a member's bracket is spelled with one.
    let (type_word, clauses) = split_type_word(after_words(line.text, 2));
    if type_word.is_empty() {
        return Err(ParseError {
            line: line.number,
            why: "a field needs a type".to_string(),
        });
    }
    let sce_type = read_type(type_word).ok_or_else(|| ParseError {
        line: line.number,
        why: format!("`{type_word}` is not an sce:type"),
    })?;

    let mut f = ForgeField {
        id: undo(id, line.number)?,
        sce_type,
        direction: dir,
        expr: None,
        // A pseudocode line is not a row of the SCXML document.
        expr_spelling: None,
        expr_splices: None,
        quantity: None,
        max_size: None,
        limit: None,
        default_covers: Vec::new(),
        retain: None,
        initial: None,
        initial_spelling: None,
        since: None,
        optional_since: None,
        default: None,
        default_spelling: None,
        sensitivity: None,
        valid_time: false,
        link: None,
        lent: false,
        // Nor does the page hold the row a refusal of the field is placed on.
        line: None,
    };

    // ⚠ The expression is taken from the LINE, not rebuilt from its
    // words. `rest[i + 1..].join(" ")` collapses every run of spaces
    // to one, and an expression is author text: a document aligning
    // the arms of a nested conditional came back with its alignment
    // gone, so the page was right and the read-back was not. The
    // clauses before `=` are all single words, and an id cannot hold a
    // space, so the first ` = ` in the line is the separator whatever
    // the expression contains after it.
    if let Some((_, expr)) = line.text.split_once(" = ") {
        f.expr = Some(undo(expr, line.number)?);
    }

    // Clauses, in the order the renderer writes them. Anything else is
    // an error: a clause silently skipped is exactly the loss the pair
    // exists to detect.
    let rest: Vec<&str> = clauses.split_whitespace().collect();
    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "=" => break,
            "max-size" => {
                f.max_size = rest.get(i + 1).and_then(|v| v.parse().ok());
                i += 2;
            }
            "quantity" => {
                let scale = rational(rest.get(i + 1).copied().unwrap_or(""), line.number)?;
                let offset = rational(rest.get(i + 2).copied().unwrap_or(""), line.number)?;
                let unit = crate::forge::quantity::UnitTag::intern(&undo_word(
                    rest.get(i + 3).copied().unwrap_or(""),
                    line.number,
                )?);
                f.quantity = Some(crate::forge::quantity::Quantity {
                    scale,
                    offset,
                    unit,
                });
                i += 4;
            }
            // `retain <scope>` and `initial <value>` — each attribute its
            // own clause, as the renderer writes them. A retained field
            // carries both (`retain nvm initial 7`); a field a transform
            // reads through `previous()` carries `initial` alone.
            //
            // ⚠ This reader used to take `initial` only as the second half
            // of `retain`, so the page of a document whose field declared
            // a first value for `previous()` could not be read back — its
            // own renderer's output, refused. Whether a pair is COMPLETE
            // (a retained field with no first value) is validation's to
            // say, and it does; a reader that decides it too refuses
            // pages rather than documents.
            "retain" => {
                f.retain = Some(undo_word(
                    rest.get(i + 1).copied().unwrap_or(""),
                    line.number,
                )?);
                i += 2;
            }
            "initial" => {
                f.initial = Some(undo_word(
                    rest.get(i + 1).copied().unwrap_or(""),
                    line.number,
                )?);
                i += 2;
            }
            // `since <revision>` and `default "<text>"` — a field a later
            // revision of its event schema added. The default is a JSON
            // string of the text the author wrote, as the renderer quotes it.
            "since" => {
                let written = rest.get(i + 1).copied().unwrap_or("");
                f.since = Some(written.parse().map_err(|_| ParseError {
                    line: line.number,
                    why: format!("`{written}` is not a revision this renderer could have written"),
                })?);
                i += 2;
            }
            // `optional-since <revision>` — the revision of its event schema
            // that widened an optional field (docs/adr/0055, section 6).
            "optional-since" => {
                let written = rest.get(i + 1).copied().unwrap_or("");
                f.optional_since = Some(written.parse().map_err(|_| ParseError {
                    line: line.number,
                    why: format!("`{written}` is not a revision this renderer could have written"),
                })?);
                i += 2;
            }
            "default" => {
                let quoted = undo_word(rest.get(i + 1).copied().unwrap_or(""), line.number)?;
                f.default = Some(serde_json::from_str(&quoted).map_err(|_| ParseError {
                    line: line.number,
                    why: format!(
                        "`{quoted}` is not a quoted default this renderer could have written"
                    ),
                })?);
                i += 2;
            }
            // `sensitivity <mark>` — how the field is redacted where a record
            // of its schema is written to a durable log (docs/adr/0109, D14).
            "sensitivity" => {
                let written = rest.get(i + 1).copied().unwrap_or("");
                f.sensitivity = Some(
                    crate::forge::model::Sensitivity::from_name(written).ok_or_else(|| {
                        ParseError {
                            line: line.number,
                            why: format!(
                                "`{written}` is not a mark this renderer could have written"
                            ),
                        }
                    })?,
                );
                i += 2;
            }
            // `valid-time from` — the field an entry of the event journal
            // holds from (docs/adr/0114, D5); `from` is the one mark.
            "valid-time" => {
                let written = rest.get(i + 1).copied().unwrap_or("");
                if written != "from" {
                    return Err(ParseError {
                        line: line.number,
                        why: format!(
                            "`{written}` is not a valid time this renderer could have written"
                        ),
                    });
                }
                f.valid_time = true;
                i += 2;
            }
            // `lent` — the field holds a slot a pool lent in place of its
            // bytes (docs/adr/0111, D7).
            "lent" => {
                f.lent = true;
                i += 1;
            }
            // `default-covers <a> <b> ...` — variadic, so it runs to the
            // end of the word-shaped clauses. It is written last among
            // them for exactly that reason, and it stops at `=` because
            // the expression that may follow is not one of its members.
            "default-covers" => {
                let end = rest[i + 1..]
                    .iter()
                    .position(|w| *w == "=")
                    .map_or(rest.len(), |at| i + 1 + at);
                f.default_covers = rest[i + 1..end]
                    .iter()
                    .map(|c| undo_word(c, line.number))
                    .collect::<Result<_, _>>()?;
                i = end;
            }
            other => {
                return Err(ParseError {
                    line: line.number,
                    why: format!("`{other}` is not a field clause this reader covers"),
                })
            }
        }
    }
    Ok(f)
}

fn parse_condition(head: &Line<'_>, body: &[&Line<'_>]) -> Result<ConditionModel, ParseError> {
    let mut m = ConditionModel {
        name: head_name(head)?,
        inputs: Vec::new(),
        expr: String::new(),
        expr_spelling: None,
        source_location: None,
    };
    for l in body {
        if let Some(rest) = l.text.strip_prefix("when ") {
            m.expr = undo(rest, l.number)?;
        } else {
            m.inputs.push(parse_field(l)?);
        }
    }
    Ok(m)
}

/// `timer <name> period <n>us fire <e> [reset-on <e>] [cancel-on-exit <s>]`
fn parse_timer(head: &Line<'_>) -> Result<TimerModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let mut m = TimerModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        period_us: 0,
        reset_on_event: None,
        cancel_on_state_exit: None,
        fire_event: String::new(),
        source_location: None,
    };
    let mut i = 2;
    while i < w.len() {
        match w[i] {
            "period" => {
                let v = w.get(i + 1).and_then(|v| v.strip_suffix("us"));
                m.period_us = v.and_then(|v| v.parse().ok()).ok_or_else(|| ParseError {
                    line: head.number,
                    why: "period must be `<n>us`".to_string(),
                })?;
                i += 2;
            }
            "fire" => {
                m.fire_event = undo(w.get(i + 1).copied().unwrap_or(""), head.number)?;
                i += 2;
            }
            "reset-on" => {
                m.reset_on_event = Some(undo(w.get(i + 1).copied().unwrap_or(""), head.number)?);
                i += 2;
            }
            "cancel-on-exit" => {
                m.cancel_on_state_exit =
                    Some(undo(w.get(i + 1).copied().unwrap_or(""), head.number)?);
                i += 2;
            }
            other => {
                return Err(ParseError {
                    line: head.number,
                    why: format!("`{other}` is not a timer clause"),
                })
            }
        }
    }
    Ok(m)
}

/// `enum <name>: <type> [strict]` with `variant <name> = <n> [text <t>] [@line <n>]`
fn parse_enum(head: &Line<'_>, body: &[&Line<'_>]) -> Result<EnumModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let name = w
        .get(1)
        .and_then(|n| n.strip_suffix(':'))
        .ok_or_else(|| ParseError {
            line: head.number,
            why: "an enum head needs `<name>:`".to_string(),
        })?;
    let type_word = w.get(2).copied().unwrap_or("");
    let underlying_type = SceType::from_attr(type_word).ok_or_else(|| ParseError {
        line: head.number,
        why: format!("`{type_word}` is not an sce:type"),
    })?;

    let mut m = EnumModel {
        name: undo(name, head.number)?,
        underlying_type,
        variants: Vec::new(),
        strict_variants: w.get(3) == Some(&"strict"),
        revision: None,
        source_location: None,
    };

    for (index, l) in body.iter().enumerate() {
        // `revision <n>`, the first line under the head when the enum
        // declares one (docs/adr/0044), and nowhere else.
        if let Some(rest) = l.text.strip_prefix("revision ") {
            if index != 0 {
                return Err(ParseError {
                    line: l.number,
                    why: "a `revision` line is written once, first".to_string(),
                });
            }
            m.revision = Some(rest.trim().parse().map_err(|_| ParseError {
                line: l.number,
                why: format!("`{rest}` is not a revision this renderer could have written"),
            })?);
            continue;
        }
        let w: Vec<&str> = l.text.split_whitespace().collect();
        if w.first() != Some(&"variant") {
            return Err(ParseError {
                line: l.number,
                why: format!("`{}` is not an enum body line", l.text),
            });
        }
        // ⚠ The spelling comes back too. The page carries the wire key
        // the way the author wrote it — hex, wherever the protocol's
        // own table is hex — so a reader that took only decimal would
        // fail on exactly the documents the spelling exists for.
        let spelling = w.get(3).copied().ok_or_else(|| ParseError {
            line: l.number,
            why: "a variant needs `= <n>`".to_string(),
        })?;
        // The parser's own reader, not a second one here: two answers
        // to "what is a variant value" is how the pair drifts apart.
        let value =
            crate::forge::parser::parse_variant_value(spelling).ok_or_else(|| ParseError {
                line: l.number,
                why: format!("`{spelling}` is not a value this renderer could have written"),
            })?;
        // `text <t>` comes before `@line`, when the variant has a text of its own
        // (docs/adr/0015).
        let (text, at) = match (w.get(4), w.get(5)) {
            (Some(&"text"), Some(t)) => (Some(undo(t, l.number)?), 6),
            _ => (None, 4),
        };
        // `since <n>` follows the text, when a later revision added the
        // variant (docs/adr/0044).
        let (since, at) = match (w.get(at), w.get(at + 1)) {
            (Some(&"since"), Some(n)) => (
                Some(n.parse().map_err(|_| ParseError {
                    line: l.number,
                    why: format!("`{n}` is not a revision this renderer could have written"),
                })?),
                at + 2,
            ),
            _ => (None, at),
        };
        let source_line = match (w.get(at), w.get(at + 1)) {
            (Some(&"@line"), Some(n)) => n.parse().ok(),
            _ => None,
        };
        m.variants.push(EnumVariant {
            name: undo(w.get(1).copied().unwrap_or(""), l.number)?,
            value,
            value_text: spelling.to_string(),
            text,
            since,
            source_line,
        });
    }
    Ok(m)
}

/// An `f64` as the renderer's `num` wrote it.
fn number(s: &str, line: usize) -> Result<f64, ParseError> {
    s.parse().map_err(|_| ParseError {
        line,
        why: format!("`{s}` is not a number this renderer could have written"),
    })
}

/// `filter <name> <type> [window <n>] [alpha <f>]` with two fields.
fn parse_filter(head: &Line<'_>, body: &[&Line<'_>]) -> Result<FilterModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let filter_type = match w.get(2).copied() {
        Some("moving-average") => FilterType::MovingAverage,
        Some("low-pass") => FilterType::LowPass,
        Some("debounce") => FilterType::Debounce,
        other => {
            return Err(ParseError {
                line: head.number,
                why: format!("`{}` is not a filter type", other.unwrap_or("")),
            })
        }
    };
    let mut window = None;
    let mut alpha = None;
    let mut i = 3;
    while i < w.len() {
        match w[i] {
            "window" => window = w.get(i + 1).and_then(|v| v.parse().ok()),
            "alpha" => alpha = Some(number(w.get(i + 1).copied().unwrap_or(""), head.number)?),
            other => {
                return Err(ParseError {
                    line: head.number,
                    why: format!("`{other}` is not a filter clause"),
                })
            }
        }
        i += 2;
    }
    let fields: Vec<ForgeField> = body
        .iter()
        .map(|l| parse_field(l))
        .collect::<Result<_, _>>()?;
    if fields.len() != 2 {
        return Err(ParseError {
            line: head.number,
            why: format!(
                "a filter needs an input and an output; found {}",
                fields.len()
            ),
        });
    }
    let mut it = fields.into_iter();
    Ok(FilterModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        input: it.next().expect("two fields"),
        output: it.next().expect("two fields"),
        filter_type,
        window,
        alpha,
        source_location: None,
    })
}

/// `interpolation <name> method <m> out-of-bounds <o>` with fields,
/// axes and the value grid.
fn parse_interpolation(
    head: &Line<'_>,
    body: &[&Line<'_>],
) -> Result<InterpolationModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let method = match w.get(3).copied() {
        Some("linear") => InterpolationMethod::Linear,
        Some("bilinear") => InterpolationMethod::Bilinear,
        other => {
            return Err(ParseError {
                line: head.number,
                why: format!("`{}` is not an interpolation method", other.unwrap_or("")),
            })
        }
    };
    let out_of_bounds = match w.get(5).copied() {
        Some("clamp") => OutOfBounds::Clamp,
        Some("extrapolate") => OutOfBounds::Extrapolate,
        Some("error") => OutOfBounds::Error,
        other => {
            return Err(ParseError {
                line: head.number,
                why: format!("`{}` is not an out-of-bounds policy", other.unwrap_or("")),
            })
        }
    };

    let mut fields: Vec<ForgeField> = Vec::new();
    let mut axes: Vec<InterpolationAxis> = Vec::new();
    let mut values: Vec<f64> = Vec::new();
    for l in body {
        let lw: Vec<&str> = l.text.split_whitespace().collect();
        match lw.first().copied() {
            Some("axis") => {
                if lw.get(2) != Some(&"breakpoints") {
                    return Err(ParseError {
                        line: l.number,
                        why: "an axis needs `breakpoints`".to_string(),
                    });
                }
                axes.push(InterpolationAxis {
                    input_id: undo(lw.get(1).copied().unwrap_or(""), l.number)?,
                    breakpoints: lw[3..]
                        .iter()
                        .map(|v| number(v, l.number))
                        .collect::<Result<_, _>>()?,
                });
            }
            Some("values") => {
                values = lw[1..]
                    .iter()
                    .map(|v| number(v, l.number))
                    .collect::<Result<_, _>>()?;
            }
            _ => fields.push(parse_field(l)?),
        }
    }
    let output = fields.pop().ok_or_else(|| ParseError {
        line: head.number,
        why: "an interpolation needs an output field".to_string(),
    })?;
    Ok(InterpolationModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        inputs: fields,
        output,
        method,
        out_of_bounds,
        axes,
        values,
        source_location: None,
    })
}

/// One line: `bounded-collection <name> of <t> capacity … overflow …
/// ordering … concurrency … [index-by <f>]`.
fn parse_bounded_collection(head: &Line<'_>) -> Result<BoundedCollectionModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let mut m = BoundedCollectionModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        element_type: String::new(),
        capacity: CapacitySource::CompileConst { value: 0 },
        index_by: None,
        on_overflow: OverflowPolicy::Reject,
        ordering: CollectionOrdering::Insertion,
        concurrency: ConcurrencyMode::SingleWriter,
        source_location: None,
    };
    let mut i = 2;
    while i < w.len() {
        let value = w.get(i + 1).copied().unwrap_or("");
        match w[i] {
            "of" => m.element_type = undo(value, head.number)?,
            "capacity" => {
                m.capacity = match value {
                    "deploy-key" => CapacitySource::DeployKey {
                        key: undo(w.get(i + 2).copied().unwrap_or(""), head.number)?,
                    },
                    "const" => CapacitySource::CompileConst {
                        value: w.get(i + 2).and_then(|v| v.parse().ok()).unwrap_or(0),
                    },
                    other => {
                        return Err(ParseError {
                            line: head.number,
                            why: format!("`{other}` is not a capacity source"),
                        })
                    }
                };
                i += 1;
            }
            "overflow" => {
                m.on_overflow = match value {
                    "diagnostic-event" => OverflowPolicy::DiagnosticEvent,
                    "reject" => OverflowPolicy::Reject,
                    "oldest-wins" => OverflowPolicy::OldestWins,
                    other => {
                        return Err(ParseError {
                            line: head.number,
                            why: format!("`{other}` is not an overflow policy"),
                        })
                    }
                }
            }
            "ordering" => {
                m.ordering = match value {
                    "insertion" => CollectionOrdering::Insertion,
                    "sorted-by-index" => CollectionOrdering::SortedByIndex,
                    other => {
                        return Err(ParseError {
                            line: head.number,
                            why: format!("`{other}` is not an ordering"),
                        })
                    }
                }
            }
            "concurrency" => {
                m.concurrency = match value {
                    "single-writer" => ConcurrencyMode::SingleWriter,
                    "multi-writer" => ConcurrencyMode::MultiWriter,
                    other => {
                        return Err(ParseError {
                            line: head.number,
                            why: format!("`{other}` is not a concurrency mode"),
                        })
                    }
                }
            }
            "index-by" => m.index_by = Some(undo(value, head.number)?),
            other => {
                return Err(ParseError {
                    line: head.number,
                    why: format!("`{other}` is not a bounded-collection clause"),
                })
            }
        }
        i += 2;
    }
    Ok(m)
}

/// One line: `worker <name> link-rx <l> inbox <queue alias> [outbox <x>]`.
fn parse_worker(head: &Line<'_>) -> Result<WorkerModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let mut m = WorkerModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        link_rx: String::new(),
        inbox: InboxConfig {
            queue_ref: String::new(),
        },
        outbox: None,
        source_location: None,
    };
    let mut i = 2;
    while i < w.len() {
        let value = w.get(i + 1).copied().unwrap_or("");
        match w[i] {
            "link-rx" => m.link_rx = undo(value, head.number)?,
            "inbox" => m.inbox.queue_ref = undo(value, head.number)?,
            "outbox" => m.outbox = Some(undo(value, head.number)?),
            other => {
                return Err(ParseError {
                    line: head.number,
                    why: format!("`{other}` is not a worker clause"),
                })
            }
        }
        i += 2;
    }
    Ok(m)
}

/// `buffer-pool <name> slots … size … section … align … cache …
/// [dma …]`, with an optional `reassembly` line under it.
fn parse_buffer_pool(head: &Line<'_>, body: &[&Line<'_>]) -> Result<BufferPoolModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let mut m = BufferPoolModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        slot_count: 0,
        slot_size: 0,
        section: String::new(),
        alignment: 0,
        dma_channel: None,
        cache_policy: CachePolicy::None,
        sharing: PoolSharing::Owner,
        variant: BufferPoolVariant::Default,
        source_location: None,
    };
    let mut i = 2;
    while i < w.len() {
        let value = w.get(i + 1).copied().unwrap_or("");
        match w[i] {
            "slots" => m.slot_count = value.parse().unwrap_or(0),
            "size" => m.slot_size = value.parse().unwrap_or(0),
            "section" => m.section = undo(value, head.number)?,
            "align" => m.alignment = value.parse().unwrap_or(0),
            "dma" => m.dma_channel = Some(undo(value, head.number)?),
            "sharing" => {
                m.sharing = match value {
                    "owner" => PoolSharing::Owner,
                    "shared" => PoolSharing::Shared,
                    other => {
                        return Err(ParseError {
                            line: head.number,
                            why: format!("`{other}` is not a pool sharing"),
                        })
                    }
                }
            }
            "cache" => {
                m.cache_policy = match value {
                    "maintain" => CachePolicy::Maintain,
                    "non-cacheable" => CachePolicy::NonCacheable,
                    "none" => CachePolicy::None,
                    other => {
                        return Err(ParseError {
                            line: head.number,
                            why: format!("`{other}` is not a cache policy"),
                        })
                    }
                }
            }
            other => {
                return Err(ParseError {
                    line: head.number,
                    why: format!("`{other}` is not a buffer-pool clause"),
                })
            }
        }
        i += 2;
    }
    for l in body {
        let lw: Vec<&str> = l.text.split_whitespace().collect();
        if lw.first() != Some(&"reassembly") {
            return Err(ParseError {
                line: l.number,
                why: format!("`{}` is not a buffer-pool body line", l.text),
            });
        }
        m.variant = BufferPoolVariant::Reassembly(ReassemblyConfig {
            max_fragments_per_message: lw.get(2).and_then(|v| v.parse().ok()).unwrap_or(0),
            reassembly_timeout_ms: lw
                .get(4)
                .and_then(|v| v.strip_suffix("ms"))
                .and_then(|v| v.parse().ok())
                .unwrap_or(0),
            per_peer_quota: lw.get(6).and_then(|v| v.parse().ok()).unwrap_or(0),
        });
    }
    Ok(m)
}

/// `link <name> class <c> framer <f> backpressure <p>
/// [accept-stage-copy-rate]` with pool and event lines under it, and the
/// lines of a batching transmit side: `headroom <h>` (of the transmit
/// pool), `stages <n>`, `tx-room <e>` and `tx-idle <e>`; and the lines of a
/// machine's table of its instances, `instances <n>`, `opened <e>` and
/// `closed <e>`; `listener <name>`, one for each endpoint its host accepts
/// instances on; `refused <e>`, the event its refusals are posted as;
/// `backpressure-event <e>`, the event the policy `signal-event` posts; and
/// `length-field <f> [counts frame]` for a link its framer's header frames.
fn parse_link(head: &Line<'_>, body: &[&Line<'_>]) -> Result<LinkModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let mut m = LinkModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        class: LinkClass::Udp,
        framer: String::new(),
        framer_length: None,
        backpressure: BackpressurePolicy::Drop,
        inbound: Vec::new(),
        outbound: Vec::new(),
        rx_pool: None,
        tx_pool: None,
        stage_pool: None,
        accept_stage_copy_rate: false,
        tx: LinkTransmit::default(),
        instances: Default::default(),
        source_location: None,
    };
    let mut i = 2;
    while i < w.len() {
        let value = w.get(i + 1).copied().unwrap_or("");
        match w[i] {
            "class" => {
                m.class = match value {
                    "udp" => LinkClass::Udp,
                    "tcp" => LinkClass::Tcp,
                    "serial" => LinkClass::Serial,
                    "websocket" => LinkClass::Websocket,
                    "raw_eth" => LinkClass::RawEth,
                    other => {
                        return Err(ParseError {
                            line: head.number,
                            why: format!("`{other}` is not a link class"),
                        })
                    }
                }
            }
            "framer" => m.framer = undo(value, head.number)?,
            "backpressure" => {
                m.backpressure = match value {
                    "drop" => BackpressurePolicy::Drop,
                    "block" => BackpressurePolicy::Block,
                    "signal-event" => BackpressurePolicy::SignalEvent,
                    other => {
                        return Err(ParseError {
                            line: head.number,
                            why: format!("`{other}` is not a backpressure policy"),
                        })
                    }
                }
            }
            "accept-stage-copy-rate" => {
                m.accept_stage_copy_rate = true;
                i -= 1;
            }
            other => {
                return Err(ParseError {
                    line: head.number,
                    why: format!("`{other}` is not a link clause"),
                })
            }
        }
        i += 2;
    }

    for l in body {
        let lw: Vec<&str> = l.text.split_whitespace().collect();
        match lw.first().copied() {
            Some("length-field") => {
                let field = undo(lw.get(1).copied().unwrap_or(""), l.number)?;
                let counts = match (lw.get(2).copied(), lw.get(3).copied()) {
                    (None, _) => LengthCounts::Following,
                    (Some("counts"), Some(value)) => {
                        LengthCounts::from_attr(value).ok_or_else(|| ParseError {
                            line: l.number,
                            why: format!("`{value}` is not what a length counts"),
                        })?
                    }
                    (Some(other), _) => {
                        return Err(ParseError {
                            line: l.number,
                            why: format!("`{other}` is not a word of a length field"),
                        })
                    }
                };
                m.framer_length = Some(FramerLength { field, counts });
            }
            Some("rx-pool") => m.rx_pool = Some(undo(lw.get(1).copied().unwrap_or(""), l.number)?),
            Some("tx-pool") => m.tx_pool = Some(undo(lw.get(1).copied().unwrap_or(""), l.number)?),
            Some("headroom") => {
                m.tx.headroom = link_count(lw.get(1).copied().unwrap_or(""), l.number)?
            }
            Some("stages") => {
                m.tx.stages = Some(link_count(lw.get(1).copied().unwrap_or(""), l.number)?)
            }
            Some("tx-room") => {
                m.tx.tx_room = Some(undo(lw.get(1).copied().unwrap_or(""), l.number)?)
            }
            Some("tx-idle") => {
                m.tx.tx_idle = Some(undo(lw.get(1).copied().unwrap_or(""), l.number)?)
            }
            Some("closed") => {
                m.instances.closed = Some(undo(lw.get(1).copied().unwrap_or(""), l.number)?)
            }
            Some("instances") => {
                m.instances.capacity = Some(link_count(lw.get(1).copied().unwrap_or(""), l.number)?)
            }
            Some("opened") => {
                m.instances.opened = Some(undo(lw.get(1).copied().unwrap_or(""), l.number)?)
            }
            Some("listener") => m
                .instances
                .listeners
                .push(undo(lw.get(1).copied().unwrap_or(""), l.number)?),
            Some("refused") => {
                m.instances.refused = Some(undo(lw.get(1).copied().unwrap_or(""), l.number)?)
            }
            Some("backpressure-event") => {
                m.instances.backpressure_event =
                    Some(undo(lw.get(1).copied().unwrap_or(""), l.number)?)
            }
            Some("stage-pool") => {
                m.stage_pool = Some(undo(lw.get(1).copied().unwrap_or(""), l.number)?)
            }
            Some("inbound") => {
                let rest = l.text.strip_prefix("inbound ").unwrap_or("");
                let (head, when) = match rest.split_once(" when ") {
                    Some((h, w)) => (h, Some(undo(w, l.number)?)),
                    None => (rest, None),
                };
                let mut words = head.split_whitespace();
                let event = undo(words.next().unwrap_or(""), l.number)?;
                let (mut decode, mut each) = (None, None);
                while let Some(word) = words.next() {
                    let value = undo(words.next().unwrap_or(""), l.number)?;
                    match word {
                        "decode" => decode = Some(value),
                        "each" => each = Some(value),
                        other => {
                            return Err(ParseError {
                                line: l.number,
                                why: format!("`{other}` is not a word of an inbound row"),
                            })
                        }
                    }
                }
                m.inbound.push(LinkInboundEvent {
                    event,
                    when,
                    when_spelling: None,
                    decode,
                    each,
                    inputs: Vec::new(),
                });
            }
            Some("input") => {
                let rest = l.text.strip_prefix("input ").unwrap_or("");
                let (name, expr) = rest.split_once(' ').ok_or_else(|| ParseError {
                    line: l.number,
                    why: "an input needs a name and a value".to_string(),
                })?;
                let row = m.inbound.last_mut().ok_or_else(|| ParseError {
                    line: l.number,
                    why: "an input follows the inbound row it binds".to_string(),
                })?;
                row.inputs.push(LinkRowInput {
                    name: undo(name, l.number)?,
                    expr: undo(expr, l.number)?,
                    expr_spelling: None,
                });
            }
            Some("outbound") => {
                let rest = l.text.strip_prefix("outbound ").unwrap_or("");
                let (event, encode) = rest.split_once(" encode ").ok_or_else(|| ParseError {
                    line: l.number,
                    why: "an outbound needs `encode <e>`".to_string(),
                })?;
                m.outbound.push(LinkOutboundEvent {
                    event: undo(event, l.number)?,
                    encode: undo(encode, l.number)?,
                });
            }
            _ => {
                return Err(ParseError {
                    line: l.number,
                    why: format!("`{}` is not a link body line", l.text),
                })
            }
        }
    }
    Ok(m)
}

/// A count a link line writes (a headroom, a number of stages), refused
/// when it is not one the renderer could have written.
fn link_count<T: std::str::FromStr>(s: &str, line: usize) -> Result<T, ParseError> {
    s.parse().map_err(|_| ParseError {
        line,
        why: format!("`{s}` is not a count of a link"),
    })
}

/// `observer <name> [domain <d>]` with fields and monitor blocks.
///
/// The first kind read here that is not flat, and the first user of
/// [`group`]. A monitor is a block because two of its four values are
/// author expressions; see the renderer's note.
fn parse_observer(head: &Line<'_>, body: &[&Line<'_>]) -> Result<ObserverModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let event_domain = match (w.get(2), w.get(3)) {
        (Some(&"domain"), Some(d)) => Some(undo(d, head.number)?),
        (None, _) => None,
        (Some(other), _) => {
            return Err(ParseError {
                line: head.number,
                why: format!("`{other}` is not an observer clause"),
            })
        }
    };

    let mut m = ObserverModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        inputs: Vec::new(),
        monitors: Vec::new(),
        event_domain,
        source_location: None,
    };

    for (line, kids) in group(body) {
        let Some(id) = line
            .text
            .strip_prefix("monitor ")
            .and_then(|r| r.strip_suffix(':'))
        else {
            m.inputs.push(parse_field(line)?);
            continue;
        };
        let mut mon = ThresholdMonitor {
            id: undo(id, line.number)?,
            enter_expr: String::new(),
            enter_spelling: None,
            leave_expr: None,
            leave_spelling: None,
            on_enter: String::new(),
            on_leave: None,
        };
        for k in kids {
            let (keyword, value) = k.text.split_once(' ').ok_or_else(|| ParseError {
                line: k.number,
                why: format!("`{}` is not a monitor clause", k.text),
            })?;
            match keyword {
                "on-enter" => mon.on_enter = undo(value, k.number)?,
                "on-leave" => mon.on_leave = Some(undo(value, k.number)?),
                "enter" => mon.enter_expr = undo(value, k.number)?,
                "leave" => mon.leave_expr = Some(undo(value, k.number)?),
                other => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{other}` is not a monitor clause"),
                    })
                }
            }
        }
        m.monitors.push(mon);
    }
    Ok(m)
}

/// `algorithm <name>(<p>: <t>, …) [-> <t> [returns-max <n>] [may-fail]] [evaluated-at-build]`.
///
/// The first kind whose body nests arbitrarily deep, so [`group`] is
/// applied recursively rather than once.
fn parse_algorithm(head: &Line<'_>, body: &[&Line<'_>]) -> Result<AlgorithmModel, ParseError> {
    // A name holds no parenthesis, and the word `decimal` may be one.
    let (name, rest) = head.text["algorithm ".len()..]
        .split_once('(')
        .ok_or_else(|| ParseError {
            line: head.number,
            why: "an algorithm head needs a parameter list".to_string(),
        })?;
    // The list closes at the last parenthesis outside every type's brackets
    // ([`outside_types`]): a bound written as an expression is spelled with
    // parentheses of its own, in a parameter's type and in the return's.
    let close = outside_types(rest)
        .filter(|&(_, c)| c == ')')
        .last()
        .map(|(at, _)| at)
        .ok_or_else(|| ParseError {
            line: head.number,
            why: "an algorithm head needs a closing `)`".to_string(),
        })?;
    let (params_text, tail) = (&rest[..close], &rest[close + 1..]);

    let mut params = Vec::new();
    for p in split_top_level_commas(params_text)
        .into_iter()
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        // `inout <name>: <type>`: a map or a set the algorithm writes in
        // place (docs/adr/0108, D6), as `pseudo` writes it.
        let (inout, p) = match p.strip_prefix("inout ") {
            Some(rest) => (true, rest.trim_start()),
            None => (false, p),
        };
        let (pname, ptype) = p.split_once(": ").ok_or_else(|| ParseError {
            line: head.number,
            why: format!("`{p}` is not `<name>: <type>`"),
        })?;
        let written = AlgorithmValueType::parameter_from_attr(ptype).ok_or_else(|| ParseError {
            line: head.number,
            why: format!("`{ptype}` is not an sce:type"),
        })?;
        // A bound the parameter states is held beside its type, which stays a
        // view's (docs/adr/0192, D3), as the document's reader holds it. A
        // parameter of a type with a length states one (docs/adr/0169, D2.4),
        // and one that states none is refused as that reader refuses it
        // (`algorithm/param-unbounded`).
        let (sce_type, bound) = written.split_outer_bound();
        if bound.is_none() && sce_type.outermost_bounded().is_some() {
            return Err(ParseError {
                line: head.number,
                why: format!(
                    "`{pname}: {ptype}` states no bound: a parameter of a list, a map, a \
                     set, a text or a byte string states the most its argument holds \
                     (docs/adr/0169, D2)"
                ),
            });
        }
        params.push(AlgorithmParam {
            name: undo(pname, head.number)?,
            sce_type,
            type_spelling: None,
            inout,
            inout_spelling: None,
            bound,
        });
    }

    // The return's type ends at the first space outside its brackets, as a
    // variable's does ([`split_type_word`]): a map's is spelled with one.
    let tail = tail.trim_start();
    let (arrow, returned) = match tail.strip_prefix("->") {
        Some(after) => {
            let (t, more) = split_type_word(after.trim_start());
            (Some(t), more)
        }
        None => (None, tail),
    };
    let tail: Vec<&str> = arrow
        .into_iter()
        .chain(returned.split_whitespace())
        .collect();
    // Where the algorithm is evaluated closes the head, after the return and
    // its clauses, as `pseudo` writes it (docs/adr/0231, D1).
    let evaluated_at_build = tail.last().copied() == Some("evaluated-at-build");
    let tail = &tail[..tail.len() - usize::from(evaluated_at_build)];
    let (return_type, may_fail) = match (arrow, tail.first().copied()) {
        (None, None) => (None, false),
        (Some(t), _) => {
            let rt = AlgorithmValueType::algorithm_from_attr(t).ok_or_else(|| ParseError {
                line: head.number,
                why: format!("`{t}` is not an sce:type"),
            })?;
            // Clause order is the renderer's: `returns-max <n>`, `limit <name>`
            // (the name a build gives another number for), then `may-fail`.
            let mut rest = &tail[1.min(tail.len())..];
            let mut max = None;
            let mut limit = None;
            if rest.first().copied() == Some("returns-max") {
                max = rest.get(1).and_then(|v| v.parse().ok());
                rest = &rest[2.min(rest.len())..];
                if rest.first().copied() == Some("limit") {
                    limit = rest.get(1).map(|name| (*name).to_string());
                    rest = &rest[2.min(rest.len())..];
                }
            }
            let mut may_fail = false;
            if rest.first().copied() == Some("may-fail") {
                may_fail = true;
                rest = &rest[1..];
            }
            if let Some(other) = rest.first() {
                return Err(ParseError {
                    line: head.number,
                    why: format!("`{other}` is not a signature clause"),
                });
            }
            (
                Some(with_page_bound(rt, max, limit, head.number)?),
                may_fail,
            )
        }
        (None, Some(other)) => {
            return Err(ParseError {
                line: head.number,
                why: format!("`{other}` is not a signature clause"),
            })
        }
    };

    let mut m = AlgorithmModel {
        name: undo(name, head.number)?,
        signature: AlgorithmSignature {
            params,
            return_type,
            may_fail,
            evaluated_at_build,
            ensures: Vec::new(),
            budget: None,
            exemptions: Vec::new(),
        },
        consts: Vec::new(),
        body: Vec::new(),
        test_vectors: Vec::new(),
        source_location: None,
    };

    // Consts and test vectors bracket the body, so they are pulled out
    // first and the rest goes through the one statement walker — which
    // is also what folds `else:` back into its `if`.
    let mut statements: Vec<&Line<'_>> = Vec::new();
    let mut signature_ends = false;
    for (line, kids) in group(body) {
        // The algorithm's postconditions open its body, as `pseudo` writes
        // them (docs/adr/0170, the amendment of order step 2, item 8); a line
        // after the first other one that starts with the word is a statement.
        if let Some(cond) = line
            .text
            .strip_prefix("ensure ")
            .filter(|_| !signature_ends)
        {
            m.signature.ensures.push(ContractClause {
                cond: undo(cond, line.number)?,
                cond_spelling: None,
            });
            continue;
        }
        // The most ticks a call may cost (docs/adr/0169, D2 item 5), written
        // after the postconditions, as `pseudo` writes it.
        if let Some(ticks) = line
            .text
            .strip_prefix("budget ")
            .filter(|_| !signature_ends && m.signature.budget.is_none())
        {
            m.signature.budget = Some(read_budget(ticks, line.number, true)?);
            continue;
        }
        // The obligations of a call the document waives (docs/adr/0169, D4),
        // written after the budget, as `pseudo` writes them.
        if line.text.starts_with("exempt ") && !signature_ends {
            m.signature.exemptions.push(parse_exemption(line, &kids)?);
            continue;
        }
        signature_ends = true;
        if line.text.starts_with("const ") {
            m.consts.push(parse_const(line, &kids)?);
        } else if line.text.starts_with("test ") {
            m.test_vectors.push(parse_test_vector(line)?);
        } else {
            statements.push(line);
            statements.extend(kids);
        }
    }
    m.body = parse_stmt_list(&statements)?;
    Ok(m)
}

/// `const <name>: <type> = <expr>` or the `fold` block form.
fn parse_const(line: &Line<'_>, kids: &[&Line<'_>]) -> Result<AlgorithmConst, ParseError> {
    let rest = &line.text["const ".len()..];
    let (name, after) = rest.split_once(": ").ok_or_else(|| ParseError {
        line: line.number,
        why: "a const needs `<name>: <type>`".to_string(),
    })?;
    let (type_text, value) = after.split_once(" = ").ok_or_else(|| ParseError {
        line: line.number,
        why: "a const needs `= <value>`".to_string(),
    })?;

    if let Some(spec) = type_text.strip_prefix("array<") {
        let (elem, len) =
            spec.trim_end_matches('>')
                .split_once(", ")
                .ok_or_else(|| ParseError {
                    line: line.number,
                    why: "an array const needs `array<<type>, <n>>`".to_string(),
                })?;
        let w: Vec<&str> = value.split_whitespace().collect();
        // `fold <var> in <a>..<b> -> <type>:`
        let (start, end) = w
            .get(3)
            .and_then(|r| r.split_once(".."))
            .ok_or_else(|| ParseError {
                line: line.number,
                why: "a fold needs `<a>..<b>`".to_string(),
            })?;
        let elem_type_word = w.get(5).copied().unwrap_or("").trim_end_matches(':');
        let mut fold = FoldBody {
            range_start: start.parse().unwrap_or(0),
            range_end: end.parse().unwrap_or(0),
            iter_var: undo(w.get(1).copied().unwrap_or(""), line.number)?,
            elem_type: SceType::from_attr(elem_type_word).ok_or_else(|| ParseError {
                line: line.number,
                why: format!("`{elem_type_word}` is not an sce:type"),
            })?,
            body: Vec::new(),
            yield_expr: String::new(),
            // A pseudo line is not an attribute of any SCXML document.
            yield_spelling: None,
        };
        for (l, k) in group(kids) {
            if let Some(y) = l.text.strip_prefix("yield ") {
                fold.yield_expr = undo(y, l.number)?;
            } else {
                fold.body.push(parse_stmt(l, &k)?);
            }
        }
        return Ok(AlgorithmConst {
            name: undo(name, line.number)?,
            sce_type: AlgorithmConstType::Array {
                elem: SceType::from_attr(elem).ok_or_else(|| ParseError {
                    line: line.number,
                    why: format!("`{elem}` is not an sce:type"),
                })?,
                len: len.parse().unwrap_or(0),
            },
            init: None,
            init_spelling: None,
            fold: Some(fold),
            compute_at_build: true,
            // A pseudo line is not a row of any SCXML document.
            line: None,
        });
    }

    Ok(AlgorithmConst {
        name: undo(name, line.number)?,
        sce_type: AlgorithmConstType::from_attr(type_text).ok_or_else(|| ParseError {
            line: line.number,
            why: format!("`{type_text}` is not an sce:type"),
        })?,
        init: Some(undo(value, line.number)?),
        init_spelling: None,
        fold: None,
        compute_at_build: false,
        line: None,
    })
}

/// `test <param>=<kind>:<literal> ... -> <kind>:<literal> @line <n>`
fn parse_test_vector(line: &Line<'_>) -> Result<TestVector, ParseError> {
    let w: Vec<&str> = line.text.split_whitespace().collect();
    let bad = |why: String| ParseError {
        line: line.number,
        why,
    };
    let arrow = w
        .iter()
        .position(|word| *word == "->")
        .ok_or_else(|| bad("a test vector needs `->` before its expected value".to_string()))?;
    let args = w
        .get(1..arrow)
        .unwrap_or_default()
        .iter()
        .map(|arg| {
            let (param, literal) = arg
                .split_once('=')
                .ok_or_else(|| bad(format!("`{arg}` is not `<param>=<kind>:<literal>`")))?;
            let (value, value_text) = read_vector_word(literal, line.number)?;
            Ok(TestVectorArg {
                param: undo(param, line.number)?,
                value,
                value_text,
            })
        })
        .collect::<Result<Vec<_>, ParseError>>()?;
    let expected = w
        .get(arrow + 1)
        .ok_or_else(|| bad("a test vector needs its expected value after `->`".to_string()))?;
    let (value, value_text) = read_vector_word(expected, line.number)?;
    Ok(TestVector {
        args,
        value,
        value_text,
        source_line: w.get(arrow + 3).and_then(|v| v.parse().ok()).unwrap_or(0),
    })
}

/// One value of a test-vector row, as `pseudo` writes it, `<kind>:<literal>`,
/// with the author's spelling of a number kept beside it.
///
/// ⚠ Through `source_literal`: the renderer writes the author's spelling, so
/// a hex expected value arrives here as `0x29B1`.
fn read_vector_word(word: &str, line: usize) -> Result<(TestVectorValue, String), ParseError> {
    let bad = || ParseError {
        line,
        why: format!("`{word}` is not a test-vector literal"),
    };
    let (kind, literal) = word.split_once(':').ok_or_else(bad)?;
    Ok(match kind {
        "bool" => (TestVectorValue::Bool(literal == "true"), String::new()),
        "uint" => (
            TestVectorValue::Uint(crate::source_literal::read_unsigned(literal).ok_or_else(bad)?),
            literal.to_string(),
        ),
        "int" => (
            TestVectorValue::Int(crate::source_literal::read_signed(literal).ok_or_else(bad)?),
            literal.to_string(),
        ),
        "text" => (
            TestVectorValue::Text(undo_word(literal, line)?),
            String::new(),
        ),
        "bytes" => {
            let hex = literal.strip_prefix("0x").ok_or_else(bad)?;
            if !hex.len().is_multiple_of(2) {
                return Err(bad());
            }
            let bytes = (0..hex.len())
                .step_by(2)
                .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
                .collect::<Result<Vec<u8>, _>>()
                .map_err(|_| bad())?;
            (TestVectorValue::Bytes(bytes), String::new())
        }
        _ => return Err(bad()),
    })
}

/// A run of statements, with `else:` folded into the `if` before it.
///
/// ⚠ The renderer writes `else:` as a SIBLING of its `if`, not as a
/// child, because that is how the block reads. So the one place that
/// walks a statement list is also the only place that can put the two
/// back together — doing it inside `parse_stmt` would need the previous
/// statement, which a per-line parser does not have.
fn parse_stmt_list(body: &[&Line<'_>]) -> Result<Vec<AlgorithmStmt>, ParseError> {
    let mut out: Vec<AlgorithmStmt> = Vec::new();
    for (line, kids) in group(body) {
        if line.text == "else:" {
            let Some(AlgorithmStmt::If { else_body, .. }) = out.last_mut() else {
                return Err(ParseError {
                    line: line.number,
                    why: "an `else:` with no `if` before it".to_string(),
                });
            };
            *else_body = Some(parse_stmt_list(&kids)?);
            continue;
        }
        out.push(parse_stmt(line, &kids)?);
    }
    Ok(out)
}

/// One statement, with the lines nested under it.
fn parse_stmt(line: &Line<'_>, kids: &[&Line<'_>]) -> Result<AlgorithmStmt, ParseError> {
    let t = line.text;
    let body_of = parse_stmt_list;

    if let Some(rest) = t.strip_prefix("var ") {
        let (name, after) = rest.split_once(": ").ok_or_else(|| ParseError {
            line: line.number,
            why: "a var needs `<name>: <type>`".to_string(),
        })?;
        // A bytes buffer is written without `= <expr>` — it starts empty —
        // and every other local with one, the split the parser enforces.
        // The initializer follows the first ` = ` outside the type's brackets
        // ([`outside_types`]), and the type ends at the first space outside
        // them ([`split_type_word`]): a map's and a bound expression's are
        // spelled with spaces.
        let (decl, init) = match split_outside_types(after, " = ") {
            Some((decl, init)) => (decl, Some(init)),
            None => (after, None),
        };
        let (type_word, clauses) = split_type_word(decl.trim());
        let mut w = clauses.split_whitespace();
        let capacity = match (w.next(), w.next()) {
            (Some("cap"), Some(n)) => n.parse().ok(),
            _ => None,
        };
        // `cap <n> limit <name>`: the name a build gives another number for.
        let limit = match (w.next(), w.next()) {
            (Some("limit"), Some(name)) if capacity.is_some() => Some(undo(name, line.number)?),
            _ => None,
        };
        let sce_type =
            AlgorithmValueType::algorithm_from_attr(type_word).ok_or_else(|| ParseError {
                line: line.number,
                why: format!("`{type_word}` is not an sce:type"),
            })?;
        // A record local is its declaration plus one nested `field = expr`
        // line per field — the shape `pseudo` writes — or, received whole
        // from a call or copied whole from an element at an index, one line
        // with `= <call>` or `= xs[i]` and nothing under it (SCE_FORGE.md
        // §4.12).
        if let Some(alias) = sce_type.record_alias() {
            if let Some(init) = init {
                if !kids.is_empty() {
                    return Err(ParseError {
                        line: line.number,
                        why: "a record var takes `= <call>` or field lines under it, not both"
                            .to_string(),
                    });
                }
                return Ok(AlgorithmStmt::RecordFromCall {
                    name: undo(name, line.number)?,
                    name_spelling: None,
                    alias: alias.to_string(),
                    type_spelling: None,
                    init: undo(init, line.number)?,
                    init_spelling: None,
                });
            }
            let mut fields = Vec::new();
            for kid in kids {
                let (field, expr) = kid.text.split_once(" = ").ok_or_else(|| ParseError {
                    line: kid.number,
                    why: "a record field needs `<field> = <expr>`".to_string(),
                })?;
                fields.push(crate::forge::model::RecordFieldInit {
                    name: undo(field, kid.number)?,
                    name_spelling: None,
                    expr: undo(expr, kid.number)?,
                    expr_spelling: None,
                });
            }
            return Ok(AlgorithmStmt::RecordVar {
                name: undo(name, line.number)?,
                name_spelling: None,
                alias: alias.to_string(),
                type_spelling: None,
                fields,
            });
        }
        // A union local is its declaration plus one nested `field = expr` line
        // for its tag and each field of its case, as `pseudo` writes it
        // (docs/adr/0092, section 6.1 item 5), or one line `= <element>` where
        // it is copied whole from an element of a list (docs/adr/0099, section
        // 5.2); never both.
        if let Some(alias) = sce_type.union_alias() {
            if let Some(init) = init {
                if !kids.is_empty() {
                    return Err(ParseError {
                        line: line.number,
                        why: "a union var takes `= <element>` or field lines under it, not both"
                            .to_string(),
                    });
                }
                return Ok(AlgorithmStmt::UnionCopied {
                    name: undo(name, line.number)?,
                    name_spelling: None,
                    alias: alias.to_string(),
                    type_spelling: None,
                    init: undo(init, line.number)?,
                    init_spelling: None,
                });
            }
            let mut fields = Vec::new();
            for kid in kids {
                let (field, expr) = kid.text.split_once(" = ").ok_or_else(|| ParseError {
                    line: kid.number,
                    why: "a union field needs `<field> = <expr>`".to_string(),
                })?;
                fields.push(crate::forge::model::RecordFieldInit {
                    name: undo(field, kid.number)?,
                    name_spelling: None,
                    expr: undo(expr, kid.number)?,
                    expr_spelling: None,
                });
            }
            return Ok(AlgorithmStmt::UnionVar {
                name: undo(name, line.number)?,
                name_spelling: None,
                alias: alias.to_string(),
                type_spelling: None,
                fields,
            });
        }
        // A map or a set local starts empty too, filled by its puts
        // (docs/adr/0108, D5).
        let starts_empty = sce_type.is_append_buffer() || sce_type.map_key().is_some();
        let init = match (init, starts_empty) {
            (Some(init), false) => Some(undo(init, line.number)?),
            (None, true) => None,
            (Some(_), true) => {
                return Err(ParseError {
                    line: line.number,
                    why: format!(
                        "a {} var starts empty and has no `= <expr>`",
                        sce_type.as_attr()
                    ),
                })
            }
            // A text that states no value is a text buffer, empty and filled
            // by its appends (docs/adr/0184, D3).
            (None, false)
                if matches!(
                    sce_type,
                    AlgorithmValueType::Text { .. } | AlgorithmValueType::Regexp { .. }
                ) =>
            {
                None
            }
            (None, false) => {
                return Err(ParseError {
                    line: line.number,
                    why: "a var needs `= <expr>`".to_string(),
                })
            }
        };
        // A pseudo line is not an attribute of any SCXML document, so no
        // statement it builds carries a spelling.
        return Ok(AlgorithmStmt::Var {
            name: undo(name, line.number)?,
            name_spelling: None,
            sce_type: with_page_bound(sce_type, capacity, limit, line.number)?,
            init,
            type_spelling: None,
            init_spelling: None,
            capacity_spelling: None,
        });
    }
    if let Some(rest) = t.strip_prefix("append ") {
        let (target, expr) = rest.split_once(" <- ").ok_or_else(|| ParseError {
            line: line.number,
            why: "an append needs `<- <expr>`".to_string(),
        })?;
        return Ok(AlgorithmStmt::Append {
            target: undo(target, line.number)?,
            target_spelling: None,
            expr: undo(expr, line.number)?,
            expr_spelling: None,
        });
    }
    if let Some(rest) = t.strip_prefix("if ") {
        return Ok(AlgorithmStmt::If {
            cond: undo(rest.trim_end_matches(':'), line.number)?,
            cond_spelling: None,
            then_body: body_of(kids)?,
            // The renderer writes `else:` as a sibling line, so this
            // arm is filled by the caller's `else` handling below.
            else_body: None,
            else_location: None,
        });
    }
    if let Some(rest) = t.strip_prefix("while ") {
        let rest = rest.trim_end_matches(':');
        // Every loop states the most passes it makes (docs/adr/0169, D2), so
        // a while that states none is refused as the document's reader
        // refuses it (`algorithm/while-unbounded`).
        let needs = || ParseError {
            line: line.number,
            why: "a while states the most passes it makes (docs/adr/0169, D2): \
                  `max <n> <cond>` or `max [<bound>] <cond>`"
                .to_string(),
        };
        // A bound of bound parameters (docs/adr/0192, D1) or a term of
        // named limits (docs/adr/0118, D2) is written in its brackets, a
        // number as it is, each read as the document's `max-iter` is.
        let (max_iter, cond) = if let Some(after) = rest.strip_prefix("max [") {
            let (written, c) = after.split_once("] ").ok_or_else(needs)?;
            let bound = IterationBound::read(written).map_err(|refused| ParseError {
                line: line.number,
                why: format!("the most passes of a while, `{written}`: {refused}"),
            })?;
            (bound, c)
        } else if let Some(after) = rest.strip_prefix("max ") {
            let (n, c) = after.split_once(' ').ok_or_else(needs)?;
            (n.parse().map(IterationBound::of).map_err(|_| needs())?, c)
        } else {
            return Err(needs());
        };
        return Ok(AlgorithmStmt::While {
            cond: undo(cond, line.number)?,
            cond_spelling: None,
            body: body_of(kids)?,
            max_iter,
        });
    }
    if let Some(rest) = t.strip_prefix("foreach ") {
        let (item, source) = rest
            .trim_end_matches(':')
            .split_once(" in ")
            .ok_or_else(|| ParseError {
                line: line.number,
                why: "a foreach needs `<item> in <source>`".to_string(),
            })?;
        // `<item> key <key>`: a walk over a map binds each entry's key
        // (docs/adr/0108, D5). Both are names, so neither holds a space.
        let (item, key) = match item.split_once(" key ") {
            Some((item, key)) => (item, Some(undo(key, line.number)?)),
            None => (item, None),
        };
        return Ok(AlgorithmStmt::Foreach {
            item: undo(item, line.number)?,
            source: undo(source, line.number)?,
            source_spelling: None,
            key,
            key_spelling: None,
            body: body_of(kids)?,
        });
    }
    // A map's statements (docs/adr/0108, D3): `put <map>:` and
    // `remove <map>:` with a `key`, a `value` and an `outcome` line beneath,
    // and `clear <map>`. The map is a name, so the head holds no space after
    // the word — what tells it from an assignment to a local named `put`,
    // `remove` or `clear`, which is written `<name> = <expr>`.
    let map_head = |word: &str| {
        t.strip_prefix(word)
            .and_then(|rest| rest.strip_suffix(':'))
            .filter(|map| !map.is_empty() && !map.contains(' '))
    };
    if let Some(map) = map_head("put ").or_else(|| map_head("remove ")) {
        let mut key = None;
        let mut value = None;
        let mut outcome = None;
        for k in kids {
            let (slot, held) = match k.text.split_once(' ') {
                Some(pair) => pair,
                None => (k.text, ""),
            };
            let held = Some(undo(held, k.number)?);
            match slot {
                "key" => key = held,
                "value" => value = held,
                "outcome" => outcome = held,
                _ => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{}` is not a key, value or outcome line", k.text),
                    })
                }
            }
        }
        let key = key.ok_or_else(|| ParseError {
            line: line.number,
            why: "a put or a remove needs a `key <expr>` line".to_string(),
        })?;
        let target = undo(map, line.number)?;
        if t.starts_with("put ") {
            return Ok(AlgorithmStmt::Put {
                target,
                target_spelling: None,
                key,
                key_spelling: None,
                expr: value,
                expr_spelling: None,
                outcome,
                outcome_spelling: None,
            });
        }
        if value.is_some() {
            return Err(ParseError {
                line: line.number,
                why: "a remove takes no `value` line".to_string(),
            });
        }
        return Ok(AlgorithmStmt::Remove {
            target,
            target_spelling: None,
            key,
            key_spelling: None,
            outcome,
            outcome_spelling: None,
        });
    }
    if let Some(map) = t
        .strip_prefix("clear ")
        .filter(|map| !map.is_empty() && !map.contains(' '))
    {
        return Ok(AlgorithmStmt::Clear {
            target: undo(map, line.number)?,
            target_spelling: None,
        });
    }
    if t == "return" {
        return Ok(AlgorithmStmt::Return {
            expr: None,
            expr_spelling: None,
        });
    }
    if let Some(rest) = t.strip_prefix("return ") {
        return Ok(AlgorithmStmt::Return {
            expr: Some(undo(rest, line.number)?),
            expr_spelling: None,
        });
    }
    if let Some(rest) = t.strip_prefix("require ") {
        return Ok(AlgorithmStmt::Require {
            cond: undo(rest, line.number)?,
            cond_spelling: None,
        });
    }
    if let Some(rest) = t.strip_prefix("call ") {
        let target = rest.trim_end_matches(':');
        let mut args = Vec::new();
        for k in kids {
            let a = k.text.strip_prefix("arg ").ok_or_else(|| ParseError {
                line: k.number,
                why: format!("`{}` is not a call argument", k.text),
            })?;
            args.push(CallArg {
                expr: undo(a, k.number)?,
                spelling: None,
            });
        }
        return Ok(AlgorithmStmt::Call {
            target: undo(target, line.number)?,
            target_spelling: None,
            args,
            args_spelling: None,
        });
    }
    // docs/adr/0165, amendment of 2026-12-22: a graph an algorithm declares
    // and a statement over one, written as a machine's are.
    if t.starts_with("graph ") && t.ends_with(':') {
        return Ok(AlgorithmStmt::Graph(parse_graph(line, kids)?));
    }
    if let Some((search, graph)) = graph_statement_head(t) {
        return Ok(AlgorithmStmt::GraphSearch(
            crate::forge::model::GraphSearchStmt {
                search,
                statement: parse_graph_statement(search, graph, line, kids)?,
                spellings: Default::default(),
                source_location: None,
            },
        ));
    }
    // docs/adr/0209: the static statements of a generic over a `product`
    // record. Each head is told from an assignment to a local of its word's
    // name by what no assignment writes: the clauses of a walk and of a
    // build, a shape's `$`, and a give's expression, which begins with no
    // `=`.
    if let Some((item, of, field_type)) = t
        .strip_prefix("fields ")
        .and_then(|rest| rest.strip_suffix(':'))
        .and_then(|rest| rest.split_once(" in "))
        .and_then(|(item, rest)| {
            let (of, field_type) = rest.split_once(" field-type ")?;
            Some((item, of, field_type))
        })
    {
        return Ok(AlgorithmStmt::Static(
            crate::forge::model::StaticStmt::Fields {
                of: undo(of, line.number)?,
                item: undo(item, line.number)?,
                field_type: undo(field_type, line.number)?,
                body: body_of(kids)?,
            },
        ));
    }
    if let Some(of) = t
        .strip_prefix("shape $")
        .and_then(|rest| rest.strip_suffix(':'))
    {
        let mut arms = Vec::new();
        for (head, under) in group(kids) {
            arms.push(parse_arm(head, &under)?);
        }
        return Ok(AlgorithmStmt::Static(
            crate::forge::model::StaticStmt::Shape {
                of: undo(of, line.number)?,
                arms,
            },
        ));
    }
    if let Some((name, ty, field_type)) = t
        .strip_prefix("build ")
        .and_then(|rest| rest.strip_suffix(':'))
        .and_then(|rest| rest.split_once(": "))
        .and_then(|(name, rest)| {
            let (ty, field_type) = rest.split_once(" field-type ")?;
            Some((name, ty, field_type))
        })
    {
        return Ok(AlgorithmStmt::Static(
            crate::forge::model::StaticStmt::Build {
                name: undo(name, line.number)?,
                ty: read_written_type(ty, line.number)?,
                field_type: undo(field_type, line.number)?,
                body: body_of(kids)?,
            },
        ));
    }
    if let Some(expr) = t
        .strip_prefix("give ")
        .filter(|expr| !expr.starts_with('='))
    {
        return Ok(AlgorithmStmt::Static(
            crate::forge::model::StaticStmt::Give {
                expr: undo(expr, line.number)?,
                expr_spelling: None,
            },
        ));
    }
    if let Some((target, expr)) = t.split_once(" = ") {
        return Ok(AlgorithmStmt::Assign {
            target: undo(target, line.number)?,
            target_spelling: None,
            expr: undo(expr, line.number)?,
            expr_spelling: None,
        });
    }
    Err(ParseError {
        line: line.number,
        why: format!("`{t}` is not a statement"),
    })
}

/// A type as the page writes it ([`AlgorithmValueType::as_attr`]), read as a
/// document's is: a pattern, the type of a build and a type argument state
/// their bounds in their brackets.
fn read_written_type(text: &str, line: usize) -> Result<AlgorithmValueType, ParseError> {
    AlgorithmValueType::read(text).map_err(|refusal| ParseError {
        line,
        why: format!("`{text}` is not a type: {}", refusal.rule()),
    })
}

/// `<name>: <value>`, the shape of a variable's and an argument's line.
fn named<'a>(rest: &'a str, what: &str, line: usize) -> Result<(&'a str, &'a str), ParseError> {
    rest.split_once(": ").ok_or_else(|| ParseError {
        line,
        why: format!("{what} needs `<name>: <value>`"),
    })
}

/// One arm of a shape (docs/adr/0209, D3): `when <pattern>:` with, nested
/// under it, its variables and its imports, which come first, and then its
/// statements.
fn parse_arm(
    head: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<crate::forge::model::ShapeArm, ParseError> {
    use crate::forge::type_param::{BoundParameter, TypeClass, TypeParameter};
    let pattern = head
        .text
        .strip_prefix("when ")
        .and_then(|rest| rest.strip_suffix(':'))
        .ok_or_else(|| ParseError {
            line: head.number,
            why: format!("`{}` is not an arm of a shape", head.text),
        })?;
    let mut types = Vec::new();
    let mut bounds = Vec::new();
    let mut imports = Vec::new();
    let mut statements: Vec<&Line<'_>> = Vec::new();
    for (line, under) in group(kids) {
        if statements.is_empty() {
            if let Some(rest) = line.text.strip_prefix("type-param ") {
                let (name, classes) = rest.split_once(": ").unwrap_or((rest, ""));
                let classes = classes
                    .split_whitespace()
                    .map(|word| {
                        TypeClass::from_attr(word).ok_or_else(|| ParseError {
                            line: line.number,
                            why: format!("`{word}` is not a class of types"),
                        })
                    })
                    .collect::<Result<Vec<_>, _>>()?;
                types.push(TypeParameter {
                    name: undo(name, line.number)?,
                    classes,
                    line: None,
                });
                continue;
            }
            if let Some(rest) = line.text.strip_prefix("bound-param ") {
                let (name, min) = rest.split_once(" min ").ok_or_else(|| ParseError {
                    line: line.number,
                    why: "a bound variable needs `<name> min <n>`".to_string(),
                })?;
                let min = min.parse().map_err(|_| ParseError {
                    line: line.number,
                    why: format!("`{min}` is not a lower bound"),
                })?;
                bounds.push(BoundParameter {
                    name: undo(name, line.number)?,
                    min,
                    line: None,
                });
                continue;
            }
            if let Some(import) = parse_arm_import(line, &under)? {
                imports.push(import);
                continue;
            }
        }
        statements.push(line);
        statements.extend(under);
    }
    Ok(crate::forge::model::ShapeArm {
        pattern: read_written_type(pattern, head.number)?,
        types,
        bounds,
        imports,
        body: parse_stmt_list(&statements)?,
        line: None,
    })
}

/// An import of an arm, `import <alias>: <kind> <src>` with the member it
/// names and its arguments nested under it, or `None` for a line that is a
/// statement: no statement begins with a name, a colon and a kind.
fn parse_arm_import(
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<Option<crate::forge::model::ForgeImport>, ParseError> {
    use crate::forge::type_param::{AlgorithmArgument, Arguments, BoundArgument, TypeArgument};
    let Some((alias, kind, src)) = line
        .text
        .strip_prefix("import ")
        .and_then(|rest| rest.split_once(": "))
        .filter(|(alias, _)| !alias.contains(char::is_whitespace))
        .and_then(|(alias, rest)| {
            let (kind, src) = rest.split_once(' ')?;
            Some((alias, crate::forge::model::ForgeKind::from_attr(kind)?, src))
        })
    else {
        return Ok(None);
    };
    let mut member = None;
    let mut arguments = Arguments::default();
    for kid in kids {
        let number = kid.number;
        if let Some(name) = kid.text.strip_prefix("member ") {
            member = Some(undo_word(name, number)?);
        } else if let Some(rest) = kid.text.strip_prefix("type-arg ") {
            let (name, ty) = named(rest, "a type argument", number)?;
            arguments.types.push(TypeArgument {
                name: undo(name, number)?,
                ty: read_written_type(ty, number)?,
                line: None,
            });
        } else if let Some(rest) = kid.text.strip_prefix("bound-arg ") {
            let (name, bound) = named(rest, "a bound argument", number)?;
            arguments.bounds.push(BoundArgument {
                name: undo(name, number)?,
                bound: Bound::read(bound).map_err(|refusal| ParseError {
                    line: number,
                    why: format!("`{bound}` is not a bound: {}", refusal.rule()),
                })?,
                line: None,
            });
        } else if let Some(rest) = kid.text.strip_prefix("algorithm-arg ") {
            let (name, alias) = named(rest, "an algorithm argument", number)?;
            arguments.algorithms.push(AlgorithmArgument {
                name: undo(name, number)?,
                alias: undo(alias, number)?,
                line: None,
            });
        } else {
            return Err(ParseError {
                line: number,
                why: format!("`{}` is not a line of an import", kid.text),
            });
        }
    }
    Ok(Some(crate::forge::model::ForgeImport {
        src: undo_word(src, line.number)?,
        kind,
        alias: undo(alias, line.number)?,
        member,
        line: None,
        embed_dispatch: None,
        flag_binds: Vec::new(),
        arguments,
        presence: None,
        requires: None,
    }))
}

/// `procedure <name> initial <state>` with fields, helpers and states.
fn parse_procedure(head: &Line<'_>, body: &[&Line<'_>]) -> Result<ProcedureModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    if w.get(2) != Some(&"initial") {
        return Err(ParseError {
            line: head.number,
            why: "a procedure head needs `initial <state>`".to_string(),
        });
    }
    let mut m = ProcedureModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        inputs: Vec::new(),
        internals: Vec::new(),
        helpers: Vec::new(),
        initial: undo(w.get(3).copied().unwrap_or(""), head.number)?,
        states: Vec::new(),
        source_location: None,
    };

    for (line, kids) in group(body) {
        if let Some(rest) = line.text.strip_prefix("helper ") {
            m.helpers.push(parse_helper(rest, line.number)?);
        } else if line.text.starts_with("state ") || line.text.starts_with("final ") {
            m.states.push(parse_procedure_state(line, &kids)?);
        } else {
            let f = parse_field(line)?;
            match f.direction {
                Direction::Internal => m.internals.push(f),
                _ => m.inputs.push(f),
            }
        }
    }
    Ok(m)
}

/// `<name>(<type>, …) -> <type> [returns-max <n>]`
fn parse_helper(rest: &str, line: usize) -> Result<ProcedureHelper, ParseError> {
    let (name, tail) = rest.split_once('(').ok_or_else(|| ParseError {
        line,
        why: "a helper needs an argument list".to_string(),
    })?;
    let (args_text, after) = tail.rsplit_once(')').ok_or_else(|| ParseError {
        line,
        why: "a helper needs a closing `)`".to_string(),
    })?;
    let args = args_text
        .split(',')
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(|a| {
            SceType::from_attr(a).ok_or_else(|| ParseError {
                line,
                why: format!("`{a}` is not an sce:type"),
            })
        })
        .collect::<Result<_, _>>()?;
    let w: Vec<&str> = after.split_whitespace().collect();
    let returns_word = w.get(1).copied().unwrap_or("");
    Ok(ProcedureHelper {
        name: undo(name, line)?,
        args,
        returns: SceType::from_attr(returns_word).ok_or_else(|| ParseError {
            line,
            why: format!("`{returns_word}` is not an sce:type"),
        })?,
        returns_max_size: match w.get(2).copied() {
            Some("returns-max") => w.get(3).and_then(|v| v.parse().ok()),
            _ => None,
        },
    })
}

fn parse_procedure_state(
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<ProcedureState, ParseError> {
    let (keyword, rest) = line.text.split_once(' ').ok_or_else(|| ParseError {
        line: line.number,
        why: "a state needs an id".to_string(),
    })?;
    let mut s = ProcedureState {
        id: undo(rest.trim_end_matches(':'), line.number)?,
        is_final: keyword == "final",
        transitions: Vec::new(),
        on_entry_sends: Vec::new(),
        done_params: Vec::new(),
        line: None,
    };

    for (l, sub) in group(kids) {
        if let Some(service) = l.text.strip_prefix("send ") {
            let mut send = ProcedureSendAction {
                service: undo(service.trim_end_matches(':'), l.number)?,
                subfunc: None,
                addr: None,
                addr_spelling: None,
                payload: None,
                payload_spelling: None,
                response_max_size: None,
            };
            for k in sub {
                let (keyword, value) = k.text.split_once(' ').ok_or_else(|| ParseError {
                    line: k.number,
                    why: format!("`{}` is not a send clause", k.text),
                })?;
                match keyword {
                    "subfunc" => send.subfunc = Some(undo(value, k.number)?),
                    "addr" => send.addr = Some(undo(value, k.number)?),
                    "payload" => send.payload = Some(undo(value, k.number)?),
                    "response-max" => send.response_max_size = value.parse().ok(),
                    other => {
                        return Err(ParseError {
                            line: k.number,
                            why: format!("`{other}` is not a send clause"),
                        })
                    }
                }
            }
            s.on_entry_sends.push(send);
        } else if let Some(rest) = l.text.strip_prefix("done ") {
            let (name, expr) = rest.split_once(" = ").ok_or_else(|| ParseError {
                line: l.number,
                why: "a done param needs `= <expr>`".to_string(),
            })?;
            s.done_params.push(ProcedureDoneParam {
                name: undo(name, l.number)?,
                expr: undo(expr, l.number)?,
                expr_spelling: None,
            });
        } else {
            s.transitions.push(parse_procedure_transition(l, &sub)?);
        }
    }
    Ok(s)
}

/// `[on <event> ]-> <target>[ when <cond>]` with assigns under it.
fn parse_procedure_transition(
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<ProcedureTransition, ParseError> {
    let (event, rest) = match line.text.strip_prefix("on ") {
        Some(after) => {
            let (e, r) = after.split_once(" -> ").ok_or_else(|| ParseError {
                line: line.number,
                why: "a transition needs `-> <target>`".to_string(),
            })?;
            (Some(undo(e, line.number)?), r)
        }
        None => (
            None,
            line.text.strip_prefix("-> ").ok_or_else(|| ParseError {
                line: line.number,
                why: format!("`{}` is not a transition", line.text),
            })?,
        ),
    };
    // The guard is last, so the target is whatever precedes ` when `.
    let (target, cond) = match rest.split_once(" when ") {
        Some((t, c)) => (t, Some(undo(c, line.number)?)),
        None => (rest, None),
    };

    let mut assigns = Vec::new();
    for k in kids {
        let (location, expr) = k.text.split_once(" = ").ok_or_else(|| ParseError {
            line: k.number,
            why: format!("`{}` is not an assign", k.text),
        })?;
        assigns.push(ProcedureAssign {
            location: undo(location, k.number)?,
            location_spelling: None,
            expr: undo(expr, k.number)?,
            expr_spelling: None,
        });
    }

    Ok(ProcedureTransition {
        target: undo(target, line.number)?,
        cond,
        cond_spelling: None,
        event,
        assigns,
        line: None,
    })
}

fn endian_of(s: &str, line: usize) -> Result<Endian, ParseError> {
    match s {
        "big" => Ok(Endian::Big),
        "little" => Ok(Endian::Little),
        "native" => Ok(Endian::Native),
        other => Err(ParseError {
            line,
            why: format!("`{other}` is not an endianness"),
        }),
    }
}

/// `flag <name> bit <n> width <n> [value <v> | fixed <v>]`, under either
/// keyword.
fn parse_flag_def(w: &[&str], line: usize) -> Result<FlagDef, ParseError> {
    Ok(FlagDef {
        name: undo(w.get(1).copied().unwrap_or(""), line)?,
        bit: w.get(3).and_then(|v| v.parse().ok()).unwrap_or(0),
        width: w.get(5).and_then(|v| v.parse().ok()).unwrap_or(0),
        // ⚠ Read through `source_literal`, not `parse()`: the renderer
        // writes the author's spelling and a hex constant would
        // otherwise read as absent.
        value: match w.get(6).copied() {
            Some("value") => w
                .get(7)
                .and_then(|v| crate::source_literal::read_unsigned(v)),
            _ => None,
        },
        value_text: match w.get(6).copied() {
            Some("value") => undo(w.get(7).copied().unwrap_or(""), line)?,
            _ => String::new(),
        },
        // docs/adr/0100 §3: the same place holds the word `fixed` where the
        // number is the one value the frame holds, read as `value` is.
        fixed: match w.get(6).copied() {
            Some("fixed") => w
                .get(7)
                .and_then(|v| crate::source_literal::read_unsigned(v)),
            _ => None,
        },
        fixed_text: match w.get(6).copied() {
            Some("fixed") => undo(w.get(7).copied().unwrap_or(""), line)?,
            _ => String::new(),
        },
        // A pseudocode line is not a row of the SCXML document.
        line: None,
    })
}

/// A `present-if` formula as the page writes it (docs/adr/0100 §1.3): atoms
/// `(local|input):<field>.<flag>` and `chain:<chain> has <value>`, a
/// comparison `<atom> is [not] <value>`, and `not`, `and`, `or` and
/// parentheses over them, `not` binding tightest, then `is`, then `and`, then
/// `or`. The formula read is the one the page was written from, its groups
/// where it has them.
fn parse_present_if(s: &str, line: usize) -> Result<PresentIfPredicate, ParseError> {
    let spaced = s.replace('(', " ( ").replace(')', " ) ");
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let mut at = 0;
    let formula = present_if_any(&words, &mut at, line)?;
    match words.get(at) {
        None => Ok(formula),
        Some(word) => Err(ParseError {
            line,
            why: format!("`{word}` follows a whole present-if"),
        }),
    }
}

/// `<all> [or <all> …]`
fn present_if_any(
    words: &[&str],
    at: &mut usize,
    line: usize,
) -> Result<PresentIfPredicate, ParseError> {
    let mut each = vec![present_if_all(words, at, line)?];
    while words.get(*at) == Some(&"or") {
        *at += 1;
        each.push(present_if_all(words, at, line)?);
    }
    Ok(if each.len() == 1 {
        each.remove(0)
    } else {
        PresentIfPredicate::Or(each)
    })
}

/// `<one> [and <one> …]`
fn present_if_all(
    words: &[&str],
    at: &mut usize,
    line: usize,
) -> Result<PresentIfPredicate, ParseError> {
    let mut each = vec![present_if_one(words, at, line)?];
    while words.get(*at) == Some(&"and") {
        *at += 1;
        each.push(present_if_one(words, at, line)?);
    }
    Ok(if each.len() == 1 {
        each.remove(0)
    } else {
        PresentIfPredicate::And(each)
    })
}

/// `not <one>`, `( <any> )`, an atom, or a comparison of one.
fn present_if_one(
    words: &[&str],
    at: &mut usize,
    line: usize,
) -> Result<PresentIfPredicate, ParseError> {
    let refused = |why: String| ParseError { line, why };
    let Some(word) = words.get(*at).copied() else {
        return Err(refused(
            "a present-if ends where a test is read".to_string(),
        ));
    };
    *at += 1;
    match word {
        "not" => Ok(PresentIfPredicate::Not(Box::new(present_if_one(
            words, at, line,
        )?))),
        "(" => {
            let inner = present_if_any(words, at, line)?;
            if words.get(*at) != Some(&")") {
                return Err(refused("a `(` of a present-if is not closed".to_string()));
            }
            *at += 1;
            Ok(inner)
        }
        _ => {
            let atom = present_if_atom(word, words, at, line)?;
            if words.get(*at) != Some(&"is") {
                return Ok(PresentIfPredicate::Atom(atom));
            }
            *at += 1;
            let op = if words.get(*at) == Some(&"not") {
                *at += 1;
                PresentIfOp::Ne
            } else {
                PresentIfOp::Eq
            };
            let text = words.get(*at).copied().unwrap_or_default();
            *at += 1;
            let value = crate::source_literal::read_unsigned(text)
                .ok_or_else(|| refused(format!("`{text}` is not an unsigned number")))?;
            Ok(PresentIfPredicate::Cmp(PresentIfComparison {
                operand: atom,
                op,
                value,
                value_text: text.to_string(),
            }))
        }
    }
}

/// The atom `word` begins: `(local|input):<field>.<flag>`, or
/// `chain:<chain>` followed by `has <value>`.
fn present_if_atom(
    word: &str,
    words: &[&str],
    at: &mut usize,
    line: usize,
) -> Result<PresentIfAtom, ParseError> {
    let (scope_word, path) = word.split_once(':').ok_or_else(|| ParseError {
        line,
        why: "a present-if needs `<scope>:<field>.<flag>`".to_string(),
    })?;
    match scope_word {
        // A chain test names the chain and the identifier it looks for.
        "chain" => {
            if words.get(*at) != Some(&"has") {
                return Err(ParseError {
                    line,
                    why: "a chain present-if needs `chain:<chain> has <value>`".to_string(),
                });
            }
            let value = words.get(*at + 1).copied().unwrap_or_default();
            *at += 2;
            let entry_id =
                crate::source_literal::read_unsigned(value).ok_or_else(|| ParseError {
                    line,
                    why: format!("`{value}` is not an unsigned number"),
                })?;
            Ok(PresentIfAtom {
                scope: PresentIfScope::Chain,
                field_id: undo(path, line)?,
                flag_name: String::new(),
                entry_id: Some(entry_id),
                entry_id_text: value.to_string(),
            })
        }
        // Every other scope names a carrier and one of its flags.
        "local" | "input" => {
            let (field_id, flag_name) = path.split_once('.').ok_or_else(|| ParseError {
                line,
                why: "a present-if needs `<field>.<flag>`".to_string(),
            })?;
            Ok(PresentIfAtom {
                scope: if scope_word == "local" {
                    PresentIfScope::Local
                } else {
                    PresentIfScope::Input
                },
                field_id: undo(field_id, line)?,
                flag_name: undo(flag_name, line)?,
                entry_id: None,
                entry_id_text: String::new(),
            })
        }
        other => Err(ParseError {
            line,
            why: format!("`{other}` is not a present-if scope"),
        }),
    }
}

/// A codec bound as the page writes it, as its attribute does (docs/adr/0077,
/// section 8): `<n>`, or `<name>=<n>` where a limit names it. The number and
/// the name, or `None` for a word that is neither.
fn bound_word(word: &str) -> Option<(u32, Option<String>)> {
    match Bound::named_in_attribute(word) {
        Some(Ok(bound)) => Some((bound.max, bound.limit)),
        Some(Err(_)) => None,
        None => word.parse().ok().map(|n| (n, None)),
    }
}

/// [`bound_word`], refused on `line` where the word is no bound.
fn bound_on(word: &str, line: usize) -> Result<(u32, Option<String>), ParseError> {
    bound_word(word).ok_or_else(|| ParseError {
        line,
        why: format!("`{word}` is not a bound: `<n>` or `<name>=<n>`"),
    })
}

fn parse_bit_size(w: &[&str], line: usize) -> Result<BitSize, ParseError> {
    Ok(match w.first().copied() {
        Some("fixed") => BitSize::Fixed {
            bits: w.get(1).and_then(|v| v.parse().ok()).unwrap_or(0),
        },
        Some("tail") => BitSize::Tail,
        // The field a length-ref reads its length from is the `length-field`
        // clause line under it, which fills this in; a field that writes none
        // is refused once its clauses are read.
        Some("length-ref") => BitSize::LengthRef {
            length_field: String::new(),
        },
        Some("embed") => BitSize::Embed,
        Some("vle") => BitSize::Vle {
            width_bits: w.get(1).and_then(|v| v.parse().ok()).unwrap_or(0),
        },
        Some("quic-varint") => BitSize::QuicVarint {
            width_bits: w.get(1).and_then(|v| v.parse().ok()).unwrap_or(0),
        },
        Some("repeat") => BitSize::Repeat {
            count_ref: match w.get(1).copied() {
                Some("until-eof") => CountRef::UntilEof,
                Some("until-unmatched") => CountRef::UntilUnmatched,
                Some("length-field") => {
                    CountRef::LengthField(undo(w.get(2).copied().unwrap_or(""), line)?)
                }
                other => {
                    return Err(ParseError {
                        line,
                        why: format!("`{}` is not a repeat count", other.unwrap_or("")),
                    })
                }
            },
        },
        Some("tlv-chain") => BitSize::TlvChain {
            // The limit a depth names is read where the field's clauses are
            // (`parse_codec_field`), from the same word.
            max_depth: match w.get(2).copied() {
                Some("none") => None,
                Some(depth) => Some(
                    bound_word(depth)
                        .ok_or_else(|| ParseError {
                            line,
                            why: format!("`{depth}` is not a chain depth"),
                        })?
                        .0,
                ),
                None => {
                    return Err(ParseError {
                        line,
                        why: "a TLV chain states its depth, or `none`".to_string(),
                    })
                }
            },
            terminate_on: match w.get(4).copied() {
                Some("exhaust-or-depth") => TlvTerminateStrategy::ExhaustOrDepth,
                Some("entry-flag") => TlvTerminateStrategy::EntryFlag {
                    flag_name: undo(w.get(5).copied().unwrap_or(""), line)?,
                },
                other => {
                    return Err(ParseError {
                        line,
                        why: format!("`{}` is not a TLV terminator", other.unwrap_or("")),
                    })
                }
            },
            // The identifier, the binds and the admission are clause lines of
            // their own (`entry-id …`, `entry-flag-bind …`, `admit …`), filled
            // in by `parse_codec_field`.
            entry_id: None,
            entry_binds: Vec::new(),
            admission: None,
        },
        other => {
            return Err(ParseError {
                line,
                why: format!("`{}` is not a bit size", other.unwrap_or("")),
            })
        }
    })
}

/// `codec <name> encoding cbor [per-link] [encode-may-fail]`, then `entry <id>: <type> key <n>
/// [length <n>]` lines, `<type>` being any type of the one type grammar, every
/// bound in it (docs/adr/0101, section 1), a bare type or `optional<T>`
/// (docs/adr/0055, section 8); a byte string of an exact `length` writes no
/// bracket, its length being its bound.
fn parse_cbor_codec(head: &Line<'_>, body: &[&Line<'_>]) -> Result<CodecModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let mut entries = Vec::new();
    for line in body {
        let lw: Vec<&str> = line.text.split_whitespace().collect();
        let fail = |why: String| ParseError {
            line: line.number,
            why,
        };
        if lw.first().copied() != Some("entry") {
            return Err(fail(format!(
                "`{}` is not a cbor codec body line",
                line.text
            )));
        }
        let id = lw
            .get(1)
            .and_then(|v| v.strip_suffix(':'))
            .ok_or_else(|| fail("a cbor entry needs `<id>:`".to_string()))?;
        // The type ends at the first space outside its brackets
        // ([`split_type_word`]): a map's and a member's are spelled with one.
        let (type_word, clauses) = split_type_word(after_words(line.text, 2));
        let written = crate::forge::value_type::WrittenType::read(type_word)
            .map_err(|_| fail(format!("`{type_word}` is not an sce:type")))?;
        let cw: Vec<&str> = clauses.split_whitespace().collect();
        if cw.first().copied() != Some("key") {
            return Err(fail(
                "a cbor entry's type is followed by `key <n>`".to_string(),
            ));
        }
        let key = cw
            .get(1)
            .and_then(|v| v.parse::<u8>().ok())
            .ok_or_else(|| fail("a cbor entry's key is not a number".to_string()))?;
        let mut length = None;
        let mut rest = cw[2..].iter();
        while let Some(word) = rest.next() {
            let mut number = |what: &str| {
                rest.next()
                    .and_then(|v| v.parse::<u32>().ok())
                    .ok_or_else(|| fail(format!("`{what}` needs a number")))
            };
            match *word {
                "length" => length = Some(number("length")?),
                other => return Err(fail(format!("`{other}` is not a cbor entry clause"))),
            }
        }
        // An exact length is the bound of its byte string, written once as
        // `length` (docs/adr/0101, section 1.2).
        let written = match length {
            Some(n) => written
                .with_outer_bound(crate::forge::value_type::Bound::of(n))
                .map_err(|why| fail(why.rule()))?,
            None => written,
        };
        let sce_type = written
            .bounded()
            .map_err(|why| fail(format!("`{type_word}`: {}", why.rule())))?;
        entries.push(CborEntry {
            id: undo(id, line.number)?,
            line: None,
            key,
            sce_type,
            length,
            capacity: None,
        });
    }
    Ok(CodecModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        default_endian: Endian::Big,
        input_length: None,
        fields: Vec::new(),
        variant: None,
        flag_inputs: Vec::new(),
        test_vectors: Vec::new(),
        source_location: None,
        encoding: CodecEncoding::Cbor,
        cbor_entries: entries,
        content_line: None,
        encode_may_fail: states_encode_may_fail(&w),
        frequency: states_frequency(&w),
        source: Default::default(),
        admission_sets: Vec::new(),
        build_limits: Vec::new(),
        grammar: None,
        unbuilt: Vec::new(),
    })
}

/// Whether a codec's head ends in `encode-may-fail` (docs/adr/0065 §1).
fn states_encode_may_fail(head: &[&str]) -> bool {
    head.last().copied() == Some("encode-may-fail")
}

/// How often a codec's head says its frames are exchanged (docs/adr/0137,
/// amendment of 2026-12-13): `per-link` is the word just before
/// `encode-may-fail`, or the last one when the head states no refusal.
fn states_frequency(head: &[&str]) -> CodecFrequency {
    let words = match head.split_last() {
        Some((&"encode-may-fail", rest)) => rest,
        _ => head,
    };
    match words.last().copied() {
        Some("per-link") => CodecFrequency::PerLink,
        _ => CodecFrequency::PerMessage,
    }
}

/// What a positional codec's head says its writer reads a value from
/// (docs/adr/0232): `in-place` is the word just before `per-link` and
/// `encode-may-fail`, each where the head states it.
fn states_source(head: &[&str]) -> CodecSource {
    let words = match head.split_last() {
        Some((&"encode-may-fail", rest)) => rest,
        _ => head,
    };
    let words = match words.split_last() {
        Some((&"per-link", rest)) => rest,
        _ => words,
    };
    match words.last().copied() {
        Some("in-place") => CodecSource::InPlace,
        _ => CodecSource::Parts,
    }
}

/// `codec <name> encoding content-line component <C> [per-link] [encode-may-fail]`, then `entry <id>:
/// <type> property <P> [param <Q>] [text] [max-size <n>] [max-count <n>]`
/// lines (docs/adr/0010), `<type>` being a bare type or `optional<T>`
/// (docs/adr/0055, section 8).
fn parse_content_line_codec(head: &Line<'_>, body: &[&Line<'_>]) -> Result<CodecModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    if w.get(4).copied() != Some("component") {
        return Err(ParseError {
            line: head.number,
            why: "a content-line codec names its component: `component <NAME>`".to_string(),
        });
    }
    let component = w
        .get(5)
        .copied()
        .filter(|c| !c.is_empty())
        .ok_or_else(|| ParseError {
            line: head.number,
            why: "`component` needs a name".to_string(),
        })?
        .to_string();
    let mut entries = Vec::new();
    for line in body {
        let lw: Vec<&str> = line.text.split_whitespace().collect();
        let fail = |why: String| ParseError {
            line: line.number,
            why,
        };
        if lw.first().copied() != Some("entry") {
            return Err(fail(format!(
                "`{}` is not a content-line codec body line",
                line.text
            )));
        }
        let id = lw
            .get(1)
            .and_then(|v| v.strip_suffix(':'))
            .ok_or_else(|| fail("a content-line entry needs `<id>:`".to_string()))?;
        let type_word = lw.get(2).copied().unwrap_or("");
        let sce_type = EntryType::from_attr(type_word)
            .ok_or_else(|| fail(format!("`{type_word}` is not an sce:type")))?;
        if lw.get(3).copied() != Some("property") {
            return Err(fail(
                "a content-line entry's type is followed by `property <NAME>`".to_string(),
            ));
        }
        let property = lw
            .get(4)
            .copied()
            .ok_or_else(|| fail("`property` needs a name".to_string()))?
            .to_string();
        let mut entry = ContentLineEntry {
            capacity: Default::default(),
            id: undo(id, line.number)?,
            line: None,
            property,
            param: None,
            sce_type,
            text: false,
            max_size: None,
            max_size_limit: None,
            repeated: false,
            max_count: None,
            max_count_limit: None,
            separator: None,
            max_values: None,
            max_values_limit: None,
        };
        let mut rest = lw[5..].iter();
        while let Some(word) = rest.next() {
            // A bound is `<n>`, or `<name>=<n>` where a limit names it.
            let mut bound = |what: &str| {
                rest.next()
                    .copied()
                    .and_then(bound_word)
                    .ok_or_else(|| fail(format!("`{what}` needs a number or `<name>=<n>`")))
            };
            match *word {
                "text" => entry.text = true,
                "max-size" => {
                    let (n, limit) = bound("max-size")?;
                    entry.max_size = Some(n);
                    entry.max_size_limit = limit;
                }
                "repeated" => entry.repeated = true,
                "max-count" => {
                    let (n, limit) = bound("max-count")?;
                    entry.max_count = Some(n);
                    entry.max_count_limit = limit;
                }
                "max-values" => {
                    let (n, limit) = bound("max-values")?;
                    entry.max_values = Some(n);
                    entry.max_values_limit = limit;
                }
                "separator" => {
                    let separator = rest
                        .next()
                        .ok_or_else(|| fail("`separator` needs a character".to_string()))?;
                    entry.separator = Some((*separator).to_string());
                }
                "param" => {
                    let name = rest
                        .next()
                        .ok_or_else(|| fail("`param` needs a name".to_string()))?;
                    entry.param = Some((*name).to_string());
                }
                other => {
                    return Err(fail(format!(
                        "`{other}` is not a content-line entry clause"
                    )))
                }
            }
        }
        entries.push(entry);
    }
    Ok(CodecModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        default_endian: Endian::Big,
        input_length: None,
        fields: Vec::new(),
        variant: None,
        flag_inputs: Vec::new(),
        test_vectors: Vec::new(),
        source_location: None,
        encoding: CodecEncoding::ContentLine,
        cbor_entries: Vec::new(),
        content_line: Some(ContentLineModel { component, entries }),
        encode_may_fail: states_encode_may_fail(&w),
        frequency: states_frequency(&w),
        source: Default::default(),
        admission_sets: Vec::new(),
        build_limits: Vec::new(),
        grammar: None,
        unbuilt: Vec::new(),
    })
}

/// `codec <name> encoding grammar [per-link] [encode-may-fail]`, then `type <T>`, a `token`
/// line for each token and a `rule` block for each rule (docs/adr/0163), as
/// `pseudo::render_grammar_codec` writes them.
fn parse_grammar_codec(head: &Line<'_>, body: &[&Line<'_>]) -> Result<CodecModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    let mut sce_type = None;
    let mut tokens = Vec::new();
    let mut rules = Vec::new();
    for (line, kids) in group(body) {
        let lw: Vec<&str> = line.text.split_whitespace().collect();
        let fail = |why: String| ParseError {
            line: line.number,
            why,
        };
        match lw.first().copied() {
            Some("type") => sce_type = Some(grammar_type(after_words(line.text, 1), line.number)?),
            Some("token") => tokens.push(parse_grammar_token(&lw, line.number)?),
            Some("rule") => {
                if lw.get(2).copied() != Some("type") {
                    return Err(fail("a grammar rule is `rule <name> type <T>`".to_string()));
                }
                rules.push(GrammarRule {
                    name: undo_word(lw.get(1).copied().unwrap_or(""), line.number)?,
                    line: None,
                    sce_type: grammar_type(after_words(line.text, 3), line.number)?,
                    body: parse_grammar_parts(&kids)?,
                });
            }
            _ => {
                return Err(fail(format!(
                    "`{}` is not a grammar codec body line",
                    line.text
                )))
            }
        }
    }
    let sce_type = sce_type.ok_or_else(|| ParseError {
        line: head.number,
        why: "a grammar codec states its type, `type <T>`".to_string(),
    })?;
    Ok(CodecModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        default_endian: Endian::Big,
        input_length: None,
        fields: Vec::new(),
        variant: None,
        flag_inputs: Vec::new(),
        test_vectors: Vec::new(),
        source_location: None,
        encoding: CodecEncoding::Grammar,
        cbor_entries: Vec::new(),
        content_line: None,
        encode_may_fail: states_encode_may_fail(&w),
        frequency: states_frequency(&w),
        source: Default::default(),
        admission_sets: Vec::new(),
        build_limits: Vec::new(),
        grammar: Some(GrammarModel {
            sce_type,
            tokens,
            rules,
        }),
        unbuilt: Vec::new(),
    })
}

/// A grammar's type, as `type` and `rule` lines write it.
fn grammar_type(text: &str, line: usize) -> Result<ValueType, ParseError> {
    let fail = |why: String| ParseError { line, why };
    crate::forge::value_type::WrittenType::read(text)
        .map_err(|_| fail(format!("`{text}` is not an sce:type")))?
        .bounded()
        .map_err(|why| fail(format!("`{text}`: {}", why.rule())))
}

/// `token <name> <value> [lower] [over <token>]... regexp <regexp>`.
fn parse_grammar_token(lw: &[&str], line: usize) -> Result<GrammarToken, ParseError> {
    let fail = |why: String| ParseError { line, why };
    let value = match lw.get(2).copied() {
        Some("text") => GrammarTokenValue::Text,
        Some("decimal") => GrammarTokenValue::Decimal,
        Some("hex") => GrammarTokenValue::Hex,
        other => {
            return Err(fail(format!(
                "`{}` is not a token's conversion",
                other.unwrap_or("")
            )))
        }
    };
    let mut token = GrammarToken {
        name: undo_word(lw.get(1).copied().unwrap_or(""), line)?,
        line: None,
        regexp: String::new(),
        value,
        lower: false,
        over: Vec::new(),
    };
    let mut rest = lw.iter().skip(3);
    let mut regexp = None;
    while let Some(word) = rest.next() {
        let mut operand = |what: &str| {
            rest.next()
                .ok_or_else(|| fail(format!("`{what}` needs a value")))
                .and_then(|v| undo_word(v, line))
        };
        match *word {
            "lower" => token.lower = true,
            "over" => token.over.push(operand("over")?),
            "regexp" => regexp = Some(operand("regexp")?),
            other => return Err(fail(format!("`{other}` is not a token clause"))),
        }
    }
    token.regexp = regexp.ok_or_else(|| fail("a token states its `regexp`".to_string()))?;
    Ok(token)
}

/// `token <name>` or `rule <name>`: what reads a part's value.
fn grammar_read(words: &[&str], line: usize) -> Result<GrammarRead, ParseError> {
    match words {
        ["token", name] => Ok(GrammarRead::Token(undo_word(name, line)?)),
        ["rule", name] => Ok(GrammarRead::Rule(undo_word(name, line)?)),
        _ => Err(ParseError {
            line,
            why: "a part is read by `token <name>` or `rule <name>`".to_string(),
        }),
    }
}

/// `<text> [insensitive] [over <token>]...`: a fixed text of a grammar.
fn grammar_literal(words: &[&str], line: usize) -> Result<GrammarLiteral, ParseError> {
    let fail = |why: String| ParseError { line, why };
    let mut literal = GrammarLiteral {
        text: undo_word(
            words
                .first()
                .copied()
                .ok_or_else(|| fail("a literal needs its text".to_string()))?,
            line,
        )?,
        insensitive: false,
        over: Vec::new(),
        line: None,
    };
    let mut rest = words.iter().skip(1);
    while let Some(word) = rest.next() {
        match *word {
            "insensitive" => literal.insensitive = true,
            "over" => literal.over.push(undo_word(
                rest.next()
                    .ok_or_else(|| fail("`over` needs a token".to_string()))?,
                line,
            )?),
            other => return Err(fail(format!("`{other}` is not a literal clause"))),
        }
    }
    Ok(literal)
}

/// The parts of a grammar rule or case, as `pseudo::render_grammar_parts` writes
/// them.
fn parse_grammar_parts(lines: &[&Line<'_>]) -> Result<Vec<GrammarPart>, ParseError> {
    let mut parts = Vec::new();
    for (line, kids) in group(lines) {
        let lw: Vec<&str> = line.text.split_whitespace().collect();
        let fail = |why: String| ParseError {
            line: line.number,
            why,
        };
        let named = |at: usize| undo_word(lw.get(at).copied().unwrap_or(""), line.number);
        // An option's and a list's literals, each on a line of its own under it.
        let literals = |clauses: &[&str]| -> Result<Vec<(String, GrammarLiteral)>, ParseError> {
            kids.iter()
                .map(|kid| {
                    let kw: Vec<&str> = kid.text.split_whitespace().collect();
                    match kw.first() {
                        Some(clause) if clauses.contains(clause) => Ok((
                            (*clause).to_string(),
                            grammar_literal(&kw[1..], kid.number)?,
                        )),
                        _ => Err(ParseError {
                            line: kid.number,
                            why: format!("`{}` is not one of {clauses:?}", kid.text),
                        }),
                    }
                })
                .collect()
        };
        let taken = |found: &mut Vec<(String, GrammarLiteral)>, clause: &str| {
            found
                .iter()
                .position(|(c, _)| c == clause)
                .map(|at| found.remove(at).1)
        };
        // Each literal is written once: a clause written twice is no page this
        // renderer writes.
        let once = |found: &[(String, GrammarLiteral)]| match found.first() {
            None => Ok(()),
            Some((clause, _)) => Err(ParseError {
                line: line.number,
                why: format!("`{clause}` is written twice"),
            }),
        };
        parts.push(match lw.first().copied() {
            Some("literal") => GrammarPart::Literal {
                literal: grammar_literal(&lw[1..], line.number)?,
            },
            Some("field") => GrammarPart::Field {
                name: named(1)?,
                read: grammar_read(lw.get(2..).unwrap_or(&[]), line.number)?,
            },
            Some("option") => {
                let mut found = literals(&["prefix"][..])?;
                let prefix = taken(&mut found, "prefix");
                once(&found)?;
                GrammarPart::Optional {
                    field: named(1)?,
                    prefix,
                    value: grammar_read(lw.get(2..).unwrap_or(&[]), line.number)?,
                }
            }
            Some("list") => {
                let mut found = literals(&["prefix", "separator"][..])?;
                let prefix = taken(&mut found, "prefix");
                let separator = taken(&mut found, "separator");
                once(&found)?;
                GrammarPart::List {
                    field: named(1)?,
                    prefix,
                    separator,
                    element: grammar_read(lw.get(2..).unwrap_or(&[]), line.number)?,
                }
            }
            Some("cases") => {
                let mut cases = Vec::new();
                for (case, body) in group(&kids) {
                    let cw: Vec<&str> = case.text.split_whitespace().collect();
                    if cw.first().copied() != Some("case") {
                        return Err(ParseError {
                            line: case.number,
                            why: format!("`{}` is not a case", case.text),
                        });
                    }
                    cases.push(GrammarCase {
                        name: undo_word(cw.get(1).copied().unwrap_or(""), case.number)?,
                        line: None,
                        body: parse_grammar_parts(&body)?,
                    });
                }
                GrammarPart::Cases { cases }
            }
            _ => return Err(fail(format!("`{}` is not a grammar part", line.text))),
        });
    }
    Ok(parts)
}

/// `codec <name> endian <e> [input-length <n>] [in-place] [per-link] [encode-may-fail]`.
fn parse_codec(head: &Line<'_>, body: &[&Line<'_>]) -> Result<CodecModel, ParseError> {
    let w: Vec<&str> = head.text.split_whitespace().collect();
    if w.get(2).copied() == Some("encoding") {
        return match w.get(3).copied() {
            Some("cbor") => parse_cbor_codec(head, body),
            Some("content-line") => parse_content_line_codec(head, body),
            Some("grammar") => parse_grammar_codec(head, body),
            other => Err(ParseError {
                line: head.number,
                why: format!("`{}` is not a codec encoding", other.unwrap_or("")),
            }),
        };
    }
    let mut m = CodecModel {
        name: undo(w.get(1).copied().unwrap_or(""), head.number)?,
        default_endian: endian_of(w.get(3).copied().unwrap_or(""), head.number)?,
        input_length: match w.get(4).copied() {
            Some("input-length") => w.get(5).and_then(|v| v.parse().ok()),
            _ => None,
        },
        fields: Vec::new(),
        variant: None,
        flag_inputs: Vec::new(),
        test_vectors: Vec::new(),
        source_location: None,
        encoding: Default::default(),
        cbor_entries: Vec::new(),
        content_line: None,
        encode_may_fail: states_encode_may_fail(&w),
        frequency: states_frequency(&w),
        source: states_source(&w),
        admission_sets: Vec::new(),
        build_limits: Vec::new(),
        grammar: None,
        unbuilt: Vec::new(),
    };

    for (line, kids) in group(body) {
        let lw: Vec<&str> = line.text.split_whitespace().collect();
        match lw.first().copied() {
            Some("flag-input") => m.flag_inputs.push(FlagInput {
                name: undo(lw.get(1).copied().unwrap_or(""), line.number)?,
                width: lw.get(3).and_then(|v| v.parse().ok()).unwrap_or(0),
            }),
            Some("build-limit") => m
                .build_limits
                .push(undo(lw.get(1).copied().unwrap_or(""), line.number)?),
            Some("admission-set") => {
                m.admission_sets
                    .push(parse_admission_set(&lw, &kids, line.number)?)
            }
            Some("field") => m.fields.push(parse_codec_field(line, &kids)?),
            Some("variant") => m.variant = Some(parse_codec_variant(&lw, &kids, line.number)?),
            Some("test") => m
                .test_vectors
                .push(parse_codec_test(&lw, &kids, line.number)?),
            _ => {
                return Err(ParseError {
                    line: line.number,
                    why: format!("`{}` is not a codec body line", line.text),
                })
            }
        }
    }
    // docs/adr/0222: the fields whose bound a declared limit is, as the parser
    // marks them.
    m.mark_bounds_at_build();
    Ok(m)
}

/// `admission-set <name> unknown-mandatory <refuse|read-past> reserved <refuse|read>
/// unread-body <refuse|read-past>` (docs/adr/0199, D1): every rule written out; under it, a
/// `body <chain> <id> codec <alias>` line for each body the set reads by a codec of its own
/// (amendment of 2026-12-10).
fn parse_admission_set(
    lw: &[&str],
    kids: &[&Line<'_>],
    number: usize,
) -> Result<crate::forge::model::AdmissionSetDecl, ParseError> {
    let refuses = |word: &str, value: Option<&str>, other: &str| match value {
        Some("refuse") => Ok(true),
        Some(value) if value == other => Ok(false),
        _ => Err(ParseError {
            line: number,
            why: format!("`{word}` is `refuse` or `{other}`"),
        }),
    };
    let (
        Some(name),
        Some("unknown-mandatory"),
        unknown,
        Some("reserved"),
        reserved,
        Some("unread-body"),
        unread,
        None,
    ) = (
        lw.get(1).copied(),
        lw.get(2).copied(),
        lw.get(3).copied(),
        lw.get(4).copied(),
        lw.get(5).copied(),
        lw.get(6).copied(),
        lw.get(7).copied(),
        lw.get(8),
    )
    else {
        return Err(ParseError {
            line: number,
            why: "`admission-set` needs `<name> unknown-mandatory <v> reserved <v> \
                  unread-body <v>`"
                .to_string(),
        });
    };
    let mut bodies = Vec::new();
    for kid in kids {
        let kw: Vec<&str> = kid.text.split_whitespace().collect();
        let (Some("body"), Some(chain), Some(value), Some("codec"), Some(codec), None) = (
            kw.first().copied(),
            kw.get(1).copied(),
            kw.get(2).copied(),
            kw.get(3).copied(),
            kw.get(4).copied(),
            kw.get(5),
        ) else {
            return Err(ParseError {
                line: kid.number,
                why: "a line under `admission-set` is `body <chain> <id> codec <alias>`"
                    .to_string(),
            });
        };
        let id = crate::source_literal::read_unsigned(value).ok_or_else(|| ParseError {
            line: kid.number,
            why: format!("`{value}` is not an unsigned number"),
        })?;
        bodies.push(crate::forge::model::SetBodyDecl {
            chain: undo_word(chain, kid.number)?,
            id,
            id_text: value.to_string(),
            codec: undo_word(codec, kid.number)?,
            // A pseudocode line is not a row of the SCXML document.
            line: None,
        });
    }
    Ok(crate::forge::model::AdmissionSetDecl {
        name: undo_word(name, number)?,
        refuse_unknown_mandatory: refuses("unknown-mandatory", unknown, "read-past")?,
        refuse_reserved: refuses("reserved", reserved, "read")?,
        refuse_unread_body: refuses("unread-body", unread, "read-past")?,
        bodies,
        // A pseudocode line is not a row of the SCXML document.
        line: None,
    })
}

fn parse_codec_field(line: &Line<'_>, kids: &[&Line<'_>]) -> Result<CodecField, ParseError> {
    let w: Vec<&str> = line.text.split_whitespace().collect();
    let id = w
        .get(1)
        .and_then(|v| v.strip_suffix(':'))
        .ok_or_else(|| ParseError {
            line: line.number,
            why: "a codec field needs `<id>:`".to_string(),
        })?;
    let type_word = w.get(2).copied().unwrap_or("");
    // `at byte <n> [bit <n>] size …`. Found by keyword rather than by
    // index, because `bit` is optional and counting past an optional
    // word is how the next clause silently reads the wrong token — the
    // `size` position below moves with it.
    let at = w
        .iter()
        .position(|t| *t == "at")
        .ok_or_else(|| ParseError {
            line: line.number,
            why: "a codec field needs `at byte <n>`".to_string(),
        })?;
    if w.get(at + 1).copied() != Some("byte") {
        return Err(ParseError {
            line: line.number,
            why: "a codec field's position starts `at byte <n>`".to_string(),
        });
    }
    let byte_offset = w
        .get(at + 2)
        .and_then(|v| crate::source_literal::read_unsigned(v))
        .ok_or_else(|| ParseError {
            line: line.number,
            why: "a codec field's byte offset is not a number".to_string(),
        })? as u32;
    let bit_offset = if w.get(at + 3).copied() == Some("bit") {
        Some(
            w.get(at + 4)
                .and_then(|v| crate::source_literal::read_unsigned(v))
                .ok_or_else(|| ParseError {
                    line: line.number,
                    why: "a codec field's bit offset is not a number".to_string(),
                })? as u32,
        )
    } else {
        None
    };
    let size_at = w
        .iter()
        .position(|t| *t == "size")
        .ok_or_else(|| ParseError {
            line: line.number,
            why: "a codec field needs `size <bit-size>`".to_string(),
        })?;

    let mut f = CodecField {
        id: undo(id, line.number)?,
        // A pseudocode line is not a row of the SCXML document.
        line: None,
        sce_type: SceType::from_attr(type_word).ok_or_else(|| ParseError {
            line: line.number,
            why: format!("`{type_word}` is not an sce:type"),
        })?,
        byte_offset,
        bit_offset,
        bit_size: parse_bit_size(&w[size_at + 1..], line.number)?,
        endian: None,
        max_size: None,
        max_size_limit: None,
        max_size_at_build: false,
        max_count_limit: None,
        // The limit a chain's depth names, written in its depth word.
        max_depth_limit: match w.get(size_at + 1..size_at + 4) {
            Some(["tlv-chain", "max-depth", depth]) if *depth != "none" => {
                bound_on(depth, line.number)?.1
            }
            _ => None,
        },
        flags: Vec::new(),
        present_if: None,
        feature: None,
        repeat_body_alias: None,
        max_count: None,
        tlv_chain_body_alias: None,
        dma_burst_align: None,
        embed_body_alias: None,
        embed_length_from: None,
        length_arith: None,
        quantity: None,
        fixed: None,
        fixed_text: String::new(),
        range: None,
        range_text: String::new(),
        nonzero: false,
        capacity: None,
    };

    for k in kids {
        let kw: Vec<&str> = k.text.split_whitespace().collect();
        let tail = |n: usize| k.text.splitn(n + 1, ' ').nth(n).unwrap_or("");
        match kw.first().copied() {
            Some("endian") => f.endian = Some(endian_of(kw[1], k.number)?),
            Some("max-size") => {
                let (n, limit) = bound_on(kw.get(1).copied().unwrap_or(""), k.number)?;
                f.max_size = Some(n);
                f.max_size_limit = limit;
            }
            Some("length-field") => {
                let BitSize::LengthRef { length_field } = &mut f.bit_size else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`length-field` belongs to a length-ref field".to_string(),
                    });
                };
                *length_field = undo(tail(1), k.number)?;
            }
            Some("length-arith") => f.length_arith = kw.get(1).and_then(|v| v.parse().ok()),
            Some("max-count") => {
                let (n, limit) = bound_on(kw.get(1).copied().unwrap_or(""), k.number)?;
                f.max_count = Some(n);
                f.max_count_limit = limit;
            }
            Some("repeat-body") => f.repeat_body_alias = Some(undo(tail(1), k.number)?),
            Some("tlv-body") => f.tlv_chain_body_alias = Some(undo(tail(1), k.number)?),
            Some("entry-id") => {
                let BitSize::TlvChain { entry_id, .. } = &mut f.bit_size else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`entry-id` belongs to a tlv-chain field".to_string(),
                    });
                };
                let spelled = tail(1);
                *entry_id = Some(match spelled.split_once('.') {
                    Some((carrier, name)) => TlvEntryId {
                        carrier: Some(undo(carrier, k.number)?),
                        name: undo(name, k.number)?,
                        except: Vec::new(),
                    },
                    None => TlvEntryId {
                        carrier: None,
                        name: undo(spelled, k.number)?,
                        except: Vec::new(),
                    },
                });
            }
            // One flag of the field `entry-id` names per line, in the order
            // the author listed them; the line that names the field is
            // written first.
            Some("entry-id-except") => {
                let BitSize::TlvChain {
                    entry_id: Some(identifier),
                    ..
                } = &mut f.bit_size
                else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`entry-id-except` follows the `entry-id` clause of a tlv-chain \
                              field"
                            .to_string(),
                    });
                };
                let spelled = tail(1);
                let Some((field, flag)) = spelled.split_once('.') else {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{spelled}` is not `<field>.<flag>`"),
                    });
                };
                if undo(field, k.number)? != identifier.name {
                    return Err(ParseError {
                        line: k.number,
                        why: format!(
                            "`{spelled}` is not a flag of `{}`, the field `entry-id` names",
                            identifier.name
                        ),
                    });
                }
                identifier.except.push(undo(flag, k.number)?);
            }
            // One flag-input the chain supplies entry by entry per line, in
            // the order the author wrote them.
            Some("entry-flag-bind") => {
                let BitSize::TlvChain { entry_binds, .. } = &mut f.bit_size else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`entry-flag-bind` belongs to a tlv-chain field".to_string(),
                    });
                };
                let (Some(input), Some("previous-entry-id"), Some(value)) =
                    (kw.get(1), kw.get(2).copied(), kw.get(3))
                else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`entry-flag-bind` needs `<input> previous-entry-id <value>`"
                            .to_string(),
                    });
                };
                let previous_entry_id =
                    crate::source_literal::read_unsigned(value).ok_or_else(|| ParseError {
                        line: k.number,
                        why: format!("`{value}` is not an unsigned number"),
                    })?;
                entry_binds.push(TlvEntryFlagBind {
                    input: undo(input, k.number)?,
                    previous_entry_id,
                    previous_entry_id_text: (*value).to_string(),
                    // A pseudocode line is not a row of the SCXML document.
                    line: None,
                });
            }
            // Which entries the chain admits (docs/adr/0173 decision 5): its
            // head, then one identity it knows per line.
            Some("admit") => {
                let BitSize::TlvChain { admission, .. } = &mut f.bit_size else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`admit` belongs to a tlv-chain field".to_string(),
                    });
                };
                let (
                    Some("unknown-mandatory"),
                    Some("refuse"),
                    Some("mandatory-flag"),
                    Some((carrier, flag)),
                ) = (
                    kw.get(1).copied(),
                    kw.get(2).copied(),
                    kw.get(3).copied(),
                    kw.get(4).and_then(|spelled| spelled.split_once('.')),
                )
                else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`admit` needs `unknown-mandatory refuse mandatory-flag \
                              <carrier>.<flag>`"
                            .to_string(),
                    });
                };
                *admission = Some(Box::new(TlvAdmission {
                    mandatory_carrier: undo(carrier, k.number)?,
                    mandatory_flag: undo(flag, k.number)?,
                    known: Vec::new(),
                    reserved: None,
                    place_by_identity: false,
                    tail: None,
                    // A pseudocode line is not a row of the SCXML document.
                    line: None,
                }));
            }
            // The value the chain reserves, and its own refusal of it
            // (docs/adr/0199, D2).
            Some("admit-reserved") => {
                let BitSize::TlvChain {
                    admission: Some(admission),
                    ..
                } = &mut f.bit_size
                else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`admit-reserved` follows the `admit` clause of a tlv-chain field"
                            .to_string(),
                    });
                };
                let (
                    Some((carrier, flag)),
                    Some("value"),
                    Some(value),
                    rule @ (None | Some("refuse")),
                    None,
                ) = (
                    kw.get(1).and_then(|spelled| spelled.split_once('.')),
                    kw.get(2).copied(),
                    kw.get(3).copied(),
                    kw.get(4).copied(),
                    kw.get(5),
                )
                else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`admit-reserved` needs `<carrier>.<flag> value <v> [refuse]`"
                            .to_string(),
                    });
                };
                let reserved =
                    crate::source_literal::read_unsigned(value).ok_or_else(|| ParseError {
                        line: k.number,
                        why: format!("`{value}` is not an unsigned number"),
                    })?;
                admission.reserved = Some(crate::forge::model::TlvReserved {
                    carrier: undo_word(carrier, k.number)?,
                    flag: undo_word(flag, k.number)?,
                    value: reserved,
                    value_text: value.to_string(),
                    refuse: rule.is_some(),
                });
            }
            // The chain's parts placed by identity (docs/adr/0199, D7).
            Some("admit-place") => {
                let BitSize::TlvChain {
                    admission: Some(admission),
                    ..
                } = &mut f.bit_size
                else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`admit-place` follows the `admit` clause of a tlv-chain field"
                            .to_string(),
                    });
                };
                if (kw.get(1).copied(), kw.get(2)) != (Some("by-identity"), None) {
                    return Err(ParseError {
                        line: k.number,
                        why: "`admit-place` needs `by-identity`".to_string(),
                    });
                }
                admission.place_by_identity = true;
            }
            // The chain's tail beside its kept identities (docs/adr/0180,
            // amendment of 2026-12-18).
            Some("admit-tail") => {
                let BitSize::TlvChain {
                    admission: Some(admission),
                    ..
                } = &mut f.bit_size
                else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`admit-tail` follows the `admit` clause of a tlv-chain field"
                            .to_string(),
                    });
                };
                admission.tail = match (kw.get(1).copied(), kw.get(2)) {
                    (Some("list"), None) => Some(crate::forge::model::TlvTail::List),
                    (Some("none"), None) => Some(crate::forge::model::TlvTail::Unlisted),
                    _ => {
                        return Err(ParseError {
                            line: k.number,
                            why: "`admit-tail` needs `list` or `none`".to_string(),
                        });
                    }
                };
            }
            Some("known") => {
                let BitSize::TlvChain {
                    admission: Some(admission),
                    ..
                } = &mut f.bit_size
                else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`known` follows the `admit` clause of a tlv-chain field".to_string(),
                    });
                };
                let (Some(value), Some("mandatory"), Some(mark), Some("repeat"), Some(repeat)) = (
                    kw.get(1),
                    kw.get(2).copied(),
                    kw.get(3).copied(),
                    kw.get(4).copied(),
                    kw.get(5).copied(),
                ) else {
                    return Err(ParseError {
                        line: k.number,
                        why: "`known` needs `<id> mandatory <true|false> repeat <last|refuse>`"
                            .to_string(),
                    });
                };
                // docs/adr/0199, amendment of 2026-12-10: the mark, a bit of the
                // identity, `true` or `false`.
                let mandatory = match mark {
                    "true" => true,
                    "false" => false,
                    other => {
                        return Err(ParseError {
                            line: k.number,
                            why: format!("`{other}` is not `true` or `false`"),
                        })
                    }
                };
                // The optional parts after the repeat, each a word and its
                // value, in the order the renderer writes them: `keep`,
                // `feature`, `body`, each at most once.
                let mut keep = None;
                let mut feature = None;
                let mut body = None;
                let mut order = 0;
                for pair in kw.get(6..).unwrap_or(&[]).chunks(2) {
                    let (place, slot) = match pair.first().copied() {
                        Some("keep") => (1, &mut keep),
                        Some("feature") => (2, &mut feature),
                        Some("body") => (3, &mut body),
                        _ => (0, &mut keep),
                    };
                    let (true, Some(value)) = (place > order, pair.get(1).copied()) else {
                        return Err(ParseError {
                            line: k.number,
                            why: "`known` ends with `repeat <last|refuse>`, then \
                                  `keep <field>`, `feature <name>` and `body <alias>`, each \
                                  at most once and in that order"
                                .to_string(),
                        });
                    };
                    *slot = Some(undo_word(value, k.number)?);
                    order = place;
                }
                let id = crate::source_literal::read_unsigned(value).ok_or_else(|| ParseError {
                    line: k.number,
                    why: format!("`{value}` is not an unsigned number"),
                })?;
                let repeat = match repeat {
                    "last" => TlvRepeat::Last,
                    "refuse" => TlvRepeat::Refuse,
                    other => {
                        return Err(ParseError {
                            line: k.number,
                            why: format!("`{other}` is not `last` or `refuse`"),
                        })
                    }
                };
                admission.known.push(TlvKnown {
                    id,
                    id_text: (*value).to_string(),
                    repeat,
                    keep,
                    feature,
                    body,
                    mandatory,
                    // A pseudocode line is not a row of the SCXML document.
                    line: None,
                });
            }
            Some("embed-body") => f.embed_body_alias = Some(undo(tail(1), k.number)?),
            Some("embed-length-from") => f.embed_length_from = Some(undo(tail(1), k.number)?),
            Some("dma-align") => f.dma_burst_align = kw.get(1).and_then(|v| v.parse().ok()),
            Some("quantity") => {
                f.quantity = Some(crate::forge::quantity::Quantity {
                    scale: rational(kw.get(1).copied().unwrap_or(""), k.number)?,
                    offset: rational(kw.get(2).copied().unwrap_or(""), k.number)?,
                    unit: crate::forge::quantity::UnitTag::intern(&undo(
                        kw.get(3).copied().unwrap_or(""),
                        k.number,
                    )?),
                })
            }
            // docs/adr/0100 §3: read through `source_literal`, as a flag's
            // constant is, since the renderer writes the author's spelling.
            Some("fixed") => {
                let spelled = kw.get(1).copied().unwrap_or("");
                let value =
                    crate::source_literal::read_unsigned(spelled).ok_or_else(|| ParseError {
                        line: k.number,
                        why: format!("`{spelled}` is not a fixed value"),
                    })?;
                f.fixed = Some(value);
                f.fixed_text = undo(spelled, k.number)?;
            }
            // docs/adr/0100 §6: the range as the author spelled it, the last
            // value on its line, read by the grammar the document's is.
            Some("range") => {
                let spelled = undo(tail(1), k.number)?;
                f.range = Some(ValueRange::read(&spelled).ok_or_else(|| ParseError {
                    line: k.number,
                    why: format!("`{spelled}` is not a range"),
                })?);
                f.range_text = spelled;
            }
            Some("nonzero") => f.nonzero = true,
            Some("present-if") => f.present_if = Some(parse_present_if(tail(1), k.number)?),
            Some("feature") => f.feature = Some(undo(tail(1), k.number)?),
            Some("flag") => f.flags.push(parse_flag_def(&kw, k.number)?),
            _ => {
                return Err(ParseError {
                    line: k.number,
                    why: format!("`{}` is not a codec field clause", k.text),
                })
            }
        }
    }
    if matches!(&f.bit_size, BitSize::LengthRef { length_field } if length_field.is_empty()) {
        return Err(ParseError {
            line: line.number,
            why: "a length-ref field names the field its length is read from: `length-field <id>`"
                .to_string(),
        });
    }
    Ok(f)
}

fn parse_codec_variant(
    w: &[&str],
    kids: &[&Line<'_>],
    line: usize,
) -> Result<CodecVariant, ParseError> {
    let mut v = CodecVariant {
        tag_field: None,
        tag_flag: None,
        tag_except: Vec::new(),
        arms: Vec::new(),
        default_arm: None,
        peek_byte: None,
        refusals: Vec::new(),
    };
    let mut peek_id: Option<String> = None;
    let mut i = 1;
    while i < w.len() {
        let value = w.get(i + 1).copied().unwrap_or("");
        match w[i] {
            "tag-field" => v.tag_field = Some(undo(value, line)?),
            "tag-flag" => v.tag_flag = Some(undo(value, line)?),
            "peek-byte" => peek_id = Some(undo(value, line)?),
            other => {
                return Err(ParseError {
                    line,
                    why: format!("`{other}` is not a variant clause"),
                })
            }
        }
        i += 2;
    }

    let mut peek_flags = Vec::new();
    for k in kids {
        let kw: Vec<&str> = k.text.split_whitespace().collect();
        match kw.first().copied() {
            Some("peek-flag") => peek_flags.push(parse_flag_def(&kw, k.number)?),
            // One flag of the tag's field per line, in the order the author
            // listed them (docs/adr/0100 §1.1).
            Some("tag-except") => {
                let spelled = kw.get(1).copied().unwrap_or("");
                let Some((field, flag)) = spelled.split_once('.') else {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{spelled}` is not `<field>.<flag>`"),
                    });
                };
                if Some(undo(field, k.number)?) != v.tag_field {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{spelled}` is not a flag of the variant's tag field"),
                    });
                }
                v.tag_except.push(undo(flag, k.number)?);
            }
            Some("arm") | Some("default-arm") => {
                let (head, rest) = k.text.split_once(" -> ").ok_or_else(|| ParseError {
                    line: k.number,
                    why: "an arm needs `<n> -> <alias>`".to_string(),
                })?;
                // `<kw> <n> [feature <name> [crosses]]` before the arrow
                // (docs/adr/0072 and its amendment of 2026-12-15).
                let head: Vec<&str> = head.split_whitespace().collect();
                let (value, feature, crosses) = match head.as_slice() {
                    [_, value] => (*value, None, false),
                    [_, value, "feature", name] => (*value, Some(undo(name, k.number)?), false),
                    [_, value, "feature", name, "crosses"] => {
                        (*value, Some(undo(name, k.number)?), true)
                    }
                    _ => {
                        return Err(ParseError {
                            line: k.number,
                            why: "an arm needs `<n> [feature <name> [crosses]] -> <alias>`"
                                .to_string(),
                        })
                    }
                };
                let is_default = rest.ends_with(" default");
                let alias = rest.strip_suffix(" default").unwrap_or(rest);
                // ⚠ `crate::source_literal::read_unsigned`, not
                // `parse()`. The renderer now writes the author's
                // spelling, so a hex discriminator reaches this line as
                // `0x1a` — and `"0x1a".parse::<u64>()` fails, which the
                // old `unwrap_or(0)` turned into a silent zero. A
                // rendering that reads back as a different document is
                // the one thing this module may not do.
                let spelling = undo(value, k.number)?;
                let arm = VariantArm {
                    value: crate::source_literal::read_unsigned(&spelling).ok_or_else(|| {
                        ParseError {
                            line: k.number,
                            why: format!("`{spelling}` is not a discriminator value"),
                        }
                    })?,
                    value_text: spelling,
                    body_alias: undo(alias, k.number)?,
                    is_default,
                    feature,
                    crosses,
                    // A pseudocode line is not a row of the SCXML document.
                    line: None,
                };
                if kw[0] == "arm" {
                    v.arms.push(arm);
                } else {
                    v.default_arm = Some(arm);
                }
            }
            // `refuse mask <m> value <v> [feature <name>]` (docs/adr/0100 §2.1).
            Some("refuse") => {
                let (mask, value, feature) = match kw.as_slice() {
                    [_, "mask", mask, "value", value] => (*mask, *value, None),
                    [_, "mask", mask, "value", value, "feature", name] => {
                        (*mask, *value, Some(undo(name, k.number)?))
                    }
                    _ => {
                        return Err(ParseError {
                            line: k.number,
                            why: "a refusal needs `mask <m> value <v> [feature <name>]`"
                                .to_string(),
                        })
                    }
                };
                let number = |spelled: &str| -> Result<(u64, String), ParseError> {
                    let spelling = undo(spelled, k.number)?;
                    let n = crate::source_literal::read_unsigned(&spelling).ok_or_else(|| {
                        ParseError {
                            line: k.number,
                            why: format!("`{spelling}` is not a refusal's mask or value"),
                        }
                    })?;
                    Ok((n, spelling))
                };
                let (mask, mask_text) = number(mask)?;
                let (value, value_text) = number(value)?;
                v.refusals.push(VariantRefusal {
                    mask,
                    mask_text,
                    value,
                    value_text,
                    feature,
                    // A pseudocode line is not a row of the SCXML document.
                    line: None,
                });
            }
            _ => {
                return Err(ParseError {
                    line: k.number,
                    why: format!("`{}` is not a variant body line", k.text),
                })
            }
        }
    }
    if let Some(id) = peek_id {
        v.peek_byte = Some(PeekByteSpec {
            id,
            flags: peek_flags,
        });
    }
    Ok(v)
}

fn parse_codec_test(
    w: &[&str],
    kids: &[&Line<'_>],
    line: usize,
) -> Result<CodecTestVector, ParseError> {
    // ⚠ The `0x` is OPTIONAL here, because the renderer now writes the
    // author's spelling and a payload is written bare throughout this
    // tree. Requiring the prefix would make the reader refuse the very
    // renderings it exists to read back.
    let written = w.get(1).copied().ok_or_else(|| ParseError {
        line,
        why: "a test vector needs its wire bytes".to_string(),
    })?;
    let digits = written.strip_prefix("0x").unwrap_or(written);
    if !digits.len().is_multiple_of(2) {
        return Err(ParseError {
            line,
            why: format!("`{written}` is not a whole number of bytes"),
        });
    }
    let hex = (0..digits.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&digits[i..i + 2], 16))
        .collect::<Result<Vec<u8>, _>>()
        .map_err(|_| ParseError {
            line,
            why: "a test vector's hex is not hex".to_string(),
        })?;

    let mut fields = Vec::new();
    for k in kids {
        let (name, rest) = k.text.split_once(" = ").ok_or_else(|| ParseError {
            line: k.number,
            why: "a decoded field needs `= <value>`".to_string(),
        })?;
        let (kind, literal) = rest.split_once(' ').ok_or_else(|| ParseError {
            line: k.number,
            why: "a decoded value needs a type and a literal".to_string(),
        })?;
        let bad = || ParseError {
            line: k.number,
            why: format!("`{literal}` is not a {kind} literal"),
        };
        let value = match kind {
            "bool" => DecodedFieldValue::Bool(literal == "true"),
            // ⚠ Through `source_literal`: the renderer writes the
            // author's spelling, so a hex expected-value arrives here
            // as `0xCAFEBABE` and `parse()` would refuse it.
            "uint" => DecodedFieldValue::Uint(
                crate::source_literal::read_unsigned(literal).ok_or_else(bad)?,
            ),
            "int" => {
                DecodedFieldValue::Int(crate::source_literal::read_signed(literal).ok_or_else(bad)?)
            }
            "string" => DecodedFieldValue::String(undo(literal, k.number)?),
            "bytes" => {
                let h = literal.strip_prefix("0x").ok_or_else(bad)?;
                DecodedFieldValue::Bytes(
                    (0..h.len())
                        .step_by(2)
                        .map(|i| u8::from_str_radix(&h[i..i + 2], 16))
                        .collect::<Result<_, _>>()
                        .map_err(|_| bad())?,
                )
            }
            _ => return Err(bad()),
        };
        fields.push(DecodedField {
            name: undo(name, k.number)?,
            value_text: match kind {
                "uint" | "int" => literal.to_string(),
                _ => String::new(),
            },
            value,
        });
    }

    Ok(CodecTestVector {
        hex,
        hex_text: written.to_string(),
        decoded: DecodedValue::Plain { fields },
        source_line: w.get(3).and_then(|v| v.parse().ok()).unwrap_or(0),
    })
}

// ── Statechart ─────────────────────────────────────────────────
//
// ⚠ The statechart model is NOT the document: of its 92 fields, 39 are
// written by the analyzer and many more are computed during parsing.
// The renderer deliberately writes only the authored core, so a model
// read back from a rendering is missing everything derived — and that
// is why the round-trip law for this kind compares RENDERINGS rather
// than models. See the gate's own note; the split is stated there.

/// `exempt <obligation>`, with the `reason <text>` and the `answers <text>`
/// nested under it, as `pseudo` writes an exemption (docs/adr/0169, D4): one
/// with no reason is no exemption a document could hold.
fn parse_exemption(
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<crate::forge::exemption::Exemption, ParseError> {
    let obligation = undo(line.text["exempt ".len()..].trim(), line.number)?;
    let mut reason = None;
    let mut answers = None;
    for kid in kids {
        if let Some(written) = kid.text.strip_prefix("reason ") {
            reason = Some(undo(written, kid.number)?);
        } else if let Some(written) = kid.text.strip_prefix("answers ") {
            answers = Some(undo(written, kid.number)?);
        } else {
            return Err(ParseError {
                line: kid.number,
                why: format!("`{}` is no line of an exemption", kid.text),
            });
        }
    }
    let reason = reason.ok_or_else(|| ParseError {
        line: line.number,
        why: format!("`exempt {obligation}` states no reason"),
    })?;
    Ok(crate::forge::exemption::Exemption {
        obligation,
        reason,
        answers,
    })
}

/// The budget a page writes after `budget`, a number or a term of named
/// limits, and in an algorithm's signature, where `parameters` holds, of a
/// generic's bound parameters too, read as the document's `<sce:budget ticks>`
/// is ([`crate::forge::budget::DeclaredBudget::read`]): a spelling it does not
/// take is refused, never read as the default.
fn read_budget(
    written: &str,
    line: usize,
    parameters: bool,
) -> Result<crate::forge::budget::DeclaredBudget, ParseError> {
    let read = if parameters {
        crate::forge::budget::DeclaredBudget::read_admitting_parameters(written)
    } else {
        crate::forge::budget::DeclaredBudget::read(written)
    };
    read.ok_or_else(|| ParseError {
        line,
        why: format!(
            "`budget {}` is not {}",
            written.trim(),
            crate::forge::budget::DeclaredBudget::RULE
        ),
    })
}

/// `machine <name> (datamodel: <d>, initial: <s>[, binding: <b>]…)`.
fn parse_statechart(
    head: &Line<'_>,
    body: &[&Line<'_>],
) -> Result<crate::model::SCXMLModel, ParseError> {
    let (name, clauses) = head.text["machine ".len()..]
        .split_once(" (")
        .ok_or_else(|| ParseError {
            line: head.number,
            why: "a machine head needs its clause list".to_string(),
        })?;

    let mut m = crate::model::SCXMLModel {
        name: undo(name, head.number)?,
        ..Default::default()
    };
    // The list's one closing parenthesis: a clause's value may end in its own
    // (a budget's term, `8 * (room=4 + 2)`), which is no part of the list's.
    for clause in clauses.strip_suffix(')').unwrap_or(clauses).split(", ") {
        let (key, value) = clause.split_once(": ").ok_or_else(|| ParseError {
            line: head.number,
            why: format!("`{clause}` is not `<key>: <value>`"),
        })?;
        match key {
            "name" => m.scxml_name = undo(value, head.number)?,
            "datamodel" => {
                m.datamodel =
                    crate::model::Datamodel::from_attr(value).ok_or_else(|| ParseError {
                        line: head.number,
                        why: format!("`{value}` is not a datamodel"),
                    })?
            }
            "initial" => m.initial = undo(value, head.number)?,
            "binding" => m.binding = undo(value, head.number)?,
            "queue" => m.event_queue_capacity = value.parse().ok(),
            "scheduler" => m.scheduler_capacity = value.parse().ok(),
            "budget" => m.budget = Some(read_budget(value, head.number, false)?),
            other => {
                return Err(ParseError {
                    line: head.number,
                    why: format!("`{other}` is not a machine clause"),
                })
            }
        }
    }

    let mut order = 0u32;
    let mut driver_order = 0u32;
    for (line, kids) in group(body) {
        let w: Vec<&str> = line.text.split_whitespace().collect();
        match w.first().copied() {
            // `document_order` is this loop's own position, not
            // something the page carries — the renderer prints the href
            // alone, because the rest of a `DriverRef` is derived.
            // Counting here reproduces what the parser counted there.
            // The obligations of the machine its document waives
            // (docs/adr/0169, D4).
            Some("exempt") => m.exemptions.push(parse_exemption(line, &kids)?),
            Some("driver") => {
                m.driver_refs.push(crate::model::DriverRef {
                    href: undo(w.get(1).copied().unwrap_or(""), line.number)?,
                    resolved_path: None,
                    document_order: driver_order,
                    source_location: None,
                });
                driver_order += 1;
            }
            Some("host-handle") => m.host_handles.push(parse_host_handle(&w, line.number)?),
            Some("context") => {
                let mut c = crate::model::ContextObject {
                    id: undo(w.get(1).copied().unwrap_or(""), line.number)?,
                    cpp_type: String::new(),
                    cpp_include: String::new(),
                    kt_type: String::new(),
                };
                let mut i = 2;
                while i < w.len() {
                    let v = undo(w.get(i + 1).copied().unwrap_or(""), line.number)?;
                    match w[i] {
                        "cpp-type" => c.cpp_type = v,
                        "cpp-include" => c.cpp_include = v,
                        "kt-type" => c.kt_type = v,
                        other => {
                            return Err(ParseError {
                                line: line.number,
                                why: format!("`{other}` is not a context clause"),
                            })
                        }
                    }
                    i += 2;
                }
                m.context_object_ids.insert(c.id.clone());
                m.context_objects.push(c);
            }
            Some("data") => m.variables.push(parse_variable(line, &kids)?),
            Some("graph") => m.graphs.push(parse_graph(line, &kids)?),
            Some("state") | Some("parallel") | Some("final") => {
                // A state and every state written under it, in document
                // order — the order `document_order` counts, parent
                // before child, as the parser counts it.
                let subtree = parse_scxml_state(line, &kids, None)?;
                for mut s in subtree.states {
                    s.document_order = order;
                    order += 1;
                    m.invokes.extend(s.invokes.iter().cloned());
                    m.states.insert(s.id.clone(), s);
                }
                for (id, h) in subtree.histories {
                    m.history_default_targets
                        .insert(id.clone(), h.default_target.clone());
                    m.history_states.insert(id, h);
                    m.has_history_states = true;
                }
            }
            _ => m.global_scripts.push(parse_scxml_action(line, &kids)?),
        }
    }
    Ok(m)
}

/// The head of a statement over a graph, `<statement> <graph>:`, the graph one
/// name with no space in it (docs/adr/0165, D3), so `reach = x`, an assignment
/// to a variable named `reach`, is never read as this: the statement and the
/// graph it names. A machine's and an algorithm's are written alike.
fn graph_statement_head(t: &str) -> Option<(crate::forge::graph::Search, &str)> {
    crate::forge::graph::Search::ALL
        .into_iter()
        .find_map(|search| {
            t.strip_prefix(search.element())
                .and_then(|rest| rest.strip_prefix(' '))
                .and_then(|rest| rest.strip_suffix(':'))
                .filter(|graph| !graph.is_empty() && !graph.contains(' '))
                .map(|graph| (search, graph))
        })
}

/// The statement `search` over `graph`, whose head is `line`, and under it
/// `roots <expr>` and each result it names, `<result> <variable>`.
fn parse_graph_statement(
    search: crate::forge::graph::Search,
    graph: &str,
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<crate::model::GraphStatement, ParseError> {
    let mut statement = crate::model::GraphStatement {
        graph: undo(graph, line.number)?,
        ..Default::default()
    };
    for k in kids {
        let (name, value) = split_clause(k.text);
        let result = crate::forge::graph::ResultRole::of_attr(name)
            .filter(|role| search.results().contains(role));
        match (name, result) {
            ("roots", _) => statement.roots = undo(value, k.number)?,
            (_, Some(role)) => statement.results.push(crate::model::GraphResult {
                name: role.attr().to_string(),
                variable: undo(value, k.number)?,
            }),
            (other, None) => {
                return Err(ParseError {
                    line: k.number,
                    why: format!("`{other}` is not a {} clause", search.element()),
                })
            }
        }
    }
    Ok(statement)
}

/// `graph <id>:`, a graph a statechart declares (docs/adr/0165, D1), and under
/// it `nodes <table>`, `edges <table>`, `tail <expr>`, `head <expr>`, and
/// where the document writes them `weight <expr>` and `symmetric`.
fn parse_graph(line: &Line<'_>, kids: &[&Line<'_>]) -> Result<crate::model::GraphDecl, ParseError> {
    let id = line
        .text
        .strip_prefix("graph ")
        .and_then(|rest| rest.strip_suffix(':'))
        .filter(|id| !id.is_empty() && !id.contains(' '))
        .ok_or_else(|| ParseError {
            line: line.number,
            why: format!("`{}` is not `graph <id>:`", line.text),
        })?;
    let mut g = crate::model::GraphDecl {
        id: undo(id, line.number)?,
        ..Default::default()
    };
    for k in kids {
        match split_clause(k.text) {
            ("nodes", v) => g.nodes = undo(v, k.number)?,
            ("edges", v) => g.edges = undo(v, k.number)?,
            ("tail", v) => g.tail = undo(v, k.number)?,
            ("head", v) => g.head = undo(v, k.number)?,
            ("weight", v) => g.weight = undo(v, k.number)?,
            ("symmetric", "") => g.symmetric = true,
            (other, _) => {
                return Err(ParseError {
                    line: k.number,
                    why: format!("`{other}` is not a graph clause"),
                })
            }
        }
    }
    Ok(g)
}

/// `host-handle <kind> capacity <n> [scope <k>] released <e>
/// [delivery-ended <e>]`, one kind of handle the host holds (docs/adr/0111,
/// D3), its words `w`.
fn parse_host_handle(w: &[&str], line: usize) -> Result<crate::model::HostHandleKind, ParseError> {
    let mut h = crate::model::HostHandleKind {
        kind: undo(w.get(1).copied().unwrap_or(""), line)?,
        ..Default::default()
    };
    let mut i = 2;
    while i < w.len() {
        let value = w.get(i + 1).copied().unwrap_or("");
        match w[i] {
            "capacity" => {
                h.capacity = value.parse().map_err(|_| ParseError {
                    line,
                    why: format!("`{value}` is not the capacity of a host handle"),
                })?
            }
            "scope" => h.scope = Some(undo(value, line)?),
            "released" => h.released = undo(value, line)?,
            "delivery-ended" => h.delivery_ended = Some(undo(value, line)?),
            other => {
                return Err(ParseError {
                    line,
                    why: format!("`{other}` is not a host-handle clause"),
                })
            }
        }
        i += 2;
    }
    Ok(h)
}

/// The type that opens `text`, as the one type grammar spells it, and the
/// clauses after the space that ends it.
///
/// Not the first space. A type is spelled with a space inside it, the one
/// after the comma of `map<K, T>` (docs/adr/0108, D1), of a member's bracket,
/// `record:Node[512, depth 16]` (docs/adr/0164, D3), and of a decimal's
/// parameters, `decimal(9, 2)` (docs/adr/0162, D1), and nowhere outside those
/// brackets, so the type ends at the first space at depth zero. Split at the
/// first space, `map<uint8, uint8>` read as the type `map<uint8,` and the page
/// of every map variable could not be read back.
fn split_type_word(text: &str) -> (&str, &str) {
    split_outside_types(text, " ").unwrap_or((text, ""))
}

/// The characters of `text` that stand outside every type's brackets, with
/// their byte offsets: the one scanner every splitter of a line that holds a
/// type reads. A type is spelled with characters that divide a line elsewhere,
/// all of them inside its brackets: the space and the comma of
/// `map<K, T>` (docs/adr/0108, D1) and of a member's bracket, `[512, depth 16]`
/// (docs/adr/0164, D3), and the spaces and parentheses of a bound written as
/// an expression of bound parameters, `[(4 * $N + 2) / 3]` (docs/adr/0192,
/// D1). The parentheses of `decimal(P, S)` (docs/adr/0162, D1) are brackets of
/// its type, told from any other by the word they follow. A bracket's own
/// characters are none of these.
fn outside_types(text: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut depth = 0usize;
    // Whether the bracket at depth one is a decimal's; one inside another type's
    // brackets ends with them.
    let mut decimal = false;
    text.char_indices().filter(move |&(at, c)| match c {
        '(' if depth == 0 && ends_in_decimal(&text[..at]) => {
            depth = 1;
            decimal = true;
            false
        }
        ')' if decimal => {
            depth = 0;
            decimal = false;
            false
        }
        '<' | '[' => {
            depth += 1;
            false
        }
        '>' | ']' => {
            depth = depth.saturating_sub(1);
            false
        }
        _ => depth == 0,
    })
}

/// Whether `text` ends with the word `decimal`, whole.
fn ends_in_decimal(text: &str) -> bool {
    text.strip_suffix("decimal").is_some_and(|before| {
        !before
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
    })
}

/// `text` split at the first `separator` that begins outside every type's
/// brackets ([`outside_types`]), the separator dropped; `None` where none
/// does.
fn split_outside_types<'a>(text: &'a str, separator: &str) -> Option<(&'a str, &'a str)> {
    let first = separator.chars().next()?;
    outside_types(text)
        .find(|&(at, c)| c == first && text[at..].starts_with(separator))
        .map(|(at, _)| (&text[..at], &text[at + separator.len()..]))
}

/// `text` after its first `n` words and the spaces after them: where a type of
/// the one grammar begins on a line whose leading words are single words, as a
/// field's `in <id>:` and a CBOR entry's `entry <id>:` are.
fn after_words(text: &str, n: usize) -> &str {
    let mut rest = text.trim_start();
    for _ in 0..n {
        rest = rest
            .split_once(char::is_whitespace)
            .map_or("", |(_, after)| after.trim_start());
    }
    rest
}

/// The parameters of an algorithm's head, `text` split at each comma outside a
/// type's brackets ([`outside_types`]): a map's type is spelled with a comma
/// inside them, the one of `map<K, T>` (docs/adr/0108, D1), and so are a
/// member's bracket, `[512, depth 16]` (docs/adr/0164, D3), and a decimal's
/// parameters, none of which divides two parameters.
fn split_top_level_commas(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    for (at, _) in outside_types(text).filter(|&(_, c)| c == ',') {
        parts.push(&text[start..at]);
        start = at + 1;
    }
    parts.push(&text[start..]);
    parts
}

/// `data <id>[: <type>] [sce-type <t>] [capacity <n>] [direction <d>] [from deployment] [settled <name>] [src <s>] [= <expr>] [content <c>]`,
/// and for a record variable one nested `<field> = <expr>` line per field —
/// the lines an algorithm's record local nests.
fn parse_variable(
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<crate::model::Variable, ParseError> {
    let rest = &line.text["data ".len()..];
    let (id, mut tail) = match rest.split_once(' ') {
        Some((a, b)) => (a, b),
        None => (rest, ""),
    };
    let (id, var_type) = match id.split_once(':') {
        Some((i, _)) => {
            // The type sits after the colon and before the first space,
            // so it is the head of the tail when the id ended in `:`.
            let (t, after) = match tail.split_once(' ') {
                Some((t, a)) => (t, a),
                None => (tail, ""),
            };
            tail = after;
            (i, t.to_string())
        }
        None => (id, String::new()),
    };

    let mut v = crate::model::Variable {
        id: undo(id, line.number)?,
        // A rendering is of a document as written; a condition is not rendered.
        presence: None,
        requires: None,
        expr: String::new(),
        // A rendering holds no attribute, so nothing places a refusal here.
        expr_spelling: None,
        src: String::new(),
        content: String::new(),
        source_location: None,
        var_type: undo(&var_type, line.number)?,
        value_type: None,
        value_type_spelling: None,
        record_fields: Vec::new(),
        direction: None,
        input_range: None,
        from_deployment: false,
        settled: None,
        from_journal: false,
        from_open: false,
        open_range: None,
        host_handle: None,
        link: None,
        blob: None,
        // Named by the analyzer, which a rendering has not been through.
        reader: None,
        req: Vec::new(),
        provenance: Vec::new(),
        unresolved: Vec::new(),
    };
    // The family first, as the renderer writes it; what follows is the
    // record's fields.
    let (traced, kids) = split_traceability(kids)?;
    v.req = traced.req;
    v.provenance = traced.provenance;
    v.unresolved = traced.unresolved;
    for kid in &kids {
        let (name, expr) = kid.text.split_once(" = ").ok_or_else(|| ParseError {
            line: kid.number,
            why: "a record field is `<field> = <expr>`".to_string(),
        })?;
        v.record_fields.push(crate::forge::model::RecordFieldInit {
            name: undo(name, kid.number)?,
            name_spelling: None,
            expr: undo(expr, kid.number)?,
            expr_spelling: None,
        });
    }
    // Clause order is the renderer's: `sce-type` and `src` first, then the
    // free-text `= <expr>` and `content`, each of which closes the line.
    if let Some(after) = tail.strip_prefix("sce-type ") {
        let (t, more) = split_type_word(after);
        let t = undo(t, line.number)?;
        // A host handle's index is of the kind the type names
        // (docs/adr/0111, D3); the record it is held in is the document's
        // import, which a page does not carry.
        if let Some(kind) = t.strip_prefix(crate::model::HOST_HANDLE_TYPE_PREFIX) {
            v.host_handle = Some(kind.to_string());
        } else if let Some(alias) = t.strip_prefix(crate::model::LINK_TYPE_PREFIX) {
            // A link's handle is of the link the type names (docs/adr/0111,
            // D1), held as a host handle's index is.
            v.link = Some(alias.to_string());
        } else {
            // Any type of the one grammar, as the document's parser reads a
            // variable's `sce:type`: a map, a set or a union is held by the
            // model and written on the page, and which of them a lowering holds
            // is the lowering's to refuse, not the reader's.
            v.value_type = Some(crate::forge::model::AlgorithmValueType::read(&t).map_err(
                |refusal| ParseError {
                    line: line.number,
                    why: format!("`{t}` is not a value type: {}", refusal.rule()),
                },
            )?);
        }
        tail = more;
    }
    if let Some(after) = tail.strip_prefix("capacity ") {
        let (n, more) = match after.split_once(' ') {
            Some((n, m)) => (n, m),
            None => (after, ""),
        };
        let capacity: u32 = n.parse().map_err(|_| ParseError {
            line: line.number,
            why: format!("`{n}` is not a list capacity"),
        })?;
        // The capacity is the bound of the declared type, folded back into it.
        let declared = v.value_type.take().ok_or_else(|| ParseError {
            line: line.number,
            why: "a capacity bounds the sce-type before it, and none is written".to_string(),
        })?;
        v.value_type = Some(with_page_bound(
            declared,
            Some(capacity),
            None,
            line.number,
        )?);
        tail = more;
    }
    // docs/adr/0153, D7: the bound of the blobs the variable's references name.
    if let Some(after) = tail.strip_prefix("max-size ") {
        let (written, more) = after.split_once(' ').unwrap_or((after, ""));
        let named = crate::forge::value_type::Bound::named_in_attribute(written)
            .and_then(Result::ok)
            .and_then(|bound| {
                Some(crate::forge::value_type::BlobBound {
                    max: bound.max,
                    limit: bound.limit?,
                })
            });
        v.blob = Some(named.ok_or_else(|| ParseError {
            line: line.number,
            why: format!("`{written}` is not the named bound of a blob, `name=N`"),
        })?);
        tail = more;
    }
    if let Some(after) = tail.strip_prefix("direction ") {
        let (d, more) = match after.split_once(' ') {
            Some((d, m)) => (d, m),
            None => (after, ""),
        };
        v.direction =
            Some(
                crate::forge::model::Direction::from_attr(d).ok_or_else(|| ParseError {
                    line: line.number,
                    why: format!("`{d}` is not a direction"),
                })?,
            );
        tail = more;
    }
    // docs/adr/0109, D12: the deployment supplies the value, the one source a
    // `<data sce:from>` names.
    if let Some(after) = tail.strip_prefix("from ") {
        let (source, more) = match after.split_once(' ') {
            Some((s, m)) => (s, m),
            None => (after, ""),
        };
        match source {
            "deployment" => v.from_deployment = true,
            // docs/adr/0114, D1: a value held to the journal's facts.
            "journal" => v.from_journal = true,
            _ => {
                return Err(ParseError {
                    line: line.number,
                    why: format!(
                        "`{source}` is not where a value comes from: `deployment` or \
                         `journal` is"
                    ),
                })
            }
        }
        tail = more;
    }
    // docs/adr/0116, the amendment of 2026-12-27: the name a server's store
    // holds the value under.
    if let Some(after) = tail.strip_prefix("settled ") {
        let (name, more) = after.split_once(' ').unwrap_or((after, ""));
        v.settled = Some(name.to_string());
        tail = more;
    }
    if let Some(after) = tail.strip_prefix("src ") {
        let (s, more) = match after.split_once(' ') {
            Some((s, m)) => (s, m),
            None => (after, ""),
        };
        v.src = undo(s, line.number)?;
        tail = more;
    }
    if let Some(after) = tail.strip_prefix("= ") {
        match after.split_once(" content ") {
            Some((e, c)) => {
                v.expr = undo(e, line.number)?;
                v.content = undo(c, line.number)?;
            }
            None => v.expr = undo(after, line.number)?,
        }
    } else if let Some(c) = tail.strip_prefix("content ") {
        v.content = undo(c, line.number)?;
    }
    Ok(v)
}

/// What one state line and everything under it describe.
#[derive(Default)]
struct Subtree {
    /// The state first, then its descendants in document order, each
    /// with `parent` set and each parent's `children` listing them — the
    /// two fields the parser fills from the same nesting.
    states: Vec<crate::model::State>,
    /// The `<history>` pseudo-states among them, by id.
    histories: Vec<(String, crate::model::HistoryInfo)>,
}

fn parse_scxml_state(
    line: &Line<'_>,
    kids: &[&Line<'_>],
    parent: Option<&str>,
) -> Result<Subtree, ParseError> {
    let w: Vec<&str> = line.text.trim_end_matches(':').split_whitespace().collect();
    let mut s = crate::model::State {
        id: undo(w.get(1).copied().unwrap_or(""), line.number)?,
        is_final: w[0] == "final",
        is_parallel: w[0] == "parallel",
        parent: parent.map(str::to_string),
        ..Default::default()
    };
    let mut below = Subtree::default();
    let mut traced = Traced::default();
    let mut i = 2;
    while i < w.len() {
        match w[i] {
            "initial" => {
                s.initial = undo(w.get(i + 1).copied().unwrap_or(""), line.number)?;
                i += 2;
            }
            "history" => {
                s.initial_history_id = undo(w.get(i + 1).copied().unwrap_or(""), line.number)?;
                s.initial_history_default_target =
                    undo(w.get(i + 3).copied().unwrap_or(""), line.number)?;
                i += 4;
            }
            "initial-children" | "unhandled" | "takes" => {
                let keyword = w[i];
                let mut items = Vec::new();
                i += 1;
                while i < w.len() && !matches!(w[i], "initial" | "history" | "unhandled" | "takes")
                {
                    items.push(undo(w[i], line.number)?);
                    i += 1;
                }
                match keyword {
                    "unhandled" => s.unhandled = items,
                    "takes" => s.takes = items,
                    _ => s.initial_children = items,
                }
            }
            other => {
                return Err(ParseError {
                    line: line.number,
                    why: format!("`{other}` is not a state clause"),
                })
            }
        }
    }

    for (l, sub) in group(kids) {
        // A head clause the head line could not delimit is written
        // here instead, same keyword, its value running to the end of
        // the line. See `head_inlinable` in the renderer.
        if let Some(v) = l.text.strip_prefix("initial ") {
            s.initial = undo(v, l.number)?;
        } else if let Some(v) = l.text.strip_prefix("initial-children ") {
            s.initial_children = undo_each(v, l.number)?;
        } else if let Some(v) = l.text.strip_prefix("unhandled ") {
            s.unhandled = undo_each(v, l.number)?;
        } else if let Some(v) = l.text.strip_prefix("takes ") {
            s.takes = undo_each(v, l.number)?;
        } else if read_traceability(l, &sub, &mut traced)? {
        } else if ["state ", "parallel ", "final "]
            .iter()
            .any(|k| l.text.starts_with(k))
        {
            let nested = parse_scxml_state(l, &sub, Some(&s.id))?;
            s.children.push(nested.states[0].id.clone());
            below.states.extend(nested.states);
            below.histories.extend(nested.histories);
        } else if let Some(rest) = l.text.strip_prefix("history ") {
            below
                .histories
                .push(parse_history(rest, &sub, &s.id, l.number)?);
        } else if l.text.starts_with("data ") {
            s.datamodel.push(parse_variable(l, &sub)?);
        } else if l.text.starts_with("invoke") {
            s.invokes.push(parse_scxml_invoke(l, &sub)?);
        } else if let Some(rest) = l.text.strip_prefix("on sample ") {
            let sw: Vec<&str> = rest.split_whitespace().collect();
            s.on_sample_blocks.push(crate::model::OnSampleNode {
                link: undo(sw.first().copied().unwrap_or(""), l.number)?,
                event: undo(sw.get(2).copied().unwrap_or(""), l.number)?,
                callback: match sw.get(3).copied() {
                    Some("callback") => Some(undo(sw.get(4).copied().unwrap_or(""), l.number)?),
                    _ => None,
                },
                document_order: s.on_sample_blocks.len() as u32,
            });
        } else if l.text == "on entry:" {
            s.on_entry_blocks.push(parse_action_list(&sub)?);
        } else if l.text == "on exit:" {
            s.on_exit_blocks.push(parse_action_list(&sub)?);
        } else if l.text == "on initial:" {
            s.initial_transition_actions = parse_action_list(&sub)?;
        } else if l.text == "done:" {
            s.donedata = Some(parse_scxml_donedata(&sub)?);
        } else {
            s.transitions.push(parse_scxml_transition(l, &sub)?);
        }
    }
    for (i, t) in s.transitions.iter_mut().enumerate() {
        t.transition_index = i;
    }
    s.req = traced.req;
    s.provenance = traced.provenance;
    s.unresolved = traced.unresolved;
    below.states.insert(0, s);
    Ok(below)
}

/// `<id> <shallow|deep> -> <default target>`, with the default
/// transition's actions under it — the renderer's `render_history`.
fn parse_history(
    rest: &str,
    kids: &[&Line<'_>],
    parent: &str,
    number: usize,
) -> Result<(String, crate::model::HistoryInfo), ParseError> {
    let malformed = || ParseError {
        line: number,
        why: "a history is `history <id> <type> -> <default target>`".to_string(),
    };
    let (head, default_target) = rest.split_once(" -> ").ok_or_else(malformed)?;
    let (id, history_type) = head.split_once(' ').ok_or_else(malformed)?;
    let default_target = undo(default_target, number)?;
    Ok((
        undo(id, number)?,
        crate::model::HistoryInfo {
            parent: parent.to_string(),
            presence: None,
            history_type: undo(history_type, number)?,
            default_targets: default_target
                .split_whitespace()
                .map(str::to_string)
                .collect(),
            default_target,
            // Derived by the parser from the default target, and not on
            // the page — see the renderer.
            leaf_target: String::new(),
            default_actions: parse_action_list(kids)?,
            // A page is not XML; it has no element position to carry.
            source_location: None,
        },
    ))
}

fn parse_scxml_donedata(kids: &[&Line<'_>]) -> Result<crate::model::DoneData, ParseError> {
    let mut d = crate::model::DoneData {
        params: Vec::new(),
        content: crate::model::DoneDataContent::None,
        content_location: None,
        content_spelling: None,
        content_text_spelling: None,
        native_content_value: String::new(),
        native_content_value_fails: false,
    };
    for (k, sub) in group(kids) {
        if let Some(rest) = k.text.strip_prefix("param ") {
            d.params.push(parse_donedata_param(rest, &sub, k.number)?);
        } else if let Some(rest) = k.text.strip_prefix("content ") {
            let (kind, value) = rest.split_once(' ').ok_or_else(|| ParseError {
                line: k.number,
                why: "done content needs a kind and a value".to_string(),
            })?;
            d.content = match kind {
                "expr" => crate::model::DoneDataContent::Expression(undo(value, k.number)?),
                "text" => crate::model::DoneDataContent::InlineText(undo(value, k.number)?),
                other => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{other}` is not a done content kind"),
                    })
                }
            };
        } else {
            return Err(ParseError {
                line: k.number,
                why: format!("`{}` is not a done line", k.text),
            });
        }
    }
    Ok(d)
}

/// `[on <event> ]-> <target> [<type>] [when <cond>] [native-guard <g>]`
fn parse_scxml_transition(
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<crate::model::Transition, ParseError> {
    let (event, rest) = match line.text.strip_prefix("on ") {
        Some(after) => {
            let (e, r) = after.split_once(" -> ").ok_or_else(|| ParseError {
                line: line.number,
                why: "a transition needs `-> <target>`".to_string(),
            })?;
            (undo(e, line.number)?, r)
        }
        None => (
            String::new(),
            line.text.strip_prefix("-> ").ok_or_else(|| ParseError {
                line: line.number,
                why: format!("`{}` is not a transition", line.text),
            })?,
        ),
    };
    // The two guards close the line, so they come off the end first.
    let (rest, native_guard) = match rest.split_once(" native-guard ") {
        Some((r, g)) => (r, undo(g, line.number)?),
        None => (rest, String::new()),
    };
    let (rest, cond) = match rest.split_once(" when ") {
        Some((r, c)) => (r, undo(c, line.number)?),
        None => (rest, String::new()),
    };
    // A transition with no marker is `external`: the page does not write
    // the default (`pseudo`), and the parser records the default for a
    // transition that does not say it, so reading the same value here is
    // what makes the model of a page equal the model of its document.
    let (target, transition_type) = match rest.split_once(" [") {
        Some((t, ty)) => (t, undo(ty.trim_end_matches(']'), line.number)?),
        None => (rest, "external".to_string()),
    };

    // ⚠ A transition's traceability comes first in its body, above the
    // actions. This reader once handed the whole body to the action
    // list, so `req REQ_TRANS_GO` was reported as "not an action"; the
    // fix that followed took every top-level `req ` line, which also
    // took an assignment to a variable called `req`.
    let (traced, actions) = split_traceability(kids)?;

    Ok(crate::model::Transition {
        event,
        target: if target == "(no target)" {
            String::new()
        } else {
            undo(target, line.number)?
        },
        cond,
        transition_type,
        native_guard,
        req: traced.req,
        provenance: traced.provenance,
        unresolved: traced.unresolved,
        actions: parse_action_list(&actions)?,
        ..Default::default()
    })
}

fn parse_scxml_invoke(
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<crate::model::Invoke, ParseError> {
    use crate::model::*;

    let id = line
        .text
        .trim_end_matches(':')
        .strip_prefix("invoke")
        .unwrap_or("")
        .trim();
    // The renderer marks an id the document did not write.
    let (id, id_generated) = match id.strip_suffix("(generated)") {
        Some(written) => (written.trim_end(), true),
        None => (id, false),
    };
    let mut base = InvokeBase {
        invoke_id: undo(id, line.number)?,
        id_generated,
        ..Default::default()
    };
    let mut kind = String::new();
    let mut autoforward = false;
    let mut scxml = ScxmlInvokeInfo::default();
    let mut hybrid = HybridInvokeInfo::default();
    let mut mesh_target: Option<MeshRpcTarget> = None;
    let mut mesh_event = String::new();
    let mut deadline_ms = None;
    let mut unsupported_src = String::new();
    let mut unsupported_content = String::new();
    let mut host_served = false;
    let mut request_schema = String::new();
    let mut result_schema = String::new();
    let mut answer_schema = String::new();
    let mut entry_schema = String::new();
    let mut form_schema = String::new();
    let mut payload_schema = String::new();
    // A call of a seam: the operation it names, the stream it observes and the
    // journal whose entry it is made for.
    let mut operation: Option<(String, String)> = None;
    let mut observes: Option<String> = None;
    let mut made_for: Option<String> = None;

    let mut traced = Traced::default();
    for (k, sub) in group(kids) {
        if read_traceability(k, &sub, &mut traced)? {
            continue;
        }
        let (keyword, value) = match k.text.split_once(' ') {
            Some((a, b)) => (a, b),
            // A clause that opens a block has no value and ends in a
            // colon — `child:` is the one. Split on the space alone and
            // the keyword keeps the colon and matches nothing.
            None => (k.text.trim_end_matches(':'), ""),
        };
        match keyword {
            "id-into" => base.idlocation = undo(value, k.number)?,
            "param" => base.params.push(parse_param(value, &sub, k.number)?),
            "type" => kind = value.to_string(),
            "autoforward" => autoforward = true,
            "src" => {
                scxml.src = undo(value, k.number)?;
                unsupported_src = scxml.src.clone();
            }
            // Both arms carry the attribute; the `type` line decides which
            // one the rebuilt invoke is, so the value goes to each.
            "namelist" => {
                scxml.namelist = undo(value, k.number)?;
                hybrid.namelist = scxml.namelist.clone();
            }
            "finalize" => scxml.finalize_content = undo(value, k.number)?,
            "mesh-target" => scxml.remote_mesh_target = Some(undo(value, k.number)?),
            "mesh-transport" => scxml.remote_mesh_transport = Some(undo(value, k.number)?),
            "srcexpr" => hybrid.srcexpr = undo(value, k.number)?,
            "contentexpr" => hybrid.contentexpr = undo(value, k.number)?,
            // Only a host-run invoke prints an inline body as text; the
            // scxml arm renders its inline child as a `child:` block.
            "content" => unsupported_content = undo(value, k.number)?,
            "request" => request_schema = undo(value, k.number)?,
            "result" => result_schema = undo(value, k.number)?,
            "answer" => answer_schema = undo(value, k.number)?,
            "entry" => entry_schema = undo(value, k.number)?,
            "form" => form_schema = undo(value, k.number)?,
            "payload-record" => payload_schema = undo(value, k.number)?,
            "candidates" => {
                let written = undo(value, k.number)?;
                hybrid.candidates = Vec::new();
                for tok in written.split_whitespace() {
                    // The stem comes from the same derivation the parser
                    // uses, never from the rendered text: it is the
                    // identity a value is matched against, so a model
                    // rebuilt here must name the same document the one
                    // read from XML would.
                    hybrid.candidates.push(
                        crate::model::InvokeCandidate::from_path(tok).ok_or_else(|| {
                            ParseError {
                                line: k.number,
                                why: format!("candidate `{tok}` names no document"),
                            }
                        })?,
                    );
                }
            }
            "target" => {
                let (how, what) = value.split_once(' ').ok_or_else(|| ParseError {
                    line: k.number,
                    why: "a mesh target needs `src` or `srcexpr`".to_string(),
                })?;
                mesh_target = Some(match how {
                    "src" => MeshRpcTarget::Src {
                        src: undo(what, k.number)?,
                    },
                    _ => MeshRpcTarget::SrcExpr {
                        srcexpr: undo(what, k.number)?,
                    },
                });
            }
            "event" => mesh_event = undo(value, k.number)?,
            "deadline" => deadline_ms = value.trim_end_matches("ms").parse().ok(),
            "host-served" => host_served = true,
            "operation" => {
                let written = undo(value, k.number)?;
                let (alias, op) = written.split_once('.').ok_or_else(|| ParseError {
                    line: k.number,
                    why: format!("`{written}` names no operation of a seam as <alias>.<operation>"),
                })?;
                operation = Some((alias.to_string(), op.to_string()));
            }
            "observes" => observes = Some(undo(value, k.number)?),
            "for" => made_for = Some(undo(value, k.number)?),
            "child" => {
                scxml.inline_child = Some(Box::new(parse_statechart(
                    sub.first().ok_or_else(|| ParseError {
                        line: k.number,
                        why: "a child block needs a machine".to_string(),
                    })?,
                    &sub[1..],
                )?));
            }
            other => {
                return Err(ParseError {
                    line: k.number,
                    why: format!("`{other}` is not an invoke clause"),
                })
            }
        }
    }
    base.req = traced.req;
    base.provenance = traced.provenance;
    base.unresolved = traced.unresolved;
    // The stream a call observes is a clause of its operation's call, so one
    // without an operation was written by no renderer.
    if observes.is_some() && operation.is_none() {
        return Err(ParseError {
            line: line.number,
            why: "an `observes` clause names the stream of a call of a seam, and this invoke \
                  names no `operation`"
                .to_string(),
        });
    }
    // So is the journal whose entry a call is made for.
    if made_for.is_some() && operation.is_none() {
        return Err(ParseError {
            line: line.number,
            why: "a `for` clause names the journal whose entry a call of a seam is made for, \
                  and this invoke names no `operation`"
                .to_string(),
        });
    }
    if operation.is_some() && matches!(kind.as_str(), "scxml" | "hybrid" | "mesh-rpc") {
        return Err(ParseError {
            line: line.number,
            why: format!(
                "an `operation` clause names the call of a seam, and this invoke is of type {kind}"
            ),
        });
    }
    let seam_call = operation.map(|(alias, operation)| {
        Box::new(crate::forge::seam_call::SeamCallInvoke {
            alias,
            operation,
            observes,
            made_for,
            ..crate::forge::seam_call::SeamCallInvoke::default()
        })
    });

    Ok(match kind.as_str() {
        "scxml" => {
            scxml.common = InvokeSessionCommon {
                base,
                autoforward,
                ..Default::default()
            };
            Invoke::Scxml(scxml)
        }
        "hybrid" => {
            hybrid.common = InvokeSessionCommon {
                base,
                autoforward,
                ..Default::default()
            };
            Invoke::Hybrid(hybrid)
        }
        "mesh-rpc" => Invoke::MeshRpc(MeshRpcInvokeInfo {
            base,
            target: mesh_target.ok_or_else(|| ParseError {
                line: line.number,
                why: "a mesh-rpc invoke needs a target".to_string(),
            })?,
            mesh_event,
            deadline_ms,
            ..Default::default()
        }),
        // Anything else is the `Unsupported` arm, whose `invoke_type`
        // IS the word the `type` clause carried — the renderer writes
        // the raw type there rather than a keyword of its own.
        other => Invoke::Unsupported(UnsupportedInvokeInfo {
            base,
            invoke_type: other.to_string(),
            src: unsupported_src,
            // The same clauses the other arms read, landing on this arm.
            srcexpr: hybrid.srcexpr,
            namelist: scxml.namelist,
            content: unsupported_content,
            contentexpr: hybrid.contentexpr,
            host_served,
            request_schema,
            result_schema,
            // A page carries no source positions, so a refusal of a model
            // rebuilt from one names no row — as for every page-built node.
            request_schema_at: None,
            result_schema_at: None,
            answer_schema,
            answer_schema_at: None,
            entry_schema,
            entry_schema_at: None,
            form_schema,
            form_schema_at: None,
            payload_schema,
            payload_schema_at: None,
            seam_call,
            // What lowering fills in, and no source to take a spelling from.
            ..UnsupportedInvokeInfo::default()
        }),
    })
}

/// `<name>`, `<name> = <expr>`, `<name> from <loc>`, or `<name>:` with
/// an `expr` / `from` block under it.
///
/// ⚠ The FIRST word after the name selects the clause, and everything
/// after that word is the value, verbatim to the end of the line.
/// Searching the line for a separator instead is what lost four
/// locations: ` from ` does not occur in `first from a`, so the clause
/// was read as absent rather than as a location, and the page said
/// something the reader could not recover. A value that itself
/// contains ` from ` or ` = ` cannot move this boundary, because the
/// boundary is a first word and not a search.
fn parse_param(
    s: &str,
    kids: &[&Line<'_>],
    line: usize,
) -> Result<crate::model::Param, ParseError> {
    let mut p = crate::model::Param::default();
    if let Some(head) = s.strip_suffix(':') {
        p.name = undo(head, line)?;
        for k in kids {
            let (keyword, value) = split_clause(k.text);
            match keyword {
                "expr" => p.expr = undo(value, k.number)?,
                "from" => p.location = undo(value, k.number)?,
                other => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{other}` is not a param clause"),
                    })
                }
            }
        }
        return Ok(p);
    }
    let (name, rest) = match s.split_once(' ') {
        Some((n, r)) => (n, r),
        None => (s, ""),
    };
    p.name = undo(name, line)?;
    if !rest.is_empty() {
        match split_clause(rest) {
            ("=", value) => p.expr = undo(value, line)?,
            ("from", value) => p.location = undo(value, line)?,
            (other, _) => {
                return Err(ParseError {
                    line,
                    why: format!("`{other}` is not a param clause"),
                })
            }
        }
    }
    Ok(p)
}

/// The same grammar for `<donedata>`'s param, whose clauses are
/// optional rather than empty-when-absent.
///
/// ⚠ A bare keyword is the EMPTY value and no clause line is the
/// absent one. `<param name="Var3" location=""/>` is a real document
/// here (W3C test298 points at a location that does not exist, on
/// purpose), so the two may not collapse into each other.
fn parse_donedata_param(
    s: &str,
    kids: &[&Line<'_>],
    line: usize,
) -> Result<crate::model::DoneDataParam, ParseError> {
    let mut p = crate::model::DoneDataParam {
        name: String::new(),
        expr: None,
        location: None,
        source_location: None,
        expr_spelling: None,
        location_spelling: None,
        ..Default::default()
    };
    if let Some(head) = s.strip_suffix(':') {
        p.name = undo(head, line)?;
        for k in kids {
            match split_clause(k.text) {
                ("expr", value) => p.expr = Some(undo(value, k.number)?),
                ("from", value) => p.location = Some(undo(value, k.number)?),
                (other, _) => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{other}` is not a param clause"),
                    })
                }
            }
        }
        return Ok(p);
    }
    let (name, rest) = match s.split_once(' ') {
        Some((n, r)) => (n, r),
        None => (s, ""),
    };
    p.name = undo(name, line)?;
    if !rest.is_empty() {
        match split_clause(rest) {
            ("=", value) => p.expr = Some(undo(value, line)?),
            ("from", value) => p.location = Some(undo(value, line)?),
            (other, _) => {
                return Err(ParseError {
                    line,
                    why: format!("`{other}` is not a param clause"),
                })
            }
        }
    }
    Ok(p)
}

/// A whitespace-separated list of ids, each decoded.
///
/// An id cannot hold whitespace — the renderer refuses a document
/// whose id list would need it — so splitting on whitespace is exact
/// rather than a guess about where an entry ends.
fn undo_each(s: &str, line: usize) -> Result<Vec<String>, ParseError> {
    s.split_whitespace().map(|w| undo(w, line)).collect()
}

/// A keyword-led clause split into its keyword and the rest of the
/// line, verbatim.
///
/// ⚠ Exactly one separator space is removed, never `trim()`. The
/// values on these lines are author text, and a trailing space in one
/// is the author's: `<log label="_event ">` is a real W3C document,
/// and trimming it made the round trip lose a character the page had
/// shown correctly. A bare keyword is the empty value.
fn split_clause(text: &str) -> (&str, &str) {
    match text.split_once(' ') {
        Some((keyword, value)) => (keyword, value),
        None => (text, ""),
    }
}

fn parse_action_list(body: &[&Line<'_>]) -> Result<Vec<crate::model::Action>, ParseError> {
    let mut out: Vec<crate::model::Action> = Vec::new();
    for (line, kids) in group(body) {
        if line.text == "else:" {
            let Some(last) = out.last_mut() else {
                return Err(ParseError {
                    line: line.number,
                    why: "an `else:` with no `if` before it".to_string(),
                });
            };
            last.set_else(parse_action_list(&kids)?);
            continue;
        }
        if let Some(cond) = line.text.strip_prefix("elif ") {
            let Some(last) = out.last_mut() else {
                return Err(ParseError {
                    line: line.number,
                    why: "an `elif` with no `if` before it".to_string(),
                });
            };
            last.push_elseif(
                undo(cond.trim_end_matches(':'), line.number)?,
                parse_action_list(&kids)?,
            );
            continue;
        }
        out.push(parse_scxml_action(line, &kids)?);
    }
    Ok(out)
}

/// One action: its traceability off the front of its block, as the
/// renderer writes it, and the action itself from what remains.
fn parse_scxml_action(
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<crate::model::Action, ParseError> {
    let (traced, kids) = split_traceability(kids)?;
    let mut a = parse_scxml_action_body(line, &kids)?;
    a.req = traced.req;
    a.provenance = traced.provenance;
    a.unresolved = traced.unresolved;
    Ok(a)
}

fn parse_scxml_action_body(
    line: &Line<'_>,
    kids: &[&Line<'_>],
) -> Result<crate::model::Action, ParseError> {
    let t = line.text;
    let mut a = crate::model::Action::default();

    if let Some(rest) = t.strip_prefix("raise ") {
        a.action_type = "raise".to_string();
        a.event = undo(rest, line.number)?;
    } else if let Some(rest) = t.strip_prefix("script ") {
        a.action_type = "script".to_string();
        a.content = undo(rest, line.number)?;
    } else if t == "cancel" || t.starts_with("cancel ") {
        a.action_type = "cancel".to_string();
        let rest = t.strip_prefix("cancel").unwrap_or("");
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        match rest.split_once(" expr ") {
            Some((id, e)) => {
                a.sendid = undo(id, line.number)?;
                a.sendidexpr = undo(e, line.number)?;
            }
            None if rest.starts_with("expr ") => {
                a.sendidexpr = undo(&rest["expr ".len()..], line.number)?
            }
            None => a.sendid = undo(rest, line.number)?,
        }
    } else if t == "log" || t == "log:" || t.starts_with("log ") || t.starts_with("log: ") {
        a.action_type = "log".to_string();
        // ⚠ No splitting and no `trim()`: each form carries at most
        // one value and it runs to the end of the line. Splitting at
        // `": "` read `<log label="…is: " expr="Var1"/>` as a
        // different label and a different expression, and trimming
        // dropped the trailing space of `<log label="_event ">`. Both
        // are real W3C documents and both were author text.
        if let Some(expr) = t.strip_prefix("log: ") {
            a.expr = undo(expr, line.number)?;
        } else if let Some(label) = t.strip_prefix("log ") {
            a.label = undo(label, line.number)?;
        } else if t == "log:" {
            for k in kids {
                match split_clause(k.text) {
                    ("label", v) => a.label = undo(v, k.number)?,
                    ("expr", v) => a.expr = undo(v, k.number)?,
                    (other, _) => {
                        return Err(ParseError {
                            line: k.number,
                            why: format!("`{other}` is not a log clause"),
                        })
                    }
                }
            }
        }
    } else if let Some((target, expr)) = t
        .strip_prefix("append ")
        .and_then(|rest| rest.split_once(" <- "))
        .filter(|(target, _)| !target.is_empty() && !target.contains(' '))
    {
        // A list's target is one identifier, so `append = x` — an
        // assignment to a variable named `append` — is never read as this.
        a.action_type = "sce_append".to_string();
        a.location = undo(target, line.number)?;
        a.expr = undo(expr, line.number)?;
    } else if let Some(target) = t
        .strip_prefix("append ")
        .and_then(|rest| rest.strip_suffix(':'))
        .filter(|target| !target.is_empty() && !target.contains(' '))
    {
        // `append <list>:`, an append that declares what it does when its list
        // is full (docs/adr/0157, D4): the list one place with no space in it,
        // and each of the rest a clause of its own.
        a.action_type = "sce_append".to_string();
        a.location = undo(target, line.number)?;
        for k in kids {
            match split_clause(k.text) {
                ("expr", v) => a.expr = undo(v, k.number)?,
                ("on-full", v) => a.on_full = undo(v, k.number)?,
                ("limit", v) => a.limit = undo(v, k.number)?,
                ("outcome", v) => a.outcome = undo(v, k.number)?,
                (other, _) => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{other}` is not an append clause"),
                    })
                }
            }
        }
    } else if let Some(([text, read, location, refusal], by_codec)) =
        t.strip_prefix("lift ").and_then(|rest| {
            // `lift <text> as <schema> into <location> else <refusal>`, or `by
            // <codec>` in place of `as <schema>` (docs/adr/0163, D12): each part
            // is one name or path with no space in it (docs/adr/0087, section
            // 2.1), so the keywords between them are where they split.
            let (text, rest, by_codec) = match rest.split_once(" as ") {
                Some((text, rest)) => (text, rest, false),
                None => {
                    let (text, rest) = rest.split_once(" by ")?;
                    (text, rest, true)
                }
            };
            let (read, rest) = rest.split_once(" into ")?;
            let (location, refusal) = rest.split_once(" else ")?;
            let parts = [text, read, location, refusal];
            parts
                .iter()
                .all(|part| !part.is_empty() && !part.contains(' '))
                .then_some((parts, by_codec))
        })
    {
        a.action_type = "sce_lift".to_string();
        a.lift_text = undo(text, line.number)?;
        if by_codec {
            a.lift_codec = undo(read, line.number)?;
        } else {
            a.lift_schema = undo(read, line.number)?;
        }
        a.location = undo(location, line.number)?;
        a.lift_refusal = undo(refusal, line.number)?;
    } else if let Some((value, schema, location, refusal)) =
        t.strip_prefix("print ").and_then(|rest| {
            // `print <value> as <schema> into <location> [else <refusal>]`: each
            // part is one name or path with no space in it (docs/adr/0185, D1),
            // so the keywords between them are where they split.
            let (value, rest) = rest.split_once(" as ")?;
            let (schema, rest) = rest.split_once(" into ")?;
            let (location, refusal) = match rest.split_once(" else ") {
                Some((location, refusal)) => (location, Some(refusal)),
                None => (rest, None),
            };
            [value, schema, location]
                .into_iter()
                .chain(refusal)
                .all(|part| !part.is_empty() && !part.contains(' '))
                .then_some((value, schema, location, refusal))
        })
    {
        a.action_type = "sce_print".to_string();
        a.expr = undo(value, line.number)?;
        a.print_schema = undo(schema, line.number)?;
        a.location = undo(location, line.number)?;
        if let Some(refusal) = refusal {
            a.print_refusal = undo(refusal, line.number)?;
        }
    } else if let Some(target) = t
        .strip_prefix("clear ")
        .filter(|target| !target.is_empty() && !target.contains(' '))
    {
        a.action_type = "sce_clear".to_string();
        a.location = undo(target, line.number)?;
    } else if let Some(handle) = t
        .strip_prefix("handle-end ")
        .filter(|handle| !handle.is_empty() && !handle.contains(' '))
    {
        // docs/adr/0111, D3: the variable whose host handle the machine ends.
        a.action_type = "sce_handle_end".to_string();
        a.location = undo(handle, line.number)?;
    } else if let Some(handle) = t
        .strip_prefix("link-close ")
        .filter(|handle| !handle.is_empty() && !handle.contains(' '))
    {
        // docs/adr/0111, D3, as amended 2026-12-14: the handle of the one
        // instance the machine asks closed.
        a.action_type = crate::forge::link_close::ACTION_TYPE.to_string();
        a.location = undo(handle, line.number)?;
    } else if t == "link-close:" {
        // Any other form of the close: each attribute it writes, by its name.
        a.action_type = crate::forge::link_close::ACTION_TYPE.to_string();
        for k in kids {
            match split_clause(k.text) {
                ("link", v) => a.location = undo(v, k.number)?,
                ("every", v) => a.target = undo(v, k.number)?,
                ("armed", v) => a.armed = undo(v, k.number)?,
                (other, _) => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{other}` is not a link-close clause"),
                    })
                }
            }
        }
    } else if let Some((tag, target)) = ["put", "remove"].into_iter().find_map(|word| {
        // `put <map>:` / `remove <map>:`, the map one name with no space in
        // it (docs/adr/0108, D3), so `put = x`, an assignment to a variable
        // named `put`, is never read as this.
        t.strip_prefix(word)
            .and_then(|rest| rest.strip_prefix(' '))
            .and_then(|rest| rest.strip_suffix(':'))
            .filter(|target| !target.is_empty() && !target.contains(' '))
            .map(|target| (word, target))
    }) {
        a.action_type = format!("sce_{tag}");
        a.location = undo(target, line.number)?;
        for k in kids {
            match split_clause(k.text) {
                ("key", v) => a.key = undo(v, k.number)?,
                ("expr", v) => a.expr = undo(v, k.number)?,
                ("outcome", v) => a.outcome = undo(v, k.number)?,
                (other, _) => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{other}` is not a {tag} clause"),
                    })
                }
            }
        }
    } else if let Some((search, graph)) = graph_statement_head(t) {
        a.action_type = search.action_type().to_string();
        a.graph_statement = Some(parse_graph_statement(search, graph, line, kids)?);
    } else if let Some((template, location)) = t.strip_prefix("render ").and_then(|rest| {
        // `render <template> into <location>`: each is one name with no space
        // in it (docs/adr/0087, section 3.1, item 6), so the keyword between
        // them is where they split.
        let (template, location) = rest.split_once(" into ")?;
        [template, location]
            .iter()
            .all(|part| !part.is_empty() && !part.contains(' '))
            .then_some((template, location))
    }) {
        a.action_type = "sce_render".to_string();
        a.render_template = undo(template, line.number)?;
        a.location = undo(location, line.number)?;
        for k in kids {
            // `set <name> = <value>`: the name has no space in it, and the value
            // runs to the end of the line.
            let (name, expr) = k
                .text
                .strip_prefix("set ")
                .and_then(|rest| rest.split_once(" = "))
                .filter(|(name, _)| !name.is_empty() && !name.contains(' '))
                .ok_or_else(|| ParseError {
                    line: k.number,
                    why: format!("`{}` is no `set <name> = <value>` of a render", k.text),
                })?;
            a.render_sets.push(crate::model::RenderSet {
                name: undo(name, k.number)?,
                expr: undo(expr, k.number)?,
                expr_spelling: None,
            });
        }
    } else if let Some(expr) = t.strip_prefix("call: ") {
        // `call: <expr>`: a call of an algorithm that writes a map in place,
        // its value dropped (docs/adr/0108, D6 item 2). A host action's head
        // names its operation, so it never reads `call:`.
        a.action_type = "sce_call".to_string();
        a.expr = undo(expr, line.number)?;
    } else if let Some((location, expr)) = t
        .strip_prefix("call ")
        .and_then(|rest| rest.split_once(" = "))
        .filter(|(location, _)| !location.is_empty() && !location.contains(' '))
    {
        // `call <location> = <expr>`: the same call, its value taken by
        // `location`, one name with no space in it, so a host action's head,
        // `call <name>` with no ` = ` after the name, is never read as this.
        a.action_type = "sce_call".to_string();
        a.location = undo(location, line.number)?;
        a.expr = undo(expr, line.number)?;
    } else if let Some(rest) = t.strip_prefix("call ") {
        a.action_type = "native_action".to_string();
        a.native_action_name = undo(rest.trim_end_matches(':'), line.number)?;
        for (k, sub) in group(kids) {
            if let Some(effect) = k.text.strip_prefix("effect ") {
                a.native_action_effect = undo(effect, k.number)?;
            } else if let Some(release) = k.text.strip_prefix("released-by ") {
                a.native_action_released_by = undo(release, k.number)?;
            } else if let Some(lent) = k.text.strip_prefix("lend ") {
                // An argument that lends the host the slot a byte string lies
                // in (docs/adr/0111, D7).
                let mut param = parse_param(lent, &sub, k.number)?;
                param.lent = true;
                a.params.push(param);
            } else {
                let arg = k.text.strip_prefix("arg ").ok_or_else(|| ParseError {
                    line: k.number,
                    why: format!("`{}` is not a call clause", k.text),
                })?;
                a.params.push(parse_param(arg, &sub, k.number)?);
            }
        }
    } else if t == "assign:" || t.starts_with("assign ") {
        a.action_type = "assign".to_string();
        let rest = t.strip_prefix("assign").unwrap_or("");
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        a.location = undo(rest.trim_end_matches(':'), line.number)?;
        for k in kids {
            let (keyword, value) = k.text.split_once(' ').ok_or_else(|| ParseError {
                line: k.number,
                why: format!("`{}` is not an assign clause", k.text),
            })?;
            match keyword {
                "expr" => a.expr = undo(value, k.number)?,
                "content" => a.content = undo(value, k.number)?,
                other => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{other}` is not an assign clause"),
                    })
                }
            }
        }
    } else if let Some(rest) = t.strip_prefix("if ") {
        // ⚠ Built rather than filled in, because the model owns what an
        // `<if>` is made of. Replacing `a` wholesale is safe HERE and would
        // not be everywhere: the arms are exclusive and nothing stamps this
        // action before the chain or after it -- the function ends at
        // `Ok(a)`. A site that did stamp first would lose the stamp, which
        // is how a top-level `<script>` lost its annotations once already.
        a = crate::model::Action::if_then(
            undo(rest.trim_end_matches(':'), line.number)?,
            parse_action_list(kids)?,
        );
    } else if let Some(rest) = t.strip_prefix("foreach ") {
        a.action_type = "foreach".to_string();
        let (head, array) = rest
            .trim_end_matches(':')
            .rsplit_once(" in ")
            .ok_or_else(|| ParseError {
                line: line.number,
                why: "a foreach needs `in <array>`".to_string(),
            })?;
        a.array = undo(array, line.number)?;
        let head = match head.split_once(" index ") {
            Some((item, index)) => {
                a.index = undo(index, line.number)?;
                item
            }
            None => head,
        };
        // The key a walk over a map binds stands between the item and the
        // index (docs/adr/0108, D5).
        match head.split_once(" key ") {
            Some((item, key)) => {
                a.item = undo(item, line.number)?;
                a.key = undo(key, line.number)?;
            }
            None => a.item = undo(head, line.number)?,
        }
        a.actions = parse_action_list(kids)?;
    // ⚠ `send:` — a block whose event name is absent because the
    // document computed it (`<send eventexpr="Var1"/>`). The renderer
    // has always written that shape and this guard did not admit it,
    // so five W3C documents rendered to a page nobody could read back.
    } else if t == "send" || t == "send:" || t.starts_with("send ") {
        a.action_type = "send".to_string();
        let rest = t.strip_prefix("send").unwrap_or("");
        let rest = rest.strip_prefix(' ').unwrap_or(rest);
        a.event = undo(rest.trim_end_matches(':'), line.number)?;
        for (k, sub) in group(kids) {
            // The value keeps any trailing colon: that is how `param
            // <name>:` tells `parse_param` its clauses are below.
            let (keyword, value) = split_clause(k.text);
            let v = undo(value, k.number)?;
            match keyword {
                "eventexpr" => a.eventexpr = v,
                "to" => a.target = v,
                "to-expr" => a.targetexpr = v,
                "type" => a.send_type = v,
                "type-expr" => a.typeexpr = v,
                "after" => a.delay = v,
                "after-expr" => a.delayexpr = v,
                "id" => a.id = v,
                "id-into" => a.idlocation = v,
                "namelist" => a.namelist = v,
                "content" => a.content = v,
                "content-expr" => a.contentexpr = v,
                "answers" => a.answers = v,
                "origin" => a.observed_origin = v,
                "version" => a.observed_version = v,
                "param" => a.params.push(parse_param(value, &sub, k.number)?),
                other => {
                    return Err(ParseError {
                        line: k.number,
                        why: format!("`{other}` is not a send clause"),
                    })
                }
            }
        }
        // docs/adr/0111, D3: a send of the type of a link is the statement
        // that sends over one, as the parser reads it.
        if a.send_type == crate::forge::link_send::SEND_TYPE {
            a.action_type = crate::forge::link_send::ACTION_TYPE.to_string();
        }
    } else if let Some((location, expr)) = t.split_once(" = ") {
        a.action_type = "assign".to_string();
        a.location = undo(location, line.number)?;
        a.expr = undo(expr, line.number)?;
    } else {
        return Err(ParseError {
            line: line.number,
            why: format!("`{t}` is not an action"),
        });
    }
    Ok(a)
}

/// Serialised comparison of two documents, with the one key the law
/// excludes stripped wherever it appears.
///
/// ⚠ `source_location` is the ONLY exclusion, and it is stripped by key
/// name at every depth rather than by a list of the places it occurs.
/// A hand-kept list of excluded paths is how a real difference gets
/// filed as an expected one.
pub fn ir_for_comparison(doc: &ForgeDocument) -> Result<serde_json::Value, serde_json::Error> {
    let mut v = serde_json::to_value(doc)?;
    strip(&mut v, "source_location");
    Ok(v)
}

fn strip(v: &mut serde_json::Value, key: &str) {
    match v {
        serde_json::Value::Object(map) => {
            map.remove(key);
            for x in map.values_mut() {
                strip(x, key);
            }
        }
        serde_json::Value::Array(items) => {
            for x in items {
                strip(x, key);
            }
        }
        _ => {}
    }
}

/// The kinds [`parse`] reads back today.
///
/// Published so the round-trip gate derives its worklist instead of
/// keeping a second list beside this one — the two would drift, and the
/// drift would look like coverage.
pub const COVERED_KINDS: &[&str] = &[
    "condition",
    "timer",
    "enum",
    "transform",
    "event-schema",
    "lookup",
    "validator",
    "filter",
    "interpolation",
    "bounded-collection",
    "worker",
    "buffer-pool",
    "link",
    "observer",
    "algorithm",
    "procedure",
    "codec",
    "statechart",
];

/// This document's kind name when the reader covers it.
///
/// The name comes from
/// [`ForgeKind::as_attr`](crate::forge::model::ForgeKind::as_attr), not
/// from a `match` here: which kind a document is is one question, and
/// this module used to answer it a second time. Two spellings would let
/// this report a kind the reader does not actually take. What belongs
/// here is only the second half — whether that name is in
/// [`COVERED_KINDS`].
pub fn covered_kind(doc: &ForgeDocument) -> Option<&'static str> {
    let name = doc.kind().as_attr();
    COVERED_KINDS.contains(&name).then_some(name)
}

/// Whether this document is one the reader covers.
pub fn covers(doc: &ForgeDocument) -> bool {
    covered_kind(doc).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A statechart holding a map and a set variable, and a walk over the map
    /// that binds its key: the constructs docs/adr/0108 adds to a page.
    const KEYED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="ordering" datamodel="sce-static" name="keyed_page">
  <datamodel>
    <data id="entries" sce:type="map&lt;uint8, uint8&gt;[4]" sce:direction="out"/>
    <data id="tags" sce:type="set&lt;string[8]&gt;[3]" sce:direction="out"/>
    <data id="order" sce:type="list&lt;uint8&gt;[4]" sce:direction="out"/>
    <data id="lastAt" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="ordering">
    <transition event="put.one" type="internal">
      <sce:put target="entries" key="1" expr="10"/>
    </transition>
    <transition event="walk" type="internal">
      <sce:clear target="order"/>
      <foreach array="entries" item="value" sce:key="key" index="at">
        <sce:append target="order" expr="key"/>
        <assign location="lastAt" expr="at"/>
      </foreach>
    </transition>
  </state>
</scxml>"#;

    /// Each variable of a statechart by id, with its declared type as the
    /// grammar spells it.
    fn types_of(doc: &ForgeDocument) -> Vec<(String, Option<String>)> {
        let ForgeDocument::Statechart(m) = doc else {
            panic!("a statechart reads back as a statechart");
        };
        m.variables
            .iter()
            .map(|v| (v.id.clone(), v.value_type.as_ref().map(ToString::to_string)))
            .collect()
    }

    /// A pool that a driver context moves too says so on its page, and the page
    /// reads back to the same pool (docs/adr/0111 D4). One that says nothing is
    /// the owner's, which the page leaves unwritten.
    #[test]
    fn a_shared_buffer_pool_reads_back_shared() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="buffer-pool" name="tx_pool" version="1.0">
  <sce:slot-count>4</sce:slot-count>
  <sce:slot-size>64</sce:slot-size>
  <sce:section>sram1</sce:section>
  <sce:alignment>16</sce:alignment>
  <sce:cache-policy>none</sce:cache-policy>
  <sce:sharing>shared</sce:sharing>
</scxml>"#;
        let doc = crate::forge::parser::parse_forge(
            xml,
            crate::document_source::DocumentLabel {
                identifier: "tx_pool",
                diagnostic_label: "tx_pool.scxml",
            },
        )
        .expect("the pool parses")
        .expect("a buffer-pool is a forge document");
        let ForgeDocument::BufferPool(pool) = &doc else {
            panic!("a buffer-pool parses as one");
        };
        assert_eq!(pool.sharing, PoolSharing::Shared);
        let page = crate::forge::pseudo::render(&doc).expect("the page renders");
        assert!(page.contains(" sharing shared"), "{page}");
        let back = parse(&page).unwrap_or_else(|e| panic!("{e}\n{page}"));
        assert_eq!(
            ir_for_comparison(&back).ok(),
            ir_for_comparison(&doc).ok(),
            "{page}"
        );

        let owner = xml.replace("  <sce:sharing>shared</sce:sharing>\n", "");
        let doc = crate::forge::parser::parse_forge(
            &owner,
            crate::document_source::DocumentLabel {
                identifier: "tx_pool",
                diagnostic_label: "tx_pool.scxml",
            },
        )
        .expect("the pool parses")
        .expect("a buffer-pool is a forge document");
        let ForgeDocument::BufferPool(pool) = &doc else {
            panic!("a buffer-pool parses as one");
        };
        assert_eq!(pool.sharing, PoolSharing::Owner);
        let page = crate::forge::pseudo::render(&doc).expect("the page renders");
        assert!(!page.contains("sharing"), "{page}");
    }

    /// A statechart whose states take journals (docs/adr/0243, D5): one state
    /// takes one, whose clause stays on its head line, and one takes two,
    /// whose clause moves to a line of its own.
    const TAKING: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="taking" datamodel="sce-static" name="taking_page">
  <state id="taking" sce:takes="tellers">
    <invoke type="http://example.org/host" id="pull"/>
    <transition event="away" target="both"/>
  </state>
  <state id="both" sce:takes="tellers watchers">
    <transition event="back" target="taking"/>
  </state>
</scxml>"#;

    /// The states of a statechart by id, with the journals each takes.
    fn takes_of(doc: &ForgeDocument) -> Vec<(String, Vec<String>)> {
        let ForgeDocument::Statechart(m) = doc else {
            panic!("a statechart reads back as a statechart");
        };
        let mut states: Vec<(String, Vec<String>)> = m
            .states
            .values()
            .map(|s| (s.id.clone(), s.takes.clone()))
            .collect();
        states.sort();
        states
    }

    /// docs/adr/0243, D5: the journals a state takes are a clause of its head,
    /// and the page reads back to the same states taking the same journals.
    /// Turns red if the renderer leaves `sce:takes` off the page, or the
    /// reader takes the clause for none or for another one's.
    #[test]
    fn a_state_that_takes_journals_reads_back_taking_them() {
        let model = crate::parser::SCXMLParser::new()
            .parse_string(TAKING, "taking_page")
            .expect("the document parses");
        let doc = ForgeDocument::Statechart(Box::new(model));
        let page = crate::forge::pseudo::render(&doc).expect("the page renders");
        assert!(
            page.lines()
                .any(|l| l.trim() == "state taking takes tellers:"),
            "{page}"
        );
        assert!(
            page.lines().any(|l| l.trim() == "takes tellers watchers"),
            "{page}"
        );
        let back = parse(&page).unwrap_or_else(|e| panic!("{e}\n{page}"));
        assert_eq!(takes_of(&back), takes_of(&doc), "{page}");
        assert_eq!(
            takes_of(&back),
            [
                (
                    "both".to_string(),
                    vec!["tellers".to_string(), "watchers".to_string()]
                ),
                ("taking".to_string(), vec!["tellers".to_string()]),
            ]
        );
        assert_eq!(
            crate::forge::pseudo::render(&back).expect("the read-back renders"),
            page
        );
    }

    /// The call of a seam an invocation of `TAKING` makes, by its operation
    /// and the observed stream it pulls into, if it reads back as one.
    fn seam_call_of(doc: &ForgeDocument) -> Option<(String, String, Option<String>)> {
        let ForgeDocument::Statechart(m) = doc else {
            panic!("a statechart reads back as a statechart");
        };
        match m.states.get("taking")?.invokes.first()? {
            crate::model::Invoke::Unsupported(info) => info.seam_call.as_deref().map(|call| {
                (
                    call.alias.clone(),
                    call.operation.clone(),
                    call.observes.clone(),
                )
            }),
            _ => None,
        }
    }

    /// docs/adr/0243, D2: the call of a seam's operation that pulls is the
    /// operation `sce:operation` names and the stream `sce:observes` names,
    /// and the page reads back to the same call; a stream with no operation is
    /// a page no renderer wrote. The call is set on the parsed invocation, as
    /// the build reads it, since the seam it imports is a document beside the
    /// statechart's. Turns red if either clause is left off the page or read
    /// back as nothing.
    #[test]
    fn a_call_of_a_seam_that_pulls_reads_back_with_its_stream() {
        let mut model = crate::parser::SCXMLParser::new()
            .parse_string(TAKING, "taking_page")
            .expect("the document parses");
        let Some(crate::model::Invoke::Unsupported(info)) = model
            .states
            .get_mut("taking")
            .and_then(|state| state.invokes.first_mut())
        else {
            panic!("the invocation of a host's type is held as one");
        };
        info.seam_call = Some(Box::new(crate::forge::seam_call::SeamCallInvoke {
            alias: "tracker".to_string(),
            operation: "changes".to_string(),
            observes: Some("tickets".to_string()),
            ..crate::forge::seam_call::SeamCallInvoke::default()
        }));
        let doc = ForgeDocument::Statechart(Box::new(model));
        let page = crate::forge::pseudo::render(&doc).expect("the page renders");
        for line in ["operation tracker.changes", "observes tickets"] {
            assert!(
                page.lines().any(|l| l.trim() == line),
                "{line:?} in\n{page}"
            );
        }
        let back = parse(&page).unwrap_or_else(|e| panic!("{e}\n{page}"));
        assert_eq!(
            seam_call_of(&back),
            Some((
                "tracker".to_string(),
                "changes".to_string(),
                Some("tickets".to_string())
            ))
        );
        assert_eq!(
            crate::forge::pseudo::render(&back).expect("the read-back renders"),
            page
        );
        let unnamed: String = page
            .lines()
            .filter(|l| l.trim() != "operation tracker.changes")
            .map(|l| format!("{l}\n"))
            .collect();
        assert!(parse(&unnamed).is_err(), "{unnamed}");
    }

    /// docs/adr/0243, D6: a call made for the entry of a journal names the
    /// journal on the page (`sce:for`), and the page reads back to the same
    /// call; a journal with no operation is a page no renderer wrote. The call is
    /// set on the parsed invocation, as in the test of the stream. Turns red if
    /// the clause is left off the page or read back as nothing.
    #[test]
    fn a_call_made_for_an_entry_reads_back_with_its_journal() {
        let mut model = crate::parser::SCXMLParser::new()
            .parse_string(TAKING, "taking_page")
            .expect("the document parses");
        let Some(crate::model::Invoke::Unsupported(info)) = model
            .states
            .get_mut("taking")
            .and_then(|state| state.invokes.first_mut())
        else {
            panic!("the invocation of a host's type is held as one");
        };
        info.seam_call = Some(Box::new(crate::forge::seam_call::SeamCallInvoke {
            alias: "tracker".to_string(),
            operation: "create".to_string(),
            made_for: Some("orders".to_string()),
            ..crate::forge::seam_call::SeamCallInvoke::default()
        }));
        let doc = ForgeDocument::Statechart(Box::new(model));
        let page = crate::forge::pseudo::render(&doc).expect("the page renders");
        assert!(
            page.lines().any(|l| l.trim() == "for orders"),
            "the call names its journal in\n{page}"
        );
        let back = parse(&page).unwrap_or_else(|e| panic!("{e}\n{page}"));
        let ForgeDocument::Statechart(read) = &back else {
            panic!("a statechart reads back as a statechart");
        };
        let made_for = read.states["taking"]
            .invokes
            .iter()
            .find_map(|invoke| match invoke {
                crate::model::Invoke::Unsupported(info) => info.seam_call.as_deref(),
                _ => None,
            })
            .and_then(|call| call.made_for.clone());
        assert_eq!(made_for.as_deref(), Some("orders"));
        assert_eq!(
            crate::forge::pseudo::render(&back).expect("the read-back renders"),
            page
        );
        let unnamed: String = page
            .lines()
            .filter(|l| l.trim() != "operation tracker.create")
            .map(|l| format!("{l}\n"))
            .collect();
        assert!(parse(&unnamed).is_err(), "{unnamed}");
    }

    /// docs/adr/0114, D5: the field an event schema marks as the valid time of
    /// an entry says so on its line, and reads back marked. The IR this module
    /// compares leaves the mark out, so the test reads the field. Turns red if
    /// the renderer drops `valid-time from` or the reader drops the mark.
    #[test]
    fn a_valid_time_field_reads_back_marked() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="item_changed" sce:event-name="tracker.item_changed">
  <datamodel>
    <data id="title" sce:type="string[32]" sce:direction="in"/>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>"#;
        let doc = crate::forge::parser::parse_forge(
            xml,
            crate::document_source::DocumentLabel {
                identifier: "item_changed",
                diagnostic_label: "item_changed.scxml",
            },
        )
        .expect("the schema parses")
        .expect("an event schema is a forge document");
        let page = crate::forge::pseudo::render(&doc).expect("the page renders");
        assert!(
            page.lines()
                .any(|l| l.trim() == "in at: int64 valid-time from"),
            "{page}"
        );
        let back = parse(&page).unwrap_or_else(|e| panic!("{e}\n{page}"));
        let ForgeDocument::EventSchema(schema) = &back else {
            panic!("an event schema reads back as one");
        };
        let marked: Vec<(&str, bool)> = schema
            .fields
            .iter()
            .map(|f| (f.id.as_str(), f.valid_time))
            .collect();
        assert_eq!(marked, [("title", false), ("at", true)], "{page}");
    }

    /// A map variable's page reads back to the same type, and so does a set's.
    /// The map's spelling holds a space, and a reader that ended the type at
    /// the first space refused the page; one that read the type as a slot's
    /// refused a map and a set, which no slot holds.
    #[test]
    fn a_map_and_a_set_variable_read_back_as_their_types() {
        let model = crate::parser::SCXMLParser::new()
            .parse_string(KEYED, "keyed_page")
            .expect("the document parses");
        let doc = ForgeDocument::Statechart(Box::new(model));
        let page = crate::forge::pseudo::render(&doc).expect("the page renders");
        let back = parse(&page).unwrap_or_else(|e| panic!("{e}\n{page}"));

        assert_eq!(types_of(&back), types_of(&doc), "{page}");
        assert_eq!(
            types_of(&back)[0],
            (
                "entries".to_string(),
                Some("map<uint8, uint8>[4]".to_string())
            )
        );
        assert_eq!(
            types_of(&back)[1],
            ("tags".to_string(), Some("set<string[8]>[3]".to_string()))
        );
        assert_eq!(
            crate::forge::pseudo::render(&back).expect("the read-back renders"),
            page
        );
    }

    /// An algorithm that puts a generation at a peer's key of the table it is
    /// lent and answers the peer: a value a `<sce:call>` takes by its location.
    const TAKE_COUNT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="take_count" version="1.0">
  <sce:import kind="enum" src="sce:std/collection/put_outcome.scxml" as="PutOutcome"/>
  <sce:signature>
    <sce:param name="resets" type="map&lt;uint32, uint64&gt;[64]" inout="true"/>
    <sce:param name="peer" type="uint32"/>
    <sce:param name="generation" type="uint64"/>
    <sce:return type="uint32"/>
  </sce:signature>
  <sce:body>
    <sce:var name="stored" type="enum:PutOutcome" init="PutOutcome.inserted"/>
    <sce:put target="resets" key="peer" expr="generation" outcome="stored"/>
    <sce:return expr="peer"/>
  </sce:body>
</scxml>"#;

    /// An algorithm that empties the table it is lent and returns nothing: a
    /// `<sce:call>` with no location.
    const EXPIRE_ALL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="expire_all" version="1.0">
  <sce:signature>
    <sce:param name="resets" type="map&lt;uint32, uint64&gt;[64]" inout="true"/>
  </sce:signature>
  <sce:body>
    <sce:clear target="resets"/>
  </sce:body>
</scxml>"#;

    /// A `<sce:call>` with a location and one without (docs/adr/0108, D6 item
    /// 2), each of an imported algorithm that writes the table in place: each
    /// renders as its own line beside a host action's, and reads back as the
    /// statement it was, with the same call and location.
    #[test]
    fn a_call_that_writes_a_map_in_place_reads_back_as_the_same_statement() {
        let document = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="taking" datamodel="sce-static" name="call_page">
  <sce:import kind="algorithm" src="algorithm_take_count.scxml" as="Take"/>
  <sce:import kind="algorithm" src="algorithm_expire_all.scxml" as="Expire"/>
  <datamodel>
    <data id="resets" sce:type="map&lt;uint32, uint64&gt;[4]" sce:direction="out"/>
    <data id="took" sce:type="uint32" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="taking">
    <transition event="take" type="internal">
      <sce:call expr="Take(resets, 7, 1)" location="took"/>
      <sce:call expr="Expire(resets)"/>
    </transition>
  </state>
</scxml>"#;
        let dir = tempfile::tempdir().expect("a scratch directory");
        for (name, text) in [
            ("algorithm_take_count.scxml", TAKE_COUNT),
            ("algorithm_expire_all.scxml", EXPIRE_ALL),
            ("call_page.scxml", document),
        ] {
            std::fs::write(dir.path().join(name), text).expect("write a document");
        }
        let path = dir.path().join("call_page.scxml");
        let model = crate::parser::SCXMLParser::new()
            .parse_file(path.to_str().expect("a utf-8 path"))
            .unwrap_or_else(|e| panic!("the document parses beside its algorithms: {e:?}"));
        let doc = ForgeDocument::Statechart(Box::new(model));
        let page = crate::forge::pseudo::render(&doc).expect("the page renders");
        assert!(
            page.contains("call took = Take(resets, 7, 1)\n"),
            "the call that keeps its value names its location first:\n{page}"
        );
        assert!(
            page.contains("call: Expire(resets)\n"),
            "the call that drops its value is the call alone:\n{page}"
        );
        let back = parse(&page).unwrap_or_else(|e| panic!("{e}\n{page}"));
        let ForgeDocument::Statechart(read) = &back else {
            panic!("a statechart reads back as a statechart");
        };
        let calls: Vec<(&str, &str, &str)> = read.states["taking"].transitions[0]
            .actions
            .iter()
            .map(|a| (a.action_type.as_str(), a.expr.as_str(), a.location.as_str()))
            .collect();
        assert_eq!(
            calls,
            [
                ("sce_call", "Take(resets, 7, 1)", "took"),
                ("sce_call", "Expire(resets)", ""),
            ]
        );
        assert_eq!(
            crate::forge::pseudo::render(&back).expect("the read-back renders"),
            page
        );
    }

    /// The type ends at the first space outside its angle brackets, at any
    /// depth of nesting, and runs to the end of a line that holds no clause
    /// after it.
    #[test]
    fn a_type_ends_at_the_first_space_outside_its_brackets() {
        assert_eq!(
            split_type_word("map<uint8, map<uint16, bool>[2]> capacity 4 direction out"),
            (
                "map<uint8, map<uint16, bool>[2]>",
                "capacity 4 direction out"
            )
        );
        assert_eq!(
            split_type_word("set<string[8]> direction out"),
            ("set<string[8]>", "direction out")
        );
        assert_eq!(split_type_word("uint32"), ("uint32", ""));
        // A member's bracket holds a space after its comma (docs/adr/0164, D3).
        assert_eq!(
            split_type_word("union:Tree[tree_nodes=1, depth 1] max-size 4"),
            ("union:Tree[tree_nodes=1, depth 1]", "max-size 4")
        );
        assert_eq!(
            split_type_word("list<record:Pair[8, depth 2]>[4] = x"),
            ("list<record:Pair[8, depth 2]>[4]", "= x")
        );
    }

    /// An algorithm's head divides its parameters at no comma inside a
    /// member's bracket, and a field's type begins after its two leading
    /// words.
    #[test]
    fn a_member_bracket_divides_no_parameters_and_a_type_follows_its_leading_words() {
        assert_eq!(
            split_top_level_commas("a: record:Node[8, depth 2], b: uint8"),
            vec!["a: record:Node[8, depth 2]", " b: uint8"]
        );
        assert_eq!(
            after_words("  in pair: record:Pair[8, depth 1]", 2),
            "record:Pair[8, depth 1]"
        );
        assert_eq!(after_words("in", 2), "");
    }

    /// A bound written as an expression of bound parameters is spelled with
    /// spaces and parentheses inside its bracket (docs/adr/0192, D1), none of
    /// which divides a line: the scanner every splitter reads passes over
    /// them.
    #[test]
    fn a_bound_expression_divides_no_line() {
        assert_eq!(
            split_type_word("bytes[(4 * $N + 2) / 3] may-fail"),
            ("bytes[(4 * $N + 2) / 3]", "may-fail")
        );
        assert_eq!(
            split_top_level_commas("data: bytes[(2 * $N) / 2], n: uint8"),
            vec!["data: bytes[(2 * $N) / 2]", " n: uint8"]
        );
        assert_eq!(
            split_outside_types("out: string[2 * $N] = x", " = "),
            Some(("out: string[2 * $N]", "x"))
        );
        let head = "f(data: bytes[(4 * $N + 2) / 3]) -> bytes[(4 * $N + 2) / 3]";
        let closes: Vec<usize> = outside_types(head)
            .filter(|&(_, c)| c == ')')
            .map(|(at, _)| at)
            .collect();
        assert_eq!(closes, vec![head.find(") ->").expect("the list closes")]);
        assert_eq!(split_outside_types("uint8", " = "), None);
    }

    /// docs/adr/0162, D1: a decimal's parameters divide no line, wherever its type
    /// stands, and the page of an algorithm that holds one reads back.
    #[test]
    fn a_decimals_parameters_divide_no_line() {
        assert_eq!(
            split_type_word("decimal(9, 2) direction out"),
            ("decimal(9, 2)", "direction out")
        );
        assert_eq!(
            split_type_word("optional<decimal(9, 2)> direction out"),
            ("optional<decimal(9, 2)>", "direction out")
        );
        // A parenthesis after another word is not a type's.
        assert_eq!(
            split_top_level_commas("a: decimal(9, 2), undecimal(b, c)"),
            vec!["a: decimal(9, 2)", " undecimal(b", " c)"]
        );
        let page = "\
algorithm decimal(amount: decimal(9, 2), rate: optional<decimal(5, 4)>) -> decimal(12, 4) may-fail
  var held: decimal(12, 4) = amount
  return held + (rate ?? 0)
";
        let read = parse(page).expect("the page reads");
        assert_eq!(
            crate::forge::pseudo::render(&read).expect("the algorithm renders"),
            page
        );
        let ForgeDocument::Algorithm(read) = read else {
            panic!("the page is an algorithm's");
        };
        let types: Vec<String> = read
            .signature
            .params
            .iter()
            .map(|param| param.sce_type.as_attr())
            .collect();
        assert_eq!(types, ["decimal(9, 2)", "optional<decimal(5, 4)>"]);
        assert!(read.signature.may_fail);
    }

    /// A constant of a decimal is read back as the page writes it.
    #[test]
    fn a_constant_of_a_decimal_reads_back_as_its_type() {
        let page =
            "algorithm fee() -> decimal(9, 2)\n  const RATE: decimal(4, 3) = 0.025\n  return 0\n";
        let ForgeDocument::Algorithm(read) = parse(page).expect("the page reads") else {
            panic!("the page is an algorithm's");
        };
        assert_eq!(
            read.consts[0].sce_type,
            AlgorithmConstType::from_attr("decimal(4, 3)").expect("a type a constant may be of")
        );
        assert_eq!(read.consts[0].init.as_deref(), Some("0.025"));
    }
}
