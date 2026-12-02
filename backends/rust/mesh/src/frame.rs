// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The link frame (`sce:std/mesh/link_frame`): one message of a link of version `framed` of the
//! WebSocket and HTTPS bindings (SCE_MESH.md sections 18.2 and 22.2), an envelope and the member of
//! a group the node at the other end forwards it to alone, or none.
//!
//! The frame is written and read by the codec every core generates from the one document; what
//! is here is the rule every reader of it keeps, once: a frame is read only in the version it
//! names, and only when it is the whole message.

use alloc::string::ToString;
use alloc::vec::Vec;

use sce_forge_runtime::codec::{Bounded, CodecError, SceCursor};

use crate::generated::link_frame::LinkFrame;
pub use crate::generated::link_version::LinkVersion;
use crate::link::LinkEvent;

/// What a link frame carries, read from a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unframed<'a> {
    /// The member the envelope is for alone; `None`, every other member of the group.
    pub member: Option<&'a str>,
    /// The envelope's CBOR bytes, as its author wrote them.
    pub envelope: &'a [u8],
}

/// Why bytes are not a link frame, or an envelope cannot be put in one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameError {
    /// The bytes are not one link frame: the codec refused them.
    Codec(CodecError),
    /// A link frame of a version this reader does not read (`bare` has no frames).
    Version(LinkVersion),
    /// Bytes follow the frame: a message is one frame and nothing after it.
    Trailing,
    /// The envelope, or the member's name, is past the frame's bound for it.
    TooLarge,
}

/// `envelope` in a frame of version `framed`, for `member` alone or, when it is `None`, for every
/// other member of the group the link reaches.
pub fn frame(envelope: &[u8], member: Option<&str>) -> Result<Vec<u8>, FrameError> {
    let member = member
        .map(|name| Bounded::try_from(name).map_err(|_| FrameError::TooLarge))
        .transpose()?;
    Ok(LinkFrame {
        version: LinkVersion::Framed,
        envelope: Bounded::try_from(envelope).map_err(|_| FrameError::TooLarge)?,
        member,
    }
    .encode_to_vec())
}

/// The frame `message` is, when it is one whole frame of version `framed`.
pub fn unframe(message: &[u8]) -> Result<Unframed<'_>, FrameError> {
    let mut cursor = SceCursor::new(message);
    let frame = LinkFrame::decode(&mut cursor).map_err(FrameError::Codec)?;
    if cursor.remaining() != 0 {
        return Err(FrameError::Trailing);
    }
    if frame.version != LinkVersion::Framed {
        return Err(FrameError::Version(frame.version));
    }
    Ok(Unframed {
        member: frame.member.map(|member| member.as_str()),
        envelope: frame.envelope.as_slice(),
    })
}

/// The version a path segment names, `/sce-mesh/<version>/` (SCE_MESH.md sections 18.1 and 22.1):
/// the number `sce:std/mesh/link_version` declares for it, in decimal with no sign and no leading
/// zero, so that a version has one spelling. `None` for a version no variant declares.
pub fn version_of(segment: &str) -> Option<LinkVersion> {
    let number: u8 = segment.parse().ok()?;
    if number.to_string() != segment {
        return None;
    }
    LinkVersion::from_underlying(number)
}

/// What `message`, which `peer` sent on a link of `version`, tells the host (SCE_MESH.md sections
/// 18.2 and 22.2): under `framed` the envelope of a link frame, [`LinkEvent::Addressed`] to the
/// member it names or [`LinkEvent::Received`] when it names none; under `bare`, and for bytes that
/// are no frame of `framed`, the message as it is, which the core reports as an envelope that
/// does not decode when it is none (section 16.7 row 4), so that nothing is dropped unseen.
pub fn arrived(peer: &str, version: LinkVersion, message: Vec<u8>) -> LinkEvent {
    if version == LinkVersion::Framed {
        match unframe(&message) {
            Ok(Unframed {
                member: Some(member),
                envelope,
            }) => {
                return LinkEvent::Addressed(
                    peer.to_string(),
                    member.to_string(),
                    envelope.to_vec(),
                )
            }
            Ok(Unframed { envelope, .. }) => {
                return LinkEvent::Received(peer.to_string(), envelope.to_vec())
            }
            Err(_) => {}
        }
    }
    LinkEvent::Received(peer.to_string(), message)
}

