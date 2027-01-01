// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What a server program holds while its generated root puts it together: the store, the key ring,
//! the metrics and the queues every machine shares, and the pools and addresses of the machines
//! served so far.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::mem::MaybeUninit;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_crypto::keyring::Purpose;
use sce_rust_crypto::Zeroizing;
use sce_rust_host_features::destination::{AllowedDestination, DestinationPolicy, IpNetwork};
use sce_rust_host_features::{
    CoseKeys, ExchangePolicy, NamedBounds, OutboundCredential, ReferenceHost, SeamCallThreads,
    Shared, StreamPolicy, SystemClock, Tenure, TrustedKey,
};
use sce_rust_host_http::{NetworkSettings, NetworkTransport};
use sce_rust_mesh::health::Health;
use sce_rust_mesh::http_api::{self, DoorSettings, Tokens};
use sce_rust_mesh::https::principal::{IdentityProof, Login};
use sce_rust_mesh::https::server::{
    Authenticator, HttpsServer, KeyPins, Listening, PinStore, ServerSettings, StoredTokens,
};
use sce_rust_mesh::https::signature::ResponseSigner;
use sce_rust_mesh::peers::{HttpsAuthenticator, Machine};
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolConfigError, StorePart};
use sce_rust_mesh::queues::Queues;
use sce_rust_mesh::served::Served;
use sce_rust_mesh::tls::{authorities, ServerConfig};
use sce_rust_metrics::openmetrics::OpenMetrics;
use sce_rust_metrics::Metrics;
use sce_rust_runtime::json::{self, Value};
use sce_rust_runtime::saved_state::PersistentPolicy;
use sce_rust_runtime::StatePolicy;
use sce_rust_session_store::{Changes, Settlement, Settling, Terms};
use sce_rust_tls::default_provider;
use sha2::{Digest, Sha256};
use tokio::net::TcpListener;

use crate::clock::ServerClock;
use crate::configuration::{
    Configuration, IdentityConfiguration, ListenerConfiguration, SecretSource, KEY_BYTES,
};
use crate::credentials;
use crate::declaration::{
    Accepts, Declaration, Destination, Destinations, KeyPinning, Listener, IDENTITY_ISSUER,
    IDENTITY_SUBJECT,
};
use crate::exchange::{Exchange, Hosts};
use crate::exit::{self, Refusal};
use crate::identity::{OpenIdConnect, Settings};
use crate::observe::{note, Level};
use crate::pace::Pace;
use crate::pools::{ApiEdge, Edge, Kept, Outgoing, Serving, Way};
use crate::runs::Runs;
use crate::seam::{ExchangingWorld, SeamWorld};
use crate::secrets;
use crate::sessions::{Reach, Sessions};
use crate::stores::{MachineStore, Stores};

/// One machine as the generated root gives it to its server.
#[derive(Debug, Clone, Copy)]
pub struct Part {
    /// The machine's peer table, as its generated module states it.
    pub machine: Machine,
    /// Whether the machine, or one it is composed of, starts an operation of the reference host.
    pub operations: bool,
    /// The numbers its build gave the named bounds, over the library's.
    pub bounds: NamedBounds,
    /// Whether it makes a call of a seam that waits.
    pub waits: bool,
}

/// A machine served and what keeps it going.
pub(crate) struct Standing {
    pub(crate) name: &'static str,
    pub(crate) machine: Arc<dyn Serving>,
    pub(crate) pace: Arc<Pace>,
    pub(crate) runs: Arc<Runs>,
}

/// What judges the proofs of the persons a machine's instances act for, and the terms of each open
/// machine of them, by its name.
type PeopleProved = (Arc<dyn IdentityProof>, Vec<(String, Login)>);

/// A value a start brings for the store to hold the server to (docs/adr/0116, the amendment of
/// 2026-12-27).
struct Brought {
    name: String,
    value: String,
    /// The machine whose sessions are made under it.
    machine: &'static str,
    /// Where the operator stated it, as a refusal says it.
    stated: String,
    kind: Kind,
}

impl Brought {
    /// What an operator is told whose store holds `held` in place of this value: both, and the ways
    /// out.
    fn refused(&self, held: &str) -> Refusal {
        let Self {
            name,
            value,
            machine,
            stated,
            kind,
        } = self;
        let text = match kind {
            Kind::Identity => format!(
                "{stated} is \"{value}\", and what the store holds was made under \"{held}\": \
                 `{name}` is settled by the first server that opens a store. If this start's value \
                 is a mistake, state \"{held}\" again, and nothing is lost. If it is to change for \
                 good, state `\"settled\": {{\"{name}\": {{\"replaces\": {}}}}}` beside it in the \
                 configuration: every instance that acts for a person ends, and each of them signs \
                 in again (docs/SCE_SERVER_DEPLOY.md, section 2.7)",
                json::quote(held)
            ),
            Kind::Capacity { of } => format!(
                "{stated} is {value}, and the store keeps sessions of {machine} that were built to \
                 hold {held}: one that holds more than {value} would not load. State \
                 `max_instances: {held}` in deploy.yaml again, and the smaller number in the \
                 configuration, `\"members\": {{\"{of}\": {{\"max_instances\": {value}}}}}`: no more \
                 than {value} then stand at once, and nobody who stands is put out \
                 (docs/SCE_SERVER_DEPLOY.md, section 2.7)"
            ),
        };
        Refusal::new(exit::CONFIG, text)
    }
}

/// What kind of a value a [`Brought`] is: how another takes its place, and what an operator who
/// brought another is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// What the store keeps is of it, so another replaces it on purpose alone.
    Identity,
    /// The most instances of the open machine `of` a session of the machine is built to hold.
    Capacity { of: &'static str },
}

/// The name the store holds the `max_instances` of the open machine `open` under that the sessions
/// of `machine` were built for: no name `sce:settled` may give, which holds no colon.
fn capacity(machine: &str, open: &str) -> String {
    format!("max_instances:{machine}/{open}")
}

/// An address the server takes, and what serves it.
pub(crate) struct Door {
    pub(crate) listen: &'static str,
    pub(crate) server: DoorServer,
    /// Whose proofs the server is to judge, until it is given them ([`Assembly::admit_persons`]).
    people: Option<PeopleProved>,
}

/// The server of an address, by the transport of the bindings declared on it.
#[derive(Clone)]
pub(crate) enum DoorServer {
    Https(HttpsServer),
    HttpApi(http_api::Door),
}

