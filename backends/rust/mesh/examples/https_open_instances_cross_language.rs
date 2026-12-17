// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The cross-language test of an instance of an open machine (docs/adr/0181, step 7): an instance
//! of `phone` whose core is Rust's and one whose router is the generated C++ one each run one
//! scenario against the Rust server `https_open_instances`, under each authenticator both are
//! built for, and what the server saw and what each instance was told, each written in one
//! vocabulary, are held to the same lists ([`SAW`] and [`TOLD`]).
//!
//! The scenario: the instance joins and asks `service.request.look`, which is answered; it asks
//! `service.request.wait`, which the server never answers, and once the server saw that, the
//! incarnation of the instance is ended in the server's store (the line `end phone/a1` on the
//! server's standard input); the instance is fenced, is told that what it waited on has an unknown
//! outcome (SCE_MESH.md section 16.7 row 20), joins anew and asks `service.request.look` again,
//! which is answered under the next incarnation.
//!
//! `https_open_instances_cross_language --cpp <authenticator>=<program> ...` runs the scenario,
//! for each of `bearer`, `install` and `key` a C++ instance is named for, with the Rust
//! instance and with that C++ instance, each against a server of its own, and exits non-zero when
//! any run saw or was told other than the lists say. The server is the program
//! `https_open_instances` beside this one; ctest `mesh_https_open_instance_cross_language`
//! builds both and the C++ instances (`tests/mesh/open_instances`). `mtls` is not among the
//! authenticators: its server's check names no pair yet (docs/adr/0181, D5).
//!
//! `https_open_instances_cross_language instance <authenticator> <base> <token>` is the Rust
//! instance. It prints what it was told, a line each: `end <invoke id> ok|failed` for a request
//! that ended, `raise <event> <data>` for an event raised. The C++ instance
//! (`tests/mesh/open_instances/OpenInstance.cpp`) prints lines of the second kind alone: its
//! requests are `<send>`s, and their answers are events.

use std::collections::{BTreeMap, HashMap};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, ExitCode, Stdio};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sce_rust_crypto::ed25519::KeyPair;
use sce_rust_mesh::endpoint::{Endpoint, EngineCall, Environment, MESH_RPC_INVOKE_TYPE};
use sce_rust_mesh::https::adapter::{AdapterSettings, HyperTransport, ProxyPolicy};
use sce_rust_mesh::https::client::{ClientSettings, HttpsClient, HttpsClientTransport};
use sce_rust_mesh::https::signature::RequestSigner;
use sce_rust_mesh::https::Credential;
use sce_rust_mesh::inbound::Delivery;
use sce_rust_mesh::link::{deliver, LinkEvent};
use sce_rust_mesh::reconnect::Backoff;
use sce_rust_mesh::router::{PeerConfig, Responders, Router};
use sce_rust_mesh::rpc::MESH_EVENT_PARAM;
use sce_rust_runtime::HostInvokeRequest;
use serde_json::Value;

/// The authenticators the scenario runs under, in the order it runs them.
const AUTHENTICATORS: [&str; 3] = ["bearer", "install", "key"];

/// The open machine the instance is one of, and the machine that serves it.
const OPEN: &str = "phone";
const SERVER: &str = "cloud";

/// The instance's id, and the member the server binds it as.
const INSTANCE: &str = "a1";
const MEMBER: &str = "phone/a1";

/// The request the server answers, and the one it leaves waiting.
const LOOK: &str = "service.request.look";
const WAIT: &str = "service.request.wait";

/// The longest one step of the scenario may take.
const STEP: Duration = Duration::from_secs(30);

/// The installation secret and the key seed of the Rust instance: each server pins the first it
/// is shown, and each run has a server of its own.
const INSTALL_SECRET: [u8; 32] = [0x5a; 32];
const KEY_SEED: [u8; 32] = [0x4b; 32];

/// What the server saw of either instance, each incarnation by the order it first appeared in.
/// The request left waiting was taken once, before the fence, and never again.
const SAW: [&str; 6] = [
    "confirmed 1",
    "saw 1 service.request.look RpcRequest instance=a1 sequence_no=none",
    "saw 1 service.request.wait RpcRequest instance=a1 sequence_no=none",
    "ended phone/a1 1",
    "confirmed 2",
    "saw 2 service.request.look RpcRequest instance=a1 sequence_no=none",
];

