// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The template tree of the generator as the checkout holds it, for the tests of
//! the code that reads a template.
//!
//! What the generator carries is compiled in above that code
//! (`template_registry`) from these files.

use std::path::Path;
use std::sync::LazyLock;

use crate::generator_witness::{RUN_TIME_TEMPLATE_EXTENSION, RUN_TIME_TREE};

/// Every template: its name from the root of the tree and its text, in the order
/// of the names.
pub(crate) fn templates() -> Vec<(&'static str, &'static str)> {
    static TREE: LazyLock<Vec<(String, String)>> = LazyLock::new(|| {
        let root = Path::new(crate::PACKAGE_DIR).join("..").join(RUN_TIME_TREE);
        let mut found = Vec::new();
        read_under(&root, "", &mut found);
        assert!(!found.is_empty(), "no template under {}", root.display());
        found.sort();
        found
    });
    TREE.iter()
        .map(|(name, text)| (name.as_str(), text.as_str()))
        .collect()
}

/// Add each template of `directory` and below it, named behind `prefix`.
fn read_under(directory: &Path, prefix: &str, found: &mut Vec<(String, String)>) {
    let entries = std::fs::read_dir(directory)
        .unwrap_or_else(|e| panic!("read {}: {e}", directory.display()));
    for entry in entries {
        let path = entry.expect("a directory entry").path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("a name of text");
        if path.is_dir() {
            read_under(&path, &format!("{prefix}{name}/"), found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == RUN_TIME_TEMPLATE_EXTENSION)
        {
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            found.push((format!("{prefix}{name}"), text));
        }
    }
}
