// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The life of a server program: its one argument, the start, the serving, and the orderly stop.

use std::io::ErrorKind;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rustls_pki_types::pem::PemObject;
use rustls_pki_types::{CertificateDer, PrivateKeyDer};
use sce_rust_mesh::health::Health;
use sce_rust_mesh::https::server::server_tls;
use sce_rust_mesh::tls::{authorities, ServerConfig};
use sce_rust_tls::default_provider;
use tokio::net::TcpListener;
use tokio::runtime::Runtime;

use crate::assembly::{Assembly, Door, DoorServer, Standing};
use crate::configuration::{Configuration, ListenerConfiguration, SecretSource};
use crate::declaration::Declaration;
use crate::exit::{self, Refusal};
use crate::observe::{self, note, Level};
use crate::pace::Pace;
use crate::pools::{keep_running, report_stop, Keeper, Timing};
use crate::runs::RUNNERS;
use crate::secrets;

/// How often the entries of the audit log older than their stream keeps them are deleted.
const RETAIN_EVERY: Duration = Duration::from_secs(86_400);

/// Why a server that was serving is to stop.
enum Ended {
    /// It was told to, by a signal.
    Told,
    /// A listener took no connection more.
    Listener { listen: String, reason: String },
    /// A thread of a machine ended by itself.
    Thread { machine: &'static str },
}

/// Run the server `declared`, its machines put together by `assemble`, until it is told to stop.
/// This is the whole of a generated program's `main`: what it returns is the status the process
/// exits with ([`crate::exit`]).
pub fn run(
    declared: &'static Declaration,
    assemble: impl FnOnce(&mut Assembly) -> Result<(), Refusal>,
) -> ExitCode {
    match served(declared, assemble) {
        Ok(()) => ExitCode::from(exit::OK),
        Err(refusal) => {
            note(Level::Error, &format_args!("{}: {refusal}", declared.name));
            ExitCode::from(refusal.status())
        }
    }
}

fn served(
    declared: &'static Declaration,
    assemble: impl FnOnce(&mut Assembly) -> Result<(), Refusal>,
) -> Result<(), Refusal> {
    let path = argument(declared.name, std::env::args_os().skip(1))?;
    let (configuration, directory) = configured(&path, declared)?;
    let mut assembly = Assembly::open(declared, configuration, &directory)?;
    assemble(&mut assembly)?;
    assembly.settle()?;
    assembly.admit_persons()?;
    serve(assembly)
}

/// The one argument of the program: the path of its configuration.
fn argument(
    name: &str,
    mut arguments: impl Iterator<Item = std::ffi::OsString>,
) -> Result<PathBuf, Refusal> {
    match (arguments.next(), arguments.next()) {
        (Some(path), None) => Ok(PathBuf::from(path)),
        _ => Err(Refusal::new(
            exit::USAGE,
            format!("usage: {name} <configuration.json>"),
        )),
    }
}

/// The configuration in the file at `path`, and the directory it is in.
fn configured(path: &Path, declared: &Declaration) -> Result<(Configuration, PathBuf), Refusal> {
    let refused = |reason: String| {
        Refusal::new(
            exit::CONFIG,
            format!("the configuration {}: {reason}", path.display()),
        )
    };
    let text = std::fs::read_to_string(path).map_err(|error| refused(error.to_string()))?;
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let configuration = Configuration::read(&text, &directory, declared)
        .map_err(|error| refused(error.to_string()))?;
    Ok((configuration, directory))
}

/// Serve what `assembly` holds until it is told to stop, and stop it in order.
fn serve(assembly: Assembly) -> Result<(), Refusal> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| {
            Refusal::new(
                exit::SOFTWARE,
                format!("the server's runtime did not start: {error}"),
            )
        })?;
    let (told, ended) = mpsc::channel::<Ended>();
    // Before anything is served, so that a stop asked for while it starts is not lost.
    listen_for_stops(&runtime, told.clone())?;
    let taken = open_doors(&runtime, &assembly, &told)?;
    serve_observations(&runtime, &assembly)?;
    let keepers = start_keepers(&assembly, &told)?;
    #[cfg(feature = "failpoints")]
    if let Some(watched) = &assembly.watched {
        watched.serving(&taken);
    }
    for (listen, address) in &taken {
        note(
            Level::Info,
            &format_args!("{}: serving {listen} on {address}", assembly.declared.name),
        );
    }

    // A program holds a sender of its own, so the wait ends by what ended it and by nothing else.
    let ended = loop {
        retain(&assembly);
        match ended.recv_timeout(RETAIN_EVERY) {
            Ok(ended) => break ended,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break Ended::Told,
        }
    };
    drop(told);
    stop(assembly, runtime, keepers);
    match ended {
        Ended::Told => Ok(()),
        Ended::Listener { listen, reason } => Err(Refusal::new(
            exit::UNAVAILABLE,
            format!("the listener of {listen} ended: {reason}"),
        )),
        Ended::Thread { machine } => Err(Refusal::new(
            exit::SOFTWARE,
            format!("a thread that keeps {machine} ended by itself"),
        )),
    }
}

