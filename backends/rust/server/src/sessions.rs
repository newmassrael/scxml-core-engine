// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What each session of a machine is given: its policy, the operations of the reference host, and
//! the runner of its seams' calls that wait.

use std::mem::MaybeUninit;
use std::sync::Arc;

use sce_rust_host_features::{
    serve, HttpRequest, HttpResponse, SeamCallQueue, Shared, Transport, TransportFailure,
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
    fn exchange(
        &mut self,
        request: &HttpRequest,
    ) -> Result<Option<HttpResponse>, TransportFailure> {
        match self {
            Reach::Nowhere => Err(TransportFailure::DestinationRefused),
            Reach::Network(network) => network.exchange(request),
        }
    }
}

/// The host of every session of one machine, whose policy `build` writes.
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
    B: for<'s> Fn(&'s mut MaybeUninit<P>) -> Result<&'s mut P, String> + Send + Sync,
{
    fn build_policy<'s>(
        &self,
        _key: &str,
        slot: &'s mut MaybeUninit<P>,
    ) -> Result<&'s mut P, String> {
        (self.build)(slot)
    }

    fn register(&self, key: &str, engine: &mut Engine<P>) {
        if let Some(host) = &self.operations {
            serve(engine, host);
        }
        if let Some(calls) = &self.calls {
            engine.serve_seam_calls(calls.clone());
            // docs/adr/0243, D1: the answer is posted to the engine's inbox, and only a run of
            // the session takes it out.
            let (pace, key) = (Arc::clone(&self.pace), key.to_string());
            engine
                .inbox()
                .wake_with(Some(Arc::new(move || pace.run(&key))));
        }
    }
}