/// The envelope `message` carries for its reader: the envelope of a frame, or, for bytes that are
/// no frame, the bytes as they are, which the core reports as an envelope that does not decode
/// (SCE_MESH.md section 16.7 row 4) so that nothing is dropped unseen. A message of a link of
/// version `framed` that the host keeps or hands back (unsent, carried, fenced) is told to the
/// core as the envelope it carries.
pub fn envelope_of(message: &[u8]) -> Vec<u8> {
    match unframe(message) {
        Ok(unframed) => unframed.envelope.to_vec(),
        Err(_) => message.to_vec(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// The bytes of a frame are read back as the envelope and member they were written with, and
    /// a frame for the group names no member. Red if `frame` drops the member or `unframe`
    /// reads another field as it.
    #[test]
    fn a_frame_is_read_back_as_it_was_written() {
        let envelope = [0xa0u8, 0x01, 0x02];
        let to_bob = frame(&envelope, Some("bob")).expect("a frame");
        assert_eq!(
            unframe(&to_bob),
            Ok(Unframed {
                member: Some("bob"),
                envelope: &envelope,
            })
        );
        let to_all = frame(&envelope, None).expect("a frame");
        assert_eq!(
            unframe(&to_all),
            Ok(Unframed {
                member: None,
                envelope: &envelope,
            })
        );
        assert_eq!(envelope_of(&to_bob), envelope.to_vec());
    }

    /// Key 0 says what a message is: a frame of another version is refused, not read, and so is
    /// a frame with bytes after it. Red if `unframe` reads a frame whatever its version, or the
    /// first frame of a message that holds more.
    #[test]
    fn a_frame_of_another_version_or_with_bytes_after_it_is_refused() {
        let bare = LinkFrame {
            version: LinkVersion::Bare,
            envelope: Bounded::try_from(&[0x01u8][..]).expect("within the bound"),
            member: None,
        }
        .encode_to_vec();
        assert_eq!(unframe(&bare), Err(FrameError::Version(LinkVersion::Bare)));

        let mut followed = frame(&[0x01], None).expect("a frame");
        followed.push(0x00);
        assert_eq!(unframe(&followed), Err(FrameError::Trailing));
    }

    /// A message of a `framed` link is told by the member its frame names, and bytes that are no
    /// frame, or a message of a `bare` link, as they are. Red if a frame for one member is told as
    /// one for the group, or a frame's bytes reach the core in place of its envelope.
    #[test]
    fn a_message_is_told_by_the_version_of_its_link() {
        let to_bob = frame(&[1], Some("bob")).unwrap();
        assert_eq!(
            arrived("relay", LinkVersion::Framed, to_bob.clone()),
            LinkEvent::Addressed("relay".into(), "bob".into(), vec![1])
        );
        assert_eq!(
            arrived("relay", LinkVersion::Framed, frame(&[2], None).unwrap()),
            LinkEvent::Received("relay".into(), vec![2])
        );
        assert_eq!(
            arrived("relay", LinkVersion::Framed, vec![0xff]),
            LinkEvent::Received("relay".into(), vec![0xff])
        );
        assert_eq!(
            arrived("relay", LinkVersion::Bare, to_bob.clone()),
            LinkEvent::Received("relay".into(), to_bob)
        );
    }

    /// A path names a version by its one spelling, and only a version the document declares. Red
    /// if a version is read past its number, or one with a leading zero or a sign is taken.
    #[test]
    fn a_path_segment_names_a_version_by_its_one_spelling() {
        assert_eq!(version_of("1"), Some(LinkVersion::Bare));
        assert_eq!(version_of("2"), Some(LinkVersion::Framed));
        for refused in ["0", "3", "02", "+2", "", "two", "256"] {
            assert_eq!(version_of(refused), None, "{refused:?}");
        }
    }

    /// An envelope is no frame: its key 0 is a byte string where a frame's is its version. Red if
    /// the frame's first key held something an envelope's key 0 could be read as.
    #[test]
    fn an_envelope_is_no_frame_and_is_handed_on_as_it_is() {
        use crate::generated::envelope::Envelope;
        use crate::generated::pattern_kind::PatternKind;
        use crate::generated::payload_codec::PayloadCodec;

        let id = [7u8; 16];
        let envelope = Envelope {
            id: (&id).into(),
            source: Bounded::try_from("alice").expect("within the bound"),
            event_type: Bounded::try_from("go").expect("within the bound"),
            pattern: PatternKind::FireForget,
            datacontenttype: PayloadCodec::None,
            ..Envelope::new()
        }
        .encode_to_vec();
        assert!(matches!(unframe(&envelope), Err(FrameError::Codec(_))));
        assert_eq!(envelope_of(&envelope), envelope);
        assert_eq!(envelope_of(&[0xff]), vec![0xff]);
    }
}
