// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The platform a deployment places a machine or an end of a queue on: the class of
//! the target, its operating system, and the context its code runs in.

use serde::Deserialize;

/// Per-machine platform classification (SCE Mesh §mesh-14, SCE Protocol-Synthesis
/// RFC §synth-5-K). The class axis chooses between MCU-class targets (small,
/// bare-metal / RTOS, no general-purpose OS) and AP-class targets
/// (Linux/QNX/macOS/FreeBSD/Windows). The class gates downstream
/// codegen-matrix decisions (e.g. only `class: mcu` admits the C11
/// backend's MCU-only kinds — see RFC §synth-5-J-4 / §synth-5-J-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PlatformClass {
    /// Application processor: Linux / QNX / macOS / FreeBSD / Windows host.
    Ap,
    /// Microcontroller-class target: bare-metal or RTOS, no general-purpose OS.
    Mcu,
}

/// Per-machine OS axis (SCE Mesh §mesh-14, SCE Protocol-Synthesis RFC §synth-5-K).
///
/// Authored values are gated against `class` by
/// `mesh::deploy::validate_platform_class_os_consistency`: when `class: mcu`, only
/// `bare_metal` / `rtos` are admitted; when `class: ap`, only the
/// general-purpose OS values are admitted. The split mirrors the RFC §synth-7
/// rollout (bare_metal / MCU is the foundation target; linux / qnx land
/// with §synth-7 items D.1 / D.2; the remaining AP slots are reserved for
/// items E.1-E.3) without hard-coding rollout order into the schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OsKind {
    BareMetal,
    Rtos,
    Linux,
    Qnx,
    Macos,
    Freebsd,
    Windows,
}

impl OsKind {
    /// Human-readable token used in diagnostics. Matches the YAML serde rename.
    pub fn as_str(self) -> &'static str {
        match self {
            OsKind::BareMetal => "bare_metal",
            OsKind::Rtos => "rtos",
            OsKind::Linux => "linux",
            OsKind::Qnx => "qnx",
            OsKind::Macos => "macos",
            OsKind::Freebsd => "freebsd",
            OsKind::Windows => "windows",
        }
    }
}

impl PlatformClass {
    pub fn as_str(self) -> &'static str {
        match self {
            PlatformClass::Ap => "ap",
            PlatformClass::Mcu => "mcu",
        }
    }

    /// The class of the target Cargo builds for, read from its
    /// `CARGO_CFG_TARGET_OS` (docs/adr/0086, section 16.11): `Mcu` for a target
    /// with no operating system (`none`) and for one whose system is an RTOS
    /// (`espidf`, `nuttx`, `rtems`, `solid_asp3`), and `Ap` for every other,
    /// each of which runs a general-purpose system with a heap. What a build
    /// script that names no class builds for.
    pub fn of_target_os(os: &str) -> PlatformClass {
        match os {
            "none" | "espidf" | "nuttx" | "rtems" | "solid_asp3" => PlatformClass::Mcu,
            _ => PlatformClass::Ap,
        }
    }

    /// Returns `true` iff `os` is admissible under this class.
    /// Single source of truth for `mesh::deploy::validate_platform_class_os_consistency`.
    pub fn admits_os(self, os: OsKind) -> bool {
        match self {
            PlatformClass::Mcu => matches!(os, OsKind::BareMetal | OsKind::Rtos),
            PlatformClass::Ap => matches!(
                os,
                OsKind::Linux | OsKind::Qnx | OsKind::Macos | OsKind::Freebsd | OsKind::Windows
            ),
        }
    }
}

/// Where a queue's producers and consumers run (see
/// `mesh::deploy::QueueDeployConfig::placement`). One entry per participant the machine
/// binds to that side.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueuePlacement {
    /// The producing participants.
    pub producers: Vec<SidePlacement>,
    /// The consuming participants.
    pub consumers: Vec<SidePlacement>,
}

/// One participant of a queue side: the cores it runs on and the context it
/// runs in.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SidePlacement {
    /// A thread, or an interrupt handler.
    pub context: ExecutionContext,
    /// The cores it runs on. Carried for the cross-core checks (the worker
    /// inbox migration's ordering checks read it); the queue's own checks read
    /// the context.
    pub cores: Vec<u32>,
}

/// The context a queue participant runs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExecutionContext {
    /// An ordinary thread or task, which a preempting participant may stop.
    Thread,
    /// An interrupt handler, which runs to completion over whatever it
    /// preempted: a participant stopped partway through an operation stays
    /// stopped until the handler returns.
    Isr,
}
