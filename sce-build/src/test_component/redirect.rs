// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The value redirect of a receive branch, `sce:value-redirect`
//! (docs/SCE_TEST_PROFILE.md §11.5; docs/adr/0091, the amendment of
//! 2026-12-22): each assignment stores a part of the message the branch takes
//! into a variable of the component, as TTCN-3's `-> value (v := f)` does
//! (ES 201 873-1 §22.2.2).
//!
//! The text is the TTCN-3 one: assignments separated by commas, each a
//! variable, `:=` and a field reference that starts at a field of the
//! message's record and goes on through `.name`, a field of a record or the
//! alternative of a union, and `[n]`, the element at a decimal index of a
//! list. What a path may reach, and what proves its alternatives and indices
//! there, is the profile's rule, asked where the template's documents are read
//! (`super::rules`).

use std::fmt;

/// One assignment of a value redirect: the variable, and the path to the part
/// of the received message it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueRedirect {
    /// The component variable written.
    pub variable: String,
    /// The path from the message's record, never empty, its first step a
    /// field.
    pub path: Vec<RedirectStep>,
    /// The assignment as the document writes it, its ends trimmed: what a
    /// refusal of it points at.
    pub written: String,
}

/// One step of a [`ValueRedirect`]'s path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedirectStep {
    /// `.name`, or the first name of the path: a field of a record, or the
    /// alternative of a union, which TTCN-3 reads by one form.
    Field(String),
    /// `[n]`: the element at the index `n` of a list.
    Element(u32),
}

impl ValueRedirect {
    /// Every assignment `written` holds, in the order written, or why it is
    /// no value redirect: an empty text or assignment, an assignment with no
    /// `:=`, a variable or a field that is no name, an index that is no
    /// decimal number, and a variable written twice, which leaves which value
    /// it holds to the order of the writes.
    pub fn read_all(written: &str) -> Result<Vec<Self>, String> {
        let mut redirects: Vec<Self> = Vec::new();
        for assignment in written.split(',') {
            let redirect = Self::read(assignment.trim())?;
            if redirects.iter().any(|r| r.variable == redirect.variable) {
                return Err(format!(
                    "the variable '{}' is written twice, and a variable takes one part of the \
                     message",
                    redirect.variable
                ));
            }
            redirects.push(redirect);
        }
        Ok(redirects)
    }

    /// One assignment, `<variable> := <path>`.
    fn read(assignment: &str) -> Result<Self, String> {
        if assignment.is_empty() {
            return Err("an assignment is empty: each is `<variable> := <path>`".to_string());
        }
        let Some((variable, path)) = assignment.split_once(":=") else {
            return Err(format!(
                "'{assignment}' is no assignment: each is `<variable> := <path>`"
            ));
        };
        let variable = variable.trim();
        if !is_name(variable) {
            return Err(format!("'{variable}' is no variable's name"));
        }
        Ok(Self {
            variable: variable.to_string(),
            path: read_path(path.trim())?,
            written: assignment.to_string(),
        })
    }

    /// The path as TTCN-3 writes a field reference: `messages[0].initiation.cookie`.
    pub fn path_text(&self) -> String {
        let mut text = String::new();
        for (at, step) in self.path.iter().enumerate() {
            match step {
                RedirectStep::Field(name) if at == 0 => text.push_str(name),
                RedirectStep::Field(name) => {
                    text.push('.');
                    text.push_str(name);
                }
                RedirectStep::Element(index) => {
                    text.push('[');
                    text.push_str(&index.to_string());
                    text.push(']');
                }
            }
        }
        text
    }
}

impl fmt::Display for ValueRedirect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} := {}", self.variable, self.path_text())
    }
}

/// Whether `text` is a name: a letter or `_`, then letters, digits and `_`.
fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The steps of `path`: a name, then any number of `.name` and `[n]`.
fn read_path(path: &str) -> Result<Vec<RedirectStep>, String> {
    let refused = |why: &str| format!("the path '{path}' {why}");
    let mut steps = Vec::new();
    let mut rest = path;
    let mut first = true;
    while !rest.is_empty() {
        if let Some(inside) = rest.strip_prefix('[') {
            if first {
                return Err(refused("starts with an index, and starts at a field"));
            }
            let Some((index, after)) = inside.split_once(']') else {
                return Err(refused("opens an index it does not close"));
            };
            if index.is_empty() || !index.chars().all(|c| c.is_ascii_digit()) {
                return Err(refused(&format!("indexes by '{index}', no decimal number")));
            }
            let index = index
                .parse::<u32>()
                .map_err(|_| refused(&format!("indexes by {index}, past every list's bound")))?;
            steps.push(RedirectStep::Element(index));
            rest = after;
        } else {
            let named = if first {
                rest
            } else {
                rest.strip_prefix('.')
                    .ok_or_else(|| refused("holds a step that is neither `.name` nor `[n]`"))?
            };
            let end = named.find(['.', '[']).unwrap_or(named.len());
            let name = &named[..end];
            if !is_name(name) {
                return Err(refused(&format!("names '{name}', no field's name")));
            }
            steps.push(RedirectStep::Field(name.to_string()));
            rest = &named[end..];
        }
        first = false;
    }
    if steps.is_empty() {
        return Err(refused(
            "is empty: it starts at a field of the message's record",
        ));
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A redirect reads every assignment, each path through fields,
    /// alternatives and indices, and writes each path back as it was written.
    /// Turns red if `read_path` drops a step or reads an index as a field.
    #[test]
    fn a_redirect_reads_each_assignment_and_writes_its_path_back() {
        let read = ValueRedirect::read_all(" cookie := messages[0].initiation.cookie , n:=count ")
            .expect("a redirect of two assignments");
        assert_eq!(
            read,
            vec![
                ValueRedirect {
                    variable: "cookie".to_string(),
                    path: vec![
                        RedirectStep::Field("messages".to_string()),
                        RedirectStep::Element(0),
                        RedirectStep::Field("initiation".to_string()),
                        RedirectStep::Field("cookie".to_string()),
                    ],
                    written: "cookie := messages[0].initiation.cookie".to_string(),
                },
                ValueRedirect {
                    variable: "n".to_string(),
                    path: vec![RedirectStep::Field("count".to_string())],
                    written: "n:=count".to_string(),
                },
            ]
        );
        assert_eq!(read[0].path_text(), "messages[0].initiation.cookie");
        assert_eq!(
            read[0].to_string(),
            "cookie := messages[0].initiation.cookie"
        );
    }

    /// Each malformed redirect is refused with what is wrong in it. Turns red
    /// if `read_all` takes a variable written twice, or `read_path` an index
    /// that is no number or a path that starts at an index.
    #[test]
    fn a_malformed_redirect_is_refused_by_what_is_wrong() {
        for (written, says) in [
            ("", "an assignment is empty"),
            ("cookie", "is no assignment"),
            ("1x := a", "is no variable's name"),
            ("v := ", "is empty"),
            ("v := [0]", "starts with an index"),
            ("v := a[x]", "no decimal number"),
            ("v := a[0", "does not close"),
            ("v := a..b", "no field's name"),
            ("v := a b", "no field's name"),
            ("v := a, v := b", "written twice"),
            ("v := a[99999999999]", "past every list's bound"),
        ] {
            let refused = ValueRedirect::read_all(written)
                .expect_err(&format!("'{written}' is no value redirect"));
            assert!(
                refused.contains(says),
                "'{written}' is refused for {says}, and was for: {refused}"
            );
        }
    }
}
