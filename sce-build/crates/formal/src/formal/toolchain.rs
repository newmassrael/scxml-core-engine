// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The tools the formal judges run, pinned by the judge (docs/adr/0146, D3).
//!
//! `tools/formal/toolchain.json` names each tool's release, where it is fetched
//! from and the sha256 of what is fetched. It is compiled into the binary, so a
//! binary of a revision knows its pins without a tree, and a consumer that pins
//! the revision pins the tools with it: the judge and its tools are what this
//! repository's gates ran together. The pins, the installer and the procedures
//! stand in `tools/formal` and in no crate of the generator, which only carries
//! them: a build machine keys a tool it installed by the path and the text of
//! its procedure (`bx.toml`), so where a crate stands is no part of either.
//!
//! A judge never fetches; `sce-codegen formal install` does, by the installer
//! beside the pins (`install_tool.sh`, compiled in as [`INSTALLER`]), which
//! fetches by `curl`, admits the bytes by their digest and runs the tool's own
//! procedure over them (`install/<tool>.sh`, compiled in as [`PROCEDURES`]). A
//! build machine's tool store runs the same procedure from the tree, over the
//! files its declaration names by the same address and digest and it has fetched
//! itself, so what puts a tool together is written once, and the pins are read
//! from this one file by both. The transport is not trusted, the digest is
//! (the fixed-output derivations of Nix, Dolstra 2006). A judge admits what it
//! finds by the same digest before it runs it, so a tool replaced under the same
//! name is refused as `formal/tool-unavailable`, never run.
//!
//! The Java runtime TLC and Apalache run on is pinned with them: a tool pinned by
//! its digest that runs on whatever virtual machine a machine has is not pinned.
//! It is a JDK, since TLC is built from its source ([`TlcBuild`]), by the
//! pinned Ant on that JDK.
//!
//! Storm, the probabilistic checker of the level of quantity (docs/adr/0119,
//! D3), is published as a Debian package and no static build: the package holds
//! the program and the libraries built with it, and asks the system for the
//! arithmetic and solver libraries (GMP, CLN, GiNaC, GLPK, Z3, libarchive). Those
//! are named where a gate's system packages are, in the host image
//! (docs/adr/0145) and in `bx.toml` for a build machine; the package is
//! unpacked, never installed, and its program is run with its own libraries.
//!
//! TLAPS, the TLA+ proof system, and Kani, the model checker of Rust, are pinned
//! as the others are (docs/adr/0146, D3): TLAPS for the theorems of arithmetic
//! whose size is essential and no bound of a model checker reaches, Kani for
//! harnesses generated from the contracts of a seam. TLAPS is pinned by its
//! source (docs/adr/0179, "tlapm is pinned by its source"): the commit of
//! tlaplus/tlapm and the digest of its archive, and everything its build reads
//! by a pin of its own ([`TlapsBuild`]). Kani runs on the Rust
//! release its bundle was built against, kept where `scripts/install_rust.sh`
//! keeps every declared release, as the one Verus runs on is. CBMC, the model
//! checker of C, is pinned on its own for the harnesses of C11 seams (ADR 0156,
//! D13), apart from the CBMC Kani's bundle carries.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::tools::Tools;
use super::FormalError;

/// The surface's stability (docs/adr/0146, D5; `SCE_WIRE_CONTRACTS.md`), which the
/// header of `schemas/sce-formal-toolchain.v1.schema.json` repeats.
pub const TOOLCHAIN_SCHEMA_STATUS: &str = "pre-release";

/// The pins, as the file spells them.
pub const TOOLCHAIN_JSON: &str = checkout_file!("tools/formal/toolchain.json");

/// TLC, the model checker of levels 2, 4 and 5, pinned by its source: `version`
/// is the full hash of one commit of tlaplus/tlaplus, and `url` and `sha256`
/// GitHub's archive of that commit and its digest. The archive is held to that
/// commit as well as to its digest, and the jar is built by the source tree's own
/// build ([`TlcBuild`]). A release is not what is pinned: TLA+ publishes none of
/// its 1.8 line whose bytes stay. The asset of the rolling release `v1.8.0` is
/// replaced in place (its digest moved between 2026-10-17 and 2026-11-19, and
/// again on 2026-12-06), so a machine that fetched it later got another program
/// under the same name, and Maven Central holds no 1.8 release, only snapshots it
/// removes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TlcPin {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

/// Verus, the checker of level 6, with the Rust release it was built with and
/// runs on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VerusPin {
    pub version: String,
    pub toolchain: String,
    pub url: String,
    pub sha256: String,
}

/// Apalache, the symbolic checker of level 3 (docs/adr/0115, D3): the
/// release's archive, which holds its launcher, its jar and the standard module
/// `Apalache` that a model extends to be read by it, and TLC with it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApalachePin {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

/// The Java runtime TLC and Apalache run on: the archive of Eclipse Temurin's
/// JDK for Linux on x64, which unpacks as `jdk-<version>/`, and whose `javac`
/// TLC is built by. Apalache 0.63.0 is built for Java 21 (class file 65): on
/// 2026-11-27 a build machine whose `java` was 17 answered
/// `UnsupportedClassVersionError` to every inductive run, a run that judged
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JavaPin {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

/// Apache Ant, which runs the build of TLC's source (its `customBuild.xml`):
/// the archive of the release's binary distribution, which unpacks as
/// `apache-ant-<version>/`. It is an input of that build alone; the judge
/// never runs it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AntPin {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

/// Everything the build of TLC reads: the source of the commit `tlc` names,
/// built by the Ant `ant` names on the JDK `java` names. The source tree
/// holds the libraries it compiles against, so nothing else is fetched.
#[derive(Debug, Clone, Copy)]
pub struct TlcBuild<'a> {
    pub tlc: &'a TlcPin,
    pub ant: &'a AntPin,
    pub java: &'a JavaPin,
}

impl TlcBuild<'_> {
    /// Each pin the build reads, by its name in the pins and as the
    /// installer reads it; `tool` names the tool a refusal is of.
    fn pin_lines(&self, tool: &str) -> Result<Vec<(&'static str, String)>, FormalError> {
        Ok(vec![
            ("tlc", pin_line(tool, self.tlc)?),
            ("ant", pin_line(tool, self.ant)?),
            ("java", pin_line(tool, self.java)?),
        ])
    }

    /// The pins the build reads, a line of each.
    fn record(&self) -> String {
        format!(
            "tlc {} {} {}\nant {} {} {}\njava {} {} {}\n",
            self.tlc.version,
            self.tlc.url,
            self.tlc.sha256,
            self.ant.version,
            self.ant.url,
            self.ant.sha256,
            self.java.version,
            self.java.url,
            self.java.sha256
        )
    }

    /// The lowercase hex sha256 of every pin the build reads. A jar built
    /// twice is not the same bytes, so what TLC decided is keyed by what its
    /// jar was built from: this digest moves with any of them.
    pub fn digest(&self) -> String {
        hex(&Sha256::digest(self.record().as_bytes()))
    }
}

/// Storm, the probabilistic model checker of the level of quantity
/// (docs/adr/0119, D3): the release's Debian 12 package for x64, whose
/// `usr/bin/storm-<version>` is run with the libraries of its `usr/lib`. The
/// Debian 12 build and not the Debian 13 one: it asks the C library for no
/// symbol past GLIBC_2.34, which the Ubuntu 24.04 of the host image has, and the
/// Debian 13 build asks for a newer one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StormPin {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

/// TLAPS, the TLA+ proof system, pinned by its source: `commit` is the full
/// hash of one commit of tlaplus/tlapm, and `url` and `sha256` GitHub's archive
/// of that commit and its digest. The archive records the commit it was made
/// from, and it is held to `commit` as well as to its digest, so the pin is as
/// reproducible as a release's. A release is not what is pinned: the
/// last stable one, 1.5.0, cannot parse the standard module `Apalache` every
/// model here extends through `Values.tla`, and the `1.6.0-pre` after it is a
/// rolling pre-release whose asset is replaced, as TLC's rolling `v1.8.0` is.
/// `version` names the line the commit is of and the commit's first twelve hex
/// digits, so the place the build is kept at is the commit's.
///
/// `output` names the form the pinned release reports what it proved in, which
/// the judge reads by the one reader of that form (docs/adr/0179, D5): the
/// release and the reading of its output move together, in this pin, and no
/// runner reads a release's output by what another release printed.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TlapsPin {
    pub version: String,
    pub commit: String,
    pub url: String,
    pub sha256: String,
    pub output: TlapsOutput,
}

/// An input of TLAPS's build that is fetched by a pin of its own and admitted
/// by its digest: the opam program, the opam repository at one commit (whose
/// `version` is that commit's full hash), and the back ends tlapm's makefiles
/// fetch, Isabelle, Z3 and LS4. Zenon is not one: its source is in tlapm's.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TlapsInputPin {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

/// The OCaml packages TLAPS is built with, as `opam switch export` writes a
/// switch: the switch tlapm at the pinned commit was built in on 2026-12-01,
/// its compiler OCaml 5.5.2 and every package at the version it held. tlapm
/// names its packages and no versions ("not yet declarative", its
/// DEVELOPING.md), so this is its lock: opam installs exactly these, from the
/// opam repository at the commit its pin names, which holds each package's
/// source digest.
pub const TLAPM_SWITCH: &str = checkout_file!("tools/formal/install/tlapm-switch.export");

/// The path the export is kept at from the directory of the pins: beside the
/// procedure of TLAPS, which reads it there.
const TLAPM_SWITCH_FILE: &str = "install/tlapm-switch.export";

/// The installer's names of the inputs of TLAPS's build in the pins.
const TLAPS_INPUTS: [&str; 6] = [
    "opam",
    "opam_repository",
    "isabelle",
    "z3",
    "ls4",
    "community_modules",
];

/// Everything TLAPS's build reads (docs/adr/0179, "tlapm is pinned by its
/// source"): the source of the commit `tlaps` names; `opam`, which installs the
/// packages of `switch` from `opam_repository`; and the back ends tlapm's
/// makefiles fetch, given to them from their pins: Isabelle, Z3, LS4, and SANY,
/// which is the jar built from the pinned TLC's source by TLC's own build
/// (`sany`), since what tlapm's build asks for is a rolling asset no digest
/// pins; and the TLA+ Community Modules its standard library ships, a dated
/// release given for the latest one the build asks for.
#[derive(Debug, Clone, Copy)]
pub struct TlapsBuild<'a> {
    pub tlaps: &'a TlapsPin,
    pub opam: &'a TlapsInputPin,
    pub opam_repository: &'a TlapsInputPin,
    pub isabelle: &'a TlapsInputPin,
    pub z3: &'a TlapsInputPin,
    pub ls4: &'a TlapsInputPin,
    pub community_modules: &'a TlapsInputPin,
    pub sany: TlcBuild<'a>,
    pub switch: &'a str,
}

impl<'a> TlapsBuild<'a> {
    /// The inputs fetched by a pin of their own, by their names in the pins.
    fn inputs(&self) -> [(&'static str, &'a TlapsInputPin); 6] {
        let [opam, opam_repository, isabelle, z3, ls4, community_modules] = TLAPS_INPUTS;
        [
            (opam, self.opam),
            (opam_repository, self.opam_repository),
            (isabelle, self.isabelle),
            (z3, self.z3),
            (ls4, self.ls4),
            (community_modules, self.community_modules),
        ]
    }

    /// The pins the installer is run beside, a line of each: TLAPS's own, the
    /// inputs of its build, and those of the TLC its SANY is built from.
    fn pin_lines(&self) -> Result<Vec<(&'static str, String)>, FormalError> {
        let mut pins = vec![("tlaps", pin_line("TLAPS", self.tlaps)?)];
        for (key, pin) in self.inputs() {
            pins.push((key, pin_line("TLAPS", pin)?));
        }
        pins.extend(self.sany.pin_lines("TLAPS")?);
        Ok(pins)
    }

    /// The lowercase hex sha256 of every pin the build reads and of the
    /// switch's export: what was built is a function of these, so a key of
    /// what it proved names this digest, and moves with any of them.
    pub fn digest(&self) -> String {
        let mut text = format!(
            "tlaps {} {} {} {} {}\n",
            self.tlaps.version,
            self.tlaps.commit,
            self.tlaps.url,
            self.tlaps.sha256,
            self.tlaps.output.name()
        );
        for (key, pin) in self.inputs() {
            text.push_str(&format!(
                "{key} {} {} {}\n",
                pin.version, pin.url, pin.sha256
            ));
        }
        text.push_str(&self.sany.record());
        text.push_str(self.switch);
        hex(&Sha256::digest(text.as_bytes()))
    }
}

