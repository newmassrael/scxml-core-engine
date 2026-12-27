// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Where the header of each driver a machine declares is (`<sce:driver>`): a file
//! beside the document, or under the root its deployment names.

use std::path::{Path, PathBuf};

use crate::forge::error::{CompileError, Located, ValidationError};
use crate::model::SCXMLModel;

/// SCE Protocol-Synthesis RFC §5.2 — resolve every `<sce:driver
/// href="..."/>` reference on the SCXML root against the SCXML file's
/// parent directory (the default driver root). Each successful
/// resolution populates `DriverRef::resolved_path`; the first miss
/// surfaces `mcu/driver-header-not-found` with the `Located`
/// row/column from the parser-stamped source_location so authors land
/// on the exact `<sce:driver>` element.
///
/// Absolute `href` values are passed through `Path::is_absolute` and
/// not joined with the parent. The resolver intentionally does NOT
/// parse the driver header — cross-TU symbol
/// resolution is delegated to the C compiler. The only contract this helper
/// enforces is filesystem existence, mirroring `XInclude` resolver
/// behaviour for SCXML composition.
///
/// `deploy.yaml`'s `platform.driver_root` override is consumed by
/// [`resolve_driver_refs_with_root`] (deploy-aware entry); this
/// helper is the SCXML-only baseline.
pub fn resolve_driver_refs(model: &mut SCXMLModel, scxml_path: &str) -> Result<(), CompileError> {
    let parent_default = Path::new(scxml_path)
        .parent()
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    resolve_driver_refs_with_root(model, scxml_path, &parent_default)
}

/// SCE Protocol-Synthesis RFC §5.2 — resolve every `<sce:driver>`
/// against `root` (the override path supplied by `deploy.yaml`'s
/// `platform.driver_root`). The compile-model gate
/// uses the SCXML file's parent directory; deploy-aware callers pass
/// the resolved root explicitly so the override beats the default
/// without re-walking from scratch. Absolute `href` values are
/// honoured verbatim (not joined with `root`).
pub fn resolve_driver_refs_with_root(
    model: &mut SCXMLModel,
    diag_label: &str,
    root: &Path,
) -> Result<(), CompileError> {
    for driver in model.driver_refs.iter_mut() {
        let candidate = Path::new(&driver.href);
        let resolved = if candidate.is_absolute() {
            candidate.to_path_buf()
        } else {
            root.join(candidate)
        };
        // A header outside the folder a caller confined the generator to is missing, as far as
        // anything this says can tell (`confine`).
        if !crate::confine::exists(&resolved) {
            let (line, col) = driver
                .source_location
                .as_ref()
                .map_or((None, None), |loc| (loc.line, loc.col));
            return Err(Located::new(
                ValidationError::McuDriverHeaderNotFound {
                    href: driver.href.clone(),
                    resolved_dir: root.to_string_lossy().to_string(),
                }
                .into(),
                diag_label,
                line,
                col,
            ));
        }
        driver.resolved_path = Some(resolved.to_string_lossy().to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser;

    /// A driver header outside the folder a caller confined the generator to is answered as one
    /// that is not there: the same refusal, so its being there is not said.
    ///
    /// The library's compile entry is what asks this, which `sce-codegen check` and
    /// `generate` do not reach with a header named by a path, so it is held here and
    /// not through the command line (`tests/a_document_cannot_make_the_generator_open_a_file_...`).
    #[test]
    fn a_driver_header_outside_the_confined_folder_is_answered_as_one_that_is_not_there() {
        use crate::confine::{within_for_test, Root};
        let inside = tempfile::TempDir::new().unwrap();
        let outside = tempfile::TempDir::new().unwrap();
        let header = outside.path().join("hal.h");
        let document = format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" initial="s" name="m"><sce:driver href="{}"/><state id="s"/></scxml>"#,
            header.display()
        );
        let resolve = |root: Root| {
            let mut model = parser::SCXMLParser::new()
                .parse_string(&document, "m")
                .expect("a document that names a driver parses");
            within_for_test(root, || {
                resolve_driver_refs_with_root(&mut model, "m.scxml", inside.path())
            })
        };
        let confined = || Root::named(Some(inside.path().as_os_str()));

        std::fs::write(&header, "/* CANARY-DRIVER-KAPPA */").unwrap();
        // The control: without a folder the header is found, so this does reach the place.
        assert!(resolve(Root::Anywhere).is_ok());
        let there = format!("{:?}", resolve(confined()).unwrap_err());
        std::fs::remove_file(&header).unwrap();
        let gone = format!("{:?}", resolve(confined()).unwrap_err());

        assert_eq!(there, gone, "the header's being there is said");
        assert!(!there.contains("CANARY"), "{there}");
    }
}
