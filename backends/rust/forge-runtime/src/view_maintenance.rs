// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The operators a view is maintained by (docs/adr/0151, D4): each change of a
//! table the view reads is a delta, each operator holds the state it looks a
//! delta up in, and the view's value is the cut of its total order, kept as
//! the tables move. A view's generated code is the circuit that connects
//! these operators, printed from the view's plan; they are written once, here.
//!
//! - [`Atom`]: a value as an operator holds it, a row and a key alike, ordered
//!   by the one comparison of every value (D2); a generated unit converts a
//!   table's rows into atoms and the value's rows out of them.
//! - [`Update`] and [`Changes`]: a delta. Every relation of a plan is keyed
//!   (the build proves each operator's key), so a change is a key with its row
//!   before and after, DBSP's weights -1 and +1 of one key; [`Changes`] nets
//!   the changes of one step by key, so a row that leaves and comes back is no
//!   change.
//! - [`scan`]: a table's change under one key, the first change of a
//!   circuit.
//! - [`map`]: a where and a select, each a function of one row.
//! - [`Join`]: an inner or a left join, each side indexed by the values its
//!   condition equates, each left row counting the right rows it meets.
//! - [`Group`]: a group, one running value per group for a count and a sum
//!   (a floating sum exact, [`sce_portable_bytes::exact_sum`]), the values of a
//!   group in order for a `min`, a `max` and a field, and the rows of a nest
//!   in their order.
//! - [`Cut`]: the order and its cut, the first rows apart from the rest, so a
//!   change moves at most the one row that crosses the cut; [`Cuts`], one cut
//!   for each viewer of a plan lifted over its viewers.
//! - [`Arrangement`]: the rows of a view read by pages, of every binding of
//!   its parameters, uncut, in one ordered index each node of which counts its
//!   subtree ([`Ranked`]), where a page is found by descents and never by a
//!   count of rows to skip (docs/adr/0194, D5).
//! - [`Searched`]: the rows of a view searched by the members of a JSON object
//!   (docs/adr/0194, the amendment of 2026-12-31), kept as an arrangement and, for
//!   each member, in a list of the rows that have it.
//! - [`Filter`]: the filter of a plan lifted over its viewers (D6, D9), the
//!   semi-join of a table's rows with the viewers kept that may read them,
//!   each row after it carrying its viewer first.
//! - [`Relations`]: a document of relations (D5) kept as its tuples change,
//!   stratum by stratum by delete and rederive, whose changes grant and refuse
//!   a filter's viewers the objects they stand in a relation to.
//! - [`Viewers`]: the viewers a machine keeps for their holds, at most
//!   `max_viewers` (D8, D9), each hold answered only by the table that gave
//!   it ([`ForeignHold`]).
//! - [`ReadHolds`]: the viewers a machine keeps for those who read a view's
//!   pages, each for a time past its last read (docs/adr/0194, D7).
//! - [`ViewWork`]: the rows each operator reads from its state and writes to
//!   its output, which a test holds to the work D4 states.
//!
//! The state is derived and never saved: a restore builds it again by giving
//! the circuit every row of its tables (D4).

mod arrangement;
mod atom;
mod cut;
mod delta;
pub mod expr;
mod filter;
mod group;
mod join;
mod ranked;
mod readers;
mod relations;
mod searched;
mod viewers;
mod work;

pub use arrangement::{Arrangement, Asked, OrderKey, PagedView, SeekOp, Shown};
pub use atom::{bytes_in, compare, count, json_object_in, list_in, text_in, unproven, Atom};
pub use cut::{Cut, Cuts, SortKey, Term};
pub use delta::{map, scan, Changes, Update, Updates};
pub use filter::{lift, Filter, FilterRule};
pub use group::{Aggregate, Group, Summed};
pub use join::{Join, JoinRule};
pub use ranked::Ranked;
pub use readers::{number_subject, text_subject, ReadHolds};
pub use relations::{
    name_of, principal, viewer_of, PairChange, PairChanges, Principal, RelationRule, Relations,
    Rewrite, RewriteTerm, Tuple, ViewerKinds, ViewerOf,
};
pub use sce_portable_bytes::exact_sum::Format;
pub use searched::{Found, Searched};
pub use viewers::{ForeignHold, KeptViewers, ViewHold, Viewers, ViewersFull};
pub use work::ViewWork;
