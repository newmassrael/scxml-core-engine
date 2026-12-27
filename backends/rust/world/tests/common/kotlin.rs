// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What a test that puts a generated Kotlin copy into the world of the to-do list has in
// common: finding the JVM and the step server, starting one process per Kotlin actor, and
// building worlds in which some of the three actors are those processes.
//
// The step server is the module `:sce-kotlin-world` (backends/kotlin/world), built by
// `./gradlew :sce-kotlin-world:recordProduct`. A test that needs it follows the
// convention every test that needs a toolchain follows: with the tool or the build
// missing it says so and passes, unless `SCE_REQUIRE_TOOLS` is set, which is a lane's claim
// that the check ran, and then it fails. A build of other sources than this tree's is no build
// of it (`kotlin_product`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use sce_forge_runtime::codec::SceCursor;
use sce_gen_toolchain::toolchain;
use sce_rust_mesh::generated::envelope::Envelope;
use sce_rust_runtime::helpers::session_id::{incarnation_text, Incarnation};
use sce_rust_runtime::saved_state::SavedState;
use sce_rust_world::external::{ExternalCommand, ExternalMachine};
use sce_rust_world::{Fate, World};

use super::{todo_world_of, TodoPeer, TodoPeerPersist};

/// The jars of the step server, taken where they were built from this tree, shared with the other
/// tests that run what a Kotlin module's build made.
#[path = "../../../../../sce-repository-tests/src/kotlin_product.rs"]
mod kotlin_product;

/// The step server's module, from the root of the repository.
const MODULE: &str = "backends/kotlin/world";

/// The machine the world hosts, by the name the step server knows it under.
const MACHINE: &str = "todo_peer";

/// The command that starts one step server hosting the to-do list, or `None` after saying
/// why this run cannot have one.
///
/// # Panics
///
/// When `SCE_REQUIRE_TOOLS` is set and the JVM or the build is missing.
pub fn step_server() -> Option<ExternalCommand> {
    step_server_for(MACHINE)
}

/// The command that starts one step server hosting `machine` (a name `Machines.kt` hosts),
/// or `None` after saying why this run cannot have one.
///
/// # Panics
///
/// When `SCE_REQUIRE_TOOLS` is set and the JVM or the build is missing.
pub fn step_server_for(machine: &str) -> Option<ExternalCommand> {
    let java = toolchain::require_or_skip("java", "host a generated Kotlin copy in a JVM")?;
    let jars = match step_server_jars() {
        Ok(jars) => jars,
        Err(why) => {
            toolchain::skipped(&format!("the Kotlin step server: {why}"));
            return None;
        }
    };
    Some(
        ExternalCommand::new(java)
            .args([
                // A process that lives for one test does not earn back the optimising
                // compiler's warm-up, and a machine this small needs one collector thread.
                "-XX:TieredStopAtLevel=1",
                "-XX:+UseSerialGC",
                "-Xmx256m",
                "-Dfile.encoding=UTF-8",
            ])
            .arg("-cp")
            .arg(std::env::join_paths(jars).expect("a jar's path holds no separator"))
            .arg("com.sce.world.MainKt")
            .args(["--machine", machine]),
    )
}

/// The incarnation of the copy `who`, whichever language it is written in: the bytes of its
/// name. A test fixes a root's incarnation as it fixes its id (docs/adr/0150, the amendment
/// of 2026-12-21, item 2), and two copies of a world hold two.
///
/// # Panics
///
/// When the name is longer than an incarnation.
pub fn incarnation_of(who: &str) -> Incarnation {
    let mut incarnation = Incarnation::default();
    incarnation[..who.len()].copy_from_slice(who.as_bytes());
    incarnation
}

/// The arguments that give a step server's machine the identity of the root `who` is: its
/// session's id, which is its name (docs/adr/0045), and its incarnation. A server draws
/// neither, so it is refused without them.
pub fn identity(who: &str) -> [String; 4] {
    [
        "--session-id".into(),
        who.into(),
        "--incarnation".into(),
        incarnation_text(&incarnation_of(who)),
    ]
}

/// The jars of the step server, where they were built from this tree, its machines by the
/// generator the machines of this test are of, whose name `build.rs` writes; else why there are
/// none. Asked once: the record is held to every file the server was built from.
fn step_server_jars() -> &'static Result<Vec<PathBuf>, String> {
    static JARS: OnceLock<Result<Vec<PathBuf>, String>> = OnceLock::new();
    JARS.get_or_init(|| {
        let generator = Path::new(env!("OUT_DIR")).join("generator.txt");
        let generator = std::fs::read_to_string(&generator)
            .unwrap_or_else(|e| panic!("read {}: {e}", generator.display()));
        kotlin_product::jars(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.."),
            MODULE,
            Some(&generator),
        )
    })
}

/// The actors of the to-do list: its three copies.
pub const ACTORS: [&str; 3] = super::COPIES;

/// Every way of making some of the three actors Kotlin machines and the rest Rust, but
/// none and not all of them being Rust: seven, the permutations a test that is about
/// copies written in different languages agreeing runs.
pub const MIXES: [&[&str]; 7] = [
    &["alice"],
    &["bob"],
    &["carol"],
    &["alice", "bob"],
    &["alice", "carol"],
    &["bob", "carol"],
    &["alice", "bob", "carol"],
];

