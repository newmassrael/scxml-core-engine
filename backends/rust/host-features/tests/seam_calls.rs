// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A call of a seam that waits and an operation of the host are named by one
//! identity (docs/SCE_HOST_FEATURES.md section 1, "Identity"; docs/adr/0243,
//! D1; docs/adr/0150, D6). The runtime writes the call's without the crate that
//! tags a host's identities, so the two writers are held to one byte string
//! here.

use sce_rust_crypto::credential::identity_array;
use sce_rust_runtime::{seam_call_identity, HostInvokeRequest};
use sce_rust_session_store::Identity;

/// The call and the operation of one session, one `<invoke>` and one start are
/// one byte string, with an incarnation and without one. Red if either writer
/// moves a member, leaves the incarnation out, or writes it as a text.
#[test]
fn a_call_is_named_as_the_host_names_an_operation() {
    let incarnation = [0xA7; 16];
    for held in [Some(incarnation), None] {
        // A start past 23 takes a second byte of its head, as an id past 23
        // bytes does.
        for (session, invoke, start) in [("s", "f", 1), ("a-root-of-a-session.pull.1", "pull", 300)]
        {
            let call = seam_call_identity(&HostInvokeRequest {
                session_id: session.to_string(),
                incarnation: held,
                invoke_id: invoke.to_string(),
                start,
                ..HostInvokeRequest::default()
            });
            let operation = identity_array(
                &Identity {
                    session,
                    incarnation: held.as_ref(),
                    invoke,
                    start,
                },
                &[],
            );
            assert_eq!(call, operation, "session {session}, held {held:?}");
        }
    }
}
