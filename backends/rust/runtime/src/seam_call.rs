// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A call of a seam operation that waits (docs/adr/0243, D1): an operation
//! declared `<sce:operation waits="true">` ends off the engine's thread.
//!
//! The machine's start site checks the call's preconditions and starts a
//! host-run invocation of the type [`SEAM_INVOKE_TYPE`], which the engine
//! serves for its own session ([`Engine::serve_seam_calls`]): each start is
//! handed, as a [`SeamCall`], to a [`SeamCallRunner`] the host keeps, which
//! runs the body where it chooses, never on the engine's thread, and delivers
//! what it answered through the engine's inbox (docs/adr/0084), as a host-run
//! invocation's ending is. So the call is a running invocation of the saved
//! state, a restore starts it again with `restarted` set under the identity it
//! had ([`seam_call_identity`]), a cancel tells the runner, and an ending that
//! arrives after the start it names ended is refused by the token check.
//!
//! The operation's `<sce:returns within>` is the invocation's deadline on the
//! engine's clock: a call not completed by then ends with `error.seam.timeout`
//! and is cancelled. A breach of a clause the call checks after its body ran
//! ends it with `error.seam.contract`, in place of `done.invoke.<id>`.
//!
//! [`SEAM_INVOKE_TYPE`]: crate::host_processor::SEAM_INVOKE_TYPE
//! [`Engine::serve_seam_calls`]: crate::Engine::serve_seam_calls

use sce_forge_runtime::cbor;
use sce_forge_runtime::codec::SceSink;

use crate::host_processor::{HostInvokeCancel, HostInvokeRequest};

/// What the body of a call that waits answered, carried into the machine as
/// the ending of its invocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeamCallOutcome {
    /// The operation answered: the JSON of the call's completion record, the
    /// `_event.data` of `done.invoke.<id>`.
    Done(String),
    /// A clause of the operation's contract the call checks did not hold of
    /// it: the JSON of the breach (`SeamBreach::data`), the `_event.data` of
    /// `error.seam.contract`.
    Broke(String),
}

/// The body of the calls of one `<invoke type="sce:seam">` that waits, as the
/// generated machine writes it over `S`, the host's `<Machine>Seams`: it reads
/// the call's arguments from the request it was started with, hands the seam's
/// checked caller the call's identity and the arguments, and answers what the
/// caller answered.
pub type SeamCallBody<S> = fn(&mut S, &HostInvokeRequest, &[u8]) -> SeamCallOutcome;

/// The generated machine's table of the bodies of its calls that wait, by the
/// id of the `<invoke>` that makes each; `None` for an id of no such call.
pub type SeamCallBodies<S> = fn(&str) -> Option<SeamCallBody<S>>;

/// A call of a seam that waits, as the machine's document declares it: what
/// the engine names a call that ran past its deadline by
/// (`StatePolicy::waiting_seam_call`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WaitingSeamCall {
    /// The name of the seam's document.
    pub seam: &'static str,
    /// The operation called.
    pub operation: &'static str,
    /// The operation's `<sce:returns within>` in microseconds, the call's
    /// deadline on the engine's clock; `None` for an operation that declares
    /// none, whose call has no deadline.
    pub within_us: Option<u64>,
}

/// What runs the calls of seams that wait, kept by the host: a task of the
/// host's executor, a thread, or a test's script. Never the engine's thread,
/// which a call that waits must not hold (docs/adr/0243, D1).
///
/// Called on the engine's thread, while the engine starts or cancels the
/// invocation, so neither method runs the call itself: `start` hands it on,
/// and the runner runs it later with [`SeamCall::run`], or in two parts with
/// [`SeamCall::perform`] and [`SeamCallMade::deliver`].
pub trait SeamCallRunner: Send {
    /// Run `call`, which the machine has just started, or a restore has
    /// started again ([`SeamCall::restarted`]).
    fn start(&mut self, call: SeamCall);

    /// The start `cancel` names ended before its call completed: its state
    /// exited, or its deadline passed. A runner that can stop the call stops
    /// it; what the call delivers afterwards is refused by the engine, so one
    /// that cannot stop it may let it run out.
    fn cancel(&mut self, cancel: HostInvokeCancel);
}

/// The work of a call: its body over the host's seams.
type Work = Box<dyn FnOnce() -> SeamCallOutcome + Send>;

/// The delivery of what a call answered to the engine's inbox: whether the
/// inbox took it.
type Delivery = Box<dyn FnOnce(SeamCallOutcome) -> bool + Send>;

/// One start of a call of a seam that waits, handed to the host's
/// [`SeamCallRunner`].
pub struct SeamCall {
    invoke_id: String,
    token: u64,
    restarted: bool,
    identity: Vec<u8>,
    work: Work,
    delivery: Delivery,
}

