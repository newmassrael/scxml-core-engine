// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The algorithms whose bodies were rewritten to cost less, each held to the
//! body before it on random inputs: the earlier body is written here as it
//! was, over the same records, and the generated algorithm must answer what it
//! answered, element for element.
//!
//! * `sheet_settle` (sce:std/merge): the earlier body walked `cells` for each
//!   operand of each cell on every pass, and the rows, the columns and the
//!   trail for each cell of a sum, about 1.4e12 ticks at its bounds; the body
//!   now finds the order the cells are worked out in first, with the cells
//!   each one reads as a set of bits, and works them out after, quadratic in
//!   the cells.
//! * `event_agenda` (the to-do list's fixtures): the earlier body walked
//!   `values` for the day of each occurrence it showed, inside the scan of
//!   40000 periods of 366 days, about 5.0e11 ticks at its bounds; the body now
//!   gathers the days left out once, in the order of the days, and halves
//!   that list for each occurrence.

mod common;

use common::event_agenda::event_agenda;
use common::event_later::event_later;
use common::event_occurrence::EventOccurrencePayload as Occurrence;
use common::event_schedule::EventSchedulePayload as Schedule;
use common::event_selects::event_selects;
use common::lww_cell::LwwCellPayload as Cell;
use common::mv_value::MvValuePayload;
use common::rga_gone::RgaGonePayload as Gone;
use common::rga_node::RgaNodePayload as Node;
use common::sheet_settle::sheet_settle;
use sce_forge_runtime::portable::{BoundedList, Heap, SceString};
use sce_rust_world::Rng;

/// Whether a draw of `rng` falls in `percent` of a hundred.
fn chance(rng: &mut Rng, percent: u64) -> bool {
    rng.below(100) < percent
}

/// What `sheet_settle` answers for the sheet.
fn trail_of(
    cells: &[Cell],
    rows: &[Node],
    gone: &[Gone],
    cols: &[Node],
    gone_cols: &[Gone],
) -> Vec<i64> {
    let mut trail: BoundedList<i64, 768, Heap> = BoundedList::new();
    let settled = sheet_settle(cells, rows, gone, cols, gone_cols, &mut trail).is_ok();
    assert!(settled, "a sheet of at most 256 cells settles");
    trail.as_slice().to_vec()
}

/// The arithmetic of `sheet_apply`: the value of `op` over `a` and `b`, and
/// its fault, 0 for none.
fn apply(op: u8, a: i64, b: i64) -> (i64, i64) {
    let exact = |value: Option<i64>| value.map_or((0, 3), |v| (v, 0));
    match op {
        2 => exact(a.checked_add(b)),
        3 => exact(a.checked_sub(b)),
        4 => exact(a.checked_mul(b)),
        5 if b == 0 => (0, 2),
        5 => exact(a.checked_div(b)),
        _ => (0, 5),
    }
}

/// The place of `key` in `order`, counted from 1: the last mark that names it,
/// 0 where none does.
fn place_in(order: &[Node], key: u64) -> i64 {
    let mut place = 0;
    for (spin, mark) in order.iter().enumerate() {
        if mark.key == key {
            place = spin as i64 + 1;
        }
    }
    place
}

/// The value and the fault of the cell at index `at` on `trail`, if the trail
/// holds it.
fn on_trail(trail: &[i64], at: i64) -> Option<(i64, i64)> {
    trail
        .chunks(3)
        .find(|entry| entry[0] == at)
        .map(|entry| (entry[1], entry[2]))
}

