// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A compiled Rust machine that is put down as a small value (docs/adr/0252)
//! is built into a microcontroller image with no standard library and no
//! allocator.
//!
//! The image is a static library for `thumbv7em-none-eabihf`, a target
//! `rust-toolchain.toml` lists, whose program takes each machine up from its
//! constant first value, hands it an event, puts it down and reads what it
//! publishes from the value. So each door and each reader is compiled for the
//! target with the host's types in it, and a static library with a path into
//! an allocator does not build: rustc finds no global allocator for it.
//!
//! The documents are those whose values take the shapes the printed code
//! differs by: regions, duties and a typed payload (`bench_rig`); a variable of
//! each width, an enum, both optionals and a sampled turn (`door_minder`); a
//! `<history>` (`history_in_region`).

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::common;

const TARGET: &str = "thumbv7em-none-eabihf";

const DOCUMENTS: [&str; 3] = ["bench_rig", "door_minder", "history_in_region"];

/// The image's program, which names the crate of each machine.
const PROGRAM: &str = r#"
use core::hint::black_box;
use sce_rust_runtime::{ActionRealization, SceClock};

use bench_rig_sm::{
    BenchRigActions, BenchRigEvent, BenchRigHeld, BenchRigMachine, BenchRigPieceCountedRef,
};
use door_minder_sm::{DoorMinderActions, DoorMinderEvent, DoorMinderHeld, DoorMinderMachine};
use history_in_region_sm::{
    HistoryInRegionActions, HistoryInRegionEvent, HistoryInRegionHeld, HistoryInRegionMachine,
};

#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

struct Host;

fn called(number: u32) {
    black_box(number);
}

impl BenchRigActions for Host {
    const REALIZATION: ActionRealization = ActionRealization::Performs;

    fn open_chute(&mut self) {
        called(1)
    }
    fn close_chute(&mut self) {
        called(2)
    }
    fn start_motor(&mut self) {
        called(3)
    }
    fn stop_motor(&mut self) {
        called(4)
    }
    fn sound_alarm(&mut self) {
        called(5)
    }
}

impl DoorMinderActions for Host {
    fn note_shut(&mut self) {
        called(6)
    }
    fn complain(&mut self) {
        called(7)
    }
    fn open(&self) -> bool {
        black_box(true)
    }
}

impl HistoryInRegionActions for Host {
    fn left_remembered_nothing(&mut self) {
        called(8)
    }
    fn entered_left_two(&mut self) {
        called(9)
    }
    fn entered_right(&mut self) {
        called(10)
    }
}

#[no_mangle]
pub extern "C" fn sce_image_rig() -> bool {
    let mut machine = BenchRigMachine::from_held(black_box(BenchRigHeld::INITIAL), Host);
    machine.process_event(black_box(BenchRigEvent::Load));
    machine.process_piece_counted_with(BenchRigPieceCountedRef {
        weight: black_box(9),
    });
    match black_box(machine.held()) {
        Ok(held) => held.attention() || black_box(held.faults()) != 0,
        Err(_) => false,
    }
}

#[no_mangle]
pub extern "C" fn sce_image_door() -> bool {
    let mut machine = DoorMinderMachine::from_held(
        black_box(DoorMinderHeld::INITIAL),
        SceClock::Manual(black_box(7_000)),
        Host,
    );
    machine.process_event(black_box(DoorMinderEvent::Check));
    match black_box(machine.held()) {
        Ok(held) => {
            black_box((held.opened_at(), held.chill(), held.share()));
            black_box((held.fault(), held.grace(), held.last_fault()));
            true
        }
        Err(_) => false,
    }
}

