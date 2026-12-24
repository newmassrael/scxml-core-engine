// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A C++ machine runs its links as the C11 machine does (docs/adr/0233), and
//! what it compiles is SCE's headers and the C++17 standard library's alone.
//!
//! Each machine of the link fixtures (`tests/forge/conformance/link_events`) is
//! generated in C++ with every document it imports, as the build generates it.
//! The include closure of every header the generation wrote is read from the
//! compiler (`-M`), compiled with SCE's include directories alone, and each
//! header of it outside them is held to the compiler's own search directories,
//! where the standard library is (D2). The C++ driver of the machine, which the
//! ctest of `tests/CMakeLists.txt` links and runs and which holds the machine to
//! what the C11 lane's test of the same document holds, is compiled against the
//! generation, linked with the standard library, the engine's compiled base
//! built with the same compiler and flags, and the hosted atomics alone, and
//! run, so a name the driver reaches that the generation does not declare,
//! a function the machine calls that no header defines, and a machine that does
//! not do what the C11 machine does are found here.
//!
//! The compiler is `g++` as the toolchain module finds it (its override,
//! `SCE_TOOL_GXX`, names another), and the C compiler of the hosted atomics and
//! of the C11 link headers is `gcc` (`SCE_TOOL_GCC`). The C++ flags are
//! `SCE_CXXFLAGS` where it is set and C++17 with every warning an error
//! otherwise. The gate `cpp-link-toolchains` runs this test once on each
//! toolchain of D3, each named by those three variables.

mod common;

use sce_build::toolchain;
use std::path::{Path, PathBuf};
use std::process::Command;

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn fixtures() -> PathBuf {
    repository().join("tests/forge/conformance/link_events")
}

/// The flags every compile here is given: `SCE_CXXFLAGS`, split at whitespace,
/// where it is set, and otherwise C++17 with every warning an error, as the
/// GCC gates of docs/adr/0233, D3 compile.
fn flags() -> Vec<String> {
    match std::env::var("SCE_CXXFLAGS") {
        Ok(given) if !given.trim().is_empty() => {
            given.split_whitespace().map(str::to_string).collect()
        }
        _ => ["-std=c++17", "-Wall", "-Wextra", "-Wpedantic", "-Werror"]
            .iter()
            .map(|flag| flag.to_string())
            .collect(),
    }
}

/// The directories of SCE's headers a generated machine that imports a link
/// compiles against (docs/adr/0233, D1): the engine's and the C++ forge
/// runtime's, and the C runtime's link family, which is header-only. No
/// third-party directory is among them.
fn sce_include_dirs() -> Vec<PathBuf> {
    let root = repository();
    vec![
        root.join("sce/include"),
        root.join("backends/cpp/forge-runtime/include"),
        root.join("backends/c/runtime/include"),
        root.join("backends/c/forge-runtime/include"),
    ]
}

