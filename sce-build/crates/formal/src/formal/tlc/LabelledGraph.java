// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The judge's writer of the state graph a run of TLC explores, where what the
// judge reads of each state is whether each predicate the module carries holds
// there (docs/adr/0115, D15, "Written by the judge's writer"). TLC loads it by
// its option `-dump class,sce.formal.LabelledGraph`, the extension point by
// which TLC hands every state and every step of its search to a writer of the
// caller's (tlc2.TLC#handleParameters: a class on the class path that
// implements tlc2.util.IStateWriter, made by a constructor of no argument). The
// judge compiles it in each run's directory by the pinned JDK's javac against
// the pinned TLC (sce-build/crates/formal/src/formal/tlc.rs, `compile_writer`).
//
// TLC calls the writer where it calls tlc2.util.DotStateWriter, its writer of
// the graph in GraphViz's form, and this one writes what that one writes, one
// record for each of its lines: a state the run starts in, a step, and the
// state a step reaches where TLC has not seen it before, every step but a
// stuttering one, which TLC hands over only to show a graph of its liveness
// checking and the dot writer does not write either. Where the dot writer
// prints the whole state twice, its label and its tooltip, each pretty-printed
// value by value, this writes the state's fingerprint and one bit for each
// label, read off the state's values; the dot writer does it all holding its
// lock, and this computes what it writes before it takes the lock, which it
// holds only to append the record's bytes.
//
// The graph is binary and big-endian (java.io.DataOutputStream): the header,
// MAGIC and the count of labels as two 32-bit integers, then records, each a
// byte that names it, STATE (the fingerprint as a 64-bit integer, then the
// labels, label k the bit k % 8 of byte k / 8, as many bytes as the count
// needs) or STEP (the fingerprints of the state it leaves and of the state it
// reaches). sce-build/crates/formal/src/formal/tlc.rs reads it (`LabelledGraph` there),
// and a test there holds these numbers to its own.
package sce.formal;

import java.io.BufferedOutputStream;
import java.io.DataOutputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.UncheckedIOException;

import tla2sany.semantic.SemanticNode;
import tlc2.tool.Action;
import tlc2.tool.TLCState;
import tlc2.util.BitVector;
import tlc2.util.IStateWriter;
import tlc2.value.IBoolValue;
import tlc2.value.IValue;
import util.UniqueString;

public final class LabelledGraph implements IStateWriter {

    /** The first four bytes of the graph: "SCEG". */
    static final int MAGIC = 0x53434547;
    /** The byte that opens the record of a state. */
    static final byte STATE = 1;
    /** The byte that opens the record of a step. */
    static final byte STEP = 2;
    /** The system property that names the file the graph is written into. */
    static final String FILE_PROPERTY = "sce.formal.graph";
    /** The system property that names the labels, comma-separated, in order. */
    static final String LABELS_PROPERTY = "sce.formal.labels";
    /** What the stream holds before it writes into the file. */
    private static final int BUFFER = 1 << 16;

    private final String file;
    private final UniqueString[] labels;
    private final DataOutputStream out;

    /**
     * The writer of the graph into the file FILE_PROPERTY names, labelling each
     * state by the variables LABELS_PROPERTY names, each a variable of the
     * specification whose value is a Boolean in every state. TLC makes it while
     * it reads its options; the names are interned as SANY interns the
     * variables it reads, so each is the variable whose place in a state the
     * specification gives it.
     */
    public LabelledGraph() throws IOException {
        this.file = required(FILE_PROPERTY);
        final String named = required(LABELS_PROPERTY);
        final String[] names = named.isEmpty() ? new String[0] : named.split(",", -1);
        this.labels = new UniqueString[names.length];
        for (int k = 0; k < names.length; k++) {
            this.labels[k] = UniqueString.uniqueStringOf(names[k]);
        }
        this.out = new DataOutputStream(new BufferedOutputStream(new FileOutputStream(this.file), BUFFER));
        this.out.writeInt(MAGIC);
        this.out.writeInt(this.labels.length);
    }

    private static String required(final String property) {
        final String value = System.getProperty(property);
        if (value == null) {
            throw new IllegalStateException("the system property " + property + " is not given");
        }
        return value;
    }