/// Whether `commit` is the full hash of a commit: 40 lowercase hex digits.
fn is_commit(commit: &str) -> bool {
    commit.len() == 40
        && commit
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// A form tlapm reports what it proved in, as a pin of TLAPS names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TlapsOutput {
    /// The messages tlapm writes for the TLA+ Toolbox (`--toolbox 0 0`, the
    /// first version of that protocol, which tlapm writes unless told another):
    /// blocks of `@!!` lines on the standard error, one for the count of
    /// obligations and one for each change of an obligation's status, beside
    /// what `--summary` prints of the proofs a module leaves missing or
    /// omitted.
    Toolbox,
}

impl TlapsOutput {
    /// The form's name, as the pin spells it.
    pub fn name(self) -> &'static str {
        match self {
            TlapsOutput::Toolbox => "toolbox",
        }
    }
}

/// Kani, the bounded model checker of Rust: the release bundle for Linux on x64,
/// which `cargo kani setup` fetches, with the dated nightly it was built
/// against. The bundle names that nightly in its `rust-toolchain-version`, and
/// the installer refuses a bundle that names another.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct KaniPin {
    pub version: String,
    pub toolchain: String,
    pub url: String,
    pub sha256: String,
}

/// CBMC, the bounded model checker of C, for the harnesses of C11 seams: the
/// release's Debian package for Ubuntu 24.04 on x64, unpacked and never
/// installed, whose `usr/bin/cbmc` is run with the programs of its `usr/bin`
/// first on the search path. It asks the system for the C and C++ runtimes and
/// for `gcc`, which preprocesses the C it reads. Kani's bundle carries a CBMC
/// of its own, built for it, which this pin does not replace.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CbmcPin {
    pub version: String,
    pub url: String,
    pub sha256: String,
}

/// Every pinned tool.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Toolchain {
    pub tlc: TlcPin,
    pub verus: VerusPin,
    pub apalache: ApalachePin,
    pub java: JavaPin,
    pub ant: AntPin,
    pub storm: StormPin,
    pub tlaps: TlapsPin,
    pub opam: TlapsInputPin,
    pub opam_repository: TlapsInputPin,
    pub isabelle: TlapsInputPin,
    pub z3: TlapsInputPin,
    pub ls4: TlapsInputPin,
    pub community_modules: TlapsInputPin,
    pub kani: KaniPin,
    pub cbmc: CbmcPin,
}

impl Toolchain {
    /// What the pinned TLC is built from.
    pub fn tlc_build(&self) -> TlcBuild<'_> {
        TlcBuild {
            tlc: &self.tlc,
            ant: &self.ant,
            java: &self.java,
        }
    }

    /// What the pinned TLAPS is built from.
    pub fn tlaps_build(&self) -> TlapsBuild<'_> {
        TlapsBuild {
            tlaps: &self.tlaps,
            opam: &self.opam,
            opam_repository: &self.opam_repository,
            isabelle: &self.isabelle,
            z3: &self.z3,
            ls4: &self.ls4,
            community_modules: &self.community_modules,
            sany: self.tlc_build(),
            switch: TLAPM_SWITCH,
        }
    }
}

/// The pins this binary was built with.
pub fn pinned() -> Toolchain {
    serde_json::from_str(TOOLCHAIN_JSON)
        .expect("tools/formal/toolchain.json is held to its shape by the unit tests")
}

fn unavailable(tool: &str, detail: impl Into<String>) -> FormalError {
    FormalError::ToolUnavailable {
        tool: tool.to_string(),
        detail: detail.into(),
    }
}

pub(super) fn home() -> Result<PathBuf, FormalError> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| {
            unavailable(
                "a home directory",
                "HOME is not set, and the tools are kept under it",
            )
        })
}

/// The name of the jar under the place the pinned TLC is built into.
const TLC_JAR: &str = "tla2tools.jar";

/// Where the pinned TLC is built into: `~/.local/tlc/<commit>`, the place
/// `bx.toml` declares for a build machine. It holds the jar, the record of the
/// digest its build gave it (`tla2tools.jar.sha256`), and `bin/tla2tools`,
/// which answers `--version` with the commit while the jar is that one.
pub fn tlc_home(pin: &TlcPin) -> Result<PathBuf, FormalError> {
    Ok(home()?.join(".local").join("tlc").join(&pin.version))
}

/// Where the jar of the pinned TLC is: under [`tlc_home`], or the file
/// `TLA2TOOLS` names. Either is admitted by the digest its build recorded
/// beside it.
pub fn tlc_place(pin: &TlcPin) -> Result<PathBuf, FormalError> {
    if let Some(named) = std::env::var_os("TLA2TOOLS").filter(|named| !named.is_empty()) {
        return Ok(PathBuf::from(named));
    }
    Ok(tlc_home(pin)?.join(TLC_JAR))
}

/// The record of the digest the build of the jar at `jar` gave it: the file
/// beside it named as the jar with `.sha256` after, in the form `sha256sum`
/// writes.
fn tlc_record(jar: &Path) -> PathBuf {
    let mut name = jar.as_os_str().to_owned();
    name.push(".sha256");
    PathBuf::from(name)
}

/// Where the pinned Apalache is unpacked: `~/.local/apalache/<version>`, the
/// place `bx.toml` declares for a build machine.
pub fn apalache_place(pin: &ApalachePin) -> Result<PathBuf, FormalError> {
    Ok(home()?.join(".local").join("apalache").join(&pin.version))
}

/// Where the pinned JDK is unpacked: `~/.local/jdk/<version>`, the place
/// `bx.toml` declares for a build machine.
pub fn java_place(pin: &JavaPin) -> Result<PathBuf, FormalError> {
    Ok(home()?.join(".local").join("jdk").join(&pin.version))
}

/// Where the pinned Storm is unpacked: `~/.local/storm/<version>`, the place
/// `bx.toml` declares for a build machine.
pub fn storm_place(pin: &StormPin) -> Result<PathBuf, FormalError> {
    Ok(home()?.join(".local").join("storm").join(&pin.version))
}

/// Where the pinned TLAPS is installed: `~/.local/tlaps/<version>`, the place
/// `bx.toml` declares for a build machine.
pub fn tlaps_place(pin: &TlapsPin) -> Result<PathBuf, FormalError> {
    Ok(home()?.join(".local").join("tlaps").join(&pin.version))
}

/// The directory of the standard modules of proofs (`TLAPS.tla` among them)
/// under the TLAPS whose place is `home`: `lib/tlapm/stdlib`, where tlapm's
/// relocatable release keeps them.
pub fn tlaps_library(home: &Path) -> PathBuf {
    home.join("lib").join("tlapm").join("stdlib")
}

/// The program `bin/java` of the Java runtime whose home is `home`.
pub fn java_program(home: &Path) -> PathBuf {
    home.join("bin").join("java")
}

/// What a refusal names as the tool when the Java runtime is missing.
const JAVA: &str = "the Java runtime TLC and Apalache run on";

/// The directory under an unpacked Apalache that holds its standard modules
/// TLC reads (`APALACHE_LIBRARY`), taken out of the release's jar by
/// `formal install`.
const APALACHE_MODULES: &str = "modules";

/// The lowercase hex of a digest's bytes.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The standard modules of the pinned Apalache that TLC does not hold and
/// reads a model that extends them with: `Apalache`, its operators, and
/// `Variants`, the tagged values a document's events and calls are
/// (docs/adr/0156, D17). The installer takes each out of the release's jar.
pub const APALACHE_LIBRARY: [&str; 2] = ["Apalache", "Variants"];

/// The modules of [`APALACHE_LIBRARY`] the directory `modules` does not hold,
/// each as its file's name.
fn missing_library(modules: &Path) -> Vec<String> {
    APALACHE_LIBRARY
        .iter()
        .map(|name| format!("{name}.tla"))
        .filter(|file| !modules.join(file).is_file())
        .collect()
}

/// The lowercase hex sha256 of a file's bytes.
pub fn sha256_of(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    std::io::copy(&mut file, &mut hasher)?;
    Ok(hex(&hasher.finalize()))
}

/// The pinned TLC, found and admitted by the digest its build recorded.
pub fn admitted_tlc(pin: &TlcPin) -> Result<PathBuf, FormalError> {
    let jar = tlc_place(pin)?;
    if !jar.is_file() {
        return Err(unavailable(
            "TLC",
            format!("no TLC at {}: sce-codegen formal install", jar.display()),
        ));
    }
    admit_tlc(&jar)?;
    Ok(jar)
}

/// Refuse the TLC at `jar` unless its bytes are the ones its build recorded
/// beside it ([`tlc_record`]): a jar is run as it is found, with nothing
/// unpacked from it, so it is admitted by its digest each time it is found.
/// What was admitted by the pin's digest is the source it was built from, by
/// `formal install`; a jar built twice is not the same bytes, so no pin can
/// name the jar's.
fn admit_tlc(jar: &Path) -> Result<(), FormalError> {
    let record = tlc_record(jar);
    let recorded = std::fs::read_to_string(&record).map_err(|e| {
        unavailable(
            "TLC",
            format!(
                "no record of the digest the build of {} gave it at {}: {e}; remove {} and run \
                 sce-codegen formal install",
                jar.display(),
                record.display(),
                jar.display()
            ),
        )
    })?;
    let recorded = recorded.split_whitespace().next().unwrap_or_default();
    let actual = sha256_of(jar)
        .map_err(|e| unavailable("TLC", format!("cannot read {}: {e}", jar.display())))?;
    if actual != recorded {
        return Err(unavailable(
            "TLC",
            format!(
                "{} is not the jar its build recorded (sha256 {actual}, recorded {recorded} in {})",
                jar.display(),
                record.display()
            ),
        ));
    }
    Ok(())
}

/// The pinned Verus and the Rust release it runs on, found among `tools`. Verus
/// is not admitted by digest here: what was admitted is the archive it was unpacked
/// from, by `formal install`, and the program answers its release by itself.
pub fn admitted_verus(tools: &Tools, pin: &VerusPin) -> Result<PathBuf, FormalError> {
    let tool = tools.verus(pin).join("bin").join("verus");
    if !tool.is_file() {
        return Err(unavailable(
            "Verus",
            format!(
                "no Verus at {}: {}",
                tool.display(),
                tools.put_there_by("sce-codegen formal install")
            ),
        ));
    }
    let rust = tools.rust(&pin.toolchain);
    if !rust.join("lib").is_dir() {
        return Err(no_release(
            tools,
            "the Rust release Verus runs on",
            &pin.toolchain,
        ));
    }
    Ok(tool)
}

/// The refusal of the Rust release `release`, which `whose` names, where
/// `tools` do not hold it.
fn no_release(tools: &Tools, whose: &str, release: &str) -> FormalError {
    unavailable(
        whose,
        format!(
            "no Rust {release} at {}: {}",
            tools.rust(release).display(),
            tools.put_there_by(&format!(
                "scripts/install_rust.sh --declared {release} in this repository"
            ))
        ),
    )
}

/// The pinned Apalache, found: the program `bin/apalache` under the unpacked
/// release. It is not admitted by digest here, as Verus is not: what was
/// admitted is the archive it was unpacked from, by `formal install`.
pub fn admitted_apalache(pin: &ApalachePin) -> Result<PathBuf, FormalError> {
    let tool = apalache_place(pin)?.join("bin").join("apalache");
    if !tool.is_file() {
        return Err(unavailable(
            "Apalache",
            format!(
                "no Apalache at {}: sce-codegen formal install",
                tool.display()
            ),
        ));
    }
    Ok(tool)
}

/// The pinned Java runtime, found: the directory it was unpacked into, whose
/// `bin/java` TLC and Apalache are run by. It is not admitted by digest here,
/// as Verus and Apalache are not: what was admitted is the archive it was
/// unpacked from, by `formal install`, and the release is in its place's name.
pub fn admitted_java(pin: &JavaPin) -> Result<PathBuf, FormalError> {
    let home = java_place(pin)?;
    let java = java_program(&home);
    if !java.is_file() {
        return Err(unavailable(
            JAVA,
            format!(
                "no Java {} at {}: sce-codegen formal install",
                pin.version,
                java.display()
            ),
        ));
    }
    Ok(home)
}

/// The pinned Storm, found: the program `bin/storm` under the unpacked
/// package. It is not admitted by digest here, as Apalache is not: what was
/// admitted is the package it was unpacked from, by `formal install`.
pub fn admitted_storm(pin: &StormPin) -> Result<PathBuf, FormalError> {
    let tool = storm_place(pin)?.join("bin").join("storm");
    if !tool.is_file() {
        return Err(unavailable(
            "Storm",
            format!("no Storm at {}: sce-codegen formal install", tool.display()),
        ));
    }
    Ok(tool)
}

/// The pinned TLAPS, found: the program `bin/tlaps` under the release its
/// source was built into. It is not admitted by digest here, as Apalache is
/// not: what was admitted is the source and every input it was built from, by
/// `formal install`.
pub fn admitted_tlaps(pin: &TlapsPin) -> Result<PathBuf, FormalError> {
    let tool = tlaps_place(pin)?.join("bin").join("tlaps");
    if !tool.is_file() {
        return Err(unavailable(
            "TLAPS",
            format!("no TLAPS at {}: sce-codegen formal install", tool.display()),
        ));
    }
    Ok(tool)
}

