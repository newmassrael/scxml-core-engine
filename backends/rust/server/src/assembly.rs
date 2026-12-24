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

use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_crypto::keyring::Purpose;
use sce_rust_crypto::Zeroizing;
use sce_rust_host_features::destination::{AllowedDestination, DestinationPolicy, IpNetwork};
use sce_rust_host_features::{
    CoseKeys, ExchangePolicy, NamedBounds, ReferenceHost, SeamCallThreads, Shared, StreamPolicy,
    SystemClock, TrustedKey,
};
use sce_rust_host_http::{NetworkSettings, NetworkTransport};
use sce_rust_mesh::https::server::{
    Authenticator, HttpsServer, KeyPins, Listening, PinStore, ServerSettings, StoredTokens,
};
use sce_rust_mesh::https::signature::ResponseSigner;
use sce_rust_mesh::peers::{HttpsAuthenticator, Machine, PeerLink};
use sce_rust_mesh::pool::{Pool, PoolConfig, PoolConfigError};
use sce_rust_mesh::queues::Queues;
use sce_rust_mesh::served::Served;
use sce_rust_metrics::openmetrics::OpenMetrics;
use sce_rust_metrics::Metrics;
use sce_rust_runtime::json::Value;
use sce_rust_runtime::saved_state::PersistentPolicy;
use sce_rust_runtime::StatePolicy;
use sce_rust_tls::default_provider;
use sha2::{Digest, Sha256};

use crate::clock::ServerClock;
use crate::configuration::{Configuration, ListenerConfiguration, SecretSource, KEY_BYTES};
use crate::declaration::{Declaration, Destination, Destinations, KeyPinning, Listener};
use crate::exit::{self, Refusal};
use crate::pace::Pace;
use crate::pools::{Edge, Kept, Outgoing, Serving};
use crate::runs::Runs;
use crate::seam::SeamWorld;
use crate::secrets;
use crate::sessions::{Reach, Sessions};
use crate::stores::{MachineStore, PoolStore, Stores};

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

/// An address the server takes, and the https server behind it.
pub(crate) struct Door {
    pub(crate) listen: &'static str,
    pub(crate) server: HttpsServer,
}