/// Tell `told` of each signal that asks the process to stop.
#[cfg(unix)]
fn listen_for_stops(runtime: &Runtime, told: Sender<Ended>) -> Result<(), Refusal> {
    use tokio::signal::unix::{signal, SignalKind};
    let _entered = runtime.enter();
    let installed = signal(SignalKind::terminate())
        .and_then(|terminate| Ok((terminate, signal(SignalKind::interrupt())?)));
    let (mut terminate, mut interrupt) = installed.map_err(|error| {
        Refusal::new(
            exit::SOFTWARE,
            format!("the signals that stop the server were not taken: {error}"),
        )
    })?;
    runtime.spawn(async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
        // A server that ended for another reason is past being told.
        let _ = told.send(Ended::Told);
    });
    Ok(())
}

#[cfg(not(unix))]
fn listen_for_stops(runtime: &Runtime, told: Sender<Ended>) -> Result<(), Refusal> {
    runtime.spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            let _ = told.send(Ended::Told);
        }
    });
    Ok(())
}

/// Take every address of the machines, and serve each. The addresses taken, by their `listen`.
fn open_doors(
    runtime: &Runtime,
    assembly: &Assembly,
    told: &Sender<Ended>,
) -> Result<Vec<(&'static str, SocketAddr)>, Refusal> {
    // Every address is taken before one is served, so a server that does not start answered no one.
    let mut opened = Vec::with_capacity(assembly.doors.len());
    for Door { listen, server, .. } in &assembly.doors {
        let configured = assembly.configuration.listeners.get(*listen);
        let address = configured
            .and_then(|configured| configured.address.as_deref())
            .unwrap_or(listen);
        let (listener, taken) = take(runtime, address)?;
        let tls = match configured {
            Some(configured) => tls_of(configured)?,
            None => None,
        };
        if tls.is_none() && !taken.ip().is_loopback() {
            return Err(Refusal::new(
                exit::CONFIG,
                format!(
                    "{listen} is taken on {taken}, which other machines reach, and its \
                     configuration states no `certificate`"
                ),
            ));
        }
        opened.push((*listen, taken, listener, tls, server.clone()));
    }
    let mut taken = Vec::with_capacity(opened.len());
    for (listen, address, listener, tls, server) in opened {
        taken.push((listen, address));
        let told = told.clone();
        runtime.spawn(async move {
            let ended = server.serve(listener, tls).await;
            // `Interrupted` is the end of a server that was stopped.
            if ended.kind() != ErrorKind::Interrupted {
                let _ = told.send(Ended::Listener {
                    listen: listen.to_string(),
                    reason: ended.to_string(),
                });
            }
        });
    }
    Ok(taken)
}

/// Take `address` for a listener.
fn take(runtime: &Runtime, address: &str) -> Result<(TcpListener, SocketAddr), Refusal> {
    let unavailable = |error: std::io::Error| {
        Refusal::new(
            exit::UNAVAILABLE,
            format!("the address {address} was not taken: {error}"),
        )
    };
    let listener = runtime
        .block_on(TcpListener::bind(address))
        .map_err(unavailable)?;
    let taken = listener.local_addr().map_err(unavailable)?;
    Ok((listener, taken))
}

