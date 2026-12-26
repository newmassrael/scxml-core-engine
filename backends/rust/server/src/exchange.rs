// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The outbound exchange a deployment gives the world of a seam (docs/adr/0243, step 7 of its
//! order of work; docs/adr/0150, D3 and D6): `exchanges: true` in the seam's entry of
//! `servers.<name>.seams`.
//!
//! - **It is the machine's exchange, made for a call.** The world hands [`Exchange::make`] the
//!   identity of the call it was handed with the request, and the reference host refuses, keeps,
//!   keys, sends again and answers it as one a document starts
//!   (`ReferenceHost::exchange_for`), under the lease the session is held in.
//! - **One host for each call that runs.** An exchange has its host for as long as it waits for the
//!   other server and between its attempts, so a machine whose calls shared one would run them one
//!   after another, behind the slowest server. The calls that run at once are at most the threads
//!   deploy.yaml gives them (`seam_threads`), so that many hosts are made at the start, and none
//!   after it. With every thread taken the next call waits for one, in the order the calls were
//!   started and within its operation's deadline, past which it is never made
//!   (`sce_rust_host_features::SeamCallThreads`). A world that makes exchanges on threads of its
//!   own beside its call's waits here for a host.

use std::fmt;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use sce_rust_host_features::{
    CallIdentity, Exchanged, Params, ReferenceHost, Tenure, Transport, HTTP_EXCHANGE,
};

use crate::sessions::Reach;

/// The exchange as one session's world is given it ([`crate::ExchangingWorld::of_session`]).
#[derive(Clone)]
pub struct Exchange {
    hosts: Arc<Hosts<Reach>>,
    tenure: Arc<Tenure>,
}

impl Exchange {
    pub(crate) fn new(hosts: &Arc<Hosts<Reach>>, tenure: &Arc<Tenure>) -> Self {
        Self {
            hosts: Arc::clone(hosts),
            tenure: Arc::clone(tenure),
        }
    }

    /// Make the exchange `request` states for `call`, the call the world was handed, and answer
    /// what became of it. `request` holds the fields of a request of `sce-host-http-exchange` by
    /// their names (docs/SCE_HOST_FEATURES.md, section 5). `within_ms` is what the call may wait
    /// within, the exchange making no wait between two attempts that would end past it.
    pub fn make(&self, call: &CallIdentity, request: &Params, within_ms: Option<u64>) -> Exchanged {
        self.hosts.make(call, &self.tenure, request, within_ms)
    }
}

impl fmt::Debug for Exchange {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Exchange").finish_non_exhaustive()
    }
}

/// The reference hosts the exchanges of one machine's calls are made by. See the module
/// documentation.
pub(crate) struct Hosts<T: Transport> {
    idle: Mutex<Vec<ReferenceHost<T>>>,
    returned: Condvar,
}

impl<T: Transport> Hosts<T> {
    /// Hosts of one machine, each serving the exchange.
    pub(crate) fn new(hosts: Vec<ReferenceHost<T>>) -> Self {
        debug_assert!(
            !hosts.is_empty() && hosts.iter().all(|host| host.serves(HTTP_EXCHANGE)),
            "a call finds a host, and each serves the exchange"
        );
        Self {
            idle: Mutex::new(hosts),
            returned: Condvar::new(),
        }
    }

    fn make(
        &self,
        call: &CallIdentity,
        tenure: &Tenure,
        request: &Params,
        within_ms: Option<u64>,
    ) -> Exchanged {
        let mut taken = self.take();
        let outcome = taken
            .host()
            .exchange_for(call, Some(tenure), request, within_ms)
            .expect("a host of an exchanging seam serves the exchange");
        Exchanged::of(outcome)
    }

    /// A host nothing else has, waiting for one while every one is taken.
    fn take(&self) -> Taken<'_, T> {
        let mut idle = self.idle();
        loop {
            if let Some(host) = idle.pop() {
                return Taken {
                    of: self,
                    host: Some(host),
                };
            }
            idle = self
                .returned
                .wait(idle)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// The hosts not taken. No holder of this lock runs what may panic, so what it holds is whole.
    fn idle(&self) -> MutexGuard<'_, Vec<ReferenceHost<T>>> {
        self.idle.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A host taken, given back when it is dropped, by a call that panicked too.
struct Taken<'h, T: Transport> {
    of: &'h Hosts<T>,
    host: Option<ReferenceHost<T>>,
}

impl<T: Transport> Taken<'_, T> {
    fn host(&mut self) -> &mut ReferenceHost<T> {
        self.host.as_mut().expect("held until it is dropped")
    }
}