/// A server program being put together. See the module documentation.
pub struct Assembly {
    pub(crate) declared: &'static Declaration,
    pub(crate) configuration: Configuration,
    /// The directory of the configuration file, from which its relative paths are taken.
    directory: PathBuf,
    pub(crate) clock: ServerClock,
    stores: Stores,
    pub(crate) exposition: Option<Arc<OpenMetrics>>,
    metrics: Arc<dyn Metrics>,
    queues: Arc<Queues>,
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
            exposition,
            queues: Queues::observed(Arc::clone(&metrics)),
            metrics,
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
        W::open(self.configuration.seams.get(seam).unwrap_or(&Value::Null)).map_err(|reason| {
            Refusal::new(
                exit::CONFIG,
                format!("`/seams/{seam}` opens no world: {reason}"),
            )
        })
    }

    /// The values a deployment supplies the machine `machine` (docs/adr/0109, D12), read by
    /// `read` from the text its build embedded (deploy.yaml's `config:`).
    pub fn deployment<D, E: Display>(
        &self,
        machine: &str,
        text: &str,
        read: impl FnOnce(&str) -> Result<D, E>,
    ) -> Result<D, Refusal> {
        read(text).map_err(|refusal| {
            Refusal::new(
                exit::CONFIG,
                format!("the deployment's values of {machine} were not read: {refusal}"),
            )
        })
    }

    /// [`Self::deployment`], from the file `path` (deploy.yaml's `config_file:`), a relative path
    /// taken from the directory of the server's configuration.
    pub fn deployment_file<D, E: Display>(
        &self,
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
        let machine = part.machine;
        let store = self.stores.of(machine.name);
        let operations = part
            .operations
            .then(|| self.reference_host(&store, part.bounds))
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
        for listener in self.declared.listeners {
            if let Some(listening) = Listening::on(&machine, listener.listen) {
                let listening = Arc::new(listening);
                let server = self.https_server(listener, &listening, edge.clone())?;
                doors.push((listener.listen, listening, server));
            }
        }
        let outgoing = Outgoing {
            ways: doors
                .iter()
                .map(|(_, listening, server)| (Arc::clone(listening), server.transport()))
                .collect(),
            #[cfg(feature = "failpoints")]
            watched: self.watched.clone(),
        };

        let config = PoolConfig {
            owner: self.configuration.owner.clone(),
            lease_ttl_ms: self.declared.lease_ttl_ms,
            renew_every_ms: self.declared.renew_every_ms,
        };
        let (clock, metrics) = (self.clock, Arc::clone(&self.metrics));
        let over_store = machine
            .peers
            .iter()
            .any(|peer| matches!(peer.link, PeerLink::Store { .. }));
        let publishes = machine
            .sessions
            .is_some_and(|sessions| !sessions.subscribable.is_empty());
        let kept: Arc<dyn PoolStore> = store;
        // A pool that publishes writes its values through a store of its own, which no point is
        // wrapped around: a program asked to be watched there would say less than it did.
        #[cfg(feature = "failpoints")]
        if publishes && self.watched.is_some() {
            return Err(Refusal::new(
                exit::CONFIG,
                format!(
                    "{} publishes values, and no failpoint is on their store: unset {}",
                    machine.name,
                    crate::failpoints::VARIABLE
                ),
            ));
        }
        #[cfg(feature = "failpoints")]
        let kept = crate::failpoints::watching(&self.watched, kept);
        let pool = if over_store {
            Pool::over_store(
                machine,
                config,
                factory,
                kept.clone(),
                Arc::clone(&self.queues),
                outgoing,
                clock,
                metrics,
            )
        } else if publishes {
            let values = self.stores.publishing(machine.name).ok_or_else(|| {
                Refusal::new(
                    exit::SOFTWARE,
                    format!(
                        "{} publishes values, which a sealed store does not keep",
                        machine.name
                    ),
                )
            })?;
            Pool::observed_publishing(machine, config, factory, values, outgoing, clock, metrics)
        } else if machine.open_peers.is_empty() {
            Pool::observed(
                machine,
                config,
                factory,
                kept.clone(),
                outgoing,
                clock,
                metrics,
            )
        } else {
            Pool::observed_with_members(
                machine,
                config,
                factory,
                kept.clone(),
                outgoing,
                clock,
                metrics,
            )
        }
        .map_err(|error| not_pooled(machine.name, &error))?;
        let follows = machine
            .sessions
            .is_some_and(|sessions| !sessions.follows.journals.is_empty());
        let pool = if follows {
            pool.follow_from(kept.clone())
        } else {
            pool
        };

        for (listen, _, server) in doors {
            if let Some(outboxes) = pool.outboxes() {
                server.keep_outboxes(Arc::clone(outboxes));
            }
            if !machine.open_peers.is_empty() {
                server.keep_members(kept.clone(), &machine);
            }
            if let Some(values) = pool.values() {
                server.keep_subscriptions(Arc::clone(values), &machine);
            }
            self.doors.push(Door { listen, server });
        }
        if over_store {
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

    /// The https server of the address `listener` declares, for the bindings `listening` states.
    fn https_server(
        &self,
        listener: &Listener,
        listening: &Arc<Listening>,
        edge: Edge,
    ) -> Result<HttpsServer, Refusal> {
        let configured = self
            .configuration
            .listeners
            .get(listener.listen)
            .cloned()
            .unwrap_or_default();
        let settings = ServerSettings {
            signer: listening.sign.map(|id| self.signer(id)).transpose()?,
            ..configured.bounds.over(listening.settings.clone())
        };
        let admits = Arc::clone(listening);
        HttpsServer::observed(
            settings,
            self.authenticator(listener, &configured)?,
            move |name: &str| admits.admits(name),
            edge,
            Arc::clone(&self.metrics),
        )
        .map_err(|error| {
            Refusal::new(
                exit::SOFTWARE,
                format!(
                    "the https server of {} was not made: {error}",
                    listener.listen
                ),
            )
        })
    }

    /// The check of who may claim a name on the address `listener` declares.
    fn authenticator(
        &self,
        listener: &Listener,
        configured: &ListenerConfiguration,
    ) -> Result<Authenticator, Refusal> {
        let store = self.stores.of("");
        Ok(match listener.authenticator {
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
            HttpsAuthenticator::Key => Authenticator::Key(match listener.key_pins {
                Some(KeyPinning::Registered) => {
                    register(&*store, listener.listen, &configured.registered_keys)?;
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
    ) -> Result<Shared<Reach>, Refusal> {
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
        Ok(Arc::new(Mutex::new(host)))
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

fn not_pooled(machine: &str, error: &PoolConfigError) -> Refusal {
    // The build judged the machine's table, so what is left is the store's: its identity did not
    // answer, or it is the one of another server.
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
    use sce_rust_session_store::MemoryCredentials;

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
