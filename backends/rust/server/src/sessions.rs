// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What each session of a machine is given: its policy, the operations of the reference host, and
//! the runner of its seams' calls that wait. The last two keep what they keep for the session in
//! the tenure its pool holds it in (docs/adr/0150, the amendment of 2026-12-27).

use std::mem::MaybeUninit;
use std::sync::Arc;

use sce_rust_host_features::{
    serve_under, Answer, HttpRequest, RequestBody, ResponseBody, SeamCallQueue, Shared, Tenure,
    Transport, TransportFailure,
};
use sce_rust_host_http::NetworkTransport;
use sce_rust_mesh::served::SessionHost;
use sce_rust_runtime::saved_state::PersistentPolicy;
use sce_rust_runtime::{Engine, StatePolicy};

use crate::pace::Pace;

/// Where the requests of a machine's host go.
pub(crate) enum Reach {
    /// The deployment names no destination, since no document asks for one.
    Nowhere,
    /// The destinations it names.
    Network(Box<NetworkTransport>),
}

impl Transport for Reach {
    fn exchange(&mut self, request: &HttpRequest) -> Answer {
        match self {
            Reach::Nowhere => Err(TransportFailure::DestinationRefused),
            Reach::Network(network) => network.exchange(request),
        }
    }

    fn exchange_streaming(
        &mut self,
        request: &HttpRequest,
        body: Option<&mut dyn RequestBody>,
        into: Option<&mut dyn ResponseBody>,
    ) -> Option<Answer> {
        match self {
            Reach::Nowhere => Some(Err(TransportFailure::DestinationRefused)),
            Reach::Network(network) => network.exchange_streaming(request, body, into),
        }
    }
}

/// The host of every session of one machine, whose policy `build` writes for the tenure the session
/// is held in.
pub(crate) struct Sessions<B> {
    pub(crate) build: B,
    /// The reference host, for a machine whose documents ask for an operation of it.
    pub(crate) operations: Option<Shared<Reach>>,
    /// The runner of its calls, for a machine that makes one that waits.
    pub(crate) calls: Option<SeamCallQueue>,
    /// The machine's clock, which runs a session whose call was answered.
    pub(crate) pace: Arc<Pace>,
}

impl<P, B> SessionHost<P> for Sessions<B>
where
    P: PersistentPolicy + 'static,
    <P as StatePolicy>::Payload: Send,
    B: for<'s> Fn(&Arc<Tenure>, &'s mut MaybeUninit<P>) -> Result<&'s mut P, String> + Send + Sync,
{
    fn build_policy<'s>(
        &self,
        tenure: &Arc<Tenure>,
        slot: &'s mut MaybeUninit<P>,
    ) -> Result<&'s mut P, String> {
        (self.build)(tenure, slot)
    }

    fn register(&self, tenure: &Arc<Tenure>, engine: &mut Engine<P>) {
        if let Some(host) = &self.operations {
            serve_under(engine, host, tenure);
        }
        if let Some(calls) = &self.calls {
            engine.serve_seam_calls(calls.under(tenure));
            // docs/adr/0243, D1: the answer is posted to the engine's inbox, and only a run of
            // the session takes it out.
            let (pace, key) = (Arc::clone(&self.pace), tenure.key().to_string());
            engine
                .inbox()
                .wake_with(Some(Arc::new(move || pace.run(&key))));
        }
    }
}