/// The TLS of an address, for one whose configuration states a certificate.
fn tls_of(configured: &ListenerConfiguration) -> Result<Option<Arc<ServerConfig>>, Refusal> {
    let Some(files) = &configured.certificate else {
        return Ok(None);
    };
    let unusable = |path: &Path, reason: &dyn std::fmt::Display| {
        Refusal::new(exit::CONFIG, format!("{}: {reason}", path.display()))
    };
    let read = |path: &Path| std::fs::read(path).map_err(|error| unusable(path, &error));
    let chain = CertificateDer::pem_slice_iter(&read(&files.chain)?)
        .map(|certificate| certificate.map(|certificate| certificate.as_ref().to_vec()))
        .collect::<Result<Vec<Vec<u8>>, _>>()
        .map_err(|error| unusable(&files.chain, &error))?;
    if chain.is_empty() {
        return Err(unusable(&files.chain, &"holds no certificate"));
    }
    let key = secrets::held(
        &SecretSource::File(files.key.clone()),
        "the certificate's private key",
    )?;
    let key = PrivateKeyDer::from_pem_slice(&key).map_err(|error| unusable(&files.key, &error))?;
    let clients = configured
        .client_authorities
        .as_deref()
        .map(|path| authorities(&read(path)?).map_err(|error| unusable(path, &error)))
        .transpose()?;
    server_tls(
        chain,
        key.secret_der().to_vec(),
        clients,
        default_provider(),
    )
    .map(Some)
    .map_err(|error| unusable(&files.chain, &error))
}

/// Serve the metrics and the health checks, when the configuration states an address for them.
fn serve_observations(runtime: &Runtime, assembly: &Assembly) -> Result<(), Refusal> {
    let (Some(address), Some(metrics)) = (
        assembly.configuration.metrics.as_deref(),
        &assembly.exposition,
    ) else {
        return Ok(());
    };
    let (listener, taken) = take(runtime, address)?;
    let machines: Vec<_> = assembly
        .standing
        .iter()
        .map(|standing| Arc::clone(&standing.machine))
        .collect();
    let servers: Vec<DoorServer> = assembly
        .doors
        .iter()
        .map(|door| door.server.clone())
        .collect();
    let health = move || {
        let whole = Health {
            accepting: true,
            stopping: false,
            store_reachable: true,
        };
        let pools = machines.iter().map(|machine| machine.health());
        let doors = servers.iter().map(DoorServer::health);
        pools.chain(doors).fold(whole, Health::and)
    };
    runtime.spawn(observe::serve(
        listener,
        observe::Observed {
            metrics: Arc::clone(metrics),
            health: Arc::new(health),
        },
    ));
    note(
        Level::Info,
        &format_args!("{}: metrics on {taken}", assembly.declared.name),
    );
    Ok(())
}

/// A thread of a machine: when it ends by itself, as one that panicked does, the server is told,
/// since a machine whose clock stands still would go on answering and send nothing that came due.
struct Alive {
    machine: &'static str,
    pace: Arc<Pace>,
    told: Sender<Ended>,
}

impl Drop for Alive {
    fn drop(&mut self) {
        if !self.pace.stopping() {
            let _ = self.told.send(Ended::Thread {
                machine: self.machine,
            });
        }
    }
}

/// Start the threads that keep the time of each machine and those that run what they hand out. The
/// keepers, which a stop joins; the others end with the process, since one may hold a session whose
/// operation takes longer than a stop may.
fn start_keepers(
    assembly: &Assembly,
    told: &Sender<Ended>,
) -> Result<Vec<std::thread::JoinHandle<()>>, Refusal> {
    let refused = |error: std::io::Error| {
        Refusal::new(exit::SOFTWARE, format!("a thread did not start: {error}"))
    };
    let timing = Timing {
        read_every: assembly.declared.read_every_ms.map(Duration::from_millis),
        renew_every: Duration::from_millis(assembly.declared.renew_every_ms),
    };
    let mut keepers = Vec::with_capacity(assembly.standing.len() * Keeper::EVERY.len());
    for Standing {
        name,
        machine,
        pace,
        runs,
    } in &assembly.standing
    {
        let alive = || Alive {
            machine: name,
            pace: Arc::clone(pace),
            told: told.clone(),
        };
        for _ in 0..RUNNERS {
            let (alive, machine, runs) = (alive(), Arc::clone(machine), Arc::clone(runs));
            std::thread::Builder::new()
                .name(format!("{name} run"))
                .spawn(move || {
                    let _alive = alive;
                    keep_running(&*machine, &runs);
                })
                .map_err(refused)?;
        }
        for keeper in Keeper::EVERY {
            let (alive, machine, clock) = (alive(), Arc::clone(machine), assembly.clock);
            keepers.push(
                std::thread::Builder::new()
                    .name(format!("{name} {}", keeper.name()))
                    .spawn(move || keeper.keep(&*machine, &alive.pace, clock, timing))
                    .map_err(refused)?,
            );
        }
    }
    Ok(keepers)
}