/// The trail as the body before this one worked it out, written here as it
/// was: pass after pass over `cells`, and for each cell not on the trail yet,
/// a walk of `cells` for the cell at each place an operand names and a walk of
/// the trail for what it shows, or for a sum a walk of `cells` that finds each
/// cell's row and column by a walk of the orders and what it shows by a walk
/// of the trail; the cell is put on the trail when everything it reads is.
fn trail_by_the_earlier_body(
    cells: &[Cell],
    rows: &[Node],
    gone: &[Gone],
    cols: &[Node],
    gone_cols: &[Gone],
) -> Vec<i64> {
    let mut trail: Vec<i64> = Vec::new();
    let mut moving = true;
    let mut passes: i64 = 0;
    while moving && passes <= cells.len() as i64 {
        moving = false;
        passes += 1;
        for (at, c) in cells.iter().enumerate() {
            let at = at as i64;
            if on_trail(&trail, at).is_some() {
                continue;
            }
            let mut ready = true;
            let mut v: i64 = 0;
            let mut f: i64 = 0;
            let (mut va, mut fa, mut vb, mut fb) = (0_i64, 0_i64, 0_i64, 0_i64);
            let sides = match c.op {
                1 => 1,
                2..=5 => 2,
                _ => 0,
            };
            for side in 0..sides {
                let (is_ref, want_row, want_col, literal) = if side == 0 {
                    (c.a_ref, c.a_row, c.a_col, c.a_val)
                } else {
                    (c.b_ref, c.b_row, c.b_col, c.b_val)
                };
                let (mut xv, mut xf) = (literal, 0);
                if is_ref {
                    xv = 0;
                    let holder = cells
                        .iter()
                        .position(|probe| probe.row == want_row && probe.col == want_col);
                    if let Some(holder) = holder {
                        match on_trail(&trail, holder as i64) {
                            Some((value, fault)) => {
                                xv = value;
                                xf = fault;
                            }
                            None => ready = false,
                        }
                    }
                }
                if side == 0 {
                    (va, fa) = (xv, xf);
                } else {
                    (vb, fb) = (xv, xf);
                }
            }
            if c.op == 0 {
                v = c.value;
            }
            if c.op == 1 {
                v = va;
                f = fa;
            }
            if (2..=5).contains(&c.op) {
                if fa != 0 || fb != 0 {
                    f = if fa == 0 {
                        fb
                    } else if fb == 0 {
                        fa
                    } else {
                        fa.min(fb)
                    };
                } else {
                    (v, f) = apply(c.op, va, vb);
                }
            }
            if c.op > 6 {
                f = 5;
            }
            if c.op == 6 {
                let (ra, rb) = (place_in(rows, c.a_row), place_in(rows, c.b_row));
                let (ca, cb) = (place_in(cols, c.a_col), place_in(cols, c.b_col));
                if !c.a_ref || !c.b_ref || ra == 0 || rb == 0 || ca == 0 || cb == 0 {
                    f = 4;
                } else {
                    let (row_low, row_high) = (ra.min(rb), ra.max(rb));
                    let (col_low, col_high) = (ca.min(cb), ca.max(cb));
                    let (mut above, mut below, mut spilled, mut worst) =
                        (0_i64, 0_i64, false, 0_i64);
                    for (walked, q) in cells.iter().enumerate() {
                        let qr = place_in(rows, q.row);
                        let qc = place_in(cols, q.col);
                        let qgone = gone.iter().any(|g| g.key == q.row)
                            || gone_cols.iter().any(|h| h.key == q.col);
                        if !qgone
                            && (row_low..=row_high).contains(&qr)
                            && (col_low..=col_high).contains(&qc)
                        {
                            match on_trail(&trail, walked as i64) {
                                Some((mv, mf)) => {
                                    if mf != 0 {
                                        worst = if worst == 0 { mf } else { mf.min(worst) };
                                    }
                                    if mf == 0 && mv > 0 {
                                        let (grown, fault) = apply(2, above, mv);
                                        if fault != 0 {
                                            spilled = true;
                                        } else {
                                            above = grown;
                                        }
                                    }
                                    if mf == 0 && mv < 0 {
                                        let (shrunk, fault) = apply(2, below, mv);
                                        if fault != 0 {
                                            spilled = true;
                                        } else {
                                            below = shrunk;
                                        }
                                    }
                                }
                                None => ready = false,
                            }
                        }
                    }
                    if worst != 0 {
                        f = worst;
                    } else if spilled {
                        f = 3;
                    } else {
                        v = above + below;
                    }
                }
            }
            if ready {
                trail.extend([at, v, f]);
                moving = true;
            }
        }
    }
    trail
}