#[no_mangle]
pub extern "C" fn sce_image_history() -> bool {
    let mut machine =
        HistoryInRegionMachine::from_held(black_box(HistoryInRegionHeld::INITIAL), Host);
    machine.process_event(black_box(HistoryInRegionEvent::Go));
    black_box(machine.held()).is_ok()
}
"#;

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The machine of each of [`DOCUMENTS`], generated for a bare-metal build into
/// `out`: the name of its file and crate, and its code.
fn generated(out: &Path) -> Vec<(String, String)> {
    for name in DOCUMENTS {
        let document = repo_root().join(format!("tests/integration/static_class/{name}.scxml"));
        let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .arg("generate")
            .arg(document)
            .args(["-l", "rust", "--no-std", "--output-dir"])
            .arg(out)
            .output()
            .expect("run sce-codegen");
        assert!(
            output.status.success(),
            "the generation of {name} failed:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    DOCUMENTS
        .iter()
        .map(|name| {
            let module = format!("{name}_sm");
            let code = std::fs::read_to_string(out.join(format!("{module}.rs")))
                .expect("the machine's Rust is generated");
            (module, code)
        })
        .collect()
}

/// The build for [`TARGET`] of the image whose crate root is `root`, in `dir`.
fn built(dir: &Path, root: &str) -> Output {
    std::fs::write(dir.join("src/lib.rs"), root).expect("write the crate root");
    let manifest = dir.join("Cargo.toml");
    common::run_cargo_offline_first(dir, || {
        let mut command = Command::new("cargo");
        command
            .args(["build", "--target", TARGET, "--manifest-path"])
            .arg(&manifest)
            .env("CARGO_TARGET_DIR", dir.join("target"))
            .env_remove("RUSTFLAGS")
            .env_remove("CARGO_ENCODED_RUSTFLAGS");
        command
    })
    .output
}

/// Turns red where the code a machine is printed as, the runtime's bare-metal
/// profile or a crate it links names `std` or `alloc`: a `Vec` in
/// `rust/compiled_held.rs.jinja2`, or `extern crate alloc` in
/// `backends/rust/runtime/src/compiled/held.rs`.
#[test]
fn a_machine_put_down_as_a_value_links_with_no_std_and_no_allocator() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let dir = dir.path();
    let src = dir.join("src");
    std::fs::create_dir_all(&src).expect("a source folder");

    let runtime = repo_root()
        .join("backends/rust/runtime")
        .canonicalize()
        .expect("the runtime is in the tree");
    let runtime =
        format!("sce-rust-runtime = {{ path = {runtime:?}, default-features = false }}\n");

    // A file generated for a bare-metal build is the root of a crate: it says
    // `#![no_std]` of the crate it is. So each machine is a crate of the image.
    let mut machines = String::new();
    for (module, code) in generated(&dir.join("generated")) {
        assert!(
            code.contains("pub fn held(&self)"),
            "{module} has no value to be put down as, so this image proves nothing of it"
        );
        let machine = dir.join(&module);
        std::fs::create_dir_all(&machine).expect("a folder of the machine");
        std::fs::write(machine.join("lib.rs"), code).expect("write the machine's crate root");
        std::fs::write(
            machine.join("Cargo.toml"),
            format!(
                "[package]\nname = \"{module}\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\
                 publish = false\n\n\
                 [lib]\npath = \"lib.rs\"\n\n\
                 [dependencies]\n{runtime}"
            ),
        )
        .expect("write the manifest of the machine");
        machines.push_str(&format!("{module} = {{ path = \"{module}\" }}\n"));
    }
    let root = format!("#![no_std]\n{PROGRAM}");

    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            "[package]\nname = \"sce-held-image\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\
             publish = false\n\n\
             [lib]\ncrate-type = [\"staticlib\"]\n\n\
             [dependencies]\n{runtime}{machines}\n\
             [profile.dev]\npanic = \"abort\"\n\n[workspace]\n"
        ),
    )
    .expect("write the manifest");

    let image = built(dir, &root);
    assert!(
        image.status.success(),
        "the image did not build:\n{}",
        String::from_utf8_lossy(&image.stderr)
    );

    // The control: the same image with a path into an allocator is refused, so
    // the build above is one that would have seen it.
    let with_alloc = built(dir, &format!("{root}\nextern crate alloc;\n"));
    let said = String::from_utf8_lossy(&with_alloc.stderr);
    assert!(
        !with_alloc.status.success() && said.contains("no global memory allocator"),
        "an image that links `alloc` was not refused for having no allocator:\n{said}"
    );
}