/// What either instance was told: the answer, the unknown outcome of the request the fence ended
/// (named by the id its answer would have been correlated by), and the answer under the next
/// incarnation.
const TOLD: [&str; 3] = [
    "answered look",
    "communication outcomeUnknown invoke_id target=cloud",
    "answered look",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.split_first() {
        Some((first, rest)) if first == "instance" => instance(rest),
        _ => compare(&args),
    }
}

// ── The comparison ───────────────────────────────────────────────────────────────────────────

/// A child process, stopped when it is dropped before it ended on its own.
struct Spawned(Child);

impl Drop for Spawned {
    fn drop(&mut self) {
        if matches!(self.0.try_wait(), Ok(None)) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

/// Where a run's server listens, as its instance is given it.
struct Served {
    /// `http://127.0.0.1:<port>`.
    origin: String,
    /// The path the binding is served under, before `/sce-mesh/`.
    base_path: String,
    /// The token a `bearer` instance proves its name with.
    token: String,
}

/// What one run saw and was told, each in the one vocabulary.
struct Run {
    saw: Vec<String>,
    told: Vec<String>,
}

/// The program `name` built beside this one.
fn beside(name: &str) -> Result<PathBuf, String> {
    let me = std::env::current_exe().map_err(|error| format!("this program's path: {error}"))?;
    let program = me.with_file_name(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    if program.is_file() {
        Ok(program)
    } else {
        Err(format!(
            "{} is not built: cargo build -p sce-rust-mesh --features https --example {name}",
            program.display()
        ))
    }
}

/// Run the scenario under `authenticator` with the instance `instance` makes the command of,
/// against a server of its own.
fn run(authenticator: &str, instance: impl Fn(&Served) -> Command) -> Result<Run, String> {
    let program = beside("https_open_instances")?;
    let mut server = Spawned(
        Command::new(&program)
            .arg(authenticator)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|error| format!("{}: {error}", program.display()))?,
    );
    let output = server.0.stdout.take().ok_or("the server's output")?;
    let input: Arc<Mutex<Option<ChildStdin>>> = Arc::new(Mutex::new(server.0.stdin.take()));
    let mut lines = BufReader::new(output).lines();
    let first = lines
        .next()
        .and_then(Result::ok)
        .ok_or("the server printed nothing")?;
    let started: Value =
        serde_json::from_str(&first).map_err(|error| format!("{first}: {error}"))?;
    let port = started["port"]
        .as_u64()
        .ok_or_else(|| format!("the server named no port: {first}"))?;
    let served = Served {
        origin: format!("http://127.0.0.1:{port}"),
        base_path: text(&started["base_path"]),
        token: text(&started["token"]),
    };
    // What the server prints after its first line, read as it comes: the request left waiting
    // is what ends the incarnation.
    let reader = {
        let input = Arc::clone(&input);
        thread::spawn(move || {
            let mut seen = Vec::new();
            let mut ended = false;
            for line in lines.map_while(Result::ok) {
                if !ended && saw_event(&line, WAIT) {
                    ended = true;
                    let mut held = input.lock().unwrap_or_else(PoisonError::into_inner);
                    if let Some(input) = held.as_mut() {
                        let _ = writeln!(input, "end {MEMBER}");
                        let _ = input.flush();
                    }
                }
                seen.push(line);
            }
            seen
        })
    };
    let told = instance(&served)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|error| format!("the instance did not start: {error}"))?;
    // The server stops when its standard input ends.
    drop(input.lock().unwrap_or_else(PoisonError::into_inner).take());
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        match server.0.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(20)),
            _ => return Err("the server did not stop when its input ended".to_string()),
        }
    }
    let seen = reader
        .join()
        .map_err(|_| "the reader of the server's output panicked".to_string())?;
    let run = Run {
        saw: normalise_saw(&seen),
        told: String::from_utf8_lossy(&told.stdout)
            .lines()
            .map(normalise_told)
            .collect(),
    };
    if told.status.success() {
        Ok(run)
    } else {
        Err(format!(
            "the instance did not end the scenario ({}); it was told {:#?}, and the server saw {:#?}",
            told.status, run.told, run.saw
        ))
    }
}

/// Whether `line`, a line the server printed, says it saw the envelope `event`.
fn saw_event(line: &str, event: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|value| value["saw"]["event"] == event)
}

/// A value the server printed, as text: a string as itself, `null` as `none`.
fn text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Null => "none".to_string(),
        other => other.to_string(),
    }
}

