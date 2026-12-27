// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The `use` lines of a generated Rust module, made of the names its code writes.

/// A use line a view's unit may print, and the names it brings in. The module
/// of a set's shared bodies prints those of the codecs that print its items
/// (docs/adr/0225, D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedUse {
    /// The `#[cfg]` that gates the line where one gates its import; empty where none does.
    pub gate: String,
    /// The path the names are brought in from.
    pub path: String,
    /// The names, each one the unit's code names bare where it needs it.
    pub names: Vec<String>,
}

impl NamedUse {
    /// The line that brings in `names` from [`Self::path`], under [`Self::gate`].
    pub fn line(&self, names: &[&str]) -> String {
        let names = match names {
            [one] => (*one).to_string(),
            _ => format!("{{{}}}", names.join(", ")),
        };
        let stmt = format!("use {}::{names};", self.path);
        if self.gate.is_empty() {
            stmt
        } else {
            format!("{}\n{stmt}", self.gate)
        }
    }

    /// The line as a unit prints it, bringing in every name.
    pub fn stmt(&self) -> String {
        let all: Vec<&str> = self.names.iter().map(String::as_str).collect();
        self.line(&all)
    }
}

/// The lines of the rendered unit `text` that may name a name: neither a
/// comment nor an import, whatever its visibility and however many lines it
/// takes up to its `;`.
pub fn naming_code(text: &str) -> String {
    let mut code = Vec::new();
    let mut in_import = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !in_import {
            let item = match trimmed.strip_prefix("pub") {
                Some(rest) if rest.starts_with('(') => rest
                    .split_once(')')
                    .map_or("", |(_, item)| item.trim_start()),
                Some(rest) if rest.starts_with(' ') => rest.trim_start(),
                _ => trimmed,
            };
            in_import = item.starts_with("use ");
        }
        if in_import {
            in_import = !trimmed.trim_end().ends_with(';');
        } else if !trimmed.starts_with("//") {
            code.push(line);
        }
    }
    code.join("\n")
}