/// `documents` of the link fixtures generated in `language` (`cpp`, `c11`)
/// with every document they import, in one run, into a fresh directory, which
/// is answered.
fn generate(documents: &[&str], language: &str) -> tempfile::TempDir {
    let out = tempfile::tempdir().expect("a directory to generate into");
    let output = Command::new(sce_codegen_bin())
        .current_dir(repository())
        .arg("--workspace-root")
        .arg(repository())
        .arg("generate")
        .args([
            "-l",
            language,
            "--with-imports",
            "--no-format",
            "--input-root",
        ])
        .arg(fixtures())
        .arg("--output-dir")
        .arg(out.path())
        .args(documents.iter().map(|document| fixtures().join(document)))
        .output()
        .expect("run sce-codegen");
    assert!(
        output.status.success(),
        "{documents:?} generate for {language}:\n{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    out
}

/// Every header the generation in `out` wrote, by name, in order.
fn headers(out: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(out)
        .expect("read what the generator wrote")
        .map(|entry| {
            entry
                .expect("an entry of what the generator wrote")
                .file_name()
                .into_string()
                .expect("a generated file's name is UTF-8")
        })
        .filter(|name| name.ends_with(".h"))
        .collect();
    names.sort();
    names
}

/// A command of the compiler over `unit` with SCE's include directories and
/// `out`'s, and the flags.
fn compile(compiler: &Path, out: &Path, unit: &Path) -> Command {
    let mut command = Command::new(compiler);
    command.args(flags());
    for include in sce_include_dirs() {
        command.arg("-I").arg(include);
    }
    command.arg("-I").arg(out).arg(unit);
    command
}

/// The directories the compiler searches for `#include <...>` of its own, which
/// hold its standard library: what `-v` lists between the start of the search
/// list and its end.
fn compiler_search_dirs(compiler: &Path) -> Vec<PathBuf> {
    let output = Command::new(compiler)
        .args(flags())
        .args(["-x", "c++", "-E", "-v", "/dev/null"])
        .output()
        .expect("run the compiler");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let dirs: Vec<PathBuf> = said
        .lines()
        .skip_while(|line| !line.starts_with("#include <...> search starts here:"))
        .skip(1)
        .take_while(|line| !line.starts_with("End of search list."))
        .map(|line| {
            // A framework directory of an Apple toolchain is marked so.
            let dir = line.trim().trim_end_matches(" (framework directory)");
            std::fs::canonicalize(dir).unwrap_or_else(|_| PathBuf::from(dir))
        })
        .collect();
    assert!(
        !dirs.is_empty(),
        "the compiler lists no search directory of its own:\n{said}"
    );
    dirs
}

/// The headers the closure of `unit` reaches, as the compiler reads it
/// (`-M`), each canonical.
fn include_closure(compiler: &Path, out: &Path, unit: &Path) -> Vec<PathBuf> {
    let output = compile(compiler, out, unit)
        .arg("-M")
        .output()
        .expect("run the compiler");
    assert!(
        output.status.success(),
        "the closure of the generated headers is not read with SCE's include directories \
         alone:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let rule = String::from_utf8_lossy(&output.stdout).replace("\\\n", " ");
    let (_, prerequisites) = rule
        .split_once(':')
        .expect("the compiler writes a rule of the unit's prerequisites");
    prerequisites
        .split_whitespace()
        .map(|path| std::fs::canonicalize(path).unwrap_or_else(|_| PathBuf::from(path)))
        .filter(|path| path != unit)
        .collect()
}

/// The headers of the closure of every header the generation of `documents`
/// wrote that lie outside SCE's include directories, the generation's own
/// and the compiler's search directories: none, where all the machine
/// compiles is SCE's and the standard library's.
fn reached_beyond(compiler: &Path, documents: &[&str]) -> Vec<PathBuf> {
    let out = generate(documents, "cpp");
    let unit = out.path().join("closure.cpp");
    let includes: String = headers(out.path())
        .iter()
        .map(|header| format!("#include \"{header}\"\n"))
        .collect();
    std::fs::write(&unit, includes).expect("write the unit");
    let unit = std::fs::canonicalize(&unit).expect("the unit's path");
    let allowed: Vec<PathBuf> = sce_include_dirs()
        .into_iter()
        .map(|dir| std::fs::canonicalize(&dir).expect("an include directory of SCE"))
        .chain([std::fs::canonicalize(out.path()).expect("the generation's directory")])
        .chain(compiler_search_dirs(compiler))
        .collect();
    include_closure(compiler, out.path(), &unit)
        .into_iter()
        .filter(|header| !allowed.iter().any(|dir| header.starts_with(dir)))
        .collect()
}

/// The machines of the link fixtures the C++ lane prints, generated in one
/// run, each set with its driver under `tests/link_cpp`, which holds them to
/// the C11 lane's test of the same documents and which the ctest of
/// `tests/CMakeLists.txt` links and runs, as
/// [`each_cpp_link_driver_runs_its_generated_machine`] does.
const DRIVEN: &[(&[&str], &str)] = &[
    (
        &["link_events_keepalive.scxml"],
        "a_machine_keeps_each_instance_of_its_link_alive.cpp",
    ),
    (
        &["link_events_reader.scxml"],
        "a_machine_receives_the_rows_of_a_framed_stream.cpp",
    ),
    (
        &["link_events_sessions.scxml"],
        "a_machine_receives_the_rows_of_its_links.cpp",
    ),
    (
        &["link_events_talker.scxml"],
        "a_machine_talks_to_itself_over_a_loopback_link.cpp",
    ),
    // docs/adr/0233, D9 step 2: a slot lent on from a link's row to a duty and
    // on to a second machine, and a body of 256 KiB in the slot of a pool wide
    // enough for it.
    (
        &[
            "link_events_lender.scxml",
            "link_events_gate.scxml",
            "link_events_wide_lender.scxml",
        ],
        "a_slot_lent_on_reaches_a_second_machine.cpp",
    ),
    // docs/adr/0233, D9 step 3: the fields of a row's record handed to a
    // host's duties, a byte string of 262140 bytes among them.
    (
        &["stream_peer_server.scxml"],
        "a_machine_hands_its_host_the_fields_of_each_row.cpp",
    ),
    // docs/adr/0233, D9 step 4: a deployment of two machines in one program,
    // each sending to the other over the link both import.
    (
        &["link_events_talker.scxml"],
        "the_machines_of_a_deployment_talk_over_their_links.cpp",
    ),
];

/// D1 and D2: every header the closure of a generated link machine reaches is
/// SCE's or the compiler's own. Red if a header the machine includes reaches a
/// third-party header (the JSON or XML readers), or an SCE header outside the
/// directories D1 names.
#[test]
fn a_generated_link_machine_reaches_sce_s_headers_and_the_standard_library_s_alone() {
    let Some(compiler) = toolchain::locate("g++") else {
        toolchain::skipped(
            "a_generated_link_machine_reaches_sce_s_headers_and_the_standard_library_s_alone: \
             g++ not on PATH",
        );
        return;
    };
    for (documents, _) in DRIVEN {
        let beyond = reached_beyond(&compiler, documents);
        assert!(
            beyond.is_empty(),
            "the C++ generation of {documents:?} reaches headers outside SCE's and the \
             compiler's own: {beyond:#?}"
        );
    }
}

/// Each C++ driver compiles against the generation of its machine, optimized as
/// a ctest's build is, links with nothing beside the standard library, the
/// engine's compiled base ([`compiled_base`]) and the hosted atomics
/// ([`hosted_atomics`]), as a deployment links it (docs/adr/0233, D1), and runs to the end the C11 lane's test of the same
/// documents holds the machine to (Acceptance 5). The optimizer's analysis
/// gives the warnings only it can (`-Wmaybe-uninitialized`). Red if the
/// template spells a member a driver reaches (`openLinkKept`, `receiveStream`,
/// `postKept`, the sender's signature, the link's `pump`) another way, a line
/// of the generation or of the compiled base warns, the machine calls a function
/// neither the headers nor the compiled base define, or a check of the driver
/// fails.
#[test]
fn each_cpp_link_driver_runs_its_generated_machine() {
    let Some(compiler) = toolchain::locate("g++") else {
        toolchain::skipped("each_cpp_link_driver_runs_its_generated_machine: g++ not on PATH");
        return;
    };
    let Some(cc) = toolchain::locate("gcc") else {
        toolchain::skipped("each_cpp_link_driver_runs_its_generated_machine: gcc not on PATH");
        return;
    };
    let Some(ar) = toolchain::locate("ar") else {
        toolchain::skipped("each_cpp_link_driver_runs_its_generated_machine: ar not on PATH");
        return;
    };
    let built = tempfile::tempdir().expect("a directory to build into");
    let atomics = hosted_atomics(&cc, built.path());
    let base = compiled_base(&compiler, &ar, built.path());
    let mut refused = Vec::new();
    for (documents, driver) in DRIVEN {
        let out = generate(documents, "cpp");
        let source = repository().join("tests/link_cpp").join(driver);
        let program = out.path().join(driver.trim_end_matches(".cpp"));
        let output = compile(&compiler, out.path(), &source)
            // The directory of the runs a driver holds its machine's to, as
            // the ctest's build defines it.
            .arg(format!(
                "-DSCE_LINK_EVENTS_DIR=\"{}\"",
                fixtures().display()
            ))
            .arg(OPTIMIZATION)
            .arg(&atomics)
            .arg(&base)
            // The threads library the ctest links its drivers with.
            .arg("-pthread")
            .arg("-o")
            .arg(&program)
            .output()
            .expect("run the compiler");
        if !output.status.success() {
            refused.push(format!(
                "{} does not compile and link against its generation:\n{}",
                source.display(),
                String::from_utf8_lossy(&output.stderr)
            ));
            continue;
        }
        let ran = Command::new(&program).output().expect("run the driver");
        if !ran.status.success() {
            refused.push(format!(
                "{driver} ends {}:\n{}{}",
                ran.status,
                String::from_utf8_lossy(&ran.stdout),
                String::from_utf8_lossy(&ran.stderr)
            ));
        }
    }
    assert!(
        refused.is_empty(),
        "a C++ link driver does not run its generated machine to its end:\n{}",
        refused.join("\n")
    );
}

/// The optimization a ctest's build (`RelWithDebInfo`) compiles at, whose
/// analysis alone finds a value read before it is written
/// (`-Wmaybe-uninitialized`).
const OPTIMIZATION: &str = "-O2";

/// What a compile that judges a unit and keeps nothing of it adds: an object
/// written nowhere.
const WRITTEN_NOWHERE: &[&str] = &["-c", "-o", "/dev/null"];

/// The C every C compile here is: C11 with every warning an error.
const C11: &[&str] = &[
    "-x",
    "c",
    "-std=c11",
    "-Wall",
    "-Wextra",
    "-Wpedantic",
    "-Werror",
];

/// The hosted reference of the `sce_atomic_*` symbols the book of a shared
/// receive pool reads its words through (sce/c/forge/atomics.h), as the ctest
/// links it, compiled by `cc` into `into`: the object's path.
fn hosted_atomics(cc: &Path, into: &Path) -> PathBuf {
    let object = into.join("sce_atomic_host.o");
    let mut command = Command::new(cc);
    command.args(C11);
    for include in sce_include_dirs() {
        command.arg("-I").arg(include);
    }
    let output = command
        .arg(repository().join("backends/c/forge-runtime/tests/conformance/sce_atomic_host.c"))
        .arg(OPTIMIZATION)
        .args(["-c", "-o"])
        .arg(&object)
        .output()
        .expect("run the C compiler");
    assert!(
        output.status.success(),
        "the hosted atomics do not compile:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    object
}

/// The headers `sce_base` includes in every unit it compiles
/// (`sce/CMakeLists.txt`), each under `sce/include`.
const BASE_FORCED: &[&str] = &["common/ExternTemplates.h", "common/DisableStdOut.h"];

/// The sources of the engine's compiled base: `SCE_BASE_SOURCES` of
/// `sce/sce_base_sources.cmake`, the one list every build of it reads, each a
/// path under `sce/`.
fn base_sources() -> Vec<PathBuf> {
    let list = std::fs::read_to_string(repository().join("sce/sce_base_sources.cmake"))
        .expect("read the list of the compiled base");
    let code = common::cmake_text::cmake_code(&list);
    let (_, set) = code
        .split_once("set(SCE_BASE_SOURCES")
        .expect("sce/sce_base_sources.cmake sets SCE_BASE_SOURCES");
    let (entries, _) = set
        .split_once(')')
        .expect("the set of SCE_BASE_SOURCES ends");
    let sources: Vec<PathBuf> = entries
        .split_whitespace()
        .map(|entry| repository().join("sce").join(entry))
        .collect();
    assert!(
        !sources.is_empty(),
        "sce/sce_base_sources.cmake lists no source in SCE_BASE_SOURCES"
    );
    sources
}

/// The engine's compiled base as a deployment links it (docs/adr/0233, D1):
/// every source of [`base_sources`] and the XML reader `sce_base` compiles
/// in, each compiled by `compiler` with the flags every compile here is given,
/// the include directories of `sce_base` and the headers it includes in every
/// unit ([`BASE_FORCED`]), and archived by `ar` into `into`, so a link takes
/// the members its machine calls, as it takes them from `sce_base`: the
/// archive's path. Panics, naming each, when a source does not compile.
fn compiled_base(compiler: &Path, ar: &Path, into: &Path) -> PathBuf {
    let root = repository();
    let mut sources = base_sources();
    sources.push(common::third_party::third_party_dir("pugixml").join("src/pugixml.cpp"));
    let includes: Vec<PathBuf> = common::cpp_engine::engine_include_dirs()
        .into_iter()
        .chain([
            root.join("sce/include/common"),
            root.join("sce/include/scripting"),
        ])
        .collect();
    let mut objects = Vec::new();
    let mut refused = Vec::new();
    for (at, source) in sources.iter().enumerate() {
        let object = into.join(format!("base_{at}.o"));
        let mut command = Command::new(compiler);
        command.args(flags());
        for include in &includes {
            command.arg("-I").arg(include);
        }
        for forced in BASE_FORCED {
            command
                .arg("-include")
                .arg(root.join("sce/include").join(forced));
        }
        let output = command
            .arg(source)
            .arg(OPTIMIZATION)
            .args(["-c", "-o"])
            .arg(&object)
            .output()
            .expect("run the compiler");
        if output.status.success() {
            objects.push(object);
        } else {
            refused.push(format!(
                "{}:\n{}",
                source.display(),
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    assert!(
        refused.is_empty(),
        "a source of the engine's compiled base does not compile:\n{}",
        refused.join("\n")
    );
    let archive = into.join("libsce_base.a");
    let output = Command::new(ar)
        .arg("rcs")
        .arg(&archive)
        .args(&objects)
        .output()
        .expect("run ar");
    assert!(
        output.status.success(),
        "ar does not archive the compiled base:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    archive
}

/// What makes `compiler` print every inline function of a unit, so the
/// optimizer's analysis judges each: GCC's `-fkeep-inline-functions`, and
/// nothing for clang, which has no such flag (it warns that it ignores it, an
/// error under `-Werror`) and judges a value read before it is written in its
/// front end, over every function it parses (`-Wsometimes-uninitialized`).
fn keep_inline_functions(compiler: &Path) -> &'static [&'static str] {
    let output = Command::new(compiler)
        .args(["-x", "c", "-dM", "-E", "/dev/null"])
        .output()
        .expect("run the compiler");
    let clang = String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line.starts_with("#define __clang__ "));
    if clang {
        &[]
    } else {
        &["-fkeep-inline-functions"]
    }
}

/// The link documents the C11 lane prints a link header of, which
/// [`each_link_header_compiles_optimized_with_every_warning_an_error`] judges:
/// two whose framer is its header alone over a stream (`stream_peer_link`,
/// `link_events_copied`), a stream that gathers into a receive pool
/// (`link_events_carried`), and datagrams that do (`link_events_talked`).
const C11_LINKS: &[&str] = &[
    "stream_peer_link.scxml",
    "link_events_copied.scxml",
    "link_events_carried.scxml",
    "link_events_talked.scxml",
];

/// The link documents of [`C11_LINKS`] the C++ lane prints, each with the
/// stem of the receive pool it gathers its frames in, whose pump over the pool
/// the unit calls (docs/adr/0233, D9 step 2), and none for a link that
/// receives into no pool.
const CPP_LINKS: &[(&str, Option<&str>)] = &[
    ("stream_peer_link.scxml", None),
    ("link_events_copied.scxml", None),
    ("link_events_carried.scxml", Some("link_events_rx_pool")),
    ("link_events_talked.scxml", Some("link_events_rx_pool")),
];

/// The name of the C++ class and namespace of the link `document` names: its
/// name in Pascal case, as the generation writes `SCE::Generated::<Pascal>`.
fn pascal(document: &str) -> String {
    document
        .trim_end_matches(".scxml")
        .split('_')
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(letters).collect()
            })
        })
        .collect()
}

/// A C++ unit that makes the link class of `document` print every path a
/// host reaches: its `deliver` and its `pump`, whichever of their forms the
/// link declares, and its `pumpOver` a pool of the lending type of `pool`,
/// where it gathers into one, instantiated with callables of any event and
/// refusal, and each called from a function of external linkage, so the
/// optimizer compiles and judges them.
fn cpp_link_unit(document: &str, pool: Option<&str>) -> String {
    let stem = document.trim_end_matches(".scxml");
    let class = pascal(document);
    let over = pool.map_or_else(String::new, |pool| {
        format!(
            r#"
struct InjectOver {{
    template <typename Received, typename Framed>
    void operator()(sce_slot_index_t, const Received &, const Framed &) const noexcept {{}}
}};

std::size_t scePumpOverEvery(sce_forge_link_t driver, {pool}_over_t *pool, sce_forge_link_fill_fn fill) {{
    Link link(driver);
    return link.pumpOver(*pool, fill, 0u, InjectOver{{}}, Refused{{}});
}}
"#
        )
    });
    format!(
        r#"#include <cstddef>
#include <cstdint>

#include "{stem}.h"

namespace {{

using Link = ::SCE::Generated::{class}::{class};

struct Inject {{
    template <typename Received, typename Framed>
    void operator()(const Received &, const Framed &) const noexcept {{}}
}};

struct Refused {{
    template <typename Refusal>
    void operator()(const Refusal &) const noexcept {{}}
}};

template <typename L>
auto deliverEvery(const std::uint8_t *data, std::size_t len, int)
    -> decltype(L::deliver(data, len, Inject{{}}, Refused{{}})) {{
    return L::deliver(data, len, Inject{{}}, Refused{{}});
}}

template <typename L>
auto deliverEvery(const std::uint8_t *data, std::size_t len, long) -> decltype(L::deliver(data, len, Inject{{}})) {{
    return L::deliver(data, len, Inject{{}});
}}

template <typename L>
auto pumpEvery(L &link, std::uint8_t *slot, std::size_t len, int)
    -> decltype(link.pump(slot, len, 0u, Inject{{}}, Refused{{}})) {{
    return link.pump(slot, len, 0u, Inject{{}}, Refused{{}});
}}

template <typename L>
auto pumpEvery(L &link, std::uint8_t *, std::size_t, long) -> decltype(link.pump(0u, Inject{{}}, Refused{{}})) {{
    return link.pump(0u, Inject{{}}, Refused{{}});
}}

}}  // namespace

std::size_t sceDeliverEvery(const std::uint8_t *data, std::size_t len) {{
    return deliverEvery<Link>(data, len, 0);
}}

std::size_t scePumpEvery(sce_forge_link_t driver, std::uint8_t *slot, std::size_t len) {{
    Link link(driver);
    return pumpEvery(link, slot, len, 0);
}}
{over}"#
    )
}

/// Each link header the C11 lane and the C++ lane print compiles optimized
/// with every warning an error, every inline function of it printed where the
/// compiler has a flag for it ([`keep_inline_functions`]) and, in C++, its `deliver`, its `pump` and its
/// `pumpOver` instantiated: a C11 header from a unit that includes it, as a
/// host's does, a C++ one through [`cpp_link_unit`]. A header handed to the
/// compiler as the unit itself is judged as code of that unit, so clang counts
/// each of its `static inline` functions, the host's to call, as one the unit
/// left unused. A link's `deliver` is a host's to call with any
/// bytes, so the framer's value it reads is written on every path, a frame
/// shorter than its header's among them. Red if a template reads the framer's
/// value on a path where its decode wrote none, which only the optimizer's
/// analysis sees (`-Wmaybe-uninitialized`), or the C++ pump over a receive
/// pool names an operation of the pool its lending header does not give.
#[test]
fn each_link_header_compiles_optimized_with_every_warning_an_error() {
    let Some(cc) = toolchain::locate("gcc") else {
        toolchain::skipped(
            "each_link_header_compiles_optimized_with_every_warning_an_error: gcc not on PATH",
        );
        return;
    };
    let Some(cxx) = toolchain::locate("g++") else {
        toolchain::skipped(
            "each_link_header_compiles_optimized_with_every_warning_an_error: g++ not on PATH",
        );
        return;
    };
    let mut refused = Vec::new();
    for document in C11_LINKS {
        let out = generate(&[*document], "c11");
        let unit = out.path().join("link_unit.c");
        let header = document.trim_end_matches(".scxml");
        std::fs::write(&unit, format!("#include \"{header}.h\"\n")).expect("write the unit");
        let mut command = Command::new(&cc);
        command.args(C11).args(keep_inline_functions(&cc));
        for include in sce_include_dirs() {
            command.arg("-I").arg(include);
        }
        let output = command
            .arg("-I")
            .arg(out.path())
            .arg(&unit)
            .arg(OPTIMIZATION)
            .args(WRITTEN_NOWHERE)
            .output()
            .expect("run the C compiler");
        if !output.status.success() {
            refused.push(format!(
                "C11 {document}:\n{}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    for (document, pool) in CPP_LINKS {
        let out = generate(&[*document], "cpp");
        let unit = out.path().join("link_unit.cpp");
        std::fs::write(&unit, cpp_link_unit(document, *pool)).expect("write the unit");
        let output = compile(&cxx, out.path(), &unit)
            .args(keep_inline_functions(&cxx))
            .arg(OPTIMIZATION)
            .args(WRITTEN_NOWHERE)
            .output()
            .expect("run the C++ compiler");
        if !output.status.success() {
            refused.push(format!(
                "C++ {document}:\n{}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
    }
    assert!(
        refused.is_empty(),
        "a link header does not compile optimized with every warning an error:\n{}",
        refused.join("\n")
    );
}
