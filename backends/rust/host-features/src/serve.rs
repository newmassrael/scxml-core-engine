// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A [`ReferenceHost`] as the invoker of every standard type of an engine.

use std::sync::{Arc, Mutex};

use sce_rust_runtime::{Engine, HostInvokeEvent, HostInvokeResponse, StatePolicy};
use sce_rust_session_store::KeptIdentity;

use crate::blobs::BLOB_PUT;
use crate::exchange::HTTP_EXCHANGE;
use crate::{Ask, Asked, Invocation, Outcome, Params, ReferenceHost, Tenure, Transport, TYPES};

/// A host the engine's invokers and its embedding both hold.
pub type Shared<T> = Arc<Mutex<ReferenceHost<T>>>;

/// Register `host` as the invoker of every standard type it serves on `engine`
/// ([`ReferenceHost::serves`]): a type it does not serve is left to the
/// engine, which refuses a start of it as of any type no invoker serves.
///
/// A start is answered with its completion (a failure is a completion whose
/// `error` is a code) or its refusal, or not at all when the host holds it, and
/// reaches the host with the invocation's identity: the session that started
/// it, the invoke's id and the start number the engine gave it, and with the
/// person the run that started it acts for (docs/adr/0116, D7). A start a
/// restore makes again (`restarted`) reaches it as [`ReferenceHost::restart`]
/// (docs/adr/0150, D6), with the milliseconds its deadline left it. The
/// cancel the engine delivers when a state exits or a deadline passes reaches
/// the host too.
///
/// A start is begun under the host's lock and the lock is let go before it is
/// finished, so a password's hash or verification, which a start begins and
/// does not compute ([`crate::Begun::Started`]), is computed on the session's
/// thread while every other session reaches the host (docs/adr/0183, D7).
///
/// For a session no lease is held on: a host that runs its sessions in a pool,
/// which hands each its [`Tenure`], serves them by [`serve_under`].
pub fn serve<P: StatePolicy, T: Transport + Send + 'static>(
    engine: &mut Engine<P>,
    host: &Shared<T>,
) {
    serve_in(engine, host, None);
}

/// [`serve`], for the session its process holds in `tenure` (docs/adr/0150, the
/// amendment of 2026-12-27): the request of an outbound exchange, and what an
/// invocation made with the blob it names, are kept under the session's lease,
/// and the tenure is told when the start is in hand, so the pool deletes either
/// with the checkpoint that holds the invocation's end. The host's exchanges are kept in the store that keeps the session, by
/// the handle of its machine ([`ReferenceHost::set_exchange_store`]): another
/// holds no lease on it, and would refuse every exchange.
pub fn serve_under<P: StatePolicy, T: Transport + Send + 'static>(
    engine: &mut Engine<P>,
    host: &Shared<T>,
    tenure: &Arc<Tenure>,
) {
    serve_in(engine, host, Some(tenure));
}

/// [`serve`], or [`serve_under`] for a session held in `tenure`.
fn serve_in<P: StatePolicy, T: Transport + Send + 'static>(
    engine: &mut Engine<P>,
    host: &Shared<T>,
    tenure: Option<&Arc<Tenure>>,
) {
    let served: Vec<&'static str> = {
        let host = host.lock().expect("the host is not left mid-update");
        TYPES
            .into_iter()
            .filter(|operation| host.serves(operation))
            .collect()
    };
    for operation in served {
        let host = Arc::clone(host);
        let tenure = tenure.cloned();
        // docs/adr/0116, D7: the person the run that starts it acts for, lent for
        // the call, which the audit log records its work as done for.
        engine.register_invoker_for(operation, move |event, acting| match event {
            HostInvokeEvent::Start(request) => {
                let params: Params = request
                    .params
                    .iter()
                    .filter_map(|(name, values)| Some((name.clone(), values.first()?.clone())))
                    .collect();
                // docs/adr/0107, D4, and docs/adr/0150, D6: the invocation's
                // identity, its root's incarnation among it, which a restore
                // starts it again under.
                let invocation = Invocation {
                    incarnation: request.incarnation,
                    ..Invocation::new(&request.session_id, &request.invoke_id, request.start)
                };
                // docs/adr/0150, the amendment of 2026-12-27: in hand until this start is
                // answered, or held by a transport that sends nothing more for it.
                let _in_hand = tenure
                    .as_ref()
                    .filter(|_| [HTTP_EXCHANGE, BLOB_PUT].contains(&operation))
                    .map(|tenure| {
                        let started = KeptIdentity::of(&invocation.identity().into());
                        tenure.begin(started, request.restarted)
                    });
                let ask = Ask {
                    asked: if request.restarted {
                        Asked::Restarted
                    } else {
                        Asked::First
                    },
                    deadline_ms: request.deadline_ms,
                    tenure: tenure.as_deref(),
                    blobs: request.blobs.as_ref(),
                };
                // The guard is a temporary of this statement, so the lock is
                // let go before the work a password's start began is computed.
                let begun = host
                    .lock()
                    .expect("the host is not left mid-update")
                    .begin_as(operation, &invocation, &params, acting, ask)?;
                match begun.finish() {
                    Outcome::Done(data) => Some(HostInvokeResponse {
                        done_data: Some(data),
                        refusal: None,
                    }),
                    Outcome::Refuse(reason) => Some(HostInvokeResponse {
                        done_data: None,
                        refusal: Some(reason.to_string()),
                    }),
                    Outcome::Hold => None,
                }
            }
            HostInvokeEvent::Cancel(cancel) => {
                host.lock()
                    .expect("the host is not left mid-update")
                    .cancel(&cancel.invoke_id);
                None
            }
        });
    }
}
