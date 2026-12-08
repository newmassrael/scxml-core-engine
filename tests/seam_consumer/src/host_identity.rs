// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the standard seam `sce:std/auth/identity.scxml` this crate
//! gives (docs/adr/0212), an implementation of [`Identity`] over any world. It
//! keeps nothing between two calls and decides nothing: every branch it takes
//! is on what a call of the world answered.
//!
//! `begin` asks the world whether a flow may be opened for the lifetime it
//! was given, and on `begun` opens one for that lifetime and asks where to
//! send the person; on any other outcome it answers that outcome, no address
//! and no flow id.
//!
//! `finish` has the world claim the flow, which spends it, and only then
//! verify the provider's answer; it reads the claims from the world only when
//! the answer was verified, and on any refusal answers that refusal and no
//! claim. The order is the one the world's contract requires: `verify` of a
//! flow that was not claimed, or a claim read of a token that was refused,
//! breaks a precondition of the world.

use crate::generated::identity::{
    Identity, IdentityText1024, IdentityText2048, IdentityText254, IdentityText256, IdentityText64,
    IdentityText8192, IdentityTextIdentityCallback, IdentityWorld,
};
use crate::generated::identity_begin_outcome::IdentityBeginOutcome;
use crate::generated::identity_begun::IdentityBegunPayload;
use crate::generated::identity_finish_outcome::IdentityFinishOutcome;
use crate::generated::identity_finished::IdentityFinishedPayload;
use sce_portable_bytes::Inline;

/// A sign-in over the flow store, the provider and the clock of the world
/// below the seam.
#[derive(Debug, Default)]
pub struct HostIdentity;

impl<W: IdentityWorld> Identity<W> for HostIdentity {
    fn begin(
        &mut self,
        world: &mut W,
        provider: &IdentityText64,
        redirect: &IdentityText2048,
        lifetime_s: u32,
    ) -> IdentityBegunPayload<Inline> {
        let outcome = world.may_begin(provider, redirect, lifetime_s);
        if outcome != IdentityBeginOutcome::Begun {
            return IdentityBegunPayload {
                outcome,
                address: IdentityText8192::new(),
                flow_id: IdentityText64::new(),
            };
        }
        let flow_id = world.open(provider, redirect, lifetime_s);
        let address = world.address(&flow_id);
        IdentityBegunPayload {
            outcome,
            address,
            flow_id,
        }
    }

    fn finish(
        &mut self,
        world: &mut W,
        flow_id: &IdentityText64,
        callback: &IdentityTextIdentityCallback,
    ) -> IdentityFinishedPayload<Inline> {
        let claimed = world.claim(flow_id, callback);
        let outcome = if claimed == IdentityFinishOutcome::Verified {
            world.verify(flow_id, callback)
        } else {
            claimed
        };
        if outcome != IdentityFinishOutcome::Verified {
            return IdentityFinishedPayload {
                outcome,
                issuer: IdentityText1024::new(),
                subject: IdentityText256::new(),
                email: IdentityText254::new(),
                email_verified: false,
                name: IdentityText256::new(),
                issued_ms: 0,
                multi_factor: false,
            };
        }
        IdentityFinishedPayload {
            outcome,
            issuer: world.issuer(flow_id),
            subject: world.subject(flow_id),
            email: world.email(flow_id),
            email_verified: world.email_verified(flow_id),
            name: world.display_name(flow_id),
            issued_ms: world.issued_ms(flow_id),
            multi_factor: world.multi_factor(flow_id),
        }
    }
}