    /** The labels of `state`: bit k of byte k / 8 holds whether label k holds. */
    private byte[] labelsOf(final TLCState state) {
        final byte[] held = new byte[(this.labels.length + 7) / 8];
        for (int k = 0; k < this.labels.length; k++) {
            final IValue value = state.lookup(this.labels[k]);
            if (!(value instanceof IBoolValue)) {
                throw new IllegalStateException(
                        "the label " + this.labels[k] + " of a state is no Boolean: " + value);
            }
            if (((IBoolValue) value).getVal()) {
                held[k / 8] |= (byte) (1 << (k % 8));
            }
        }
        return held;
    }

    /** A state the run starts in, written once. */
    @Override
    public void writeState(final TLCState state) {
        final long fingerprint = state.fingerPrint();
        final byte[] held = labelsOf(state);
        synchronized (this) {
            try {
                this.out.writeByte(STATE);
                this.out.writeLong(fingerprint);
                this.out.write(held);
            } catch (final IOException e) {
                throw new UncheckedIOException(e);
            }
        }
    }

    /**
     * The step from `state` to `successor`, and the successor's state where
     * TLC has not seen it before: each state is written once, by the one worker
     * whose fingerprint TLC found new. A stuttering step is not written.
     */
    private void step(final TLCState state, final TLCState successor, final short stateFlags,
            final Visualization visualization) {
        if (visualization == Visualization.STUTTERING) {
            return;
        }
        final long from = state.fingerPrint();
        final long to = successor.fingerPrint();
        final byte[] held = isSet(stateFlags, IStateWriter.IsSeen) ? null : labelsOf(successor);
        synchronized (this) {
            try {
                this.out.writeByte(STEP);
                this.out.writeLong(from);
                this.out.writeLong(to);
                if (held != null) {
                    this.out.writeByte(STATE);
                    this.out.writeLong(to);
                    this.out.write(held);
                }
            } catch (final IOException e) {
                throw new UncheckedIOException(e);
            }
        }
    }

    @Override
    public void writeState(final TLCState state, final TLCState successor, final short stateFlags) {
        step(state, successor, stateFlags, Visualization.DEFAULT);
    }

    @Override
    public void writeState(final TLCState state, final TLCState successor, final short stateFlags,
            final Action action) {
        step(state, successor, stateFlags, Visualization.DEFAULT);
    }

    @Override
    public void writeState(final TLCState state, final TLCState successor, final short stateFlags,
            final Action action, final SemanticNode pred) {
        step(state, successor, stateFlags, Visualization.DEFAULT);
    }

    @Override
    public void writeState(final TLCState state, final TLCState successor, final short stateFlags,
            final Visualization visualization) {
        step(state, successor, stateFlags, visualization);
    }

    @Override
    public void writeState(final TLCState state, final TLCState successor, final BitVector actionChecks,
            final int from, final int length, final short stateFlags) {
        step(state, successor, stateFlags, Visualization.DEFAULT);
    }

    @Override
    public void writeState(final TLCState state, final TLCState successor, final BitVector actionChecks,
            final int from, final int length, final short stateFlags, final Visualization visualization) {
        step(state, successor, stateFlags, visualization);
    }

    /**
     * The graph's end: what the stream holds is written and the file closed. A
     * graph that cannot be written whole fails the run, so no run that holds
     * leaves a graph that lost a record.
     */
    @Override
    public synchronized void close() {
        try {
            this.out.close();
        } catch (final IOException e) {
            throw new UncheckedIOException(e);
        }
    }

    @Override
    public String getDumpFileName() {
        return this.file;
    }

    @Override
    public boolean isNoop() {
        return false;
    }

    /** Not TLC's dot writer, so TLC writes no graph of its liveness checking beside it. */
    @Override
    public boolean isDot() {
        return false;
    }

    /** No state a constraint excludes is written, as the dot writer writes none unless asked. */
    @Override
    public boolean isConstrained() {
        return false;
    }

    /** TLC asks for a snapshot of the dot writer's graph alone. */
    @Override
    public void snapshot() throws IOException {
    }
}