/// A sheet: its cells, and the orders and removals of its rows and columns.
struct Sheet {
    cells: Vec<Cell>,
    rows: Vec<Node>,
    gone: Vec<Gone>,
    cols: Vec<Node>,
    gone_cols: Vec<Gone>,
}

impl Sheet {
    fn trail(&self) -> Vec<i64> {
        trail_of(
            &self.cells,
            &self.rows,
            &self.gone,
            &self.cols,
            &self.gone_cols,
        )
    }

    fn earlier(&self) -> Vec<i64> {
        trail_by_the_earlier_body(
            &self.cells,
            &self.rows,
            &self.gone,
            &self.cols,
            &self.gone_cols,
        )
    }
}

/// An order of `marks` marks over the keys 1 to `keys`, a key named twice
/// where the draws repeat it.
fn order_of(rng: &mut Rng, marks: u64, keys: u64) -> Vec<Node> {
    (0..marks)
        .map(|_| Node {
            key: 1 + rng.below(keys),
            after: 0,
        })
        .collect()
}

/// The removals of the keys 1 to `keys + 1`, each with the chance `percent`,
/// the last of them a key no order holds.
fn removals_of(rng: &mut Rng, keys: u64, percent: u64) -> Vec<Gone> {
    (1..=keys + 1)
        .filter(|_| chance(rng, percent))
        .map(|key| Gone { key, by: 7 })
        .collect()
}

/// A number a cell holds or an operand states: small, at an end of int64, or
/// anywhere in it.
fn number(rng: &mut Rng) -> i64 {
    match rng.below(10) {
        0..=6 => rng.below(11) as i64 - 5,
        7 => i64::MAX - rng.below(3) as i64,
        8 => i64::MIN + rng.below(3) as i64,
        _ => rng.next_u64() as i64,
    }
}

/// A cell at `(row, col)`: a number, a formula of operations 1 to 5 over
/// literals and places of the keys 1 to `keys + 1`, a sum, or an operation
/// this library does not know.
fn cell_at(rng: &mut Rng, row: u64, col: u64, keys: u64) -> Cell {
    let op = match rng.below(20) {
        0..=5 => 0,
        6..=8 => 1,
        9..=13 => 2 + rng.below(4) as u8,
        14..=17 => 6,
        18 => 7 + rng.below(3) as u8,
        _ => 255,
    };
    Cell {
        row,
        col,
        value: number(rng),
        wall_time: 0,
        counter: 0,
        node_id: 0,
        op,
        a_ref: chance(rng, 75),
        a_row: 1 + rng.below(keys + 1),
        a_col: 1 + rng.below(keys + 1),
        a_val: number(rng),
        b_ref: chance(rng, 75),
        b_row: 1 + rng.below(keys + 1),
        b_col: 1 + rng.below(keys + 1),
        b_val: number(rng),
    }
}

/// A small sheet: up to 14 cells over up to 5 keys a side, a place held twice
/// where the draws repeat it, so references meet empty places, cycles, cells
/// held twice and sums over removed rows and columns.
fn small_sheet(rng: &mut Rng) -> Sheet {
    let keys = 1 + rng.below(5);
    let count = rng.below(15);
    let cells = (0..count)
        .map(|_| {
            let (row, col) = (1 + rng.below(keys), 1 + rng.below(keys));
            cell_at(rng, row, col, keys)
        })
        .collect();
    let (row_marks, col_marks) = (rng.below(keys + 2), rng.below(keys + 2));
    Sheet {
        cells,
        rows: order_of(rng, row_marks, keys),
        gone: removals_of(rng, keys, 20),
        cols: order_of(rng, col_marks, keys),
        gone_cols: removals_of(rng, keys, 20),
    }
}

