// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The folds of the semantics as TLC evaluates them: Apalache's ApaFoldSeqLeft
// and Repeat, which the module Iteration folds through in the text TLC reads
// (sce-build/crates/formal/src/formal/iteration.rs, CHECKED), each a loop over the elements
// or the counts it folds. Apalache.tla defines both as RECURSIVE operators,
// which TLC evaluates by their definitions on the Java stack: a level of the
// recursion for each element or count, each as deep as the step it applies,
// and ApaFoldSeqLeft copying the rest of its sequence (Tail) at every level.
// A fold of a few thousand passes spent the stack TLC's threads are given
// (sce-build/crates/formal/src/formal/tlc.rs, THREAD_STACK_MB), and a fold of a protocol's
// 262140 bytes would cost the square of that count in copies. Here each fold
// applies its step once for each element or count, in order, each step given
// the value of the folds before it, so a fold's depth is its step's and its
// cost its count of steps. Apalache never reads this class: it unrolls its
// own folds by their names.
//
// TLC loads it as the index of its overrides of operators written in TLA+
// (tlc2.tool.impl.SpecProcessor, the system property
// tlc2.overrides.TLCOverrides naming this class), and replaces the definition
// of each operator a method annotated TLAPlusOperator names, of the module it
// names, by that method, which it calls with the values of the arguments. The
// judge compiles it in each run's directory that reads Apalache's modules, by
// the pinned JDK's javac against the pinned TLC (sce-build/crates/formal/src/formal/tlc.rs,
// `compile_classes`). docs/formal/IterationLaws.tla holds these folds, the
// ones TLC reads, to the folds tlapm reads, each defined by a function defined
// by recursion over the naturals, on every input of a bounded domain.
package sce.formal;

import tlc2.output.EC;
import tlc2.overrides.ITLCOverrides;
import tlc2.overrides.TLAPlusOperator;
import tlc2.tool.EvalControl;
import tlc2.tool.EvalException;
import tlc2.value.Values;
import tlc2.value.impl.IntValue;
import tlc2.value.impl.OpValue;
import tlc2.value.impl.TupleValue;
import tlc2.value.impl.Value;

public final class Folds implements ITLCOverrides {

    /** The module whose folds this class evaluates. */
    static final String MODULE = "Apalache";

    /** The classes whose methods override operators: this one. */
    @SuppressWarnings("rawtypes")
    @Override
    public Class[] get() {
        return new Class[] { Folds.class };
    }

    /**
     * ApaFoldSeqLeft(op, start, seq): start with op applied to each element of
     * seq in turn, from the first, each time to the value the elements before
     * it folded to, as Apalache.tla defines it.
     */
    @TLAPlusOperator(identifier = "ApaFoldSeqLeft", module = MODULE, warn = false)
    public static Value foldSeqLeft(final OpValue op, final Value start, final Value seq) {
        final Value tuple = seq.toTuple();
        if (!(tuple instanceof TupleValue)) {
            throw new EvalException(EC.TLC_MODULE_ARGUMENT_ERROR,
                    new String[] { "third", "ApaFoldSeqLeft", "sequence", Values.ppr(seq.toString()) });
        }
        Value folded = start;
        for (final Value element : ((TupleValue) tuple).elems) {
            folded = op.eval(new Value[] { folded, element }, EvalControl.Clear);
        }
        return folded;
    }

    /**
     * Repeat(op, count, start): start with op applied to each of 1..count in
     * turn, each time to the value the counts before it folded to, and start
     * itself where count is 0 or less, as Apalache.tla defines it.
     */
    @TLAPlusOperator(identifier = "Repeat", module = MODULE, warn = false)
    public static Value repeat(final OpValue op, final Value count, final Value start) {
        if (!(count instanceof IntValue)) {
            throw new EvalException(EC.TLC_MODULE_ARGUMENT_ERROR,
                    new String[] { "second", "Repeat", "integer", Values.ppr(count.toString()) });
        }
        final int passes = ((IntValue) count).val;
        Value folded = start;
        for (int pass = 1; pass <= passes; pass++) {
            folded = op.eval(new Value[] { folded, IntValue.gen(pass) }, EvalControl.Clear);
        }
        return folded;
    }
}
