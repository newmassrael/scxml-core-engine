// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The commands of the TTCN-3 export of a test suite, `sce-gen-ttcn3`:
//! `export-ttcn3`, which writes it, and `check-trace`, which holds a trace
//! recorded of the suite to it.

use super::*;

// ── Subcommand: export-ttcn3 ───────────────────────────────────
//
// A test suite exported to TTCN-3 (docs/SCE_TEST_PROFILE.md §9.5): the types
// module, its manifest, the behaviour module and the witness of the two,
// computed whole by the library before any file is written, so a refused
// suite leaves no file behind. Each module carries the §synth-6.2.6 header
// over the suite's source set, as every generated source does; the manifest
// and the witness, JSON, carry none.

pub(super) fn cmd_export_ttcn3(
    scxml_path: &str,
    output_dir: &str,
    input_root: Option<&str>,
    include_dirs: &[String],
    error_format: ErrorFormat,
) {
    let suite = Path::new(scxml_path);
    let include_dirs: Vec<PathBuf> = include_dirs.iter().map(PathBuf::from).collect();
    let export =
        crate::ttcn3_export::export_suite(suite, &include_dirs).unwrap_or_else(|refused| {
            match refused {
                crate::ttcn3_export::ExportError::Refused(e) => {
                    error_format.emit_forge_and_exit(&e)
                }
                crate::ttcn3_export::ExportError::NotASuite(what) => cli_exit(CliError::Usage {
                    detail: format!(
                        "export-ttcn3 reads a test suite (sce:kind=\"test-suite\"); {what}"
                    ),
                }),
            }
        });
    // The suite's closure reaches what its include dirs resolve, as every
    // other document set's does (ADR 0094 section 4).
    let drift = document_set_drift_context(input_root, None, &include_dirs, &[suite]);
    let dir = Path::new(output_dir);
    ensure_output_dir(dir).unwrap_or_else(|e| {
        cli_exit(CliError::CreateOutputDir {
            path: output_dir.to_string(),
            source: e,
        })
    });
    for (file, text) in export.files() {
        write_if_changed_drift_aware(&dir.join(file), &with_trailing_newline(&text), &drift);
    }
    finish_generated_output();
}

// ── Subcommand: check-trace ────────────────────────────────────
//
// A recorded input trace against the suite it is of, without running it
// (docs/SCE_TTCN3_LANE.md §4, §10.2). Writes nothing when the trace fits;
// reports every refusal of it and exits with the status SCE_ERROR_CONTRACT.md
// §6 gives `test-profile/trace-*` when it does not. An input that is not read
// (the trace file, the suite) is the record of why, with its own status.

pub(super) fn cmd_check_trace(
    suite: &str,
    trace: &str,
    include_dirs: &[String],
    error_format: ErrorFormat,
) {
    // Read as the runner reads a trace, whole and as UTF-8: a file that is not
    // is an input not read, as it is to the runner.
    let text = crate::confine::read_to_string(Path::new(trace)).unwrap_or_else(|source| {
        cli_exit(CliError::ReadInput {
            path: trace.to_string(),
            source,
        })
    });
    let include_dirs: Vec<PathBuf> = include_dirs.iter().map(PathBuf::from).collect();
    let refusals = crate::ttcn3_export::trace_check::check_trace(
        Path::new(suite),
        &include_dirs,
        trace,
        &text,
    )
    .unwrap_or_else(|refused| match refused {
        crate::ttcn3_export::ExportError::Refused(e) => error_format.emit_forge_and_exit(&e),
        crate::ttcn3_export::ExportError::NotASuite(what) => cli_exit(CliError::Usage {
            detail: format!("check-trace reads a test suite (sce:kind=\"test-suite\"); {what}"),
        }),
    });
    error_format.emit_all_and_exit(&refusals, "");
}
