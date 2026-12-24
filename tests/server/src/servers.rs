// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The server programs of tests/server/deployments (docs/adr/0238, step 7), one module each, named
//! as its server: `<server>::program` is the composition root the generator wrote, with its modules
//! beside it. The build script writes them into OUT_DIR as it does [`crate::machines`], so a change
//! to a deployment, a document or a template reaches this crate with no step of its own.
//!
//! A program is mounted here, in the library, so that the scenarios read what its deployment
//! declares ([`crate::process::Program`]) and its seams name bodies of this crate
//! ([`crate::pulling`]); `src/bin/serve_<server>.rs` runs it as a process.
//!
//! A scenario of a new deployment makes the directory `tests/server/deployments/<server>`, whose
//! `deploy.yaml` declares one server of that name, and `src/bin/serve_<server>.rs` beside the
//! others, and names it `sce_server_suite::program!(<server>)`.

// The programs are the generator's, and a scenario calls only some of what each one offers. A
// generated policy is written into its slot one field at a time (docs/adr/0175), which takes
// `unsafe` the crate denies everywhere else.
#![allow(clippy::all, dead_code, unsafe_code)]

include!(concat!(env!("OUT_DIR"), "/servers.rs"));