/// Delete the entries of the audit log older than their stream keeps them: at the start and every
/// [`RETAIN_EVERY`] after it. The streams are the server's, so one host's pass is every machine's.
fn retain(assembly: &Assembly) {
    if assembly.declared.audit.is_empty() {
        return;
    }
    let Some(host) = assembly.hosts.first() else {
        return;
    };
    let kept = host
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .audit_retain(assembly.clock.wall_ms());
    if let Err(failure) = kept {
        note(
            Level::Error,
            &format_args!("the audit log's retention failed: {failure}"),
        );
    }
}

/// Stop in order (docs/SCE_SERVER_DEPLOY.md, section 4.1), within the declaration's
/// `stop_within_ms`: the addresses first, so nothing more arrives, then the threads that keep the
/// machines' time, then the pools, which save every session clean, then the audit log, whose
/// streams' heads are signed.
fn stop(assembly: Assembly, runtime: Runtime, keepers: Vec<std::thread::JoinHandle<()>>) {
    let within = Duration::from_millis(assembly.declared.stop_within_ms);
    let deadline = Instant::now() + within;
    // Half of the time is the sessions': an exchange that lasts past the other half is cut short,
    // and its client carries it again, where a session not saved restores as after a crash.
    let stopping: Vec<_> = assembly
        .doors
        .iter()
        .map(|door| {
            let server = door.server.clone();
            (
                door.listen,
                runtime.spawn(async move { server.stop(within / 2).await }),
            )
        })
        .collect();
    for (listen, stopped) in stopping {
        if !runtime.block_on(stopped).unwrap_or(false) {
            note(
                Level::Warning,
                &format_args!("exchanges of {listen} were in flight at the stop"),
            );
        }
    }
    for standing in &assembly.standing {
        standing.pace.stop();
        standing.runs.close();
    }
    for keeper in keepers {
        // One that panicked was told of when it ended.
        let _ = keeper.join();
    }
    let mut saved = 0;
    let mut not_saved = 0;
    for standing in &assembly.standing {
        let report = standing.machine.stop(deadline);
        report_stop(standing.name, &report);
        saved += report.saved.len();
        not_saved += report.not_saved.len();
    }
    if let Some(host) = assembly
        .hosts
        .first()
        .filter(|_| !assembly.declared.audit.is_empty())
    {
        let signed = host
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .audit_stop(assembly.clock.wall_ms());
        if let Err(error) = signed {
            note(
                Level::Error,
                &format_args!("the heads of the audit log were not signed: {error}"),
            );
        }
    }
    note(
        Level::Info,
        &format_args!(
            "{}: stopped, {saved} sessions saved and {not_saved} not",
            assembly.declared.name
        ),
    );
    #[cfg(feature = "failpoints")]
    if let Some(watched) = &assembly.watched {
        watched.stopped(saved as u64, not_saved as u64);
    }
    // Neither waits for what outlasted the stop: a call of a seam that runs, or an exchange.
    std::mem::forget(assembly.calls);
    runtime.shutdown_background();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;

    #[test]
    fn a_program_takes_one_argument() {
        let given = |arguments: &[&str]| {
            argument("desk", arguments.iter().map(OsString::from)).map_err(|error| error.status())
        };
        assert_eq!(given(&["a.json"]), Ok(PathBuf::from("a.json")));
        assert_eq!(given(&[]), Err(exit::USAGE));
        assert_eq!(given(&["a.json", "b.json"]), Err(exit::USAGE));
    }
}
