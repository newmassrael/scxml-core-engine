// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! How many times each out-of-line body of a read ran, counted in this crate's
//! own tests and compiled in no other build.
//!
//! A count of calls and of asks, not of instructions: it says which bodies a
//! decode enters and how often, so a test holds a representative decode to the
//! calls its shape should make (a ZInt of one or two bytes answered with no
//! call of an out-of-line read, an entry whose identity no codec reads the body
//! of judged with no call of the body step). What each call costs is the
//! measurement of an image, which this does not replace.

extern crate std;

use core::cell::Cell;

/// A body of a read whose calls a test counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Body {
    /// The cursor's out-of-line decode of a ZInt, `SceCursor::read_vle_long`.
    CursorZint,
    /// The frame reader's out-of-line read of a ZInt it does not answer
    /// before the decode, `SceReader::read_vle_long`.
    ReaderZint,
    /// `ChainAdmit::admit_judged`, the judgement of an entry.
    AdmitJudged,
    /// `judge_entry_body`, the body step of a hook that shows no body.
    EntryJudged,
    /// `read_entry_body`, the body step of a hook that shows a body.
    EntryRead,
    /// `SceReader::since`, the bytes an entry occupies.
    Since,
    /// `close_by_rule`, the judgement of how a chain ended.
    ChainClosed,
    /// The one comparison `ChainAdmit::rank_held` reads a rank by, of a chain
    /// that states one identity.
    SoleCompared,
    /// `ChainAdmit::rank_counted`, the rank of an entry read out of line.
    RankCounted,
    /// The cursor's read of a ZInt every field it reads calls in the fast
    /// form, `SceCursor::read_vle_shared`.
    CursorZintShared,
    /// The frame reader's read of a ZInt every field no hot body holds calls
    /// in the fast form, `SceReader::read_vle_shared`.
    ReaderZintShared,
}

/// How many bodies [`Body`] names.
const BODIES: usize = 11;

std::thread_local! {
    /// The calls of each body on this thread since the last [`take`]: each
    /// test runs on a thread of its own, so no test reads another's.
    static CALLS: Cell<[u32; BODIES]> = const { Cell::new([0; BODIES]) };
}

/// Count one call of `body`.
pub(crate) fn note(body: Body) {
    CALLS.with(|calls| {
        let mut counted = calls.get();
        counted[body as usize] += 1;
        calls.set(counted);
    });
}

/// The calls counted on this thread since the last take, each set back to
/// zero.
pub(crate) fn take() -> Calls {
    Calls(CALLS.with(|calls| calls.replace([0; BODIES])))
}

/// The calls of each body a [`take`] answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Calls([u32; BODIES]);

impl Calls {
    /// How many times `body` ran.
    pub(crate) fn of(self, body: Body) -> u32 {
        self.0[body as usize]
    }
}
