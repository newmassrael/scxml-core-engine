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

mod common;

use common::lww_cell::LwwCellPayload as Cell;
use common::rga_gone::RgaGonePayload as Gone;
use common::rga_node::RgaNodePayload as Node;
use common::sheet_settle::sheet_settle;
use sce_forge_runtime::portable::{BoundedList, Heap};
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