/// The pinned Kani and the Rust release it runs on, found among `tools`: the
/// program `bin/kani` under the unpacked bundle, and the release its link
/// `toolchain` leads to, which is one of `tools` and no other, since Kani's
/// driver runs that release's cargo through it. Kani is not admitted by digest
/// here, as Verus is not: what was admitted is the bundle it was unpacked from, by
/// `formal install`.
pub fn admitted_kani(tools: &Tools, pin: &KaniPin) -> Result<PathBuf, FormalError> {
    let place = tools.kani(pin);
    let tool = place.join("bin").join("kani");
    if !tool.is_file() {
        return Err(unavailable(
            "Kani",
            format!(
                "no Kani at {}: {}",
                tool.display(),
                tools.put_there_by("sce-codegen formal install")
            ),
        ));
    }
    let whose = "the Rust release Kani runs on";
    let rust = tools.rust(&pin.toolchain);
    if !rust.join("lib").is_dir() {
        return Err(no_release(tools, whose, &pin.toolchain));
    }
    if !tools.leads_to(&place.join("toolchain"), &rust) {
        return Err(unavailable(
            whose,
            format!(
                "{} does not lead to Rust {} at {}: it was installed under another home; \
                 remove {} and run sce-codegen formal install",
                place.join("toolchain").display(),
                pin.toolchain,
                rust.display(),
                place.display()
            ),
        ));
    }
    Ok(tool)
}

/// The pinned CBMC, found among `tools`: the program `bin/cbmc` under the
/// unpacked package. It is not admitted by digest here, as Storm is not: what was
/// admitted is the package it was unpacked from, by `formal install`.
pub fn admitted_cbmc(tools: &Tools, pin: &CbmcPin) -> Result<PathBuf, FormalError> {
    let tool = tools.cbmc(pin).join("bin").join("cbmc");
    if !tool.is_file() {
        return Err(unavailable(
            "CBMC",
            format!(
                "no CBMC at {}: {}",
                tool.display(),
                tools.put_there_by("sce-codegen formal install")
            ),
        ));
    }
    Ok(tool)
}

/// The directory that holds the standard modules of the pinned release
/// (`APALACHE_LIBRARY`), found. TLC reads a model that extends them from
/// there, so the modules both tools read are the one release's
/// (docs/adr/0146, D3).
pub fn admitted_apalache_modules(pin: &ApalachePin) -> Result<PathBuf, FormalError> {
    apalache_modules_in(&apalache_place(pin)?)
}

/// The directory of the standard modules of the Apalache unpacked at `place`
/// ([`admitted_apalache_modules`]), or why there is none to read: no
/// Apalache installed there, which `formal install` puts there, or a release
/// installed without every module of [`APALACHE_LIBRARY`], which an earlier
/// installer left so and the installer refuses to put a tool over.
fn apalache_modules_in(place: &Path) -> Result<PathBuf, FormalError> {
    if !place.is_dir() {
        return Err(unavailable(
            "Apalache's standard modules",
            format!(
                "no Apalache is installed at {}, whose standard modules a model that extends \
                 them is read with: run sce-codegen formal install",
                place.display()
            ),
        ));
    }
    let modules = place.join(APALACHE_MODULES);
    let missing = missing_library(&modules);
    if !missing.is_empty() {
        return Err(unavailable(
            "Apalache's standard modules",
            format!(
                "no {} in {}, which a model that extends them is read with: remove {} and \
                 run sce-codegen formal install",
                missing.join(" or "),
                modules.display(),
                place.display()
            ),
        ));
    }
    Ok(modules)
}

/// What one install did, for its report line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Installed {
    /// The tool was there and is the one pinned.
    Present(PathBuf),
    /// The tool was fetched, admitted and put there.
    Fetched(PathBuf),
}

/// The installer of the pinned tools, as the tree holds it beside the pins: it
/// fetches the files a tool is put together from, admits each by the digest its
/// pin names and runs the tool's procedure over them ([`PROCEDURES`];
/// docs/adr/0146, D3). It is compiled into the binary with the pins, so `formal
/// install` needs no tree. A build machine's tool store runs the procedure alone.
pub const INSTALLER: &str = checkout_file!("tools/formal/install_tool.sh");

/// What the installer runs, each file by its path beside it and its text: the
/// procedure of each tool, which puts it together from the files admitted, and
/// `source_of_commit.sh`, which two of them run. A tool has a file of its own
/// because a build machine keys what it installed by the files that made it
/// (`bx.toml`, a table for each tool), so a change of one builds one tool again.
pub const PROCEDURES: [(&str, &str); 9] = [
    (
        "install/apalache.sh",
        checkout_file!("tools/formal/install/apalache.sh"),
    ),
    (
        "install/cbmc.sh",
        checkout_file!("tools/formal/install/cbmc.sh"),
    ),
    (
        "install/java.sh",
        checkout_file!("tools/formal/install/java.sh"),
    ),
    (
        "install/kani.sh",
        checkout_file!("tools/formal/install/kani.sh"),
    ),
    (
        "install/source_of_commit.sh",
        checkout_file!("tools/formal/install/source_of_commit.sh"),
    ),
    (
        "install/storm.sh",
        checkout_file!("tools/formal/install/storm.sh"),
    ),
    (
        "install/tlaps.sh",
        checkout_file!("tools/formal/install/tlaps.sh"),
    ),
    (
        "install/tlc.sh",
        checkout_file!("tools/formal/install/tlc.sh"),
    ),
    (
        "install/verus.sh",
        checkout_file!("tools/formal/install/verus.sh"),
    ),
];

/// A pin as the installer reads it: one line of JSON.
fn pin_line<P: Serialize>(tool: &str, pin: &P) -> Result<String, FormalError> {
    serde_json::to_string(pin)
        .map_err(|e| unavailable(tool, format!("cannot write its pin for the installer: {e}")))
}

/// Install the tool `pin` pins, whose name in the pins is `key` and in a
/// refusal `tool`, into `place` by the installer, run beside a
/// `toolchain.json` that holds that pin alone.
fn run_installer<P: Serialize>(
    tool: &str,
    key: &str,
    pin: &P,
    place: &Path,
) -> Result<(), FormalError> {
    run_installer_with(tool, key, &[(key, pin_line(tool, pin)?)], &[], place)
}

/// Install the tool whose name in the pins is `key` and in a refusal `tool`
/// into `place` by the installer, run beside a `toolchain.json` that holds
/// `pins` (each a name and its pin's line), beside the procedures and beside
/// `files` (each a name and its text), as the tree holds them. `place` is absent
/// or an empty directory: the installer refuses one that holds anything, and puts
/// the tool there whole or not at all.
fn run_installer_with(
    tool: &str,
    key: &str,
    pins: &[(&str, String)],
    files: &[(&str, &str)],
    place: &Path,
) -> Result<(), FormalError> {
    let scratch = super::WorkDir::new("install")?;
    let script = write_installer(scratch.path(), tool, pins, files)?;
    let ran = Command::new("bash")
        .arg(&script)
        .arg(key)
        .arg(place)
        .output()
        .map_err(|e| unavailable(tool, format!("cannot run bash for its installer: {e}")))?;
    if !ran.status.success() {
        return Err(unavailable(
            tool,
            format!(
                "its installer did not put it at {}: {}",
                place.display(),
                String::from_utf8_lossy(&ran.stderr).trim()
            ),
        ));
    }
    Ok(())
}

/// Write the installer into `dir` beside a `toolchain.json` that holds
/// `pins` (each a name and its pin's line), the procedures it runs and `files`
/// (each a name and its text), laid out as the tree holds them: the installer's
/// path. A refusal names `tool`.
fn write_installer(
    dir: &Path,
    tool: &str,
    pins: &[(&str, String)],
    files: &[(&str, &str)],
) -> Result<PathBuf, FormalError> {
    let lines: Vec<String> = pins
        .iter()
        .map(|(name, line)| format!("  \"{name}\": {line}"))
        .collect();
    let pins = format!("{{\n{}\n}}\n", lines.join(",\n"));
    for (name, text) in [
        ("install_tool.sh", INSTALLER),
        ("toolchain.json", pins.as_str()),
    ]
    .into_iter()
    .chain(PROCEDURES)
    .chain(files.iter().copied())
    {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap_or(dir))
            .and_then(|()| std::fs::write(&path, text))
            .map_err(|e| unavailable(tool, format!("cannot write {}: {e}", path.display())))?;
    }
    Ok(dir.join("install_tool.sh"))
}

/// Build the pinned TLC into `place` (`tlc_home`), unless it is there: the
/// source of the commit its pin names, admitted by its digest and held to that
/// commit, built by the source tree's own build with the Ant and the JDK of
/// `build`, each admitted by its digest, in a home of its own. The place
/// holds the jar, the record of its digest, and `bin/tla2tools`. A jar there
/// that is not the one its build recorded is refused, never taken as present.
pub fn install_tlc(build: &TlcBuild<'_>, place: &Path) -> Result<Installed, FormalError> {
    if !is_commit(&build.tlc.version) {
        return Err(unavailable(
            "TLC",
            format!(
                "its pin names no commit of 40 lowercase hex digits as its version ({:?}): TLC \
                 is built from the source of one commit of tlaplus/tlaplus, and its pin names \
                 that commit's full hash",
                build.tlc.version
            ),
        ));
    }
    if place.join("bin").join("tla2tools").is_file() {
        admit_tlc(&place.join(TLC_JAR))?;
        return Ok(Installed::Present(place.to_path_buf()));
    }
    run_installer_with("TLC", "tlc", &build.pin_lines("TLC")?, &[], place)?;
    Ok(Installed::Fetched(place.to_path_buf()))
}

/// Fetch the pinned Verus into `place` ([`Tools::verus`]), unless it is there:
/// the release's `x86-linux` archive, admitted by its digest and unpacked, with
/// `bin/verus`, the program run on its Rust release with no rustup.
pub fn install_verus(pin: &VerusPin, place: &Path) -> Result<Installed, FormalError> {
    if place.join("bin").join("verus").is_file() {
        return Ok(Installed::Present(place.to_path_buf()));
    }
    run_installer("Verus", "verus", pin, place)?;
    Ok(Installed::Fetched(place.to_path_buf()))
}

/// Fetch the pinned JDK into `place` (`java_place`), unless it is there: the
/// archive, admitted by its digest, whose `jdk-<version>/` is the JDK.
pub fn install_java(pin: &JavaPin, place: &Path) -> Result<Installed, FormalError> {
    if java_program(place).is_file() {
        return Ok(Installed::Present(place.to_path_buf()));
    }
    run_installer(JAVA, "java", pin, place)?;
    Ok(Installed::Fetched(place.to_path_buf()))
}

/// Fetch the pinned Apalache into `place` (`apalache_place`), unless it is
/// there: the release's archive, admitted by its digest and unpacked, with the
/// standard modules of [`APALACHE_LIBRARY`] taken out of its jar into
/// `modules/`, where TLC reads them for a model that extends them, and
/// `bin/apalache`, the release's own launcher behind a line that answers
/// `--version` with no JVM. A place that holds the launcher and not every one
/// of those modules was put there by an earlier installer, and is refused:
/// the installer puts a tool only where nothing is.
pub fn install_apalache(pin: &ApalachePin, place: &Path) -> Result<Installed, FormalError> {
    if place.join("bin").join("apalache").is_file() {
        let missing = missing_library(&place.join(APALACHE_MODULES));
        if !missing.is_empty() {
            return Err(unavailable(
                "Apalache",
                format!(
                    "{} holds the release without {} in {APALACHE_MODULES}/, which an earlier \
                     installer did not take out of its jar: remove it and run sce-codegen \
                     formal install",
                    place.display(),
                    missing.join(" or ")
                ),
            ));
        }
        return Ok(Installed::Present(place.to_path_buf()));
    }
    run_installer("Apalache", "apalache", pin, place)?;
    Ok(Installed::Fetched(place.to_path_buf()))
}

/// Fetch the pinned Storm into `place` (`storm_place`), unless it is there:
/// the Debian package, admitted by its digest and unpacked, never installed,
/// with `bin/storm`, the package's program run with the libraries the package
/// holds. What it asks of the system it does not get by being unpacked; the
/// image and the build machines name those libraries themselves.
pub fn install_storm(pin: &StormPin, place: &Path) -> Result<Installed, FormalError> {
    if place.join("bin").join("storm").is_file() {
        return Ok(Installed::Present(place.to_path_buf()));
    }
    run_installer("Storm", "storm", pin, place)?;
    Ok(Installed::Fetched(place.to_path_buf()))
}