impl DoorServer {
    /// Accept on `listener` until it fails or the server is stopped, which answers an error of
    /// kind `Interrupted`.
    pub(crate) async fn serve(
        &self,
        listener: TcpListener,
        tls: Option<Arc<ServerConfig>>,
    ) -> std::io::Error {
        match self {
            DoorServer::Https(server) => server.serve(listener, tls).await,
            DoorServer::HttpApi(door) => door.serve(listener, tls).await,
        }
    }

    /// Accept nothing more and wait, at most `within`, for what is in flight. Whether all of it
    /// was answered.
    pub(crate) async fn stop(&self, within: Duration) -> bool {
        match self {
            DoorServer::Https(server) => server.stop(within).await,
            DoorServer::HttpApi(door) => door.stop(within).await,
        }
    }

    pub(crate) fn health(&self) -> Health {
        match self {
            DoorServer::Https(server) => server.health(),
            DoorServer::HttpApi(door) => door.health(),
        }
    }
}

/// A server program being put together. See the module documentation.
pub struct Assembly {
    pub(crate) declared: &'static Declaration,
    pub(crate) configuration: Configuration,
    /// The directory of the configuration file, from which its relative paths are taken.
    directory: PathBuf,
    pub(crate) clock: ServerClock,
    stores: Stores,
    /// What the hosts present to the servers their exchanges reach, its secrets in the store.
    credentials: Vec<OutboundCredential>,
    pub(crate) exposition: Option<Arc<OpenMetrics>>,
    metrics: Arc<dyn Metrics>,
    queues: Arc<Queues>,
    /// What judges the proofs of a person, for every address: one server has one identity provider.
    proofs: Option<Arc<dyn IdentityProof>>,
    /// The values the store is to hold the server to, as the machines were put together.
    brought: Vec<Brought>,
    pub(crate) calls: Option<SeamCallThreads>,
    pub(crate) standing: Vec<Standing>,
    pub(crate) doors: Vec<Door>,
    /// The hosts of the machines that have one: one of them keeps the audit log's schedule.
    pub(crate) hosts: Vec<Shared<Reach>>,
    #[cfg(feature = "failpoints")]
    pub(crate) watched: Option<Arc<crate::failpoints::Failpoints>>,
}

impl Assembly {
    /// Open what `configuration` names for the server `declared`.
    pub(crate) fn open(
        declared: &'static Declaration,
        configuration: Configuration,
        directory: &Path,
    ) -> Result<Self, Refusal> {
        let clock = ServerClock::new();
        let wrapping = configuration
            .key_encryption_key
            .as_ref()
            .map(|source| secrets::key(source, "the key-encryption key"))
            .transpose()?;
        let stores = Stores::open(
            &configuration.store,
            declared.sealed,
            wrapping,
            clock.wall_ms(),
        )?;
        let credentials = credentials::provisioned(
            declared,
            &configuration,
            &*stores.of(""),
            &mut SystemClock::new(),
        )?;
        let proofs = configuration.identity.as_ref().map(verifier).transpose()?;
        let exposition = configuration
            .metrics
            .is_some()
            .then(|| Arc::new(OpenMetrics::new()));
        let metrics: Arc<dyn Metrics> = match &exposition {
            Some(exposition) => exposition.clone(),
            None => sce_rust_metrics::none(),
        };
        Ok(Self {
            declared,
            configuration,
            directory: directory.to_path_buf(),
            clock,
            stores,
            credentials,
            exposition,
            queues: Queues::observed(Arc::clone(&metrics)),
            metrics,
            proofs,
            brought: Vec::new(),
            calls: declared
                .seam_threads
                .and_then(NonZeroUsize::new)
                .map(SeamCallThreads::new),
            standing: Vec::new(),
            doors: Vec::new(),
            hosts: Vec::new(),
            #[cfg(feature = "failpoints")]
            watched: crate::failpoints::Failpoints::from_environment()?,
        })
    }

    /// The world the seam `seam` is called over, opened from what the configuration states for it.
    pub fn world<W: SeamWorld>(&self, seam: &str) -> Result<W, Refusal> {
        self.opened(seam, W::open)
    }

    /// [`Self::world`] of a seam whose calls make exchanges (`exchanges: true` in its entry): what
    /// each session's world is made of, with the exchange [`Self::serve_exchanging`] gives it.
    pub fn exchanging_world<W: ExchangingWorld>(&self, seam: &str) -> Result<W, Refusal> {
        self.opened(seam, W::open)
    }

    fn opened<W>(
        &self,
        seam: &str,
        open: impl FnOnce(&Value) -> Result<W, String>,
    ) -> Result<W, Refusal> {
        open(self.configuration.seams.get(seam).unwrap_or(&Value::Null)).map_err(|reason| {
            Refusal::new(
                exit::CONFIG,
                format!("`/seams/{seam}` opens no world: {reason}"),
            )
        })
    }

    /// The values a deployment supplies the machine `machine` (docs/adr/0109, D12), read by
    /// `read` from the text its build embedded (deploy.yaml's `config:`). Those its document settles
    /// (`sce:settled`) are what the store is to hold the server to, before it serves.
    pub fn deployment<D, E: Display>(
        &mut self,
        machine: &str,
        text: &str,
        read: impl FnOnce(&str) -> Result<D, E>,
    ) -> Result<D, Refusal> {
        let unread = |reason: &dyn Display| {
            Refusal::new(
                exit::CONFIG,
                format!("the deployment's values of {machine} were not read: {reason}"),
            )
        };
        let values = read(text).map_err(|refusal| unread(&refusal))?;
        let settled = self.declared.settled.iter();
        let mut settled = settled
            .filter(|settled| settled.machine == machine)
            .peekable();
        if settled.peek().is_some() {
            let given = json::parse(text).map_err(|error| unread(&error))?;
            for settled in settled {
                let value = match given.member(settled.value) {
                    Some(Value::Text(value)) if !value.is_empty() => value.clone(),
                    _ => {
                        return Err(unread(&format_args!(
                            "`/{}` is empty, and the store holds the server to it",
                            settled.value
                        )))
                    }
                };
                self.brought.push(Brought {
                    name: settled.name.to_string(),
                    value,
                    machine: settled.machine,
                    stated: format!("`{}` of {machine}", settled.value),
                    kind: Kind::Identity,
                });
            }
        }
        Ok(values)
    }

    /// [`Self::deployment`], from the file `path` (deploy.yaml's `config_file:`), a relative path
    /// taken from the directory of the server's configuration.
    pub fn deployment_file<D, E: Display>(
        &mut self,
        machine: &str,
        path: &str,
        read: impl FnOnce(&str) -> Result<D, E>,
    ) -> Result<D, Refusal> {
        let path = self.directory.join(path);
        let text = std::fs::read_to_string(&path).map_err(|error| {
            Refusal::new(
                exit::CONFIG,
                format!(
                    "the deployment's values of {machine} at {} were not read: {error}",
                    path.display()
                ),
            )
        })?;
        self.deployment(machine, &text, read)
    }

