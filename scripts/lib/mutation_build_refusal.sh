# SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
# SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
#
# Read a refused build's own output and say what refused it.
#
# `scripts/mutate` reports a mutation the compiler rejected as INCONCLUSIVE
# and, until this file existed, said no more than "mutated tree does not
# compile". The author's next question is always the same one — rejected for
# what — and the answer had to be obtained by re-applying the case by hand and
# re-running the build, because the harness sent the build that already knew
# to `/dev/null`.
#
# Measured 2026-08-24 on the three INCONCLUSIVE cases of
# `undecodable_payload_is_reported.cases`: all three were rejected for a reason
# the compiler had printed and this harness had discarded, and each of the
# three was a DIFFERENT reason. Recovering them cost a hand-written script that
# reproduced work the round had already done.
#
# Sourced rather than inlined for the reason `mutation_failures.sh` is: this
# reads a format somebody else owns, so it is the part most likely to drift,
# and it can be exercised against captured output without a mutation round.
#
# Reads stdin and writes the excerpt, at most one diagnostic's worth.

# How many lines of the refusal to quote under a verdict.
#
# A verdict block is two lines today, and a full rustc diagnostic with its
# `help:` and source excerpt runs past ten. Six is the span that carries the
# error line plus the note that usually names the fix, without turning a round
# over eight cases into a wall of compiler output.
MUTATION_BUILD_REFUSAL_LINES="${MUTATION_BUILD_REFUSAL_LINES:-6}"

# The lines of a refused build that name the refusal.
#
# `tail` is the wrong end of the log. A cargo build that fails ends with
# "could not compile `x` (lib) due to 1 previous error", which repeats what the
# verdict already said and names no file, no line and no rule. The line that
# answers the question is the FIRST one the compiler wrote, so the excerpt
# starts there.
#
# One shape a compiler, because each writes its own: rustc `error: ` and
# `error[E0433]: ` at the start of a line, a C, C++ or Swift compiler
# `path:line:col: error:` in the middle of one (`fatal error:` where it stops
# there), Kotlin `e: file:///path:line:col`, and Go `path.go:line:col: ` with no
# word for it. Matching them in one pass is what keeps the runners on a single
# parser rather than one each that drift apart.
#
# A log with no diagnostic at all falls back to its tail, because a build can
# also fail for a reason that is not a diagnostic — a missing toolchain, a full
# disk, a linker that ran out of memory — and those print at the end. Falling
# back is deliberate: an excerpt that is empty whenever the parser does not
# recognise the failure would be indistinguishable from the silence this file
# exists to end.
mutation_build_refusal() {
    awk -v limit="$MUTATION_BUILD_REFUSAL_LINES" '
        { line[NR] = $0 }
        !seen && ($0 ~ /^error(\[|:)/ || $0 ~ /: (fatal )?error(\[|:)/ ||
                  $0 ~ /^e: / || $0 ~ /\.go:[0-9]+:[0-9]+: /) { seen = NR }
        END {
            if (seen) { first = seen; last = seen + limit - 1 }
            else      { first = NR - limit + 1; last = NR }
            if (first < 1) first = 1
            if (last > NR) last = NR
            for (i = first; i <= last; i++) print line[i]
        }
    '
}

# The signal from outside that ended a compile of a build, as `signal 9 (KILL)`,
# or nothing where none did.
#
# A machine that runs out of memory kills the largest process it has, and a
# build that compiles two large crates at once is where that is a compiler. What
# is left in the log then is a crate that "could not compile" and no diagnostic,
# which a round read as a mutant the compiler refuses. Nine verdicts said so
# between 2026-12-16 and 2026-12-27, all of crates that need 5 to 10 GB, on
# runners of 16 GB; and 17 jobs ended before their first case, because the same
# thing in the build that names the tests was "build failed while resolving test
# executables".
#
# Only the two signals that are sent, 9 and 15. A compiler that aborts or reads
# where it may not does so for what it compiled, and that is a refusal like
# another.
#
# Each program that waited for the compiler says it in its own words: cargo of a
# process, rustc of its linker, gcc of its passes and its linker, clang of its
# own, and sccache, which prints a line and hands on another status (254 or 2),
# so that cargo's own line names no signal. A line that quotes a source is none
# of theirs.
mutation_build_killed() {
    awk '
        /^ *[0-9]* +\|/ { next }
        /(killed by|terminated by|terminated with|due to) signal (9|15)([^0-9]|$)/ ||
        /signal: (9|15)([^0-9]|$)/ {
            number = ($0 ~ /signal:? 9([^0-9]|$)/) ? 9 : 15
            exit
        }
        /Killed signal terminated program/ || /unable to execute command: Killed/ {
            number = 9
            exit
        }
        END { if (number) printf "signal %d (%s)\n", number, number == 9 ? "KILL" : "TERM" }
    '
}
