// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a run is asked with that does not fit its suite (docs/adr/0247, D4;
//! docs/SCE_TEST_PROFILE.md §12.4): the world it is to run in and the values
//! its module parameters are given.
//!
//! Every such thing is refused at once, before any test case runs, so whoever
//! asks mends all of it and asks again. Nothing of it is a verdict: no test
//! case has run.

use std::fmt;

/// Why a feature of a world does not fit the suite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureMisfit {
    /// The suite has no feature of the name.
    Unknown,
    /// The world has the feature and not every feature it requires
    /// (docs/adr/0057).
    RequirementMissing,
}

/// Why the value of a module parameter does not fit the suite.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueMisfit {
    /// A value is given and the suite declares no module parameter of the name.
    Unknown,
    /// A test case that is to run reads the module parameter, no value is given
    /// for it and it has no default.
    Missing,
    /// The value has not the form its type is written in.
    WrongForm,
    /// An integer is outside the range of its type.
    OutOfRange,
    /// A text or a byte string is longer than its type holds.
    TooLong,
    /// The name is of no variant of the enum.
    NoSuchVariant,
}

/// What a refusal is of, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Misfit {
    /// A feature of the world.
    Feature(FeatureMisfit),
    /// A module parameter.
    ModuleParameter(ValueMisfit),
}

impl Misfit {
    /// What the refusal is of, as every report of one names it.
    pub fn subject(self) -> &'static str {
        match self {
            Misfit::Feature(_) => "feature",
            Misfit::ModuleParameter(_) => "module-parameter",
        }
    }

    /// Why, as the word a program reads.
    pub fn reason(self) -> &'static str {
        match self {
            Misfit::Feature(FeatureMisfit::Unknown)
            | Misfit::ModuleParameter(ValueMisfit::Unknown) => "unknown",
            Misfit::Feature(FeatureMisfit::RequirementMissing) => "requirement-missing",
            Misfit::ModuleParameter(ValueMisfit::Missing) => "missing",
            Misfit::ModuleParameter(ValueMisfit::WrongForm) => "wrong-form",
            Misfit::ModuleParameter(ValueMisfit::OutOfRange) => "out-of-range",
            Misfit::ModuleParameter(ValueMisfit::TooLong) => "too-long",
            Misfit::ModuleParameter(ValueMisfit::NoSuchVariant) => "no-such-variant",
        }
    }
}

/// One thing a run is asked with that does not fit its suite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    /// The name of the feature or of the module parameter.
    pub name: String,
    /// What it is, and why it does not fit.
    pub misfit: Misfit,
    /// Words for a person: what the suite or the type takes. They never repeat
    /// a value that was given, which may be a secret.
    pub detail: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {}: {}: {}",
            self.misfit.subject(),
            self.name,
            self.misfit.reason(),
            self.detail
        )
    }
}

/// Everything a run is asked with that does not fit its suite, at least one
/// thing: the features first and then the module parameters, each in the
/// suite's order with what the suite does not declare after them, by name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusals(Vec<Refusal>);

impl Refusals {
    /// The refusals `found`, in their order; none where nothing was found.
    pub(super) fn of(found: Vec<Refusal>) -> Result<(), Refusals> {
        if found.is_empty() {
            Ok(())
        } else {
            Err(Refusals(found))
        }
    }

    /// Each of them, in their order.
    pub fn all(&self) -> &[Refusal] {
        &self.0
    }
}

/// Each refusal on a line of its own.
impl fmt::Display for Refusals {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, refusal) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str("\n")?;
            }
            refusal.fmt(f)?;
        }
        Ok(())
    }
}

impl std::error::Error for Refusals {}
