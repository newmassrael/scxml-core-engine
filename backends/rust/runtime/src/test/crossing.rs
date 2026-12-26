// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What crosses the system adapter, and the codec door a configuration reads
//! the octets of a codec type through (docs/adr/0102, section 2.2;
//! docs/SCE_TEST_PROFILE.md §12.2).
//!
//! As TRI places it (ES 201 873-5, `triSend` and `triEnqueueMsg`), a message
//! of a codec type crosses the system adapter encoded, in both directions: the
//! adapter hands the run the octets an input arrived as, and the run hands the
//! adapter the octets a send encodes to. A message of an event schema has no
//! codec of SCE's and crosses as its value. The run decodes and encodes with
//! the codec door of the test case's configuration ([`Codecs`]), generated
//! from the codec documents the configuration's system ports carry, the
//! codecs' own generated decode and encode, so a codec is written once.

use super::port::Message;

/// One message across the system adapter: the value of a message of an event
/// schema, or the octets of a message of a codec type, named by its type.
#[derive(Clone, Debug)]
pub enum Crossing {
    /// A message of an event schema, as its value. A value of a codec type
    /// handed by an adapter is encoded and then decoded by the run, at the
    /// instant it is due (docs/adr/0102, section 2.2).
    Value(Message),
    /// A message of a codec type, as the octets it is on the wire.
    Octets {
        /// The name of the codec type, as the test log names it.
        type_name: String,
        /// The octets.
        octets: Vec<u8>,
    },
}

impl Crossing {
    /// The name of the message's type, as the test log names it.
    pub fn type_name(&self) -> &str {
        match self {
            Crossing::Value(message) => message.type_name(),
            Crossing::Octets { type_name, .. } => type_name,
        }
    }
}

/// Why a codec refused octets or a value. A value it refuses is a codec failure,
/// which the run ends with `error` (docs/adr/0102, section 2.3); the octets of
/// an input it refuses are a message of the port that no template matches
/// ([`super::UnreadableOctets`]; amendment of 2026-12-26).
pub type CodecRefusal = String;

/// The decode of a codec type: the message the octets of the type it is
/// asked for decode to, every octet of them taken; `None` where the type is
/// no codec type of the configuration.
pub type Decode = fn(&str, &[u8]) -> Option<Result<Message, CodecRefusal>>;

/// The encode of a codec type: the octets `message` encodes to; `None` where
/// its type is no codec type of the configuration.
pub type Encode = fn(&Message) -> Option<Result<Vec<u8>, CodecRefusal>>;

/// The codec door of a configuration (docs/adr/0102, section 2.2): for each
/// codec type its system ports carry, the decode of its octets into the
/// message the run delivers and the encode of a message into its octets.
/// Generated as `CODECS` in the configuration's unit.
#[derive(Clone, Copy)]
pub struct Codecs {
    /// The decode of each codec type.
    pub decode: Decode,
    /// The encode of each codec type.
    pub encode: Encode,
}

impl std::fmt::Debug for Codecs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Codecs")
    }
}

/// The decode of a configuration whose system ports carry no codec type.
fn no_decode(_type_name: &str, _octets: &[u8]) -> Option<Result<Message, CodecRefusal>> {
    None
}

/// The encode of a configuration whose system ports carry no codec type.
fn no_encode(_message: &Message) -> Option<Result<Vec<u8>, CodecRefusal>> {
    None
}

impl Codecs {
    /// The door of a configuration whose system ports carry no codec type:
    /// every message crosses as its value.
    pub const NONE: Codecs = Codecs {
        decode: no_decode,
        encode: no_encode,
    };
}

impl Default for Codecs {
    fn default() -> Self {
        Codecs::NONE
    }
}
