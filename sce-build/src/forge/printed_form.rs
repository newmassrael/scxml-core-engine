// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a document that imports a codec reads of the form the codec is printed in
//! from its plan (docs/adr/0081, step 4): the parts its value is made of, and how
//! each is read and made again.

use crate::forge::encode_plan::Value;

/// What a reader in another document knows of a codec a backend prints from
/// its plan: the parts its constructor takes and the numbers its encode
/// derives. Held by an import of the codec ([`crate::forge::import_context::ImportContext::printed`])
/// and by the element of a collection an import carries
/// ([`crate::forge::import_context::CollectionElement::go`]), which an algorithm walks.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PrintedCodec {
    /// What the constructor takes, in its order.
    pub parts: Vec<PrintedPart>,
    /// Each number the encode derives into a field, each field once.
    pub numbers: Vec<DerivedNumber>,
}

/// One thing a printed value's constructor takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrintedPart {
    /// An element the value presents by an accessor of its own.
    Element {
        /// The field id.
        id: String,
        /// The accessor's name, as the backend spells it.
        accessor: String,
        /// How a value of it is made of what an expression gives.
        made: PrintedMade,
    },
    /// A group of elements one gate decides, or the arm of the variant: the
    /// value presents it whole by the accessor `accessor`, and no member of it
    /// is an element of its own.
    Whole {
        /// The accessor's name, as the backend spells it.
        accessor: String,
    },
}

/// How a printed value's element is made of what an expression gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintedMade {
    /// Handed as the expression gives it: an integer, a flag set or an enum,
    /// or the optional type of one.
    AsGiven,
    /// A byte string, or a text where `text`, made of what the expression
    /// gives by the constructor of the bounded type the accessor presents it
    /// as, which refuses one past its bound or a text that is not UTF-8; and
    /// where `optional`, a gate decides it and the accessor presents the
    /// optional type of that bounded type.
    Bounded { text: bool, optional: bool },
    /// A body or a list, which no expression gives: `why` says what it is.
    Unmade { why: &'static str },
}

/// A number the encode of a printed codec derives into a field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedNumber {
    /// The field id.
    pub id: String,
    /// The function (C++) or the method (Go) that answers it as the frame
    /// carries it, read off a value of the codec.
    pub by: String,
    /// Whether a reader that holds a value, and nothing the encode is handed
    /// beside it, is answered it: a number whose measures a source does not
    /// say all of, as the length of a body handed an input of the encode's,
    /// is answered to no reader.
    pub answered: bool,
}

/// How a reader reads a field of a printed value
/// ([`PrintedCodec::reading`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading<'p> {
    /// A number the encode derives, by what answers it.
    Number(&'p str),
    /// An element, by its accessor, made as `made` says.
    Element {
        accessor: &'p str,
        made: PrintedMade,
    },
}

/// A rebuild of a printed codec's value with one element assigned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrintedRebuild {
    /// The call of the constructor.
    pub value: String,
    /// For a byte string or a text, the call that makes the bounded value of
    /// what is assigned, which can fail and which `value` reads through the
    /// backend's local of it, and the value assigned, which the backend holds
    /// in a local of its own first and which the call reads there; `None`
    /// where the element is handed as the expression gives it.
    pub made: Option<(String, String)>,
}

impl PrintedMade {
    /// How an element that holds `value` is made, `optional` where a gate
    /// decides it.
    pub fn of(value: &Value<'_>, optional: bool) -> Self {
        match value {
            Value::Bytes(_) => PrintedMade::Bounded {
                text: false,
                optional,
            },
            Value::Text(_) => PrintedMade::Bounded {
                text: true,
                optional,
            },
            Value::Body { .. } => PrintedMade::Unmade {
                why: "the body of a codec it holds",
            },
            Value::List { .. } => PrintedMade::Unmade {
                why: "a list of the entries of a codec it holds",
            },
            Value::Scalar(_) => PrintedMade::AsGiven,
        }
    }
}

impl PrintedCodec {
    /// Whether a reader may name the field `id` of a value of the codec: a
    /// number the encode derives that a reader holding the value is answered,
    /// or an element the value presents by an accessor of its own. A member of
    /// a group, which the value presents whole, is not, nor is a number no
    /// reader is answered.
    pub fn reads(&self, id: &str) -> bool {
        self.reading(id).is_some()
    }

    /// How a reader reads the field `id`, or `None` where it may not name it
    /// ([`PrintedCodec::reads`]). A number the encode derives is read by what
    /// answers it, since the value holds no field for it (docs/adr/0081 §3),
    /// and a length the value states while its content is absent as the
    /// number the frame carries, which that answers too.
    pub fn reading(&self, id: &str) -> Option<Reading<'_>> {
        if let Some(number) = self.numbers.iter().find(|number| number.id == id) {
            return number
                .answered
                .then_some(Reading::Number(number.by.as_str()));
        }
        self.element(id)
            .map(|(accessor, made)| Reading::Element { accessor, made })
    }

    /// The accessor of the element the value presents as `id`, and how it is
    /// made; `None` where it presents no such element of its own.
    pub fn element(&self, id: &str) -> Option<(&str, PrintedMade)> {
        self.parts.iter().find_map(|part| match part {
            PrintedPart::Element {
                id: element,
                accessor,
                made,
            } if element == id => Some((accessor.as_str(), *made)),
            _ => None,
        })
    }

    /// The rebuild of the value `held`, made by `constructor`, with the
    /// element `element` assigned `value` and everything else the constructor
    /// takes read by its accessor, in the constructor's order: a group and
    /// the arm of the variant whole. An element handed as the expression gives
    /// it is the argument `value`; a byte string or a text is made into its
    /// bounded value first, by the call `bounded` spells for its accessor,
    /// whether it is a text and whether a gate decides it, answered with the
    /// argument the constructor reads the made value by.
    ///
    /// Refused, with why, where the value presents no `element` of its own: a
    /// number the encode derives, which no value holds, a member of a group,
    /// and a body or a list, which no expression gives.
    pub fn rebuilt_by(
        &self,
        held: &str,
        constructor: &str,
        element: &str,
        value: &str,
        bounded: impl Fn(&str, bool, bool) -> (String, String),
    ) -> Result<PrintedRebuild, String> {
        let Some((accessor, made)) = self.element(element) else {
            return Err(if self.numbers.iter().any(|number| number.id == element) {
                format!(
                    "the encode derives `{element}` from what it measures (docs/adr/0081 §3), \
                         so its value holds no `{element}` to assign"
                )
            } else {
                format!(
                    "`{element}` is a member of a group the value presents whole, so it is \
                         not assigned alone"
                )
            });
        };
        let (made, assigned) = match made {
            PrintedMade::AsGiven => (None, value.to_string()),
            PrintedMade::Bounded { text, optional } => {
                let (call, assigned) = bounded(accessor, text, optional);
                (Some((call, value.to_string())), assigned)
            }
            PrintedMade::Unmade { why } => {
                return Err(format!(
                    "`{element}` is {why}, which the value is made of whole and no expression \
                     gives"
                ))
            }
        };
        let arguments: Vec<String> = self
            .parts
            .iter()
            .map(|part| match part {
                PrintedPart::Element { id, .. } if id == element => assigned.clone(),
                PrintedPart::Element { accessor, .. } | PrintedPart::Whole { accessor } => {
                    format!("{held}.{accessor}()")
                }
            })
            .collect();
        Ok(PrintedRebuild {
            value: format!("{constructor}({})", arguments.join(", ")),
            made,
        })
    }
}