    /// Serve the machine of `part` as a keyed pool, `build` writing the policy each of its
    /// sessions is built around.
    pub fn serve<P, B>(&mut self, part: Part, build: B) -> Result<(), Refusal>
    where
        P: PersistentPolicy + 'static,
        <P as StatePolicy>::Payload: Send,
        sce_rust_runtime::Engine<P>: Send,
        B: for<'s> Fn(&'s mut MaybeUninit<P>) -> Result<&'s mut P, String> + Send + Sync + 'static,
    {
        self.serve_in::<P, _>(part, move |_, slot| build(slot))
    }

    /// [`Self::serve`] for a machine that calls a seam whose entry writes `exchanges: true`:
    /// `build` is given the exchange the world of the session's calls makes its exchanges by
    /// ([`ExchangingWorld::of_session`]). As many hosts make them as calls of seams run at once
    /// (`seam_threads`), so no call waits for another's server.
    pub fn serve_exchanging<P, B>(&mut self, part: Part, build: B) -> Result<(), Refusal>
    where
        P: PersistentPolicy + 'static,
        <P as StatePolicy>::Payload: Send,
        sce_rust_runtime::Engine<P>: Send,
        B: for<'s> Fn(&Exchange, &'s mut MaybeUninit<P>) -> Result<&'s mut P, String>
            + Send
            + Sync
            + 'static,
    {
        let name = part.machine.name;
        let (Some(calls), Some(_)) = (self.declared.seam_threads, self.declared.exchanges) else {
            return Err(Refusal::new(
                exit::SOFTWARE,
                format!(
                    "a seam of {name} makes exchanges, and the server's declaration gives no \
                     `seam_threads` or no `exchanges`"
                ),
            ));
        };
        let store = self.stores.of(name);
        let hosts = (0..calls.max(1))
            .map(|_| self.reference_host(&store, part.bounds))
            .collect::<Result<Vec<_>, Refusal>>()?;
        let hosts = Arc::new(Hosts::new(hosts));
        self.serve_in::<P, _>(part, move |tenure, slot| {
            build(&Exchange::new(&hosts, tenure), slot)
        })
    }

    /// Serve the machine of `part`, `build` writing the policy of each session for the tenure it
    /// is held in.
    fn serve_in<P, B>(&mut self, part: Part, build: B) -> Result<(), Refusal>
    where
        P: PersistentPolicy + 'static,
        <P as StatePolicy>::Payload: Send,
        sce_rust_runtime::Engine<P>: Send,
        B: for<'s> Fn(&Arc<Tenure>, &'s mut MaybeUninit<P>) -> Result<&'s mut P, String>
            + Send
            + Sync
            + 'static,
    {
        let machine = part.machine;
        let store = self.stores.of(machine.name);
        let operations = part
            .operations
            .then(|| -> Result<_, Refusal> {
                let mut host = self.reference_host(&store, part.bounds)?;
                if P::BLOBS.any() {
                    self.give_blobs(&mut host, &part)?;
                }
                Ok(Arc::new(Mutex::new(host)))
            })
            .transpose()?;
        self.hosts.extend(operations.clone());
        let pace = Arc::new(Pace::default());
        let factory = Served::<P, _>::new(Sessions {
            build,
            operations,
            calls: self
                .calls
                .as_ref()
                .filter(|_| part.waits)
                .map(SeamCallThreads::runner),
            pace: Arc::clone(&pace),
        });

        let edge = Edge::default();
        let mut doors = Vec::new();
        let mut ways = Vec::new();
        // The peers of the machine's `http_api` bindings.
        let mut asked_by = Vec::new();
        for listener in self.declared.listeners {
            match listener.accepts {
                Accepts::Https {
                    authenticator,
                    key_pins,
                } => {
                    let Some(listening) = Listening::on(&machine, listener.listen) else {
                        continue;
                    };
                    let listening = Arc::new(listening);
                    let proof = (authenticator, key_pins);
                    let server =
                        self.https_server(listener.listen, proof, &listening, edge.clone())?;
                    ways.push(Way::Https(listening, server.transport()));
                    doors.push((listener.listen, DoorServer::Https(server)));
                }
                Accepts::HttpApi => {
                    let Some(settings) = DoorSettings::on(&machine, listener.listen) else {
                        continue;
                    };
                    let peer = settings.peer.clone();
                    let host = ApiEdge {
                        machine: machine.name,
                        peer: peer.clone(),
                        edge: edge.clone(),
                    };
                    let door = self.http_api_door(listener, settings, host)?;
                    ways.push(Way::HttpApi(peer.clone(), door.transport()));
                    doors.push((listener.listen, DoorServer::HttpApi(door)));
                    asked_by.push(peer);
                }
            }
        }
        let outgoing = Outgoing {
            ways,
            #[cfg(feature = "failpoints")]
            watched: self.watched.clone(),
        };

        let config = PoolConfig {
            owner: self.configuration.owner.clone(),
            lease_ttl_ms: self.declared.lease_ttl_ms,
            renew_every_ms: self.declared.renew_every_ms,
        };
        let (clock, metrics) = (self.clock, Arc::clone(&self.metrics));
        let kept = self.stores.pooled(
            machine.name,
            P::BLOBS,
            &self.queues,
            clock.wall_ms(),
            #[cfg(feature = "failpoints")]
            self.watched.as_ref(),
        )?;
        let pool = Pool::new(
            machine,
            config,
            factory,
            kept.stores,
            outgoing,
            clock,
            metrics,
        )
        .map_err(|error| not_pooled(machine.name, &error))?;

        // A client of the `http_api` binding holds no link: an answer goes back on the exchange its
        // request came in on, so nothing the machine says to it waits for a client to appear.
        for peer in &asked_by {
            pool.peer_ready(peer);
        }
        for (listen, server) in doors {
            let mut people = None;
            match &server {
                DoorServer::Https(server) => {
                    if let Some(outboxes) = pool.outboxes() {
                        server.keep_outboxes(Arc::clone(outboxes));
                    }
                    if !machine.open_peers.is_empty() {
                        server.keep_members_under(Arc::clone(&kept.members), &machine, |open| {
                            self.terms_of(open.peer.name, open.members.terms())
                        });
                    }
                    people = self.people_of(&machine);
                    if people.is_some() {
                        self.settle_identity(machine.name);
                    }
                    if let Some(values) = pool.values() {
                        server.keep_subscriptions(Arc::clone(values), &machine);
                    }
                    if let Some((store, handles)) = &kept.blobs {
                        server.keep_blobs(Arc::clone(store), handles, &machine);
                    }
                }
                // Its client has no mailbox, is no member and subscribes to nothing.
                DoorServer::HttpApi(_) => {}
            }
            self.doors.push(Door {
                listen,
                server,
                people,
            });
        }
        for open in machine.open_peers {
            self.settle_capacity(machine.name, open.peer.name, open.members.max_instances);
        }
        if StorePart::Queues.needed_by(&machine, P::BLOBS) {
            let woken = Arc::clone(&pace);
            self.queues
                .watch(machine.name, Arc::new(move |_: &str| woken.queued()));
        }
        let runs = Arc::new(Runs::default());
        let served: Arc<dyn Serving> = Arc::new(Kept {
            name: machine.name,
            pool,
            pace: Arc::clone(&pace),
            runs: Arc::clone(&runs),
            #[cfg(feature = "failpoints")]
            watched: self.watched.clone(),
        });
        // Given once, here, to an edge made above.
        let _ = edge.0.set(Arc::clone(&served));
        self.standing.push(Standing {
            name: machine.name,
            machine: served,
            pace,
            runs,
        });
        Ok(())
    }

    /// What judges the proofs of the persons the instances `machine` is bound to act for, and the
    /// terms of each open machine of them; none for a machine proved nobody.
    fn people_of(&self, machine: &Machine) -> Option<PeopleProved> {
        let person_ttl_ms = self.configuration.identity.as_ref()?.person_ttl_ms;
        let logins: Vec<(String, Login)> = self
            .declared
            .people
            .iter()
            .filter(|people| {
                machine
                    .open_peers
                    .iter()
                    .any(|open| open.peer.name == people.machine)
            })
            .map(|people| {
                let login = Login {
                    login_ms: people.login_ms,
                    person_ttl_ms,
                    proof: people.proof,
                };
                (people.machine.to_string(), login)
            })
            .collect();
        (!logins.is_empty()).then_some((Arc::clone(self.proofs.as_ref()?), logins))
    }

    /// Have the store hold the server to the provider its persons are proved by and the claim that
    /// names them: `machine` is one whose sessions they are proved to.
    fn settle_identity(&mut self, machine: &'static str) {
        let Some(identity) = &self.configuration.identity else {
            return;
        };
        for (name, value, member) in [
            (IDENTITY_ISSUER, &identity.issuer, "issuer"),
            (IDENTITY_SUBJECT, &identity.subject, "subject"),
        ] {
            self.brought.push(Brought {
                name: name.to_string(),
                value: value.clone(),
                machine,
                stated: format!("`/identity/{member}` of the configuration"),
                kind: Kind::Identity,
            });
        }
    }

    /// The terms the members of the open machine `open` are held to: deploy.yaml's, `deployed`, and the smaller ones the
    /// configuration states (docs/adr/0117, point 10 of the amendment of 2026-12-27).
    fn terms_of(&self, open: &str, deployed: Terms) -> Terms {
        let stated = self.configuration.members.get(open);
        Terms {
            lease_ms: stated
                .and_then(|stated| stated.lease_ms)
                .unwrap_or(deployed.lease_ms),
            max_members: stated
                .and_then(|stated| stated.max_instances)
                .map_or(deployed.max_members, u64::from),
            ..deployed
        }
    }

    /// Have the store hold the server to `most`, the instances of the open machine `open` a session
    /// of `machine` is built to hold: a program built for fewer does not load one that holds more.
    /// It is deploy.yaml's number and not the configuration's, which bounds the members alone.
    fn settle_capacity(&mut self, machine: &'static str, open: &'static str, most: u32) {
        self.brought.push(Brought {
            name: capacity(machine, open),
            value: most.to_string(),
            machine,
            stated: format!("`max_instances` of {open} in deploy.yaml"),
            kind: Kind::Capacity { of: open },
        });
    }

    /// Hold the store to what the machines were put together with (docs/adr/0116, the amendment of
    /// 2026-12-27), all of it or none, before anything is served: a value the store holds another of
    /// is the operator's to change by saying which it replaces.
    pub(crate) fn settle(&self) -> Result<(), Refusal> {
        let mut settled: BTreeMap<&str, (&Brought, Vec<&str>)> = BTreeMap::new();
        for brought in &self.brought {
            let (first, machines) = settled
                .entry(brought.name.as_str())
                .or_insert_with(|| (brought, Vec::new()));
            if first.value != brought.value {
                return Err(Refusal::new(
                    exit::CONFIG,
                    format!(
                        "{} is \"{}\" and {} is \"{}\", and the two are one value, `{}`",
                        first.stated, first.value, brought.stated, brought.value, brought.name
                    ),
                ));
            }
            if !machines.contains(&brought.machine) {
                machines.push(brought.machine);
            }
        }
        if settled.is_empty() {
            return Ok(());
        }
        let settling: Vec<Settling<'_>> = settled
            .iter()
            .map(|(name, (brought, machines))| Settling {
                name,
                value: &brought.value,
                machines,
                changes: match brought.kind {
                    Kind::Identity => Changes::OnPurpose {
                        replaces: self.configuration.settled.get(*name).map(String::as_str),
                    },
                    Kind::Capacity { .. } => Changes::Upwards,
                },
            })
            .collect();
        let settlement = self.stores.settle(&settling).map_err(|failure| {
            Refusal::new(
                exit::IO_ERROR,
                format!("the store was not held to the values of its deployment: {failure}"),
            )
        })?;
        match settlement {
            Settlement::Kept { ended } if ended.is_empty() => Ok(()),
            Settlement::Kept { ended } => {
                note(
                    Level::Info,
                    &format_args!(
                        "{}: a value of the store was replaced, and {} instances act for their \
                         persons no more: each signs in again",
                        self.declared.name,
                        ended.len()
                    ),
                );
                Ok(())
            }
            Settlement::Refused { name, held } => Err(match settled.get(name.as_str()) {
                Some((brought, _)) => brought.refused(&held),
                None => Refusal::new(
                    exit::SOFTWARE,
                    format!("the store refused `{name}`, which this start did not bring"),
                ),
            }),
        }
    }

    /// Have the addresses whose instances act for persons judge their proofs, and say in the address
    /// of an instance whose it is by the secret the store keeps (docs/adr/0116, the amendment of
    /// 2026-12-28). The first start that needs one draws it, which ends every member the store
    /// holds: so it is asked once nothing the deployment states refuses this start any more, after
    /// [`Self::settle`].
    pub(crate) fn admit_persons(&mut self) -> Result<(), Refusal> {
        if self.doors.iter().all(|door| door.people.is_none()) {
            return Ok(());
        }
        let (addresses, ended) = self.stores.address_key().map_err(|failure| {
            Refusal::new(
                exit::IO_ERROR,
                format!(
                    "the store did not give the secret the addresses of instances are made under: \
                     {failure}"
                ),
            )
        })?;
        if !ended.is_empty() {
            note(
                Level::Info,
                &format_args!(
                    "{}: the addresses of instances say for whom they are from now on, and {} \
                     instances that stood before are members no more: each joins again, and each \
                     person signs in again",
                    self.declared.name,
                    ended.len()
                ),
            );
        }
        for door in &mut self.doors {
            if let (DoorServer::Https(server), Some((proofs, logins))) =
                (&door.server, door.people.take())
            {
                server.keep_principals(proofs, logins, addresses.clone());
            }
        }
        Ok(())
    }

    /// What the configuration states of the address `listen`.
    fn configured(&self, listen: &str) -> ListenerConfiguration {
        self.configuration
            .listeners
            .get(listen)
            .cloned()
            .unwrap_or_default()
    }

    /// The door of the `http_api` address `listener` declares, opened to the tokens its
    /// configuration places.
    fn http_api_door(
        &self,
        listener: &Listener,
        settings: DoorSettings,
        host: ApiEdge,
    ) -> Result<http_api::Door, Refusal> {
        let configured = self.configured(listener.listen);
        let held = configured
            .tokens
            .iter()
            .enumerate()
            .map(|(place, source)| {
                secrets::token(
                    source,
                    &format!("token {place} of `/listeners/{}`", listener.listen),
                )
            })
            .collect::<Result<Vec<_>, Refusal>>()?;
        let tokens = Tokens::new(held.iter().map(|token| token.as_str())).ok_or_else(|| {
            Refusal::new(
                exit::CONFIG,
                format!(
                    "a token of `/listeners/{}/tokens` is empty, or holds a character no request \
                     carries in one: printed ASCII without a space",
                    listener.listen
                ),
            )
        })?;
        Ok(http_api::Door::observed(
            configured.bounds.over_door(settings),
            tokens,
            host,
            Arc::clone(&self.metrics),
        ))
    }

    /// The https server of the address `listen`, for the bindings `listening` states, whose clients
    /// prove their names as `proof` says: by an authenticator, and under `key` how it learns a key.
    fn https_server(
        &self,
        listen: &str,
        proof: (HttpsAuthenticator, Option<KeyPinning>),
        listening: &Arc<Listening>,
        edge: Edge,
    ) -> Result<HttpsServer, Refusal> {
        let configured = self.configured(listen);
        let settings = ServerSettings {
            signer: listening.sign.map(|id| self.signer(id)).transpose()?,
            ..configured.bounds.over(listening.settings.clone())
        };
        let admits = Arc::clone(listening);
        HttpsServer::observed(
            settings,
            self.authenticator(listen, proof, &configured)?,
            move |name: &str| admits.admits(name),
            edge,
            Arc::clone(&self.metrics),
        )
        .map_err(|error| {
            Refusal::new(
                exit::SOFTWARE,
                format!("the https server of {listen} was not made: {error}"),
            )
        })
    }

    /// The check of who may claim a name on the address `listen`.
    fn authenticator(
        &self,
        listen: &str,
        (authenticator, key_pins): (HttpsAuthenticator, Option<KeyPinning>),
        configured: &ListenerConfiguration,
    ) -> Result<Authenticator, Refusal> {
        let store = self.stores.of("");
        Ok(match authenticator {
            HttpsAuthenticator::Bearer => {
                Authenticator::stored_tokens(StoredTokens::new(store.clone()))
            }
            HttpsAuthenticator::Install => Authenticator::Install(store.clone()),
            HttpsAuthenticator::Mtls => {
                let certificates = configured.certificates.clone();
                Authenticator::Mtls(Arc::new(move |name: &str, certificate: &[u8]| {
                    certificates
                        .get(name)
                        .is_some_and(|known| Sha256::digest(certificate)[..] == known[..])
                }))
            }
            HttpsAuthenticator::Key => Authenticator::Key(match key_pins {
                Some(KeyPinning::Registered) => {
                    register(&*store, listen, &configured.registered_keys)?;
                    KeyPins::registered(store.clone())
                }
                Some(KeyPinning::FirstUse) | None => KeyPins::first_use(store.clone()),
            }),
        })
    }

    /// The signer of the answers of an address whose bindings name the key `id` (`sign:`): the
    /// configuration's signing key of that id, or the key ring's.
    fn signer(&self, id: &str) -> Result<ResponseSigner, Refusal> {
        let seed = match self.configuration.keys.signing.get(id) {
            Some(source) => secrets::key(source, &format!("the signing key {id}"))?,
            None => self
                .stores
                .keyring()
                .ok_or_else(|| "the server holds no key ring".to_string())
                .and_then(|ring| {
                    ring.key(id, Purpose::Sign)
                        .map_err(|error| error.to_string())
                })
                .map_err(|reason| {
                    Refusal::new(
                        exit::CONFIG,
                        format!(
                            "the key \"{id}\" the bindings sign with (`sign:`) is neither a \
                             signing key of the configuration's `/keys/signing` nor one of the \
                             key ring: {reason}"
                        ),
                    )
                })?,
        };
        Ok(ResponseSigner::new(id, KeyPair::from_seed(&seed)))
    }

    /// A reference host over the store of one machine, at the numbers `bounds` its build gave it.
    fn reference_host(
        &self,
        store: &Arc<dyn MachineStore>,
        bounds: NamedBounds,
    ) -> Result<ReferenceHost<Reach>, Refusal> {
        let reach = match &self.declared.destinations {
            None => Reach::Nowhere,
            Some(destinations) => Reach::Network(Box::new(
                NetworkTransport::new(
                    policy(destinations)?,
                    NetworkSettings::bounded_by(&bounds),
                    default_provider(),
                )
                .map_err(|error| {
                    Refusal::new(
                        exit::SOFTWARE,
                        format!("the transport of the machines' requests was not made: {error:?}"),
                    )
                })?,
            )),
        };
        let mut host =
            ReferenceHost::with_kv_store(Box::new(SystemClock::new()), reach, store.clone());
        host.set_metrics(Arc::clone(&self.metrics));
        host.set_named_bounds(bounds);
        host.set_journal_store(store.clone());
        host.set_credentials(store.clone());
        host.set_exchange_store(store.clone());
        host.set_outbound_credential_store(store.clone());
        host.set_outbound_credentials(self.credentials.iter().cloned());
        host.set_audit_store(store.clone());
        host.set_audit_streams(
            self.declared
                .audit
                .iter()
                .map(|stream| {
                    (
                        stream.name.to_string(),
                        StreamPolicy {
                            checkpoint_every: stream.checkpoint_every,
                            retain_days: stream.retain_days,
                            personal: stream.personal,
                        },
                    )
                })
                .collect(),
        );
        if let Some(ring) = self.stores.keyring() {
            host.set_keyring(ring);
        }
        host.set_cose_keys(self.cose_keys()?).map_err(|reserved| {
            Refusal::new(
                exit::CONFIG,
                format!("`/keys` names a key of the key ring's own: {reserved}"),
            )
        })?;
        if let Some(exchanges) = self.declared.exchanges {
            let policy = ExchangePolicy::new(exchanges.idempotency_window_ms, exchanges.jitter_pct)
                .ok_or_else(|| {
                    Refusal::new(
                        exit::SOFTWARE,
                        format!("no exchange policy has these numbers: {exchanges:?}"),
                    )
                })?;
            host.set_exchange_policy(policy);
        }
        Ok(host)
    }

    /// Give `host` the blobs of the sessions of `part`, which hold references to them.
    fn give_blobs(&self, host: &mut ReferenceHost<Reach>, part: &Part) -> Result<(), Refusal> {
        // An upload ends with the operation that makes it. One whose process died waits as long as
        // its session does for another, past the longest time a response may take to be read.
        let longest = NetworkSettings::bounded_by(&part.bounds).timeouts.total;
        let longest = u64::try_from(longest.as_millis()).unwrap_or(u64::MAX);
        let upload_ms = self.declared.lease_ttl_ms.saturating_add(longest);
        let now_ms = self.clock.wall_ms();
        let blobs = self
            .stores
            .host_blobs(part.machine.name, upload_ms, now_ms)?;
        // The build refused a deployment that states no number for a machine that makes a blob, so
        // without one there is nothing to make.
        host.set_blobs(blobs, self.declared.blob_bytes.unwrap_or(0));
        Ok(())
    }

    /// The keys the configuration gives the documents, each secret read from where it is kept.
    fn cose_keys(&self) -> Result<CoseKeys, Refusal> {
        let keys = &self.configuration.keys;
        let named = |sources: &BTreeMap<String, SecretSource>, what: &str| {
            sources
                .iter()
                .map(|(id, source)| {
                    secrets::key(source, &format!("the {what} key {id}"))
                        .map(|key: Zeroizing<[u8; KEY_BYTES]>| (id.clone(), *key))
                })
                .collect::<Result<BTreeMap<String, [u8; KEY_BYTES]>, Refusal>>()
        };
        Ok(CoseKeys {
            signing: named(&keys.signing, "signing")?,
            symmetric: named(&keys.symmetric, "symmetric")?,
            mac: keys
                .mac
                .iter()
                .map(|(id, source)| {
                    secrets::key_of_any_length(source, &format!("the MAC key {id}"))
                        .map(|key| (id.clone(), key.to_vec()))
                })
                .collect::<Result<_, Refusal>>()?,
            trust: keys
                .trust
                .iter()
                .map(|(set, signers)| {
                    let trusted = signers
                        .iter()
                        .map(|(id, public_key)| TrustedKey {
                            id: id.clone(),
                            public_key: *public_key,
                        })
                        .collect();
                    (set.clone(), trusted)
                })
                .collect(),
        })
    }
}