/// The place of the incarnation `value` among `seen`, from 1, each by the order it first
/// appeared in: incarnations are drawn by the store, and only their order is the scenario's.
fn ordinal(seen: &mut Vec<u64>, value: &Value) -> String {
    let Some(incarnation) = value.as_u64() else {
        return text(value);
    };
    let at = match seen.iter().position(|known| *known == incarnation) {
        Some(at) => at,
        None => {
            seen.push(incarnation);
            seen.len() - 1
        }
    };
    (at + 1).to_string()
}

/// What the server printed, in the vocabulary of [`SAW`].
fn normalise_saw(lines: &[String]) -> Vec<String> {
    let mut incarnations = Vec::new();
    lines
        .iter()
        .map(|line| {
            let Ok(value) = serde_json::from_str::<Value>(line) else {
                return format!("unreadable {line}");
            };
            if let Some(confirmed) = value.get("confirmed") {
                format!(
                    "confirmed {}",
                    ordinal(&mut incarnations, &confirmed["incarnation"])
                )
            } else if let Some(saw) = value.get("saw") {
                format!(
                    "saw {} {} {} instance={} sequence_no={}",
                    ordinal(&mut incarnations, &saw["incarnation"]),
                    text(&saw["event"]),
                    text(&saw["pattern"]),
                    text(&saw["instance"]),
                    text(&saw["sequence_no"])
                )
            } else if let Some(member) = value.get("ended") {
                format!("ended {} {}", text(member), text(&value["incarnations"]))
            } else {
                format!("unexpected {line}")
            }
        })
        .collect()
}

/// A line an instance printed, in the vocabulary of [`TOLD`]: an answer by the name of the
/// request it answers, whether the Rust instance's request ended with it or the C++ instance was
/// raised the event it is, and a communication error by its reason, the ids it names and its
/// target.
fn normalise_told(line: &str) -> String {
    let mut words = line.splitn(3, ' ');
    match (words.next(), words.next(), words.next().unwrap_or_default()) {
        (Some("end"), Some(invoke_id), outcome) => {
            let name = invoke_id.split('-').next().unwrap_or(invoke_id);
            if outcome == "ok" {
                format!("answered {name}")
            } else {
                format!("failed {name}")
            }
        }
        (Some("raise"), Some(event), data) => match event.strip_prefix("service.response.") {
            Some(name) => format!("answered {name}"),
            None if event == "error.communication" => communication(data),
            None => format!("raise {event}"),
        },
        _ => format!("unexpected {line}"),
    }
}

/// An `error.communication` whose `_event.data` is `data`: its reason, the ids it names and its
/// target.
fn communication(data: &str) -> String {
    let Ok(value) = serde_json::from_str::<Value>(data) else {
        return format!("communication unreadable {data}");
    };
    let ids: Vec<&str> = ["invoke_id", "envelope_id"]
        .into_iter()
        .filter(|id| value.get(*id).is_some_and(|named| !named.is_null()))
        .collect();
    format!(
        "communication {} {} target={}",
        text(&value["reason"]),
        if ids.is_empty() {
            "-".to_string()
        } else {
            ids.join(",")
        },
        text(&value["target"])
    )
}

/// How many of the two lists `run` of `language` under `authenticator` departs from, each
/// reported.
fn judge(authenticator: &str, language: &str, run: &Result<Run, String>) -> usize {
    let run = match run {
        Ok(run) => run,
        Err(why) => {
            println!("{authenticator}, {language}: {why}");
            return 1;
        }
    };
    let mut departs = 0;
    if run.saw != SAW {
        println!(
            "{authenticator}, {language}: the server saw {:#?}, where it should see {SAW:#?}",
            run.saw
        );
        departs += 1;
    }
    if run.told != TOLD {
        println!(
            "{authenticator}, {language}: the instance was told {:#?}, where it should be told {TOLD:#?}",
            run.told
        );
        departs += 1;
    }
    if departs == 0 {
        println!("{authenticator}, {language}: as the lists say");
    }
    departs
}