/// Build the pinned TLAPS into `place` (`tlaps_place`), unless it is there:
/// the source of the commit its pin names, admitted by its digest and held to
/// that commit, built as tlapm's own build documents it (its OCaml packages by
/// opam, the package by the build its opam file states, then `make release`)
/// from `build`'s inputs alone, each admitted by its digest, in a home of its
/// own. `make release` checks the installation's basic proofs and its
/// relocation. `bin/tlaps` is `tlapm` run with the back
/// ends of its build. A pin that names no full commit is refused before
/// anything is fetched.
pub fn install_tlaps(build: &TlapsBuild<'_>, place: &Path) -> Result<Installed, FormalError> {
    if !is_commit(&build.tlaps.commit) {
        return Err(unavailable(
            "TLAPS",
            format!(
                "its pin names no commit of 40 lowercase hex digits ({:?}): TLAPS is built \
                 from the source of one commit of tlaplus/tlapm, and its pin names that \
                 commit's full hash",
                build.tlaps.commit
            ),
        ));
    }
    if place.join("bin").join("tlaps").is_file() {
        return Ok(Installed::Present(place.to_path_buf()));
    }
    run_installer_with(
        "TLAPS",
        "tlaps",
        &build.pin_lines()?,
        &[(TLAPM_SWITCH_FILE, build.switch)],
        place,
    )?;
    Ok(Installed::Fetched(place.to_path_buf()))
}

/// Install the pinned Kani into `place` ([`Tools::kani`]), unless it is there:
/// the release bundle, admitted by its digest and unpacked as
/// `cargo kani setup` unpacks it, with the link `toolchain` to the Rust release
/// it was built against ([`Tools::rust`]), and `bin/kani` and
/// `bin/cargo-kani`, its driver run with no rustup. The Rust release is
/// installed by `scripts/install_rust.sh`, not here.
pub fn install_kani(pin: &KaniPin, place: &Path) -> Result<Installed, FormalError> {
    if place.join("bin").join("kani").is_file() {
        return Ok(Installed::Present(place.to_path_buf()));
    }
    run_installer("Kani", "kani", pin, place)?;
    Ok(Installed::Fetched(place.to_path_buf()))
}