/// The verifier of the proofs of a person, by the identity provider `stated` names. It asks the
/// provider for nothing yet, so one that is away stops no start.
fn verifier(stated: &IdentityConfiguration) -> Result<Arc<dyn IdentityProof>, Refusal> {
    let refused = |at: &str, why: &dyn Display| {
        Refusal::new(
            exit::CONFIG,
            format!("`/identity{at}` cannot be used: {why}"),
        )
    };
    let settings = Settings {
        issuer: stated.issuer.clone(),
        client_id: stated.client_id.clone(),
        client_secret: secrets::token(
            &stated.client_secret,
            "the client secret of the identity provider",
        )?,
        redirect: stated.redirect.clone(),
        signed_out: stated.signed_out.clone(),
        max_age_s: stated.max_age_s,
        subject: stated.subject.clone(),
        authorities: match &stated.authorities {
            Some(path) => {
                let unusable = |why: &dyn Display| {
                    refused("/authorities", &format_args!("{}: {why}", path.display()))
                };
                let text = std::fs::read(path).map_err(|error| unusable(&error))?;
                authorities(&text).map_err(|error| unusable(&error))?
            }
            None => Vec::new(),
        },
        reaching: stated
            .reaching
            .iter()
            .enumerate()
            .map(|(place, block)| {
                network(block).ok_or_else(|| {
                    refused(
                        &format!("/reaching/{place}"),
                        &format_args!("{block} is no network of an address and a prefix"),
                    )
                })
            })
            .collect::<Result<_, _>>()?,
    };
    let verifier = OpenIdConnect::new(settings, default_provider(), |fault| {
        note(Level::Error, &format_args!("{fault}"));
    })
    .map_err(|error| refused("", &error))?;
    Ok(Arc::new(verifier))
}

