// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The folds the semantics computes with, as the module `Iteration` of the
//! semantics (docs/adr/0179, "Amended 2026-12-06: the proof side reads core
//! TLA+"): `FoldSeqLeft`, a sequence folded from the left, and `FoldUpTo`, an
//! operator applied to each of `1..n` in turn; and `SeqOf`, the sequence of
//! a function's values at `1..n`, which a model writes a set of sequences
//! with.
//!
//! The module has two texts of one interface. TLC and Apalache read
//! [`CHECKED`]: each fold is Apalache's own (`ApaFoldSeqLeft`, `Repeat`), which
//! Apalache knows by its name and unrolls with no recursion, which it refuses
//! of any other operator, and which TLC evaluates by the judge's loops in
//! place of Apalache.tla's recursive definitions (`super::tlc`, the judge's
//! folds), and
//! `SeqOf` Apalache's `FunAsSeq`, which Apalache's type system reads as a
//! sequence where it reads a function's definition as a function. tlapm
//! reads [`PROVED`]: each fold the value at a count of a function defined
//! by recursion over the naturals, in core TLA+, since tlapm reads neither
//! Apalache.tla (its tuple binders stop tlapm before a proof) nor an operator
//! declared `RECURSIVE` (the pinned tlapm ends with `Expr.Anon: Recursive` on
//! a module that holds one), and `SeqOf` the function of the values at
//! `1..n`, which TLA+ takes for a sequence. [`PROVED`] also proves of its
//! definitions the equations Apalache's definitions state of its folds, and
//! the judge of theorems proves them with every theorem that reads the
//! module.
//!
//! The two texts are held to one meaning by a model TLC checks: the judge
//! gives every run the definitions of [`PROVED`] as the module
//! [`DEFINED_MODULE`] too ([`DEFINED`]), and docs/formal/IterationLaws.tla
//! holds its operators and those of [`CHECKED`] equal on every input of a
//! bounded domain.

/// The name of the module.
pub const MODULE: &str = "Iteration";

/// The name of the module that holds the definitions of the folds tlapm
/// reads, for a checker to hold them to the folds it reads.
pub const DEFINED_MODULE: &str = "IterationDefined";

/// The lines every text opens with, after its header.
macro_rules! said_of_folds {
    () => {
        "\\* The folds the semantics computes with (docs/adr/0179, \"Amended\n\
         \\* 2026-12-06: the proof side reads core TLA+\"): FoldSeqLeft folds a\n\
         \\* sequence from the left, and FoldUpTo applies an operator to each of\n\
         \\* 1..n in turn; SeqOf is the sequence of a function's values at 1..n.\n\
         \\* The judge writes this module, in one text for TLC and Apalache and\n\
         \\* one for tlapm, of the same three operators.\n"
    };
}

/// The folds as core TLA+ defines them: each the value at a count of a
/// function defined by recursion over the naturals, which a definition of
/// TLA+ may name for itself where an operator may not.
macro_rules! defined_folds {
    () => {
        "\n\
         \\* The folds of __seq from __v by __Op, as a function of how many of its\n\
         \\* elements each has folded.\n\
         LOCAL SeqFolds(__Op(_,_), __v, __seq) ==\n    \
         LET __folds[__i \\in Nat] ==\n            \
         IF __i = 0 THEN __v ELSE __Op(__folds[__i - 1], __seq[__i])\n    \
         IN __folds\n\
         \n\
         \\* @type: ((a, b) => a, a, Seq(b)) => a;\n\
         FoldSeqLeft(__Op(_,_), __v, __seq) == SeqFolds(__Op, __v, __seq)[Len(__seq)]\n\
         \n\
         \\* __x with __F applied to each of 1..i in turn, as a function of i.\n\
         LOCAL UpToFolds(__F(_,_), __x) ==\n    \
         LET __folds[__i \\in Nat] ==\n            \
         IF __i = 0 THEN __x ELSE __F(__folds[__i - 1], __i)\n    \
         IN __folds\n\
         \n\
         \\* @type: ((a, Int) => a, Int, a) => a;\n\
         FoldUpTo(__F(_,_), __N, __x) == IF __N <= 0 THEN __x ELSE UpToFolds(__F, __x)[__N]\n\
         \n\
         \\* The sequence of __f's values at 1..__n.\n\
         \\* @type: (Int -> a, Int) => Seq(a);\n\
         SeqOf(__f, __n) == [__i \\in 1..__n |-> __f[__i]]\n"
    };
}