/// Install the pinned CBMC into `place` ([`Tools::cbmc`]), unless it is there:
/// the Debian package, admitted by its digest and unpacked, never installed,
/// with `bin/cbmc`, the package's program run with the programs of its package
/// first on the search path.
pub fn install_cbmc(pin: &CbmcPin, place: &Path) -> Result<Installed, FormalError> {
    if place.join("bin").join("cbmc").is_file() {
        return Ok(Installed::Present(place.to_path_buf()));
    }
    run_installer("CBMC", "cbmc", pin, place)?;
    Ok(Installed::Fetched(place.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turns red if a module of the library is not looked for, or one that is
    /// there is said to be missing.
    #[test]
    fn every_standard_module_of_apalache_tlc_reads_is_looked_for() {
        let place = super::super::WorkDir::new("apalache-library").expect("a directory");
        let modules = place.path();
        assert_eq!(missing_library(modules), ["Apalache.tla", "Variants.tla"]);
        std::fs::write(modules.join("Apalache.tla"), "").expect("a module");
        assert_eq!(missing_library(modules), ["Variants.tla"]);
        std::fs::write(modules.join("Variants.tla"), "").expect("a module");
        assert_eq!(missing_library(modules), Vec::<String>::new());
    }

    /// Turns red if a place where no Apalache is installed is told to be
    /// removed, a place that holds a release without the library is not, or
    /// the directory of a release with the whole library is not found.
    #[test]
    fn an_apalache_not_installed_is_to_be_installed_and_not_removed() {
        let dir = super::super::WorkDir::new("apalache-place").expect("a directory");
        let place = dir.path().join("0.63.0");
        let refusal = |error: FormalError| match error {
            FormalError::ToolUnavailable { tool, detail } => (tool, detail),
            other => panic!("{other:?}"),
        };
        let (tool, absent) = refusal(apalache_modules_in(&place).expect_err("none installed"));
        assert_eq!(tool, "Apalache's standard modules");
        assert!(
            absent.contains(&format!("no Apalache is installed at {}", place.display()))
                && absent.ends_with("run sce-codegen formal install"),
            "{absent}"
        );
        assert!(!absent.contains("remove"), "{absent}");
        let modules = place.join(APALACHE_MODULES);
        std::fs::create_dir_all(&modules).expect("a directory");
        let (_, partial) = refusal(apalache_modules_in(&place).expect_err("no library"));
        assert!(
            partial.contains("no Apalache.tla or Variants.tla in")
                && partial.contains(&format!("remove {} and", place.display())),
            "{partial}"
        );
        for name in APALACHE_LIBRARY {
            std::fs::write(modules.join(format!("{name}.tla")), "").expect("a module");
        }
        assert_eq!(apalache_modules_in(&place).expect("the modules"), modules);
    }

    #[test]
    fn the_pins_are_whole_and_of_their_shape() {
        let pins = pinned();
        for (tool, sha256, url) in [
            ("tlc", &pins.tlc.sha256, &pins.tlc.url),
            ("verus", &pins.verus.sha256, &pins.verus.url),
            ("apalache", &pins.apalache.sha256, &pins.apalache.url),
            ("java", &pins.java.sha256, &pins.java.url),
            ("ant", &pins.ant.sha256, &pins.ant.url),
            ("storm", &pins.storm.sha256, &pins.storm.url),
            ("tlaps", &pins.tlaps.sha256, &pins.tlaps.url),
            ("opam", &pins.opam.sha256, &pins.opam.url),
            (
                "opam_repository",
                &pins.opam_repository.sha256,
                &pins.opam_repository.url,
            ),
            ("isabelle", &pins.isabelle.sha256, &pins.isabelle.url),
            ("z3", &pins.z3.sha256, &pins.z3.url),
            ("ls4", &pins.ls4.sha256, &pins.ls4.url),
            (
                "community_modules",
                &pins.community_modules.sha256,
                &pins.community_modules.url,
            ),
            ("kani", &pins.kani.sha256, &pins.kani.url),
            ("cbmc", &pins.cbmc.sha256, &pins.cbmc.url),
        ] {
            assert_eq!(sha256.len(), 64, "{tool}: a sha256 is 64 hex digits");
            assert!(
                sha256
                    .chars()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
                "{tool}: lowercase hex"
            );
            assert!(url.starts_with("https://"), "{tool}: fetched over https");
        }
        assert!(
            is_commit(&pins.tlc.version),
            "TLC is pinned by the full hash of one commit of tlaplus/tlaplus: {}",
            pins.tlc.version
        );
        assert_eq!(
            pins.tlc.url,
            format!(
                "https://github.com/tlaplus/tlaplus/archive/{}.tar.gz",
                pins.tlc.version
            ),
            "the TLC fetched is GitHub's archive of the commit the pin names, which records \
             that commit"
        );
        assert_eq!(
            pins.ant.url,
            format!(
                "https://archive.apache.org/dist/ant/binaries/apache-ant-{}-bin.tar.gz",
                pins.ant.version
            ),
            "the Ant fetched is the binary distribution of the release the pin names, which the \
             installer unpacks as apache-ant-<version>/"
        );
        assert!(
            pins.verus.url.contains(&pins.verus.version),
            "the Verus fetched is the release the pin names"
        );
        assert!(
            pins.apalache
                .url
                .ends_with(&format!("/v{0}/apalache-{0}.tgz", pins.apalache.version)),
            "the Apalache fetched is the archive of the release the pin names, \
             which the installer unpacks as apalache-<version>/"
        );
        assert!(
            pins.storm.url.ends_with(&format!(
                "/{0}/storm-{0}-debian12-amd64.deb",
                pins.storm.version
            )),
            "the Storm fetched is the Debian 12 package for x64 of the release the pin names, \
             whose program the installer finds as usr/bin/storm-<version>: {}",
            pins.storm.url
        );
        let commit = &pins.tlaps.commit;
        assert!(
            is_commit(commit),
            "TLAPS is pinned by the full hash of one commit of tlaplus/tlapm: {commit}"
        );
        assert_eq!(
            pins.tlaps.url,
            format!("https://github.com/tlaplus/tlapm/archive/{commit}.tar.gz"),
            "the TLAPS fetched is GitHub's archive of the commit the pin names, which \
             records that commit"
        );
        assert!(
            pins.tlaps.version.ends_with(&format!("+{}", &commit[..12])),
            "the version names the commit, so the place the build is kept at is the commit's: {}",
            pins.tlaps.version
        );
        assert!(
            pins.opam
                .url
                .ends_with(&format!("/{0}/opam-{0}-x86_64-linux", pins.opam.version)),
            "the opam fetched is the program for Linux on x64 of the release the pin names: {}",
            pins.opam.url
        );
        assert!(
            is_commit(&pins.opam_repository.version),
            "the opam repository is pinned at the full hash of one commit: {}",
            pins.opam_repository.version
        );
        assert_eq!(
            pins.opam_repository.url,
            format!(
                "https://github.com/ocaml/opam-repository/archive/{}.tar.gz",
                pins.opam_repository.version
            ),
            "the opam repository fetched is GitHub's archive of the commit the pin names"
        );
        // The URLs tlapm's makefiles ask for, the pinned commit's
        // deps/isabelle/dune.mk, deps/z3/Makefile and deps/ls4/Makefile. The
        // fetcher that install/tlaps.sh gives the build answers these; the
        // stand-in build of the tests below asks the pins' own (`sources`),
        // which holds the two to each other.
        assert_eq!(
            pins.isabelle.url,
            format!(
                "https://isabelle.in.tum.de/website-Isabelle{0}/dist/Isabelle{0}_linux.tar.gz",
                pins.isabelle.version
            )
        );
        assert_eq!(
            pins.z3.url,
            format!(
                "https://github.com/Z3Prover/z3/releases/download/z3-{0}/z3-{0}-x64-glibc-2.39.zip",
                pins.z3.version
            )
        );
        assert_eq!(
            pins.ls4.url,
            format!(
                "https://github.com/quickbeam123/ls4/archive/v{}.zip",
                pins.ls4.version
            )
        );
        // The Community Modules are a dated release, given for the latest one
        // the pinned commit's library/dune asks for.
        assert_eq!(
            pins.community_modules.url,
            format!(
                "https://github.com/tlaplus/CommunityModules/releases/download/{}/CommunityModules.jar",
                pins.community_modules.version
            )
        );
        assert!(
            TLAPM_SWITCH.contains("\"ocaml-base-compiler."),
            "the switch TLAPS is built in names its compiler"
        );
        assert!(
            pins.kani.url.ends_with(&format!(
                "/kani-{0}/kani-{0}-x86_64-unknown-linux-gnu.tar.gz",
                pins.kani.version
            )),
            "the Kani fetched is the bundle for Linux on x64 of the release the pin names, \
             which the installer unpacks as kani-<version>/: {}",
            pins.kani.url
        );
        assert!(
            pins.cbmc.url.ends_with(&format!(
                "/cbmc-{0}/ubuntu-24.04-cbmc-{0}-Linux.deb",
                pins.cbmc.version
            )),
            "the CBMC fetched is the Ubuntu 24.04 package for x64 of the release the pin names, \
             the system of the host image: {}",
            pins.cbmc.url
        );
        let date = pins
            .kani
            .toolchain
            .strip_prefix("nightly-")
            .expect("Kani is built against a nightly");
        assert!(
            date.len() == 10
                && date.char_indices().all(|(at, c)| if at == 4 || at == 7 {
                    c == '-'
                } else {
                    c.is_ascii_digit()
                }),
            "Kani's Rust is a dated nightly, which scripts/install_rust.sh installs and a \
             channel that moves is not: {}",
            pins.kani.toolchain
        );
    }

    #[test]
    fn the_java_pin_is_the_runtime_its_archive_unpacks_as() {
        let pins = pinned();
        let release = &pins.java.version;
        assert!(
            release.starts_with("21."),
            "Apalache {} is built for Java 21, and TLC runs on it too",
            pins.apalache.version
        );
        assert!(
            pins.java
                .url
                .contains(&format!("/jdk-{}/", release.replace('+', "%2B"))),
            "the runtime fetched is the release the pin names: {}",
            pins.java.url
        );
        assert!(
            pins.java.url.ends_with(&format!(
                "-jdk_x64_linux_hotspot_{}.tar.gz",
                release.replace('+', "_")
            )),
            "the runtime fetched is the JDK for Linux on x64, whose javac TLC is built by: {}",
            pins.java.url
        );
        assert_eq!(
            java_program(Path::new("/opt/jdk")),
            Path::new("/opt/jdk/bin/java")
        );
    }

    #[test]
    fn the_status_of_the_surface_is_the_schemas() {
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../schemas/sce-formal-toolchain.v1.schema.json"
        ))
        .expect("the schema is JSON");
        assert_eq!(
            schema["x-sce-schema-status"],
            serde_json::Value::from(TOOLCHAIN_SCHEMA_STATUS)
        );
    }

    /// Turns red if a pin of TLAPS is read without the form of its output, or
    /// with a form no reader reads, or the pinned release's form is not the
    /// toolbox's.
    #[test]
    fn a_pin_of_tlaps_names_the_form_its_output_is_read_in() {
        assert_eq!(pinned().tlaps.output, TlapsOutput::Toolbox);
        assert_eq!(TlapsOutput::Toolbox.name(), "toolbox");
        let pin = |output: &str| {
            serde_json::from_str::<TlapsPin>(&format!(
                "{{\"version\": \"1\", \"commit\": \"{}\", \"url\": \"https://x\", \
                 \"sha256\": \"0\"{output}}}",
                "a".repeat(40)
            ))
        };
        assert!(pin("").is_err(), "a pin of TLAPS names its output");
        assert!(
            pin(", \"output\": \"json\"").is_err(),
            "a form no reader reads"
        );
        assert_eq!(
            pin(", \"output\": \"toolbox\"").expect("read").output,
            TlapsOutput::Toolbox
        );
    }

    /// Turns red if the digest a key of a proof names (`formal::tlaps`) does
    /// not move with one of the inputs of TLAPS's build, or moves with a pin
    /// the build does not read.
    #[test]
    fn the_digest_of_the_tlaps_build_moves_with_each_of_its_inputs() {
        let pins = pinned();
        let digest = pins.tlaps_build().digest();
        assert_eq!(digest, pins.tlaps_build().digest());
        assert_eq!(digest.len(), 64);
        /// One input of the build, by the name a failure gives it, and how
        /// the test moves it.
        type Moved = (&'static str, fn(&mut Toolchain));
        let edits: [Moved; 11] = [
            ("the source's commit", |t| t.tlaps.commit = "f".repeat(40)),
            ("the source's digest", |t| t.tlaps.sha256 = "f".repeat(64)),
            ("opam", |t| t.opam.sha256 = "f".repeat(64)),
            ("the opam repository", |t| {
                t.opam_repository.version = "f".repeat(40)
            }),
            ("Isabelle", |t| t.isabelle.url.push('x')),
            ("Z3", |t| t.z3.version.push('x')),
            ("LS4", |t| t.ls4.sha256 = "f".repeat(64)),
            ("the Community Modules", |t| {
                t.community_modules.sha256 = "f".repeat(64)
            }),
            ("SANY, the pinned TLC's source", |t| {
                t.tlc.sha256 = "f".repeat(64)
            }),
            ("the Ant SANY is built by", |t| {
                t.ant.sha256 = "f".repeat(64)
            }),
            ("the JDK SANY is built on", |t| t.java.url.push('x')),
        ];
        for (input, edit) in edits {
            let mut moved = pins.clone();
            edit(&mut moved);
            assert_ne!(moved.tlaps_build().digest(), digest, "{input}");
        }
        let switched = TlapsBuild {
            switch: "opam-version: \"2.0\"\n",
            ..pins.tlaps_build()
        };
        assert_ne!(switched.digest(), digest, "the switch's export");
        let mut kani = pins.clone();
        kani.kani.sha256 = "f".repeat(64);
        assert_eq!(
            kani.tlaps_build().digest(),
            digest,
            "a pin the build does not read"
        );
    }

    #[test]
    fn every_pin_is_one_line_of_strings_as_the_installer_and_bx_read_it() {
        let pins: serde_json::Value =
            serde_json::from_str(TOOLCHAIN_JSON).expect("the pins are JSON");
        let tools = pins.as_object().expect("the pins are an object of tools");
        assert_eq!(
            tools.len(),
            15,
            "TLC, Verus, Apalache, Java, the Ant TLC is built by, Storm, TLAPS and the six \
             inputs of its build, Kani and CBMC"
        );
        for (key, pin) in tools {
            let fields = pin.as_object().expect("a pin is an object");
            for (field, value) in fields {
                let value = value
                    .as_str()
                    .unwrap_or_else(|| panic!("{key}.{field}: the installer reads strings alone"));
                assert!(
                    !value.contains(['"', '\\', '{', '}', '\n']),
                    "{key}.{field}: the installer reads a value up to its closing quote, \
                     and a pin up to its closing brace: {value}"
                );
            }
            let version = fields["version"].as_str().expect("a pin names its version");
            let head = format!("  \"{key}\": {{\"version\": \"{version}\"");
            let lines: Vec<&str> = TOOLCHAIN_JSON
                .lines()
                .filter(|line| line.contains(&format!("\"{key}\":")))
                .collect();
            assert_eq!(
                lines.len(),
                1,
                "{key}: one line holds the pin, as bx.toml's version_pattern reads it"
            );
            assert!(
                lines[0].starts_with(&head),
                "{key}: the line starts with the version, as bx.toml's version_pattern reads it: {}",
                lines[0]
            );
        }
    }

    /// A file's URL, which curl fetches as it fetches a release's.
    #[cfg(target_os = "linux")]
    fn url_of(path: &Path) -> String {
        format!("file://{}", path.display())
    }

    /// What the JDK of a fake TLC build lists of a jar it built, in the form
    /// `printf` reads: the classes of TLC and SANY.
    #[cfg(target_os = "linux")]
    const LISTING: &str = "tlc2/TLC.class\\ntla2sany/SANY.class\\n";

    /// An Ant shaped as the installer runs it on TLC's source: it is asked for
    /// the targets compile, compile-test and dist of `customBuild.xml`, with no
    /// configuration, no user's library and no class path of the environment's,
    /// on a JDK whose `javac` is there, and writes `dist/tla2tools.jar`, which
    /// names the home it was built in.
    #[cfg(target_os = "linux")]
    const ANT: &str = r#"#!/bin/sh
[ "$*" = "--noconfig -noinput -nouserlib -noclasspath -q -f customBuild.xml compile compile-test dist" ] || {
    echo "ant was asked: $*" >&2
    exit 3
}
[ -f customBuild.xml ] || exit 4
[ -x "$JAVA_HOME/bin/javac" ] || exit 5
mkdir -p dist
printf 'tla2tools built in %s\n' "$HOME" >dist/tla2tools.jar
"#;

    /// Write `programs` under `root`, each its path there and its text, made a
    /// program.
    #[cfg(target_os = "linux")]
    fn put_programs(root: &Path, programs: &[(&str, &str)]) {
        for (path, text) in programs {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().expect("a directory")).expect("made");
            std::fs::write(&file, text).expect("written");
            executable(&file);
        }
    }

    /// Pack the directory `root` of `dir` into the gzipped archive `archive`.
    #[cfg(target_os = "linux")]
    fn tarred(dir: &Path, root: &str, archive: &Path) {
        let packed = Command::new("tar")
            .arg("-czf")
            .arg(archive)
            .arg("-C")
            .arg(dir)
            .arg(root)
            .status()
            .expect("tar runs");
        assert!(packed.success(), "the archive is made");
    }

    /// Pack the directory `root` of `dir` into the zip archive `archive`, each file
    /// with its mode, as a release's is.
    #[cfg(target_os = "linux")]
    fn zipped(dir: &Path, root: &str, archive: &Path) {
        let packed = Command::new("python3")
            .current_dir(dir)
            .args(["-I", "-m", "zipfile", "-c"])
            .arg(archive)
            .arg(root)
            .status()
            .expect("python3 runs");
        assert!(packed.success(), "the archive is made");
    }

    /// A Debian package `dir/<name>.deb` that holds `programs`, each its path in the
    /// package and its text, made a program.
    #[cfg(target_os = "linux")]
    fn deb(dir: &Path, name: &str, programs: &[(&str, &str)]) -> PathBuf {
        let tree = dir.join(format!("{name}-package"));
        put_programs(&tree, programs);
        let control = tree.join("DEBIAN");
        std::fs::create_dir_all(&control).expect("made");
        // The mode dpkg-deb asks of it, whatever the mask of the run.
        executable(&control);
        std::fs::write(
            control.join("control"),
            format!(
                "Package: {name}\nVersion: 0\nArchitecture: amd64\n\
                 Maintainer: t <t@example.com>\nDescription: a stand-in\n"
            ),
        )
        .expect("written");
        let package = dir.join(format!("{name}.deb"));
        let packed = Command::new("dpkg-deb")
            .args(["--root-owner-group", "-b"])
            .arg(&tree)
            .arg(&package)
            .output()
            .expect("dpkg-deb runs");
        assert!(packed.status.success(), "the package is made: {packed:?}");
        package
    }

    /// A gzipped archive `dir/<name>.tar.gz` that unpacks as `root/`, holding
    /// `programs`, each its path under `root` and its text, made a program.
    #[cfg(target_os = "linux")]
    fn tarball(dir: &Path, name: &str, root: &str, programs: &[(&str, &str)]) -> PathBuf {
        let released = dir.join(format!("{name}-released"));
        put_programs(&released.join(root), programs);
        let archive = dir.join(format!("{name}.tar.gz"));
        tarred(&released, root, &archive);
        archive
    }

    /// Everything a build of TLC reads, as pins of files and their digests.
    #[cfg(target_os = "linux")]
    struct TlcSources {
        tlc: TlcPin,
        ant: AntPin,
        java: JavaPin,
    }

    #[cfg(target_os = "linux")]
    impl TlcSources {
        fn build(&self) -> TlcBuild<'_> {
            TlcBuild {
                tlc: &self.tlc,
                ant: &self.ant,
                java: &self.java,
            }
        }
    }

    /// Everything a build of TLC reads, made under `dir`: a source of TLA+'s
    /// tools archived as GitHub archives a commit, the Ant of [`ANT`], and a
    /// JDK whose `jar` lists `listing` of any jar.
    #[cfg(target_os = "linux")]
    fn tlc_sources(dir: &Path, listing: &str) -> TlcSources {
        let (source, commit) = source_archive(
            dir,
            "tlaplus",
            &[(
                "tlatools/org.lamport.tlatools/customBuild.xml",
                "<project/>\n",
            )],
        );
        let ant = tarball(dir, "ant", "apache-ant-0", &[("bin/ant", ANT)]);
        let jar = format!("#!/bin/sh\n[ \"$1\" = tf ] || exit 3\nprintf '{listing}'\n");
        let jdk = tarball(
            dir,
            "jdk",
            "jdk-0",
            &[
                ("bin/java", "#!/bin/sh\n"),
                ("bin/javac", "#!/bin/sh\n"),
                ("bin/jar", &jar),
            ],
        );
        TlcSources {
            tlc: TlcPin {
                url: url_of(&source),
                sha256: sha256_of(&source).expect("read"),
                version: commit,
            },
            ant: AntPin {
                version: "0".to_string(),
                url: url_of(&ant),
                sha256: sha256_of(&ant).expect("read"),
            },
            java: JavaPin {
                version: "0".to_string(),
                url: url_of(&jdk),
                sha256: sha256_of(&jdk).expect("read"),
            },
        }
    }

    /// Turns red if TLC is not built from the source its pin names by the
    /// source tree's own build, run by the pinned Ant on the pinned JDK in a
    /// home of its own; if the place does not hold the jar, the record of its
    /// digest and `bin/tla2tools`, which answers `--version` with the commit
    /// only while the jar is the one recorded; if a source of another digest or
    /// a jar without TLC puts anything where the judge looks or leaves scratch;
    /// or if a jar replaced under the same name is taken as present.
    #[test]
    #[cfg(target_os = "linux")]
    fn tlc_is_built_from_its_pinned_source_and_admitted_by_the_digest_its_build_recorded() {
        let dir = super::super::WorkDir::new("test-tlc").expect("a working directory");
        let sources = tlc_sources(dir.path(), LISTING);
        let store = dir.path().join("store");
        let place = store.join("entry");

        let other = TlcPin {
            sha256: "0".repeat(64),
            ..sources.tlc.clone()
        };
        let detail = refused_detail(
            install_tlc(
                &TlcBuild {
                    tlc: &other,
                    ..sources.build()
                },
                &place,
            )
            .expect_err("another digest"),
        );
        assert!(detail.contains("this judge pins"), "{detail}");
        assert!(!place.exists(), "nothing is put where the judge looks");
        let left: Vec<_> = std::fs::read_dir(&store)
            .expect("the place's directory")
            .collect();
        assert!(left.is_empty(), "the installer's scratch is gone: {left:?}");

        let named = TlcPin {
            version: "1.8.0".to_string(),
            ..sources.tlc.clone()
        };
        let detail = refused_detail(
            install_tlc(
                &TlcBuild {
                    tlc: &named,
                    ..sources.build()
                },
                &place,
            )
            .expect_err("a release's name"),
        );
        assert!(
            detail.contains("no commit of 40 lowercase hex digits"),
            "{detail}"
        );

        assert_eq!(
            install_tlc(&sources.build(), &place).expect("built"),
            Installed::Fetched(place.clone())
        );
        let jar = place.join("tla2tools.jar");
        let built = std::fs::read_to_string(&jar).expect("built");
        let built_in = built
            .trim()
            .strip_prefix("tla2tools built in ")
            .expect("built by the pinned Ant");
        assert_ne!(
            Path::new(built_in),
            home().expect("a home"),
            "the build runs in a home of its own"
        );
        assert!(built_in.ends_with("/home"), "{built_in}");
        assert_eq!(
            std::fs::read_to_string(place.join("tla2tools.jar.sha256")).expect("recorded"),
            format!("{}  tla2tools.jar\n", sha256_of(&jar).expect("read"))
        );
        assert_eq!(tlc_record(&jar), place.join("tla2tools.jar.sha256"));
        let program = place.join("bin").join("tla2tools");
        assert_eq!(
            said(&program, &["--version"]),
            format!("tla2tools {}\n", sources.tlc.version)
        );
        assert_eq!(
            install_tlc(&sources.build(), &place).expect("there"),
            Installed::Present(place.clone())
        );
        let beside: Vec<_> = std::fs::read_dir(&store)
            .expect("the store")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        assert_eq!(
            beside,
            [std::ffi::OsString::from("entry")],
            "no scratch is left"
        );

        let lacking = tlc_sources(&dir.path().join("lacking"), "tla2sany/SANY.class\\n");
        let refused = store.join("lacking");
        let detail =
            refused_detail(install_tlc(&lacking.build(), &refused).expect_err("a jar without TLC"));
        assert!(detail.contains("holds no tlc2/TLC.class"), "{detail}");
        assert!(!refused.exists(), "nothing is put where the judge looks");

        std::fs::write(&jar, b"another TLC").expect("replaced");
        assert!(
            matches!(
                install_tlc(&sources.build(), &place),
                Err(FormalError::ToolUnavailable { .. })
            ),
            "a jar replaced under the same name is refused, never taken as present"
        );
        let asked = Command::new(&program)
            .arg("--version")
            .output()
            .expect("the program runs");
        assert!(
            !asked.status.success(),
            "a jar replaced under the same name answers no commit: {asked:?}"
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn the_runtime_is_put_whole_into_the_empty_place_a_tool_store_gives() {
        let dir = super::super::WorkDir::new("test-install").expect("a working directory");
        let version = "21.0.0+1";
        let root = format!("jdk-{version}");
        let released = dir.path().join("released");
        std::fs::create_dir_all(released.join(&root).join("bin")).expect("made");
        std::fs::create_dir_all(released.join(&root).join("lib")).expect("made");
        std::fs::write(
            released.join(&root).join("bin").join("java"),
            b"#!/bin/sh\n",
        )
        .expect("written");
        std::fs::write(released.join(&root).join("lib").join("modules"), b"modules")
            .expect("written");
        let archive = dir.path().join("jdk.tar.gz");
        let packed = Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&released)
            .arg(&root)
            .status()
            .expect("tar runs");
        assert!(packed.success(), "the release's archive is made");
        let pin = JavaPin {
            version: version.to_string(),
            url: url_of(&archive),
            sha256: sha256_of(&archive).expect("read"),
        };

        let store = dir.path().join("store");
        let place = store.join("entry");
        std::fs::create_dir_all(&place).expect("the store's empty entry");
        assert_eq!(
            install_java(&pin, &place).expect("installed"),
            Installed::Fetched(place.clone())
        );
        assert!(java_program(&place).is_file());
        assert_eq!(
            std::fs::read(place.join("lib").join("modules")).expect("unpacked"),
            b"modules"
        );
        let beside: Vec<_> = std::fs::read_dir(&store)
            .expect("the store")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        assert_eq!(
            beside,
            [std::ffi::OsString::from("entry")],
            "no scratch is left"
        );
        assert_eq!(
            install_java(&pin, &place).expect("there"),
            Installed::Present(place.clone())
        );

        let held = store.join("held");
        std::fs::create_dir_all(&held).expect("made");
        std::fs::write(held.join("kept"), b"kept").expect("written");
        assert!(
            install_java(&pin, &held).is_err(),
            "a place that holds anything is refused, never written into"
        );
        assert_eq!(std::fs::read(held.join("kept")).expect("kept"), b"kept");
        assert!(!java_program(&held).exists());
    }

    /// Turns red if a fetch whose connection is reset while it is read ends the
    /// installation, which `--retry` alone lets it do, or if what the cut fetch
    /// left is any part of what the next one is admitted by.
    ///
    /// The host answers the first request with the head of its answer and half
    /// of the archive, and closes the connection with the request still unread,
    /// which Linux sends as a reset (RFC 1122, section 4.2.2.13): curl ends that
    /// transfer with its status 56. It answers the second request whole.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_fetch_whose_connection_is_reset_is_made_again() {
        use std::io::{BufRead, BufReader, Write};

        let dir = super::super::WorkDir::new("test-reset").expect("a working directory");
        let version = "21.0.0+1";
        let archive = tarball(
            dir.path(),
            "jdk",
            &format!("jdk-{version}"),
            &[("bin/java", "#!/bin/sh\n")],
        );
        let bytes = std::fs::read(&archive).expect("read");
        let host = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
        let pin = JavaPin {
            version: version.to_string(),
            url: format!("http://{}/jdk.tar.gz", host.local_addr().expect("bound")),
            sha256: sha256_of(&archive).expect("read"),
        };
        let answers = std::thread::spawn(move || {
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                bytes.len()
            );
            let (mut reset, _) = host.accept().expect("the first request");
            reset.peek(&mut [0]).expect("the request is there");
            reset.write_all(head.as_bytes()).expect("the head");
            reset.write_all(&bytes[..bytes.len() / 2]).expect("half");
            drop(reset);

            let (mut whole, _) = host.accept().expect("the second request");
            for line in BufReader::new(&whole).lines() {
                if line.expect("a line of the request").is_empty() {
                    break;
                }
            }
            whole.write_all(head.as_bytes()).expect("the head");
            whole.write_all(&bytes).expect("the archive");
        });

        let place = dir.path().join("java");
        assert_eq!(
            install_java(&pin, &place).expect("installed by the second fetch"),
            Installed::Fetched(place.clone())
        );
        answers.join().expect("both requests were answered");
        assert!(java_program(&place).is_file());
    }

    /// Turns red if Verus is not put whole where the judge looks, does not answer
    /// its version by itself, or is run on another Rust release than its pin's or
    /// through rustup.
    #[test]
    #[cfg(target_os = "linux")]
    fn verus_is_unpacked_and_run_on_the_rust_it_was_built_with() {
        let dir = super::super::WorkDir::new("test-verus").expect("a working directory");
        let released = dir.path().join("released");
        put_programs(
            &released,
            &[(
                "verus-x86-linux/verus",
                "#!/bin/sh\necho \"$VERUS_USE_RUSTUP $LD_LIBRARY_PATH $*\"\n",
            )],
        );
        let archive = dir.path().join("verus.zip");
        zipped(&released, "verus-x86-linux", &archive);
        let pin = VerusPin {
            version: "0.0.0".to_string(),
            toolchain: "1.0.0".to_string(),
            url: url_of(&archive),
            sha256: sha256_of(&archive).expect("read"),
        };
        let place = dir.path().join("store").join("entry");
        assert_eq!(
            install_verus(&pin, &place).expect("installed"),
            Installed::Fetched(place.clone())
        );
        let verus = place.join("bin").join("verus");
        assert_eq!(said(&verus, &["--version"]), "verus 0.0.0\n");
        let rust = home().expect("a home").join(".local/rust/1.0.0");
        assert_eq!(
            said(&verus, &["proof.rs"]),
            format!("0 {0}/lib --sysroot {0} proof.rs\n", rust.display())
        );
        assert_eq!(
            install_verus(&pin, &place).expect("there"),
            Installed::Present(place.clone())
        );
    }

    /// Turns red if Apalache is put anywhere without the standard modules TLC reads
    /// out of its jar, if its program does not answer its version by itself or runs
    /// another than the release's launcher, or if a release whose jar lacks one of
    /// the modules is taken.
    #[test]
    #[cfg(target_os = "linux")]
    fn apalache_is_unpacked_with_the_modules_of_its_jar() {
        let dir = super::super::WorkDir::new("test-apalache").expect("a working directory");
        let released = |name: &str, modules: &[&str]| {
            let dir = dir.path().join(name);
            let held = dir.join("jar").join("tla2sany").join("StandardModules");
            std::fs::create_dir_all(&held).expect("made");
            for module in modules {
                std::fs::write(held.join(format!("{module}.tla")), module).expect("written");
            }
            let root = "apalache-0.0.0";
            put_programs(
                &dir.join("released").join(root),
                &[("bin/apalache-mc", "#!/bin/sh\necho \"apalache-mc $*\"\n")],
            );
            let lib = dir.join("released").join(root).join("lib");
            std::fs::create_dir_all(&lib).expect("made");
            zipped(&dir.join("jar"), "tla2sany", &lib.join("apalache.jar"));
            let archive = dir.join("apalache.tgz");
            tarred(&dir.join("released"), root, &archive);
            ApalachePin {
                version: "0.0.0".to_string(),
                url: url_of(&archive),
                sha256: sha256_of(&archive).expect("read"),
            }
        };
        let store = dir.path().join("store");
        let place = store.join("entry");
        let pin = released("whole", &APALACHE_LIBRARY);
        assert_eq!(
            install_apalache(&pin, &place).expect("installed"),
            Installed::Fetched(place.clone())
        );
        let modules = apalache_modules_in(&place).expect("the modules TLC reads");
        for name in APALACHE_LIBRARY {
            assert_eq!(
                std::fs::read_to_string(modules.join(format!("{name}.tla"))).expect("unpacked"),
                name
            );
        }
        let apalache = place.join("bin").join("apalache");
        assert_eq!(said(&apalache, &["--version"]), "apalache 0.0.0\n");
        assert_eq!(
            said(&apalache, &["check", "M.tla"]),
            "apalache-mc check M.tla\n"
        );
        assert_eq!(
            install_apalache(&pin, &place).expect("there"),
            Installed::Present(place.clone())
        );

        let refused = store.join("refused");
        let lacking = released("lacking", &APALACHE_LIBRARY[..1]);
        let detail = refused_detail(
            install_apalache(&lacking, &refused).expect_err("a jar without one of the modules"),
        );
        assert!(
            detail.contains("holds no tla2sany/StandardModules/Variants.tla"),
            "{detail}"
        );
        assert!(!refused.exists(), "nothing is put where the judge looks");
    }

    /// Turns red if Storm's package is not unpacked where the judge looks, or its
    /// program does not answer its version by itself or runs without the libraries
    /// of the package.
    #[test]
    #[cfg(target_os = "linux")]
    fn storm_is_unpacked_and_run_with_the_libraries_of_its_package() {
        let dir = super::super::WorkDir::new("test-storm").expect("a working directory");
        let package = deb(
            dir.path(),
            "storm",
            &[(
                "usr/bin/storm-0.0.0",
                "#!/bin/sh\necho \"$LD_LIBRARY_PATH $*\"\n",
            )],
        );
        let pin = StormPin {
            version: "0.0.0".to_string(),
            url: url_of(&package),
            sha256: sha256_of(&package).expect("read"),
        };
        let place = dir.path().join("store").join("entry");
        assert_eq!(
            install_storm(&pin, &place).expect("installed"),
            Installed::Fetched(place.clone())
        );
        let storm = place.join("bin").join("storm");
        assert_eq!(said(&storm, &["--version"]), "storm 0.0.0\n");
        let whole = dunce::canonicalize(&place).expect("the place");
        assert_eq!(
            said(&storm, &["--jani", "m.jani"]),
            format!("{}/bin/../usr/lib --jani m.jani\n", whole.display())
        );
        assert_eq!(
            install_storm(&pin, &place).expect("there"),
            Installed::Present(place.clone())
        );
    }

    /// Turns red if CBMC's package is not unpacked where the judge looks, or its
    /// program does not answer its version by itself or finds the package's other
    /// programs after a machine's.
    #[test]
    #[cfg(target_os = "linux")]
    fn cbmc_is_unpacked_and_run_with_the_programs_of_its_package() {
        let dir = super::super::WorkDir::new("test-cbmc").expect("a working directory");
        let package = deb(
            dir.path(),
            "cbmc",
            &[("usr/bin/cbmc", "#!/bin/sh\necho \"${PATH%%:*} $*\"\n")],
        );
        let pin = CbmcPin {
            version: "0.0.0".to_string(),
            url: url_of(&package),
            sha256: sha256_of(&package).expect("read"),
        };
        let place = dir.path().join("store").join("entry");
        assert_eq!(
            install_cbmc(&pin, &place).expect("installed"),
            Installed::Fetched(place.clone())
        );
        let cbmc = place.join("bin").join("cbmc");
        assert_eq!(said(&cbmc, &["--version"]), "cbmc 0.0.0\n");
        let whole = dunce::canonicalize(&place).expect("the place");
        assert_eq!(
            said(&cbmc, &["harness.c"]),
            format!("{}/bin/../usr/bin harness.c\n", whole.display())
        );
        assert_eq!(
            install_cbmc(&pin, &place).expect("there"),
            Installed::Present(place.clone())
        );
    }

    /// Turns red if a build that fails does not say why, or if one that printed much
    /// leaves only its end: the scratch its log is in is gone with the installer.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_build_that_fails_says_why_and_a_long_log_is_kept_beside_the_place() {
        let dir = super::super::WorkDir::new("test-log").expect("a working directory");
        let sources = tlc_sources(dir.path(), LISTING);
        let store = dir.path().join("store");
        let failing = |name: &str, lines: u32| {
            let ant = tarball(
                dir.path(),
                name,
                "apache-ant-0",
                &[(
                    "bin/ant",
                    &format!("#!/bin/sh\nseq {lines}\necho 'BUILD FAILED' >&2\nexit 1\n"),
                )],
            );
            let ant = AntPin {
                version: "0".to_string(),
                url: url_of(&ant),
                sha256: sha256_of(&ant).expect("read"),
            };
            let build = TlcBuild {
                ant: &ant,
                ..sources.build()
            };
            let place = store.join(name);
            let detail = refused_detail(install_tlc(&build, &place).expect_err("a failed build"));
            assert!(!place.exists(), "nothing is put where the judge looks");
            detail
        };
        let kept = store.join(format!("tlc-{}.install.log", sources.tlc.version));

        let short = failing("short", 5);
        assert!(short.contains("1\n2\n3\n4\n5\nBUILD FAILED\n"), "{short}");
        assert!(!kept.exists(), "a short log is said whole and not kept");

        let long = failing("long", 40);
        assert!(long.contains("39\n40\nBUILD FAILED\n"), "{long}");
        assert!(!long.contains("\n10\n"), "its end is said alone: {long}");
        assert!(
            long.contains(&format!("its whole log is at {}", kept.display())),
            "{long}"
        );
        let log = std::fs::read_to_string(&kept).expect("the log is kept");
        assert!(log.starts_with("1\n2\n3\n"), "{log}");

        failing("short-again", 5);
        assert!(
            !kept.exists(),
            "a log of a run before is no log of this one"
        );
    }

    /// Make `path` a program its owner may run.
    #[cfg(target_os = "linux")]
    fn executable(path: &Path) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
            .expect("made runnable");
    }

    /// What a program prints when it is run with `args`.
    #[cfg(target_os = "linux")]
    fn said(program: &Path, args: &[&str]) -> String {
        let ran = Command::new(program)
            .args(args)
            .output()
            .expect("the program runs");
        assert!(ran.status.success(), "{} ran: {:?}", program.display(), ran);
        String::from_utf8(ran.stdout).expect("text")
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn kani_is_unpacked_beside_a_link_to_its_rust_and_run_with_no_rustup() {
        let dir = super::super::WorkDir::new("test-kani").expect("a working directory");
        let version = "0.0.0";
        let root = format!("kani-{version}");
        let released = dir.path().join("released");
        let bin = released.join(&root).join("bin");
        std::fs::create_dir_all(&bin).expect("made");
        std::fs::write(
            bin.join("kani-driver"),
            "#!/bin/sh\necho \"$RUSTUP_TOOLCHAIN $*\"\n",
        )
        .expect("written");
        executable(&bin.join("kani-driver"));
        for program in ["kani-compiler", "cbmc"] {
            std::fs::write(bin.join(program), b"#!/bin/sh\n").expect("written");
        }
        std::fs::write(
            released.join(&root).join("rust-toolchain-version"),
            b"nightly-2000-01-01-x86_64-unknown-linux-gnu",
        )
        .expect("written");
        let archive = dir.path().join("kani.tar.gz");
        let packed = Command::new("tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&released)
            .arg(&root)
            .status()
            .expect("tar runs");
        assert!(packed.success(), "the bundle is made");
        let pin = KaniPin {
            version: version.to_string(),
            toolchain: "nightly-2000-01-01".to_string(),
            url: url_of(&archive),
            sha256: sha256_of(&archive).expect("read"),
        };

        let store = dir.path().join("store");
        let place = store.join("entry");
        assert_eq!(
            install_kani(&pin, &place).expect("installed"),
            Installed::Fetched(place.clone())
        );
        assert_eq!(
            std::fs::read_link(place.join("toolchain")).expect("the link to its Rust"),
            home()
                .expect("a home")
                .join(".local")
                .join("rust")
                .join("nightly-2000-01-01"),
            "the link leads where scripts/install_rust.sh keeps the release"
        );
        let kani = place.join("bin").join("kani");
        let cargo_kani = place.join("bin").join("cargo-kani");
        assert_eq!(said(&kani, &["--version"]), "kani 0.0.0\n");
        assert_eq!(
            said(&kani, &["harness.rs"]),
            "nightly-2000-01-01-x86_64-unknown-linux-gnu harness.rs\n",
            "the driver runs alone, told the release the bundle was built against"
        );
        assert_eq!(
            said(&cargo_kani, &["--tests"]),
            "nightly-2000-01-01-x86_64-unknown-linux-gnu kani --tests\n",
            "cargo-kani is the driver called as cargo calls it"
        );
        assert_eq!(
            said(&cargo_kani, &["kani", "--tests"]),
            "nightly-2000-01-01-x86_64-unknown-linux-gnu kani --tests\n",
            "a call through cargo is passed on as it came"
        );
        assert_eq!(
            install_kani(&pin, &place).expect("there"),
            Installed::Present(place.clone())
        );

        let other = KaniPin {
            toolchain: "nightly-2000-01-02".to_string(),
            ..pin
        };
        let refused = store.join("refused");
        match install_kani(&other, &refused).expect_err("a bundle of another Rust") {
            FormalError::ToolUnavailable { detail, .. } => {
                assert!(detail.contains("was built against Rust"), "{detail}")
            }
            other => panic!("refused as unavailable, not {other:?}"),
        }
        assert!(!refused.exists(), "nothing is put where the judge looks");
    }

    /// A git repository under `dir` whose one commit holds `files`, archived
    /// as GitHub archives a commit: `git archive` of the commit with the prefix
    /// `<name>-<commit>/`, which records the commit in the archive's header.
    /// The archive's path and the commit's full hash.
    #[cfg(target_os = "linux")]
    fn source_archive(dir: &Path, name: &str, files: &[(&str, &str)]) -> (PathBuf, String) {
        let repository = dir.join(format!("{name}-repository"));
        std::fs::create_dir_all(&repository).expect("made");
        for (path, text) in files {
            let file = repository.join(path);
            std::fs::create_dir_all(file.parent().expect("a directory")).expect("made");
            std::fs::write(&file, text).expect("written");
        }
        let hooks = dir.join("no-hooks").display().to_string();
        let git = |args: &[&str]| -> String {
            let ran = Command::new("git")
                .current_dir(repository.as_path())
                .env_remove("GIT_DIR")
                .env_remove("GIT_WORK_TREE")
                .env_remove("GIT_INDEX_FILE")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
                .args(["-c", "commit.gpgsign=false", "-c"])
                .arg(format!("core.hooksPath={hooks}"))
                .args(args)
                .output()
                .expect("git runs");
            assert!(ran.status.success(), "git {args:?}: {ran:?}");
            String::from_utf8(ran.stdout)
                .expect("text")
                .trim()
                .to_string()
        };
        git(&["init", "-q"]);
        git(&["add", "-A"]);
        git(&["commit", "-q", "--no-verify", "-m", "source"]);
        let commit = git(&["rev-parse", "HEAD"]);
        let archive = dir.join(format!("{name}.tar.gz"));
        let prefix = format!("--prefix={name}-{commit}/");
        let output = archive.display().to_string();
        git(&["archive", "--format=tar.gz", &prefix, "-o", &output, "HEAD"]);
        (archive, commit)
    }

    /// The last part of a URL, the name wget saves it under.
    #[cfg(target_os = "linux")]
    fn saved_as(url: &str) -> &str {
        url.rsplit('/').next().unwrap_or(url)
    }

    /// A makefile whose `release` is shaped as tlapm's: it depends on `build`,
    /// the developer's build of every target, which fails here, so a release
    /// built without `-o build` is red; it fetches each back end by wget from
    /// the URL its own makefiles ask (Isabelle into `_build_cache`, SANY from
    /// the rolling asset), as a file the build may write, and `extra` too where
    /// it is given, and packs a tree as tlapm's release lays it out into
    /// `_build/tlapm-$(RELEASE_VERSION)-<cpu>-linux-gnu.tar.gz`, with the bytes it was
    /// given (the Community Modules as `OPAM`'s `dune build` fetched them) and
    /// the home it was built in.
    #[cfg(target_os = "linux")]
    fn release_makefile(isabelle: &str, z3: &str, ls4: &str, extra: Option<&str>) -> String {
        let tree = "_build/tlapm";
        let backends = "_build/tlapm/lib/tlapm/backends";
        let mut recipe = vec![
            format!("wget --progress=dot:giga --directory-prefix=_build_cache {isabelle}"),
            format!("wget --progress=dot:giga {z3}"),
            format!("wget --progress=dot:giga {ls4}"),
            format!("test -w {} -a -w {}", saved_as(z3), saved_as(ls4)),
            "wget --progress=dot:giga \
             https://github.com/tlaplus/tlaplus/releases/download/v1.8.0/tla2tools.jar"
                .to_string(),
        ];
        if let Some(url) = extra {
            recipe.push(format!("wget --progress=dot:giga {url}"));
        }
        recipe.extend([
            format!(
                "mkdir -p {tree}/bin {tree}/lib/tlapm/stdlib {backends}/bin \
                 {backends}/Isabelle-install/heaps"
            ),
            format!("printf '#!/bin/sh\\necho \"tlapm $$*\"\\n' >{tree}/bin/tlapm"),
            format!("chmod 0755 {tree}/bin/tlapm"),
            format!("printf 'THEOREM TRUE\\n' >{tree}/lib/tlapm/stdlib/TLAPS.tla"),
            format!("cp CommunityModules.jar {tree}/lib/tlapm/stdlib/CommunityModules.jar"),
            format!("printf 'zenon\\n' >{backends}/bin/zenon"),
            format!("cp {} {backends}/bin/z3", saved_as(z3)),
            format!("cp {} {backends}/bin/ls4", saved_as(ls4)),
            format!("cp tla2tools.jar {backends}/bin/tla2tools.jar"),
            format!(
                "cp _build_cache/{} '{backends}/Isabelle-install/heaps/TLA+'",
                saved_as(isabelle)
            ),
            format!("printf '%s\\n' \"$$HOME\" >{tree}/home"),
            "cd _build && tar -czf tlapm-$(RELEASE_VERSION)-$$(uname -m)-linux-gnu.tar.gz tlapm"
                .to_string(),
        ]);
        format!(
            "build:\n\tfalse\n\nrelease: build\n\t{}\n\n.PHONY: build release\n",
            recipe.join("\n\t")
        )
    }

    /// An opam shaped as the installer runs it: `init` of the repository it is
    /// given, with its root in the home it is given; `switch`, which reads the
    /// export it imports; and `exec`, which runs the command after `--`, but
    /// for `dune`, which it answers as the package's build does where that is
    /// the build the package's opam file states: it fetches the Community
    /// Modules from the URL tlapm's library/dune asks. It refuses to run a
    /// command where a jobserver of the installer's caller would reach it.
    #[cfg(target_os = "linux")]
    const OPAM: &str = r#"#!/bin/sh
case "$1" in
init)
    [ "$OPAMROOT" = "$HOME/.opam" ] || exit 3
    [ -f "$6/repo" ] || exit 6
    mkdir -p "$OPAMROOT"
    ;;
switch)
    [ -d "$OPAMROOT" ] || exit 4
    if [ "$2" = import ]; then
        grep -q '"ocaml-base-compiler.' "$5" || exit 5
    fi
    ;;
