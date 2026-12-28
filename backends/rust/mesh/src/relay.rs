// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The relay of a group: the node that realises a causal group (docs/adr/0085, section 3.2) over a
//! binding whose medium has no topic, the WebSocket binding and the HTTPS binding (SCE_MESH.md
//! sections 18 and 22). Every member dials it by the group's name; it runs no machine and reads
//! nothing of an envelope.
//!
//! It decides where what a member gives it goes, and nothing else, as a state machine that moves
//! nothing: the host gives it each [`LinkEvent`] its links tell, and it hands the envelopes on
//! through the host's [`Transport`], which writes each in the version of the link it goes on. An
//! envelope that names no member (a bare one, or a frame for the group) goes to every other member
//! whose link is up. A frame that names one member goes to that member's link alone
//! (docs/adr/0085, section 3.4): the answer to a causal vector reaches the member whose vector
//! asked, which reads it under the group's name, and no other member. A member whose link is down
//! misses what is sent meanwhile; the causal layers repair it.

use alloc::collections::BTreeSet;
use alloc::string::String;

use crate::endpoint::Transport;
use crate::link::LinkEvent;

/// The members whose links to the relay are up, and the rule that forwards between them.
#[derive(Debug, Default)]
pub struct GroupRelay {
    members: BTreeSet<String>,
}

impl GroupRelay {
    pub fn new() -> Self {
        Self::default()
    }

    /// The members whose links are up, in name order.
    pub fn members(&self) -> impl Iterator<Item = &str> {
        self.members.iter().map(String::as_str)
    }

    /// Take what a link told, and forward what it carries through `transport`. A send the
    /// transport refuses is the loss of a link that closed in between, which the causal layers
    /// repair as they repair one that was down.
    pub fn take<T: Transport>(&mut self, event: LinkEvent, transport: &mut T) {
        match event {
            LinkEvent::Ready(member) => {
                self.members.insert(member);
            }
            LinkEvent::Lost(member, _) => {
                self.members.remove(&member);
            }
            LinkEvent::Received(from, envelope) => {
                for other in self.members.iter().filter(|member| **member != from) {
                    let _ = transport.transmit(other, &envelope);
                }
            }
            // A frame for one member goes over that member's link and no other; one that names
            // its own sender, or a member whose link is not up, goes nowhere.
            LinkEvent::Addressed(from, member, envelope) => {
                if member != from && self.members.contains(&member) {
                    let _ = transport.transmit(&member, &envelope);
                }
            }
            // A link to the relay carries envelopes and readiness; what a binding tells of a
            // peer that keeps what it sends (an interrupted exchange, a restarted mailbox, an
            // answer that does not verify, an acknowledgement, a fence) is the client side's,
            // and an envelope the relay could not write, that was refused, or whose deadline
            // passed, is a loss it does not retry. A subscription to a value is its subscriber's, and a person is their
            // instance's, never a relay's.
            LinkEvent::Unsent(..)
            | LinkEvent::Refused(..)
            | LinkEvent::Expired(..)
            | LinkEvent::Interrupted(..)
            | LinkEvent::Restarted(_)
            | LinkEvent::Unauthenticated(..)
            | LinkEvent::Carried(..)
            | LinkEvent::Fenced(..)
            | LinkEvent::Notified(..)
            | LinkEvent::Unsubscribed(..)
            | LinkEvent::ValuesHeld(..)
            | LinkEvent::Person(..) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Recorder;
    use alloc::string::ToString;
    use alloc::vec;
    use alloc::vec::Vec;

    fn joined(names: &[&str]) -> (GroupRelay, Recorder) {
        let mut relay = GroupRelay::new();
        let mut transport = Recorder::default();
        for name in names {
            relay.take(LinkEvent::Ready(name.to_string()), &mut transport);
        }
        (relay, transport)
    }

    fn sent(transport: &Recorder) -> Vec<(&str, &[u8])> {
        transport
            .sent
            .iter()
            .map(|(peer, bytes)| (peer.as_str(), bytes.as_slice()))
            .collect()
    }

    /// docs/adr/0085, section 3.4: a frame that names one member reaches that member's link and
    /// no other member's, its sender's included. Red if the relay forwards it to the group.
    #[test]
    fn a_frame_for_one_member_reaches_only_that_members_link() {
        let (mut relay, mut transport) = joined(&["alice", "bob", "carol"]);
        relay.take(
            LinkEvent::Addressed("alice".to_string(), "bob".to_string(), vec![7]),
            &mut transport,
        );
        assert_eq!(sent(&transport), [("bob", &[7u8][..])]);
        assert!(transport.sent_to.is_empty(), "the relay names no member on");
    }

    /// docs/adr/0085, section 3.2: an envelope for the group reaches every other member whose link
    /// is up, and not its sender. Red if it goes back to its sender or misses a member.
    #[test]
    fn an_envelope_for_the_group_reaches_every_other_member() {
        let (mut relay, mut transport) = joined(&["alice", "bob", "carol"]);
        relay.take(
            LinkEvent::Received("alice".to_string(), vec![8]),
            &mut transport,
        );
        assert_eq!(
            sent(&transport),
            [("bob", &[8u8][..]), ("carol", &[8u8][..])]
        );
    }

    /// A frame for a member whose link is down, or for its own sender, goes nowhere: the vector
    /// that asked asks again. Red if the relay sends it to the group instead.
    #[test]
    fn a_frame_for_a_member_not_linked_or_for_its_sender_goes_nowhere() {
        let (mut relay, mut transport) = joined(&["alice", "bob", "carol"]);
        relay.take(
            LinkEvent::Lost("bob".to_string(), "closed".to_string()),
            &mut transport,
        );
        relay.take(
            LinkEvent::Addressed("alice".to_string(), "bob".to_string(), vec![9]),
            &mut transport,
        );
        relay.take(
            LinkEvent::Addressed("alice".to_string(), "alice".to_string(), vec![9]),
            &mut transport,
        );
        assert!(transport.sent.is_empty(), "{:?}", transport.sent);
        assert_eq!(relay.members().collect::<Vec<_>>(), ["alice", "carol"]);
    }
}