/// A full sheet: the 256 cells of a 16 by 16 grid in a shuffled order, the
/// rows and columns in shuffled orders, a few removed. When `chained`, each
/// cell but the last reads the cell after it in `cells`, so a pass takes one
/// cell and the order is the reverse of `cells`; otherwise its formulas read
/// places at random and its sums span rectangles that reach every word of the
/// indices.
fn full_sheet(rng: &mut Rng, chained: bool) -> Sheet {
    let mut places: Vec<(u64, u64)> = (1..=16)
        .flat_map(|row| (1..=16).map(move |col| (row, col)))
        .collect();
    for i in (1..places.len()).rev() {
        places.swap(i, rng.below(i as u64 + 1) as usize);
    }
    let shuffled = |rng: &mut Rng| {
        let mut keys: Vec<u64> = (1..=16).collect();
        for i in (1..keys.len()).rev() {
            keys.swap(i, rng.below(i as u64 + 1) as usize);
        }
        keys.into_iter()
            .map(|key| Node { key, after: 0 })
            .collect::<Vec<Node>>()
    };
    let rows = shuffled(rng);
    let cols = shuffled(rng);
    let mut cells: Vec<Cell> = places
        .iter()
        .map(|&(row, col)| cell_at(rng, row, col, 16))
        .collect();
    if chained {
        for at in 0..cells.len() - 1 {
            let (row, col) = (cells[at + 1].row, cells[at + 1].col);
            let cell = &mut cells[at];
            cell.op = 2;
            cell.a_ref = true;
            cell.a_row = row;
            cell.a_col = col;
            cell.b_ref = false;
            cell.b_val = 1;
        }
        let last = cells.len() - 1;
        cells[last].op = 0;
        cells[last].value = rng.below(100) as i64;
    }
    Sheet {
        cells,
        rows,
        gone: removals_of(rng, 16, 6),
        cols,
        gone_cols: removals_of(rng, 16, 6),
    }
}

/// The trail against the earlier body's on small random sheets. Red if a cell
/// is taken before a cell it reads is on the trail, or after a pass it was
/// ready in, if an operand reads a cell other than the first at its place, if
/// a sum takes a cell outside its rectangle or a removed one, or decides its
/// overflow or its fault otherwise than the earlier body did.
#[test]
fn sheet_settle_is_the_earlier_bodys_on_small_random_sheets() {
    let mut rng = Rng::new(0x5EED_5E77_0001);
    let (mut left_out, mut faults) = (0, [0_usize; 6]);
    for round in 0..6000 {
        let sheet = small_sheet(&mut rng);
        let earlier = sheet.earlier();
        left_out += sheet.cells.len() - earlier.len() / 3;
        for entry in earlier.chunks(3) {
            faults[entry[2] as usize] += 1;
        }
        assert_eq!(sheet.trail(), earlier, "round {round}");
    }
    assert!(
        left_out > 500,
        "cycles are met often enough to be judged: {left_out}"
    );
    for (fault, met) in faults.iter().enumerate().skip(2) {
        assert!(
            *met > 50,
            "fault {fault} is met often enough to be judged: {met}"
        );
    }
}

/// The trail against the earlier body's on full sheets of 256 cells, half of
/// them a chain that takes 256 passes, so every word of the sets of bits is
/// read and written, the last pass among them. Red as the small sheets are,
/// and if a cell past the first 64 is given a bit of another cell's.
#[test]
fn sheet_settle_is_the_earlier_bodys_on_full_sheets() {
    let mut rng = Rng::new(0x5EED_5E77_0002);
    for round in 0..8 {
        let chained = round % 2 == 0;
        let sheet = full_sheet(&mut rng, chained);
        let earlier = sheet.earlier();
        if chained {
            assert_eq!(
                earlier.len(),
                3 * 256,
                "round {round}: a chain settles whole"
            );
            assert_eq!(
                earlier[0], 255,
                "round {round}: the chain starts at its end"
            );
        }
        assert_eq!(sheet.trail(), earlier, "round {round}");
    }
}

