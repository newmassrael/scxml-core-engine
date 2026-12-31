// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An operator a generated module gives another as an argument: a definition
//! of a `LET` around the expression that takes it, by a name of its own and
//! with its type, never a `LAMBDA` (docs/adr/0115, D15, "Labelled by the
//! alias").
//!
//! A `LAMBDA` has no name, so Apalache's reader gives each one the name
//! `LAMBDA`, and reads a definition whose body names it as recursive: one
//! `LAMBDA` within another is such a body, and the run ends before it checks
//! anything (`RECURSIVE LAMBDA`, Apalache 0.63.0). Nor has it a place for a
//! type, and Apalache's type checker types a definition by itself.

/// One such operator.
pub(super) struct NamedOperator<'a> {
    /// The name it is defined by, which no other definition of the module
    /// takes.
    pub name: &'a str,
    /// Its parameters in order, each with its type as Snowcat writes it.
    pub parameters: Vec<(&'a str, &'a str)>,
    /// The type of what it answers.
    pub answers: &'a str,
    pub body: &'a str,
}

impl NamedOperator<'_> {
    /// Its definition, the annotation of its type before it. The annotation
    /// is a block comment, so the definition is one line and holds no line
    /// break a list of conjuncts around it would read as its end.
    fn definition(&self) -> String {
        let Self {
            name,
            parameters,
            answers,
            body,
        } = self;
        let (names, types): (Vec<&str>, Vec<&str>) = parameters.iter().copied().unzip();
        format!(
            "(* @type: ({}) => {answers}; *) {name}({}) == {body}",
            types.join(", "),
            names.join(", ")
        )
    }
}

/// `expression`, which gives the `operators` to others by their names, within
/// the `LET` that defines them.
pub(super) fn defining(operators: &[NamedOperator<'_>], expression: &str) -> String {
    let definitions: Vec<String> = operators.iter().map(NamedOperator::definition).collect();
    format!("(LET {} IN {expression})", definitions.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Turns red if an operator given as an argument is defined with no name
    /// or no type of its own, over more than one line, or outside the
    /// expression that takes it.
    #[test]
    fn an_operator_given_as_an_argument_is_a_named_and_typed_definition() {
        let key = NamedOperator {
            name: "DocHeld1",
            parameters: vec![("k", "Int")],
            answers: "Bool",
            body: "k > 0",
        };
        let pass = NamedOperator {
            name: "DocHeld2",
            parameters: vec![("d", "$data"), ("item", "Str"), ("at", "Int")],
            answers: "$data",
            body: "d",
        };
        assert_eq!(
            defining(&[key, pass], "Walked(DocHeld1, DocHeld2)"),
            "(LET (* @type: (Int) => Bool; *) DocHeld1(k) == k > 0 \
             (* @type: ($data, Str, Int) => $data; *) DocHeld2(d, item, at) == d \
             IN Walked(DocHeld1, DocHeld2))"
        );
    }
}
