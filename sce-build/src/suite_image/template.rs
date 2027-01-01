// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The test templates of a suite image (docs/adr/0242, D3): for each one its
//! type, its formal parameters, its matcher as a tree of the tests
//! docs/SCE_TEST_PROFILE.md §6.1 names, and, for a specific template, the
//! value it sends. The tree is what the shared walk of the matchers decides
//! (`forge::generator::test_template_walk`), so the image and the printed units
//! make the same tests.

use crate::forge::expr::program_tree::Instr;

/// One template.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageTemplate {
    /// The name its unit is named by, which a send and a receive name.
    pub name: String,
    /// The type it matches, by its number in the image's types.
    pub ty: u32,
    /// The formal parameters, each its name and type.
    pub parameters: Vec<(String, u32)>,
    pub matcher: Matcher,
    /// The value it sends, for a specific template.
    pub value: Option<Instr>,
}

/// The comparison a matcher makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Comparison {
    Equal,
    AtLeast,
    AtMost,
}

/// The tests a matcher makes. An instruction reads the matched value through
/// [`Instr::Subject`] and a parameter through [`Instr::Parameter`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Matcher {
    /// Every value matches.
    True,
    Compare {
        at: Instr,
        comparison: Comparison,
        with: Instr,
    },
    /// The count of the value at `at` compared with `count`: the characters of a
    /// text where `characters`, else the octets or the elements.
    Count {
        at: Instr,
        comparison: Comparison,
        count: u32,
        characters: bool,
    },
    /// The template `unit` matches the value at `at`, given the parameters.
    Template {
        unit: String,
        at: Instr,
        args: Vec<Instr>,
    },
    /// The optional value at `at` is absent.
    Absent(Instr),
    /// The optional value at `at` is present and the tests hold of it.
    Present(Instr, Box<Matcher>),
    /// The optional value at `at` is absent, or the tests hold of it.
    AbsentOr(Instr, Box<Matcher>),
    /// The union at `at` is in the case `variant`, whose record holds the tests.
    Case {
        at: Instr,
        variant: String,
        record: Option<Box<Matcher>>,
    },
    All(Vec<Matcher>),
    Any(Vec<Matcher>),
    Not(Box<Matcher>),
}

impl Matcher {
    /// The templates these tests name.
    pub fn templates<'a>(&'a self, into: &mut Vec<&'a str>) {
        match self {
            Self::True | Self::Compare { .. } | Self::Count { .. } | Self::Absent(_) => {}
            Self::Template { unit, .. } => into.push(unit),
            Self::Present(_, then) | Self::AbsentOr(_, then) | Self::Not(then) => {
                then.templates(into)
            }
            Self::Case { record, .. } => {
                if let Some(then) = record {
                    then.templates(into);
                }
            }
            Self::All(parts) | Self::Any(parts) => {
                parts.iter().for_each(|part| part.templates(into))
            }
        }
    }
}