fn not_pooled(machine: &str, error: &PoolConfigError) -> Refusal {
    // The build judged the machine's table, so what is left is the store's: its identity did not
    // answer, it is the one of another server, or its form keeps less than the machine needs.
    Refusal::new(
        exit::SOFTWARE,
        format!("the pool of {machine} was not made: {error:?}"),
    )
}

/// Pin each name of `keys` to its registered key. A name pinned to another key already is refused:
/// the pin is what its client proves itself by, and only the operator's hand replaces one.
fn register(
    pins: &dyn PinStore,
    listen: &str,
    keys: &BTreeMap<String, [u8; KEY_BYTES]>,
) -> Result<(), Refusal> {
    for (name, key) in keys {
        let pin = KeyPins::pin_of(key);
        let held = pins
            .pin(name, &pin)
            .map_err(|failure| Refusal::new(exit::IO_ERROR, failure.to_string()))?;
        if held != pin {
            return Err(Refusal::new(
                exit::CONFIG,
                format!(
                    "the store pins {name} to another key than the one registered for it on \
                     {listen}: remove the pin to replace it"
                ),
            ));
        }
    }
    Ok(())
}

/// The policy that admits `destinations` and nothing else.
fn policy(destinations: &Destinations) -> Result<DestinationPolicy, Refusal> {
    match destinations {
        Destinations::PublicInternet => Ok(DestinationPolicy::public_internet()),
        Destinations::Only(entries) => entries
            .iter()
            .map(allowed)
            .collect::<Result<Vec<_>, _>>()
            .map(DestinationPolicy::allow_list),
    }
}

