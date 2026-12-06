// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The folds the semantics computes with, as the module `Iteration` of the
//! semantics (docs/adr/0179, "Amended 2026-12-06: the proof side reads core
//! TLA+"): `FoldSeqLeft`, a sequence folded from the left, and `FoldUpTo`, an
//! operator applied to each of `1..n` in turn.
//!
//! The module has two texts of one interface, both made here by
//! `iteration_module!`. TLC and Apalache read [`CHECKED`]: each fold is Apalache's
//! own (`ApaFoldSeqLeft`, `Repeat`), which Apalache knows by its name and
//! unrolls with no recursion, which it refuses of any other operator, and
//! which TLC evaluates by its definition. tlapm reads [`PROVED`]: the two
//! definitions of Apalache.tla copied, in core TLA+, since tlapm cannot read
//! Apalache.tla itself (its tuple binders stop tlapm before a proof). The
//! copy is held to the text of the pinned Apalache ([`unlike_apalache`]), so
//! the two texts cannot come to mean two folds.

use std::sync::LazyLock;

use regex::Regex;

/// The name of the module.
pub const MODULE: &str = "Iteration";

/// The text of the module: `said`, the lines that say which text it is, the
/// modules it reads (`opens`), and its two folds as `fold_seq_left` and
/// `fold_up_to` define them.
macro_rules! iteration_module {
    (said: $said:literal, opens: $opens:literal, fold_seq_left: $fold_seq_left:literal, fold_up_to: $fold_up_to:literal $(,)?) => {
        concat!(
            "---- MODULE Iteration ----\n",
            "\\* The folds the semantics computes with (docs/adr/0179, \"Amended\n",
            "\\* 2026-12-06: the proof side reads core TLA+\"): FoldSeqLeft folds a\n",
            "\\* sequence from the left, and FoldUpTo applies an operator to each of\n",
            "\\* 1..n in turn. The judge writes this module, in one text for TLC and\n",
            "\\* Apalache and one for tlapm, of the same two operators.\n",
            $said,
            $opens,
            "\n",
            "\\* @type: ((a, b) => a, a, Seq(b)) => a;\n",
            $fold_seq_left,
            "\n",
            "\\* @type: ((a, Int) => a, Int, a) => a;\n",
            $fold_up_to,
            "====\n",
        )
    };
}

/// The text TLC and Apalache read: each fold Apalache's own.
pub const CHECKED: &str = iteration_module!(
    said: "\\* This is the text TLC and Apalache read: each fold is Apalache's own.\n",
    opens: "LOCAL INSTANCE Apalache\n",
    fold_seq_left: "FoldSeqLeft(__Op(_,_), __v, __seq) == ApaFoldSeqLeft(__Op, __v, __seq)\n",
    fold_up_to: "FoldUpTo(__F(_,_), __N, __x) == Repeat(__F, __N, __x)\n",
);

/// The text tlapm reads: Apalache's two definitions copied, renamed, in core
/// TLA+, with their attribution and the notice of their licence.
pub const PROVED: &str = iteration_module!(
    said: "\\* This is the text tlapm reads. FoldSeqLeft and FoldUpTo are ApaFoldSeqLeft\n\
           \\* and Repeat of the standard module Apalache.tla of Apalache 0.63.0,\n\
           \\* renamed, by Igor Konnov, Jure Kukovec, Informal Systems 2020-2022, and\n\
           \\* Igor Konnov, konnov.phd, 2026. Licensed under the Apache License,\n\
           \\* Version 2.0 (the \"License\"); you may not use them except in compliance\n\
           \\* with the License. You may obtain a copy of the License at\n\
           \\* http://www.apache.org/licenses/LICENSE-2.0. Unless required by applicable\n\
           \\* law or agreed to in writing, they are distributed on an \"AS IS\" BASIS,\n\
           \\* WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.\n",
    opens: "LOCAL INSTANCE Integers\nLOCAL INSTANCE Sequences\n",
    fold_seq_left: "RECURSIVE FoldSeqLeft(_, _, _)\n\
                    FoldSeqLeft(__Op(_,_), __v, __seq) ==\n    \
                    IF __seq = <<>>\n    \
                    THEN __v\n    \
                    ELSE FoldSeqLeft(__Op, __Op(__v, Head(__seq)), Tail(__seq))\n",
    fold_up_to: "RECURSIVE FoldUpTo(_,_,_)\n\
                 FoldUpTo(__F(_,_), __N, __x) ==\n        \
                 IF __N <= 0\n        \
                 THEN __x\n        \
                 ELSE __F(FoldUpTo(__F, __N - 1, __x), __N)\n",
);

/// The tool a run's modules are staged for, which reads its own text of this
/// module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reader {
    /// TLC or Apalache, which read [`CHECKED`].
    Checker,
    /// tlapm, which reads [`PROVED`].
    Prover,
}

/// The text of the module `reader` reads.
pub fn text(reader: Reader) -> &'static str {
    match reader {
        Reader::Checker => CHECKED,
        Reader::Prover => PROVED,
    }
}

/// Each fold [`PROVED`] defines, by its name there and the name of the
/// definition of Apalache.tla it copies.
pub const COPIED: [(&str, &str); 2] = [("FoldSeqLeft", "ApaFoldSeqLeft"), ("FoldUpTo", "Repeat")];

static LINE_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\\\*[^\n]*").expect("a valid expression"));
static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("a valid expression"));
static WORD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z0-9_]+").expect("a valid expression"));