/// The definitions both [`PROVED`] and [`DEFINED`] hold, as they write them.
pub const DEFINITIONS: &str = defined_folds!();

/// The text TLC and Apalache read: each fold Apalache's own.
pub const CHECKED: &str = concat!(
    "---- MODULE Iteration ----\n",
    said_of_folds!(),
    "\\* This is the text TLC and Apalache read: each fold is Apalache's own.\n",
    "LOCAL INSTANCE Apalache\n",
    "\n",
    "\\* @type: ((a, b) => a, a, Seq(b)) => a;\n",
    "FoldSeqLeft(__Op(_,_), __v, __seq) == ApaFoldSeqLeft(__Op, __v, __seq)\n",
    "\n",
    "\\* @type: ((a, Int) => a, Int, a) => a;\n",
    "FoldUpTo(__F(_,_), __N, __x) == Repeat(__F, __N, __x)\n",
    "\n",
    "\\* @type: (Int -> a, Int) => Seq(a);\n",
    "SeqOf(__f, __n) == FunAsSeq(__f, __n, __n)\n",
    "====\n",
);

/// The text tlapm reads: each fold defined by a function defined by
/// recursion over the naturals ([`DEFINITIONS`]), and the equations
/// Apalache's definitions state of its folds proved of them, with the
/// theorems of the library of TLAPS they rest on.
pub const PROVED: &str = concat!(
    "---- MODULE Iteration ----\n",
    said_of_folds!(),
    "\\* This is the text tlapm reads: each fold defined by a function defined by\n",
    "\\* recursion over the naturals, as IterationDefined.tla defines it, and the\n",
    "\\* equations Apalache's definitions state of each proved of it.\n",
    "LOCAL INSTANCE Integers\n",
    "LOCAL INSTANCE Sequences\n",
    "LOCAL INSTANCE NaturalsInduction\n",
    "LOCAL INSTANCE SequenceTheorems\n",
    "LOCAL INSTANCE TLAPS\n",
    defined_folds!(),
    "\n",
    "\\* Each function is the one its definition gives by recursion over the\n",
    "\\* naturals (NaturalsInduction.tla, NatInductiveDef).\n",
    "THEOREM SeqFoldsByRecursion ==\n",
    "    ASSUME NEW __Op(_,_), NEW __v, NEW __seq\n",
    "    PROVE  SeqFolds(__Op, __v, __seq)\n",
    "               = [__i \\in Nat |-> IF __i = 0 THEN __v\n",
    "                                  ELSE __Op(SeqFolds(__Op, __v, __seq)[__i - 1], __seq[__i])]\n",
    "<1>. DEFINE Step(__acc, __at) == __Op(__acc, __seq[__at])\n",
    "<1>1. NatInductiveDefHypothesis(SeqFolds(__Op, __v, __seq), __v, Step)\n",
    "    BY DEF SeqFolds, NatInductiveDefHypothesis\n",
    "<1>2. NatInductiveDefConclusion(SeqFolds(__Op, __v, __seq), __v, Step)\n",
    "    BY <1>1, NatInductiveDef, Isa\n",
    "<1>. QED\n",
    "    BY <1>2 DEF NatInductiveDefConclusion\n",
    "\n",
    "THEOREM UpToFoldsByRecursion ==\n",
    "    ASSUME NEW __F(_,_), NEW __x\n",
    "    PROVE  UpToFolds(__F, __x)\n",
    "               = [__i \\in Nat |-> IF __i = 0 THEN __x\n",
    "                                  ELSE __F(UpToFolds(__F, __x)[__i - 1], __i)]\n",
    "<1>1. NatInductiveDefHypothesis(UpToFolds(__F, __x), __x, __F)\n",
    "    BY DEF UpToFolds, NatInductiveDefHypothesis\n",
    "<1>2. NatInductiveDefConclusion(UpToFolds(__F, __x), __x, __F)\n",
    "    BY <1>1, NatInductiveDef, Isa\n",
    "<1>. QED\n",
    "    BY <1>2 DEF NatInductiveDefConclusion\n",
    "\n",
    "\\* A sequence with no element folds to the start.\n",
    "THEOREM FoldSeqLeftOfEmpty ==\n",
    "    ASSUME NEW __Op(_,_), NEW __v\n",
    "    PROVE  FoldSeqLeft(__Op, __v, <<>>) = __v\n",
    "<1>1. SeqFolds(__Op, __v, <<>>)\n",
    "          = [__i \\in Nat |-> IF __i = 0 THEN __v\n",
    "                             ELSE __Op(SeqFolds(__Op, __v, <<>>)[__i - 1], <<>>[__i])]\n",
    "    BY SeqFoldsByRecursion, Isa\n",
    "<1>2. Len(<<>>) = 0\n",
    "    BY EmptySeq\n",
    "<1>. QED\n",
    "    BY <1>1, <1>2 DEF FoldSeqLeft\n",
    "\n",
    "\\* A sequence with a last element folds to that element folded into the\n",
    "\\* fold of the elements before it.\n",
    "THEOREM FoldSeqLeftOfLast ==\n",
    "    ASSUME NEW __Op(_,_), NEW __v, NEW __S, NEW __seq \\in Seq(__S), __seq # <<>>\n",
    "    PROVE  FoldSeqLeft(__Op, __v, __seq)\n",
    "               = __Op(FoldSeqLeft(__Op, __v, SubSeq(__seq, 1, Len(__seq) - 1)),\n",
    "                      __seq[Len(__seq)])\n",
    "<1>. DEFINE Count == Len(__seq)\n",
    "            Before == SubSeq(__seq, 1, Count - 1)\n",
    "            Whole == SeqFolds(__Op, __v, __seq)\n",
    "            OfBefore == SeqFolds(__Op, __v, Before)\n",
    "<1>1. Count \\in Nat \\ {0}\n",
    "    BY EmptySeq\n",
    "<1>2. /\\ Len(Before) = Count - 1\n",
    "      /\\ \\A __k \\in 1 .. Count - 1 : Before[__k] = __seq[__k]\n",
    "    <2>1. \\A __k \\in 1 .. Count - 1 : __seq[__k] \\in __S\n",
    "        BY <1>1, ElementOfSeq\n",
    "    <2>2. /\\ Len(SubSeq(__seq, 1, Count - 1))\n",
    "                = IF 1 <= Count - 1 THEN (Count - 1) - 1 + 1 ELSE 0\n",
    "          /\\ \\A __k \\in 1 .. (Count - 1) - 1 + 1 :\n",
    "                SubSeq(__seq, 1, Count - 1)[__k] = __seq[1 + __k - 1]\n",
    "        BY <1>1, <2>1, SubSeqProperties\n",
    "    <2>. QED\n",
    "        BY <1>1, <2>2\n",
    "<1>3. Whole = [__i \\in Nat |-> IF __i = 0 THEN __v ELSE __Op(Whole[__i - 1], __seq[__i])]\n",
    "    BY SeqFoldsByRecursion, Isa\n",
    "<1>4. OfBefore\n",
    "          = [__i \\in Nat |-> IF __i = 0 THEN __v ELSE __Op(OfBefore[__i - 1], Before[__i])]\n",
    "    BY SeqFoldsByRecursion, Isa\n",
    "<1>5. \\A __k \\in Nat : __k <= Count - 1 => OfBefore[__k] = Whole[__k]\n",
    "    <2>. DEFINE Agree(__k) == __k <= Count - 1 => OfBefore[__k] = Whole[__k]\n",
    "    <2>1. Agree(0)\n",
    "        BY <1>3, <1>4\n",
    "    <2>2. ASSUME NEW __k \\in Nat, Agree(__k)\n",
    "          PROVE  Agree(__k + 1)\n",
    "        <3>. SUFFICES ASSUME __k + 1 <= Count - 1\n",
    "                      PROVE  OfBefore[__k + 1] = Whole[__k + 1]\n",
    "            OBVIOUS\n",
    "        <3>1. OfBefore[__k] = Whole[__k]\n",
    "            BY <2>2\n",
    "        <3>2. Before[__k + 1] = __seq[__k + 1]\n",
    "            BY <1>1, <1>2\n",
    "        <3>. QED\n",
    "            BY <1>3, <1>4, <3>1, <3>2\n",
    "    <2>. HIDE DEF Agree\n",
    "    <2>3. \\A __k \\in Nat : Agree(__k)\n",
    "        BY <2>1, <2>2, NatInduction, IsaM(\"blast\")\n",
    "    <2>. QED\n",
    "        BY <2>3 DEF Agree\n",
    "<1>6. FoldSeqLeft(__Op, __v, Before) = OfBefore[Count - 1]\n",
    "    BY <1>2 DEF FoldSeqLeft\n",
    "<1>7. FoldSeqLeft(__Op, __v, __seq) = Whole[Count]\n",
    "    BY DEF FoldSeqLeft\n",
    "<1>8. Whole[Count] = __Op(Whole[Count - 1], __seq[Count])\n",
    "    BY <1>1, <1>3\n",
    "<1>9. OfBefore[Count - 1] = Whole[Count - 1]\n",
    "    BY <1>1, <1>5\n",
    "<1>. QED\n",
    "    BY <1>6, <1>7, <1>8, <1>9\n",
    "\n",
    "\\* No count leaves the start.\n",
    "THEOREM FoldUpToOfNone ==\n",
    "    ASSUME NEW __F(_,_), NEW __N \\in Int, NEW __x, __N <= 0\n",
    "    PROVE  FoldUpTo(__F, __N, __x) = __x\n",
    "    BY DEF FoldUpTo\n",
    "\n",
    "\\* A count applies the operator, at it, to the fold up to the count below.\n",
    "THEOREM FoldUpToOfLast ==\n",
    "    ASSUME NEW __F(_,_), NEW __N \\in Int, NEW __x, __N > 0\n",
    "    PROVE  FoldUpTo(__F, __N, __x) = __F(FoldUpTo(__F, __N - 1, __x), __N)\n",
    "<1>. DEFINE Applied == UpToFolds(__F, __x)\n",
    "<1>1. Applied = [__i \\in Nat |-> IF __i = 0 THEN __x ELSE __F(Applied[__i - 1], __i)]\n",
    "    BY UpToFoldsByRecursion, Isa\n",
    "<1>2. FoldUpTo(__F, __N - 1, __x) = Applied[__N - 1]\n",
    "    BY <1>1 DEF FoldUpTo\n",
    "<1>. QED\n",
    "    BY <1>1, <1>2 DEF FoldUpTo\n",
    "====\n",
);

