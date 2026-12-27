// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A table too large for one transaction, written in pieces (docs/adr/0249, D10; its protocol is
//! docs/formal/StagedRows.tla).
//!
//! A write of a session is one transaction, and every other save of the store waits for it, at most
//! five seconds. So a write moves at most as many rows as a transaction may hold the store with
//! ([`IN_ONE_WRITE`]). A machine gives a table that moved more than that whole
//! ([`MovedRoom`]), as it gives one its store holds no row of, and a whole table there is no room
//! for is **staged** before the checkpoint is written: a piece ([`PIECE`]) to a transaction of its
//! own, between which the saves of the others have their turns, under a number no session names
//! ([`SessionStore::stage`]). The write of the checkpoint names the number.
//!
//! * The session is held from its save to the write that names its rows, so what is written is one
//!   state of it, and its inbox waits meanwhile.
//! * Its lease is renewed between the pieces when it is due, whoever else renews it. A run whose
//!   lease was lost puts no further piece and names none.
//! * A staging that ends before it is named, by a store that is away, a lease that was lost, the
//!   deadline of a stop or the end of the process, leaves the session as it was. Its rows are
//!   nobody's, and are let go of with those a table had before ([`Pool::let_rows_go`]). The next
//!   save stages the table from its beginning.
//!
//! [`SessionStore::stage`]: sce_rust_session_store::SessionStore::stage

use alloc::string::ToString;
use alloc::vec::Vec;

use sce_rust_runtime::saved_state::MovedRoom;
use sce_rust_session_store::tables::{IN_ONE_WRITE, PIECE};
use sce_rust_session_store::{Extent, Stage, Staged, TableRow};

use super::{fence_of, hold, try_hold, Checkpointed, Pool, SessionFactory, Slot};
use crate::commit::HeldTable;
use crate::endpoint::{Environment, Transport};

/// Why a session was not saved whose stop had no time left for it.
pub(super) const OUT_OF_TIME: &str = "the deadline of the stop passed";

/// How much of the rows of tables a pool writes at once.
#[derive(Debug, Clone, Copy)]
pub(super) struct Extents {
    /// What the write of a checkpoint moves at most.
    pub(super) in_one_write: Extent,
    /// What a piece of a table that is staged holds at most.
    pub(super) piece: Extent,
}

impl Extents {
    /// Those of a store its saves share, by the measure they are taken from.
    pub(super) const SHARED: Self = Self {
        in_one_write: IN_ONE_WRITE,
        piece: PIECE,
    };

    /// The room a machine's save has for what moved.
    pub(super) fn room(&self) -> MovedRoom {
        MovedRoom {
            rows: self.in_one_write.rows,
            bytes: self.in_one_write.bytes,
        }
    }
}

impl<F, T, E> Pool<F, T, E>
where
    F: SessionFactory<T, E>,
    T: Transport + 'static,
    E: Environment + Clone + 'static,
{
    /// `moved`, what the write of a checkpoint of `slot`'s session does to its tables, under the
    /// lease of `fence`: each table it gives whole that one transaction has no room for beside the
    /// others is staged, and is named by the write. Or what became of the checkpoint, when one could
    /// not be staged; `in_time` is asked before every piece.
    pub(super) fn stage_tables(
        &self,
        slot: &Slot<F::Machine, T, E>,
        fence: u64,
        moved: Vec<HeldTable>,
        in_time: &dyn Fn() -> bool,
    ) -> Result<Vec<HeldTable>, Checkpointed> {
        // What moved in the others is in the write whatever the whole tables are.
        let others = moved
            .iter()
            .filter(|table| table.whole().is_none())
            .map(HeldTable::extent)
            .fold(Extent::NONE, Extent::with);
        let mut room = self
            .extents
            .in_one_write
            .less(others)
            .unwrap_or(Extent::NONE);
        let mut given = Vec::with_capacity(moved.len());
        for table in moved {
            let within = match table.whole() {
                None => true,
                Some(rows) => match room.less(Extent::of(rows)) {
                    Some(less) => {
                        room = less;
                        true
                    }
                    None => false,
                },
            };
            given.push(if within {
                table
            } else {
                self.stage_table(slot, fence, table, in_time)?
            });
        }
        Ok(given)
    }

    /// `table`, which is given whole, staged, and named by the write of the checkpoint. Its rows are
    /// put in the store in the order that is the least work to it: the order they are in is that of
    /// the machine's map, by which a store writes most of what it finds them by again with each piece.
    fn stage_table(
        &self,
        slot: &Slot<F::Machine, T, E>,
        fence: u64,
        mut table: HeldTable,
        in_time: &dyn Fn() -> bool,
    ) -> Result<HeldTable, Checkpointed> {
        table.arrange(|name, rows| self.store.arrange(&slot.key, name, rows));
        let rows = table.whole().unwrap_or(&[]);
        Ok(
            match self.stage_rows(slot, fence, table.name(), rows, in_time)? {
                Some(staged) => table.staged(staged),
                None => table,
            },
        )
    }

    /// Stage `rows`, every row of the table `table`, a piece at a time: what the store said of the
    /// last. `None` for a table with no row, which has no piece.
    fn stage_rows(
        &self,
        slot: &Slot<F::Machine, T, E>,
        fence: u64,
        table: &str,
        rows: &[TableRow],
        in_time: &dyn Fn() -> bool,
    ) -> Result<Option<Staged>, Checkpointed> {
        let mut staged: Option<Staged> = None;
        for piece in self.extents.piece.pieces(rows) {
            if !in_time() {
                return Err(Checkpointed::Away(OUT_OF_TIME.to_string()));
            }
            self.keep_lease(slot, fence)?;
            let (number, bound) = match &staged {
                Some(before) => (Some(before.number), before.bound.as_slice()),
                None => (None, &[][..]),
            };
            let stage = Stage {
                fence,
                table,
                number,
                rows: piece,
                bound,
            };
            staged = match self.store.stage(&slot.key, &stage) {
                Ok(staged) => Some(staged),
                Err(error) => return Err(self.not_kept(slot, error)),
            };
        }
        Ok(staged)
    }

    /// Renew the lease of `slot`'s key, held by `fence`, when it is due and no pass over the leases
    /// is going on, which renews it itself; refused once it is not held.
    fn keep_lease(&self, slot: &Slot<F::Machine, T, E>, fence: u64) -> Result<(), Checkpointed> {
        let due = hold(&slot.lease).renewal_due(self.wall_now(), self.config.renew_every_ms);
        if due == Some(fence) {
            if let Some(_pass) = try_hold(&self.renewing) {
                self.renew_together(&[(fence, slot)])
                    .map_err(Checkpointed::Away)?;
            }
        }
        if fence_of(slot) == Some(fence) {
            Ok(())
        } else {
            Err(Checkpointed::Lost(
                "its lease is no longer held".to_string(),
            ))
        }
    }

    /// Let go of rows no session of the store names, one piece of them: those of a table a write
    /// replaced or removed, and those of a staging that was given up. Whether there are more; the
    /// host calls this on its own schedule until there are none, and again now and then. Until they
    /// are let go of, the store's file holds them beside the rows that took their place.
    pub fn let_rows_go(&self) -> bool {
        match self.store.let_go(self.wall_now(), self.extents.piece.rows) {
            Ok(more) => more,
            Err(failure) => {
                self.away(None, failure);
                false
            }
        }
    }
}
