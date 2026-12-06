// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What `sce-codegen --plan` answers: the files a run would write.

use std::path::PathBuf;

/// The files a run would write, as the program named them: under the output
/// directory it was given, spelled as that directory was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Each file, in the order the run would write them.
    pub files: Vec<PathBuf>,
}

impl Plan {
    /// Read what `--plan` printed: a file on each line. A line that holds a
    /// tab is a statement beside the files (a child generation
    /// `--plan-children` names, a requirement or a machine), not a file.
    pub fn parse(text: &str) -> Self {
        let files = text
            .lines()
            .filter(|line| !line.is_empty() && !line.contains('\t'))
            .map(PathBuf::from)
            .collect();
        Self { files }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files are the lines without a tab, in their order; an empty line
    /// and a statement are none.
    #[test]
    fn a_plan_is_its_lines_that_name_files() {
        let plan = Plan::parse("/out/b_sm.rs\n\n/out/a_sm.rs\nchild\t/out/c.scxml\t--as-child\n");
        assert_eq!(
            plan.files,
            [PathBuf::from("/out/b_sm.rs"), PathBuf::from("/out/a_sm.rs")]
        );
    }
}