fn compare(args: &[String]) -> ExitCode {
    const USAGE: &str =
        "usage: https_open_instances_cross_language --cpp <authenticator>=<program> ...";
    let mut cpp: BTreeMap<&str, PathBuf> = BTreeMap::new();
    let mut words = args.iter();
    while let Some(word) = words.next() {
        let Some((authenticator, program)) = words
            .next()
            .filter(|_| word == "--cpp")
            .and_then(|named| named.split_once('='))
        else {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        };
        if !AUTHENTICATORS.contains(&authenticator) {
            eprintln!("{authenticator} is not one of {AUTHENTICATORS:?}");
            return ExitCode::from(2);
        }
        cpp.insert(authenticator, PathBuf::from(program));
    }
    if cpp.is_empty() {
        eprintln!("no C++ instance is named, so there is nothing to compare\n{USAGE}");
        return ExitCode::from(2);
    }
    let me = match std::env::current_exe() {
        Ok(me) => me,
        Err(error) => {
            eprintln!("this program's path: {error}");
            return ExitCode::FAILURE;
        }
    };
    let mut departs = 0;
    for authenticator in AUTHENTICATORS {
        let Some(program) = cpp.get(authenticator) else {
            println!("{authenticator}: no C++ instance was built for it here");
            continue;
        };
        let rust = run(authenticator, |served| {
            let base = format!("{}{}", served.origin, served.base_path);
            let mut command = Command::new(&me);
            command.args([
                "instance",
                authenticator,
                base.as_str(),
                served.token.as_str(),
            ]);
            command
        });
        let cpp_run = run(authenticator, |served| {
            let mut command = Command::new(program);
            command
                .args([&served.origin, &served.token])
                // The server is on this host; no proxy of the environment is asked to reach it.
                .env("no_proxy", "127.0.0.1,localhost")
                .env("NO_PROXY", "127.0.0.1,localhost");
            command
        });
        departs += judge(authenticator, "Rust", &rust) + judge(authenticator, "C++", &cpp_run);
    }
    if departs == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

// ── The Rust instance ────────────────────────────────────────────────────────────────────────

/// The clocks of the Rust instance, and envelope ids no other process of the test draws.
struct Clock {
    started: Instant,
    drawn: u32,
}

impl Environment for Clock {
    fn now_ms(&mut self) -> i64 {
        i64::try_from(self.started.elapsed().as_millis()).unwrap_or(i64::MAX)
    }

    fn now_unix_ms(&mut self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| {
                u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
            })
    }

    /// The wall clock, the process's id and a count of its own.
    fn envelope_id(&mut self) -> [u8; 16] {
        self.drawn = self.drawn.wrapping_add(1);
        let mut id = [0u8; 16];
        id[..8].copy_from_slice(&self.now_unix_ms().to_be_bytes());
        id[8..12].copy_from_slice(&std::process::id().to_be_bytes());
        id[12..].copy_from_slice(&self.drawn.to_be_bytes());
        id
    }

    fn jitter_draw(&mut self) -> i64 {
        0
    }
}

/// The instance `a1` of `phone`: a machine's endpoint, speaking as the instance, on the binding's
/// client, asking the server with `<invoke type="sce:mesh-rpc">`.
struct Instance {
    endpoint: Endpoint<HttpsClientTransport, Clock>,
    events: mpsc::Receiver<LinkEvent>,
    ready: bool,
    /// What the instance was told, a line each, as [`instance`] prints it.
    told: Vec<String>,
    token: u64,
}

impl Instance {
    /// The instance proving its name under `authenticator` (with `token` under `bearer`) to the
    /// server at `base`, and its client.
    fn start(
        authenticator: &str,
        base: &str,
        token: &str,
    ) -> Result<(Instance, HttpsClient), String> {
        let credential = match authenticator {
            "bearer" => Credential::Bearer(token.to_string()),
            "install" => Credential::Install(INSTALL_SECRET),
            "key" => Credential::Key(RequestSigner::new(KeyPair::from_seed(&KEY_SEED))),
            other => return Err(format!("{other} is not one of {AUTHENTICATORS:?}")),
        };
        let port = HyperTransport::new(
            AdapterSettings {
                proxy: ProxyPolicy::Direct,
                ..AdapterSettings::default()
            },
            sce_rust_mesh::tls::default_provider(),
        )
        .map_err(|error| format!("the reference adapter: {error:?}"))?;
        let (sender, events) = mpsc::channel();
        let settings = ClientSettings {
            hold: Duration::from_millis(200),
            exchange_timeout: Duration::from_secs(5),
            backoff: Backoff {
                initial: Duration::from_millis(50),
                max: Duration::from_millis(500),
                factor: 2,
                jitter: false,
            },
            instance: Some(INSTANCE.to_string()),
            ..ClientSettings::new(base, OPEN, SERVER, credential)
        };
        let client = HttpsClient::start(settings, Arc::new(port), move |event| {
            let _ = sender.send(event);
        })
        .map_err(|error| format!("the client: {error:?}"))?;
        let mut router = Router::new(OPEN, 64, 50).map_err(|error| format!("{error:?}"))?;
        router
            .speak_as_instance(INSTANCE)
            .map_err(|error| format!("{error:?}"))?;
        router.add_peer(
            SERVER,
            PeerConfig {
                transport: "https",
                buffer: None,
                retry: None,
                stamp_sequence: false,
                delivery: Delivery {
                    dedup: true,
                    ordered: false,
                },
                responders: Responders::Named(&[SERVER]),
                deadline_ms: None,
                reply_events: &[],
                causal: None,
            },
        );
        let endpoint = Endpoint::new(
            router,
            client.transport(),
            Clock {
                started: Instant::now(),
                drawn: 0,
            },
        );
        Ok((
            Instance {
                endpoint,
                events,
                ready: false,
                told: Vec::new(),
                token: 0,
            },
            client,
        ))
    }