/// A value of a register of the to-do list, held on the heap.
type Value = MvValuePayload<Heap>;

/// A day, in ms.
const DAY: i64 = 86_400_000;

/// The value `value` of field `field` of to-do `id`, written at the dot
/// `(wall_time, counter, node_id)`.
fn value_of(id: u64, field: u64, value: i64, wall_time: i64, counter: u32, node_id: u64) -> Value {
    Value {
        id,
        field,
        value,
        text: SceString::new(),
        wall_time,
        counter,
        node_id,
    }
}

/// What `event_agenda` answers, or `None` where it fails.
fn agenda_of(
    s: Schedule,
    values: &[Value],
    id: u64,
    window_start: i64,
    window_end: i64,
    skip: u32,
) -> Option<Vec<Occurrence>> {
    let mut out: BoundedList<Occurrence, 64, Heap> = BoundedList::new();
    event_agenda(s, values, id, window_start, window_end, skip, &mut out).ok()?;
    Some(out.as_slice().to_vec())
}

/// Whether the repetition `s` selects day `d` (`event_selects`), or `None`
/// where the test fails.
fn selects(s: Schedule, d: i64, start_day: i64) -> Option<bool> {
    event_selects(s, d, start_day).ok()
}

/// The occurrences as the body before this one found them, written here as
/// it was: the scan of the periods and their days, and for each occurrence it
/// shows a walk of `values` for the field of its day, the value written last
/// leaving it out when it is 1, and more than one value a conflict.
fn agenda_by_the_earlier_body(
    s: Schedule,
    values: &[Value],
    id: u64,
    window_start: i64,
    window_end: i64,
    skip: u32,
) -> Option<Vec<Occurrence>> {
    let mut out = Vec::new();
    let mut emitted: i64 = 0;
    let skipped = i64::from(skip);
    let start_at = s.start;
    let freq = s.freq;
    if start_at >= 0
        && s.gone != 1
        && (0..=4).contains(&freq)
        && window_end > window_start
        && window_end > 0
    {
        let every = if s.interval < 1 { 1 } else { s.interval };
        let has_sp = (s.sp_pos | s.sp_neg) != 0;
        let time_of_day = start_at % DAY;
        let start_day = (start_at - time_of_day) / DAY;
        let end_day = (window_end + DAY - 1) / DAY;
        let start_weekday = (start_day % 7 + 11) % 7;
        let wkst = if (0..=6).contains(&s.wkst) { s.wkst } else { 1 };
        let week0_start = start_day - (start_weekday - wkst + 7) % 7;
        let z = start_day + 719_468;
        let era = z / 146_097;
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let m0 = if mp < 10 { mp + 3 } else { mp - 9 };
        let y0 = if m0 <= 2 {
            yoe + era * 400 + 1
        } else {
            yoe + era * 400
        };
        let months0 = y0 * 12 + m0 - 1;
        let mut p: i64 = 0;
        let mut nth: i64 = 0;
        let mut going = true;
        while going {
            let mut ps = start_day;
            let mut plen: i64 = 1;
            if freq == 1 {
                ps = start_day + p * every;
            }
            if freq == 2 {
                ps = week0_start + p * every * 7;
                plen = 7;
            }
            if freq == 3 || freq == 4 {
                let pty = if freq == 3 {
                    (months0 + p * every) / 12
                } else {
                    y0 + p * every
                };
                let ptm = if freq == 3 {
                    (months0 + p * every) % 12 + 1
                } else {
                    1
                };
                let pleap = (pty % 4 == 0 && pty % 100 != 0) || pty % 400 == 0;
                let pcy = if ptm <= 2 { pty - 1 } else { pty };
                let pcera = pcy / 400;
                let pcyoe = pcy - pcera * 400;
                let pcmp = if ptm > 2 { ptm - 3 } else { ptm + 9 };
                let pcdoy = (153 * pcmp + 2) / 5;
                ps = pcera * 146_097 + pcyoe * 365 + pcyoe / 4 - pcyoe / 100 + pcdoy - 719_468;
                plen = match (freq, ptm) {
                    (4, _) if pleap => 366,
                    (4, _) => 365,
                    (_, 2) if pleap => 29,
                    (_, 2) => 28,
                    (_, 4 | 6 | 9 | 11) => 30,
                    _ => 31,
                };
            }
            if ps >= end_day || (s.until > 0 && ps * DAY > s.until) {
                going = false;
            } else {
                let mut n: i64 = 0;
                for k in 0..plen {
                    if selects(s, ps + k, start_day)? {
                        n += 1;
                    }
                }
                let mut i: i64 = 0;
                let mut rank: i64 = 0;
                while i < plen && going {
                    let dd = ps + i;
                    if selects(s, dd, start_day)? {
                        rank += 1;
                        let mut keep = true;
                        if has_sp {
                            keep = (rank <= 62 && ((s.sp_pos >> rank) & 1) == 1)
                                || (n - rank + 1 <= 62 && ((s.sp_neg >> (n - rank + 1)) & 1) == 1);
                        }
                        if keep && dd >= start_day {
                            let occ_start = dd * DAY + time_of_day;
                            let occ_end = occ_start + s.length;
                            if occ_start >= window_end
                                || (s.until > 0 && occ_start > s.until)
                                || (s.count > 0 && nth >= s.count)
                            {
                                going = false;
                            } else {
                                if (occ_end > window_start || occ_start >= window_start)
                                    && emitted < 64
                                    && nth >= skipped
                                {
                                    let mut excluded = false;
                                    let mut mark = u8::try_from(s.flag).ok()?;
                                    if (0..65472).contains(&dd) {
                                        let xfield = (dd + 64) as u64;
                                        let mut xfound = false;
                                        let mut xheld = 0;
                                        let (mut xw, mut xc, mut xn, mut xv) =
                                            (0_i64, 0_u32, 0_u64, 0_i64);
                                        for wx in values
                                            .iter()
                                            .filter(|wx| wx.id == id && wx.field == xfield)
                                        {
                                            xheld += 1;
                                            if !xfound
                                                || event_later(
                                                    wx.wall_time,
                                                    wx.counter,
                                                    wx.node_id,
                                                    xw,
                                                    xc,
                                                    xn,
                                                )
                                            {
                                                xfound = true;
                                                (xw, xc, xn, xv) = (
                                                    wx.wall_time,
                                                    wx.counter,
                                                    wx.node_id,
                                                    wx.value,
                                                );
                                            }
                                        }
                                        excluded = xfound && xv == 1;
                                        if xheld > 1 {
                                            mark = 1;
                                        }
                                    }
                                    if !excluded {
                                        out.push(Occurrence {
                                            id,
                                            start: occ_start,
                                            end: occ_end,
                                            nth: u32::try_from(nth).ok()?,
                                            conflict: mark,
                                        });
                                        emitted += 1;
                                    }
                                }
                                nth += 1;
                            }
                        }
                    }
                    if emitted >= 64 {
                        going = false;
                    }
                    i += 1;
                }
                if freq == 0 {
                    going = false;
                }
            }
            p += 1;
        }
    }
    Some(out)
}