impl<T: Transport> Drop for Taken<'_, T> {
    fn drop(&mut self) {
        self.of.idle().extend(self.host.take());
        self.of.returned.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::time::Duration;

    use sce_rust_host_features::{
        ExchangePolicy, HttpRequest, HttpResponse, SystemClock, TransportFailure,
    };
    use sce_rust_runtime::{seam_call_identity, HostInvokeRequest};
    use sce_rust_session_store::{MemoryStore, SessionStore, LATEST_MOMENT};

    use super::*;

    /// How long a request that is coming is waited for, on a machine that does more than this.
    const SOON: Duration = Duration::from_secs(30);

    /// How many requests the other server may answer, and what is told of one more.
    #[derive(Default)]
    struct Answers {
        allowed: Mutex<usize>,
        more: Condvar,
    }

    impl Answers {
        fn allow(&self, count: usize) {
            *self.allowed.lock().expect("the answers") += count;
            self.more.notify_all();
        }

        fn take(&self) {
            let mut allowed = self.allowed.lock().expect("the answers");
            while *allowed == 0 {
                allowed = self.more.wait(allowed).expect("the answers");
            }
            *allowed -= 1;
        }
    }

    /// A server that says which request reached it and answers when it is allowed to. One of
    /// `/panics` ends the thread that asks.
    struct Slow {
        reached: Sender<String>,
        answers: Arc<Answers>,
    }

    impl Transport for Slow {
        fn exchange(
            &mut self,
            request: &HttpRequest,
        ) -> Result<Option<HttpResponse>, TransportFailure> {
            assert!(!request.url.ends_with("/panics"), "a transport that fails");
            self.reached
                .send(request.url.clone())
                .expect("the test reads it");
            self.answers.take();
            Ok(Some(HttpResponse {
                status: 200,
                headers: Vec::new(),
                body: request.url.clone().into_bytes(),
            }))
        }
    }

    /// The hosts of one machine and the holding of its one session, which its calls share.
    struct Site {
        hosts: Hosts<Slow>,
        tenure: Tenure,
    }

    impl Site {
        /// A site of `count` hosts, what tells of each request that reached the server, and what
        /// allows its answers.
        fn of(count: usize) -> (Self, Receiver<String>, Arc<Answers>) {
            let store = Arc::new(MemoryStore::new());
            let lease = store
                .acquire("session", "process", LATEST_MOMENT, 0)
                .expect("a lease");
            let (sender, reached) = channel();
            let answers = Arc::<Answers>::default();
            let hosts = (0..count)
                .map(|_| {
                    let transport = Slow {
                        reached: sender.clone(),
                        answers: Arc::clone(&answers),
                    };
                    let mut host = ReferenceHost::new(Box::new(SystemClock::new()), transport);
                    host.set_exchange_store(store.clone());
                    host.set_exchange_policy(ExchangePolicy::new(1_000, 0).expect("a policy"));
                    host
                })
                .collect();
            let site = Self {
                hosts: Hosts::new(hosts),
                tenure: Tenure::new("session", lease.fence),
            };
            (site, reached, answers)
        }

        /// The exchange of start `start` of a call, which reads the item `name`.
        fn make(&self, start: u64, name: &str) -> Exchanged {
            let identity = seam_call_identity(&HostInvokeRequest {
                session_id: "s".to_string(),
                incarnation: Some([1; 16]),
                invoke_id: "read".to_string(),
                start,
                ..HostInvokeRequest::default()
            });
            let call = CallIdentity::read(&identity).expect("the engine names a call");
            let url = format!("https://tracker.example/{name}");
            let request: Params = [
                ("method", "GET"),
                ("url", url.as_str()),
                ("headers", ""),
                ("body", ""),
                ("retry_max", "0"),
                ("retry_initial_ms", "100"),
                ("retry_max_ms", "100"),
                ("retry_multiplier_milli", "1000"),
                ("idempotent", "false"),
            ]
            .into_iter()
            .map(|(name, value)| (name.to_string(), value.to_string()))
            .collect();
            self.hosts.make(&call, &self.tenure, &request, None)
        }
    }

    /// Two calls have their requests out at once, each by a host of its own, and a third, past the
    /// hosts, is made once one of them ended. Red if the calls of a machine share a host: the
    /// second request is then not sent until the first is answered, and never here. Red too if a
    /// host is not given back: the third is then never made.
    #[test]
    fn each_call_that_runs_has_a_host_and_the_next_waits_for_one() {
        let (site, reached, answers) = Site::of(2);
        std::thread::scope(|scope| {
            let calls: Vec<_> = ["a", "b", "c"]
                .into_iter()
                .zip(1..)
                .map(|(name, start)| {
                    let site = &site;
                    (name, scope.spawn(move || site.make(start, name)))
                })
                .collect();
            for _ in 0..2 {
                reached.recv_timeout(SOON).expect("a request on its way");
            }
            assert!(
                reached.try_recv().is_err(),
                "two hosts have no third request out"
            );
            answers.allow(1);
            reached.recv_timeout(SOON).expect("the third request");
            answers.allow(2);
            for (name, call) in calls {
                let answered = call.join().expect("a call that ended");
                assert_eq!((answered.error.as_str(), answered.status), ("", 200));
                assert_eq!(answered.body, format!("https://tracker.example/{name}"));
            }
        });
    }

    /// A call that panics gives its host back, so a machine of one host makes the next call. Red if
    /// the host is given back only by a call that ended in order: every call after it then waits
    /// for good.
    #[test]
    fn a_call_that_panics_gives_its_host_back() {
        let (site, _reached, answers) = Site::of(1);
        catch_unwind(AssertUnwindSafe(|| site.make(1, "panics")))
            .expect_err("a transport that fails");
        assert_eq!(site.hosts.idle().len(), 1);
        answers.allow(1);
        assert_eq!(site.make(2, "a").status, 200);
    }
}
