// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Whom an envelope quotes (docs/adr/0194, the amendment of 2026-12-27, A1; docs/adr/0116, D4).
//!
//! A gate judges the credential of a caller its server never meets, and asks the server for the
//! caller: "the gate quoting the user" (Lampson, Abadi, Burrows and Wobber, 1992). The request stays
//! the gate's, and names beside it whom it is for, in keys 23 and 24 of the envelope (SCE_MESH.md
//! section 13).
//!
//! * **It is taken for a read alone**, one deploy.yaml's `readable:` lists with `viewer: quoted`,
//!   from the machines its `by:` names ([`crate::peers::ReadAs::Quoted`]). Any other envelope that
//!   quotes is refused where it arrives, by a pool as by a router: a receiver that read it without
//!   the quote would do for the gate what the gate asked for another.
//! * **It is the host's to state**, for one request at a time ([`crate::endpoint::Quoter`]): a
//!   document quotes nobody.

use alloc::string::{String, ToString};

use crate::generated::envelope::Envelope;

/// The transport a quote is asked over: the one whose requests carry the signature of the instance
/// that sends them (SCE_MESH.md section 22.9).
pub(crate) const QUOTING_TRANSPORT: &str = "https";

/// Whom a machine asks for, having judged them itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Quoted {
    /// The principal `subject`, as the `issuer` that vouches for it names it: a subject is one
    /// principal within its issuer alone (OpenID Connect Core 1.0, section 2).
    Principal { issuer: String, subject: String },
    /// The one principal of the kind `kind`, which the deployment writes `single`: nobody vouches
    /// for it, and the machine that quotes states it, as it does of a caller that brought no
    /// credential.
    Single { kind: String },
}

impl Quoted {
    /// Whom `envelope` quotes; `None` where it quotes nobody, or names an issuer and no subject of
    /// it, which is nobody.
    pub(crate) fn of(envelope: &Envelope<'_>) -> Option<Self> {
        let subject = envelope.quoted_subject?.to_string();
        Some(match envelope.quoted_issuer {
            Some(issuer) => Self::Principal {
                issuer: issuer.to_string(),
                subject,
            },
            None => Self::Single { kind: subject },
        })
    }

    /// The subject and the issuer an envelope that quotes it carries.
    pub(crate) fn entries(&self) -> (&str, Option<&str>) {
        match self {
            Self::Principal { issuer, subject } => (subject, Some(issuer)),
            Self::Single { kind } => (kind, None),
        }
    }
}

/// Whether `envelope` carries a quote, whomever it names.
pub(crate) fn quotes(envelope: &Envelope<'_>) -> bool {
    envelope.quoted_subject.is_some() || envelope.quoted_issuer.is_some()
}
