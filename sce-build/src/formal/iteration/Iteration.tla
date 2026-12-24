---- MODULE Iteration ----
\* The folds the semantics computes with (docs/adr/0179, "Amended
\* 2026-12-06: the proof side reads core TLA+"): FoldSeqLeft folds a
\* sequence from the left, and FoldUpTo applies an operator to each of
\* 1..n in turn; SeqOf is the sequence of a function's values at 1..n.
\* The judge writes this module, in one text for TLC and Apalache and
\* one for tlapm, of the same three operators.
\* This is the text TLC and Apalache read: each fold is Apalache's own.
LOCAL INSTANCE Apalache

\* @type: ((a, b) => a, a, Seq(b)) => a;
FoldSeqLeft(__Op(_,_), __v, __seq) == ApaFoldSeqLeft(__Op, __v, __seq)

\* @type: ((a, Int) => a, Int, a) => a;
FoldUpTo(__F(_,_), __N, __x) == Repeat(__F, __N, __x)

\* @type: (Int -> a, Int) => Seq(a);
SeqOf(__f, __n) == FunAsSeq(__f, __n, __n)
====