/// A mask of `width` bits from bit `from` on, at random, with the chance
/// `percent` of holding any, and 0 otherwise.
fn mask(rng: &mut Rng, percent: u64, from: u32, width: u32) -> i64 {
    if !chance(rng, percent) {
        return 0;
    }
    let bits = rng.next_u64() & ((1_u64 << width) - 1);
    (bits << from) as i64
}

/// A schedule at random: a start from 1970 to about 2079, each frequency and
/// two that repeat nothing, an interval, a count and an end now and then, and
/// each rule by day, week, month, day of the month or of the year and place
/// in the period given at times and left out at others.
fn schedule_of(rng: &mut Rng) -> Schedule {
    let start_day = rng.below(40_000) as i64;
    let mut s = Schedule {
        zone: 0,
        start: start_day * DAY + rng.below(DAY as u64) as i64,
        length: rng.below(3) as i64 * 3_600_000,
        freq: if chance(rng, 5) {
            5
        } else {
            rng.below(5) as i64
        },
        interval: rng.below(4) as i64,
        days: mask(rng, 40, 0, 7),
        count: 0,
        until: 0,
        bymonth: mask(rng, 20, 1, 12),
        md_pos: mask(rng, 15, 1, 31),
        md_neg: mask(rng, 10, 1, 31),
        invalid: rng.below(2) as i64,
        op0: mask(rng, 8, 0, 5),
        op1: mask(rng, 8, 0, 5),
        op2: mask(rng, 8, 0, 5),
        op3: mask(rng, 8, 0, 5),
        op4: mask(rng, 8, 0, 5),
        op5: mask(rng, 8, 0, 5),
        op6: mask(rng, 8, 0, 5),
        on0: mask(rng, 8, 0, 5),
        on1: mask(rng, 8, 0, 5),
        on2: mask(rng, 8, 0, 5),
        on3: mask(rng, 8, 0, 5),
        on4: mask(rng, 8, 0, 5),
        on5: mask(rng, 8, 0, 5),
        on6: mask(rng, 8, 0, 5),
        sp_pos: mask(rng, 15, 1, 6),
        sp_neg: mask(rng, 10, 1, 6),
        wkst: rng.below(8) as i64,
        wn_pos: mask(rng, 5, 1, 53),
        wn_neg: mask(rng, 5, 1, 53),
        yd0: mask(rng, 4, 0, 61),
        yd1: mask(rng, 4, 0, 61),
        yd2: mask(rng, 4, 0, 61),
        yd3: mask(rng, 4, 0, 61),
        yd4: mask(rng, 4, 0, 61),
        yd5: mask(rng, 4, 0, 61),
        ydn0: mask(rng, 4, 0, 61),
        ydn1: mask(rng, 4, 0, 61),
        ydn2: mask(rng, 4, 0, 61),
        ydn3: mask(rng, 4, 0, 61),
        ydn4: mask(rng, 4, 0, 61),
        ydn5: mask(rng, 4, 0, 61),
        gone: i64::from(chance(rng, 4)),
        flag: rng.below(2) as i64,
    };
    if chance(rng, 30) {
        s.count = 1 + rng.below(80) as i64;
    }
    if chance(rng, 20) {
        s.until = s.start + rng.below(300) as i64 * DAY;
    }
    s
}