exec)
    [ -z "${MAKEFLAGS+x}${MFLAGS+x}${CARGO_MAKEFLAGS+x}" ] || exit 8
    shift
    while [ "$1" != -- ]; do shift; done
    shift
    if [ "$1" = dune ]; then
        shift
        [ "$*" = "build -p tlapm --promote-install-files=false @install" ] || exit 7
        exec wget --progress=dot:giga \
            https://github.com/tlaplus/CommunityModules/releases/latest/download/CommunityModules.jar
    fi
    exec "$@"
    ;;
*) exit 2 ;;
esac
"#;

    /// Everything a build of TLAPS reads, as pins of files and their digests.
    #[cfg(target_os = "linux")]
    struct Sources {
        tlaps: TlapsPin,
        opam: TlapsInputPin,
        opam_repository: TlapsInputPin,
        isabelle: TlapsInputPin,
        z3: TlapsInputPin,
        ls4: TlapsInputPin,
        community_modules: TlapsInputPin,
        sany: TlcSources,
    }

    #[cfg(target_os = "linux")]
    impl Sources {
        fn build(&self) -> TlapsBuild<'_> {
            TlapsBuild {
                tlaps: &self.tlaps,
                opam: &self.opam,
                opam_repository: &self.opam_repository,
                isabelle: &self.isabelle,
                z3: &self.z3,
                ls4: &self.ls4,
                community_modules: &self.community_modules,
                sany: self.sany.build(),
                switch: TLAPM_SWITCH,
            }
        }
    }

    /// A pin of the file at `path` as an input of TLAPS's build.
    #[cfg(target_os = "linux")]
    fn input_pin(path: &Path, version: &str) -> TlapsInputPin {
        TlapsInputPin {
            version: version.to_string(),
            url: url_of(path),
            sha256: sha256_of(path).expect("read"),
        }
    }

    /// Everything a build of TLAPS reads, made under `dir`: a tlapm source whose
    /// release build asks for `extra` as well where it is given, an opam, an opam
    /// repository, the back ends, Isabelle, Z3, LS4 and SANY (the source of TLC
    /// and what builds it, [`tlc_sources`]), and the Community Modules.
    #[cfg(target_os = "linux")]
    fn sources(dir: &Path, extra: Option<&str>) -> Sources {
        let inputs = dir.join("inputs");
        std::fs::create_dir_all(&inputs).expect("made");
        let file = |name: &str, bytes: &[u8]| {
            let path = inputs.join(name);
            std::fs::write(&path, bytes).expect("written");
            path
        };
        let isabelle = input_pin(&file("Isabelle0_linux.tar.gz", b"isabelle"), "0");
        let z3 = input_pin(&file("z3-0.zip", b"z3"), "0");
        let ls4 = input_pin(&file("v0.zip", b"ls4"), "0");
        let community_modules =
            input_pin(&file("CommunityModules-0.jar", b"community modules"), "0");
        let sany = tlc_sources(&dir.join("tlc"), LISTING);
        let opam = input_pin(&file("opam", OPAM.as_bytes()), "0");
        let (repository, repository_commit) = source_archive(
            dir,
            "opam-repository",
            &[("repo", "opam-version: \"2.0\"\n")],
        );
        let opam_repository = TlapsInputPin {
            url: url_of(&repository),
            sha256: sha256_of(&repository).expect("read"),
            version: repository_commit,
        };
        // tlapm asks for each back end by the URL its own makefiles write, which
        // is the one the tree's pin names, wherever the bytes are fetched from.
        let asked = pinned();
        let makefile = release_makefile(&asked.isabelle.url, &asked.z3.url, &asked.ls4.url, extra);
        let (source, commit) = source_archive(dir, "tlapm", &[("Makefile", &makefile)]);
        let tlaps = TlapsPin {
            version: format!("0.0.0+{}", &commit[..12]),
            url: url_of(&source),
            sha256: sha256_of(&source).expect("read"),
            commit,
            output: TlapsOutput::Toolbox,
        };
        Sources {
            tlaps,
            opam,
            opam_repository,
            isabelle,
            z3,
            ls4,
            community_modules,
            sany,
        }
    }

    /// The detail of a refusal of TLAPS as unavailable.
    #[cfg(target_os = "linux")]
    fn refused_detail(refused: FormalError) -> String {
        match refused {
            FormalError::ToolUnavailable { detail, .. } => detail,
            other => panic!("refused as unavailable, not {other:?}"),
        }
    }

    /// Turns red if TLAPS is not built from the source its pin names by that
    /// source's own release build, run with the pinned opam in a home of its
    /// own and given each back end from its pin: if the build reads the
    /// machine's home, is given bytes other than its pins admitted (SANY the
    /// jar built from the pinned TLC's source), leaves scratch, or `bin/tlaps`
    /// does not run its tlapm.
    #[test]
    #[cfg(target_os = "linux")]
    fn tlaps_is_built_from_its_pinned_source_with_only_admitted_inputs() {
        let dir = super::super::WorkDir::new("test-tlaps").expect("a working directory");
        let sources = sources(dir.path(), None);
        let store = dir.path().join("store");
        let place = store.join("entry");
        std::fs::create_dir_all(&place).expect("the store's empty entry");
        assert_eq!(
            install_tlaps(&sources.build(), &place).expect("built"),
            Installed::Fetched(place.clone())
        );
        let tlaps = place.join("bin").join("tlaps");
        assert_eq!(
            said(&tlaps, &["--version"]),
            format!("tlaps {}\n", sources.tlaps.version)
        );
        assert_eq!(
            said(&tlaps, &["--toolbox", "0", "0", "M.tla"]),
            "tlapm --toolbox 0 0 M.tla\n"
        );
        assert!(tlaps_library(&place).join("TLAPS.tla").is_file());
        assert_eq!(
            std::fs::read(tlaps_library(&place).join("CommunityModules.jar")).expect("built"),
            b"community modules",
            "the standard library holds the Community Modules the pin admitted"
        );
        let backends = place.join("lib").join("tlapm").join("backends");
        for (installed, given) in [
            (backends.join("bin").join("z3"), &b"z3"[..]),
            (backends.join("bin").join("ls4"), &b"ls4"[..]),
            (
                backends.join("Isabelle-install").join("heaps").join("TLA+"),
                &b"isabelle"[..],
            ),
        ] {
            assert_eq!(
                std::fs::read(&installed).expect("built"),
                given,
                "the build was given what the pin admitted: {}",
                installed.display()
            );
        }
        let sany =
            std::fs::read_to_string(backends.join("bin").join("tla2tools.jar")).expect("built");
        assert!(
            sany.starts_with("tla2tools built in "),
            "SANY is the jar built from the pinned TLC's source by TLC's own build: {sany}"
        );
        let built_in = std::fs::read_to_string(place.join("home")).expect("its home");
        let built_in = Path::new(built_in.trim());
        assert_ne!(
            built_in,
            home().expect("a home"),
            "the build runs in a home of its own"
        );
        assert!(built_in.ends_with("home"), "{}", built_in.display());
        let beside: Vec<_> = std::fs::read_dir(&store)
            .expect("the store")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        assert_eq!(
            beside,
            [std::ffi::OsString::from("entry")],
            "no scratch is left"
        );
        assert_eq!(
            install_tlaps(&sources.build(), &place).expect("there"),
            Installed::Present(place.clone())
        );
    }

    /// Turns red if a jobserver the installer's caller names (bx gives every
    /// unit one in `MAKEFLAGS`) reaches tlapm's build, rather than the build
    /// running its makefiles as tlapm's own build runs them: the opam of
    /// `OPAM` refuses to run a command that sees one. The installer is run by bash
    /// beside its pins, in the environment of a unit.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_jobserver_of_the_caller_never_reaches_the_build_of_tlapm() {
        let dir = super::super::WorkDir::new("test-tlaps").expect("a working directory");
        let sources = sources(dir.path(), None);
        let build = sources.build();
        let beside = dir.path().join("installer");
        std::fs::create_dir_all(&beside).expect("the installer's directory");
        let script = write_installer(
            &beside,
            "TLAPS",
            &build.pin_lines().expect("the pins"),
            &[(TLAPM_SWITCH_FILE, build.switch)],
        )
        .expect("written");
        let place = dir.path().join("store").join("entry");
        let ran = Command::new("bash")
            .arg(&script)
            .arg("tlaps")
            .arg(&place)
            .env(
                "MAKEFLAGS",
                " -j --jobserver-auth=fifo:/nonexistent/jobserver",
            )
            .env("MFLAGS", "-j")
            .env("CARGO_MAKEFLAGS", "-j --jobserver-fds=8,9")
            .output()
            .expect("bash runs");
        assert!(
            ran.status.success(),
            "the build ran with no jobserver of its caller: {}",
            String::from_utf8_lossy(&ran.stderr)
        );
        assert!(place.join("bin").join("tlaps").is_file());
    }

    /// Turns red if tlapm's build is given anything for a URL no pin names, or
    /// fetches it itself, rather than being refused by name with nothing put
    /// where the judge looks.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_fetch_of_the_build_no_pin_names_is_refused() {
        let dir = super::super::WorkDir::new("test-tlaps").expect("a working directory");
        let asked = "https://example.invalid/unpinned.zip";
        let sources = sources(dir.path(), Some(asked));
        let place = dir.path().join("store").join("refused");
        let detail = refused_detail(install_tlaps(&sources.build(), &place).expect_err("unpinned"));
        assert!(
            detail.contains(&format!("asked for {asked}, which no pin names")),
            "{detail}"
        );
        assert!(!place.exists(), "nothing is put where the judge looks");
    }

    /// Turns red if a tlapm source, or an input of its build, whose bytes are
    /// not the ones its pin's sha256 names is built from, or anything is left
    /// where the judge looks or beside it.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_source_or_input_of_another_digest_is_refused_and_nothing_is_put_in_its_place() {
        let dir = super::super::WorkDir::new("test-tlaps").expect("a working directory");
        let store = dir.path().join("store");
        let place = store.join("refused");

        let mut sources = sources(dir.path(), None);
        let pinned = std::mem::replace(&mut sources.tlaps.sha256, "0".repeat(64));
        let detail =
            refused_detail(install_tlaps(&sources.build(), &place).expect_err("another digest"));
        assert!(
            detail.contains("is not the tlaps this judge pins") && detail.contains(&pinned),
            "{detail}"
        );
        assert!(!place.exists(), "nothing is put where the judge looks");

        sources.tlaps.sha256 = pinned;
        sources.z3.sha256 = "0".repeat(64);
        let detail =
            refused_detail(install_tlaps(&sources.build(), &place).expect_err("another Z3"));
        assert!(detail.contains("is not the z3 this judge pins"), "{detail}");
        assert!(!place.exists(), "nothing is put where the judge looks");
        let left: Vec<_> = std::fs::read_dir(&store)
            .expect("the place's directory")
            .collect();
        assert!(left.is_empty(), "the installer's scratch is gone: {left:?}");
    }

    /// Turns red if a source archive that records another commit than its pin
    /// names is built from, though its bytes are the pinned ones.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_source_of_another_commit_is_refused() {
        let dir = super::super::WorkDir::new("test-tlaps").expect("a working directory");
        let mut sources = sources(dir.path(), None);
        let made = std::mem::replace(&mut sources.tlaps.commit, "f".repeat(40));
        let place = dir.path().join("store").join("refused");
        let detail =
            refused_detail(install_tlaps(&sources.build(), &place).expect_err("another commit"));
        assert!(
            detail.contains(&format!(
                "tlapm.tar.gz holds the source of commit {made}, and its pin names {}",
                "f".repeat(40)
            )),
            "{detail}"
        );
        assert!(!place.exists(), "nothing is put where the judge looks");
    }

    /// Turns red if a pin of TLAPS that names no commit, or not a commit's full
    /// hash, is read, installed or taken by the installer, rather than refused by
    /// name before anything is fetched.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_pin_of_tlaps_without_its_commit_is_refused_by_name() {
        let without = r#"{"version": "1", "url": "https://x", "sha256": "0", "output": "toolbox"}"#;
        assert!(
            serde_json::from_str::<TlapsPin>(without).is_err(),
            "a pin of TLAPS names its commit"
        );

        let dir = super::super::WorkDir::new("test-tlaps").expect("a working directory");
        let mut sources = sources(dir.path(), None);
        let place = dir.path().join("store").join("refused");
        let capitals = "A".repeat(40);
        for commit in ["", "8759f9cb", capitals.as_str()] {
            sources.tlaps.commit = commit.to_string();
            let detail =
                refused_detail(install_tlaps(&sources.build(), &place).expect_err("no commit"));
            assert!(
                detail.contains("names no commit of 40 lowercase hex digits"),
                "{commit:?}: {detail}"
            );
            assert!(!place.exists(), "nothing is put where the judge looks");
        }

        let pin = format!(
            "{{\"version\":\"1\",\"url\":\"{}\",\"sha256\":\"{}\",\"output\":\"toolbox\"}}",
            sources.tlaps.url, sources.tlaps.sha256
        );
        let detail = refused_detail(
            run_installer_with("TLAPS", "tlaps", &[("tlaps", pin)], &[], &place)
                .expect_err("the installer refuses it too"),
        );
        assert!(
            detail.contains("names no commit of 40 lowercase hex digits"),
            "{detail}"
        );
        assert!(!place.exists(), "nothing is put where the judge looks");
    }
}