    /// Ask the server `event` under the invoke id `tag`.
    fn ask(&mut self, event: &str, tag: &str) -> Result<(), String> {
        self.token += 1;
        let mut params = HashMap::new();
        params.insert(MESH_EVENT_PARAM.to_string(), vec![event.to_string()]);
        let started = self.endpoint.invoke(&HostInvokeRequest {
            processor_type: MESH_RPC_INVOKE_TYPE.to_string(),
            invoke_id: tag.to_string(),
            src: format!("#{SERVER}"),
            params,
            token: self.token,
            ..HostInvokeRequest::default()
        });
        match started.refusal {
            None => Ok(()),
            Some(refusal) => Err(format!("{event} was refused: {refusal:?}")),
        }
    }

    /// Drive the endpoint (its link's events, its ticks) until `done` holds of the instance, or
    /// fail naming `what` after [`STEP`].
    fn until(&mut self, what: &str, done: impl Fn(&Instance) -> bool) -> Result<(), String> {
        let deadline = Instant::now() + STEP;
        while !done(self) {
            if Instant::now() >= deadline {
                return Err(format!("waited too long for {what}"));
            }
            if let Ok(event) = self.events.recv_timeout(Duration::from_millis(20)) {
                if matches!(event, LinkEvent::Ready(_)) {
                    self.ready = true;
                }
                deliver(&mut self.endpoint, event);
            }
            self.endpoint.tick();
            for call in self.endpoint.take_calls() {
                self.told.push(match call {
                    EngineCall::EndInvoke {
                        invoke_id, failed, ..
                    } => format!("end {invoke_id} {}", if failed { "failed" } else { "ok" }),
                    EngineCall::Raise(event) => {
                        format!("raise {} {}", event.name, event.metadata.data)
                    }
                });
            }
        }
        Ok(())
    }

    /// Whether the request `tag` ended.
    fn ended(&self, tag: &str) -> bool {
        let ending = format!("end {tag} ");
        self.told.iter().any(|line| line.starts_with(&ending))
    }

    /// Whether the instance was told that what it waited on has an unknown outcome.
    fn unknown(&self) -> bool {
        self.told.iter().any(|line| line.contains("outcomeUnknown"))
    }

    /// The scenario of this test, step by step.
    fn scenario(&mut self) -> Result<(), String> {
        self.until("the instance to join and be ready", |instance| {
            instance.ready
        })?;
        self.ask(LOOK, "look-1")?;
        self.until("the first answer", |instance| instance.ended("look-1"))?;
        self.ask(WAIT, "wait-1")?;
        self.until(
            "the unknown outcome of the request left waiting",
            Instance::unknown,
        )?;
        self.ask(LOOK, "look-2")?;
        self.until("the answer under the next incarnation", |instance| {
            instance.ended("look-2")
        })
    }
}

/// The Rust instance: `instance <authenticator> <base> <token>`.
fn instance(args: &[String]) -> ExitCode {
    let [authenticator, base, token] = args else {
        eprintln!(
            "usage: https_open_instances_cross_language instance <authenticator> <base> <token>"
        );
        return ExitCode::from(2);
    };
    let (mut instance, client) = match Instance::start(authenticator, base, token) {
        Ok(started) => started,
        Err(why) => {
            eprintln!("{why}");
            return ExitCode::FAILURE;
        }
    };
    let ended = instance.scenario();
    client.stop();
    for line in &instance.told {
        println!("{line}");
    }
    match ended {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