/// Values the scan reads no day from: the fields of the schedule, fields past
/// the last day, and the days of another to-do.
fn noise_of(rng: &mut Rng, id: u64) -> Vec<Value> {
    (0..rng.below(12))
        .map(|n| {
            let field = match rng.below(3) {
                0 => rng.below(64),
                1 => 65_536 + rng.below(1000),
                _ => 64 + rng.below(65_472),
            };
            let owner = if (64..65_536).contains(&field) {
                id + 1
            } else {
                id
            };
            value_of(owner, field, 1, rng.below(5) as i64, 0, n)
        })
        .collect()
}

/// The values of the days the to-do leaves out or puts back: of the days
/// `shown` holds, each with the chance `percent`, its value 1, 0 or 2, and
/// now and then a second value of the same day, at a dot before, after or
/// equal to the first; then `more` days at random about the start.
fn left_out_of(
    rng: &mut Rng,
    id: u64,
    shown: &[i64],
    percent: u64,
    more: u64,
    start_day: i64,
) -> Vec<Value> {
    let mut values = Vec::new();
    let mut node = 100;
    let mut day_of = |rng: &mut Rng, day: i64, values: &mut Vec<Value>| {
        let field = (day + 64) as u64;
        let value = match rng.below(20) {
            0..=12 => 1,
            13..=17 => 0,
            _ => 2,
        };
        let wall = 1_000 + rng.below(4) as i64;
        node += 1;
        values.push(value_of(id, field, value, wall, rng.below(2) as u32, node));
        if chance(rng, 25) {
            let again = if chance(rng, 30) { 1 - value } else { value };
            let (wall, counter, nodes) = match rng.below(3) {
                0 => (wall - 1, 0, node + 1),
                1 => (wall + 1, 0, node + 1),
                _ => (wall, values.last().map_or(0, |v| v.counter), node),
            };
            values.push(value_of(id, field, again, wall, counter, nodes));
        }
    };
    for &day in shown {
        if chance(rng, percent) {
            day_of(rng, day, &mut values);
        }
    }
    for _ in 0..more {
        let day = start_day + rng.below(800) as i64 - 30;
        if (0..65_472).contains(&day) {
            day_of(rng, day, &mut values);
        }
    }
    values
}