fn allowed(destination: &Destination) -> Result<AllowedDestination, Refusal> {
    destination.reaching.iter().try_fold(
        AllowedDestination::new(destination.scheme, destination.host, destination.port),
        |allowed, block| {
            network(block)
                .map(|network| allowed.reaching(network))
                .ok_or_else(|| {
                    Refusal::new(
                        exit::SOFTWARE,
                        format!("{block} is no network of an address and a prefix"),
                    )
                })
        },
    )
}

/// The network a CIDR block spells.
fn network(block: &str) -> Option<IpNetwork> {
    let (address, prefix) = block.split_once('/')?;
    IpNetwork::new(address.parse().ok()?, prefix.parse().ok()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use sce_rust_host_features::destination::Scheme;
    use sce_rust_session_store::{MemoryCredentials, SessionStore, SqliteStore, Write};

    use crate::configuration::MembersConfiguration;
    use crate::declaration::SettledValue;
    use crate::testing::Scratch;

    /// Red if a registered key is written over the pin a client already proves itself by.
    #[test]
    fn a_registered_key_never_replaces_a_pin() {
        let pins = MemoryCredentials::default();
        let keys = BTreeMap::from([("phone".to_string(), [7u8; KEY_BYTES])]);
        register(&pins, "l", &keys).expect("a name nobody pinned");
        register(&pins, "l", &keys).expect("the key it is pinned to");
        let other = BTreeMap::from([("phone".to_string(), [8u8; KEY_BYTES])]);
        let refused = register(&pins, "l", &other).expect_err("another key");
        assert_eq!(refused.status(), exit::CONFIG);
        assert!(refused.text().contains("phone"), "{refused}");
        assert_eq!(
            pins.pinned("phone").expect("a read"),
            Some(KeyPins::pin_of(&[7u8; KEY_BYTES]))
        );
    }

    /// docs/adr/0116, the amendment of 2026-12-27: a verifier is made of what the configuration
    /// states with no call to the provider, and what it cannot be made of is refused as the
    /// configuration's fault, at the member it is of. Red if a start waits for a provider, or goes
    /// on with one it could never ask.
    #[test]
    fn a_verifier_is_made_of_what_the_configuration_states() {
        let directory = std::env::temp_dir().join(format!(
            "sce-server-verifier-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&directory).expect("a scratch directory");
        let secret = directory.join("client.secret");
        sce_rust_crypto::secret_file::create(&secret, "the secret", b"abc\n").expect("a secret");
        let nothing = directory.join("nothing.pem");
        std::fs::write(&nothing, "").expect("a file of no certificate");
        let stated = IdentityConfiguration {
            // An address of documentation, at which nobody answers.
            issuer: "https://192.0.2.1/a".to_string(),
            client_id: "desk".to_string(),
            client_secret: SecretSource::File(secret),
            redirect: "https://desk.example/in".to_string(),
            signed_out: None,
            max_age_s: 3_600,
            person_ttl_ms: 1_000,
            subject: "sub".to_string(),
            authorities: None,
            reaching: vec!["10.0.0.0/8".to_string()],
        };
        assert!(verifier(&stated).is_ok());
        for (stated, says) in [
            (
                IdentityConfiguration {
                    issuer: "http://id.example".to_string(),
                    ..stated.clone()
                },
                "the issuer",
            ),
            (
                IdentityConfiguration {
                    redirect: "/in".to_string(),
                    ..stated.clone()
                },
                "the redirect",
            ),
            (
                IdentityConfiguration {
                    reaching: vec!["10.0.0.0/8".to_string(), "10.0.0.0".to_string()],
                    ..stated.clone()
                },
                "/identity/reaching/1",
            ),
            (
                IdentityConfiguration {
                    authorities: Some(nothing),
                    ..stated.clone()
                },
                "/identity/authorities",
            ),
            (
                IdentityConfiguration {
                    client_secret: SecretSource::File(directory.join("no.secret")),
                    ..stated.clone()
                },
                "the client secret",
            ),
        ] {
            let Err(refused) = verifier(&stated) else {
                panic!("{says}: a verifier was made");
            };
            assert_eq!(refused.status(), exit::CONFIG, "{refused}");
            assert!(refused.text().contains(says), "{says}: {refused}");
        }
        std::fs::remove_dir_all(directory).expect("the scratch directory");
    }

    /// A server of one machine that keeps a directory, whose document settles the issuer of its
    /// persons.
    const DIRECTORY: Declaration = Declaration {
        name: "desk",
        lease_ttl_ms: 1_500,
        renew_every_ms: 500,
        sealed: false,
        keyring: false,
        stop_within_ms: 5_000,
        read_every_ms: None,
        listeners: &[],
        people: &[],
        members: &[],
        settled: &[SettledValue {
            name: IDENTITY_ISSUER,
            machine: "provider",
            value: "issuer",
        }],
        destinations: None,
        exchanges: None,
        credentials: &[],
        audit: &[],
        blob_bytes: None,
        keys: false,
        seams: &[],
        seam_threads: None,
    };

    /// The server over the store of `scratch`, once the values `given` were read, with `settled` in
    /// its configuration.
    fn brought(scratch: &Scratch, settled: &str, given: &str) -> Result<Assembly, Refusal> {
        static DECLARED: Declaration = DIRECTORY;
        let text = format!(r#"{{"owner": "a", "store": "s.db", "settled": {settled}}}"#);
        let configuration = Configuration::read(&text, scratch.directory(), &DECLARED)
            .unwrap_or_else(|error| panic!("{error}"));
        let mut assembly = Assembly::open(&DECLARED, configuration, scratch.directory())?;
        assembly.deployment("provider", given, |_| Ok::<(), String>(()))?;
        Ok(assembly)
    }

    /// Keep a session of the machine in the store of `scratch`.
    fn serve_once(scratch: &Scratch) {
        let store = SqliteStore::open(scratch.path("s.db"))
            .expect("the store")
            .of_machine("provider");
        let lease = store.acquire("k", "a", 60_000, 0).expect("a lease");
        store
            .write("k", &Write::put(b"kept", None, 0, lease.fence))
            .expect("a session");
    }

    /// docs/adr/0116, the amendment of 2026-12-27: the store holds every later start to the values
    /// its machines' documents settle, and an operator changes one by the one it replaces. Red if a
    /// server serves over a store made under another value, if the refusal leaves out either value or
    /// what to write, or if the same configuration is refused once the change is made.
    #[test]
    fn a_store_holds_a_server_to_the_values_its_documents_settle() {
        let scratch = Scratch::new("settled");
        let of = |issuer: &str| format!(r#"{{"address": "a", "issuer": "{issuer}"}}"#);
        let start = |settled: &str, given: &str| brought(&scratch, settled, given)?.settle();
        start("{}", &of("https://id.example/a")).expect("the first start");
        start("{}", &of("https://id.example/typo")).expect("nothing was made under it");
        start("{}", &of("https://id.example/a")).expect("nothing was made under it");
        serve_once(&scratch);
        start("{}", &of("https://id.example/a")).expect("the value the store holds");
        let refused = start("{}", &of("https://id.example/b")).expect_err("another value");
        assert_eq!(refused.status(), exit::CONFIG);
        for says in [
            "`issuer` of provider is \"https://id.example/b\"",
            "under \"https://id.example/a\"",
            "state \"https://id.example/a\" again",
            r#""settled": {"identity.issuer": {"replaces": "https://id.example/a"}}"#,
            "every instance that acts for a person ends",
        ] {
            assert!(refused.text().contains(says), "{says}: {refused}");
        }
        let replacing = r#"{"identity.issuer": {"replaces": "https://id.example/a"}}"#;
        start(replacing, &of("https://id.example/b")).expect("a change on purpose");
        start(replacing, &of("https://id.example/b")).expect("the same configuration again");
        let refused = start("{}", &of("")).expect_err("no value");
        assert_eq!(refused.status(), exit::CONFIG);
        assert!(refused.text().contains("`/issuer` is empty"), "{refused}");
    }

    /// docs/adr/0117, point 10 of the amendment of 2026-12-27: a session is built to hold as many
    /// instances as deploy.yaml states, so a program built for fewer does not serve over it, and is
    /// told how to take fewer. Red if it starts and its sessions do not load, if the refusal leaves
    /// out a number or the way out, or if a store no session is kept in holds a deployment to its
    /// first number.
    #[test]
    fn a_store_whose_sessions_were_built_for_more_instances_refuses_fewer() {
        let scratch = Scratch::new("capacity");
        let start = |most: u32| {
            let mut assembly = brought(&scratch, "{}", r#"{"issuer": "https://id.example/a"}"#)?;
            assembly.settle_capacity("provider", "phone", most);
            assembly.settle()
        };
        start(8).expect("the first start");
        start(4).expect("no session was built for eight");
        start(8).expect("a greater number");
        serve_once(&scratch);
        start(8).expect("the number the sessions were built for");
        start(9).expect("a greater number over sessions");
        let refused = start(4).expect_err("fewer over sessions");
        assert_eq!(refused.status(), exit::CONFIG);
        for says in [
            "`max_instances` of phone in deploy.yaml is 4",
            "sessions of provider that were built to hold 9",
            "`max_instances: 9` in deploy.yaml",
            r#""members": {"phone": {"max_instances": 4}}"#,
        ] {
            assert!(refused.text().contains(says), "{says}: {refused}");
        }
    }

    /// docs/adr/0117, point 10 of the amendment of 2026-12-27: what a configuration states of the
    /// members bounds them, and what it leaves out is the deployment's. Red if either is not read.
    #[test]
    fn the_members_are_held_to_the_smaller_terms_of_the_configuration() {
        const DEPLOYED: Terms = Terms {
            lease_ms: 60_000,
            provisional_ms: 1_000,
            max_members: 8,
            proof_required: false,
        };
        let scratch = Scratch::new("members-terms");
        let mut assembly =
            brought(&scratch, "{}", r#"{"issuer": "https://id.example/a"}"#).expect("a server");
        assert_eq!(assembly.terms_of("phone", DEPLOYED), DEPLOYED);
        assembly.configuration.members.insert(
            "phone".to_string(),
            MembersConfiguration {
                lease_ms: Some(5_000),
                max_instances: Some(2),
            },
        );
        assert_eq!(
            assembly.terms_of("phone", DEPLOYED),
            Terms {
                lease_ms: 5_000,
                max_members: 2,
                ..DEPLOYED
            }
        );
        assert_eq!(assembly.terms_of("tablet", DEPLOYED), DEPLOYED);
    }

    /// The issuer a server judges proofs by and the one its directory is of are one. Red if a server
    /// starts with two, which ends nobody the directory says is gone and says nothing of it.
    #[test]
    fn a_server_whose_proofs_and_directory_name_two_issuers_is_refused() {
        let scratch = Scratch::new("two-issuers");
        let given = r#"{"address": "a", "issuer": "https://id.example/a"}"#;
        let mut assembly = brought(&scratch, "{}", given).expect("a server");
        let mut proves = |issuer: &str| {
            assembly.brought.truncate(1);
            assembly.configuration.identity = Some(IdentityConfiguration {
                issuer: issuer.to_string(),
                client_id: "desk".to_string(),
                client_secret: SecretSource::Variable("NONE".to_string()),
                redirect: "https://desk.example/in".to_string(),
                signed_out: None,
                max_age_s: 1,
                person_ttl_ms: 1,
                subject: "sub".to_string(),
                authorities: None,
                reaching: Vec::new(),
            });
            assembly.settle_identity("rooms");
            assembly.settle()
        };
        let refused = proves("https://id.example/b").expect_err("two issuers");
        assert_eq!(refused.status(), exit::CONFIG);
        for says in [
            "`issuer` of provider",
            "`/identity/issuer` of the configuration",
        ] {
            assert!(refused.text().contains(says), "{says}: {refused}");
        }
        proves("https://id.example/a").expect("one issuer");
    }

    #[test]
    fn a_destination_reaches_the_networks_it_names() {
        const INTERNAL: Destination = Destination {
            scheme: Scheme::Https,
            host: "127.0.0.1",
            port: 8443,
            reaching: &["127.0.0.0/8"],
        };
        const CLOSED: Destination = Destination {
            reaching: &[],
            ..INTERNAL
        };
        let open = policy(&Destinations::Only(&[INTERNAL])).expect("a policy");
        assert!(open.admit("https", "127.0.0.1", 8443).is_ok());
        assert!(open.admit("https", "127.0.0.1", 8444).is_err());
        let closed = policy(&Destinations::Only(&[CLOSED])).expect("a policy");
        assert!(closed.admit("https", "127.0.0.1", 8443).is_err());
        assert_eq!(network("10.0.0.0"), None);
        assert_eq!(network("10.0.0.0/33"), None);
    }
}
