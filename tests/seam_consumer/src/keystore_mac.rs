// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The body of the standard seam `sce:std/crypto/mac.scxml` this crate gives,
//! an implementation of [`Mac`] over any world. It keeps nothing between two
//! calls: `tag` asks the world whether it tags with the key named, and on
//! `tagged` answers the world's MAC of the message under that key, which is
//! what the operation's postcondition asks; on any other outcome it answers
//! that outcome and no tag.

use crate::generated::mac::{Mac, MacBytes32, MacBytesMacMessage, MacText64, MacWorld};
use crate::generated::mac_outcome::MacOutcome;
use crate::generated::mac_tagged::MacTaggedPayload;
use sce_portable_bytes::Inline;

/// A MAC over the keystore of the world below the seam.
#[derive(Debug, Default)]
pub struct KeystoreMac;

impl<W: MacWorld> Mac<W> for KeystoreMac {
    fn tag(
        &mut self,
        world: &mut W,
        key_id: &MacText64,
        message: &MacBytesMacMessage,
    ) -> MacTaggedPayload<Inline> {
        let outcome = world.key(key_id);
        let tag = if outcome == MacOutcome::Tagged {
            world.hmac(key_id, message)
        } else {
            MacBytes32::new()
        };
        MacTaggedPayload { outcome, tag }
    }
}