/// The occurrences against the earlier body's on random schedules, windows
/// and days left out. Red if a day left out is looked up at another day, if
/// the value written last is not the one that decides, if a conflict is
/// marked where one value holds the day or missed where two do, or if the
/// halving misses a day the list holds, at either end of it.
#[test]
fn event_agenda_is_the_earlier_bodys_on_random_schedules() {
    let mut rng = Rng::new(0x5EED_A9E0_0001);
    let (mut left, mut conflicts, mut full) = (0, 0, 0);
    for round in 0..1500 {
        let id = 7 + rng.below(3);
        let s = schedule_of(&mut rng);
        let window_start = s.start + (rng.below(90) as i64 - 30) * DAY;
        let window_end = window_start + (rng.below(420) as i64 - 10) * DAY;
        let skip = if chance(&mut rng, 80) {
            0
        } else {
            rng.below(6) as u32
        };
        let mut values = noise_of(&mut rng, id);
        let plain = agenda_by_the_earlier_body(s, &values, id, window_start, window_end, skip);
        if let Some(plain) = &plain {
            let shown: Vec<i64> = plain
                .iter()
                .map(|occurrence| occurrence.start / DAY)
                .collect();
            let (percent, more) = if round % 5 == 0 {
                (85, 120)
            } else {
                (35, rng.below(6))
            };
            values.extend(left_out_of(
                &mut rng,
                id,
                &shown,
                percent,
                more,
                s.start / DAY,
            ));
        }
        let earlier = agenda_by_the_earlier_body(s, &values, id, window_start, window_end, skip);
        if let (Some(plain), Some(earlier)) = (&plain, &earlier) {
            left += usize::from(earlier != plain);
            conflicts += earlier
                .iter()
                .filter(|occurrence| occurrence.conflict == 1 && s.flag == 0)
                .count();
            full += usize::from(earlier.len() == 64);
        }
        assert_eq!(
            agenda_of(s, &values, id, window_start, window_end, skip),
            earlier,
            "round {round}: {s:?}, window {window_start}..{window_end}, skip {skip}"
        );
    }
    assert!(
        left > 100,
        "a day left out moves the agenda often enough to be judged: {left}"
    );
    assert!(
        conflicts > 100,
        "a conflict is met often enough to be judged: {conflicts}"
    );
    assert!(
        full > 10,
        "a full page is met often enough to be judged: {full}"
    );
}