impl SeamCall {
    /// A start of the call made at `<invoke id="invoke_id">`, its token
    /// `token`, under `identity`, whose body is `work` and whose answer is
    /// handed to `delivery`.
    pub(crate) fn new(
        invoke_id: String,
        token: u64,
        restarted: bool,
        identity: Vec<u8>,
        work: Work,
        delivery: Delivery,
    ) -> Self {
        Self {
            invoke_id,
            token,
            restarted,
            identity,
            work,
            delivery,
        }
    }

    /// The id of the `<invoke>` that makes the call.
    pub fn invoke_id(&self) -> &str {
        &self.invoke_id
    }

    /// The token of this start, which a [`HostInvokeCancel`] for it carries.
    pub fn token(&self) -> u64 {
        self.token
    }

    /// Whether a restore started this call again, the call a saved machine was
    /// running, and not the machine's own start.
    pub fn restarted(&self) -> bool {
        self.restarted
    }

    /// The call's identity ([`seam_call_identity`]): the same for a start and
    /// the start a restore makes of it again, and the world's handle of the
    /// call is made of it.
    pub fn identity(&self) -> &[u8] {
        &self.identity
    }

    /// Run the call's body, and hold what it answered until it is delivered.
    pub fn perform(self) -> SeamCallMade {
        SeamCallMade {
            outcome: (self.work)(),
            delivery: self.delivery,
        }
    }

    /// Run the call's body and deliver what it answered: whether the engine's
    /// inbox took it, which it does not once the engine is gone.
    pub fn run(self) -> bool {
        self.perform().deliver()
    }
}

impl core::fmt::Debug for SeamCall {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SeamCall")
            .field("invoke_id", &self.invoke_id)
            .field("token", &self.token)
            .field("restarted", &self.restarted)
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}

/// A call whose body has run, holding what it answered until it is delivered.
pub struct SeamCallMade {
    outcome: SeamCallOutcome,
    delivery: Delivery,
}

impl SeamCallMade {
    /// What the body answered.
    pub fn outcome(&self) -> &SeamCallOutcome {
        &self.outcome
    }

    /// Post what the body answered to the engine's inbox, as the ending of the
    /// start that made the call: whether the inbox took it. The engine applies
    /// it at its next boundary, and refuses it there when that start has ended
    /// since (a cancel, a deadline, a restore that started the call again).
    pub fn deliver(self) -> bool {
        (self.delivery)(self.outcome)
    }
}

impl core::fmt::Debug for SeamCallMade {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SeamCallMade")
            .field("outcome", &self.outcome)
            .finish_non_exhaustive()
    }
}

/// The identity of the call `request` starts: the deterministic CBOR array
/// `[session id, invoke id, start]` (docs/adr/0243, D1, after ADR 0150 D6),
/// which a restore keeps, since it starts the call again in the same session
/// under the start number it had (docs/adr/0107, D4). A start the document
/// makes after the call ended takes the next number, so a new identity.
pub fn seam_call_identity(request: &HostInvokeRequest) -> Vec<u8> {
    let mut sink = Identity(Vec::new());
    let written = cbor::write_array_head(&mut sink, 3)
        .and_then(|()| cbor::write_text(&mut sink, &request.session_id))
        .and_then(|()| cbor::write_text(&mut sink, &request.invoke_id))
        .and_then(|()| cbor::write_uint(&mut sink, request.start));
    match written {
        Ok(()) => sink.0,
        Err(never) => match never {},
    }
}

/// The bytes of an identity as they are written.
struct Identity(Vec<u8>);

impl SceSink for Identity {
    type Error = core::convert::Infallible;

    fn write_bytes(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        self.0.extend_from_slice(bytes);
        Ok(())
    }

    fn position(&self) -> usize {
        self.0.len()
    }

    fn write_u8(&mut self, b: u8) -> Result<(), Self::Error> {
        self.0.push(b);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(session_id: &str, invoke_id: &str, start: u64) -> HostInvokeRequest {
        HostInvokeRequest {
            processor_type: crate::host_processor::SEAM_INVOKE_TYPE.to_string(),
            invoke_id: invoke_id.to_string(),
            session_id: session_id.to_string(),
            start,
            ..HostInvokeRequest::default()
        }
    }

    /// The identity is the array of three, each item in its shortest head.
    /// Red if an item is left out, or the order changes.
    #[test]
    fn an_identity_is_the_session_the_invocation_and_the_start() {
        assert_eq!(
            seam_call_identity(&request("s", "f", 1)),
            [0x83, 0x61, b's', 0x61, b'f', 0x01]
        );
    }

    /// A restart keeps the identity, whatever its token; the next start does
    /// not. Red if the token, or the restart's mark, were read into it.
    #[test]
    fn a_restart_keeps_the_identity_and_the_next_start_does_not() {
        let first = request("root", "fetch", 1);
        let mut again = first.clone();
        again.token = 7;
        again.restarted = true;
        assert_eq!(seam_call_identity(&first), seam_call_identity(&again));
        assert_ne!(
            seam_call_identity(&first),
            seam_call_identity(&request("root", "fetch", 2))
        );
    }
}