/// The processes that run Kotlin machines, one per actor that a test makes Kotlin in some
/// world. They live as long as the cast, so a test that builds many worlds from one cast
/// starts each JVM once, and the machine in each is started afresh by each world.
pub struct Cast {
    processes: BTreeMap<&'static str, ExternalMachine>,
}

impl Cast {
    /// A process for each of `actors`, or `None` when this run cannot host Kotlin (see
    /// [`step_server`]).
    ///
    /// # Panics
    ///
    /// When a process cannot be started or does not host the to-do list.
    pub fn of(actors: &[&'static str]) -> Option<Self> {
        let command = step_server()?;
        let mut processes = BTreeMap::new();
        for who in actors {
            assert!(
                ACTORS.contains(who),
                "{who} is not an actor of the to-do list"
            );
            // The copy is the root its Rust copy is (`Mix::world`), by id and by
            // incarnation: what the two save is compared as text, and what either drew
            // would be in it.
            let machine = ExternalMachine::spawn(&command.clone().args(identity(who)))
                .unwrap_or_else(|failure| panic!("the Kotlin step server for {who}: {failure}"));
            assert_eq!(
                machine.machine(),
                MACHINE,
                "the step server hosts another machine"
            );
            processes.insert(*who, machine);
        }
        Some(Self { processes })
    }

    /// The worlds in which `kotlin` are Kotlin machines and the other actors Rust ones.
    ///
    /// # Panics
    ///
    /// When the cast holds no process for one of `kotlin`.
    pub fn mix(&self, kotlin: &[&'static str]) -> Mix<'_> {
        for who in kotlin {
            assert!(
                self.processes.contains_key(who),
                "the cast holds no process for {who}"
            );
        }
        Mix {
            cast: self,
            kotlin: kotlin.to_vec(),
        }
    }
}

/// One way of dividing the actors between Kotlin and Rust.
pub struct Mix<'a> {
    cast: &'a Cast,
    kotlin: Vec<&'static str>,
}

impl Mix<'_> {
    /// The world of the to-do list in this mix: `alice`, `bob` and `carol`, every two
    /// `latency_ms` apart, the members of one causal group. Two worlds of one cast must not
    /// run at once, as they would share the processes.
    pub fn world(&self, seed: u64, latency_ms: i64) -> World {
        todo_world_of(seed, latency_ms, |world, who, router| {
            if self.is_kotlin(who) {
                world.add_external(who, &self.cast.processes[who], router);
            } else {
                world.add(
                    who,
                    TodoPeer::new_with_identity(who, incarnation_of(who))
                        .expect("an actor's name is an Nmtoken"),
                    router,
                );
            }
        })
    }

    pub fn is_kotlin(&self, who: &str) -> bool {
        self.kotlin.contains(&who)
    }

    /// A copy killed and started again from what it saved of itself, whatever it is made
    /// of: a Kotlin copy is restored by its own `restore`, a Rust copy by its.
    pub fn restart(&self, world: &mut World, who: &str) {
        if self.is_kotlin(who) {
            world.restart_external(who);
        } else {
            let saved = self.save(world, who);
            self.restore_from(world, who, &saved);
        }
    }

    /// A copy as it stands, as the text it saves of itself, to be restored later: every
    /// backend saves the same text, so a Kotlin copy's is read as a Rust copy's is.
    pub fn save(&self, world: &mut World, who: &str) -> String {
        match world.external_saved(who) {
            Some(saved) => saved,
            None => world
                .actor::<TodoPeer>(who)
                .engine()
                .save_at(0)
                .expect("a running machine saves")
                .to_json(),
        }
    }

    /// The copy killed and started again from `saved`, which is older than what it held.
    pub fn restore_from(&self, world: &mut World, who: &str, saved: &str) {
        if self.is_kotlin(who) {
            world.restore_external(who, saved);
        } else {
            let saved = SavedState::from_json(saved).expect("a saved state parses");
            world.restart::<TodoPeer>(who, move |_, clock| {
                sce_rust_runtime::Engine::<TodoPeer>::restore_with(
                    TodoPeer::new(),
                    &saved,
                    clock,
                    0,
                )
                .expect("what a machine saved restores")
            });
        }
    }

    /// The mix as words for a failure message.
    pub fn describe(&self) -> String {
        let language = |who: &str| {
            if self.is_kotlin(who) {
                "kotlin"
            } else {
                "rust"
            }
        };
        format!(
            "alice {}, bob {}, carol {}",
            language("alice"),
            language("bob"),
            language("carol")
        )
    }
}

/// One line of what the network carried, as the language of the machines that put it there
/// does not show: the envelope's id and the send id inside it are each machine's own, and
/// what is the same for any machine is who sent what to whom, when, and what became of it.
pub type OnTheWire = (i64, String, String, Fate, String, String);

/// What the network carried, in order, reduced to what two implementations of one document
/// must agree on: when, from whom, to whom, what became of it, and the event it carried
/// with its data.
pub fn on_the_wire(world: &World) -> Vec<OnTheWire> {
    world
        .trace()
        .into_iter()
        .map(|line| {
            let envelope = Envelope::decode(&mut SceCursor::new(&line.bytes)).expect("an envelope");
            (
                line.at_ms,
                line.from,
                line.to,
                line.fate,
                envelope.event_type.to_string(),
                String::from_utf8_lossy(envelope.data.as_slice()).into_owned(),
            )
        })
        .collect()
}