/// The definition of `name` in `text`, from its `RECURSIVE` declaration to
/// the first blank line or the end of the module, its line comments left
/// out and its layout read as single spaces; none where `text` declares no
/// such operator.
fn recursive_definition(text: &str, name: &str) -> Option<String> {
    let opens = format!("RECURSIVE {name}(");
    let at = text.lines().position(|line| line.starts_with(&opens))?;
    let lines: Vec<&str> = text
        .lines()
        .skip(at)
        .take_while(|line| !line.trim().is_empty() && !line.starts_with("===="))
        .collect();
    let code = LINE_COMMENT
        .replace_all(&lines.join("\n"), " ")
        .into_owned();
    Some(SPACE.replace_all(code.trim(), " ").into_owned())
}

/// What tells the definitions [`PROVED`] copies from the ones of
/// `apalache` (the text of Apalache's Apalache.tla), each as one line: a
/// definition `apalache` lacks, or one whose copy says otherwise once both are
/// read alike, their line comments and their layout left out and Apalache's
/// names read as the copy's. None is the copy of the pinned text.
pub fn unlike_apalache(apalache: &str) -> Vec<String> {
    let mut problems = Vec::new();
    for (ours, theirs) in COPIED {
        let Some(copied) = recursive_definition(PROVED, ours) else {
            problems.push(format!("{MODULE} defines no {ours}"));
            continue;
        };
        let Some(original) = recursive_definition(apalache, theirs) else {
            problems.push(format!(
                "Apalache.tla defines no {theirs}, which {MODULE} copies as {ours}"
            ));
            continue;
        };
        let renamed = WORD
            .replace_all(&original, |found: &regex::Captures<'_>| {
                let word = &found[0];
                COPIED
                    .iter()
                    .find(|(_, from)| *from == word)
                    .map_or(word, |(to, _)| *to)
                    .to_string()
            })
            .into_owned();
        if renamed != copied {
            problems.push(format!(
                "{ours} is not Apalache.tla's {theirs}: it reads {copied:?}, and the copy of \
                 Apalache's would read {renamed:?}"
            ));
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::models::extends_apalache;
    use crate::formal::tla_lex;

    /// The two definitions as Apalache 0.63.0's Apalache.tla writes them,
    /// with what stands around them there.
    const APALACHE: &str = "---- MODULE Apalache ----\n\
        EXTENDS Integers, Sequences\n\
        (**\n * @type: ((a, b) => a, a, Seq(b)) => a;\n *)\n\
        RECURSIVE ApaFoldSeqLeft(_, _, _)\n\
        ApaFoldSeqLeft(__Op(_,_), __v, __seq) ==\n    \
        IF __seq = <<>>\n    \
        THEN __v\n    \
        ELSE ApaFoldSeqLeft(__Op, __Op(__v, Head(__seq)), Tail(__seq))\n\
        \n\
        (**\n * @type: ((a, Int) => a, Int, a) => a;\n *)\n\
        RECURSIVE Repeat(_,_,_)\n\
        Repeat(__F(_,_), __N, __x) ==\n        \
        \\* This is the TLC implementation. Apalache does it differently.\n        \
        IF __N <= 0\n        \
        THEN __x\n        \
        ELSE __F(Repeat(__F, __N - 1, __x), __N)\n\
        \n\
        ====\n";

    /// Turns red if the copy of a fold stops being held to Apalache's text:
    /// an edit of either body, or a definition Apalache.tla stops giving, is
    /// let through, or the copy as it is is refused.
    #[test]
    fn the_copy_of_each_fold_is_held_to_apalaches_text() {
        assert_eq!(unlike_apalache(APALACHE), Vec::<String>::new());
        let edited = APALACHE.replace("Tail(__seq))", "__seq)");
        let problems = unlike_apalache(&edited);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("FoldSeqLeft is not Apalache.tla's ApaFoldSeqLeft"),
            "{problems:?}"
        );
        let edited = APALACHE.replace("__N - 1", "__N - 2");
        let problems = unlike_apalache(&edited);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("FoldUpTo is not Apalache.tla's Repeat"),
            "{problems:?}"
        );
        let without = APALACHE.replace("RECURSIVE Repeat(", "RECURSIVE Again(");
        assert_eq!(
            unlike_apalache(&without),
            ["Apalache.tla defines no Repeat, which Iteration copies as FoldUpTo"]
        );
    }

    /// Both texts are the one module of one interface, and only the
    /// checkers' reads a module of Apalache's. Turns red if a text defines
    /// another operator, takes another name, or the prover's reads Apalache.
    #[test]
    fn both_texts_define_the_two_folds_and_only_the_checkers_reads_apalache() {
        for text in [CHECKED, PROVED] {
            let read = tla_lex::read(text);
            assert_eq!(read.name.as_deref(), Some(MODULE));
            let defined: Vec<&str> = read.definitions.keys().map(String::as_str).collect();
            assert_eq!(defined, ["FoldSeqLeft", "FoldUpTo"], "{text}");
            assert!(read.extends.is_empty(), "{text}");
        }
        assert!(extends_apalache(CHECKED));
        assert_eq!(tla_lex::read(CHECKED).instances, ["Apalache"]);
        assert!(!extends_apalache(PROVED));
        assert_eq!(tla_lex::read(PROVED).instances, ["Integers", "Sequences"]);
        assert_eq!(text(Reader::Checker), CHECKED);
        assert_eq!(text(Reader::Prover), PROVED);
        assert!(!CHECKED.contains("RECURSIVE"), "Apalache refuses recursion");
    }
}