/// The definitions of [`PROVED`] as a module of their own, which a checker
/// reads: docs/formal/IterationLaws.tla holds its folds to [`CHECKED`]'s.
pub const DEFINED: &str = concat!(
    "---- MODULE IterationDefined ----\n",
    said_of_folds!(),
    "\\* This is the definition of each fold of the text tlapm reads, which\n",
    "\\* IterationLaws.tla holds to the text TLC and Apalache read.\n",
    "LOCAL INSTANCE Integers\n",
    "LOCAL INSTANCE Sequences\n",
    defined_folds!(),
    "====\n",
);

/// The names of the theorems [`PROVED`] proves: the function of each fold
/// is the one its recursion defines, and each fold meets the equations
/// Apalache's definition of it states.
pub const EQUATIONS: [&str; 6] = [
    "SeqFoldsByRecursion",
    "UpToFoldsByRecursion",
    "FoldSeqLeftOfEmpty",
    "FoldSeqLeftOfLast",
    "FoldUpToOfNone",
    "FoldUpToOfLast",
];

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::models::extends_apalache;
    use crate::formal::tla_lex::{self, Token};

    /// Whether `text` declares an operator `RECURSIVE`, its comments left
    /// out.
    fn declares_recursion(text: &str) -> bool {
        tla_lex::lex(text)
            .iter()
            .any(|lexeme| matches!(&lexeme.token, Token::Word(word) if word == "RECURSIVE"))
    }

    /// Every text is a module of the two folds, by three arguments each, and
    /// of `SeqOf`, by two; only the checkers' reads a module of Apalache's,
    /// and none declares an operator `RECURSIVE`, which Apalache refuses and
    /// the pinned tlapm cannot read. Turns red if a text drops an operator or
    /// gives it another name, the prover's or the defined one reads Apalache,
    /// or any recursion is written as an operator again.
    #[test]
    fn every_text_defines_the_two_folds_and_only_the_checkers_reads_apalache() {
        for (text, name) in [
            (CHECKED, MODULE),
            (PROVED, MODULE),
            (DEFINED, DEFINED_MODULE),
        ] {
            let read = tla_lex::read(text);
            assert_eq!(read.name.as_deref(), Some(name), "{text}");
            for (operator, arity) in [("FoldSeqLeft", 3), ("FoldUpTo", 3), ("SeqOf", 2)] {
                assert_eq!(
                    read.definitions.get(operator).map(|defined| defined.arity),
                    Some(arity),
                    "{operator} in {text}"
                );
            }
            assert!(read.extends.is_empty(), "{text}");
            assert!(!declares_recursion(text), "{text}");
        }
        let checked = tla_lex::read(CHECKED);
        let defined: Vec<&str> = checked.definitions.keys().map(String::as_str).collect();
        assert_eq!(defined, ["FoldSeqLeft", "FoldUpTo", "SeqOf"]);
        assert!(extends_apalache(CHECKED));
        assert_eq!(tla_lex::read(CHECKED).instances, ["Apalache"]);
        assert!(!extends_apalache(PROVED));
        assert_eq!(
            tla_lex::read(PROVED).instances,
            [
                "Integers",
                "Sequences",
                "NaturalsInduction",
                "SequenceTheorems",
                "TLAPS"
            ]
        );
        assert!(!extends_apalache(DEFINED));
        assert_eq!(tla_lex::read(DEFINED).instances, ["Integers", "Sequences"]);
        assert_eq!(text(Reader::Checker), CHECKED);
        assert_eq!(text(Reader::Prover), PROVED);
    }

    /// The folds a checker holds to Apalache's are the ones tlapm reads, and
    /// only tlapm's text states the equations. Turns red if the two texts stop
    /// carrying one text of the definitions, a theorem is dropped or renamed,
    /// or the module a checker reads states one, which TLC would have to read
    /// the library of TLAPS for.
    #[test]
    fn the_folds_a_checker_holds_to_apalaches_are_the_ones_tlapm_reads() {
        assert!(PROVED.contains(DEFINITIONS), "{PROVED}");
        assert!(DEFINED.contains(DEFINITIONS), "{DEFINED}");
        assert!(!CHECKED.contains(DEFINITIONS), "{CHECKED}");
        let proved = tla_lex::read(PROVED);
        let facts: Vec<&str> = proved.facts.iter().map(String::as_str).collect();
        let mut equations = EQUATIONS.to_vec();
        equations.sort_unstable();
        assert_eq!(facts, equations);
        assert!(tla_lex::read(DEFINED).facts.is_empty());
        assert!(tla_lex::read(CHECKED).facts.is_empty());
    }
}
